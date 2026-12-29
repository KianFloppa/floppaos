// Fortnite mode: starts this same FloppaOS with a kernel that Epic's Easy Anti-Cheat v2 accepts.
// SPDX-License-Identifier: GPL-3.0-or-later
//
//     firmware -> shim (signed by Microsoft) -> GRUB (signed by Fedora) -> kernel (signed by Fedora) -> FloppaOS
//
// It becomes the first entry in the PC's start order and decides at every start:
// Secure Boot off: straight on to the normal FloppaOS start menu, as before. Secure Boot on: Fortnite mode.
// With an NVIDIA card it is Ubuntu's kernel, signed by Canonical, because only that comes with a signed NVIDIA driver
// (packages/floppaos-fortnite-nvidia; Ubuntu's own shim and GRUB with it, which looks for its menu in EFI/ubuntu).
// The normal kernel, its start menu and Windows are not touched. No key is added to the PC.
//
//   fortnite status            what is there and what is missing (JSON; any user). The page asks every 4 seconds while it is
//                              open, as fortnite-status, which is a link to this program
//   fortnite on                root: gets the package floppaos-fortnite (or -nvidia) and makes the start entry
//   fortnite update            root: the start files again (pacman hook)
//   fortnite next              root: start it at the next start, once
//   fortnite forget-key        root: asks to remove this PC's own Secure Boot key, prints the code for the blue screen
//   fortnite off               root: everything away again
mod json;
mod sys;
use json::quoted;
use std::fmt::Write as _;
use std::io::{Read, Write as _};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs};

const MARK: &str = "floppaos.fortnite=1";
const OPTIONS: &str = "lockdown=integrity sysctl.kernel.kexec_load_disabled=1 iommu.passthrough=0 intel_iommu=on selinux=0 apparmor=0 floppaos.fortnite=1";
const UBUNTU: &str = "EFI/ubuntu/grub.cfg"; // the one place where Ubuntu's signed GRUB looks for its menu
const NAME: &str = "FloppaOS Fortnite";
const FOLDER: &str = "EFI/FloppaOSFortnite";
// shim brings one itself: Fedora's owner is called "fedoraca"
const KNOWN_KEYS: [&str; 3] = ["Fedora Secure Boot CA", "fedoraca", "Canonical Ltd. Master Certificate Authority"];
const OWN_KEY: &str = "FloppaOS Secure Boot key";
const COMMON_NAME: &[u8] = b"\x06\x03\x55\x04\x03";
const X509: &[u8] = b"\xa1\x59\xc0\xa5\xe4\x94\xa7\x4a\x87\xb5\xab\x15\x5c\x2b\xf0\x72";

struct Pc(PathBuf);

impl Pc {
    fn text(&self, path: &str) -> String {
        fs::read(self.0.join(path)).map(|b| String::from_utf8_lossy(&b).trim().to_string()).unwrap_or_default()
    }
    fn file(&self, path: &str) -> bool { self.0.join(path).is_file() }
    /// A variable of the PC's firmware, without its 4 bytes of attributes
    fn variable(&self, name: &str) -> Vec<u8> {
        let start = format!("{name}-");
        fs::read_dir(self.0.join("sys/firmware/efi/efivars")).into_iter().flatten().flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(&start))
            .find_map(|e| fs::read(e.path()).ok()).map(|b| b.get(4..).unwrap_or_default().to_vec()).unwrap_or_default()
    }
    /// Maker and number of every graphics card
    fn cards(&self) -> Vec<(String, u32)> {
        fs::read_dir(self.0.join("sys/bus/pci/devices")).into_iter().flatten().flatten().filter_map(|e| {
            let of = |what: &str| self.text(&format!("sys/bus/pci/devices/{}/{what}", e.file_name().to_string_lossy()));
            of("class").starts_with("0x03").then(|| (of("vendor"), u32::from_str_radix(of("device").trim_start_matches("0x"), 16).unwrap_or(0)))
        }).collect()
    }
}

