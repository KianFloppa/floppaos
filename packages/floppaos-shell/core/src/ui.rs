// SPDX-License-Identifier: GPL-3.0-or-later
//! Everything on the screen: bars and what opens above them (wlr-layer-shell), each with two pictures in shared memory: one is shown, one is drawn.
//! Knows monitors, scaling in small steps, mouse, keys, what lies on top of a surface (the icons of the desktop), what is copied and dragged,
//! and the tokens that let an app come to the front.
use crate::wire::{self, A, Wire, Words};
use std::collections::HashMap;
use std::io;
use std::os::fd::{FromRawFd, OwnedFd};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Is { Registry, Output(u32), Seat, Pointer, Keyboard, Role(u32), Buffer(u32, usize), Scale(u32), Token, Order, Once, Device, Offer, Source, Dead, Other }

pub enum Said { Monitors, Ready(u32), Free(u32), Gone(u32), Move(u32, f32, f32), Leave, Button(u32, bool), Wheel(i32), Key(u32), KeyUp(u32), Token(String),
    /// the keys' names (see keys.rs), which modifiers are held, which surface has the keyboard (0: none of ours)
    Map(OwnedFd, u32), Mods([u32; 4]), Focus(u32),
    /// something is dragged over us, left us, was let go; the clipboard has something else
    Drag(u32, f32, f32), DragOut, Drop,
    /// what we offer is wanted in this kind; what we offer is not wanted any more
    Send(u32, String, OwnedFd), Over(u32) }

#[derive(Default)]
pub struct Monitor { object: u32, pub name: String, factor: i32, pub size: (i32, i32), done: bool }

pub struct Look<'a> { pub monitor: u32, pub layer: u32, pub anchor: u32, pub size: (u32, u32), pub margin: [i32; 4], pub zone: i32, pub keys: u32, pub name: &'a str }
/// Keys: none, all of them, or when it was clicked
pub const NO_KEYS: u32 = 0;
pub const ALL_KEYS: u32 = 1;
pub const CLICK_KEYS: u32 = 2;
pub const TOP: u32 = 1;
pub const BOTTOM: u32 = 2;
pub const LEFT: u32 = 4;
pub const RIGHT: u32 = 8;

struct Surface { object: u32, role: u32, view: u32, exact: u32, monitor: u32, size: (u32, u32), scale: u32, ready: bool, pixels: (u32, u32), room: *mut u8, bytes: usize, buffers: [(u32, bool); 2], under: u32, shift: (i32, i32) }

pub struct Ui {
    wire: Wire, objects: HashMap<u32, Is>, globals: HashMap<&'static str, u32>,
    pub monitors: Vec<(u32, Monitor)>, surfaces: HashMap<u32, Surface>, next: u32,
    seat: (u32, u32), over: u32, pub at: (f32, f32), serial: u32, wheel: i32, notch: bool, ready: bool,
    pub focus: u32, press: u32, pub order: Vec<String>, coming: Vec<String>, pub repeat: (u32, u32),
    device: u32, offers: HashMap<u32, Vec<String>>, selection: u32, drag: (u32, u32), dropped: u32,
}
const WANT: [(&str, u32); 10] = [("wl_shm", 1), ("wl_compositor", 4), ("zwlr_layer_shell_v1", 4), ("wl_seat", 5), ("wp_viewporter", 1), ("wp_fractional_scale_manager_v1", 1), ("xdg_activation_v1", 1), ("wl_subcompositor", 1), ("wl_data_device_manager", 3), ("kde_output_order_v1", 1)];
fn fixed(n: i32) -> f32 { n as f32 / 256.0 }

