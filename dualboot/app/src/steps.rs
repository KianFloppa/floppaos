// SPDX-License-Identifier: GPL-3.0-or-later
//! The plan (where each partition goes), the steps that carry it out, and the way back.
//! Every step is written to a state file first, so a crash or power cut in between can still be undone.
use crate::disk::{self, Drive, Part, Pc};
use crate::{check, download, efi, mft, pagefile, payload, GIB, MIB};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Holds the files of the image (2.3 GB).
pub const LIVE: u64 = 3584 * MIB;
pub const MIN_ROOT: u64 = 40 * GIB;
/// Windows keeps at least this much free space on the drive.
pub const KEEP_FREE: u64 = 20 * GIB;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub disk: u32,
    pub letter: String,
    pub win_guid: String,
    pub win_size_before: u64,
    pub sector: u64,
    pub esp: String,
    pub live: Option<Part>,
    pub root: Option<Part>,
    pub entry: Option<u16>,
    /// Everything is copied; the PC can restart into the installer
    pub ready: bool,
    /// Drive letters whose BitLocker we paused
    pub bitlocker_paused: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub win_size: u64,
    pub live_offset: u64,
    pub root_offset: u64,
    pub root_size: u64,
}

fn down(n: u64) -> u64 {
    n / MIB * MIB
}

/// The biggest FloppaOS partition this drive has room for (0: too small).
pub fn max_root(d: &Drive) -> u64 {
    if !d.healthy {
        return 0; // never resize a drive with file system errors
    }
    let can_shrink = d.size.saturating_sub(d.min);
    let spare = d.free.saturating_sub(KEEP_FREE);
    // Windows promises more than it can do close to its limit (report YPCBZW)
    let can_shrink = can_shrink - (can_shrink / 10).min(20 * GIB);
    let max = can_shrink.min(spare).saturating_sub(LIVE + 4 * MIB) / GIB * GIB;
    if max >= MIN_ROOT { max } else { 0 }
}

/// [Windows drive, smaller] [installer] [FloppaOS], all inside the drive's old space.
pub fn plan(d: &Drive, root: u64) -> Result<Plan> {
    ensure!(root >= MIN_ROOT && root <= max_root(d), "there is not enough room for that size");
    let end = d.offset + d.size;
    let root_offset = down(end - root);
    let live_offset = root_offset - LIVE;
    let win_size = down(live_offset - d.offset);
    let root_size = down(end - root_offset);
    ensure!(win_size >= d.min && d.offset + win_size <= live_offset, "there is not enough room for that size");
    Ok(Plan { win_size, live_offset, root_offset, root_size })
}

/// Why this drive cannot be used, and what helps. Only for drives where `max_root` is 0.
pub fn no_room(d: &Drive) -> String {
    let (l, need) = (&d.letter, (MIN_ROOT + LIVE) / GIB + 1);
    if !d.healthy {
        return format!("Drive {l}: has errors. Right-click it in Explorer, Properties, Tools, Check. Then try again.");
    }
    if d.free < MIN_ROOT + LIVE + KEEP_FREE + 4 * MIB {
        return format!("Drive {l}: has only {} GB free. FloppaOS needs {need} GB, and {} GB stay free for Windows.", d.free / GIB, KEEP_FREE / GIB);
    }
    if !d.min_error.is_empty() {
        return format!("Drive {l}: Windows did not say how much smaller it can get. Restart the PC and try again. Windows says: {}", d.min_error);
    }
    let start = format!("Drive {l}: has {} GB free, but Windows can only make it {} GB smaller. FloppaOS needs {need} GB.",
        d.free / GIB, d.size.saturating_sub(d.min) / GIB);
    let file = d.blocked_by.to_ascii_lowercase();
    let help = if file.contains("pagefile.sys") {
        "The page file is in the way. Turned off for a short time, it makes room. By hand: Win+R, sysdm.cpl, Advanced, \
         Performance Settings, Advanced, Virtual memory Change."
            .to_string()
    } else if file.contains("hiberfil.sys") {
        "The hibernation file is in the way. Turned off for a short time, it makes room. By hand: open Terminal (Admin), type powercfg /h off and restart the PC."
            .to_string()
    } else if file.contains("system volume information") {
        "Windows restore points are in the way. They can be deleted: your files stay, but you cannot take Windows back to an \
         earlier state afterwards. By hand: open Terminal (Admin), type vssadmin delete shadows /for= followed by the drive, \
         like C:, then /all"
            .to_string()
    } else if pagefile::is_journal(&file) {
        "The Windows change journal (a log of file changes, not your files) is in the way. It can be deleted and Windows makes \
         a new one. By hand: open Terminal (Admin) and type fsutil usn deletejournal /d /n followed by the drive, like C:"
            .to_string()
    } else if mft::is_mft(&file) {
        "Windows' own list of all files ($Mft) is in the way. It can be moved to the front of the drive. Your files stay as they are."
            .to_string()
    } else if file.is_empty() {
        "A file that Windows cannot move is in the way.".to_string()
    } else {
        format!("A file that Windows cannot move is in the way: {}", d.blocked_by)
    };
    format!("{start} {help}")
}

