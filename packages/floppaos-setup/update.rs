// FloppaOS Update: what is behind the page Update FloppaOS in System Settings. SPDX-License-Identifier: GPL-3.0-or-later
//   floppaos-update            opens the page (or a terminal with --install, should the page be missing)
//   floppaos-update --facts    version, news, what the last look found and whether a restart is needed, as JSON
//   floppaos-update --check    looks for updates (checkupdates, no password). Says on the way what it does: a line of JSON each time
//   floppaos-update --reopen ID...  closes open apps that still run their old version and starts them again
//   floppaos-update --install  installs them with pacman -Syu through pkexec: the desktop asks for the password. Says how far it is
use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::{fs::MetadataExt, process::CommandExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{env, fs, thread};
#[path = "json.rs"]
mod json;
use json::{list, quoted};

fn place(name: &str, usual: &str) -> PathBuf { env::var_os(name).map_or_else(|| usual.into(), PathBuf::from) }
fn home(name: &str, usual: &str) -> PathBuf {
    env::var_os(name).filter(|v| !v.is_empty()).map_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(usual), PathBuf::from)
}
fn log_file() -> PathBuf { place("FLOPPAOS_UPDATE_LOG", "/run/floppaos-update.log") }
/// update-system holds it while it works
fn runs() -> PathBuf { place("FLOPPAOS_UPDATE_LOCK", "/run/floppaos-update.lock") }
/// and leaves its exit code here
fn result() -> PathBuf { place("FLOPPAOS_UPDATE_RESULT", "/run/floppaos-update.result") }
/// written by restart-needed
fn restart() -> PathBuf { place("FLOPPAOS_RESTART_NEEDED", "/run/floppaos-restart-needed") }
/// the version before the last update, so its news can be shown until the user signs out
fn before() -> PathBuf { place("XDG_RUNTIME_DIR", "/tmp").join("floppaos-update-before") }
/// when somebody last looked for updates and got an answer; the answer is in it
fn looked_file() -> PathBuf { home("XDG_STATE_HOME", ".local/state").join("floppaos-update-looked") }
/// what checkupdates has just loaded
fn lists() -> PathBuf { place("CHECKUPDATES_DB", &format!("/tmp/checkup-db-{}", me())) }
const PAGE: &str = "/usr/lib/qt6/plugins/plasma/kcms/systemsettings/kcm_floppaos_update.so";

unsafe extern "C" { safe fn getuid() -> u32; safe fn kill(pid: i32, signal: i32) -> i32; }
fn me() -> u32 { getuid() }
fn text(p: &Path) -> Option<String> { fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned()) }
fn seconds(t: SystemTime) -> f64 { t.duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) }
fn changed(p: &Path) -> Option<f64> { fs::metadata(p).ok()?.modified().ok().map(seconds) }
fn version() -> String { text(&place("FLOPPAOS_VERSION_FILE", "/usr/share/floppaos/version")).map_or("unknown".into(), |v| v.trim().into()) }

// ---------------------------------------------------------------- names

const SYSTEM: &str = "FloppaOS system";
const NAMES: [(&str, &str); 25] = [("floppaos-files", "Floppa Files"), ("floppaos-task-manager", "Task Manager"), ("floppaos-mouse", "Mouse settings"), ("floppaos-settings", "System Settings"),
    ("floppaos-look", "Taskbar and look"), ("floppaos-theme-parts", "Taskbar and look"), ("floppaos-shot", "Floppa Shot"), ("floppaos-notepad", "Floppad"), ("floppaos-media", "Floppa Media"),
    ("floppaos-launcher", "Floppa Launcher"), ("floppaos-chat", "FloppaChat"), ("floppaos-streamchat", "Floppa StreamChat"), ("floppaos-finals-data", "FINALS-DATA"), ("floppaos-cut", "Floppa Cut"),
    ("floppa-studio", "Floppa Studio"), ("floppa-browser", "Floppa Browser"), ("floppaos-epic", "Epic Games"), ("floppaos-claude", "Claude"), ("lact", "GPU settings (LACT)"), ("steam", "Steam"),
    ("discord", "Discord"), ("mesa", "Graphics driver"), ("vulkan-radeon", "Graphics driver"), ("nvidia-utils", "Graphics driver"), ("plasma-desktop", "Desktop")];
