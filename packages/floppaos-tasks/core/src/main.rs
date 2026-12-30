// SPDX-License-Identifier: GPL-3.0-or-later
//! The apps in the taskbar: which windows there are, which app each belongs to, what is pinned, numbers and progress on the icons. It sleeps
//! until something changes and says everything as one line of JSON. What it says and takes is written in docs/floppa-desktop.md.

mod apps;
mod badges;
mod files;
mod icons;
mod recent;
mod sound;
mod watch;
mod windows;
mod wire;

use apps::{Apps, Who};
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::{What, Window, Windows};

/// What belongs together comes within this time
const GATHER: Duration = Duration::from_millis(3);
/// Not more lines than a screen has pictures; new titles only a few times a second: some games write their frames per second there
const GAP: Duration = Duration::from_millis(16);
const TITLES: Duration = Duration::from_millis(250);
/// KWin starts again: so long the taskbar stays as it was
const HOLD: Duration = Duration::from_secs(3);

struct Set { group: bool, desk: bool, here: String, minimize: bool }

struct Core {
    windows: Option<Windows>,
    /// next try to reach KWin, and how long to wait after that
    retry: Option<(Instant, Duration)>,
    hold: Option<Instant>,
    apps: Apps,
    badges: badges::Badges,
    sound: sound::Sound,
    recents: recent::Recents,
    icons: icons::Icons,
    watch: watch::Watch,
    changed: watch::Changed,
    /// files have changed, more may follow: when to look
    look: Option<Instant>,
    set: Set,
    ready: bool,
    pins: Vec<(String, Option<Rc<Who>>)>,
    order: Vec<String>,
    who: HashMap<String, (String, String, Rc<Who>)>,
    /// menu, last files, places of an app
    more: HashMap<String, Rc<[Value; 3]>>,
    said: String,
    last: Instant,
    due: Option<Instant>,
    out: Out,
}

/// The taskbar can be busy. Then it gets the newest state next, not all that it has missed
#[derive(Default)]
struct Out { now: VecDeque<u8>, next: Option<String> }

impl Out {
    fn say(&mut self, line: &str) {
        if self.now.is_empty() { self.now.extend(line.bytes().chain([b'\n'])) } else { self.next = Some(line.into()) }
        self.flush();
    }
    fn flush(&mut self) {
        while !self.now.is_empty() {
            let part = self.now.as_slices().0;
            // SAFETY: what is there and not more
            let n = unsafe { libc::write(1, part.as_ptr().cast(), part.len()) };
            if n > 0 {
                self.now.drain(..n as usize);
                if self.now.is_empty() && let Some(l) = self.next.take() { self.now.extend(l.bytes().chain([b'\n'])) }
                continue;
            }
            match std::io::Error::last_os_error().kind() {
                std::io::ErrorKind::WouldBlock => return,
                std::io::ErrorKind::Interrupted => {}
                _ => std::process::exit(0), // nobody listens any more
            }
        }
    }
}

/// The pins of KDE's own taskbar
fn kde_pins() -> Vec<String> {
    let i = files::read("plasma-org.kde.plasma.desktop-appletsrc");
    let mut found: Vec<_> = i.iter().filter(|(_, v)| v.get("plugin").is_some_and(|p| p == "org.kde.plasma.icontasks" || p == "org.kde.plasma.taskmanager")).filter_map(|(g, _)| Some((g, i.get(&format!("{g}][Configuration][General"))?.get("launchers")?))).collect();
    found.sort();
    found.first().map(|(_, l)| files::list(l, ',')).unwrap_or_default()
}

impl Core {
    fn new() -> Core {
        let mut recents = recent::Recents::default();
        recents.load();
        let mut c = Core {
            windows: None, retry: None, hold: Some(Instant::now() + HOLD), apps: Apps::load(), badges: badges::Badges::open(), sound: sound::Sound::open(), recents, icons: icons::Icons::default(), watch: watch::Watch::new(), changed: Default::default(), look: None,
            set: Set { group: true, desk: false, here: String::new(), minimize: true }, ready: false, pins: vec![], order: vec![], who: HashMap::new(), more: HashMap::new(), said: String::new(), last: Instant::now() - TITLES, due: None, out: Out::default(),
        };
        c.connect(Duration::from_millis(50));
        c
    }

