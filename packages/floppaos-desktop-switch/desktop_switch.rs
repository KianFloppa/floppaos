// Floppa Desktop takes the place of KDE's taskbar, tray and so on, and gives it back. SPDX-License-Identifier: GPL-3.0-or-later
//   desktop-switch prepare        right before every start of the taskbar (plasma-plasmashell.service.d/floppaos-switch.conf): KDE's parts in the
//                                 layout of the user become ours, or KDE's again when ours is missing or broken
//   desktop-switch ended          after every end of the taskbar: remembers crashes. Two within three minutes: KDE's parts come back
//   desktop-switch check          a moment after the start (floppaos-desktop-check.service): did every part of ours load?
//   desktop-switch back [PART]    KDE's own. Without a part: the layout from before the change, exactly
//   desktop-switch on [PART]      ours again
//   desktop-switch facts          {"parts":[{"id":"tasks","there":true,"on":true,"why":""}],"before":true}
// Only a file is changed, and only while the taskbar does not run. What was there stays in ~/.local/state/floppaos/desktop-switch.
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{env, fs, io, thread};

const SHELL: &str = "plasma-plasmashell.service";
const LAYOUT: &str = "plasma-org.kde.plasma.desktop-appletsrc";
const CRASHES: usize = 2;
const WITHIN: u64 = 180;

/// A part of the desktop. kdes: KDE's names, the first one is used when it is not known which one it was
struct Part { id: &'static str, ours: &'static str, kdes: &'static [&'static str], needs: &'static [&'static str] }
const PARTS: &[Part] = &[
    Part { id: "tasks", ours: "org.floppaos.tasks", kdes: &["org.kde.plasma.icontasks", "org.kde.plasma.taskmanager"], needs: &["usr/lib/floppaos/tasks", "usr/lib/qt6/qml/org/floppaos/tasks/qmldir"] },
    Part { id: "tray", ours: "org.floppaos.tray", kdes: &["org.kde.plasma.systemtray"], needs: &["usr/lib/floppaos/tray"] },
    Part { id: "power", ours: "org.floppaos.power", kdes: &["org.kde.plasma.battery", "org.kde.plasma.brightness"], needs: &["usr/lib/floppaos/power"] },
    Part { id: "keyboard", ours: "org.floppaos.keyboard", kdes: &["org.kde.plasma.keyboardlayout"], needs: &["usr/lib/floppaos/power"] },
    Part { id: "clipboard", ours: "org.floppaos.clipboard", kdes: &["org.kde.plasma.clipboard"], needs: &["usr/lib/floppaos/clipboard"] },
    Part { id: "drives", ours: "org.floppaos.drives", kdes: &["org.kde.plasma.devicenotifier"], needs: &["usr/lib/floppaos/drives"] },
    Part { id: "startmenu", ours: "org.floppaos.startmenu", kdes: &["org.kde.plasma.kickoff"], needs: &["usr/lib/floppaos/startmenu", "usr/lib/qt6/qml/org/floppaos/startmenu/qmldir"] },
    Part { id: "desktop", ours: "org.floppaos.desktop", kdes: &["org.kde.plasma.folder", "org.kde.desktopcontainment"], needs: &["usr/lib/floppaos/desktop"] },
];
/// Lists of the tray in which its parts are named
const LISTS: [&str; 4] = ["extraItems", "hiddenItems", "shownItems", "knownItems"];

fn part(id: &str) -> Option<&'static Part> { PARTS.iter().find(|p| p.id == id) }

// ---- the layout: only names are changed, line by line, everything else stays as it is

/// "[Containments][2][Applets][7]" is a widget or a desktop: "2/7"
fn place(head: &str) -> Option<String> {
    let p: Vec<&str> = head.strip_prefix('[')?.strip_suffix(']')?.split("][").collect();
    let well = p.len() >= 2 && p.len() % 2 == 0 && p[0] == "Containments" && p.iter().skip(2).step_by(2).all(|w| *w == "Applets") && p.iter().skip(1).step_by(2).all(|n| n.bytes().all(|b| b.is_ascii_digit()));
    well.then(|| p.iter().skip(1).step_by(2).copied().collect::<Vec<_>>().join("/"))
}

