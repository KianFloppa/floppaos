// SPDX-License-Identifier: GPL-3.0-or-later
//! A bar on the screen (wlr-layer-shell) with two pictures in shared memory: one is shown, the other one is drawn.
use crate::wire::{self, A, Wire};
use std::collections::HashMap;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

#[derive(Clone, Copy, PartialEq)]
enum Is { Registry, Shm, Compositor, Layers, Seat, Pointer, Surface, Bar, Buffer(usize), Other }
pub enum Said { Size, Free, Move(f64, f64), Leave, Press(u32), Wheel(i32) }

pub struct Screen {
    wire: Wire, objects: HashMap<u32, Is>, globals: HashMap<&'static str, u32>, pub surface: u32, bar: u32,
    pub width: u32, pub height: u32, pointer: bool,
    room: *mut u8, bytes: usize, pub buffers: [(u32, bool); 2],
}
const WANT: [(&str, u32, Is); 4] = [("wl_shm", 1, Is::Shm), ("wl_compositor", 4, Is::Compositor), ("zwlr_layer_shell_v1", 1, Is::Layers), ("wl_seat", 5, Is::Seat)];

impl Screen {
    pub fn open(height: u32) -> io::Result<Screen> {
        let mut wire = Wire::open()?;
        let r = wire.id();
        wire.send(1, 1, &[A::U(r)]);
        wire.flush()?;
        Ok(Screen { wire, objects: HashMap::from([(r, Is::Registry)]), globals: HashMap::new(), surface: 0, bar: 0, width: 0, height, pointer: false, room: std::ptr::null_mut(), bytes: 0, buffers: [(0, false); 2] })
    }
    pub fn fd(&self) -> i32 { self.wire.fd() }
    pub fn waits(&self) -> bool { self.wire.waits() }
    pub fn flush(&mut self) -> io::Result<()> { self.wire.flush() }
    fn new(&mut self, is: Is) -> u32 { let id = self.wire.id(); self.objects.insert(id, is); id }

