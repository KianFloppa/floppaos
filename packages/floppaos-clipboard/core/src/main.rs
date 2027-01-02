// SPDX-License-Identifier: GPL-3.0-or-later
//! The history of what was copied. The window manager tells about every copy (ext-data-control); between two of them this sleeps. It says one
//! line of JSON: "state" (the list), "found" (for a search), "text" (all of one text). What it is told, one list each:
//!
//!   ["use",ID]                  copy it again
//!   ["pin",ID,BOOL] ["delete",ID] ["clear"]     "clear" leaves what is pinned
//!   ["get",ID] ["edit",ID,TEXT]                 a text, to change it
//!   ["find",WORDS]              in all of the texts, not only in what the list shows
//!   ["step",1|-1]               an older one, a newer one
//!   ["set",{max,keep}] ["open"]                 the settings; "open": they are read again
//!
//! What a password manager marks as secret is not even read. The settings are those of KDE's clipboard (klipperrc).

mod store;
mod wire;

use serde_json::{Value, json};
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use store::Store;
use wire::{Arg, Event, Wire};

/// The biggest thing that is kept, and how long an app may take to hand it over
const BIG: usize = 48 << 20;
const PATIENCE: Duration = Duration::from_secs(8);
/// The words are there and only an extra (the same with its colors) is missing: so long it is waited for
const EXTRA: Duration = Duration::from_millis(1200);
/// An empty clipboard: many apps empty it a moment before they put something new in. Only then the last thing comes back
const EMPTY: Duration = Duration::from_millis(150);
/// So that we know our own again
const MARK: &str = "application/x-floppaos-clip";
const SECRET: [&str; 4] = ["x-kde-passwordManagerHint", "org.nspasteboard.ConcealedType", "Clipboard Viewer Ignore", "ExcludeClipboardContentFromMonitorProcessing"];
const DISPLAY: u32 = 1;

fn home() -> PathBuf { std::env::var_os("HOME").map_or_else(|| "/".into(), PathBuf::from) }
fn place(var: &str, or: &str) -> PathBuf { std::env::var_os(var).filter(|d| !d.is_empty()).map_or_else(|| home().join(or), PathBuf::from) }

/// From KDE's settings
#[derive(Clone, Copy, PartialEq)]
struct Wishes {
    max: usize,
    /// also after signing out
    keep: bool,
    /// when the app that something was copied in ends, it can still be pasted
    hold: bool,
}

impl Wishes {
    fn read() -> Wishes {
        let mut w = Wishes { max: 20, keep: true, hold: true };
        let dirs = std::env::var("XDG_CONFIG_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/etc/xdg".into());
        for d in dirs.split(':').rev().map(PathBuf::from).chain([place("XDG_CONFIG_HOME", ".config")]) {
            let (t, mut on) = (std::fs::read_to_string(d.join("klipperrc")).unwrap_or_default(), false);
            for l in t.lines().map(str::trim) {
                if l.starts_with('[') {
                    on = l == "[General]";
                } else if let Some((k, v)) = l.split_once('=').filter(|_| on) {
                    let (yes, v) = (["true", "1", "yes", "on"].contains(&v.trim().to_ascii_lowercase().as_str()), v.trim());
                    match k.split("[$").next().unwrap_or("").trim() {
                        "MaxClipItems" => w.max = v.parse().unwrap_or(w.max).clamp(1, 2048),
                        "KeepClipboardContents" => w.keep = yes,
                        "NoEmptyClipboard" => w.hold = yes,
                        _ => {}
                    }
                }
            }
        }
        w
    }
    fn dir(self) -> PathBuf {
        if self.keep { place("XDG_DATA_HOME", ".local/share").join("floppaos/clipboard") } else { place("XDG_RUNTIME_DIR", ".cache").join("floppaos-clipboard") }
    }
}

/// Something is being copied: the data comes through pipes
struct Pull {
    offer: u32,
    parts: Vec<(String, Option<File>, Vec<u8>)>,
    until: Instant,
}
impl Pull {
    /// What matters is there, all of it
    fn enough(&self) -> bool { self.parts.first().is_some_and(|p| p.1.is_none() && !p.2.is_empty()) }
}

