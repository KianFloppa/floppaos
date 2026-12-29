// Which app a process belongs to: the entries of the start menu, and the names the desktop gives to groups of processes. For update.rs
// and app-limits.rs. SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::{env, fs};

pub fn text(p: &Path) -> Option<String> { fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned()) }
/// Where entries are, the first one counts
pub fn folders() -> Vec<PathBuf> {
    if let Ok(e) = env::var("FLOPPAOS_ENTRIES") { return e.split(':').map(PathBuf::from).collect() }
    let share = env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()).map_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/share"), PathBuf::from);
    vec![share.join("applications"), share.join("flatpak/exports/share/applications"), "/usr/local/share/applications".into(), "/usr/share/applications".into(), "/var/lib/flatpak/exports/share/applications".into()]
}
pub struct Entry {
    pub name: String, pub icon: String, pub command: String,
    /// it opens one page or one thing of the program ("systemsettings kcm_x"), not just the program
    pub part: bool,
}
pub fn base(p: &str) -> &str { p.rsplit('/').next().unwrap_or(p) }
/// A start menu entry that is shown
pub fn entry(id: &str, all: &[PathBuf]) -> Option<Entry> {
    let t = all.iter().find_map(|f| text(&f.join(format!("{id}.desktop"))))?;
    let mut d: HashMap<&str, &str> = HashMap::new();
    d.extend(t.split("\n[").next()?.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('=')));
    if d.get("NoDisplay") == Some(&"true") || d.get("Hidden") == Some(&"true") { return None }
    // for other desktops only
    let kde = |k: &str| d.get(k).map(|v| v.split(';').any(|x| x == "KDE"));
    if kde("NotShowIn") == Some(true) || kde("OnlyShowIn") == Some(false) { return None }
    let mut line = d.get("Exec").unwrap_or(&"").split_whitespace();
    let command = line.next().unwrap_or("").trim_matches('"');
    let part = line.any(|w| !w.starts_with(['%', '-']));
    Some(Entry { part, name: d.get("Name").unwrap_or(&id).to_string(), icon: d.get("Icon").unwrap_or(&"").to_string(), command: base(command).into() })
}
/// The entry that starts a program: its name -> id
pub fn by_command(all: &[PathBuf]) -> HashMap<String, String> {
    let files = all.iter().rev().flat_map(|f| fs::read_dir(f).into_iter().flatten().flatten()).filter_map(|f| f.file_name().to_str()?.strip_suffix(".desktop").map(String::from));
    let mut found: Vec<(bool, String, String)> = files.filter_map(|id| { let e = entry(&id, all)?; Some((!e.part, e.command, id)) }).collect();
    // the entry of the program itself comes last and stays
    found.sort_by_key(|x| x.0);
    found.into_iter().map(|(_, c, id)| (c, id)).collect()
}
/// "/a/app-org.kde.konsole@12ab.service/tab" was started from the start menu or taskbar as org.kde.konsole
pub fn app_of(group: &str) -> String {
    let g = group.trim().rsplit('/').find(|g| g.starts_with("app-") || g.starts_with("dbus-:")).unwrap_or("");   // tabs have groups inside
    let g = g.strip_prefix("app-").or_else(|| g.split_once('-')?.1.split_once('-').map(|x| x.1)).unwrap_or("");   // dbus-:1.2-org.kde.x@0.service
    let g = g.strip_prefix("flatpak-").unwrap_or(g);
    let name = if let Some(s) = g.strip_suffix(".service") { s.rsplit_once('@').map(|x| x.0) } else { g.strip_suffix(".scope").and_then(|s| s.rsplit_once('-')).filter(|x| !x.1.is_empty() && x.1.bytes().all(|b| b.is_ascii_digit())).map(|x| x.0) };
    let mut parts = name.unwrap_or("").split("\\x");
    let first = parts.next().unwrap_or("").to_string();
    parts.fold(first, |all, p| match p.get(..2).and_then(|h| u8::from_str_radix(h, 16).ok()) { Some(c) => format!("{all}{}{}", c as char, &p[2..]), None => format!("{all}\\x{p}") })
}
