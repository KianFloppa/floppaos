// SPDX-License-Identifier: GPL-3.0-or-later
//! What the Bluetooth menu in the taskbar is made of. Talks to BlueZ over D-Bus, sleeps until something changes, and says it as one line
//! of JSON: "state" (everything), "sound" (the ways a headset can work), "note" (for a message on the screen: the panel is closed) and
//! "dun" (internet over an old phone needs KDE's window). What it is told, one list each:
//!
//!   ["open"] ["close"]                      the panel: it searches for new devices only while it is open
//!   ["power",BOOL]                          all of Bluetooth
//!   ["connect",KEY] ["disconnect",KEY] ["forget",KEY]
//!   ["search",BOOL] ["pair",KEY]            new devices
//!   ["answer",BOOL] ["answer",CODE]         to what a device asks while it is being paired; ["cancel"] ends that. With KEY and NUMBER
//!                                           behind it only when it still asks exactly that
//!   ["media",KEY,WHAT]                      play, pause, stop, next, previous
//!   ["internet",KEY,BOOL]                   the internet of a phone
//!   ["sound",KEY] ["sound",KEY,PROFILE]     asks for the ways a headset can work, takes one
//!
//! KDE's part in the background (bluedevil in kded) stays the one that answers when a device from outside wants something. BlueZ asks the
//! program that started the pairing first, so what is paired here is answered here and nowhere else.

mod radio;
mod view;
mod world;

use dbus::arg::{PropMap, RefArg, Variant};
use dbus::channel::{BusType, Channel};
use dbus::message::MessageType;
use dbus::{Message, Path};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use view::Pair;
use world::{ADAPTER, DEVICE, NETWORK, PLAYER, V, World};

const BLUEZ: &str = "org.bluez";
const NM: &str = "org.freedesktop.NetworkManager";
const PROPS: &str = "org.freedesktop.DBus.Properties";
const OBJECTS: &str = "org.freedesktop.DBus.ObjectManager";
const AGENT: &str = "/org/floppaos/bluetooth";
/// Searching takes a little from sound and controllers that are connected, so it does not go on for ever
const SEARCH: Duration = Duration::from_secs(120);
const POWER: Duration = Duration::from_secs(8);
const INTERNET: Duration = Duration::from_secs(45);

type Bad = (String, String);
/// What to do with an answer: the message, or the name and the words of the error
type Then = Box<dyn FnOnce(&mut Core, Result<&Message, Bad>)>;

/// A pairing on its way
struct Job {
    /// a late answer to an earlier pairing of the same device is not for this one
    turn: u32,
    show: Pair,
    /// the message of BlueZ that waits for what the person says
    question: Option<Message>,
    /// the person ended it: nothing went wrong
    over: bool,
}

/// The sound system is asked by its own tool, and only when somebody opens a headset
struct Ask {
    child: Child,
    key: String,
    said: Vec<u8>,
    /// another way was chosen just now: look again after it
    again: bool,
}

struct Core {
    bus: Channel,
    waits: HashMap<u32, Then>,
    owner: String,
    world: World,
    own: view::Own,
    loaded: bool,
    open: bool,
    said: String,
    dirty: Option<Instant>,
    job: Option<Job>,
    /// counts pairings and connections; and which one is the newest of each device
    turn: u32,
    tries: HashMap<String, u32>,
    /// these were ended by the person while they were still connecting
    ended: Vec<String>,
    switch: radio::Switch,
    /// on is wanted, until when
    want: Option<Instant>,
    until: Option<Instant>,
    online: HashMap<String, Instant>,
    ask: Option<Ask>,
}

fn path(p: &str) -> Path<'static> { Path::new(p).unwrap_or_default().into_static() }
fn v<T: RefArg + 'static>(t: T) -> Variant<Box<dyn RefArg>> { Variant(Box::new(t)) }

fn tell(line: &str) {
    let mut o = std::io::stdout().lock();
    if writeln!(o, "{line}").and_then(|_| o.flush()).is_err() {
        std::process::exit(0); // nobody listens any more
    }
}

