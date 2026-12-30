// SPDX-License-Identifier: GPL-3.0-or-later
//! What was copied. It lies in files, in a folder that only this user can read; in memory is just what a list shows.

use serde_json::{Value, json};
use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// All pictures and texts together; and how much of a text the list has
const ALL: u64 = 256 << 20;
const SHOWN: usize = 300;

#[derive(Clone, Debug)]
pub struct Clip {
    pub id: u64,
    pub kind: &'static str,
    /// the first words, or the names of the files
    pub text: String,
    pub more: bool,
    pub pin: bool,
    pub size: u64,
    pub wide: u32,
    pub high: u32,
    sum: u64,
    /// the kinds that it can be pasted as; the data of number 2 is in the file "2"
    pub types: Vec<String>,
}

pub struct Store {
    dir: PathBuf,
    /// the newest first
    pub clips: Vec<Clip>,
    next: u64,
}

fn sum(d: &[u8]) -> u64 { d.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3)) }
fn write(p: &Path, d: &[u8]) -> io::Result<()> {
    use io::Write;
    fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(p)?.write_all(d)
}
fn folder(p: &Path) -> io::Result<()> { fs::DirBuilder::new().mode(0o700).recursive(true).create(p) }

/// The first words in one line
pub fn short(t: &str) -> (String, bool) {
    let mut o = String::new();
    for w in t.split_whitespace() {
        if !o.is_empty() {
            o.push(' ');
        }
        o.extend(w.chars().filter(|c| !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).take(SHOWN + 1));
        if o.chars().count() > SHOWN {
            return (o.chars().take(SHOWN).collect(), true);
        }
    }
    (o, false)
}

/// "file:///home/a%20b" is "a b"
fn file_names(list: &str) -> Vec<String> {
    list.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| {
        let end = l.trim_end_matches('/').rsplit('/').next().unwrap_or(l).as_bytes();
        let (mut o, mut i) = (vec![], 0);
        while i < end.len() {
            let hex = (end[i] == b'%').then(|| end.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
            o.push(hex.unwrap_or(end[i]));
            i += if hex.is_some() { 3 } else { 1 };
        }
        String::from_utf8_lossy(&o).into_owned()
    }).collect()
}