/// Moves the file list in front of everything FloppaOS could get. The drive is checked for errors first.
pub fn move_file_list(d: &Drive) -> Result<u64> {
    check::filesystem(&d.letter)?;
    let moved = mft::move_to_front(&d.letter, d.size.saturating_sub(d.free) + KEEP_FREE)?;
    ensure!(moved > 0, "Windows keeps the start of its file list in place, and here that alone is in the way. This drive cannot be made smaller from Windows. Nothing was changed.");
    Ok(moved)
}

/// Reasons this PC cannot be set up yet, in plain words.
pub fn blockers(pc: &Pc) -> Vec<String> {
    let mut b: Vec<String> = vec![];
    if !pc.uefi || pc.esp.is_empty() {
        b.push("This PC starts Windows the old way (BIOS). FloppaOS Dual Boot needs UEFI.".into());
    }
    if pc.ram < 4 * GIB - 512 * MIB {
        b.push("This PC has less than 4 GB of memory.".into());
    }
    if pc.on_battery {
        b.push("The laptop runs on battery. Plug it in first.".into());
    }
    if !pc.esp.is_empty() && pc.esp_free < 12 * MIB {
        b.push("The small EFI partition is full, so there is no room for the start menu.".into());
    }
    if pc.drives.iter().all(|d| max_root(d) == 0) {
        b.extend(pc.drives.iter().map(no_room));
        if pc.drives.is_empty() {
            b.push("No drive was found that Windows can make smaller (it has to be a built-in GPT drive with NTFS).".into());
        }
    }
    b
}

pub fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("ProgramData").unwrap_or_else(|| "C:\\ProgramData".into())).join("FloppaOS Dual Boot")
}