fn no(m: &Message, what: &str) -> Message { m.error(&format!("org.bluez.Error.{what}").into(), c"Not from here") }

impl Core {
    // ---- talking

    fn send(&mut self, m: Message, then: Then) {
        match self.bus.send(m) {
            Ok(n) => drop(self.waits.insert(n, then)),
            Err(_) => then(self, Err(Default::default())),
        }
    }
    fn call(&mut self, to: &'static str, p: &str, iface: &str, what: &str, with: impl FnOnce(Message) -> Message, then: impl FnOnce(&mut Core, Result<&Message, Bad>) + 'static) {
        let Ok(mut m) = Message::new_method_call(to, path(p), iface, what) else { return };
        m.set_auto_start(false);
        self.send(with(m), Box::new(then));
    }
    fn bluez(&mut self, p: &str, iface: &str, what: &str, then: impl FnOnce(&mut Core, Result<&Message, Bad>) + 'static) { self.call(BLUEZ, p, iface, what, |m| m, then); }
    fn set(&mut self, p: &str, iface: &str, key: &str, to: bool, then: impl FnOnce(&mut Core, Result<&Message, Bad>) + 'static) {
        self.call(BLUEZ, p, PROPS, "Set", |m| m.append3(iface, key, Variant(to)), then);
    }

    /// Something went wrong: in the panel, or as a message on the screen when nobody looks at it
    fn fail(&mut self, title: String, says: Option<String>) {
        let Some(says) = says else { return self.touch() };
        if self.open {
            self.own.error = says;
        } else {
            tell(&json!({"type": "note", "title": title, "text": says}).to_string());
        }
        self.touch();
    }

    fn touch(&mut self) { self.dirty.get_or_insert_with(Instant::now); }

    fn say(&mut self) {
        self.dirty = None;
        if !self.loaded {
            return;
        }
        self.own.pair = self.job.as_ref().map(|j| j.show.clone());
        let new = view::state(&self.world, &self.own);
        if new != self.said {
            tell(&new);
            self.said = new;
        }
    }

    // ---- what BlueZ knows

    fn load(&mut self) {
        self.bluez("/", OBJECTS, "GetManagedObjects", |c, r| {
            c.forget_all();
            let Ok(m) = r else { return c.say() };
            c.owner = m.sender().map(|s| s.to_string()).unwrap_or_default();
            c.own.ready = true;
            if let V::Map(all) = V::read(&mut m.iter_init()) {
                all.into_iter().for_each(|(p, o)| c.added(&p, o));
            }
            c.power_on();
            c.say();
            if c.own.adding {
                c.search();
            }
        });
    }

    /// Bluetooth's service is not there, or it is another one now
    fn forget_all(&mut self) {
        self.world = World::default();
        self.owner.clear();
        self.job = None;
        self.online.clear();
        self.ended.clear();
        (self.own.ready, self.own.searching, self.loaded) = (false, false, true);
        self.own.busy.clear();
        self.tries.clear();
        self.own.waits.clear();
        self.own.near.clear();
    }

    fn added(&mut self, p: &str, o: V) {
        let V::Map(o) = o else { return };
        for (iface, new) in o {
            let near = new.at("RSSI").clone();
            if self.world.put(p, &iface, new, &V::Nothing) {
                self.touch();
            }
            // while we search everything that comes is new
            if iface == DEVICE {
                self.heard_it(p, &near);
            }
            if iface == ADAPTER {
                self.power_on();
            }
        }
    }

    fn heard_it(&mut self, p: &str, near: &V) {
        if self.own.searching && near.there() {
            let s = view::step(self.own.near.get(p).copied(), near.num());
            if self.own.near.insert(p.into(), s) != Some(s) {
                self.touch();
            }
        }
    }

    fn heard(&mut self, m: &Message) {
        let (p, iface, what) = (m.path().map(|p| p.to_string()).unwrap_or_default(), m.interface().map(|i| i.to_string()).unwrap_or_default(), m.member().map(|i| i.to_string()).unwrap_or_default());
        let mut i = m.iter_init();
        let mut next = || { let x = V::read(&mut i); i.next(); x };
        if (iface.as_str(), what.as_str()) == ("org.freedesktop.DBus", "NameOwnerChanged") {
            let (name, _, new) = (next(), next(), next());
            if name.text() != BLUEZ {
                return;
            }
            if !new.text().is_empty() {
                return self.load();
            }
            self.forget_all();
            return self.touch();
        }
        if m.sender().as_deref() != Some(self.owner.as_str()) {
            return;
        }
        match (iface.as_str(), what.as_str()) {
            (PROPS, "PropertiesChanged") => {
                let (of, new, gone) = (next(), next(), next());
                let of = of.text();
                let (near, online, powered) = (new.at("RSSI").clone(), new.at("Connected").yes(), new.at("Powered").clone());
                // how near it is changes all the time and is only shown in coarse steps
                let quiet = matches!(&new, V::Map(m) if m.keys().all(|k| k == "RSSI"));
                if self.world.put(&p, of, new, &gone) && !quiet {
                    self.touch();
                }
                if of == DEVICE {
                    self.heard_it(&p, &near);
                }
                if of == NETWORK && online {
                    self.online.remove(&p);
                    self.own.waits.remove(&p);
                }
                if of == ADAPTER && powered == V::Yes(false) {
                    self.power_on();
                    if self.world.usable().is_none() {
                        self.own.searching = false;
                    }
                }
                if of == ADAPTER && powered.yes() {
                    self.want = None;
                    if self.own.adding && !self.own.searching {
                        self.search();
                    }
                }
            }
            (OBJECTS, "InterfacesAdded") => {
                let (p, o) = (next(), next());
                self.added(p.text(), o);
            }
            (OBJECTS, "InterfacesRemoved") => {
                let (p, l) = (next(), next());
                let p = p.text();
                let name = self.world.name(p);
                if self.world.gone(p, &l) {
                    self.touch();
                }
                if !self.world.has(p, DEVICE) {
                    self.own.near.remove(p);
                    self.own.busy.remove(p);
                    self.own.waits.remove(p);
                    self.online.remove(p);
                    self.tries.remove(p);
                    if let Some(j) = self.job.take_if(|j| j.show.dev == p) {
                        self.leave_agent();
                        self.fail(format!("Pairing with {name}"), Some(format!("{name} is not there any more.")).filter(|_| !j.over));
                        if self.own.adding && self.open {
                            self.search();
                        }
                    }
                }
                if self.world.usable().is_none() {
                    self.own.searching = false;
                }
            }
            _ => {}
        }
    }

    // ---- on and off

    fn power(&mut self, on: bool) {
        if on && self.own.lock.hard {
            return self.fail(String::new(), Some("Bluetooth is switched off by a switch or key of this PC. Only that can turn it on again.".into()));
        }
        let switched = self.switch.bluetooth(!on);
        self.want = on.then(|| Instant::now() + POWER);
        if on {
            if !self.own.ready {
                // KDE starts it with the desktop; this is for the case that it ended
                self.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "StartServiceByName", |m| m.append2(BLUEZ, 0u32), |_, _| {});
            }
            return self.power_on();
        }
        self.own.adding = false;
        for a in self.world.adapters().into_iter().map(String::from).collect::<Vec<_>>() {
            // the switch has done it already where there is one. This is so that the chip stays off when something else turns the switch
            self.set(&a, ADAPTER, "Powered", false, move |c, r| if r.is_err() && !switched {
                c.fail(String::new(), Some("Bluetooth could not be switched off.".into()));
            });
        }
    }

