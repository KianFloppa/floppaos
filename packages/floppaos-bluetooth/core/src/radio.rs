// SPDX-License-Identifier: GPL-3.0-or-later
//! The switch of Bluetooth (rfkill): the same one that KDE and the airplane mode of the network panel use.

use std::fs;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

/// In front of /sys and /dev: another place for the tests
fn root(p: &str) -> String { std::env::var("FLOPPAOS_ROOT").unwrap_or_default() + p }

/// The file, and whether it is worth waiting for
pub struct Switch(Option<fs::File>, bool);

impl Switch {
    pub fn open() -> Switch {
        let with = |w: bool| fs::OpenOptions::new().read(true).write(w).custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC).open(root("/dev/rfkill"));
        Switch(with(true).or_else(|_| with(false)).ok(), true)
    }
    /// -1: nothing to wait for
    pub fn fd(&self) -> i32 { self.0.as_ref().filter(|_| self.1).map_or(-1, |f| f.as_raw_fd()) }
    /// Takes away what it has to say (each read is one message); the answer is in /sys
    pub fn drain(&mut self) {
        let mut b = [0; 64];
        let Some(f) = &mut self.0 else { return };
        loop {
            match f.read(&mut b) {
                Ok(n) if n > 0 => {}
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return,
                // at its end or broken: it would wake us for ever
                _ => return self.1 = false,
            }
        }
    }
    /// All Bluetooth off or on: number 0, kind 2 (Bluetooth), order 3 (all of this kind), off, 0
    pub fn bluetooth(&mut self, off: bool) -> bool { self.0.as_mut().is_some_and(|f| f.write_all(&[0, 0, 0, 0, 2, 3, off as u8, 0]).is_ok()) }
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Lock {
    /// there is a Bluetooth chip, also when BlueZ does not show it while it is off
    pub there: bool,
    pub off: bool,
    /// by a key or a switch on the PC: no program can turn it on
    pub hard: bool,
    pub airplane: bool,
}

pub fn lock() -> Lock {
    let of = |d: &fs::DirEntry, f: &str| fs::read_to_string(d.path().join(f)).map(|t| t.trim().to_string()).unwrap_or_default();
    let all: Vec<(bool, bool)> = fs::read_dir(root("/sys/class/rfkill")).into_iter().flatten().flatten().filter(|d| of(d, "type") == "bluetooth").map(|d| (of(&d, "soft") == "1", of(&d, "hard") == "1")).collect();
    let some = !all.is_empty();
    Lock { there: some, off: some && all.iter().all(|(s, h)| *s || *h), hard: some && all.iter().all(|(_, h)| *h), airplane: airplane().is_some_and(|f| f.exists()) }
}

/// The network panel keeps this file while airplane mode is on (floppaos-network/core/src/radio.rs)
fn airplane() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/state")))?;
    Some(base.join("floppaos/airplane"))
}
