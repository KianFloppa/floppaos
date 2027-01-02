// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray of the taskbar: the icons of apps (StatusNotifierItem), their menus (dbusmenu), and where each one goes. Sleeps until something
//! happens and says it as one line of JSON: "state" (all icons, in their order), "menu" and "below" (a menu, a part of it). What it is told:
//!
//!   ["applets",[{id,title,category,status},...]]    the panels that are in the tray too, so that all are in one order
//!   ["set",{shown,hidden,off,all}]                  what was chosen in the settings
//!   ["open"] ["close"]                              what is behind the arrow is looked at: nothing moves to another place meanwhile
//!   ["activate",KEY,X,Y,TOKEN] ["second",...]       a click, a middle click; TOKEN lets the app bring its window to the front
//!   ["scroll",KEY,HOW FAR,"vertical"|"horizontal"]
//!   ["menu",KEY,X,Y,TOKEN] ["below",KEY,ID] ["pick",KEY,ID,TOKEN] ["shut",KEY]
//!   ["quit",ID]                                     an app without an icon that runs in the background
//!
//! `tray --watcher` is the service that apps tell about their icons (org.kde.StatusNotifierWatcher). It runs from the start of the desktop on, so
//! that no app comes too early and none is forgotten when the taskbar starts anew. Without it, the tray does that itself.

mod item;
mod menu;
mod picture;
mod place;
mod text;
mod value;

use dbus::arg::{PropMap, RefArg, Variant};
use dbus::channel::{BusType, Channel};
use dbus::message::MessageType;
use dbus::strings::BusName;
use dbus::{Message, Path};
use item::{Icon, Item, Status};
use picture::Shelf;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use value::V;

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM: &str = "org.kde.StatusNotifierItem";
const MENU: &str = "com.canonical.dbusmenu";
const PROPS: &str = "org.freedesktop.DBus.Properties";
const BUS: &str = "org.freedesktop.DBus";
const HIDDEN_APPS: &str = "org.freedesktop.background.Monitor";
/// Many changes come at once: they are asked for and told together
const CALM: Duration = Duration::from_millis(15);
/// An icon that moves is asked at most this often
const APART: Duration = Duration::from_millis(60);

const DESCRIBED: &str = r#"<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node><interface name="org.freedesktop.DBus.Introspectable"><method name="Introspect"><arg type="s" direction="out"/></method></interface>
<interface name="org.freedesktop.DBus.Properties"><method name="Get"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="out"/></method><method name="GetAll"><arg type="s" direction="in"/><arg type="a{sv}" direction="out"/></method></interface>
<interface name="org.kde.StatusNotifierWatcher"><method name="RegisterStatusNotifierItem"><arg name="service" type="s" direction="in"/></method><method name="RegisterStatusNotifierHost"><arg name="service" type="s" direction="in"/></method>
<property name="RegisteredStatusNotifierItems" type="as" access="read"/><property name="IsStatusNotifierHostRegistered" type="b" access="read"/><property name="ProtocolVersion" type="i" access="read"/>
<signal name="StatusNotifierItemRegistered"><arg type="s"/></signal><signal name="StatusNotifierItemUnregistered"><arg type="s"/></signal><signal name="StatusNotifierHostRegistered"/><signal name="StatusNotifierHostUnregistered"/></interface></node>"#;

type Bad = (String, String);
type Then = Box<dyn FnOnce(&mut Core, Result<&Message, Bad>)>;

/// A panel that is in the tray
struct Applet {
    id: String,
    title: String,
    category: String,
    status: Status,
}

/// A Flatpak that runs without a window
struct Hidden {
    id: String,
    name: String,
    icon: String,
    says: String,
    runs: Vec<String>,
}

/// The menu that is open
struct Open {
    key: String,
    path: String,
    kept: Vec<Icon>,
    /// a part of it has changed: read it again then
    again: Option<Instant>,
}

