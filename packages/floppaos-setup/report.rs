// A report about a problem, from the pages of System Settings or a terminal. Never sent by itself: the page shows this exact text, and only
// the button sends it (functions/report.js keeps it for 30 days, without the sender's address). SPDX-License-Identifier: GPL-3.0-or-later
//   report PAGE < what went wrong              prints {"report": text}
//   report --send < the text that was shown    prints {"sent": number} or {"sent": "", "unsent": why}
//   floppaos-report                            the same in a terminal, also without a desktop: asks, shows, asks again, sends
use std::collections::{BTreeSet, HashMap};
use std::io::{Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, thread};
#[path = "json.rs"]
mod json;
use json::quoted;

const MOST: usize = 48000;
fn root() -> PathBuf { env::var_os("FLOPPAOS_ROOT").map_or("/".into(), PathBuf::from) }

/// What a program says, at most ten seconds long
fn out(cmd: &[&str]) -> String {
    let job = Command::new(cmd[0]).args(&cmd[1..]).env("LC_ALL", "C").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let Ok(mut job) = job else { return String::new() };
    let mut pipe = job.stdout.take().unwrap();
    let said = thread::spawn(move || { let mut b = vec![]; let _ = pipe.read_to_end(&mut b); b });
    let end = Instant::now() + Duration::from_secs(10);
    while matches!(job.try_wait(), Ok(None)) {
        if Instant::now() > end { let _ = job.kill(); let _ = job.wait(); return String::new() }
        thread::sleep(Duration::from_millis(5));
    }
    String::from_utf8_lossy(&said.join().unwrap_or_default()).trim().to_string()
}
fn read(path: &str) -> String { fs::read(root().join(path.trim_start_matches('/'))).map_or(String::new(), |b| String::from_utf8_lossy(&b).trim_matches(['\0', '\n', ' ']).to_string()) }
fn last(t: &str, n: usize) -> String { let l: Vec<&str> = t.lines().collect(); l[l.len().saturating_sub(n)..].join("\n") }
fn lines(t: &str, keep: impl Fn(&str) -> bool) -> String { t.lines().filter(|l| keep(l)).collect::<Vec<_>>().join("\n") }
fn first(t: &str, n: usize) -> String { t.chars().take(n).collect() }

// ---------------------------------------------------------------- nothing that says who somebody is

fn word(c: char) -> bool { c.is_alphanumeric() || c == '_' }
/// Goes through the text; where `at` knows something (how many letters, what stands there instead), that is put in
fn swap(text: &str, at: impl Fn(&[char], usize) -> Option<(usize, String)>) -> String {
    let c: Vec<char> = text.chars().collect();
    let (mut out, mut i) = (String::with_capacity(text.len()), 0);
    while i < c.len() {
        match at(&c, i) { Some((n, new)) if n > 0 => { out += &new; i += n } _ => { out.push(c[i]); i += 1 } }
    }
    out
}
fn starts(c: &[char], i: usize, what: &str) -> bool { let mut n = i; what.chars().all(|w| { n += 1; c.get(n - 1).is_some_and(|x| x.eq_ignore_ascii_case(&w)) }) }
fn run(c: &[char], i: usize, ok: impl Fn(char) -> bool) -> usize { c[i.min(c.len())..].iter().take_while(|x| ok(**x)).count() }
fn edge(c: &[char], i: usize) -> bool { i == 0 || !word(c[i - 1]) }
fn text_of(c: &[char]) -> String { c.iter().collect() }

/// The user, the real name, the PC, the Wi-Fi networks
fn who() -> BTreeSet<String> {
    let mut n = BTreeSet::new();
    n.extend(env::var_os("HOME").and_then(|h| Some(Path::new(&h).file_name()?.to_string_lossy().into_owned())));
    n.insert(fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default().trim().into());
    let me = fs::metadata("/proc/self").map_or(0, |m| m.uid()).to_string();
    for l in fs::read_to_string("/etc/passwd").unwrap_or_default().lines() {
        let p: Vec<&str> = l.split(':').collect();
        if p.get(2) == Some(&me.as_str()) && let Some(full) = p.get(4) { let full = full.split(',').next().unwrap_or("").trim(); n.insert(p[0].into()); n.insert(full.into()); n.extend(full.split_whitespace().map(String::from)); }
    }
    // "a:b" in a name is written "a\:b"
    let bare = |l: &str| { let mut s = String::new(); let mut c = l.chars(); while let Some(x) = c.next() { s.push(if x == '\\' { c.next().unwrap_or(x) } else { x }) } s };
    n.extend(out(&["nmcli", "-t", "-f", "NAME", "connection"]).lines().map(bare));
    n.extend(out(&["nmcli", "-t", "-f", "SSID", "device", "wifi", "list", "--rescan", "no"]).lines().map(bare));
    n.retain(|n| n.chars().count() > 1 && !["root", "localhost", "floppaos", "user", "lo", "linux", "kernel", "wired connection 1"].contains(&n.to_lowercase().as_str()));
    n
}

