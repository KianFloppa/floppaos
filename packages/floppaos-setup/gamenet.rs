// SPDX-License-Identifier: GPL-3.0-or-later
//! Game Mode's network part. While a Steam game runs, the apps on this PC take turns on the internet line: game first, then voice and
//! the stream, then the rest. After the game everything is as before. Only the standard library; the work is done by tc, ip and iw.
//!
//!   gamenet daemon              the service (floppaos-gamenet.service)
//!   gamenet restore             puts everything back (ExecStopPost, also after a crash)
//!   gamenet --facts             what the page Game Mode shows (part "Network"), as JSON
//!   gamenet --mode both|game|own|off | --order APP,APP,... | --hold on|off    the page's choices
//!   gamenet --test              measures the line (Cloudflare's public speed test, about 20 seconds)
//!
//! How: the line's speed is measured once. During a game "cake" (a part of Linux) sends and receives a little below it, so packets
//! never wait in the router, where nobody can put them in order. Which app a packet belongs to is known by its port: the open
//! ports of each app are read from /proc every 2 seconds, like "ss -p" does. Nothing of the game itself is touched.
//! Cable or Wi-Fi is found out here: Wi-Fi gets its power saving switched off, a network card stops collecting packets before it
//! reports them.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CONF: &str = "/etc/floppaos/network";
const LINES: &str = "/var/lib/floppaos-gamenet/lines";
const RUN: &str = "/run/floppaos-gamenet";
const GAMEMODE: &str = "/run/floppaos-gamemode/status";
const IFB: &str = "floppagame0";
const PING: &str = "1.1.1.1";
/// Known apps: key, name on the page, how their programs are called
const KNOWN: [(&str, &str, &[&str]); 3] = [
    ("game", "Your game", &[]),
    ("voice", "Voice chat (Discord, TeamSpeak, Mumble)", &["discord", "vesktop", "webcord", "ts3client", "teamspeak", "mumble"]),
    ("stream", "Stream (Floppa Studio, OBS)", &["floppa-studio", "floppastudio", "obs"]),
];
/// Big downloads that can wait. Steam itself, not its games: they are programs of their own
const LOADERS: [&str; 9] = ["steam", "epicgameslauncher", "legendary", "heroic", "lutris", "flatpak", "pacman", "qbittorrent", "transmission"];

fn read(p: &str) -> Option<String> { fs::read_to_string(p).ok() }
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(cmd).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}
fn quoted(s: &str) -> String {
    let i: String = s.chars().filter(|c| !c.is_control()).flat_map(|c| if matches!(c, '"' | '\\') { vec!['\\', c] } else { vec![c] }).collect();
    format!("\"{i}\"")
}

// ---------------------------------------------------------------- the choices

#[derive(Clone, PartialEq, Debug)]
struct Conf { mode: String, order: Vec<String>, hold: bool }

/// An app's key: one of KNOWN or the name of a program
fn key_ok(k: &str) -> bool { !k.is_empty() && k.len() <= 40 && k.chars().all(|c| c.is_ascii_alphanumeric() || "-_.+".contains(c)) }

fn conf_from(t: &str) -> Conf {
    let mut c = Conf { mode: "both".into(), order: KNOWN.iter().map(|k| k.0.to_string()).collect(), hold: true };
    for (k, v) in t.lines().filter_map(|l| l.split_once(' ')) {
        match k {
            "mode" if ["both", "game", "own", "off"].contains(&v) => c.mode = v.into(),
            "order" => { let mut seen = HashSet::new(); c.order = v.split(',').filter(|a| key_ok(a) && seen.insert(a.to_string())).take(8).map(String::from).collect() }
            "hold" => c.hold = v != "off",
            _ => {}
        }
    }
    c
}
fn conf() -> Conf { conf_from(&read(CONF).unwrap_or_default()) }

/// The apps in their order and cake's class for each: 4 is the first in line (but only up to a quarter of the line, so nothing can
/// push everybody else away), 3 the next (up to half at once, more by its weight). Everybody else is in 1, see queues()
fn classes(c: &Conf) -> Vec<(String, u8)> {
    let of = |v: &[(&str, u8)]| v.iter().map(|(a, b)| (a.to_string(), *b)).collect();
    match c.mode.as_str() {
        "both" => of(&[("game", 4), ("voice", 4), ("stream", 3)]),
        "game" => of(&[("game", 4), ("voice", 4)]),
        "own" => c.order.iter().enumerate().map(|(i, a)| (a.clone(), if i == 0 { 4 } else { 3 })).collect(),
        _ => vec![],
    }
}