fn png_size(d: &[u8]) -> (u32, u32) {
    let n = |i: usize| d.get(i..i + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    if d.starts_with(b"\x89PNG") { (n(16), n(20)) } else { (0, 0) }
}

impl Store {
    pub fn open(dir: PathBuf) -> Store {
        let _ = folder(&dir);
        let mut s = Store { dir, clips: vec![], next: 1 };
        let old = fs::read(s.dir.join("list")).ok().and_then(|t| serde_json::from_slice::<Value>(&t).ok()).unwrap_or_default();
        for c in old.as_array().into_iter().flatten() {
            let t = |k: &str| c[k].as_str().unwrap_or("").to_string();
            let n = |k: &str| c[k].as_u64().unwrap_or(0);
            let kind = match c["kind"].as_str() { Some("picture") => "picture", Some("files") => "files", _ => "text" };
            let clip = Clip { id: n("id"), kind, text: t("text"), more: c["more"] == true, pin: c["pin"] == true, size: n("size"), wide: n("wide") as u32, high: n("high") as u32, sum: n("sum"), types: c["types"].as_array().into_iter().flatten().filter_map(|t| t.as_str().map(String::from)).collect() };
            if clip.id > 0 && !clip.types.is_empty() && s.path(clip.id, 0).is_file() {
                s.next = s.next.max(clip.id + 1);
                s.clips.push(clip);
            }
        }
        // what no list knows
        for d in fs::read_dir(&s.dir).into_iter().flatten().flatten() {
            if d.file_name().to_str().and_then(|n| n.parse::<u64>().ok()).is_some_and(|n| !s.clips.iter().any(|c| c.id == n)) {
                let _ = fs::remove_dir_all(d.path());
            }
        }
        s
    }

    pub fn path(&self, id: u64, n: usize) -> PathBuf { self.dir.join(id.to_string()).join(n.to_string()) }
    pub fn find(&self, id: u64) -> Option<usize> { self.clips.iter().position(|c| c.id == id) }

    fn save(&self) {
        let l: Vec<Value> = self.clips.iter().map(|c| json!({"id": c.id, "kind": c.kind, "text": c.text, "more": c.more, "pin": c.pin, "size": c.size, "wide": c.wide, "high": c.high, "sum": c.sum, "types": c.types})).collect();
        let new = self.dir.join("list.new");
        if write(&new, Value::from(l).to_string().as_bytes()).is_ok() {
            let _ = fs::rename(new, self.dir.join("list"));
        }
    }

    /// Something was copied: (kind, data), the most important one first. The same once more only goes to the top
    pub fn add(&mut self, data: &[(String, Vec<u8>)], most: usize) -> Option<u64> {
        let (first, d) = data.first()?;
        let s = sum(d);
        if let Some(i) = self.clips.iter().position(|c| c.sum == s && c.types[0] == *first) {
            let c = self.clips.remove(i);
            let id = c.id;
            self.clips.insert(0, c);
            self.save();
            return Some(id);
        }
        let id = self.next;
        folder(&self.dir.join(id.to_string())).ok()?;
        for (n, (_, d)) in data.iter().enumerate() {
            if let Err(e) = write(&self.path(id, n), d) {
                eprintln!("clipboard: {e}");
                let _ = fs::remove_dir_all(self.dir.join(id.to_string()));
                return None;
            }
        }
        self.next += 1;
        let words = String::from_utf8_lossy(d);
        let (kind, (text, more)) = if first.starts_with("image/") { ("picture", Default::default()) } else if first == "text/uri-list" { ("files", short(&file_names(&words).join(", "))) } else { ("text", short(&words)) };
        let (wide, high) = png_size(d);
        self.clips.insert(0, Clip { id, kind, text, more, pin: false, size: data.iter().map(|d| d.1.len() as u64).sum(), wide, high, sum: s, types: data.iter().map(|d| d.0.clone()).collect() });
        self.trim(most);
        self.save();
        Some(id)
    }

    /// Only as many as wanted, and not too much together. What is pinned stays, and so does the newest
    pub fn trim(&mut self, most: usize) {
        let mut all: u64 = self.clips.iter().map(|c| c.size).sum();
        let mut free = self.clips.iter().filter(|c| !c.pin).count();
        for i in (1..self.clips.len()).rev() {
            if !self.clips[i].pin && (free > most.max(1) || all > ALL) {
                let c = self.clips.remove(i);
                (free, all) = (free - 1, all - c.size);
                let _ = fs::remove_dir_all(self.dir.join(c.id.to_string()));
            }
        }
    }

    pub fn pin(&mut self, id: u64, on: bool) {
        if let Some(i) = self.find(id) {
            self.clips[i].pin = on;
            self.save();
        }
    }
    pub fn top(&mut self, id: u64) {
        if let Some(i) = self.find(id) {
            self.clips[..=i].rotate_right(1);
            self.save();
        }
    }
    pub fn delete(&mut self, id: u64) {
        if let Some(i) = self.find(id) {
            self.clips.remove(i);
            let _ = fs::remove_dir_all(self.dir.join(id.to_string()));
            self.save();
        }
    }
    /// All that is not pinned
    pub fn clear(&mut self) {
        for c in self.clips.extract_if(.., |c| !c.pin) {
            let _ = fs::remove_dir_all(self.dir.join(c.id.to_string()));
        }
        self.save();
    }
    pub fn text(&self, id: u64) -> Option<String> {
        let c = &self.clips[self.find(id)?];
        (c.kind == "text").then(|| fs::read(self.path(id, 0)).ok().map(|d| String::from_utf8_lossy(&d).into_owned())).flatten()
    }
    /// Those with these words anywhere in them
    pub fn search(&self, words: &str) -> Vec<u64> {
        let w = words.to_lowercase();
        let has = |c: &&Clip| c.text.to_lowercase().contains(&w) || (c.kind == "picture" && "picture".contains(&w)) || (c.more && c.size < 4 << 20 && self.text(c.id).is_some_and(|t| t.to_lowercase().contains(&w)));
        self.clips.iter().filter(has).map(|c| c.id).collect()
    }
    /// To another folder: the history is kept after signing out from now on, or not any more
    pub fn go(&mut self, dir: PathBuf) {
        if dir == self.dir {
            return;
        }
        let mut new = Store::open(dir);
        for c in new.clips.drain(..) {
            let _ = fs::remove_dir_all(new.dir.join(c.id.to_string()));
        }
        for c in &self.clips {
            let to = new.dir.join(c.id.to_string());
            let _ = folder(&to);
            (0..c.types.len()).for_each(|n| { let _ = fs::copy(self.path(c.id, n), to.join(n.to_string())); });
        }
        let _ = fs::remove_dir_all(&self.dir);
        self.dir = new.dir;
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t(s: &str) -> Vec<(String, Vec<u8>)> { vec![("text/plain".into(), s.into())] }
    #[test]
    fn a_list() {
        let d = std::env::temp_dir().join(format!("clip-{}", std::process::id()));
        let mut s = Store::open(d.clone());
        let a = s.add(&t("one\n  two"), 3).unwrap();
        assert_eq!(s.clips[0].text, "one two");
        s.pin(a, true);
        for i in 0..5 { s.add(&t(&format!("n{i}")), 3).unwrap(); }
        assert_eq!(s.clips.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["n4", "n3", "n2", "one two"]);
        assert_eq!(s.add(&t("n3"), 3), Some(s.clips[0].id));
        assert_eq!(s.search("TWO"), [a]);
        s.add(&[("text/uri-list".into(), b"file:///a/b%20c\r\nfile:///d/".to_vec())], 9).unwrap();
        assert_eq!((s.clips[0].kind, s.clips[0].text.as_str()), ("files", "b c, d"));
        s.clear();
        let s2 = Store::open(d.clone());
        assert_eq!(s2.clips.iter().map(|c| c.id).collect::<Vec<_>>(), [a]);
        assert_eq!(fs::read_dir(&d).unwrap().count(), 2);
        let _ = fs::remove_dir_all(d);
    }
    #[test]
    fn words() { assert_eq!(short(&"a".repeat(1000)), ("a".repeat(300), true)); assert_eq!(file_names("#x\nfile:///100%"), ["100%"]); }
}
