// SPDX-License-Identifier: GPL-3.0-or-later
//! What the network panel in the taskbar is made of. Talks to NetworkManager over D-Bus, sleeps until something changes, and says it as
//! one line of JSON: "state" (everything), "speed" (once a second, only while the panel is open), "share" (a Wi-Fi as QR code),
//! "password" (this Wi-Fi needs one, or another one) and "settings" (this one needs KDE's settings). What it is told, one list each:
//!
//!   ["open"] ["close"]                          the panel: speeds and searching only while it is open
//!   ["wifi",BOOL] ["airplane",BOOL] ["hotspot",BOOL]
//!   ["connect",KEY] ["connect",KEY,PASSWORD]    KEY: the name of a Wi-Fi or the number (uuid) of a saved connection
//!   ["disconnect",KEY] ["forget",KEY] ["share",KEY]
//!
//! Passwords come in here and go out in "share" and for the own hotspot, and nowhere else.

mod radio;
mod view;
mod world;

use dbus::arg::{Append, PropMap, RefArg, Variant};
use dbus::channel::{BusType, Channel};
use dbus::message::MessageType;
use dbus::{Message, Path};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Write;
use std::time::{Duration, Instant};
use world::{NM, V, WIFI, World, word};

const MAIN: &str = "/org/freedesktop/NetworkManager";
const SETTINGS: &str = "org.freedesktop.NetworkManager.Settings.Connection";
const LOCKS: &str = "802-11-wireless-security";
const SCAN: Duration = Duration::from_secs(15);

type Settings = HashMap<String, PropMap>;
/// What to do with an answer: the message, or the name of the error
type Then = Box<dyn FnOnce(&mut Core, Result<&Message, String>)>;

/// The connection that is being made
struct Job {
    key: String,
    name: String,
    uuid: String,
    con: String,
    active: String,
    /// not saved yet: only when it works
    fresh: bool,
    wifi: bool,
    sae: bool,
    /// the last thing that went wrong with a device
    reason: u32,
    /// how connections ended before we knew which one is ours
    early: Vec<(String, u32)>,
    /// it is over; the reason may still come
    until: Option<Instant>,
}

impl Job {
    fn failed(&self) -> String { if self.key.is_empty() { "The hotspot could not be started.".into() } else { format!("Could not connect to {}.", self.name) } }
}

struct Core {
    bus: Channel,
    waits: HashMap<u32, Then>,
    world: World,
    own: view::Own,
    /// saved connections that we have asked for
    asked: usize,
    loaded: bool,
    open: bool,
    said: (String, String),
    dirty: Option<Instant>,
    job: Option<Job>,
    switch: radio::Switch,
    bluetooth_off: Option<bool>,
    before: Option<radio::Before>,
    spot: String,
    scanned: Option<Instant>,
    counted: HashMap<String, (u64, u64)>,
    ticked: Instant,
}

fn v<T: RefArg + 'static>(t: T) -> Variant<Box<dyn RefArg>> { Variant(Box::new(t)) }
fn path(p: &str) -> Path<'static> { Path::new(p).unwrap_or_default().into_static() }
fn part<const N: usize>(l: [(&str, Variant<Box<dyn RefArg>>); N]) -> PropMap { l.into_iter().map(|(k, v)| (k.to_string(), v)).collect() }

fn tell(line: &str) {
    let mut o = std::io::stdout().lock();
    if writeln!(o, "{line}").and_then(|_| o.flush()).is_err() {
        std::process::exit(0); // nobody listens any more
    }
}

/// Could this be the password of a WPA network at all?
fn possible(p: &str, keys: &str) -> bool {
    match keys {
        "wpa-psk" => (8..=63).contains(&p.len()) || p.len() == 64 && p.bytes().all(|b| b.is_ascii_hexdigit()),
        _ => !p.is_empty(),
    }
}

fn locks(keys: &str, password: &str) -> PropMap {
    let mut m = part([("key-mgmt", v(keys.to_string()))]);
    if keys == "none" {
        m.extend(part([("wep-key0", v(password.to_string())), ("wep-key-flags", v(0u32))]));
    } else if keys != "owe" {
        m.extend(part([("psk", v(password.to_string())), ("psk-flags", v(0u32))]));
    }
    m
}

