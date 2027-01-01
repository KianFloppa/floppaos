// SPDX-License-Identifier: GPL-3.0-or-later
//! All windows, desktops and monitors as KWin tells them (org_kde_plasma_window_management and its friends), and what can be asked of them.

use crate::wire::{self, A, Wire, Words};
use std::collections::HashMap;
use std::io;
use std::os::fd::OwnedFd;

pub const ACTIVE: u32 = 0x1;
pub const MINIMIZED: u32 = 0x2;
pub const MAXIMIZED: u32 = 0x4;
pub const FULLSCREEN: u32 = 0x8;
pub const ABOVE: u32 = 0x10;
pub const BELOW: u32 = 0x20;
pub const EVERYWHERE: u32 = 0x40;
pub const ATTENTION: u32 = 0x80;
pub const CAN_CLOSE: u32 = 0x100;
pub const CAN_MINIMIZE: u32 = 0x200;
pub const CAN_MAXIMIZE: u32 = 0x400;
pub const CAN_FULLSCREEN: u32 = 0x800;
pub const NOT_HERE: u32 = 0x1000;
pub const CAN_MOVE: u32 = 0x8000;
pub const CAN_RESIZE: u32 = 0x10000;
pub const CAN_DESKTOP: u32 = 0x20000;
pub const NO_BORDER: u32 = 0x80000;
pub const CAN_BORDER: u32 = 0x100000;
pub const HIDDEN: u32 = 0x200000;

/// What we use, and the newest version of it that we know
const KNOWN: [(&str, u32); 5] = [("org_kde_plasma_window_management", 21), ("org_kde_plasma_virtual_desktop_management", 4), ("wl_output", 4), ("zxdg_output_manager_v1", 3), ("org_kde_plasma_activation_feedback", 1)];

#[derive(Clone, Copy, PartialEq)]
enum Is { Registry, Ready, Manager, Window, Desktops, Desktop, Monitor, MonitorsMore, MonitorMore, Starts, Start }

#[derive(Default, Clone, PartialEq, Debug)]
pub struct Window {
    pub uuid: String,
    pub title: String,
    pub app: String,
    /// the first half of WM_CLASS of an X11 window
    pub class: String,
    pub pid: u32,
    pub flags: u32,
    pub desktops: Vec<String>,
    /// from the theme; or a picture that has to be asked for (counts up with every new one)
    pub icon: String,
    pub picture: u32,
    pub parent: u32,
    pub at: (i32, i32, u32, u32),
    pub painted: bool,
    /// when it was the active one the last time, counted
    pub used: u32,
    /// everything about it has come
    ready: bool,
}

#[derive(Default, Clone, Debug)]
pub struct Monitor {
    global: u32,
    more: u32,
    pub name: String,
    pub at: (i32, i32, i32, i32),
    /// xdg-output knows better than the monitor itself: with scaling only that one is right
    exact: bool,
}

#[derive(Default, Clone, Debug)]
pub struct Desktop {
    object: u32,
    pub id: String,
    pub name: String,
    pub active: bool,
    /// the monitors that show it
    on: Vec<String>,
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum What { Nothing, Title, Much }

pub struct Windows {
    wire: Wire,
    objects: HashMap<u32, Is>,
    /// 0: KWin did not offer it
    manager: u32,
    version: u32,
    desktops_by: u32,
    monitors_by: u32,
    pub all: Vec<(u32, Window)>,
    pub desktops: Vec<Desktop>,
    pub monitors: Vec<(u32, Monitor)>,
    /// apps that are being started and have no window yet
    pub starting: Vec<(u32, String)>,
    turns: u32,
    /// how many answers are still to come until the picture is whole
    ready: u8,
}

impl Windows {
    pub fn open() -> io::Result<Windows> {
        let mut wire = Wire::open()?;
        let (registry, sync) = (wire.id(), wire.id());
        wire.send(1, 1, &[A::U(registry)]);
        wire.send(1, 0, &[A::U(sync)]);
        wire.flush()?;
        Ok(Windows { wire, objects: HashMap::from([(registry, Is::Registry), (sync, Is::Ready)]), manager: 0, version: 0, desktops_by: 0, monitors_by: 0, all: vec![], desktops: vec![], monitors: vec![], starting: vec![], turns: 0, ready: 2 })
    }

