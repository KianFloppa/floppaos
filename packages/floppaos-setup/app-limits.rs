// How much memory and processor time the browser, Discord and Claude may take. SPDX-License-Identifier: GPL-3.0-or-later
//   app-limits run APP PROGRAM ...   starts it in a group of its own (their launchers do this)
//   app-limits --facts               for the page "App limits" in System Settings
//   app-limits --set KEY NUMBER      browser, discord, claude, tab: MB of memory; browser-cpu, ...: percent of the processor. 0: no limit
//   app-limits chrome-extension://...   Floppa Browser asks for its own page Limits: the same settings, so there is only one limiter
//                                    (native messaging: 4 bytes of length, then JSON; app.floppa.limits.json names this program)
// The kernel does the work (cgroup, memory.high): what is over the limit and was not used for the longest time is packed into zram.
// Nothing is ended. Of the browser every tab gets a group of its own inside the browser's, so one tab cannot take what is there for all.
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{collections::BTreeMap, env, fs, thread, time::Duration};

/// id, name, the name of its window (as every desktop names the groups of apps), the least memory in MB it still works with
const APPS: [(&str, &str, &str, u64); 3] = [("browser", "Floppa Browser", "floppa\\x2dbrowser", 1024), ("discord", "Discord", "discord", 512), ("claude", "Claude", "claude\\x2ddesktop", 512)];
const TAB_LEAST: u64 = 256;
type Limits = BTreeMap<String, u64>;

fn file() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".config")).join("floppaos/limits")
}
fn allowed(key: &str, n: u64) -> bool {
    if let Some(app) = key.strip_suffix("-cpu") { return APPS.iter().any(|a| a.0 == app) && (n == 0 || (5..100).contains(&n)) }
    let least = if key == "tab" { TAB_LEAST } else if let Some(a) = APPS.iter().find(|a| a.0 == key) { a.3 } else { return false };
    n == 0 || (least..=1 << 20).contains(&n)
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
    c.args(["--user", "--scope", "--quiet", "--collect", "--slice=app.slice", "-p", "Delegate=yes"]).arg(format!("--unit=app-{}-{}.scope", a.2, std::process::id()));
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
fn bytes(mb: u64) -> String { if mb == 0 { "max".into() } else { (mb << 20).to_string() } }

/// Chromium and everything made with it leaves for a group of its own right after the start. Everything that is there comes back
fn bring_back(g: &Path, pid: u32) {
    let Some(is) = fs::read_to_string(format!("/proc/{pid}/cgroup")).ok().and_then(|t| Some(Path::new("/sys/fs/cgroup").join(t.lines().find_map(|l| l.strip_prefix("0::"))?.trim_start_matches('/')))) else { return };
    // only from a group for this one app
    if is.starts_with(g) || !is.file_name().is_some_and(|n| n.to_string_lossy().ends_with(&format!("-{pid}.scope"))) { return }
    for p in pids(&is) { put(g.join("main/cgroup.procs"), &p.to_string()); }
}

fn watch(g: &Path, pid: u32, split: bool) {
    let watcher = g.join("watch");
    if fs::create_dir(&watcher).is_err() || !put(watcher.join("cgroup.procs"), &std::process::id().to_string()) { return }
    let main = g.join("main");
    let mut seen: Vec<u32> = vec![];
    for round in 0u32.. {
        // often at the start, when the app sorts itself; later only new tabs come
        thread::sleep(Duration::from_millis(if round < 80 { 100 } else { 700 }));
        if round < 300 { bring_back(g, pid); }
        let now = pids(&main);
        if now.is_empty() { return }        // the app was closed
        if !split { if round > 300 { return } else { continue } }
        for p in &now {
            // a process has its final name only a moment after it was made, so a new one is looked at twice
            if seen.iter().filter(|s| *s == p).count() > 1 || !fs::read(format!("/proc/{p}/cmdline")).is_ok_and(|c| is_tab(&c)) { continue }
            let tab = g.join(format!("tab-{p}"));
            if fs::create_dir(&tab).is_ok() {
                put(tab.join("memory.high"), &bytes(of(&limits(), "tab")));
                put(tab.join("cgroup.procs"), &p.to_string());
            }
        }
        for t in tabs(g) { if pids(&t).is_empty() { let _ = fs::remove_dir(t); } }
        let before = std::mem::take(&mut seen);
        for p in now { if before.contains(&p) { seen.push(p); } seen.push(p); }
    }
}
fn tabs(g: &Path) -> Vec<PathBuf> {
    fs::read_dir(g).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("tab-"))).collect()
}