/// was: which of KDE's parts stood at a place, and a list as it was ("[group]key"), because one part of ours can stand for two of KDE's. ours: the parts that are to be ours. A part that is in no list of these stays untouched
fn turn(text: &str, ours: &BTreeSet<&str>, was: &mut BTreeMap<String, String>) -> Option<String> {
    let (mut out, mut at, mut group, mut changed) = (String::with_capacity(text.len() + 256), None::<String>, String::new(), false);
    let name = |n: &str| PARTS.iter().find_map(|p| match (ours.contains(p.id), p.ours == n) {
        (true, false) if p.kdes.contains(&n) => Some((p, true)),
        (false, true) => Some((p, false)),
        _ => None,
    });
    for l in text.split_inclusive('\n') {
        let (t, end) = l.trim_end_matches(['\n', '\r']).pipe(|t| (t, &l[t.len()..]));
        if t.starts_with('[') { at = place(t); group = t.into(); }
        if let (Some(here), Some(n)) = (&at, t.strip_prefix("plugin=")) && let Some((p, take)) = name(n) {
            let new = if take { was.insert(here.clone(), n.into()); p.ours.to_string() } else { was.remove(here).filter(|w| p.kdes.contains(&w.as_str())).unwrap_or_else(|| p.kdes[0].into()) };
            out += &format!("plugin={new}{end}");
            changed = true;
            continue;
        }
        if let Some((k, v)) = t.split_once('=') && LISTS.contains(&k) {
            let mut list: Vec<String> = Vec::new();
            let spot = format!("{group}{k}");
            let before: Vec<String> = was.get(&spot).map(|w| w.split(',').map(String::from).collect()).unwrap_or_default();
            for n in v.split(',') {
                // what a tray already knows: KDE's and ours, or the tray switches the other one on as something new
                if k == "knownItems" && let Some(p) = PARTS.iter().find(|p| p.ours == n || p.kdes.contains(&n)) {
                    for n in p.kdes.iter().chain([&p.ours]) { if !list.iter().any(|l| l == n) { list.push(n.to_string()) } }
                    continue;
                }
                let new: Vec<String> = match name(n) { Some((p, true)) => vec![p.ours.into()], Some((p, false)) => {
                    let all = || p.kdes.iter().map(|k| k.to_string());
                    let some: Vec<String> = all().filter(|k| before.contains(k)).collect();
                    if some.is_empty() { all().collect() } else { some }
                } None => vec![n.into()] };
                for n in new { if n.is_empty() || !list.contains(&n) { list.push(n) } }
            }
            let new = list.join(",");
            // kept while something of ours is in it. What is added by hand meanwhile stays, only KDE's names are looked up there
            if k != "knownItems" {
                if !PARTS.iter().any(|p| list.iter().any(|l| l == p.ours)) { was.remove(&spot); }
                else if new != v && !PARTS.iter().any(|p| v.split(',').any(|n| n == p.ours)) { was.insert(spot, v.into()); }
            }
            changed |= new != v;
            out += &format!("{k}={new}{end}");
            continue;
        }
        out += l;
    }
    changed.then(|| names(&out, was))
}

