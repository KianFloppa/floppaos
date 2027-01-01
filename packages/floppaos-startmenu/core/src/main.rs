// SPDX-License-Identifier: GPL-3.0-or-later
//! What the start menu shows. It says one line of JSON whenever something is different: "state" (apps, pins, recent files, who is here) and "found"
//! (for a search). Between two of them it sleeps. What it is told, one list each:
//!
//!   ["set",{id,pins}]           first: the number of the start menu in the taskbar and the pins of its settings, for somebody who comes from the menu before
//!   ["open"] ["close"]          the files of the user are looked through while the menu is open and somebody types
//!   ["find",WORDS]
//!   ["pin",ID,BOOL] ["move",ID,PLACE] ["hide",ID,BOOL]
//!   ["used",ID]                 it was started from here: the search puts it higher
//!   ["forget",URL]              a recent file; "" is all of them
//!   ["do","lock|sleep|restart|off|logout|user"] ["do","windows|menu"]   the last two: restart once into Windows or to the boot menu, when "into" has them
//!
//! It keeps what was chosen in ~/.config/floppaos/start.json.

mod apps;
mod files;
mod find;
mod recent;
mod watch;

use apps::App;
use serde_json::{Map, Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The apps of KDE that ours took the place of. A pin goes along, when ours is there
const OURS: &[(&str, &str)] = &[
    ("org.kde.dolphin", "floppa-files"), ("org.kde.konsole", "floppa-terminal"), ("org.kde.kcalc", "floppa-calculator"), ("org.kde.kate", "floppa-notepad"), ("org.kde.kwrite", "floppa-notepad"), ("org.kde.gwenview", "floppa-media"),
    ("org.kde.haruna", "floppa-media"), ("org.kde.spectacle", "floppa-shot"), ("org.kde.plasma-systemmonitor", "floppa-task-manager"),
];
const USUAL: &[&str] = &["preferred://browser", "floppa-files", "systemsettings", "floppa-terminal", "floppa-notepad", "floppa-calculator", "floppa-media", "floppa-shot", "floppa-task-manager", "steam"];
/// Quiet for so long after a change: an update writes many files
const CALM: Duration = Duration::from_millis(400);
const NEW: u64 = 3 * 24 * 3600;

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

#[derive(Default)]
struct Start {
    apps: Vec<App>,
    recent: Vec<recent::Recent>,
    pins: Option<Vec<String>>,
    hidden: Vec<String>,
    used: Map<String, Value>,
    /// before this time nothing counts as new
    since: u64,
    browser: Option<String>,
    said: String,
    typed: String,
    open: bool,
    all_files: Option<Vec<PathBuf>>,
    looking: Option<Receiver<Vec<PathBuf>>>,
    /// what else this PC can restart into: "windows", "menu"
    into: Vec<String>,
}

fn keep_at() -> PathBuf { files::config().join("floppaos/start.json") }
fn full(id: &str) -> String { if id.ends_with(".desktop") { id.into() } else { format!("{id}.desktop") } }

/// The pins of the menu before: its order is in a file of KDE's, "[Favorites-org.kde.plasma.kicker.favorites.instance-12-global]"
fn before(id: &str) -> Vec<String> {
    let all = files::read("kactivitymanagerd-statsrc");
    let mut l: Vec<_> = all.iter().filter(|g| g.0.starts_with("Favorites-") && g.0.ends_with("-global")).filter_map(|(g, m)| Some((g.contains(&format!(".instance-{id}-")), m.get("ordering").filter(|o| !o.is_empty())?))).collect();
    l.sort_by_key(|x| !x.0);
    l.first().map(|x| files::list(x.1, ',')).unwrap_or_default()
}

impl Start {
    fn load(&mut self) { self.apps = apps::load(); self.browser = apps::browser(); }
    fn there(&self, id: &str) -> bool { self.apps.iter().any(|a| a.id == id) }
    /// "applications:org.kde.kcalc.desktop", "preferred://browser", "firefox": the id of an app that is there
    fn known(&self, pin: &str) -> Option<String> {
        if pin == "preferred://browser" { return self.browser.clone().filter(|b| self.there(b)).or_else(|| ["floppa-browser.desktop", "firefox.desktop"].iter().find(|b| self.there(b)).map(|b| b.to_string())) }
        let id = full(pin.strip_prefix("applications:").unwrap_or(pin).rsplit('/').next()?);
        if let Some(o) = OURS.iter().find(|o| full(o.0) == id).map(|o| full(o.1)).filter(|o| self.there(o)) { return Some(o) }
        self.there(&id).then_some(id)
    }
    fn begin(&mut self) {
        let v: Value = std::fs::read_to_string(keep_at()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let l = |k: &str| v[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>());
        (self.pins, self.hidden, self.used) = (l("pins"), l("hidden").unwrap_or_default(), v["used"].as_object().cloned().unwrap_or_default());
        self.since = v["since"].as_u64().unwrap_or_else(now);
    }
    fn keep(&self) {
        let f = keep_at();
        let part = f.with_extension("part");
        let t = serde_json::to_string_pretty(&json!({"pins": self.pins, "hidden": self.hidden, "used": self.used, "since": self.since})).unwrap_or_default();
        let done = f.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&part, t)).and_then(|()| std::fs::rename(&part, &f));
        if let Err(e) = done { eprintln!("start: {}: {e}", f.display()) }
    }
    /// The first time: what was pinned in the menu before, or what its settings say
    fn first(&mut self, how: &Value) {
        if self.pins.is_some() { return }
        let mut l: Vec<String> = before(how["id"].to_string().trim_matches('"')).iter().filter_map(|p| self.known(p)).collect();
        if l.is_empty() { l = how["pins"].as_array().map(|a| a.iter().filter_map(|p| self.known(p.as_str()?)).collect()).unwrap_or_default() }
        if l.is_empty() { l = USUAL.iter().filter_map(|p| self.known(p)).collect() }
        let mut once = vec![];
        for p in l { if !once.contains(&p) { once.push(p) } }
        self.pins = Some(once);
        self.keep();
    }
    fn times(&self, id: &str) -> u32 { self.used.get(id).and_then(Value::as_u64).unwrap_or(0).min(1000) as u32 }
    fn show(a: &App) -> Value { json!({"kind": if a.kind == "page" { "page" } else { "app" }, "id": a.id, "name": a.name, "about": a.about, "icon": a.icon, "file": a.file, "page": a.page, "actions": a.actions.iter().map(|x| json!({"id": x.0, "name": x.1})).collect::<Vec<_>>()}) }
    fn file(p: &str, name: &str, folder: bool) -> Value {
        let home = files::home().to_string_lossy().into_owned();
        let d = p.rsplit_once('/').map_or("", |d| d.0);
        let d = if d == home { "Home".into() } else { d.strip_prefix(&format!("{home}/")).unwrap_or(d).to_string() };
        json!({"kind": "file", "id": p, "name": name, "about": d, "url": files::to_url(p), "icon": if folder { "folder" } else { kind_of(name) }})
    }

    fn state(&mut self) {
        let shown = |a: &&App| a.kind != "page" && !a.kind.is_empty() && !self.hidden.contains(&a.id);
        let list: Vec<Value> = self.apps.iter().filter(shown).map(|a| {
            let mut v = Self::show(a);
            v["group"] = a.kind.into();
            // new: installed after the menu came, not started yet
            v["new"] = (a.since > self.since + 60 && a.since + NEW > now() && self.times(&a.id) == 0).into();
            v
        }).collect();
        let pins: Vec<Value> = self.pins.iter().flatten().filter_map(|p| self.apps.iter().find(|a| a.id == *p)).map(Self::show).collect();
        let recent: Vec<Value> = self.recent.iter().filter_map(|r| Some(Self::file(&files::from_url(&r.url)?, &r.name, false)).map(|mut v| { v["url"] = r.url.clone().into(); v })).collect();
        let hidden: Vec<Value> = self.apps.iter().filter(|a| self.hidden.contains(&a.id)).map(Self::show).collect();
        let t = json!({"type": "state", "apps": list, "pins": pins, "recent": recent, "hidden": hidden, "user": user(), "into": self.into, "due": restart_due()}).to_string();
        if t != self.said { say(&t); self.said = t; }
    }

    fn found(&mut self) {
        let typed = self.typed.trim().to_string();
        let mut l: Vec<Value> = vec![];
        if !typed.is_empty() {
            let hits = find::apps(&self.apps, &typed, |id| self.times(id));
            if let Some(n) = find::sum(&typed) { l.push(json!({"kind": "sum", "id": "sum", "name": n, "about": "Enter copies it", "icon": "accessories-calculator", "text": n})) }
            l.extend(hits.iter().filter(|a| a.kind != "page").take(8).map(|a| Self::show(a)));
            l.extend(hits.iter().filter(|a| a.kind == "page").take(5).map(|a| Self::show(a)));
            if let Some(all) = &self.all_files {
                l.extend(find::files(all, &typed, 8).into_iter().map(|p| Self::file(&p.to_string_lossy(), &p.file_name().unwrap_or_default().to_string_lossy(), p.is_dir())));
            } else if self.open && self.looking.is_none() && typed.chars().count() > 1 {
                let (put, get) = std::sync::mpsc::channel();
                let _ = std::thread::Builder::new().stack_size(512 << 10).spawn(move || put.send(find::walk(&files::home())));
                self.looking = Some(get);
            }
            let path = typed.strip_prefix('~').map_or(typed.clone(), |r| files::home().to_string_lossy().into_owned() + r);
            if path.starts_with('/') && let Ok(m) = std::fs::metadata(&path) { l.insert(0, Self::file(&path, &path, m.is_dir())) }
            let first = typed.split_whitespace().next().unwrap_or_default();
            if first.len() > 1 && !first.contains('/') && std::env::var("PATH").unwrap_or_else(|_| "/usr/bin".into()).split(':').any(|d| std::path::Path::new(d).join(first).is_file()) { l.push(json!({"kind": "run", "id": "run", "name": typed, "about": "Run in the terminal", "icon": "utilities-terminal", "text": typed})) }
            let page = !typed.contains(' ') && typed.split_once('.').is_some_and(|(a, b)| !a.is_empty() && b.len() > 1 && b.split('/').next().is_some_and(|e| e.chars().all(|c| c.is_ascii_alphabetic() || c == '.'))) || typed.starts_with("https://") || typed.starts_with("http://");
            let url = if page { if typed.contains("://") { typed.clone() } else { format!("https://{typed}") } } else { format!("https://duckduckgo.com/?q={}", typed.bytes().map(|b| if b.is_ascii_alphanumeric() { char::from(b).to_string() } else { format!("%{b:02X}") }).collect::<String>()) };
            // a web page or a file name: the web page only comes first when there is nothing else
            l.push(json!({"kind": "web", "id": "web", "name": typed, "about": if page { "Open the web page" } else { "Search the web" }, "icon": "internet-web-browser", "url": url}));
        }
        say(&json!({"type": "found", "words": self.typed, "hits": l, "more": self.looking.is_some()}).to_string());
    }

    fn told(&mut self, line: &[u8]) {
        let Ok(Value::Array(v)) = serde_json::from_slice::<Value>(line) else { return };
        let text = |n: usize| v.get(n).and_then(Value::as_str).unwrap_or_default().to_string();
        let yes = v.get(2) == Some(&Value::Bool(true));
        match text(0).as_str() {
            "set" => { self.into = into(); self.first(v.get(1).unwrap_or(&Value::Null)); self.state(); }
            "open" => { self.open = true; self.recent = recent::load(); self.state(); }
            "close" => { (self.open, self.all_files, self.looking) = (false, None, None); self.typed.clear(); self.into = into(); }
            "find" => { self.typed = text(1); self.found(); }
            "pin" => {
                let id = text(1);
                let l = self.pins.get_or_insert_default();
                let was = l.contains(&id);
                l.retain(|p| *p != id);
                if yes && (was || self.apps.iter().any(|a| a.id == id)) { l.push(id) }
                self.keep(); self.state();
            }
            "move" => {
                let (id, to) = (text(1), v.get(2).and_then(Value::as_u64).unwrap_or(0) as usize);
                // the place counts only the pins that are seen
                let there: Vec<String> = self.apps.iter().map(|a| a.id.clone()).collect();
                let l = self.pins.get_or_insert_default();
                if let Some(from) = l.iter().position(|p| *p == id) {
                    let one = l.remove(from);
                    let at = l.iter().enumerate().filter(|(_, p)| there.contains(p)).map(|(i, _)| i).nth(to).unwrap_or(l.len());
                    l.insert(at, one);
                    self.keep(); self.state();
                }
            }
            "hide" => { let id = text(1); self.hidden.retain(|h| *h != id); if yes { self.hidden.push(id) } self.keep(); self.state(); }
            "used" => { let id = text(1); if self.there(&id) { let n = self.times(&id) + 1; self.used.insert(id, n.into()); self.keep(); self.state(); } }
            "forget" => { recent::forget(&text(1)); self.recent = recent::load(); self.state(); }
            "do" => act(&text(1)),
            _ => {}
        }
    }
}

