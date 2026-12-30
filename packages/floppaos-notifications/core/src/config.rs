// SPDX-License-Identifier: GPL-3.0-or-later
//! KDE's own settings for notifications (System Settings, Notifications), so that this page keeps working: plasmanotifyrc. Only read here;
//! KDE's kwriteconfig6 writes, it knows about locks and tells everybody.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::SystemTime;

/// A file of KDE's: group ("Applications][firefox"), key, value
pub type Ini = HashMap<String, HashMap<String, String>>;

pub fn parse(t: &str, into: &mut Ini) {
    let mut group = String::new();
    for l in t.lines().map(str::trim) {
        if let Some(g) = l.strip_prefix('[').and_then(|g| g.rfind(']').map(|e| &g[..e])) {
            group = unescape(g);
        } else if let Some((k, v)) = l.split_once('=').filter(|_| !l.starts_with('#')) {
            // "Key[$i]" is a fixed one, "Name[de]" stays as it is
            let k = k.trim().split("[$").next().unwrap_or("");
            into.entry(group.clone()).or_default().insert(k.into(), unescape(v.trim()));
        }
    }
}

fn unescape(t: &str) -> String {
    let (mut o, mut c) = (String::new(), t.chars());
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
            Some(x) => o.push(x),
            None => {}
        }
    }
    o
}

fn home() -> PathBuf { std::env::var_os("HOME").map_or_else(|| "/".into(), PathBuf::from) }
pub fn config_home() -> PathBuf { std::env::var_os("XDG_CONFIG_HOME").filter(|d| !d.is_empty()).map_or_else(|| home().join(".config"), PathBuf::from) }
pub fn state_home() -> PathBuf { std::env::var_os("XDG_STATE_HOME").filter(|d| !d.is_empty()).map_or_else(|| home().join(".local/state"), PathBuf::from) }
pub fn data_dirs() -> Vec<PathBuf> {
    let own = std::env::var_os("XDG_DATA_HOME").filter(|d| !d.is_empty()).map_or_else(|| home().join(".local/share"), PathBuf::from);
    let all = std::env::var("XDG_DATA_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    std::iter::once(own).chain(all.split(':').filter(|d| !d.is_empty()).map(PathBuf::from)).collect()
}

/// All places of one of KDE's files, the user's own last
fn places(name: &str) -> Vec<PathBuf> {
    let dirs = std::env::var("XDG_CONFIG_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/etc/xdg".into());
    let mut l: Vec<PathBuf> = dirs.split(':').filter(|d| !d.is_empty()).map(|d| PathBuf::from(d).join(name)).collect();
    l.reverse();
    l.push(config_home().join(name));
    l
}

pub fn read(name: &str) -> Ini {
    let mut all = Ini::new();
    for p in places(name) {
        if let Ok(t) = std::fs::read_to_string(p) {
            parse(&t, &mut all);
        }
    }
    all
}

/// What an app or a service may do
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct May {
    pub popups: bool,
    pub popups_in_dnd: bool,
    pub history: bool,
    pub known: bool,
}
const ALL: May = May { popups: true, popups_in_dnd: false, history: true, known: false };

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub critical_in_dnd: bool,
    pub low_popups: bool,
    pub low_history: bool,
    /// 0 near the bell, 1 to 3 at the top (left, middle, right), 4 to 6 at the bottom
    pub place: i64,
    pub timeout: u64,
    pub line: bool,
    pub jobs: bool,
    pub jobs_stay: bool,
    pub mirrored: bool,
    pub fullscreen: bool,
    /// milliseconds since 1970, 0: not switched on
    pub until: i64,
    pub sounds_muted: bool,
    apps: HashMap<String, May>,
    services: HashMap<String, May>,
}

fn yes(v: &str) -> bool { ["true", "1", "yes", "on"].contains(&v.to_ascii_lowercase().as_str()) }