// ---------------------------------------------------------------- which port belongs to which app

struct Proc { pid: u32, parent: u32, names: Vec<String>, reaper: bool }

fn base(p: &str) -> String { p.rsplit(['/', '\\']).next().unwrap_or(p).trim_end_matches(" (deleted)").to_lowercase().trim_end_matches(".exe").to_string() }

fn processes() -> Vec<Proc> {
    let Ok(d) = fs::read_dir("/proc") else { return vec![] };
    d.flatten().filter_map(|e| {
        let pid: u32 = e.file_name().to_str()?.parse().ok()?;
        let stat = read(&format!("/proc/{pid}/stat"))?;
        let parent = stat[stat.rfind(')')? + 1..].split_whitespace().nth(1)?.parse().ok()?;
        if parent == 2 || pid == 2 { return None } // the kernel's own
        let cmd = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
        let args: Vec<String> = cmd.split(|b| *b == 0).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
        let first = args.first().map(String::as_str).unwrap_or("");
        let mut names = vec![base(read(&format!("/proc/{pid}/comm")).unwrap_or_default().trim()), base(first)];
        if let Ok(x) = fs::read_link(format!("/proc/{pid}/exe")) { names.push(base(&x.to_string_lossy())) }
        // programs that run inside another one: electron /usr/lib/vesktop/app.asar, python /usr/bin/legendary
        if names.iter().any(|n| n.starts_with("electron") || n.starts_with("python")) {
            if let Some(a) = args.iter().skip(1).find(|a| a.starts_with('/')) {
                names.extend(a.split('/').rev().take(2).map(base));
            }
        }
        let reaper = first.ends_with("reaper") && args.iter().any(|a| a == "SteamLaunch");
        Some(Proc { pid, parent, names, reaper })
    }).collect()
}

fn called(p: &Proc, app: &str) -> bool {
    match KNOWN.iter().find(|k| k.0 == app) {
        Some(k) => p.names.iter().any(|n| k.2.iter().any(|w| n == w || (w.len() > 3 && n.starts_with(w)))),
        None => p.names.iter().any(|n| *n == app.to_lowercase()),
    }
}

/// The game: everything below Steam's helper "reaper"
fn game_pids(all: &[Proc]) -> HashSet<u32> {
    let parent: HashMap<u32, u32> = all.iter().map(|p| (p.pid, p.parent)).collect();
    let tops: HashSet<u32> = all.iter().filter(|p| p.reaper).map(|p| p.pid).collect();
    all.iter().map(|p| p.pid).filter(|pid| {
        let mut at = *pid;
        for _ in 0..40 {
            if tops.contains(&at) { return true }
            match parent.get(&at) { Some(&up) if up > 1 => at = up, _ => return false }
        }
        false
    }).collect()
}

/// inode of a socket -> (udp, own port), for everything that talks to the internet
fn sockets() -> HashMap<u64, (bool, u16)> {
    let mut m = HashMap::new();
    for (f, udp) in [("udp", true), ("udp6", true), ("tcp", false), ("tcp6", false)] {
        for l in read(&format!("/proc/net/{f}")).unwrap_or_default().lines().skip(1) {
            let w: Vec<&str> = l.split_whitespace().collect();
            let (Some(local), Some(state), Some(inode)) = (w.get(1), w.get(3), w.get(9)) else { continue };
            if !udp && *state != "01" { continue } // only open connections
            if local.starts_with("0100007F") || local.starts_with("00000000000000000000000001000000") { continue }
            if let (Some(Ok(port)), Ok(i)) = (local.rsplit(':').next().map(|p| u16::from_str_radix(p, 16)), inode.parse()) { m.insert(i, (udp, port)); }
        }
    }
    m
}
fn ports(pids: &HashSet<u32>, socks: &HashMap<u64, (bool, u16)>) -> BTreeSet<(bool, u16)> {
    let mut out = BTreeSet::new();
    for pid in pids {
        let Ok(d) = fs::read_dir(format!("/proc/{pid}/fd")) else { continue };
        for e in d.flatten() {
            let Ok(l) = fs::read_link(e.path()) else { continue };
            let inode = l.to_str().and_then(|l| l.strip_prefix("socket:[")).and_then(|l| l.strip_suffix(']')).and_then(|l| l.parse().ok());
            if let Some(s) = inode.and_then(|i: u64| socks.get(&i)) { out.insert(*s); }
        }
    }
    out
}

