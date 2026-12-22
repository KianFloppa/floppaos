// SPDX-License-Identifier: GPL-3.0-or-later
//! The PC's own (UEFI) start menu. The installer is started once through "BootNext": it is never put in the
//! normal start order, so whatever happens, the start after that is Windows again.
use anyhow::{ensure, Context, Result};

/// Where the installer partition is, in the disk's own sectors.
#[derive(Clone, Debug)]
pub struct HardDrive {
    pub number: u32,
    pub start_lba: u64,
    pub sectors: u64,
    pub guid: [u8; 16],
}

/// "{c12a7328-f81f-...}" to the byte order used on disk.
pub fn guid_bytes(text: &str) -> Result<[u8; 16]> {
    let hex: String = text.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    ensure!(hex.len() == 32, "bad partition id {text}");
    let mut b = [0u8; 16];
    for (i, out) in b.iter_mut().enumerate() {
        *out = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16)?;
    }
    b[0..4].reverse();
    b[4..6].reverse();
    b[6..8].reverse();
    Ok(b)
}

fn utf16z(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

/// An EFI_LOAD_OPTION: name, partition and file.
pub fn load_option(name: &str, hd: &HardDrive, file: &str) -> Vec<u8> {
    let mut path = vec![4, 1, 42, 0];
    path.extend(hd.number.to_le_bytes());
    path.extend(hd.start_lba.to_le_bytes());
    path.extend(hd.sectors.to_le_bytes());
    path.extend(hd.guid);
    path.extend([2, 2]); // GPT, signature is a GUID
    let file = utf16z(file);
    path.extend([4, 4]);
    path.extend((file.len() as u16 + 4).to_le_bytes());
    path.extend(file);
    path.extend([0x7f, 0xff, 4, 0]);

    let mut out = 1u32.to_le_bytes().to_vec(); // active
    out.extend((path.len() as u16).to_le_bytes());
    out.extend(utf16z(name));
    out.extend(path);
    out
}

pub fn option_name(option: &[u8]) -> String {
    let units: Vec<u16> = option.get(6..).unwrap_or(&[]).chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&units)
}

pub const ENTRY_NAME: &str = "FloppaOS Setup";

/// Adds the installer entry (or renews ours) and returns its number.
pub fn add_entry(option: &[u8]) -> Result<u16> {
    let mut free = None;
    for n in 0..0x200u16 {
        match get(&format!("Boot{n:04X}"))? {
            Some(old) if option_name(&old) == ENTRY_NAME => {
                free = Some(n);
                break;
            }
            None if free.is_none() => free = Some(n),
            _ => {}
        }
    }
    let n = free.context("the PC's start menu is full")?;
    let name = format!("Boot{n:04X}");
    set(&name, option)?;
    ensure!(get(&name)?.as_deref() == Some(option), "the PC did not keep the start entry");
    Ok(n)
}

pub fn boot_next(n: u16) -> Result<()> {
    set("BootNext", &n.to_le_bytes())?;
    ensure!(get("BootNext")?.as_deref() == Some(&n.to_le_bytes()[..]), "the PC did not keep the next-start choice");
    Ok(())
}

pub fn cancel_boot_next(n: u16) -> Result<()> {
    if get("BootNext")?.as_deref() == Some(&n.to_le_bytes()[..]) {
        set("BootNext", &[])?;
    }
    Ok(())
}

/// True when an entry with exactly this name exists.
pub fn has_entry(name: &str) -> bool {
    (0..0x200u16).any(|n| matches!(get(&format!("Boot{n:04X}")), Ok(Some(o)) if option_name(&o) == name))
}

/// Deletes the entries with exactly this name, also from the start order.
pub fn remove_entries(name: &str) -> Result<()> {
    for n in 0..0x200u16 {
        let var = format!("Boot{n:04X}");
        let Some(old) = get(&var)? else { continue };
        if option_name(&old) != name {
            continue;
        }
        cancel_boot_next(n)?;
        if let Some(order) = get("BootOrder")? {
            let kept: Vec<u8> = order.chunks_exact(2).filter(|c| *c != n.to_le_bytes()).flatten().copied().collect();
            if kept.len() != order.len() && !kept.is_empty() {
                set("BootOrder", &kept)?;
            }
        }
        set(&var, &[])?;
    }
    Ok(())
}

