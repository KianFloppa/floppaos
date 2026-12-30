// How much memory and processor time each app may take. SPDX-License-Identifier: GPL-3.0-or-later
//   app-limits run APP PROGRAM ...   starts it in a group of its own (their launchers do this)
//   app-limits --facts               every open app and every app with a limit, for the page "App limits" in System Settings
//   app-limits --set KEY NUMBER      browser, discord, claude, tab or the name of any start menu entry: MB of memory; browser-cpu, ...: percent of the processor. 0: no limit
//   app-limits chrome-extension://...   Floppa Browser asks for its own page Limits: the same settings, so there is only one limiter
//                                    (native messaging: 4 bytes of length, then JSON; app.floppa.limits.json names this program)
// The kernel does the work (cgroup, memory.high): what is over the limit and was not used for the longest time is packed into zram.
// An app is found by its processes, wherever they are (desktop.rs). Its limit is set on the groups it runs in now, and written down for
// systemd, so that it counts at the next start as well. Nothing is ended. Of the browser every tab gets a group of its own inside the browser's, so one tab cannot take what is there for all.
use std::os::unix::{fs::MetadataExt, process::CommandExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{collections::BTreeMap, env, fs, thread, time::Duration};
#[path = "json.rs"]
mod json;
use json::{list, quoted};
#[path = "desktop.rs"]
mod desktop;

/// These get a group of our own at the start: id, name, their start menu entry, the least memory in MB they still work with
const APPS: [(&str, &str, &str, u64); 3] = [("browser", "Floppa Browser", "floppa-browser", 1024), ("discord", "Discord", "discord", 512), ("claude", "Claude", "claude-desktop", 512)];
const TAB_LEAST: u64 = 256;
const LEAST: u64 = 256;
/// Limits on these would only make it impossible to change the limit
const NEVER: [&str; 2] = ["systemsettings", "kdesystemsettings"];
type Limits = BTreeMap<String, u64>;

fn file() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".config")).join("floppaos/limits")
}
fn is_name(k: &str) -> bool { !k.is_empty() && k.len() < 200 && !k.starts_with(['-', '.']) && k.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.+".contains(&b)) && !NEVER.contains(&k) }
fn least(key: &str) -> u64 { if key == "tab" { TAB_LEAST } else { APPS.iter().find(|a| a.0 == key).map_or(LEAST, |a| a.3) } }
fn allowed(key: &str, n: u64) -> bool {
    if let Some(app) = key.strip_suffix("-cpu") { return is_name(app) && app != "tab" && (n == 0 || (5..100).contains(&n)) }
    is_name(key) && (n == 0 || (least(key)..=1 << 20).contains(&n))
}
fn parse(text: &str) -> Limits {
    text.lines().filter_map(|l| { let (k, v) = l.split_once('=')?; Some((k.trim().to_string(), v.trim().parse().ok()?)) }).filter(|(k, v)| allowed(k, *v)).collect()
}
fn limits() -> Limits { parse(&fs::read_to_string(file()).unwrap_or_default()) }
fn of(l: &Limits, key: &str) -> u64 { l.get(key).copied().unwrap_or(0) }

fn properties(app: &str, l: &Limits) -> [String; 2] {
    let (mb, cpu) = (of(l, app), of(l, &format!("{app}-cpu")));
    let cores = thread::available_parallelism().map_or(1, |n| n.get() as u64);
    [format!("MemoryHigh={}", if mb == 0 { "infinity".into() } else { format!("{mb}M") }), format!("CPUQuota={}", if cpu == 0 { String::new() } else { format!("{}%", cpu * cores) })]
}

fn own_group() -> Option<PathBuf> {
    let t = fs::read_to_string("/proc/self/cgroup").ok()?;
    Some(Path::new("/sys/fs/cgroup").join(t.lines().find_map(|l| l.strip_prefix("0::"))?.trim_start_matches('/')))
}
fn put(p: PathBuf, t: &str) -> bool { fs::write(p, t).is_ok() }

/// "run": into a group that systemd leaves to us
fn run(app: &str, line: &[String]) -> std::io::Error {
    let plain = || Command::new(&line[0]).args(&line[1..]).exec();
    let Some(a) = APPS.iter().find(|a| a.0 == app) else { return plain() };
    let manager = env::var_os("XDG_RUNTIME_DIR").is_some_and(|d| Path::new(&d).join("systemd/private").exists());
    let Ok(me) = env::current_exe() else { return plain() };
    if !manager { return plain() }
    // one that works, before this process turns into it: the app has to start in any case
    let mut c = Command::new("systemd-run");
    c.args(["--user", "--scope", "--quiet", "--collect", "--slice=app.slice", "-p", "Delegate=yes"]).arg(format!("--unit=app-{}-{}.scope", escaped(a.2), std::process::id()));
    for p in properties(app, &limits()) { if !p.ends_with('=') { c.args(["-p", &p]); } }
    let _ = c.arg("--").arg(me).args(["inside", app]).args(line).exec();
    plain()
}

/// "inside": the app into "main", next to it one who looks after the group
fn inside(app: &str, line: &[String]) -> std::io::Error {
    if let Some(g) = own_group().filter(|g| g.extension().is_some_and(|e| e == "scope")) {
        let main = g.join("main");
        let there = fs::create_dir(&main).is_ok() && put(main.join("cgroup.procs"), &std::process::id().to_string());
        if there {
            let split = app == "browser" && put(g.join("cgroup.subtree_control"), "+memory");
            if let Ok(me) = env::current_exe() { let _ = Command::new(me).arg("watch").arg(&g).args([std::process::id().to_string().as_str(), if split { "tabs" } else { "app" }]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn(); }
        }
    }
    Command::new(&line[0]).args(&line[1..]).exec()
}

fn pids(g: &Path) -> Vec<u32> { fs::read_to_string(g.join("cgroup.procs")).unwrap_or_default().lines().filter_map(|l| l.parse().ok()).collect() }
fn is_tab(cmdline: &[u8]) -> bool {
    let has = |w: &str| cmdline.windows(w.len()).any(|x| x == w.as_bytes());
    has("--type=renderer") && !has("--extension-process")
}
/// Its name will not change any more. A tab is a copy of the browser's "zygote" and is called like it until it has its own name, on a busy
/// PC for longer than one would think; the first processes have no kind at all until they become somebody
fn has_final_name(cmdline: &[u8]) -> bool {
    let has = |w: &str| cmdline.windows(w.len()).any(|x| x == w.as_bytes());
    has("--type=") && !has("--type=zygote")
}
fn bytes(mb: u64) -> String { if mb == 0 { "max".into() } else { (mb << 20).to_string() } }

/// The group that a process is in
fn group_of(pid: u32) -> Option<PathBuf> {
    let t = fs::read_to_string(format!("/proc/{pid}/cgroup")).ok()?;
    Some(Path::new("/sys/fs/cgroup").join(t.lines().find_map(|l| l.strip_prefix("0::"))?.trim_start_matches('/')))
}
/// A group for this one app that is not ours
fn is_away(is: &Path, g: &Path, pid: u32) -> bool { !is.starts_with(g) && is.file_name().is_some_and(|n| n.to_string_lossy().ends_with(&format!("-{pid}.scope"))) }

/// Chromium and everything made with it leaves for a group of its own right after the start: first itself, then, one call later, all that
/// it has started, this watcher too. So that group is remembered: whoever comes there after the app itself is back is brought back as well.
/// The watcher goes to its own place, or it would wait for its own end
fn bring_back(g: &Path, pid: u32, away: &mut Option<PathBuf>) {
    if let Some(is) = group_of(pid).filter(|is| is_away(is, g, pid)) { *away = Some(is); }
    let Some(is) = away else { return };
    for p in pids(is) { put(g.join(if p == std::process::id() { "watch/cgroup.procs" } else { "main/cgroup.procs" }), &p.to_string()); }
}

/// Nobody was in the group this many times in a row. The number of a process can belong to somebody else later, so it does not count for ever
fn closed(empty: u32, runs: bool) -> bool { !runs || empty > 20 }

fn watch(g: &Path, pid: u32, split: bool) {
    let watcher = g.join("watch");
    if fs::create_dir(&watcher).is_err() || !put(watcher.join("cgroup.procs"), &std::process::id().to_string()) { return }
    let main = g.join("main");
    let (mut before, mut done): (Vec<u32>, Vec<u32>) = (vec![], vec![]);
    let (mut quiet, mut empty, mut away) = (0u32, 0u32, None);
    for round in 0u32.. {
        // often at the start, when the app sorts itself; later only new tabs come. When none came for half a minute, less often:
        // during a game this would only wake a core
        thread::sleep(Duration::from_millis(if round < 80 { 100 } else if quiet < 40 { 700 } else { 2000 }));
        bring_back(g, pid, &mut away);
        let now = pids(&main);
        // nobody there: the app was closed, or it is just on its way into its own group (bring_back). Whoever left here would never
        // come back, and no tab would have a limit until the next start
        empty = if now.is_empty() { empty + 1 } else { 0 };
        if empty > 0 { if closed(empty, Path::new(&format!("/proc/{pid}")).exists()) { return }; continue }
        if !split { if round > 300 { thread::sleep(Duration::from_secs(4)) }; continue }
        done.retain(|p| now.contains(p));
        for p in &now {
            if done.contains(p) { continue }
            let Ok(name) = fs::read(format!("/proc/{p}/cmdline")) else { continue };
            if !is_tab(&name) { if has_final_name(&name) { done.push(*p); } continue }
            let tab = g.join(format!("tab-{p}"));
            if fs::create_dir(&tab).is_ok() || tab.is_dir() {
                put(tab.join("memory.high"), &bytes(of(&limits(), "tab")));
                put(tab.join("cgroup.procs"), &p.to_string());
            }
        }
        // the kernel only lets a group go that has nobody in it, so there is no need to look first
        if round % 5 == 0 { for t in tabs(g) { let _ = fs::remove_dir(t); } }
        quiet = if now.iter().all(|p| before.contains(p)) { quiet.saturating_add(1) } else { 0 };
        before = now;
    }
}
fn tabs(g: &Path) -> Vec<PathBuf> {
    fs::read_dir(g).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("tab-"))).collect()
}