impl Core {
    // ---- talking

    fn send(&mut self, m: Message, then: Then) {
        match self.bus.send(m) {
            Ok(n) => drop(self.waits.insert(n, then)),
            Err(_) => then(self, Err("nobody".into())),
        }
    }
    fn call(&mut self, p: &str, iface: &str, what: &str, with: impl FnOnce(Message) -> Message, then: impl FnOnce(&mut Core, Result<&Message, String>) + 'static) {
        let Ok(mut m) = Message::new_method_call(NM, path(p), iface, what) else { return };
        m.set_auto_start(false);
        self.send(with(m), Box::new(then));
    }
    fn set<T: RefArg + Append + dbus::arg::Arg + 'static>(&mut self, key: &str, to: T, failed: &'static str) {
        self.call(MAIN, "org.freedesktop.DBus.Properties", "Set", |m| m.append3(NM, key, Variant(to)), move |c, r| if let Err(e) = r { c.fail(failed.into(), &e) });
    }

    fn fail(&mut self, says: String, e: &str) {
        let no = ["PermissionDenied", "NotAuthorized", "AccessDenied"].iter().any(|n| e.contains(n));
        self.own.error = if no { "You are not allowed to change the network.".into() } else { says };
        self.touch();
    }

    fn touch(&mut self) { self.dirty.get_or_insert_with(Instant::now); }

    fn say(&mut self) {
        self.dirty = None;
        if !self.loaded {
            return;
        }
        self.look_at_hotspot();
        self.own.airplane = self.before.is_some();
        self.own.busy = self.job.as_ref().map_or(String::new(), |j| j.key.clone());
        let new = view::state(&self.world, &mut self.own);
        if if self.open { new.0 != self.said.0 } else { new.1 != self.said.1 } {
            tell(&new.0);
            self.said = new;
        }
    }

    // ---- what NetworkManager knows

    fn load(&mut self) {
        self.call("/org/freedesktop", "org.freedesktop.DBus.ObjectManager", "GetManagedObjects", |m| m, |c, r| {
            c.world = World::default();
            c.job = None;
            c.own.scanning = false;
            c.own.ready = r.is_ok();
            c.asked = 0;
            let Ok(m) = r else {
                c.loaded = true;
                return c.say();
            };
            c.loaded = false;
            if let V::Map(all) = V::read(&mut m.iter_init()) {
                all.into_iter().for_each(|(p, o)| c.added(&p, o));
            }
            // passwords for what we connect are asked by the panel. NetworkManager asks the program that connects first, so KDE's window
            // stays away; for everything else we say that we know nothing, and KDE is asked
            let name = format!("org.floppaos.network.p{}", std::process::id());
            c.call("/org/freedesktop/NetworkManager/AgentManager", "org.freedesktop.NetworkManager.AgentManager", "RegisterWithCapabilities", |m| m.append2(name, 0u32), |_, _| {});
            c.all_there();
        });
    }

    fn all_there(&mut self) {
        if self.loaded || self.asked > 0 {
            return;
        }
        self.loaded = true;
        if self.before.is_some() && view::wifi_on(&self.world) == Some(true) && self.bluetooth_off != Some(true) {
            self.landed();
        }
        self.say();
        if self.open {
            self.scan();
        }
    }

    fn added(&mut self, p: &str, o: V) {
        let V::Map(o) = o else { return };
        for (iface, new) in o {
            if iface == SETTINGS {
                self.ask_saved(p);
            } else if self.world.put(p, &iface, new) {
                self.touch();
            }
        }
    }

    fn ask_saved(&mut self, p: &str) {
        self.asked += 1;
        let of = p.to_string();
        self.call(p, SETTINGS, "GetSettings", |m| m, move |c, r| {
            c.asked = c.asked.saturating_sub(1);
            if let Ok(m) = r {
                let s = world::Saved::from(&V::read(&mut m.iter_init()));
                if c.world.saved.insert(of, s.clone()) != Some(s) {
                    c.touch();
                }
            }
            c.all_there();
        });
    }

    fn heard(&mut self, m: &Message) {
        let (p, iface, what) = (m.path().map(|p| p.to_string()).unwrap_or_default(), m.interface().map(|i| i.to_string()).unwrap_or_default(), m.member().map(|i| i.to_string()).unwrap_or_default());
        let mut i = m.iter_init();
        let mut next = || { let x = V::read(&mut i); i.next(); x };
        match (iface.as_str(), what.as_str()) {
            ("org.freedesktop.DBus", "NameOwnerChanged") => {
                let (name, _, new) = (next(), next(), next());
                if name.text() != NM {
                    return;
                }
                if new.text().is_empty() {
                    self.world = World::default();
                    (self.job, self.own.ready, self.own.scanning, self.loaded) = (None, false, false, true);
                    self.touch();
                } else {
                    self.load();
                }
            }
            ("org.freedesktop.DBus.Properties", "PropertiesChanged") => {
                let (of, new) = (next(), next());
                if of.text() == NM && new.at("WirelessEnabled").yes() && self.bluetooth_off != Some(true) {
                    self.landed();
                }
                if *new.at("LastScan") != V::Nothing && self.own.scanning {
                    self.own.scanning = false;
                    self.touch();
                }
                if self.world.put(&p, of.text(), new) {
                    self.touch();
                }
            }
            ("org.freedesktop.DBus.ObjectManager", "InterfacesAdded") => {
                let (p, o) = (next(), next());
                self.added(p.text(), o);
            }
            ("org.freedesktop.DBus.ObjectManager", "InterfacesRemoved") => {
                if self.world.gone(next().text()) {
                    self.touch();
                }
            }
            (SETTINGS, "Updated") => self.ask_saved(&p),
            ("org.freedesktop.NetworkManager.Device", "StateChanged") => {
                let (new, _, reason) = (next(), next(), next());
                if let Some(j) = self.job.as_mut().filter(|_| new.num() == 120) {
                    j.reason = reason.num() as u32;
                    self.check_end();
                }
            }
            ("org.freedesktop.NetworkManager.Connection.Active", "StateChanged") => self.moved(&p, next().num() as u32),
            _ => {}
        }
    }

    /// NetworkManager asks for a password
    fn asked_for_password(&mut self, m: &Message) -> Message {
        let error = |e: &str| m.error(&format!("org.freedesktop.NetworkManager.SecretAgent.{e}").into(), c"Not from here");
        if m.interface().as_deref() != Some("org.freedesktop.NetworkManager.SecretAgent") {
            return m.error(&"org.freedesktop.DBus.Error.UnknownMethod".into(), c"No such thing");
        }
        match m.member().as_deref() {
            Some("GetSecrets") => {
                let mut i = m.iter_init();
                let con = V::read(&mut i);
                i.next();
                i.next();
                let of = V::read(&mut i);
                i.next();
                i.next();
                // 2 is "a new one": what it had was wrong. Without it NetworkManager only looks for a password that KDE may have
                let new = V::read(&mut i).num() & 2 != 0;
                let ours = self.job.as_mut().filter(|j| new && j.wifi && of.text() == LOCKS && con.at("connection").at("uuid").text() == j.uuid);
                match ours {
                    Some(j) => {
                        // the one it has is wrong. "Canceled" also keeps the others from being asked
                        j.reason = 7;
                        self.touch();
                        error("UserCanceled")
                    }
                    None => error("NoSecrets"),
                }
            }
            // the first who says yes to these gets them alone: KDE's agent keeps the passwords
            Some("SaveSecrets" | "DeleteSecrets") => error("NoSecrets"),
            _ => m.method_return(),
        }
    }

    // ---- connecting

    fn moved(&mut self, active: &str, state: u32) {
        let Some(j) = &mut self.job else { return };
        if j.active.is_empty() {
            j.early.push((active.into(), state));
        } else if j.active == active {
            match state {
                2 => self.works(),
                4 => {
                    j.until = Some(Instant::now() + Duration::from_millis(250));
                    self.check_end();
                }
                _ => {}
            }
        }
    }

    fn works(&mut self) {
        let Some(j) = self.job.take() else { return };
        if j.fresh {
            // now it may stay: 1 is "to disk"
            self.call(&j.con, SETTINGS, "Update2", |m| m.append3(Settings::new(), 1u32, PropMap::new()), move |c, r| if let Err(e) = r { c.fail(format!("{} works, but could not be saved.", j.name), &e) });
        }
        self.touch();
    }

    /// Is it over, and do we know why?
    fn check_end(&mut self) {
        let Some(j) = &self.job else { return };
        let Some(until) = j.until else { return };
        if j.reason == 0 && Instant::now() < until {
            return;
        }
        let j = self.job.take().unwrap();
        // WPA3 has no clear "wrong password": the access point just stops talking
        if j.wifi && (j.reason == 7 || j.sae && [8, 10, 11].contains(&j.reason)) {
            tell(&json!({"type": "password", "key": j.key}).to_string());
        } else {
            let n = &j.name;
            self.own.error = match j.reason {
                5 | 15..=17 => format!("{n} did not give this PC an address."),
                40 => "The cable is not plugged in.".into(),
                53 => format!("{n} is out of reach."),
                7 => format!("{n} needs a password that is not saved."),
                _ => j.failed(),
            };
        }
        self.throw_away(&j);
        self.touch();
    }

    fn throw_away(&mut self, j: &Job) {
        // mostly NetworkManager has done it already: it was only for this one time
        if j.fresh && !j.con.is_empty() {
            self.call(&j.con, SETTINGS, "Delete", |m| m, |_, _| {});
        }
    }

    fn start(&mut self, key: &str, name: &str, uuid: &str, wifi: bool, sae: bool, fresh: bool) {
        if let Some(old) = self.job.take() {
            self.throw_away(&old);
        }
        self.job = Some(Job { key: key.into(), name: name.into(), uuid: uuid.into(), con: String::new(), active: String::new(), fresh, wifi, sae, reason: 0, early: vec![], until: None });
        self.say();
    }

    /// The answer to "connect": where it can be watched
    fn started(&mut self, uuid: &str, con: Option<String>, r: Result<String, String>) {
        let Some(j) = self.job.as_mut().filter(|j| j.uuid == uuid) else { return };
        match r {
            Ok(active) => {
                j.con = con.unwrap_or_default();
                j.active = active.clone();
                let early = std::mem::take(&mut j.early);
                let last = early.iter().rev().find(|e| e.0 == active).map(|e| e.1);
                let now = self.world.get(&active, ".Connection.Active", "State").num() as u32;
                self.moved(&active, last.unwrap_or(now));
            }
            Err(e) => {
                let says = j.failed();
                self.job = None;
                self.fail(says, &e);
            }
        }
    }

    fn activate(&mut self, con: String, device: String, uuid: String) {
        self.call(MAIN, NM, "ActivateConnection", |m| m.append3(path(&con), path(&device), path("/")), move |c, r| {
            c.started(&uuid, None, r.map(|m| m.read1::<Path>().map(|p| p.to_string()).unwrap_or_default()));
        });
    }

    /// A new connection, and into it. "persist": volatile ones disappear by themselves when they do not work
    fn make(&mut self, mut s: Settings, device: String, ap: String, uuid: String, persist: &'static str) {
        self.call(MAIN, NM, "GetPermissions", |m| m, move |c, r| {
            let all = r.map_or(V::Nothing, |m| V::read(&mut m.iter_init()));
            if all.at("org.freedesktop.NetworkManager.settings.modify.system").text() != "yes" && let Some(con) = s.get_mut("connection") {
                con.insert("permissions".into(), v(vec![format!("user:{}:", radio::user())]));
            }
            let how = part([("persist", v(persist.to_string()))]);
            c.call(MAIN, NM, "AddAndActivateConnection2", |m| m.append3(s, path(&device), path(&ap)).append1(how), move |c, r| match r {
                Ok(m) => {
                    let (con, active) = m.read2::<Path, Path>().map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or_default();
                    c.started(&uuid, Some(con), Ok(active));
                }
                Err(e) => c.started(&uuid, None, Err(e)),
            });
        });
    }

    fn connect(&mut self, key: &str, password: Option<&str>) {
        let best = self.world.best(key).map(|(d, a)| (d.to_string(), a.to_string()));
        if let Some((con, s)) = self.world.find(key).map(|(p, s)| (p.to_string(), s.clone())) {
            let wifi = s.kind == WIFI;
            let name = if wifi { word(&s.ssid) } else { s.name.clone() };
            let best = best.or_else(|| self.world.best(&name).map(|(d, a)| (d.to_string(), a.to_string())));
            let device = if wifi { best.as_ref().map(|b| b.0.clone()).or_else(|| self.world.wifi_devices().first().map(|d| d.to_string())) } else { None }.unwrap_or("/".into());
            let keys: String = best.and_then(|b| self.world.lock(&b.1).keys()).map_or(s.keys.clone(), String::from);
            // networks of companies have more than a password: those are KDE's
            let simple = wifi && ["wpa-psk", "sae", "none"].contains(&s.keys.as_str());
            let password = password.filter(|_| simple).map(String::from);
            if password.as_ref().is_some_and(|p| !possible(p, &keys)) {
                return tell(&json!({"type": "password", "key": key}).to_string());
            }
            self.start(key, &name, &s.uuid, simple, keys == "sae", false);
            let Some(password) = password else { return self.activate(con, device, s.uuid) };
            // a new password for one that is saved: everything else in it stays
            self.call(&con.clone(), SETTINGS, "GetSettings", |m| m, move |c, r| {
                let Some(mut all) = r.ok().and_then(|m| m.read1::<Settings>().ok()) else { return c.started(&s.uuid, None, Err(String::new())) };
                all.entry(LOCKS.into()).or_default().extend(locks(&keys, &password));
                c.call(&con.clone(), SETTINGS, "Update2", |m| m.append3(all, 1u32, PropMap::new()), move |c, r| match r {
                    Ok(_) => c.activate(con, device, s.uuid),
                    Err(e) => c.started(&s.uuid, None, Err(e)),
                });
            });
            return;
        }
        let Some((device, ap)) = best else { return self.fail(format!("{key} is not there any more."), "") };
        let lock = self.world.lock(&ap);
        if lock.company() {
            return tell(r#"{"type":"settings"}"#);
        }
        let password = password.unwrap_or("");
        let keys = lock.keys();
        if lock.secured() && !possible(password, keys.unwrap_or("")) {
            return tell(&json!({"type": "password", "key": key}).to_string());
        }
        let uuid = radio::uuid();
        let mut s = Settings::from([
            ("connection".into(), part([("id", v(key.to_string())), ("uuid", v(uuid.clone())), ("type", v(WIFI.to_string()))])),
            (WIFI.into(), part([("ssid", v(self.world.ssid(&ap))), ("mode", v("infrastructure".to_string()))])),
        ]);
        if let Some(k) = keys {
            s.insert(LOCKS.into(), locks(k, password));
        }
        self.start(key, key, &uuid, lock.secured(), keys == Some("sae"), true);
        self.make(s, device, ap, uuid, "volatile");
    }

    fn hotspot(&mut self, on: bool) {
        let active = view::hotspot_active(&self.world).map(String::from);
        if !on {
            // switched off while it was still starting: nothing went wrong
            self.job.take_if(|j| j.key.is_empty());
            if let Some(a) = active {
                self.leave(&a, "The hotspot could not be switched off.".into());
            }
            return;
        }
        if active.is_some() {
            return;
        }
        let able = |d: &&&str| self.world.get(d, ".Device.Wireless", "WirelessCapabilities").num() & 0x40 != 0;
        // a chip that is free is better than the one with the internet
        let all = self.world.wifi_devices();
        let device = all.iter().filter(able).min_by_key(|d| self.world.get(d, ".Device", "State").num() > 30).map(|d| d.to_string());
        let Some(device) = device else { return self.fail("This PC's Wi-Fi cannot make a hotspot.".into(), "") };
        if let Some((con, s)) = self.world.hotspot().map(|(p, s)| (p.to_string(), s.clone())) {
            self.start("", "the hotspot", &s.uuid, false, false, false);
            return self.activate(con, device, s.uuid);
        }
        let Some(password) = radio::password() else { return };
        let uuid = radio::uuid();
        let list = |t: &str| v(vec![t.to_string()]);
        let mut lock = locks("wpa-psk", &password);
        // the same as "nmcli device wifi hotspot": what old phones and all drivers understand
        lock.extend(part([("proto", list("rsn")), ("pairwise", list("ccmp")), ("group", list("ccmp")), ("pmf", v(1i32))]));
        let s = Settings::from([
            ("connection".into(), part([("id", v("Hotspot".to_string())), ("uuid", v(uuid.clone())), ("type", v(WIFI.to_string())), ("autoconnect", v(false))])),
            (WIFI.into(), part([("ssid", v(radio::host().into_bytes())), ("mode", v("ap".to_string())), ("band", v("bg".to_string()))])),
            (LOCKS.into(), lock),
            ("ipv4".into(), part([("method", v("shared".to_string()))])),
            ("ipv6".into(), part([("method", v("ignore".to_string()))])),
        ]);
        self.start("", "the hotspot", &uuid, false, false, false);
        self.make(s, device, "/".into(), uuid, "disk");
    }

    fn look_at_hotspot(&mut self) {
        let con = view::hotspot_active(&self.world).map(|a| self.world.get(a, ".Connection.Active", "Connection").text().to_string()).unwrap_or_default();
        if con == self.spot {
            return;
        }
        self.spot = con.clone();
        self.own.password = None;
        if !con.is_empty() {
            self.secret(&con.clone(), move |c, p| if c.spot == con {
                c.own.password = Some(p).filter(|p| !p.is_empty());
                c.touch();
            });
        }
    }

    fn secret(&mut self, con: &str, then: impl FnOnce(&mut Core, String) + 'static) {
        self.call(con, SETTINGS, "GetSecrets", |m| m.append1(LOCKS), move |c, r| {
            let all = r.map_or(V::Nothing, |m| V::read(&mut m.iter_init()));
            let s = all.at(LOCKS);
            let p = [s.at("psk").text(), s.at("wep-key0").text()].into_iter().find(|p| !p.is_empty()).unwrap_or("").to_string();
            then(c, p);
        });
    }

    fn leave(&mut self, active: &str, failed: String) {
        self.call(MAIN, NM, "DeactivateConnection", |m| m.append1(path(active)), move |c, r| if let Err(e) = r { c.fail(failed, &e) });
    }

    // ---- what somebody wants

    fn order(&mut self, line: &[u8]) {
        let Ok(Value::Array(a)) = serde_json::from_slice(line) else { return };
        let text = |n: usize| a.get(n).and_then(Value::as_str);
        let (what, key, on) = (text(0).unwrap_or(""), text(1).unwrap_or(""), a.get(1).and_then(Value::as_bool));
        match what {
            "open" => {
                self.open = true;
                self.own.error.clear();
                self.count();
                self.ticked = Instant::now();
                self.scan();
                return self.say();
            }
            "close" => {
                (self.open, self.own.scanning) = (false, false);
                self.counted.clear();
                return self.say();
            }
            _ => {}
        }
        if !self.own.ready || on.is_none() && key.is_empty() {
            return;
        }
        self.own.error.clear();
        match (what, on) {
            ("wifi", Some(on)) => self.set("WirelessEnabled", on, "Wi-Fi could not be switched."),
            ("airplane", Some(on)) => self.airplane(on),
            ("hotspot", Some(on)) => self.hotspot(on),
            ("connect", _) => self.connect(key, text(2)),
            ("disconnect", _) => {
                let w = &self.world;
                let uuid = w.find(key).map_or(key, |(_, s)| &s.uuid);
                // the saved connection may be another one with the same name
                let of = |a: &&str| [key, uuid].contains(&w.get(a, ".Connection.Active", "Uuid").text());
                if let Some(a) = w.active().into_iter().find(of).map(String::from) {
                    if self.job.as_ref().is_some_and(|j| j.active == a) {
                        let j = self.job.take().unwrap();
                        self.throw_away(&j);
                    }
                    self.leave(&a, "Could not disconnect.".into());
                }
            }
            ("forget", _) => {
                let w = &self.world;
                let ssid = w.find(key).filter(|(_, s)| s.joins(&s.ssid)).map(|(_, s)| s.ssid.clone());
                // all that would connect to it again
                let all: Vec<String> = w.saved.iter().filter(|(_, s)| s.uuid == key || ssid.as_ref().is_some_and(|n| s.joins(n))).map(|(p, _)| p.clone()).collect();
                for p in all {
                    self.call(&p, SETTINGS, "Delete", |m| m, |c, r| if let Err(e) = r { c.fail("Could not forget it.".into(), &e) });
                }
            }
            ("share", _) => {
                let Some((con, s)) = self.world.find(key).filter(|(_, s)| s.kind == WIFI).map(|(p, s)| (p.to_string(), s.clone())) else {
                    return self.fail("Only a saved Wi-Fi can be shared.".into(), "");
                };
                let key = key.to_string();
                let open = s.keys.is_empty() || s.keys == "owe";
                let show = move |c: &mut Core, p: String| {
                    if !open && p.is_empty() {
                        return c.fail("The password of this Wi-Fi is not available.".into(), "");
                    }
                    let t = view::share(&word(&s.ssid), &p, &s.keys, s.hidden);
                    tell(&json!({"type": "share", "key": key, "qr": view::qr(&t), "text": t}).to_string());
                };
                if open { show(self, String::new()) } else { self.secret(&con, show) }
            }
            _ => {}
        }
        self.say();
    }

    fn airplane(&mut self, on: bool) {
        if on == self.before.is_some() {
            return;
        }
        const NO: &str = "Airplane mode could not be switched.";
        self.bluetooth_off = radio::bluetooth_off();
        if on {
            let b = radio::Before { wifi: self.world.main("WirelessEnabled").yes(), wwan: self.world.main("WwanEnabled").yes(), bluetooth: self.bluetooth_off == Some(false) };
            self.before = Some(b);
            radio::keep(self.before);
            if b.bluetooth && !self.switch.bluetooth(true) {
                self.own.error = "Bluetooth could not be switched off.".into();
            }
            self.set("WirelessEnabled", false, NO);
            self.set("WwanEnabled", false, NO);
        } else {
            let b = self.before.unwrap_or_default();
            self.landed();
            if b.bluetooth && !self.switch.bluetooth(false) {
                self.own.error = "Bluetooth could not be switched on.".into();
            }
            if b.wifi {
                self.set("WirelessEnabled", true, NO);
            }
            if b.wwan {
                self.set("WwanEnabled", true, NO);
            }
        }
    }

    /// No airplane mode any more, also when somebody else switched everything on again
    fn landed(&mut self) {
        if self.before.take().is_some() {
            radio::keep(None);
            self.touch();
        }
    }

    fn switched(&mut self) {
        let now = radio::bluetooth_off();
        if std::mem::replace(&mut self.bluetooth_off, now) == Some(true) && now == Some(false) && view::wifi_on(&self.world) != Some(false) {
            self.landed();
        }
    }

    // ---- only while the panel is open

    fn scan(&mut self) {
        if self.scanned.is_some_and(|t| t.elapsed() < SCAN) || view::wifi_on(&self.world) != Some(true) || self.job.is_some() || view::hotspot_active(&self.world).is_some() {
            return;
        }
        self.scanned = Some(Instant::now());
        for d in self.world.wifi_devices().into_iter().map(String::from).collect::<Vec<_>>() {
            self.own.scanning = true;
            self.call(&d, "org.freedesktop.NetworkManager.Device.Wireless", "RequestScan", |m| m.append1(PropMap::new()), |c, r| if r.is_err() {
                c.own.scanning = false;
                c.touch();
            });
        }
        self.touch();
    }

    fn count(&mut self) -> Vec<(String, u64, u64)> {
        let mut new = HashMap::new();
        let mut out = vec![];
        for d in view::devices(&self.world) {
            let Some(n) = radio::bytes(&d) else { continue };
            if let Some(o) = self.counted.get(&d) {
                out.push((d.clone(), n.0.saturating_sub(o.0), n.1.saturating_sub(o.1)));
            }
            new.insert(d, n);
        }
        self.counted = new;
        out
    }

    fn tick(&mut self) {
        let s = self.ticked.elapsed().as_secs_f64();
        self.ticked = Instant::now();
        let per = |n: u64| (n as f64 / s).round() as u64;
        for (d, down, up) in self.count() {
            tell(&json!({"type": "speed", "device": d, "down": per(down), "up": per(up)}).to_string());
        }
        if self.scanned.is_some_and(|t| t.elapsed() >= SCAN) && self.own.scanning {
            self.own.scanning = false; // no answer
            self.touch();
        }
        self.scan();
    }

    /// Everything that has its time, and how long there is nothing to do then
    fn due(&mut self) -> i32 {
        let now = Instant::now();
        self.check_end();
        if self.open && now >= self.ticked + Duration::from_secs(1) {
            self.tick();
        }
        // a search brings many changes at once: one line for all of them
        let wait = Duration::from_millis(if self.open { 40 } else { 120 });
        if self.dirty.is_some_and(|d| now >= d + wait) {
            self.say();
        }
        let next = [self.dirty.map(|d| d + wait), self.open.then(|| self.ticked + Duration::from_secs(1)), self.job.as_ref().and_then(|j| j.until)];
        next.into_iter().flatten().min().map_or(-1, |t| t.saturating_duration_since(now).as_millis() as i32 + 1)
    }

    fn read_bus(&mut self) {
        if self.bus.read_write(Some(Duration::ZERO)).is_err() {
            std::process::exit(3); // no D-Bus any more; the panel starts us again
        }
        while let Some(mut m) = self.bus.pop_message() {
            match m.msg_type() {
                MessageType::Signal => self.heard(&m),
                MessageType::MethodCall => {
                    let answer = self.asked_for_password(&m);
                    if !m.get_no_reply() {
                        let _ = self.bus.send(answer);
                    }
                }
                _ => if let Some(then) = m.get_reply_serial().and_then(|n| self.waits.remove(&n)) {
                    match m.as_result() {
                        Ok(m) => then(self, Ok(m)),
                        Err(e) => then(self, Err(e.name().unwrap_or("").to_string())),
                    }
                },
            }
        }
    }
}

