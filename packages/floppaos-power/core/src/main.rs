// SPDX-License-Identifier: GPL-3.0-or-later
//! What the power sign and the keyboard sign in the taskbar are made of. Talks to UPower (batteries), PowerDevil (brightness, profile, who keeps
//! the PC awake) and KWin (keyboard layouts, Night Light) over D-Bus, sleeps until something changes, and says it as one line of JSON:
//! "state" (everything) and "note" (for a message on the screen: a device's battery is low). What it is told, one list each:
//!
//!   ["bright",MONITOR,PERCENT]       one monitor
//!   ["step",UP]                      all monitors, one step up or down (the wheel on the sign)
//!   ["keys",N]                       the light of the keyboard
//!   ["profile",NAME]                 power-saver, balanced, performance
//!   ["awake",BOOL]                   the PC neither sleeps nor turns off the screen until this is taken back or this program ends
//!   ["allow",WHO,WHY,BOOL]           an app may keep the PC awake, or not
//!   ["night",BOOL]                   Night Light goes on again, or pauses
//!   ["layout",N] ["next"] ["previous"]   the keyboard layout
//!   ["seen"]                         what went wrong was read
//!
//! PowerDevil itself warns of the PC's own battery: it also puts the PC to sleep then. Here only devices are told of, once until they were charged.

mod value;
mod view;

use dbus::Message;
use dbus::channel::{BusType, Channel};
use dbus::message::MessageType;
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;
use value::{V, clean};
use view::{Battery, Monitor, Night, Request, World};

const PROPS: &str = "org.freedesktop.DBus.Properties";
const BUS: &str = "org.freedesktop.DBus";
const UP: &str = "org.freedesktop.UPower";
const UP_PATH: &str = "/org/freedesktop/UPower";
const UP_DEVICE: &str = "org.freedesktop.UPower.Device";
const POWER: &str = "org.kde.Solid.PowerManagement";
const AGENT: &str = "org.kde.Solid.PowerManagement.PolicyAgent";
const AGENT_PATH: &str = "/org/kde/Solid/PowerManagement/PolicyAgent";
const PROFILE: &str = "org.kde.Solid.PowerManagement.Actions.PowerProfile";
const PROFILE_PATH: &str = "/org/kde/Solid/PowerManagement/Actions/PowerProfile";
const KEYS: &str = "org.kde.Solid.PowerManagement.Actions.KeyboardBrightnessControl";
const KEYS_PATH: &str = "/org/kde/Solid/PowerManagement/Actions/KeyboardBrightnessControl";
const SCREENS: &str = "org.kde.ScreenBrightness";
const SCREENS_PATH: &str = "/org/kde/ScreenBrightness";
const SCREEN: &str = "org.kde.ScreenBrightness.Display";
const LAYOUTS: &str = "org.kde.keyboard";
const LAYOUTS_PATH: &str = "/Layouts";
const LAYOUTS_IFACE: &str = "org.kde.KeyboardLayouts";
const KWIN: &str = "org.kde.KWin";
const NIGHT: &str = "org.kde.KWin.NightLight";
const NIGHT_PATH: &str = "/org/kde/KWin/NightLight";
/// Under this name we keep the PC awake
const ME: &str = "FloppaOS";
/// "the PC does not sleep" and "the screen stays on"
const AWAKE: u32 = 1 | 4;

type Then = Box<dyn FnOnce(&mut Core, Result<Vec<V>, String>)>;
#[derive(Clone, Copy, PartialEq)]
enum On { System = 0, Session = 1 }

struct Core {
    bus: [Option<Channel>; 2],
    waits: [HashMap<u32, Then>; 2],
    w: World,
    said: String,
    told: BTreeSet<String>,
    /// our own wish to stay awake: wanted, and its number at PowerDevil
    awake: bool,
    cookie: Option<u32>,
    night: Option<u32>,
    /// the same signal can change the answer to a question that is still on its way: ask again after it
    asking: HashMap<&'static str, bool>,
}