impl Settings {
    pub fn from(ini: &Ini) -> Settings {
        let get = |g: &str, k: &str| ini.get(g).and_then(|g| g.get(k)).map(String::as_str);
        let is = |g: &str, k: &str, or: bool| get(g, k).map_or(or, yes);
        let number = |g: &str, k: &str, or: i64| get(g, k).and_then(|v| v.parse().ok()).unwrap_or(or);
        let all = |kind: &str| {
            ini.iter().filter_map(|(g, v)| Some((g.strip_prefix(kind)?.strip_prefix("][")?.to_string(), v))).map(|(name, v)| {
                let is = |k: &str, or: bool| v.get(k).map_or(or, |v| yes(v));
                let popups = is("ShowPopups", true);
                (name, May { popups, popups_in_dnd: popups && is("ShowPopupsInDndMode", false), history: is("ShowInHistory", true), known: is("Seen", false) })
            }).collect()
        };
        let place = match get("Notifications", "PopupPosition") {
            None => 0,
            Some(v) => v.parse().ok().or_else(|| ["CloseToWidget", "TopLeft", "TopCenter", "TopRight", "BottomLeft", "BottomCenter", "BottomRight"].iter().position(|n| *n == v).map(|n| n as i64)).unwrap_or(0),
        };
        Settings {
            critical_in_dnd: is("Notifications", "CriticalInDndMode", true),
            low_popups: is("Notifications", "LowPriorityPopups", true),
            low_history: is("Notifications", "LowPriorityHistory", false),
            place: place.clamp(0, 6),
            timeout: number("Notifications", "PopupTimeout", 5000).clamp(1000, 600_000) as u64,
            line: is("Notifications", "ShowPopupTimeout", true),
            jobs: is("Jobs", "InNotifications", true),
            jobs_stay: is("Jobs", "PermanentPopups", true),
            mirrored: is("DoNotDisturb", "WhenScreensMirrored", true),
            fullscreen: is("DoNotDisturb", "WhenFullscreen", true),
            until: get("DoNotDisturb", "Until").and_then(crate::clock::from_kde).unwrap_or(0),
            sounds_muted: is("DoNotDisturb", "NotificationSoundsMuted", false),
            apps: all("Applications"),
            services: all("Services"),
        }
    }
    pub fn app(&self, entry: &str) -> May { self.apps.get(entry).copied().unwrap_or(ALL) }
    pub fn knows(&self, entry: &str) -> bool { self.apps.contains_key(entry) }
    pub fn service(&self, name: &str) -> May { self.services.get(name).copied().unwrap_or(ALL) }
}

/// Reads again only when one of the files is another one than before
#[derive(Default)]
pub struct Watched {
    seen: Vec<Option<(SystemTime, u64)>>,
    pub now: Option<Settings>,
}

const FILE: &str = "plasmanotifyrc";

impl Watched {
    pub fn fresh(&mut self) -> bool {
        let seen: Vec<_> = places(FILE).iter().map(|p| std::fs::metadata(p).ok().and_then(|m| Some((m.modified().ok()?, m.len())))).collect();
        if self.now.is_some() && seen == self.seen {
            return false;
        }
        self.seen = seen;
        let new = Some(Settings::from(&read(FILE)));
        std::mem::replace(&mut self.now, new.clone()) != new
    }
}

/// One value, written by KDE's own tool. None: back to how it comes
pub fn write(groups: &[&str], key: &str, value: Option<&str>) {
    let mut c = std::process::Command::new("kwriteconfig6");
    c.args(["--notify", "--file", FILE]);
    for g in groups {
        c.args(["--group", g]);
    }
    c.args(["--key", key]);
    match value {
        Some(v) => c.args(["--", v]),
        None => c.arg("--delete"),
    };
    if let Err(e) = c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).status() {
        eprintln!("notifications: kwriteconfig6: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kde_file() {
        let mut i = Ini::new();
        parse("[Notifications]\nPopupPosition=BottomRight\nPopupTimeout[$i]=7000\n\n[Applications][org.kde.dolphin]\nSeen=true\nShowPopups=false\nShowPopupsInDndMode=true\n[Services][plasma_workspace]\nShowInHistory=false\n# x=y\n[Applications][a\\x5db]\nSeen=true\n[Jobs]\nPermanentPopups=false\n[DoNotDisturb]\nWhenFullscreen=false", &mut i);
        let s = Settings::from(&i);
        assert_eq!((s.place, s.timeout, s.jobs, s.jobs_stay, s.fullscreen, s.mirrored), (6, 7000, true, false, false, true));
        assert_eq!(s.app("org.kde.dolphin"), May { popups: false, popups_in_dnd: false, history: true, known: true });
        assert!(!s.service("plasma_workspace").history && s.service("x") == ALL && s.app("a]b").known);
        assert_eq!(Settings::from(&Ini::new()).timeout, 5000);
    }
}
