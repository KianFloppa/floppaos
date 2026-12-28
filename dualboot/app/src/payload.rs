// SPDX-License-Identifier: GPL-3.0-or-later
//! What goes on the small installer partition: the files from the ISO, a start entry, and a second start-up
//! image (cpio) that switches the live system's installer to "only this partition" (../overlay).
use crate::iso::Iso;
use anyhow::{ensure, Context, Result};
use sha2::{Digest, Sha512};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

/// (path in the ISO, path on the partition). The ISO's own start menu is left out on purpose.
pub const FILES: &[(&str, &str)] = &[
    ("EFI/BOOT/BOOTx64.EFI", "EFI/BOOT/BOOTX64.EFI"),
    ("arch/boot/x86_64/vmlinuz-linux", "arch/boot/x86_64/vmlinuz-linux"),
    ("arch/boot/x86_64/initramfs-linux.img", "arch/boot/x86_64/initramfs-linux.img"),
    ("arch/x86_64/airootfs.sha512", "arch/x86_64/airootfs.sha512"),
    ("arch/x86_64/airootfs.sfs", "arch/x86_64/airootfs.sfs"),
];

#[derive(Clone, Debug)]
pub struct Target {
    pub live: String,
    pub root: String,
    pub root_size: u64,
    pub esp: String,
}

fn id(guid: &str) -> String {
    guid.trim_matches(['{', '}']).to_ascii_lowercase()
}

pub fn boot_entry(t: &Target) -> String {
    format!(
        "title    Install FloppaOS next to Windows\n\
         linux    /arch/boot/x86_64/vmlinuz-linux\n\
         initrd   /arch/boot/x86_64/initramfs-linux.img\n\
         initrd   /arch/boot/x86_64/dualboot.img\n\
         options  archisobasedir=arch archisodevice=PARTUUID={} cow_spacesize=50% modprobe.blacklist=nouveau,nova_core,nova_drm \
         floppaos.root={} floppaos.size={} floppaos.esp={}\n",
        id(&t.live), id(&t.root), t.root_size, id(&t.esp)
    )
}

/// The released installer's settings with the disk page and disk step replaced.
pub fn settings() -> Result<String> {
    let text = include_str!("../../../installer/calamares/settings.conf").replace("\r\n", "\n");
    let page = "      - partition\n      - usersq\n";
    let step = "      - partition\n      - mount\n";
    let clock = "      - hwclock\n";
    for part in [page, step, clock] {
        ensure!(text.matches(part).count() == 1, "the installer's settings have changed: {part:?}");
    }
    let out = text
        .replace(page, "      - usersq\n")
        .replace(step, "      - floppadualboot\n      - mount\n")
        .replace(clock, "      - floppalocalclock\n");
    ensure!(!out.contains("- partition\n"), "the installer would still show the disk page");
    Ok(out)
}

fn bootloader() -> Result<String> {
    // Leave \EFI\BOOT\BOOTX64.EFI on the EFI partition to Windows.
    let text = include_str!("../../../installer/calamares/modules/bootloader.conf").replace("\r\n", "\n");
    ensure!(text.contains("installEFIFallback: true"), "the installer's boot settings have changed");
    Ok(text.replace("installEFIFallback: true", "installEFIFallback: false"))
}

fn slideshow() -> Result<String> {
    let text = include_str!("../../../installer/calamares/branding/floppaos/show.qml");
    let old = "restart and remove the USB stick";
    ensure!(text.contains(old), "the installer's slideshow has changed");
    Ok(text.replace(old, "restart and pick FloppaOS in the menu"))
}

/// Minimal "newc" cpio archive, the format Linux start-up images use.
#[derive(Default)]
struct Cpio {
    out: Vec<u8>,
    inode: u32,
    dirs: Vec<String>,
}

impl Cpio {
    fn put(&mut self, name: &str, mode: u32, owner: u32, data: &[u8]) {
        self.inode += 1;
        let head = format!(
            "070701{:08x}{mode:08x}{owner:08x}{owner:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}",
            self.inode, 1, 0, data.len(), 0, 0, 0, 0, name.len() + 1, 0
        );
        self.out.extend(head.as_bytes());
        self.out.extend(name.as_bytes());
        self.out.push(0);
        self.pad(4);
        self.out.extend(data);
        self.pad(4);
    }
    fn pad(&mut self, to: usize) {
        self.out.resize(self.out.len().next_multiple_of(to), 0);
    }
    fn file(&mut self, name: &str, mode: u32, text: &str) {
        let parts: Vec<&str> = name.split('/').collect();
        for n in 1..parts.len() {
            let dir = parts[..n].join("/");
            if !self.dirs.contains(&dir) {
                self.put(&dir, 0o040755, 0, &[]);
                self.dirs.push(dir);
            }
        }
        self.put(name, 0o100000 | mode, 0, text.replace("\r\n", "\n").as_bytes());
    }
    fn finish(mut self) -> Vec<u8> {
        self.put("TRAILER!!!", 0, 0, &[]);
        self.pad(512);
        self.out
    }
}