/// The groups of an app that runs
fn groups(app: &str) -> Vec<PathBuf> {
    let Some(a) = APPS.iter().find(|a| a.0 == app) else { return vec![] };
    // user@1000.service, from where this runs itself
    let Some(user) = own_group().and_then(|g| g.ancestors().find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("user@"))).map(Path::to_path_buf)) else { return vec![] };
    let start = format!("app-{}-", a.2);
    fs::read_dir(user.join("app.slice")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join("main").is_dir() && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&start))).collect()
}
/// MB in use: its own memory, without copies of files that the kernel can drop at any time
fn used(g: &Path) -> u64 {
    fs::read_to_string(g.join("memory.stat")).unwrap_or_default().lines().filter_map(|l| l.split_once(' ')).filter(|(k, _)| matches!(*k, "anon" | "shmem")).filter_map(|(_, v)| v.parse::<u64>().ok()).sum::<u64>() >> 20
}

fn facts() -> String {
    let l = limits();
    let total = fs::read_to_string("/proc/meminfo").unwrap_or_default().split_whitespace().nth(1).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) >> 10;
    let mut tab = (0, 0);
    let apps: Vec<String> = APPS.iter().map(|a| {
        let g = groups(a.0);
        for t in g.iter().flat_map(|g| tabs(g)) { tab = (tab.0 + 1, tab.1.max(used(&t))); }
        format!("{{\"id\":\"{}\",\"name\":\"{}\",\"least\":{},\"limit\":{},\"cpu\":{},\"runs\":{},\"used\":{}}}", a.0, a.1, a.3, of(&l, a.0), of(&l, &format!("{}-cpu", a.0)), !g.is_empty(), g.iter().map(|g| used(g)).sum::<u64>())
    }).collect();
    format!("{{\"total\":{total},\"tab\":{},\"tabs\":{},\"biggest\":{},\"apps\":[{}]}}", of(&l, "tab"), tab.0, tab.1, apps.join(","))
}

fn set(key: &str, n: u64) -> bool {
    let mut l = limits();
    if n == 0 { l.remove(key); } else { l.insert(key.into(), n); }
    let f = file();
    let text: String = l.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
    if fs::create_dir_all(f.parent().unwrap()).and_then(|()| fs::write(&f, text)).is_err() { return false }
    if key == "tab" {
        return groups("browser").iter().flat_map(|g| tabs(g)).filter(|t| t.exists()).all(|t| put(t.join("memory.high"), &bytes(n)) || !t.exists());
    }
    let app = key.trim_end_matches("-cpu");
    groups(app).iter().all(|g| Command::new("systemctl").args(["--user", "set-property", "--runtime"]).arg(g.file_name().unwrap()).args(properties(app, &l)).status().is_ok_and(|s| s.success()))
}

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
        if let Some((key, n)) = wish(&String::from_utf8_lossy(&text)) { set(&key, n); }
        let f = facts();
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
    fn what_may_be_set() {
        for (k, n) in [("browser", 4096), ("tab", 256), ("claude", 0), ("discord-cpu", 25)] { assert!(allowed(k, n), "{k} {n}") }
        for (k, n) in [("browser", 100), ("tab", 5), ("steam", 4096), ("browser-cpu", 100), ("tab-cpu", 10), ("discord-cpu", 1)] { assert!(!allowed(k, n), "{k} {n}") }
        assert_eq!(parse("browser=3000\nx=1\ntab = 500\nbrowser-cpu=nope").into_iter().collect::<Vec<_>>(), [("browser".into(), 3000), ("tab".into(), 500)]);
        assert_eq!(properties("browser", &parse("browser=2048"))[0], "MemoryHigh=2048M");
        assert_eq!(properties("claude", &Limits::new()), ["MemoryHigh=infinity", "CPUQuota="]);
    }
    #[test]
    fn what_the_browser_asks() {
        assert_eq!(wish(r#"{"set":["tab",512]}"#), Some(("tab".into(), 512)));
        for bad in [r#"{"facts":true}"#, r#"{"set":["tab",3]}"#, r#"{"set":["steam",4096]}"#, r#"{"set":["tab","x"]}"#] { assert!(wish(bad).is_none(), "{bad}") }
    }
    #[test]
    fn what_a_tab_is() {
        assert!(is_tab(b"/opt/x/chrome\0--type=renderer\0--lang=de"));
        assert!(!is_tab(b"chrome\0--type=renderer\0--extension-process") && !is_tab(b"chrome\0--type=gpu-process") && !is_tab(b"chrome\0https://x"));
    }
}
