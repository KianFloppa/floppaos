// SPDX-License-Identifier: GPL-3.0-or-later
//! Small pictures of windows for the preview: KWin gives one when it is asked, on a thread of its own. Nothing runs while no preview is open.
use dbus::arg::{OwnedFd, PropMap, RefArg};
use dbus::blocking::Connection;
use resvg::tiny_skia::{IntSize, Pixmap};
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

const WIDE: u32 = 480;
pub struct Shots { tell: Sender<(String, Option<Pixmap>)>, told: Receiver<(String, Option<Pixmap>)>, bell: (i32, i32) }

impl Shots {
    pub fn new() -> Shots {
        let (tell, told) = channel();
        let mut p = [0; 2];
        // SAFETY: room for two numbers
        unsafe { libc::pipe2(p.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) };
        Shots { tell, told, bell: (p[0], p[1]) }
    }
    pub fn fd(&self) -> i32 { self.bell.0 }
    pub fn take(&self) -> Vec<(String, Option<Pixmap>)> {
        let mut b = [0u8; 64];
        // SAFETY: at most what fits
        while unsafe { libc::read(self.bell.0, b.as_mut_ptr().cast(), b.len()) } > 0 {}
        self.told.try_iter().collect()
    }
    pub fn ask(&self, windows: Vec<String>) {
        let (tell, bell) = (self.tell.clone(), self.bell.1);
        std::thread::spawn(move || {
            let c = Connection::new_session();
            for w in windows {
                let p = c.as_ref().ok().and_then(|c| one(c, &w));
                let _ = tell.send((w, p));
                // SAFETY: one byte
                unsafe { libc::write(bell, [1u8].as_ptr().cast(), 1) };
            }
        });
    }
}

fn one(c: &Connection, window: &str) -> Option<Pixmap> {
    let mut p = [0; 2];
    // SAFETY: room for two numbers; both ends are ours alone then
    let (mut from, to) = unsafe { if libc::pipe2(p.as_mut_ptr(), libc::O_CLOEXEC) != 0 { return None } (std::fs::File::from_raw_fd(p[0]), OwnedFd::new(p[1])) };
    let how: PropMap = PropMap::new();
    let (r,): (PropMap,) = c.with_proxy("org.kde.KWin", "/org/kde/KWin/ScreenShot2", Duration::from_secs(2)).method_call("org.kde.KWin.ScreenShot2", "CaptureWindow", (window, how, to)).inspect_err(|e| if std::env::var_os("SHELL_DEBUG").is_some() { eprintln!("shot: {e}") }).ok()?;
    let n = |k: &str| r.get(k).and_then(|v| v.0.as_u64().or(v.0.as_i64().map(|n| n as u64))).map(|n| n as usize);
    let (w, h, line, kind) = (n("width")?, n("height")?, n("stride")?, n("format").unwrap_or(6));
    if w == 0 || h == 0 || line < w * 4 || line * h > 1 << 28 { return None }
    // smaller while it is read: never the whole picture in memory
    let step = w.div_ceil(WIDE as usize).max(1);
    let (sw, sh) = (w / step, h / step);
    if sw == 0 || sh == 0 { return None }
    let (mut out, mut row) = (vec![0u8; sw * sh * 4], vec![0u8; line]);
    let mut sum = vec![0u32; sw * 4];
    let mut wait = libc::pollfd { fd: from.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    // SAFETY: one entry
    if unsafe { libc::poll(&mut wait, 1, 2000) } <= 0 { return None }
    for y in 0..h {
        from.read_exact(&mut row).ok()?;
        if y / step >= sh { continue }
        for x in 0..sw { for k in 0..step { for i in 0..4 { sum[x * 4 + i] += u32::from(row[(x * step + k) * 4 + i]) } } }
        if y % step == step - 1 {
            let all = (step * step) as u32;
            for (x, o) in out[y / step * sw * 4..][..sw * 4].chunks_exact_mut(4).enumerate() {
                let v = |i: usize| (sum[x * 4 + i] / all) as u8;
                let a = if kind == 4 { 255 } else { v(3) };
                // unpremultiplied (5) becomes premultiplied
                let m = |c: u8| if kind == 5 { (u32::from(c) * u32::from(a) / 255) as u8 } else { c.min(a) };
                o.copy_from_slice(&[m(v(2)), m(v(1)), m(v(0)), a]);
            }
            sum.fill(0);
        }
    }
    Pixmap::from_vec(out, IntSize::from_wh(sw as u32, sh as u32)?)
}