/// As systemd writes a name inside the name of a group
fn escaped(id: &str) -> String { id.bytes().map(|b| if b.is_ascii_alphanumeric() || b"_.:".contains(&b) { (b as char).to_string() } else { format!("\\x{b:02x}") }).collect() }

/// An app that runs: its groups, the memory it uses in KB, how much of that is packed smaller or on the drive
#[derive(Default)]
struct Open { name: String, icon: String, groups: Vec<PathBuf>, anon: u64, shared: u64, packed: u64 }
/// The one of our three that a program belongs to
fn ours(exe: &str) -> Option<&'static str> {
    let e = exe.to_lowercase();
    if e.contains("/floppa-browser/") { Some("browser") } else if e.contains("/claude-desktop/") { Some("claude") } else if e.contains("/discord/") || e.ends_with("/discord") { Some("discord") } else { None }
}
fn id_of(entry: &str) -> &str { APPS.iter().find(|a| a.2 == entry).map_or(entry, |a| a.0) }
/// ("/sys/fs/cgroup/.../app.slice/app-x.scope", what is behind it) of a process
fn unit_of(cgroup: &str) -> Option<&str> {
    let at = cgroup.find("/app.slice/")? + "/app.slice/".len();
    let end = [".scope", ".service"].iter().filter_map(|e| cgroup[at..].split_inclusive('/').scan(at, |n, s| { *n += s.len(); Some((*n, s.trim_end_matches('/'))) }).find(|(_, s)| s.ends_with(e)).map(|(n, s)| if cgroup[..n].ends_with('/') { (n - 1, s) } else { (n, s) })).min()?;
    Some(&cgroup[..end.0])
}
fn open() -> BTreeMap<String, Open> {
    let (proc, tree) = (env::var("FLOPPAOS_PROC").unwrap_or("/proc".into()), env::var("FLOPPAOS_CGROUP").unwrap_or("/sys/fs/cgroup".into()));
    let me = env::var("FLOPPAOS_PROC").map_or_else(|_| fs::metadata("/proc/self").map(|m| m.uid()).ok(), |p| fs::metadata(p).map(|m| m.uid()).ok());
    let entries = desktop::folders();
    let commands = std::cell::OnceCell::new();
    // every group with the processes in it
    let mut units: BTreeMap<String, Vec<(String, [u64; 3])>> = BTreeMap::new();
    for p in fs::read_dir(&proc).into_iter().flatten().flatten() {
        if !p.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit()) || p.metadata().map(|m| m.uid()).ok() != me { continue }
        let Some(group) = desktop::text(&p.path().join("cgroup")).and_then(|t| Some(t.lines().find_map(|l| l.strip_prefix("0::"))?.to_string())) else { continue };
        let Some(unit) = unit_of(&group) else { continue };
        let status = desktop::text(&p.path().join("status")).unwrap_or_default();
        let kb = |k: &str| status.lines().find_map(|l| l.strip_prefix(k)?.split_whitespace().next()?.parse().ok()).unwrap_or(0);
        let exe = fs::read_link(p.path().join("exe")).map(|e| e.to_string_lossy().trim_end_matches(" (deleted)").to_string()).unwrap_or_default();
        units.entry(unit.into()).or_default().push((exe, [kb("RssAnon:"), kb("RssShmem:"), kb("VmSwap:")]));
    }
    let mut out: BTreeMap<String, Open> = BTreeMap::new();
    for (unit, processes) in units {
        // the program itself says it best, then the name of the group, then the entry that starts such a program
        let by_program = processes.iter().find_map(|p| ours(&p.0)).map(String::from);
        // another entry of System Settings, like "Report a problem", is System Settings too
        let started = desktop::app_of(&unit);
        let known = desktop::entry(&started, &entries);
        if known.as_ref().is_some_and(|e| NEVER.contains(&e.command.as_str())) || known.is_none() && processes.iter().any(|p| NEVER.contains(&desktop::base(&p.0))) { continue }
        let by_group = Some(started).filter(|i| !i.is_empty() && desktop::entry(i, &entries).is_some()).map(|i| id_of(&i).to_string());
        let by_start = || processes.iter().find_map(|p| commands.get_or_init(|| desktop::by_command(&entries)).get(desktop::base(&p.0))).map(|i| id_of(i).to_string());
        // somebody else's group (a terminal) stays theirs, also when one of the three was started in it
        let Some(id) = by_group.or(by_program).or_else(by_start).filter(|i| is_name(i)) else { continue };
        let a = out.entry(id.clone()).or_default();
        if a.name.is_empty() { (a.name, a.icon) = looks(&id, &entries) }
        let sum = |i: usize| processes.iter().map(|p| p.1[i]).sum::<u64>();
        let group = Path::new(&tree).join(unit.trim_start_matches('/'));
        // memory that several processes share is in the count of each of them: the kernel's number for the group has it once
        let once = desktop::text(&group.join("memory.stat")).and_then(|t| t.lines().find_map(|l| l.strip_prefix("shmem ")?.parse::<u64>().ok())).map_or(0, |b| b >> 10);
        a.anon += sum(0); a.shared += sum(1).min(once); a.packed += sum(2);
        a.groups.push(group);
    }
    out
}
/// Name and icon of an app
fn looks(id: &str, entries: &[PathBuf]) -> (String, String) {
    let ours = APPS.iter().find(|a| a.0 == id);
    let e = desktop::entry(ours.map_or(id, |a| a.2), entries);
    (ours.map(|a| a.1.to_string()).or(e.as_ref().map(|e| e.name.clone())).unwrap_or(id.into()), e.map(|e| e.icon).unwrap_or_default())
}
/// MB in use: its own memory, without copies of files that the kernel can drop at any time
fn used(g: &Path) -> u64 {
    let swap = fs::read_to_string(g.join("memory.swap.current")).ok().and_then(|t| t.trim().parse::<u64>().ok()).unwrap_or(0);
    (swap + fs::read_to_string(g.join("memory.stat")).unwrap_or_default().lines().filter_map(|l| l.split_once(' ')).filter(|(k, _)| matches!(*k, "anon" | "shmem")).filter_map(|(_, v)| v.parse::<u64>().ok()).sum::<u64>()) >> 20
}