    // ---- KWin

    fn connect(&mut self, wait: Duration) {
        match Windows::open() {
            Ok(w) => (self.windows, self.retry) = (Some(w), None),
            Err(_) => self.retry = Some((Instant::now() + wait, (wait * 2).min(Duration::from_secs(5)))),
        }
    }
    fn lost(&mut self) {
        self.windows = None;
        self.hold = Some(Instant::now() + HOLD);
        self.retry = Some((Instant::now() + Duration::from_millis(50), Duration::from_millis(100)));
    }
    fn hear_windows(&mut self) {
        let Some(w) = &mut self.windows else { return };
        match w.hear() {
            Ok(what) => {
                if w.whole() { self.hold = None }
                self.touch(what);
            }
            Err(_) => self.lost(),
        }
    }

    // ---- telling

    fn touch(&mut self, what: What) {
        let gap = match what { What::Nothing => return, What::Title => TITLES, What::Much => GAP };
        let at = (Instant::now() + GATHER).max(self.last + gap);
        self.due = Some(self.due.map_or(at, |d| d.min(at)));
    }

    fn who(&mut self, w: &Window) -> Rc<Who> {
        if let Some((app, class, who)) = self.who.get(&w.uuid) && *app == w.app && *class == w.class { return who.clone() }
        let new = self.apps.window(&w.app, &w.class, w.pid);
        // the same for all its windows
        let new = self.who.values().find(|x| *x.2 == new).map_or_else(|| Rc::new(new), |x| x.2.clone());
        self.who.insert(w.uuid.clone(), (w.app.clone(), w.class.clone(), new.clone()));
        new
    }

    fn more(&mut self, a: &Who) -> Rc<[Value; 3]> {
        if let Some(m) = self.more.get(&a.id) { return m.clone() }
        let actions = if a.file.as_os_str().is_empty() { vec![] } else { self.apps.actions(&a.file) };
        let m = Rc::new([
            actions.iter().map(|x| json!({"id": x.id, "name": x.name, "icon": x.icon})).collect(),
            self.recents.of(&a.id, &a.name).map(|r| json!({"name": r.name, "url": r.url})).collect(),
            self.recents.places.iter().filter(|_| a.places).map(|p| json!({"name": p.name, "url": p.url, "icon": p.icon})).collect(),
        ]);
        self.more.insert(a.id.clone(), m.clone());
        m
    }

    fn say(&mut self) {
        self.due = None;
        if !self.ready || self.hold.is_some_and(|h| h > Instant::now()) { return }
        self.last = Instant::now();
        let line = self.state().to_string();
        if line != self.said {
            self.out.say(&line);
            self.said = line;
        }
    }