/// Icons of file kinds, by the end of the name
fn kind_of(name: &str) -> &'static str {
    let e = name.rsplit_once('.').map_or(String::new(), |e| e.1.to_ascii_lowercase());
    match e.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "avif" | "bmp" | "svg" => "image-x-generic",
        "mp4" | "mkv" | "webm" | "mov" | "avi" => "video-x-generic",
        "mp3" | "wav" | "flac" | "ogg" | "opus" | "m4a" => "audio-x-generic",
        "zip" | "7z" | "rar" | "gz" | "xz" | "zst" | "tar" => "package-x-generic",
        "pdf" => "application-pdf",
        "doc" | "docx" | "odt" => "x-office-document",
        "xls" | "xlsx" | "ods" | "csv" => "x-office-spreadsheet",
        "ppt" | "pptx" | "odp" => "x-office-presentation",
        "exe" | "msi" => "application-x-ms-dos-executable",
        "html" | "htm" => "text-html",
        "sh" | "py" | "rs" | "js" | "json" | "xml" | "toml" => "text-x-script",
        _ => "text-x-generic",
    }
}

fn user() -> Value {
    let id = std::env::var("USER").unwrap_or_default();
    let t = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    let full = t.lines().map(|l| l.split(':').collect::<Vec<_>>()).find(|f| f[0] == id).and_then(|f| f.get(4)?.split(',').next().map(String::from)).filter(|n| !n.is_empty()).unwrap_or(id.clone());
    let face = [PathBuf::from("/var/lib/AccountsService/icons").join(&id), files::home().join(".face.icon"), files::home().join(".face")].into_iter().find(|f| f.is_file()).map_or(String::new(), |f| f.to_string_lossy().into_owned());
    json!({"name": full, "face": face})
}

