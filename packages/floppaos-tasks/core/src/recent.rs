// SPDX-License-Identifier: GPL-3.0-or-later
//! Files that were used last (recently-used.xbel, written by GTK and KDE apps) and the places of the file manager (user-places.xbel).

use crate::files;
use std::path::PathBuf;

/// So many are shown for each app
const SHOWN: usize = 5;
/// And so many are kept
const KEPT: usize = 400;

#[derive(Debug, PartialEq, Clone)]
pub struct Recent { pub name: String, pub url: String, apps: Vec<(String, String)>, when: String }

#[derive(Debug, PartialEq, Clone)]
pub struct Place { pub name: String, pub url: String, pub icon: String }

#[derive(Default)]
pub struct Recents { all: Vec<Recent>, pub places: Vec<Place> }

pub fn file() -> PathBuf { files::data().join("recently-used.xbel") }
pub fn places_file() -> PathBuf { files::data().join("user-places.xbel") }

/// The words of a mark: <bookmark href="..." visited='...'>
fn word<'a>(mark: &'a str, key: &str) -> Option<&'a str> {
    let mut rest = mark;
    loop {
        let i = rest.find(key)?;
        let after = &rest[i + key.len()..];
        if rest[..i].ends_with(char::is_whitespace) && let Some(v) = after.strip_prefix('=') {
            let q = v.chars().next().filter(|q| "\"'".contains(*q))?;
            return v[1..].split(q).next();
        }
        rest = after;
    }
}

fn text(t: &str) -> String {
    if !t.contains('&') {
        return t.into();
    }
    let (mut o, mut rest) = (String::new(), t);
    while let Some(i) = rest.find('&') {
        o += &rest[..i];
        rest = &rest[i..];
        let Some(e) = rest.find(';').filter(|e| *e < 10) else { o.push('&'); rest = &rest[1..]; continue };
        let name = &rest[1..e];
        let c = match name {
            "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''),
            n => n.strip_prefix("#x").map_or_else(|| n.strip_prefix('#').and_then(|n| n.parse().ok()), |n| u32::from_str_radix(n, 16).ok()).and_then(char::from_u32),
        };
        match c { Some(c) => { o.push(c); rest = &rest[e + 1..]; } None => { o.push('&'); rest = &rest[1..]; } }
    }
    o + rest
}

/// Each <bookmark ...>...</bookmark>: its first mark, what is in it, and where it is
fn each(t: &str) -> impl Iterator<Item = (&str, &str, std::ops::Range<usize>)> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let start = at + t[at..].find("<bookmark ")?;
        let mark = start + t[start..].find('>')?;
        let end = if t[..mark].ends_with('/') { mark + 1 } else { mark + t[mark..].find("</bookmark>")? + 11 };
        at = end;
        Some((&t[start..mark], &t[mark + 1..end.max(mark + 1)], start..end))
    })
}

fn title(inside: &str) -> Option<String> { inside.split_once("<title>").and_then(|t| t.1.split_once("</title>")).map(|t| text(t.0)).filter(|t| !t.is_empty()) }

fn read(t: &str) -> Vec<Recent> {
    let mut all: Vec<Recent> = each(t).filter_map(|(mark, inside, _)| {
        if inside.contains("<bookmark:private") {
            return None;
        }
        let url = text(word(mark, "href")?);
        let last = files::percent(url.split(['?', '#']).next()?.trim_end_matches('/').rsplit('/').next()?);
        let apps = inside.split("<bookmark:application ").skip(1).filter_map(|a| { let a = a.split('>').next()?; Some((text(word(a, "name")?), command(&text(word(a, "exec").unwrap_or_default())))) }).collect();
        let when = word(mark, "modified").max(word(mark, "visited")).unwrap_or_default().into();
        Some(Recent { name: title(inside).unwrap_or(if last.is_empty() { url.clone() } else { last }), url, apps, when })
    }).collect();
    // the times are written so that they sort like words
    all.sort_by(|a, b| b.when.cmp(&a.when));
    all.truncate(KEPT);
    all
}

/// "'/usr/bin/gimp-3.0 %u'": gimp-3.0
fn command(t: &str) -> String { t.trim_matches(['\'', '"', ' ']).split(' ').next().unwrap_or_default().rsplit('/').next().unwrap_or_default().into() }

/// KDE: "do not remember anything"
fn wanted() -> bool {
    let i = files::read("kactivitymanagerd-pluginsrc");
    i.get("Plugin-org.kde.ActivityManager.Resources.Scoring").and_then(|g| g.get("what-to-remember")).is_none_or(|v| v != "2")
}