fn facts() -> String {
    let l = limits();
    let total = fs::read_to_string("/proc/meminfo").unwrap_or_default().split_whitespace().nth(1).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) >> 10;
    let mut all = open();
    let tab = all.get("browser").map_or((0, 0), |b| b.groups.iter().flat_map(|g| tabs(g)).fold((0, 0), |t, g| (t.0 + 1, t.1.max(used(&g)))));
    // what is closed but has a limit, and the browser in any case
    let entries = desktop::folders();
    for k in l.keys().map(|k| k.trim_end_matches("-cpu")).chain(["browser"]).filter(|k| *k != "tab") {
        all.entry(k.into()).or_insert_with(|| { let (name, icon) = looks(k, &entries); Open { name, icon, ..Open::default() } });
    }
    let mut all: Vec<_> = all.into_iter().collect();
    all.sort_by_key(|(id, a)| (id != "browser", a.groups.is_empty(), a.name.to_lowercase()));
    let apps: Vec<String> = all.iter().map(|(id, a)| format!("{{\"id\":{},\"name\":{},\"icon\":{},\"least\":{},\"limit\":{},\"cpu\":{},\"runs\":{},\"used\":{},\"packed\":{}}}",
        quoted(id), quoted(&a.name), quoted(&a.icon), least(id), of(&l, id), of(&l, &format!("{id}-cpu")), !a.groups.is_empty(), (a.anon + a.shared + a.packed) >> 10, a.packed >> 10)).collect();
    format!("{{\"total\":{total},\"tab\":{},\"tabs\":{},\"biggest\":{},\"apps\":{}}}", of(&l, "tab"), tab.0, tab.1, list(apps))
}

