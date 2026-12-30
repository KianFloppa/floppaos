// SPDX-License-Identifier: GPL-3.0-or-later
//! Numbers and progress on the icons: apps send them over D-Bus (com.canonical.Unity.LauncherEntry). And whether badges are wanted at all
//! (System Settings, Notifications; none while Do not disturb is on).

use crate::apps::Apps;
use crate::files;
use dbus::arg::{ArgType, Iter};
use dbus::channel::{BusType, Channel};
use dbus::message::MessageType;
use dbus::Message;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const BUS: &str = "org.freedesktop.DBus";
const NOTES: &str = "org.freedesktop.Notifications";
const ENTRY: &str = "com.canonical.Unity.LauncherEntry";

#[derive(Default, Debug, Clone, PartialEq)]
pub struct Badge { count: i64, count_on: bool, progress: u8, progress_on: bool, urgent: bool, from: String }

#[derive(Default)]
struct Wishes { on: bool, never: HashSet<String>, until: i64 }

pub struct Badges {
    bus: Option<Channel>,
    all: HashMap<String, Badge>,
    names: HashMap<String, String>,
    wishes: Wishes,
    /// an app asked for silence (a game, a recording)
    inhibited: bool,
    asked: u32,
}

fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }

/// KDE writes a time as "2026,12,30,18,0,0"
fn time(t: &str) -> Option<i64> {
    let p: Vec<i32> = t.split(',').take(6).map(|n| n.trim().split('.').next()?.parse().ok()).collect::<Option<_>>()?;
    let [y, mo, d, h, mi, s] = p[..] else { return None };
    // SAFETY: a plain struct of numbers, and it is ours
    let t = unsafe {
        let mut m: libc::tm = std::mem::zeroed();
        (m.tm_year, m.tm_mon, m.tm_mday, m.tm_hour, m.tm_min, m.tm_sec, m.tm_isdst) = (y.checked_sub(1900)?, mo.checked_sub(1)?, d, h, mi, s, -1);
        if t.ends_with("UTC") { libc::timegm(&mut m) } else { libc::mktime(&mut m) }
    };
    (t != -1).then_some(t)
}

impl Badges {
    pub fn open() -> Badges {
        let mut b = Badges { bus: Channel::get_private(BusType::Session).ok(), all: HashMap::new(), names: HashMap::new(), wishes: Wishes::default(), inhibited: false, asked: 0 };
        b.load();
        if let Some(c) = &mut b.bus {
            c.set_watch_enabled(true);
            let call = |to: &str, path: &str, iface: &str, what: &str| Message::new_method_call(to, path.to_string(), iface, what).expect("a message");
            for rule in [format!("type='signal',interface='{ENTRY}',member='Update'"), format!("type='signal',path='/org/freedesktop/Notifications',interface='org.freedesktop.DBus.Properties',arg0='{NOTES}'")] {
                let _ = c.send(call(BUS, "/org/freedesktop/DBus", BUS, "AddMatch").append1(rule));
            }
            // some apps only send when this name is there. 0: wait for it when another taskbar has it
            let _ = c.send(call(BUS, "/org/freedesktop/DBus", BUS, "RequestName").append2("com.canonical.Unity", 0u32));
            let mut m = call(NOTES, "/org/freedesktop/Notifications", "org.freedesktop.DBus.Properties", "Get").append2(NOTES, "Inhibited");
            m.set_auto_start(false);
            b.asked = c.send(m).unwrap_or(0);
        }
        b
    }

    pub fn load(&mut self) {
        let i = files::read("plasmanotifyrc");
        let get = |g: &str, k: &str| i.get(g).and_then(|g| g.get(k));
        self.wishes = Wishes {
            on: files::yes(get("Badges", "InTaskManager"), true),
            never: i.iter().filter(|(_, v)| !files::yes(v.get("ShowBadges"), true)).filter_map(|(g, _)| g.strip_prefix("Applications][")).map(str::to_lowercase).collect(),
            until: get("DoNotDisturb", "Until").and_then(|t| time(t)).unwrap_or(0),
        };
        self.names = files::read("taskmanagerrulesrc").remove("Unity Launcher Mapping").unwrap_or_default();
    }

    pub fn fd(&self) -> i32 { self.bus.as_ref().map_or(-1, |b| b.watch().fd) }
    pub fn flush(&self) { if let Some(b) = &self.bus { b.flush() } }
    /// When Do not disturb ends by itself
    pub fn due(&self) -> Option<Duration> { let left = self.wishes.until - now(); (left > 0).then(|| Duration::from_secs(left.min(86_400) as u64 + 1)) }

    /// true: something is to be shown differently
    pub fn hear(&mut self, apps: &Apps) -> bool {
        let mut new = false;
        while let Some(b) = &mut self.bus {
            if b.read_write(Some(Duration::ZERO)).is_err() {
                // the session's bus is gone, and with it everybody who could take his badge back
                self.bus = None;
                self.all.clear();
                return true;
            }
            let Some(m) = b.pop_message() else { break };
            new |= self.one(&m, apps);
        }
        new
    }