impl Ui {
    pub fn open() -> io::Result<Ui> {
        let mut wire = Wire::open()?;
        let (r, s) = (wire.id(), wire.id());
        wire.send(1, 1, &[A::U(r)]);
        wire.send(1, 0, &[A::U(s)]);
        wire.flush()?;
        Ok(Ui { wire, objects: HashMap::from([(r, Is::Registry), (s, Is::Other)]), globals: HashMap::new(), monitors: vec![], surfaces: HashMap::new(), next: 0, seat: (0, 0), over: 0, at: (0.0, 0.0), serial: 0, wheel: 0, notch: false, ready: false,
            focus: 0, press: 0, order: vec![], coming: vec![], repeat: (25, 600), device: 0, offers: HashMap::new(), selection: 0, drag: (0, 0), dropped: 0 })
    }
    pub fn fd(&self) -> i32 { self.wire.fd() }
    pub fn waits(&self) -> bool { self.wire.waits() }
    pub fn flush(&mut self) -> io::Result<()> { self.wire.flush() }
    fn new(&mut self, is: Is) -> u32 { let id = self.wire.id(); self.objects.insert(id, is); id }
    fn has(&self, n: &str) -> Option<u32> { self.globals.get(n).copied() }
    pub fn can(&self) -> bool { self.ready && ["wl_shm", "wl_compositor", "zwlr_layer_shell_v1"].iter().all(|n| self.has(n).is_some()) }