    fn state(&mut self) -> Value {
        let Some(windows) = self.windows.take() else {
            let apps: Vec<_> = self.pinned().into_iter().map(|a| self.app(&a, &a.id, true, vec![], None, false)).collect();
            return json!({"apps": apps, "desktops": [], "desktop": "", "screens": [], "pins": self.raw(), "wrong": "The window manager does not answer."});
        };
        // which windows, of whom
        let mut open: Vec<(Rc<Who>, u32)> = vec![];
        self.who.retain(|u, _| windows.all.iter().any(|w| w.1.uuid == *u));
        self.icons.keep(|u| windows.all.iter().any(|w| w.1.uuid == u));
        for (id, w) in windows.shown() {
            let a = self.who(w);
            if !self.order.contains(&a.id) { self.order.push(a.id.clone()) }
            open.push((a, id));
        }
        self.order.retain(|o| open.iter().any(|w| w.0.id == *o));
        let pids: Vec<u32> = open.iter().filter_map(|w| Some(windows.get(w.1)?.pid)).filter(|p| *p > 0).collect();
        let mut asks = vec![];

        let pins = self.pinned();
        let mut all: Vec<(Rc<Who>, bool)> = pins.iter().map(|p| (p.clone(), true)).collect();
        for id in &self.order {
            if let Some((a, _)) = open.iter().find(|w| w.0.id == *id).filter(|_| !pins.iter().any(|p| p.id == *id)) { all.push((a.clone(), false)) }
        }
        let starting: Vec<Rc<Who>> = windows.starting.iter().map(|s| self.apps.window(&s.1, "", 0)).filter(|w| !w.launcher.is_empty() && !open.iter().any(|o| o.0.id == w.id)).map(Rc::new).collect();
        for s in &starting { if !all.iter().any(|a| a.0.id == s.id) { all.push((s.clone(), false)) } }
        let mut apps = vec![];
        for (a, pinned) in all {
            let (mut list, mut icon, mut attention) = (vec![], None, false);
            for (_, id) in open.iter().filter(|w| w.0.id == a.id) {
                let Some(w) = windows.get(*id) else { continue };
                let screen = windows.monitor(w.at);
                if self.set.desk && w.flags & windows::EVERYWHERE == 0 && !w.desktops.is_empty() && !w.desktops.iter().any(|d| d == windows.desktop_on(screen)) { continue }
                if !self.set.here.is_empty() && screen != self.set.here { continue }
                let on = |f: u32| w.flags & f != 0;
                let family = |f: u32| windows.family(*id).any(|w| w.1.flags & f != 0);
                let (sound, muted) = self.sound.state(w.pid, &a.id, &a.name, &pids);
                let mut j = json!({
                    "id": w.uuid, "title": w.title, "pid": w.pid, "active": family(windows::ACTIVE), "minimized": on(windows::MINIMIZED), "maximized": on(windows::MAXIMIZED), "fullscreen": on(windows::FULLSCREEN), "above": on(windows::ABOVE), "below": on(windows::BELOW),
                    "attention": family(windows::ATTENTION), "border": !on(windows::NO_BORDER), "hidden": on(windows::HIDDEN), "desktops": w.desktops, "allDesktops": on(windows::EVERYWHERE) || w.desktops.is_empty(), "screen": screen, "ready": w.painted, "sound": sound, "muted": muted,
                    "canClose": on(windows::CAN_CLOSE), "canMinimize": on(windows::CAN_MINIMIZE), "canMaximize": on(windows::CAN_MAXIMIZE), "canFullscreen": on(windows::CAN_FULLSCREEN), "canMove": on(windows::CAN_MOVE), "canResize": on(windows::CAN_RESIZE), "canDesktop": on(windows::CAN_DESKTOP), "canBorder": on(windows::CAN_BORDER),
                });
                if let Some(v) = self.sound.volume(w.pid, &a.id, &a.name, &pids) { j["volume"] = v.into() }
                attention |= j["attention"] == true;
                if a.icon.is_empty() {
                    let i = if !w.icon.is_empty() || w.picture == 0 { w.icon.clone() } else {
                        match self.icons.of(&w.uuid, w.picture) { Ok(i) => i.into(), Err(ask) => { asks.extend(ask.map(|f| (*id, f))); String::new() } }
                    };
                    if icon.is_none() && !i.is_empty() { icon = Some(i.clone()) }
                    j["icon"] = i.into();
                }
                list.push(j);
            }
            let starts = starting.iter().any(|s| s.id == a.id);
            if list.is_empty() && !pinned && !starts { continue }
            if self.set.group || list.is_empty() {
                let mut j = self.app(&a, &a.id, pinned, list, icon, attention);
                if starts { j["starting"] = true.into() }
                apps.push(j);
                continue;
            }
            for w in list {
                let (key, icon, attention) = (format!("{}#{}", a.id, w["id"].as_str().unwrap_or_default()), w["icon"].as_str().map(String::from), w["attention"] == true);
                apps.push(self.app(&a, &key, pinned, vec![w], icon, attention));
            }
        }
        let state = json!({
            "apps": apps, "desktops": windows.desktops.iter().map(|d| json!({"id": d.id, "name": d.name})).collect::<Vec<_>>(), "desktop": windows.desktop(),
            "screens": windows.monitors.iter().map(|m| json!({"name": m.1.name, "desktop": windows.desktop_on(&m.1.name)})).collect::<Vec<_>>(), "pins": self.raw(),
            "wrong": if !windows.whole() { "The window manager does not answer." } else if !windows.allowed() { "The window manager does not show its windows to the taskbar." } else { "" },
        });
        self.windows = Some(windows);
        self.ask(asks);
        state
    }

