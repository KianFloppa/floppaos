// SPDX-License-Identifier: GPL-3.0-or-later
//! What happens with a message from the moment an app sends it until it is gone.

use crate::apps::{self, Apps};
use crate::bus::*;
use crate::clock;
use crate::config::{self, Settings, Watched};
use crate::job::{self, Job, State};
use crate::note::{self, CRITICAL, NORMAL, Note};
use crate::panel::Panels;
use crate::picture::{self, Raw};
use crate::text::{self, line};
use crate::value::V;
use dbus::arg::{ArgType, Iter, PropMap, RefArg, Variant};
use dbus::channel::{BusType, Channel};
use dbus::message::MessageType;
use dbus::{Message, Path};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const DBUS: &str = "org.freedesktop.DBus";
const PROPS: &str = "org.freedesktop.DBus.Properties";
/// Goes up when the lines to the taskbar change: after an update the taskbar starts this program anew when it is still the old one
const VERSION: u32 = 1;
/// More than this is kept of nobody
const MOST: usize = 500;
/// How many outlive a restart of this program
const SAVED: usize = 200;
/// Until a message that is not on the screen counts as over
const AWAY: u64 = 60_000;
const LONGEST: u64 = 120_000;

const EXPIRED: u32 = 1;
const DISMISSED: u32 = 2;
const REVOKED: u32 = 3;

/// An app that does not want messages right now (a video call, a presentation)
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Silence {
    cookie: u32,
    owner: String,
    name: String,
    reason: String,
}

/// What is kept in memory for the next one, should this program end
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    notes: Vec<Note>,
    silences: Vec<Silence>,
    next: u32,
    next_portal: u32,
    next_job: u32,
}

type Any = Variant<Box<dyn RefArg>>;

struct Core {
    bus: Channel,
    /// messages for everybody from the system's side; only when it is switched on in plasmashellrc
    system: Option<Channel>,
    panels: Panels,
    own: HashSet<String>,
    notes: Vec<Note>,
    apps: Apps,
    set: Settings,
    file: Watched,
    silences: Vec<Silence>,
    watchers: HashSet<String>,
    listens: HashSet<String>,
    /// for the actions of sandboxed apps: what they want to have back
    targets: HashMap<String, HashMap<String, Any>>,
    next: u32,
    next_portal: u32,
    next_job: u32,
    next_cookie: u32,
    open: bool,
    fullscreen: bool,
    mirrored: bool,
    dnd: bool,
    last: Option<(Instant, String)>,
    registered: HashSet<String>,
    changed: bool,
    save: bool,
    said_at: Instant,
    trimmed: Instant,
    said: [String; 2],
    order: String,
    seen: HashMap<String, String>,
}

fn path(p: &str) -> Path<'static> { Path::new(p).unwrap_or_default().into_static() }
fn any<T: RefArg + 'static>(t: T) -> Any { Variant(Box::new(t)) }

/// A program that does its work next to this one
fn aside(mut c: Command) {
    std::thread::spawn(move || {
        if let Err(e) = c.stdin(Stdio::null()).stdout(Stdio::null()).status() {
            eprintln!("notifications: {}: {e}", c.get_program().to_string_lossy());
        }
    });
}
fn myself(a: &[&str]) {
    let mut c = Command::new("/proc/self/exe");
    c.args(a);
    aside(c);
}

fn bad(m: &Message, name: &str, words: &str) -> Message { m.error(&name.into(), &std::ffi::CString::new(words).unwrap_or_default()) }

impl Core {
    // ---- talking

    fn send(&self, m: Message) { let _ = self.bus.send(m); }
    fn tell(&self, p: &str, iface: &str, name: &str, with: impl FnOnce(Message) -> Message) {
        if let Ok(m) = Message::new_signal(p, iface, name) {
            self.send(with(m));
        }
    }
    fn ask(&self, name: &str, with: impl FnOnce(Message) -> Message) -> Option<Message> {
        let m = Message::new_method_call(DBUS, "/org/freedesktop/DBus", DBUS, name).ok()?;
        self.bus.send_with_reply_and_block(with(m), Duration::from_secs(2)).ok()
    }
    fn pid(&self, owner: &str) -> Option<u32> { self.ask("GetConnectionUnixProcessID", |m| m.append1(owner))?.get1() }
    fn there(&self, owner: &str) -> bool { self.ask("NameHasOwner", |m| m.append1(owner)).and_then(|m| m.get1()).unwrap_or(true) }

    /// Hears when an app ends, but only of those that it matters for: everything else would wake us for nothing
    fn listen(&mut self) {
        let mut want: HashSet<String> = self.watchers.iter().cloned().chain(self.silences.iter().map(|s| s.owner.clone())).collect();
        want.extend(self.notes.iter().filter(|n| n.portal.is_none() && (n.acts() || n.runs())).map(|n| n.owner.clone()));
        want.remove("");
        if want == self.listens {
            return;
        }
        let rule = |o: &str| format!("type='signal',sender='{DBUS}',member='NameOwnerChanged',arg0='{o}'");
        let fresh: Vec<String> = want.difference(&self.listens).cloned().collect();
        for o in self.listens.difference(&want) {
            self.ask("RemoveMatch", |m| m.append1(rule(o)));
        }
        for o in &fresh {
            self.ask("AddMatch", |m| m.append1(rule(o)));
        }
        self.listens = want;
        // it may have ended before we listened
        for o in fresh.into_iter().filter(|o| !self.there(o)).collect::<Vec<_>>() {
            self.gone(&o);
        }
    }

    fn gone(&mut self, owner: &str) {
        self.watchers.remove(owner);
        self.silences.retain(|s| s.owner != owner);
        let mut ended = vec![];
        for n in self.notes.iter_mut().filter(|n| n.owner == owner && n.portal.is_none()) {
            if n.runs() {
                ended.push(n.key.clone());
            } else if n.acts() {
                n.set_actions(&[]); // nobody would hear it any more
            }
        }
        for k in ended {
            self.job_ends(&k, job::OWNER_GONE, "The app was closed or stopped working.");
        }
        self.touch(true);
    }

    fn touch(&mut self, save: bool) {
        self.changed = true;
        self.save |= save;
    }

    fn at(&mut self, key: &str) -> Option<&mut Note> { self.notes.iter_mut().find(|n| n.key == key) }

    // ---- messages from apps