fn find(all: &[u8], what: &[u8], from: usize) -> Option<usize> {
    all.get(from..)?.windows(what.len()).position(|w| w == what).map(|i| i + from)
}

/// The owner's name in a certificate: the last "common name" before the public key (first the issuer's, then the owner's)
fn certificate_name(der: &[u8]) -> String {
    let (mut name, mut at) = (String::new(), 0);
    for _ in 0..2 {
        let Some(i) = find(der, COMMON_NAME, at) else { break };
        let Some(&size) = der.get(i + 6).filter(|_| matches!(der[i + 5], 0x0c | 0x13)) else { break };
        name = String::from_utf8_lossy(&der[i + 7..der.len().min(i + 7 + size as usize)]).into();
        at = i + 7;
    }
    name
}

/// Owners of the keys shim trusts (EFI_SIGNATURE_LIST: type, list size, header size, entry size, entries)
fn keys(mut data: &[u8]) -> Vec<String> {
    let mut out = vec![];
    while data.len() >= 28 {
        let number = |i: usize| u32::from_le_bytes(data[i..i + 4].try_into().unwrap()) as usize;
        let (size, head, entry) = (number(16), number(20), number(24));
        if size < 28 || size > data.len() || entry == 0 { break }
        if &data[..16] == X509 {
            out.extend(data.get(28usize.saturating_add(head)..size).unwrap_or_default().chunks(entry).map(|e| certificate_name(e.get(16..).unwrap_or_default())));
        }
        data = &data[size..];
    }
    out
}

/// What is there and what is missing, with the few answers that the rest needs as well
struct Status { json: String, uefi: bool, secure_boot: bool, nvidia: bool, old_card: bool, no_start: bool, installed: bool }

fn status(pc: &Pc) -> Status {
    let line = pc.text("proc/cmdline");
    let running = line.split_whitespace().any(|w| w == MARK);
    let enrolled = keys(&pc.variable("MokListRT"));
    let cards = pc.cards();
    let newest = cards.iter().filter(|c| c.0 == "0x10de").map(|c| c.1).max();
    let new = newest.is_some_and(|n| n >= 0x1e00);
    let db = pc.variable("db");
    let lockdown = pc.text("sys/kernel/security/lockdown");
    let on = |name: &str| pc.variable(name).first() == Some(&1);
    // in use, or (the normal kernel leaves Intel's off) at least switched on in the PC's settings
    let iommu = fs::read_dir(pc.0.join("sys/class/iommu")).is_ok_and(|mut d| d.next().is_some())
        || !running && ["DMAR", "IVRS"].iter().any(|t| pc.0.join("sys/firmware/acpi/tables").join(t).exists());
    let foreign: Vec<String> = enrolled.iter().filter(|k| !KNOWN_KEYS.iter().any(|n| k.starts_with(n)) && !k.starts_with(OWN_KEY)).map(|k| quoted(k)).collect();
    let (uefi, secure_boot, installed) = (pc.0.join("sys/firmware/efi").is_dir(), on("SecureBoot") && !on("SetupMode"), pc.file("usr/lib/floppaos-fortnite/vmlinuz"));
    let (nvidia, old_card) = (newest.is_some(), newest.is_some() && !new); // old: no current driver
    // Ubuntu's shim carries Microsoft's signature from 2011: this PC only knows the newer one
    let no_start = new && !db.is_empty() && find(&db, b"Microsoft Corporation UEFI CA 2011", 0).is_none();
    let answer: [(&str, String); 21] = [
        ("uefi", uefi.to_string()),
        ("secure_boot", secure_boot.to_string()),
        ("tpm", (pc.text("sys/class/tpm/tpm0/tpm_version_major") == "2").to_string()),
        ("iommu", iommu.to_string()),
        ("nvidia", nvidia.to_string()),
        ("old_card", old_card.to_string()),
        ("no_start", no_start.to_string()),
        ("amd", cards.iter().any(|c| c.0 == "0x1002").to_string()),
        ("own_key", enrolled.iter().any(|k| k.starts_with(OWN_KEY)).to_string()),
        ("other_keys", format!("[{}]", foreign.join(", "))),
        ("installed", installed.to_string()),
        ("on", pc.file("var/lib/floppaos-fortnite/on").to_string()),
        ("error", quoted(&pc.text("var/lib/floppaos-fortnite/error"))),
        ("own_set", pc.file("var/lib/floppaos-secureboot/MOK.crt").to_string()),
        ("own_code", quoted(&pc.text("var/lib/floppaos-secureboot/enroll-code"))),
        ("can_own", pc.file("usr/bin/floppaos-secureboot").to_string()),
        ("removing_key", pc.file("var/lib/floppaos-fortnite/code").to_string()),
        ("running", running.to_string()),
        ("lockdown", (lockdown.contains("[integrity]") || lockdown.contains("[confidentiality]")).to_string()),
        ("kexec_off", (pc.text("proc/sys/kernel/kexec_load_disabled") == "1").to_string()),
        ("bpf", pc.text("sys/kernel/security/lsm").split(',').any(|l| l == "bpf").to_string()),
    ];
    let json = format!("{{{}}}", answer.iter().map(|(k, v)| format!("\"{k}\": {v}")).collect::<Vec<_>>().join(", "));
    Status { json, uefi, secure_boot, nvidia, old_card, no_start, installed }
}