struct Core {
    bus: Channel,
    waits: HashMap<u32, Then>,
    me: String,
    /// also shows the icons; else it is only the service that knows them
    host: bool,
    /// apps tell us about their icons, not another program
    lead: bool,
    /// every icon that is there, as the watcher calls it
    registered: Vec<String>,
    watched: HashSet<String>,
    items: Vec<Item>,
    applets: Vec<Applet>,
    background: Vec<Hidden>,
    wishes: place::Wishes,
    /// where everything was when somebody began to look
    still: Option<HashMap<String, &'static str>>,
    open: Option<Open>,
    shelf: Shelf,
    said: String,
    dirty: Option<Instant>,
}

fn path(p: &str) -> Path<'static> { Path::new(p).unwrap_or_default().into_static() }
fn bus_name(n: &str) -> Option<BusName<'static>> { BusName::new(n).ok().map(|n| n.into_static()) }
fn v<T: RefArg + 'static>(t: T) -> Variant<Box<dyn RefArg>> { Variant(Box::new(t)) }

fn tell(line: &str) {
    let mut o = std::io::stdout().lock();
    if writeln!(o, "{line}").and_then(|_| o.flush()).is_err() {
        std::process::exit(0); // nobody listens any more
    }
}

/// Where the icons are written down, so that they are not lost when the service starts anew
fn list_file() -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty())?).join("floppaos-tray/items")) }

/// systemd: we are there
fn ready() {
    let Some(to) = std::env::var_os("NOTIFY_SOCKET") else { return };
    let to = to.to_string_lossy();
    let Ok(s) = std::os::unix::net::UnixDatagram::unbound() else { return };
    use std::os::linux::net::SocketAddrExt;
    let a = match to.strip_prefix('@') {
        Some(n) => std::os::unix::net::SocketAddr::from_abstract_name(n),
        None => std::os::unix::net::SocketAddr::from_pathname(&*to),
    };
    if let Ok(a) = a {
        let _ = s.send_to_addr(b"READY=1", &a);
    }
}

impl Core {
    // ---- talking

