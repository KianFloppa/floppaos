// SPDX-License-Identifier: GPL-3.0-or-later
//! Something that takes a while (copying, downloading): what the app says about it, and how that is told to people.

use crate::text::{escape, line, local, url};
use crate::value::V;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Instant;

pub const CANCELLED: u32 = 1; // KIO's number for "the user did not want it any more"
pub const OWNER_GONE: u32 = 150;

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum State {
    #[default]
    Runs,
    Paused,
    Done,
}

/// (done, all)
type Of = (i64, i64);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Job {
    pub number: u32,
    pub state: State,
    pub error: u32,
    pub error_text: String,
    pub info: String,
    pub percent: i64,
    pub speed: i64,
    /// milliseconds
    pub elapsed: i64,
    pub bytes: Of,
    pub files: Of,
    pub dirs: Of,
    pub items: Of,
    pub rows: [(String, String); 2],
    pub dest: String,
    pub can_pause: bool,
    pub can_cancel: bool,
    pub transient: bool,
    /// short ones are never seen: shown a moment later, or with their first title
    pub shown: bool,
    pub with_title: bool,
    #[serde(skip)]
    pub show_at: Option<Instant>,
    /// asked to stop, and no answer until then
    #[serde(skip)]
    pub kill_at: Option<Instant>,
}

pub fn path(number: u32) -> String { format!("/org/kde/notificationmanager/jobs/JobView_{number}") }
pub fn number(path: &str) -> Option<u32> { path.strip_prefix("/org/kde/notificationmanager/jobs/JobView_")?.parse().ok() }

/// A path or an address, as an address. A mere name ("Camera") is none
fn address(t: &str) -> String {
    if t.starts_with('/') { url(t) } else if t.split_once(":/").is_some_and(|(s, _)| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))) { t.into() } else { String::new() }
}
fn parent(u: &str) -> String { u.trim_end_matches('/').rsplit_once('/').map_or(String::new(), |(p, _)| if p.ends_with(':') || p.ends_with("//") { format!("{p}/") } else { p.into() }) }
fn many(n: i64, one: &str) -> String { format!("{n} {one}{}", if n == 1 { "" } else { "s" }) }

/// The names of the places at the side of the file manager: "Downloads" instead of "/home/x/Downloads"
fn places() -> Vec<(String, String)> {
    let t = crate::config::data_dirs().first().and_then(|d| std::fs::read_to_string(d.join("user-places.xbel")).ok()).unwrap_or_default();
    let mut l: Vec<(String, String)> = t.split("<bookmark ").skip(1).filter_map(|b| {
        let file = local(b.split_once("href=\"")?.1.split('"').next()?)?;
        let name = b.split_once("<title>")?.1.split("</title>").next()?;
        Some((file.trim_end_matches('/').to_string(), crate::text::without_tags(name)))
    }).filter(|(f, _)| !f.is_empty()).collect();
    if let Ok(h) = std::env::var("HOME") {
        l.push((h, "Home".into()));
    }
    l.sort_by_key(|(f, _)| std::cmp::Reverse(f.len()));
    l
}

pub fn pretty(u: &str) -> String {
    let Some(p) = local(u) else {
        // no user names and passwords
        return match u.split_once("://") {
            Some((s, rest)) => { let (host, path) = rest.split_once('/').unwrap_or((rest, "")); format!("{s}://{}/{path}", host.rsplit('@').next().unwrap_or(host)) }
            None => u.into(),
        };
    };
    let p = p.strip_suffix("/.").unwrap_or(&p);
    for (place, name) in places() {
        if let Some(rest) = p.strip_prefix(&place)
            && (rest.is_empty() || rest.starts_with('/'))
        {
            return format!("{name}{}", rest.trim_end_matches('/'));
        }
    }
    p.into()
}

impl Job {
    pub fn update(&mut self, p: &V, title: &mut String) {
        let set = |k: &str, to: &mut i64| if let Some(n) = p.at(k).number() { *to = n.max(0) };
        let word = |k: &str, to: &mut String, most: usize| if p.has(k) { *to = line(p.at(k).text(), most) };
        word("title", title, 300);
        word("infoMessage", &mut self.info, 1000);
        set("percent", &mut self.percent);
        self.percent = self.percent.min(100);
        set("speed", &mut self.speed);
        set("elapsedTime", &mut self.elapsed);
        for (name, f) in [("Bytes", &mut self.bytes), ("Files", &mut self.files), ("Directories", &mut self.dirs), ("Items", &mut self.items)] {
            set(&format!("processed{name}"), &mut f.0);
            set(&format!("total{name}"), &mut f.1);
        }
        for i in 0..2 {
            word(&format!("descriptionLabel{}", i + 1), &mut self.rows[i].0, 100);
            word(&format!("descriptionValue{}", i + 1), &mut self.rows[i].1, 2000);
        }
        if p.has("destUrl") {
            self.go_to(p.at("destUrl").text());
        }
        if p.has("suspended") && self.state != State::Done {
            self.state = if p.at("suspended").yes() { State::Paused } else { State::Runs };
        }
    }

    pub fn go_to(&mut self, u: &str) {
        let u = if u.len() > 1 { u.trim_end_matches('/') } else { u };
        self.dest = if u.ends_with(':') { format!("{u}///") } else { address(u) };
    }

    pub fn amount(&mut self, unit: &str, all: bool, n: i64) {
        let f = match unit { "bytes" => &mut self.bytes, "files" => &mut self.files, "dirs" => &mut self.dirs, "items" => &mut self.items, _ => return };
        if all { f.1 = n } else { f.0 = n }
    }