    fn ask(&mut self, asks: Vec<(u32, std::os::fd::OwnedFd)>) {
        let Some(w) = self.windows.as_mut().filter(|_| !asks.is_empty()) else { return };
        for (id, f) in asks { w.picture(id, f) }
        if w.flush().is_err() { self.lost() }
    }

    fn app(&mut self, a: &Who, key: &str, pinned: bool, windows: Vec<Value>, icon: Option<String>, attention: bool) -> Value {
        let more = self.more(a);
        let name = Some(&a.name).filter(|_| !a.vague).map(String::as_str).or_else(|| windows.first()?["title"].as_str()).filter(|n| !n.is_empty()).unwrap_or(&a.name);
        let mut j = json!({
            "id": a.id, "key": key, "name": name, "icon": if a.icon.is_empty() { icon.unwrap_or_default() } else { a.icon.clone() }, "launcher": a.launcher, "file": a.file.to_string_lossy(), "pinned": pinned, "new": a.new, "urgent": attention || self.badges.urgent(&a.id),
            "actions": more[0], "recent": more[1], "places": more[2], "windows": windows,
        });
        if let Some(n) = self.badges.count(&a.id) { j["count"] = n.into() }
        if let Some(n) = self.badges.progress(&a.id) { j["progress"] = n.into() }
        j
    }

    // ---- pins

    fn raw(&self) -> Vec<&str> { self.pins.iter().map(|p| p.0.as_str()).collect() }
    /// Two pins can mean the same app ("the browser" and Firefox)
    fn pinned(&self) -> Vec<Rc<Who>> {
        let mut all: Vec<Rc<Who>> = vec![];
        for w in self.pins.iter().filter_map(|p| p.1.as_ref()) { if !all.iter().any(|a| a.id == w.id) { all.push(w.clone()) } }
        all
    }
    fn set_pins(&mut self, l: Vec<String>) { self.pins = l.into_iter().map(|p| { let w = self.apps.pin(&p).map(Rc::new); (p, w) }).collect(); }
    fn pin(&mut self, what: &str) {
        let known = self.who.values().map(|w| &w.2).find(|w| w.id == what).map(|w| w.launcher.clone());
        let Some(new) = known.or_else(|| self.apps.pin(what).or_else(|| self.apps.pin(&format!("applications:{what}"))).map(|w| w.launcher)).filter(|l| !l.is_empty()) else { return };
        let Some(who) = self.apps.pin(&new) else { return };
        if !self.pins.iter().any(|p| p.1.as_ref().is_some_and(|w| w.id == who.id)) { self.pins.push((new, Some(Rc::new(who)))) }
    }

    /// Files have changed
    fn reload(&mut self) {
        self.look = None;
        let c = std::mem::take(&mut self.changed);
        if c.apps {
            self.apps = Apps::load();
            self.who.clear();
            let pins = self.pins.drain(..).map(|p| p.0).collect();
            self.set_pins(pins);
            self.watch.look();
        }
        if c.recent { self.recents.load() }
        if c.wishes { self.badges.load() }
        if c.sound { self.sound.try_again() }
        if c.apps || c.recent { self.more.clear() }
        self.touch(What::Much);
    }

    // ---- what the taskbar wants