struct Core {
    w: Wire,
    manager: u32,
    seat: u32,
    device: u32,
    /// (number, version) of what the window manager has
    has: [(u32, u32); 2],
    /// the newest offers: number, kinds
    offers: Vec<(u32, Vec<String>)>,
    pull: Option<Pull>,
    /// what we hand out, the clip that it is, and if it still counts. One that was replaced can be asked for until the window manager has
    /// forgotten its number: a question that nobody takes would leave its file behind, and every paste after it would get the one before
    sources: Vec<(u32, u64, bool)>,
    /// the clipboard is empty: when something is put back into it
    empty: Option<(Instant, bool)>,
    now: Option<u64>,
    /// the first thing that we hear is what was there before
    heard: bool,
    wishes: Wishes,
    store: Store,
    said: String,
}

fn tell(line: &str) {
    let mut o = std::io::stdout().lock();
    if writeln!(o, "{line}").and_then(|_| o.flush()).is_err() {
        std::process::exit(0); // nobody listens any more
    }
}
fn over(why: &str) -> ! {
    eprintln!("clipboard: {why}");
    std::process::exit(3);
}

/// Which of these kinds are worth keeping, the most important one first
fn choose(l: &[String]) -> Vec<String> {
    let has = |t: &str| l.iter().any(|x| x == t).then(|| t.to_string());
    let text = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "STRING", "TEXT"].iter().find_map(|t| has(t));
    if let Some(files) = has("text/uri-list") {
        // cut or copied, and for programs that only take words
        return [Some(files), has("application/x-kde-cutselection"), has("x-special/gnome-copied-files"), text].into_iter().flatten().collect();
    }
    // a table comes as a picture too, and means its words
    if text.is_none() && let Some(p) = has("image/png").or_else(|| ["image/jpeg", "image/webp", "image/gif", "image/bmp", "image/svg+xml"].iter().find_map(|t| has(t))) {
        return vec![p];
    }
    text.map(|t| [Some(t), has("text/html"), has("text/rtf")].into_iter().flatten().collect()).unwrap_or_default()
}