/// KDE's session does the work and asks before it turns off
/// The program of floppaos-setup that knows Windows and the boot menu, and sets what the next start is
fn restart_into() -> std::ffi::OsString { std::env::var_os("FLOPPAOS_RESTART_INTO").unwrap_or("/usr/lib/floppaos/restart-into".into()) }
/// Asked when the menu comes and each time it closes, so opening it never waits for it
fn into() -> Vec<String> {
    let said = Command::new(restart_into()).arg("list").stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    said.lines().filter(|l| ["windows", "menu"].contains(l)).map(String::from).collect()
}
/// An update of a core part leaves this note until the PC has restarted (floppaos-setup, restart-needed)
fn restart_due() -> bool { std::path::Path::new(&std::env::var_os("FLOPPAOS_RESTART_NOTE").unwrap_or("/run/floppaos-restart-needed".into())).exists() }

/// First what the next start is, then the restart, and only when the first worked: nobody waits for Windows and gets FloppaOS again.
/// No question in between: with "Cancel" there, a later restart would go to Windows
fn restart_to(what: String) {
    std::thread::spawn(move || {
        let run = |c: &mut Command| c.stdin(Stdio::null()).stdout(Stdio::null()).status().is_ok_and(|s| s.success());
        let set = run(Command::new(std::env::var_os("FLOPPAOS_PKEXEC").unwrap_or("pkexec".into())).arg(restart_into()).arg(&what));
        let gone = set && run(Command::new(std::env::var_os("FLOPPAOS_BUSCTL").unwrap_or("busctl".into())).args(["--user", "call", "org.kde.Shutdown", "/Shutdown", "org.kde.Shutdown", "logoutAndReboot"]));
        if !gone {
            let place = if what == "windows" { "Windows" } else { "the boot menu" };
            let _ = Command::new("notify-send").args(["-a", "FloppaOS", "-i", "floppaos", &format!("Could not restart into {place}"), "Nothing was changed. Restart the PC and choose it at the start."]).status();
        }
    });
}