impl Recents {
    pub fn load(&mut self) {
        self.all = if wanted() { std::fs::read_to_string(file()).map(|t| read(&t)).unwrap_or_default() } else { vec![] };
        self.places = std::fs::read_to_string(places_file()).map(|t| places(&t)).unwrap_or_default();
    }
    /// id: "org.kde.kate.desktop"; name: "Kate"
    pub fn of(&self, id: &str, name: &str) -> impl Iterator<Item = &Recent> {
        self.all.iter().filter(move |r| r.apps.iter().any(|a| fits(a, id, name))).take(SHOWN)
    }
    /// The files stay, only that this app had them is forgotten
    pub fn forget(&mut self, id: &str, name: &str) {
        let Ok(t) = std::fs::read_to_string(file()) else { return };
        let Some(new) = without(&t, id, name) else { return };
        let part = file().with_extension("floppaos");
        // only for the user's eyes, as before
        use std::os::unix::fs::OpenOptionsExt;
        let done = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&part).and_then(|mut f| std::io::Write::write_all(&mut f, new.as_bytes())).and_then(|()| std::fs::rename(&part, file()));
        if let Err(e) = done { eprintln!("tasks: {}: {e}", file().display()) }
        self.load();
    }
}

fn fits((name, exec): &(String, String), id: &str, title: &str) -> bool {
    let stem = id.strip_suffix(".desktop").unwrap_or(id);
    let short = stem.rsplit('.').next().unwrap_or(stem);
    [name.as_str(), exec].iter().any(|n| !n.is_empty() && (n.eq_ignore_ascii_case(stem) || n.eq_ignore_ascii_case(short))) || name.eq_ignore_ascii_case(title)
}

fn without(t: &str, id: &str, name: &str) -> Option<String> {
    let (mut o, mut at) = (String::with_capacity(t.len()), 0);
    for (_, inside, place) in each(t) {
        let ours = |a: &str| { let a = a.split('>').next().unwrap_or_default(); fits(&(text(word(a, "name").unwrap_or_default()), command(&text(word(a, "exec").unwrap_or_default()))), id, name) };
        let apps: Vec<&str> = inside.split("<bookmark:application ").skip(1).collect();
        if !apps.iter().any(|a| ours(a)) { continue }
        o += &t[at..place.start];
        at = place.end;
        if apps.iter().all(|a| ours(a)) { continue }
        // others had it too
        let mut parts = t[place].split("<bookmark:application ");
        o += parts.next()?;
        for a in parts {
            if ours(a) { o += a.split_once('>')?.1.trim_start_matches("</bookmark:application>") } else { o += "<bookmark:application "; o += a }
        }
    }
    (at > 0).then(|| o + &t[at..])
}

fn places(t: &str) -> Vec<Place> {
    each(t).filter_map(|(mark, inside, _)| {
        if inside.contains("<IsHidden>true") { return None }
        let url = text(word(mark, "href")?);
        let icon = inside.split_once("<bookmark:icon ").and_then(|i| word(&format!(" {}", i.1), "name")).unwrap_or("folder").into();
        // devices have no address of their own here
        (!url.is_empty()).then(|| Some(Place { name: title(inside)?, url, icon }))?
    }).take(20).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: &str = r#"<?xml version="1.0"?>
<xbel><bookmark href="file:///a/old%20one.txt" added="1" modified="2026-01-01T00:00:00Z" visited="2026-01-01T00:00:00Z"><info><metadata><bookmark:applications>
<bookmark:application name="org.kde.kate" exec="&apos;kate %u&apos;" modified="x" count="1"/><bookmark:application name="Text Editor" exec="'gedit %u'" count="2"/></bookmark:applications></metadata></info></bookmark>
<bookmark href="file:///a/x&amp;y.txt" visited="2026-02-01T00:00:00Z"><title>New &lt;one&gt;</title><info><metadata><bookmark:applications><bookmark:application name="kate" exec="'kate'"></bookmark:application></bookmark:applications></metadata></info></bookmark>
<bookmark href="file:///secret" visited="2026-03-01T00:00:00Z"><info><metadata><bookmark:private/><bookmark:applications><bookmark:application name="kate" exec="'kate'"/></bookmark:applications></metadata></info></bookmark>
<bookmark href="trash:/"/></xbel>"#;
    #[test]
    fn what_was_used() {
        let mut r = Recents { all: read(T), places: vec![] };
        assert_eq!(r.of("org.kde.kate.desktop", "Kate").map(|r| (r.name.as_str(), r.url.as_str())).collect::<Vec<_>>(), [("New <one>", "file:///a/x&y.txt"), ("old one.txt", "file:///a/old%20one.txt")]);
        assert_eq!(r.of("gedit.desktop", "x").count(), 1);
        assert_eq!(r.of("firefox.desktop", "Firefox").count(), 0);
        r.all = read(&without(T, "org.kde.kate.desktop", "Kate").unwrap());
        assert_eq!((r.of("kate", "").count(), r.of("gedit", "").count()), (0, 1));
        assert!(without(T, "firefox", "Firefox").is_none());
        assert!(read("<bookmark href=\"a").is_empty() && read("<bookmark href='&#x;&#65;&'></bookmark>")[0].url == "&#x;A&");
    }
    #[test]
    fn where_to() {
        let p = places(r#"<bookmark href="file:///home/x"><title>Home</title><info><metadata><bookmark:icon name="user-home"/></metadata></info></bookmark><bookmark href="file:///b"><title>B</title><info><metadata><IsHidden>true</IsHidden></metadata></info></bookmark>"#);
        assert_eq!(p, [Place { name: "Home".into(), url: "file:///home/x".into(), icon: "user-home".into() }]);
    }
}