    /// Turns on what is still off. A chip refuses while the switch is off, and after that it may come a moment later
    fn power_on(&mut self) {
        if self.want.is_none() || radio::lock().off {
            return;
        }
        for a in self.world.adapters().into_iter().filter(|a| !self.world.get(a, ADAPTER, "Powered").yes()).map(String::from).collect::<Vec<_>>() {
            self.set(&a, ADAPTER, "Powered", true, |_, _| {});
        }
    }

    fn switched(&mut self) {
        let now = radio::lock();
        if std::mem::replace(&mut self.own.lock, now) != now {
            self.touch();
        }
        self.power_on();
    }

    // ---- devices

    fn next_turn(&mut self) -> u32 {
        self.turn = self.turn.wrapping_add(1);
        self.turn
    }

    fn device_job(&mut self, d: &str, connect: bool) {
        if self.own.busy.contains_key(d) {
            // "Cancel": BlueZ ends the connection that it is making
            if !connect && self.own.busy[d] {
                self.ended.push(d.into());
                self.bluez(d, DEVICE, "Disconnect", |_, _| {});
            }
            return;
        }
        self.own.busy.insert(d.into(), connect);
        let (key, name, turn) = (d.to_string(), self.world.name(d), self.next_turn());
        self.tries.insert(d.into(), turn);
        self.bluez(d, DEVICE, if connect { "Connect" } else { "Disconnect" }, move |c, r| {
            if c.tries.get(&key) != Some(&turn) {
                return; // the device was away in between
            }
            c.tries.remove(&key);
            c.own.busy.remove(&key);
            let ended = c.ended.iter().position(|e| *e == key).map(|i| c.ended.remove(i)).is_some();
            match r {
                Err((e, t)) if !ended => {
                    let says = if connect { view::why(&name, &e, &t) } else { Some(format!("Could not disconnect {name}.")).filter(|_| !e.ends_with("NotConnected")) };
                    c.fail(format!("Could not {} {name}", if connect { "connect to" } else { "disconnect" }), says);
                }
                _ => c.touch(),
            }
        });
    }

