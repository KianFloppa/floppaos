// SPDX-License-Identifier: GPL-3.0-or-later
//! USB sticks, memory cards, discs and drives that are plugged in. Talks to UDisks2 over D-Bus, sleeps until something changes, and says it as one
//! line of JSON: "state" (everything), "new" (something was plugged in), "open" (a folder to show), "note" (for a message on the screen: the
//! panel is closed). What it is told, one list each:
//!
//!   ["open"] ["close"]              the panel
//!   ["use",KEY]                     makes it readable if it is not yet, then "open"
//!   ["eject",KEY]                   everything that is on the same drive, until it can be pulled out
//!   ["unlock",KEY,PASSWORD]         an encrypted one
//!   ["repair",KEY]
//!   ["set",{which}]                 "removable", "fixed" or "all"

mod value;

use dbus::arg::PropMap;
use dbus::channel::{BusType, Channel};
use dbus::message::MessageType;
use dbus::{Message, Path};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::time::{Duration, Instant};
use value::V;

const UDISKS: &str = "org.freedesktop.UDisks2";
const PROPS: &str = "org.freedesktop.DBus.Properties";
const OBJECTS: &str = "org.freedesktop.DBus.ObjectManager";
const BUS: &str = "org.freedesktop.DBus";
const BLOCK: &str = "org.freedesktop.UDisks2.Block";
const DRIVE: &str = "org.freedesktop.UDisks2.Drive";
const FILES: &str = "org.freedesktop.UDisks2.Filesystem";
const CRYPT: &str = "org.freedesktop.UDisks2.Encrypted";
const JOB: &str = "org.freedesktop.UDisks2.Job";
const KNOWN: [&str; 5] = [BLOCK, DRIVE, FILES, CRYPT, JOB];
const CALM: Duration = Duration::from_millis(60);
/// "You can pull it out now" stays this long
const GONE: Duration = Duration::from_secs(20);

type Bad = (String, String);
type Then = Box<dyn FnOnce(&mut Core, Result<&Message, Bad>)>;
/// path, then interface, then property
type World = BTreeMap<String, HashMap<String, V>>;

#[derive(Default)]
struct Core {
    bus: Option<Channel>,
    waits: HashMap<u32, Then>,
    owner: String,
    world: World,
    ready: bool,
    open: bool,
    which: String,
    /// path of a volume: what is being done with it by us, and what went wrong
    busy: HashMap<String, &'static str>,
    errors: HashMap<String, (String, bool)>,
    /// drives that can be pulled out: name, until when it says so
    done: BTreeMap<String, (String, Instant)>,
    /// told about already
    known: Vec<String>,
    said: String,
    dirty: Option<Instant>,
}

fn path(p: &str) -> Path<'static> { Path::new(p).unwrap_or_default().into_static() }

fn tell(line: &str) {
    let mut o = std::io::stdout().lock();
    if writeln!(o, "{line}").and_then(|_| o.flush()).is_err() {
        std::process::exit(0); // nobody listens any more
    }
}

