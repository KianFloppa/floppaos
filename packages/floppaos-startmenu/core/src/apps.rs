// SPDX-License-Identifier: GPL-3.0-or-later
//! The installed apps, the pages of System Settings, and which app opens web pages.

use crate::files::{self, Ini, list, parse, yes};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct App {
    /// "firefox.desktop"
    pub id: String,
    pub file: String,
    pub name: String,
    pub about: String,
    pub icon: String,
    pub kind: &'static str,
    /// more words to find it by, in small letters
    pub words: Vec<String>,
    pub actions: Vec<(String, String)>,
    /// a page of System Settings: only for the search
    pub page: String,
    /// when its file was written
    pub since: u64,
}

/// Technical tools that come with other packages. The search finds them
const QUIET: &[&str] = &["assistant", "designer", "linguist", "qdbusviewer", "qv4l2", "qvidcap", "stoken-gui", "stoken-gui-small", "lftp", "lstopo", "vim", "mpv", "avahi-discover", "bssh", "bvnc", "xterm", "uxterm", "cmake-gui", "kmenuedit", "org.kde.kmenuedit", "electron"];

const KINDS: &[(&str, &[&str])] = &[
    ("Games", &["Game"]), ("Internet", &["Network", "WebBrowser", "Chat"]), ("Sound and video", &["AudioVideo", "Audio", "Video"]), ("Pictures", &["Graphics"]), ("Office", &["Office"]),
    ("Developing", &["Development"]), ("Settings", &["Settings"]), ("System", &["System"]), ("Tools", &["Utility", "Education", "Science"]),
];

pub fn small(t: &str) -> String { t.to_lowercase().replace('ä', "a").replace('ö', "o").replace('ü', "u").replace('ß', "ss").replace(['é', 'è', 'ê'], "e").replace(['á', 'à'], "a") }

fn translated(m: &HashMap<String, String>, key: &str, languages: &[String]) -> String {
    languages.iter().find_map(|l| m.get(&format!("{key}[{l}]"))).or_else(|| m.get(key)).cloned().unwrap_or_default()
}
/// "a b" or a full path: is this program there
fn there(program: &str) -> bool {
    if program.contains('/') { return Path::new(program).exists() }
    std::env::var("PATH").unwrap_or_else(|_| "/usr/bin".into()).split(':').any(|d| Path::new(d).join(program).exists())
}

/// None: taken away on purpose, or not for this desktop
fn app(t: &str, id: String, languages: &[String], desktops: &[String]) -> Option<App> {
    let mut i = Ini::new();
    parse(t, &mut i);
    let m = i.get("Desktop Entry")?;
    let get = |k: &str| m.get(k).map(String::as_str).unwrap_or_default();
    let on = |k: &str| list(get(k), ';').iter().any(|d| desktops.contains(d));
    let page = get("Exec").trim().strip_prefix("systemsettings ").filter(|p| p.starts_with("kcm_") && !p.contains(' ')).unwrap_or_default().to_string();
    if yes(m.get("Hidden"), false) || get("Type") != "Application" || on("NotShowIn") || !get("OnlyShowIn").is_empty() && !on("OnlyShowIn") || !get("TryExec").is_empty() && !there(get("TryExec")) { return None }
    if yes(m.get("NoDisplay"), false) && page.is_empty() { return None }
    let cats = list(get("Categories"), ';');
    let name = translated(m, "Name", languages);
    if name.is_empty() { return None }
    let about = [translated(m, "GenericName", languages), translated(m, "Comment", languages)].into_iter().find(|a| !a.is_empty() && *a != name).unwrap_or_default();
    let stem = id.strip_suffix(".desktop").unwrap_or(&id);
    let quiet = QUIET.contains(&stem) || stem.starts_with("electron") || stem.starts_with("java-") || stem.starts_with("jconsole-") || stem.starts_with("jshell-");
    let words = [get("Name"), get("GenericName"), &translated(m, "GenericName", languages), &translated(m, "Keywords", languages), get("Keywords"), stem.rsplit('.').next().unwrap_or_default()].iter().flat_map(|w| w.split([';', ' ', ',', '-'])).map(small).filter(|w| w.len() > 1).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let actions = list(get("Actions"), ';').into_iter().filter_map(|a| Some((translated(i.get(&format!("Desktop Action {a}"))?, "Name", languages), a))).filter(|a| !a.0.is_empty()).map(|(n, a)| (a, n)).take(10).collect();
    let kind = if !page.is_empty() { "page" } else if quiet { "" } else { KINDS.iter().find(|k| cats.iter().any(|c| k.1.contains(&c.as_str()))).map_or("Other", |k| k.0) };
    Some(App { file: String::new(), name, about, icon: get("Icon").into(), kind, words, actions, page, since: 0, id })
}