    fn forget(&mut self, d: &str) {
        let (a, name) = (self.world.get(d, DEVICE, "Adapter").text().to_string(), self.world.name(d));
        self.own.busy.insert(d.into(), false);
        let key = d.to_string();
        self.call(BLUEZ, &a, ADAPTER, "RemoveDevice", |m| m.append1(path(d)), move |c, r| {
            c.own.busy.remove(&key);
            match r {
                Err((e, _)) if !e.ends_with("DoesNotExist") => c.fail(format!("Could not forget {name}"), Some(format!("Could not forget {name}."))),
                _ => c.touch(),
            }
        });
    }

    fn media(&mut self, d: &str, what: &str) {
        let Some(p) = self.world.player(d).map(String::from) else { return };
        let what = match what { "play" => "Play", "pause" => "Pause", "stop" => "Stop", "next" => "Next", "previous" => "Previous", _ => return };
        self.bluez(&p, PLAYER, what, |_, _| {});
    }

    // ---- new devices

    fn search(&mut self) {
        self.until = Some(Instant::now() + SEARCH);
        if self.own.searching || self.job.is_some() {
            return;
        }
        let Some(a) = self.world.usable().map(String::from) else { return };
        self.own.searching = true;
        self.bluez(&a, ADAPTER, "StartDiscovery", |c, r| if let Err((e, _)) = r && !e.ends_with("InProgress") {
            c.own.searching = false;
            c.fail(String::new(), Some("Could not search for devices. Turn Bluetooth off and on again.".into()));
        });
        self.touch();
    }

    fn stop_search(&mut self, then: impl FnOnce(&mut Core) + 'static) {
        if !std::mem::take(&mut self.own.searching) {
            return then(self);
        }
        let Some(a) = self.world.usable().map(String::from) else { return then(self) };
        self.bluez(&a, ADAPTER, "StopDiscovery", move |c, _| then(c));
        self.touch();
    }

    // ---- pairing

    fn pair(&mut self, d: &str) {
        if self.job.is_some() || !self.world.has(d, DEVICE) {
            return;
        }
        let turn = self.next_turn();
        self.job = Some(Job { turn, show: Pair { dev: d.into(), step: "pairing", ..Pair::default() }, question: None, over: false });
        let a = self.world.get(d, DEVICE, "Adapter").text().to_string();
        let d = d.to_string();
        // a chip that searches and pairs at the same time does both badly
        self.stop_search(move |c| {
            if c.job.as_ref().is_none_or(|j| j.turn != turn) {
                return; // it went away before it began
            }
            if *c.world.get(&a, ADAPTER, "Pairable") == V::Yes(false) {
                c.set(&a, ADAPTER, "Pairable", true, |_, _| {});
            }
            // only for as long as it takes. Not as the default one: that is KDE's, for everything that comes from outside
            c.call(BLUEZ, "/org/bluez", "org.bluez.AgentManager1", "RegisterAgent", |m| m.append2(path(AGENT), "KeyboardDisplay"), |_, _| {});
            c.bluez(&d.clone(), DEVICE, "Pair", move |c, r| c.paired(&d, turn, r.map(|_| ())));
        });
    }

