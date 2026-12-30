// FloppaOS in numbers: how much of the disk is the system, what is optional, what is yours. Only reads.
//   floppaos-numbers          opens the page in System Settings
//   floppaos-numbers --text   the numbers, which that page shows (JSON)
// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::{HashMap, HashSet};
use std::os::unix::{fs::MetadataExt, process::CommandExt};
use std::path::{Path, PathBuf};
use std::{env, fs, process::Command};
#[path = "json.rs"]
mod json;
use json::{list, quoted};

/// measured in a new installation on a virtual PC with 4 processor cores and 8 GB (dualboot/test/measure.sh, 0.5.0)
const FRESH: [(&str, &str); 4] = [("5.3 GB", "on the disk"), ("0.9 GB", "of memory at the desktop"), ("3.7 s", "from Linux starting to the login screen"), ("0 %", "processor use when idle")];
const SYSTEM: [&str; 3] = ["floppaos-", "plasma-", "linux"];
const OURS: [&str; 16] = ["floppaos-terminal", "floppaos-calculator", "floppaos-files", "floppaos-task-manager", "floppaos-shot", "floppaos-notepad", "floppaos-media", "floppaos-launcher", "floppaos-chat",
    "floppaos-streamchat", "floppaos-finals-data", "floppaos-epic", "floppaos-claude", "floppaos-cut", "floppaos-beats", "floppaos-studio"];
const NEEDED: [&str; 15] = ["kwin", "systemsettings", "pacman", "base", "sudo", "systemd", "grub", "bluedevil", "kscreen", "avahi",
    "polkit-kde-agent", "kdialog", "xdg-desktop-portal-kde", "networkmanager", ""];

struct Package { bytes: u64, wanted: bool, needs: Vec<String>, entry: bool }
type Set = HashSet<String>;

fn text(p: &Path) -> Option<String> { fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned()) }
/// "glibc>=2.40" is glibc
fn bare(n: &str) -> String { n.split(['<', '>', '=']).next().unwrap_or(n).into() }

/// The lines under %NAME% in pacman's file about a package
fn section<'a>(desc: &'a str, name: &str) -> Vec<&'a str> {
    let head = format!("%{name}%");
    desc.lines().skip_while(|l| *l != head).skip(1).take_while(|l| !l.is_empty()).collect()
}

/// Every installed package, and what a package stands in for
fn packages(root: &Path) -> (HashMap<String, Package>, HashMap<String, String>) {
    let (mut found, mut stands_in) = (HashMap::new(), HashMap::new());
    for e in fs::read_dir(root.join("var/lib/pacman/local")).into_iter().flatten().flatten() {
        let Some(desc) = text(&e.path().join("desc")) else { continue };
        let Some(name) = section(&desc, "NAME").first().map(|n| n.to_string()) else { continue };
        let one = |k: &str| section(&desc, k).first().copied().unwrap_or("0").to_string();
        for p in section(&desc, "PROVIDES") { stands_in.entry(bare(p)).or_insert_with(|| name.clone()); }
        let entry = text(&e.path().join("files")).is_some_and(|f| f.lines().any(|l| l.strip_prefix("usr/share/applications/").is_some_and(|l| l.len() > 8 && l.ends_with(".desktop"))));
        found.insert(name, Package { bytes: one("SIZE").parse().unwrap_or(0), wanted: one("REASON") == "0", needs: section(&desc, "DEPENDS").into_iter().map(bare).collect(), entry });
    }
    (found, stands_in)
}

/// The packages and everything they need
fn with_parts(roots: Set, found: &HashMap<String, Package>, stands_in: &HashMap<String, String>) -> Set {
    let (mut done, mut todo) = (Set::new(), roots.into_iter().collect::<Vec<_>>());
    while let Some(p) = todo.pop() {
        let known = if found.contains_key(&p) { Some(p) } else { stands_in.get(&p).cloned() };
        let Some(p) = known else { continue };
        if let Some(it) = found.get(&p) && !done.contains(&p) {
            todo.extend(it.needs.iter().cloned());
            done.insert(p);
        }
    }
    done
}