    fn one(&mut self, m: &Message, apps: &Apps) -> bool {
        let mut i = m.iter_init();
        match m.msg_type() {
            MessageType::MethodReturn if self.asked != 0 && m.get_reply_serial() == Some(self.asked) => self.inhibit(boolean(&mut i)),
            MessageType::MethodCall if !m.get_no_reply() => {
                let e = m.error(&"org.freedesktop.DBus.Error.UnknownMethod".into(), c"Not here");
                if let Some(b) = &self.bus { let _ = b.send(e); }
                false
            }
            MessageType::Signal => match m.member().as_deref() {
                Some("Update") => {
                    let from = m.sender().map(|s| s.to_string()).unwrap_or_default();
                    let Some(uri) = i.get::<&str>().map(str::to_string) else { return false };
                    i.next();
                    self.update(&uri, from, &mut i, apps)
                }
                Some("NameOwnerChanged") => {
                    let (name, _, owner) = m.get3::<&str, &str, &str>();
                    let (Some(name), Some("")) = (name, owner) else { return false };
                    let before = self.all.len();
                    self.all.retain(|_, b| b.from != name);
                    self.watch(name, "RemoveMatch");
                    before != self.all.len()
                }
                Some("PropertiesChanged") => {
                    i.next();
                    let mut on = None;
                    pairs(&mut i, |k, v| if k == "Inhibited" { on = Some(boolean(v)) });
                    on.is_some_and(|on| self.inhibit(on))
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn inhibit(&mut self, on: bool) -> bool { std::mem::replace(&mut self.inhibited, on) != on }

    /// Only those that have sent something wake us when they end
    fn watch(&self, name: &str, how: &str) {
        let m = Message::new_method_call(BUS, "/org/freedesktop/DBus", BUS, how).expect("a message").append1(format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg0='{name}'"));
        if let Some(b) = &self.bus { let _ = b.send(m); }
    }

    fn update(&mut self, uri: &str, from: String, i: &mut Iter, apps: &Apps) -> bool {
        let id = uri.strip_prefix("application://").unwrap_or(uri);
        let id = self.names.get(id).map_or(id, |n| n);
        let id = apps.by_id(id).map_or_else(|| id.to_string(), |a| a.id.clone());
        // nobody has so many; this is somebody who plays with us
        if self.all.len() > 500 && !self.all.contains_key(&id) {
            return false;
        }
        if !self.all.values().any(|b| b.from == from) {
            self.watch(&from, "AddMatch");
        }
        let b = self.all.entry(id).or_default();
        let old = b.clone();
        pairs(i, |k, v| match k {
            "count" => b.count = number(v).clamp(0.0, 2e9) as i64,
            "count-visible" => b.count_on = boolean(v),
            "progress" => b.progress = (number(v) * 100.0).round().clamp(0.0, 100.0) as u8,
            "progress-visible" => b.progress_on = boolean(v),
            "urgent" => b.urgent = boolean(v),
            _ => {}
        });
        b.from = from;
        *b != old
    }

    fn quiet(&self, id: &str) -> bool { !self.wishes.on || self.inhibited || self.wishes.until > now() || self.wishes.never.contains(&id.strip_suffix(".desktop").unwrap_or(id).to_lowercase()) }
    pub fn count(&self, id: &str) -> Option<i64> { self.all.get(id).filter(|b| b.count_on && b.count > 0 && !self.quiet(id)).map(|b| b.count) }
    pub fn progress(&self, id: &str) -> Option<f64> { self.all.get(id).filter(|b| b.progress_on).map(|b| f64::from(b.progress) / 100.0) }
    pub fn urgent(&self, id: &str) -> bool { self.all.get(id).is_some_and(|b| b.urgent) }
}

fn inside(i: &mut Iter, f: impl FnOnce(&mut Iter)) {
    if i.arg_type() == ArgType::Variant { if let Some(mut v) = i.recurse(ArgType::Variant) { f(&mut v) } } else { f(i) }
}
fn number(i: &mut Iter) -> f64 {
    let mut n = 0.0;
    inside(i, |i| n = i.get_refarg().and_then(|r| r.as_f64().or_else(|| r.as_i64().map(|n| n as f64)).or_else(|| r.as_u64().map(|n| n as f64))).filter(|n| n.is_finite()).unwrap_or(0.0));
    n
}
fn boolean(i: &mut Iter) -> bool {
    let mut y = false;
    inside(i, |i| y = i.get::<bool>().unwrap_or(false));
    y
}
fn pairs(i: &mut Iter, mut f: impl FnMut(&str, &mut Iter)) {
    let Some(mut l) = i.recurse(ArgType::Array) else { return };
    while let Some(mut e) = l.recurse(ArgType::DictEntry) {
        let Some(k) = e.get::<&str>() else { return };
        e.next();
        f(k, &mut e);
        l.next();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn times() {
        assert_eq!(time("1970,1,2,0,0,0,UTC"), Some(86_400));
        assert_eq!((time("2026,1"), time("a,b,c,d,e,f")), (None, None));
    }
}