    /// What an app says about its message. "before" is the one that it takes the place of
    fn note(&mut self, i: &mut Iter, owner: &str) -> Option<(Note, u32)> {
        fn next<'a, T: dbus::arg::Arg + dbus::arg::Get<'a>>(i: &mut Iter<'a>) -> Option<T> { let v = i.get(); i.next(); v }
        let app: String = next(i)?;
        let replaces: u32 = next(i)?;
        let icon: String = next(i)?;
        let title: String = next(i)?;
        let body: String = next(i)?;
        let actions = V::read(i);
        i.next();
        let mut h: HashMap<String, V> = HashMap::new();
        let mut image = [None, None, None];
        let id = if replaces > 0 { replaces } else { self.next };
        let name = format!("{id}-{}", clock::now() % 1_000_000);
        let mut hints = i.recurse(ArgType::Array)?;
        while let Some(mut e) = hints.recurse(ArgType::DictEntry) {
            let k: String = next(&mut e).unwrap_or_default();
            match ["image-data", "image_data", "icon_data"].iter().position(|n| *n == k) {
                Some(at) => image[at] = e.recurse(ArgType::Variant).and_then(|mut v| raw(&mut v, |r| picture::write(&r, &name))),
                None if h.len() < 100 => drop(h.insert(k, V::read(&mut e))),
                None => {}
            }
            hints.next();
        }
        i.next();
        let timeout: i32 = i.get()?;
        let h = V::Map(h);
        let word = |k: &str, most: usize| line(h.at(k).text(), most);

        let mut n = Note { key: format!("n{id}"), id, owner: owner.into(), app: line(&app, 100), title: line(&title, 300), body: text::body(&body), timeout: timeout.max(-1), urgency: NORMAL, created: clock::now(), quiet: self.dnd, ..Default::default() };
        n.rc = word("x-kde-appname", 100);
        n.who(h.at("desktop-entry").text(), &mut self.apps);
        // a phone's message comes from KDE Connect, but it is another app's
        if let Some(a) = Some(word("x-kde-display-appname", 100)).filter(|a| !a.is_empty()) {
            n.app = a;
        }
        n.origin = word("x-kde-origin-name", 100);
        n.event = word("x-kde-eventId", 100);
        if let Some(u) = h.at("urgency").number().filter(|u| (0..=2).contains(u)) {
            n.urgency = u as u8;
        }
        if n.urgency == CRITICAL {
            n.timeout = 0;
        }
        (n.resident, n.transient, n.feedback) = (h.at("resident").yes(), h.at("transient").yes(), h.at("x-kde-user-action-feedback").yes());
        n.read = n.feedback;
        n.urls = h.at("x-kde-urls").list().iter().filter_map(|u| text::link(if u.text().starts_with('/') { text::url(u.text()) } else { u.text().into() }.as_str())).take(20).collect();
        n.reply_hint = word("x-kde-reply-placeholder-text", 80);
        n.reply_button = word("x-kde-reply-submit-button-text", 40);
        if !h.at("suppress-sound").yes() {
            n.sound = (word("sound-name", 200), text::local(h.at("sound-file").text()).filter(|f| picture::fits(f)).unwrap_or_default());
        }
        n.set_actions(&actions.list().iter().map(|a| a.text().to_string()).collect::<Vec<_>>());
        let mut data = image.into_iter().flatten();
        n.image = data.next().unwrap_or_default();
        data.for_each(|d| picture::drop(&d));
        if n.image.is_empty() {
            n.image = ["image-path", "image_path"].iter().map(|k| h.at(k).text()).find(|t| !t.is_empty()).map(|p| shown(p, &name)).unwrap_or_default();
        }
        // next to a picture this is the app's own icon, without one it is what the message is about
        let icon = shown(&icon, &format!("{name}a"));
        if n.image.starts_with('/') && !icon.is_empty() { n.icon = icon } else if n.image.is_empty() { n.image = icon }

        if (n.entry.is_empty() || n.app.is_empty())
            && let Some(pid) = self.pid(owner)
        {
            if n.entry.is_empty()
                && let Some(e) = apps::of_process(pid)
            {
                n.who(&e, &mut self.apps);
            }
            if n.app.is_empty() {
                n.app = line(&apps::process(pid), 100);
            }
        }
        n.app = apps::own_name(&n.app).into();
        n.icon = if n.icon.starts_with('/') { text::url(&n.icon) } else { apps::own_icon(&n.icon).into() };
        n.image = apps::own_icon(&n.image).into();
        Some((n, replaces))
    }

    fn notify(&mut self, m: &Message, owner: &str) -> Message {
        self.settings();
        let Some((n, replaces)) = self.note(&mut m.iter_init(), owner) else { return bad(m, "org.freedesktop.DBus.Error.InvalidArgs", "This is not a message") };
        // some apps send the same one again and again
        let same = format!("{:?}", (&n.app, &n.title, &n.body, &n.entry, &n.event, &n.actions, &n.urls, if n.image.starts_with('/') { "" } else { &n.image }));
        if self.last.as_ref().is_some_and(|(t, s)| *s == same && t.elapsed() < Duration::from_secs(1)) {
            self.picture_goes(&n);
            return bad(m, "org.freedesktop.Notifications.Error.ExcessNotificationGeneration", "Created too many similar notifications in quick succession");
        }
        self.last = Some((Instant::now(), same));
        let id = n.id;
        if replaces == 0 {
            self.next = if self.next >= 0x7fff_ffff { 1 } else { self.next + 1 };
        }
        for w in &self.watchers {
            if let (Ok(c), (Some(a), Some(_), Some(i), Some(t), Some(b))) = (Message::new_method_call(w.as_str(), "/NotificationWatcher", "org.kde.NotificationWatcher", "Notify"), m.get5::<String, u32, String, String, String>()) {
                let mut rest = m.iter_init();
                for _ in 0..5 {
                    rest.next();
                }
                let actions: Vec<String> = rest.get().unwrap_or_default();
                rest.next();
                let hints: PropMap = rest.get().unwrap_or_default();
                let mut c = c.append3(id, a, replaces).append3(i, t, b).append3(actions, hints, n.timeout);
                c.set_no_reply(true);
                self.send(c);
            }
        }
        self.add(n);
        m.method_return().append1(id)
    }

    /// Into the list, or in the place of the one with the same key
    fn add(&mut self, mut n: Note) {
        let key = n.key.clone();
        if let Some(i) = self.notes.iter().position(|o| o.key == n.key) {
            let o = &self.notes[i];
            // the same message with new words: nothing starts again
            (n.created, n.updated, n.expired, n.hidden, n.read, n.on_screen, n.held) = (o.created, clock::now(), o.expired, o.hidden, o.read, o.on_screen, o.held);
            let old = std::mem::replace(&mut self.notes[i], n);
            self.picture_goes(&old);
        } else {
            if self.notes.len() >= MOST {
                let old = self.notes.iter().position(|n| !n.runs()).unwrap_or(0);
                let old = self.notes.remove(old);
                self.picture_goes(&old);
                self.targets.remove(&old.key);
            }
            self.notes.push(n);
        }
        // the whole list is written a little later; until then this line is what would be left of it
        if let Some(t) = self.at(&key).and_then(|n| serde_json::to_string(n).ok()) {
            use std::io::Write;
            let _ = std::fs::OpenOptions::new().append(true).create(true).open(picture::dir().join("fresh")).and_then(|mut f| f.write_all(format!("{t}\n").as_bytes()));
        }
        self.touch(true);
        self.listen();
    }

    fn picture_goes(&self, n: &Note) {
        for p in [&n.image, &text::local(&n.icon).unwrap_or_default()] {
            if !self.notes.iter().any(|o| o.image == *p) {
                picture::drop(p);
            }
        }
    }

    fn remove(&mut self, key: &str) {
        if let Some(i) = self.notes.iter().position(|n| n.key == key) {
            let n = self.notes.remove(i);
            self.picture_goes(&n);
            self.targets.remove(key);
            self.touch(true);
        }
    }

    fn closed(&self, id: u32, why: u32) { self.tell(NOTES_PATH, NOTES, "NotificationClosed", |m| m.append2(id, why)); }

    /// Somebody closed it: the user, or the app
    fn close(&mut self, key: &str, why: u32) {
        let Some(n) = self.at(key) else { return };
        if !n.closable() {
            return;
        }
        let id = key.starts_with('n').then_some(n.id);
        self.remove(key);
        if let Some(id) = id {
            self.closed(id, why);
        }
    }

    /// Its time is over. It stays in the list of all, unless it is of a kind that nobody needs later
    fn expire(&mut self, key: &str, by_popup: bool) {
        let stay = self.set.jobs_stay;
        let Some(n) = self.at(key) else { return };
        (n.ends, n.on_screen, n.held) = (None, false, false);
        if n.job.is_some() {
            if n.runs() { n.hidden = !stay } else { n.expired = true }
            return self.touch(true);
        }
        if n.key == "own" {
            return self.remove(key);
        }
        // one with buttons can still be used in the list
        if by_popup && (n.resident || n.acts() && !n.transient) {
            n.expired = true;
            return self.touch(true);
        }
        n.expired = true;
        n.set_actions(&[]);
        let (id, app, transient) = (n.id, key.starts_with('n'), n.transient);
        if app {
            self.closed(id, EXPIRED);
        }
        if transient {
            return self.remove(key);
        }
        self.touch(true);
    }

    fn act(&mut self, key: &str, action: &str, token: &str) {
        let Some(n) = self.at(key) else { return };
        let (id, resident, portal) = (n.id, n.resident, n.portal.clone());
        if key == "own" {
            self.remove(key);
            return self.panels.say(r#"{"type":"show"}"#);
        }
        if !match action { "default" => n.default.is_some(), "settings" => n.settings.is_some(), a => n.actions.iter().any(|(k, _)| k == a) } {
            return;
        }
        if let Some((app, name)) = portal {
            self.act_portal(key, &app, &name, action, token, None);
        } else {
            if !token.is_empty() {
                self.tell(NOTES_PATH, NOTES, "ActivationToken", |m| m.append2(id, token));
            }
            self.tell(NOTES_PATH, NOTES, "ActionInvoked", |m| m.append2(id, action));
        }
        // used: the app shows the rest itself
        if !resident && action != "settings" {
            self.close(key, REVOKED);
        }
    }

    fn reply(&mut self, key: &str, words: &str) {
        let Some(n) = self.at(key).filter(|n| n.reply.is_some()) else { return };
        let (id, resident, owner, portal) = (n.id, n.resident, n.owner.clone(), n.portal.clone());
        if let Some((app, name)) = portal {
            self.act_portal(key, &app, &name, "inline-reply", "", Some(words));
        } else if let Ok(mut m) = Message::new_signal(NOTES_PATH, NOTES, "NotificationReplied") {
            // only for the app that asked
            m.set_destination(dbus::strings::BusName::new(owner).ok());
            self.send(m.append2(id, words));
        }
        if !resident {
            self.close(key, REVOKED);
        }
    }

    // ---- sandboxed apps

    fn add_portal(&mut self, m: &Message) -> Option<Message> {
        let mut i = m.iter_init();
        let app: String = i.get()?;
        i.next();
        let name: String = i.get()?;
        i.next();
        let raw: PropMap = i.get()?;
        let p = V::read(&mut i.clone());
        if name.is_empty() {
            return Some(m.method_return());
        }
        self.settings();
        let old = self.notes.iter().find(|n| n.portal.as_ref().is_some_and(|(a, n)| *a == app && *n == name)).map(|n| n.id);
        let id = old.unwrap_or(self.next_portal);
        if old.is_none() {
            self.next_portal = if self.next_portal == u32::MAX { 0x8000_0001 } else { self.next_portal + 1 };
        }
        let mut n = Note { key: format!("p{id}"), id, title: line(p.at("title").text(), 300), timeout: -1, created: clock::now(), quiet: self.dnd, portal: Some((app.clone(), name)), ..Default::default() };
        // "body" is plain text here
        n.body = if p.has("markup-body") { text::body(p.at("markup-body").text()) } else { text::body(&text::escape(p.at("body").text())) };
        n.who(&app, &mut self.apps);
        n.urgency = match p.at("priority").text() { "low" => note::LOW, "urgent" => CRITICAL, _ => NORMAL };
        if n.urgency == CRITICAL {
            n.timeout = 0;
        }
        n.image = match p.at("icon") {
            V::Text(t) => t.clone(),
            // ("themed", [names]) or ("bytes", the file)
            V::List(l) if l.first().map(V::text) == Some("themed") => l.get(1).and_then(|l| l.list().first()).map(|t| t.text().to_string()).unwrap_or_default(),
            V::List(l) if l.first().map(V::text) == Some("bytes") => bytes(&i).filter(|b| b.len() < 4 << 20).and_then(|b| {
                let to = picture::dir().join(format!("p{id}-{}.img", clock::now() % 1_000_000));
                std::fs::write(&to, b).ok().map(|_| to.to_string_lossy().into_owned())
            }).unwrap_or_default(),
            _ => String::new(),
        };
        let mut back: HashMap<String, Any> = HashMap::new();
        if p.has("default-action") {
            n.default = Some(String::new());
            back.insert("default".into(), any(p.at("default-action").text().to_string()));
            if let Some(t) = raw.get("default-action-target") {
                back.insert("default target".into(), Variant(t.0.box_clone()));
            }
        }
        let mut kinds = buttons(&i);
        for (at, b) in p.at("buttons").list().iter().take(12).enumerate() {
            let (action, words) = (b.at("action").text(), line(b.at("label").text(), 80));
            if b.at("purpose").text() == "im.reply-with-text" && n.reply.is_none() {
                n.reply = Some(words);
                back.insert("inline-reply".into(), any(action.to_string()));
                continue;
            }
            n.actions.push((action.into(), words));
            if let Some(t) = kinds.get_mut(at).and_then(|b| b.remove("target")) {
                back.insert(format!("{action} target"), t);
            }
        }
        if n.app.is_empty() {
            n.app = app;
        }
        let key = n.key.clone();
        if old.is_some() && p.at("display-hint").list().iter().any(|h| h.text() == "show-as-new") {
            self.remove(&key);
        }
        self.add(n);
        self.targets.insert(key, back);
        Some(m.method_return())
    }

    fn act_portal(&mut self, key: &str, app: &str, name: &str, action: &str, token: &str, answer: Option<&str>) {
        let t = self.targets.get(key);
        let real = t.and_then(|t| t.get(action)).and_then(|a| a.0.as_str().map(String::from)).unwrap_or_else(|| action.into());
        let mut give: Vec<Any> = t.and_then(|t| t.get(&format!("{action} target"))).map(|v| Variant(v.0.box_clone())).into_iter().collect();
        let mut platform = PropMap::new();
        if !token.is_empty() {
            platform.insert("activation-token".into(), any(token.to_string()));
        }
        if let Some(a) = real.strip_prefix("app.") {
            give.extend(answer.map(|w| any(w.to_string())));
            let p = format!("/{}", app.replace('.', "/").replace('-', "_"));
            if let Ok(m) = Message::new_method_call(app, p, "org.freedesktop.Application", "ActivateAction") {
                let mut m = m.append3(a, give, platform);
                m.set_no_reply(true);
                self.send(m);
            }
        } else {
            give.push(any(platform));
            give.extend(answer.map(|w| any(w.to_string())));
            self.tell(PORTAL_PATH, PORTAL, "ActionInvoked", |m| m.append3(app, name, real).append1(give));
        }
    }

    // ---- jobs

    fn view(&mut self, m: &Message, owner: &str) -> Option<Message> {
        self.settings();
        let mut i = m.iter_init();
        let first: String = i.get()?;
        i.next();
        let (mut n, mut j) = (Note::default(), Job::default());
        let can: i32;
        let mut hints = V::Nothing;
        if i.arg_type() == ArgType::String {
            // the old way: a name and an icon
            let icon: String = i.get()?;
            i.next();
            can = i.get()?;
            match self.apps.find(&first).or_else(|| self.apps.find(&format!("org.kde.{first}"))) {
                Some(a) => (n.entry, n.app, n.icon) = (a.entry, a.name, a.icon),
                None => (n.app, n.icon) = (line(&first, 100), icon),
            }
        } else {
            can = i.get()?;
            i.next();
            hints = V::read(&mut i);
            (n.app, n.icon) = (line(hints.at("application-display-name").text(), 100), hints.at("application-icon-name").text().into());
            n.entry = first;
            if let Some(a) = self.apps.find(&n.entry) {
                n.entry = a.entry;
                if n.app.is_empty() { n.app = a.name }
                if n.icon.is_empty() { n.icon = a.icon }
            }
        }
        if n.app.is_empty() {
            n.app = self.pid(owner).map(|p| line(&apps::process(p), 100)).unwrap_or_default();
        }
        (n.app, n.icon) = (apps::own_name(&n.app).into(), apps::own_icon(&n.icon).into());
        j.number = self.next_job;
        self.next_job = self.next_job.wrapping_add(1).max(1);
        (j.can_cancel, j.can_pause, j.transient) = (can & 1 != 0, can & 2 != 0, hints.at("transient").yes());
        j.with_title = hints.at("immediate").yes();
        j.show_at = Some(Instant::now() + Duration::from_millis(if j.with_title { 50 } else { 500 }));
        j.update(&hints, &mut n.title);
        (n.key, n.id, n.owner, n.created, n.urgency, n.read) = (format!("j{}", j.number), j.number, owner.into(), clock::now(), NORMAL, true);
        let p = path(&job::path(j.number));
        n.job = Some(j);
        self.notes.push(n);
        self.listen();
        Some(m.method_return().append1(p))
    }

    /// One of the many things that an app says about its job
    fn job_says(&mut self, m: &Message, number: u32) -> Option<Message> {
        let key = format!("j{number}");
        let what = m.member()?.to_string();
        let mut i = m.iter_init();
        let mut a = vec![];
        while i.arg_type() != ArgType::Invalid && a.len() < 4 {
            a.push(V::read(&mut i));
            i.next();
        }
        let get = |n: usize| a.get(n).unwrap_or(&V::Nothing);
        if what == "terminate" {
            // the old one only has words, the number came before
            let (error, words) = if a.len() > 1 { (get(0).number().unwrap_or(0) as u32, get(1)) } else { (self.at(&key)?.job.as_ref()?.error, get(0)) };
            let words = words.text().to_string();
            self.job_ends(&key, error, &words);
            return Some(m.method_return());
        }
        let n = self.at(&key).filter(|n| n.runs())?;
        let j = n.job.as_mut()?;
        let (was, urls) = (j.percent, j.dest.clone());
        let number = get(0).number().unwrap_or(0).max(0);
        match what.as_str() {
            "update" => j.update(get(0), &mut n.title),
            "setSuspended" => j.state = if get(0).yes() { State::Paused } else { State::Runs },
            "setTotalAmount" => j.amount(get(1).text(), true, number),
            "setProcessedAmount" => j.amount(get(1).text(), false, number),
            "setPercent" => j.percent = number.min(100),
            "setSpeed" => j.speed = number,
            "setInfoMessage" => n.title = line(get(0).text(), 300),
            "setDescriptionField" | "clearDescriptionField" if number < 2 => j.rows[number as usize] = (line(get(1).text(), 100), line(get(2).text(), 2000)),
            "setDescriptionField" | "clearDescriptionField" => {}
            "setDestUrl" => j.go_to(get(0).text()),
            "setError" => j.error = number as u32,
            _ => return Some(bad(m, "org.freedesktop.DBus.Error.UnknownMethod", "A job cannot do that")),
        }
        if !j.shown && j.with_title && !n.title.is_empty() {
            (j.shown, j.show_at) = (true, None);
        }
        let (shown, percent, moved, entry) = (j.shown, j.percent, j.dest != urls, n.entry.clone());
        self.changed |= shown;
        if percent != was && shown {
            self.badge(&entry);
        }
        if moved {
            self.job_urls();
        }
        Some(if what == "setDescriptionField" { m.method_return().append1(false) } else { m.method_return() })
    }

    fn job_ends(&mut self, key: &str, error: u32, words: &str) {
        let Some(n) = self.at(key).filter(|n| n.runs()) else { return };
        let entry = n.entry.clone();
        let Some(j) = n.job.as_mut() else { return };
        // over before anybody saw it, stopped by the user, or not worth a word
        let quiet = error == job::CANCELLED || !j.shown && !j.with_title || error == 0 && j.transient;
        (j.state, j.error, j.error_text, j.shown, j.show_at, j.kill_at) = (State::Done, error, if error == 0 { String::new() } else { line(words, 1000) }, true, None, None);
        n.updated = clock::now();
        n.hidden = false; // it comes back when it is done
        (n.on_screen, n.ends) = (false, None);
        if quiet {
            self.remove(key);
        }
        self.touch(true);
        self.badge(&entry);
        self.job_urls();
        self.listen();
    }

    fn job_asks(&mut self, key: &str, what: &str) {
        let Some(j) = self.at(key).filter(|n| n.runs()).and_then(|n| n.job.as_mut()) else { return };
        if !(if what == "cancelRequested" { j.can_cancel } else { j.can_pause }) {
            return;
        }
        if what == "cancelRequested" {
            j.kill_at.get_or_insert(Instant::now() + Duration::from_secs(2));
        }
        let p = job::path(j.number);
        for v in VIEWS {
            self.tell(&p, v, what, |m| m);
        }
    }

    /// The bar on the app's icon in the taskbar
    fn badge(&self, entry: &str) {
        if entry.is_empty() {
            return;
        }
        let l: Vec<i64> = self.notes.iter().filter(|n| n.entry == entry && n.runs()).filter_map(|n| n.job.as_ref()).filter(|j| j.shown).map(|j| j.percent).collect();
        let is = !l.is_empty();
        let percent = l.iter().sum::<i64>().checked_div(l.len() as i64).unwrap_or(0);
        let p: PropMap = [("count-visible", any(is)), ("count", any(l.len() as i32)), ("progress-visible", any(is)), ("progress", any(percent as f64 / 100.0)), ("proxied-for", any("kuiserver".to_string()))].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        self.tell("/org/kde/notificationmanager/jobs", "com.canonical.Unity.LauncherEntry", "Update", |m| m.append2(format!("application://{entry}"), p));
    }

    fn job_urls(&self) {
        let l: Vec<String> = self.notes.iter().filter(|n| n.runs()).filter_map(|n| n.job.as_ref()).filter(|j| !j.dest.is_empty()).map(|j| j.dest.clone()).collect();
        self.tell(JOBS_PATH, KUI, "jobUrlsChanged", |m| m.append1(l));
    }

    // ---- Do not disturb

    fn settings(&mut self) {
        let jobs = self.set.jobs;
        if self.file.fresh() {
            self.set = self.file.now.clone().expect("just read");
            self.touch(false);
            if jobs != self.set.jobs {
                let not = !self.set.jobs;
                self.tell(JOBS_PATH, KUI, "requiresJobTrackerChanged", |m| m.append1(not));
            }
        }
    }

    fn quiet_now(&self) -> bool { self.set.until > clock::now() || !self.silences.is_empty() || self.set.fullscreen && self.fullscreen || self.set.mirrored && self.mirrored }

    fn check_dnd(&mut self) {
        let is = self.quiet_now();
        if is == self.dnd {
            return;
        }
        self.dnd = is;
        self.touch(false);
        self.tell(NOTES_PATH, PROPS, "PropertiesChanged", |m| m.append3(NOTES, PropMap::from([("Inhibited".to_string(), any(is))]), Vec::<String>::new()));
        myself(&["--sounds", if is { "off" } else { "on" }]);
        if is {
            return;
        }
        // one message about all that came in, instead of all of them at once
        let mut missed = 0;
        let s = self.set.clone();
        for n in self.notes.iter_mut().filter(|n| n.quiet && !n.expired && !n.read && n.job.is_none() && (n.urgency > note::LOW || s.low_history)) {
            n.expired = true;
            missed += 1;
        }
        if missed > 0 {
            self.remove("own");
            let title = if missed == 1 { "One unread notification".into() } else { format!("{missed} unread notifications") };
            let body = format!("{} in while Do not disturb was on.", if missed == 1 { "It came" } else { "They came" });
            self.add(Note { key: "own".into(), app: "Notifications".into(), title, body: text::body(&body), image: "preferences-desktop-notification-bell".into(), urgency: NORMAL, timeout: -1, default: Some(String::new()), actions: vec![("show".into(), "Show".into())], transient: true, read: true, created: clock::now(), ..Default::default() });
        }
    }

    fn until(&mut self, ms: i64) {
        self.set.until = ms;
        if ms == 0 {
            // off is off, whatever switched it on
            self.silences.clear();
            (self.fullscreen, self.mirrored) = (false, false);
            self.listen();
        }
        let v = (ms != 0).then(|| clock::to_kde(ms));
        std::thread::spawn(move || config::write(&["DoNotDisturb"], "Until", v.as_deref()));
        self.touch(true);
    }

    fn silence(&mut self, m: &Message, owner: &str) -> Option<Message> {
        let (entry, reason) = m.read2::<String, String>().ok()?;
        let name = match self.apps.find(&entry) {
            Some(a) => a.name,
            None if entry.is_empty() => self.pid(owner).map(apps::process).unwrap_or_default(),
            None => entry,
        };
        if name.is_empty() {
            return Some(bad(m, "org.freedesktop.DBus.Error.InvalidArgs", "No meaningful desktop_entry provided"));
        }
        let cookie = self.next_cookie;
        self.next_cookie += 1;
        self.silences.push(Silence { cookie, owner: owner.into(), name: line(&name, 100), reason: line(&reason, 200) });
        self.touch(true);
        self.listen();
        Some(m.method_return().append1(cookie))
    }

    // ---- calls and signals

    fn call(&mut self, m: &Message) -> Message {
        let (p, what) = (m.path().map(|p| p.to_string()).unwrap_or_default(), m.member().map(|n| n.to_string()).unwrap_or_default());
        let iface = m.interface().map(|i| i.to_string()).unwrap_or_default();
        let owner = m.sender().map(|s| s.to_string()).unwrap_or_default();
        let wrong = || bad(m, "org.freedesktop.DBus.Error.InvalidArgs", "Wrong kinds of values");
        match (iface.as_str(), what.as_str()) {
            ("org.freedesktop.DBus.Introspectable", _) => return m.method_return().append1(describe(&p)),
            ("org.freedesktop.DBus.Peer", _) => return m.method_return(),
            (PROPS, "Set") => return bad(m, "org.freedesktop.DBus.Error.PropertyReadOnly", "Only to look at"),
            (PROPS, "Get" | "GetAll") => {
                let v: Option<(&str, Any)> = match p.as_str() { NOTES_PATH => Some(("Inhibited", any(self.dnd))), PORTAL_PATH => Some(("version", any(1u32))), _ => None };
                return match (v, m.get2::<String, String>().1) {
                    (Some((k, v)), Some(w)) if k == w && what == "Get" => m.method_return().append1(v),
                    (v, _) if what == "GetAll" => m.method_return().append1(v.into_iter().filter(|_| m.get1::<String>().is_none_or(|i| i != MANAGER)).map(|(k, v)| (k.to_string(), v)).collect::<PropMap>()),
                    _ => bad(m, "org.freedesktop.DBus.Error.UnknownProperty", "There is no such property"),
                };
            }
            _ => {}
        }
        if let Some(n) = job::number(&p) {
            return self.job_says(m, n).unwrap_or_else(|| m.method_return());
        }
        match (p.as_str(), what.as_str()) {
            (NOTES_PATH, "Notify") => self.notify(m, &owner),
            (NOTES_PATH, "CloseNotification") => {
                let Some(id) = m.get1::<u32>() else { return wrong() };
                for w in &self.watchers {
                    if let Ok(mut c) = Message::new_method_call(w.as_str(), "/NotificationWatcher", "org.kde.NotificationWatcher", "CloseNotification") {
                        c.set_no_reply(true);
                        self.send(c.append1(id));
                    }
                }
                let key = format!("n{id}");
                if self.at(&key).is_some() { self.close(&key, REVOKED) } else { self.closed(id, REVOKED) }
                m.method_return()
            }
            (NOTES_PATH, "GetCapabilities") => m.method_return().append1(&CAN[..]),
            // apps look for this name to know what they can send, so it is KDE's
            (NOTES_PATH, "GetServerInformation") => m.method_return().append3("Plasma", "KDE", "6.8.4").append1("1.2"),
            (NOTES_PATH, "Inhibit") => self.silence(m, &owner).unwrap_or_else(wrong),
            (NOTES_PATH, "UnInhibit") => {
                let Some(c) = m.get1::<u32>() else { return wrong() };
                self.silences.retain(|s| s.cookie != c);
                self.touch(true);
                self.listen();
                m.method_return()
            }
            (NOTES_PATH, "RegisterWatcher") => { self.watchers.insert(owner); self.listen(); m.method_return() }
            (NOTES_PATH, "UnRegisterWatcher") => { self.watchers.remove(&owner); self.listen(); m.method_return() }
            (NOTES_PATH, "InvokeAction") => {
                let (Some(id), Some(a)) = m.get2::<u32, String>() else { return wrong() };
                self.tell(NOTES_PATH, NOTES, "ActionInvoked", |m| m.append2(id, a));
                m.method_return()
            }
            (JOBS_PATH, "requestView") => self.view(m, &owner).unwrap_or_else(wrong),
            (JOBS_PATH, "requiresJobTracker") => m.method_return().append1(!self.set.jobs),
            (JOBS_PATH, "registeredJobContacts") => m.method_return().append1(Vec::<String>::new()),
            (JOBS_PATH, "emitJobUrlsChanged") => { self.job_urls(); m.method_return() }
            (JOBS_PATH, "registerService") => bad(m, "org.freedesktop.DBus.Error.NotSupported", "kuiserver proxying capabilities are deprecated and defunct."),
            (PORTAL_PATH, "AddNotification") => self.add_portal(m).unwrap_or_else(wrong),
            (PORTAL_PATH, "RemoveNotification") => {
                let (Some(a), Some(n)) = m.get2::<String, String>() else { return wrong() };
                if let Some(k) = self.notes.iter().find(|o| o.portal.as_ref().is_some_and(|(x, y)| *x == a && *y == n)).map(|n| n.key.clone()) {
                    self.close(&k, REVOKED);
                }
                m.method_return()
            }
            _ => bad(m, "org.freedesktop.DBus.Error.UnknownMethod", "There is no such thing here"),
        }
    }

    fn heard(&mut self, m: &Message) {
        let from_bus = m.sender().is_some_and(|s| *s == *DBUS);
        match m.member().as_deref() {
            Some("NameAcquired") if from_bus => if let Some(n) = m.get1::<String>() {
                self.own.insert(n);
                self.touch(false);
            },
            Some("NameLost") if from_bus => if let Some(n) = m.get1::<String>() {
                self.own.remove(&n);
                self.touch(false);
            },
            Some("NameOwnerChanged") if from_bus => if let (Some(n), Some(_), Some(new)) = m.get3::<String, String, String>()
                && new.is_empty()
            {
                self.gone(&n);
                self.listen();
            },
            Some("ConfigChanged") => self.settings(),
            _ => {}
        }
    }

    fn read_bus(&mut self) {
        if self.bus.read_write(Some(Duration::ZERO)).is_err() {
            std::process::exit(3); // signed out
        }
        while let Some(m) = self.bus.pop_message() {
            match m.msg_type() {
                MessageType::MethodCall => {
                    let answer = self.call(&m);
                    if !m.get_no_reply() {
                        self.send(answer);
                    }
                }
                MessageType::Signal => self.heard(&m),
                _ => {}
            }
        }
    }

    /// A message to everybody on this PC, from the system: {appName, appIcon, summary, body, hints, timeout, uids}
    fn read_system(&mut self) {
        let Some(s) = &self.system else { return };
        if s.read_write(Some(Duration::ZERO)).is_err() {
            self.system = None;
            return;
        }
        while let Some(m) = self.system.as_ref().and_then(|s| s.pop_message()) {
            if m.member().as_deref() != Some("Notify") || m.interface().as_deref() != Some("org.kde.BroadcastNotifications") {
                continue;
            }
            let p = V::read(&mut m.iter_init());
            let me = i64::from(crate::uid());
            let to = p.at("uids").list();
            if !to.is_empty() && !to.iter().any(|u| u.number() == Some(me)) {
                continue;
            }
            let t = |k: &str| p.at(k).text().to_string();
            let hints: PropMap = m.get1::<PropMap>().and_then(|mut m| m.remove("hints")).and_then(|h| dbus::arg::cast::<PropMap>(&*h.0).map(|h| h.iter().map(|(k, v)| (k.clone(), Variant(v.0.box_clone()))).collect())).unwrap_or_default();
            let wait = p.at("timeout").number().map_or(-1, |t| t as i32);
            if let Ok(c) = Message::new_method_call(NOTES, NOTES_PATH, NOTES, "Notify") {
                let c = c.append3(t("appName"), 0u32, t("appIcon")).append3(t("summary"), t("body"), Vec::<String>::new()).append2(hints, wait);
                self.settings();
                if let Some((n, _)) = self.note(&mut c.iter_init(), "") {
                    self.next += 1;
                    self.add(n);
                }
            }
        }
    }

    // ---- the panel

    fn order(&mut self, l: &[u8]) {
        let Ok(Value::Array(a)) = serde_json::from_slice(l) else { return };
        let word = |i: usize| a.get(i).and_then(Value::as_str).unwrap_or("");
        let yes = |i: usize| a.get(i).and_then(Value::as_bool).unwrap_or(false);
        let key = word(1).to_string();
        self.touch(false);
        match word(0) {
            "open" => {
                self.settings();
                self.open = true;
                self.order.clear();
                self.remove("own");
                self.notes.iter_mut().for_each(|n| n.read = true);
                self.touch(true);
            }
            "close" => {
                self.open = false;
                self.notes.iter_mut().for_each(|n| n.read = true); // also what came in while it was open
                self.seen.clear();
                self.touch(true);
            }
            "shown" => {
                let l: Vec<&str> = a.get(1).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
                let mut fresh = vec![];
                for n in &mut self.notes {
                    let is = l.contains(&n.key.as_str());
                    if is && !n.on_screen {
                        n.quiet = false; // it was seen, so it was not missed
                        fresh.push((std::mem::take(&mut n.sound), n.app.clone(), n.entry.clone(), n.rc.clone(), n.portal.is_none() && n.job.is_none() && n.key != "own"));
                    }
                    if is != n.on_screen {
                        (n.on_screen, n.held, n.ends) = (is, false, None);
                    }
                }
                for ((name, file), app, entry, rc, real) in fresh {
                    if !name.is_empty() || !file.is_empty() {
                        myself(&["--sound", &name, &file, &app, &entry]);
                    }
                    if real && rc.is_empty() {
                        self.register(&entry);
                    }
                }
            }
            "hold" => {
                let on = yes(2);
                if let Some(n) = self.at(&key).filter(|n| n.held != on) {
                    (n.held, n.ends) = (on, None); // afterwards it gets its whole time again
                }
            }
            "seen" => if let Some(n) = self.at(&key) { n.read = true },
            "dismiss" => self.close(&key, DISMISSED),
            "expire" => {
                let resident = self.at(&key).is_some_and(|n| n.resident);
                self.expire(&key, resident);
            }
            "dismiss-group" => for k in self.notes.iter().filter(|n| note::group(n) == key).map(|n| n.key.clone()).collect::<Vec<_>>() {
                self.close(&k, DISMISSED);
            },
            "clear" => {
                let l: Vec<String> = self.notes.iter().filter(|n| n.key != "own" && (n.expired || n.quiet)).map(|n| n.key.clone()).collect();
                l.iter().for_each(|k| self.close(k, DISMISSED));
            }
            "hide" => if let Some(n) = self.at(&key) {
                (n.hidden, n.on_screen, n.ends) = (yes(2), false, None);
            },
            "action" => self.act(&key, word(2), word(3)),
            "reply" => self.reply(&key, word(2)),
            "pause" => self.job_asks(&key, if yes(2) { "suspendRequested" } else { "resumeRequested" }),
            "cancel" => self.job_asks(&key, "cancelRequested"),
            "dnd" => self.until(a.get(1).and_then(Value::as_i64).unwrap_or(0)),
            "dnd-toggle" => self.until(if self.quiet_now() { 0 } else { clock::now() + 365 * 24 * 3_600_000 }),
            "fullscreen" => self.fullscreen = yes(1),
            "mirrored" => self.mirrored = yes(1),
            _ => {}
        }
        self.listen();
    }

    /// An app that was seen with a message gets its place in System Settings, Notifications
    fn register(&mut self, entry: &str) {
        if entry.is_empty() || self.set.knows(entry) || self.registered.contains(entry) || self.apps.find(entry).is_none_or(|a| a.hidden) {
            return;
        }
        self.registered.insert(entry.into());
        let e = entry.to_string();
        std::thread::spawn(move || config::write(&["Applications", &e], "Seen", Some("true")));
    }

    fn say(&mut self) {
        self.changed = false;
        self.said_at = Instant::now();
        let s = &self.set;
        let l: Vec<&Note> = self.notes.iter().filter(|n| n.in_history(s)).collect();
        let jobs: Vec<&Job> = l.iter().filter(|n| n.runs()).filter_map(|n| n.job.as_ref()).collect();
        let same = |n: &&&Note| n.runs();
        let title = l.iter().filter(same).map(|n| n.title.as_str()).reduce(|a, b| if a == b { a } else { "" }).unwrap_or("");
        let until = if s.until > clock::now() { s.until } else { 0 };
        let state = json!({
            "type": "state", "v": VERSION, "valid": self.own.contains(NOTES),
            "unread": l.iter().filter(|n| !n.read && (n.expired || n.quiet)).count(),
            "waits": l.iter().filter(|n| !n.expired && n.resident && n.hidden).count(),
            "jobs": jobs.len(), "percent": jobs.iter().map(|j| j.percent).sum::<i64>().checked_div(jobs.len() as i64).unwrap_or(0), "job": title,
            "all": l.len(), "clear": l.iter().any(|n| n.expired || n.quiet),
            "dnd": {"on": self.dnd, "until": until, "apps": self.silences.iter().map(|s| (&s.name, &s.reason)).collect::<Vec<_>>(), "mirrored": s.mirrored && self.mirrored, "fullscreen": s.fullscreen && self.fullscreen},
            "place": s.place, "line": s.line, "track": {"fullscreen": s.fullscreen, "mirrored": s.mirrored},
        }).to_string();
        let popups = json!({"type": "popups", "list": note::popups(self.notes.iter(), s, self.dnd).iter().map(|n| n.show(s)).collect::<Vec<_>>()}).to_string();
        for (i, t) in [state, popups].into_iter().enumerate() {
            if self.said[i] != t {
                self.panels.say(&t);
                self.said[i] = t;
            }
        }
        if !self.open {
            return;
        }
        let groups = note::history(l.into_iter());
        let order = json!(groups.iter().map(|(g, l)| (g, l.iter().map(|n| &n.key).collect::<Vec<_>>())).collect::<Vec<_>>()).to_string();
        let mut seen = HashMap::new();
        let mut out = vec![];
        for (g, l) in &groups {
            let mut notes = vec![];
            for n in l {
                let v = n.show(&self.set);
                let t = v.to_string();
                if order == self.order && self.seen.get(&n.key) != Some(&t) {
                    out.push(json!({"type": "note", "note": v}).to_string());
                }
                seen.insert(n.key.clone(), t);
                notes.push(v);
            }
            if order != self.order {
                let n = l[0];
                out.push(json!({"k": g, "app": n.app, "icon": n.icon, "origin": n.origin, "entry": n.entry, "rc": n.rc, "gear": l.iter().any(|n| n.configurable), "closes": l.iter().any(|n| n.closable()), "notes": notes}).to_string());
            }
        }
        if order != self.order {
            out = vec![format!(r#"{{"type":"history","groups":[{}]}}"#, out.join(","))];
        }
        (self.order, self.seen) = (order, seen);
        out.iter().for_each(|t| self.panels.say(t));
    }

    /// Everything that has its time, and how long there is nothing to do then
    fn due(&mut self) -> i32 {
        let now = Instant::now();
        self.check_dnd();
        // jobs that last long enough to be shown, and those that do not answer
        let mut over = vec![];
        let mut fresh = vec![];
        for n in &mut self.notes {
            let Some(j) = n.job.as_mut() else { continue };
            if j.show_at.is_some_and(|t| now >= t) {
                (j.show_at, j.shown) = (None, true);
                fresh.push(n.entry.clone());
            }
            if j.kill_at.is_some_and(|t| now >= t) {
                over.push(n.key.clone());
            }
        }
        for e in fresh {
            self.badge(&e);
            self.touch(true);
        }
        over.iter().for_each(|k| self.job_ends(k, job::CANCELLED, ""));
        // messages whose time is over
        let mut over = vec![];
        for n in self.notes.iter_mut().filter(|n| !n.expired && !n.held && !n.hidden) {
            if n.ends.is_none() {
                let stays = n.stays(&self.set);
                n.ends = if n.on_screen { stays } else if n.job.is_some() { None } else { stays.map(|_| AWAY + if n.timeout < 0 { LONGEST } else { n.timeout as u64 }) }.map(|ms| now + Duration::from_millis(ms));
            }
            if n.ends.is_some_and(|t| now >= t) {
                over.push((n.key.clone(), n.on_screen));
            }
        }
        over.iter().for_each(|(k, on)| self.expire(k, *on));
        // while a game has the whole screen nobody looks at the taskbar: once a second is enough, and it costs next to nothing
        let wait = Duration::from_millis(if self.dnd && self.fullscreen && !self.open { 1000 } else { 20 });
        if self.changed && now >= self.said_at + wait {
            self.say();
            if std::mem::take(&mut self.save) {
                self.keep();
            }
        }
        let mut next: Vec<Instant> = self.changed.then(|| self.said_at + wait).into_iter().collect();
        next.extend(self.notes.iter().filter(|n| !n.expired && !n.held && !n.hidden).filter_map(|n| n.ends));
        next.extend(self.notes.iter().filter_map(|n| n.job.as_ref()).flat_map(|j| [j.show_at, j.kill_at]).flatten());
        let mut ms = next.into_iter().min().map(|t| t.saturating_duration_since(now).as_millis() as i64 + 1);
        let left = self.set.until - clock::now();
        if left > 0 {
            // not in one go: the clock may be set, the PC may sleep
            ms = Some(ms.unwrap_or(i64::MAX).min(left + 1).min(3_600_000));
        }
        ms.map_or(-1, |ms| ms as i32)
    }

    // ---- should this program end

    fn keep(&mut self) {
        let mut notes: Vec<Note> = self.notes.iter().rev().filter(|n| n.key != "own" && !n.transient).take(SAVED).cloned().collect();
        notes.reverse();
        let k = Kept { notes, silences: self.silences.clone(), next: self.next, next_portal: self.next_portal, next_job: self.next_job };
        let (new, to) = (picture::dir().join("kept.new"), picture::dir().join("kept"));
        if let Ok(t) = serde_json::to_vec(&k)
            && std::fs::write(&new, t).is_ok()
        {
            let _ = std::fs::rename(new, to).and_then(|_| std::fs::remove_file(picture::dir().join("fresh")));
        }
        if self.trimmed.elapsed().as_secs() > 30 {
            self.trimmed = Instant::now();
            // SAFETY: gives back to the system what big messages needed
            unsafe { libc::malloc_trim(0) };
        }
    }

    fn back(&mut self) {
        // taken away first: should it be what ended the last one, it does not end this one too
        let (from, old) = (picture::dir().join("kept"), picture::dir().join("kept.old"));
        let k: Kept = std::fs::rename(&from, &old).ok().and_then(|_| std::fs::read(&old).ok()).and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
        (self.next, self.next_portal, self.next_job) = (k.next.max(1), k.next_portal.max(0x8000_0001), k.next_job.max(1));
        (self.notes, self.silences) = (k.notes, k.silences);
        let fresh = picture::dir().join("fresh");
        for n in std::fs::read_to_string(&fresh).unwrap_or_default().lines().filter_map(|l| serde_json::from_str::<Note>(l).ok()).filter(|n| n.key != "own" && !n.transient) {
            if n.key.starts_with('n') { self.next = self.next.max(n.id + 1) } else { self.next_portal = self.next_portal.max(n.id.saturating_add(1)) }
            match self.notes.iter_mut().find(|o| o.key == n.key) { Some(o) => *o = n, None => self.notes.push(n) }
        }
        let _ = std::fs::remove_file(fresh);
        self.next_cookie = self.silences.iter().map(|s| s.cookie + 1).max().unwrap_or(1);
        for n in self.notes.iter_mut().filter_map(|n| n.job.as_mut()).filter(|j| !j.shown) {
            n.show_at = Some(Instant::now() + Duration::from_millis(500));
        }
        // pictures that belong to nobody any more
        let used: HashSet<String> = self.notes.iter().flat_map(|n| [n.image.clone(), text::local(&n.icon).unwrap_or_default()]).collect();
        for f in std::fs::read_dir(picture::dir()).into_iter().flatten().flatten() {
            let p = f.path();
            if p.extension().is_some() && p != old && !used.contains(&*p.to_string_lossy()) {
                let _ = std::fs::remove_file(p);
            }
        }
        self.listen();
        self.touch(true);
    }
}

/// A picture that an app named: a file becomes ours, a name stays a name
fn shown(p: &str, name: &str) -> String {
    match text::local(p) {
        Some(f) => picture::keep(&f, name).unwrap_or_default(),
        None if p.contains('/') || p.len() > 200 => String::new(),
        None => p.into(),
    }
}

/// (width, height, bytes in a row, see-through, bits, colors, pixels)
fn raw<T>(i: &mut Iter, then: impl FnOnce(Raw) -> Option<T>) -> Option<T> {
    let mut s = i.recurse(ArgType::Struct)?;
    let mut n = [0; 6];
    for (at, n) in n.iter_mut().enumerate() {
        *n = if at == 3 { s.get::<bool>()?.into() } else { s.get::<i32>()? };
        s.next();
    }
    then(Raw { width: n[0], height: n[1], stride: n[2], bits: n[4], channels: n[5], pixels: s.get::<&[u8]>()? })
}

/// The file inside of icon: ("bytes", <file>)
fn bytes(i: &Iter) -> Option<Vec<u8>> {
    let mut all = i.clone().recurse(ArgType::Array)?;
    while let Some(mut e) = all.recurse(ArgType::DictEntry) {
        if e.get::<String>().as_deref() == Some("icon") {
            e.next();
            let mut s = e.recurse(ArgType::Variant)?.recurse(ArgType::Struct)?;
            s.next();
            return s.recurse(ArgType::Variant)?.get::<&[u8]>().map(<[u8]>::to_vec);
        }
        all.next();
    }
    None
}

/// The buttons with their values of any kind
fn buttons(i: &Iter) -> Vec<PropMap> {
    let mut out = vec![];
    let Some(mut all) = i.clone().recurse(ArgType::Array) else { return out };
    while let Some(mut e) = all.recurse(ArgType::DictEntry) {
        if e.get::<String>().as_deref() == Some("buttons") {
            e.next();
            let mut l = e.recurse(ArgType::Variant).and_then(|mut v| v.recurse(ArgType::Array));
            while let Some(m) = l.as_mut().and_then(|l| l.get::<PropMap>()) {
                out.push(m);
                l.as_mut().map(Iter::next);
            }
        }
        all.next();
    }
    out
}

pub fn run() {
    if let Err(e) = picture::prepare() {
        eprintln!("notifications: {}: {e}", picture::dir().display());
        std::process::exit(1);
    }
    if Panels::taken() {
        return eprintln!("notifications: it runs already");
    }
    let Ok(mut bus) = Channel::get_private(BusType::Session) else {
        eprintln!("notifications: no D-Bus");
        std::process::exit(3);
    };
    bus.set_watch_enabled(true);
    let fd = bus.watch().fd;
    let panels = Panels::open().unwrap_or_else(|e| {
        eprintln!("notifications: no line to the taskbar: {e}");
        std::process::exit(1);
    });
    let mut file = Watched::default();
    file.fresh();
    let set = file.now.clone().expect("just read");
    let system = (config::read("plasmashellrc").get("Notifications").and_then(|g| g.get("ListenForBroadcasts")).is_some_and(|v| v == "true")).then(|| Channel::get_private(BusType::System).ok()).flatten().map(|mut s| {
        s.set_watch_enabled(true);
        if let Ok(m) = Message::new_method_call(DBUS, "/org/freedesktop/DBus", DBUS, "AddMatch") {
            let _ = s.send(m.append1("type='signal',interface='org.kde.BroadcastNotifications',member='Notify'"));
        }
        s
    });
    let mut c = Core {
        bus, system, panels, own: HashSet::new(), notes: vec![], apps: Apps::default(), set, file, silences: vec![], watchers: HashSet::new(), listens: HashSet::new(), targets: HashMap::new(),
        next: 1, next_portal: 1, next_job: 1, next_cookie: 1, open: false, fullscreen: false, mirrored: false, dnd: false, last: None, registered: HashSet::new(),
        changed: true, save: false, said_at: Instant::now() - Duration::from_secs(1), trimmed: Instant::now(), said: Default::default(), order: String::new(), seen: HashMap::new(),
    };
    c.back();
    c.ask("AddMatch", |m| m.append1("type='signal',interface='org.kde.kconfig.notify',member='ConfigChanged',path='/plasmanotifyrc'"));
    // without "replace me": nobody takes them away. If somebody else has one (KDE's own in a taskbar from before the update), we stand in
    // line, and D-Bus hands it over in the moment the other one ends
    for n in NAMES {
        if c.ask("RequestName", |m| m.append2(n, 0u32)).and_then(|m| m.get1::<u32>()).is_some_and(|r| r == 1 || r == 4) {
            c.own.insert(n.into());
        }
    }
    if let Some(s) = std::env::var_os("NOTIFY_SOCKET") {
        let _ = std::os::unix::net::UnixDatagram::unbound().and_then(|u| u.send_to(b"READY=1", s)); // systemd goes on with the taskbar now
    }
    if !c.quiet_now() {
        myself(&["--sounds", "on"]); // should the last one have ended in the middle of it
    }
    loop {
        c.read_bus();
        c.read_system();
        let wait = c.due();
        c.bus.flush();
        let mut p = vec![libc::pollfd { fd, events: libc::POLLIN, revents: 0 }];
        p.extend(c.system.as_mut().map(|s| libc::pollfd { fd: s.watch().fd, events: libc::POLLIN, revents: 0 }));
        p.extend(c.panels.fds().map(|(fd, full)| libc::pollfd { fd, events: libc::POLLIN | if full { libc::POLLOUT } else { 0 }, revents: 0 }));
        // SAFETY: the kernel only writes to "revents" of these
        if unsafe { libc::poll(p.as_mut_ptr(), p.len() as libc::nfds_t, wait) } <= 0 {
            continue;
        }
        let (lines, change) = c.panels.hear();
        if change {
            // a new taskbar knows nothing yet, and one that is gone shows nothing any more
            c.said = Default::default();
            c.order.clear();
            c.said_at = Instant::now() - Duration::from_secs(2);
            c.touch(false);
            if c.panels.none() {
                c.order(br#"["shown",[]]"#);
                (c.fullscreen, c.mirrored, c.open) = (false, false, false);
            }
        }
        lines.iter().for_each(|l| c.order(l));
    }
}