    pub fn hear(&mut self) -> io::Result<Vec<Said>> {
        self.wire.fill()?;
        let (all, mut l, mut out) = (self.wire.take()?, vec![], vec![]);
        wire::each(&all, |who, code, w| l.push((who, code, w.0.to_vec())));
        for (who, code, w) in l { self.one(who, code, Words(&w), &mut out)? }
        self.wire.flush()?;
        Ok(out)
    }
    fn one(&mut self, who: u32, code: u16, mut w: Words, out: &mut Vec<Said>) -> io::Result<()> {
        if who == 1 {
            if code == 0 { let (o, c, t) = (w.u(), w.u(), w.s()); eprintln!("shell: Wayland says no: {t} ({:?} {c})", self.objects.get(&o)); return Err(io::ErrorKind::InvalidData.into()) }
            let id = w.u();
            if self.objects.remove(&id) == Some(Is::Other) && !self.ready {
                self.ready = true;
                if let (Some(m), Some(s)) = (self.has("wl_data_device_manager"), self.has("wl_seat")) { self.device = self.new(Is::Device); self.wire.send(m, 1, &[A::U(self.device), A::U(s)]) }
                out.push(Said::Monitors)
            }
            self.wire.gone(id);
            return Ok(());
        }
        match (self.objects.get(&who).copied(), code) {
            (Some(Is::Registry), 0) => {
                let (n, t, v) = (w.u(), w.s(), w.u());
                if t == "wl_output" && v >= 4 {
                    let id = self.new(Is::Output(n));
                    self.wire.send(who, 0, &[A::U(n), A::S("wl_output"), A::U(4), A::U(id)]);
                    self.monitors.push((n, Monitor { object: id, factor: 1, ..Monitor::default() }));
                } else if let Some((name, most)) = WANT.iter().find(|x| x.0 == t).filter(|x| !self.globals.contains_key(x.0)) {
                    let id = self.new(match *name { "wl_seat" => Is::Seat, "kde_output_order_v1" => Is::Order, _ => Is::Other });
                    self.wire.send(who, 0, &[A::U(n), A::S(name), A::U((*most).min(v)), A::U(id)]);
                    self.globals.insert(name, id);
                }
            }
            (Some(Is::Registry), 1) => { let n = w.u(); if self.monitors.iter().any(|m| m.0 == n) { self.monitors.retain(|m| m.0 != n); out.push(Said::Monitors) } }
            (Some(Is::Output(n)), c) => if let Some((_, m)) = self.monitors.iter_mut().find(|m| m.0 == n) {
                match c {
                    1 => { let (f, x, y) = (w.u(), w.i(), w.i()); if f & 1 != 0 { m.size = (x, y) } }
                    2 => { m.done = true; if self.ready { out.push(Said::Monitors) } }
                    3 => m.factor = w.i().max(1),
                    4 => m.name = w.s(),
                    _ => {}
                }
            },
            (Some(Is::Seat), 0) => {
                let c = w.u();
                // the last mouse was pulled out: the next one gets a pointer of its own
                if c & 1 == 0 && self.seat.0 != 0 { self.wire.send(self.seat.0, 1, &[]); self.objects.insert(self.seat.0, Is::Dead); self.seat.0 = 0; self.over = 0; out.push(Said::Leave) }
                if c & 2 == 0 && self.seat.1 != 0 { self.wire.send(self.seat.1, 0, &[]); self.objects.insert(self.seat.1, Is::Dead); self.seat.1 = 0 }
                if c & 1 != 0 && self.seat.0 == 0 { self.seat.0 = self.new(Is::Pointer); self.wire.send(who, 0, &[A::U(self.seat.0)]) }
                if c & 2 != 0 && self.seat.1 == 0 { self.seat.1 = self.new(Is::Keyboard); self.wire.send(who, 1, &[A::U(self.seat.1)]) }
            }
            (Some(Is::Role(key)), 0) => {
                let (serial, x, y) = (w.u(), w.u(), w.u());
                self.wire.send(who, 6, &[A::U(serial)]);
                if let Some(s) = self.surfaces.get_mut(&key) { if x > 0 { s.size.0 = x } if y > 0 { s.size.1 = y } s.ready = true; out.push(Said::Ready(key)) }
            }
            (Some(Is::Role(key)), 1) => out.push(Said::Gone(key)),
            (Some(Is::Scale(key)), 0) => { let n = w.u().max(60); if let Some(s) = self.surfaces.get_mut(&key) && s.scale != n { s.scale = n; if s.ready { out.push(Said::Ready(key)) } } }
            (Some(Is::Buffer(key, n)), 0) => if let Some(s) = self.surfaces.get_mut(&key) && s.buffers[n].0 == who { s.buffers[n].1 = false; out.push(Said::Free(key)) },
            (Some(Is::Once), 0) => { self.wire.send(who, 0, &[]); self.objects.insert(who, Is::Dead); }
            (Some(Is::Order), 0) => { let n = w.s(); self.coming.push(n) }
            (Some(Is::Order), 1) => { self.order = std::mem::take(&mut self.coming); if self.ready { out.push(Said::Monitors) } }
            (Some(Is::Device), 0) => { let o = w.u(); self.objects.insert(o, Is::Offer); self.offers.insert(o, vec![]); }
            (Some(Is::Device), 1) => { let (serial, o, x, y, offer) = (w.u(), w.u(), w.i(), w.i(), w.u()); let old = std::mem::replace(&mut self.drag, (offer, serial)).0; self.forget(old); self.over = self.key_of(o); self.at = (fixed(x), fixed(y)); out.push(Said::Drag(self.over, self.at.0, self.at.1)) }
            (Some(Is::Device), 2) => { let old = std::mem::take(&mut self.drag).0; self.forget(old); self.over = 0; out.push(Said::DragOut) }
            (Some(Is::Device), 3) => { w.u(); self.at = (fixed(w.i()), fixed(w.i())); out.push(Said::Drag(self.over, self.at.0, self.at.1)) }
            // it stays ours until it was read, also when the mouse goes on
            (Some(Is::Device), 4) => { let old = std::mem::replace(&mut self.dropped, std::mem::take(&mut self.drag.0)); self.forget(old); out.push(Said::Drop) }
            (Some(Is::Device), 5) => { let old = std::mem::replace(&mut self.selection, w.u()); self.forget(old) }
            (Some(Is::Offer), 0) => { let t = w.s(); if let Some(l) = self.offers.get_mut(&who).filter(|l| l.len() < 200) { l.push(t) } }
            (Some(Is::Source), 1) => { let t = w.s(); if let Some(f) = self.wire.got.pop_front() { out.push(Said::Send(who, t, f)) } }
            // not wanted any more, or brought to its place
            (Some(Is::Source), 2 | 4) => { self.wire.send(who, 1, &[]); self.objects.insert(who, Is::Dead); out.push(Said::Over(who)) }
            (Some(Is::Keyboard), 0) => { w.u(); let n = w.u(); if let Some(f) = self.wire.got.pop_front() { out.push(Said::Map(f, n)) } }
            (Some(Is::Keyboard), 1) => { self.serial = w.u(); self.focus = self.key_of(w.u()); out.push(Said::Focus(self.focus)) }
            (Some(Is::Keyboard), 2) => { self.focus = 0; out.push(Said::Focus(0)) }
            (Some(Is::Keyboard), 4) => { w.u(); out.push(Said::Mods([w.u(), w.u(), w.u(), w.u()])) }
            (Some(Is::Keyboard), 5) => self.repeat = (w.u(), w.u()),
            (Some(Is::Pointer), 0) => { let (_, o) = (w.u(), w.u()); self.over = self.key_of(o); self.at = (fixed(w.i()), fixed(w.i())); out.push(Said::Move(self.over, self.at.0, self.at.1)) }
            (Some(Is::Pointer), 1) => { self.over = 0; out.push(Said::Leave) }
            (Some(Is::Pointer), 2) => { w.u(); self.at = (fixed(w.i()), fixed(w.i())); out.push(Said::Move(self.over, self.at.0, self.at.1)) }
            (Some(Is::Pointer), 3) => { self.serial = w.u(); w.u(); let b = w.u(); let down = w.u() == 1; if down { self.press = self.serial } out.push(Said::Button(b, down)) }
            // whole steps of a wheel, also from a touchpad that says it in small ones
            // (a notch of a wheel is 15, and it is said as a whole step before that)
            (Some(Is::Pointer), 4) => { w.u(); if w.u() == 0 && !std::mem::take(&mut self.notch) { self.wheel += w.i(); let n = self.wheel / (15 * 256); if n != 0 { self.wheel -= n * 15 * 256; out.push(Said::Wheel(-n)) } } }
            (Some(Is::Pointer), 8) => if w.u() == 0 { let n = w.i(); self.notch = true; self.wheel = 0; if n != 0 { out.push(Said::Wheel(-n)) } },
            (Some(Is::Keyboard), 3) => { self.serial = w.u(); w.u(); let k = w.u(); out.push(if w.u() == 1 { Said::Key(k) } else { Said::KeyUp(k) }) }
            (Some(Is::Token), 0) => { let t = w.s(); self.wire.send(who, 4, &[]); self.objects.insert(who, Is::Dead); out.push(Said::Token(t)) }
            _ => {}
        }
        Ok(())
    }