    fn paired(&mut self, d: &str, turn: u32, r: Result<(), Bad>) {
        let Some(j) = self.job.as_mut().filter(|j| j.turn == turn) else { return };
        if let Err((e, t)) = r && !e.ends_with("AlreadyExists") {
            let says = if j.over { None } else { view::why_pair(&self.world.name(d), &e, &t) };
            return self.done(d, says);
        }
        if j.over {
            return self.done(d, None);
        }
        j.question = None;
        j.show = Pair { dev: d.into(), step: "connecting", ..Pair::default() };
        self.touch();
        // it may connect by itself from now on
        self.set(d, DEVICE, "Trusted", true, |_, _| {});
        let of = d.to_string();
        self.bluez(d, DEVICE, "Connect", move |c, r| {
            let Some(j) = c.job.as_ref().filter(|j| j.turn == turn) else { return };
            let name = c.world.name(&of);
            let says = match r {
                Err((e, t)) if !j.over => view::why(&name, &e, &t).map(|w| if w.contains("offers nothing") { format!("{name} is paired. It connects when it needs to.") } else { format!("{name} is paired, but not connected. {w}") }),
                _ => None,
            };
            if says.is_none() && !j.over && !c.open {
                tell(&json!({"type": "note", "title": format!("{name} is ready"), "text": "It is paired and connects by itself from now on."}).to_string());
            }
            c.own.adding = false;
            c.done(&of, says);
        });
    }

    /// The pairing is over, one way or the other
    fn done(&mut self, d: &str, says: Option<String>) {
        self.job = None;
        self.leave_agent();
        self.fail(format!("Pairing with {}", self.world.name(d)), says);
        if self.own.adding && self.open {
            self.search();
        }
    }

    fn leave_agent(&mut self) { self.call(BLUEZ, "/org/bluez", "org.bluez.AgentManager1", "UnregisterAgent", |m| m.append1(path(AGENT)), |_, _| {}); }

    fn cancel(&mut self) {
        let Some(j) = &mut self.job else { return };
        j.over = true;
        let d = j.show.dev.clone();
        if let Some(q) = j.question.take() {
            let _ = self.bus.send(no(&q, "Canceled"));
        }
        self.bluez(&d, DEVICE, "CancelPairing", |_, _| {});
        if self.job.as_ref().is_some_and(|j| j.show.step == "connecting") {
            self.bluez(&d, DEVICE, "Disconnect", |_, _| {});
        }
    }

    /// BlueZ asks something about the device that is being paired. None: the answer comes later, from the person
    fn asked(&mut self, m: Message) -> Option<Message> {
        if m.sender().as_deref() != Some(self.owner.as_str()) || m.interface().as_deref() != Some("org.bluez.Agent1") {
            return Some(m.error(&"org.freedesktop.DBus.Error.UnknownMethod".into(), c"No such thing"));
        }
        let what = m.member().map(|w| w.to_string()).unwrap_or_default();
        if what == "Release" || what == "Cancel" {
            if let Some(j) = &mut self.job {
                j.question = None;
                j.show = Pair { dev: std::mem::take(&mut j.show.dev), step: if j.show.step == "connecting" { "connecting" } else { "pairing" }, ..Pair::default() };
                self.touch();
            }
            return Some(m.method_return());
        }
        let mut i = m.iter_init();
        let mut next = || { let x = V::read(&mut i); i.next(); x };
        let (dev, code, entered) = (next(), next(), next());
        let Some(j) = self.job.as_mut().filter(|j| j.show.dev == dev.text() && !j.over) else { return Some(no(&m, "Rejected")) };
        let number = format!("{:06}", code.num());
        let (step, code, wants, wait) = match what.as_str() {
            "RequestConfirmation" => ("confirm", number, "", true),
            "DisplayPasskey" => ("show", number, "", false),
            "DisplayPinCode" => ("show", world::clean(code.text()), "", false),
            "RequestPasskey" => ("type", String::new(), "", true),
            "RequestPinCode" => ("pin", String::new(), "", true),
            "RequestAuthorization" => ("allow", String::new(), "", true),
            "AuthorizeService" => ("allow", String::new(), view::service(code.text()), true),
            _ => return Some(m.error(&"org.freedesktop.DBus.Error.UnknownMethod".into(), c"No such thing")),
        };
        j.show = Pair { dev: dev.text().into(), step, code, entered: entered.num(), wants };
        self.touch();
        let answer = m.method_return();
        if wait {
            self.job.as_mut()?.question = Some(m);
            return None;
        }
        Some(answer)
    }

