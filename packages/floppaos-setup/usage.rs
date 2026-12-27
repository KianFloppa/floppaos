// Which app uses the most of the PC, for the living desktop: processor, graphics card, memory, graphics memory, internet, disk.
//   usage serve     answers on /run/floppaos-usage.sock (floppaos-usage.socket starts it when somebody asks) and ends by itself after
//                   half a minute without a question, so it costs nothing while nobody wants to know
//   usage cgnd      asks: c processor, g graphics card, r memory, v graphics memory, n internet, d disk, w watts of the card,
//                   f pictures per second on the screen while a game runs. One line of JSON:
//                   {"cpu":[["THE FINALS",31.2],...],"down":[["Steam",3100000],...]}, the three biggest of each
//
// An app is everything that was started with it: KDE puts each app into a control group of its own. A Steam game sits in Steam's group,
// it is told apart by Steam's helper "reaper". Internet: a tiny program in the kernel (BPF, NET below) adds up the bytes of each group;
// it sees lengths and ports, never what is in the packets, and is gone when this service ends. SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::{HashMap, HashSet};
use std::ffi::{CStr, c_char, c_int, c_long, c_void};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::time::{Duration, Instant};

const SOCKET: &str = "/run/floppaos-usage.sock";
/// Two screens ask at almost the same time: the second one gets the same answer
const FRESH: Duration = Duration::from_millis(900);
const QUIET_MS: c_int = 30_000;

unsafe extern "C" {
    fn syscall(n: c_long, ...) -> c_long;
    fn poll(fds: *mut PollFd, n: u64, ms: c_int) -> c_int;
    fn dlopen(name: *const c_char, how: c_int) -> *mut c_void;
    fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void;
}
#[repr(C)]
struct PollFd { fd: c_int, events: i16, revents: i16 }

fn read(p: &str) -> Option<String> { fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned()) }

// ---------------------------------------------------------------- internet: the program in the kernel

struct Net { map: OwnedFd, _links: [OwnedFd; 2] }
/// What the kernel adds up for: control group, own port, direction (0 down, 1 up)
#[repr(C)]
#[derive(Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Key { group: u64, port: u32, up: u32 }

impl Net {
    /// One of the kernel's bpf() orders. The numbers lie one after another as in the kernel's "union bpf_attr"
    fn bpf(order: c_long, attr: &mut [u32]) -> Option<c_int> {
        let r = unsafe { syscall(321, order, attr.as_mut_ptr(), attr.len() * 4) };
        (r >= 0).then_some(r as c_int)
    }
    fn fd(order: c_long, attr: &mut [u32]) -> Option<OwnedFd> { Net::bpf(order, attr).map(|f| unsafe { OwnedFd::from_raw_fd(f) }) }

    /// The program, for each packet of a direction:
    ///   if (packet->ifindex == 1 || !packet->sk) let it through;       // 1: inside this PC
    ///   key = { group of the socket, its port, up }; bytes[key] += packet->len; let it through
    fn code(map: c_int, up: i32) -> Vec<u64> {
        let op = |code: u8, dst: u8, src: u8, off: i16, imm: i32| u64::from(code) | u64::from(dst | src << 4) << 8 | u64::from(off as u16) << 16 | u64::from(imm as u32) << 32;
        vec![
            op(0xbf, 6, 1, 0, 0),              //  0 r6 = packet
            op(0xb4, 9, 0, 0, up),             //  1 r9 = up
            op(0x61, 1, 6, 40, 0),             //  2 r1 = packet->ifindex
            op(0x15, 1, 0, 25, 1),             //  3 if r1 == 1 goto 29
            op(0x61, 7, 6, 0, 0),              //  4 r7 = packet->len
            op(0x79, 1, 6, 168, 0),            //  5 r1 = packet->sk
            op(0x15, 1, 0, 22, 0),             //  6 if r1 == 0 goto 29
            op(0x61, 8, 1, 44, 0),             //  7 r8 = sk->src_port
            op(0x85, 0, 0, 0, 128),            //  8 r0 = bpf_sk_cgroup_id(r1)
            op(0x7b, 10, 0, -16, 0),           //  9 key.group = r0
            op(0x63, 10, 8, -8, 0),            // 10 key.port = r8
            op(0x63, 10, 9, -4, 0),            // 11 key.up = r9
            op(0x18, 1, 1, 0, map), 0,         // 12 r1 = map
            op(0xbf, 2, 10, 0, 0),             // 14 r2 = &key
            op(0x07, 2, 0, 0, -16),            // 15
            op(0x85, 0, 0, 0, 1),              // 16 r0 = lookup(map, &key)
            op(0x15, 0, 0, 2, 0),              // 17 if r0 == 0 goto 20
            op(0xdb, 0, 7, 0, 0),              // 18 *r0 += r7, safe with several processors
            op(0x05, 0, 0, 9, 0),              // 19 goto 29
            op(0x7b, 10, 7, -24, 0),           // 20 value = r7
            op(0x18, 1, 1, 0, map), 0,         // 21 r1 = map
            op(0xbf, 2, 10, 0, 0),             // 23 r2 = &key
            op(0x07, 2, 0, 0, -16),            // 24
            op(0xbf, 3, 10, 0, 0),             // 25 r3 = &value
            op(0x07, 3, 0, 0, -24),            // 26
            op(0xb7, 4, 0, 0, 0),              // 27 r4 = 0
            op(0x85, 0, 0, 0, 2),              // 28 update(map, &key, &value, 0)
            op(0xb7, 0, 0, 0, 1),              // 29 r0 = 1: let it through
            op(0x95, 0, 0, 0, 0),              // 30
        ]
    }