fn act(what: &str) {
    if ["windows", "menu"].contains(&what) { return restart_to(what.into()) }
    let l: &[&str] = match what {
        "lock" => &["call", "org.freedesktop.ScreenSaver", "/ScreenSaver", "org.freedesktop.ScreenSaver", "Lock"],
        "restart" => &["call", "org.kde.LogoutPrompt", "/LogoutPrompt", "org.kde.LogoutPrompt", "promptReboot"],
        "off" => &["call", "org.kde.LogoutPrompt", "/LogoutPrompt", "org.kde.LogoutPrompt", "promptShutDown"],
        "logout" => &["call", "org.kde.LogoutPrompt", "/LogoutPrompt", "org.kde.LogoutPrompt", "promptLogout"],
        "sleep" => &["--system", "call", "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager", "Suspend", "b", "true"],
        _ => return,
    };
    let mut c = Command::new(std::env::var_os("FLOPPAOS_BUSCTL").unwrap_or("busctl".into()));
    if what != "sleep" { c.arg("--user"); }
    match c.args(l).stdin(Stdio::null()).stdout(Stdio::null()).spawn() {
        Ok(mut c) => { std::thread::spawn(move || c.wait()); }
        Err(e) => eprintln!("start: busctl: {e}"),
    }
}

fn say(line: &str) {
    let mut o = std::io::stdout().lock();
    if writeln!(o, "{line}").and_then(|_| o.flush()).is_err() { std::process::exit(0) }
}

