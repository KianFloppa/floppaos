// SPDX-License-Identifier: GPL-3.0-or-later
//! What plays right now, for the taskbar and the living desktop. Listens to the players on D-Bus (MPRIS2), sleeps until one of them says
//! something, and tells it as one line of JSON. The position is counted from the last one that was heard, never asked again and again.
//! What it is told, one list each:
//!
//!   ["open"] ["close"]                  somebody sees it: covers are only made then
//!   ["pick",KEY]                        this player, or "" for the one that plays
//!   ["play"] ["pause"] ["toggle"] ["stop"] ["next"] ["previous"] ["raise"] ["quit"]
//!   ["seek",MS] ["skip",MS]             to this place, or from here on
//!   ["volume",PERCENT] ["wheel",STEPS]  the wheel shows KDE's bar on the screen too
//!   ["shuffle",BOOL] ["loop","none"|"track"|"playlist"] ["rate",SPEED]

mod cover;
mod mpris;

use dbus::arg::{Append, Arg, Variant};
use dbus::channel::{BusType, Channel};
use dbus::message::MessageType;
use dbus::{Message, Path};
use mpris::{All, PREFIX, Player, Status, V};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::process::Child;
use std::time::{Duration, Instant};

const AT: &str = "/org/mpris/MediaPlayer2";
const ROOT: &str = "org.mpris.MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PROPS: &str = "org.freedesktop.DBus.Properties";
const BUS: &str = "org.freedesktop.DBus";

/// What to do with an answer; None: it went wrong
type Then = Box<dyn FnOnce(&mut Core, Option<&Message>)>;

struct Core {
    bus: Channel,
    waits: HashMap<u32, Then>,
    all: All,
    open: bool,
    said: Value,
    dirty: Option<Instant>,
    /// also the position is news
    moved: bool,
    /// the song whose cover this is
    of: (String, String),
    pic: Option<(String, u32, u32)>,
    child: Option<(Child, String)>,
}

fn tell(line: &str) {
    let mut o = std::io::stdout().lock();
    if writeln!(o, "{line}").and_then(|_| o.flush()).is_err() {
        std::process::exit(0); // nobody listens any more
    }
}

fn data_dirs() -> Vec<PathBuf> {
    let var = |n: &str| std::env::var(n).ok().filter(|v| !v.is_empty());
    let own = var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h + "/.local/share"));
    own.into_iter().chain(var("XDG_DATA_DIRS").unwrap_or("/usr/local/share:/usr/share".into()).split(':').map(String::from)).map(PathBuf::from).collect()
}

/// The icon of a program, from its entry in the start menu
fn icon(entry: &str) -> String {
    if entry.is_empty() || entry.contains('/') || entry.len() > 200 {
        return String::new();
    }
    let read = |d: PathBuf| std::fs::read_to_string(d.join("applications").join(format!("{entry}.desktop"))).ok();
    data_dirs().into_iter().find_map(read).and_then(|t| t.lines().find_map(|l| l.strip_prefix("Icon=").map(|i| i.trim().to_string()))).unwrap_or_default()
}

/// How much one step of the wheel is: KDE's own setting for all volumes
fn step() -> f64 {
    let dir = std::env::var("XDG_CONFIG_HOME").ok().filter(|v| !v.is_empty()).or_else(|| std::env::var("HOME").ok().map(|h| h + "/.config")).unwrap_or_default();
    step_in(&std::fs::read_to_string(dir + "/plasmaparc").unwrap_or_default())
}
fn step_in(t: &str) -> f64 {
    let mut here = false;
    for l in t.lines().map(str::trim) {
        if l.starts_with('[') {
            here = l == "[General]";
        } else if here && let Some(n) = l.strip_prefix("VolumeStep=").and_then(|n| n.parse::<f64>().ok()) {
            return n.clamp(1.0, 50.0);
        }
    }
    5.0
}

impl Core {
    // ---- talking

