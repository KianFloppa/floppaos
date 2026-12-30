// SPDX-License-Identifier: GPL-3.0-or-later
//! Who sent it: names and icons from the start menu's files and from KDE's lists of messages (notifyrc).

use crate::config::{Ini, data_dirs, parse};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct App {
    /// the name of its file without ".desktop"
    pub entry: String,
    pub name: String,
    pub icon: String,
    /// not in the start menu, so not in the settings for notifications either
    pub hidden: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Service {
    pub icon: String,
    /// it has messages that can be set up one by one
    pub events: bool,
}

/// The languages of the user, the first counts most: "de_DE", "de"
fn languages() -> Vec<String> {
    let l = ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.is_empty()).unwrap_or_default();
    let mut out = vec![];
    for l in l.split(':') {
        let l = l.split(['.', '@']).next().unwrap_or("");
        out.push(l.to_string());
        if let Some((short, _)) = l.split_once('_') {
            out.push(short.into());
        }
    }
    out
}

fn app(t: &str, entry: &str) -> Option<App> {
    let mut i = Ini::new();
    // only the first part, the others are entries of its menu
    parse(t.split("\n[Desktop Action").next()?, &mut i);
    let m = i.remove("Desktop Entry")?;
    let get = |k: &str| m.get(k).cloned().unwrap_or_default();
    let name = languages().iter().find_map(|l| m.get(&format!("Name[{l}]")).cloned()).unwrap_or_else(|| get("Name"));
    Some(App { entry: entry.into(), name, icon: get("Icon"), hidden: get("NoDisplay") == "true" || get("Hidden") == "true" })
}

#[derive(Default)]
pub struct Apps {
    known: HashMap<String, Option<App>>,
    services: HashMap<String, Service>,
    asked: Option<std::time::Instant>,
}

impl Apps {
    /// Apps come and go: what we know is thrown away after a few minutes
    fn tidy(&mut self) {
        if self.asked.is_none_or(|t| t.elapsed().as_secs() > 300) || self.known.len() > 200 {
            *self = Apps { asked: Some(std::time::Instant::now()), ..Default::default() };
        }
    }

    pub fn find(&mut self, entry: &str) -> Option<App> {
        self.tidy();
        let entry = entry.strip_suffix(".desktop").unwrap_or(entry);
        if entry.is_empty() || entry.len() > 200 || entry.contains("..") {
            return None;
        }
        if let Some(a) = self.known.get(entry) {
            return a.clone();
        }
        let a = look(entry);
        self.known.insert(entry.into(), a.clone());
        a
    }

    pub fn service(&mut self, name: &str) -> Service {
        self.tidy();
        if name.is_empty() || name.contains('/') {
            return Service::default();
        }
        self.services.entry(name.into()).or_insert_with(|| {
            let mut i = Ini::new();
            for d in data_dirs() {
                for sub in ["knotifications6", "knotifications5"] {
                    if let Ok(t) = std::fs::read_to_string(d.join(sub).join(format!("{name}.notifyrc"))) {
                        parse(&t, &mut i);
                        return Service { icon: i.get("Global").and_then(|g| g.get("IconName")).cloned().unwrap_or_default(), events: i.keys().any(|g| g.starts_with("Event/")) };
                    }
                }
            }
            Service::default()
        }).clone()
    }
}

fn look(entry: &str) -> Option<App> {
    if entry.starts_with('/') {
        let name = entry.rsplit('/').next()?;
        return app(&std::fs::read_to_string(format!("{entry}.desktop")).ok()?, name);
    }
    if entry.contains('/') {
        return None;
    }
    let dirs: Vec<PathBuf> = data_dirs().into_iter().map(|d| d.join("applications")).collect();
    let lower = entry.to_lowercase();
    for name in [entry, &lower] {
        for d in &dirs {
            if let Ok(t) = std::fs::read_to_string(d.join(format!("{name}.desktop"))) {
                return app(&t, name);
            }
        }
    }
    // a Flatpak that was renamed, a Snap: they say so in their files
    let file = format!("{entry}.desktop");
    for d in &dirs {
        for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let Some(name) = f.file_name().to_str().and_then(|n| n.strip_suffix(".desktop")).map(String::from) else { continue };
            let Ok(t) = std::fs::read_to_string(f.path()) else { continue };
            let is = |l: &str| l.strip_prefix("X-Flatpak-RenamedFrom=").is_some_and(|v| v.split(';').any(|n| n == file)) || l.strip_prefix("X-SnapInstanceName=").is_some_and(|v| v.eq_ignore_ascii_case(entry));
            if t.lines().any(is) {
                return app(&t, &name);
            }
        }
    }
    None
}

/// A sandboxed app cannot say who it is, but the system knows
pub fn of_process(pid: u32) -> Option<String> {
    if let Ok(t) = std::fs::read_to_string(format!("/proc/{pid}/root/.flatpak-info")) {
        let mut i = Ini::new();
        parse(&t, &mut i);
        return i.get("Application").and_then(|g| g.get("name")).cloned();
    }
    let e = std::fs::read(format!("/proc/{pid}/environ")).ok()?;
    let f = e.split(|b| *b == 0).find_map(|l| l.strip_prefix(b"BAMF_DESKTOP_FILE_HINT="))?;
    String::from_utf8(f.to_vec()).ok()
}

pub fn process(pid: u32) -> String { std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default().trim().to_string() }

/// The desktop's own messages are FloppaOS's, whatever KDE's parts call themselves
pub fn own_name(n: &str) -> &str { if ["Plasma", "KDE Plasma", "Plasma Workspace", "plasma_workspace", "plasmashell", "Plasma Desktop", "KDE Portal Integration"].contains(&n) { "FloppaOS" } else { n } }
pub fn own_icon(n: &str) -> &str { if n.starts_with("start-here-kde") || ["plasma", "plasma-symbolic", "plasmashell", "kde-symbolic", "kde-frameworks"].contains(&n) { "floppaos" } else { n } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn entries() {
        let a = app("[Desktop Entry]\nName=Dolphin\nName[xx]=Other\nIcon=system-file-manager\n\n[Desktop Action new]\nName=New\nIcon=no\n", "org.kde.dolphin").unwrap();
        assert_eq!(a, App { entry: "org.kde.dolphin".into(), name: "Dolphin".into(), icon: "system-file-manager".into(), hidden: false });
        assert!(app("[Desktop Entry]\nNoDisplay=true", "x").unwrap().hidden && app("nothing", "x").is_none());
        assert_eq!(Apps::default().find("../../etc/passwd"), None);
        assert_eq!((own_name("Plasma"), own_name("Firefox"), own_icon("start-here-kde-plasma"), own_icon("kde")), ("FloppaOS", "Firefox", "floppaos", "kde"));
    }
}
