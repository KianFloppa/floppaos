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
//! ports of each app are read from /proc every 2 seconds, like "ss -p" does, but only what may have changed. Nothing of the game itself is touched.
//! Cable or Wi-Fi is found out here: Wi-Fi gets its power saving switched off, a network card stops collecting packets before it
//! reports them, and neither may fall asleep between two packets. The game's packets are marked, so they also go first in the air.
//! A line is not equally fast all day. While something fills it and the ping rises, the queue moves below what really gets through,
//! and carefully up again later (Side).
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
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
const LOADERS: [&str; 17] = ["steam", "epicgameslauncher", "legendary", "heroic", "lutris", "flatpak", "pacman", "qbittorrent", "transmission",
    "curl", "wget", "aria2c", "yt-dlp", "rclone", "syncthing", "packagekitd", "plasma-discover"];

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

/// Who a process is. Shared: the same one is looked at every 2 seconds for hours
struct Who { names: Vec<String>, reaper: bool }
struct Proc { pid: u32, parent: u32, who: Arc<Who> }

/// What is known already about a process. A program that turns into another one (a script that starts the real app) gets another name,
/// so it is looked at anew
struct Seen { born: u64, name: String, who: Arc<Who>, parent: u32, looks: u8 }
/// New ones are looked at every time, four times. After that a process hardly changes: every fourth time is enough, for the kernel's own
/// every 16th. The numbers of ended ones are not used again for hours
#[derive(Default)]
struct Known { all: HashMap<u32, Seen>, round: u32 }

fn base(p: &str) -> String { p.rsplit(['/', '\\']).next().unwrap_or(p).trim_end_matches(" (deleted)").to_lowercase().trim_end_matches(".exe").to_string() }

/// (name, parent, start) from /proc/N/stat. The name is in brackets and may hold anything, brackets too
fn stat(t: &str) -> Option<(&str, u32, u64)> {
    let (open, close) = (t.find('(')?, t.rfind(')')?);
    let mut w = t.get(close + 1..)?.split_ascii_whitespace();
    Some((t.get(open + 1..close)?, w.nth(1)?.parse().ok()?, w.nth(17)?.parse().ok()?))
}

fn who(pid: u32, comm: &str) -> Who {
    let cmd = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    let args: Vec<_> = cmd.split(|b| *b == 0).map(String::from_utf8_lossy).collect();
    let first = args.first().map_or("", |a| a.as_ref());
    let mut names = vec![base(comm), base(first)];
    if let Ok(x) = fs::read_link(format!("/proc/{pid}/exe")) { names.push(base(&x.to_string_lossy())) }
    // programs that run inside another one: electron /usr/lib/vesktop/app.asar, python /usr/bin/legendary
    if names.iter().any(|n| n.starts_with("electron") || n.starts_with("python"))
        && let Some(a) = args.iter().skip(1).find(|a| a.starts_with('/'))
    {
        names.extend(a.split('/').rev().take(2).map(base));
    }
    Who { reaper: first.ends_with("reaper") && args.iter().any(|a| a == "SteamLaunch"), names }
}

impl Known {
    fn look(&mut self) -> Vec<Proc> {
        let Ok(d) = fs::read_dir("/proc") else { return vec![] };
        let mut old = std::mem::take(&mut self.all);
        self.round = self.round.wrapping_add(1);
        for pid in d.flatten().filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok()) {
            let before = old.remove(&pid);
            let every = if before.as_ref().is_some_and(|k| k.parent == 2) { 16 } else { 4 };
            match before {
                Some(k) if k.looks >= 4 && (pid.wrapping_add(self.round)) % every != 0 => { self.all.insert(pid, k); }
                k => self.read(pid, k),
            }
        }
        // whose parent has ended has another one now
        let moved: Vec<u32> = self.all.iter().filter(|(_, k)| k.parent > 2 && !self.all.contains_key(&k.parent)).map(|x| *x.0).collect();
        for pid in moved { let k = self.all.remove(&pid); self.read(pid, k); }
        self.all.iter().filter(|(p, k)| k.parent != 2 && **p != 2).map(|(pid, k)| Proc { pid: *pid, parent: k.parent, who: k.who.clone() }).collect()
    }
    fn read(&mut self, pid: u32, before: Option<Seen>) {
        // one read is enough: the kernel writes this file in one piece
        let mut b = [0u8; 1024];
        let Some(n) = fs::File::open(format!("/proc/{pid}/stat")).ok().and_then(|mut f| f.read(&mut b).ok()) else { return };
        let t = String::from_utf8_lossy(&b[..n]);
        let Some((comm, parent, born)) = stat(&t) else { return };
        let same = before.filter(|k| k.born == born && k.name == comm);
        let looks = same.as_ref().map_or(0, |k| k.looks).saturating_add(1);
        let who = same.map(|k| k.who).unwrap_or_else(|| Arc::new(if parent == 2 || pid == 2 { Who { names: vec![], reaper: false } } else { who(pid, comm) }));
        self.all.insert(pid, Seen { born, name: comm.into(), who, parent, looks });
    }
}

fn called(p: &Proc, app: &str) -> bool {
    match KNOWN.iter().find(|k| k.0 == app) {
        Some(k) => p.who.names.iter().any(|n| k.2.iter().any(|w| n == w || (w.len() > 3 && n.starts_with(w)))),
        None => p.who.names.iter().any(|n| *n == app.to_lowercase()),
    }
}