    fn send(&mut self, m: Message, then: impl FnOnce(&mut Core, Option<&Message>) + 'static) {
        if let Ok(n) = self.bus.send(m) {
            self.waits.insert(n, Box::new(then));
        }
    }
    fn call(&mut self, to: &str, at: &str, iface: &str, what: &str, with: impl FnOnce(Message) -> Message, then: impl FnOnce(&mut Core, Option<&Message>) + 'static) {
        let Ok(mut m) = Message::new_method_call(to, at, iface, what) else { return };
        m.set_auto_start(false);
        self.send(with(m), then);
    }
    fn player(&mut self, key: &str, what: &str, with: impl FnOnce(Message) -> Message) { self.call(&format!("{PREFIX}{key}"), AT, if matches!(what, "Raise" | "Quit") { ROOT } else { PLAYER }, what, with, |_, _| {}); }
    fn set<T: Append + Arg>(&mut self, key: &str, what: &str, to: T, then: impl FnOnce(&mut Core, Option<&Message>) + 'static) {
        self.call(&format!("{PREFIX}{key}"), AT, PROPS, "Set", |m| m.append3(PLAYER, what, Variant(to)), then);
    }

    fn touch(&mut self) { self.dirty.get_or_insert_with(Instant::now); }

    fn say(&mut self) {
        self.dirty = None;
        self.all.decide();
        self.picture();
        let now = Instant::now();
        let mut one = self.all.now().map_or(Value::Null, |p| p.1.view(now));
        let pos = one.as_object_mut().and_then(|o| o.remove("position"));
        if let Some(o) = one.as_object_mut() {
            o.insert("cover".into(), self.pic.as_ref().map_or(Value::Null, |(f, w, h)| json!({"file": f, "width": w, "height": h})));
            o.insert("coming".into(), self.child.is_some().into());
        }
        let list: Vec<Value> = self.all.shown().iter().map(|(k, p)| json!({"key": k, "name": p.name, "icon": p.icon, "title": p.title(), "status": p.status().word(), "there": p.there()})).collect();
        let key = self.all.now().map_or("", |p| &p.0);
        let mut new = json!({"type": "state", "ready": true, "players": list, "key": key, "picked": self.all.picked.is_some(), "now": one});
        if new == self.said && !(self.open && self.moved) {
            return;
        }
        self.moved = false;
        self.said = new.clone();
        if let (Some(o), Some(pos)) = (new["now"].as_object_mut(), pos) {
            o.insert("position".into(), pos);
        }
        tell(&new.to_string());
    }

    // ---- the cover

