// FloppaOS PC check: what works on this PC, as one text file to send along with a problem report. SPDX-License-Identifier: GPL-3.0-or-later
//! Read-only: it changes nothing on the PC. It leaves out serial numbers, network addresses, disk IDs and user files.
//!   floppaos-pc-check            writes ~/floppaos-pc-check.txt and opens it
//!   floppaos-pc-check --print    prints the report instead
//! Every program it asks runs at the same time as the others: it takes as long as the slowest one, not as long as all together.
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use std::{env, fs};

const VERSION: &str = "0.2";
const OK: char = '✔';
const NO: char = '✘';
const INFO: char = '•';

// ---- what never gets into the report

/// No colour codes, no network hardware addresses, no disk or partition IDs
fn clean(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let hex = |i: usize| c.get(i).is_some_and(char::is_ascii_hexdigit);
    let word = |i: Option<usize>| i.and_then(|i| c.get(i)).is_some_and(|c| c.is_alphanumeric() || *c == '_');
    let mac = |i: usize| (0..6).all(|n| hex(i + n * 3) && hex(i + n * 3 + 1) && (n == 5 || matches!(c.get(i + n * 3 + 2), Some(':' | '-'))));
    let id = |i: usize| (0..36).all(|n| if matches!(n, 8 | 13 | 18 | 23) { c.get(i + n) == Some(&'-') } else { hex(i + n) });
    let (mut out, mut i) = (String::with_capacity(t.len()), 0);
    while i < c.len() {
        if c[i] == '\x1b' && c.get(i + 1) == Some(&'[') {
            let mut e = i + 2;
            while c.get(e).is_some_and(|c| c.is_ascii_digit() || matches!(c, ';' | '?')) { e += 1 }
            if c.get(e).is_some_and(char::is_ascii_alphabetic) { i = e + 1; continue }
        }
        if !word(i.checked_sub(1)) {
            if id(i) && !word(Some(i + 36)) { out += "(id)"; i += 36; continue }
            if mac(i) && !word(Some(i + 17)) { out += "xx:xx:xx:xx:xx:xx"; i += 17; continue }
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

// ---- asking

fn there(p: &str) -> bool { if p.contains('/') { Path::new(p).exists() } else { env::var_os("PATH").is_some_and(|d| env::split_paths(&d).any(|d| d.join(p).is_file())) } }
fn once(args: &[&str], secs: u64) -> Option<String> {
    let mut p = Command::new(args[0]).args(&args[1..]).env("LC_ALL", "C.UTF-8").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut from = p.stdout.take()?;
    let (tell, told) = mpsc::channel();
    thread::spawn(move || { let mut b = vec![]; let _ = from.read_to_end(&mut b); let _ = tell.send(b); });
    let Ok(b) = told.recv_timeout(Duration::from_secs(secs)) else { let _ = p.kill(); let _ = p.wait(); return None };
    // it said everything; one that still does not end is not waited for
    let end = Instant::now() + Duration::from_secs(2);
    let well = loop {
        match p.try_wait().ok()? { Some(s) => break s.success(), None if Instant::now() > end => { let _ = p.kill(); let _ = p.wait(); break false } None => thread::sleep(Duration::from_millis(5)) }
    };
    let t = String::from_utf8_lossy(&b).into_owned();
    (well && !t.trim().is_empty()).then(|| clean(&t))
}
/// What a program says, nothing when it is missing, fails or hangs
fn ask(args: &[&str], secs: u64) -> String { if there(args[0]) { once(args, secs).unwrap_or_default() } else { String::new() } }
/// The same, once more with sudo that asks no password (works on the live system, elsewhere it fails quietly)
fn ask_root(args: &[&str], secs: u64) -> String { let t = ask(args, secs); if t.is_empty() && there(args[0]) { ask(&[&["sudo", "-n"], args].concat(), secs) } else { t } }
fn read(p: impl AsRef<Path>) -> String { fs::read(p).map(|b| String::from_utf8_lossy(&b).trim().to_string()).unwrap_or_default() }
/// Names in a folder that begin like this, in order
fn names(dir: &str, begin: &str) -> Vec<String> {
    let mut l: Vec<String> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with(begin)).collect();
    l.sort();
    l
}

// ---- understanding

/// lspci -nnk: device line and the kernel driver in use
fn pci(t: &str) -> Vec<(String, String)> {
    let mut l: Vec<(String, String)> = vec![];
    for line in t.lines() {
        if line.starts_with(|c: char| !c.is_whitespace()) { l.push((line.trim().into(), String::new())) }
        else if let (Some(b), Some((_, d))) = (l.last_mut(), line.split_once("Kernel driver in use:")) { b.1 = d.trim().into() }
    }
    l
}
/// "03:00.0 VGA compatible controller [0300]: AMD ... [1002:7590] (rev c0)" becomes "AMD ... [1002:7590]"
fn pci_name(l: &str) -> &str {
    let n = l.split_once(": ").map_or(l, |x| x.1);
    n.rsplit_once(" (rev ").filter(|(_, r)| r.strip_suffix(')').is_some_and(|r| r.bytes().all(|b| b.is_ascii_hexdigit()))).map_or(n, |x| x.0.trim_end())
}
fn or<'a>(t: &'a str, no: &'a str) -> &'a str { if t.is_empty() { no } else { t } }
fn chips(l: &[(&str, &str)]) -> String { l.iter().map(|(n, d)| format!("{n} (driver {})", or(d, "none"))).collect::<Vec<_>>().join(", ") }

/// kscreen-doctor -o: of every screen the mode of now, the highest rate at that size, VRR and HDR
fn screens(t: &str) -> Vec<(String, String)> {
    let mut found = vec![];
    for block in t.split("Output: ").skip(1) {
        let w: Vec<&str> = block.split_whitespace().collect();
        if !w.contains(&"connected") { continue }
        // "1:2560x1440@164.96*!"
        let modes: Vec<(&str, f64, bool)> = w.iter().filter_map(|m| {
            let (n, m) = m.split_once(':')?;
            let (size, hz) = m.split_once('@')?;
            let end = hz.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(hz.len());
            (n.parse::<u32>().is_ok() && size.contains('x')).then_some((size, hz[..end].parse().ok()?, hz[end..].contains('*')))
        }).collect();
        let mut bits = vec![];
        if let Some((size, hz, _)) = modes.iter().find(|m| m.2) {
            let best = modes.iter().filter(|m| m.0 == *size).map(|m| m.1).fold(0.0, f64::max);
            bits.push(format!("{size} at {hz:.0} Hz now (up to {best:.0} Hz)"));
        }
        for (key, name) in [("Vrr:", "VRR"), ("HDR:", "HDR")] {
            if let Some(v) = w.iter().position(|x| *x == key).and_then(|i| w.get(i + 1)) { bits.push(format!("{name}: {v}")) }
        }
        if w[..w.len().min(5)].contains(&"disabled") { bits.push("switched off".into()) }
        found.push((w.get(1).unwrap_or(&"?").to_string(), if bits.is_empty() { "connected".into() } else { bits.join(", ") }));
    }
    found
}

fn secure_boot(mokutil: &str) -> &'static str {
    let t = mokutil.to_lowercase();
    if t.contains("enabled") { return "on" }
    if t.contains("disabled") { return "off" }
    let dir = Path::new("/sys/firmware/efi/efivars");
    match fs::read(dir.join("SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c")) {
        Ok(b) => if b.last() == Some(&1) { "on" } else { "off" },
        // the firmware has no setting for it at all
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && dir.is_dir() => "off",
        Err(_) => "unknown",
    }
}

fn os_name(t: &str) -> String { t.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map_or("Linux".into(), |n| n.trim_matches('"').into()) }

fn report() -> String {
    // all at once
    let mut l: Vec<thread::JoinHandle<String>> = vec![];
    macro_rules! later { ($e:expr) => {{ l.push(thread::spawn(move || $e)); l.len() - 1 }} }
    let lspci = later!(ask(&["lspci", "-nnk"], 20));
    let vulkan = later!(ask(&["vulkaninfo", "--summary"], 30));
    let doctor = later!(ask(&["kscreen-doctor", "-o"], 90));
    let mok = later!(ask(&["mokutil", "--sb-state"], 20));
    let mesa = later!(ask(&["pacman", "-Q", "mesa"], 20));
    let card = later!(ask(&["/usr/lib/floppaos/nvidia-driver", "--card"], 20));
    let sinks = later!(ask(&["pactl", "list", "short", "sinks"], 20));
    let nets = later!(ask(&["nmcli", "-t", "-f", "DEVICE,TYPE,STATE", "device"], 20));
    let kernel = later!(ask_root(&["journalctl", "-k", "-b", "-p", "err", "--no-pager", "-q", "-o", "cat"], 20));
    let sound = later!(ask(&["wpctl", "status"], 20));
    let radio = later!(ask(&["rfkill", "list"], 20));
    let usb = later!(ask(&["lsusb"], 20));
    let disks = later!(ask(&["lsblk", "-o", "NAME,SIZE,TYPE,FSTYPE,PARTTYPENAME,MOUNTPOINTS"], 20));
    let smi = later!(ask(&["nvidia-smi"], 20));
    let date = later!(ask(&["date", "+%Y-%m-%d %H:%M"], 5));
    let said: Vec<String> = l.into_iter().map(|t| t.join().unwrap_or_default()).collect();

    let (mut sum, mut more): (Vec<(char, String)>, String) = (vec![], String::new());
    let live = Path::new("/run/archiso").exists();
    sum.push((INFO, format!("{}{}, kernel {}, {}", os_name(&read("/etc/os-release")), if live { " (live from USB)" } else { "" }, read("/proc/sys/kernel/osrelease"), or(said[mesa].trim(), "?"))));
    sum.push((INFO, if Path::new("/sys/firmware/efi").exists() { format!("Started with UEFI, Secure Boot {}", secure_boot(&said[mok])) } else { "Started without UEFI (legacy BIOS)".into() }));
    let dmi = |a: &str, b: &str| [a, b].iter().map(|n| read(format!("/sys/class/dmi/id/{n}"))).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
    let info = read("/proc/cpuinfo");
    let cpu = info.lines().find(|l| l.starts_with("model name")).and_then(|l| l.split_once(':')).map_or("?", |x| x.1.trim());
    let mem: f64 = read("/proc/meminfo").lines().find_map(|l| l.strip_prefix("MemTotal:")?.split_whitespace().next()?.parse().ok()).unwrap_or(0.0);
    sum.push((INFO, format!("{cpu}, {} threads, {:.0} GB memory; mainboard {}, firmware {}", info.lines().filter(|l| l.starts_with("processor")).count(), mem / 1048576.0, or(&dmi("board_vendor", "board_name"), "?"), or(&dmi("bios_version", "bios_date"), "?"))));

    // Graphics: the kernel driver and Vulkan (what games use)
    let all = pci(&said[lspci]);
    let gpus: Vec<_> = all.iter().filter(|b| ["[0300]", "[0302]", "[0380]"].iter().any(|k| b.0.contains(k))).collect();
    for (l, d) in &gpus { sum.push((if d.is_empty() { NO } else { OK }, format!("Graphics {}: {}", pci_name(l), if d.is_empty() { "no driver in use".into() } else { format!("driver {d}") }))) }
    if gpus.is_empty() { sum.push((NO, "No graphics card found".into())) }
    let real: Vec<&str> = said[vulkan].lines().filter_map(|l| l.trim().strip_prefix("deviceName")?.trim_start().strip_prefix('=')).map(str::trim).filter(|n| !n.contains("llvmpipe")).collect();
    let nvidia = said[card].trim();
    if live && real.is_empty() && nvidia.starts_with("new") { sum.push((OK, "NVIDIA card: the installer puts its driver on the PC. The USB stick itself runs without it, so the picture is slower here".into())) }
    else if nvidia.starts_with("old") { sum.push((NO, "NVIDIA card older than GTX 16: the desktop works, but games will not run well".into())) }
    else { sum.push((if real.is_empty() { NO } else { OK }, format!("Vulkan (games): {}", or(&real.join(", "), "no graphics card driver, only software")))) }

    let shown = screens(&said[doctor]);
    for (n, t) in &shown { sum.push((INFO, format!("Screen {n}: {t}"))) }
    if shown.is_empty() { sum.push((INFO, "Screens: could not read (start this from the desktop)".into())) }

    let outs: Vec<&str> = said[sinks].lines().filter_map(|l| l.split('\t').nth(1)).filter(|s| !s.contains("auto_null") && !s.to_lowercase().contains("dummy")).collect();
    sum.push(if outs.is_empty() { (NO, "No sound output found".into()) } else { (OK, format!("Sound outputs: {} ({})", outs.len(), outs.join(", ").chars().take(200).collect::<String>())) });

    let nets: Vec<Vec<&str>> = said[nets].lines().map(|l| l.split(':').collect()).collect();
    let kind = |k: &str| nets.iter().filter(|n| n.len() >= 3 && n[1] == k).map(|n| format!("{} {}", n[0], n[2])).collect::<Vec<_>>().join(", ");
    let wifi: Vec<(&str, &str)> = all.iter().filter(|b| b.0.contains("[0280]")).map(|(l, d)| (pci_name(l), d.as_str())).collect();
    let on = kind("wifi");
    sum.push(if !on.is_empty() { (OK, format!("Wi-Fi: {on}{}", if wifi.is_empty() { String::new() } else { format!("; chip {}", chips(&wifi)) })) }
        else if !wifi.is_empty() { (NO, format!("Wi-Fi: chip found but no Wi-Fi device: {}", chips(&wifi))) } else { (INFO, "Wi-Fi: none found".into()) });
    let cable = kind("ethernet");
    if !cable.is_empty() { sum.push((INFO, format!("Cable network: {cable}"))) }

    let hci: Vec<String> = names("/sys/class/bluetooth", "hci").into_iter().map(|h| {
        let d = fs::canonicalize(format!("/sys/class/bluetooth/{h}/device/driver")).ok().and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).unwrap_or("none".into());
        format!("{h} (driver {d})")
    }).collect();
    sum.push((if hci.is_empty() { INFO } else { OK }, format!("Bluetooth: {}", or(&hci.join(", "), "none found"))));
    let pads: Vec<String> = names("/sys/class/input", "js").iter().map(|p| clean(&read(format!("/sys/class/input/{p}/device/name")))).collect();
    sum.push((INFO, format!("Game controllers: {}", or(&pads.join(", "), "none plugged in"))));

    let errs: Vec<&str> = said[kernel].lines().filter(|l| !l.trim().is_empty()).collect();
    let about = errs.iter().filter(|e| ["amdgpu", "NVRM", "nvidia"].iter().any(|w| e.contains(w)) || e.to_lowercase().contains("drm")).count();
    sum.push((if about > 0 { NO } else { INFO }, format!("Kernel errors since start: {}{}", errs.len(), if about > 0 { format!(", {about} about graphics") } else { String::new() })));

    let mut section = |title: &str, body: &str| more += &format!("\n== {title}\n{}\n", or(body.trim_end(), "(nothing found)"));
    let with_driver = |l: &mut dyn Iterator<Item = &(String, String)>| l.map(|(l, d)| format!("{l}\n    driver: {}", or(d, "none"))).collect::<Vec<_>>().join("\n");
    section("Graphics (lspci)", &with_driver(&mut gpus.into_iter()));
    section("Vulkan", &said[vulkan].lines().map(str::trim).filter(|l| ["deviceName", "driverName", "driverInfo", "apiVersion", "conformanceVersion"].iter().any(|k| l.contains(k))).collect::<Vec<_>>().join("\n"));
    if !matches!(nvidia, "" | "none") { section("NVIDIA", &format!("card: {nvidia}\nnote: {}\n{}", or(&read("/var/lib/floppaos/nvidia"), "none"), said[smi])) }
    section("Screens (kscreen-doctor)", &shown.iter().map(|(n, t)| format!("{n}: {t}")).collect::<Vec<_>>().join("\n"));
    section("Sound (wpctl status)", &said[sound]);
    section("Network devices (nmcli)", &nets.iter().map(|n| n.join(":")).collect::<Vec<_>>().join("\n"));
    section("Network chips (lspci)", &with_driver(&mut all.iter().filter(|b| b.0.contains("[02"))));
    section("Radio switches (rfkill)", &said[radio]);
    section("USB devices (lsusb)", &said[usb]);
    section("Game controllers", &pads.join("\n"));
    section("Sleep modes (/sys/power/mem_sleep)", &read("/sys/power/mem_sleep"));
    section("Disks (lsblk)", &said[disks]);
    section("Kernel errors since start (last 40)", &errs[errs.len().saturating_sub(40)..].join("\n"));
    section("All PCI devices", &all.iter().map(|b| b.0.as_str()).collect::<Vec<_>>().join("\n"));

    let head = format!("FloppaOS PC check {VERSION}, {}\nRead-only: nothing on this PC was changed. No serial numbers or network addresses are in this file.\n\n", said[date].trim());
    head + &sum.iter().map(|(s, t)| format!("{s}  {t}\n")).collect::<String>() + &more
}