pub fn overlay() -> Result<Vec<u8>> {
    const MODULES: &str = "floppa-dualboot/usr/lib/floppaos-installer/calamares-modules";
    let mut c = Cpio::default();
    c.file("hooks/archiso_pxe_common", 0o755, include_str!("../../overlay/live-hook.sh"));
    c.file("floppa-dualboot/etc/calamares/settings.conf", 0o644, &settings()?);
    c.file("floppa-dualboot/etc/calamares/modules/bootloader.conf", 0o644, &bootloader()?);
    c.file("floppa-dualboot/usr/lib/calamares/modules/bootloader/module.desc", 0o644, include_str!("../../overlay/bootloader-module.desc"));
    c.file("floppa-dualboot/etc/calamares/branding/floppaos/before-you-start.qml", 0o644,
        include_str!("../../overlay/before-you-start.qml"));
    c.file("floppa-dualboot/etc/calamares/branding/floppaos/show.qml", 0o644, &slideshow()?);
    c.file("floppa-dualboot/etc/xdg/autostart/floppaos-dualboot.desktop", 0o644, include_str!("../../overlay/autostart.desktop"));
    for (name, desc, main) in [
        ("floppaunpack", include_str!("../../../installer/calamares-modules/floppaunpack/module.desc"), include_str!("../../../installer/calamares-modules/floppaunpack/main.py")),
        ("floppadualboot", include_str!("../../overlay/floppadualboot/module.desc"), include_str!("../../overlay/floppadualboot/main.py")),
        ("floppalocalclock", include_str!("../../overlay/floppalocalclock/module.desc"), include_str!("../../overlay/floppalocalclock/main.py")),
    ] {
        c.file(&format!("{MODULES}/{name}/module.desc"), 0o644, desc);
        c.file(&format!("{MODULES}/{name}/main.py"), 0o755, main);
    }
    Ok(c.finish())
}

fn save(path: &Path, data: &[u8]) -> Result<()> {
    fs::create_dir_all(path.parent().context("no folder")?)?;
    let mut f = File::create(path).with_context(|| format!("write {}", path.display()))?;
    f.write_all(data)?;
    f.sync_all()?;
    Ok(())
}

/// Writes everything to `dest` (the installer partition), then reads the big system image back and checks it.
pub fn write(iso_path: &Path, dest: &Path, target: &Target, progress: &dyn Fn(f32)) -> Result<()> {
    let mut iso = Iso::open(iso_path)?;
    let entries = FILES.iter().map(|(from, _)| iso.find(from)).collect::<Result<Vec<_>>>()?;
    let total: u64 = entries.iter().map(|e| e.size as u64).sum();
    let mut done = 0u64;
    let mut buf = vec![0u8; 4 << 20];
    for ((_, to), entry) in FILES.iter().zip(&entries) {
        let path = dest.join(to);
        fs::create_dir_all(path.parent().context("no folder")?)?;
        let mut out = File::create(&path).with_context(|| format!("write {}", path.display()))?;
        let mut input = iso.reader(*entry)?;
        let mut size = 0u64;
        loop {
            let n = input.read(&mut buf)?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])?;
            size += n as u64;
            done += n as u64;
            progress(done as f32 / total as f32 * 0.7);
        }
        ensure!(size == entry.size as u64, "the ISO ends too early");
        out.sync_all()?;
    }
    save(&dest.join("arch/boot/x86_64/dualboot.img"), &overlay()?)?;
    save(&dest.join("loader/loader.conf"), b"timeout 3\ndefault floppaos.conf\neditor no\n")?;
    save(&dest.join("loader/entries/floppaos.conf"), boot_entry(target).as_bytes())?;

    let want = fs::read_to_string(dest.join("arch/x86_64/airootfs.sha512"))?;
    let want = want.split_whitespace().next().context("no checksum")?.to_ascii_lowercase();
    let path = dest.join("arch/x86_64/airootfs.sfs");
    let size = fs::metadata(&path)?.len();
    let mut f = File::open(&path)?;
    let mut hash = Sha512::new();
    let mut read = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        read += n as u64;
        progress(0.7 + read as f32 / size as f32 * 0.3);
    }
    let have: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    ensure!(have == want, "the copied FloppaOS files are damaged. Please try again");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installer_has_no_disk_page() {
        let s = settings().unwrap();
        assert!(!s.contains("- partition\n"));
        assert_eq!(s.matches("- floppadualboot\n").count(), 1);
        bootloader().unwrap();
    }

    #[test]
    fn overlay_is_aligned() {
        let o = overlay().unwrap();
        assert_eq!(o.len() % 512, 0);
        assert!(o.starts_with(b"070701"));
        assert!(!o.contains(&b'\r'));
    }
}