/// Packages that were not in the image: an installed FloppaOS starts with an empty pacman log
fn added_later(root: &Path) -> Set {
    let log = text(&root.join("var/log/pacman.log")).unwrap_or_default();
    let new: Set = log.split("[ALPM] installed ").skip(1).filter_map(|r| r.split_whitespace().next()).map(String::from).collect();
    if new.contains("filesystem") { Set::new() } else { new }   // FloppaOS put on another Linux: the log has everything
}

/// (system, optional, yours)
fn split(root: &Path, found: &HashMap<String, Package>, stands_in: &HashMap<String, String>) -> (Set, Set, Set) {
    let system_name = |p: &str| SYSTEM.iter().any(|s| p.starts_with(s));
    let ours = |p: &str| OURS.contains(&p);
    let wanted: Set = found.iter().filter(|(_, v)| v.wanted).map(|(n, _)| n.clone()).collect();
    let apps: Set = wanted.iter().filter(|p| ours(p) || found[*p].entry && !system_name(p) && !NEEDED.contains(&p.as_str())).cloned().collect();
    let brought: Set = text(&root.join("usr/share/floppaos/default-apps")).unwrap_or_default().split_whitespace().map(String::from).collect();
    let yours: Set = added_later(root).into_iter().filter(|p| wanted.contains(p) && !ours(p) && !system_name(p) && !brought.contains(p)).collect();
    let optional: Set = &apps - &yours;
    let system = with_parts(wanted.iter().filter(|p| !optional.contains(*p) && !yours.contains(*p)).cloned().collect(), found, stands_in);
    let optional = &with_parts(optional, found, stands_in) - &system;
    let yours = &(&with_parts(yours, found, stands_in) - &system) - &optional;
    let rest = found.keys().filter(|p| !optional.contains(*p) && !yours.contains(*p)).cloned().collect();   // leftovers nobody needs count as system
    (rest, optional, yours)
}

fn files_size(folder: &Path) -> u64 {
    fs::read_dir(folder).into_iter().flatten().flatten().map(|e| match e.metadata() {
        Ok(m) if m.is_dir() => files_size(&e.path()),
        Ok(m) => m.blocks() * 512,
        Err(_) => 0,
    }).sum()
}

unsafe extern "C" { fn statvfs(path: *const std::ffi::c_char, out: *mut [u64; 16]) -> i32; }
/// (used, free) bytes of the drive under a folder
fn room(p: &Path) -> Option<(u64, u64)> {
    let name = std::ffi::CString::new(p.to_str()?).ok()?;
    let mut s = [0u64; 16];   // bsize, frsize, blocks, bfree, bavail ...: 112 bytes on 64 bit
    (unsafe { statvfs(name.as_ptr(), &mut s) } == 0).then(|| ((s[2] - s[3]) * s[1], s[4] * s[1]))
}
/// The partition with FloppaOS, plus a separate one for the personal files
fn disk(root: &Path) -> (u64, u64) {
    let whole = root == Path::new("/");
    let (mut seen, mut sum) = (HashSet::new(), (0, 0));
    for p in [root.to_path_buf(), root.join("home")] {
        let Ok(m) = fs::metadata(&p) else { continue };
        if !seen.insert(m.dev()) || !whole && p != root { continue }
        if let Some((used, free)) = room(&p) { sum = (sum.0 + used, sum.1 + free) }
    }
    sum
}