    /// The file it is about right now
    fn file(&self) -> String { Some(address(&self.rows[1].1)).filter(|a| !a.is_empty()).unwrap_or_else(|| address(&self.rows[0].1)) }

    fn folder(&self) -> String { if self.dest.is_empty() && self.files.1 == 1 { parent(&address(&self.rows[1].1)) } else { self.dest.clone() } }

    /// What can be opened when it is done: the file, or the folder with all of them
    pub fn result(&self) -> String {
        if self.state != State::Done || self.error != 0 {
            return String::new();
        }
        let u = if self.files.1 == 1 { self.file() } else { self.dest.clone() };
        if u.starts_with("trash:") { String::new() } else { u }
    }

    pub fn title(&self, title: &str, app: &str) -> String {
        let after = match (self.state, self.error) { (State::Runs, _) => "", (State::Paused, _) => "paused", (_, 0) => "finished", _ => "failed" };
        match (title, after) {
            ("", "") => app.into(),
            ("", a) => format!("{app}: {a}"),
            (t, "") => t.into(),
            (t, a) => format!("{t}: {a}"),
        }
    }

    /// With links, like the text of a message
    pub fn text(&self) -> String {
        if !self.error_text.is_empty() || !self.info.is_empty() {
            return crate::text::body(if self.error_text.is_empty() { &self.info } else { &self.error_text }).rich;
        }
        let link = |u: &str| match crate::text::link(u) { Some(l) => format!("<a href=\"{}\">{}</a>", escape(&l), escape(&line(&pretty(u), 300))), None => escape(&line(&pretty(u), 300)) };
        let folder = self.folder();
        let to = if folder.is_empty() { String::new() } else { format!(" to {}", link(&folder)) };
        let of = |(done, all): Of, one: &str| if done > 0 && done <= all { format!("{done} of {}", many(all, one)) } else { many(if done > 0 { done } else { all }, one) };
        if self.files.1 > 1 {
            return of(self.files, "file") + &to;
        }
        if self.items.1 > 1 {
            return of(self.items, "item") + &to;
        }
        if self.files.1 == 1 || self.items.1 == 1 {
            let file = self.file();
            let name = local(&file).unwrap_or(file.clone()).rsplit('/').next().unwrap_or("").to_string();
            return match (to.is_empty(), name.is_empty()) {
                (false, false) => escape(&line(&name, 300)) + &to,
                (true, false) => link(&file),
                _ => many(1, if self.files.1 == 1 { "file" } else { "item" }) + &to,
            };
        }
        if self.files.0 > 0 {
            return many(self.files.0, "file") + &to;
        }
        if to.is_empty() { String::new() } else { to.replacen(" to", "To", 1) }
    }

    pub fn details(&self) -> Value {
        json!({
            "state": match self.state { State::Runs => "runs", State::Paused => "paused", State::Done => "done" },
            "failed": self.error != 0, "percent": self.percent, "speed": self.speed, "elapsed": self.elapsed,
            "bytes": self.bytes, "files": self.files, "dirs": self.dirs, "items": self.items,
            "rows": self.rows.iter().filter(|(l, v)| !l.is_empty() && !v.is_empty()).collect::<Vec<_>>(),
            "pause": self.can_pause, "cancel": self.can_cancel, "open": self.result(), "one": self.files.1 == 1,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn props(l: &[(&str, V)]) -> V { V::Map(l.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()) }
    fn t(s: &str) -> V { V::Text(s.into()) }
    #[test]
    fn copying() {
        let (mut j, mut title) = (Job::default(), String::new());
        j.update(&props(&[("title", t("Copying")), ("totalFiles", V::Num(3)), ("processedFiles", V::Num(1)), ("percent", V::Num(250)), ("destUrl", t("file:///srv/x%20y/")), ("processedBytes", V::Num(-4))]), &mut title);
        assert_eq!((title.as_str(), j.percent, j.bytes.0), ("Copying", 100, 0));
        assert_eq!(j.text(), "1 of 3 files to <a href=\"file:///srv/x%20y\">/srv/x y</a>");
        assert_eq!(j.result(), "");
        j.state = State::Done;
        assert_eq!((j.title(&title, "Files").as_str(), j.result().as_str()), ("Copying: finished", "file:///srv/x%20y"));
        j.error = 5;
        j.error_text = "No room <b>left".into();
        assert_eq!((j.title(&title, "Files").as_str(), j.result().as_str(), j.text().as_str()), ("Copying: failed", "", "No room <b>left</b>"));
    }
    #[test]
    fn one_file() {
        let (mut j, mut title) = (Job::default(), String::new());
        j.update(&props(&[("totalFiles", V::Num(1)), ("descriptionLabel2", t("Destination")), ("descriptionValue2", t("/srv/a.iso"))]), &mut title);
        assert_eq!(j.text(), "a.iso to <a href=\"file:///srv\">/srv</a>");
        j.state = State::Done;
        assert_eq!(j.result(), "file:///srv/a.iso");
        j.rows[1].1 = "trash:/a.iso".into();
        assert_eq!(j.result(), "");
        assert_eq!(pretty("sftp://me:secret@host/x"), "sftp://host/x");
        assert_eq!((address("Camera"), address("/a b")), (String::new(), "file:///a%20b".into()));
        assert_eq!((number(&path(7)), number("/x")), (Some(7), None));
    }
}