fn main() {
    let Ok(mut bus) = Channel::get_private(BusType::System) else {
        eprintln!("network: no D-Bus");
        std::process::exit(3);
    };
    bus.set_watch_enabled(true);
    let fd = bus.watch().fd;
    let mut switch = radio::Switch::open();
    switch.drain();
    let mut c = Core {
        bus, waits: HashMap::new(), world: World::default(), own: view::Own::default(), asked: 0, loaded: false, open: false, said: Default::default(), dirty: None, job: None, switch,
        bluetooth_off: radio::bluetooth_off(), before: radio::before(), spot: String::new(), scanned: None, counted: HashMap::new(), ticked: Instant::now(),
    };
    for rule in [
        format!("type='signal',sender='{NM}',path_namespace='/org/freedesktop'"),
        format!("type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{NM}'"),
    ] {
        let m = Message::new_method_call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "AddMatch").expect("a message");
        c.send(m.append1(rule), Box::new(|_, _| {}));
    }
    c.load();
    let mut rest: Vec<u8> = vec![];
    loop {
        c.read_bus();
        let wait = c.due();
        c.bus.flush();
        let mut p = [(0, libc::POLLIN), (fd, libc::POLLIN), (c.switch.fd(), libc::POLLIN)].map(|(fd, events)| libc::pollfd { fd, events, revents: 0 });
        // SAFETY: three entries, and the kernel only writes to "revents"
        if unsafe { libc::poll(p.as_mut_ptr(), 3, wait) } <= 0 {
            continue;
        }
        if p[2].revents != 0 {
            c.switch.drain();
            c.switched();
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
                _ => std::process::exit(0), // the panel is gone
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn passwords() {
        assert!(!possible("short", "wpa-psk") && possible("longenough", "wpa-psk") && possible("short", "sae") && !possible("", "sae"));
        assert!(!possible(&"g".repeat(64), "wpa-psk") && possible(&"a".repeat(64), "wpa-psk"));
        let p = radio::password().unwrap();
        assert!(p.len() == 12 && possible(&p, "wpa-psk"));
    }
}
