// SPDX-License-Identifier: GPL-3.0-or-later
//! The apps of the start menu, and which of them a window belongs to: by what the window says about itself, by Steam's, Flatpak's and
//! Chrome's names, and at the end by the program that runs.

use crate::files::{self, Ini, list, parse, yes};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct App {
    /// "firefox.desktop"; in a folder "wine-Programs-x.desktop"
    pub id: String,
    pub file: PathBuf,
    pub name: String,
    /// the untranslated one, windows sometimes call themselves that
    plain: String,
    pub icon: String,
    class: String,
    /// the program and what it is told, without %u and the like
    exec: Vec<String>,
    renamed: String,
    snap: String,
    hidden: bool,
    single: bool,
    pub files: bool,
    /// has a "New window" of its own
    news: bool,
}

/// Who a window or a pin belongs to
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Who {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub launcher: String,
    pub file: PathBuf,
    pub new: bool,
    pub places: bool,
    /// a game whose name is only in the title of its window
    pub vague: bool,
}

pub struct Action { pub id: String, pub name: String, pub icon: String }

fn stem(id: &str) -> &str { id.strip_suffix(".desktop").unwrap_or(id) }
fn base(p: &str) -> &str { p.rsplit('/').next().unwrap_or(p) }
fn same(a: &str, b: &str) -> bool { !a.is_empty() && a.eq_ignore_ascii_case(b) }

/// "sh -c 'a b' %u" as a shell would read it, without the places for files
fn command(t: &str) -> Vec<String> {
    let (mut all, mut now, mut open, mut any) = (vec![], String::new(), None, false);
    let mut c = t.chars();
    while let Some(x) = c.next() {
        match (x, open) {
            ('\\', _) => { now.extend(c.next()); any = true; }
            ('"' | '\'', None) => { open = Some(x); any = true; }
            (x, Some(q)) if x == q => open = None,
            (x, None) if x.is_whitespace() => if std::mem::take(&mut any) { all.push(std::mem::take(&mut now)) },
            ('%', _) => match c.next() { Some('%') => { now.push('%'); any = true; } _ => {} },
            (x, _) => { now.push(x); any = true; }
        }
    }
    if any { all.push(now) }
    all.retain(|w| !w.is_empty() && !w.starts_with("@@"));
    // "env A=b program"
    if all.first().is_some_and(|p| base(p) == "env") {
        let n = all.iter().skip(1).position(|w| !w.contains('=') && !w.starts_with('-')).map_or(all.len(), |n| n + 1);
        all.drain(..n);
    }
    all
}

fn translated(m: &HashMap<String, String>, key: &str, languages: &[String]) -> String {
    languages.iter().find_map(|l| m.get(&format!("{key}[{l}]"))).or_else(|| m.get(key)).cloned().unwrap_or_default()
}

/// None: no app, or one that was taken away on purpose
fn app(t: &str, file: &Path, id: String, languages: &[String]) -> Option<App> {
    let mut i = Ini::new();
    // the entries of its menu are only read when somebody wants to see them
    parse(t.split("\n[Desktop Action").next()?, &mut i);
    let m = i.remove("Desktop Entry")?;
    let get = |k: &str| m.get(k).map(String::as_str).unwrap_or_default();
    if get("Hidden") == "true" || !matches!(get("Type"), "" | "Application") {
        return None;
    }
    let news = list(get("Actions"), ';').iter().any(|a| { let a = a.to_ascii_lowercase(); a == "windownew" || a.starts_with("new") && a.ends_with("window") });
    Some(App {
        file: file.into(), name: translated(&m, "Name", languages), plain: get("Name").into(), icon: get("Icon").into(), class: get("StartupWMClass").into(), exec: command(get("Exec")), renamed: get("X-Flatpak-RenamedFrom").into(),
        snap: get("X-SnapInstanceName").into(), hidden: get("NoDisplay") == "true", single: get("SingleMainWindow") == "true" || get("X-GNOME-SingleWindow") == "true", files: list(get("Categories"), ';').iter().any(|c| c == "FileManager"), news, id,
    })
}