    fn start() -> Option<Net> {
        // least recently used go first when it is full; 16 bytes key, 8 bytes value
        let map = Net::fd(0, &mut [9, 16, 8, 4096, 0])?;
        let root = File::open("/sys/fs/cgroup").ok()?;
        let hook = |up: u32| -> Option<OwnedFd> {
            let (code, license) = (Net::code(map.as_raw_fd(), up as i32), c"GPL".as_ptr() as u64);
            let at = code.as_ptr() as u64;
            // type 8: packets of control groups; then the code, no log, any kernel, no flags, no name, the direction it is for
            let mut attr = [8, code.len() as u32, at as u32, (at >> 32) as u32, license as u32, (license >> 32) as u32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, up];
            let program = Net::fd(5, &mut attr)?;
            Net::fd(28, &mut [program.as_raw_fd() as u32, root.as_raw_fd() as u32, up, 0])
        };
        Some(Net { _links: [hook(0)?, hook(1)?], map })
    }

    fn counts(&self) -> HashMap<Key, u64> {
        let mut out = HashMap::new();
        let map = self.map.as_raw_fd() as u32;
        let (mut key, mut next, mut value) = (Key::default(), Key::default(), 0u64);
        let two = |p: u64| [p as u32, (p >> 32) as u32];
        let mut first = true;
        for _ in 0..8192 {
            let (from, to) = (two(if first { 0 } else { &raw const key as u64 }), two(&raw mut next as u64));
            if Net::bpf(4, &mut [map, 0, from[0], from[1], to[0], to[1]]).is_none() { break }
            (key, first) = (next, false);
            let (k, v) = (two(&raw const key as u64), two(&raw mut value as u64));
            if Net::bpf(1, &mut [map, 0, k[0], k[1], v[0], v[1], 0, 0]).is_some() { out.insert(key, value); }
        }
        out
    }
}

// ---------------------------------------------------------------- pictures per second

/// The kernel says for each picture that went to a screen: this one is out (its event drm_vblank_event_delivered, the same for AMD,
/// Intel and NVIDIA). A program of thirteen lines counts them for each screen. The game itself is not touched and doesn't notice; what is
/// counted are pictures that were shown, so never more than the screen can show
struct Frames { map: OwnedFd, _link: OwnedFd, before: [u64; Frames::SCREENS], at: Instant, last: f64 }
impl Frames {
    const SCREENS: usize = 8;
    /// screen = argument 1; if (argument 0 && screen < 8) shown[screen] += 1
    fn code(map: c_int) -> Vec<u64> {
        let op = |code: u8, dst: u8, src: u8, off: i16, imm: i32| u64::from(code) | u64::from(dst | src << 4) << 8 | u64::from(off as u16) << 16 | u64::from(imm as u32) << 32;
        vec![
            op(0x79, 2, 1, 0, 0),              //  0 r2 = the program that shows it
            op(0x15, 2, 0, 10, 0),             //  1 if r2 == 0 goto 12: only the kernel's own text console
            op(0x79, 1, 1, 8, 0),              //  2 r1 = the screen's number
            op(0x63, 10, 1, -4, 0),            //  3 key = r1
            op(0xbf, 2, 10, 0, 0),             //  4 r2 = &key
            op(0x07, 2, 0, 0, -4),             //  5
            op(0x18, 1, 1, 0, map), 0,         //  6 r1 = map
            op(0x85, 0, 0, 0, 1),              //  8 r0 = lookup(map, &key)
            op(0x15, 0, 0, 2, 0),              //  9 if r0 == 0 goto 12
            op(0xb7, 1, 0, 0, 1),              // 10 r1 = 1
            op(0xdb, 0, 1, 0, 0),              // 11 *r0 += r1, safe with several processors
            op(0xb7, 0, 0, 0, 0),              // 12 r0 = 0
            op(0x95, 0, 0, 0, 0),              // 13
        ]
    }
    fn start() -> Option<Frames> {
        // an array: 4 bytes key, 8 bytes value
        let map = Net::fd(0, &mut [2, 4, 8, Frames::SCREENS as u32, 0])?;
        let two = |p: u64| [p as u32, (p >> 32) as u32];
        let code = Frames::code(map.as_raw_fd());
        let (at, license, name) = (two(code.as_ptr() as u64), two(c"GPL".as_ptr() as u64), two(c"drm_vblank_event_delivered".as_ptr() as u64));
        // type 17: a raw event of the kernel
        let program = Net::fd(5, &mut [17, code.len() as u32, at[0], at[1], license[0], license[1], 0, 0, 0, 0, 0, 0])?;
        let link = Net::fd(17, &mut [name[0], name[1], program.as_raw_fd() as u32, 0])?;
        Some(Frames { map, _link: link, before: [0; Frames::SCREENS], at: Instant::now(), last: 0.0 })
    }
    /// The busiest screen since the last question: that is where the game is
    fn look(&mut self) -> f64 {
        let secs = self.at.elapsed().as_secs_f64();
        if secs < 0.3 { return self.last } // a second desktop asks right after the first
        let mut now = self.before;
        for (screen, value) in now.iter_mut().enumerate() {
            let key = screen as u32;
            let (k, v) = (&raw const key as u64, value as *mut u64 as u64);
            Net::bpf(1, &mut [self.map.as_raw_fd() as u32, 0, k as u32, (k >> 32) as u32, v as u32, (v >> 32) as u32, 0, 0]);
        }
        self.at = Instant::now();
        let most = now.iter().zip(self.before).map(|(n, b)| n.saturating_sub(b)).max().unwrap_or(0);
        self.before = now;
        self.last = most as f64 / secs;
        self.last
    }
}