fn tell(line: &str) {
    let mut o = std::io::stdout().lock();
    if writeln!(o, "{line}").and_then(|_| o.flush()).is_err() {
        std::process::exit(0); // nobody listens any more
    }
}

fn home(var: &str, or: &str) -> PathBuf {
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(or))
}
fn told_file() -> PathBuf { home("XDG_STATE_HOME", ".local/state").join("floppaos/battery-told") }

/// From how many percent on a device is low: the number of the page Power in System Settings
fn low_at() -> i64 {
    let t = std::fs::read_to_string(home("XDG_CONFIG_HOME", ".config").join("powerdevilrc")).unwrap_or_default();
    let mut here = false;
    for l in t.lines().map(str::trim) {
        if l.starts_with('[') { here = l == "[BatteryManagement]" }
        if let Some(n) = l.strip_prefix("PeripheralBatteryLowLevel=").filter(|_| here).and_then(|n| n.parse().ok()) { return n }
    }
    10
}

impl Core {
    // ---- talking

    fn send(&mut self, on: On, m: Message, then: Then) {
        match self.bus[on as usize].as_ref().ok_or(()).and_then(|b| b.send(m)) {
            Ok(n) => drop(self.waits[on as usize].insert(n, then)),
            Err(_) => then(self, Err(String::new())),
        }
    }
    fn call(&mut self, to: &str, path: &str, iface: &str, what: &str, with: impl FnOnce(Message) -> Message, then: impl FnOnce(&mut Core, Result<Vec<V>, String>) + 'static) {
        let on = if to == UP { On::System } else { On::Session };
        let Ok(mut m) = Message::new_method_call(to, path, iface, what) else { return };
        // UPower may be started, KDE's parts come with the desktop
        m.set_auto_start(to == UP);
        self.send(on, with(m), Box::new(then));
    }
    /// Asks for one value. A second question while the first is on its way waits and is asked once after it
    fn ask(&mut self, id: &'static str, to: &'static str, path: &'static str, iface: &'static str, what: &'static str, put: fn(&mut World, &V)) {
        if let Some(again) = self.asking.get_mut(id) {
            *again = true;
            return;
        }
        self.asking.insert(id, false);
        self.call(to, path, iface, what, |m| m, move |c, r| {
            let again = c.asking.remove(id) == Some(true);
            put(&mut c.w, r.as_ref().ok().and_then(|l| l.first()).unwrap_or(&V::Nothing));
            if again { c.ask(id, to, path, iface, what, put) }
        });
    }
    fn read(&mut self, n: usize) {
        let Some(b) = &self.bus[n] else { return };
        if b.read_write(Some(Duration::ZERO)).is_err() {
            std::process::exit(3); // no D-Bus any more; the panel starts us again
        }
        while let Some(mut m) = self.bus[n].as_ref().and_then(|b| b.pop_message()) {
            match m.msg_type() {
                MessageType::Signal => self.heard(&m),
                MessageType::MethodCall => {
                    let _ = self.bus[n].as_ref().map(|b| b.send(m.error(&"org.freedesktop.DBus.Error.UnknownMethod".into(), c"No such thing")));
                }
                _ => if let Some(then) = m.get_reply_serial().and_then(|s| self.waits[n].remove(&s)) {
                    let r = match m.as_result() { Ok(m) => Ok(V::all(m)), Err(e) => Err(format!("{}: {}", e.name().unwrap_or(""), e.message().unwrap_or(""))) };
                    then(self, r);
                },
            }
        }
    }

    // ---- batteries