/// The name the user knows a package by. None: a part nobody knows, only counted
fn known(p: &str) -> Option<&'static str> {
    NAMES.iter().find(|n| n.0 == p).map(|n| n.1).or(match p {
        "plasma-workspace" | "kwin" => Some("Desktop"),
        _ if p.starts_with("floppaos-") => Some(SYSTEM),
        _ if p.split('-').next() == Some("linux") && !p.contains("firmware") && !p.contains("headers") => Some("Linux kernel"),
        _ => None,
    })
}
/// One package that has an update
#[derive(Clone)]
struct New { package: String, from: String, to: String }
/// "1:26.3.3-1" is 26.3.3 for everybody but pacman
fn short(v: &str) -> &str { let v = v.split_once(':').map_or(v, |x| x.1); v.rsplit_once('-').map_or(v, |x| x.0) }
/// [name, from, to]: what the user knows first, the rest only counted
fn readable(all: &[New]) -> Vec<[String; 3]> {
    let (mut out, mut rest): (Vec<[String; 3]>, usize) = (vec![], 0);
    for n in all {
        let Some(name) = known(&n.package) else { rest += 1; continue };
        // the system's own version is the one of floppaos-common, with a 1 in front
        let v = match name { SYSTEM if n.package != "floppaos-common" => None, SYSTEM => Some((short(&n.from).trim_start_matches("1."), short(&n.to).trim_start_matches("1."))), _ => Some((short(&n.from), short(&n.to))) };
        let at = out.iter().position(|o| o[0] == name).unwrap_or_else(|| { out.push([name.into(), String::new(), String::new()]); out.len() - 1 });
        if let Some((a, b)) = v && out[at][2].is_empty() && a != b { out[at] = [name.into(), a.into(), b.into()] }
    }
    out.sort_by_key(|o| o[0] != SYSTEM);
    if rest > 0 { out.push([format!("{rest} {}system part{}", if out.is_empty() { "" } else { "other " }, if rest == 1 { "" } else { "s" }), String::new(), String::new()]) }
    out
}

/// The lines of news.txt for every version above `since` (all of the newest one when it is unknown)
fn news(all: &str, since: Option<&str>) -> Vec<String> {
    let number = |l: &str| { let l = l.split_once('-').map_or(l, |x| x.0); l.split('.').count() == 3 && l.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())) };
    let bare = |v: &str| v.split('-').next().unwrap_or("").to_string();
    let (mut out, mut found) = (vec![], false);
    for l in all.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if !number(l) { out.push(l.into()); continue }
        if since.is_some_and(|s| bare(s) == bare(l)) || found && since.is_none() { break }
        found = true;
    }
    out
}

// ---------------------------------------------------------------- what goes on

fn held(lock: &Path) -> bool {
    match fs::File::open(lock) { Ok(f) => f.try_lock_shared().is_err(), Err(e) => e.kind() != std::io::ErrorKind::NotFound }
}
/// Is "More space for FloppaOS" at work? It holds this lock while it does something
fn drives_change() -> bool { held(Path::new("/run/floppaos-space.lock")) }