    /// Nobody looks: nothing is loaded
    fn picture(&mut self) {
        if !self.open {
            return;
        }
        // the same file can hold another cover for every song
        let of = self.all.now().filter(|p| p.1.there()).map(|(_, p)| (p.art().to_string(), format!("{}\n{}", p.track(), p.title()))).unwrap_or_default();
        if of == self.of {
            return;
        }
        self.stop_child();
        if of.0.is_empty() || !cover::possible(&of.0) {
            self.pic = None;
        } else {
            self.child = cover::start(&of.0).map(|c| (c, String::new()));
            // the old one stays until the new one is there; without a new one it goes
            if self.child.is_none() {
                self.pic = None;
            }
        }
        self.of = of;
    }
    fn stop_child(&mut self) {
        if let Some((mut c, _)) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
    fn child_said(&mut self) {
        let Some((c, text)) = &mut self.child else { return };
        let mut b = [0; 4096];
        // SAFETY: reads at most what fits
        let n = c.stdout.as_ref().map_or(0, |o| unsafe { libc::read(o.as_raw_fd(), b.as_mut_ptr().cast(), b.len()) });
        if n > 0 && text.len() < 9000 {
            text.push_str(&String::from_utf8_lossy(&b[..n as usize]));
            return;
        }
        let mut w = text.trim_end().split('\t');
        self.pic = (|| Some((w.next()?.to_string(), w.next()?.parse().ok()?, w.next()?.parse().ok()?)))();
        self.stop_child();
        self.touch();
    }

    // ---- who is there

    fn came(&mut self, name: &str, owner: &str) {
        let Some(key) = name.strip_prefix(PREFIX).map(String::from) else { return };
        // this one only repeats another player
        if key == "playerctld" || self.all.list.iter().any(|p| p.0 == key && p.1.owner == owner) {
            return;
        }
        self.all.list.retain(|p| p.0 != key);
        self.all.list.push((key.clone(), Player { owner: owner.into(), ..Default::default() }));
        let k = key.clone();
        self.call(BUS, "/org/freedesktop/DBus", BUS, "GetConnectionUnixProcessID", |m| m.append1(owner), move |c, r| {
            if let (Some(p), Some(pid)) = (c.all.find(&k), r.and_then(|m| m.read1::<u32>().ok())) {
                p.pid = pid;
            }
        });
        self.ask(&key, ROOT, false);
        self.ask(&key, PLAYER, true);
    }
    fn ask(&mut self, key: &str, iface: &str, last: bool) {
        let k = key.to_string();
        self.call(&format!("{PREFIX}{key}"), AT, PROPS, "GetAll", |m| m.append1(iface), move |c, r| {
            let Some(p) = c.all.find(&k) else { return };
            if let Some(m) = r {
                p.put(V::read(&mut m.iter_init()), Instant::now());
                p.loaded |= last;
                c.moved = true;
                c.touch();
            }
        });
    }
    fn ask_position(&mut self, key: &str) {
        let k = key.to_string();
        self.call(&format!("{PREFIX}{key}"), AT, PROPS, "Get", |m| m.append2(PLAYER, "Position"), move |c, r| {
            if let (Some(p), Some(V::Num(n))) = (c.all.find(&k), r.map(|m| V::read(&mut m.iter_init()))) {
                p.at(n, Instant::now());
                c.moved = true;
                c.touch();
            }
        });
    }

    fn heard(&mut self, m: &Message) {
        let mut i = m.iter_init();
        let mut next = || { let x = V::read(&mut i); i.next(); x };
        let what = m.member().map(|w| w.to_string()).unwrap_or_default();
        if what == "NameOwnerChanged" && m.sender().as_deref() == Some(BUS) {
            let (name, _, new) = (next(), next(), next());
            if new.text().is_empty() {
                let n = self.all.list.len();
                self.all.list.retain(|p| Some(p.0.as_str()) != name.text().strip_prefix(PREFIX));
                if self.all.list.len() != n {
                    self.touch();
                }
            } else {
                self.came(name.text(), new.text());
            }
            return;
        }
        let from = m.sender().map(|s| s.to_string()).unwrap_or_default();
        let keys: Vec<String> = self.all.list.iter().filter(|p| p.1.owner == from).map(|p| p.0.clone()).collect();
        if keys.is_empty() {
            return;
        }
        let (a, b, c) = (next(), next(), next());
        for k in keys {
            match what.as_str() {
                "Seeked" => {
                    if let Some(p) = self.all.find(&k) {
                        p.at(a.num(), Instant::now());
                        self.moved = true;
                        self.touch();
                    }
                }
                "PropertiesChanged" if a.text() == PLAYER || a.text() == ROOT => {
                    let Some(p) = self.all.find(&k) else { continue };
                    let n = p.put(b.clone(), Instant::now());
                    if n.new {
                        self.moved = true;
                        self.touch();
                    }
                    if n.ask {
                        self.ask_position(&k);
                    }
                    // "this changed, ask me": some never send the new value
                    if matches!(&c, V::List(l) if !l.is_empty()) {
                        self.ask(&k, a.text(), false);
                    }
                }
                _ => {}
            }
        }
    }

    // ---- what somebody wants

    fn order(&mut self, line: &[u8]) {
        let Ok(Value::Array(a)) = serde_json::from_slice(line) else { return };
        let what = a.first().and_then(Value::as_str).unwrap_or("");
        let (text, num, on) = (a.get(1).and_then(Value::as_str), a.get(1).and_then(Value::as_f64).filter(|n| n.is_finite()), a.get(1).and_then(Value::as_bool));
        match (what, text) {
            ("open", _) => {
                self.open = true;
                self.moved = true;
                if let Some(k) = self.all.now().map(|p| p.0.clone()) {
                    self.ask_position(&k);
                }
                return self.say();
            }
            ("close", _) => return self.open = false,
            ("pick", Some(k)) => {
                self.all.picked = Some(k.to_string()).filter(|k| !k.is_empty());
                self.moved = true;
                self.say();
                if let Some(k) = self.all.now().map(|p| p.0.clone()) {
                    self.ask_position(&k);
                }
                return;
            }
            _ => {}
        }
        let Some(key) = self.all.now().map(|p| p.0.clone()) else { return };
        let now = Instant::now();
        let Some(p) = self.all.find(&key) else { return };
        let go = |yes: bool, name: &'static str| yes.then_some(name);
        let does = match what {
            "play" => go(p.can("CanPlay"), "Play"),
            "pause" => go(p.can("CanPause"), "Pause"),
            "toggle" if p.status() == Status::Playing => if p.can("CanPause") { Some("Pause") } else { go(p.can("Stop"), "PlayPause") },
            "toggle" => go(p.can("CanPlay"), "Play"),
            "stop" => go(p.can("Stop"), "Stop"),
            "next" => go(p.can("CanGoNext"), "Next"),
            "previous" => go(p.can("CanGoPrevious"), "Previous"),
            "raise" => go(p.can("CanRaise"), "Raise"),
            "quit" => go(p.can("CanQuit"), "Quit"),
            _ => None,
        };
        if let Some(name) = does {
            return self.player(&key, name, |m| m);
        }
        match (what, num) {
            ("seek" | "skip", Some(n)) if p.can("CanSeek") => {
                let is = p.position(now);
                let to = (n * 1000.0 + if what == "skip" { is } else { 0.0 }).clamp(0.0, if p.length() > 0.0 { p.length() } else { 3.6e12 });
                p.at(to, now);
                // Spotify's songs have numbers that are no paths: only "so much further" works there
                let track = Path::new(p.track()).ok().filter(|t| what == "seek" && &**t != "/org/mpris/MediaPlayer2/TrackList/NoTrack").map(|t| t.into_static());
                match track {
                    Some(t) => self.player(&key, "SetPosition", |m| m.append2(t, to as i64)),
                    None => self.player(&key, "Seek", |m| m.append1((to - is) as i64)),
                }
                self.moved = true;
                self.touch();
            }
            ("volume" | "wheel", Some(n)) if p.can("CanControl") => {
                let V::Num(is) = *p.get("Volume") else { return };
                let to = if what == "volume" { n / 100.0 } else { is + n.clamp(-20.0, 20.0) * step() / 100.0 }.clamp(0.0, is.max(1.0));
                // the next step of the wheel counts from here on
                p.put(V::Map(HashMap::from([("Volume".to_string(), V::Num(to))])), now);
                let (name, icon, bar) = (p.name.clone(), p.icon.clone(), what == "wheel");
                self.touch();
                self.set(&key.clone(), "Volume", to, move |c, r| if r.is_none() {
                    c.ask(&key, PLAYER, false);
                } else if bar {
                    c.call("org.kde.plasmashell", "/org/kde/osdService", "org.kde.osdService", "mediaPlayerVolumeChanged", |m| m.append3((to * 100.0).round() as i32, name, icon), |_, _| {});
                });
            }
            ("rate", Some(n)) if p.can("CanControl") => self.set(&key, "Rate", n.clamp(0.05, 16.0), |_, _| {}),
            _ => match (what, on, text) {
                ("shuffle", Some(b), _) if p.can("CanControl") => self.set(&key, "Shuffle", b, |_, _| {}),
                ("loop", _, Some(w)) if p.can("CanControl") => {
                    let w = match w { "track" => "Track", "playlist" => "Playlist", _ => "None" };
                    self.set(&key, "LoopStatus", w, |_, _| {});
                }
                _ => {}
            },
        }
    }

    fn read_bus(&mut self) {
        if self.bus.read_write(Some(Duration::ZERO)).is_err() {
            std::process::exit(3); // no D-Bus any more; the taskbar starts us again
        }
        while let Some(m) = self.bus.pop_message() {
            match m.msg_type() {
                MessageType::Signal => self.heard(&m),
                MessageType::MethodCall => if !m.get_no_reply() {
                    let _ = self.bus.send(m.error(&"org.freedesktop.DBus.Error.UnknownMethod".into(), c"No such thing"));
                },
                t => if let Some(then) = m.get_reply_serial().and_then(|n| self.waits.remove(&n)) {
                    then(self, (t == MessageType::MethodReturn).then_some(&m));
                },
            }
        }
    }
}

fn main() {
    if std::env::args().nth(1).is_some_and(|a| a == "--cover") {
        return cover::process();
    }
    let Ok(mut bus) = Channel::get_private(BusType::Session) else {
        eprintln!("player: no D-Bus");
        std::process::exit(3);
    };
    bus.set_watch_enabled(true);
    let fd = bus.watch().fd;
    let mut c = Core { bus, waits: HashMap::new(), all: All::default(), open: false, said: Value::Null, dirty: None, moved: false, of: Default::default(), pic: None, child: None };
    for rule in [
        format!("type='signal',interface='{PROPS}',member='PropertiesChanged',path='{AT}'"),
        format!("type='signal',interface='{PLAYER}',member='Seeked',path='{AT}'"),
        format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg0namespace='{ROOT}'"),
    ] {
        c.call(BUS, "/org/freedesktop/DBus", BUS, "AddMatch", |m| m.append1(rule), |_, _| {});
    }
    c.call(BUS, "/org/freedesktop/DBus", BUS, "ListNames", |m| m, |c, r| {
        for name in r.and_then(|m| m.read1::<Vec<String>>().ok()).unwrap_or_default().into_iter().filter(|n| n.starts_with(PREFIX)) {
            let n = name.clone();
            c.call(BUS, "/org/freedesktop/DBus", BUS, "GetNameOwner", |m| m.append1(name), move |c, r| if let Some(o) = r.and_then(|m| m.read1::<String>().ok()) { c.came(&n, &o) });
        }
        c.touch(); // "nobody" is an answer too
    });
    let mut rest: Vec<u8> = vec![];
    loop {
        c.read_bus();
        // a new song comes in several pieces
        let due = c.dirty.map(|d| d + Duration::from_millis(30));
        if due.is_some_and(|d| Instant::now() >= d) {
            c.say();
            c.bus.flush();
            continue;
        }
        c.bus.flush();
        let wait = due.map_or(-1, |d| d.saturating_duration_since(Instant::now()).as_millis() as i32 + 1);
        let child = c.child.as_ref().and_then(|c| c.0.stdout.as_ref()).map_or(-1, |o| o.as_raw_fd());
        let mut p = [0, fd, child].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
        // SAFETY: three entries, and the kernel only writes to "revents"
        if unsafe { libc::poll(p.as_mut_ptr(), 3, wait) } <= 0 {
            continue;
        }
        if p[2].revents != 0 {
            c.child_said();
        }
        if p[0].revents != 0 {
            let mut b = [0; 4096];
            // SAFETY: reads at most what fits. Not Rust's stdin: that one keeps lines in a buffer of its own, where poll cannot see them
            match unsafe { libc::read(0, b.as_mut_ptr().cast(), b.len()) } {
                n if n > 0 => {
                    rest.extend_from_slice(&b[..n as usize]);
                    while let Some(i) = rest.iter().position(|b| *b == b'\n') {
                        let line: Vec<u8> = rest.drain(..=i).collect();
                        c.order(&line);
                    }
                }
                _ => {
                    c.stop_child();
                    std::process::exit(0); // the taskbar is gone
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn how_big_a_step_is() {
        assert_eq!(step_in(""), 5.0);
        assert_eq!(step_in("[Other]\nVolumeStep=9\n[General]\nMuted=false\nVolumeStep=2\n"), 2.0);
        assert_eq!(step_in("[General]\nVolumeStep=x"), 5.0);
    }
    #[test]
    fn icons() {
        assert_eq!(icon("../../etc/passwd"), "");
        assert_eq!(icon("not-there-at-all"), "");
    }
}
