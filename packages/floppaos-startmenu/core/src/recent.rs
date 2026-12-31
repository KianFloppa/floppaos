// SPDX-License-Identifier: GPL-3.0-or-later
//! Files that were used last (recently-used.xbel, written by GTK and KDE apps).

use crate::files;
use std::path::PathBuf;

const KEPT: usize = 60;

#[derive(Debug, PartialEq, Clone)]
pub struct Recent { pub name: String, pub url: String, when: String }

pub fn file() -> PathBuf { files::data().join("recently-used.xbel") }

/// The words of a mark: <bookmark href="..." visited='...'>
fn word<'a>(mark: &'a str, key: &str) -> Option<&'a str> {
    mark.match_indices(key).filter(|(i, _)| *i == 0 || mark[..*i].ends_with(char::is_whitespace)).find_map(|(i, _)| {
        let v = mark[i + key.len()..].strip_prefix('=')?;
        let q = v.chars().next().filter(|q| "\"'".contains(*q))?;
        v[1..].split(q).next()
    })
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
        let when = word(mark, "modified").max(word(mark, "visited")).unwrap_or_default().into();
        Some(Recent { name: title(inside).unwrap_or(if last.is_empty() { url.clone() } else { last }), url, when })
    }).collect();
    // the times are written so that they sort like words
    all.sort_by(|a, b| b.when.cmp(&a.when));
    all.truncate(KEPT);
    all
}

/// KDE: "do not remember anything"
fn wanted() -> bool {
    let i = files::read("kactivitymanagerd-pluginsrc");
    i.get("Plugin-org.kde.ActivityManager.Resources.Scoring").and_then(|g| g.get("what-to-remember")).is_none_or(|v| v != "2")
}

/// Only files that are still there. A drive that sleeps does not hold the menu up
pub fn load() -> Vec<Recent> {
    if !wanted() { return vec![] }
    let all = std::fs::read_to_string(file()).map(|t| read(&t)).unwrap_or_default();
    files::soon({ let all = all.clone(); move || all.into_iter().filter(|r| files::from_url(&r.url).is_some_and(|p| std::fs::metadata(p).is_ok_and(|m| m.is_file()))).collect() }).unwrap_or_default()
}

/// One file, or all with ""
pub fn forget(url: &str) {
    let Ok(t) = std::fs::read_to_string(file()) else { return };
    let part = file().with_extension("floppaos");
    use std::os::unix::fs::OpenOptionsExt;
    let done = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&part).and_then(|mut f| std::io::Write::write_all(&mut f, without(&t, url).as_bytes())).and_then(|()| std::fs::rename(&part, file()));
    if let Err(e) = done { eprintln!("start: {}: {e}", file().display()) }
}
fn without(t: &str, url: &str) -> String {
    let (mut o, mut at) = (String::with_capacity(t.len()), 0);
    for (mark, _, place) in each(t) {
        if url.is_empty() || word(mark, "href").is_some_and(|h| text(h) == url) { o += &t[at..place.start]; at = place.end; }
    }
    o + &t[at..]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_was_used() {
        let t = r#"<xbel><bookmark href="file:///a/old%20one.txt" visited="2026-01-01T00:00:00Z"><info/></bookmark><bookmark href="file:///a/x&amp;y.txt" visited="2026-02-01T00:00:00Z"><title>New</title></bookmark><bookmark href="file:///s" visited="2026-03-01T00:00:00Z"><bookmark:private/></bookmark></xbel>"#;
        let names = |t: &str| read(t).into_iter().map(|r| r.name).collect::<Vec<_>>();
        assert_eq!(names(t), ["New", "old one.txt"]);
        assert_eq!(names(&without(t, "file:///a/x&y.txt")), ["old one.txt"]);
        assert_eq!(without(t, ""), "<xbel></xbel>");
    }
}
