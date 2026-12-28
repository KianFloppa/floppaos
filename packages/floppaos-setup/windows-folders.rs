// SPDX-License-Identifier: GPL-3.0-or-later
//! Lets the user delete and rename in their own folders on a Windows drive.
//!
//! Windows marks Downloads, Documents and so on "read-only", only so that Explorer shows their special icon and name; for
//! folders it means nothing else there. Linux takes it literally: nothing inside can be deleted. "System" keeps icon and
//! name in Windows just the same and forbids nothing here, so it takes the place of "read-only". Only folders inside
//! Users are touched, never Windows, Program Files or ProgramData. Runs as the user whenever a drive is opened.
use std::ffi::{CString, c_char, c_int, c_void};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::{env, ffi::OsString, fs, thread, time::Duration};

const READONLY: u8 = 1;
const SYSTEM: u8 = 4;
const SKIP: [&str; 3] = ["appdata", "application data", "local settings"];
const NAME: &std::ffi::CStr = c"system.dos_attrib";

unsafe extern "C" {
    fn getxattr(path: *const c_char, name: *const c_char, value: *mut c_void, size: usize) -> isize;
    fn setxattr(path: *const c_char, name: *const c_char, value: *const c_void, size: usize, flags: c_int) -> c_int;
}

/// "\040" in /proc/self/mounts is a space
fn plain(s: &str) -> PathBuf {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        match b.get(i + 1..i + 4).filter(|_| b[i] == b'\\').and_then(|o| u8::from_str_radix(std::str::from_utf8(o).ok()?, 8).ok()) {
            Some(c) => { out.push(c); i += 4 }
            None => { out.push(b[i]); i += 1 }
        }
    }
    OsString::from_vec(out).into()
}

/// Folders below /run/media/USER where a Windows drive is mounted for writing
fn drives(mounts: &str, base: &Path) -> Vec<PathBuf> {
    mounts.lines().filter_map(|l| {
        let mut w = l.split_whitespace().skip(1);
        let (place, kind, options) = (plain(w.next()?), w.next()?, w.next()?);
        (kind == "ntfs3" && place != base && place.starts_with(base) && options.split(',').any(|o| o == "rw")).then_some(place)
    }).collect()
}

fn open_up(folder: &Path, depth: u32) {
    for e in fs::read_dir(folder).into_iter().flatten().flatten() {
        // file_type does not follow links
        if !e.file_type().is_ok_and(|t| t.is_dir()) || SKIP.contains(&e.file_name().to_string_lossy().to_lowercase().as_str()) { continue }
        let path = e.path();
        let Ok(c) = CString::new(path.as_os_str().as_bytes()) else { continue };
        let mut old = [0u8; 8];
        // SAFETY: both texts end with a zero, and the size is that of the buffer
        if unsafe { getxattr(c.as_ptr(), NAME.as_ptr(), old.as_mut_ptr().cast(), old.len()) } < 1 { continue }
        if old[0] & READONLY != 0 {
            let new = [old[0] & !READONLY | SYSTEM];
            // SAFETY: as above
            if unsafe { setxattr(c.as_ptr(), NAME.as_ptr(), new.as_ptr().cast(), 1, 0) } != 0 { continue }
            println!("opened {}", path.display());
        }
        if depth > 1 { open_up(&path, depth - 1) }
    }
}

fn main() {
    let given: Vec<PathBuf> = env::args_os().skip(1).map(Into::into).collect();
    let base = Path::new("/run/media").join(env::var_os("USER").unwrap_or_default());
    // the folder appears a moment before the drive is in it
    for wait in [700, 2000] {
        thread::sleep(Duration::from_millis(wait));
        let found = if given.is_empty() { drives(&fs::read_to_string("/proc/self/mounts").unwrap_or_default(), &base) } else { given.clone() };
        for d in found { open_up(&d.join("Users"), 3) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_windows_drives_of_this_user() {
        let m = "/dev/a /run/media/me/My\\040Disk ntfs3 rw,uid=1000 0 0\n/dev/b /run/media/me/Old ntfs3 ro,rwx 0 0\n/dev/c /run/media/you/X ntfs3 rw 0 0\n/dev/d /run/media/me/Stick vfat rw 0 0\n/dev/e /run/media/me ntfs3 rw 0 0\n";
        assert_eq!(drives(m, Path::new("/run/media/me")), [PathBuf::from("/run/media/me/My Disk")]);
    }
}