    /// A new surface; it can be drawn after Said::Ready
    pub fn add(&mut self, l: &Look) -> u32 {
        self.next += 1;
        let key = self.next;
        let object = self.new(Is::Other);
        self.wire.send(self.globals["wl_compositor"], 0, &[A::U(object)]);
        let role = self.new(Is::Role(key));
        let (monitor, factor) = self.monitors.iter().find(|m| m.0 == l.monitor).map_or((0, 1), |m| (m.1.object, m.1.factor));
        self.wire.send(self.globals["zwlr_layer_shell_v1"], 0, &[A::U(role), A::U(object), A::U(monitor), A::U(l.layer), A::S(l.name)]);
        self.wire.send(role, 0, &[A::U(l.size.0), A::U(l.size.1)]);
        self.wire.send(role, 1, &[A::U(l.anchor)]);
        self.wire.send(role, 2, &[A::U(l.zone as u32)]);
        self.wire.send(role, 3, &l.margin.map(|m| A::U(m as u32)));
        self.wire.send(role, 4, &[A::U(l.keys)]);
        let (mut view, mut exact) = (0, 0);
        if let (Some(v), Some(f)) = (self.has("wp_viewporter"), self.has("wp_fractional_scale_manager_v1")) {
            view = self.new(Is::Other);
            self.wire.send(v, 1, &[A::U(view), A::U(object)]);
            exact = self.new(Is::Scale(key));
            self.wire.send(f, 1, &[A::U(exact), A::U(object)]);
        }
        self.wire.send(object, 6, &[]);
        self.surfaces.insert(key, Surface { object, role, view, exact, monitor: l.monitor, size: l.size, scale: factor as u32 * 120, ready: false, pixels: (0, 0), room: std::ptr::null_mut(), bytes: 0, buffers: [(0, false); 2], under: 0, shift: (0, 0) });
        key
    }
    fn key_of(&self, object: u32) -> u32 { self.surfaces.iter().find(|s| s.1.object == object).map_or(0, |s| *s.0) }
    /// A surface that lies on another one; the mouse goes through it. With no other one: the picture of what is dragged, shift says where the mouse has it
    pub fn on(&mut self, under: u32, shift: (i32, i32)) -> u32 {
        self.next += 1;
        let (key, object) = (self.next, self.new(Is::Other));
        let c = self.globals["wl_compositor"];
        self.wire.send(c, 0, &[A::U(object)]);
        let region = self.new(Is::Dead);
        self.wire.send(c, 1, &[A::U(region)]);
        self.wire.send(object, 5, &[A::U(region)]);
        self.wire.send(region, 0, &[]);
        // a number has to be used before the next one is taken
        let view = self.new(Is::Other);
        self.wire.send(self.has("wp_viewporter").unwrap_or(0), 1, &[A::U(view), A::U(object)]);
        let (mut role, mut scale) = (0, 120);
        if let (Some(c), Some(u)) = (self.has("wl_subcompositor"), self.surfaces.get(&under)) {
            scale = u.scale;
            let u = u.object;
            role = self.new(Is::Other);
            self.wire.send(c, 1, &[A::U(role), A::U(object), A::U(u)]);
            self.wire.send(role, 5, &[]);
        }
        self.surfaces.insert(key, Surface { object, role, view, exact: 0, monitor: 0, size: (1, 1), scale, ready: true, pixels: (0, 0), room: std::ptr::null_mut(), bytes: 0, buffers: [(0, false); 2], under, shift });
        key
    }
    /// Below everything else that lies on the same one
    pub fn lowest(&mut self, key: u32) {
        let Some((under, role)) = self.surfaces.get(&key).map(|s| (s.under, s.role)) else { return };
        for o in self.surfaces.iter().filter(|s| s.1.under == under && *s.0 != key).map(|s| s.1.object).collect::<Vec<_>>() { self.wire.send(role, 3, &[A::U(o)]) }
    }
    /// Surfaces on others need both of these
    pub fn can_lie(&self) -> bool { self.has("wp_viewporter").is_some() && self.has("wl_subcompositor").is_some() }
    /// Where it lies and how big it is, in the units of the desktop. Seen after the next "show" or "plain" and "settle"
    pub fn lay(&mut self, key: u32, at: (i32, i32), size: (u32, u32)) {
        let Some(scale) = self.surfaces.get(&key).map(|s| self.surfaces.get(&s.under).map_or(s.scale, |u| u.scale)) else { return };
        let Some(s) = self.surfaces.get_mut(&key) else { return };
        (s.size, s.scale) = (size, scale);
        if s.under != 0 { self.wire.send(s.role, 1, &[A::U(at.0 as u32), A::U(at.1 as u32)]) }
    }
    pub fn scale_as(&mut self, key: u32, like: u32) { if let Some(n) = self.surfaces.get(&like).map(|s| s.scale) && let Some(s) = self.surfaces.get_mut(&key) { s.scale = n } }
    /// New places of what lies on it count from now on
    pub fn settle(&mut self, under: u32) { if let Some(s) = self.surfaces.get(&under) { self.wire.send(s.object, 6, &[]) } }
    pub fn hide(&mut self, key: u32) { if let Some(s) = self.surfaces.get(&key) { let o = s.object; self.wire.send(o, 1, &[A::U(0), A::U(0), A::U(0)]); self.wire.send(o, 6, &[]) } }
    /// One colour (premultiplied), as big as the surface is
    pub fn plain(&mut self, key: u32, c: [u8; 4]) -> io::Result<()> {
        // SAFETY: a new file that is ours alone
        let f = unsafe { let fd = libc::memfd_create(c"floppaos-shell".as_ptr(), libc::MFD_CLOEXEC); if fd < 0 { return Err(io::Error::last_os_error()) } OwnedFd::from_raw_fd(fd) };
        let mut f = std::fs::File::from(f);
        io::Write::write_all(&mut f, &[c[2], c[1], c[0], c[3]])?;
        self.once(key, f.into(), (1, 1), c[3] == 255);
        Ok(())
    }
    /// A finished picture (BGRA in a file in memory). The window manager copies it, then it is gone: a wallpaper needs no memory here
    pub fn once(&mut self, key: u32, file: OwnedFd, px: (u32, u32), solid: bool) {
        let Some((object, view, size)) = self.surfaces.get(&key).map(|s| (s.object, s.view, s.size)) else { return };
        let (pool, buffer) = (self.new(Is::Dead), self.new(Is::Once));
        self.wire.send_with(self.globals["wl_shm"], 0, &[A::U(pool), A::U(px.0 * px.1 * 4)], file);
        self.wire.send(pool, 0, &[A::U(buffer), A::U(0), A::U(px.0), A::U(px.1), A::U(px.0 * 4), A::U(u32::from(solid))]);
        self.wire.send(pool, 1, &[]);
        if view != 0 { self.wire.send(view, 2, &[A::U(size.0), A::U(size.1)]) }
        self.wire.send(object, 1, &[A::U(buffer), A::U(0), A::U(0)]);
        self.wire.send(object, 9, &[A::U(0), A::U(0), A::U(px.0), A::U(px.1)]);
        self.wire.send(object, 6, &[]);
    }