#[derive(Default)]
pub struct Apps {
    all: Vec<Rc<App>>,
    languages: Vec<String>,
}

/// The number of a Steam game in "steam://rungameid/620" or "steam_app_620"
fn game<'a>(t: &'a str, before: &str) -> Option<&'a str> {
    let n = &t[t.find(before)? + before.len()..];
    let n = &n[..n.find(|c: char| !c.is_ascii_digit()).unwrap_or(n.len())];
    (!n.is_empty() && n.bytes().any(|b| b != b'0')).then_some(n)
}
const RUN: &str = "steam://rungameid/";

/// Chrome's own name for a web app: 32 letters from a to p
fn web(t: &str) -> Option<&str> {
    t.split(|c: char| !c.is_ascii_lowercase()).find(|p| p.len() == 32 && p.bytes().all(|b| b <= b'p'))
}
/// "https://www.a.com/b" as the window of "--app=" is called: "www.a.com__b"
fn site(u: &str) -> String {
    let (host, path) = u.split_once("://").map_or(u, |u| u.1).split_once('/').unwrap_or((u.split_once("://").map_or(u, |u| u.1), ""));
    let path = path.split(['?', '#']).next().unwrap_or_default();
    format!("{host}__{}", path.replace('/', "_"))
}

/// What we ask a process, when its window does not say enough
#[derive(Default, Debug)]
struct Process { says: Vec<(String, String)>, line: Vec<String>, flatpak: String }

const ASK: [&str; 7] = ["BAMF_DESKTOP_FILE_HINT", "GIO_LAUNCHED_DESKTOP_FILE", "GIO_LAUNCHED_DESKTOP_FILE_PID", "APPDIR", "SteamAppId", "SteamGameId", "HEROIC_APP_NAME"];

fn process(pid: u32) -> Process {
    if pid == 0 {
        return Process::default();
    }
    files::soon(move || {
        let read = |n: &str| std::fs::read(format!("/proc/{pid}/{n}")).unwrap_or_default();
        let words = |b: Vec<u8>| b.split(|b| *b == 0).filter(|w| !w.is_empty()).map(|w| String::from_utf8_lossy(w).into_owned()).collect::<Vec<_>>();
        let says = words(read("environ")).iter().filter_map(|l| l.split_once('=')).filter(|(k, _)| ASK.contains(k)).map(|(k, v)| (k.into(), v.into())).collect();
        let groups = String::from_utf8_lossy(&read("cgroup")).into_owned();
        Process { says, line: words(read("cmdline")), flatpak: flatpak(&groups).unwrap_or_default() }
    }).unwrap_or_default()
}

/// "app-flatpak-org.mozilla.firefox-1234.scope"
fn flatpak(groups: &str) -> Option<String> {
    let t = &groups[groups.rfind("app-flatpak-")? + 12..];
    let t = t.split(['/', '\n']).next()?;
    Some(files::plain(t.split_once(".scope").map_or(t, |t| t.0).rsplit_once('-')?.0))
}

/// They run other people's programs: what comes after them counts
const RUNS: [&str; 14] = ["python", "python3", "perl", "ruby", "bash", "sh", "node", "electron", "java", "mono", "gjs", "lua", "wine", "wine64"];
/// Every app of these looks the same from outside
const MANY: [&str; 6] = ["flatpak", "steam", "snap", "xdg-open", "gtk-launch", "lutris"];

impl Apps {
    pub fn load() -> Apps {
        let mut a = Apps { all: vec![], languages: files::languages() };
        let mut known = std::collections::HashSet::new();
        for d in files::data_dirs() {
            a.folder(&d.join("applications"), "", &mut known, 0);
        }
        a.all.shrink_to_fit();
        a
    }