/// For the next start: systemd puts these onto every group with the app's name
fn keep(app: &str, l: &Limits) {
    let name = escaped(APPS.iter().find(|a| a.0 == app).map_or(app, |a| a.2));
    let units = file().parent().unwrap().parent().unwrap().join("systemd/user");
    let none = of(l, app) == 0 && of(l, &format!("{app}-cpu")) == 0;
    for (folder, part) in [(format!("app-{name}@.service.d"), "Service"), (format!("app-{name}-.scope.d"), "Scope")] {
        let d = units.join(folder);
        if none { let _ = fs::remove_file(d.join("floppaos-limit.conf")); let _ = fs::remove_dir(&d); }
        else { let _ = fs::create_dir_all(&d); put(d.join("floppaos-limit.conf"), &format!("# System Settings, App limits\n[{part}]\n{}\n", properties(app, l).join("\n"))); }
    }
    let _ = Command::new("systemctl").args(["--user", "daemon-reload"]).status();
}

fn set(key: &str, n: u64) -> bool {
    let mut l = limits();
    if n == 0 { l.remove(key); } else { l.insert(key.into(), n); }
    let f = file();
    let text: String = l.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
    if fs::create_dir_all(f.parent().unwrap()).and_then(|()| fs::write(&f, text)).is_err() { return false }
    let all = open();
    let groups = |app: &str| all.get(app).map(|a| a.groups.clone()).unwrap_or_default();
    if key == "tab" {
        return groups("browser").iter().flat_map(|g| tabs(g)).filter(|t| t.exists()).all(|t| put(t.join("memory.high"), &bytes(n)) || !t.exists());
    }
    let app = key.trim_end_matches("-cpu");
    keep(app, &l);
    groups(app).iter().all(|g| Command::new("systemctl").args(["--user", "set-property", "--runtime", "--"]).arg(g.file_name().unwrap()).args(properties(app, &l)).status().is_ok_and(|s| s.success()) || !g.exists())
}