// ---------------------------------------------------------------- NVIDIA cards, through NVIDIA's own library

struct Nvidia { lib: *mut c_void, card: *mut c_void, seen: u64 }
impl Nvidia {
    fn start() -> Option<Nvidia> {
        fs::metadata("/proc/driver/nvidia").ok()?;
        let lib = unsafe { dlopen(c"libnvidia-ml.so.1".as_ptr(), 2) };
        if lib.is_null() { return None }
        let mut n = Nvidia { lib, card: std::ptr::null_mut(), seen: 0 };
        let init: extern "C" fn() -> c_int = unsafe { std::mem::transmute(n.find(c"nvmlInit_v2")?) };
        let get: extern "C" fn(u32, *mut *mut c_void) -> c_int = unsafe { std::mem::transmute(n.find(c"nvmlDeviceGetHandleByIndex_v2")?) };
        (init() == 0 && get(0, &mut n.card) == 0).then_some(n)
    }
    fn find(&self, name: &CStr) -> Option<*mut c_void> { let f = unsafe { dlsym(self.lib, name.as_ptr()) }; (!f.is_null()).then_some(f) }
    fn watts(&self) -> Option<u64> {
        let f: extern "C" fn(*mut c_void, *mut u32) -> c_int = unsafe { std::mem::transmute(self.find(c"nvmlDeviceGetPowerUsage")?) };
        let mut mw = 0u32;
        (f(self.card, &mut mw) == 0).then_some(u64::from(mw) / 1000)
    }
    /// percent of the card for each process
    fn busy(&mut self) -> HashMap<u32, f64> {
        #[repr(C)]
        #[derive(Clone, Copy, Default)]
        struct Sample { pid: u32, time: u64, card: u32, memory: u32, encoder: u32, decoder: u32 }
        let Some(f) = self.find(c"nvmlDeviceGetProcessUtilization") else { return HashMap::new() };
        let f: extern "C" fn(*mut c_void, *mut Sample, *mut u32, u64) -> c_int = unsafe { std::mem::transmute(f) };
        let (mut s, mut n) = ([Sample::default(); 256], 256u32);
        if f(self.card, s.as_mut_ptr(), &mut n, self.seen) != 0 { return HashMap::new() }
        let mut sum: HashMap<u32, (f64, f64)> = HashMap::new();
        for x in &s[..(n as usize).min(256)] {
            self.seen = self.seen.max(x.time);
            let e = sum.entry(x.pid).or_default();
            *e = (e.0 + f64::from(x.card), e.1 + 1.0);
        }
        sum.into_iter().map(|(p, (a, n))| (p, a / n)).collect()
    }
    fn memory(&self) -> HashMap<u32, u64> {
        #[repr(C)]
        #[derive(Clone, Copy, Default)]
        struct Used { pid: u32, bytes: u64, part: u32, part_of_part: u32 }
        let Some(f) = self.find(c"nvmlDeviceGetGraphicsRunningProcesses_v3") else { return HashMap::new() };
        let f: extern "C" fn(*mut c_void, *mut u32, *mut Used) -> c_int = unsafe { std::mem::transmute(f) };
        let (mut u, mut n) = ([Used::default(); 256], 256u32);
        if f(self.card, &mut n, u.as_mut_ptr()) != 0 { return HashMap::new() }
        u[..(n as usize).min(256)].iter().filter(|x| x.bytes < 1 << 40).map(|x| (x.pid, x.bytes)).collect()
    }
}