// ------------------------------------------------------------ root from here on

type Is<T> = Result<T, String>;
trait Said<T> { fn said(self, at: &Path) -> Is<T>; }
impl<T> Said<T> for std::io::Result<T> { fn said(self, at: &Path) -> Is<T> { self.map_err(|e| format!("{}: {e}", at.display())) } }

fn run(cmd: &[&str]) -> Is<String> {
    let o = Command::new(cmd[0]).args(&cmd[1..]).env("LC_ALL", "C").output().said(Path::new(cmd[0]))?;
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    if o.status.success() { return Ok(text(&o.stdout)) }
    let said = if o.stderr.is_empty() { text(&o.stdout) } else { text(&o.stderr) };
    Err(said.trim().lines().last().map_or(format!("{} did not work", cmd[0]), String::from))
}
fn read(f: &Path) -> Is<String> { fs::read_to_string(f).said(f) }
fn remove(f: &Path) -> Is<()> { match fs::remove_file(f) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e).said(f), _ => Ok(()) } }

fn esp() -> Is<PathBuf> {
    ["/boot/efi", "/efi", "/boot"].iter().find(|p| run(&["findmnt", "-n", "-o", "FSTYPE", "-M", p]).is_ok_and(|t| t.trim() == "vfat")).map(PathBuf::from)
        .ok_or("The start partition (EFI) was not found".into())
}

/// From FloppaOS's own start menu: (folder of the kernels as GRUB sees it, kernel options, processor firmware files)
fn normal_line(cfg: &str) -> Is<(String, String, Vec<String>)> {
    // what follows one of these words, when it is the first of the line
    fn behind<'a>(l: &'a str, words: [&str; 2]) -> Option<&'a str> {
        let l = l.trim_start_matches([' ', '\t']);
        let (word, rest) = l.split_at(l.find([' ', '\t'])?);
        words.contains(&word).then(|| rest.trim_start_matches([' ', '\t']))
    }
    let mut lines = cfg.lines();
    let (folder, line) = lines.by_ref().find_map(|l| {
        let l = behind(l, ["linux", "linuxefi"])?;
        let (kernel, options) = l.split_at(l.find([' ', '\t'])?);
        kernel.rfind("/vmlinuz").filter(|i| *i > 0).map(|i| (kernel[..i].to_string(), options.trim().to_string()))
    }).ok_or("The normal start menu could not be read")?;
    let firmware = lines.find_map(|l| behind(l, ["initrd", "initrdefi"])).unwrap_or("").split_whitespace().filter(|f| f.ends_with("-ucode.img")).map(String::from).collect();
    Ok((folder, line, firmware))
}