const EMOJI: &str = "/usr/lib/floppaos/emoji";
/// The number and the word in {"set":["tab",512]}. Everything else asks for the facts
fn wish(json: &str) -> Option<(String, u64)> {
    let (key, n) = json.split_once("\"set\":[\"")?.1.split_once("\",")?;
    Some((key.to_string(), n.split(']').next()?.trim().parse().ok()?)).filter(|(k, n)| allowed(k, *n))
}
fn browser() {
    use std::io::{Read, Write};
    let mut size = [0u8; 4];
    let mut input = std::io::stdin().lock();
    while input.read_exact(&mut size).is_ok() {
        let n = u32::from_ne_bytes(size) as usize;
        if n > 4096 { return }
        let mut text = vec![0; n];
        if input.read_exact(&mut text).is_err() { return }
        let text = String::from_utf8_lossy(&text);
        if let Some((key, n)) = wish(&text) { set(&key, n); }
        // the browser's own right-click entry in text fields; the picker goes on when the browser ends this program
        if text == r#"{"open":"emoji"}"# { let _ = Command::new(EMOJI).process_group(0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn(); }
        let f = facts().replacen('{', &format!("{{\"emoji\":{},", Path::new(EMOJI).exists()), 1);
        let mut out = std::io::stdout().lock();
        if out.write_all(&(f.len() as u32).to_ne_bytes()).and_then(|()| out.write_all(f.as_bytes())).and_then(|()| out.flush()).is_err() { return }
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["run", app, _, ..] => { eprintln!("{}: {}", args[2], run(app, &args[2..])); std::process::exit(127) }
        ["inside", app, _, ..] => { eprintln!("{}: {}", args[2], inside(app, &args[2..])); std::process::exit(127) }
        ["watch", g, pid, what] => if let Ok(pid) = pid.parse() { watch(Path::new(g), pid, what == "tabs") },
        [from, ..] if from.starts_with("chrome-extension://") => browser(),
        ["--facts"] => println!("{}", facts()),
        ["--set", key, n] if n.parse().is_ok_and(|n| allowed(key, n)) => println!("{{\"wrong\":\"{}\"}}", if set(key, n.parse().unwrap()) { "" } else { "It is saved, and counts from the next start of the app." }),
        _ => { eprintln!("app-limits run APP PROGRAM ... | --facts | --set KEY NUMBER"); std::process::exit(2) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_empty_group_is_not_always_a_closed_app() {
        assert!(!closed(1, true) && !closed(20, true));
        assert!(closed(1, false) && closed(21, true));
    }
    #[test]
    fn a_tab_is_looked_at_until_it_has_its_name() {
        assert!(!has_final_name(b"/opt/floppa-browser/chrome\0--type=zygote\0--no-zygote-sandbox\0") && !has_final_name(b"/opt/floppa-browser/chrome\0") && !has_final_name(b""));
        assert!(has_final_name(b"/opt/floppa-browser/chrome\0--type=gpu-process\0") && has_final_name(b"/opt/floppa-browser/chrome --type=renderer --extension-process"));
    }
    #[test]
    fn where_an_app_goes_by_itself() {
        let g = Path::new("/sys/fs/cgroup/u/app.slice/app-floppa\\x2dbrowser-77.scope");
        assert!(is_away(Path::new("/sys/fs/cgroup/u/app.slice/app-org.chromium.Chromium.slice/app-org.chromium.Chromium-77.scope"), g, 77));
        assert!(!is_away(&g.join("main"), g, 77) && !is_away(g, g, 77));
        assert!(!is_away(Path::new("/sys/fs/cgroup/u/app.slice/app-org.kde.konsole-7.scope"), g, 77));
    }
    #[test]
    fn what_may_be_set() {
        for (k, n) in [("browser", 4096), ("tab", 256), ("claude", 0), ("discord-cpu", 25), ("steam", 4096), ("org.kde.dolphin-cpu", 10)] { assert!(allowed(k, n), "{k} {n}") }
        for (k, n) in [("browser", 100), ("tab", 5), ("steam", 100), ("../x", 512), ("a b", 512), ("systemsettings", 512), ("browser-cpu", 100), ("tab-cpu", 10), ("discord-cpu", 1)] { assert!(!allowed(k, n), "{k} {n}") }
        assert_eq!(parse("browser=3000\nx=1\ntab = 500\nbrowser-cpu=nope").into_iter().collect::<Vec<_>>(), [("browser".into(), 3000), ("tab".into(), 500)]);
        assert_eq!(properties("browser", &parse("browser=2048"))[0], "MemoryHigh=2048M");
        assert_eq!(properties("claude", &Limits::new()), ["MemoryHigh=infinity", "CPUQuota="]);
    }
    #[test]
    fn what_the_browser_asks() {
        assert_eq!(wish(r#"{"set":["tab",512]}"#), Some(("tab".into(), 512)));
        for bad in [r#"{"facts":true}"#, r#"{"set":["tab",3]}"#, r#"{"set":["tab","x"]}"#] { assert!(wish(bad).is_none(), "{bad}") }
    }
    #[test]
    fn where_an_app_sits() {
        let u = "/user.slice/user-1000.slice/user@1000.service/app.slice/";
        assert_eq!(unit_of(&format!("{u}app-org.kde.konsole@1.service/tab(5).scope")), Some(format!("{u}app-org.kde.konsole@1.service").as_str()));
        assert_eq!(unit_of(&format!("{u}app-x-5.scope/tab-7")), Some(format!("{u}app-x-5.scope").as_str()));
        assert_eq!(unit_of("/user.slice/user@1000.service/session.slice/plasma.service"), None);
        assert_eq!((escaped("claude-desktop"), desktop::app_of("app-claude\\x2ddesktop@7.service")), ("claude\\x2ddesktop".into(), "claude-desktop".into()));
        assert_eq!((ours("/opt/floppa-browser/chrome"), ours("/home/a/.local/share/floppaos-claude/1.2/usr/lib/claude-desktop/claude-desktop"), ours("/opt/discord/Discord"), ours("/usr/bin/bash")), (Some("browser"), Some("claude"), Some("discord"), None));
    }
    #[test]
    fn system_settings_is_no_app_here() {
        let d = env::temp_dir().join(format!("limits-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let entry = |id: &str, name: &str, exec: &str| { fs::create_dir_all(d.join("e")).unwrap(); fs::write(d.join(format!("e/{id}.desktop")), format!("[Desktop Entry]\nName={name}\nExec={exec}\n")).unwrap() };
        entry("systemsettings", "System Settings", "systemsettings");
        entry("floppaos-report", "Report a problem", "systemsettings kcm_floppaos_about");
        entry("steam", "Steam", "/usr/bin/steam %U");
        entry("a-game", "A game", "steam steam://rungameid/1");
        let process = |pid: u32, unit: &str, exe: &str| {
            let p = d.join(format!("p/{pid}"));
            fs::create_dir_all(&p).unwrap();
            fs::write(p.join("cgroup"), format!("0::/user.slice/user@1000.service/app.slice/{unit}\n")).unwrap();
            fs::write(p.join("status"), "RssAnon: 1024 kB\n").unwrap();
            std::os::unix::fs::symlink(exe, p.join("exe")).unwrap();
        };
        process(1, "app-floppaos\\x2dreport@1.service", "/usr/bin/systemsettings");
        process(2, "run-u5.scope", "/usr/bin/systemsettings");
        process(3, "run-u6.scope", "/usr/bin/steam");
        for (k, v) in [("FLOPPAOS_ENTRIES", "e"), ("FLOPPAOS_PROC", "p"), ("FLOPPAOS_CGROUP", "c")] { unsafe { env::set_var(k, d.join(v)) } }
        let all: Vec<(String, String)> = open().into_iter().map(|(id, o)| (id, o.name)).collect();
        for k in ["FLOPPAOS_ENTRIES", "FLOPPAOS_PROC", "FLOPPAOS_CGROUP"] { unsafe { env::remove_var(k) } }
        assert_eq!(all, [("steam".to_string(), "Steam".to_string())]);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn what_a_tab_is() {
        assert!(is_tab(b"/opt/x/chrome\0--type=renderer\0--lang=de"));
        assert!(!is_tab(b"chrome\0--type=renderer\0--extension-process") && !is_tab(b"chrome\0--type=gpu-process") && !is_tab(b"chrome\0https://x"));
    }
}
