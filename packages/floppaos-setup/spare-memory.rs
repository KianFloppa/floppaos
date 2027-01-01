// Spare room on the drive for when the memory is full. SPDX-License-Identifier: GPL-3.0-or-later
// FloppaOS only had compressed memory (zram). When that was full as well, Linux ended the biggest program: the game.
//   spare-memory start   makes the file once and switches it on (floppaos-spare-memory.service, at every start)
//   spare-memory stop    switches it off and deletes it. "touch /etc/floppaos/no-spare-memory" before: it does not come back
// It has a lower priority than zram, so the drive is only used when that is full. Not where there is a swap partition or file already,
// not on a drive with little room, and not with so much memory that nobody needs it.
use std::path::Path;
use std::process::{Command, exit};
use std::{fs, os::unix::fs::PermissionsExt};

const DIR: &str = "/var/lib/floppaos/spare";
const FILE: &str = "/var/lib/floppaos/spare/memory";
const GB: u64 = 1 << 30;

fn run(line: &[&str]) -> bool {
    Command::new(line[0]).args(&line[1..]).status().is_ok_and(|s| s.success())
}
fn out(line: &[&str]) -> String {
    Command::new(line[0]).args(&line[1..]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

/// How big it should be, in bytes. None: not needed or no room
fn size(memory: u64, free: u64) -> Option<u64> {
    if memory > 40 * GB { return None }
    let want = 8 * GB;
    // the drive must not get full by it
    (free > want + 30 * GB).then_some(want)
}
/// Is there swap on a drive that somebody else made?
fn other(swaps: &str) -> bool {
    swaps.lines().skip(1).filter_map(|l| l.split_whitespace().next()).any(|p| !p.starts_with("/dev/zram") && p != FILE)
}

fn make(bytes: u64, kind: &str) -> bool {
    let size = bytes.to_string();
    if kind == "btrfs" {
        // a part of its own: a snapshot of the system can't have an active swap file in it
        return (Path::new(DIR).exists() || run(&["btrfs", "-q", "subvolume", "create", DIR])) && run(&["btrfs", "-q", "filesystem", "mkswapfile", "--size", &size, FILE]);
    }
    fs::create_dir_all(DIR).is_ok() && run(&["fallocate", "-l", &size, FILE]) && fs::set_permissions(FILE, fs::Permissions::from_mode(0o600)).is_ok() && run(&["mkswap", "-q", FILE])
}
fn remove(kind: &str) {
    let _ = fs::remove_file(FILE);
    if kind == "btrfs" { let _ = run(&["btrfs", "-q", "subvolume", "delete", DIR]); } else { let _ = fs::remove_dir(DIR); }
}

/// Arch's kernel packs memory once more on its own (zswap) before it reaches ours (zram): the same page was packed, unpacked and packed again,
/// just when the memory is full. Off where zram is used; a PC with only a drive for this keeps it
fn pack_once(swaps: &str) {
    let zswap = "/sys/module/zswap/parameters/enabled";
    if swaps.contains("/dev/zram") && fs::read_to_string(zswap).is_ok_and(|t| t.trim() == "Y") {
        match fs::write(zswap, "N") { Ok(()) => println!("memory is packed once, not twice"), Err(e) => eprintln!("{zswap}: {e}") }
    }
}

fn main() {
    let swaps = fs::read_to_string("/proc/swaps").unwrap_or_default();
    let on = swaps.lines().any(|l| l.starts_with(FILE));
    let kind = out(&["stat", "-f", "-c", "%T", "/var/lib/floppaos"]);
    match std::env::args().nth(1).as_deref() {
        Some("start") => {
            pack_once(&swaps);
            if on { return }
            if other(&swaps) { println!("there is swap already"); return }
            if !Path::new(FILE).exists() {
                let memory = fs::read_to_string("/proc/meminfo").unwrap_or_default().split_whitespace().nth(1).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) * 1024;
                let free = out(&["df", "-B1", "--output=avail", "/var/lib/floppaos"]).lines().last().and_then(|n| n.trim().parse().ok()).unwrap_or(0);
                let (true, Some(bytes)) = (["btrfs", "ext2/ext3", "ext4", "xfs"].contains(&kind.as_str()), size(memory, free)) else { println!("not needed, or no room for it"); return };
                if !make(bytes, &kind) { remove(&kind); eprintln!("the file could not be made"); exit(1) }
            }
            if !run(&["swapon", "-p", "10", FILE]) { remove(&kind); eprintln!("it could not be switched on"); exit(1) }
        }
        Some("stop") => { if !on || run(&["swapoff", FILE]) { remove(&kind) } else { exit(1) } }
        _ => { eprintln!("spare-memory start | stop"); exit(2) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_where_it_helps() {
        assert_eq!(size(16 * GB, 200 * GB), Some(8 * GB));
        assert_eq!(size(16 * GB, 35 * GB), None);
        assert_eq!(size(64 * GB, 900 * GB), None);
        let head = "Filename Type Size Used Priority\n";
        assert!(!other(&format!("{head}/dev/zram0 partition 8 0 100\n{FILE} file 8 0 10\n")));
        assert!(other(&format!("{head}/dev/nvme0n1p3 partition 8 0 -2\n")));
    }
}