/// (udp, port) -> class. 0: held back
type Plan = BTreeMap<(bool, u16), u8>;
fn plan(c: &Conf) -> Plan {
    let (all, socks) = (processes(), sockets());
    let game = game_pids(&all);
    let mut p = Plan::new();
    if c.hold {
        let load = all.iter().filter(|x| !game.contains(&x.pid) && x.names.iter().any(|n| LOADERS.contains(&n.as_str()))).map(|x| x.pid).collect();
        p.extend(ports(&load, &socks).into_iter().filter(|s| !s.0).map(|s| (s, 0)));
    }
    for (app, class) in classes(c).into_iter().rev() { // who stands higher wins
        let pids = if app == "game" { game.clone() } else { all.iter().filter(|x| !game.contains(&x.pid) && called(x, &app)).map(|x| x.pid).collect() };
        p.extend(ports(&pids, &socks).into_iter().map(|s| (s, class)));
    }
    p
}

// ---------------------------------------------------------------- the line

#[derive(Clone, PartialEq, Debug)]
struct Link { dev: String, wifi: bool, id: String }

/// The way to the internet: the default route with the lowest metric. id: this network (its router), so every place has its own speed
fn link() -> Option<Link> {
    let t = read("/proc/net/route")?;
    let best = t.lines().skip(1).map(|l| l.split_whitespace().collect::<Vec<_>>()).filter(|w| w.len() > 7 && w[1] == "00000000" && w[7] == "00000000").min_by_key(|w| w[6].parse::<u32>().unwrap_or(u32::MAX))?;
    let dev = best[0].to_string();
    let g = u32::from_str_radix(best[2], 16).ok()?.to_le_bytes();
    let ip = format!("{}.{}.{}.{}", g[0], g[1], g[2], g[3]);
    let mac = read("/proc/net/arp").unwrap_or_default().lines().map(|l| l.split_whitespace().collect::<Vec<_>>()).find(|w| w.len() > 5 && w[0] == ip && w[5] == dev).map(|w| w[3].to_string());
    let wifi = fs::exists(format!("/sys/class/net/{dev}/wireless")).unwrap_or(false) || fs::exists(format!("/sys/class/net/{dev}/phy80211")).unwrap_or(false);
    let id = format!("{}{}", if wifi { "w-" } else { "" }, mac.unwrap_or(ip));
    Some(Link { dev, wifi, id })
}

/// (down, up in kbit/s, when it was measured)
fn speed(id: &str) -> Option<(u64, u64, u64)> {
    read(LINES)?.lines().rev().find_map(|l| {
        let w: Vec<&str> = l.split(' ').collect();
        (w.len() == 4 && w[0] == id).then(|| Some((w[1].parse().ok()?, w[2].parse().ok()?, w[3].parse().ok()?))).flatten()
    })
}

fn bytes(dev: &str, up: bool) -> u64 { read(&format!("/sys/class/net/{dev}/statistics/{}_bytes", if up { "tx" } else { "rx" })).and_then(|t| t.trim().parse().ok()).unwrap_or(0) }