    fn order(&mut self, line: &[u8]) {
        let Ok(Value::Array(a)) = serde_json::from_slice(line) else { return };
        let text = |i: usize| a.get(i).and_then(Value::as_str).unwrap_or_default();
        let words = |v: &Value| v.as_array().map(|l| l.iter().filter_map(|w| w.as_str().map(String::from)).collect::<Vec<_>>());
        match text(0) {
            "set" => {
                let Some(m) = a.get(1).and_then(Value::as_object) else { return };
                for (k, v) in m {
                    match (k.as_str(), v) {
                        ("pins", Value::Null) => self.set_pins(kde_pins()),
                        ("pins", v) => if let Some(l) = words(v) && l != self.raw() { self.set_pins(l) },
                        ("group", Value::Bool(b)) => self.set.group = *b,
                        ("desk", Value::Bool(b)) => self.set.desk = *b,
                        ("minimize", Value::Bool(b)) => self.set.minimize = *b,
                        ("here", Value::String(t)) => self.set.here.clone_from(t),
                        _ => {}
                    }
                }
                self.ready = true;
                return self.touch(What::Much);
            }
            "pin" => { self.pin(text(1)); return self.touch(What::Much) }
            "unpin" => {
                self.pins.retain(|p| p.0 != text(1) && p.1.as_ref().is_none_or(|w| w.id != text(1)));
                return self.touch(What::Much);
            }
            "order" => {
                let Some(l) = a.get(1).and_then(words) else { return };
                let at = |id: &str| l.iter().position(|k| k == id || k.split_once('#').is_some_and(|k| k.0 == id));
                // one that is not in the list (its app is not there now) stays behind the one before it
                let mut last = 0;
                let mut keyed: Vec<_> = std::mem::take(&mut self.pins).into_iter().map(|p| { if let Some(n) = p.1.as_ref().and_then(|w| at(&w.id)) { last = n } (last, p) }).collect();
                keyed.sort_by_key(|p| p.0);
                self.pins = keyed.into_iter().map(|p| p.1).collect();
                self.order.sort_by_key(|o| at(o).unwrap_or(usize::MAX));
                return self.touch(What::Much);
            }
            "forget" => {
                if let Some(a) = self.pins.iter().filter_map(|p| p.1.as_ref()).chain(self.who.values().map(|w| &w.2)).find(|w| w.id == text(1)).cloned() { self.recents.forget(&a.id, &a.name) }
                self.more.clear();
                return self.touch(What::Much);
            }
            _ => {}
        }
        let Some(mut w) = self.windows.take() else { return };
        if text(0) == "show-desktop" { w.show_desktop(text(1)) } else if let Some(id) = w.find(text(1)) { self.window(&mut w, id, &a) }
        let over = w.flush().is_err();
        self.windows = Some(w);
        if over { self.lost() }
    }

    fn window(&mut self, w: &mut Windows, id: u32, a: &[Value]) {
        use windows::*;
        let text = |i: usize| a.get(i).and_then(Value::as_str).unwrap_or_default();
        match text(0) {
            "activate" => w.activate(id),
            "minimize" => w.flip(id, MINIMIZED),
            "toggle" => {
                let active = w.family(id).any(|w| w.1.flags & ACTIVE != 0) && w.get(id).is_some_and(|w| w.flags & MINIMIZED == 0);
                if !active { w.activate(id) } else if self.set.minimize { w.set(id, MINIMIZED, true) }
            }
            "maximize" => w.flip(id, MAXIMIZED),
            "close" => w.close(id),
            "kill" => kill(w.get(id).map_or(0, |w| w.pid)),
            "above" => w.flip(id, ABOVE),
            "below" => w.flip(id, BELOW),
            "fullscreen" => w.flip(id, FULLSCREEN),
            "border" => w.flip(id, NO_BORDER),
            "capture" => w.flip(id, HIDDEN),
            "move" => w.drag(id, false),
            "resize" => w.drag(id, true),
            "desktop" => w.to_desktop(id, text(2)),
            "desktop+" => w.enter(id, text(2)),
            "desktop-" => w.leave(id, text(2)),
            "screen" => w.to_monitor(id, text(2)),
            what @ ("mute" | "volume") => {
                let Some(x) = w.get(id) else { return };
                let (who, pid) = (self.who(x), x.pid);
                let pids: Vec<u32> = w.shown().map(|w| w.1.pid).filter(|p| *p > 0).collect();
                if what == "mute" { self.sound.mute(pid, &who.id, &who.name, &pids, a.get(2) == Some(&Value::Bool(true))) } else { self.sound.louder(pid, &who.id, &who.name, &pids, a.get(2).and_then(Value::as_i64).unwrap_or(0)) }
                self.touch(What::Much);
            }
            _ => {}
        }
    }

    // ---- sleeping

    /// How long nothing has to be done
    fn wait(&self) -> i32 {
        let left = |t: Instant| t.saturating_duration_since(Instant::now());
        let hold = self.hold.filter(|h| *h > Instant::now()).map(left);
        [self.due.map(left), self.retry.map(|r| left(r.0)), hold, self.look.map(left), self.icons.due(), self.badges.due(), self.sound.due()].into_iter().flatten().min().map_or(-1, |d| d.as_micros().div_ceil(1000).min(86_400_000) as i32)
    }

