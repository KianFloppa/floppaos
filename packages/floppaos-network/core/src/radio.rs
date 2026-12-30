// SPDX-License-Identifier: GPL-3.0-or-later
//! What is not NetworkManager's: the switch of Bluetooth (rfkill), how much went over a device, and what airplane mode has to bring back.

use std::fs;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

/// In front of /sys and /dev: another place for the tests
fn root(p: &str) -> String { std::env::var("FLOPPAOS_ROOT").unwrap_or_default() + p }
fn read(p: &str) -> Option<String> { fs::read_to_string(root(p)).ok().map(|t| t.trim().to_string()) }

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

/// Is Bluetooth switched off? None: there is none
pub fn bluetooth_off() -> Option<bool> {
    let all: Vec<bool> = fs::read_dir(root("/sys/class/rfkill")).ok()?.flatten().filter_map(|d| {
        let of = |f: &str| read(&format!("/sys/class/rfkill/{}/{f}", d.file_name().to_string_lossy()));
        (of("type")? == "bluetooth").then(|| of("soft").as_deref() == Some("1"))
    }).collect();
    (!all.is_empty()).then(|| all.iter().all(|b| *b))
}

/// Bytes so far: in, out
pub fn bytes(dev: &str) -> Option<(u64, u64)> {
    let of = |f: &str| read(&format!("/sys/class/net/{dev}/statistics/{f}"))?.parse().ok();
    Some((of("rx_bytes")?, of("tx_bytes")?))
}

/// What was on before airplane mode. In a file, because airplane mode outlives a restart
#[derive(Clone, Copy, Default)]
pub struct Before { pub wifi: bool, pub wwan: bool, pub bluetooth: bool }

fn file() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/state")))?;
    Some(base.join("floppaos/airplane"))
}
pub fn before() -> Option<Before> {
    let t = fs::read_to_string(file()?).ok()?;
    let has = |w: &str| t.split_whitespace().any(|x| x == w);
    Some(Before { wifi: has("wifi"), wwan: has("wwan"), bluetooth: has("bluetooth") })
}
pub fn keep(b: Option<Before>) {
    let Some(f) = file() else { return };
    match b {
        None => drop(fs::remove_file(f)),
        Some(b) => {
            let _ = f.parent().map(fs::create_dir_all);
            let words: Vec<&str> = [(b.wifi, "wifi"), (b.wwan, "wwan"), (b.bluetooth, "bluetooth")].iter().filter(|w| w.0).map(|w| w.1).collect();
            let _ = fs::write(f, words.join(" ") + "\n");
        }
    }
}

pub fn uuid() -> String { fs::read_to_string("/proc/sys/kernel/random/uuid").unwrap_or_default().trim().into() }

/// A password that is easy to type on a phone: nothing that looks like something else
pub fn password() -> Option<String> {
    let mut b = [0; 12];
    fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).ok()?;
    Some(b.iter().map(|b| b"abcdefghjkmnpqrstuvwxyz234567892"[(b & 31) as usize] as char).collect())
}

pub fn host() -> String { fs::read_to_string("/proc/sys/kernel/hostname").ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).unwrap_or("FloppaOS".into()) }

pub fn user() -> String {
    // the entry belongs to the library and is only looked at here
    unsafe {
        let p = libc::getpwuid(libc::getuid());
        if p.is_null() { String::new() } else { std::ffi::CStr::from_ptr((*p).pw_name).to_string_lossy().into_owned() }
    }
}