/// The normal options without those that contradict what the anti-cheat wants
fn options(normal: &str) -> String {
    const OUT: [&str; 10] = ["lockdown", "lsm", "security", "selinux", "apparmor", "iommu", "intel_iommu", "amd_iommu", "module.sig_enforce", "sysctl.kernel.kexec_load_disabled"];
    let ours = |w: &&str| { let name = w.split('=').next().unwrap_or(""); OUT.contains(&name) || name == "floppaos.fortnite" || w.starts_with("iommu.") };
    normal.split_whitespace().filter(|w| !ours(w)).chain([OPTIONS]).collect::<Vec<_>>().join(" ")
}

fn menu(uuid: &str, folder: &str, line: &str, firmware: &[String], version: &str, windows: &str) -> String {
    let mut m = format!(r#"# Made by FloppaOS (Fortnite mode). Changes are overwritten at the next update.
set efi=$root
if [ "$lockdown" != "y" ]; then
  # Secure Boot is off: the normal FloppaOS
  chainloader ($efi)/EFI/FloppaOS/grubx64.efi
  boot
fi
set timeout=3
set default=0
set menu_color_normal=light-gray/black
set menu_color_highlight=black/light-gray
menuentry "FloppaOS (Fortnite mode)" {{
  search --no-floppy --fs-uuid --set=root {uuid}
  echo "Starting FloppaOS ..."
  linux {folder}/floppaos-fortnite/vmlinuz-{version} {line}
  initrd {}{folder}/floppaos-fortnite/initramfs-{version}.img
}}"#, firmware.iter().map(|f| format!("{f} ")).collect::<String>());
    if !windows.is_empty() {
        let _ = write!(m, "\nmenuentry \"Windows\" {{\n  chainloader {windows}\n}}");
    }
    m + "\nmenuentry \"PC settings (UEFI)\" {\n  fwsetup\n}\n"
}

/// Never a half file: the start partition has no journal
fn put(data: &[u8], target: &Path) -> Is<()> {
    if fs::read(target).is_ok_and(|b| b == data) {
        return Ok(());
    }
    let mut new = target.as_os_str().to_owned();
    new.push(".new");
    let new = Path::new(&new);
    let mut f = fs::File::create(new).said(new)?;
    f.write_all(data).and_then(|()| f.sync_all()).said(new)?;
    fs::rename(new, target).said(target)
}
fn put_file(source: &Path, target: &Path) -> Is<()> { put(&fs::read(source).said(source)?, target) }

/// Where everything is: the kernel's package, its start files, and what was chosen
struct Mode { own: PathBuf, boot: PathBuf, shim: PathBuf, state: PathBuf, pc: Pc }

impl Mode {
    fn ubuntu(&self) -> bool { self.own.join("shimx64.efi").is_file() }

    fn update(&self) -> Is<()> {
        if !self.state.join("on").is_file() || !self.own.join("vmlinuz").is_file() {
            return Ok(());
        }
        let error = self.state.join("error");
        match self.build() {
            Ok(()) => remove(&error),
            Err(e) => { fs::write(&error, &e).said(&error)?; Err(e) }
        }
    }

    fn build(&self) -> Is<()> {
        let version = read(&self.own.join("version"))?.trim().to_string();
        let efi = esp()?;
        if !efi.join("EFI/FloppaOS/grubx64.efi").is_file() {
            return Err("FloppaOS's own start file was not found on the start partition".into());
        }
        let kinds = run(&["grub-probe", "--target=abstraction", "/boot"])?;
        if kinds.contains("luks") || kinds.contains("crypto") {
            return Err("Fortnite mode does not work with an encrypted drive yet".into());
        }
        let their_menu = efi.join(UBUNTU);
        if self.ubuntu() && their_menu.is_file() && !ours(&their_menu) {
            return Err("Ubuntu is installed on this PC too, and Fortnite mode for NVIDIA cards needs the same place on the start partition".into());
        }
        let (folder, normal, firmware) = normal_line(&read(Path::new("/boot/grub/grub.cfg"))?)?;
        if !self.boot.is_dir() {
            fs::DirBuilder::new().mode(0o700).create(&self.boot).said(&self.boot)?;
        }
        let image = self.boot.join(format!("initramfs-{version}.img"));
        let new = self.boot.join(format!("initramfs-{version}.img.new"));
        run(&["mkinitcpio", "-k", &version, "-g", &new.to_string_lossy(), "--nopost"])?;
        fs::rename(&new, &image).said(&image)?;
        put_file(&self.own.join("vmlinuz"), &self.boot.join(format!("vmlinuz-{version}")))?;
        let d = efi.join(FOLDER);
        fs::create_dir_all(&d).said(&d)?;
        let shim = if self.ubuntu() { &self.own } else { &self.shim };
        for (name, source) in [("shimx64.efi", shim), ("mmx64.efi", shim), ("grubx64.efi", &self.own)] {
            put_file(&source.join(name), &d.join(name))?;
        }
        let windows = if efi.join("EFI/Microsoft/Boot/bootmgfw.efi").is_file() { "($efi)/EFI/Microsoft/Boot/bootmgfw.efi" } else { "" };
        let uuid = run(&["grub-probe", "--target=fs_uuid", "/boot"])?;
        // the menu last: only now everything it names is there
        let menu = menu(uuid.trim(), &folder, &options(&normal), &firmware, &version, windows);
        put(menu.as_bytes(), &d.join("grub.cfg"))?;
        if self.ubuntu() {
            let at = their_menu.parent().unwrap_or(&efi);
            fs::create_dir_all(at).said(at)?;
            put(menu.as_bytes(), &their_menu)?;
        }
        for f in fs::read_dir(&self.boot).said(&self.boot)?.flatten().filter(|f| !f.file_name().to_string_lossy().contains(&version)) {
            remove(&f.path())?;
        }
        sys::sync_all();
        if entries().is_empty() { first(&efi) } else { Ok(()) }
    }

    fn on(&self) -> Is<()> {
        let s = status(&self.pc);
        if !s.uefi {
            return Err("This PC starts the old way (BIOS). Fortnite needs UEFI".into());
        }
        if s.old_card {
            return Err("NVIDIA's current driver does not support this card any more".into());
        }
        if s.no_start {
            return Err("This PC only starts systems with Microsoft's key from 2023. Ubuntu's signed start file does not have it yet".into());
        }
        let room = if s.nvidia { 4 } else { 2 };
        if sys::free(Path::new("/")).for_users < room << 30 {
            return Err(format!("Not enough space: {room} GB must be free"));
        }
        fs::create_dir_all(&self.state).said(&self.state)?;
        let on = self.state.join("on");
        fs::write(&on, "").said(&on)?;
        let r = self.get(&s);
        if r.is_err() && entries().is_empty() {
            remove(&on)?;
        }
        r
    }
    fn get(&self, s: &Status) -> Is<()> {
        if !s.installed {
            // a full update with it: Arch-based systems must not install on top of an outdated package list
            let package = if s.nvidia { "floppaos-fortnite-nvidia" } else { "floppaos-fortnite" };
            let r = Command::new("pacman").args(["-Syu", "--needed", "--noconfirm", "--noprogressbar", "--color", "never", package]).env("LC_ALL", "C").status().said(Path::new("pacman"))?;
            if !r.success() {
                return Err("pacman did not work".into());
            }
            let error = fs::read_to_string(self.state.join("error")).unwrap_or_default(); // its hook has already called "update"
            if !error.trim().is_empty() {
                return Err(error.trim().into());
            }
        }
        if s.installed || entries().is_empty() { self.update() } else { Ok(()) }
    }

    fn off(&self) -> Is<()> {
        if status(&self.pc).secure_boot {
            return Err("Turn Secure Boot off in the PC's settings first. With it on, only Fortnite mode starts".into());
        }
        for n in entries() {
            run(&["efibootmgr", "-q", "-b", &n, "-B"])?;
        }
        let efi = esp()?;
        let _ = fs::remove_dir_all(efi.join(FOLDER));
        let their_menu = efi.join(UBUNTU);
        if ours(&their_menu) {
            remove(&their_menu)?;
            let _ = fs::remove_dir(efi.join("EFI/ubuntu")); // stays when something else is in there
        }
        let _ = fs::remove_dir_all(&self.boot);
        let _ = fs::remove_dir_all(&self.state);
        let kernel = self.own.join("vmlinuz");
        if kernel.is_file() {
            run(&["pacman", "-Rn", "--noconfirm", run(&["pacman", "-Qqo", &kernel.to_string_lossy()])?.trim()])?;
        }
        Ok(())
    }

    fn next(&self) -> Is<()> {
        let all = entries();
        run(&["efibootmgr", "-q", "-n", all.first().ok_or("Fortnite mode is not set up")?]).map(|_| ())
    }

    fn forget_key(&self) -> Is<()> {
        let der = self.pc.0.join("var/lib/floppaos-secureboot/MOK.der");
        if !der.is_file() {
            return Err("This PC's own key was not found".into());
        }
        let mut b = [0; 4];
        let random = Path::new("/dev/urandom");
        fs::File::open(random).and_then(|mut f| f.read_exact(&mut b)).said(random)?;
        let code = (10_000_000 + u32::from_be_bytes(b) % 90_000_000).to_string();
        fs::create_dir_all(&self.state).said(&self.state)?;
        let hashed = self.state.join("hash");
        fs::write(&hashed, run(&["mokutil", &format!("--generate-hash={code}")])?).said(&hashed)?;
        let r = run(&["mokutil", "--delete", &der.to_string_lossy(), "--hash-file", &hashed.to_string_lossy()]);
        remove(&hashed)?;
        r?;
        let file = self.state.join("code");
        fs::write(&file, &code).said(&file)?;
        println!("{code}");
        Ok(())
    }
}

fn ours(f: &Path) -> bool { fs::read(f).is_ok_and(|b| find(&b[..b.len().min(200)], b"# Made by FloppaOS", 0).is_some()) }

/// The numbers of our entries in the PC's start order, from efibootmgr's list
fn numbers(list: &str) -> Vec<String> {
    list.lines().filter_map(|l| {
        let l = l.strip_prefix("Boot")?;
        let (n, rest) = l.split_at_checked(4).filter(|(n, _)| n.bytes().all(|b| b.is_ascii_hexdigit()))?;
        let rest = rest.strip_prefix('*').unwrap_or(rest).strip_prefix(' ')?.strip_prefix(NAME)?;
        (rest.is_empty() || rest.starts_with('\t') || rest.starts_with("  ")).then(|| n.to_string())
    }).collect()
}
fn entries() -> Vec<String> { run(&["efibootmgr"]).map(|t| numbers(&t)).unwrap_or_default() }

fn first(efi: &Path) -> Is<()> {
    let source = run(&["findmnt", "-n", "-o", "SOURCE", "-M", &efi.to_string_lossy()])?;
    let source = Path::new(source.trim());
    let node = fs::canonicalize(source).said(source)?;
    let part = Path::new("/sys/class/block").join(node.file_name().unwrap_or_default());
    let real = fs::canonicalize(&part).said(&part)?;
    let disk = format!("/dev/{}", real.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy());
    let number = read(&part.join("partition"))?;
    run(&["efibootmgr", "-q", "--create", "--disk", &disk, "--part", number.trim(), "--label", NAME, "--loader", &format!("\\{}\\shimx64.efi", FOLDER.replace('/', "\\"))]).map(|_| ())
}

fn main() -> ExitCode {
    let root = PathBuf::from(env::var_os("FLOPPAOS_ROOT").unwrap_or("/".into())); // tests
    let args: Vec<String> = env::args().collect();
    let what = match &args[..] { [me] if me.ends_with("-status") => "status", [_, what] => what, _ => "" };
    let m = Mode { own: root.join("usr/lib/floppaos-fortnite"), boot: root.join("boot/floppaos-fortnite"), shim: root.join("usr/share/floppaos-shim"), state: root.join("var/lib/floppaos-fortnite"), pc: Pc(root) };
    sys::files_like(0o022);
    let done = match what {
        "status" => { println!("{}", status(&m.pc).json); Ok(()) }
        "on" => m.on(), "off" => m.off(), "update" => m.update(), "next" => m.next(), "forget-key" => m.forget_key(),
        _ => Err("usage: fortnite status|on|update|next|forget-key|off".into()),
    };
    let Err(e) = done else { return ExitCode::SUCCESS };
    eprintln!("{e}");
    // a pacman hook that fails only worries people: the reason is kept for the window
    if what == "update" { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

#[cfg(test)]
mod tests {
    use super::*;
    const CFG: &str = "menuentry 'FloppaOS' {\n\tsearch --no-floppy --fs-uuid --set=root abc\n\tlinux\t/@/boot/vmlinuz-linux root=UUID=abc rw rootflags=subvol=@ quiet iommu=pt iommu.strict=1 amd_iommu=off lsm=yama amdgpu.ppfeaturemask=0xffffffff\n\tinitrd\t/@/boot/amd-ucode.img /@/boot/initramfs-linux.img\n}";
    #[test]
    fn the_normal_start() {
        let (folder, line, firmware) = normal_line(CFG).unwrap();
        assert_eq!((folder.as_str(), &firmware[..]), ("/@/boot", &["/@/boot/amd-ucode.img".to_string()][..]));
        let o = options(&line);
        assert_eq!(o, format!("root=UUID=abc rw rootflags=subvol=@ quiet amdgpu.ppfeaturemask=0xffffffff {OPTIONS}"));
        assert_eq!(options(&o), o);
        assert!(OPTIONS.ends_with(MARK) && normal_line("linux x").is_err() && normal_line("").is_err());
        let m = menu("abc", &folder, &o, &firmware, "7.3", "(x)/w");
        assert!(m.contains("  linux /@/boot/floppaos-fortnite/vmlinuz-7.3 root=UUID=abc rw") && m.contains("  initrd /@/boot/amd-ucode.img /@/boot/floppaos-fortnite/initramfs-7.3.img\n}\nmenuentry \"Windows\" {\n  chainloader (x)/w\n}\nmenuentry \"PC"));
        assert_eq!(m.matches('{').count(), m.matches('}').count());
        assert!(menu("abc", "/boot", "", &[], "7.3", "").contains("  initrd /boot/floppaos-fortnite/initramfs-7.3.img\n}\nmenuentry \"PC"));
        if let Ok(f) = env::var("MENU") { fs::write(f, m).unwrap() }
    }
    #[test]
    fn start_order() {
        assert_eq!(numbers("BootCurrent: 0001\nBootOrder: 0003,0001\nBoot0001* FloppaOS\tHD(1)\nBoot0003* FloppaOS Fortnite\tHD(1)\nBoot000A  FloppaOS Fortnite\nBoot0004 FloppaOS Fortnite  x\nBoot0005* FloppaOS Fortnite 2\tHD"), ["0003", "0004"]);
    }
}