/// Who and where somebody is goes away, the rest stays useful
fn without_names(text: &str, names: &BTreeSet<String>) -> String {
    let part = |c: char| c != '/' && !c.is_whitespace() && c != '"' && c != '\'';
    let mut t = text.to_string();
    for place in ["/home/", "/run/media/"] {
        t = swap(&t, |c, i| { let n = place.len(); if c[i] != '/' || !text_of(&c[i..c.len().min(i + n)]).eq(place) { return None } let m = run(c, i + n, part); (m > 0).then(|| (n + m, format!("{place}(name)"))) });
    }
    t = swap(&t, |c, i| { if !starts(c, i, "\\users\\") { return None } let m = run(c, i + 7, |x| !"\\\n\r\"'".contains(x)); (m > 0).then(|| (7 + m, text_of(&c[i..i + 7]) + "(name)")) });
    let mut by_size: Vec<Vec<char>> = names.iter().map(|n| n.chars().collect()).collect();
    by_size.sort_by_key(|n| std::cmp::Reverse(n.len()));
    for n in by_size { t = swap(&t, |c, i| (c[i] == n[0] && edge(c, i) && c[i..].starts_with(&n) && c.get(i + n.len()).is_none_or(|x| !word(*x))).then(|| (n.len(), "(name)".into()))); }
    t = swap(&t, |c, i| {
        if !starts(c, i, "ssid") { return None }
        (1..=run(c, i + 4, |x| " =:".contains(x))).rev().find_map(|gap| {
            let at = i + 4 + gap;
            let m = match c.get(at) { Some(q @ ('\'' | '"')) if c[at + 1..].contains(q) => 2 + run(c, at + 1, |x| x != *q), _ => run(c, at, |x| !x.is_whitespace()) };
            (m > 0).then(|| (4 + gap + m, text_of(&c[i..at]) + "(name)"))
        })
    });
    let local = |x: char| word(x) || ".+-".contains(x);
    t = swap(&t, |c, i| {
        if !local(c[i]) { return None }
        let n = run(c, i, local);
        if c.get(i + n) != Some(&'@') { return None }
        let from = i + n + 1;
        let area = text_of(&c[from..from + run(c, from, |x| word(x) || x == '-' || x == '.')]);
        // up to the last part that can be the end of an address
        let (mut at, mut best) = (0, None);
        for (k, p) in area.split('.').enumerate() {
            if p.is_empty() { break }
            let letters = p.chars().take_while(char::is_ascii_alphabetic).count();
            if k > 0 && letters > 1 && p.chars().nth(letters).is_none_or(|x| !word(x)) { best = Some((at + letters, p[..letters].to_string())) }
            at += p.chars().count() + 1;
        }
        let (m, end) = best?;
        let whole = n + 1 + m;
        Some((whole, if ["service", "scope", "slice", "socket", "timer"].contains(&end.as_str()) { text_of(&c[i..i + whole]) } else { "(mail)".into() }))
    });
    // groups of hex digits with something between them
    let hex = |c: &[char], i: usize, sizes: &[usize], between: &str| -> Option<usize> {
        if !edge(c, i) { return None }
        let mut at = i;
        for (k, s) in sizes.iter().enumerate() {
            if k > 0 { if !c.get(at).is_some_and(|x| between.contains(*x)) { return None } at += 1 }
            if run(c, at, |x| x.is_ascii_hexdigit()) < *s { return None }
            at += s;
        }
        c.get(at).is_none_or(|x| !word(*x)).then_some(at - i)
    };
    t = swap(&t, |c, i| hex(c, i, &[8, 4, 4, 4, 12], "-").map(|n| (n, "(id)".into())));
    t = swap(&t, |c, i| hex(c, i, &[2; 6], ":-").map(|n| (n, "(address)".into())));
    t = swap(&t, |c, i| {
        if !c[i].is_ascii_digit() || !edge(c, i) { return None }
        let (mut at, mut all) = (i, vec![]);
        for k in 0..4 {
            if k > 0 { if c.get(at) != Some(&'.') { return None } at += 1 }
            let n = run(c, at, |x| x.is_ascii_digit());
            if n == 0 || n > 3 { return None }
            all.push(text_of(&c[at..at + n]).parse::<u32>().unwrap_or(999));
            at += n;
        }
        if c.get(at).is_some_and(|x| word(*x)) || c.get(at).is_some_and(|x| ".-".contains(*x)) && c.get(at + 1).is_some_and(char::is_ascii_digit) || text_of(&c[i..i + 4]) == "127." { return None }
        Some((at - i, if all.iter().any(|n| *n > 255) { text_of(&c[i..at]) } else { "(address)".into() }))
    });
    t = swap(&t, |c, i| {
        let six = |x: char| x.is_ascii_hexdigit() || x == ':';
        if !six(c[i]) || i > 0 && (word(c[i - 1]) || ":.".contains(c[i - 1])) { return None }
        let n = run(c, i, six);
        if c.get(i + n).is_some_and(|x| word(*x)) { return None }
        let a = text_of(&c[i..i + n]);
        (a.parse::<std::net::Ipv6Addr>().is_ok() && a != "::" && a != "::1").then(|| (n, "(address)".into()))
    });
    // a word, something between, and what must not be seen
    let hide = |t: &str, words: &[&str], between: &dyn Fn(char) -> bool, most: usize| swap(t, |c, i| {
        if !edge(c, i) { return None }
        words.iter().filter(|w| starts(c, i, w)).find_map(|w| {
            let at = i + w.len();
            (1..=run(c, at, between).min(most)).rev().find_map(|n| { let m = run(c, at + n, |x| !x.is_whitespace()); (m > 0).then(|| (w.len() + n + m, text_of(&c[i..at + n]) + "(hidden)")) })
        })
    });
    t = hide(&t, &["token", "password", "passwd", "secret", "api_key", "api-key", "apikey", "authorization"], &|x| !word(x), 3);
    hide(&t, &["serial number", "serialnumber", "serial"], &|x| " =:#".contains(x), usize::MAX)
}