fn megabytes(b: u64) -> String { let m = b as f64 / 1048576.0; if m < 10.0 { format!("{m:.1} MB") } else { format!("{m:.0} MB") } }
/// Lines like "upgrading mesa..." or " mesa-1-x86_64 downloading..."
fn of<'a>(log: &'a str, words: &'a [&'a str]) -> impl Iterator<Item = &'a str> {
    log.lines().filter_map(move |l| l.strip_suffix("...").filter(|l| !l.starts_with(' ')).and_then(|l| words.iter().find_map(|w| l.strip_prefix(w)?.strip_prefix(' '))).filter(|n| !n.contains(' ')))
}
/// (percent, what is happening) from pacman's output. 0: nobody knows how long it takes. bytes: (of the packages, of these and the lists), only while it downloads
fn progress(log: &str, bytes: Option<(u64, u64)>) -> (u32, String) {
    let again = if log.contains(":: The server is too slow") { ". The server was too slow, so another one is used now" } else { "" };
    let start = log.rfind("\nPackages (").map(|i| i + 1).or_else(|| log.starts_with("Packages (").then_some(0));
    let count = start.and_then(|i| log[i + 10..].split(')').next()?.parse::<u32>().ok());
    let (Some(start), Some(n)) = (start, count.filter(|n| *n > 0)) else {
        if log.contains("\nresolving dependencies") { return (0, "Working out what fits together".into()) }
        return (0, match bytes { Some((_, b)) if b > 100_000 => format!("Loading the package lists: {}{again}", megabytes(b)), _ => format!("Asking the update servers{again}") });
    };
    let now = &log[start..];
    let checks = now.lines().rev().find(|l| !l.is_empty()).is_some_and(|l| l.starts_with("checking ") || l.starts_with("loading package files"));
    if let Some((got, _)) = bytes {
        if checks { return (40, "Checking what was downloaded".into()) }
        let size = now.lines().filter_map(|l| l.strip_prefix("Total Download Size:")).next_back().and_then(|l| {
            let mut w = l.split_whitespace();
            Some(w.next()?.parse::<f64>().ok()? * match w.next()? { "KiB" => 1024.0, "MiB" => 1048576.0, "GiB" => 1073741824.0, _ => return None })
        }).filter(|w| *w > 0.0);
        if let Some(whole) = size {
            let got = (got as f64).min(whole);
            return (((40.0 * got / whole) as u32).clamp(1, 40), format!("Downloading: {:.0} of {:.0} MB{again}", got / 1048576.0, whole / 1048576.0));
        }
    }
    let done: Vec<&str> = of(now, &["upgrading", "installing", "reinstalling", "downgrading"]).collect();
    if let Some(last) = done.last() {
        let d = (done.len() as u32).min(n);
        // the end takes a while too: "(3/12) Updating linux initcpios..."
        let hook = now.split_once(":: Running post-transaction hooks...").and_then(|(_, h)| h.lines().rev().find_map(|l| { let (a, b) = l.strip_prefix('(')?.split_once(')')?.0.split_once('/')?; Some((a.trim().parse::<u32>().ok()?, b.trim().parse::<u32>().ok()?)) }));
        if let Some((a, b)) = hook.filter(|h| h.1 > 0) { return (90 + 9 * a.min(b) / b, format!("Finishing: step {a} of {b}")) }
        return (40 + 50 * d / n, format!("Installing {d} of {n}: {last}"));
    }
    if checks { return (40, "Checking the packages".into()) }
    let got = (now.lines().filter(|l| l.starts_with(' ') && l.ends_with(" downloading...")).count() as u32).min(n);
    ((40 * got / n).max(1), if got == 0 { "Getting ready".into() } else { format!("Downloading {got} of {n}") })
}

// ---------------------------------------------------------------- open apps that are still the old version