    /// "to": the device and the number that the person saw. A click that comes late must not say yes to another number
    fn answer(&mut self, what: &Value, to: Option<(&str, &str)>) {
        let Some(j) = self.job.as_mut().filter(|j| to.is_none_or(|(d, n)| d == j.show.dev && n == j.show.code)) else { return };
        let step = j.show.step;
        let text = what.as_str().unwrap_or("").trim();
        let Some(q) = j.question.take_if(|_| what.is_boolean() || match step { "type" => text.len() <= 6 && text.parse::<u32>().is_ok(), "pin" => (1..=16).contains(&text.len()), _ => false }) else { return };
        let yes = q.method_return();
        let m = match (what.as_bool(), step) {
            (Some(true), "confirm" | "allow") => yes,
            (None, "type") => yes.append1(text.parse::<u32>().unwrap_or(0)),
            (None, "pin") => yes.append1(text),
            _ => {
                j.over = true;
                no(&q, "Rejected")
            }
        };
        let _ = self.bus.send(m);
        j.show = Pair { dev: std::mem::take(&mut j.show.dev), step: "pairing", ..Pair::default() };
    }

    // ---- the internet of a phone, over NetworkManager

    fn internet(&mut self, d: &str, on: bool) {
        let w = &self.world;
        let (address, name) = (w.get(d, DEVICE, "Address").text().to_string(), w.name(d));
        if on && !w.offers(d, 0x1116) {
            return tell(&json!({"type": "dun", "address": address, "name": name}).to_string());
        }
        let key = d.to_string();
        if on {
            self.own.waits.insert(key.clone());
            self.online.insert(key.clone(), Instant::now() + INTERNET);
        }
        self.call(NM, "/org/freedesktop", OBJECTS, "GetManagedObjects", |m| m, move |c, r| {
            let all = r.map_or(V::Nothing, |m| V::read(&mut m.iter_init()));
            let V::Map(all) = all else { return c.offline(&key, "The network service is not running.".into()) };
            let device = all.iter().find(|(_, o)| o.at("org.freedesktop.NetworkManager.Device.Bluetooth").at("HwAddress").text().eq_ignore_ascii_case(&address)).map(|(p, _)| p.clone());
            let Some(device) = device else { return c.offline(&key, format!("The network service does not know {name} yet. Try it again in a moment.")) };
            if !on {
                return c.call(NM, &device, "org.freedesktop.NetworkManager.Device", "Disconnect", |m| m, |_, _| {});
            }
            // NetworkManager makes the connection for a phone by itself; "/" is the best one it has
            let to = path(&device);
            c.call(NM, "/org/freedesktop/NetworkManager", NM, "ActivateConnection", |m| m.append3(path("/"), to, path("/")), move |c, r| if r.is_err() {
                let bytes: Vec<u8> = address.split(':').filter_map(|b| u8::from_str_radix(b, 16).ok()).collect();
                let part = |l: Vec<(&str, Variant<Box<dyn RefArg>>)>| l.into_iter().map(|(k, v)| (k.to_string(), v)).collect::<PropMap>();
                let s = HashMap::from([
                    ("connection".to_string(), part(vec![("id", v(format!("{name} Network"))), ("type", v("bluetooth".to_string())), ("autoconnect", v(false))])),
                    ("bluetooth".to_string(), part(vec![("bdaddr", v(bytes)), ("type", v("panu".to_string()))])),
                ]);
                c.call(NM, "/org/freedesktop/NetworkManager", NM, "AddAndActivateConnection", |m| m.append3(s, path(&device), path("/")), move |c, r| if r.is_err() {
                    c.offline(&key, format!("The internet of {name} could not be used."));
                });
            });
        });
    }

