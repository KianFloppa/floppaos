// SPDX-License-Identifier: GPL-3.0-or-later
//! What lies in a folder: read once, then only what inotify names is looked at again. A name is bytes for Linux; it is carried around as a key, in which
//! every byte that could be misread (line breaks, quotes, percent signs, anything that is no UTF-8) is written as %XX.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub fn key(name: &OsStr) -> String { escape(name.as_bytes(), |b| b.is_ascii_alphanumeric() || b"-._~ ()+,=@&!$;:".contains(&b)) }
/// The way KDE writes a name into its settings: readable, only what would be misread in an address is escaped
pub fn kde(name: &OsStr) -> String {
    match name.to_str() {
        Some(t) => t.chars().map(|c| if matches!(c, '%' | '#' | '?' | '\u{7f}') || c.is_ascii_control() { format!("%{:02X}", c as u32) } else { c.to_string() }).collect(),
        None => escape(name.as_bytes(), |b| b.is_ascii_graphic() && !b"%#?".contains(&b) || b == b' '),
    }
}
fn escape(b: &[u8], plain: impl Fn(u8) -> bool) -> String {
    b.iter().map(|b| if plain(*b) { (*b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
/// Back from both ways. Nothing when it could leave the folder
pub fn name(key: &str) -> Option<OsString> {
    let (b, mut out, mut i) = (key.as_bytes(), vec![], 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    (!out.is_empty() && out != b"." && out != b".." && !out.contains(&b'/') && !out.contains(&0)).then(|| OsString::from_vec(out))
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct File {
    pub dir: bool,
    pub link: bool,
    /// a link to nothing
    pub broken: bool,
    pub size: u64,
    pub time: i64,
    /// from inside of a starter (.desktop)
    pub title: String,
    pub icon: String,
    pub kind: String,
    pub url: String,
}

impl File {
    pub fn look(path: &Path) -> Option<File> {
        let own = std::fs::symlink_metadata(path).ok()?;
        let link = own.file_type().is_symlink();
        let to = if link { std::fs::metadata(path).ok() } else { Some(own.clone()) };
        let m = to.as_ref().unwrap_or(&own);
        let mut f = File { dir: m.is_dir(), link, broken: to.is_none(), size: m.len(), time: m.mtime(), ..File::default() };
        // only a normal file: opening a pipe would wait for ever
        if m.is_file() && path.extension() == Some(OsStr::new("desktop")) { f.starter(path) }
        Some(f)
    }
    fn starter(&mut self, path: &Path) {
        let mut t = vec![];
        if std::fs::File::open(path).and_then(|f| f.take(256 * 1024).read_to_end(&mut t)).is_err() { return }
        let lang = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|v| std::env::var(v).ok()).find(|v| !v.is_empty()).unwrap_or_default();
        let lang = lang.split(['.', '@']).next().unwrap_or("").to_string();
        let short = lang.split('_').next().unwrap_or("").to_string();
        let (mut here, mut best) = (false, 0);
        for l in String::from_utf8_lossy(&t).lines().map(str::trim) {
            if l.starts_with('[') { here = l == "[Desktop Entry]"; continue }
            let Some((k, v)) = l.split_once('=').filter(|_| here) else { continue };
            let (k, v) = (k.trim_end(), v.trim_start().replace("\\s", " ").replace("\\n", " ").replace("\\\\", "\\"));
            match k {
                "Icon" => self.icon = v,
                "Type" => self.kind = v,
                "URL" | "URL[$e]" => self.url = v,
                "Name" if best == 0 => self.title = v,
                _ => if let Some(l) = k.strip_prefix("Name[").and_then(|k| k.strip_suffix(']')) {
                    let n = if l == lang { 2 } else if l == short { 1 } else { 0 };
                    if n > best && !l.is_empty() { (best, self.title) = (n, v) }
                },
            }
        }
        self.title = self.title.chars().filter(|c| !c.is_control()).take(200).collect::<String>().trim().to_string();
    }
}

/// How the files are wanted
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Want { pub sort: i64, pub down: bool, pub dirs_first: bool, pub hidden: bool, pub filter: i64, pub pattern: String }

impl Want {
    pub fn shows(&self, name: &OsStr) -> bool {
        let n = name.to_string_lossy();
        if !self.hidden && n.starts_with('.') { return false }
        if self.filter == 0 || self.pattern.trim().is_empty() { return true }
        let n: Vec<char> = n.to_lowercase().chars().collect();
        let fits = self.pattern.to_lowercase().split_whitespace().any(|p| glob(&p.chars().collect::<Vec<_>>(), &n));
        fits == (self.filter == 1)
    }
    pub fn order(&self, a: (&OsString, &File), b: (&OsString, &File)) -> Ordering {
        let shown = |x: (&OsString, &File)| if x.1.title.is_empty() { x.0.to_string_lossy().into_owned() } else { x.1.title.clone() };
        let by_name = || natural(&shown(a), &shown(b)).then_with(|| a.0.cmp(b.0));
        let ext = |x: (&OsString, &File)| if x.1.dir { String::new() } else { Path::new(x.0).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() };
        let by = match self.sort { 2 => a.1.size.cmp(&b.1.size), 3 => ext(a).cmp(&ext(b)), 4 => a.1.time.cmp(&b.1.time), _ => Ordering::Equal }.then_with(by_name);
        let by = if self.down { by.reverse() } else { by };
        if self.dirs_first { b.1.dir.cmp(&a.1.dir).then(by) } else { by }
    }
}

fn glob(p: &[char], t: &[char]) -> bool {
    let (mut i, mut j, mut star) = (0, 0, None);
    while j < t.len() {
        if i < p.len() && p[i] == '*' { star = Some((i, j)); i += 1 }
        else if i < p.len() && (p[i] == '?' || p[i] == t[j]) { i += 1; j += 1 }
        else if let Some((s, k)) = star { star = Some((s, k + 1)); i = s + 1; j = k + 1 }
        else { return false }
    }
    p[i..].iter().all(|c| *c == '*')
}

/// "a2" before "a10", small and big letters alike
fn natural(a: &str, b: &str) -> Ordering {
    let (a, b): (Vec<char>, Vec<char>) = (a.to_lowercase().chars().collect(), b.to_lowercase().chars().collect());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i].is_ascii_digit() && b[j].is_ascii_digit() {
            let run = |t: &[char], mut n: usize| { while t.get(n) == Some(&'0') { n += 1 } let s = n; while t.get(n).is_some_and(char::is_ascii_digit) { n += 1 } (s, n) };
            let ((s, e), (t, f)) = (run(&a, i), run(&b, j));
            match (e - s).cmp(&(f - t)).then_with(|| a[s..e].cmp(&b[t..f])) { Ordering::Equal => (i, j) = (e, f), o => return o }
        } else {
            match a[i].cmp(&b[j]) { Ordering::Equal => { i += 1; j += 1 } o => return o }
        }
    }
    (a.len() - i).cmp(&(b.len() - j))
}

pub struct Folder { pub path: PathBuf, pub there: bool, pub all: BTreeMap<OsString, File> }

impl Folder {
    pub fn read(path: PathBuf) -> Folder {
        let l = std::fs::read_dir(&path);
        let there = l.is_ok();
        let all = l.into_iter().flatten().flatten().filter_map(|e| Some((e.file_name(), File::look(&e.path())?))).collect();
        Folder { path, there, all }
    }
    /// Looks at one again; says whether anything is different
    pub fn again(&mut self, name: &OsStr) -> bool {
        match File::look(&self.path.join(name)) {
            Some(f) => self.all.insert(name.into(), f.clone()) != Some(f),
            None => self.all.remove(name).is_some(),
        }
    }
}

/// The folder "Desktop" of the user, whatever it is called
pub fn desktop() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let conf = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
    let t = std::fs::read_to_string(conf.join("user-dirs.dirs")).unwrap_or_default();
    let p = t.lines().filter_map(|l| l.trim().strip_prefix("XDG_DESKTOP_DIR=")).last().map(|v| v.trim().trim_matches('"').replace("\\\"", "\"").replace("\\\\", "\\"));
    let p = match p.as_deref() {
        Some(p) if p.starts_with("$HOME") => home.join(p[5..].trim_start_matches('/')),
        Some(p) if p.starts_with('/') => PathBuf::from(p),
        _ => home.join("Desktop"),
    };
    // "$HOME/" means that there is none; a whole home full of icons is nobody's wish
    if p == home || p == home.join("") { home.join("Desktop") } else { p }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        for n in [&b"a b.txt"[..], b"a\nb", b"\"'`$(rm)", b"100%25.txt", b"#?&", b"\xff\xfe", "Übung 耳机.png".as_bytes(), b"-rf", b"..x", b"desktop:"] {
            let o = OsString::from_vec(n.to_vec());
            assert_eq!((name(&key(&o)), name(&kde(&o))), (Some(o.clone()), Some(o)), "{n:?}");
        }
        for bad in ["", ".", "..", "a/b", "%2F", "..%2Fx", "a%00"] { assert_eq!(name(bad), None, "{bad}") }
        assert_eq!((kde(OsStr::new("a b#1%.txt")), name("50% off")), ("a b%231%25.txt".into(), Some("50% off".into())));
    }
    #[test]
    fn order() {
        let mut l = ["a10", "B1", "a2", "a02b", "b01"]; l.sort_by(|a, b| natural(a, b)); assert_eq!(l, ["a2", "a02b", "a10", "B1", "b01"]);
        let w = |filter, p: &str| Want { filter, pattern: p.into(), ..Want::default() };
        assert!(w(1, "*.txt *.md").shows(OsStr::new("A.TXT")) && !w(2, "*.txt").shows(OsStr::new("a.txt")) && !w(1, "*.txt").shows(OsStr::new("a.png")) && w(0, "x").shows(OsStr::new("a")) && !w(0, "").shows(OsStr::new(".a")));
        assert!(glob(&['*', 'a', '*'], &['b', 'a']) && !glob(&['?'], &[]));
    }
}