/// Under which names a kind is offered: programs ask for the same words in many ways
fn names(kind: &str) -> Vec<&str> {
    match kind {
        "text/plain;charset=utf-8" | "UTF8_STRING" | "text/plain" | "STRING" | "TEXT" => vec!["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "STRING", "TEXT"],
        k => vec![k],
    }
}

impl Core {
    fn send(&mut self, to: u32, what: u16, args: &[Arg]) {
        if self.w.send(to, what, args).is_err() {
            over("the window manager is gone");
        }
    }

    fn say(&mut self) {
        let l: Vec<Value> = self.store.clips.iter().map(|c| {
            let mut o = json!({"key": c.id.to_string(), "kind": c.kind, "text": c.text, "more": c.more, "pin": c.pin, "now": self.now == Some(c.id)});
            if c.kind == "picture" {
                (o["file"], o["wide"], o["high"]) = (json!(self.store.path(c.id, 0)), json!(c.wide), json!(c.high));
            }
            o
        }).collect();
        let new = json!({"type": "state", "ready": self.device != 0, "max": self.wishes.max, "keep": self.wishes.keep, "items": l}).to_string();
        if new != self.said {
            tell(&new);
            self.said = new;
        }
    }

    fn settings(&mut self) {
        let new = Wishes::read();
        if new != self.wishes {
            self.wishes = new;
            self.store.go(new.dir());
            self.store.trim(new.max);
        }
    }

    // ---- from the window manager

    fn event(&mut self, mut e: Event) {
        match (e.from, e.what) {
            (DISPLAY, 0) => {
                let (_, _, why) = (e.num(), e.num(), e.text());
                over(&why);
            }
            // what there is: the way to the clipboard, and a seat
            (2, 0) => {
                let (n, what, version) = (e.num(), e.text(), e.num());
                match what.as_str() {
                    "ext_data_control_manager_v1" => self.has[0] = (n, version),
                    "wl_seat" if self.has[1].0 == 0 => self.has[1] = (n, version),
                    _ => {}
                }
            }
            // all of it was said
            (3, 0) => {
                if self.has[0].0 == 0 || self.has[1].0 == 0 {
                    over("the window manager does not let programs see the clipboard");
                }
                (self.seat, self.manager, self.device) = (self.w.new_id(), self.w.new_id(), self.w.new_id());
                let (s, m, d) = (self.seat, self.manager, self.device);
                self.send(2, 0, &[Arg::Num(self.has[1].0), Arg::Text("wl_seat"), Arg::Num(1), Arg::Num(s)]);
                self.send(2, 0, &[Arg::Num(self.has[0].0), Arg::Text("ext_data_control_manager_v1"), Arg::Num(1), Arg::Num(m)]);
                self.send(m, 1, &[Arg::Num(d), Arg::Num(s)]);
                self.say();
            }
            (d, 0) if d == self.device => {
                let n = e.num();
                self.offers.push((n, vec![]));
            }
            (d, 1) if d == self.device => {
                let n = e.num();
                self.selected(n);
            }
            (d, 2) if d == self.device => over("the clipboard was taken away"),
            // what is only marked is not kept
            (d, 3) if d == self.device => {
                let n = e.num();
                self.forget(n);
            }
            (s, 0) if self.sources.iter().any(|o| o.0 == s) => {
                // the file belongs to this question, whatever comes of it: a file that stays behind would be taken for the next one
                let (kind, file) = (e.text(), self.w.file());
                if let Some(f) = file {
                    self.hand_out(s, &kind, f);
                }
            }
            // it can be said twice, but only the first time there is something to take back
            (s, 1) if self.sources.iter().any(|o| o.0 == s && o.2) => {
                self.sources.iter_mut().filter(|o| o.0 == s).for_each(|o| o.2 = false);
                self.send(s, 1, &[]);
            }
            // a number is free again
            (DISPLAY, 1) => {
                let n = e.num();
                self.sources.retain(|o| o.0 != n);
            }
            (o, 0) if o >= 0xff00_0000 => {
                let kind = e.text();
                if let Some(x) = self.offers.iter_mut().find(|x| x.0 == o && x.1.len() < 200) {
                    x.1.push(kind);
                }
            }
            _ => {}
        }
    }

    fn forget(&mut self, offer: u32) {
        if let Some(i) = self.offers.iter().position(|o| o.0 == offer) {
            self.offers.remove(i);
            self.send(offer, 1, &[]);
        }
    }

    fn selected(&mut self, offer: u32) {
        let first = !std::mem::replace(&mut self.heard, true);
        if offer == 0 {
            // the app is gone, or somebody has just signed in. What it still sends is read to the end: it may have closed right after copying
            self.empty = Some((Instant::now() + EMPTY, first));
            return;
        }
        self.empty = None;
        // the one before came through already, only an extra was missing: it is kept
        if self.pull.as_ref().is_some_and(Pull::enough) {
            self.keep();
        }
        self.pull = None;
        // everything older is over
        for o in self.offers.iter().map(|o| o.0).take_while(|o| *o != offer).collect::<Vec<_>>() {
            self.forget(o);
        }
        let Some(kinds) = self.offers.iter().find(|o| o.0 == offer).map(|o| o.1.clone()) else { return };
        if kinds.iter().any(|k| k == MARK) {
            return self.forget(offer); // our own
        }
        self.now = None;
        let want = if kinds.iter().any(|k| SECRET.contains(&k.as_str())) { vec![] } else { choose(&kinds) };
        let mut parts = vec![];
        for kind in want {
            let mut p = [0; 2];
            // SAFETY: two places for two files, which are ours from then on
            if unsafe { libc::pipe2(p.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } != 0 {
                break;
            }
            // SAFETY: just made
            let (from, to) = unsafe { (File::from_raw_fd(p[0]), OwnedFd::from_raw_fd(p[1])) };
            // the app writes in its own way: it does not expect a pipe that says "later"
            // SAFETY: plain flags on our own file
            unsafe { libc::fcntl(to.as_raw_fd(), libc::F_SETFL, 0) };
            self.send(offer, 0, &[Arg::Text(&kind), Arg::File(to.as_raw_fd())]);
            parts.push((kind, Some(from), vec![]));
        }
        if parts.is_empty() {
            self.forget(offer);
        } else {
            self.pull = Some(Pull { offer, parts, until: Instant::now() + PATIENCE });
        }
        self.say();
    }

    /// Something has come through the pipes, or the time is over
    fn pulled(&mut self) {
        let Some(p) = &mut self.pull else { return };
        let mut b = [0; 65536];
        for (_, f, d) in &mut p.parts {
            while let Some(file) = f {
                match file.read(&mut b) {
                    Ok(0) => *f = None,
                    Ok(n) => {
                        d.extend_from_slice(&b[..n]);
                        if d.len() > BIG {
                            (*f, *d) = (None, vec![]);
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => (*f, *d) = (None, vec![]),
                }
            }
        }
        if p.enough() {
            p.until = p.until.min(Instant::now() + EXTRA);
        }
        let late = Instant::now() >= p.until;
        if !late && p.parts.iter().any(|x| x.1.is_some()) {
            return;
        }
        self.keep();
        self.say();
    }

    /// What has come goes into the list
    fn keep(&mut self) {
        let Some(p) = self.pull.take() else { return };
        // half of something is nothing
        let whole = p.enough();
        let data: Vec<(String, Vec<u8>)> = p.parts.into_iter().filter(|x| x.1.is_none() && !x.2.is_empty()).map(|x| (x.0, x.2)).collect();
        self.settings();
        let blank = !whole || data.first().is_none_or(|(k, d)| names(k).len() > 1 && d.iter().all(u8::is_ascii_whitespace));
        if !blank {
            self.now = self.store.add(&data, self.wishes.max);
        }
        self.forget(p.offer);
    }

    /// Nothing new came into the empty clipboard: what was in it last can be pasted again
    fn refill(&mut self) {
        let Some((_, first)) = self.empty.filter(|e| self.pull.is_none() && Instant::now() >= e.0) else { return };
        self.empty = None;
        let back = self.now.or_else(|| self.store.clips.first().map(|c| c.id)).filter(|_| self.wishes.hold && (first || self.now.is_some() || !self.sources.iter().any(|s| s.2)));
        self.now = None;
        if let Some(id) = back {
            self.give(id);
        }
        self.say();
    }

    // ---- to the others

    fn give(&mut self, id: u64) {
        let Some(i) = self.store.find(id) else { return };
        let s = self.w.new_id();
        let (m, d) = (self.manager, self.device);
        self.send(m, 0, &[Arg::Num(s)]);
        for t in self.store.clips[i].types.clone() {
            names(&t).iter().for_each(|n| self.send(s, 0, &[Arg::Text(n)]));
        }
        self.send(s, 0, &[Arg::Text(MARK)]);
        self.send(d, 0, &[Arg::Num(s)]);
        // the window manager takes the old ones back with a message of its own
        self.sources.push((s, id, true));
        self.now = Some(id);
    }

    fn hand_out(&mut self, source: u32, kind: &str, to: OwnedFd) {
        let Some(id) = self.sources.iter().find(|s| s.0 == source).map(|s| s.1) else { return };
        let Some(c) = self.store.find(id).map(|i| &self.store.clips[i]) else { return };
        let Some(n) = c.types.iter().position(|t| names(t).contains(&kind)) else { return };
        let Ok(mut from) = File::open(self.store.path(id, n)) else { return };
        // whoever pastes may be slow: not in the way of everything else
        std::thread::spawn(move || {
            // SAFETY: plain flags on a file of ours
            unsafe { libc::fcntl(to.as_raw_fd(), libc::F_SETFL, 0) };
            let _ = std::io::copy(&mut from, &mut File::from(to));
        });
    }

    // ---- what somebody wants

    fn order(&mut self, line: &[u8]) {
        let Ok(Value::Array(a)) = serde_json::from_slice(line) else { return };
        let text = |n: usize| a.get(n).and_then(Value::as_str).unwrap_or("");
        let id = text(1).parse::<u64>().unwrap_or(0);
        match text(0) {
            "use" => {
                self.store.top(id);
                self.give(id);
            }
            "pin" => {
                self.store.pin(id, a.get(2) == Some(&Value::Bool(true)));
                self.store.trim(self.wishes.max);
            }
            "delete" => {
                self.store.delete(id);
                self.gone();
            }
            "clear" => {
                self.store.clear();
                self.gone();
            }
            "get" => if let Some(t) = self.store.text(id) { tell(&json!({"type": "text", "key": text(1), "text": t}).to_string()) },
            "edit" if !text(2).trim().is_empty() => {
                let pin = self.store.find(id).is_some_and(|i| self.store.clips[i].pin);
                self.store.delete(id);
                if let Some(new) = self.store.add(&[("text/plain;charset=utf-8".into(), text(2).into())], self.wishes.max) {
                    self.store.pin(new, pin);
                    self.give(new);
                }
            }
            "find" => tell(&json!({"type": "found", "words": text(1), "keys": self.store.search(text(1)).iter().map(u64::to_string).collect::<Vec<_>>()}).to_string()),
            "step" => {
                let at = self.now.and_then(|n| self.store.find(n)).map_or(0, |i| i as i64);
                let n = self.store.clips.len() as i64;
                if n > 0 {
                    let id = self.store.clips[(at + a.get(1).and_then(Value::as_i64).unwrap_or(1)).rem_euclid(n) as usize].id;
                    self.give(id);
                }
            }
            "set" => {
                let w = &a[1.min(a.len() - 1)];
                for (k, v) in [("MaxClipItems", w["max"].as_u64().map(|n| n.clamp(1, 2048).to_string())), ("KeepClipboardContents", w["keep"].as_bool().map(|b| b.to_string()))] {
                    if let Some(v) = v {
                        // KDE's own tool: it knows about locks and tells everybody
                        let r = std::process::Command::new("kwriteconfig6").args(["--file", "klipperrc", "--group", "General", "--key", k, &v]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).status();
                        if let Err(e) = r {
                            eprintln!("clipboard: kwriteconfig6: {e}");
                        }
                    }
                }
                self.settings();
            }
            "open" => self.settings(),
            _ => return,
        }
        self.say();
    }

    /// What was copied last may be deleted now: then nobody can paste it any more
    fn gone(&mut self) {
        if self.now.is_some_and(|n| self.store.find(n).is_none()) || self.now.is_none() {
            self.now = None;
            let d = self.device;
            match self.store.clips.first().map(|c| c.id) {
                Some(id) => self.give(id),
                None => self.send(d, 0, &[Arg::Num(0)]),
            }
        }
    }
}

fn main() {
    let w = Wire::open().unwrap_or_else(|e| over(&format!("no Wayland: {e}")));
    let wishes = Wishes::read();
    let mut store = Store::open(wishes.dir());
    store.trim(wishes.max);
    let mut c = Core { w, manager: 0, seat: 0, device: 0, has: [(0, 0); 2], offers: vec![], pull: None, sources: vec![], empty: None, now: None, heard: false, wishes, store, said: String::new() };
    let (r, s) = (c.w.new_id(), c.w.new_id());
    c.send(DISPLAY, 1, &[Arg::Num(r)]);
    c.send(DISPLAY, 0, &[Arg::Num(s)]);
    let mut rest: Vec<u8> = vec![];
    loop {
        let mut p: Vec<libc::pollfd> = [0, c.w.fd()].into_iter().chain(c.pull.iter().flat_map(|p| p.parts.iter().filter_map(|x| x.1.as_ref().map(|f| f.as_raw_fd())))).map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 }).collect();
        let next = c.pull.as_ref().map(|p| p.until).or(c.empty.map(|e| e.0));
        let wait = next.map_or(-1, |t| t.saturating_duration_since(Instant::now()).as_millis() as i32 + 1);
        // SAFETY: as many entries as said, and the kernel only writes to "revents"
        if unsafe { libc::poll(p.as_mut_ptr(), p.len() as _, wait) } < 0 {
            continue;
        }
        if p[1].revents != 0 {
            let end = c.w.read();
            while let Some(e) = c.w.event() {
                c.event(e);
            }
            if end.is_err() {
                over("the window manager is gone");
            }
        }
        c.pulled();
        c.refill();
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
                _ => std::process::exit(0), // the panel is gone
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kinds() {
        let c = |l: &[&str]| choose(&l.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(c(&["image/png", "text/html", "UTF8_STRING", "text/plain"]), ["UTF8_STRING", "text/html"]);
        assert_eq!(c(&["text/html", "image/bmp", "image/png"]), ["image/png"]);
        assert_eq!(c(&["text/plain", "text/uri-list"]), ["text/uri-list", "text/plain"]);
        assert!(c(&["application/x-secret-thing"]).is_empty());
    }
}