    fn send(&mut self, m: Message, then: Then) {
        match self.bus.send(m) {
            Ok(n) => drop(self.waits.insert(n, then)),
            Err(_) => then(self, Err(Default::default())),
        }
    }
    fn call(&mut self, to: &str, p: &str, iface: &str, what: &str, with: impl FnOnce(Message) -> Message, then: impl FnOnce(&mut Core, Result<&Message, Bad>) + 'static) {
        let Some(to) = bus_name(to) else { return };
        let Ok(mut m) = Message::new_method_call(to, path(p), iface, what) else { return };
        m.set_auto_start(false);
        self.send(with(m), Box::new(then));
    }
    fn ask_bus(&mut self, what: &str, with: impl FnOnce(Message) -> Message, then: impl FnOnce(&mut Core, Result<&Message, Bad>) + 'static) { self.call(BUS, "/org/freedesktop/DBus", BUS, what, with, then); }
    fn hear(&mut self, rule: String, on: bool) { self.ask_bus(if on { "AddMatch" } else { "RemoveMatch" }, |m| m.append1(rule), |_, _| {}); }
    fn touch(&mut self) { self.dirty.get_or_insert_with(Instant::now); }

    fn say(&mut self) {
        self.dirty = None;
        if !self.host {
            return;
        }
        let mut l: Vec<((u8, String, String), Value)> = vec![];
        let still = self.still.as_ref();
        let place = |key: &str, id: &str, s: Status| still.and_then(|m| m.get(key).copied()).unwrap_or_else(|| self.wishes.place(id, s));
        for i in self.items.iter().filter(|i| i.ready) {
            let (mut o, id) = (i.json(), i.id());
            o["place"] = json!(place(&i.key, &id, i.status));
            o["at"] = json!([i.service, i.path]);
            l.push((place::rank(&id, &i.shown.category, &i.shown.title), o));
        }
        for a in &self.applets {
            l.push((place::rank(&a.id, &a.category, &a.title), json!({"kind": "applet", "key": a.id, "id": a.id, "title": a.title, "place": place(&a.id, &a.id, a.status), "alarm": a.status == Status::Attention})));
        }
        // one that has an icon as well is not there twice
        for b in self.background.iter().filter(|b| !self.items.iter().any(|i| b.runs.contains(&i.flatpak))) {
            l.push((place::rank(&b.id, "ApplicationStatus", &b.name), json!({"kind": "background", "key": b.id, "id": b.id, "title": b.name, "icon": {"name": b.icon, "file": ""}, "tip": [b.name, b.says], "place": place(&b.id, &b.id, Status::Active)})));
        }
        l.sort_by(|a, b| a.0.cmp(&b.0));
        let new = json!({"type": "state", "items": l.into_iter().map(|i| i.1).collect::<Vec<_>>()}).to_string();
        if new != self.said {
            tell(&new);
            self.said = new;
        }
    }

    // ---- who has icons: the watcher

    fn lead(&mut self) {
        if std::mem::replace(&mut self.lead, true) {
            return;
        }
        // what was there before: from the file, and from the watcher that was there until now
        let mut before: Vec<String> = list_file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default().lines().map(String::from).collect();
        before.extend(self.items.iter().map(|i| i.key.clone()));
        before.into_iter().for_each(|k| self.register(k));
        self.shout("StatusNotifierHostRegistered", None);
    }

    /// Another program is the watcher: it is asked what is there
    fn follow(&mut self) {
        self.lead = false;
        if !self.host {
            return;
        }
        self.registered.clear();
        let own = format!("org.kde.StatusNotifierHost-{}", std::process::id());
        self.call(WATCHER, WATCHER_PATH, WATCHER, "RegisterStatusNotifierHost", |m| m.append1(own), |_, _| {});
        self.call(WATCHER, WATCHER_PATH, PROPS, "Get", |m| m.append2(WATCHER, "RegisteredStatusNotifierItems"), |c, r| if let Ok(m) = r {
            value::all(m).nth(0).list().iter().for_each(|k| c.appear(k.text()));
        });
    }

    fn shout(&mut self, what: &str, key: Option<&str>) {
        if let Ok(m) = Message::new_signal(WATCHER_PATH, WATCHER, what) {
            let _ = self.bus.send(match key { Some(k) => m.append1(k), None => m });
        }
    }

    fn write_down(&self) {
        let Some(f) = list_file() else { return };
        let _ = f.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(f, self.registered.join("\n"));
    }

    fn watch(&mut self, name: &str) {
        if self.watched.insert(name.into()) {
            self.hear(format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg0='{name}'"), true);
        }
    }
    fn unwatch(&mut self, name: &str) {
        let p = |k: &String| k.split('/').next() == Some(name);
        if !self.registered.iter().any(p) && !self.items.iter().any(|i| i.service == name) && self.watched.remove(name) {
            self.hear(format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg0='{name}'"), false);
        }
    }

    fn register(&mut self, key: String) {
        let Some((service, p)) = key.find('/').map(|n| (key[..n].to_string(), &key[n..])) else { return };
        if bus_name(&service).is_none() || Path::new(p).is_err() || self.registered.contains(&key) || self.registered.len() > 500 {
            return;
        }
        // first listen, then look: whoever ends in between is not missed
        self.watch(&service);
        let name = service.clone();
        self.ask_bus("GetNameOwner", |m| m.append1(name), move |c, r| {
            if r.is_err() {
                return c.unwatch(&service);
            }
            if !c.lead || c.registered.contains(&key) {
                return;
            }
            c.registered.push(key.clone());
            c.write_down();
            c.shout("StatusNotifierItemRegistered", Some(&key));
            c.appear(&key);
        });
    }

    fn owner_changed(&mut self, name: &str, new: &str) {
        if name == WATCHER {
            return match new { "" => self.lead = false, n if n == self.me => self.lead(), _ => self.follow() };
        }
        if name == HIDDEN_APPS {
            return self.ask_background();
        }
        if !new.is_empty() {
            let at: Vec<usize> = (0..self.items.len()).filter(|i| self.items[*i].service == name).collect();
            at.into_iter().for_each(|i| { self.items[i].owner = new.into(); self.later(i) });
            return;
        }
        let gone: Vec<String> = self.registered.extract_if(.., |k| k.split('/').next() == Some(name)).collect();
        if self.lead && !gone.is_empty() {
            self.write_down();
            gone.iter().for_each(|k| self.shout("StatusNotifierItemUnregistered", Some(k)));
        }
        self.items.iter().filter(|i| i.service == name).map(|i| i.key.clone()).collect::<Vec<_>>().iter().for_each(|k| self.leave(k));
        self.unwatch(name);
    }

    /// Somebody calls us
    fn asked(&mut self, m: &Message) -> Option<Message> {
        let (iface, what) = (m.interface().map(|i| i.to_string()).unwrap_or_default(), m.member().map(|w| w.to_string()).unwrap_or_default());
        let a = value::all(m);
        let unknown = || Some(m.error(&"org.freedesktop.DBus.Error.UnknownMethod".into(), c"No such thing"));
        if m.path().as_deref() != Some(WATCHER_PATH) {
            return unknown();
        }
        match (iface.as_str(), what.as_str()) {
            (WATCHER | "", "RegisterStatusNotifierItem") => {
                let said = a.nth(0).text();
                // only a path (Ayatana's library), or only a name (everybody else)
                let key = if said.starts_with('/') { format!("{}{said}", m.sender()?) } else { format!("{said}/StatusNotifierItem") };
                self.register(key);
                Some(m.method_return())
            }
            (WATCHER | "", "RegisterStatusNotifierHost") => {
                self.shout("StatusNotifierHostRegistered", None);
                Some(m.method_return())
            }
            (PROPS, "Get") => Some(match a.nth(1).text() {
                "RegisteredStatusNotifierItems" => m.method_return().append1(Variant(self.registered.clone())),
                // the taskbar comes a moment after the first apps
                "IsStatusNotifierHostRegistered" => m.method_return().append1(Variant(true)),
                "ProtocolVersion" => m.method_return().append1(Variant(0i32)),
                _ => m.error(&"org.freedesktop.DBus.Error.UnknownProperty".into(), c"No such property"),
            }),
            (PROPS, "GetAll") => {
                let all: PropMap = [("RegisteredStatusNotifierItems", v(self.registered.clone())), ("IsStatusNotifierHostRegistered", v(true)), ("ProtocolVersion", v(0i32))].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
                Some(m.method_return().append1(all))
            }
            ("org.freedesktop.DBus.Introspectable", "Introspect") => Some(m.method_return().append1(DESCRIBED)),
            _ => unknown(),
        }
    }

    // ---- the icons

    fn find(&self, key: &str) -> Option<usize> { self.items.iter().position(|i| i.key == key) }
    fn item_rule(i: &Item) -> String { format!("type='signal',sender='{}',path='{}',interface='{ITEM}'", i.service, i.path) }

    fn appear(&mut self, key: &str) {
        if !self.host || self.find(key).is_some() {
            return;
        }
        let Some(i) = Item::new(key).filter(|i| bus_name(&i.service).is_some() && Path::new(i.path.as_str()).is_ok()) else { return };
        let (service, key) = (i.service.clone(), i.key.clone());
        self.watch(&service);
        self.hear(Core::item_rule(&i), true);
        self.items.push(i);
        let k = key.clone();
        self.ask_bus("GetNameOwner", |m| m.append1(service.clone()), move |c, r| match r.map(|m| value::all(m).nth(0).text().to_string()) {
            Ok(owner) => if let Some(i) = c.find(&k) {
                c.items[i].owner = owner;
                c.refresh(i);
            },
            Err(_) => c.leave(&k),
        });
        self.ask_bus("GetConnectionUnixProcessID", |m| m.append1(service), move |c, r| if let (Ok(m), Some(i)) = (r, c.find(&key)) {
            let proc = format!("/proc/{}", value::all(m).nth(0).num());
            c.items[i].program = program(&proc);
            c.items[i].flatpak = std::fs::read_to_string(format!("{proc}/root/.flatpak-info")).ok().and_then(|t| Some(t.lines().find_map(|l| l.strip_prefix("instance-id="))?.trim().to_string())).unwrap_or_default();
            c.touch();
        });
    }

    fn leave(&mut self, key: &str) {
        let Some(n) = self.find(key) else { return };
        let i = self.items.remove(n);
        self.hear(Core::item_rule(&i), false);
        i.shown.free(&mut self.shelf);
        if self.open.as_ref().is_some_and(|o| o.key == key) {
            self.shut(false);
            tell(&json!({"type": "gone", "key": key}).to_string());
        }
        self.unwatch(&i.service);
        self.touch();
    }

    /// It has changed: ask it a moment later
    fn later(&mut self, n: usize) {
        let (i, now) = (&mut self.items[n], Instant::now());
        i.again.get_or_insert((now + CALM).max(i.asked.map_or(now, |t| t + APART)));
    }

    fn refresh(&mut self, n: usize) {
        let i = &mut self.items[n];
        (i.again, i.busy, i.asked) = (None, true, Some(Instant::now()));
        let (service, p, key) = (i.service.clone(), i.path.clone(), i.key.clone());
        self.call(&service, &p, PROPS, "GetAll", |m| m.append1(ITEM), move |c, r| {
            let Some(n) = c.find(&key) else { return };
            c.items[n].busy = false;
            match r {
                Ok(m) => {
                    let all = value::all(m);
                    c.items[n].take(all.nth(0), &mut c.shelf);
                    c.touch();
                }
                // some tell about their icon before it is there
                Err(_) if !c.items[n].ready && c.items[n].tries < 5 => {
                    c.items[n].tries += 1;
                    c.items[n].again = Some(Instant::now() + Duration::from_millis(300));
                }
                Err(_) => {}
            }
        });
    }

    fn heard(&mut self, m: &Message) {
        let (iface, what) = (m.interface().map(|i| i.to_string()).unwrap_or_default(), m.member().map(|i| i.to_string()).unwrap_or_default());
        let (from, p) = (m.sender().map(|s| s.to_string()).unwrap_or_default(), m.path().map(|p| p.to_string()).unwrap_or_default());
        match (iface.as_str(), what.as_str()) {
            (BUS, "NameOwnerChanged") if from == BUS => {
                let a = value::all(m);
                self.owner_changed(a.nth(0).text(), a.nth(2).text());
            }
            (ITEM, _) => {
                let Some(n) = self.items.iter().position(|i| i.owner == from && i.path == p) else { return };
                if what == "NewStatus" && self.items[n].ready {
                    self.items[n].status = Status::from(value::all(m).nth(0).text());
                    self.touch();
                }
                self.later(n);
            }
            (WATCHER, "StatusNotifierItemRegistered") if from != self.me && !self.lead => self.appear(value::all(m).nth(0).text()),
            (WATCHER, "StatusNotifierItemUnregistered") if from != self.me && !self.lead => self.leave(value::all(m).nth(0).text()),
            (MENU, "LayoutUpdated" | "ItemsPropertiesUpdated") => if let Some(o) = self.open.as_mut().filter(|o| o.path == p) {
                o.again.get_or_insert(Instant::now() + CALM);
            },
            (PROPS, "PropertiesChanged") if p == "/org/freedesktop/background/monitor" => self.ask_background(),
            _ => {}
        }
    }

    // ---- menus

    fn talk(&mut self, n: usize, iface: &str, what: &str, with: impl FnOnce(Message) -> Message, then: impl FnOnce(&mut Core, Result<&Message, Bad>) + 'static) {
        let (service, p) = (self.items[n].service.clone(), if iface == MENU { self.items[n].shown.menu.clone() } else { self.items[n].path.clone() });
        self.call(&service, &p, iface, what, with, then);
    }

    /// With this the app may bring its window to the front
    fn allow(&mut self, n: usize, token: &str) {
        if !token.is_empty() {
            self.talk(n, ITEM, "ProvideXdgActivationToken", |m| m.append1(token), |_, _| {});
        }
    }

    fn event(&mut self, n: usize, id: i32, what: &str) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as u32);
        self.talk(n, MENU, "Event", |m| m.append3(id, what, Variant(0i32)).append1(t), |_, _| {});
    }

    fn menu(&mut self, n: usize, x: i32, y: i32) {
        self.shut(true);
        let (key, p) = (self.items[n].key.clone(), self.items[n].shown.menu.clone());
        if Path::new(p.as_str()).is_err() || p.is_empty() {
            // it draws its own
            return self.talk(n, ITEM, "ContextMenu", |m| m.append2(x, y), |_, _| {});
        }
        self.hear(Core::menu_rule(&self.items[n].service, &p), true);
        self.open = Some(Open { key: key.clone(), path: p, kept: vec![], again: None });
        // it may want to fill it first; whether it understands that does not matter
        self.talk(n, MENU, "AboutToShow", |m| m.append1(0i32), move |c, _| c.layout(&key, 0));
        self.event(n, 0, "opened");
    }
    fn menu_rule(service: &str, p: &str) -> String { format!("type='signal',sender='{service}',path='{p}',interface='{MENU}'") }

    fn layout(&mut self, key: &str, id: i32) {
        let (Some(n), true) = (self.find(key), self.open.as_ref().is_some_and(|o| o.key == key)) else { return };
        let key = key.to_string();
        self.talk(n, MENU, "GetLayout", |m| m.append3(id, -1i32, Vec::<&str>::new()), move |c, r| {
            let (Some(n), true) = (c.find(&key), c.open.as_ref().is_some_and(|o| o.key == key)) else { return };
            let all = r.map_or(V::Nothing, value::all);
            let mut kept = vec![];
            let folder = c.items[n].shown.folder.clone();
            let l = menu::entries(all.nth(1), &folder, &mut c.shelf, &mut kept);
            if let Some(o) = &mut c.open {
                o.kept.append(&mut kept);
            }
            tell(&if id == 0 { json!({"type": "menu", "key": key, "entries": l}) } else { json!({"type": "below", "key": key, "id": id, "entries": l}) }.to_string());
        });
    }

    fn shut(&mut self, say: bool) {
        let Some(o) = self.open.take() else { return };
        o.kept.into_iter().for_each(|i| i.free(&mut self.shelf));
        if let Some(n) = self.find(&o.key) {
            if say {
                self.event(n, 0, "closed");
            }
            let rule = Core::menu_rule(&self.items[n].service, &o.path);
            self.hear(rule, false);
        }
    }

    // ---- apps without an icon and without a window

    fn ask_background(&mut self) {
        self.call(HIDDEN_APPS, "/org/freedesktop/background/monitor", PROPS, "Get", |m| m.append2(HIDDEN_APPS, "BackgroundApps"), |c, r| {
            let all = r.map_or(V::Nothing, value::all);
            let mut l: Vec<Hidden> = vec![];
            for a in all.nth(0).list() {
                let (id, run) = (text::line(a.at("app_id").text()), a.at("instance").text().to_string());
                if let Some(h) = l.iter_mut().find(|h| h.id == id) {
                    h.runs.push(run);
                } else if !id.is_empty() && !id.contains('/') {
                    let (name, icon) = desktop_file(&id);
                    l.push(Hidden { name, icon, says: text::line(a.at("message").text()), runs: vec![run], id });
                }
            }
            c.background = l;
            c.touch();
        });
    }

    fn quit(&mut self, id: &str) {
        let Some(b) = self.background.iter().find(|b| b.id == id) else { return };
        let (p, runs) = (format!("/{}", id.replace('.', "/").replace('-', "_")), b.runs.clone());
        // kindly first
        self.call(id, &p, "org.freedesktop.Application", "ActivateAction", |m| m.append3("quit", Vec::<Variant<Box<dyn RefArg>>>::new(), PropMap::new()), move |_, r| if r.is_err() {
            for run in runs {
                if let Ok(mut c) = std::process::Command::new("flatpak").args(["kill", &run]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() {
                    let _ = c.wait();
                }
            }
        });
    }

    // ---- what somebody wants

    fn order(&mut self, line: &[u8]) {
        let Ok(Value::Array(a)) = serde_json::from_slice(line) else { return };
        let text = |n: usize| a.get(n).and_then(Value::as_str).unwrap_or("");
        let num = |n: usize| a.get(n).and_then(Value::as_f64).unwrap_or(0.0) as i32;
        match text(0) {
            "applets" => {
                self.applets = a.get(1).and_then(Value::as_array).into_iter().flatten().filter_map(|x| {
                    let t = |k: &str| x[k].as_str().unwrap_or("").to_string();
                    Some(Applet { id: Some(t("id")).filter(|i| !i.is_empty())?, title: t("title"), category: t("category"), status: Status::from(&t("status")) })
                }).collect();
                return self.touch();
            }
            "set" => {
                self.wishes = place::Wishes::from(a.get(1).unwrap_or(&Value::Null));
                return self.say();
            }
            "open" if self.still.is_none() => {
                let l = self.items.iter().map(|i| (i.key.clone(), i.id(), i.status)).chain(self.applets.iter().map(|a| (a.id.clone(), a.id.clone(), a.status)));
                self.still = Some(l.map(|(k, id, s)| (k, self.wishes.place(&id, s))).collect());
                return;
            }
            "close" => {
                self.still = None;
                return self.say();
            }
            "quit" => return self.quit(text(1)),
            _ => {}
        }
        // everything else is about one icon
        let Some(n) = self.find(text(1)) else { return };
        match text(0) {
            "activate" => {
                self.allow(n, text(4));
                let (x, y, key) = (num(2), num(3), text(1).to_string());
                if self.items[n].shown.is_menu {
                    return self.menu(n, x, y);
                }
                // some only have a menu and do not say so
                self.talk(n, ITEM, "Activate", |m| m.append2(x, y), move |c, r| if let (Err(_), Some(n)) = (r, c.find(&key)) { c.menu(n, x, y) });
            }
            "second" => {
                self.allow(n, text(4));
                self.talk(n, ITEM, "SecondaryActivate", |m| m.append2(num(2), num(3)), |_, _| {});
            }
            "scroll" if num(2) != 0 => self.talk(n, ITEM, "Scroll", |m| m.append2(num(2), if text(3) == "horizontal" { "horizontal" } else { "vertical" }), |_, _| {}),
            "menu" => {
                self.allow(n, text(4));
                self.menu(n, num(2), num(3));
            }
            "below" => {
                let (id, key) = (num(2), text(1).to_string());
                self.event(n, id, "opened");
                self.talk(n, MENU, "AboutToShow", |m| m.append1(id), move |c, r| if r.is_ok_and(|m| value::all(m).nth(0).yes()) { c.layout(&key, id) });
            }
            "pick" => {
                self.allow(n, text(3));
                self.event(n, num(2), "clicked");
            }
            "shut" if self.open.as_ref().is_some_and(|o| o.key == text(1)) => self.shut(true),
            _ => {}
        }
    }

    /// Everything that has its time, and how long there is nothing to do then
    fn due(&mut self) -> i32 {
        let now = Instant::now();
        for n in 0..self.items.len() {
            if !self.items[n].busy && self.items[n].again.is_some_and(|t| now >= t) {
                self.refresh(n);
            }
        }
        if let Some(key) = self.open.as_mut().and_then(|o| o.again.take_if(|t| now >= *t).map(|_| o.key.clone())) {
            self.layout(&key, 0);
        }
        if self.dirty.is_some_and(|d| now >= d + CALM) {
            self.say();
        }
        let next = self.items.iter().filter(|i| !i.busy).filter_map(|i| i.again).chain(self.dirty.map(|d| d + CALM)).chain(self.open.as_ref().and_then(|o| o.again));
        next.min().map_or(-1, |t| t.saturating_duration_since(now).as_millis() as i32 + 1)
    }

    fn read_bus(&mut self) {
        if self.bus.read_write(Some(Duration::ZERO)).is_err() {
            std::process::exit(3); // no D-Bus any more; whoever started us does it again
        }
        while let Some(mut m) = self.bus.pop_message() {
            match m.msg_type() {
                MessageType::Signal => self.heard(&m),
                MessageType::MethodCall => if let Some(answer) = self.asked(&m) {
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

/// What a program is called: Electron's are all "electron", their name is the folder that they are in
fn program(proc: &str) -> String {
    // it is called "obs" inside
    if std::fs::read_link(format!("{proc}/exe")).is_ok_and(|p| p.starts_with("/opt/floppa-studio")) {
        return "floppa-studio".into();
    }
    let line = std::fs::read(format!("{proc}/cmdline")).unwrap_or_default();
    let packed = line.split(|b| *b == 0).filter_map(|a| std::str::from_utf8(a).ok()).find(|a| a.ends_with(".asar"));
    let folder = packed.and_then(|a| std::path::Path::new(a).parent()?.file_name()?.to_str().map(String::from));
    folder.unwrap_or_else(|| std::fs::read_to_string(format!("{proc}/comm")).unwrap_or_default().trim().to_string())
}

/// Name and icon of an app
fn desktop_file(id: &str) -> (String, String) {
    let home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")));
    let dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/var/lib/flatpak/exports/share:/usr/local/share:/usr/share".into());
    let t = home.into_iter().chain(dirs.split(':').map(PathBuf::from)).find_map(|d| std::fs::read_to_string(d.join(format!("applications/{id}.desktop"))).ok()).unwrap_or_default();
    let main = t.split("\n[").next().unwrap_or("");
    let get = |k: &str| main.lines().find_map(|l| l.strip_prefix(k)).map(text::line).filter(|t| !t.is_empty());
    (get("Name=").unwrap_or_else(|| id.into()), get("Icon=").unwrap_or_default())
}

fn main() {
    let Ok(mut bus) = Channel::get_private(BusType::Session) else {
        eprintln!("tray: no D-Bus");
        std::process::exit(3);
    };
    bus.set_watch_enabled(true);
    let fd = bus.watch().fd;
    let host = std::env::args().nth(1).as_deref() != Some("--watcher");
    let me = bus.unique_name().unwrap_or_default().to_string();
    let mut c = Core {
        bus, waits: HashMap::new(), me, host, lead: false, registered: vec![], watched: HashSet::new(), items: vec![], applets: vec![], background: vec![], wishes: Default::default(), still: None, open: None, shelf: Shelf::new(),
        said: String::new(), dirty: None,
    };
    c.hear(format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg0='{WATCHER}'"), true);
    if host {
        c.hear(format!("type='signal',interface='{WATCHER}',path='{WATCHER_PATH}'"), true);
        c.hear(format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg0='{HIDDEN_APPS}'"), true);
        c.hear(format!("type='signal',sender='{HIDDEN_APPS}',interface='{PROPS}',arg0='{HIDDEN_APPS}'"), true);
        let own = format!("org.kde.StatusNotifierHost-{}", std::process::id());
        c.ask_bus("RequestName", |m| m.append2(own, 4u32), |_, _| {});
        c.ask_background();
        c.touch();
    }
    // the service takes the name from a tray that had to help out. Whoever does not get it stands in line and is there when the other one ends
    c.ask_bus("RequestName", |m| m.append2(WATCHER, if host { 1u32 } else { 2 }), |c, r| {
        match r.map(|m| value::all(m).nth(0).num()) {
            Ok(1 | 4) => c.lead(),
            Ok(_) => c.follow(),
            Err((_, why)) => eprintln!("tray: {why}"),
        }
        ready();
    });
    let mut rest: Vec<u8> = vec![];
    loop {
        c.read_bus();
        let wait = c.due();
        c.bus.flush();
        let mut p = [fd, if host { 0 } else { -1 }].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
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
            _ => break, // the taskbar is gone
        }
    }
    c.shut(true);
    c.bus.flush();
}