fn folders() -> Vec<PathBuf> { env::var("FLOPPAOS_ENTRIES").unwrap_or("/usr/local/share/applications:/usr/share/applications".into()).split(':').map(PathBuf::from).collect() }
struct Entry { name: String, icon: String, command: String }
fn base(p: &str) -> &str { p.rsplit('/').next().unwrap_or(p) }
/// A start menu entry that is shown
fn entry(id: &str, all: &[PathBuf]) -> Option<Entry> {
    let t = all.iter().find_map(|f| text(&f.join(format!("{id}.desktop"))))?;
    let mut d: HashMap<&str, &str> = HashMap::new();
    d.extend(t.split("\n[").next()?.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('=')));
    if d.get("NoDisplay") == Some(&"true") || d.get("Hidden") == Some(&"true") { return None }
    let command = d.get("Exec").and_then(|e| e.split_whitespace().next()).unwrap_or("").trim_matches('"');
    Some(Entry { name: d.get("Name").unwrap_or(&id).to_string(), icon: d.get("Icon").unwrap_or(&"").to_string(), command: base(command).into() })
}
/// "/a/app-org.kde.konsole@12ab.service/tab" was started from the start menu or taskbar as org.kde.konsole
fn app_of(group: &str) -> String {
    let g = group.trim().rsplit('/').find(|g| g.starts_with("app-")).unwrap_or("");   // tabs have groups inside
    let g = g.strip_prefix("app-").unwrap_or("");
    let name = if let Some(s) = g.strip_suffix(".service") { s.rsplit_once('@').map(|x| x.0) } else { g.strip_suffix(".scope").and_then(|s| s.rsplit_once('-')).filter(|x| !x.1.is_empty() && x.1.bytes().all(|b| b.is_ascii_digit())).map(|x| x.0) };
    let mut parts = name.unwrap_or("").split("\\x");
    let first = parts.next().unwrap_or("").to_string();
    parts.fold(first, |all, p| match p.get(..2).and_then(|h| u8::from_str_radix(h, 16).ok()) { Some(c) => format!("{all}{}{}", c as char, &p[2..]), None => format!("{all}\\x{p}") })
}
struct Old { id: String, name: String, icon: String, pids: Vec<i32> }
/// Open apps whose program file was replaced by an update: they go on running in the old version until they are opened again
fn still_old() -> Vec<Old> {
    let entries = folders();
    let mut by_command: Option<HashMap<String, String>> = None;
    let mut out: Vec<Old> = vec![];
    for p in fs::read_dir(place("FLOPPAOS_PROC", "/proc")).into_iter().flatten().flatten() {
        let (Ok(pid), Ok(m)) = (p.file_name().to_string_lossy().parse::<i32>(), p.metadata()) else { continue };
        if m.uid() != me() { continue }
        let Ok(exe) = fs::read_link(p.path().join("exe")) else { continue };
        let Some(exe) = exe.to_str().and_then(|e| e.strip_suffix(" (deleted)")).filter(|e| Path::new(e).exists()) else { continue };
        let Some(group) = text(&p.path().join("cgroup")) else { continue };
        let mut id = app_of(&group);
        let mut e = if id.is_empty() { None } else { entry(&id, &entries) };
        // a program that was started by another app is in that app's group
        if e.as_ref().is_none_or(|e| e.command != base(exe) && id != "systemsettings") {
            let all = by_command.get_or_insert_with(|| {
                let files = entries.iter().rev().flat_map(|f| fs::read_dir(f).into_iter().flatten().flatten()).filter_map(|f| f.file_name().to_str()?.strip_suffix(".desktop").map(String::from));
                files.filter_map(|id| Some((entry(&id, &entries)?.command, id))).collect()
            });
            id = all.get(base(exe)).cloned().unwrap_or_default();
            e = if id.is_empty() { None } else { entry(&id, &entries) };
        }
        let Some(e) = e else { continue };
        match out.iter_mut().find(|o| o.id == id) { Some(o) => o.pids.push(pid), None => out.push(Old { id, name: e.name, icon: e.icon, pids: vec![pid] }) }
    }
    out.sort_by_key(|o| o.name.to_lowercase());
    out
}
fn alive(pid: &i32) -> bool { fs::read_to_string(format!("/proc/{pid}/status")).is_ok_and(|s| !s.contains("\nState:\tZ")) }
fn quiet(c: &mut Command) -> &mut Command { c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()) }
fn reopen(names: &[String]) {
    let apps = still_old();
    for app in names.iter().filter_map(|n| apps.iter().find(|a| a.id == *n)) {
        for (signal, wait) in [(15, 8), (9, 2)] {
            for p in &app.pids { kill(*p, signal); }
            let end = Instant::now() + Duration::from_secs(wait);
            while Instant::now() < end && app.pids.iter().any(alive) { thread::sleep(Duration::from_millis(100)) }
            if !app.pids.iter().any(alive) { break }
        }
        let there = |p: &str| env::var_os("PATH").is_some_and(|all| env::split_paths(&all).any(|d| d.join(p).is_file()));
        let mut c = if app.id == "systemsettings" { let mut c = Command::new("systemsettings"); c.arg("kcm_floppaos_update"); c }   // this very page
            else if there("kstart") { let mut c = Command::new("kstart"); c.args(["--application", &app.id]); c }
            else { let mut c = Command::new("gio"); c.arg("launch").arg(folders().iter().map(|d| d.join(format!("{}.desktop", app.id))).find(|f| f.exists()).unwrap_or_default()); c };
        let _ = quiet(&mut c).process_group(0).spawn();
        println!("{} started again", app.name);
    }
    thread::sleep(Duration::from_millis(500));
}

// ---------------------------------------------------------------- facts

