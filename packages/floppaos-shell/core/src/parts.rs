// SPDX-License-Identifier: GPL-3.0-or-later
//! The signs that are ours (network, sound, battery ...). Their cores run here, once each, and say what the sign shows. What opens over a sign is QML in a program
//! of its own (../panels) that starts when it is needed and ends soon after: its bridges start "relay/NAME" as their core, which is this program again and only passes
//! lines on to the core that runs here. So nothing is kept twice, and Qt costs nothing while nothing is open.
use crate::child::Core;
use crate::menu::{self, Do, Entry};
use serde_json::{Value, json};
use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// name, title, place in the order of the tray
const ALL: [(&str, &str, &str); 7] = [("network", "Networks", "Hardware"), ("sound", "Sound", "Hardware"), ("bluetooth", "Bluetooth", "Hardware"), ("power", "Power and brightness", "Hardware"), ("drives", "Drives", "Hardware"), ("player", "Media player", "SystemServices"), ("clipboard", "Clipboard", "SystemServices")];
/// Signs without a core of their own: name, title, whose core says it
const MORE: [(&str, &str, &str); 2] = [("keyboard", "Keyboard layout", "power"), ("microphone", "Microphone", "sound")];
pub const BELL: &str = "notifications";
/// More than this waits for somebody who does not read: he is gone
const MOST: usize = 64 << 20;

fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or_default() }
pub fn id(name: &str) -> String { format!("org.floppaos.{name}") }
fn place() -> PathBuf { std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from).join("floppaos-shell") }

struct Line { sock: UnixStream, rest: Vec<u8>, out: Vec<u8> }
impl Line {
    fn push(&mut self, l: &[u8]) -> bool { self.out.extend_from_slice(l); self.out.push(b'\n'); self.flush() && self.out.len() < MOST }
    fn flush(&mut self) -> bool {
        while !self.out.is_empty() {
            match self.sock.write(&self.out) { Ok(0) => return false, Ok(n) => { self.out.drain(..n); } Err(e) if e.kind() == ErrorKind::WouldBlock => return true, Err(e) if e.kind() == ErrorKind::Interrupted => {} Err(_) => return false }
        }
        true
    }
    /// Whole lines; None: it ended
    fn hear(&mut self) -> Option<Vec<Vec<u8>>> {
        let mut b = [0; 16384];
        loop {
            match self.sock.read(&mut b) { Ok(0) => return None, Ok(n) => self.rest.extend_from_slice(&b[..n]), Err(e) if e.kind() == ErrorKind::WouldBlock => break, Err(e) if e.kind() == ErrorKind::Interrupted => {} Err(_) => return None }
        }
        Some(whole(&mut self.rest))
    }
}
/// Takes the whole lines off the front
pub fn whole(rest: &mut Vec<u8>) -> Vec<Vec<u8>> {
    let Some(end) = rest.iter().rposition(|b| *b == b'\n') else { return vec![] };
    rest.drain(..=end).collect::<Vec<_>>().split(|b| *b == b'\n').filter(|l| !l.is_empty()).map(<[u8]>::to_vec).collect()
}