/// The last lines; the same message again and again is written once, with how often
fn short(text: &str, most: usize) -> String {
    let key = |l: &str| -> String {
        let c: Vec<char> = l.chars().collect();
        // "Dec 27 20:07:33 pc " or "[  12.34] "
        let journal = || {
            let mut at = run(&c, 0, |x| !x.is_whitespace());
            let mut p = |most: usize, ok: &dyn Fn(char) -> bool| { let n = run(&c, at, ok).min(most); at += n; n > 0 };
            const ALL: usize = usize::MAX;
            (p(ALL, &|x| x == ' ') && p(ALL, &|x| x.is_ascii_digit()) && p(1, &|x| x == ' ') && p(ALL, &|x| x.is_ascii_digit() || x == ':') && p(1, &|x| x == ' ') && p(ALL, &|x| !x.is_whitespace()) && p(1, &|x| x == ' ')).then_some(at)
        };
        let kernel = || { let a = 1 + run(&c, 1, |x| x == ' '); let n = run(&c, a, |x| x.is_ascii_digit() || x == '.'); (c.first() == Some(&'[') && n > 0 && starts(&c, a + n, "] ")).then_some(a + n + 2) };
        swap(&text_of(&c[journal().or_else(kernel).unwrap_or(0)..]), |c, i| {
            if starts(c, i, "0x") && let n @ 1.. = run(c, i + 2, |x| x.is_ascii_hexdigit()) { return Some((2 + n, "#".into())) }
            let n = run(c, i, |x| x.is_ascii_digit());
            (n > 0).then(|| (n, "#".into()))
        })
    };
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut all: Vec<(usize, String)> = vec![];
    for l in text.lines() {
        let at = *seen.entry(key(l)).or_insert_with(|| { all.push((0, String::new())); all.len() - 1 });
        all[at] = (all[at].0 + 1, first(l, 300));
    }
    all[all.len().saturating_sub(most)..].iter().map(|(n, l)| if *n > 1 { format!("{l}   ({n} times)") } else { l.clone() }).collect::<Vec<_>>().join("\n")
}

