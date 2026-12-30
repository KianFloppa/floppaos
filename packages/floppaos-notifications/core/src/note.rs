// SPDX-License-Identifier: GPL-3.0-or-later
//! One message, or one job, and which of them are shown where.

use crate::apps::Apps;
use crate::config::Settings;
use crate::job::{Job, State};
use crate::text::{self, line};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::time::Instant;

pub const LOW: u8 = 0;
pub const NORMAL: u8 = 1;
pub const CRITICAL: u8 = 2;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    /// "n12" from an app, "p3" from a sandboxed app over the portal, "j4" a job, "own" our own
    pub key: String,
    pub id: u32,
    pub owner: String,
    pub app: String,
    pub icon: String,
    pub entry: String,
    /// KDE's list of messages this one is from, and which of them it is
    pub rc: String,
    pub event: String,
    pub origin: String,
    pub title: String,
    pub body: text::Body,
    /// a file or the name of an icon
    pub image: String,
    pub urgency: u8,
    pub timeout: i32,
    /// name and words
    pub actions: Vec<(String, String)>,
    pub default: Option<String>,
    pub settings: Option<String>,
    pub reply: Option<String>,
    pub reply_hint: String,
    pub reply_button: String,
    pub urls: Vec<String>,
    pub sound: (String, String),
    pub resident: bool,
    pub transient: bool,
    /// an answer to something the user just did
    pub feedback: bool,
    pub created: i64,
    pub updated: i64,
    pub read: bool,
    pub expired: bool,
    /// put away by hand, a job that goes on
    pub hidden: bool,
    /// it came while Do not disturb was on
    pub quiet: bool,
    pub configurable: bool,
    /// app and name of the message there
    pub portal: Option<(String, String)>,
    pub job: Option<Job>,
    #[serde(skip)]
    pub on_screen: bool,
    #[serde(skip)]
    pub held: bool,
    #[serde(skip)]
    pub ends: Option<Instant>,
}

impl Note {
    pub fn at(&self) -> i64 { self.created.max(self.updated) }
    pub fn runs(&self) -> bool { self.job.as_ref().is_some_and(|j| j.state != State::Done) }
    pub fn acts(&self) -> bool { self.default.is_some() || self.reply.is_some() || self.settings.is_some() || !self.actions.is_empty() }
    pub fn closable(&self) -> bool { !self.runs() }

    pub fn set_actions(&mut self, l: &[String]) {
        (self.default, self.settings, self.reply) = (None, None, None);
        self.actions.clear();
        for p in l.chunks_exact(2).take(12) {
            let words = line(&p[1], 80);
            match p[0].as_str() {
                "default" if self.default.is_none() => self.default = Some(words),
                "settings" if self.settings.is_none() => self.settings = Some(words),
                "inline-reply" if self.reply.is_none() => self.reply = Some(words),
                _ => self.actions.push((p[0].clone(), words)),
            }
        }
    }

    /// Name and icon, as far as the app is known
    pub fn who(&mut self, entry: &str, apps: &mut Apps) {
        let found = apps.find(entry);
        let own = self.rc == "plasma_workspace";
        let mut fine = false;
        if let Some(a) = found {
            fine = !a.hidden;
            if own || self.app.is_empty() || self.app == entry {
                self.app = a.name;
            }
            self.entry = a.entry;
            self.icon = a.icon;
        }
        let s = apps.service(&self.rc);
        if !s.icon.is_empty() && (!own || self.icon.is_empty()) {
            self.icon = s.icon;
        }
        self.configurable = fine || s.events;
    }

    /// How long it stays on the screen, None: until somebody does something
    pub fn stays(&self, s: &Settings) -> Option<u64> {
        if let Some(j) = &self.job {
            return match (j.state, j.error) { (State::Done, 0) => Some(s.timeout), (State::Done, _) => None, _ => (!s.jobs_stay).then_some(s.timeout) };
        }
        match self.timeout {
            0 => None,
            n if n < 0 => Some(s.timeout + if self.urls.is_empty() { 0 } else { 5000 }),
            n => Some((n as u64).clamp(500, 24 * 3600 * 1000)),
        }
    }

