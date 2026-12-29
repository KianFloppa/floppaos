// The few things std does not have. SPDX-License-Identifier: GPL-3.0-or-later
#![allow(dead_code)]   // not every program needs all of them
use std::ffi::{CString, c_char, c_int, c_ulong};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

#[repr(C)]
#[derive(Default)]
struct Statvfs { bsize: c_ulong, frsize: c_ulong, blocks: u64, bfree: u64, bavail: u64, files: u64, ffree: u64, favail: u64, fsid: c_ulong, flag: c_ulong, namemax: c_ulong, spare: [c_int; 6] }
unsafe extern "C" {
    fn statvfs(path: *const c_char, out: *mut Statvfs) -> c_int;
    fn sync();
    fn geteuid() -> u32;
    fn umask(mode: u32) -> u32;
    fn flock(fd: c_int, how: c_int) -> c_int;
    fn dup2(from: c_int, to: c_int) -> c_int;
}

/// Bytes of a file system
#[derive(Default)]
pub struct Space { pub free: u64, pub used: u64, pub for_users: u64, pub read_only: bool }
/// All 0 when it can't be asked
pub fn free(at: &Path) -> Space {
    let mut s = Statvfs::default();
    let Ok(p) = CString::new(at.as_os_str().as_bytes()) else { return Space::default() };
    if unsafe { statvfs(p.as_ptr(), &mut s) } != 0 { return Space::default() }
    Space { free: s.bfree * s.frsize, used: (s.blocks - s.bfree) * s.frsize, for_users: s.bavail * s.frsize, read_only: s.flag & 1 != 0 }
}
pub fn sync_all() { unsafe { sync() } }
pub fn is_root() -> bool { unsafe { geteuid() == 0 } }
pub fn files_like(mode: u32) { unsafe { umask(mode); } }
/// Only one of us at a time; false when another one is there
pub fn alone(f: &std::fs::File) -> bool { use std::os::fd::AsRawFd; unsafe { flock(f.as_raw_fd(), 2 | 4) == 0 } }
/// Everything that is printed goes into this file from now on
pub fn say_into(f: &std::fs::File) { use std::os::fd::AsRawFd; unsafe { dup2(f.as_raw_fd(), 1); dup2(f.as_raw_fd(), 2); } }
/// findmnt -r writes a space as \x20
pub fn plain(text: &str) -> String {
    let (b, mut o, mut i) = (text.as_bytes(), vec![], 0);
    while i < b.len() {
        match (b[i] == b'\\' && b.get(i + 1) == Some(&b'x')).then(|| text.get(i + 2..i + 4).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten() {
            Some(c) => { o.push(c); i += 4 }
            None => { o.push(b[i]); i += 1 }
        }
    }
    String::from_utf8_lossy(&o).into_owned()
}