/// KDE has two lists of apps, with names and without. Ours is one with a setting for it: "names" of the widget
fn names(text: &str, was: &BTreeMap<String, String>) -> String {
    let group = |here: &str| format!("[Containments][{}][Configuration][General]", here.replace('/', "][Applets]["));
    let wide: BTreeSet<String> = was.iter().filter(|(_, k)| *k == "org.kde.plasma.taskmanager").map(|(h, _)| group(h)).collect();
    // where a list of KDE's stands again the setting goes
    let mut kdes = BTreeSet::new();
    let mut at = None;
    for l in text.lines() {
        if l.starts_with('[') { at = place(l); }
        if let (Some(h), Some(n)) = (&at, l.strip_prefix("plugin=")) && PARTS[0].kdes.contains(&n) { kdes.insert(group(h)); }
    }
    let (mut out, mut inside, mut done) = (String::with_capacity(text.len() + 64), String::new(), BTreeSet::new());
    for l in text.split_inclusive('\n') {
        let t = l.trim_end();
        if t.starts_with('[') { inside = t.into(); }
        if t.starts_with("names=") && (kdes.contains(&inside) || wide.contains(&inside)) { continue }
        out += l;
        if t.starts_with('[') && wide.contains(t) { out += "names=true\n"; done.insert(t.to_string()); }
    }
    for g in wide.difference(&done) { out += &format!("\n{g}\nnames=true\n"); }
    out
}
trait Pipe: Sized { fn pipe<T>(self, f: impl FnOnce(Self) -> T) -> T { f(self) } }
impl Pipe for &str {}

/// Whole or not at all, also when the power goes
fn write(file: &Path, text: &str) -> io::Result<()> {
    if let Some(d) = file.parent() { fs::create_dir_all(d)? }
    // a link to somewhere else stays a link
    let file = fs::canonicalize(file).unwrap_or_else(|_| file.into());
    let part = file.with_extension("floppaos-part");
    fs::write(&part, text)?;
    if let Ok(m) = fs::metadata(&file) { fs::set_permissions(&part, m.permissions())? }
    fs::File::open(&part)?.sync_all()?;
    fs::rename(&part, &file)
}

// ---- what is remembered

struct Here { root: PathBuf, layout: PathBuf, state: PathBuf, run: PathBuf }

fn folder(name: &str, usual: &str) -> PathBuf { env::var_os(name).filter(|v| !v.is_empty()).map_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(usual), PathBuf::from) }
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