    // ---- what is copied and dragged

    fn forget(&mut self, offer: u32) { if self.offers.remove(&offer).is_some() { self.objects.remove(&offer); self.wire.send(offer, 2, &[]) } }
    fn what(&self, drag: bool) -> u32 { if !drag { self.selection } else if self.drag.0 != 0 { self.drag.0 } else { self.dropped } }
    /// The kinds in which there is something in the clipboard, or in what is dragged over us
    pub fn kinds(&self, drag: bool) -> &[String] { self.offers.get(&self.what(drag)).map_or(&[], Vec::as_slice) }
    /// It comes out of this pipe
    pub fn want(&mut self, drag: bool, kind: &str) -> Option<OwnedFd> {
        let o = self.what(drag);
        self.offers.get(&o)?;
        let (r, w) = wire::pipe().ok()?;
        self.wire.send_with(o, 1, &[A::S(kind)], w);
        self.wire.flush().ok()?;
        Some(r)
    }
    /// Whether it may be let go here. We always say that we copy: then nobody deletes anything after it, moving is done by us
    pub fn accept(&mut self, kind: Option<&str>) {
        let (o, serial) = self.drag;
        if !self.offers.contains_key(&o) { return }
        // a missing text is a length of 0
        match kind { Some(k) => self.wire.send(o, 0, &[A::U(serial), A::S(k)]), None => self.wire.send(o, 0, &[A::U(serial), A::U(0)]) }
        let n = if kind.is_some() { 1 } else { 0 };
        self.wire.send(o, 4, &[A::U(n), A::U(n)]);
    }
    /// All of it was read
    pub fn finish(&mut self) { let o = std::mem::take(&mut self.dropped); if self.offers.contains_key(&o) { self.wire.send(o, 3, &[]); self.forget(o) } }
    /// Offers something; Said::Send asks for it. drag: from this surface, with this picture. Else it goes into the clipboard
    pub fn give(&mut self, kinds: &[&str], drag: Option<(u32, u32)>) -> u32 {
        let (Some(m), true) = (self.has("wl_data_device_manager"), self.device != 0) else { return 0 };
        let id = self.new(Is::Source);
        self.wire.send(m, 0, &[A::U(id)]);
        for k in kinds { self.wire.send(id, 0, &[A::S(k)]) }
        if let Some((from, picture)) = drag {
            let o = |k: u32| self.surfaces.get(&k).map_or(0, |s| s.object);
            let (from, picture) = (o(from), o(picture));
            self.wire.send(id, 2, &[A::U(1 | 2)]);
            self.wire.send(self.device, 0, &[A::U(id), A::U(from), A::U(picture), A::U(self.press)]);
        } else { self.wire.send(self.device, 1, &[A::U(id), A::U(self.serial)]) }
        id
    }
    /// Another size or place
    pub fn change(&mut self, key: u32, size: (u32, u32), margin: [i32; 4]) {
        let Some(s) = self.surfaces.get(&key) else { return };
        let (role, object) = (s.role, s.object);
        self.wire.send(role, 0, &[A::U(size.0), A::U(size.1)]);
        self.wire.send(role, 3, &margin.map(|m| A::U(m as u32)));
        self.wire.send(object, 6, &[]);
    }
    pub fn close(&mut self, key: u32) {
        let Some(s) = self.surfaces.remove(&key) else { return };
        if self.over == key { self.over = 0 }
        let mut kill = |id: u32, code: u16| if id != 0 { self.wire.send(id, code, &[]); self.objects.insert(id, Is::Dead); };
        kill(s.exact, 0); kill(s.view, 0); kill(s.role, if s.under == 0 { 7 } else { 0 }); kill(s.object, 0);
        for b in s.buffers { kill(b.0, 0) }
        // SAFETY: our own memory, and nobody has it any more
        if !s.room.is_null() { unsafe { libc::munmap(s.room.cast(), s.bytes) }; }
    }
    pub fn size(&self, key: u32) -> (u32, u32) { self.surfaces.get(&key).map_or((0, 0), |s| s.size) }
    pub fn monitor(&self, key: u32) -> u32 { self.surfaces.get(&key).map_or(0, |s| s.monitor) }
    pub fn over(&self) -> u32 { self.over }
    pub fn scale(&self, key: u32) -> f32 { self.surfaces.get(&key).map_or(1.0, |s| s.scale as f32 / 120.0) }
    /// How many pixels a surface has
    pub fn pixels(&self, key: u32) -> (u32, u32) { let (s, (w, h)) = (self.scale(key), self.size(key)); (((w as f32 * s).round() as u32).max(1), ((h as f32 * s).round() as u32).max(1)) }