fn walk(d: &Path, before: &str, deep: u8, into: &mut Vec<(String, std::path::PathBuf)>) {
    for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let (p, n) = (f.path(), f.file_name().to_string_lossy().into_owned());
        if p.is_dir() { if deep < 5 { walk(&p, &format!("{before}{n}-"), deep + 1, into) } } else if n.ends_with(".desktop") { into.push((format!("{before}{n}"), p)) }
    }
}

pub fn load() -> Vec<App> {
    let (languages, desktops) = (files::languages(), std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "KDE".into()).split(':').map(String::from).collect::<Vec<_>>());
    let mut all: BTreeMap<String, Option<App>> = BTreeMap::new();
    for d in files::data_dirs() {
        let mut found = vec![];
        walk(&d.join("applications"), "", 0, &mut found);
        for (id, p) in found {
            // the first one counts, also when it says that there is none
            all.entry(id.clone()).or_insert_with(|| {
                let mut a = app(&std::fs::read_to_string(&p).ok()?, id, &languages, &desktops)?;
                a.since = std::fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs());
                a.file = p.to_string_lossy().into_owned();
                Some(a)
            });
        }
    }
    let mut all: Vec<App> = all.into_values().flatten().collect();
    // our own pages: they have no file among the apps
    for d in files::data_dirs() {
        for f in std::fs::read_dir(d.join("floppaos/pages")).into_iter().flatten().flatten() {
            let page = f.file_name().to_string_lossy().trim_end_matches(".json").to_string();
            let Some(v) = std::fs::read_to_string(f.path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else { continue };
            let s = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
            let k = &v["KPlugin"];
            all.retain(|a| a.page != page);
            all.push(App { id: format!("{page}.desktop"), name: s(&k["Name"]), about: s(&k["Description"]), icon: s(&k["Icon"]), kind: "page", words: format!("{} {}", s(&k["Name"]), s(&v["X-KDE-Keywords"])).split([',', ' ']).map(small).filter(|w| w.len() > 1).collect(), page, ..App::default() });
        }
    }
    all.sort_by_cached_key(|a| small(&a.name));
    all
}

/// The browser that opens links
pub fn browser() -> Option<String> {
    let mut places: Vec<_> = files::config_dirs().iter().flat_map(|d| [d.join("kde-mimeapps.list"), d.join("mimeapps.list")]).collect();
    places.extend(files::data_dirs().iter().flat_map(|d| [d.join("applications/kde-mimeapps.list"), d.join("applications/mimeapps.list")]));
    places.iter().find_map(|p| {
        let mut i = Ini::new();
        parse(&std::fs::read_to_string(p).ok()?, &mut i);
        let g = i.get("Default Applications")?;
        ["x-scheme-handler/https", "x-scheme-handler/http", "text/html"].iter().find_map(|k| list(g.get(*k)?, ';').into_iter().next())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one() {
        let read = |t: &str, id: &str| app(t, id.into(), &["de".into()], &["KDE".into()]);
        let a = read("[Desktop Entry]\nType=Application\nName=Files\nName[de]=Dateien\nGenericName=File Manager\nComment=x\nCategories=System;FileManager;\nKeywords=folder;explorer;\nActions=new;gone;\n[Desktop Action new]\nName=New window\n", "a.files.desktop").unwrap();
        assert_eq!((a.name.as_str(), a.about.as_str(), a.kind, a.actions.clone()), ("Dateien", "File Manager", "System", vec![("new".into(), "New window".into())]));
        assert!(["files", "explorer", "folder", "manager"].iter().all(|w| a.words.iter().any(|x| x == w)));
        for (more, yes) in [("NoDisplay=true", false), ("Hidden=true", false), ("NotShowIn=KDE;", false), ("OnlyShowIn=GNOME;", false), ("OnlyShowIn=KDE;", true), ("TryExec=no-such-program", false), ("NoDisplay=true\nExec=systemsettings kcm_sound", true)] {
            assert_eq!(read(&format!("[Desktop Entry]\nType=Application\nName=x\n{more}\n"), "x.desktop").is_some(), yes, "{more}");
        }
        assert_eq!(read("[Desktop Entry]\nType=Application\nName=Vim", "vim.desktop").unwrap().kind, "");
        assert!(read("[Desktop Entry]\nType=Link\nName=x", "x.desktop").is_none() && read("", "x").is_none());
        assert_eq!(small("Übergröße"), "ubergrosse");
    }
}