/// Names come from the stick: one line, nothing that cannot be seen
fn clean(t: &str) -> String { t.chars().filter(|c| !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).take(80).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ") }

/// As it is printed on the drive: 32 GB
fn size(n: u64) -> String {
    let (mut x, mut i) = (n as f64, 0);
    while x >= 999.5 && i < 4 {
        (x, i) = (x / 1000.0, i + 1);
    }
    let unit = ["B", "KB", "MB", "GB", "TB"][i];
    if x < 10.0 && i > 2 { format!("{x:.1} {unit}").replace(".0 ", " ") } else { format!("{x:.0} {unit}") }
}

/// A path as UDisks says it: bytes with a zero at the end
fn file(v: &V) -> String { String::from_utf8_lossy(v.bytes().strip_suffix(&[0]).unwrap_or(v.bytes())).into_owned() }

fn space(at: &str) -> Option<(u64, u64)> {
    let c = std::ffi::CString::new(at).ok()?;
    // SAFETY: numbers only, filled by the call
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: a path with a zero at the end, and room for the answer
    (unsafe { libc::statvfs(c.as_ptr(), &mut s) } == 0 && s.f_blocks > 0).then(|| (s.f_bavail as u64 * s.f_frsize as u64, s.f_blocks as u64 * s.f_frsize as u64))
}

/// The programs that have something open below this folder
fn users(at: &str) -> Vec<String> {
    let inside = |p: std::path::PathBuf| std::fs::read_link(p).is_ok_and(|l| { let l = l.as_os_str().as_bytes(); l.strip_prefix(at.as_bytes()).is_some_and(|r| r.is_empty() || r[0] == b'/') });
    let mut l = vec![];
    for p in std::fs::read_dir("/proc").into_iter().flatten().flatten().map(|d| d.path()).filter(|p| p.file_name().is_some_and(|n| n.as_bytes()[0].is_ascii_digit())) {
        if inside(p.join("cwd")) || std::fs::read_dir(p.join("fd")).into_iter().flatten().flatten().any(|f| inside(f.path())) {
            let n = clean(&std::fs::read_to_string(p.join("comm")).unwrap_or_default());
            if !n.is_empty() && !l.contains(&n) {
                l.push(n);
            }
        }
    }
    l
}

/// What went wrong, for people. None: nothing that has to be said. And: could a repair help?
fn why(name: &str, (e, t): &Bad, doing: &str, at: &str) -> Option<(String, bool)> {
    let (e, t) = (e.rsplit('.').next().unwrap_or(""), t.to_lowercase());
    let has = |w: &[&str]| w.iter().any(|w| t.contains(w));
    Some(match e {
        "NotAuthorizedDismissed" | "AlreadyMounted" | "NotMounted" | "AlreadyUnmounting" | "Cancelled" => return None,
        "NotAuthorized" | "NotAuthorizedCanObtain" => (format!("You are not allowed to do this with {name}."), false),
        "DeviceBusy" => {
            let l = users(at);
            (if l.is_empty() { format!("{name} is still in use. Close what you have open from it and try again.") } else { format!("{name} is still in use by {}. Close it and try again.", l.iter().take(3).cloned().collect::<Vec<_>>().join(", ")) }, false)
        }
        _ if doing == "unlock" => if has(&["passphrase", "password", "key", "not permitted"]) { ("This is not the right password.".into(), false) } else { (format!("{name} could not be unlocked."), false) },
        _ if has(&["busy"]) => return why(name, &("DeviceBusy".into(), String::new()), doing, at),
        _ if has(&["unknown filesystem", "no such device", "not supported"]) => (format!("This PC cannot read how {name} is formatted."), false),
        _ if has(&["dirty", "unclean", "hibernat", "journal", "bad superblock", "wrong fs type", "structure needs cleaning", "corrupt"]) => (format!("{name} was pulled out too early the last time, or is damaged. A repair can help."), true),
        _ if has(&["input/output", "i/o error", "medium"]) => (format!("{name} does not answer. The drive or its cable may be broken."), false),
        "Timedout" | "NoReply" => (format!("{name} takes too long to answer."), false),
        _ => (match doing { "eject" => format!("{name} could not be removed safely. Try again in a moment."), "repair" => format!("{name} could not be repaired."), _ => format!("{name} could not be opened.") }, false),
    })
}

fn none() -> PropMap { PropMap::new() }

impl Core {
    // ---- talking

    fn call(&mut self, to: &'static str, p: &str, iface: &str, what: &str, with: impl FnOnce(Message) -> Message, then: impl FnOnce(&mut Core, Result<&Message, Bad>) + 'static) {
        let Ok(m) = Message::new_method_call(to, path(p), iface, what) else { return };
        match self.bus.as_ref().map(|b| b.send(with(m))) {
            Some(Ok(n)) => drop(self.waits.insert(n, Box::new(then))),
            _ => then(self, Err(Default::default())),
        }
    }
    fn touch(&mut self) { self.dirty.get_or_insert_with(Instant::now); }
    fn get(&self, p: &str, iface: &str, key: &str) -> &V { self.world.get(p).and_then(|o| o.get(iface)).map_or(&V::Nothing, |i| i.at(key)) }
    fn has(&self, p: &str, iface: &str) -> bool { self.world.get(p).is_some_and(|o| o.contains_key(iface)) }

    // ---- what is there

    fn drive(&self, b: &str) -> String {
        // what is inside of an encrypted one belongs to the same drive
        let of = self.get(b, BLOCK, "CryptoBackingDevice").text();
        self.get(if of.len() > 1 { of } else { b }, BLOCK, "Drive").text().to_string()
    }
    fn mounted(&self, b: &str) -> Option<String> { self.get(b, FILES, "MountPoints").list().first().map(file) }
    /// The opened inside of an encrypted one
    fn inside(&self, b: &str) -> Option<String> { self.world.keys().find(|p| self.get(p, BLOCK, "CryptoBackingDevice").text() == b).cloned() }

    fn removable(&self, d: &str) -> bool { ["Removable", "MediaRemovable"].iter().any(|k| self.get(d, DRIVE, k).yes()) || ["usb", "sdio", "ieee1394"].contains(&self.get(d, DRIVE, "ConnectionBus").text()) }

    /// The volumes that are shown
    fn volumes(&self) -> Vec<String> {
        self.world.keys().filter(|p| {
            let d = self.drive(p);
            let usable = self.has(p, FILES) || self.has(p, CRYPT) && self.inside(p).is_none();
            let there = usable && !self.get(p, BLOCK, "HintIgnore").yes() && self.has(&d, DRIVE);
            there && match self.which.as_str() { "all" => true, "fixed" => !self.removable(&d), _ => self.removable(&d) && !self.mounted(p).is_some_and(|m| m == "/" || m.starts_with("/boot")) }
        }).cloned().collect()
    }

    fn maker(&self, d: &str) -> String {
        let (v, m) = (clean(self.get(d, DRIVE, "Vendor").text()), clean(self.get(d, DRIVE, "Model").text()));
        if m.starts_with(&v) { m } else { format!("{v} {m}").trim().into() }
    }
    fn name(&self, b: &str) -> String {
        let l = [self.get(b, BLOCK, "HintName"), self.get(b, BLOCK, "IdLabel")].map(|l| clean(l.text())).into_iter().find(|l| !l.is_empty());
        l.unwrap_or_else(|| {
            let n = size(self.get(b, BLOCK, "Size").num() as u64);
            match self.kind(&self.drive(b)) { "disc" => "Disc".into(), "card" => format!("{n} memory card"), "usb" => format!("{n} USB drive"), _ => format!("{n} drive") }
        })
    }
    fn kind(&self, d: &str) -> &'static str {
        let media = self.get(d, DRIVE, "Media").text();
        match self.get(d, DRIVE, "ConnectionBus").text() {
            _ if self.get(d, DRIVE, "Optical").yes() || media.starts_with("optical") => "disc",
            _ if media.starts_with("flash") => "card",
            "sdio" => "card",
            "usb" => "usb",
            _ => "disk",
        }
    }

    /// What the system does with a volume right now, also when another program asked for it
    fn job(&self, b: &str) -> &'static str {
        if let Some(j) = self.busy.get(b) {
            return j;
        }
        let j = self.world.values().filter_map(|o| o.get(JOB)).find(|j| j.at("Objects").list().iter().any(|o| o.text() == b));
        match j.map_or("", |j| j.at("Operation").text()) { "" => "", "filesystem-unmount" | "drive-eject" | "encrypted-lock" => "eject", "filesystem-mount" | "encrypted-unlock" => "mount", "filesystem-repair" | "filesystem-check" => "repair", o if o.starts_with("format") => "format", _ => "work" }
    }

    fn say(&mut self) {
        self.dirty = None;
        let l = self.volumes();
        let mut items: Vec<Value> = l.iter().map(|b| {
            let (d, at) = (self.drive(b), self.mounted(b));
            let room = at.as_deref().and_then(space);
            let (error, repair) = self.errors.get(b).cloned().unwrap_or_default();
            json!({"key": b, "name": self.name(b), "drive": self.maker(&d), "kind": self.kind(&d), "path": at.clone().unwrap_or_default(), "mounted": at.is_some(), "locked": self.has(b, CRYPT) && self.inside(b).is_none(), "size": size(self.get(b, BLOCK, "Size").num() as u64),
                "free": room.map(|r| size(r.0)), "used": room.map(|r| ((r.1 - r.0) as f64 / r.1 as f64 * 1000.0).round() / 1000.0), "readonly": self.get(b, BLOCK, "ReadOnly").yes(), "busy": self.job(b), "error": error, "repair": repair, "done": self.done.contains_key(&d)})
        }).collect();
        for (d, (name, _)) in self.done.iter().filter(|(d, _)| !l.iter().any(|b| self.drive(b) == **d)) {
            items.push(json!({"key": d, "name": name, "kind": "usb", "gone": true, "done": true}));
        }
        let new = json!({"type": "state", "ready": self.ready, "items": items}).to_string();
        if new != self.said {
            tell(&new);
            self.said = new;
        }
        // new ones, but not those that were there when we came
        let fresh: Vec<String> = l.iter().filter(|b| !self.known.contains(b)).cloned().collect();
        for b in fresh {
            // the inside of one that was just unlocked is nothing new
            if self.ready && self.get(&b, BLOCK, "CryptoBackingDevice").text().len() < 2 && self.removable(&self.drive(&b)) {
                tell(&json!({"type": "new", "key": b, "name": self.name(&b)}).to_string());
            }
        }
        self.known = l;
    }

    // ---- what UDisks knows

    fn load(&mut self) {
        self.call(UDISKS, "/org/freedesktop/UDisks2", OBJECTS, "GetManagedObjects", |m| m, |c, r| {
            c.world.clear();
            if let Ok(m) = r {
                c.owner = m.sender().map(|s| s.to_string()).unwrap_or_default();
                if let V::Map(all) = value::all(m).nth(0).clone() {
                    all.into_iter().for_each(|(p, o)| c.added(&p, o));
                }
            }
            c.known = c.volumes();
            c.ready = r.is_ok();
            c.say();
        });
    }

    fn added(&mut self, p: &str, o: V) {
        let V::Map(o) = o else { return };
        for (iface, new) in o.into_iter().filter(|(i, _)| KNOWN.contains(&i.as_str())) {
            self.world.entry(p.into()).or_default().insert(iface, new);
        }
        // plugged in again
        self.done.remove(&self.drive(p));
        self.touch();
    }

    fn heard(&mut self, m: &Message) {
        let (what, p, a) = (m.member().map(|i| i.to_string()).unwrap_or_default(), m.path().map(|p| p.to_string()).unwrap_or_default(), value::all(m));
        if what == "NameOwnerChanged" && a.nth(0).text() == UDISKS {
            self.busy.clear();
            self.errors.clear();
            if a.nth(2).text().is_empty() {
                (self.ready, self.world) = (false, World::new());
                return self.touch();
            }
            return self.load();
        }
        if m.sender().as_deref() != Some(self.owner.as_str()) {
            return;
        }
        match what.as_str() {
            "InterfacesAdded" => self.added(a.nth(0).text(), a.nth(1).clone()),
            "InterfacesRemoved" => {
                let p = a.nth(0).text();
                if let Some(o) = self.world.get_mut(p) {
                    a.nth(1).list().iter().for_each(|i| drop(o.remove(i.text())));
                    if o.is_empty() {
                        self.world.remove(p);
                        self.busy.remove(p);
                        self.errors.remove(p);
                    }
                    self.touch();
                }
            }
            "PropertiesChanged" => if let (Some(V::Map(old)), V::Map(new)) = (self.world.get_mut(&p).and_then(|o| o.get_mut(a.nth(0).text())), a.nth(1)) {
                old.extend(new.clone());
                self.touch();
            },
            _ => {}
        }
    }

    // ---- what somebody wants

    fn fail(&mut self, b: &str, bad: Bad, doing: &'static str) {
        self.busy.remove(b);
        let (name, at) = (self.name(b), self.mounted(b).unwrap_or_default());
        if let Some(e) = why(&name, &bad, doing, &at) {
            if !self.open {
                tell(&json!({"type": "note", "title": name, "text": e.0, "bad": true}).to_string());
            }
            self.errors.insert(b.into(), e);
        }
        self.touch();
    }

    fn mount(&mut self, b: &str) {
        if let Some(at) = self.mounted(b) {
            return tell(&json!({"type": "open", "path": at}).to_string());
        }
        self.busy.insert(b.into(), "mount");
        let b = b.to_string();
        self.call(UDISKS, &b.clone(), FILES, "Mount", |m| m.append1(none()), move |c, r| match r {
            Ok(m) => {
                c.busy.remove(&b);
                c.done.remove(&c.drive(&b));
                tell(&json!({"type": "open", "path": value::all(m).nth(0).text()}).to_string());
                c.touch();
            }
            Err(e) => c.fail(&b, e, "mount"),
        });
    }

    fn unlock(&mut self, b: &str, word: &str) {
        self.busy.insert(b.into(), "mount");
        let b = b.to_string();
        self.call(UDISKS, &b.clone(), CRYPT, "Unlock", |m| m.append2(word, none()), move |c, r| match r {
            Ok(m) => {
                c.busy.remove(&b);
                c.mount(value::all(m).nth(0).text());
                c.touch();
            }
            Err(e) => c.fail(&b, e, "unlock"),
        });
    }

    fn repair(&mut self, b: &str) {
        self.busy.insert(b.into(), "repair");
        let b = b.to_string();
        self.call(UDISKS, &b.clone(), FILES, "Repair", |m| m.append1(none()), move |c, r| match r {
            Ok(m) if value::all(m).nth(0).yes() => {
                c.busy.remove(&b);
                c.mount(&b);
                c.touch();
            }
            Ok(_) => c.fail(&b, Default::default(), "repair"),
            Err(e) => c.fail(&b, e, "repair"),
        });
    }

    /// One step after the other: everything on the drive is written and closed, the encrypted ones are locked, then its power goes off
    fn eject(&mut self, b: &str, name: String) {
        let d = self.drive(b);
        let all: Vec<String> = self.world.keys().filter(|p| self.has(p, BLOCK) && self.drive(p) == d).cloned().collect();
        self.busy.insert(b.into(), "eject");
        let b = b.to_string();
        if let Some(p) = all.iter().find(|p| self.mounted(p).is_some()).cloned() {
            let now = self.mounted(&p);
            return self.call(UDISKS, &p.clone(), FILES, "Unmount", |m| m.append1(none()), move |c, r| match r {
                Err(e) if !e.0.ends_with("NotMounted") => c.fail(&b, e, "eject"),
                _ => {
                    // the news about it may come after the answer
                    if c.mounted(&p) == now && let Some(V::Map(f)) = c.world.get_mut(&p).and_then(|o| o.get_mut(FILES)) {
                        f.insert("MountPoints".into(), V::List(vec![]));
                    }
                    c.eject(&b, name);
                }
            });
        }
        if let Some(p) = all.iter().find(|p| self.has(p, CRYPT) && self.inside(p).is_some()).cloned() {
            let inner = self.inside(&p).unwrap_or_default();
            return self.call(UDISKS, &p.clone(), CRYPT, "Lock", |m| m.append1(none()), move |c, r| match r {
                Err(e) => c.fail(&b, e, "eject"),
                _ => {
                    c.world.remove(&inner);
                    c.busy.remove(&inner);
                    let next = if b == inner { p.clone() } else { b.clone() };
                    c.busy.remove(&b);
                    c.eject(&next, name);
                }
            });
        }
        let kind = self.kind(&d);
        let what = if (kind == "disc" || kind == "card") && self.get(&d, DRIVE, "Ejectable").yes() { "Eject" } else if self.get(&d, DRIVE, "CanPowerOff").yes() && kind != "card" { "PowerOff" } else { "" };
        let to = d.clone();
        let end = move |c: &mut Core, r: Result<&Message, Bad>| {
            c.busy.remove(&b);
            // everything is written in any case: that its power stays on does no harm
            if let Err(e) = r && what == "Eject" && kind == "disc" {
                return c.fail(&b, e, "eject");
            }
            if !c.open {
                tell(&json!({"type": "note", "title": name, "text": "You can take it out now."}).to_string());
            }
            c.done.insert(d, (name, Instant::now() + GONE));
            c.touch();
        };
        if what.is_empty() {
            return end(self, Err(Default::default()));
        }
        self.call(UDISKS, &to, DRIVE, what, |m| m.append1(none()), end);
    }

    fn order(&mut self, line: &[u8]) {
        let Ok(Value::Array(a)) = serde_json::from_slice(line) else { return };
        let text = |n: usize| a.get(n).and_then(Value::as_str).unwrap_or("");
        let key = text(1);
        match text(0) {
            "open" => {
                self.open = true;
                self.said.clear(); // free room is looked up again
            }
            "close" => {
                self.open = false;
                self.errors.clear();
                self.done.clear();
            }
            "set" => {
                self.which = a.get(1).and_then(|w| w["which"].as_str()).unwrap_or("").into();
                self.known = self.volumes();
            }
            _ if !self.has(key, BLOCK) || !self.job(key).is_empty() => return,
            what => {
                self.errors.remove(key);
                match what {
                    "use" if self.has(key, FILES) => self.mount(key),
                    "unlock" if self.has(key, CRYPT) => self.unlock(key, text(2)),
                    "repair" if self.has(key, FILES) => self.repair(key),
                    "eject" => {
                        let n = self.name(key);
                        self.eject(key, n);
                    }
                    _ => return,
                }
            }
        }
        self.say();
    }

    /// Everything that has its time, and how long there is nothing to do then
    fn due(&mut self) -> i32 {
        let now = Instant::now();
        let n = self.done.len();
        self.done.retain(|_, d| d.1 > now);
        if self.done.len() != n || self.dirty.is_some_and(|d| now >= d + CALM) {
            self.say();
        }
        self.done.values().map(|d| d.1).chain(self.dirty.map(|d| d + CALM)).min().map_or(-1, |t| t.saturating_duration_since(now).as_millis() as i32 + 1)
    }

    fn read_bus(&mut self) {
        if self.bus.as_mut().is_none_or(|b| b.read_write(Some(Duration::ZERO)).is_err()) {
            std::process::exit(3); // no D-Bus any more; the panel starts us again
        }
        while let Some(mut m) = self.bus.as_ref().and_then(|b| b.pop_message()) {
            match m.msg_type() {
                MessageType::Signal => self.heard(&m),
                MessageType::MethodCall => {
                    let _ = self.bus.as_ref().map(|b| b.send(m.error(&"org.freedesktop.DBus.Error.UnknownMethod".into(), c"No such thing")));
                }
                _ => if let Some(then) = m.get_reply_serial().and_then(|n| self.waits.remove(&n)) {
                    match m.as_result() {
                        Ok(m) => then(self, Ok(m)),
                        Err(e) => then(self, Err((e.name().unwrap_or("").to_string(), e.message().unwrap_or("").to_string()))),
                    }
                },
            }
        }
    }
}