    pub fn hear(&mut self) -> io::Result<Vec<Said>> {
        self.wire.fill()?;
        let (all, mut out, mut bad) = (self.wire.take()?, vec![], None);
        let mut l = vec![];
        wire::each(&all, |who, code, mut w| {
            let is = self.objects.get(&who).copied();
            l.push(match (who, is, code) {
                (1, _, 0) => { let (o, c, t) = (w.u(), w.u(), w.s()); (0, code, [o, c, 0, 0], t) }
                (1, _, 1) => (1, code, [w.u(), 0, 0, 0], String::new()),
                (_, Some(Is::Registry), 0) => { let (n, t, v) = (w.u(), w.s(), w.u()); (who, code, [n, v, 0, 0], t) }
                _ => (who, code, [w.u(), w.u(), w.u(), w.u()], String::new()),
            });
        });
        for (who, code, w, text) in l {
            match (who, self.objects.get(&who).copied(), code) {
                (0, ..) => bad = Some(format!("{}: {text} ({})", w[0], w[1])),
                (1, ..) => { self.objects.remove(&w[0]); self.wire.gone(w[0]) }
                (_, Some(Is::Registry), 0) => if let Some((n, v, is)) = WANT.iter().find(|x| x.0 == text) && !self.globals.contains_key(n) {
                    let id = self.new(*is);
                    self.wire.send(who, 0, &[A::U(w[0]), A::S(n), A::U((*v).min(w[1])), A::U(id)]);
                    self.globals.insert(n, id);
                    if self.globals.len() == WANT.len() { self.bar() }
                },
                (_, Some(Is::Seat), 0) => if w[0] & 1 != 0 && !self.pointer { self.pointer = true; let p = self.new(Is::Pointer); self.wire.send(who, 0, &[A::U(p)]) },
                (_, Some(Is::Bar), 0) => { self.wire.send(who, 6, &[A::U(w[0])]); if w[1] != self.width && w[1] > 0 { self.width = w[1]; self.memory()? } out.push(Said::Size) }
                (_, Some(Is::Bar), 1) => return Err(io::ErrorKind::ConnectionReset.into()),
                (_, Some(Is::Buffer(n)), 0) => { self.buffers[n].1 = false; out.push(Said::Free) }
                (_, Some(Is::Pointer), 0) => out.push(Said::Move(f64::from(w[2] as i32) / 256.0, f64::from(w[3] as i32) / 256.0)),
                (_, Some(Is::Pointer), 1) => out.push(Said::Leave),
                (_, Some(Is::Pointer), 2) => out.push(Said::Move(f64::from(w[1] as i32) / 256.0, f64::from(w[2] as i32) / 256.0)),
                (_, Some(Is::Pointer), 3) => if w[3] == 1 { out.push(Said::Press(w[2])) },
                (_, Some(Is::Pointer), 4) => out.push(Said::Wheel(w[2] as i32)),
                _ => {}
            }
        }
        if let Some(b) = bad { eprintln!("shell: Wayland says no: {b}"); return Err(io::ErrorKind::InvalidData.into()) }
        self.wire.flush()?;
        Ok(out)
    }
    fn bar(&mut self) {
        self.surface = self.new(Is::Surface);
        self.wire.send(self.globals["wl_compositor"], 0, &[A::U(self.surface)]);
        self.bar = self.new(Is::Bar);
        self.wire.send(self.globals["zwlr_layer_shell_v1"], 0, &[A::U(self.bar), A::U(self.surface), A::U(0), A::U(2), A::S("dock")]);
        self.wire.send(self.bar, 0, &[A::U(0), A::U(self.height)]);
        self.wire.send(self.bar, 1, &[A::U(2 | 4 | 8)]);
        self.wire.send(self.bar, 2, &[A::U(self.height)]);
        self.wire.send(self.surface, 6, &[]);
    }
    fn memory(&mut self) -> io::Result<()> {
        let one = (self.width * self.height * 4) as usize;
        // SAFETY: a file in memory that only we and the window manager have, and its pages
        let fd = unsafe {
            if !self.room.is_null() { libc::munmap(self.room.cast(), self.bytes); }
            let fd = libc::memfd_create(c"floppaos-shell".as_ptr(), libc::MFD_CLOEXEC);
            if fd < 0 || libc::ftruncate(fd, (one * 2) as i64) != 0 { return Err(io::Error::last_os_error()) }
            let p = libc::mmap(std::ptr::null_mut(), one * 2, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0);
            if p == libc::MAP_FAILED { return Err(io::Error::last_os_error()) }
            (self.room, self.bytes) = (p.cast(), one * 2);
            OwnedFd::from_raw_fd(fd)
        };
        debug_assert!(fd.as_raw_fd() >= 0);
        for b in self.buffers { if b.0 != 0 { self.objects.insert(b.0, Is::Other); self.wire.send(b.0, 0, &[]) } }
        let pool = self.new(Is::Other);
        self.wire.send_with(self.globals["wl_shm"], 0, &[A::U(pool), A::U((one * 2) as u32)], fd);
        for n in 0..2 {
            let b = self.new(Is::Buffer(n));
            self.wire.send(pool, 0, &[A::U(b), A::U((n * one) as u32), A::U(self.width), A::U(self.height), A::U(self.width * 4), A::U(0)]);
            self.buffers[n] = (b, false);
        }
        self.wire.send(pool, 1, &[]);
        Ok(())
    }
    /// The picture that is not shown now
    pub fn free(&mut self) -> Option<(usize, &mut [u8])> {
        let n = self.buffers.iter().position(|b| b.0 != 0 && !b.1)?;
        let one = self.bytes / 2;
        // SAFETY: inside of our own memory, and only one of the two is given out at a time
        Some((n, unsafe { std::slice::from_raw_parts_mut(self.room.add(n * one), one) }))
    }
    pub fn show(&mut self, n: usize, from: u32, wide: u32) -> io::Result<()> {
        self.buffers[n].1 = true;
        self.wire.send(self.surface, 1, &[A::U(self.buffers[n].0), A::U(0), A::U(0)]);
        self.wire.send(self.surface, 9, &[A::U(from), A::U(0), A::U(wide), A::U(self.height)]);
        self.wire.send(self.surface, 6, &[]);
        self.wire.flush()
    }
}