/// The game: everything below Steam's helper "reaper"
fn game_pids(all: &[Proc]) -> HashSet<u32> {
    let parent: HashMap<u32, u32> = all.iter().map(|p| (p.pid, p.parent)).collect();
    let tops: HashSet<u32> = all.iter().filter(|p| p.who.reaper).map(|p| p.pid).collect();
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
type Socks = HashMap<u64, (bool, u16)>;
const UDP: [(&str, bool); 2] = [("udp", true), ("udp6", true)];
const TCP: [(&str, bool); 2] = [("tcp", false), ("tcp6", false)];
fn sockets(files: &[(&str, bool)]) -> Socks {
    let mut m = HashMap::new();
    for &(f, udp) in files {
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
/// The sockets a process has open, by their inodes
fn open_sockets(pid: u32) -> Vec<u64> {
    fs::read_dir(format!("/proc/{pid}/fd")).into_iter().flatten().flatten().filter_map(|e| fs::read_link(e.path()).ok()?.to_str()?.strip_prefix("socket:[")?.strip_suffix(']')?.parse().ok()).collect()
}

/// Which process has which socket. To know it, every open file of a process has to be looked at, and a game has hundreds. So that is only
/// done when there is a socket that was not there before (and once more after it), when an app started or ended, and every half minute
#[derive(Default)]
struct Sockets { round: u32, tcp: Socks, all: Socks, of: HashMap<u32, Vec<u64>>, again: bool }
impl Sockets {
    fn look(&mut self, pids: &HashSet<u32>) {
        // the kernel goes through a table of some megabytes for TCP, however few connections there are: every second time
        if self.round < 2 || self.round % 2 == 0 { self.tcp = sockets(&TCP) }
        let mut now = sockets(&UDP);
        now.extend(self.tcp.iter().map(|(i, s)| (*i, *s)));
        let fresh = now.keys().any(|i| !self.all.contains_key(i));
        let others = pids.len() != self.of.len() || pids.iter().any(|p| !self.of.contains_key(p));
        if fresh || others || self.again || self.round % 15 == 0 { self.of = pids.iter().map(|p| (*p, open_sockets(*p))).collect() }
        (self.again, self.all, self.round) = (fresh || others, now, self.round.wrapping_add(1));
    }
    fn ports(&self, pids: &HashSet<u32>) -> BTreeSet<(bool, u16)> { pids.iter().filter_map(|p| self.of.get(p)).flatten().filter_map(|i| self.all.get(i)).copied().collect() }
}

/// (udp, port) -> class. 0: held back
type Plan = BTreeMap<(bool, u16), u8>;
fn plan(c: &Conf, known: &mut Known, socks: &mut Sockets) -> Plan {
    let all = known.look();
    let game = game_pids(&all);
    let of = |is: &dyn Fn(&Proc) -> bool| all.iter().filter(|x| !game.contains(&x.pid) && is(x)).map(|x| x.pid).collect::<HashSet<u32>>();
    let load = if c.hold { of(&|x| x.who.names.iter().any(|n| LOADERS.contains(&n.as_str()))) } else { HashSet::new() };
    let apps: Vec<_> = classes(c).into_iter().map(|(app, class)| (if app == "game" { game.clone() } else { of(&|x| called(x, &app)) }, class)).collect();
    socks.look(&apps.iter().flat_map(|a| &a.0).chain(&load).copied().collect());
    let mut p: Plan = socks.ports(&load).into_iter().filter(|s| !s.0).map(|s| (s, 0)).collect();
    // who stands higher wins
    for (pids, class) in apps.iter().rev() { p.extend(socks.ports(pids).into_iter().map(|s| (s, *class))) }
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
    let wifi = wifi || std::env::var_os("FLOPPAOS_GAMENET_WIFI").is_some(); // the lab's cable as Wi-Fi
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

/// A game showed that the line is clearly faster than measured: the next game starts with that. The day of the measurement stays
fn learned(id: &str, down: u64, up: u64) {
    let Some((d, u, when)) = speed(id) else { return };
    let (down, up) = (if down > d * 105 / 100 { down } else { d }, if up > u * 105 / 100 { up } else { u });
    if (down, up) == (d, u) { return }
    println!("faster than measured: {down} down, {up} up");
    let old = read(LINES).unwrap_or_default();
    let keep: Vec<String> = old.lines().filter(|l| l.split(' ').next() != Some(id)).map(String::from).chain([format!("{id} {down} {up} {when}")]).collect();
    let _ = fs::write(LINES, keep.join("\n") + "\n");
}

/// The good ping of each network, one line each: id, ms
const BEST: &str = "/var/lib/floppaos-gamenet/best";
fn best(id: &str) -> Option<f32> { read(BEST)?.lines().find_map(|l| l.strip_prefix(id)?.trim().parse().ok()) }
fn keep_best(id: &str, ms: f32) {
    let old = read(BEST).unwrap_or_default();
    // better counts at once, worse only bit by bit: it may just have been a bad evening
    let ms = best(id).map_or(ms, |b| if ms < b { ms } else { (b * 3.0 + ms) / 4.0 });
    let mut keep: Vec<String> = old.lines().filter(|l| l.split(' ').next() != Some(id)).map(String::from).collect();
    keep.push(format!("{id} {ms:.0}"));
    let _ = fs::write(BEST, keep[keep.len().saturating_sub(20)..].join("\n") + "\n");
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
fn filter(l: &Link, udp: bool, port: u16, class: u8, slot: usize, down: bool) -> Vec<String> {
    let dev = &l.dev;
    let proto = if udp { "udp" } else { "tcp" };
    let mut v = vec![];
    for (six, p) in [("ip", 0), ("ipv6", 1)] {
        let pref = 10 + slot * 2 + p;
        // all that wait share one narrow way (one number per direction): 2 Mbit/s keep them signed in
        let held = |n: u8| if class == 0 { format!("action police rate 2mbit burst 64k conform-exceed drop/pipe index {n} ") } else { String::new() };
        let (out, into, class) = (held(101), held(102), class.max(1));
        // Wi-Fi: who is marked "at once" (EF) may send sooner than all others around, also those of the neighbours
        let air = match (l.wifi && class == 4, six) {
            (true, "ip") => " pipe action pedit ex munge ip tos set 0xb8 retain 0xfc pipe action csum ip4h",
            (true, _) => " pipe action pedit ex munge ip6 traffic_class set 0xb8 retain 0xfc",
            _ => "",
        };
        v.push(format!("filter replace dev {dev} egress protocol {six} pref {pref} flower ip_proto {proto} src_port {port} {out}action skbedit priority 8f00:{class}{air}"));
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
        if let ["write", p, v] = w[..] && p.starts_with("/sys/class/net/") { let _ = fs::write(p, v); }
        else if let Some((cmd, args)) = w.split_first() && ["tc", "ip", "iw", "ethtool"].contains(cmd) { run(cmd, args); }
    }
    let _ = fs::remove_file(format!("{RUN}/undo"));
    let _ = fs::remove_file(format!("{RUN}/status"));
}

/// One direction of the line, in kbit/s: what the queue is set to when all is well and right now.
/// low: never below this. explore: may find out that the line is faster than measured (Wi-Fi is never twice the same).
/// from, hurt: the speed and the late ping before it went down. deaf: so many seconds the ping is known to have another reason.
/// probe: so many seconds it is being tried whether the old speed works again. real: so many seconds it is known that it doesn't
#[derive(Default, Debug)]
struct Side { full: u64, now: u64, roof: u64, calm: u32, rest: u8, tired: u8, low: u64, explore: bool, judge: bool, from: u64, hurt: f32, cuts: u8, deaf: u32, wait: u32, probe: u32, real: u32 }
impl Side {
    fn new(full: u64) -> Side { Side { full, now: full, roof: full, low: full / 4, ..Side::default() } }
    /// Downloads: 12 Mbit/s always stay (a Full HD video next to the game), as far as the line has them. What comes in is counted behind
    /// the router, so two steps down are enough to know whether speed is the reason at all
    fn down(full: u64) -> Side { Side { low: (full / 4).max(full.min(12_000)), judge: true, ..Side::new(full) } }
    /// Once a second: what went through and by how many ms the ping is above the best this line can do. Some(new speed) to set
    fn step(&mut self, load: u64, late: f32) -> Option<u64> {
        if self.full == 0 { return None }
        self.calm += 1;
        (self.deaf, self.probe, self.real) = (self.deaf.saturating_sub(1), self.probe.saturating_sub(1), self.real.saturating_sub(1));
        if self.rest > 0 { self.rest -= 1; return None } // the router first has to get rid of what waits there already
        let old = self.now;
        // a lot of traffic, or a fair amount together with a ping that only a full router explains
        let full = load >= self.now * 7 / 10 || late > 60.0 && load >= self.now * 45 / 100;
        self.tired = if late > 15.0 { self.tired.saturating_add(1) } else { 0 };
        // a late ping while hardly anybody uses the line has another reason: less speed would not help. In between, only when it lasts
        if late > 15.0 && self.deaf == 0 && (full || self.tired >= 3 && load > self.full / 4) {
            if self.judge && self.cuts >= 2 && late > self.hurt * 0.6 {
                // slower twice and the ping is as late as before: it is the Wi-Fi itself or somebody else. Full speed again, and longer
                // each time before it is tried once more
                self.wait = (self.wait * 2).clamp(60, 600);
                (self.now, self.roof, self.cuts, self.tired, self.deaf) = (self.from.max(self.now), self.full, 0, 0, self.wait);
                return (self.now != old).then_some(self.now);
            }
            // the old speed was tried again and it was too much again: then it really is the line, not a jump of the Wi-Fi
            if self.probe > 0 && full { (self.real, self.probe) = (120, 0) }
            if self.cuts == 0 { (self.from, self.hurt) = (old, late) }
            self.cuts = self.cuts.saturating_add(1);
            self.now = (if full { load.min(old) } else { old } * 85 / 100).max(self.low).min(old);
            self.tired = 0;
            (self.roof, self.calm, self.rest) = (self.now * 107 / 100, 0, 3);
        } else if late < 6.0 || self.deaf > 0 {
            if self.judge && self.cuts > 0 && self.real == 0 && self.calm >= 5 && late < 6.0 {
                (self.now, self.roof, self.cuts, self.probe) = (self.from.max(self.now), self.full, 0, 10);
                return (self.now != old).then_some(self.now);
            }
            if self.calm > 8 { self.cuts = 0 }
            if full && self.calm % 4 == 0 && late < 6.0 {
                // soon back to just below the speed that was too much, above it only after two quiet minutes
                let known = self.roof < self.full && self.calm < 120;
                self.now = (self.now * 103 / 100 + 1).min(if known { self.roof } else { self.full }).max(self.now);
                if self.explore && !known && old >= self.full && self.calm >= 12 { (self.now, self.full, self.roof) = (old * 108 / 100, old * 108 / 100, old * 108 / 100) }
            } else if !full && self.calm >= 30 && self.calm % 4 == 0 {
                // nobody fills it: then it need not stay slow for the next one who opens a page
                self.now = (self.now * 105 / 100 + 1).min(self.full).max(self.now);
            }
        }
        (self.now != old).then_some(self.now)
    }
    fn percent(&self) -> u64 { if self.full == 0 { 100 } else { self.now * 100 / self.full } }
}

/// Nothing between two packets may fall asleep: the connection between the network card and the processor (its deepest sleep takes
/// some cards very long to leave) and the card itself. True: something was switched off
fn stay_awake(dev: &str) -> bool {
    let mut any = false;
    for (file, awake) in [("link/l1_aspm", "0"), ("power/control", "on")] {
        let p = format!("/sys/class/net/{dev}/device/{file}");
        let Some(old) = read(&p).map(|t| t.trim().to_string()).filter(|t| !t.is_empty() && t != awake) else { continue };
        undo_later(&["write", &p, &old]);
        any |= fs::write(&p, awake).is_ok();
    }
    any
}

struct Active { awake: bool, up: Side, dn: Side, link: Link, down: bool, shaped: bool, plan: Plan, slots: HashMap<(bool, u16), usize>, ps: Option<bool>, card: Option<u32> }

fn start(l: &Link) -> Active {
    let mut a = Active { awake: stay_awake(&l.dev), up: Side::default(), dn: Side::default(), link: l.clone(), down: false, shaped: false, plan: Plan::new(), slots: HashMap::new(), ps: None, card: None };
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
        if a.shaped {
            (a.up, a.dn) = (Side::new(up * 92 / 100), Side::down(if a.down { down * 90 / 100 } else { 0 }));
            (a.up.explore, a.dn.explore) = (l.wifi, l.wifi);
        }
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
        out.extend(filter(&a.link, s.0, s.1, *class, slot, a.down));
    }
    tc(&out);
    a.plan = new;
}

/// The game's name, from Game Mode
fn game() -> Option<String> { game_in(&read(GAMEMODE)?) }
/// Only the very first word counts: further back stands the last game, which is over
fn game_in(t: &str) -> Option<String> {
    let rest = t.strip_prefix("{\"game\":\"")?;
    Some(rest[..rest.find("\",\"")?].replace("\\\"", "\"").replace("\\\\", "\\"))
}

// ---------------------------------------------------------------- what it is like

/// The whole game as a table (how many pings took so many ms), so hours of it need no more memory and no sorting
/// best: what this line can do when nobody fills it, known from earlier games. Without it a line that is full from the first second
/// on would look like one that is always this slow
struct Pings { best: Option<f32>, table: Vec<u32>, came: u32, sent: u32, recent: VecDeque<Option<f32>>, heard: Instant }

/// How the connection was in the last 30 seconds
#[derive(PartialEq, Debug, Clone, Copy)]
enum State { Stable, Unstable, Loss, Offline }
impl State {
    fn word(self) -> &'static str { match self { State::Stable => "stable", State::Unstable => "unstable", State::Loss => "loss", State::Offline => "offline" } }
}

impl Default for Pings {
    fn default() -> Self { Pings { best: None, table: vec![0; 2001], came: 0, sent: 0, recent: VecDeque::with_capacity(61), heard: Instant::now() } }
}
impl Pings {
    fn add(&mut self, ms: Option<f32>) {
        self.heard = Instant::now();
        self.sent += 1;
        if let Some(ms) = ms {
            self.came += 1;
            self.table[(ms.round().max(0.0) as usize).min(2000)] += 1;
        }
        if self.recent.len() == 60 { self.recent.pop_front(); }
        self.recent.push_back(ms);
    }
    /// So many ms or less took this part of all pings
    fn part(&self, of: f64) -> usize {
        let (want, mut sum) = ((f64::from(self.came) * of).ceil().max(1.0) as u32, 0);
        self.table.iter().position(|n| { sum += n; sum >= want }).unwrap_or(0)
    }
    /// None: too early to say, or nobody ever answered (some networks block pings, that says nothing about the game)
    fn state(&self) -> Option<State> {
        if self.came < 5 { return None }
        if self.heard.elapsed() > Duration::from_secs(5) || self.recent.iter().rev().take(10).all(Option::is_none) { return Some(State::Offline) }
        // a lost ping in half a minute happens on every line, three of the 60 are a sign
        if self.recent.iter().filter(|p| p.is_none()).count() >= 3 { return Some(State::Loss) }
        let much = self.part(0.5) as f32 * 1.5 + 15.0;
        Some(if self.recent.iter().flatten().filter(|ms| **ms > much).count() >= 6 { State::Unstable } else { State::Stable })
    }
    /// How many ms the last three pings took longer than the good ones of this game. The quickest counts: one late alone says nothing
    fn late(&self) -> f32 {
        if self.came < if self.best.is_some() { 3 } else { 10 } { return 0.0 }
        let last = self.recent.iter().rev().take(3).map(|p| p.unwrap_or(500.0)).fold(f32::MAX, f32::min);
        last - self.best.unwrap_or(f32::MAX).min(self.part(0.1) as f32)
    }
    fn text(&self) -> String {
        let Some(state) = self.state() else { return "null".into() };
        let last: Vec<f32> = self.recent.iter().rev().flatten().take(5).copied().collect();
        let now = last.iter().sum::<f32>() / last.len().max(1) as f32;
        let lost = 100.0 * f64::from(self.sent - self.came) / f64::from(self.sent);
        format!("{{\"now\":{now:.0},\"usual\":{},\"high\":{},\"lost\":{lost:.1},\"state\":\"{}\"}}", self.part(0.5), self.part(0.99), state.word())
    }
}
/// A line of "ping -O": Some(Some(ms)) an answer, Some(None) none came in time. Late ones come with both lines: they count as lost
fn answer(l: &str) -> Option<Option<f32>> {
    if l.starts_with("no answer yet") { return Some(None) }
    let ms = l.split_ascii_whitespace().find_map(|w| w.strip_prefix("time="))?.parse().ok()?;
    (ms < 1000.0).then_some(Some(ms))
}
/// Two small pings a second for as long as the game runs
fn pinging(best: Option<f32>) -> (Option<Child>, Arc<Mutex<Pings>>) {
    let p = Arc::new(Mutex::new(Pings { best, ..Pings::default() }));
    let to = std::env::var("FLOPPAOS_GAMENET_PING").unwrap_or(PING.into());
    let mut c = Command::new("ping").args(["-n", "-O", "-i", "0.5", &to]).env("LC_ALL", "C").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok();
    if let Some(o) = c.as_mut().and_then(|c| c.stdout.take()) {
        let p = p.clone();
        std::thread::spawn(move || for l in BufReader::new(o).lines().map_while(Result::ok) {
            if let (Some(answer), Ok(mut p)) = (answer(&l), p.lock()) { p.add(answer) }
        });
    }
    (c, p)
}

/// What Linux counted so far. up, down: bytes in cake's four classes (everybody else, unknown games, second, first); waited:
/// packets of big downloads that had to wait
#[derive(Default, Clone, Copy, PartialEq, Debug)]
struct Count { up: [u64; 4], down: [u64; 4], waited: u64 }

/// The numbers after this word in tc's JSON
fn after<'a>(t: &'a str, key: &'a str) -> impl Iterator<Item = u64> + 'a {
    t.split(key).skip(1).filter_map(|x| x[..x.find(|c: char| !c.is_ascii_digit()).unwrap_or(x.len())].parse().ok())
}
fn count_in(t: &str) -> Count {
    let mut c = Count::default();
    let (queues, police) = t.split_at(t.find("\"police\"").unwrap_or(t.len()));
    // each queue starts with its handle: ours are 8f00 (up) and 8f01 (down)
    for q in queues.split("\"kind\":\"cake\"").skip(1) {
        let to = if q.contains("\"handle\":\"8f01:\"") { &mut c.down } else { &mut c.up };
        let tins = q.split("\"tins\":").nth(1).unwrap_or("");
        for (to, n) in to.iter_mut().zip(after(tins, "\"sent_bytes\":")) { *to = n }
    }
    c.waited = after(police, "\"drops\":").next().unwrap_or(0);
    c
}
/// Asks tc once for everything: a new program every 2 seconds, not three. (Without "root": tc takes that word only once in a batch)
fn count(dev: &str) -> Count {
    let ask = format!("qdisc show dev {dev}\nqdisc show dev {IFB}\nactions get action police index 102\n");
    let Ok(mut c) = Command::new("tc").args(["-s", "-j", "-force", "-batch", "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return Count::default() };
    if let Some(mut i) = c.stdin.take() { let _ = i.write_all(ask.as_bytes()); }
    c.wait_with_output().map(|o| count_in(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default()
}

/// The status file, never half written
fn tell(t: &str) {
    let (new, file) = (format!("{RUN}/status.new"), format!("{RUN}/status"));
    let _ = fs::write(&new, t).and_then(|_| fs::rename(&new, &file));
}

fn daemon() {
    let _ = fs::create_dir_all(RUN);
    restore();
    let mut quiet = Instant::now();
    let mut tried = false;
    loop {
        let c = conf();
        // without a game: what is chosen, and if the line is known. For the desktop
        let idle = format!("{{\"game\":null,\"mode\":{},\"shaped\":false,\"measured\":{}}}\n", quoted(&c.mode), link().is_some_and(|l| speed(&l.id).is_some()));
        if game().is_none() && read(&format!("{RUN}/status")).as_ref() != Some(&idle) { tell(&idle) }
        if c.mode == "off" { sleep(Duration::from_secs(5)); continue }
        if let (Some(name), Some(l)) = (game(), link()) {
            let mut a = start(&l);
            println!("on: {name}, {} ({}), line {:?}, queue {}, power saving {:?}, card {:?}, awake {}", l.dev, if l.wifi { "Wi-Fi" } else { "cable" }, speed(&l.id), a.shaped, a.ps, a.card, a.awake);
            let (mut ping, seen) = pinging(best(&l.id));
            let mut vain = 0u8;
            let (mut before, mut at, mut known, mut streams) = (count(&l.dev), Instant::now(), Known::default(), 0u8);
            let (mut socks, mut look, mut up, mut down, mut waiting) = (Sockets::default(), 0u32, [0.0; 4], [0.0; 4], false);
            while game().is_some() {
                let fresh = conf();
                if fresh != c && fresh.mode == "off" || link().is_some_and(|x| x != a.link) { break } // another network: start anew
                follow(&mut a, plan(&fresh, &mut known, &mut socks));
                for _ in 0..2 {
                    let (t, up, down) = (Instant::now(), bytes(&l.dev, true), bytes(&l.dev, false));
                    sleep(Duration::from_secs(1));
                    let kbit = |old: u64, now: u64| (now.saturating_sub(old) as f64 * 8.0 / 1000.0 / t.elapsed().as_secs_f64()) as u64;
                    let late = seen.lock().map_or(0.0, |p| p.late());
                    // down to a quarter and still late: the way itself got longer (another provider, a VPN). Then speed is not the reason
                    vain = if late > 15.0 && a.up.full > 0 && a.up.now <= a.up.low { vain + 1 } else { 0 };
                    if vain > 8 {
                        vain = 0;
                        if let Ok(mut p) = seen.lock() { p.best = None }
                        a.up = Side { explore: a.up.explore, ..Side::new(a.up.full) };
                        tc(&[format!("qdisc change dev {} root cake bandwidth {}kbit", l.dev, a.up.full)]);
                        continue;
                    }
                    let new = [(a.up.step(kbit(up, bytes(&l.dev, true)), late), l.dev.as_str()), (a.dn.step(kbit(down, bytes(&l.dev, false)), late), IFB)];
                    tc(&new.iter().filter_map(|(n, dev)| n.map(|n| format!("qdisc change dev {dev} root cake bandwidth {n}kbit"))).collect::<Vec<_>>());
                }
                // these numbers are only for people to look at and cost the start of a program (tc): every second time
                look = look.wrapping_add(1);
                if look % 2 == 1 {
                    let next = count(&l.dev);
                    let s = at.elapsed().as_secs_f64();
                    let rate = |new: &[u64; 4], old: &[u64; 4]| -> [f64; 4] { std::array::from_fn(|i| new[i].saturating_sub(old[i]) as f64 * 8.0 / 1e6 / s) };
                    (up, down, waiting) = (rate(&next.up, &before.up), rate(&next.down, &before.down), next.waited > before.waited);
                    // a stream is what the streaming app sends for longer than a moment. Only in "Game and stream" it has a class of its own
                    streams = if fresh.mode == "both" && up[2] > 0.5 { streams.saturating_add(1) } else { 0 };
                    (before, at) = (next, Instant::now());
                }
                let list = |r: [f64; 4]| r.map(|x| format!("{x:.1}")).join(",");
                let null = || "null".to_string();
                let t = format!("{{\"game\":{},\"mode\":{},\"shaped\":{},\"wifi_awake\":{},\"card\":{},\"held\":{},\"waiting\":{},\"live\":{},\"up\":[{}],\"down\":[{}],\"awake\":{},\"fit\":[{},{}],\"ping\":{}}}\n", quoted(&name), quoted(&fresh.mode), a.shaped, a.ps.map_or_else(null, |b| b.to_string()),
                    a.card.map_or_else(null, |n| n.to_string()), a.plan.values().filter(|v| **v == 0).count(), waiting, if streams > 1 { format!("{:.1}", up[2]) } else { null() }, list(up), list(down), a.awake, a.dn.percent(), a.up.percent(), seen.lock().map_or_else(|_| null(), |p| p.text()));
                tell(&t);
            }
            if let Some(p) = ping.as_mut() { let _ = p.kill(); let _ = p.wait(); }
            learned(&l.id, a.dn.full * 100 / 90, a.up.full * 100 / 92);
            let last = seen.lock().map_or("null".into(), |p| p.text());
            if let Some(ms) = seen.lock().ok().filter(|p| p.came > 20).map(|p| p.part(0.1) as f32) { keep_best(&l.id, ms) }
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
    let all = Known::default().look();
    let mut socks = sockets(&UDP);
    socks.extend(sockets(&TCP));
    let game = game_pids(&all);
    let hide = |n: &str| n.is_empty() || !key_ok(n) || ["systemd", "kwin_wayland", "plasmashell", "steamwebhelper", "ping", "curl", "bash", "sh", "kdeconnectd", "ssh"].contains(&n);
    let apps: BTreeSet<String> = all.iter().filter(|p| !game.contains(&p.pid) && !KNOWN.iter().any(|k| called(p, k.0)) && open_sockets(p.pid).iter().any(|i| socks.contains_key(i)))
        .filter_map(|p| p.who.names.last().or(p.who.names.first()).cloned()).filter(|n| !hide(n)).collect();
    let row = |a: &str| format!("[{},{}]", quoted(a), quoted(KNOWN.iter().find(|k| k.0 == a).map_or(a, |k| k.1)));
    let list = |v: Vec<String>| format!("[{}]", v.iter().map(|a| row(a)).collect::<Vec<_>>().join(","));
    let wifi = l.as_ref().filter(|l| l.wifi).and_then(|l| run("iw", &["dev", &l.dev, "link"])).and_then(|t| t.lines().find_map(|x| x.trim().strip_prefix("signal: ").and_then(|v| v.split(' ').next()?.parse::<i32>().ok())));
    let json = |p: &str| read(p).map(|t| t.trim().to_string()).filter(|t| t.starts_with('{') && t.ends_with('}')).unwrap_or("null".into());
    format!("{{\"mode\":{},\"order\":{},\"known\":{},\"apps\":{},\"hold\":{},\"online\":{},\"wifi\":{},\"signal\":{},\"line\":{line},\"live\":{},\"last\":{}}}",
        quoted(&c.mode), list(c.order.clone()), list(KNOWN.iter().map(|k| k.0.to_string()).collect()), list(apps.into_iter().collect()), c.hold, l.is_some(), l.as_ref().is_some_and(|l| l.wifi),
        wifi.map_or("null".into(), |n| n.to_string()), Some(json(&format!("{RUN}/status"))).filter(|t| !t.starts_with("{\"game\":null")).unwrap_or("null".into()), json("/var/lib/floppaos-gamenet/last"))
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
        let p = |pid, parent, n: &str, reaper| Proc { pid, parent, who: Arc::new(Who { names: vec![n.into()], reaper }) };
        let all = [p(10, 1, "steam", false), p(11, 10, "reaper", true), p(12, 11, "python3", false), p(13, 12, "discovery", false), p(20, 1, "discord", false), p(21, 1, "obsidian", false)];
        assert_eq!(game_pids(&all), HashSet::from([11, 12, 13]));
        assert!(called(&all[4], "voice") && !called(&all[5], "stream") && called(&all[5], "Obsidian"));
    }
    #[test]
    fn names() { assert_eq!((base("/opt/Discord/Discord"), base("Z:\\x\\EpicGamesLauncher.exe"), base("/usr/bin/x (deleted)")), ("discord".into(), "epicgameslauncher".into(), "x".into())) }
    #[test]
    fn a_name_with_brackets() { assert_eq!(stat("7 (a) b (c)) S 5 1 1 0 -1 0 0 0 0 0 0 0 0 0 20 0 1 0 4711 0 0"), Some(("a) b (c)", 5, 4711))) }
    #[test]
    fn knows_itself_the_second_time() {
        let mut k = Known::default();
        let me = std::process::id();
        let find = |v: Vec<Proc>| v.into_iter().find(|p| p.pid == me).unwrap().who;
        let (a, b) = (find(k.look()), find(k.look()));
        assert!(Arc::ptr_eq(&a, &b));
    }
    #[test]
    fn a_long_known_process_that_ends_or_loses_its_parent() {
        let mut k = Known::default();
        // a shell that starts a program and ends: it gets another parent
        let mut sh = Command::new("/bin/sh").args(["-c", "sleep 30 & echo $!; read x"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut line = String::new();
        BufReader::new(sh.stdout.take().unwrap()).read_line(&mut line).unwrap();
        let (pid, shell) = (line.trim().parse::<u32>().unwrap(), sh.id());
        let parent = |v: &[Proc]| v.iter().find(|p| p.pid == pid).map(|p| p.parent);
        for _ in 0..8 { assert_eq!(parent(&k.look()), Some(shell)) }
        drop(sh.stdin.take());
        let _ = sh.wait();
        let now = parent(&k.look());
        assert!(now.is_some_and(|p| p != shell), "{now:?}");
        run("kill", &[&pid.to_string()]);
        for _ in 0..200 { if !fs::exists(format!("/proc/{pid}")).unwrap() { break } sleep(Duration::from_millis(10)) }
        if !fs::exists(format!("/proc/{pid}")).unwrap() { assert_eq!(parent(&k.look()), None) }
    }
    #[test]
    fn a_new_connection_is_found_at_once() {
        use std::net::{TcpListener, TcpStream, UdpSocket};
        let me = HashSet::from([std::process::id()]);
        let mut s = Sockets::default();
        for _ in 0..3 { s.look(&me) }
        let u = UdpSocket::bind("0.0.0.0:0").unwrap();
        let udp = (true, u.local_addr().unwrap().port());
        s.look(&me);
        assert!(s.ports(&me).contains(&udp));
        // nothing new: what is known stays, without looking at the files again
        s.look(&me); s.look(&me);
        assert!(s.ports(&me).contains(&udp));
        // TCP a look later at most. Connections inside the PC don't count, so it needs an address of its own
        let own = UdpSocket::bind("0.0.0.0:0").and_then(|x| { x.connect("192.0.2.1:9")?; x.local_addr() }).map(|a| a.ip());
        if let Ok(ip) = own && let Ok(l) = TcpListener::bind((ip, 0)) {
            let c = TcpStream::connect(l.local_addr().unwrap()).unwrap();
            let tcp = (false, c.local_addr().unwrap().port());
            s.look(&me); s.look(&me);
            assert!(s.ports(&me).contains(&tcp));
        }
        drop(u);
        // another test that starts a program at this very moment keeps it open a little longer
        for _ in 0..50 { s.look(&me); if !s.ports(&me).contains(&udp) { break } sleep(Duration::from_millis(20)) }
        assert!(!s.ports(&me).contains(&udp));
        assert!(s.ports(&HashSet::from([1])).is_empty());
    }
    fn pings(v: &[Option<f32>]) -> Pings { let mut p = Pings::default(); v.iter().for_each(|x| p.add(*x)); p }
    #[test]
    fn how_the_connection_is() {
        let good = vec![Some(20.0); 60];
        let with = |more: &[Option<f32>]| pings(&[&good[..], more].concat()).state();
        assert_eq!(pings(&[Some(20.0); 4]).state(), None);
        assert_eq!(pings(&[None; 40]).state(), None); // a network that blocks pings
        assert_eq!(with(&[]), Some(State::Stable));
        assert_eq!(with(&[None]), Some(State::Stable));
        assert_eq!(with(&[Some(300.0), Some(20.0)]), Some(State::Stable));
        assert_eq!(with(&[None, Some(20.0), None]), Some(State::Stable));
        assert_eq!(with(&[None, Some(20.0), None, Some(20.0), None, Some(20.0)]), Some(State::Loss));
        assert_eq!(with(&[Some(80.0); 6]), Some(State::Unstable));
        assert_eq!(with(&[None; 10]), Some(State::Offline));
        assert_eq!(with(&[&[None; 10][..], &good[..]].concat()), Some(State::Stable)); // over and forgotten
    }
    #[test]
    fn follows_the_line() {
        // a line that was measured with 100 Mbit/s and has only 60 in the evening, always full
        let (mut s, mut waits, mut late_for, mut lowest) = (Side::new(90_000), 0.0f64, 0, u64::MAX);
        for t in 0..400 {
            let through = s.now.min(60_000);
            waits = (waits + (s.now as f64 - 60_000.0) / 60.0).clamp(0.0, 120.0); // ms in the router
            s.step(through, waits as f32);
            if t > 10 { late_for += u32::from(waits > 15.0); lowest = lowest.min(s.now) }
        }
        assert!(late_for < 12, "{late_for} s late");
        assert!(lowest > 45_000 && s.now < 63_000, "{lowest} {s:?}");
        // and it comes back when the line does
        for _ in 0..400 { s.step(s.now, 0.0); }
        assert_eq!(s.now, 90_000);
        // late without anybody using the line: the reason is somewhere else
        for _ in 0..50 { assert_eq!(s.step(5_000, 200.0), None) }
        assert_eq!((Side::default().step(5, 99.0), Side::default().percent()), (None, 100));
    }
    /// Wi-Fi whose ping jumps for 8 of every 25 seconds, no matter how fast the queue is. Returns how many seconds of 600 it was too slow
    /// for a Full HD video, and the average speed
    fn jumpy(mut s: Side) -> (u32, u64) {
        let (mut slow, mut sum) = (0, 0);
        for t in 0..600 {
            s.step(s.now.min(40_000) * if t % 3 == 0 { 9 } else { 6 } / 10, if t % 25 < 8 { 45.0 } else { 3.0 });
            slow += u32::from(s.now < 12_000);
            sum += s.now;
        }
        (slow, sum / 600)
    }
    #[test]
    fn jumpy_wifi_stays_usable() {
        for full in [20_000, 45_000, 90_000] {
            let (slow, average) = jumpy(Side::down(full));
            assert!(slow == 0 && average > full.min(40_000) * 6 / 10, "{full}: {slow} s too slow, {average} on average");
        }
        // a line slower than that is not held back for something it can't do
        assert_eq!(Side::down(6_000).low, 6_000);
    }
    #[test]
    fn measured_in_a_bad_moment() {
        // 12 Mbit/s measured, the Wi-Fi really has 60
        let mut s = Side { explore: true, ..Side::down(10_800) };
        let (mut waits, mut late) = (0.0f64, 0);
        for _ in 0..180 {
            waits = (waits + (s.now as f64 - 60_000.0) / 60.0).clamp(0.0, 120.0);
            s.step(s.now.min(60_000), waits as f32);
            late += u32::from(waits > 15.0);
        }
        assert!(s.now > 45_000 && late < 12, "{late} s late, {s:?}");
        // a cable is what it was measured to be
        let mut s = Side::down(10_800);
        for _ in 0..180 { s.step(s.now, 0.0); }
        assert_eq!(s.now, 10_800);
    }
    #[test]
    fn full_from_the_first_second() {
        let mut p = Pings { best: Some(20.0), ..Pings::default() };
        for _ in 0..3 { p.add(Some(250.0)) }
        assert_eq!(p.late(), 230.0);
        assert_eq!(pings(&[Some(250.0); 30]).late(), 0.0); // the first game in a network: nobody knows it better yet
    }
    #[test]
    fn late_pings() {
        assert_eq!(pings(&[Some(20.0); 9]).late(), 0.0);
        let with = |more: &[Option<f32>]| pings(&[&[Some(20.0); 40][..], more].concat()).late();
        assert_eq!((with(&[Some(90.0), Some(90.0)]), with(&[Some(60.0), None, Some(80.0)])), (0.0, 40.0));
    }
    #[test]
    fn ping_numbers() {
        let mut v = vec![Some(20.0); 98];
        v.extend([Some(90.0), Some(90.0), None]);
        assert_eq!(pings(&v).text(), "{\"now\":48,\"usual\":20,\"high\":90,\"lost\":1.0,\"state\":\"stable\"}");
        assert_eq!(answer("64 bytes from 1.1.1.1: icmp_seq=3 ttl=58 time=14.2 ms"), Some(Some(14.2)));
        assert_eq!(answer("no answer yet for icmp_seq=4"), Some(None));
        assert_eq!(answer("PING 1.1.1.1 (1.1.1.1) 56(84) bytes of data."), None);
    }
    #[test]
    fn the_last_game_is_over() {
        assert_eq!(game_in("{\"game\":null,\"since\":0,\"last\":{\"game\":\"THE FINALS\",\"gpu\":97}}"), None);
        assert_eq!(game_in("{\"game\":\"A \\\"B\\\"\",\"since\":1,\"last\":null}").as_deref(), Some("A \"B\""));
    }
    #[test]
    fn counters() {
        let q = |h: &str, n: u64| format!("[{{\"kind\":\"cake\",\"handle\":\"{h}:\",\"bytes\":9,\"tins\":[{{\"sent_bytes\":{n},\"drops\":7}},{{\"sent_bytes\":2}},{{\"sent_bytes\":3}},{{\"sent_bytes\":4}}]}}]\n");
        let t = q("8f00", 1) + &q("8f01", 5) + "[{\"total acts\":0},{\"actions\":[{\"kind\":\"police\",\"index\":102,\"stats\":{\"bytes\":1,\"drops\":42}}]}]";
        assert_eq!(count_in(&t), Count { up: [1, 2, 3, 4], down: [5, 2, 3, 4], waited: 42 });
        assert_eq!(count_in(""), Count::default());
    }
}