/// Watts of the card with the most memory (some AMD cards only tell the average, others only the moment)
fn watts(drm: &str) -> Option<u64> {
    let number = |p: std::path::PathBuf| fs::read_to_string(p).ok()?.trim().parse::<u64>().ok();
    let cards = fs::read_dir(drm).ok()?.flatten().map(|e| e.path().join("device"));
    let (_, card) = cards.filter_map(|d| Some((number(d.join("mem_info_vram_total"))?, d))).max()?;
    fs::read_dir(card.join("hwmon")).ok()?.flatten().find_map(|h| ["power1_average", "power1_input"].iter().filter_map(|f| number(h.path().join(f))).max()).map(|w| w / 1_000_000)
}

// ---------------------------------------------------------------- which app a process belongs to

/// name, parent, processor time (in 1/100 s), start. The name is in brackets and may hold anything, brackets too
fn stat(t: &str) -> Option<(&str, u32, u64, u64)> {
    let (open, close) = (t.find('(')?, t.rfind(')')?);
    let w: Vec<&str> = t.get(close + 1..)?.split_ascii_whitespace().collect();
    Some((t.get(open + 1..close)?, w.get(1)?.parse().ok()?, w.get(11)?.parse::<u64>().ok()? + w.get(12)?.parse::<u64>().ok()?, w.get(19)?.parse().ok()?))
}

/// systemd writes "-" inside a name as "\x2d"
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("\\x") {
        out.push_str(&rest[..i]);
        match rest.get(i + 2..i + 4).and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(b) => { out.push(b as char); rest = &rest[i + 4..] }
            None => { out.push_str("\\x"); rest = &rest[i + 2..] }
        }
    }
    out + rest
}

