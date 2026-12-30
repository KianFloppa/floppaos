// SPDX-License-Identifier: GPL-3.0-or-later
//! KDE's and the start menu's files: where they are, how they are written.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

/// Group ("Applications][firefox"), key, value
pub type Ini = HashMap<String, HashMap<String, String>>;

pub fn parse(t: &str, into: &mut Ini) {
    let mut group = String::new();
    for l in t.lines().map(str::trim) {
        if let Some(g) = l.strip_prefix('[').and_then(|g| g.rfind(']').map(|e| &g[..e])) {
            group = plain(g);
        } else if let Some((k, v)) = l.split_once('=').filter(|_| !l.starts_with('#')) {
            // "Key[$i]" is a fixed one, "Key[$e]" has names of folders in it
            let k = k.trim().split("[$").next().unwrap_or_default();
            into.entry(group.clone()).or_default().insert(k.into(), plain(v.trim()));
        }
    }
}

/// Without the marks for line ends and letters that a file cannot hold
pub fn plain(t: &str) -> String {
    let (mut o, mut c) = (String::with_capacity(t.len()), t.chars());
    while let Some(x) = c.next() {
        if x != '\\' {
            o.push(x);
            continue;
        }
        match c.next() {
            Some('n') => o.push('\n'),
            Some('t') => o.push('\t'),
            Some('s') => o.push(' '),
            Some('x') => {
                let h: String = c.by_ref().take(2).collect();
                o.push(u8::from_str_radix(&h, 16).map_or('?', char::from));
            }
            // what a list or a command needs stays for the one who reads that
            Some(x @ (',' | ';' | '"')) => o.extend(['\\', x]),
            Some(x) => o.push(x),
            None => {}
        }
    }
    o
}

/// A list of KDE's: "a,b\,c" is two
pub fn list(t: &str, between: char) -> Vec<String> {
    let (mut all, mut now, mut c) = (vec![], String::new(), t.chars());
    while let Some(x) = c.next() {
        match x {
            '\\' => now.extend(c.next()),
            x if x == between => all.push(std::mem::take(&mut now)),
            x => now.push(x),
        }
    }
    all.push(now);
    all.retain(|t| !t.is_empty());
    all
}

pub fn yes(v: Option<&String>, or: bool) -> bool { v.map_or(or, |v| ["true", "1", "yes", "on"].contains(&v.to_ascii_lowercase().as_str())) }

pub fn home() -> PathBuf { std::env::var_os("HOME").map_or_else(|| "/".into(), PathBuf::from) }
fn dir(name: &str, or: &str) -> PathBuf { std::env::var_os(name).filter(|d| !d.is_empty()).map_or_else(|| home().join(or), PathBuf::from) }
pub fn config() -> PathBuf { dir("XDG_CONFIG_HOME", ".config") }
pub fn data() -> PathBuf { dir("XDG_DATA_HOME", ".local/share") }
fn dirs(name: &str, or: &str) -> Vec<PathBuf> { std::env::var(name).ok().filter(|d| !d.is_empty()).unwrap_or_else(|| or.into()).split(':').filter(|d| !d.is_empty()).map(PathBuf::from).collect() }
/// The user's own first
pub fn data_dirs() -> Vec<PathBuf> { std::iter::once(data()).chain(dirs("XDG_DATA_DIRS", "/usr/local/share:/usr/share")).collect() }
pub fn config_dirs() -> Vec<PathBuf> { std::iter::once(config()).chain(dirs("XDG_CONFIG_DIRS", "/etc/xdg")).collect() }

/// One of KDE's files, the user's own counts most
pub fn read(name: &str) -> Ini {
    let mut all = Ini::new();
    for d in config_dirs().iter().rev() {
        if let Ok(t) = std::fs::read_to_string(d.join(name)) {
            parse(&t, &mut all);
        }
    }
    all
}

/// "file:///a%20b" and "/a b"
pub fn from_url(u: &str) -> Option<String> {
    let p = u.strip_prefix("file://").map(|p| p.strip_prefix("localhost").unwrap_or(p))?;
    p.starts_with('/').then(|| percent(p))
}
pub fn percent(t: &str) -> String {
    let (b, mut o, mut i) = (t.as_bytes(), vec![], 0);
    while i < b.len() {
        match (b[i], t.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(n)) => { o.push(n); i += 3; }
            (n, _) => { o.push(n); i += 1; }
        }
    }
    String::from_utf8_lossy(&o).into_owned()
}
pub fn to_url(p: &str) -> String {
    let mut o = String::from("file://");
    for b in p.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~!$&'()+=:@".contains(&b) { o.push(b.into()) } else { o += &format!("%{b:02X}") }
    }
    o
}

/// Files of a process that hangs, or on a disk that sleeps, can take for ever: then it is as if they were not there
pub fn soon<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (say, hear) = std::sync::mpsc::sync_channel(1);
    std::thread::Builder::new().stack_size(128 << 10).spawn(move || drop(say.send(f()))).ok()?;
    hear.recv_timeout(Duration::from_millis(250)).ok()
}

/// The languages of the user, the first counts most: "de_DE", "de"
pub fn languages() -> Vec<String> {
    let l = ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.is_empty()).unwrap_or_default();
    let mut out = vec![];
    for l in l.split(':') {
        let l = l.split(['.', '@']).next().unwrap_or_default();
        out.push(l.to_string());
        out.extend(l.split_once('_').map(|s| s.0.to_string()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words() {
        let mut i = Ini::new();
        parse("[A][b\\x5dc]\nk[$i]=1\n#x=2\n l = a\\sb\\\\,c \n", &mut i);
        assert_eq!((i["A][b]c"]["k"].as_str(), i["A][b]c"]["l"].as_str()), ("1", "a b\\,c"));
        assert_eq!(list("a,b\\,c,,d", ','), ["a", "b,c", "d"]);
        assert_eq!(from_url("file:///a%20b%zz").as_deref(), Some("/a b%zz"));
        assert_eq!((from_url("http://x"), from_url(&to_url("/ü #?%"))), (None, Some("/ü #?%".into())));
        assert_eq!(soon(|| 5), Some(5));
        assert_eq!(soon(|| std::thread::sleep(Duration::from_secs(2))), None);
    }
}