/// "1min 2.5s" in seconds
fn seconds(t: &str) -> f64 {
    t.split_whitespace().filter_map(|w| {
        let (n, by) = if let Some(n) = w.strip_suffix("min") { (n, 60.0) } else if let Some(n) = w.strip_suffix("ms") { (n, 0.001) } else { (w.strip_suffix('s')?, 1.0) };
        Some(n.parse::<f64>().ok()? * by)
    }).sum()
}
/// From Linux to the login screen, out of "Startup finished in 9.1s (firmware) + 1.2s (kernel) + 2.3s (initrd) + 3.4s (userspace) = 16.0s"
fn start(t: &str) -> Option<f64> {
    let line = t.lines().find(|l| l.contains("(userspace)"))?.split(" = ").next()?;
    let part = |what: &str| line.split(" + ").find_map(|p| p.trim().strip_suffix(what)).map(seconds);
    Some(part("(kernel)")? + part("(initrd)").unwrap_or(0.0) + part("(userspace)")?)
}
/// [(number, what)] of this PC at this moment
fn now() -> Vec<(String, &'static str)> {
    let mut out = vec![];
    let mem = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let kb = |k: &str| mem.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(':')?.split_whitespace().next()?.parse::<u64>().ok());
    if let (Some(all), Some(left)) = (kb("MemTotal"), kb("MemAvailable")) { out.push((format!("{:.1} GB", (all - left) as f64 / 1048576.0), "of memory in use, your open apps included")) }
    let said = Command::new("timeout").args(["10", "systemd-analyze", "time"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    if let Some(s) = start(&said) { out.push((format!("{s:.1} s"), "from Linux starting to the login screen, last time")) }
    out
}

fn measure(root: &Path) -> String {
    let (found, stands_in) = packages(root);
    let (system, optional, own) = split(root, &found, &stands_in);
    let sum = |s: &Set| s.iter().map(|p| found[p].bytes).sum::<u64>();
    let (s, o, y) = (sum(&system), sum(&optional), sum(&own));
    let (used, free) = disk(root);
    let (cache, logs) = (files_size(&root.join("var/cache/pacman/pkg")), files_size(&root.join("var/log")));
    let rest = used.saturating_sub(s + o + y + cache + logs);
    let pairs = |l: Vec<(String, &str)>| list(l.into_iter().map(|(a, b)| format!("[{}, {}]", quoted(&a), quoted(b))));
    format!("{{\"system\": {}, \"optional\": {o}, \"own\": {}, \"cache\": {cache}, \"free\": {free}, \"used\": {used}, \"packages\": {}, \"optional_apps\": {}, \"fresh\": {}, \"now\": {}}}",
        s + logs, y + rest, found.len(), optional.len(), pairs(FRESH.iter().map(|(a, b)| (a.to_string(), *b)).collect()), pairs(now()))
}

fn main() {
    if env::args().skip(1).eq(["--text"]) {
        println!("{}", measure(&env::var_os("FLOPPAOS_NUMBERS_ROOT").map_or_else(|| PathBuf::from("/"), PathBuf::from)));
    } else {
        eprintln!("{}", Command::new("systemsettings").arg("kcm_floppaos_numbers").exec());   // only comes back when that is missing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn times() {
        let t = "Startup finished in 9.1s (firmware) + 5.2s (loader) + 800ms (kernel) + 2.3s (initrd) + 1min 3.4s (userspace) = 1min 20s\ngraphical.target reached after 3s in userspace.\n";
        assert!((start(t).unwrap() - 66.5).abs() < 1e-6);
        assert!((start("Startup finished in 1.5s (kernel) + 2s (userspace) = 3.5s").unwrap() - 3.5).abs() < 1e-6);
        assert_eq!(start("Bootup is not yet finished"), None);
    }
    #[test]
    fn pacmans_files() {
        let d = "%NAME%\nfoo\n\n%DEPENDS%\nglibc>=2.40\nbar\n\n%SIZE%\n12\n";
        assert_eq!(section(d, "DEPENDS"), ["glibc>=2.40", "bar"]);
        assert_eq!((bare("glibc>=2.40").as_str(), bare("libx.so=6-64").as_str()), ("glibc", "libx.so"));
    }
}