    fn folder(&mut self, d: &Path, before: &str, known: &mut std::collections::HashSet<String>, deep: u8) {
        for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let (name, path) = (f.file_name(), f.path());
            let Some(name) = name.to_str() else { continue };
            if !name.ends_with(".desktop") {
                if deep < 5 && path.is_dir() { self.folder(&path, &format!("{before}{name}-"), known, deep + 1) }
                continue;
            }
            let id = format!("{before}{name}");
            // the first one that is found hides all others, also when it says that there is no such app
            if !known.insert(id.clone()) { continue }
            if let Some(x) = std::fs::read_to_string(&path).ok().and_then(|t| app(&t, &path, id, &self.languages)) { self.all.push(Rc::new(x)) }
        }
    }

    fn first(&self, near: &str, f: impl Fn(&App) -> bool) -> Option<&Rc<App>> {
        let mut found = self.all.iter().filter(|a| f(a));
        let one = found.next()?;
        // two for the same: the one whose name begins like the window's
        let near = near.to_ascii_lowercase();
        let good = |a: &Rc<App>| !near.is_empty() && a.id.to_ascii_lowercase().starts_with(&near);
        if good(one) { Some(one) } else { found.find(|a| good(a)).or(Some(one)) }
    }
    /// Only when there is no doubt
    fn only(&self, f: impl Fn(&App) -> bool) -> Option<&Rc<App>> {
        let mut found = self.all.iter().filter(|a| f(a));
        found.next().filter(|_| found.next().is_none())
    }

    pub fn by_id(&self, id: &str) -> Option<&Rc<App>> {
        let want = stem(id);
        self.all.iter().find(|a| stem(&a.id) == want).or_else(|| self.all.iter().find(|a| same(stem(&a.id), want))).or_else(|| self.all.iter().find(|a| list(&a.renamed, ';').iter().any(|r| same(stem(r), want)) || same(&a.snap, want)))
    }

    /// A file outside of the start menu too
    fn by_file(&self, p: &str) -> Option<Rc<App>> {
        if let Some(a) = self.all.iter().find(|a| a.file == Path::new(p)) {
            return Some(a.clone());
        }
        let (path, languages) = (PathBuf::from(p), self.languages.clone());
        let mut a = files::soon(move || app(&std::fs::read_to_string(&path).ok()?, &path, base(path.to_str()?).into(), &languages))??;
        // moved to another folder of the start menu, by an update for example
        if let Some(known) = self.all.iter().find(|x| x.id == a.id && x.exec == a.exec) {
            return Some(known.clone());
        }
        if !a.icon.is_empty() && !a.icon.starts_with('/') {
            // its icon can lie next to it (AppImages)
            let beside = a.file.with_file_name(&a.icon);
            if let Some(i) = [beside.with_extension("png"), beside.with_extension("svg"), beside].into_iter().find(|p| p.is_file()) { a.icon = i.to_string_lossy().into_owned() }
        }
        Some(Rc::new(a))
    }

    pub fn window(&self, app: &str, class: &str, pid: u32) -> Who {
        if let Some(a) = self.by_words(app, class) { return self.who(&a) }
        let p = process(pid);
        let says = |k: &str| p.says.iter().find(|s| s.0 == k).map(|s| s.1.as_str());
        // a game of Steam: Proton calls all windows so, others have Steam's number with them
        let steam = [app, class].iter().find_map(|t| game(t, "steam_app_")).or_else(|| ["SteamGameId", "SteamAppId"].iter().find_map(|k| says(k)).and_then(|n| game(n, "")).filter(|_| p.flatpak.is_empty() || p.flatpak == "com.valvesoftware.Steam"));
        if let Some(n) = steam { return self.steam(n) }
        if let Some(n) = says("HEROIC_APP_NAME").filter(|n| !n.is_empty()) && let Some(a) = self.first("", |a| a.exec.iter().any(|w| w.starts_with("heroic://") && w.contains(n))) { return self.who(a) }
        if let Some(a) = self.by_id(&p.flatpak).filter(|_| !p.flatpak.is_empty()) { return self.who(a) }
        if let Some(a) = says("BAMF_DESKTOP_FILE_HINT").and_then(|f| self.by_file(f)) { return self.who(&a) }
        // only what was started itself, not what that started
        if says("GIO_LAUNCHED_DESKTOP_FILE_PID").is_some_and(|n| n == pid.to_string()) && let Some(a) = says("GIO_LAUNCHED_DESKTOP_FILE").and_then(|f| self.by_file(f)) { return self.who(&a) }
        if let Some(d) = says("APPDIR").filter(|d| d.starts_with('/')).map(PathBuf::from) {
            let file = files::soon(move || std::fs::read_dir(d).ok()?.flatten().map(|f| f.path()).find(|f| f.extension().is_some_and(|e| e == "desktop"))).flatten();
            if let Some(a) = file.and_then(|f| self.by_file(f.to_str()?)) { return self.who(&a) }
        }
        if let Some(a) = self.by_line(&p.line) { return self.who(a) }
        // nobody knows it: a name for it is all we have
        let name = [app, class, p.line.first().map_or("", |l| base(l))].into_iter().find(|t| !t.is_empty()).unwrap_or_default();
        let short = base(name.rsplit('\\').next().unwrap_or(name));
        let short = short.strip_suffix(".exe").or(short.strip_suffix(".EXE")).unwrap_or(short);
        Who { id: format!("window:{}", name.to_lowercase()), name: if short.is_empty() { "App".into() } else { short.into() }, ..Default::default() }
    }

    fn by_words(&self, app: &str, class: &str) -> Option<Rc<App>> {
        if let Some(a) = self.first(class, |a| same(&a.class, class)).or_else(|| self.first(app, |a| same(&a.class, app))) { return Some(a.clone()) }
        if app.starts_with('/') {
            let file = if app.ends_with(".desktop") { app.to_string() } else { format!("{app}.desktop") };
            if let Some(a) = self.by_file(&file) { return Some(a) }
        }
        let words = [app, class];
        if let Some(a) = words.iter().filter(|w| !w.is_empty()).find_map(|w| self.by_id(w)) { return Some(a.clone()) }
        for w in words {
            // a web app: by its number, or by its page
            if let Some(n) = web(w).filter(|_| w.contains('-') || w.starts_with("crx_")) && let Some(a) = self.first(w, |a| a.id.contains(n) || a.class.contains(n) || a.exec.iter().any(|x| x.contains(n))) { return Some(a.clone()) }
            if w.contains("__") && let Some(a) = self.first("", |a| a.exec.iter().filter_map(|x| x.strip_prefix("--app=")).any(|u| w.contains(&site(u)))) { return Some(a.clone()) }
            if let Some(n) = game(w, "steam_app_") && let Some(a) = self.by_game(n) { return Some(a.clone()) }
        }
        let short = |t: &str| t.rsplit('.').next().unwrap_or(t).to_string();
        self.first(app, |a| !a.hidden && (same(&a.name, app) || same(&a.plain, app))).or_else(|| words.iter().filter(|w| w.len() > 2 && !w.to_ascii_lowercase().ends_with(".exe")).find_map(|w| {
            // "dolphin" for "org.kde.dolphin", and the other way round
            self.only(|a| !a.hidden && (same(&short(stem(&a.id)), w) || w.contains('.') && same(stem(&a.id), &short(w))))
        })).cloned()
    }

    fn by_game(&self, n: &str) -> Option<&Rc<App>> { self.first("", |a| a.exec.iter().any(|w| game(w, RUN) == Some(n) || a.exec.len() > 2 && w == n && a.exec.iter().any(|w| w == "-applaunch"))) }

    fn steam(&self, n: &str) -> Who {
        if let Some(a) = self.by_game(n) { return self.who(a) }
        let icon = format!("steam_icon_{n}");
        let number = n.to_string();
        let name = files::soon(move || steam_name(&number)).flatten();
        let there = files::data_dirs().iter().any(|d| ["32x32", "48x48", "64x64", "96x96", "128x128", "256x256"].iter().any(|s| d.join(format!("icons/hicolor/{s}/apps/{icon}.png")).exists()));
        Who { id: format!("{RUN}{n}"), vague: name.is_none(), name: name.unwrap_or_else(|| "Game".into()), icon: if there { icon } else { String::new() }, launcher: format!("{RUN}{n}"), new: false, ..Default::default() }
    }

    fn by_line(&self, line: &[String]) -> Option<&Rc<App>> {
        let line = match line.first() {
            // "python3 -u /usr/bin/x": x is the program
            Some(p) if RUNS.contains(&base(p)) => { let n = line.iter().skip(1).position(|w| !w.starts_with('-'))? + 1; &line[n..] }
            // Chrome and others write everything into one word
            Some(_) => line,
            None => return None,
        };
        let one: Vec<String>;
        let line = if line.len() == 1 && line[0].contains(' ') { one = line[0].split(' ').map(String::from).collect(); &one } else { line };
        let name = base(line.first()?);
        if name.is_empty() || MANY.contains(&name) { return None }
        let is = |a: &App| a.exec.first().is_some_and(|p| same(base(p), name));
        self.first(name, |a| is(a) && a.exec[1..] == line[1..]).or_else(|| self.first(name, |a| is(a) && a.exec.len() == 1)).or_else(|| self.first(name, |a| !a.hidden && is(a) && a.exec[1..].iter().all(|w| w.starts_with('-') && !w.contains("--app"))))
    }

    fn who(&self, a: &Rc<App>) -> Who {
        let known = self.all.iter().any(|x| Rc::ptr_eq(x, a));
        Who {
            id: a.id.clone(), name: if a.name.is_empty() { stem(&a.id).into() } else { a.name.clone() }, icon: a.icon.clone(), launcher: if known { format!("applications:{}", a.id) } else { files::to_url(&a.file.to_string_lossy()) },
            file: a.file.clone(), new: !(a.hidden || a.single || a.news), places: a.files, vague: false,
        }
    }

    /// A pin in KDE's words. None: that app is not there
    pub fn pin(&self, raw: &str) -> Option<Who> {
        let u = address(raw);
        if let Some(id) = u.strip_prefix("applications:") { return self.by_id(&files::percent(id)).map(|a| self.who(a)) }
        if let Some(n) = game(u, RUN) { return Some(self.steam(n)) }
        if let Some(what) = u.strip_prefix("preferred://") { return self.preferred(what.trim_end_matches('/')).map(|a| self.who(&a)) }
        let p = files::from_url(u).or_else(|| u.starts_with('/').then(|| u.into()))?;
        p.ends_with(".desktop").then(|| self.by_file(&p)).flatten().map(|a| self.who(&a))
    }

    /// The app for web pages, mail, folders
    fn preferred(&self, what: &str) -> Option<Rc<App>> {
        let mime = match what.to_ascii_lowercase().as_str() {
            "browser" => "x-scheme-handler/http".into(),
            "mailer" => "x-scheme-handler/mailto".into(),
            "filemanager" => "inode/directory".into(),
            "terminal" => {
                let i = files::read("kdeglobals");
                let g = i.get("General");
                return self.by_id(g.and_then(|g| g.get("TerminalService")).map_or("org.kde.konsole.desktop", |s| s)).cloned();
            }
            _ => what.to_string(),
        };
        // "kde-mimeapps.list" counts more than "mimeapps.list", the user's more than the system's, and in the start menu's folder is the old place
        let desktops: Vec<String> = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "KDE".into()).split(':').map(str::to_lowercase).collect();
        let places = files::config_dirs().into_iter().chain(files::data_dirs().into_iter().map(|d| d.join("applications")));
        for d in places {
            for name in desktops.iter().map(|d| format!("{d}-mimeapps.list")).chain(["mimeapps.list".into()]) {
                let Ok(t) = std::fs::read_to_string(d.join(name)) else { continue };
                let mut i = Ini::new();
                parse(&t, &mut i);
                for g in ["Default Applications", "Added Associations"] {
                    if let Some(a) = i.get(g).and_then(|g| g.get(&mime)).into_iter().flat_map(|l| list(l, ';')).find_map(|a| self.by_id(&a).cloned()) { return Some(a) }
                }
            }
        }
        // nobody has chosen: one that can do it
        files::data_dirs().iter().find_map(|d| {
            let t = std::fs::read_to_string(d.join("applications/mimeinfo.cache")).ok()?;
            let l = t.lines().find_map(|l| l.strip_prefix(&mime)?.strip_prefix('='))?.to_string();
            list(&l, ';').iter().find_map(|a| self.by_id(a).cloned())
        })
    }

    /// The entries of its menu
    pub fn actions(&self, file: &Path) -> Vec<Action> {
        let Ok(t) = std::fs::read_to_string(file) else { return vec![] };
        let mut i = Ini::new();
        parse(&t, &mut i);
        let order = i.get("Desktop Entry").and_then(|e| e.get("Actions")).map(|a| list(a, ';')).unwrap_or_default();
        order.into_iter().filter_map(|id| {
            let m = i.get(&format!("Desktop Action {id}"))?;
            let name = translated(m, "Name", &self.languages);
            (!name.is_empty() && !yes(m.get("NoDisplay"), false)).then(|| Action { name, icon: m.get("Icon").cloned().unwrap_or_default(), id })
        }).collect()
    }
}