// ---------------------------------------------------------------- the parts

fn names_in(folder: &str) -> Vec<String> { let mut n: Vec<String> = fs::read_dir(root().join(folder)).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect(); n.sort(); n }
fn target(p: &Path) -> String { fs::canonicalize(p).ok().and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).unwrap_or_default() }
fn or<'a>(t: &'a str, other: &'a str) -> &'a str { if t.is_empty() { other } else { t } }
fn after<'a>(t: &'a str, key: &str) -> Option<&'a str> { t.lines().find_map(|l| l.strip_prefix(key)) }

fn basics() -> (String, String) {
    let version = after(&read("/etc/os-release"), "VERSION_ID=").map(|v| v.trim_matches('"').to_string()).filter(|v| !v.is_empty()).unwrap_or("?".into());
    let ram = after(&read("/proc/meminfo"), "MemTotal:").and_then(|l| l.split_whitespace().next()?.parse::<f64>().ok()).unwrap_or(0.0) / 1048576.0;
    let cpu = after(&read("/proc/cpuinfo"), "model name").map_or("?".into(), |l| l.trim_start_matches([' ', '\t', ':']).to_string());
    let dmi = ["sys_vendor", "product_name", "board_name", "bios_version"].map(|f| read(&format!("/sys/class/dmi/id/{f}"))).join(" ");
    let laptop = names_in("sys/class/power_supply").iter().any(|n| n.starts_with("BAT"));
    let mut boot = out(&["mokutil", "--sb-state"]);
    if boot.is_empty() { boot = out(&["bootctl", "status"]).split_once("Secure Boot:").and_then(|x| x.1.lines().next().map(|l| l.trim().to_string())).unwrap_or_default() }
    let base = [format!("Kernel: {}, started {}", fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default().trim(), out(&["uptime", "-p"])), format!("Processor: {cpu}"), format!("Memory: {ram:.0} GB"),
        format!("PC: {dmi}{}", if laptop { ", laptop" } else { "" }), format!("Start options: {}", read("/proc/cmdline")), format!("Secure Boot: {}", or(&boot, "?")),
        format!("Desktop: {}, {}", out(&["plasmashell", "--version"]), env::var("XDG_SESSION_TYPE").unwrap_or("no desktop".into()))];
    (version, base.join("\n"))
}
fn graphics() -> String {
    let mut t = vec![];
    let screens: Vec<(String, String)> = names_in("sys/class/drm").into_iter().filter(|n| n.starts_with("card") && n.contains('-')).map(|n| { let real = fs::canonicalize(root().join("sys/class/drm").join(&n)).unwrap_or_default().to_string_lossy().into_owned(); (n, real) }).collect();
    for d in names_in("sys/bus/pci/devices") {
        let get = |f: &str| read(&format!("/sys/bus/pci/devices/{d}/{f}"));
        if !get("class").starts_with("0x03") { continue }
        let driver = target(&root().join("sys/bus/pci/devices").join(&d).join("driver"));
        let on = screens.iter().filter(|s| s.1.contains(&d)).map(|s| format!("{} {}", s.0.split_once('-').unwrap().1, read(&format!("/sys/class/drm/{}/status", s.0)))).collect::<Vec<_>>().join(", ");
        t.push(format!("{d} {}:{} class {}, driver {}, starts the PC: {}, power: {}, screens: {}", get("vendor"), get("device"), get("class"), or(&driver, "NO DRIVER"), or(&get("boot_vga"), "no"), get("power/runtime_status"), or(&on, "none")));
    }
    t.push(["::0300", "::0302", "::0380"].map(|c| out(&["lspci", "-nn", "-d", c])).join("\n"));
    t.push(format!("Note of the driver step: {}", or(&read("/var/lib/floppaos/nvidia"), "none")));
    if root().join("proc/driver/nvidia/version").exists() {
        t.push(read("/proc/driver/nvidia/version"));
        t.push(out(&["nvidia-smi", "--query-gpu=name,driver_version,pstate,temperature.gpu,power.draw,memory.used,memory.total,utilization.gpu,display_active", "--format=csv,noheader"]));
    }
    let v = out(&["vulkaninfo", "--summary"]);
    let value = |l: &str, k: &str| l.trim().strip_prefix(k)?.trim_start().strip_prefix('=').map(|v| v.trim().to_string());
    let kinds = v.lines().filter_map(|l| value(l, "deviceType")).map(|k| k.trim_start_matches("PHYSICAL_DEVICE_TYPE_").to_string());
    let cards = kinds.zip(v.lines().filter_map(|l| value(l, "deviceName"))).map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join("; ");
    t.push(format!("Vulkan: {}", or(&cards, "nothing found")));
    t.push(lines(&out(&["switcherooctl", "list"]), |l| !l.trim().is_empty()));
    t.retain(|x| !x.trim().is_empty());
    t.join("\n")
}
fn screens() -> String {
    let t = swap(&out(&["kscreen-doctor", "-o"]), |c, i| { if c[i] != '\x1b' || c.get(i + 1) != Some(&'[') { return None } let n = run(c, i + 2, |x| x.is_ascii_digit() || x == ';'); (c.get(i + 2 + n) == Some(&'m')).then(|| (n + 3, String::new())) });
    // of the long list of modes only the one in use
    t.lines().map(|l| first(&match l.trim().split_once("Modes:") { Some((a, m)) => format!("{a}Mode: {}", m.split_whitespace().find_map(|w| Some(&w[..=w.rfind('*')?])).unwrap_or("?")), None => l.trim().into() }, 300)).collect::<Vec<_>>().join("\n")
}
fn programs() -> String {
    let want = |n: &str| ["floppa", "linux-firmware", "nvidia", "lib32-nvidia", "lib32-mesa", "lib32-vulkan", "vulkan-", "qt6-base", "wireplumber", "networkmanager", "switcheroo"].iter().any(|w| n.starts_with(w))
        || ["linux", "linux-lts", "linux-zen", "mesa", "plasma-desktop", "plasma-workspace", "kwin", "steam", "discord", "pipewire", "systemd", "grub", "lact"].contains(&n);
    let t = out(&["pacman", "-Q"]).lines().filter(|l| want(l.split(' ').next().unwrap_or(""))).collect::<Vec<_>>().join(", ");
    let mut proton: Vec<String> = fs::read_dir(PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/share/Steam/compatibilitytools.d")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    proton.sort();
    if proton.is_empty() { t } else { format!("{t}\nProton: {}", proton.join(", ")) }
}
fn drives() -> String {
    // no labels, no serial numbers
    let t = lines(&out(&["lsblk", "-rno", "NAME,TYPE,SIZE,FSTYPE,FSUSE%"]), |l| !l.starts_with("loop") && !l.starts_with("zram"));
    // {"drives": [["name", "state", ...], ...]}: each inner list is a line
    let h = out(&["/usr/lib/floppaos/drive-health"]);
    let (mut all, mut depth, mut now, mut inside, mut skip) = (vec![], 0, String::new(), false, false);
    for c in h.split_once("\"drives\"").map_or("", |x| x.1).chars() {
        match c {
            _ if skip => { now.push(c); skip = false }
            '\\' if inside => skip = true,
            '"' => inside = !inside,
            _ if inside => now.push(c),
            '[' => { depth += 1; now.clear() }
            ']' => { if depth == 2 { all.push(now.trim().to_string()) } depth -= 1; if depth == 0 { break } }
            ',' if depth == 2 => now += ":",
            _ if depth == 2 => now.push(c),
            _ => {}
        }
    }
    format!("{t}\n{}", all.join("\n"))
}
fn network() -> String {
    let mut t = out(&["nmcli", "-t", "-f", "TYPE,STATE", "device"]).replace('\n', ", ");
    for n in names_in("sys/class/net") { let d = target(&root().join("sys/class/net").join(&n).join("device/driver")); if !d.is_empty() { t += &format!("\n{n}: {d}") } }
    format!("{t}\n{}\n{}", out(&["lspci", "-nn", "-d", "::0280"]), out(&["lspci", "-nn", "-d", "::0200"]))
}
fn updates() -> String {
    let log = lines(&last(&read("/var/log/pacman.log"), 4000), |l| l.contains("error") || ["upgraded", "installed", "removed", "warning"].iter().any(|w| l.contains(&format!("ALPM] {w}"))));
    format!("{}{}\n{}", if root().join("run/floppaos-restart-needed").exists() { "A restart is needed\n" } else { "" }, last(&log, 25), short(&read("/run/floppaos-update.log"), 12))
}
fn journal(more: &[&str]) -> String { out(&[&["journalctl", "--no-pager", "-q", "-o", "short"], more].concat()) }
fn calm(t: &str) -> String { lines(t, |l| !["wpa_supplicant", "bluetoothd", "NetworkManager"].iter().any(|w| l.contains(w))) }
fn about_graphics(l: &str) -> bool {
    let l = l.to_lowercase();
    ["nvidia", "nvrm", "amdgpu", "i915", "vulkan", "kwin", "gbm", "egl"].iter().any(|w| l.contains(w)) || l.split(|c| !word(c)).any(|w| ["xid", "drm", "xe"].contains(&w))
}
type Part = (&'static str, fn() -> String);
const PARTS: [Part; 14] = [("Graphics", graphics), ("Screens", screens), ("Programs", programs), ("Drives", drives), ("Network", network),
    ("Game Mode", || first(&out(&["/usr/lib/floppaos/gamemode", "status"]), 3000)),
    ("Services that failed", || format!("{}\n{}", out(&["systemctl", "--failed", "--plain", "--no-legend"]), out(&["systemctl", "--user", "--failed", "--plain", "--no-legend"]))),
    ("Programs that crashed", || out(&["coredumpctl", "list", "--no-pager", "--no-legend", "-n", "12"])),
    ("Graphics messages of the kernel", || short(&lines(&journal(&["-k", "-b"]), about_graphics), 45)),
    ("Driver step for NVIDIA", || short(&journal(&["-b", "-u", "floppaos-nvidia"]), 15)),
    ("Errors since the start", || short(&calm(&journal(&["-b", "-p", "3"])), 60)),
    ("How the start before ended", || format!("{}\n...\n{}", short(&calm(&journal(&["-b", "-1", "-p", "4", "-n", "400"])), 30), short(&calm(&journal(&["-b", "-1", "-n", "15"])), 15))),
    ("More space", || { let l = read("/run/floppaos-space.log"); short(&if l.is_empty() { journal(&["-u", "floppaos-space", "-n", "40"]) } else { l }, 30) }),
    ("Updates", updates)];

fn cut(t: &str) -> &str { let mut n = t.len().min(MOST); while !t.is_char_boundary(n) { n -= 1 } &t[..n] }
fn compose(page: &str, problem: &str) -> String {
    let jobs: Vec<_> = PARTS.iter().map(|p| (p.0, thread::spawn(p.1))).collect();
    let names = thread::spawn(who);
    let (version, base) = basics();
    let said: Vec<char> = problem.trim().chars().collect();
    let said = text_of(&said[said.len().saturating_sub(12000)..]);
    let mut t = format!("FloppaOS {version}, {page}\n\n== What happened\n{}\n\n== PC\n{base}\n", or(&said, "Nothing written"));
    for (title, job) in jobs { let x = job.join().unwrap_or_default(); if !x.trim().is_empty() { t += &format!("\n== {title}\n{}\n", first(x.trim(), 7000)) } }
    cut(&without_names(&t, &names.join().unwrap_or_default())).to_string()
}
fn send(text: &str) -> Result<String, String> {
    let to = env::var("FLOPPAOS_REPORT_TO").unwrap_or("https://floppaos.pages.dev/report".into());
    let go = || -> Result<String, String> {
        let mut c = Command::new("curl").args(["-qfsS", "--max-time", "20", "--data-binary", "@-", "-H", "Content-Type: text/plain; charset=utf-8", "-A", "FloppaOS", "--", &to]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        let _ = c.stdin.take().unwrap().write_all(cut(text).as_bytes());
        let o = c.wait_with_output().map_err(|e| e.to_string())?;
        if !o.status.success() { return Err(String::from_utf8_lossy(&o.stderr).trim().split_once(") ").map_or("no connection".into(), |x| x.1.to_string())) }
        let number = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if number.len() == 6 && number.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()) { Ok(number) } else { Err("unexpected answer".into()) }
    };
    go().map_err(|e| format!("It could not be sent: {e}"))
}
fn ask(question: &str) -> Option<String> {
    print!("{question}");
    let _ = std::io::stdout().flush();
    let mut l = String::new();
    (std::io::stdin().read_line(&mut l).ok()? > 0).then(|| l.trim().to_string())
}
fn terminal() -> i32 {
    let Some(problem) = ask("What is wrong? (one line, then Enter)\n> ") else { println!("\nNothing was sent."); return 0 };
    println!("Collecting, this takes a few seconds ...");
    let text = compose("terminal", &problem);
    println!("\n{text}\n\nThis is everything that gets sent. Your name, networks and files are not in it. It is deleted after 30 days.");
    let yes = ask("Send it to FloppaOS? (y/n) ").is_some_and(|a| ["y", "yes", "j", "ja"].contains(&a.to_lowercase().as_str()));
    if !yes { println!("Nothing was sent."); return 0 }
    match send(&text) { Ok(n) => { println!("Sent. Its number: {n}"); 0 } Err(e) => { println!("{e}"); 1 } }
}
fn main() {
    let args: Vec<String> = env::args().collect();
    if args[0].ends_with("floppaos-report") { std::process::exit(terminal()) }
    let mut said = vec![];
    let _ = std::io::stdin().read_to_end(&mut said);
    let said = String::from_utf8_lossy(&said);
    let what = args.get(1).map_or("", String::as_str);
    if what == "--send" {
        match send(&said) { Ok(n) => println!("{{\"sent\": {}, \"unsent\": \"\"}}", quoted(&n)), Err(e) => println!("{{\"sent\": \"\", \"unsent\": {}}}", quoted(&e)) }
    } else {
        let page: String = what.chars().filter(char::is_ascii_lowercase).collect();
        println!("{{\"report\": {}, \"sent\": \"\", \"unsent\": \"\"}}", quoted(&compose(&page, &said)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nobody_can_be_recognised() {
        let names = ["Kian", "kian", "Mein WLAN 5G", "kians-pc"].map(String::from).into();
        for (a, b) in [("C:\\Users\\Kian E\\x /home/kian/y", "C:\\Users\\(name)\\x /home/(name)/y"), ("Auto Mein WLAN 5G on kians-pc", "Auto (name) on (name)"), ("SSID='Haus 7' ok", "SSID=(name) ok"),
            ("from 192.168.178.20 to 1.1.1.1 version 610.43.02", "from (address) to (address) version 610.43.02"), ("aa:bb:cc:0d:1e:2f fe80::1ff:fe23:4567:890a", "(address) (address)"), ("a.b@mail.de getty@tty1.service", "(mail) getty@tty1.service"), ("a.b@mail.dea.b@mail.de", "(mail)(mail)"),
            ("token=abc123 Serial: S6XY", "token=(hidden) Serial: (hidden)"), ("0000:01:00.0 at 20:07:33 id 6c69626f-6273-4c00-9d88-c5136d61696e", "0000:01:00.0 at 20:07:33 id (id)"), ("floppaos-common 1.0.6.38-1, x", "floppaos-common 1.0.6.38-1, x"),
            ("Linux 7.3.11.4 NVRM: Xid (PCI:0000:01:00): 79", "Linux (address) NVRM: Xid (PCI:0000:01:00): 79")] { assert_eq!(without_names(a, &names), b); }
    }
    #[test]
    fn the_same_line_only_once() {
        let mut t: String = (0..50).map(|i| format!("Dec 27 20:07:{i:02} pc kernel: amdgpu 0x{i:x} ring {i} timeout\n")).collect();
        t += "Dec 27 20:08:00 pc x: other";
        assert_eq!(short(&t, 60), "Dec 27 20:07:49 pc kernel: amdgpu 0x31 ring 49 timeout   (50 times)\nDec 27 20:08:00 pc x: other");
    }
    /// For comparing with another program: names, then texts, from a file (NUL between them)
    #[test]
    #[ignore]
    fn compare() {
        let t = fs::read_to_string("/tmp/cmp.in").unwrap();
        let mut p = t.split('\0');
        let names = p.next().unwrap().split('\n').map(String::from).collect();
        fs::write("/tmp/cmp.out", p.map(|x| format!("{}\x01{}", without_names(x, &names), short(x, 60))).collect::<Vec<_>>().join("\0")).unwrap();
    }
}