    /// What has come due
    fn clock(&mut self) {
        let now = Instant::now();
        if let Some((_, wait)) = self.retry.filter(|r| r.0 <= now) { self.connect(wait) }
        if self.hold.is_some_and(|h| h <= now) { self.hold = None; self.touch(What::Much) }
        if self.look.is_some_and(|l| l <= now) { self.reload() }
        if self.due.is_some_and(|d| d <= now) { self.say() }
    }

    fn run(&mut self) -> ! {
        let mut rest: Vec<u8> = vec![];
        let mut p: Vec<libc::pollfd> = vec![];
        loop {
            self.badges.flush();
            let poll = |fd: i32, write: bool| libc::pollfd { fd, events: libc::POLLIN | if write { libc::POLLOUT } else { 0 }, revents: 0 };
            p.clear();
            p.extend([
                poll(0, false), self.windows.as_ref().map_or(poll(-1, false), |w| poll(w.fd(), w.waits())), poll(self.badges.fd(), false), poll(self.watch.fd(), false), poll(self.sound.fd(), self.sound.waits()),
                libc::pollfd { fd: 1, events: if self.out.now.is_empty() { 0 } else { libc::POLLOUT }, revents: 0 },
            ]);
            p.extend(self.icons.fds().map(|f| poll(f, false)));
            let quiet = self.badges.due();
            // SAFETY: as many as there are, and the kernel only writes to "revents"
            unsafe { libc::poll(p.as_mut_ptr(), p.len() as _, self.wait()) };
            let on = |i: usize| p[i].revents != 0;
            if on(5) { self.out.flush() }
            if on(1) {
                if self.windows.as_mut().is_some_and(|w| w.flush().is_err()) { self.lost() }
                self.hear_windows();
            }
            // "Do not disturb" can have ended by itself
            if self.badges.hear(&self.apps) || quiet.is_some() && self.badges.due().is_none() { self.touch(What::Much) }
            if on(3) {
                let c = self.watch.hear();
                if c != watch::Changed::default() {
                    let o = &mut self.changed;
                    *o = watch::Changed { apps: o.apps | c.apps, recent: o.recent | c.recent, wishes: o.wishes | c.wishes, sound: o.sound | c.sound };
                    // an update writes a hundred of them
                    self.look = Some(Instant::now() + Duration::from_millis(if c.apps { 300 } else { 60 }));
                }
            }
            if on(4) { self.sound.flush() }
            if (on(4) || self.sound.due().is_some()) && self.sound.hear() { self.touch(What::Much) }
            if p.len() > 6 && self.icons.hear() { self.touch(What::Much) }
            if on(0) {
                let mut b = [0; 4096];
                // SAFETY: at most what fits. Not Rust's stdin: that one keeps lines where poll cannot see them
                match unsafe { libc::read(0, b.as_mut_ptr().cast(), b.len()) } {
                    n if n > 0 => {
                        rest.extend_from_slice(&b[..n as usize]);
                        while let Some(i) = rest.iter().position(|b| *b == b'\n') {
                            let line: Vec<u8> = rest.drain(..=i).collect();
                            self.order(&line);
                        }
                        if rest.len() > 1 << 20 { rest.clear() }
                    }
                    n if n < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Other && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted => {}
                    _ => { // the taskbar is gone
                        self.icons.keep(|_| false);
                        std::process::exit(0);
                    }
                }
            }
            self.clock();
        }
    }
}

/// At once, as in FloppaOS's taskbar so far. Never the desktop itself
fn kill(pid: u32) {
    let name = std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
    // SAFETY: no pointers
    if pid > 1 && pid != unsafe { libc::getppid() } as u32 && !name.starts_with("kwin_") { unsafe { libc::kill(pid as i32, libc::SIGKILL) }; }
}

fn main() {
    // SAFETY: no pointers. The end of the taskbar comes to us as an error of "write"
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
        libc::fcntl(1, libc::F_SETFL, libc::fcntl(1, libc::F_GETFL) | libc::O_NONBLOCK);
    }
    icons::Icons::tidy();
    Core::new().run()
}