    fn load_batteries(&mut self) {
        self.w.batteries.clear();
        self.call(UP, UP_PATH, UP, "EnumerateDevices", |m| m, |c, r| for p in r.iter().flatten().flat_map(|l| l.words()) { c.battery(p) });
        self.call(UP, UP_PATH, PROPS, "Get", |m| m.append2(UP, "OnBattery"), |c, r| c.w.on_battery = r.is_ok_and(|v| v.first().is_some_and(V::yes)));
    }
    fn battery(&mut self, path: String) {
        self.w.batteries.entry(path.clone()).or_default();
        self.call(UP, &path.clone(), PROPS, "GetAll", |m| m.append1(UP_DEVICE), move |c, r| {
            let Some(b) = c.w.batteries.get_mut(&path) else { return }; // it was gone before it answered
            match r {
                Ok(mut l) if !l.is_empty() => { *b = Battery::default(); b.put(l.remove(0)); c.warn() }
                _ => drop(c.w.batteries.remove(&path)),
            }
        });
    }
    fn warn(&mut self) {
        self.w.low_at = low_at();
        let (say, other) = self.w.warn(&mut self.told);
        for (name, text) in say {
            tell(&json!({"type": "note", "title": format!("{name} needs charging"), "text": text}).to_string());
        }
        if other {
            let f = told_file();
            let _ = f.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(f, self.told.iter().map(|t| format!("{t}\n")).collect::<String>());
        }
    }

    // ---- monitors

    fn load_monitors(&mut self) {
        self.w.monitors.clear();
        self.call(SCREENS, SCREENS_PATH, PROPS, "Get", |m| m.append2(SCREENS, "DisplaysDBusNames"), |c, r| for n in r.iter().flatten().flat_map(|l| l.words()) { c.monitor(n) });
    }
    fn monitor(&mut self, name: String) {
        if name.is_empty() || name.contains('/') { return }
        self.call(SCREENS, &format!("{SCREENS_PATH}/{name}"), PROPS, "GetAll", |m| m.append1(SCREEN), move |c, r| {
            let Some(o) = r.ok().and_then(|l| l.into_iter().next()) else { return };
            let label = clean(o.at("Label").text());
            let m = Monitor { name: if label.is_empty() { "Screen".into() } else { label }, inside: o.at("IsInternal").yes(), now: o.at("Brightness").int(), max: o.at("MaxBrightness").int(), want: None, busy: false };
            if m.max > 0 { c.w.monitors.insert(name, m); }
        });
    }
    /// The newest wish goes out when the monitor has done the last one: over the cable each takes a moment, and a queue of them would run behind the finger
    fn bright(&mut self, name: &str) {
        let Some(m) = self.w.monitors.get_mut(name).filter(|m| !m.busy) else { return };
        let Some(to) = m.want else { return };
        m.busy = true;
        let key = name.to_string();
        // 1: no picture on the screen, the slider shows it
        self.call(SCREENS, &format!("{SCREENS_PATH}/{name}"), SCREEN, "SetBrightness", |m| m.append2(to as i32, 1u32), move |c, r| {
            let Some(m) = c.w.monitors.get_mut(&key) else { return };
            m.busy = false;
            if m.want == Some(to) {
                m.want = None;
                if r.is_ok() { m.now = to }
            }
            if r.is_err() { c.w.error = format!("{} did not take the brightness.", c.w.monitors[&key].name) }
            c.bright(&key);
        });
    }

    // ---- the rest of PowerDevil