/// "2026-12-29T02:10:11+0100" in seconds since 1970
fn moment(t: &str) -> Option<i64> {
    let n = |a: usize, b: usize| t.get(a..b)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 1 - 719468;
    let away = (n(20, 22)? * 60 + n(22, 24)?) * if t.get(19..20)? == "-" { -60 } else { 60 };
    Some(days * 86400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)? - away)
}
/// When the last update of the whole system was installed, from pacman's own notes
fn updated_in(log: &str) -> i64 {
    let mut end = log.len();
    while let Some(i) = log[..end].rfind("starting full system upgrade") {
        // was anything installed after it?
        if let Some(t) = log[i..].lines().find_map(|l| l.strip_prefix('[')?.split_once("] [ALPM] transaction completed").map(|x| x.0)) { return moment(t).unwrap_or(0) }
        end = i;
    }
    0
}
fn updated() -> i64 {
    use std::io::{Seek, SeekFrom};
    let Ok(mut f) = fs::File::open(place("FLOPPAOS_PACMAN_LOG", "/var/log/pacman.log")) else { return 0 };
    let size = f.metadata().map_or(0, |m| m.len());
    let mut b = vec![];
    let _ = f.seek(SeekFrom::Start(size.saturating_sub(4 << 20)));
    let _ = f.read_to_end(&mut b);
    updated_in(&String::from_utf8_lossy(&b))
}
fn facts() -> String {
    let now = version();
    let all = text(&place("FLOPPAOS_NEWS", "/usr/share/floppaos/news.txt")).unwrap_or_default();
    let was = text(&before()).map(|b| b.trim().to_string()).filter(|b| !b.is_empty() && *b != now);
    let fresh = Some(was.map_or(vec![], |b| news(&all, Some(&b)))).filter(|n| !n.is_empty()).unwrap_or_else(|| news(&all, None));
    let old = still_old().iter().map(|a| format!("{{\"id\": {}, \"name\": {}, \"icon\": {}}}", quoted(&a.id), quoted(&a.name), quoted(&a.icon))).collect::<Vec<_>>();
    let (updated, looked) = (updated(), changed(&looked_file()).unwrap_or(0.0));
    // what the last look found still counts, unless something was installed since
    let last = text(&looked_file()).filter(|t| t.starts_with("\"found\"") && looked > updated as f64 && seconds(SystemTime::now()) - looked < 43200.0).map_or(String::new(), |t| format!(", {}", t.trim()));
    format!("{{\"version\": {}, \"news\": {}, \"restart\": {}, \"drives\": {}, \"running\": {}, \"old\": {}, \"looked\": {}, \"updated\": {updated}{last}}}",
        quoted(&now), list(fresh.iter().map(|n| quoted(n))), restart().exists(), drives_change(), held(&runs()), list(old), looked as i64)
}

// ---------------------------------------------------------------- looking for updates

/// Apps that update themselves: each user runs a copy of their own (run-app). (package, file, folder in ~/.local/share)
const OWN_COPY: [(&str, &str, &str); 5] = [("floppaos-finals-data", "FinalsData-linux-x86_64", "floppaos/apps"), ("floppaos-streamchat", "FloppaStreamChat", "floppaos/apps"),
    ("floppaos-chat", "FloppaChat", "floppaos/apps"), ("floppaos-cut", "FloppaCut", "floppaos/apps"), ("floppaos-launcher", "FloppaLauncher.x86_64", "FloppaLauncher")];
/// Does this package bring nothing new, because the app has already updated its own copy to that version (or a newer one)?
fn already_there(package: &str) -> bool {
    let look = || -> Option<bool> {
        let (_, file, folder) = OWN_COPY.iter().find(|o| o.0 == package)?;
        let mine = home("XDG_DATA_HOME", ".local/share").join(folder).join(file);
        let came = text(Path::new(&format!("{}.packaged", mine.display())))?;   // what run-app put there
        let when = changed(&mine)?;
        let have = said(Command::new("sha256sum").arg("--").arg(&mine))?.split_whitespace().next()?.trim_start_matches('\\').to_string();
        let desc = said(Command::new("tar").arg("-xOf").arg(lists().join("sync/floppaos.db")).args(["--wildcards", &format!("{package}-[0-9]*/desc")]))?;
        let build = desc.lines().find_map(|l| l.strip_prefix("app-build-")?.strip_prefix(package)?.strip_prefix('='));
        let built = desc.lines().skip_while(|l| *l != "%BUILDDATE%").nth(1).and_then(|b| b.parse::<f64>().ok());
        // the very same file, or one the app fetched itself after this package was built
        Some(build == Some(&have) || have != came.trim() && built.is_some_and(|b| when > b))
    };
    look().unwrap_or(false)
}
fn said(c: &mut Command) -> Option<String> { let o = c.stderr(Stdio::null()).output().ok()?; o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned()) }