    fn offline(&mut self, d: &str, says: String) {
        self.online.remove(d);
        if self.own.waits.remove(d) {
            self.fail(format!("Internet over {}", self.world.name(d)), Some(says));
        }
    }

    // ---- how a headset works

    fn sound(&mut self, d: &str, take: Option<&str>) {
        let card = format!("bluez_card.{}", self.world.get(d, DEVICE, "Address").text().replace(':', "_"));
        let args = match take { Some(p) => vec!["set-card-profile", &card, p], None => vec!["-f", "json", "list", "cards"] };
        self.end_ask();
        let child = Command::new("pactl").args(args).env("LC_ALL", "C.UTF-8").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        self.ask = child.ok().map(|child| Ask { child, key: d.into(), said: vec![], again: take.is_some() });
    }

    fn end_ask(&mut self) {
        if let Some(mut a) = self.ask.take() {
            let _ = a.child.kill();
            let _ = a.child.wait();
        }
    }

    fn heard_sound(&mut self) {
        let Some(a) = &mut self.ask else { return };
        let mut b = [0; 16384];
        match a.child.stdout.as_mut().map_or(Ok(0), |o| o.read(&mut b)) {
            Ok(n) if n > 0 && a.said.len() < 4_000_000 => return a.said.extend_from_slice(&b[..n]),
            _ => {}
        }
        let (key, said, again) = (std::mem::take(&mut a.key), std::mem::take(&mut a.said), a.again);
        self.end_ask();
        if again {
            return self.sound(&key, None);
        }
        let (_, ways, now) = view::sound(&String::from_utf8_lossy(&said), self.world.get(&key, DEVICE, "Address").text()).unwrap_or_default();
        tell(&json!({"type": "sound", "key": key, "ways": ways, "now": now}).to_string());
    }

    // ---- what somebody wants

    fn order(&mut self, line: &[u8]) {
        let Ok(Value::Array(a)) = serde_json::from_slice(line) else { return };
        let text = |n: usize| a.get(n).and_then(Value::as_str);
        let (what, key, on) = (text(0).unwrap_or(""), text(1).unwrap_or(""), a.get(1).and_then(Value::as_bool));
        match (what, on) {
            ("open", _) => {
                self.open = true;
                self.own.error.clear();
                self.switched();
            }
            ("close", _) => {
                (self.open, self.own.adding) = (false, false);
                self.own.error.clear();
                if self.job.is_none() {
                    self.stop_search(|_| {});
                }
                self.end_ask();
            }
            ("power", Some(on)) => {
                self.own.error.clear();
                self.power(on);
            }
            ("search", Some(on)) => {
                self.own.error.clear();
                if !std::mem::replace(&mut self.own.adding, on && self.open) {
                    // what BlueZ remembers from before is only shown when it is heard again
                    self.own.near.clear();
                }
                if self.own.adding { self.search() } else { self.stop_search(|_| {}) }
            }
            ("answer", _) => self.answer(a.get(1).unwrap_or(&Value::Null), text(2).zip(text(3))),
            ("cancel", _) => self.cancel(),
            // everything else is about one device that is there
            _ if !self.world.has(key, DEVICE) => {
                // clicked in the moment in which it went away: without a word it would look as if nothing works
                if ["connect", "pair"].contains(&what) && key.starts_with("/org/bluez/") {
                    self.fail("Bluetooth".into(), Some(format!("This device is not there any more. {}", if what == "pair" { "Check that it is still in pairing mode." } else { "It has to be paired again." })));
                }
            }
            ("sound", _) => return self.sound(key, text(2)),
            ("media", _) => self.media(key, text(2).unwrap_or("")),
            _ => {
                self.own.error.clear();
                match (what, a.get(2).and_then(Value::as_bool)) {
                    ("connect", _) => self.device_job(key, true),
                    ("disconnect", _) => self.device_job(key, false),
                    ("forget", _) => self.forget(key),
                    ("pair", _) => self.pair(key),
                    ("internet", Some(on)) => self.internet(key, on),
                    _ => {}
                }
            }
        }
        self.say();
    }