    fn load_power(&mut self, there: bool) {
        (self.w.profiles, self.w.keys, self.cookie) = (vec![], (0, 0), None);
        self.w.requests.clear();
        self.profile();
        self.requests();
        self.keys();
        // it starts again: the wish to stay awake is still there
        if self.awake && there { self.stay(true) }
    }
    fn profile(&mut self) {
        self.ask("choices", POWER, PROFILE_PATH, PROFILE, "profileChoices", |w, v| w.profiles = v.words());
        self.ask("profile", POWER, PROFILE_PATH, PROFILE, "currentProfile", |w, v| w.profile = v.text().into());
        self.ask("slow1", POWER, PROFILE_PATH, PROFILE, "performanceDegradedReason", |w, v| w.slow = match v.text() {
            "" => String::new(),
            "lap-detected" => "The PC lies on a lap and stays slower.".into(),
            "high-operating-temperature" => "The PC is hot and runs slower until it has cooled down.".into(),
            _ => "The PC runs slower than it could.".into(),
        });
        self.ask("holds", POWER, PROFILE_PATH, PROFILE, "profileHolds", |w, v| w.holds = v.list().iter().map(|h| (h.at("ApplicationId").text().into(), h.at("Profile").text().into(), h.at("Reason").text().into())).collect());
    }
    fn keys(&mut self) {
        self.ask("keys", POWER, KEYS_PATH, KEYS, "keyboardBrightness", |w, v| w.keys.0 = v.int());
        self.ask("keysmax", POWER, KEYS_PATH, KEYS, "keyboardBrightnessMax", |w, v| w.keys.1 = v.int());
    }
    fn requests(&mut self) {
        if let Some(again) = self.asking.get_mut("requests") { *again = true; return }
        self.asking.insert("requests", false);
        self.call(POWER, AGENT_PATH, PROPS, "Get", |m| m.append2(AGENT, "RequestedInhibitions"), |c, r| {
            // what, who, why, mode, 1: works now + 2: allowed
            c.w.requests = r.iter().flatten().flat_map(|l| l.list()).filter(|i| i.nth(1).text() != ME)
                .map(|i| Request { what: i.nth(0).text().into(), who: i.nth(1).text().into(), why: i.nth(2).text().into(), active: i.nth(4).int() & 1 != 0, allowed: i.nth(4).int() & 2 != 0 }).collect();
            if c.asking.remove("requests") == Some(true) { c.requests() }
        });
    }
    fn stay(&mut self, on: bool) {
        self.awake = on;
        self.w.mine = on;
        if !on {
            if let Some(n) = self.cookie.take() { self.call(POWER, AGENT_PATH, AGENT, "ReleaseInhibition", |m| m.append1(n), |_, _| {}) }
            return;
        }
        if self.cookie.is_some() { return }
        self.call(POWER, AGENT_PATH, AGENT, "AddInhibition", |m| m.append3(AWAKE, ME, "Kept awake from the taskbar"), |c, r| match r {
            Ok(l) => {
                let n = l.first().map_or(0, V::int) as u32;
                if c.awake && c.cookie.is_none() { c.cookie = Some(n) }
                else { c.call(POWER, AGENT_PATH, AGENT, "ReleaseInhibition", |m| m.append1(n), |_, _| {}) } // taken back meanwhile
            }
            Err(_) => { c.awake = false; c.w.mine = false; c.w.error = "The PC could not be kept awake.".into() }
        });
    }

    // ---- KWin

    fn load_layouts(&mut self) {
        self.ask("layouts", LAYOUTS, LAYOUTS_PATH, LAYOUTS_IFACE, "getLayoutsList", |w, v| w.layouts = v.list().iter().map(|l| [0, 1, 2].map(|n| l.nth(n).text().to_string())).collect());
        self.ask("layout", LAYOUTS, LAYOUTS_PATH, LAYOUTS_IFACE, "getLayout", |w, v| w.layout = v.int().max(0) as usize);
    }
    fn load_night(&mut self) {
        self.call(KWIN, NIGHT_PATH, PROPS, "GetAll", |m| m.append1(NIGHT), |c, r| {
            let o = r.ok().and_then(|l| l.into_iter().next()).unwrap_or(V::Nothing);
            c.w.night = Night { there: o.at("available").yes() && o.at("enabled").yes(), on: o.at("running").yes(), paused: o.at("inhibited").yes(), mine: c.night.is_some() };
        });
    }
    fn night(&mut self, on: bool) {
        match (on, self.night) {
            (true, Some(n)) => { self.night = None; self.call(KWIN, NIGHT_PATH, NIGHT, "uninhibit", |m| m.append1(n), |c, _| c.load_night()) }
            (false, None) => self.call(KWIN, NIGHT_PATH, NIGHT, "inhibit", |m| m, |c, r| { c.night = r.ok().and_then(|l| l.first().map(|n| n.int() as u32)); c.load_night() }),
            _ => {}
        }
    }