#[derive(PartialEq, Debug)]
enum Group { App(String), System(&'static str), Unit(String), Unknown }

/// "0::/user.slice/.../app-org.kde.konsole-4711.scope" -> App("org.kde.konsole")
fn group(path: &str) -> Group {
    let leaf = path.rsplit('/').find(|l| l.ends_with(".scope") || l.ends_with(".service")).unwrap_or("");
    let (name, scope) = leaf.strip_suffix(".scope").map_or_else(|| (leaf.trim_end_matches(".service"), false), |n| (n, true));
    if let Some(n) = name.strip_prefix("app-") {
        // app-NAME@NUMBER.service, app-NAME-NUMBER.scope, with "flatpak" and others in front as "app-flatpak-NAME"
        let n = n.split('@').next().unwrap_or(n);
        let n = if scope { n.rsplit_once('-').filter(|(_, e)| e.chars().all(|c| c.is_ascii_hexdigit())).map_or(n, |x| x.0) } else { n };
        let n = ["flatpak-", "KDE-", "gnome-", "snap-"].iter().find_map(|p| n.strip_prefix(p)).unwrap_or(n);
        return Group::App(plain(n));
    }
    if name.starts_with("plasma-") || path.contains("/session.slice/") && !name.contains("pipewire") && !name.contains("wireplumber") { return Group::System("Desktop") }
    if name.contains("pipewire") || name.contains("wireplumber") { return Group::System("Sound") }
    if name.is_empty() || name == "init" || name.starts_with("session-") || name.starts_with("user@") { return Group::Unknown }
    Group::Unit(plain(name.split('@').next().unwrap_or(name)))
}

/// The name an app has in the start menu
fn menu_name(id: &str) -> Option<String> {
    if id.contains('/') { return None }
    let homes = fs::read_dir("/home").into_iter().flatten().flatten().map(|h| h.path().join(".local/share/applications").to_string_lossy().into_owned());
    let all = ["/usr/local/share/applications", "/usr/share/applications", "/var/lib/flatpak/exports/share/applications"].map(String::from);
    all.into_iter().chain(homes).find_map(|d| {
        read(&format!("{d}/{id}.desktop"))?.lines().find_map(|l| l.strip_prefix("Name=").map(|n| n.trim().to_string()))
    })
}

/// How a service is called when it has no name in a menu
fn service_name(unit: &str) -> String {
    match unit {
        "floppaos-update" | "packagekit" | "pacman" => "System update".into(),
        "NetworkManager" | "systemd-resolved" | "wpa_supplicant" | "iwd" => "Network".into(),
        "baloo_file" | "kde-baloo" => "File search".into(),
        _ => unit.to_string(),
    }
}

struct Proc { born: u64, looks: u8, app: String, group: u64, parent: u32, reaper: bool, cards: Vec<String>, cpu: u64, disk: u64, ram: f64, open: Option<File> }
/// A process and what it used since the last time
struct Used { pid: u32, cpu: u64, disk: u64, ram: f64 }

#[derive(Default)]
struct State {
    known: HashMap<u32, Proc>,
    names: HashMap<String, String>,
    cards: HashMap<String, (u64, u64)>,
    net: Option<Net>,
    net_tried: bool,
    nvidia: Option<Nvidia>,
    nvidia_tried: bool,
    before: HashMap<Key, u64>,
    frames: Option<Frames>,
    frames_tried: bool,
    at: Option<Instant>,
    asked: String,
    answer: String,
    rounds: u32,
}

type Sum = HashMap<String, f64>;
fn quoted(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars().filter(|c| !c.is_control()).take(60) { if matches!(c, '"' | '\\') { o.push('\\') } o.push(c) }
    o + "\""
}
/// The three biggest that are worth a word
fn top(sum: &Sum, least: f64) -> String {
    let mut v: Vec<_> = sum.iter().filter(|(n, x)| **x >= least && !n.is_empty()).collect();
    v.sort_by(|a, b| b.1.total_cmp(a.1).then(a.0.cmp(b.0)));
    format!("[{}]", v.iter().take(3).map(|(n, x)| format!("[{},{}]", quoted(n), (**x * 10.0).round() / 10.0)).collect::<Vec<_>>().join(","))
}

impl State {
    /// Everything that runs now, and whose it is
    fn look(&mut self, disk: bool, ram: bool) -> Vec<Used> {
        use std::os::unix::fs::FileExt;
        let mut buffer = [0u8; 1024];
        let mut old = std::mem::take(&mut self.known);
        let mut out = vec![];
        for e in fs::read_dir("/proc").into_iter().flatten().flatten() {
            let mut fresh_file = None;
            let Some(pid) = e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
            // the file of a process stays open and is read again from its start: half the work of opening it each time. When the
            // process has ended reading fails, also if a new one has its number by now
            let mut before = old.remove(&pid);
            let mut n = before.as_ref().and_then(|p| p.open.as_ref()?.read_at(&mut buffer, 0).ok()).unwrap_or(0);
            if n == 0 {
                before = None;
                let Ok(f) = File::open(format!("/proc/{pid}/stat")) else { continue };
                n = f.read_at(&mut buffer, 0).unwrap_or(0);
                fresh_file = Some(f);
            }
            let t = String::from_utf8_lossy(&buffer[..n]);
            let Some((name, parent, cpu, born)) = stat(&t) else { continue };
            let fresh = before.is_none();
            let mut p = before.unwrap_or(Proc { born, looks: 0, app: String::new(), group: 0, parent, reaper: false, cards: vec![], cpu, disk: 0, ram: 0.0, open: fresh_file });
            // a new process gets its group a moment after its start, and may still turn into another program
            if p.looks < 4 {
                p.looks += 1;
                self.whose(pid, name, &mut p);
            }
            p.parent = parent;
            let io = if disk { read(&format!("/proc/{pid}/io")).map_or(p.disk, |t| t.lines().filter_map(|l| l.strip_prefix("read_bytes: ").or(l.strip_prefix("write_bytes: "))).filter_map(|n| n.parse::<u64>().ok()).sum()) } else { 0 };
            // memory changes slowly: each process every fourth time is enough, new ones at once
            if ram && (fresh || p.ram == 0.0 || (pid + self.rounds) % 4 == 0) {
                // what only this process has; memory shared between processes would be counted several times
                let t = read(&format!("/proc/{pid}/statm")).unwrap_or_default();
                let mut w = t.split_ascii_whitespace().skip(1).filter_map(|n| n.parse::<f64>().ok());
                p.ram = (w.next().unwrap_or(0.0) - w.next().unwrap_or(0.0)).max(0.0) * 4096.0;
            }
            out.push(Used { ram: p.ram, pid, cpu: cpu.saturating_sub(p.cpu), disk: if fresh || p.disk == 0 { 0 } else { io.saturating_sub(p.disk) } });
            (p.cpu, p.disk) = (cpu, io);
            self.known.insert(pid, p);
        }
        out
    }

    fn whose(&mut self, pid: u32, comm: &str, p: &mut Proc) {
        if pid == 2 || p.parent == 2 { p.app = "Linux".into(); return }
        let Some(path) = read(&format!("/proc/{pid}/cgroup")).and_then(|t| t.lines().find_map(|l| l.strip_prefix("0::").map(String::from))) else { return };
        p.group = fs::metadata(format!("/sys/fs/cgroup{path}")).map_or(0, |m| m.ino());
        p.reaper = comm == "reaper" && fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|c| c.split(|b| *b == 0).any(|a| a == b"SteamLaunch"));
        p.app = match group(&path) {
            Group::System(n) => n.into(),
            Group::Unknown => if pid == 1 { "Linux".into() } else { comm.into() },
            Group::App(id) => self.names.entry(id).or_insert_with_key(|id| menu_name(id).unwrap_or_else(|| id.rsplit('.').next().unwrap_or(id).to_string())).clone(),
            Group::Unit(u) => self.names.entry(u).or_insert_with_key(|u| menu_name(u).unwrap_or_else(|| service_name(u))).clone(),
        };
    }

    /// The processes of a Steam game
    fn game(&self) -> HashSet<u32> {
        if !self.known.values().any(|p| p.reaper) { return HashSet::new() }
        self.known.keys().copied().filter(|pid| {
            let mut at = *pid;
            for _ in 0..40 {
                match self.known.get(&at) { Some(p) if p.reaper => return true, Some(p) if p.parent > 1 => at = p.parent, _ => return false }
            }
            false
        }).collect()
    }

    /// AMD and Intel cards: every open connection to the card has a file with what it used. (percent, bytes) for each app
    fn card(&mut self, secs: f64, app: &dyn Fn(&State, u32) -> String) -> (Sum, Sum) {
        let (mut busy, mut memory, mut now, mut seen) = (Sum::new(), Sum::new(), HashMap::new(), HashSet::new());
        let pids: Vec<u32> = self.known.keys().copied().collect();
        for pid in pids {
            // which files are the card's is looked up for new processes and then now and then
            if self.known.get(&pid).is_some_and(|p| p.looks < 4) || (pid + self.rounds) % 20 == 0 {
                let cards = fs::read_dir(format!("/proc/{pid}/fd")).into_iter().flatten().flatten()
                    .filter(|e| fs::read_link(e.path()).is_ok_and(|l| l.starts_with("/dev/dri"))).filter_map(|e| e.file_name().into_string().ok()).collect();
                if let Some(p) = self.known.get_mut(&pid) { p.cards = cards }
            }
            for fd in self.known.get(&pid).map(|p| p.cards.clone()).unwrap_or_default() {
                let Some(t) = read(&format!("/proc/{pid}/fdinfo/{fd}")) else { continue };
                let Some((id, work, all, bytes)) = card_file(&t) else { continue };
                if !seen.insert(id.clone()) { continue } // the same connection, open twice
                let who = app(self, pid);
                if let Some(old) = self.cards.get(&id) {
                    let part = if all > 0 { work.saturating_sub(old.0) as f64 / all.saturating_sub(old.1).max(1) as f64 } else { work.saturating_sub(old.0) as f64 / (secs * 1e9) };
                    *busy.entry(who.clone()).or_default() += (part * 100.0).min(100.0);
                }
                *memory.entry(who).or_default() += bytes as f64;
                now.insert(id, (work, all));
            }
        }
        self.cards = now;
        (busy, memory)
    }

    fn ask(&mut self, what: &str) -> String {
        if self.at.is_some_and(|t| t.elapsed() < FRESH) && self.asked == what { return self.answer.clone() }
        // the first question: nothing to compare with yet, so the second look comes a moment later
        if self.at.is_none() && !what.chars().all(|c| "wf".contains(c)) {
            self.round(what);
            std::thread::sleep(Duration::from_millis(700));
        }
        self.answer = self.round(what);
        self.asked = what.into();
        self.answer.clone()
    }

    fn round(&mut self, what: &str) -> String {
        let want = |c: char| what.contains(c);
        let secs = self.at.replace(Instant::now()).map_or(1.0, |t| t.elapsed().as_secs_f64()).max(0.1);
        self.rounds = self.rounds.wrapping_add(1);
        if what.chars().any(|c| "gvw".contains(c)) && !std::mem::replace(&mut self.nvidia_tried, true) { self.nvidia = Nvidia::start() }
        let watts = if want('w') { self.nvidia.as_ref().and_then(Nvidia::watts).or_else(|| watts("/sys/class/drm")).map(|w| format!("\"watts\":{w}")) } else { None };
        let mut out: Vec<String> = watts.into_iter().collect();
        if want('f') {
            if !std::mem::replace(&mut self.frames_tried, true) {
                self.frames = Frames::start();
                if self.frames.is_none() { eprintln!("the kernel doesn't count pictures: {}", std::io::Error::last_os_error()) }
                std::thread::sleep(Duration::from_millis(400)); // the first question gets an answer too
            }
            if let Some(f) = &mut self.frames { out.push(format!("\"fps\":{:.0}", f.look())) }
        } else if self.frames.as_ref().is_some_and(|f| f.at.elapsed().as_secs() > 10) {
            (self.frames, self.frames_tried) = (None, false); // nobody plays any more: the kernel stops counting
        }
        if what.chars().all(|c| "wf".contains(c)) { return format!("{{{}}}\n", out.join(",")) }
        let used = self.look(want('d'), want('r'));
        let game = self.game();
        let title = if game.is_empty() { String::new() } else { game_name(&read("/run/floppaos-gamemode/status").unwrap_or_default()).unwrap_or("The game".into()) };
        let app = |s: &State, pid: u32| if game.contains(&pid) { title.clone() } else { s.known.get(&pid).map_or(String::new(), |p| p.app.clone()) };
        let sum = |f: &dyn Fn(&Used) -> f64| { let mut m = Sum::new(); for u in &used { *m.entry(app(self, u.pid)).or_default() += f(u) } m };
        if want('c') {
            let cores = std::thread::available_parallelism().map_or(1.0, |n| n.get() as f64);
            out.push(format!("\"cpu\":{}", top(&sum(&|u| u.cpu as f64 / secs / cores), 1.0)));
        }
        if want('r') {
            out.push(format!("\"ram\":{}", top(&sum(&|u| u.ram), 1e8)));
        }
        if want('d') { out.push(format!("\"disk\":{}", top(&sum(&|u| u.disk as f64 / secs), 1e5))) }
        if want('g') || want('v') {
            let (mut busy, mut memory) = self.card(secs, &app);
            if let Some(mut n) = self.nvidia.take() {
                for (pid, x) in n.busy() { *busy.entry(app(self, pid)).or_default() += x }
                for (pid, x) in n.memory() { *memory.entry(app(self, pid)).or_default() += x as f64 }
                self.nvidia = Some(n);
            }
            if want('g') { out.push(format!("\"gpu\":{}", top(&busy, 1.0))) }
            if want('v') { out.push(format!("\"vram\":{}", top(&memory, 5e7))) }
        }
        if want('n') {
            if !std::mem::replace(&mut self.net_tried, true) {
                self.net = Net::start();
                if self.net.is_none() { eprintln!("the kernel doesn't count the internet for each app: {}", std::io::Error::last_os_error()) }
            }
            if let Some(n) = &self.net {
                let now = n.counts();
                let new: Vec<(Key, u64)> = now.iter().map(|(k, v)| (*k, v.saturating_sub(self.before.get(k).copied().unwrap_or(0)))).filter(|x| x.1 > 0).collect();
                let (mut down, mut up) = (Sum::new(), Sum::new());
                let ports = if new.is_empty() { HashSet::new() } else { game_ports(&game) };
                // a group belongs to the app of its oldest process that is not the game
                let mut owner: HashMap<u64, (u64, &str)> = HashMap::new();
                for (pid, p) in &self.known {
                    if game.contains(pid) { continue }
                    let o = owner.entry(p.group).or_insert((u64::MAX, ""));
                    if p.born < o.0 { *o = (p.born, &p.app) }
                }
                for (k, bytes) in new {
                    let who = if ports.contains(&(k.port as u16)) { title.as_str() } else { owner.get(&k.group).map_or("", |o| o.1) };
                    *(if k.up == 1 { &mut up } else { &mut down }).entry(who.to_string()).or_default() += bytes as f64 / secs;
                }
                self.before = now;
                out.push(format!("\"down\":{},\"up\":{}", top(&down, 2000.0), top(&up, 2000.0)));
            }
        }
        format!("{{{}}}\n", out.join(","))
    }
}

/// One connection to the card: (which, work so far, all work possible (0: in nanoseconds), bytes of graphics memory)
fn card_file(t: &str) -> Option<(String, u64, u64, u64)> {
    let field = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)).map(str::trim);
    let number = |l: &str| l.split_once(':').and_then(|(_, v)| v.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0);
    let id = format!("{} {}", field("drm-pdev:").unwrap_or(""), field("drm-client-id:")?);
    // the busiest of its parts (3D, compute, video)
    let ns = t.lines().filter(|l| l.starts_with("drm-engine-") && !l.starts_with("drm-engine-capacity")).map(number).max().unwrap_or(0);
    let cycles = t.lines().filter_map(|l| Some((number(l), field(&format!("drm-total-cycles-{}:", l.strip_prefix("drm-cycles-")?.split(':').next()?))?.parse::<u64>().ok()?))).max();
    let bytes = ["drm-resident-vram", "drm-memory-vram", "drm-total-vram"].iter().find_map(|k| {
        let l = t.lines().find(|l| l.starts_with(k))?;
        Some(number(l) * match l.rsplit(' ').next()? { "KiB" => 1024, "MiB" => 1 << 20, _ => 1 })
    }).unwrap_or(0);
    let (work, all) = cycles.filter(|_| ns == 0).unwrap_or((ns, 0));
    Some((id, work, all, bytes))
}