    /// Everything that has its time, and how long there is nothing to do then
    fn due(&mut self) -> i32 {
        let now = Instant::now();
        if self.want.is_some_and(|t| now >= t) {
            self.want = None;
            if !view::on(&self.world, &self.own) {
                let says = if view::there(&self.world, &self.own) { "Bluetooth could not be switched on." } else { "No Bluetooth was found in this PC." };
                self.fail("Bluetooth".into(), Some(says.into()));
            }
        }
        if self.own.searching && self.until.is_some_and(|t| now >= t) {
            self.stop_search(|_| {});
        }
        if !self.own.searching {
            self.until = None;
        }
        for d in self.online.iter().filter(|(_, t)| now >= **t).map(|(d, _)| d.clone()).collect::<Vec<_>>() {
            let says = format!("{} did not share its internet. Turn on Bluetooth tethering on it and try it again.", self.world.name(&d));
            self.offline(&d, says);
        }
        // many changes come at once: one line for all of them
        let wait = Duration::from_millis(if self.open { 40 } else { 120 });
        if self.dirty.is_some_and(|d| now >= d + wait) {
            self.say();
        }
        let next = [self.dirty.map(|d| d + wait), self.want, self.until, self.online.values().min().copied()];
        next.into_iter().flatten().min().map_or(-1, |t| t.saturating_duration_since(now).as_millis() as i32 + 1)
    }

    fn read_bus(&mut self) {
        if self.bus.read_write(Some(Duration::ZERO)).is_err() {
            std::process::exit(3); // no D-Bus any more; the panel starts us again
        }
        while let Some(mut m) = self.bus.pop_message() {
            match m.msg_type() {
                MessageType::Signal => self.heard(&m),
                MessageType::MethodCall => if let Some(answer) = self.asked(m) {
                    let _ = self.bus.send(answer);
                },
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
        eprintln!("bluetooth: no D-Bus");
        std::process::exit(3);
    };
    bus.set_watch_enabled(true);
    let fd = bus.watch().fd;
    let mut switch = radio::Switch::open();
    switch.drain();
    let mut c = Core {
        bus, waits: HashMap::new(), owner: String::new(), world: World::default(), own: view::Own { lock: radio::lock(), ..Default::default() }, loaded: false, open: false, said: String::new(), dirty: None,
        job: None, turn: 0, tries: HashMap::new(), ended: vec![], switch, want: None, until: None, online: HashMap::new(), ask: None,
    };
    let mut rules = vec![format!("type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{BLUEZ}'"), format!("type='signal',sender='{BLUEZ}',path='/',interface='{OBJECTS}'")];
    rules.extend(world::KNOWN.iter().map(|i| format!("type='signal',sender='{BLUEZ}',interface='{PROPS}',arg0='{i}'")));
    for rule in rules {
        let m = Message::new_method_call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "AddMatch").expect("a message");
        c.send(m.append1(rule), Box::new(|_, _| {}));
    }
    c.load();
    let mut rest: Vec<u8> = vec![];
    loop {
        c.read_bus();
        let wait = c.due();
        c.bus.flush();
        let sound = c.ask.as_ref().and_then(|a| a.child.stdout.as_ref()).map_or(-1, |o| o.as_raw_fd());
        let mut p = [0, fd, c.switch.fd(), sound].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
        // SAFETY: four entries, and the kernel only writes to "revents"
        if unsafe { libc::poll(p.as_mut_ptr(), 4, wait) } <= 0 {
            continue;
        }
        if p[2].revents != 0 {
            c.switch.drain();
            c.switched();
        }
        if p[3].revents != 0 {
            c.heard_sound();
        }
        if p[0].revents != 0 {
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
}