struct Part { name: &'static str, title: &'static str, class: &'static str, core: Core, door: Option<UnixListener>, lines: Vec<Line>, said: Vec<u8>, state: Value }
/// What the shell has to do about it
pub enum News { Sign, Open(&'static str), Popups(bool) }

pub struct Parts { all: Vec<Part>, bell: Option<Line>, pub bell_again: Option<std::time::Instant>, bell_state: Value, which: &'static str, popup: bool, awake: bool }

/// What a sign looks like
#[derive(Debug, PartialEq, Default)]
pub struct Sign { pub status: &'static str, pub icon: String, pub tip: String, pub badge: String, pub dot: bool, pub alarm: bool,
    /// letters in the place of an icon
    pub text: String }

/// The state in a line of a core. Sound writes "state {...}", all others {"type": "state", ...}
fn state(l: &[u8]) -> Option<Value> {
    if let Some(r) = l.strip_prefix(b"state ") { return serde_json::from_slice(r).ok() }
    if !l.starts_with(b"{") { return None }
    serde_json::from_slice::<Value>(l).ok().filter(|v| v["type"] == "state")
}
/// The microphones, and the programs that listen to one. What the speakers play can be recorded too: that is none
fn mics(v: &Value) -> (Vec<&Value>, Vec<&Value>) {
    let l = |k: &str| v[k].as_array().map(|l| l.iter().collect::<Vec<_>>()).unwrap_or_default();
    let ins = l("ins");
    let recs = l("recs").into_iter().filter(|r| ins.iter().any(|d| d["id"] == r["device"])).collect();
    (ins, recs)
}
/// Muted: all that are listened to, or all there are
fn hushed(v: &Value) -> bool {
    let (ins, recs) = mics(v);
    let used: Vec<&&Value> = ins.iter().filter(|d| recs.iter().any(|r| r["device"] == d["id"])).collect();
    if used.is_empty() { !ins.is_empty() && ins.iter().all(|d| d["muted"] == true) } else { used.iter().all(|d| d["muted"] == true) }
}
fn speaker(v: &Value) -> Option<&Value> { v["outs"].as_array()?.iter().find(|d| d["chosen"] == true) }

pub fn sign(name: &str, v: &Value) -> Sign {
    let none = vec![];
    let list = |k: &str| v[k].as_array().unwrap_or(&none);
    let symbol = |i: &str, or: &str| { let i = if i.is_empty() { or } else { i }; if i.ends_with("-symbolic") { i.to_string() } else { format!("{i}-symbolic") } };
    let on = |b: bool| if b { "active" } else { "passive" };
    match name {
        "network" => Sign { status: "active", icon: symbol(s(v, "icon"), "network-wireless-disconnected"), tip: format!("Networks\n{}", match s(v, "tip") { "" if v["ready"] == true => "Not connected", "" => "Waiting for the network service", t => t }), ..Sign::default() },
        "sound" => {
            let o = speaker(v);
            let loud = o.and_then(|o| o["volume"].as_f64()).unwrap_or(0.0).round() as i64;
            let quiet = o.is_none_or(|o| o["muted"] == true);
            let icon = if quiet || loud == 0 { "audio-volume-muted" } else if loud <= 25 { "audio-volume-low" } else if loud <= 75 { "audio-volume-medium" } else { "audio-volume-high" };
            Sign { status: "active", icon: symbol(icon, ""), tip: o.map_or("No speakers or headphones".into(), |o| format!("{}\n{}", if quiet { "Muted".into() } else { format!("Volume {loud} %") }, s(o, "name"))), ..Sign::default() }
        }
        "bluetooth" => Sign { status: on(v["on"] == true), icon: symbol(s(v, "icon"), "network-bluetooth-inactive"), tip: format!("Bluetooth\n{}", if s(v, "tip").is_empty() { "Waiting for the Bluetooth service" } else { s(v, "tip") }), ..Sign::default() },
        "power" => Sign { status: if v["show"] != true { "hidden" } else if v["low"] == true { "attention" } else { "active" }, icon: symbol(s(v, "icon"), "battery-missing"), tip: format!("Power and brightness\n{}", s(v, "tip")), dot: v["awake"]["mine"] == true, alarm: v["low"] == true, ..Sign::default() },
        "drives" => {
            let l = list("items");
            let tip = if l.iter().any(|i| i["busy"] == "eject") { "Still writing. Do not pull it out yet".into() } else if l.is_empty() { "Nothing is plugged in".into() } else { l.iter().map(|i| if s(i, "free").is_empty() { s(i, "name").to_string() } else { format!("{}, {} free", s(i, "name"), s(i, "free")) }).collect::<Vec<_>>().join("\n") };
            Sign { status: on(!l.is_empty()), icon: "device-notifier-symbolic".into(), tip: format!("Drives\n{tip}"), ..Sign::default() }
        }
        "player" => {
            let n = &v["now"];
            let there = n["there"] == true;
            let title = if s(n, "title").is_empty() { s(n, "name") } else { s(n, "title") };
            Sign { status: on(there), icon: if n["status"] == "playing" { "media-playback-playing-symbolic" } else if there { "media-playback-paused-symbolic" } else { "media-playback-stopped-symbolic" }.into(), tip: if there { [title, s(n, "artist")].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n") } else { "Nothing is playing".into() }, ..Sign::default() }
        }
        "clipboard" => {
            let l = list("items");
            let tip = l.iter().find(|i| i["now"] == true).map_or("Nothing to paste".into(), |i| if i["kind"] == "picture" { "A picture".into() } else { s(i, "text").chars().take(120).collect::<String>() });
            Sign { status: on(!l.is_empty()), icon: "klipper-symbolic".into(), tip: format!("Clipboard\n{tip}"), ..Sign::default() }
        }
        "keyboard" => {
            let (l, n) = (list("layouts"), v["layout"].as_u64().unwrap_or(0) as usize);
            let one = l.get(n).unwrap_or(&Value::Null);
            Sign { status: if l.len() > 1 { "active" } else { "hidden" }, icon: "input-keyboard-symbolic".into(), text: s(one, "short").into(), tip: format!("Keyboard layout\n{}", s(one, "name")), ..Sign::default() }
        }
        "microphone" => {
            let (recs, quiet) = (mics(v).1, hushed(v));
            let mut who: Vec<&str> = recs.iter().map(|r| s(r, "name")).collect();
            who.dedup();
            Sign { status: if recs.is_empty() { "hidden" } else { "active" }, icon: if quiet { "microphone-sensitivity-muted-symbolic" } else { "audio-input-microphone-symbolic" }.into(), tip: format!("{}\nUsed by {}", if quiet { "Microphone muted" } else { "Microphone" }, who.join(", ")), ..Sign::default() }
        }
        _ => {
            let n = |k: &str| v[k].as_i64().unwrap_or(0);
            let quiet = v["dnd"]["on"] == true;
            let mut tip = vec!["Notifications".to_string()];
            if n("jobs") > 0 { tip.push(if n("jobs") == 1 { "1 job".into() } else { format!("{} jobs", n("jobs")) }) }
            if n("unread") > 0 { tip.push(format!("{} unread", n("unread"))) }
            if quiet { tip.push("Do not disturb is on".into()) } else if tip.len() == 1 { tip.push("Nothing new".into()) }
            Sign { status: on(quiet || n("jobs") + n("unread") + n("waits") > 0), icon: if quiet || v["valid"] == false { "notifications-disabled-symbolic" } else if n("unread") > 0 { "notification-active-symbolic" } else { "notification-inactive-symbolic" }.into(), tip: tip.join("\n"), badge: if n("unread") > 0 && !quiet { n("unread").min(99).to_string() } else { String::new() }, ..Sign::default() }
        }
    }
}

/// A message on the screen, as the bridges say it while a panel is open. The words can come from a device: no marks in them
fn note(app: &str, icon: &str, page: &str, v: &Value) {
    let text = s(v, "text").replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    run("busctl", &["--user", "call", "--", "org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify", "susssasa{sv}i", app, "0", icon, s(v, "title"), &text, "0", "1", "desktop-entry", "s", page, "-1"]);
}
pub fn run(program: &str, with: &[&str]) {
    match Command::new(program).args(with).stdin(Stdio::null()).stdout(Stdio::null()).spawn() { Ok(mut p) => { std::thread::spawn(move || p.wait()); } Err(e) => eprintln!("shell: {program}: {e}") }
}

impl Parts {
    /// which: the drives that are shown. popup: their panel opens by itself
    pub fn new(which: &'static str, popup: bool) -> Parts {
        let dir = place();
        let _ = std::fs::create_dir_all(&dir);
        // SAFETY: a path without a zero. Only this user
        unsafe { if let Ok(d) = std::ffi::CString::new(dir.as_os_str().as_encoded_bytes()) { libc::chmod(d.as_ptr(), 0o700); } }
        let all = ALL.iter().map(|(name, title, class)| {
            let door = dir.join(name);
            let _ = std::fs::remove_file(&door);
            let door = UnixListener::bind(&door).and_then(|d| d.set_nonblocking(true).map(|()| d)).inspect_err(|e| eprintln!("shell: {}: {e}", door.display())).ok();
            Part { name, title, class, core: Core::new(&format!("/usr/lib/floppaos/{name}"), &format!("FLOPPAOS_{}", name.to_uppercase())), door, lines: vec![], said: vec![], state: Value::Null }
        }).collect();
        let mut p = Parts { all, bell: None, bell_again: None, bell_state: Value::Null, which, popup, awake: false };
        for n in 0..p.all.len() { p.first(n) }
        p.ring();
        p
    }
    /// What a core has to know right after its start
    fn first(&mut self, n: usize) {
        match self.all[n].name { "drives" => { let w = self.which; self.all[n].core.tell(&json!(["set", {"which": w}])) } "power" if self.awake => self.all[n].core.tell(&json!(["awake", true])), _ => {} }
    }
    fn ring(&mut self) {
        let at = std::env::var_os("FLOPPAOS_NOTIFICATIONS").map_or_else(|| place().with_file_name("floppaos-notifications").join("panel"), PathBuf::from);
        self.bell_again = None;
        match UnixStream::connect(at).and_then(|b| b.set_nonblocking(true).map(|()| b)) { Ok(sock) => self.bell = Some(Line { sock, rest: vec![], out: vec![] }), Err(_) => self.bell_again = Some(std::time::Instant::now() + std::time::Duration::from_secs(5)) }
    }

    /// Everything that can wake us, and whether it also waits to write
    pub fn fds(&self, into: &mut Vec<(i32, bool)>) {
        for p in &self.all { into.push((p.core.fd(), false)); into.extend(p.door.iter().map(|d| (d.as_raw_fd(), false))); into.extend(p.lines.iter().map(|l| (l.sock.as_raw_fd(), !l.out.is_empty()))) }
        into.extend(self.bell.iter().map(|b| (b.sock.as_raw_fd(), !b.out.is_empty())));
    }
    pub fn again(&self) -> impl Iterator<Item = std::time::Instant> { self.all.iter().filter_map(|p| p.core.again).chain(self.bell_again) }
    /// Those that ended and whose time has come
    pub fn restart(&mut self) {
        let t = std::time::Instant::now();
        for n in 0..self.all.len() { if self.all[n].core.again.is_some_and(|a| a <= t) { self.all[n].lines.clear(); self.all[n].core.start(); self.first(n) } }
        if self.bell_again.is_some_and(|a| a <= t) { self.ring() }
    }

    pub fn hear(&mut self) -> Vec<News> {
        let mut news = vec![];
        for p in &mut self.all {
            while let Some(Ok((sock, _))) = p.door.as_ref().map(UnixListener::accept) {
                let _ = sock.set_nonblocking(true);
                let mut l = Line { sock, rest: vec![], out: vec![] };
                if p.said.is_empty() || l.push(&p.said) { p.lines.push(l) }
            }
            let ran = p.core.again.is_none();
            for l in p.core.lines() {
                if let Some(v) = state(&l) { p.said.clone_from(&l); if p.state != v { p.state = v; news.push(News::Sign) } }
                else if p.lines.is_empty() && let Ok(v) = serde_json::from_slice::<Value>(&l) {
                    // no panel is there to do it
                    match (p.name, s(&v, "type")) {
                        ("bluetooth", "note") => note("Bluetooth", "preferences-system-bluetooth", "kcm_bluetooth", &v),
                        ("power", "note") => note("Battery", "battery-low", "kcm_floppaos_power", &v),
                        ("drives", "note") => note("Drives", if v["bad"] == true { "dialog-warning" } else { "media-eject" }, "org.kde.plasmashell", &v),
                        ("drives", "open") => run("xdg-open", &[s(&v, "path")]),
                        ("drives", "new") if self.popup => news.push(News::Open("drives")),
                        ("network", "settings") => run("kcmshell6", &["kcm_networkmanagement"]),
                        _ => {}
                    }
                }
                p.lines.retain_mut(|c| c.push(&l));
            }
            // it ended: a panel has to begin anew with the next one
            if ran && p.core.again.is_some() { p.lines.clear(); p.said.clear(); p.state = Value::Null; news.push(News::Sign) }
            let had = p.lines.len();
            let mut told = vec![];
            p.lines.retain_mut(|c| c.flush() && c.hear().is_some_and(|l| { told.extend(l); true }));
            for l in &told {
                if p.name == "power" && let Ok(v) = serde_json::from_slice::<Value>(l) && v[0] == "awake" { self.awake = v[1] == true }
                p.core.say(l);
            }
            // nobody looks any more, also when the panel was killed
            if had > 0 && p.lines.is_empty() { match p.name { "sound" => p.core.say(b"watch 0"), "power" | "clipboard" => {} _ => p.core.tell(&json!(["close"])) } }
        }
        if let Some(b) = &mut self.bell {
            match b.hear().filter(|_| b.flush()) {
                None => { self.bell = None; self.bell_state = Value::Null; self.bell_again = Some(std::time::Instant::now() + std::time::Duration::from_millis(300)); news.push(News::Sign) }
                Some(l) => for v in l.iter().filter_map(|l| serde_json::from_slice::<Value>(l).ok()) {
                    match s(&v, "type") {
                        "state" => if self.bell_state != v { self.bell_state = v; news.push(News::Sign) },
                        "popups" => news.push(News::Popups(v["list"].as_array().is_some_and(|l| !l.is_empty()))),
                        "show" => news.push(News::Open(BELL)),
                        _ => {}
                    }
                }
            }
        }
        news
    }

    fn owner(name: &str) -> &str { MORE.iter().find(|m| m.0 == name).map_or(name, |m| m.2) }
    pub fn state_of(&self, name: &str) -> &Value { let name = Parts::owner(name); self.all.iter().find(|p| p.name == name).map_or(&self.bell_state, |p| &p.state) }
    fn tell(&mut self, name: &str, v: &Value) {
        let name = Parts::owner(name);
        if name == "power" && v[0] == "awake" { self.awake = v[1] == true }
        if let Some(p) = self.all.iter_mut().find(|p| p.name == name) { p.core.tell(v) } else if let Some(b) = &mut self.bell { b.push(v.to_string().as_bytes()); }
    }
    /// For the core of the tray, which puts all signs in one order
    pub fn applets(&self) -> Value {
        json!(["applets", self.all.iter().map(|p| (p.name, p.title, p.class)).chain(MORE.map(|m| (m.0, m.1, "Hardware"))).chain([(BELL, "Notifications", "SystemServices")]).map(|(n, t, c)| json!({"id": id(n), "title": t, "category": c, "status": sign(n, self.state_of(n)).status})).collect::<Vec<_>>()])
    }
    pub fn name(key: &str) -> Option<&'static str> { let n = key.strip_prefix("org.floppaos.")?; ALL.iter().map(|a| a.0).chain(MORE.map(|m| m.0)).chain([BELL]).find(|a| *a == n) }
    /// An entry of the tray with everything that is drawn
    pub fn dress(&self, i: &Value) -> Value {
        let Some(n) = Parts::name(s(i, "key")) else { return i.clone() };
        let g = sign(n, self.state_of(n));
        let mut i = i.clone();
        i["icon"] = json!({"name": g.icon});
        i["tip"] = json!(g.tip.lines().collect::<Vec<_>>());
        i["alarm"] = json!(g.alarm);
        i["badge"] = json!(g.badge);
        i["text"] = json!(g.text);
        i["dot"] = json!(g.dot);
        i
    }

    // ---- clicks

    /// A left click that opens nothing
    pub fn click(&mut self, n: &str) -> bool {
        match n { "keyboard" => self.tell(n, &json!(["next"])), "microphone" => self.hush(), _ => return false }
        true
    }
    /// All microphones off; or on again, those that a program listens to (all when there is none)
    fn hush(&mut self) {
        let v = self.state_of("microphone").clone();
        let (quiet, (ins, recs)) = (hushed(&v), mics(&v));
        let l: Vec<String> = ins.iter().filter(|d| if quiet { d["muted"] == true && (recs.is_empty() || recs.iter().any(|r| r["device"] == d["id"])) } else { d["muted"] != true }).map(|d| format!("mute in {} {}", d["id"], u8::from(!quiet))).collect();
        if let Some(p) = self.all.iter_mut().find(|p| p.name == "sound") { for l in l { p.core.say(l.as_bytes()) } }
    }
    pub fn middle(&mut self, n: &str) {
        let v = self.state_of(n).clone();
        match n {
            "network" if v["wifi"].is_boolean() || v["airplane"] == true => self.tell(n, &json!(["airplane", v["airplane"] != true])),
            "sound" => self.mute(),
            "bluetooth" if v["there"] == true && v["hard"] != true => self.tell(n, &json!(["power", v["on"] != true])),
            "power" => self.tell(n, &json!(["awake", v["awake"]["mine"] != true])),
            "player" => self.tell(n, &json!(["toggle"])),
            "microphone" => self.hush(),
            BELL => self.tell(n, &json!(["dnd-toggle"])),
            _ => {}
        }
    }
    fn sound(&mut self, f: impl FnOnce(&Value, i64) -> String) {
        let Some(p) = self.all.iter_mut().find(|p| p.name == "sound") else { return };
        let Some(l) = speaker(&p.state).map(|o| f(o, o["id"].as_i64().unwrap_or(0))) else { return };
        p.core.say(l.as_bytes());
    }
    fn mute(&mut self) { self.sound(|o, id| format!("mute out {id} {}", u8::from(o["muted"] != true))) }
    pub fn wheel(&mut self, n: &str, steps: i32) {
        match n {
            // the step of the volume keys
            "sound" => { let step = self.state_of(n)["keys"]["VolumeStep"].as_i64().unwrap_or(5); self.sound(|o, id| { let v = o["volume"].as_f64().unwrap_or(0.0).round() as i64; format!("volume out {id} {}", (v + i64::from(steps) * step).clamp(0, v.max(100))) }) }
            "microphone" => {
                let v = self.state_of(n).clone();
                let (ins, recs) = mics(&v);
                if let Some(p) = self.all.iter_mut().find(|p| p.name == "sound") { for d in ins.iter().filter(|d| recs.iter().any(|r| r["device"] == d["id"])) { p.core.say(format!("volume in {} {}", d["id"], (d["volume"].as_f64().unwrap_or(0.0).round() as i64 + i64::from(steps) * 5).clamp(0, 100)).as_bytes()) } }
            }
            "keyboard" => self.tell(n, &json!([if steps > 0 { "previous" } else { "next" }])),
            "power" => for _ in 0..steps.abs() { self.tell(n, &json!(["step", steps > 0])) },
            "player" => self.tell(n, &json!(["wheel", steps])),
            _ => {}
        }
    }
    pub fn act(&mut self, n: &str, v: &Value) { if *v == "mute" { if n == "microphone" { self.hush() } else { self.mute() } } else { self.tell(n, v) } }
    pub fn menu(&self, n: &'static str) -> Vec<Entry> {
        let v = self.state_of(n);
        let tell = |t: &str, i: &str, w: Value| menu::say(t, i, Do::Part(n, w));
        let page = |t: &str, p: &'static str| menu::say(t, "configure", Do::Settings(p));
        let mut l = match n {
            "network" => {
                let (mut l, plane) = (vec![], v["airplane"] == true);
                if v["wifi"].is_boolean() && !plane { l.push(tell(if v["wifi"] == true { "Turn Wi-Fi off" } else { "Turn Wi-Fi on" }, "network-wireless", json!(["wifi", v["wifi"] != true]))) }
                if v["wifi"].is_boolean() || plane { l.push(tell(if plane { "Turn airplane mode off" } else { "Turn airplane mode on" }, "network-flightmode-on", json!(["airplane", !plane]))) }
                l
            }
            "sound" => speaker(v).map(|o| tell(if o["muted"] == true { "Sound on" } else { "Mute" }, "audio-volume-muted", json!("mute"))).into_iter().collect(),
            "bluetooth" if v["there"] == true && v["hard"] != true => vec![tell(if v["on"] == true { "Turn Bluetooth off" } else { "Turn Bluetooth on" }, "preferences-system-bluetooth", json!(["power", v["on"] != true]))],
            "power" => { let m = v["awake"]["mine"] == true; vec![Entry { on: m, ..tell("Keep the PC awake", "system-suspend-inhibited", json!(["awake", !m])) }] }
            "player" => {
                let (o, play) = (&v["now"], v["now"]["status"] == "playing");
                let can = |k: &str| o["can"][k] == true;
                let e = |t: &str, i: &str, w: &str, ok: bool| Entry { off: !ok, ..tell(t, i, json!([w])) };
                let mut l = vec![];
                if can("raise") { l.push(tell(&format!("Open {}", s(o, "name")), "go-up-symbolic", json!(["raise"]))) }
                l.extend([e("Previous", "media-skip-backward", "previous", can("previous")), e(if play { "Pause" } else { "Play" }, if play { "media-playback-pause" } else { "media-playback-start" }, "toggle", if play { can("pause") || can("stop") } else { can("play") }), e("Next", "media-skip-forward", "next", can("next")), e("Stop", "media-playback-stop", "stop", can("stop"))]);
                if can("quit") { l.extend([menu::line(), tell(&format!("Quit {}", s(o, "name")), "application-exit", json!(["quit"]))]) }
                l
            }
            "clipboard" => vec![Entry { off: !v["items"].as_array().is_some_and(|l| l.iter().any(|i| i["pin"] != true)), ..tell("Clear", "edit-clear-history", json!(["clear"])) }],
            "keyboard" => v["layouts"].as_array().into_iter().flatten().enumerate().map(|(i, l)| Entry { on: v["layout"] == i, ..tell(s(l, "name"), "", json!(["layout", i])) }).collect(),
            "microphone" => vec![tell(if hushed(v) { "Microphone on" } else { "Mute" }, "microphone-sensitivity-muted", json!("mute"))],
            BELL => {
                let mut l = vec![tell(if v["dnd"]["on"] == true { "Turn Do not disturb off" } else { "Turn Do not disturb on" }, "notifications-disabled", json!(["dnd-toggle"]))];
                if v["clear"] == true { l.push(tell("Clear all notifications", "edit-clear-history", json!(["clear"]))) }
                l
            }
            _ => vec![],
        };
        let p = match n { "network" => Some(("Network settings", "kcm_floppaos_internet")), "sound" => Some(("Sound settings", "kcm_floppaos_sound")), "bluetooth" => Some(("Bluetooth settings", "kcm_bluetooth")), "power" => Some(("Power settings", "kcm_floppaos_power")), "keyboard" => Some(("Keyboard settings", "kcm_keyboard")), "microphone" => Some(("Microphone settings", "kcm_floppaos_mic")), BELL => Some(("Notification settings", "kcm_notifications")), _ => None };
        if let Some((t, p)) = p { if !l.is_empty() { l.push(menu::line()) } l.push(page(t, p)) }
        l
    }
}

/// "relay/NAME": stands in for the core of a panel. Both ways until one side ends
pub fn relay(name: &str) -> std::io::Result<()> {
    let mut sock = UnixStream::connect(place().join(name))?;
    let mut back = sock.try_clone()?;
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut std::io::stdin().lock(), &mut back);
        let _ = back.shutdown(std::net::Shutdown::Both);
    });
    let mut out = std::io::stdout().lock();
    let mut b = vec![0; 65536];
    loop { let n = sock.read(&mut b)?; if n == 0 { return Ok(()) } out.write_all(&b[..n])?; out.flush()? }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signs() {
        let g = |n: &str, v: Value| { let g = sign(n, &v); (g.status, g.icon, g.tip) };
        let t = |a: &'static str, b: &str, c: &str| (a, b.to_string(), c.to_string());
        assert_eq!(g("network", Value::Null), t("active", "network-wireless-disconnected-symbolic", "Networks\nWaiting for the network service"));
        assert_eq!(g("sound", json!({"outs": [{"chosen": true, "volume": 40, "name": "Headset"}]})), t("active", "audio-volume-medium-symbolic", "Volume 40 %\nHeadset"));
        assert_eq!(g("sound", json!({"outs": [{"chosen": true, "volume": 40, "muted": true, "name": "Headset"}]})).1, "audio-volume-muted-symbolic");
        assert_eq!(g("sound", json!({})).2, "No speakers or headphones");
        assert_eq!((g("power", json!({})).0, g("power", json!({"show": true, "low": true})).0), ("hidden", "attention"));
        assert_eq!(g("player", json!({"now": {"there": true, "status": "playing", "title": "Song", "artist": "Who"}})), t("active", "media-playback-playing-symbolic", "Song\nWho"));
        assert_eq!((g("drives", json!({"items": []})).0, g("drives", json!({"items": [{"name": "Stick", "free": "3 GB"}]})).2), ("passive", "Drives\nStick, 3 GB free".to_string()));
        let k = sign("keyboard", &json!({"layouts": [{"short": "de", "name": "German"}, {"short": "us", "name": "English"}], "layout": 1}));
        assert_eq!((k.status, k.text.as_str(), sign("keyboard", &json!({"layouts": [{"short": "de"}]})).status), ("active", "us", "hidden"));
        let m = |muted: bool, device: u32| sign("microphone", &json!({"ins": [{"id": 1, "muted": muted}, {"id": 2, "muted": false}], "recs": [{"name": "OBS", "device": device}]}));
        assert_eq!((m(false, 1).status, m(false, 9).status, m(true, 1).tip, m(true, 2).tip), ("active", "hidden", "Microphone muted\nUsed by OBS".to_string(), "Microphone\nUsed by OBS".to_string()));
        assert_eq!((sign(BELL, &json!({"unread": 3})).badge, sign(BELL, &json!({"unread": 3, "dnd": {"on": true}})).badge), ("3".to_string(), String::new()));
    }
    #[test]
    fn lines() {
        let mut r = b"one\n\ntwo\nthr".to_vec();
        assert_eq!((whole(&mut r), r.as_slice()), (vec![b"one".to_vec(), b"two".to_vec()], b"thr".as_slice()));
        assert_eq!((state(b"state {\"outs\":[]}"), state(b"mic 3 0"), state(b"{\"type\":\"note\"}")), (Some(json!({"outs": []})), None, None));
        assert_eq!((Parts::name("org.floppaos.sound"), Parts::name("steam")), (Some("sound"), None));
    }
}