impl Here {
    fn new() -> Self {
        let state = folder("XDG_STATE_HOME", ".local/state").join("floppaos/desktop-switch");
        Here { root: env::var_os("FLOPPAOS_ROOT").map_or("/".into(), PathBuf::from), layout: folder("XDG_CONFIG_HOME", ".config").join(LAYOUT), run: env::var_os("XDG_RUNTIME_DIR").map_or_else(|| state.clone(), PathBuf::from), state }
    }
    fn read(&self, name: &str) -> String { fs::read_to_string(self.state.join(name)).unwrap_or_default() }
    /// "name rest of the line" for every line
    fn map(&self, name: &str) -> BTreeMap<String, String> { self.read(name).lines().filter_map(|l| l.split_once(' ')).map(|(a, b)| (a.into(), b.into())).collect() }
    fn keep(&self, name: &str, m: &BTreeMap<String, String>) {
        let f = self.state.join(name);
        let _ = if m.is_empty() { fs::remove_file(f) } else { write(&f, &m.iter().map(|(a, b)| format!("{a} {b}\n")).collect::<String>()) };
    }
    /// Which files a part has now: another number when an update brought new ones. Nothing when it is not whole
    fn mark(&self, p: &Part) -> Option<String> {
        let mut n = 0xcbf29ce484222325u64;
        let mut look = |f: &Path| -> Option<()> {
            let m = fs::metadata(f).ok()?;
            for b in [m.ino(), m.size(), m.mtime() as u64, m.mtime_nsec() as u64] { n = (n ^ b).wrapping_mul(0x100000001b3) }
            Some(())
        };
        look(&self.root.join("usr/share/plasma/plasmoids").join(p.ours).join("metadata.json")).or_else(|| look(&self.root.join(format!("usr/lib/qt6/plugins/plasma/applets/{}.so", p.ours))))?;
        for f in p.needs { look(&self.root.join(f))? }
        Some(format!("{n:016x}"))
    }
    /// The parts that are to be ours: whole, not switched off, and not found broken since their last update
    fn wanted(&self) -> BTreeSet<&'static str> {
        let (off, broken) = (self.map("off"), self.map("broken"));
        PARTS.iter().filter(|p| !off.contains_key(p.id)).filter(|p| self.mark(p).is_some_and(|m| broken.get(p.id).and_then(|b| b.split(' ').next()) != Some(&m))).map(|p| p.id).collect()
    }
    /// The parts of ours that are in the layout
    fn used(&self) -> Vec<&'static Part> {
        let t = fs::read_to_string(&self.layout).unwrap_or_default();
        // the tray also names its parts in lists
        let named = |l: &str, n: &str| l.split_once('=').is_some_and(|(k, v)| k == "plugin" && v == n || LISTS[..1].contains(&k) && v.split(',').any(|v| v == n));
        PARTS.iter().filter(|p| t.lines().any(|l| named(l, p.ours))).collect()
    }
    fn blame(&self, parts: &[&Part], why: &str) {
        let mut b = self.map("broken");
        for p in parts { b.insert(p.id.into(), format!("{} {why}", self.mark(p).unwrap_or("-".into()))); eprintln!("desktop-switch: KDE's own part comes back instead of {}: {why}", p.ours); }
        self.keep("broken", &b);
    }

    /// A mouse whose battery is low: KDE's PowerDevil says it again and again, our power sign says it once. So KDE's message is off while ours is
    /// there. Settings of the user's own are never touched
    fn one_message(&self) {
        const QUIET: &str = "# FloppaOS\n[Event/lowperipheralbattery]\nAction=\n";
        let f = self.layout.with_file_name("powerdevil.notifyrc");
        match (self.used().iter().any(|p| p.id == "power"), fs::read_to_string(&f)) {
            (true, Err(e)) if e.kind() == io::ErrorKind::NotFound => drop(write(&f, QUIET)),
            (false, Ok(t)) if t == QUIET => drop(fs::remove_file(f)),
            _ => {}
        }
    }

    fn prepare(&self) -> io::Result<()> { let done = self.change(); self.one_message(); done }
    fn change(&self) -> io::Result<()> {
        let old = match fs::read_to_string(&self.layout) { Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()), r => r? };
        let before = self.state.join("before");
        if self.state.join("exact").exists() {
            // "back": the layout from before. The one with ours is kept too
            if let Ok(t) = fs::read_to_string(&before) { write(&self.state.join("ours"), &old)?; write(&self.layout, &turn(&t, &BTreeSet::new(), &mut BTreeMap::new()).unwrap_or(t))?; let _ = fs::remove_file(self.state.join("was")); }
            let _ = fs::remove_file(&before);
            return fs::remove_file(self.state.join("exact"));
        }
        let mut was = self.map("was");
        let Some(new) = turn(&old, &self.wanted(), &mut was) else { return Ok(()) };
        // once, before the first change. Later ones would already be mixed
        if !before.exists() && self.used().is_empty() { write(&before, &old)? }
        // first what is needed for the way back
        self.keep("was", &was);
        write(&self.layout, &new)
    }

    fn ended(&self, result: &str) {
        if !matches!(result, "signal" | "core-dump" | "exit-code" | "timeout" | "watchdog") { return }
        let (f, t) = (self.run.join("floppaos-desktop-crashes"), now());
        let mut l: Vec<u64> = fs::read_to_string(&f).unwrap_or_default().lines().filter_map(|l| l.parse().ok()).filter(|c| t.saturating_sub(*c) < WITHIN).collect();
        l.push(t);
        if l.len() >= CRASHES {
            let (used, proven) = (self.used(), self.map("proven"));
            // the ones that never ran well for a minute first
            let new: Vec<&Part> = used.iter().copied().filter(|p| self.mark(p).is_none_or(|m| proven.get(p.id) != Some(&m))).collect();
            self.blame(if new.is_empty() { &used } else { &new }, "the taskbar crashed");
            l.clear();
        }
        let _ = write(&f, &l.iter().map(|c| format!("{c}\n")).collect::<String>());
    }

    /// The desktop is there: the window manager of ours counts how often it was not (floppaos-wm)
    fn came_up(&self) { let _ = fs::remove_file(self.state.with_file_name("wm").join("trying")); }

    fn check(&self) {
        let used = self.used();
        if used.is_empty() {
            thread::sleep(Duration::from_secs(15));
            return self.came_up();
        }
        let said = |c: &[&str]| Command::new(c[0]).args(&c[1..]).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        let id = said(&["systemctl", "--user", "show", SHELL, "-P", "InvocationID"]);
        for (i, wait) in [6u64, 9, 45].into_iter().enumerate() {
            thread::sleep(Duration::from_secs(wait));
            let log = said(&["journalctl", "--user", "-q", "-o", "cat", "--no-pager", &format!("_SYSTEMD_INVOCATION_ID={}", id.trim()), "+", &format!("USER_INVOCATION_ID={}", id.trim())]);
            let bad: Vec<&Part> = used.iter().copied().filter(|p| broken(&log, p)).collect();
            if !bad.is_empty() {
                self.blame(&bad, "it did not load");
                restart();
                return;
            }
            // another start in the meantime has a check of its own
            if said(&["systemctl", "--user", "show", SHELL, "-P", "InvocationID"]) != id { return }
            if i == 1 { self.came_up() }
            if i == 2 {
                let mut m = self.map("proven");
                for p in &used { if let Some(n) = self.mark(p) { m.insert(p.id.into(), n); } }
                self.keep("proven", &m);
            }
        }
    }

    fn facts(&self) -> String {
        let (off, broken, want, used) = (self.map("off"), self.map("broken"), self.wanted(), self.used());
        let l: Vec<String> = PARTS.iter().map(|p| {
            let why = if off.contains_key(p.id) { "off".into() } else if want.contains(p.id) { String::new() } else { broken.get(p.id).and_then(|b| b.split_once(' ')).map_or("not installed".into(), |b| b.1.replace(['"', '\\'], "")) };
            format!("{{\"id\":\"{}\",\"there\":{},\"on\":{},\"why\":\"{why}\"}}", p.id, self.mark(p).is_some(), used.iter().any(|u| u.id == p.id))
        }).collect();
        format!("{{\"parts\":[{}],\"before\":{}}}", l.join(","), self.state.join("before").exists())
    }
}