    pub fn fd(&self) -> i32 { self.wire.fd() }
    pub fn waits(&self) -> bool { self.wire.waits() }
    pub fn whole(&self) -> bool { self.ready == 0 }
    /// KWin shows its windows only to programs that it knows
    pub fn allowed(&self) -> bool { self.manager != 0 }
    pub fn flush(&mut self) -> io::Result<()> { self.wire.flush() }

    /// Takes in what KWin has said
    pub fn hear(&mut self) -> io::Result<What> {
        self.wire.fill()?;
        let (all, mut what, mut bad) = (self.wire.take()?, What::Nothing, false);
        wire::each(&all, |who, code, words| match self.one(who, code, words) {
            None => bad = true,
            Some(What::Much) => what = What::Much,
            Some(What::Title) if what == What::Nothing => what = What::Title,
            _ => {}
        });
        self.wire.flush()?;
        if bad { Err(io::ErrorKind::ConnectionReset.into()) } else { Ok(what) }
    }

    fn new(&mut self, is: Is) -> u32 {
        let id = self.wire.id();
        self.objects.insert(id, is);
        id
    }
    fn sync(&mut self) {
        let id = self.new(Is::Ready);
        self.wire.send(1, 0, &[A::U(id)]);
    }
    fn bind(&mut self, registry: u32, global: u32, name: &str, version: u32, is: Is) -> u32 {
        let id = self.new(is);
        self.wire.send(registry, 0, &[A::U(global), A::S(name), A::U(version), A::U(id)]);
        id
    }
    fn measure(&mut self, monitor: u32) {
        if self.monitors_by == 0 {
            return;
        }
        let id = self.new(Is::MonitorMore);
        self.wire.send(self.monitors_by, 1, &[A::U(id), A::U(monitor)]);
        if let Some(m) = self.monitors.iter_mut().find(|m| m.0 == monitor) {
            m.1.more = id;
        }
    }