    // ---- what happens

    fn heard(&mut self, m: &Message) {
        let (path, iface, what) = (m.path().map(|p| p.to_string()).unwrap_or_default(), m.interface().map(|i| i.to_string()).unwrap_or_default(), m.member().map(|i| i.to_string()).unwrap_or_default());
        let a = V::all(m);
        let a = |n: usize| a.get(n).cloned().unwrap_or(V::Nothing);
        match (iface.as_str(), what.as_str()) {
            (BUS, "NameOwnerChanged") => match a(0).text() {
                UP => if a(2).text().is_empty() { self.w.batteries.clear() } else { self.load_batteries() },
                POWER => self.load_power(!a(2).text().is_empty()),
                SCREENS => self.load_monitors(),
                LAYOUTS => self.load_layouts(),
                KWIN => { self.night = None; self.load_night() }
                _ => {}
            },
            (UP, "DeviceAdded") => self.battery(a(0).text().into()),
            (UP, "DeviceRemoved") => drop(self.w.batteries.remove(a(0).text())),
            (PROPS, "PropertiesChanged") => match a(0).text() {
                UP_DEVICE => if self.w.batteries.get_mut(&path).is_some_and(|b| b.put(a(1))) { self.warn() },
                UP => if let V::Yes(b) = a(1).at("OnBattery") { self.w.on_battery = *b },
                AGENT => self.requests(),
                NIGHT => self.load_night(),
                _ => {}
            },
            (SCREENS, "DisplayAdded") => self.monitor(a(0).text().into()),
            (SCREENS, "DisplayRemoved") => drop(self.w.monitors.remove(a(0).text())),
            (SCREENS, "BrightnessChanged") => if let Some(m) = self.w.monitors.get_mut(a(0).text()) { m.now = a(1).int() },
            (SCREENS, "BrightnessRangeChanged") => if let Some(m) = self.w.monitors.get_mut(a(0).text()) { (m.max, m.now) = (a(1).int(), a(2).int()) },
            (PROFILE, _) => self.profile(),
            (KEYS, "keyboardBrightnessChanged") => self.w.keys.0 = a(0).int(),
            (KEYS, _) => self.keys(),
            (LAYOUTS_IFACE, "layoutChanged") => self.w.layout = a(0).int().max(0) as usize,
            (LAYOUTS_IFACE, _) => self.load_layouts(),
            _ => {}
        }
    }

    fn order(&mut self, line: &[u8]) {
        let Ok(Value::Array(a)) = serde_json::from_slice(line) else { return };
        let (text, num, yes) = (|n: usize| a.get(n).and_then(Value::as_str).unwrap_or("").to_string(), |n: usize| a.get(n).and_then(Value::as_f64).unwrap_or(0.0).round() as i64, |n: usize| a.get(n) == Some(&Value::Bool(true)));
        match text(0).as_str() {
            "bright" => {
                let Some(m) = self.w.monitors.get_mut(&text(1)) else { return };
                m.want = Some(view::steps(m, num(2)));
                self.w.error.clear();
                self.bright(&text(1));
            }
            "step" => self.call(SCREENS, SCREENS_PATH, SCREENS, "AdjustBrightnessStep", |m| m.append2(u32::from(!yes(1)), 0u32), |_, _| {}),
            "keys" => {
                let n = num(1).clamp(0, self.w.keys.1) as i32;
                self.w.keys.0 = n.into();
                self.call(POWER, KEYS_PATH, KEYS, "setKeyboardBrightnessSilent", |m| m.append1(n), |_, _| {});
            }
            "profile" if self.w.profiles.contains(&text(1)) => {
                let before = std::mem::replace(&mut self.w.profile, text(1));
                self.w.error.clear();
                self.call(POWER, PROFILE_PATH, PROFILE, "setProfile", |m| m.append1(text(1)), |c, r| if r.is_err() { c.w.profile = before; c.w.error = "The power profile could not be changed.".into(); c.profile() });
            }
            "awake" => self.stay(yes(1)),
            "allow" => self.call(POWER, AGENT_PATH, AGENT, "SetInhibitionAllowed", |m| m.append3(text(1), text(2), yes(3)), |c, _| c.requests()),
            "night" => self.night(yes(1)),
            "layout" => self.call(LAYOUTS, LAYOUTS_PATH, LAYOUTS_IFACE, "setLayout", |m| m.append1(num(1).max(0) as u32), |_, _| {}),
            "next" => self.call(LAYOUTS, LAYOUTS_PATH, LAYOUTS_IFACE, "switchToNextLayout", |m| m, |_, _| {}),
            "previous" => self.call(LAYOUTS, LAYOUTS_PATH, LAYOUTS_IFACE, "switchToPreviousLayout", |m| m, |_, _| {}),
            "seen" => self.w.error.clear(),
            _ => {}
        }
    }