/// Fills the line for 9 seconds and counts what the network card moves after the first 3
fn fill(dev: &str, up: bool) -> u64 {
    let url = std::env::var("FLOPPAOS_GAMENET_TEST").unwrap_or("https://speed.cloudflare.com".into());
    let cmd = if up { format!("while :; do head -c 25000000 /dev/zero | curl -s -o /dev/null -m 12 -H 'Content-Type: application/octet-stream' --data-binary @- '{url}/__up' || sleep 0.3; done") }
        else { format!("while :; do curl -s -o /dev/null -m 12 '{url}/__down?bytes=100000000' || sleep 0.3; done") };
    let mut kids: Vec<Child> = (0..6).filter_map(|_| {
        use std::os::unix::process::CommandExt;
        Command::new("/bin/sh").args(["-c", &cmd]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn().ok()
    }).collect();
    sleep(Duration::from_secs(3));
    // the middle of several short looks: a short hole or a burst does not count
    let mut looks = vec![];
    for _ in 0..12 {
        let (b, t) = (bytes(dev, up), Instant::now());
        sleep(Duration::from_millis(500));
        looks.push(((bytes(dev, up) - b) as f64 * 8.0 / 1000.0 / t.elapsed().as_secs_f64()) as u64);
    }
    for k in &mut kids {
        let _ = Command::new("/bin/kill").args(["-KILL", "--", &format!("-{}", k.id())]).stderr(Stdio::null()).status();
        let _ = k.wait();
    }
    looks.sort_unstable();
    looks[looks.len() / 2]
}

fn measure(say: bool) -> Result<(), String> {
    let l = link().ok_or("No internet connection was found.")?;
    if game().is_some() { return Err("Close the game first, then test the line.".into()) }
    let tell = |p: u32, t: &str| if say { println!("{p:3}% {t}"); let _ = std::io::stdout().flush(); };
    tell(5, "Measuring the download");
    let down = fill(&l.dev, false);
    sleep(Duration::from_secs(1));
    tell(55, "Measuring the upload");
    let up = fill(&l.dev, true);
    if down < 500 || up < 200 { return Err("The speed test did not answer. Try again in a moment.".into()) }
    let old = read(LINES).unwrap_or_default();
    let mut keep: Vec<&str> = old.lines().filter(|x| x.split(' ').next() != Some(&l.id)).collect();
    let line = format!("{} {down} {up} {}", l.id, now());
    keep.push(&line);
    let from = keep.len().saturating_sub(20);
    fs::create_dir_all("/var/lib/floppaos-gamenet").and_then(|_| fs::write(LINES, keep[from..].join("\n") + "\n")).map_err(|e| e.to_string())?;
    tell(100, "Done");
    Ok(())
}

// ---------------------------------------------------------------- tc

/// Everything for the two queues. Download only up to 500 Mbit/s: above that the queue costs more processor than it brings
fn queues(dev: &str, down: u64, up: u64) -> Vec<String> {
    let mut v = vec![format!("qdisc replace dev {dev} root handle 8f00: cake bandwidth {}kbit diffserv4 dual-srchost ack-filter", up * 92 / 100), format!("qdisc add dev {dev} clsact")];
    // everybody who is not in the list: class 1. It may use whatever is left, also the whole line, but weighs least when it is full.
    // (In class 2 it weighs twice as much as the stream: on a line with 10 Mbit/s up the stream got half of what it needs)
    // Games and voice talk over UDP: a connection so new that nobody knows its app yet must not wait, so it is in class 2. Port 443
    // is the web, uploads too. The ping that measures goes first, like the game it stands for
    for (p, icmp, n) in [("ip", "icmp", 890), ("ipv6", "icmpv6", 895)] {
        for (i, (what, class)) in [(format!("flower ip_proto {icmp}"), 4), ("flower ip_proto udp dst_port 443".into(), 1), ("flower ip_proto udp".into(), 2), ("matchall".into(), 1)].into_iter().enumerate() {
            v.push(format!("filter add dev {dev} egress protocol {p} pref {} {what} action skbedit priority 8f00:{class}", n + i));
        }
    }
    if down <= 500_000 {
        v.push(format!("qdisc replace dev {IFB} root handle 8f01: cake bandwidth {}kbit diffserv4 dual-dsthost ingress", down * 90 / 100));
        for (p, n) in [("ip", 900), ("ipv6", 901)] { v.push(format!("filter add dev {dev} ingress protocol {p} pref {n} matchall action skbedit priority 8f01:1 pipe action mirred egress redirect dev {IFB}")) }
    }
    v
}

/// The filters for the ports, one pref per port and direction, so single ones can come and go
fn filter(dev: &str, udp: bool, port: u16, class: u8, slot: usize, down: bool) -> Vec<String> {
    let proto = if udp { "udp" } else { "tcp" };
    let mut v = vec![];
    for (six, p) in [("ip", 0), ("ipv6", 1)] {
        let pref = 10 + slot * 2 + p;
        // all that wait share one narrow way (one number per direction): 2 Mbit/s keep them signed in
        let held = |n: u8| if class == 0 { format!("action police rate 2mbit burst 64k conform-exceed drop/pipe index {n} ") } else { String::new() };
        let (out, into, class) = (held(101), held(102), class.max(1));
        v.push(format!("filter replace dev {dev} egress protocol {six} pref {pref} flower ip_proto {proto} src_port {port} {out}action skbedit priority 8f00:{class}"));
        let to = if down { format!(" pipe action mirred egress redirect dev {IFB}") } else { String::new() };
        v.push(format!("filter replace dev {dev} ingress protocol {six} pref {pref} flower ip_proto {proto} dst_port {port} {into}action skbedit priority 8f01:{class}{to}"));
    }
    v
}

fn tc(lines: &[String]) -> bool {
    if lines.is_empty() { return true }
    let Ok(mut c) = Command::new("tc").args(["-force", "-batch", "-"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn() else { return false };
    if let Some(mut i) = c.stdin.take() { let _ = i.write_all((lines.join("\n") + "\n").as_bytes()); }
    match c.wait_with_output() {
        Ok(o) if o.status.success() => true,
        Ok(o) => { eprint!("tc: {}", String::from_utf8_lossy(&o.stderr).lines().take(6).map(|l| format!("{l}\n")).collect::<String>()); false }
        Err(_) => false,
    }
}

// ---------------------------------------------------------------- on and off

/// What has to be put back, one shell-free command per line: program<tab>argument<tab>...
fn undo_later(words: &[&str]) {
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(format!("{RUN}/undo")) { let _ = f.write_all((words.join("\t") + "\n").as_bytes()); }
}
fn restore() {
    let t = read(&format!("{RUN}/undo")).unwrap_or_default();
    for l in t.lines().rev() {
        let w: Vec<&str> = l.split('\t').collect();
        if let Some((cmd, args)) = w.split_first() && ["tc", "ip", "iw", "ethtool"].contains(cmd) { run(cmd, args); }
    }
    let _ = fs::remove_file(format!("{RUN}/undo"));
    let _ = fs::remove_file(format!("{RUN}/status"));
}

struct Active { link: Link, down: bool, shaped: bool, plan: Plan, slots: HashMap<(bool, u16), usize>, ps: Option<bool>, card: Option<u32> }

fn start(l: &Link) -> Active {
    let mut a = Active { link: l.clone(), down: false, shaped: false, plan: Plan::new(), slots: HashMap::new(), ps: None, card: None };
    if let Some((down, up, _)) = speed(&l.id) {
        a.down = down <= 500_000;
        undo_later(&["tc", "qdisc", "del", "dev", &l.dev, "root"]); // the kernel puts its normal queue back by itself
        undo_later(&["tc", "qdisc", "del", "dev", &l.dev, "clsact"]);
        if a.down {
            undo_later(&["ip", "link", "del", IFB]);
            run("ip", &["link", "add", IFB, "type", "ifb"]);
            run("ip", &["link", "set", IFB, "up"]);
        }
        a.shaped = tc(&queues(&l.dev, down, up));
    }
    if l.wifi {
        if run("iw", &["dev", &l.dev, "get", "power_save"]).is_some_and(|t| t.trim_end().ends_with("on")) {
            undo_later(&["iw", "dev", &l.dev, "set", "power_save", "on"]);
            a.ps = Some(run("iw", &["dev", &l.dev, "set", "power_save", "off"]).is_some());
        }
    // (Intel's e1000e goes offline for two seconds when this is changed)
    } else if !fs::read_link(format!("/sys/class/net/{}/device/driver", l.dev)).is_ok_and(|d| d.ends_with("e1000e")) && let Some(t) = run("ethtool", &["-c", &l.dev]) {
        let of = |k: &str| t.lines().find_map(|x| x.strip_prefix(k)).and_then(|v| v.trim().parse::<u32>().ok());
        if let Some(n) = of("rx-usecs:").filter(|n| *n > 3) {
            undo_later(&["ethtool", "-C", &l.dev, "rx-usecs", &n.to_string()]);
            if run("ethtool", &["-C", &l.dev, "rx-usecs", "0"]).is_some() { a.card = Some(n) }
        }
    }
    a
}

fn follow(a: &mut Active, new: Plan) {
    if !a.shaped || new == a.plan { return }
    let mut out = vec![];
    for (s, _) in a.plan.iter().filter(|(s, _)| !new.contains_key(s)) {
        if let Some(slot) = a.slots.remove(s) {
            for p in [10 + slot * 2, 11 + slot * 2] { for d in ["egress", "ingress"] { out.push(format!("filter del dev {} {d} pref {p}", a.link.dev)) } }
        }
    }
    for (s, class) in new.iter().take(300) {
        if a.plan.get(s) == Some(class) && a.slots.contains_key(s) { continue }
        let used: HashSet<usize> = a.slots.values().copied().collect();
        let slot = a.slots.get(s).copied().unwrap_or_else(|| (0..).find(|i| !used.contains(i)).unwrap_or(0));
        if a.slots.insert(*s, slot).is_some() {
            for p in [10 + slot * 2, 11 + slot * 2] { for d in ["egress", "ingress"] { out.push(format!("filter del dev {} {d} pref {p}", a.link.dev)) } }
        }
        out.extend(filter(&a.link.dev, s.0, s.1, *class, slot, a.down));
    }
    tc(&out);
    a.plan = new;
}

/// The game's name, from Game Mode
fn game() -> Option<String> {
    let t = read(GAMEMODE)?;
    let rest = &t[t.find("\"game\":\"")? + 8..];
    Some(rest[..rest.find("\",\"")?].replace("\\\"", "\"").replace("\\\\", "\\"))
}

// ---------------------------------------------------------------- what it is like

#[derive(Default)]
struct Pings { all: Vec<f32>, sent: u32 }
impl Pings {
    fn text(&self) -> String {
        if self.all.len() < 5 { return "null".into() }
        let mut s = self.all.clone();
        s.sort_by(f32::total_cmp);
        let lost = 100.0 * (1.0 - self.all.len() as f32 / self.sent.max(self.all.len() as u32) as f32);
        let recent = &self.all[self.all.len().saturating_sub(5)..];
        format!("{{\"now\":{:.0},\"usual\":{:.0},\"high\":{:.0},\"lost\":{lost:.1}}}", recent.iter().sum::<f32>() / recent.len() as f32, s[s.len() / 2], s[(s.len() * 99 / 100).min(s.len() - 1)])
    }
}
/// One small ping a second for as long as the game runs
fn pinging() -> (Option<Child>, Arc<Mutex<Pings>>) {
    let p = Arc::new(Mutex::new(Pings::default()));
    let to = std::env::var("FLOPPAOS_GAMENET_PING").unwrap_or(PING.into());
    let mut c = Command::new("ping").args(["-n", "-i", "1", &to]).env("LC_ALL", "C").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok();
    if let Some(o) = c.as_mut().and_then(|c| c.stdout.take()) {
        let p = p.clone();
        std::thread::spawn(move || for l in BufReader::new(o).lines().map_while(Result::ok) {
            let word = |k: &str| l.split_whitespace().find_map(|w| w.strip_prefix(k)).map(String::from);
            if let (Some(seq), Some(ms), Ok(mut p)) = (word("icmp_seq=").and_then(|s| s.parse().ok()), word("time=").and_then(|s| s.parse().ok()), p.lock()) {
                p.sent = p.sent.max(seq);
                p.all.push(ms);
            }
        });
    }
    (c, p)
}

/// bytes sent so far in cake's four classes: rest that waits, everybody, second, first
fn tins(dev: &str) -> [u64; 4] {
    let t = run("tc", &["-s", "-j", "qdisc", "show", "dev", dev, "root"]).unwrap_or_default();
    let mut v = t.split("\"tins\":").nth(1).unwrap_or("").split("\"sent_bytes\":").skip(1).filter_map(|x| x.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok());
    [(); 4].map(|_| v.next().unwrap_or(0))
}

fn daemon() {
    let _ = fs::create_dir_all(RUN);
    restore();
    let mut quiet = Instant::now();
    let mut tried = false;
    loop {
        let c = conf();
        if c.mode == "off" { sleep(Duration::from_secs(5)); continue }
        if let (Some(name), Some(l)) = (game(), link()) {
            let mut a = start(&l);
            println!("on: {name}, {} ({}), line {:?}, queue {}, power saving {:?}, card {:?}", l.dev, if l.wifi { "Wi-Fi" } else { "cable" }, speed(&l.id), a.shaped, a.ps, a.card);
            let (mut ping, seen) = pinging();
            let (mut before, mut at) = ([tins(&l.dev), tins(IFB)], Instant::now());
            while game().is_some() {
                let fresh = conf();
                if fresh != c && fresh.mode == "off" || link().is_some_and(|x| x != a.link) { break } // another network: start anew
                follow(&mut a, plan(&fresh));
                sleep(Duration::from_secs(2));
                let next = [tins(&l.dev), tins(IFB)];
                let s = at.elapsed().as_secs_f64();
                let rate = |d: usize| (0..4).map(|i| format!("{:.1}", next[d][i].saturating_sub(before[d][i]) as f64 * 8.0 / 1e6 / s)).collect::<Vec<_>>().join(",");
                let t = format!("{{\"game\":{},\"shaped\":{},\"wifi_awake\":{},\"card\":{},\"held\":{},\"up\":[{}],\"down\":[{}],\"ping\":{}}}\n", quoted(&name), a.shaped, a.ps.map_or("null".into(), |b| b.to_string()),
                    a.card.map_or("null".into(), |n| n.to_string()), a.plan.values().filter(|v| **v == 0).count(), rate(0), rate(1), seen.lock().map_or("null".into(), |p| p.text()));
                let _ = fs::write(format!("{RUN}/status.new"), t).and_then(|_| fs::rename(format!("{RUN}/status.new"), format!("{RUN}/status")));
                (before, at) = (next, Instant::now());
            }
            if let Some(p) = ping.as_mut() { let _ = p.kill(); let _ = p.wait(); }
            let last = seen.lock().map_or("null".into(), |p| p.text());
            if last != "null" { let _ = fs::write("/var/lib/floppaos-gamenet/last", format!("{{\"game\":{},\"ping\":{last}}}\n", quoted(&name))); }
            restore();
            println!("off: {name}, ping {last}");
            quiet = Instant::now();
        } else if !tried && quiet.elapsed() > Duration::from_secs(180) && game().is_none() {
            // The first time in a network (and once a month): measure it while nobody plays. Not where every megabyte costs money
            tried = true;
            if let Some(l) = link() && speed(&l.id).is_none_or(|s| s.2 + 30 * 86400 < now()) && !l.dev.starts_with("ww") && !l.dev.starts_with("usb")
                && run("nmcli", &["-g", "GENERAL.METERED", "device", "show", &l.dev]).is_some_and(|t| t.starts_with("no"))
            {
                // somebody uses the line right now? Then the result would be too low: try again later
                let b = bytes(&l.dev, true) + bytes(&l.dev, false);
                sleep(Duration::from_secs(10));
                if bytes(&l.dev, true) + bytes(&l.dev, false) - b > 2_500_000 { (tried, quiet) = (false, Instant::now()) } else { println!("line test: {:?}", measure(false)) }
            }
        }
        sleep(Duration::from_secs(3));
    }
}

// ---------------------------------------------------------------- the page

fn facts() -> String {
    let c = conf();
    let l = link();
    let line = l.as_ref().and_then(|l| speed(&l.id)).map_or("null".into(), |(d, u, t)| format!("{{\"down\":{},\"up\":{},\"when\":{t}}}", (d + 500) / 1000, (u + 500) / 1000));
    // programs that could be added: what runs now as this user and talks to the internet
    let (all, socks) = (processes(), sockets());
    let game = game_pids(&all);
    let hide = |n: &str| n.is_empty() || !key_ok(n) || ["systemd", "kwin_wayland", "plasmashell", "steamwebhelper", "ping", "curl", "bash", "sh", "kdeconnectd", "ssh"].contains(&n);
    let apps: BTreeSet<String> = all.iter().filter(|p| !game.contains(&p.pid) && !KNOWN.iter().any(|k| called(p, k.0)) && !ports(&HashSet::from([p.pid]), &socks).is_empty())
        .filter_map(|p| p.names.last().or(p.names.first()).cloned()).filter(|n| !hide(n)).collect();
    let row = |a: &str| format!("[{},{}]", quoted(a), quoted(KNOWN.iter().find(|k| k.0 == a).map_or(a, |k| k.1)));
    let list = |v: Vec<String>| format!("[{}]", v.iter().map(|a| row(a)).collect::<Vec<_>>().join(","));
    let wifi = l.as_ref().filter(|l| l.wifi).and_then(|l| run("iw", &["dev", &l.dev, "link"])).and_then(|t| t.lines().find_map(|x| x.trim().strip_prefix("signal: ").and_then(|v| v.split(' ').next()?.parse::<i32>().ok())));
    let json = |p: &str| read(p).map(|t| t.trim().to_string()).filter(|t| t.starts_with('{') && t.ends_with('}')).unwrap_or("null".into());
    format!("{{\"mode\":{},\"order\":{},\"known\":{},\"apps\":{},\"hold\":{},\"online\":{},\"wifi\":{},\"signal\":{},\"line\":{line},\"live\":{},\"last\":{}}}",
        quoted(&c.mode), list(c.order.clone()), list(KNOWN.iter().map(|k| k.0.to_string()).collect()), list(apps.into_iter().collect()), c.hold, l.is_some(), l.as_ref().is_some_and(|l| l.wifi),
        wifi.map_or("null".into(), |n| n.to_string()), json(&format!("{RUN}/status")), json("/var/lib/floppaos-gamenet/last"))
}

fn set(what: &str, v: &str) -> Result<(), String> {
    let mut c = conf();
    match (what, v) {
        ("--mode", "both" | "game" | "own" | "off") => c.mode = v.into(),
        ("--hold", "on" | "off") => c.hold = v == "on",
        ("--order", _) if v.split(',').all(key_ok) && v.split(',').count() <= 8 => { c.order = v.split(',').map(String::from).collect(); c.mode = "own".into() }
        _ => return Err("That is not one of the choices.".into()),
    }
    let t = format!("mode {}\norder {}\nhold {}\n", c.mode, c.order.join(","), if c.hold { "on" } else { "off" });
    fs::create_dir_all("/etc/floppaos").and_then(|_| fs::write(CONF, t)).map_err(|e| e.to_string())
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let w: Vec<&str> = a.iter().map(String::as_str).collect();
    let root = fs::metadata("/proc/self").is_ok_and(|m| { use std::os::unix::fs::MetadataExt; m.uid() == 0 });
    let done = match w[..] {
        ["daemon"] => { daemon(); Ok(()) }
        ["restore"] => { restore(); Ok(()) }
        ["--facts"] => { println!("{}", facts()); Ok(()) }
        ["--mode" | "--order" | "--hold", _] | ["--test"] if !root => Err("Use: pkexec /usr/lib/floppaos/gamemode net ...".into()),
        ["--test"] => measure(true),
        [k, v] => set(k, v),
        _ => Err("gamenet daemon | restore | --facts | --mode | --order | --hold | --test".into()),
    };
    if let Err(e) = done { println!("error: {e}"); std::process::exit(1) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn choices() {
        let c = conf_from("mode own\norder spotify,game,spotify,b d,stream\nhold off\n");
        assert_eq!((c.mode.as_str(), c.hold, c.order.join(" ").as_str()), ("own", false, "spotify game stream"));
        assert_eq!(classes(&c), [("spotify".to_string(), 4), ("game".to_string(), 3), ("stream".to_string(), 3)]);
        let d = conf_from("mode nonsense\n");
        assert_eq!(d.mode, "both");
        assert_eq!(classes(&d)[2], ("stream".to_string(), 3));
        assert!(classes(&conf_from("mode off")).is_empty());
    }
    #[test]
    fn finds_the_game_but_not_steam() {
        let p = |pid, parent, n: &str, reaper| Proc { pid, parent, names: vec![n.into()], reaper };
        let all = [p(10, 1, "steam", false), p(11, 10, "reaper", true), p(12, 11, "python3", false), p(13, 12, "discovery", false), p(20, 1, "discord", false), p(21, 1, "obsidian", false)];
        assert_eq!(game_pids(&all), HashSet::from([11, 12, 13]));
        assert!(called(&all[4], "voice") && !called(&all[5], "stream") && called(&all[5], "Obsidian"));
    }
    #[test]
    fn names() { assert_eq!((base("/opt/Discord/Discord"), base("Z:\\x\\EpicGamesLauncher.exe"), base("/usr/bin/x (deleted)")), ("discord".into(), "epicgameslauncher".into(), "x".into())) }
    #[test]
    fn ping_numbers() {
        let p = Pings { all: (0..100).map(|i| if i == 99 { 90.0 } else { 20.0 }).collect(), sent: 125 };
        assert_eq!(p.text(), "{\"now\":34,\"usual\":20,\"high\":90,\"lost\":20.0}");
    }
}