    /// None: KWin says that we did something wrong, the connection is over
    fn one(&mut self, who: u32, code: u16, mut w: Words) -> Option<What> {
        use What::*;
        if who == 1 {
            if code == 0 {
                let (at, no, why) = (w.u(), w.u(), w.s());
                eprintln!("tasks: Wayland: {why} ({at}, {no})");
                return None;
            }
            let id = w.u();
            self.objects.remove(&id);
            self.wire.gone(id);
            return Some(Nothing);
        }
        let Some(is) = self.objects.get(&who).copied() else { return Some(Nothing) };
        Some(match (is, code) {
            (Is::Registry, 0) => {
                let (global, name, version) = (w.u(), w.s(), w.u());
                let Some(k) = KNOWN.iter().position(|k| k.0 == name) else { return Some(Nothing) };
                let version = version.min(KNOWN[k].1);
                match k {
                    0 if version >= 13 && self.manager == 0 => { self.manager = self.bind(who, global, &name, version, Is::Manager); self.version = version; }
                    1 if self.desktops_by == 0 => self.desktops_by = self.bind(who, global, &name, version, Is::Desktops),
                    2 => {
                        let id = self.bind(who, global, &name, version, Is::Monitor);
                        self.monitors.push((id, Monitor { global, ..Default::default() }));
                        self.measure(id);
                    }
                    3 if self.monitors_by == 0 => {
                        self.monitors_by = self.bind(who, global, &name, version, Is::MonitorsMore);
                        for m in self.monitors.iter().map(|m| m.0).collect::<Vec<_>>() { self.measure(m) }
                    }
                    4 => drop(self.bind(who, global, &name, version, Is::Starts)),
                    _ => {}
                }
                Nothing
            }
            (Is::Starts, _) => { self.objects.insert(w.u(), Is::Start); Nothing }
            (Is::Start, 0) => { let app = w.s(); self.starting.retain(|s| s.0 != who); self.starting.push((who, app)); Much }
            (Is::Start, _) => { self.wire.send(who, 0, &[]); self.objects.remove(&who); self.starting.retain(|s| s.0 != who); Much }
            (Is::Registry, 1) => {
                let global = w.u();
                let Some(i) = self.monitors.iter().position(|m| m.1.global == global) else { return Some(Nothing) };
                let (id, m) = self.monitors.remove(i);
                if m.more != 0 { self.wire.send(m.more, 0, &[]) }
                self.wire.send(id, 0, &[]);
                self.objects.remove(&id);
                self.objects.remove(&m.more);
                Much
            }
            (Is::Ready, _) => {
                // the first answer comes after the list of what there is, the second after all windows
                self.ready = self.ready.saturating_sub(1);
                if self.ready > 0 { self.sync() }
                Much
            }
            (Is::Manager, 4) => {
                let (_, uuid) = (w.u(), w.s());
                let id = self.new(Is::Window);
                self.wire.send(who, 2, &[A::U(id), A::S(&uuid)]);
                self.all.push((id, Window { uuid, ..Default::default() }));
                // the windows of the start are only whole when they have told about themselves
                if self.ready == 1 { self.ready = 2 }
                Nothing
            }
            (Is::Window, 5) => {
                self.wire.send(who, 7, &[]);
                // the number stays taken until KWin has forgotten it too
                self.objects.remove(&who);
                let i = self.all.iter().position(|x| x.0 == who)?;
                let gone = self.all.remove(i).1;
                self.all.iter_mut().filter(|x| x.1.parent == who).for_each(|x| x.1.parent = 0);
                if gone.ready { Much } else { Nothing }
            }
            (Is::Window, _) => {
                let x = &mut self.all.iter_mut().find(|x| x.0 == who)?.1;
                let before = (x.flags, x.parent, x.painted, x.pid);
                match code {
                    0 => {
                        let t = w.s();
                        if t == x.title { return Some(Nothing) }
                        x.title = t;
                        return Some(if x.ready { Title } else { Nothing });
                    }
                    1 => { let t = w.s(); let new = t != x.app; x.app = t; return Some(if new && x.ready { Much } else { Nothing }) }
                    2 => {
                        x.flags = w.u();
                        if x.flags & ACTIVE != 0 && before.0 & ACTIVE == 0 { self.turns += 1; x.used = self.turns }
                    }
                    4 => { x.icon = w.s(); return Some(if x.ready { Much } else { Nothing }) }
                    6 => { x.ready = true; return Some(Much) }
                    7 => x.parent = w.u(),
                    8 => {
                        // a window that is dragged says this for every step: only the monitor counts, and that is looked at when it is told
                        let at = (w.i(), w.i(), w.u(), w.u());
                        if at == x.at { return Some(Nothing) }
                        let was = std::mem::replace(&mut x.at, at);
                        let ready = x.ready;
                        return Some(if ready && self.monitor(was) != self.monitor(at) { Much } else { Nothing });
                    }
                    9 => { x.picture += 1; x.icon.clear(); return Some(if x.ready { Much } else { Nothing }) }
                    10 => x.pid = w.u(),
                    11 => {
                        let d = w.s();
                        if !x.desktops.contains(&d) { x.desktops.push(d) }
                        return Some(if x.ready { Much } else { Nothing });
                    }
                    12 => { let d = w.s(); x.desktops.retain(|o| *o != d); return Some(if x.ready { Much } else { Nothing }) }
                    16 => { x.class = w.s(); return Some(if x.ready { Much } else { Nothing }) }
                    18 => x.painted = true,
                    _ => {}
                }
                if x.ready && before != (x.flags, x.parent, x.painted, x.pid) { Much } else { Nothing }
            }
            (Is::Desktops, 0) => {
                let (name, at) = (w.s(), w.u() as usize);
                if self.desktops.iter().any(|d| d.id == name) { return Some(Nothing) }
                let id = self.new(Is::Desktop);
                self.wire.send(who, 0, &[A::U(id), A::S(&name)]);
                self.desktops.insert(at.min(self.desktops.len()), Desktop { object: id, id: name, ..Default::default() });
                if self.ready == 1 { self.ready = 2 }
                Much
            }
            (Is::Desktops, 1) => { let id = w.s(); self.desktops.retain(|d| d.id != id); Much }
            (Is::Desktop, 6) => {
                let (at, from) = (w.u() as usize, self.desktops.iter().position(|d| d.object == who));
                let Some(from) = from else { return Some(Nothing) };
                let d = self.desktops.remove(from);
                self.desktops.insert(at.min(self.desktops.len()), d);
                Much
            }
            (Is::Desktop, _) => {
                let Some(i) = self.desktops.iter().position(|d| d.object == who) else { return Some(Nothing) };
                match code {
                    1 => self.desktops[i].name = w.s(),
                    2 => self.desktops[i].active = true,
                    3 => self.desktops[i].active = false,
                    5 => drop(self.desktops.remove(i)),
                    7 => {
                        let m = w.s();
                        self.desktops.iter_mut().for_each(|d| d.on.retain(|o| *o != m));
                        self.desktops[i].on.push(m);
                    }
                    _ => return Some(Nothing),
                }
                Much
            }
            (Is::Monitor, _) => {
                let m = &mut self.monitors.iter_mut().find(|m| m.0 == who)?.1;
                match code {
                    0 if !m.exact => (m.at.0, m.at.1) = (w.i(), w.i()),
                    1 if !m.exact && w.u() & 1 != 0 => (m.at.2, m.at.3) = (w.i(), w.i()),
                    4 => m.name = w.s(),
                    _ => return Some(Nothing),
                }
                Much
            }
            (Is::MonitorMore, _) => {
                let Some((_, m)) = self.monitors.iter_mut().find(|m| m.1.more == who) else { return Some(Nothing) };
                match code {
                    0 => { m.exact = true; (m.at.0, m.at.1) = (w.i(), w.i()); }
                    1 => { m.exact = true; (m.at.2, m.at.3) = (w.i(), w.i()); }
                    3 if m.name.is_empty() => m.name = w.s(),
                    _ => return Some(Nothing),
                }
                Much
            }
            _ => Nothing,
        })
    }