    /// The name under which System Settings keeps what this app may do
    fn known_as(&self) -> &str { if self.entry.is_empty() && !self.configurable && self.job.is_none() { "@other" } else { &self.entry } }

    pub fn pops_up(&self, s: &Settings, dnd: bool) -> bool {
        if self.expired || self.hidden || self.job.as_ref().is_some_and(|j| !j.shown || !s.jobs) {
            return false;
        }
        if self.key == "own" {
            return true;
        }
        let (app, service) = (s.app(self.known_as()), s.service(&self.rc));
        if !app.popups || !service.popups {
            return false;
        }
        if self.feedback || dnd && (app.popups_in_dnd || service.popups_in_dnd) {
            return true;
        }
        match self.urgency { CRITICAL => !dnd || s.critical_in_dnd, NORMAL => !dnd, _ => !dnd && s.low_popups }
    }

    pub fn in_history(&self, s: &Settings) -> bool {
        if self.key == "own" || self.job.as_ref().is_some_and(|j| !j.shown || !s.jobs) {
            return false;
        }
        // what was missed can be looked up, whatever the settings say
        self.quiet || (s.app(self.known_as()).history && s.service(&self.rc).history && (self.urgency > LOW || self.feedback || s.low_history))
    }

    /// Critical ones first, then jobs, then the others
    pub fn weight(&self) -> u8 { match (self.urgency, self.job.is_some()) { (CRITICAL, _) => 3, (_, true) => 2, (NORMAL, _) => 1, _ => 0 } }

    /// What the panel gets. Only what is there, so that a line stays short
    pub fn show(&self, s: &Settings) -> Value {
        let mut m = Map::new();
        let mut put = |k: &str, v: Value| {
            if !matches!(&v, Value::Null | Value::Bool(false)) && v.as_str() != Some("") && v.as_array().is_none_or(|a| !a.is_empty()) {
                m.insert(k.into(), v);
            }
        };
        put("k", json!(self.key));
        put("app", json!(self.app));
        put("icon", json!(self.icon));
        put("entry", json!(self.entry));
        put("rc", json!(self.rc));
        put("event", json!(self.event));
        put("origin", json!(self.origin));
        put("t", json!(self.at()));
        put("urgent", json!(self.urgency));
        if let Some(j) = &self.job {
            put("title", json!(j.title(&self.title, &self.app)));
            let t = j.text();
            put("plain", json!(text::without_tags(&t)));
            put("tags", json!(t.contains('<')));
            put("body", json!(t));
            put("job", j.details());
        } else {
            put("title", json!(self.title));
            put("body", json!(self.body.rich));
            put("plain", json!(text::without_tags(&self.body.rich)));
            put("tags", json!(self.body.tags));
        }
        put("pictures", json!(self.body.pictures.iter().map(|p| text::url(p)).collect::<Vec<_>>()));
        put("image", json!(if self.image.starts_with('/') { text::url(&self.image) } else { self.image.clone() }));
        put("actions", json!(self.actions));
        put("default", json!(self.default.is_some()));
        // only KDE's own apps give this one words that are meant to be read
        put("view", json!(self.default.as_ref().filter(|_| !self.rc.is_empty() && self.rc != "plasma_workspace")));
        put("reply", json!(self.reply.as_ref().map(|r| json!({"words": r, "hint": self.reply_hint, "button": self.reply_button}))));
        put("urls", json!(self.urls));
        put("gear", json!(self.settings.is_some() || self.configurable));
        put("gearWords", json!(self.settings));
        put("resident", json!(self.resident));
        put("expired", json!(self.expired));
        put("hidden", json!(self.hidden));
        put("closes", json!(self.closable()));
        put("hides", json!(self.runs() && s.jobs_stay || self.job.is_none() && self.resident && self.timeout == 0));
        put("stays", json!(self.stays(s)));
        // over a game in fullscreen: critical ones, others only when the user does not want silence there
        put("over", json!(self.urgency == CRITICAL || self.urgency == NORMAL && !s.fullscreen));
        Value::Object(m)
    }
}

/// The same app in the list of all messages
pub fn group(n: &Note) -> String { if n.app.is_empty() { n.key.clone() } else { format!("{}\u{1}{}\u{1}{}", n.app, n.entry, n.origin) } }

