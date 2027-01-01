// SPDX-License-Identifier: GPL-3.0-or-later
//! What a key writes: the layout that the window manager gives us, read by libxkbcommon (as in every other program), and only once somebody types.
use std::ffi::{CString, c_char, c_void};
use std::os::fd::{AsRawFd, OwnedFd};

#[link(name = "xkbcommon")]
unsafe extern "C" {
    fn xkb_context_new(flags: i32) -> *mut c_void;
    fn xkb_keymap_new_from_buffer(c: *mut c_void, text: *const c_char, size: usize, format: i32, flags: i32) -> *mut c_void;
    fn xkb_keymap_unref(k: *mut c_void);
    fn xkb_state_new(k: *mut c_void) -> *mut c_void;
    fn xkb_state_unref(s: *mut c_void);
    fn xkb_state_update_mask(s: *mut c_void, dep: u32, lat: u32, lock: u32, a: u32, b: u32, group: u32) -> i32;
    fn xkb_state_key_get_one_sym(s: *mut c_void, key: u32) -> u32;
    fn xkb_keysym_to_utf8(sym: u32, to: *mut c_char, size: usize) -> i32;
    fn xkb_compose_table_new_from_locale(c: *mut c_void, locale: *const c_char, flags: i32) -> *mut c_void;
    fn xkb_compose_state_new(t: *mut c_void, flags: i32) -> *mut c_void;
    fn xkb_compose_state_feed(s: *mut c_void, sym: u32) -> i32;
    fn xkb_compose_state_get_status(s: *mut c_void) -> i32;
    fn xkb_compose_state_get_utf8(s: *mut c_void, to: *mut c_char, size: usize) -> i32;
    fn xkb_compose_state_reset(s: *mut c_void);
}

pub struct Keys { map: Option<(OwnedFd, u32)>, context: *mut c_void, state: *mut c_void, compose: *mut c_void, mods: [u32; 4] }
impl Keys {
    pub fn new() -> Keys { Keys { map: None, context: std::ptr::null_mut(), state: std::ptr::null_mut(), compose: std::ptr::null_mut(), mods: [0; 4] } }
    pub fn map(&mut self, f: OwnedFd, size: u32) {
        self.map = Some((f, size));
        // SAFETY: ours, and not used after that
        if !self.state.is_null() { unsafe { xkb_state_unref(self.state) } self.state = std::ptr::null_mut() }
    }
    pub fn mods(&mut self, m: [u32; 4]) { self.mods = m }
    fn held(&self, bit: u32) -> bool { (self.mods[0] | self.mods[1]) & bit != 0 }
    pub fn shift(&self) -> bool { self.held(1) }
    pub fn ctrl(&self) -> bool { self.held(4) }
    /// Alt or the Windows key
    pub fn alt(&self) -> bool { self.held(8 | 64) }

    /// The letters of this key (the number that the kernel gives it). Nothing while a dead key waits for its letter
    pub fn text(&mut self, key: u32) -> String {
        if self.state.is_null() { self.read() }
        if self.state.is_null() { return String::new() }
        let mut b = [0u8; 64];
        // SAFETY: all of these are ours and not null; the room is as big as we say
        unsafe {
            xkb_state_update_mask(self.state, self.mods[0], self.mods[1], self.mods[2], 0, 0, self.mods[3]);
            let sym = xkb_state_key_get_one_sym(self.state, key + 8);
            if !self.compose.is_null() && xkb_compose_state_feed(self.compose, sym) == 1 {
                match xkb_compose_state_get_status(self.compose) {
                    1 => return String::new(),
                    2 => { xkb_compose_state_get_utf8(self.compose, b.as_mut_ptr().cast(), b.len()); xkb_compose_state_reset(self.compose); return word(&b) }
                    3 => { xkb_compose_state_reset(self.compose); return String::new() }
                    _ => {}
                }
            }
            if xkb_keysym_to_utf8(sym, b.as_mut_ptr().cast(), b.len()) <= 0 { return String::new() }
        }
        word(&b)
    }
    fn read(&mut self) {
        let Some((f, size)) = &self.map else { return };
        let size = *size as usize;
        // SAFETY: the file has this size (the window manager says so), is only read, and everything that comes back is looked at before it is used
        unsafe {
            if self.context.is_null() {
                self.context = xkb_context_new(0);
                if self.context.is_null() { return }
                let l = ["LC_ALL", "LC_CTYPE", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.is_empty()).unwrap_or("C".into());
                if let Ok(l) = CString::new(l) { let t = xkb_compose_table_new_from_locale(self.context, l.as_ptr(), 0); if !t.is_null() { self.compose = xkb_compose_state_new(t, 0) } }
            }
            let p = libc::mmap(std::ptr::null_mut(), size, libc::PROT_READ, libc::MAP_PRIVATE, f.as_raw_fd(), 0);
            if p == libc::MAP_FAILED { return }
            let k = xkb_keymap_new_from_buffer(self.context, p.cast(), size.saturating_sub(1), 1, 0);
            libc::munmap(p, size);
            if !k.is_null() { self.state = xkb_state_new(k); xkb_keymap_unref(k) }
        }
    }
}
fn word(b: &[u8]) -> String { String::from_utf8_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]).chars().filter(|c| !c.is_control()).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    #[test]
    fn letters() {
        let Ok(t) = std::process::Command::new("xkbcli").args(["compile-keymap", "--layout", "de"]).output() else { return };
        if t.stdout.is_empty() { return }
        let p = std::env::temp_dir().join(format!("keymap-{}", std::process::id()));
        let mut f = std::fs::File::create(&p).unwrap();
        f.write_all(&t.stdout).unwrap(); f.write_all(&[0]).unwrap();
        let mut k = Keys::new();
        k.map(std::fs::File::open(&p).unwrap().into(), t.stdout.len() as u32 + 1);
        assert_eq!((k.text(21), k.text(40), k.text(1)), ("z".into(), "ä".into(), String::new()));
        k.mods([1, 0, 0, 0]);
        assert_eq!((k.text(40), k.shift(), k.ctrl()), ("Ä".into(), true, false));
        let _ = std::fs::remove_file(p);
    }
}