    // ---- questions

    /// The monitor that shows the most of it, or the nearest one
    pub fn monitor(&self, at: (i32, i32, u32, u32)) -> &str {
        let (l, t, r, b) = (i64::from(at.0), i64::from(at.1), i64::from(at.0) + i64::from(at.2), i64::from(at.1) + i64::from(at.3));
        self.monitors.iter().map(|(_, m)| {
            let (ml, mt, mr, mb) = (i64::from(m.at.0), i64::from(m.at.1), i64::from(m.at.0) + i64::from(m.at.2), i64::from(m.at.1) + i64::from(m.at.3));
            let (w, h) = (r.min(mr) - l.max(ml), b.min(mb) - t.max(mt));
            (if w > 0 && h > 0 { w * h } else { w.min(0) + h.min(0) - 1 }, m)
        }).reduce(|a, b| if b.0 > a.0 { b } else { a }).map_or("", |m| &m.1.name)
    }

    pub fn desktop(&self) -> &str { self.desktops.iter().find(|d| d.active).or(self.desktops.first()).map_or("", |d| &d.id) }
    /// Each monitor can show another one
    pub fn desktop_on(&self, monitor: &str) -> &str { self.desktops.iter().find(|d| d.on.iter().any(|o| o == monitor)).map_or_else(|| self.desktop(), |d| &d.id) }