    fn say(&mut self) {
        self.w.ready |= self.waits.iter().all(HashMap::is_empty);
        if !self.w.ready { return }
        let new = self.w.state();
        if new != self.said {
            tell(&new);
            self.said = new;
        }
    }
}

fn main() {
    let bus = [BusType::System, BusType::Session].map(|t| Channel::get_private(t).ok().map(|mut b| { b.set_watch_enabled(true); b }));
    if bus.iter().all(Option::is_none) {
        eprintln!("power: no D-Bus");
        std::process::exit(3);
    }
    let fd = [0, 1].map(|n| bus[n].as_ref().map_or(-1, |b: &Channel| b.watch().fd));
    let told = std::fs::read_to_string(told_file()).unwrap_or_default().lines().map(String::from).collect();
    let mut c = Core { bus, waits: Default::default(), w: World { low_at: low_at(), ..World::default() }, said: String::new(), told, awake: false, cookie: None, night: None, asking: HashMap::new() };
    let owner = |n: &str| format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg0='{n}'");
    let props = |from: &str, of: &str| format!("type='signal',sender='{from}',interface='{PROPS}',member='PropertiesChanged',arg0='{of}'");
    let rules = [
        (On::System, owner(UP)), (On::System, format!("type='signal',sender='{UP}',interface='{UP}'")), (On::System, props(UP, UP)), (On::System, props(UP, UP_DEVICE)),
        (On::Session, owner(POWER)), (On::Session, owner(SCREENS)), (On::Session, owner(LAYOUTS)), (On::Session, owner(KWIN)),
        (On::Session, format!("type='signal',sender='{SCREENS}',interface='{SCREENS}'")), (On::Session, props(POWER, AGENT)), (On::Session, format!("type='signal',sender='{POWER}',interface='{PROFILE}'")),
        (On::Session, format!("type='signal',sender='{POWER}',interface='{KEYS}'")), (On::Session, format!("type='signal',sender='{LAYOUTS}',interface='{LAYOUTS_IFACE}'")), (On::Session, props(KWIN, NIGHT)),
    ];
    for (on, rule) in rules {
        let m = Message::new_method_call(BUS, "/org/freedesktop/DBus", BUS, "AddMatch").expect("a message");
        c.send(on, m.append1(rule), Box::new(|_, _| {}));
    }
    c.load_batteries();
    c.load_monitors();
    c.load_power(true);
    c.load_layouts();
    c.load_night();
    let mut rest: Vec<u8> = vec![];
    loop {
        c.read(0);
        c.read(1);
        c.say();
        c.bus.iter().flatten().for_each(Channel::flush);
        let mut p = [0, fd[0], fd[1]].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
        // SAFETY: three entries, and the kernel only writes to "revents"
        if unsafe { libc::poll(p.as_mut_ptr(), 3, -1) } <= 0 || p[0].revents == 0 { continue }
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