/// How much of the lists has come since then (what is new, or still coming)
fn arrived(folder: &Path, since: SystemTime) -> u64 {
    let since = seconds(since) as i64;
    fs::read_dir(folder).into_iter().flatten().flatten().map(|e| match e.metadata() {
        Ok(m) if m.is_dir() => arrived(&e.path(), UNIX_EPOCH + Duration::from_secs(since as u64)),
        Ok(m) if m.ctime() >= since && !e.file_name().to_string_lossy().ends_with(".sig") => m.len(),
        _ => 0,
    }).sum()
}
struct Found { how: &'static str, new: Vec<New>, output: String }
fn look_for_updates(say: &mut dyn FnMut(&str)) -> Found {
    let only = |how| Found { how, new: vec![], output: String::new() };
    if drives_change() { return only("drives") }
    let whole = Instant::now();
    let mut output = String::new();
    for turn in 1..=3 {
        let (start, began) = (Instant::now(), SystemTime::now());
        say("Asking the update servers");
        // with an end: a server that does not answer kept this searching for minutes
        let mut c = Command::new("timeout");
        c.args(["-k", "5", "45", "sh", "-c", "exec checkupdates --nocolor 2>&1"]).env("CHECKUPDATES_DB", lists()).stdin(Stdio::null()).stdout(Stdio::piped());
        let mut job = match c.spawn() { Ok(j) => j, Err(e) => return Found { output: e.to_string(), ..only("failed") } };
        let mut pipe = job.stdout.take();
        let reader = thread::spawn(move || { let mut b = vec![]; if let Some(p) = &mut pipe { let _ = p.read_to_end(&mut b); } String::from_utf8_lossy(&b).into_owned() });
        let code = loop {
            if let Ok(Some(s)) = job.try_wait() { break s.code().unwrap_or(137) }
            thread::sleep(Duration::from_millis(150));
            let b = arrived(&lists(), began);
            if b > 20_000 { say(&format!("Loading the package lists: {}", megabytes(b))) } else if start.elapsed().as_secs() >= 5 { say(&format!("Waiting for the update server: {} seconds", start.elapsed().as_secs())) }
        };
        output = reader.join().unwrap_or_default();
        let new: Vec<New> = output.lines().filter_map(|l| { let (a, to) = l.split_once(" -> ")?; let mut w = a.split_whitespace(); Some(New { package: w.next()?.into(), from: w.next().unwrap_or("").into(), to: to.trim().into() }) }).collect();
        match code {
            124 | 137 => return only("slow"),
            2 => return only("none"),
            0 if !new.is_empty() => {
                let new: Vec<New> = new.into_iter().filter(|n| !already_there(&n.package)).collect();
                if new.is_empty() { return only("none") }
                let output = output.lines().filter(|l| new.iter().any(|n| l.split(' ').next() == Some(&n.package)) || !l.contains(" -> ")).map(|l| format!("{l}\n")).collect();
                return Found { how: "some", new, output };
            }
            _ => {}
        }
        // for a few seconds after a new update the list is being swapped
        if turn == 3 || whole.elapsed().as_secs() > 60 { break }
        say("The list is being renewed on the server. Trying again");
        thread::sleep(Duration::from_secs_f64(env::var("FLOPPAOS_UPDATE_WAIT").ok().and_then(|w| w.parse().ok()).unwrap_or(4.0)));
    }
    Found { how: "failed", new: vec![], output }
}
fn check() {
    let mut last = String::new();
    let f = look_for_updates(&mut |step| if step != last { last = step.into(); println!("{{\"step\": {}}}", quoted(step)); let _ = std::io::stdout().flush(); });
    let r = readable(&f.new);
    let names = r.iter().map(|n| n[0].as_str()).collect::<Vec<_>>().join(", ");
    let all = list(r.iter().map(|n| format!("{{\"name\": {}, \"from\": {}, \"to\": {}}}", quoted(&n[0]), quoted(&n[1]), quoted(&n[2]))));
    let answer = format!("\"found\": \"{}\", \"names\": {}, \"list\": {all}, \"output\": {}", f.how, quoted(&names), quoted(&f.output));
    if matches!(f.how, "some" | "none") {
        let _ = looked_file().parent().map(fs::create_dir_all);
        let _ = fs::write(looked_file(), &answer);
    }
    println!("{{{answer}, \"step\": \"\", \"looked\": {}, \"updated\": {}}}", changed(&looked_file()).unwrap_or(0.0) as i64, updated());
}

// ---------------------------------------------------------------- installing

/// Lines like " 40% Downloading" say how far it is, all others are pacman's own. follow: one that runs already (or just ended)
fn install(follow: bool) -> i32 {
    let ended = || matches!((changed(&result()), changed(&before())), (Some(a), Some(b)) if a > b);
    if follow && !held(&runs()) && !ended() { println!("error: It was interrupted. Press Update now to go on."); return 1 }
    let follow = follow || held(&runs());
    if drives_change() { println!("error: More space for FloppaOS is still working. Updates have to wait until it is done."); return 1 }
    let stamp = || fs::metadata(log_file()).map(|m| (m.mtime(), m.mtime_nsec(), m.len())).ok();
    let mut old = None;
    let mut job = None;
    if !follow {
        let _ = fs::write(before(), version());
        old = stamp();
        println!("  0% Type your password in the window that opens");
        let _ = std::io::stdout().flush();
        match Command::new("pkexec").arg(place("FLOPPAOS_UPDATE_HELPER", "/usr/lib/floppaos/update-system")).spawn() { Ok(j) => job = Some(j), Err(e) => { println!("error: {e}"); return 1 } }
    }
    let (mut shown, mut line, mut log) = (0, String::new(), String::new());
    let code = loop {
        let over = match &mut job {
            Some(j) => j.try_wait().ok().flatten().map(|s| s.code().unwrap_or(1)),
            None => (!held(&runs())).then(|| text(&result()).and_then(|r| r.trim().parse().ok()).unwrap_or(1)),   // somebody else started it
        };
        if stamp() != old || follow { log = text(&log_file()).unwrap_or_default() }
        if !log.is_empty() {
            if log.len() < shown { shown = 0 }
            let end = log.rfind('\n').map_or(0, |i| i + 1).max(shown);
            // pacman prints its questions even when nobody is asked
            for l in log.get(shown..end).unwrap_or("").lines().filter(|l| !(l.starts_with(":: Proceed with ") && l.contains("[Y/n]"))) { println!("{l}") }
            shown = end;
            let bytes = text(&place("FLOPPAOS_UPDATE_BYTES", "/run/floppaos-update.bytes")).map(|b| { let mut w = b.split_whitespace().map(|n| n.parse().unwrap_or(0)); let a = w.next().unwrap_or(0); (a, w.next().unwrap_or(a)) });
            let (percent, what) = progress(&log, bytes);
            let now = format!("{percent:3}% {what}");
            if now != line { println!("{now}"); line = now }
            let _ = std::io::stdout().flush();
        }
        if let Some(c) = over { break c }
        thread::sleep(Duration::from_millis(300));
    };
    if code == 0 && !restart().exists() && of(&log, &["upgrading"]).any(|p| p == "floppaos-look" || p == "floppaos-theme-parts") {
        // the desktop and the start menu go on running in their old version until they are started again; open windows are not
        // part of them and stay
        let _ = Command::new("systemctl").args(["--user", "--no-block", "try-restart", "plasma-plasmashell.service"]).status();
        println!("The desktop and the start menu were loaded again");
    }
    if code != 0 && code != 126 { println!("error: Nothing is broken. Show details says why.") }
    code
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--facts") => println!("{}", facts()),
        Some("--check") => check(),
        Some("--install") => std::process::exit(install(args.iter().any(|a| a == "--follow"))),
        Some("--reopen") => reopen(&args[1..]),
        _ => {
            // the way to repair this must not be the thing that is broken
            let e = if Path::new(PAGE).exists() { Command::new("systemsettings").arg("kcm_floppaos_update").exec() } else { Command::new("konsole").args(["--hold", "-e", "floppaos-update", "--install"]).exec() };
            eprintln!("{e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn how_far_it_is() {
        let p = |log: &str, b| progress(log, b);
        assert_eq!(p("", None), (0, "Asking the update servers".into()));
        assert_eq!(p(":: Synchronizing package databases...\n core downloading...\n", Some((0, 3 << 20))), (0, "Loading the package lists: 3.0 MB".into()));
        assert_eq!(p(":: Synchronizing\n:: Starting full system upgrade...\nresolving dependencies...\n", Some((0, 9 << 20))).1, "Working out what fits together");
        let head = "x\nPackages (4) a-1 b-1 c-1 d-1\n\nTotal Download Size:   20.00 MiB\n\n";
        assert_eq!(p(head, Some((5 << 20, 14 << 20))), (10, "Downloading: 5 of 20 MB".into()));
        assert_eq!(p(&format!("{head}:: The server is too slow, trying another one (1)\n"), Some((5 << 20, 0))).1, "Downloading: 5 of 20 MB. The server was too slow, so another one is used now");
        assert_eq!(p(&format!("{head} a-1 downloading...\nchecking keyring...\n"), Some((20 << 20, 0))), (40, "Checking what was downloaded".into()));
        // the second pacman says everything once more, without a download
        let two = format!("{head} a-1 downloading...\nchecking keyring...\nresolving dependencies...\n\nPackages (4) a-1 b-1 c-1 d-1\n\n");
        assert_eq!(p(&two, None).1, "Getting ready");
        assert_eq!(p(&format!("{two}checking for file conflicts...\n"), None).1, "Checking the packages");
        assert_eq!(p(&format!("{two}:: Processing package changes...\nupgrading a...\ninstalling b...\nwarning: x installed as y...\n"), None), (65, "Installing 2 of 4: b".into()));
        assert_eq!(p(&format!("{two}upgrading a...\n:: Running post-transaction hooks...\n( 1/12) Arming\n(6/12) Updating linux initcpios...\n==> Building\n"), None), (94, "Finishing: step 6 of 12".into()));
    }
    #[test]
    fn times() {
        assert_eq!(moment("2026-12-29T02:10:11+0100"), Some(1798506611));
        assert_eq!(moment("2024-02-29T23:59:59-0530"), Some(1709270999));
        let log = "[2026-12-28T01:00:00+0000] [PACMAN] starting full system upgrade\n[2026-12-28T01:00:09+0000] [ALPM] transaction completed\n[2026-12-29T01:00:00+0000] [PACMAN] starting full system upgrade\n";
        assert_eq!(updated_in(log), moment("2026-12-28T01:00:09+0000").unwrap());   // the newest one installed nothing
        assert_eq!(updated_in("nothing"), 0);
    }
    #[test]
    fn what_is_new() {
        let n = "# x\n0.6.3\nc\n0.6.2-beta\nb\n\nb2\n0.6.1\na\n";
        assert_eq!((news(n, None), news(n, Some("0.6.1")), news(n, Some("0.6.3"))), (vec!["c".to_string()], vec!["c".into(), "b".into(), "b2".into()], vec![]));
        let u = |p: &str, a: &str, b: &str| New { package: p.into(), from: a.into(), to: b.into() };
        let r = readable(&[u("zlib", "1-1", "2-1"), u("mesa", "1:26.3.2-1", "1:26.3.3-1"), u("floppaos-setup", "3.71-1", "3.72-1"), u("floppaos-common", "1.0.6.46-1", "1.0.6.47-1"), u("vulkan-radeon", "1:26.3.2-1", "1:26.3.3-1"), u("linux-firmware", "1-1", "2-1"), u("linux-zen", "7.1-1", "7.1-2")]);
        let s = |a: &str, b: &str, c: &str| [a.to_string(), b.into(), c.into()];
        assert_eq!(r, [s(SYSTEM, "0.6.46", "0.6.47"), s("Graphics driver", "26.3.2", "26.3.3"), s("Linux kernel", "", ""), s("2 other system parts", "", "")]);
    }
    #[test]
    fn whose_window_it_is() {
        assert_eq!(app_of("0::/user.slice/app.slice/app-org.kde.konsole@12ab.service/tab(5).scope\n"), "org.kde.konsole");
        assert_eq!(app_of("0::/a/app-floppa\\x2dfiles-4711.scope"), "floppa-files");
        assert_eq!((app_of("0::/a/session.scope"), app_of("0::/a/app-x-y.scope")), (String::new(), String::new()));
    }
}