    /// Shows a picture (premultiplied RGBA) at this place of the surface; from, wide in pixels. false: both pictures are in use, Said::Free comes
    pub fn show(&mut self, key: u32, data: &[u8], from: u32, wide: u32, whole: bool) -> io::Result<Option<usize>> {
        let px = self.pixels(key);
        let Some(s) = self.surfaces.get(&key).filter(|s| s.ready) else { return Ok(None) };
        if s.pixels != px { self.memory(key, px)? }
        let s = self.surfaces.get_mut(&key).expect("it was there");
        let Some(n) = s.buffers.iter().position(|b| !b.1) else { return Ok(None) };
        let one = s.bytes / 2;
        // SAFETY: inside of our own memory; the window manager does not read this half now
        let room = unsafe { std::slice::from_raw_parts_mut(s.room.add(n * one), one) };
        for (y, line) in data.chunks_exact(wide as usize * 4).enumerate().take(px.1 as usize) {
            for (t, f) in room[(y * px.0 as usize + from as usize) * 4..][..wide as usize * 4].chunks_exact_mut(4).zip(line.chunks_exact(4)) { t.copy_from_slice(&[f[2], f[1], f[0], f[3]]) }
        }
        s.buffers[n].1 = true;
        let (object, view, size, buffer, scale) = (s.object, s.view, s.size, s.buffers[n].0, s.scale);
        if view != 0 { self.wire.send(view, 2, &[A::U(size.0), A::U(size.1)]) } else { self.wire.send(object, 8, &[A::U(scale / 120)]) }
        let shift = std::mem::take(&mut s.shift);
        self.wire.send(object, 1, &[A::U(buffer), A::U(shift.0 as u32), A::U(shift.1 as u32)]);
        self.wire.send(object, 9, &[A::U(if whole { 0 } else { from }), A::U(0), A::U(if whole { px.0 } else { wide }), A::U(px.1)]);
        self.wire.send(object, 6, &[]);
        self.wire.flush()?;
        Ok(Some(n))
    }
    /// One clear pixel for all of it: only there to be clicked on
    pub fn glass(&mut self, key: u32) -> io::Result<()> {
        if let Some(s) = self.surfaces.get_mut(&key) && s.view != 0 { s.scale = 120; let (size, view) = (s.size, s.view); if s.pixels != (1, 1) { self.memory(key, (1, 1))? } let s = &self.surfaces[&key]; let (o, b) = (s.object, s.buffers[0].0); self.wire.send(view, 2, &[A::U(size.0), A::U(size.1)]); self.wire.send(o, 1, &[A::U(b), A::U(0), A::U(0)]); self.wire.send(o, 9, &[A::U(0), A::U(0), A::U(1), A::U(1)]); self.wire.send(o, 6, &[]); return self.wire.flush() }
        let px = self.pixels(key);
        self.show(key, &vec![0; (px.0 * px.1 * 4) as usize], 0, px.0, true).map(|_| ())
    }
    fn memory(&mut self, key: u32, px: (u32, u32)) -> io::Result<()> {
        let one = (px.0 * px.1 * 4) as usize;
        let (old, buffers) = { let s = &self.surfaces[&key]; ((s.room, s.bytes), s.buffers) };
        // SAFETY: a file in memory that only we and the window manager have, and its pages
        let (fd, room) = unsafe {
            if !old.0.is_null() { libc::munmap(old.0.cast(), old.1); }
            let fd = libc::memfd_create(c"floppaos-shell".as_ptr(), libc::MFD_CLOEXEC);
            if fd < 0 { return Err(io::Error::last_os_error()) }
            let fd2 = OwnedFd::from_raw_fd(fd);
            if libc::ftruncate(fd, (one * 2) as i64) != 0 { return Err(io::Error::last_os_error()) }
            let p = libc::mmap(std::ptr::null_mut(), one * 2, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0);
            if p == libc::MAP_FAILED { return Err(io::Error::last_os_error()) }
            (fd2, p.cast::<u8>())
        };
        for b in buffers { if b.0 != 0 { self.wire.send(b.0, 0, &[]); self.objects.insert(b.0, Is::Dead); } }
        let pool = self.new(Is::Dead);
        self.wire.send_with(self.globals["wl_shm"], 0, &[A::U(pool), A::U((one * 2) as u32)], fd);
        let mut b = [(0, false); 2];
        for (n, b) in b.iter_mut().enumerate() {
            b.0 = self.new(Is::Buffer(key, n));
            self.wire.send(pool, 0, &[A::U(b.0), A::U((n * one) as u32), A::U(px.0), A::U(px.1), A::U(px.0 * 4), A::U(0)]);
        }
        self.wire.send(pool, 1, &[]);
        let s = self.surfaces.get_mut(&key).expect("it was there");
        (s.room, s.bytes, s.buffers, s.pixels) = (room, one * 2, b, px);
        Ok(())
    }
    /// With a token: this surface gets the keyboard
    pub fn front(&mut self, key: u32, token: &str) { if let (Some(a), Some(o)) = (self.has("xdg_activation_v1"), self.surfaces.get(&key).map(|s| s.object)) { self.wire.send(a, 2, &[A::S(token), A::U(o)]) } }
    /// Asks for a token from the last click; it comes as Said::Token. false: there will be none
    pub fn token(&mut self, key: u32) -> bool {
        let (Some(a), Some(seat), Some(o)) = (self.has("xdg_activation_v1"), self.has("wl_seat"), self.surfaces.get(&key).map(|s| s.object)) else { return false };
        let t = self.new(Is::Token);
        self.wire.send(a, 1, &[A::U(t)]);
        self.wire.send(t, 0, &[A::U(self.serial), A::U(seat)]);
        self.wire.send(t, 2, &[A::U(o)]);
        self.wire.send(t, 3, &[]);
        self.wire.flush().is_ok()
    }
}