    /// The window that a dialog belongs to; itself when it is no dialog
    pub fn leader(&self, id: u32) -> u32 {
        let mut now = id;
        // a circle would be KWin's mistake, but it must not be our end
        for _ in 0..16 {
            match self.get(now).map_or(0, |w| w.parent) {
                0 => break,
                p if self.get(p).is_none() => break,
                p => now = p,
            }
        }
        now
    }
    pub fn get(&self, id: u32) -> Option<&Window> { self.all.iter().find(|w| w.0 == id).map(|w| &w.1) }
    pub fn find(&self, uuid: &str) -> Option<u32> { self.all.iter().find(|w| w.1.uuid == uuid).map(|w| w.0) }
    /// What belongs into the taskbar
    pub fn shown(&self) -> impl Iterator<Item = (u32, &Window)> {
        self.all.iter().filter(|(id, w)| w.ready && w.flags & NOT_HERE == 0 && self.leader(*id) == *id).map(|(id, w)| (*id, w))
    }
    /// It and its dialogs
    pub fn family(&self, id: u32) -> impl Iterator<Item = (u32, &Window)> { self.all.iter().filter(move |w| self.leader(w.0) == id).map(|(id, w)| (*id, w)) }

    // ---- orders

    pub fn set(&mut self, id: u32, flag: u32, on: bool) { self.wire.send(id, 0, &[A::U(flag), A::U(if on { flag } else { 0 })]); }
    pub fn flip(&mut self, id: u32, flag: u32) {
        let on = self.get(id).is_some_and(|w| w.flags & flag != 0);
        self.set(id, flag, !on);
    }
    /// To the front, or its dialog when that wants something
    pub fn activate(&mut self, id: u32) {
        let to = self.family(id).filter(|(i, w)| *i != id && w.flags & ATTENTION != 0).map(|w| w.0).next().or_else(|| self.family(id).max_by_key(|(i, w)| (w.used, *i == id)).map(|w| w.0)).unwrap_or(id);
        if self.get(id).is_some_and(|w| w.flags & MINIMIZED != 0) {
            self.set(id, MINIMIZED, false);
        }
        self.set(to, ACTIVE, true);
    }
    pub fn close(&mut self, id: u32) { self.wire.send(id, 4, &[]); }
    pub fn drag(&mut self, id: u32, size: bool) {
        self.activate(id);
        self.wire.send(id, if size { 6 } else { 5 }, &[]);
    }
    pub fn enter(&mut self, id: u32, desktop: &str) {
        if self.desktops.iter().any(|d| d.id == desktop) {
            self.wire.send(id, 9, &[A::S(desktop)]);
        }
    }
    pub fn leave(&mut self, id: u32, desktop: &str) { self.wire.send(id, 11, &[A::S(desktop)]); }
    /// "all", "new", or the id of one
    pub fn to_desktop(&mut self, id: u32, to: &str) {
        let was = self.get(id).map(|w| w.desktops.clone()).unwrap_or_default();
        match to {
            // on none of them means on all
            "all" => {}
            "new" => self.wire.send(id, 10, &[]),
            to if !self.desktops.iter().any(|d| d.id == to) => return,
            to => self.enter(id, to),
        }
        for d in was.iter().filter(|d| *d != to) {
            self.leave(id, d);
        }
    }
    pub fn show_desktop(&mut self, desktop: &str) {
        if let Some(o) = self.desktops.iter().find(|d| d.id == desktop).map(|d| d.object) {
            self.wire.send(o, 0, &[]);
        }
    }
    pub fn to_monitor(&mut self, id: u32, name: &str) {
        if let Some(m) = self.monitors.iter().find(|m| m.1.name == name).map(|m| m.0).filter(|_| self.version >= 15) {
            self.wire.send(id, 14, &[A::U(m)]);
        }
    }
    /// KWin writes the picture into the file
    pub fn picture(&mut self, id: u32, into: OwnedFd) { self.wire.send_file(id, 8, into); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    /// A pretend KWin's words
    fn say(who: u32, code: u16, words: &[A]) -> Vec<u8> {
        let mut b = vec![];
        for w in words {
            match w {
                A::U(n) => b.extend(n.to_ne_bytes()),
                A::S(t) => { b.extend((t.len() as u32 + 1).to_ne_bytes()); b.extend(t.as_bytes()); b.resize(b.len() / 4 * 4 + 4, 0); }
            }
        }
        let mut o = who.to_ne_bytes().to_vec();
        o.extend(((b.len() as u32 + 8) << 16 | u32::from(code)).to_ne_bytes());
        o.extend(b);
        o
    }

    #[test]
    fn a_whole_start() {
        use std::io::Write;
        let d = std::env::temp_dir().join(format!("tasks-test-{}", std::process::id()));
        let l = UnixListener::bind(&d).unwrap();
        // SAFETY: the only test that touches it
        unsafe { std::env::set_var("WAYLAND_DISPLAY", &d) };
        let mut w = Windows::open().unwrap();
        let (mut k, _) = l.accept().unwrap();
        std::fs::remove_file(&d).unwrap();
        let mut hear = |w: &mut Windows, l: &[Vec<u8>]| { k.write_all(&l.concat()).unwrap(); w.hear().unwrap() };
        hear(&mut w, &[say(2, 0, &[A::U(1), A::S("org_kde_plasma_window_management"), A::U(30)]), say(2, 0, &[A::U(2), A::S("wl_output"), A::U(4)]), say(2, 0, &[A::U(3), A::S("wl_seat"), A::U(4)]), say(3, 0, &[A::U(0)]), say(1, 1, &[A::U(3)])]);
        assert!(w.allowed() && !w.whole() && w.version == 21);
        let (m, o) = (w.manager, w.monitors[0].0);
        // two windows, one is a dialog of the other
        hear(&mut w, &[say(m, 4, &[A::U(0), A::S("a")]), say(m, 4, &[A::U(0), A::S("b")])]);
        let (a, b) = (w.all[0].0, w.all[1].0);
        hear(&mut w, &[say(o, 0, &[A::U(0), A::U(0)]), say(o, 1, &[A::U(1), A::U(1920), A::U(1080)]), say(o, 4, &[A::S("DP-1")])]);
        assert_eq!(hear(&mut w, &[say(a, 0, &[A::S("Title")]), say(a, 1, &[A::S("app")]), say(a, 8, &[A::U(5), A::U(5), A::U(100), A::U(100)]), say(a, 6, &[]), say(b, 7, &[A::U(a)]), say(b, 2, &[A::U(ACTIVE | ATTENTION)]), say(b, 6, &[])]), What::Much);
        assert_eq!(w.shown().map(|w| w.1.title.as_str()).collect::<Vec<_>>(), ["Title"]);
        assert_eq!((w.leader(b), w.monitor(w.get(a).unwrap().at), w.monitor((-50, 5000, 10, 10))), (a, "DP-1", "DP-1"));
        assert_eq!(hear(&mut w, &[say(a, 0, &[A::S("New")])]), What::Title);
        assert_eq!(hear(&mut w, &[say(a, 0, &[A::S("New")]), say(a, 8, &[A::U(6), A::U(5), A::U(100), A::U(100)])]), What::Nothing);
        // the window of the dialog goes: the dialog is a window of its own now
        hear(&mut w, &[say(a, 5, &[])]);
        assert_eq!(w.shown().map(|w| w.0).collect::<Vec<_>>(), [b]);
        // its number is only used again after KWin said so; late words for it do no harm
        assert_eq!(hear(&mut w, &[say(a, 0, &[A::S("late")])]), What::Nothing);
        hear(&mut w, &[say(1, 1, &[A::U(a)]), say(m, 4, &[A::U(0), A::S("c")])]);
        assert_eq!(w.all[1].0, a);
        k.write_all(&say(1, 0, &[A::U(1), A::U(2), A::S("no")])).unwrap();
        assert!(w.hear().is_err());
    }
}