fn main() {
    if env::args().any(|a| a == "--print") {
        let _ = std::io::stdout().write_all(report().as_bytes());
        return;
    }
    // zombies do not matter: this program ends right after
    let start = |a: &[&str]| { let _ = Command::new(a[0]).args(&a[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn(); };
    let desktop = ["WAYLAND_DISPLAY", "DISPLAY"].iter().any(|v| env::var_os(v).is_some_and(|v| !v.is_empty()));
    if desktop { start(&["notify-send", "--app-name=FloppaOS PC check", "--icon=floppaos", "--expire-time=4000", "FloppaOS PC check", "Checking this PC..."]) }
    let out = PathBuf::from(env::var_os("HOME").unwrap_or_default()).join("floppaos-pc-check.txt");
    if let Err(e) = fs::write(&out, report()) { eprintln!("{}: {e}", out.display()); std::process::exit(1) }
    println!("Written: {}", out.display());
    if desktop { start(&["xdg-open", &out.to_string_lossy()]) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nothing_private() {
        assert_eq!(clean("\x1b[0;32mwlan0\x1b[0m AA:bb:0c:11:22:33 x, a1-b2-c3-d4-e5-f6."), "wlan0 xx:xx:xx:xx:xx:xx x, xx:xx:xx:xx:xx:xx.");
        assert_eq!(clean("/run/media/12345678-90ab-cdef-1234-567890ABCDEF ü"), "/run/media/(id) ü");
        // no address: a time, a PCI place, a longer number, a word around it
        for t in ["12:34:56", "0000:03:00.0", "[1002:7590]", "11:22:33:44:55:667", "x11:22:33:44:55:66", "\x1b[", "\x1b"] { assert_eq!(clean(t), t) }
    }
    #[test]
    fn devices() {
        let l = pci("03:00.0 VGA compatible controller [0300]: AMD/ATI Navi 44 [1002:7590] (rev c0)\n\tSubsystem: x\n\tKernel driver in use: amdgpu\n05:00.0 Network controller [0280]: MediaTek (x) [14c3:0616]\n");
        assert_eq!((l.len(), l[0].1.as_str(), l[1].1.as_str(), pci_name(&l[0].0), pci_name(&l[1].0)), (2, "amdgpu", "", "AMD/ATI Navi 44 [1002:7590]", "MediaTek (x) [14c3:0616]"));
        assert_eq!((os_name("A=1\nPRETTY_NAME=\"FloppaOS\"\n"), os_name("")), ("FloppaOS".into(), "Linux".into()));
    }
    #[test]
    fn monitors() {
        let t = "Output: 1 DP-1 uuid-x enabled connected priority 1 DisplayPort replication source:0 Modes: 1:2560x1440@59.95! 2:2560x1440@164.96* 3:1920x1080@240.00 Geometry: 0,0 Vrr: Automatic HDR: disabled\nOutput: 2 HDMI-A-1 y disabled connected Modes: 1:1920x1080@60.00\nOutput: 3 DP-2 z disabled disconnected\n";
        assert_eq!(screens(t), [("DP-1".into(), "2560x1440 at 165 Hz now (up to 165 Hz), VRR: Automatic, HDR: disabled".into()), ("HDMI-A-1".into(), "switched off".into())]);
        assert!(screens("").is_empty());
    }
    #[test]
    fn programs() {
        assert_eq!((ask(&["does-not-exist-x"], 1), ask(&["false"], 1), ask(&["echo", "a"], 5)), (String::new(), String::new(), "a\n".into()));
        let t = Instant::now();
        assert!(ask(&["sleep", "30"], 1).is_empty() && t.elapsed().as_secs() < 4);
    }
}