/// Plasma's own words for a part that it could not show, and ours for a part that gave up
fn broken(log: &str, p: &Part) -> bool {
    log.lines().any(|l| l.contains(&format!("error when loading applet \"{}\"", p.ours)) || l.contains(&format!("Could not find requested component: {}", p.ours)) || l.contains(&format!("floppaos-part-broken: {}", p.id)))
}

fn restart() { let _ = Command::new("systemctl").args(["--user", "--no-block", "restart", SHELL]).status(); }

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let (here, which) = (Here::new(), args.get(1).map(String::as_str));
    let known = which.is_none() || which.is_some_and(|w| part(w).is_some());
    match args.first().map_or("", String::as_str) {
        "prepare" => if let Err(e) = here.prepare() { eprintln!("desktop-switch: {}: {e}", here.layout.display()) },
        // without the window manager nothing can run: that is nobody's fault here
        "ended" => if std::os::unix::net::UnixStream::connect(here.run.join(env::var_os("WAYLAND_DISPLAY").unwrap_or("wayland-0".into()))).is_ok() { here.ended(&env::var("SERVICE_RESULT").unwrap_or_default()) },
        "check" => here.check(),
        "facts" => println!("{}", here.facts()),
        w @ ("back" | "on") if known => {
            let (mut off, mut broken) = (here.map("off"), here.map("broken"));
            for p in PARTS.iter().filter(|p| which.is_none_or(|w| w == p.id)) {
                broken.remove(p.id);
                if w == "back" { off.insert(p.id.into(), "1".into()); } else { off.remove(p.id); }
            }
            here.keep("off", &off);
            here.keep("broken", &broken);
            let exact = here.state.join("exact");
            let _ = if w == "back" && which.is_none() && here.state.join("before").exists() { write(&exact, "") } else { fs::remove_file(exact) };
            restart();
        }
        _ => { eprintln!("desktop-switch facts | back [PART] | on [PART]   parts: {}", PARTS.iter().map(|p| p.id).collect::<Vec<_>>().join(", ")); std::process::exit(2) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const OLD: &str = "[Containments][1]\nplugin=org.kde.plasma.folder\n\n[Containments][1][General]\npositions={\"1920x1080\":[\"1\",\"13\"]}\nplugin=org.kde.plasma.icontasks\n\n[Containments][17][Applets][19]\nplugin=org.kde.plasma.icontasks\n\n[Containments][17][Applets][19][Configuration][General]\nlaunchers=applications:a.desktop,applications:b.desktop\n\n[Containments][17][Applets][21]\nplugin=org.kde.plasma.systemtray\n\n[Containments][17][Applets][21][Applets][22]\nplugin=org.kde.plasma.battery\n\n[Containments][17][Applets][21][General]\nextraItems=org.kde.plasma.battery,org.kde.plasma.volume,org.kde.plasma.brightness\nhiddenItems=\n\n[Containments][30][Applets][31]\nplugin=org.kde.plasma.taskmanager\n\n[Containments][30][Applets][31][Configuration][General]\nmaxStripes=1\n";

    fn tried(name: &str) -> Here {
        let d = env::temp_dir().join(format!("desktop-switch-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let h = Here { root: d.join("root"), layout: d.join("config").join(LAYOUT), state: d.join("state"), run: d.join("run") };
        write(&h.layout, OLD).unwrap();
        for p in &PARTS[..2] { install(&h, p) }
        h
    }
    fn install(h: &Here, p: &Part) {
        write(&h.root.join("usr/share/plasma/plasmoids").join(p.ours).join("metadata.json"), "{}").unwrap();
        for f in p.needs { write(&h.root.join(f), &now().to_string()).unwrap() }
    }
    fn layout(h: &Here) -> String { fs::read_to_string(&h.layout).unwrap() }

    #[test]
    fn there_and_back() {
        let (mut was, all): (_, BTreeSet<&str>) = (BTreeMap::new(), PARTS.iter().map(|p| p.id).collect());
        let new = turn(OLD, &all, &mut was).unwrap();
        assert!(new.contains("[Containments][17][Applets][19]\nplugin=org.floppaos.tasks\n") && new.contains("[Containments][30][Applets][31]\nplugin=org.floppaos.tasks\n\n[Containments][30][Applets][31][Configuration][General]\nnames=true\nmaxStripes=1\n") && !new.contains("[19][Configuration][General]\nnames") && new.contains("[Containments][1]\nplugin=org.floppaos.desktop\n"));
        // a setting that is called like that is none of ours
        assert!(new.contains("\"13\"]}\nplugin=org.kde.plasma.icontasks\n") && new.contains("extraItems=org.floppaos.power,org.kde.plasma.volume\nhiddenItems=\n"));
        assert!(turn(&new, &all, &mut was).is_none());
        let back = turn(&new, &BTreeSet::new(), &mut was).unwrap();
        // only the battery was to be shown always, not the brightness too
        let (one, mut w) = ("[Containments][8][General]\nshownItems=org.kde.plasma.battery,x\n", BTreeMap::new());
        let t = turn(one, &all, &mut w).unwrap();
        assert_eq!((t.as_str(), turn(&t, &BTreeSet::new(), &mut w).unwrap().as_str(), w.is_empty()), ("[Containments][8][General]\nshownItems=org.floppaos.power,x\n", one, true));
        // a tray that knows KDE's also knows ours, whichever of them is there
        for ours in [&all, &BTreeSet::new()] {
            let t = turn("[Containments][8][General]\nknownItems=org.kde.plasma.volume,org.kde.plasma.battery\n", ours, &mut BTreeMap::new()).unwrap();
            assert_eq!(t, "[Containments][8][General]\nknownItems=org.kde.plasma.volume,org.kde.plasma.battery,org.kde.plasma.brightness,org.floppaos.power\n");
            assert!(turn(&t, ours, &mut BTreeMap::new()).is_none());
        }
        assert_eq!(back.replace("org.kde.plasma.battery,org.kde.plasma.brightness,org.kde.plasma.volume", "org.kde.plasma.battery,org.kde.plasma.volume,org.kde.plasma.brightness"), OLD);
        assert!(was.is_empty() && turn(OLD, &BTreeSet::new(), &mut was).is_none());
        assert_eq!([place("[Containments][2][Applets][7]"), place("[Containments][2]"), place("[Containments][2][General]"), place("[Containments][2][Applets][7][Configuration][General]"), place("x")], [Some("2/7".into()), Some("2".into()), None, None, None]);
    }
    #[test]
    fn exactly_back() {
        let h = tried("exact");
        h.prepare().unwrap();
        assert_eq!(h.used().iter().map(|p| p.id).collect::<Vec<_>>(), ["tasks", "tray"]);
        let new = layout(&h);
        h.prepare().unwrap();
        assert_eq!((layout(&h), h.read("before")), (new, OLD.into()));
        for p in PARTS { h.keep("off", &h.map("off").pipe_in(p.id)) }
        write(&h.state.join("exact"), "").unwrap();
        h.prepare().unwrap();
        assert_eq!(layout(&h), OLD);
        h.prepare().unwrap();
        assert_eq!(layout(&h), OLD);
    }
    trait PipeIn { fn pipe_in(self, id: &str) -> Self; }
    impl PipeIn for BTreeMap<String, String> { fn pipe_in(mut self, id: &str) -> Self { self.insert(id.into(), "1".into()); self } }
    #[test]
    fn a_part_that_is_missing_or_crashes() {
        let h = tried("broken");
        h.prepare().unwrap();
        fs::remove_file(h.root.join("usr/lib/floppaos/tray")).unwrap();
        h.prepare().unwrap();
        assert!(layout(&h).contains("plugin=org.kde.plasma.systemtray") && layout(&h).contains("plugin=org.floppaos.tasks"));
        install(&h, &PARTS[1]);
        h.prepare().unwrap();
        let mut m = BTreeMap::new();
        m.insert("tasks".to_string(), h.mark(&PARTS[0]).unwrap());
        h.keep("proven", &m);
        h.ended("success");
        h.ended("core-dump");
        h.prepare().unwrap();
        assert_eq!(h.used().len(), 2);
        h.ended("signal");
        h.prepare().unwrap();
        // the tray is the new one
        assert_eq!(h.used().iter().map(|p| p.id).collect::<Vec<_>>(), ["tasks"]);
        for _ in 0..2 { h.ended("signal") }
        h.prepare().unwrap();
        assert_eq!(layout(&h), OLD);
        // an update brings it back
        thread::sleep(Duration::from_millis(20));
        fs::remove_file(h.root.join("usr/lib/floppaos/tasks")).unwrap();
        install(&h, &PARTS[0]);
        h.prepare().unwrap();
        assert_eq!(h.used().len(), 1);
        assert!(h.facts().contains(r#"{"id":"tray","there":true,"on":false,"why":"the taskbar crashed"}"#));
    }
    #[test]
    fn one_message_about_a_low_mouse() {
        let h = tried("message");
        let f = h.layout.with_file_name("powerdevil.notifyrc");
        h.prepare().unwrap();
        assert!(!f.exists());
        install(&h, part("power").unwrap());
        h.prepare().unwrap();
        assert!(fs::read_to_string(&f).unwrap().contains("lowperipheralbattery"));
        fs::remove_file(h.root.join("usr/lib/floppaos/power")).unwrap();
        h.prepare().unwrap();
        assert!(!f.exists());
        write(&f, "mine").unwrap();
        h.prepare().unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "mine");
    }
    #[test]
    fn the_log() {
        assert!(broken("x\nkf.plasma.quick: error when loading applet \"org.floppaos.tasks\" QList(\"...\")", &PARTS[0]) && broken("floppaos-part-broken: tray", &PARTS[1]));
        assert!(!broken("error when loading applet \"org.floppaos.tasks\"", &PARTS[1]) && !broken("", &PARTS[0]));
    }
}