pub fn is_uefi() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::SystemInformation::{FirmwareTypeUefi, GetFirmwareType};
        let mut kind = 0;
        // SAFETY: writes one value to a local variable.
        return unsafe { GetFirmwareType(&mut kind) } != 0 && kind == FirmwareTypeUefi;
    }
    #[cfg(not(windows))]
    false
}

#[cfg(windows)]
mod nvram {
    use anyhow::{bail, Result};
    use std::io::Error;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ENVVAR_NOT_FOUND, HANDLE, LUID};
    use windows_sys::Win32::Security::*;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows_sys::Win32::System::WindowsProgramming::{GetFirmwareEnvironmentVariableW, SetFirmwareEnvironmentVariableExW};

    const GLOBAL: &str = "{8BE4DF61-93CA-11D2-AA0D-00E098032B8C}";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    fn privilege() -> Result<()> {
        // SAFETY: plain Win32 calls with valid pointers to local values.
        unsafe {
            let mut token: HANDLE = null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token) == 0 {
                bail!("start menu access: {}", Error::last_os_error());
            }
            let mut luid = LUID { LowPart: 0, HighPart: 0 };
            let mut ok = LookupPrivilegeValueW(null(), wide("SeSystemEnvironmentPrivilege").as_ptr(), &mut luid) != 0;
            if ok {
                let tp = TOKEN_PRIVILEGES {
                    PrivilegeCount: 1,
                    Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }],
                };
                ok = AdjustTokenPrivileges(token, 0, &tp, 0, null_mut(), null_mut()) != 0 && GetLastError() == 0;
            }
            CloseHandle(token);
            if !ok {
                bail!("start menu access was refused (run as administrator)");
            }
        }
        Ok(())
    }

    pub fn get(name: &str) -> Result<Option<Vec<u8>>> {
        privilege()?;
        let mut buf = vec![0u8; 8192];
        // SAFETY: the buffer and its length match.
        let n = unsafe {
            GetFirmwareEnvironmentVariableW(wide(name).as_ptr(), wide(GLOBAL).as_ptr(), buf.as_mut_ptr().cast(), buf.len() as u32)
        };
        if n == 0 {
            let e = Error::last_os_error();
            if e.raw_os_error() == Some(ERROR_ENVVAR_NOT_FOUND as i32) {
                return Ok(None);
            }
            bail!("could not read {name} from the PC's start menu: {e}");
        }
        buf.truncate(n as usize);
        Ok(Some(buf))
    }

    /// Empty data deletes the variable.
    pub fn set(name: &str, data: &[u8]) -> Result<()> {
        privilege()?;
        // SAFETY: the buffer and its length match. 7: non-volatile, boot and runtime access.
        let ok = unsafe {
            SetFirmwareEnvironmentVariableExW(wide(name).as_ptr(), wide(GLOBAL).as_ptr(), data.as_ptr().cast(), data.len() as u32, 7)
        };
        if ok == 0 {
            let e = Error::last_os_error();
            if data.is_empty() && e.raw_os_error() == Some(ERROR_ENVVAR_NOT_FOUND as i32) {
                return Ok(());
            }
            bail!("could not change {name} in the PC's start menu: {e}");
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod nvram {
    pub fn get(_: &str) -> anyhow::Result<Option<Vec<u8>>> {
        anyhow::bail!("only on Windows")
    }
    pub fn set(_: &str, _: &[u8]) -> anyhow::Result<()> {
        anyhow::bail!("only on Windows")
    }
}
use nvram::{get, set};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_layout() {
        let guid = guid_bytes("{0fc63daf-8483-4772-8e79-3d69d8477de4}").unwrap();
        assert_eq!(guid[..8], [0xaf, 0x3d, 0xc6, 0x0f, 0x83, 0x84, 0x72, 0x47]);
        let hd = HardDrive { number: 5, start_lba: 2048, sectors: 4096, guid };
        let o = load_option(ENTRY_NAME, &hd, r"\EFI\BOOT\BOOTX64.EFI");
        assert_eq!(option_name(&o), ENTRY_NAME);
        let path_len = u16::from_le_bytes([o[4], o[5]]) as usize;
        assert_eq!(o.len(), 6 + (ENTRY_NAME.len() + 1) * 2 + path_len);
        assert_eq!(o[o.len() - 4..], [0x7f, 0xff, 4, 0]);
        assert!(guid_bytes("nope").is_err());
    }
}