pub fn load(dir: &Path) -> Result<Option<State>> {
    match fs::read(dir.join("state.json")) {
        Ok(b) => Ok(Some(serde_json::from_slice(&b).context("the saved progress is damaged")?)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub fn save(dir: &Path, s: &State) -> Result<()> {
    fs::create_dir_all(dir)?;
    let tmp = dir.join("state.tmp");
    {
        let f = fs::File::create(&tmp)?;
        serde_json::to_writer_pretty(&f, s)?;
        f.sync_all()?;
    }
    fs::rename(tmp, dir.join("state.json"))?;
    Ok(())
}

fn forget(dir: &Path) -> Result<()> {
    fs::remove_file(dir.join("state.json"))?;
    Ok(())
}

/// Makes the partitions and fills the installer partition. `iso`: use this image instead of downloading (tests).
#[allow(clippy::too_many_arguments)]
pub fn prepare(dir: &Path, d: &Drive, esp: &str, root: u64, pause: Vec<String>, iso: Option<&Path>, nvram: bool,
               say: &dyn Fn(&str, f32)) -> Result<State> {
    ensure!(load(dir)?.is_none(), "FloppaOS is already prepared on this PC");
    let plan = plan(d, root)?;
    ensure!(!d.locked || pause.contains(&d.letter), "BitLocker is still on for drive {}:", d.letter);
    // Download first: nothing on the disk changes until the image is here and checked.
    let iso = match iso {
        Some(p) => p.to_path_buf(),
        None => download::get(dir, say)?,
    };

    say("Checking the drive for errors. This can take a few minutes", 0.0);
    check::filesystem(&d.letter)?;

    say("Making room next to Windows", 0.0);
    let mut s = State {
        disk: d.disk, letter: d.letter.clone(), win_guid: d.guid.clone(), win_size_before: d.size,
        sector: d.sector, esp: esp.into(), bitlocker_paused: pause.clone(), ..Default::default()
    };
    save(dir, &s)?;
    // Only now, with the state saved: "Undo" always switches it on again
    for letter in &pause {
        disk::pause_bitlocker(letter).context("BitLocker could not be paused")?;
    }
    if let Err(e) = crate::shrink::shrink(d, plan.win_size, say) {
        // The drive has its old size: nothing is left to undo, so the next try starts fresh
        if disk::size_of(d.disk, &d.guid).is_ok_and(|n| n == d.size) && resume_bitlocker(dir, &mut s).is_ok() {
            forget(dir)?;
        }
        return Err(e);
    }

    say("Making the FloppaOS partition", 0.3);
    s.live = Some(disk::create(d.disk, plan.live_offset, LIVE, disk::BASIC_TYPE)?);
    save(dir, &s)?;
    s.root = Some(disk::create(d.disk, plan.root_offset, plan.root_size, disk::LINUX_TYPE)?);
    save(dir, &s)?;
    let mut live = s.live.clone().context("no installer partition")?;
    let made = s.root.clone().context("no FloppaOS partition")?;
    ensure!(live.offset == plan.live_offset && live.size == LIVE && made.offset == plan.root_offset && made.size == plan.root_size,
        "Windows made the partitions differently than planned");
    say("Formatting the installer partition", 0.6);
    live.path = disk::format_live(d.disk, &live)?;
    s.live = Some(live.clone());
    save(dir, &s)?;

    let target = payload::Target { live: live.guid.clone(), root: made.guid, root_size: made.size, esp: esp.into() };
    payload::write(&iso, Path::new(&live.path), &target, &|p| say("Copying the FloppaOS installer", p))?;

    if nvram {
        say("Adding the installer to the PC's start menu", 0.9);
        // Firmware finds GPT partitions by their id; the numbers only have to be plausible.
        let hd = efi::HardDrive {
            number: live.number, start_lba: live.offset / s.sector, sectors: live.size / s.sector, guid: efi::guid_bytes(&live.guid)?,
        };
        s.entry = Some(efi::add_entry(&efi::load_option(efi::ENTRY_NAME, &hd, r"\EFI\BOOT\BOOTX64.EFI"))?);
    }
    s.ready = true;
    save(dir, &s)?;
    let _ = pagefile::restore(dir); // if it fails, the app shows a button for it
    let _ = fs::remove_file(dir.join(download::file_name())); // 2.5 GB back; only our own download
    Ok(s)
}

/// Is FloppaOS installed? Its start entry can vanish (BIOS update), so its start file counts too: without this the
/// app would offer to install again, over an existing FloppaOS.
pub fn installed(esp: &str) -> bool {
    efi::has_entry("FloppaOS")
        || disk::esp_path(esp).is_ok_and(|p| Path::new(&p).join(r"EFI\FloppaOS\grubx64.efi").is_file())
}

/// Starts the installer at the next start, once.
pub fn start_installer(s: &State) -> Result<()> {
    efi::boot_next(s.entry.context("the installer is not ready")?)?;
    disk::restart(false)
}

fn resume_bitlocker(dir: &Path, s: &mut State) -> Result<()> {
    while let Some(letter) = s.bitlocker_paused.last() {
        disk::resume_bitlocker(letter).context("BitLocker could not be switched on again")?;
        s.bitlocker_paused.pop();
        save(dir, s)?;
    }
    Ok(())
}

/// After FloppaOS is installed: delete the installer partition and give its space back to Windows.
pub fn clean_up(dir: &Path, s: &mut State, nvram: bool) -> Result<()> {
    if nvram {
        efi::remove_entries(efi::ENTRY_NAME)?;
    }
    s.entry = None;
    s.ready = false;
    save(dir, s)?;
    if let Some(p) = &s.live {
        disk::delete(s.disk, p)?;
        s.live = None;
        save(dir, s)?;
    }
    let root = s.root.as_ref().context("no FloppaOS partition")?;
    let win = disk::size_of(s.disk, &s.win_guid)?;
    let room = s.win_size_before.saturating_sub(root.size).max(win);
    disk::grow(s.disk, &s.win_guid, room)?;
    resume_bitlocker(dir, s)
}

/// Removes FloppaOS (or a setup that was not finished) and gives all its space back to Windows.
pub fn remove(dir: &Path, s: &mut State, nvram: bool, say: &dyn Fn(&str, f32)) -> Result<()> {
    say("Removing the start entries", 0.1);
    if nvram {
        efi::remove_entries(efi::ENTRY_NAME)?;
        efi::remove_entries("FloppaOS")?;
        let folder = Path::new(&disk::esp_path(&s.esp)?).join(r"EFI\FloppaOS");
        if folder.is_dir() {
            fs::remove_dir_all(&folder).context("FloppaOS's start files could not be removed")?;
        }
    }
    s.entry = None;
    s.ready = false;
    save(dir, s)?;
    say("Removing the partitions", 0.4);
    if let Some(p) = &s.root {
        disk::delete(s.disk, p)?;
        s.root = None;
        save(dir, s)?;
    }
    if let Some(p) = &s.live {
        disk::delete(s.disk, p)?;
        s.live = None;
        save(dir, s)?;
    }
    say("Giving the space back to Windows", 0.7);
    disk::grow(s.disk, &s.win_guid, s.win_size_before)?;
    resume_bitlocker(dir, s)?;
    pagefile::restore(dir)?;
    forget(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drive(size: u64, min: u64, free: u64) -> Drive {
        Drive { offset: 122_683_392, size, min, free, healthy: true, sector: 512, ..Default::default() }
    }

    #[test]
    fn plan_stays_inside_the_old_drive() {
        for odd in [0, 512, 4096, MIB - 512] {
            let d = drive(931 * GIB + odd, 300 * GIB, 600 * GIB);
            for root in [MIN_ROOT, 100 * GIB, max_root(&d)] {
                let p = plan(&d, root).unwrap();
                assert!(p.win_size >= d.min);
                assert!(d.offset + p.win_size <= p.live_offset);
                assert_eq!(p.live_offset + LIVE, p.root_offset);
                assert!(p.root_offset + p.root_size <= d.offset + d.size);
                assert!(p.root_size >= root && p.root_size <= root + MIB);
                assert_eq!(p.live_offset % MIB + p.root_offset % MIB + p.root_size % MIB + p.win_size % MIB, 0);
            }
            assert!(plan(&d, max_root(&d) + GIB).is_err());
        }
    }

    #[test]
    fn says_why() {
        let d = Drive { letter: "C".into(), blocked_by: r"\pagefile.sys".into(), ..drive(930 * GIB, 928 * GIB, 150 * GIB) };
        let t = no_room(&d);
        assert!(t.contains("150 GB free") && t.contains("2 GB smaller") && t.contains("sysdm.cpl"), "{t}");
        assert!(no_room(&Drive { free: 30 * GIB, ..d.clone() }).contains("only 30 GB free"));
        assert!(no_room(&Drive { healthy: false, ..d.clone() }).contains("errors"));
        assert!(no_room(&Drive { min_error: "x".into(), ..d }).contains("Windows says: x"));
    }

    #[test]
    fn too_small() {
        assert_eq!(max_root(&drive(500 * GIB, 480 * GIB, 300 * GIB)), 0); // cannot shrink
        assert_eq!(max_root(&drive(500 * GIB, 100 * GIB, 50 * GIB)), 0); // too full
        let ill = Drive { healthy: false, ..drive(931 * GIB, 300 * GIB, 600 * GIB) };
        assert_eq!(max_root(&ill), 0);
        assert!(plan(&ill, MIN_ROOT).is_err());
    }
}