/// Without the activities that KDE writes before it ("[...]\n") and the picture that it can carry ("?iconData=")
pub fn address(raw: &str) -> &str {
    let u = raw.strip_prefix('[').and_then(|r| r.split_once("]\n")).map_or(raw, |r| r.1);
    u.split("?iconData=").next().unwrap_or(u).trim()
}

fn steam_name(n: &str) -> Option<String> {
    let value = |t: &str, key: &str| t.lines().filter_map(|l| { let mut w = l.split('"').skip(1).step_by(2); (w.next()? == key).then(|| w.next().map(String::from))? }).collect::<Vec<_>>();
    let h = files::home();
    for root in [files::data().join("Steam"), h.join(".steam/steam"), h.join(".var/app/com.valvesoftware.Steam/data/Steam")] {
        let Ok(t) = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) else { continue };
        for library in value(&t, "path").into_iter().map(PathBuf::from).chain([root]) {
            if let Ok(t) = std::fs::read_to_string(library.join(format!("steamapps/appmanifest_{n}.acf"))) { return value(&t, "name").into_iter().next() }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apps(l: &[(&str, &str)]) -> Apps {
        Apps { all: l.iter().filter_map(|(id, t)| app(&format!("[Desktop Entry]\n{t}"), Path::new(&format!("/x/{id}")), id.to_string(), &["de".into()])).map(Rc::new).collect(), languages: vec![] }
    }

    #[test]
    fn windows_find_their_app() {
        let chrome = "chrome-cinhimbnkkaeohfgghhklpknlkffjgod-Default";
        let a = apps(&[
            ("wine-Programs-Steam-Steam.desktop", "Name=Steam\nExec=env WINEPREFIX=/a wine x\nStartupWMClass=steam"),
            ("steam.desktop", "Name=Steam\nExec=/usr/bin/steam-runtime %U\nStartupWMClass=Steam"),
            ("firefox.desktop", "Name=Firefox\nExec=/usr/lib/firefox/firefox %u\nActions=new-window;"),
            ("org.kde.dolphin.desktop", "Name=Dolphin\nName[de]=Dateien\nExec=dolphin %u\nCategories=Qt;FileManager;"),
            ("code.desktop", "Name=Visual Studio Code\nExec=/opt/code/code %F\nStartupWMClass=Code"),
            (&format!("{chrome}.desktop"), "Name=YT Music\nExec=/opt/google/chrome/google-chrome --profile-directory=Default --app-id=cinhimbnkkaeohfgghhklpknlkffjgod\nStartupWMClass=crx_cinhimbnkkaeohfgghhklpknlkffjgod"),
            ("page.desktop", "Name=Page\nExec=chromium --app=https://www.a.com/b/c?x=1"),
            ("Portal 2.desktop", "Name=Portal 2\nExec=steam steam://rungameid/620\nIcon=steam_icon_620"),
            ("tool.desktop", "Name=Tool\nExec=python3 /usr/bin/tool --gui"),
            ("new.name.desktop", "Name=Renamed\nExec=flatpak run new.name\nX-Flatpak-RenamedFrom=old.name.desktop;"),
            ("notepad.desktop", "Name=Notepad\nExec=wine start /unix x\nStartupWMClass=notepad.exe"),
            ("gone.desktop", "Name=Gone\nHidden=true"),
        ]);
        for (app, class, want) in [
            ("firefox", "", "firefox.desktop"), ("steam", "steam", "steam.desktop"), ("org.kde.dolphin", "", "org.kde.dolphin.desktop"), ("dolphin", "dolphin", "org.kde.dolphin.desktop"), ("Dateien", "", "org.kde.dolphin.desktop"),
            ("code", "code", "code.desktop"), (chrome, "", "chrome-cinhimbnkkaeohfgghhklpknlkffjgod-Default.desktop"), ("crx_cinhimbnkkaeohfgghhklpknlkffjgod", "", "chrome-cinhimbnkkaeohfgghhklpknlkffjgod-Default.desktop"),
            ("brave-cinhimbnkkaeohfgghhklpknlkffjgod-Profile_1", "", "chrome-cinhimbnkkaeohfgghhklpknlkffjgod-Default.desktop"), ("chrome-www.a.com__b_c-Default", "", "page.desktop"), ("steam_app_620", "steam_app_620", "Portal 2.desktop"), ("old.name", "", "new.name.desktop"),
            ("notepad.exe", "notepad.exe", "notepad.desktop"), ("org.mozilla.firefox", "", "firefox.desktop"), ("steam_app_999", "", "steam://rungameid/999"), ("Game.EXE", "game.exe", "window:game.exe"), ("gone", "", "window:gone"), ("steam_app_0", "", "window:steam_app_0"),
        ] { assert_eq!(a.window(app, class, 0).id, want, "{app}") }
        let w = a.window("firefox", "", 0);
        assert_eq!((w.new, w.launcher.as_str(), w.places), (false, "applications:firefox.desktop", false));
        let l = |t: &str| a.by_line(&t.split(' ').map(String::from).collect::<Vec<_>>()).map(|a| a.id.clone()).unwrap_or_default();
        assert_eq!([l("/usr/lib/firefox/firefox -P x"), l("python3 -u /usr/bin/tool --gui"), l("chromium --x"), l("flatpak run x"), l("bash"), l("")], ["firefox.desktop", "", "", "", "", ""]);
        assert_eq!(a.window("Game.EXE", "", 0).name, "Game");
        assert_eq!(a.window("", "", 0).id, "window:");
    }

    #[test]
    fn pins() {
        let a = apps(&[("a.desktop", "Name=A\nExec=a"), ("wine-b.desktop", "Name=B\nExec=b")]);
        for (p, want) in [("applications:a.desktop", Some("a.desktop")), ("[00000000-0000-0000-0000-000000000000]\napplications:wine-b.desktop", Some("wine-b.desktop")), ("applications:c.desktop", None), ("file:///x/a.desktop?iconData=abc", Some("a.desktop")), ("file:///usr/bin/true", None), ("steam://rungameid/620", Some("steam://rungameid/620")), ("", None)] {
            assert_eq!(a.pin(p).map(|w| w.id).as_deref(), want, "{p}");
        }
    }

    #[test]
    fn commands_and_names() {
        assert_eq!(command(r#"env A=b "/a b/c" --x="%f y" %U 100%% @@u %u @@"#), ["/a b/c", "--x= y", "100%"]);
        assert_eq!(command("env"), Vec::<String>::new());
        assert_eq!(flatpak("0::/user.slice/app.slice/app-flatpak-org.mozilla.firefox-1234.scope\n").as_deref(), Some("org.mozilla.firefox"));
        assert_eq!(flatpak("0::/app-org.kde.konsole-1.scope"), None);
        assert_eq!((site("https://youtube.com"), site("https://a.b/c/d?e")), ("youtube.com__".into(), "a.b__c_d".into()));
    }
}