/// The game's name, from Game Mode. Only the very first word counts: further back stands the last game
fn game_name(t: &str) -> Option<String> {
    let rest = t.strip_prefix("{\"game\":\"")?;
    Some(rest[..rest.find("\",\"")?].replace("\\\"", "\"").replace("\\\\", "\\"))
}

/// The game sits in the same group as Steam: its connections are known by their ports
fn game_ports(game: &HashSet<u32>) -> HashSet<u16> {
    let mine: HashSet<String> = game.iter().flat_map(|p| fs::read_dir(format!("/proc/{p}/fd")).into_iter().flatten().flatten())
        .filter_map(|e| fs::read_link(e.path()).ok()?.to_str()?.strip_prefix("socket:[")?.strip_suffix(']').map(String::from)).collect();
    if mine.is_empty() { return HashSet::new() }
    ["udp", "udp6", "tcp", "tcp6"].iter().filter_map(|f| read(&format!("/proc/net/{f}"))).flat_map(|t| {
        t.lines().skip(1).filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            mine.contains(*w.get(9)?).then(|| u16::from_str_radix(w[1].rsplit(':').next()?, 16).ok()).flatten()
        }).collect::<Vec<_>>()
    }).collect()
}

// ---------------------------------------------------------------- questions and answers

fn serve() {
    // systemd hands over the open socket as number 3
    let door = if std::env::var("LISTEN_FDS").is_ok() { unsafe { UnixListener::from_raw_fd(3) } } else {
        let _ = fs::remove_file(SOCKET);
        match UnixListener::bind(SOCKET) { Ok(l) => l, Err(e) => { eprintln!("{SOCKET}: {e}"); std::process::exit(1) } }
    };
    let mut state = State::default();
    loop {
        let mut p = PollFd { fd: door.as_raw_fd(), events: 1, revents: 0 };
        if unsafe { poll(&mut p, 1, QUIET_MS) } == 0 { return }
        let Ok((mut s, _)) = door.accept() else { continue };
        let _ = s.set_read_timeout(Some(Duration::from_millis(300)));
        let _ = s.set_write_timeout(Some(Duration::from_millis(300)));
        let mut b = [0u8; 16];
        let n = s.read(&mut b).unwrap_or(0);
        // only the known letters, each once, always in the same order
        let what: String = "cgrvndwf".chars().filter(|c| b[..n].contains(&(*c as u8))).collect();
        if !what.is_empty() { let _ = s.write_all(state.ask(&what).as_bytes()); }
    }
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("serve") => serve(),
        Some(what) => {
            let mut t = String::new();
            if let Ok(mut s) = UnixStream::connect(SOCKET) {
                let _ = s.set_read_timeout(Some(Duration::from_secs(4)));
                let _ = s.write_all(what.as_bytes()).and_then(|()| s.read_to_string(&mut t));
            }
            print!("{}", if t.ends_with('\n') { &t } else { "{}\n" });
        }
        None => println!("usage serve | usage cgrvndwf"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn groups() {
        let app = |s: &str| Group::App(s.into());
        let u = "/user.slice/user-1000.slice/user@1000.service/app.slice/";
        assert_eq!(group(&format!("{u}app-org.kde.konsole-4711.scope")), app("org.kde.konsole"));
        assert_eq!(group(&format!("{u}app-floppa\\x2dfiles@3b6f1c0a.service")), app("floppa-files"));
        assert_eq!(group(&format!("{u}app-flatpak-com.discordapp.Discord-88.scope")), app("com.discordapp.Discord"));
        assert_eq!(group(&format!("{u}app-steam@autostart.service")), app("steam"));
        assert_eq!(group("/user.slice/user-1000.slice/user@1000.service/session.slice/plasma-kwin_wayland.service"), Group::System("Desktop"));
        assert_eq!(group("/user.slice/user-1000.slice/user@1000.service/session.slice/pipewire.service"), Group::System("Sound"));
        assert_eq!(group("/system.slice/NetworkManager.service"), Group::Unit("NetworkManager".into()));
        assert_eq!((group("/"), group("/init.scope")), (Group::Unknown, Group::Unknown));
        assert_eq!(plain("a\\x2db\\xzz"), "a-b\\xzz");
    }
    #[test]
    fn a_process() { assert_eq!(stat("7 (a) b (c)) S 5 1 1 0 -1 0 0 0 0 0 30 12 0 0 20 0 1 0 4711 0 0"), Some(("a) b (c)", 5, 42, 4711))) }
    #[test]
    fn cards() {
        let amd = "pos:\t0\ndrm-driver:\tamdgpu\ndrm-client-id:\t42\ndrm-pdev:\t0000:03:00.0\ndrm-total-vram:\t9 MiB\ndrm-memory-vram:\t2048 KiB\ndrm-engine-gfx:\t5000 ns\ndrm-engine-compute:\t70 ns\n";
        assert_eq!(card_file(amd), Some(("0000:03:00.0 42".into(), 5000, 0, 2 << 20)));
        let xe = "drm-client-id:\t7\ndrm-cycles-rcs:\t300\ndrm-total-cycles-rcs:\t9000\ndrm-resident-vram0:\t3 MiB\n";
        assert_eq!(card_file(xe), Some((" 7".into(), 300, 9000, 3 << 20)));
        assert_eq!(card_file("pos:\t0\n"), None);
    }
    #[test]
    fn power_of_the_card() {
        let d = std::env::temp_dir().join(format!("usage-watts-{}", std::process::id()));
        for (card, memory, file) in [("card0", "536870912", "power1_input"), ("card1", "17163091968", "power1_input"), ("card1-DP-1", "", "")] {
            let h = d.join(card).join("device/hwmon/hwmon3");
            fs::create_dir_all(&h).unwrap();
            if !memory.is_empty() { fs::write(d.join(card).join("device/mem_info_vram_total"), memory).unwrap(); fs::write(h.join(file), if card == "card1" { "181000000\n" } else { "9000000\n" }).unwrap() }
        }
        assert_eq!(watts(d.to_str().unwrap()), Some(181));
        assert_eq!(watts("/nowhere"), None);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn the_biggest() {
        let m: Sum = [("a", 1.0), ("b \"x\"", 30.04), ("c", 2.0), ("", 99.0), ("d", 5.0), ("e", 0.5)].map(|(n, x)| (n.to_string(), x)).into();
        assert_eq!(top(&m, 1.0), "[[\"b \\\"x\\\"\",30],[\"d\",5],[\"c\",2]]");
        assert_eq!(top(&Sum::new(), 1.0), "[]");
    }
}