/// All messages by app, the app with the newest one first
pub fn history<'a>(all: impl Iterator<Item = &'a Note>) -> Vec<(String, Vec<&'a Note>)> {
    let mut l: Vec<&Note> = all.collect();
    l.sort_by_key(|n| std::cmp::Reverse((n.created, n.id)));
    let mut out: Vec<(String, Vec<&Note>)> = vec![];
    for n in l {
        let g = group(n);
        match out.iter_mut().find(|(k, _)| *k == g) { Some((_, l)) => l.push(n), None => out.push((g, vec![n])) }
    }
    out
}

pub fn popups<'a>(all: impl Iterator<Item = &'a Note>, s: &Settings, dnd: bool) -> Vec<&'a Note> {
    let mut l: Vec<&Note> = all.filter(|n| n.pops_up(s, dnd)).collect();
    l.sort_by_key(|n| (std::cmp::Reverse(n.weight()), n.created, n.id));
    l.truncate(12);
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Ini, parse};
    fn set(t: &str) -> Settings {
        let mut i = Ini::new();
        parse(t, &mut i);
        Settings::from(&i)
    }
    fn n(entry: &str, urgency: u8) -> Note { Note { key: format!("n{entry}{urgency}"), app: entry.into(), entry: entry.into(), urgency, timeout: -1, configurable: true, ..Default::default() } }
    #[test]
    fn who_pops_up() {
        let s = set("");
        assert!(n("a", LOW).pops_up(&s, false) && n("a", CRITICAL).pops_up(&s, true) && !n("a", NORMAL).pops_up(&s, true) && !n("a", LOW).pops_up(&s, true));
        assert!(Note { feedback: true, ..n("a", NORMAL) }.pops_up(&s, true) && !Note { expired: true, ..n("a", NORMAL) }.pops_up(&s, false));
        let s = set("[Applications][a]\nShowPopups=false\n[Applications][b]\nShowPopupsInDndMode=true\nShowInHistory=false\n[Applications][@other]\nShowPopups=false\n[Notifications]\nLowPriorityPopups=false\nCriticalInDndMode=false\n[Jobs]\nInNotifications=false");
        assert!(!n("a", CRITICAL).pops_up(&s, false) && n("a", NORMAL).in_history(&s));
        assert!(n("b", NORMAL).pops_up(&s, true) && !n("b", NORMAL).in_history(&s) && Note { quiet: true, ..n("b", LOW) }.in_history(&s));
        assert!(!n("c", LOW).pops_up(&s, false) && !n("c", CRITICAL).pops_up(&s, true) && !n("c", LOW).in_history(&s));
        assert!(!Note { configurable: false, ..n("", NORMAL) }.pops_up(&s, false));
        assert!(!Note { job: Some(Job { shown: true, ..Default::default() }), ..n("c", NORMAL) }.pops_up(&s, false));
    }
    #[test]
    fn order_and_groups() {
        let mut l = [n("a", NORMAL), n("b", CRITICAL), n("a", LOW), n("c", NORMAL)];
        for (i, n) in l.iter_mut().enumerate() {
            n.created = i as i64;
        }
        assert_eq!(popups(l.iter(), &set(""), false).iter().map(|n| n.key.as_str()).collect::<Vec<_>>(), ["nb2", "na1", "nc1", "na0"]);
        let h = history(l.iter());
        assert_eq!(h.iter().map(|(_, l)| l.iter().map(|n| n.key.as_str()).collect::<Vec<_>>()).collect::<Vec<_>>(), [vec!["nc1"], vec!["na0", "na1"], vec!["nb2"]]);
    }
    #[test]
    fn actions() {
        let mut m = n("a", NORMAL);
        m.set_actions(&["default", "", "settings", "Set up", "inline-reply", "Reply", "x", "Do <b>it</b>", "odd"].map(String::from));
        assert_eq!((m.default.as_deref(), m.settings.as_deref(), m.reply.as_deref(), m.actions.len()), (Some(""), Some("Set up"), Some("Reply"), 1));
        assert_eq!((m.stays(&set("")), Note { timeout: 0, ..n("a", 1) }.stays(&set("")), Note { urls: vec!["x".into()], ..n("a", 1) }.stays(&set(""))), (Some(5000), None, Some(10000)));
    }
}