fn main() {
    let Ok(mut bus) = Channel::get_private(BusType::System) else {
        eprintln!("drives: no D-Bus");
        std::process::exit(3);
    };
    bus.set_watch_enabled(true);
    let fd = bus.watch().fd;
    let mut c = Core { bus: Some(bus), ..Core::default() };
    let mut rules = vec![format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg0='{UDISKS}'"), format!("type='signal',sender='{UDISKS}',interface='{OBJECTS}'")];
    // the health of drives comes over the same bus, that does not wake us
    rules.extend(KNOWN.iter().filter(|i| **i != JOB).map(|i| format!("type='signal',sender='{UDISKS}',interface='{PROPS}',arg0='{i}'")));
    for r in rules {
        c.call(BUS, "/org/freedesktop/DBus", BUS, "AddMatch", |m| m.append1(r), |_, _| {});
    }
    c.load();
    let mut rest: Vec<u8> = vec![];
    loop {
        c.read_bus();
        let wait = c.due();
        c.bus.as_ref().inspect(|b| b.flush());
        let mut p = [fd, 0].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
        // SAFETY: two entries, and the kernel only writes to "revents"
        if unsafe { libc::poll(p.as_mut_ptr(), 2, wait) } <= 0 || p[1].revents == 0 {
            continue;
        }
        // first what happened, then what somebody wants
        c.read_bus();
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
            _ => std::process::exit(0), // the panel is gone
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words() {
        assert_eq!([size(31_999_000_000), size(1_500_000_000), size(8_000_000_000_000), size(512), size(2_000_000_000)], ["32 GB", "1.5 GB", "8 TB", "512 B", "2 GB"]);
        let w = |e: &str, t: &str, d| why("X", &(format!("org.freedesktop.UDisks2.Error.{e}"), t.into()), d, "/nowhere");
        assert!(w("NotAuthorizedDismissed", "", "mount").is_none());
        assert!(w("Failed", "mount: wrong fs type, bad option, bad superblock", "mount").unwrap().1);
        assert_eq!(w("Failed", "Error unlocking /dev/sdb1: Failed to activate device: Incorrect passphrase", "unlock").unwrap().0, "This is not the right password.");
        assert_eq!(w("DeviceBusy", "", "eject").unwrap().0, "X is still in use. Close what you have open from it and try again.");
        assert_eq!(clean("a\u{202e}b\n c"), "ab c");
    }
}
