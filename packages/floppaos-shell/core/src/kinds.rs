// SPDX-License-Identifier: GPL-3.0-or-later
//! What kind of file something is, which icon that has, and which apps open it. From the lists that every Linux has (shared-mime-info, mimeapps.list).
use crate::{files, launch};
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::sync::OnceLock;

#[derive(Default)]
struct Known { whole: HashMap<String, String>, ends: HashMap<String, (i32, String)>, above: HashMap<String, Vec<String>>, icons: HashMap<String, String> }
fn known() -> &'static Known {
    static K: OnceLock<Known> = OnceLock::new();
    K.get_or_init(|| {
        let mut k = Known::default();
        for d in files::data_dirs().iter().rev() {
            let t = |f: &str| std::fs::read_to_string(d.join("mime").join(f)).unwrap_or_default();
            for l in t("globs2").lines().filter(|l| !l.starts_with('#')) {
                let mut p = l.split(':');
                let (Some(n), Some(m), Some(g)) = (p.next().and_then(|n| n.parse::<i32>().ok()), p.next(), p.next()) else { continue };
                if let Some(e) = g.strip_prefix("*.").filter(|e| !e.contains(['*', '[', '?'])) { let e = e.to_lowercase(); if k.ends.get(&e).is_none_or(|o| o.0 <= n) { k.ends.insert(e, (n, m.into())); } }
                else if !g.contains(['*', '[', '?']) { k.whole.insert(g.to_lowercase(), m.into()); }
            }
            for l in t("subclasses").lines() { if let Some((a, b)) = l.split_once(' ') { k.above.entry(a.into()).or_default().push(b.into()) } }
            for f in ["generic-icons", "icons"] { for l in t(f).lines() { if let Some((a, b)) = l.split_once(':') { k.icons.insert(format!("{f}{a}"), b.into()); } } }
        }
        k
    })
}
fn by_name(name: &str) -> Option<String> {
    let (k, n) = (known(), name.to_lowercase());
    if let Some(m) = k.whole.get(&n) { return Some(m.clone()) }
    // "a.tar.gz": the longest end that is known
    n.match_indices('.').find_map(|(i, _)| k.ends.get(&n[i + 1..])).map(|m| m.1.clone())
}
pub fn of(f: &Path) -> String {
    if f.is_dir() { return "inode/directory".into() }
    if let Some(m) = f.file_name().and_then(|n| by_name(&n.to_string_lossy())) { return m }
    let mut b = [0; 1024];
    // only a normal file: reading a pipe would wait for ever
    let n = if f.is_file() { std::fs::File::open(f).and_then(|mut f| f.read(&mut b)).unwrap_or(0) } else { 0 };
    let b = &b[..n];
    for (s, m) in [(&b"\x7fELF"[..], "application/x-executable"), (b"#!", "application/x-shellscript"), (b"\x89PNG", "image/png"), (b"\xff\xd8\xff", "image/jpeg"), (b"GIF8", "image/gif"), (b"%PDF", "application/pdf"), (b"PK\x03\x04", "application/zip")] { if b.starts_with(s) { return m.into() } }
    let text = std::str::from_utf8(b).map_or_else(|e| e.error_len().is_none(), |_| true) && !b.contains(&0);
    if text { "text/plain" } else { "application/octet-stream" }.into()
}
/// Names of icons for it, the best first
pub fn icons(m: &str) -> Vec<String> {
    let k = known();
    let mut l: Vec<String> = k.icons.get(&format!("icons{m}")).cloned().into_iter().collect();
    if m == "inode/directory" { l.push("folder".into()) }
    l.push(m.replace('/', "-"));
    l.extend(k.icons.get(&format!("generic-icons{m}")).cloned());
    l.push(format!("{}-x-generic", m.split('/').next().unwrap_or_default()));
    for a in k.above.get(m).into_iter().flatten() { l.push(a.replace('/', "-")) }
    l.push("unknown".into());
    l
}

#[derive(Clone, PartialEq, Debug)]
pub struct App { pub id: String, pub name: String, pub icon: String }
fn app(id: &str) -> Option<App> {
    let mut i = files::Ini::default();
    files::parse(&std::fs::read_to_string(launch::file(id)?).ok()?, &mut i);
    let g = i.get("Desktop Entry")?;
    if files::yes(g.get("Hidden"), false) || !g.contains_key("Exec") { return None }
    let name = files::languages().iter().find_map(|l| g.get(&format!("Name[{l}]"))).or(g.get("Name")).cloned().unwrap_or(id.into());
    Some(App { id: id.into(), name, icon: g.get("Icon").cloned().unwrap_or_default() })
}
/// It and everything that it also is: a program's source is also text
fn line(m: &str) -> Vec<String> {
    let (mut l, mut i) = (vec![m.to_string()], 0);
    while i < l.len() { for a in known().above.get(&l[i]).into_iter().flatten() { if !l.contains(a) { l.push(a.clone()) } } i += 1 }
    if m.starts_with("text/") && !l.iter().any(|x| x == "text/plain") { l.push("text/plain".into()) }
    l
}
/// The apps for this kind, the one that opens it first
pub fn apps(m: &str) -> Vec<App> {
    let now: Vec<String> = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().split(':').filter(|d| !d.is_empty()).map(|d| format!("{}-mimeapps.list", d.to_lowercase())).chain(["mimeapps.list".into()]).collect();
    let read = |f: std::path::PathBuf| { let mut i = files::Ini::default(); files::parse(&std::fs::read_to_string(f).unwrap_or_default(), &mut i); i };
    let chosen: Vec<files::Ini> = files::config_dirs().into_iter().chain(files::data_dirs().into_iter().map(|d| d.join("applications"))).flat_map(|d| now.iter().map(move |n| d.join(n)).collect::<Vec<_>>()).filter(|f| f.exists()).map(read).collect();
    let all: Vec<files::Ini> = files::data_dirs().iter().map(|d| read(d.join("applications/mimeinfo.cache"))).collect();
    let mut l: Vec<String> = vec![];
    let get = |i: &files::Ini, g: &str, m: &str| i.get(g).and_then(|g| g.get(m)).map(|v| files::list(v, ';')).unwrap_or_default();
    for m in line(m) {
        for g in ["Default Applications", "Added Associations"] { for i in &chosen { l.extend(get(i, g, &m)) } }
        let gone: Vec<String> = chosen.iter().flat_map(|i| get(i, "Removed Associations", &m)).collect();
        l.extend(all.iter().flat_map(|i| get(i, "MIME Cache", &m)).filter(|a| !gone.contains(a)));
    }
    let mut seen = std::collections::HashSet::new();
    l.into_iter().filter(|a| seen.insert(a.clone())).filter_map(|a| app(&a)).take(20).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kinds() {
        if !Path::new("/usr/share/mime/globs2").exists() { return }
        assert_eq!((by_name("A.PNG").unwrap(), by_name("x.tar.gz").unwrap(), by_name("none")), ("image/png".into(), "application/x-compressed-tar".into(), None));
        assert!(icons("image/png").contains(&"image-x-generic".to_string()));
        assert!(line("text/x-python").contains(&"text/plain".to_string()));
        assert_eq!(of(Path::new("/usr")), "inode/directory");
    }
}