fn main() {
    let mut s = Start::default();
    let mut watch = watch::Watch::new();
    s.begin();
    s.load();
    s.recent = recent::load();
    let (mut later, mut changed, mut buf) = (None::<Instant>, watch::Changed::default(), Vec::new());
    loop {
        let wait = later.map(|t| t.saturating_duration_since(Instant::now())).into_iter().chain(s.looking.is_some().then_some(Duration::from_millis(30))).min().map_or(-1, |d| d.as_millis() as i32 + 1);
        let mut p = [0, watch.fd()].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
        // SAFETY: two entries that are there
        unsafe { libc::poll(p.as_mut_ptr(), 2, wait) };
        if p[1].revents != 0 {
            let c = watch.hear();
            changed.apps |= c.apps;
            changed.recent |= c.recent;
            if c.apps || c.recent { later = Some(Instant::now() + CALM) }
        }
        if p[0].revents != 0 {
            let mut b = [0u8; 4096];
            // SAFETY: reads at most what fits
            let n = unsafe { libc::read(0, b.as_mut_ptr().cast(), b.len()) };
            if n <= 0 { return }
            buf.extend_from_slice(&b[..n as usize]);
            let mut last = None;
            while let Some(e) = buf.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = buf.drain(..=e).collect();
                // of several letters typed at once only the last search counts
                if line.starts_with(b"[\"find\"") { last = Some(line) } else { if let Some(l) = last.take() { s.told(&l) } s.told(&line) }
            }
            if let Some(l) = last { s.told(&l) }
            if buf.len() > 1 << 20 { buf.clear() }
        }
        if later.is_some_and(|t| t <= Instant::now()) {
            later = None;
            if changed.apps { watch.look(); s.load() }
            if changed.recent { s.recent = recent::load() }
            changed = watch::Changed::default();
            if s.pins.is_some() { s.state() }
        }
        if let Some(l) = s.looking.as_ref().and_then(|r| match r.try_recv() { Ok(l) => Some(l), Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(vec![]), _ => None }) {
            (s.looking, s.all_files) = (None, Some(l));
            s.found();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn with(ids: &[&str]) -> Start { Start { apps: ids.iter().map(|i| App { id: full(i), name: i.to_string(), kind: "Other", ..App::default() }).collect(), browser: Some("firefox.desktop".into()), ..Start::default() } }
    #[test]
    fn pins_from_before() {
        let s = with(&["floppa-calculator", "org.kde.kcalc", "org.kde.konsole", "firefox"]);
        assert_eq!(["applications:org.kde.kcalc.desktop", "org.kde.konsole.desktop", "preferred://browser", "gone.desktop", "/usr/share/applications/firefox.desktop"].map(|p| s.known(p)), [Some("floppa-calculator.desktop".into()), Some("org.kde.konsole.desktop".into()), Some("firefox.desktop".into()), None, Some("firefox.desktop".into())]);
    }
    #[test]
    fn icons() { assert_eq!((kind_of("a.MP4"), kind_of("b"), kind_of("c.tar.gz")), ("video-x-generic", "text-x-generic", "package-x-generic")) }
}
