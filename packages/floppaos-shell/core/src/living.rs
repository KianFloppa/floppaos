// SPDX-License-Identifier: GPL-3.0-or-later
//! The living desktop: time, PC numbers, what plays and the running game on the black desktop, in the looks and with the settings of look/living-desktop.
//! Reads nothing and draws nothing while a window covers it. Which app uses the most, and the graphics card, says /usr/lib/floppaos/usage.
use crate::{Shell, child::Core, desk::rgb, files, paint::{Canvas, Fonts, Rgba}, s};
use resvg::tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Face { Fine, Light, Plain, Bold, Mono }
#[derive(Clone, PartialEq, Debug)]
enum Op {
    /// what, face, size, x, y of the line, 0 begins at x and 1 ends there, colour, all digits equally wide, over 0: only an edge so wide
    Text(String, Face, f32, f32, f32, f32, Rgba, bool, f32),
    Box(f32, f32, f32, f32, f32, Rgba),
    Arrow(f32, f32, f32, bool, Rgba),
    Cover(String, f32, f32, f32, f32, f32),
}
#[derive(Clone, PartialEq, Debug, Default)]
struct Block { w: f32, h: f32, ops: Vec<Op> }
impl Block {
    fn put(&mut self, b: Block, x: f32, y: f32) {
        self.w = self.w.max(x + b.w);
        self.h = self.h.max(y + b.h);
        self.ops.extend(b.ops.into_iter().map(|o| match o {
            Op::Text(t, f, z, a, b, m, c, e, o) => Op::Text(t, f, z, a + x, b + y, m, c, e, o),
            Op::Box(a, b, w, h, r, c) => Op::Box(a + x, b + y, w, h, r, c),
            Op::Arrow(a, b, u, up, c) => Op::Arrow(a + x, b + y, u, up, c),
            Op::Cover(f, a, b, w, h, l) => Op::Cover(f, a + x, b + y, w, h, l),
        }));
    }
    fn empty(&self) -> bool { self.ops.is_empty() }
}
/// One below the other; empty ones take no room
fn below(l: Vec<(Block, f32)>, middle: bool) -> Block {
    let w = l.iter().map(|b| b.0.w).fold(0.0, f32::max);
    let (mut o, mut y) = (Block::default(), 0.0);
    for (b, gap) in l { if b.empty() { continue } if y > 0.0 { y += gap } let (x, h) = (if middle { (w - b.w) / 2.0 } else { 0.0 }, b.h); o.put(b, x, y); y += h }
    o
}
fn beside(l: Vec<Block>, gap: f32) -> Block {
    let h = l.iter().map(|b| b.h).fold(0.0, f32::max);
    let (mut o, mut x) = (Block::default(), 0.0);
    for b in l { if b.empty() { continue } if x > 0.0 { x += gap } let (w, y) = (b.w, (h - b.h) / 2.0); o.put(b, x, y); x += w }
    o
}

#[derive(Default)]
struct Faces { fine: Option<Fonts>, light: Option<Fonts>, plain: Option<Fonts>, bold: Option<Fonts>, mono: Option<Fonts> }
impl Faces {
    fn of(&mut self, f: Face) -> Option<&mut Fonts> {
        let (to, weight, names) = match f { Face::Fine => (&mut self.fine, 200, "Adwaita Sans,Inter,sans"), Face::Light => (&mut self.light, 300, "Adwaita Sans,Inter,sans"), Face::Plain => (&mut self.plain, 400, "Adwaita Sans,Inter,sans"), Face::Bold => (&mut self.bold, 600, "Adwaita Sans,Inter,sans"), Face::Mono => (&mut self.mono, 400, "Noto Sans Mono,monospace") };
        if to.is_none() { *to = Fonts::heavy(names, weight) }
        to.as_mut()
    }
    fn wide(&mut self, t: &str, f: Face, size: f32, even: bool) -> f32 { self.of(f).map_or(0.0, |f| f.wide_as(t, size, even)) }
    fn text(&mut self, t: &str, f: Face, size: f32, c: Rgba, even: bool, edge: f32) -> Block {
        if t.is_empty() { return Block::default() }
        let w = self.wide(t, f, size, even);
        let (up, high) = self.of(f).map_or((0.0, 0.0), |f| f.line(size));
        Block { w, h: high, ops: vec![Op::Text(t.into(), f, size, 0.0, up, 0.0, c, even, edge)] }
    }
    fn cut(&mut self, t: &str, f: Face, size: f32, most: f32) -> String { self.of(f).map_or(String::new(), |f| f.cut(t, size, most)) }
}

#[derive(Clone, PartialEq, Debug, Default)]
struct Num { label: &'static str, text: String, part: f64, color: Option<Rgba>, arrow: Option<(bool, bool)>, who: Vec<(String, String)> }
/// The settings, with what they are when nobody has set them (contents/config/main.xml)
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Want { conf: HashMap<String, String> }
impl Want {
    pub fn new(conf: HashMap<String, String>) -> Want { Want { conf } }
    fn on(&self, k: &str) -> bool { files::yes(self.conf.get(k), ["ShowTime", "ShowDate", "ShowCpu", "ShowGpu", "ShowRam", "ShowGpuTemp", "ShowMusic", "ShowGame", "ShowFps", "ShowPing", "Center", "Move", "Pause"].contains(&k)) }
    fn num(&self, k: &str, or: f32) -> f32 { self.conf.get(k).and_then(|v| v.parse().ok()).unwrap_or(or) }
    fn look(&self) -> &str { self.conf.get("Style").map_or("corner", String::as_str) }
    /// The letters that "usage" is asked with
    fn letters(&self, game: bool) -> String {
        let mut l = String::new();
        if self.on("ShowWho") { for (k, c) in [("ShowCpu", 'c'), ("ShowGpu", 'g'), ("ShowRam", 'r'), ("ShowVram", 'v'), ("ShowNet", 'n'), ("ShowDisk", 'd')] { if self.on(k) { l.push(c) } } }
        if ["ShowGpu", "ShowVram", "ShowGpuTemp", "ShowClock", "ShowPower"].iter().any(|k| self.on(k)) { l.push('a') }
        if self.on("ShowGame") { l.push('s'); if self.on("ShowFps") && game { l.push('f') } }
        l
    }
}

/// How much went through, looked at now and then
#[derive(Default)]
struct Rate { seen: VecDeque<(Instant, u64)> }
impl Rate {
    fn add(&mut self, t: Instant, n: u64) -> Option<f64> {
        if self.seen.back().is_some_and(|l| n < l.1 || t - l.0 > Duration::from_secs(15)) { self.seen.clear() }
        self.seen.push_back((t, n));
        while self.seen.len() > 2 && t - self.seen[1].0 >= Duration::from_secs(5) { self.seen.pop_front(); }
        let d = (t - self.seen[0].0).as_secs_f64();
        (d >= 0.9).then(|| (n - self.seen[0].1) as f64 / d)
    }
}

struct Shown { key: u32, said: u64, at: (f32, f32), size: (f32, f32), off: (f32, f32), from: (f32, f32), glide: Option<Instant>, moved: Instant, spot: (f32, f32), blink: bool }
pub struct Living {
    usage: Core, faces: Faces, shown: HashMap<i64, Shown>, next: Option<Instant>, users: Value, card: Value, mode: Value, net: Value, frames: Option<f64>,
    cpu: Option<(u64, u64)>, load: Option<f64>, down: Rate, up: Rate, disk: Rate, flow: [Option<f64>; 3], song: Value, heard: Instant, cover: Option<(String, Option<Pixmap>)>, asked: bool,
}

fn number(p: impl AsRef<Path>) -> Option<f64> { std::fs::read_to_string(p).ok()?.trim().parse().ok() }
fn cpu_times() -> Option<(u64, u64)> { let t = std::fs::read_to_string("/proc/stat").ok()?; let l: Vec<u64> = t.lines().next()?.split_whitespace().skip(1).take(8).filter_map(|n| n.parse().ok()).collect(); (l.len() > 4).then(|| (l.iter().sum(), l[3] + l[4])) }
fn memory() -> Option<(f64, f64)> { let t = std::fs::read_to_string("/proc/meminfo").ok()?; let of = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)).and_then(|v| v.split_whitespace().next()?.parse::<f64>().ok()).map(|k| k * 1024.0); let all = of("MemTotal:")?; Some((all - of("MemAvailable:")?, all)) }
fn cpu_heat() -> Option<f64> {
    std::fs::read_dir("/sys/class/hwmon").ok()?.flatten().map(|e| e.path()).find(|p| std::fs::read_to_string(p.join("name")).is_ok_and(|n| ["k10temp", "coretemp", "zenpower"].contains(&n.trim()))).and_then(|p| number(p.join("temp1_input"))).map(|t| t / 1000.0)
}
fn cpu_clock() -> Option<f64> { let l: Vec<f64> = std::fs::read_dir("/sys/devices/system/cpu").ok()?.flatten().filter_map(|e| number(e.path().join("cpufreq/scaling_cur_freq"))).collect(); (!l.is_empty()).then(|| l.iter().sum::<f64>() / l.len() as f64 / 1000.0) }
/// All bytes of the real network cards: in, out
fn traffic() -> Option<(u64, u64)> {
    let mut n = (0, 0);
    for e in std::fs::read_dir("/sys/class/net").ok()?.flatten().map(|e| e.path()).filter(|p| p.join("device").exists()) { let of = |f: &str| number(e.join("statistics").join(f)).unwrap_or(0.0) as u64; n.0 += of("rx_bytes"); n.1 += of("tx_bytes") }
    Some(n)
}
fn disks() -> Option<u64> { Some(std::fs::read_dir("/sys/block").ok()?.flatten().map(|e| e.path()).filter(|p| p.join("device").exists()).filter_map(|p| { let t = std::fs::read_to_string(p.join("stat")).ok()?; let l: Vec<u64> = t.split_whitespace().filter_map(|n| n.parse().ok()).collect(); Some((l.get(2)? + l.get(6)?) * 512) }).sum()) }

fn speed(v: f64) -> String { if v < 1e6 { format!("{} KB/s", (v / 1000.0).round()) } else { format!("{:.1} MB/s", v / 1e6) } }
fn percent(v: f64) -> String { format!("{} %", v.round()) }
fn gb(v: f64) -> String { format!("{:.1} GB", v / 1_073_741_824.0) }
fn light(c: [u8; 3], k: f32) -> Rgba { [(f32::from(c[0]) * k) as u8, (f32::from(c[1]) * k) as u8, (f32::from(c[2]) * k) as u8, 255] }
fn hex(t: &str) -> [u8; 3] { rgb(t).unwrap_or([255; 3]) }
fn faint(c: Rgba, a: f32) -> Rgba { [c[0], c[1], c[2], (a * 255.0) as u8] }
fn local() -> (libc::tm, f64) {
    let n = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let t = n.as_secs() as libc::time_t;
    // SAFETY: both live until the call is over
    unsafe { let mut m = std::mem::zeroed(); libc::localtime_r(&t, &mut m); (m, n.as_secs_f64()) }
}
fn played(since: f64, now: f64) -> String { let m = ((now - since) / 60.0).floor() as i64; if since <= 0.0 || m < 1 { String::new() } else if m < 60 { format!("{m} min") } else { format!("{}:{:02} h", m / 60, m % 60) } }

/// What the desktop says about a game: the lines with their lights, and the overclock. From the two files of Game Mode (as Esports.js)
fn signs(mode: &Value, net: &Value) -> (Vec<(String, &'static str)>, String) {
    if mode.is_null() { return (vec![], String::new()) }
    let name = match s(net, "mode") { "both" => Some("GAME AND STREAM"), "game" => Some("GAME ONLY"), "own" => Some("CUSTOM"), _ => None };
    let is = |v: &Value| v.as_f64().is_some_and(|n| n != 0.0) || v == &json!(true) || v.is_object() || v.as_str().is_some_and(|t| !t.is_empty());
    if s(mode, "game").is_empty() { return (name.map(|n| if is(&net["measured"]) { (format!("NETWORK READY: {n}"), "good") } else { ("NETWORK: LINE TEST NEEDED".into(), "wait") }).into_iter().collect(), String::new()) }
    let mut l = vec![];
    if is(&net["shaped"]) { l.push((format!("NETWORK OPTIMIZED: {}", name.unwrap_or("ON")), "good")) }
    match s(&net["ping"], "state") { "stable" => l.push(("CONNECTION STABLE".into(), "good")), "unstable" => l.push(("CONNECTION UNSTABLE".into(), "wait")), "loss" => l.push(("PACKET LOSS".into(), "bad")), "offline" => l.push(("CONNECTION LOST".into(), "bad")), _ => {} }
    if let Some(n) = net["live"].as_f64().filter(|n| *n > 0.0) { l.push((format!("LIVE {n:.1} MBIT/S"), "good")) }
    if is(&net["waiting"]) { l.push(("DOWNLOADS WAIT".into(), "wait")) }
    let t = &mode["tuning"];
    let over = !s(t, "mode").is_empty() && s(t, "mode") != "off" && !is(&t["lact"]) && (is(&t["clocks"]) || t["watts"].as_f64().unwrap_or(0.0) > 0.0);
    let level = ["ULTRA EFFICIENT", "EFFICIENT", "FULL POWER", "OVERCLOCKED", "MAXIMUM OVERCLOCK"];
    (l, if over { t["step"].as_u64().and_then(|n| level.get((n as usize).checked_sub(1)?)).map_or(String::new(), |t| t.to_string()) } else { String::new() })
}

impl Living {
    pub fn new() -> Living {
        Living { usage: Core::idle("/usr/lib/floppaos/usage", "FLOPPAOS_USAGE", vec![]), faces: Faces::default(), shown: HashMap::new(), next: None, users: Value::Null, card: Value::Null, mode: Value::Null, net: Value::Null, frames: None,
            cpu: None, load: None, down: Rate::default(), up: Rate::default(), disk: Rate::default(), flow: [None; 3], song: Value::Null, heard: Instant::now(), cover: None, asked: false }
    }
    pub fn fd(&self) -> i32 { self.usage.fd() }
    pub fn again(&self) -> Option<Instant> { self.shown.values().filter(|s| s.glide.is_some()).map(|_| Instant::now() + Duration::from_millis(80)).next().into_iter().chain(self.next).min() }
    fn in_game(&self) -> bool { !s(&self.mode, "game").is_empty() }

    /// Looks at the PC
    fn measure(&mut self, w: &[Want]) {
        let (t, any) = (Instant::now(), |k: &str| w.iter().any(|w| w.on(k)));
        if any("ShowCpu") && let Some(n) = cpu_times() { if let Some(o) = self.cpu && n.0 > o.0 { self.load = Some((1.0 - (n.1.saturating_sub(o.1)) as f64 / (n.0 - o.0) as f64) * 100.0) } self.cpu = Some(n) }
        if any("ShowNet") && let Some((d, u)) = traffic() { self.flow[0] = self.down.add(t, d); self.flow[1] = self.up.add(t, u) }
        if any("ShowDisk") && let Some(n) = disks() { self.flow[2] = self.disk.add(t, n) }
        let mut l: Vec<char> = w.iter().flat_map(|w| w.letters(self.in_game()).chars().collect::<Vec<_>>()).collect();
        l.sort_unstable();
        l.dedup();
        if !l.contains(&'f') { self.frames = None }
        if !l.is_empty() && !self.usage.runs() { self.usage.start_with(&[&l.into_iter().collect::<String>()]) }
    }
    fn numbers(&self, w: &Want) -> Vec<Num> {
        let k = 0.25 + w.num("Brightness", 75.0) / 100.0 * 0.75;
        let (colorful, many) = (w.on("Colorful"), if w.on("WhoThree") { 3 } else { 1 });
        let color = |l: &str| match l { "CPU" => "#ff9a2e", "GPU" => "#ff5d6c", "RAM" => "#5aa9ff", "VRAM" => "#b58cff", "CPU temp" => "#ffc24a", "GPU temp" => "#ff8a5c", "Down" => "#3ee58f", "Up" => "#4fd8ff", "CPU clock" => "#ffb56b", "GPU clock" => "#ff8f9a", "GPU power" => "#ffd84a", "Disk" => "#9ad0ff", _ => "#f4f4f5" };
        let who = |l: &str| -> Vec<(String, String)> {
            let (key, how): (&str, fn(f64) -> String) = match l { "CPU" => ("cpu", percent), "GPU" => ("gpu", percent), "RAM" => ("ram", gb), "VRAM" => ("vram", gb), "Down" => ("down", speed), "Up" => ("up", speed), "Disk" => ("disk", speed), _ => return vec![] };
            let Some(a) = self.users[key].as_array().filter(|_| w.on("ShowWho")) else { return vec![] };
            // always so many lines, so nothing jumps when an app stops
            let mut o: Vec<_> = a.iter().take(many).map(|a| (a[0].as_str().unwrap_or_default().to_string(), how(a[1].as_f64().unwrap_or(0.0)))).collect();
            o.resize(many, (String::new(), String::new()));
            o
        };
        let mut l = vec![];
        let mut add = |on: bool, label: &'static str, v: Option<f64>, text: &dyn Fn(f64) -> String, part: &dyn Fn(f64) -> f64, arrow: Option<bool>| if on { l.push(Num { label, text: v.map_or("–".into(), text), part: v.map_or(0.0, part), color: colorful.then(|| light(hex(color(label)), k)), arrow: arrow.map(|u| (u, v.is_some_and(|v| v > 20000.0))), who: who(label) }) };
        let c = |k: &str| self.card[k].as_f64();
        let degrees = |v: f64| format!("{} °C", v.round());
        let ghz = |v: f64| format!("{:.2} GHz", v / 1000.0);
        let warm = |v: f64| (v - 25.0) / 70.0;
        if self.in_game() && self.frames.is_some() { add(w.on("ShowFps"), "FPS", self.frames, &|v| format!("{}", v.round()), &|v| v / 240.0, None) }
        add(w.on("ShowCpu"), "CPU", self.load, &percent, &|v| v / 100.0, None);
        add(w.on("ShowGpu"), "GPU", c("busy"), &percent, &|v| v / 100.0, None);
        let ram = if w.on("ShowRam") { memory() } else { None };
        add(w.on("ShowRam"), "RAM", ram.map(|m| m.0), &gb, &|v| v / ram.map_or(1.0, |m| m.1), None);
        add(w.on("ShowVram"), "VRAM", c("used"), &gb, &|v| v / c("total").unwrap_or(f64::MAX), None);
        add(w.on("ShowCpuTemp"), "CPU temp", if w.on("ShowCpuTemp") { cpu_heat() } else { None }, &degrees, &warm, None);
        add(w.on("ShowGpuTemp"), "GPU temp", c("temp"), &degrees, &warm, None);
        add(w.on("ShowClock"), "CPU clock", if w.on("ShowClock") { cpu_clock() } else { None }, &ghz, &|v| v / 6000.0, None);
        add(w.on("ShowClock"), "GPU clock", c("mhz"), &ghz, &|v| v / 3500.0, None);
        add(w.on("ShowPower"), "GPU power", c("watts"), &|v| format!("{} W", v.round()), &|v| v / 350.0, None);
        let ping = self.net["ping"].clone();
        if w.on("ShowPing") && self.in_game() && ping.is_object() {
            let (now, lost) = (ping["now"].as_f64().unwrap_or(0.0), ping["lost"].as_f64().unwrap_or(0.0));
            let tone = |bad: bool, wait: bool| if bad { Some("#ff5c5c") } else if wait { Some("#f5c542") } else if colorful { Some("#3ddc84") } else { None }.map(|c| light(hex(c), k));
            l.push(Num { label: "Ping", text: format!("{} ms", now.round()), part: now / 100.0, color: tone(now > 70.0, now > 35.0), ..Num::default() });
            l.push(Num { label: "Packet loss", text: format!("{lost:.1} %"), part: lost / 5.0, color: tone(lost >= 2.0, lost >= 0.5), ..Num::default() });
        }
        let mut add = |on: bool, label: &'static str, v: Option<f64>, part: f64, arrow: Option<bool>| if on { l.push(Num { label, text: v.map_or("–".into(), speed), part: v.map_or(0.0, |v| v / part), color: colorful.then(|| light(hex(color(label)), k)), arrow: arrow.map(|u| (u, v.is_some_and(|v| v > 20000.0))), who: who(label) }) };
        add(w.on("ShowNet"), "Down", self.flow[0], 25e6, Some(false));
        add(w.on("ShowNet"), "Up", self.flow[1], 5e6, Some(true));
        add(w.on("ShowDisk"), "Disk", self.flow[2], 1e9, None);
        l
    }

    /// Everything that is seen, its corner at 0, 0. free: the desktop without the taskbar
    fn build(&mut self, w: &Want, free: (f32, f32), blink: bool) -> Block {
        let b = w.num("Brightness", 75.0) / 100.0;
        let k = 0.25 + b * 0.75;
        let u = free.0.min(free.1 * 1.7) / 100.0 * w.num("Size", 100.0) / 100.0;
        let z = (u * 1.2).max(12.0);
        let (ink, dim) = ([(255.0 * b) as u8, (255.0 * b * 0.98) as u8, (255.0 * b * 0.95) as u8, 255], [(255.0 * b * 0.58) as u8, (255.0 * b * 0.565) as u8, (255.0 * b * 0.545) as u8, 255]);
        let line = light(w.conf.get("Color").and_then(|c| rgb(c)).unwrap_or([245, 130, 32]), k);
        let tone = |t: &str| light(hex(match t { "good" => "#3ddc84", "wait" => "#f5c542", _ => "#ff5c5c" }), k);
        let (m, now) = local();
        let time = if w.on("ShowTime") { format!("{:02}:{:02}", m.tm_hour, m.tm_min) } else { String::new() };
        let day = if w.on("ShowDate") { format!("{} {} {}", ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"][m.tm_wday.clamp(0, 6) as usize], m.tm_mday, ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][m.tm_mon.clamp(0, 11) as usize]) } else { String::new() };
        let list = self.numbers(w);
        let (lights, over) = if w.on("ShowGame") { signs(&self.mode, &self.net) } else { (vec![], String::new()) };
        let game = if w.on("ShowGame") { s(&self.mode, "game").to_string() } else { String::new() };
        let long = if game.is_empty() { String::new() } else { played(self.mode["since"].as_f64().unwrap_or(0.0), now) };
        let song = if w.on("ShowMusic") && self.song["there"] == true { self.song.clone() } else { Value::Null };
        let at = { let p = song["position"].as_f64().unwrap_or(0.0); if song["status"] == "playing" { p + self.heard.elapsed().as_millis() as f64 * song["rate"].as_f64().unwrap_or(1.0) } else { p } };
        let part = song["length"].as_f64().filter(|l| *l > 0.0).map(|l| (at / l).clamp(0.0, 1.0) as f32);
        let words = (if s(&song, "title").is_empty() { s(&song, "name") } else { s(&song, "title") }.to_string(), s(&song, "artist").to_string());
        let f = &mut self.faces;
        if w.look() == "console" { return console(f, &list, (time, day), (game, long, over), &lights, if song.is_null() { None } else { Some((words, part)) }, (z * 1.05).round(), (line, ink, dim), &tone, blink) }

        let wide = ["clock", "outline"].contains(&w.look());
        // GAME MODE ON, the lights of the network, the game and how long
        let playing = {
            let dot = |r: f32, c: Rgba| Block { w: r, h: r, ops: vec![Op::Box(0.0, 0.0, r, r, r / 2.0, c)] };
            let head = if game.is_empty() { Block::default() } else { let o = f.text(&spaced(&over), Face::Bold, z, dim, false, 0.0); beside(vec![dot(z * 0.55, line), f.text(&spaced("GAME MODE ON"), Face::Bold, z, line, false, 0.0), o], z * 0.5) };
            let l: Vec<Block> = lights.iter().map(|(t, g)| beside(vec![dot(z * 0.4, tone(g)), f.text(t, Face::Plain, z * 0.86, if *g == "good" { ink } else { tone(g) }, true, 0.0)], z * 0.5)).collect();
            let l = if wide { beside(l, z * 1.6) } else { below(l.into_iter().map(|b| (b, z * 0.3)).collect(), false) };
            let t = f.text(&[game.as_str(), long.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("  "), Face::Plain, z, dim, true, 0.0);
            below(vec![(head, 0.0), (l, z * 0.35), (t, z * 0.35)], wide)
        };
        let music = if song.is_null() { Block::default() } else {
            let c = &song["cover"];
            let (cw, ch) = if c.is_object() { let h = (z * 3.4).round(); let r = c["width"].as_f64().unwrap_or(1.0) as f32 / (c["height"].as_f64().unwrap_or(1.0) as f32).max(1.0); ((h * r.min(1.8)).round(), h) } else { (0.0, 0.0) };
            let room = z * 24.0 - if cw > 0.0 { cw + z * 0.8 } else { 0.0 };
            let (a, by) = (f.cut(&words.0, Face::Plain, z, room), f.cut(&words.1, Face::Plain, z * 0.86, room));
            let w = f.wide(&a, Face::Plain, z, false).max(f.wide(&by, Face::Plain, z * 0.86, false)).max(z * 11.0).min(room);
            let thin = (z / 14.0).round().max(1.0);
            let bar = part.map_or(Block::default(), |p| Block { w, h: thin, ops: vec![Op::Box(0.0, 0.0, w, thin, 0.0, faint(dim, 0.3)), Op::Box(0.0, 0.0, (w * p).round(), thin, 0.0, line)] });
            let t = below(vec![(f.text(&a, Face::Plain, z, if song["status"] == "playing" { ink } else { faint(ink, 0.7) }, false, 0.0), 0.0), (f.text(&by, Face::Plain, z * 0.86, dim, false, 0.0), (z * 0.2).round()), (bar, z * 0.65)], false);
            let p = if cw > 0.0 { Block { w: cw, h: ch, ops: vec![Op::Cover(s(c, "file").into(), 0.0, 0.0, cw, ch, 0.35 + b * 0.65)] } } else { Block::default() };
            beside(vec![p, t], z * 0.8)
        };
        let apps = list.iter().map(|n| n.who.len()).max().unwrap_or(0) as f32;
        let columns = (list.len() as f32 * z * (2.7 + if apps > 0.0 { 0.3 + apps * 1.05 } else { 0.0 }) / (free.1 * 0.52)).ceil().max(1.0);
        let tall = { let (gap, one, sp) = (if columns > 1.0 { z * 1.4 } else { 0.0 }, z * if apps > 0.0 { 13.0 } else { 10.0 }, (z * 0.7).round()); move |f: &mut Faces| numbers(f, &list, &Flow { bars: true, one, gap, space: sp, wide: columns * (one + gap + sp) + 1.0, middle: false, z, line, ink, dim }) };
        let has = !song.is_null();
        match w.look() {
            "clock" => {
                let n = { let l = self.numbers(w); let f = &mut self.faces; let (one, sp) = (z * 11.0, z * 2.2); let c = (if l.len() > 12 { 6 } else if l.len() > 8 { 5 } else { 4 }).min(l.len().max(1)) as f32; numbers(f, &l, &Flow { bars: true, one, gap: 0.0, space: sp, wide: (free.0 * 0.9).min(c * (one + sp) - sp + 1.0), middle: w.on("Center"), z, line, ink, dim }) };
                let f = &mut self.faces;
                below(vec![(f.text(&time, Face::Fine, u * 16.0, ink, true, 0.0), 0.0), (f.text(&day, Face::Plain, z, dim, false, 0.0), u * 1.2), (playing, u * 1.2), (music, u * 1.2), (n, u * (2.4 + if has { 0.8 } else { 3.0 }))], true)
            }
            "outline" => {
                let n = { let l = self.numbers(w); numbers(&mut self.faces, &l, &Flow { bars: false, one: 0.0, gap: 0.0, space: z * 2.0, wide: free.0 * 0.9, middle: w.on("Center"), z, line, ink, dim }) };
                let (f, g) = (&mut self.faces, u * if has { 0.9 } else { 1.5 });
                below(vec![(f.text(&time, Face::Plain, u * 24.0, ink, true, (u * 0.1).max(1.0)), 0.0), (f.text(&day, Face::Plain, z, dim, false, 0.0), g), (n, g), (music, g), (playing, g)], true)
            }
            "wander" => { let g = (z * 0.9).round(); below(vec![(f.text(&time, Face::Light, (z * 4.4).round(), ink, true, 0.0), 0.0), (f.text(&day, Face::Plain, z, dim, false, 0.0), g), (playing, g), (music, g), (tall(f), g)], false) }
            _ => {
                let t = f.text(&time, Face::Light, (z * 3.2).round(), ink, true, 0.0);
                let d = f.text(&day, Face::Plain, z, dim, false, 0.0);
                let mut row = Block::default();
                let (x, y) = (if t.empty() { 0.0 } else { t.w + z * 0.8 }, if t.empty() { 0.0 } else { t.h * 0.8 - d.h * 0.8 });
                row.put(t, 0.0, 0.0);
                if !d.empty() { row.put(d, x, y) }
                let g = (z * 1.3).round();
                below(vec![(playing, 0.0), (music, g), (row, g), (tall(f), g)], false)
            }
        }
    }
    fn draw(&mut self, b: &Block, scale: f32, theme: &mut crate::theme::Theme) -> Option<Pixmap> {
        let mut p = Some(Pixmap::new(((b.w * scale).ceil() as u32).max(1), ((b.h * scale).ceil() as u32).max(1))?);
        for o in &b.ops {
            if let Op::Cover(file, ..) = o && self.cover.as_ref().is_none_or(|c| c.0 != *file) { self.cover = Some((file.clone(), image::open(file).ok().and_then(|i| { let i = i.into_rgba8(); let size = resvg::tiny_skia::IntSize::from_wh(i.width(), i.height())?; Pixmap::from_vec(i.into_raw(), size) }))) }
            let cover = self.cover.as_ref().and_then(|c| c.1.as_ref());
            let Some(fonts) = self.faces.of(if let Op::Text(_, f, ..) = o { *f } else { Face::Plain }) else { continue };
            let mut c = Canvas { p: p.take()?, s: scale, fonts, theme };
            match o {
                Op::Text(t, _, size, x, y, m, ink, even, edge) if *edge <= 0.0 => c.write(t, *size, *x, *y, *m, *ink, *even),
                Op::Text(t, _, size, x, y, m, ink, even, edge) => { let whole = std::mem::replace(&mut c.p, Pixmap::new(b.w.mul_add(scale, 1.0) as u32, (size * 1.5 * scale) as u32)?); c.write(t, *size, *x, size * 1.1, *m, *ink, *even); let o = outline(&c.p, edge * scale, *ink); c.p = whole; c.p.draw_pixmap(0, ((y - size * 1.1) * scale).round() as i32, o.as_ref(), &PixmapPaint::default(), Transform::identity(), None) }
                Op::Box(x, y, w, h, r, ink) => c.shape(*x, *y, *w, *h, *r, *ink),
                Op::Arrow(x, y, u, up, ink) => c.arrow(*x, *y, *u, *up, *ink),
                Op::Cover(_, x, y, w, h, l) => if let Some(i) = cover { let k = (h * scale / i.height() as f32).max(w * scale / i.width() as f32); let (iw, ih) = ((w * scale / k) as u32, (h * scale / k) as u32); if let Some(r) = resvg::tiny_skia::IntRect::from_xywh(((i.width() - iw.min(i.width())) / 2) as i32, ((i.height() - ih.min(i.height())) / 2) as i32, iw.clamp(1, i.width()), ih.clamp(1, i.height())) && let Some(i) = i.clone_rect(r) { c.p.draw_pixmap(0, 0, i.as_ref(), &PixmapPaint { opacity: *l, quality: FilterQuality::Bicubic, ..PixmapPaint::default() }, Transform::from_row(k, 0.0, 0.0, k, x * scale, y * scale), None) } },
            }
            p = Some(c.p);
        }
        p
    }
}
fn spaced(t: &str) -> String { t.chars().map(|c| c.to_string()).collect::<Vec<_>>().join("\u{200a}") }
/// Only the edge of the letters
fn outline(p: &Pixmap, r: f32, c: Rgba) -> Pixmap {
    let (w, h, r) = (p.width() as i32, p.height() as i32, r.max(1.0));
    let a: Vec<u8> = p.data().chunks_exact(4).map(|p| p[3]).collect();
    let n = r.ceil() as i32;
    let disc: Vec<(i32, i32)> = (-n..=n).flat_map(|y| (-n..=n).map(move |x| (x, y))).filter(|(x, y)| ((x * x + y * y) as f32).sqrt() <= r + 0.3).collect();
    let mut o = Pixmap::new(p.width(), p.height()).expect("the same size");
    for (i, d) in o.data_mut().chunks_exact_mut(4).enumerate() {
        let (x, y, own) = (i as i32 % w, i as i32 / w, u32::from(a[i]));
        if own == 255 { continue }
        let mut near = 0;
        for (dx, dy) in &disc { let (x, y) = (x + dx, y + dy); if x >= 0 && y >= 0 && x < w && y < h { near = near.max(a[(y * w + x) as usize]); if near == 255 { break } } }
        let e = u32::from(near) * (255 - own) / 255;
        for i in 0..3 { d[i] = (u32::from(c[i]) * e / 255) as u8 }
        d[3] = e as u8;
    }
    o
}

struct Flow { bars: bool, one: f32, gap: f32, space: f32, wide: f32, middle: bool, z: f32, line: Rgba, ink: Rgba, dim: Rgba }
/// The numbers, as a list with thin bars or as one row
fn numbers(f: &mut Faces, l: &[Num], o: &Flow) -> Block {
    let z = o.z;
    let one = |f: &mut Faces, n: &Num| -> Block {
        let (label, value) = (f.text(n.label, Face::Plain, z, o.dim, false, 0.0), f.text(&n.text, Face::Plain, z, o.ink, true, 0.0));
        let w = if o.bars { o.one } else { (label.w + value.w + z * if n.arrow.is_some() { 1.7 } else { 0.5 }).max(if n.who.is_empty() { 0.0 } else { z * 9.0 }) };
        let own = (label.h + if o.bars { z * 0.65 } else { 0.0 }).round();
        let mut b = Block { w, h: own, ops: vec![] };
        if let Some((up, busy)) = n.arrow { b.ops.push(Op::Arrow(label.w + z * 0.35, (label.h - z * 1.1) / 2.0, z, up, faint(n.color.unwrap_or(o.line), if busy { 1.0 } else { 0.35 }))) }
        let x = w - value.w;
        b.put(label, 0.0, 0.0);
        b.put(value, x, 0.0);
        if o.bars { let h = (z / 14.0).round().max(1.0); b.ops.push(Op::Box(0.0, own - h, w, h, 0.0, faint(o.dim, 0.3))); b.ops.push(Op::Box(0.0, own - h, w * n.part.clamp(0.0, 1.0) as f32, h, 0.0, n.color.unwrap_or(o.line))) }
        let mut y = own + (z * 0.3).round();
        for (who, much) in &n.who {
            let much = f.text(much, Face::Plain, z * 0.8, o.dim, true, 0.0);
            let who = f.cut(who, Face::Plain, z * 0.8, w - much.w - z * 0.4);
            let who = f.text(&who, Face::Plain, z * 0.8, o.dim, false, 0.0);
            let x = w - much.w;
            b.put(who, 0.0, y);
            b.put(much, x, y);
            y += f.of(Face::Plain).map_or(z, |f| f.line(z * 0.8).1);
        }
        if !n.who.is_empty() { b.h = y + (z * 0.4).round() }
        b
    };
    let (mut rows, mut row, mut x): (Vec<Vec<Block>>, Vec<Block>, f32) = (vec![], vec![], 0.0);
    for n in l { let b = one(f, n); if !row.is_empty() && x + b.w > o.wide { rows.push(std::mem::take(&mut row)); x = 0.0 } x += b.w + o.gap + o.space; row.push(b) }
    if !row.is_empty() { rows.push(row) }
    below(rows.into_iter().map(|r| (beside_top(r, o.gap + o.space), o.space)).collect(), o.middle)
}
fn beside_top(l: Vec<Block>, gap: f32) -> Block { let (mut o, mut x) = (Block::default(), 0.0); for b in l { let w = b.w; o.put(b, x, 0.0); x += w + gap } o }

/// The look "Console": everything as lines of a terminal
#[allow(clippy::too_many_arguments)]
fn console(f: &mut Faces, l: &[Num], (time, day): (String, String), (game, long, over): (String, String, String), lights: &[(String, &'static str)], song: Option<((String, String), Option<f32>)>, z: f32, (line, ink, dim): (Rgba, Rgba, Rgba), tone: &dyn Fn(&str) -> Rgba, blink: bool) -> Block {
    let mut rows: Vec<Block> = vec![];
    let row = |f: &mut Faces, name: &str, l: &[(String, Rgba)]| -> Block {
        let mut b = Block::default();
        let mut x = 0.0;
        if !name.is_empty() { b.put(f.text(&name.to_lowercase(), Face::Mono, z, dim, false, 0.0), 0.0, 0.0) }
        if name != "\u{1}" { x = z * 7.2 }
        for (t, c) in l { let t = f.text(t, Face::Mono, z, *c, false, 0.0); let w = t.w; if !t.empty() { b.put(t, x, 0.0) } x += w }
        b
    };
    let gauge = |p: f64, c: Rgba| { let n = (p.clamp(0.0, 1.0) * 20.0).round() as usize; vec![("[".to_string(), dim), ("#".repeat(n), c), (".".repeat(20 - n), faint(dim, 0.45)), ("]".to_string(), dim)] };
    let head = |f: &mut Faces, t: &str| { let mut b = Block::default(); let mut x = 0.0; for (t, c) in [("floppaos", line), (" ~ $ ", dim), (t, ink)] { let t = f.text(t, Face::Mono, z, c, false, 0.0); let w = t.w; b.put(t, x, 0.0); x += w } (b, x) };
    rows.push(head(f, "status").0);
    if !time.is_empty() || !day.is_empty() { rows.push(row(f, "time", &[(if time.is_empty() { String::new() } else { time + "  " }, ink), (day, dim)])) }
    for n in l {
        let mut b = gauge(n.part, n.color.unwrap_or(line));
        b.push((format!("{:>11}", n.text), ink));
        b.push((format!("  {}", n.who.iter().filter(|w| !w.0.is_empty()).map(|w| format!("{} {}", w.0.chars().take(24).collect::<String>(), w.1)).collect::<Vec<_>>().join("   ")), dim));
        rows.push(row(f, n.label, &b));
    }
    if let Some(((a, b), p)) = song { let mut g = p.map_or(vec![], |p| gauge(p.into(), line)); let t = [a, b].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("  "); g.push((format!(" {}", f.cut(&t, Face::Mono, z, z * 34.0)), ink)); rows.push(row(f, "music", &g)) }
    if !game.is_empty() { rows.push(row(f, "game", &[("GAME MODE ON".into(), line), (format!("  {}  {long}", game), ink), (format!("  {over}"), dim)])) }
    for (i, (t, g)) in lights.iter().enumerate() { rows.push(row(f, if i == 0 { "network" } else { "" }, &[(t.clone(), tone(g))])) }
    let (mut b, x) = head(f, "");
    if blink { b.put(Block { w: z * 0.55, h: z * 1.15, ops: vec![Op::Box(0.0, 0.0, z * 0.55, z * 1.15, 0.0, ink)] }, x, 0.0) }
    rows.push(b);
    below(rows.into_iter().map(|b| (b, (z * 0.45).round())).collect(), false)
}

impl Shell {
    /// What is wanted on each monitor, and what it would be if a window did not cover it
    fn living(&self) -> Vec<(usize, Want, bool)> {
        self.desk.living().into_iter().map(|(n, w)| {
            let name = self.ui.monitors.iter().find(|m| m.0 == self.desk.monitor(n)).map(|m| m.1.name.clone()).unwrap_or_default();
            let d = self.state["screens"].as_array().into_iter().flatten().find(|m| m["name"] == *name).map_or(&self.state["desktop"], |m| &m["desktop"]);
            let covered = w.on("Pause") && self.apps().iter().flat_map(|a| a["windows"].as_array().into_iter().flatten()).any(|x| x["screen"] == *name && x["minimized"] != true && (x["fullscreen"] == true || x["maximized"] == true) && (x["allDesktops"] == true || x["desktops"].as_array().is_none_or(|l| l.is_empty() || l.contains(d))));
            (n, w, covered)
        }).collect()
    }
    /// Is it time? Also after windows have changed
    pub fn live(&mut self, t: Instant) {
        let l = self.living();
        if l.is_empty() && self.alive.shown.is_empty() { self.alive.next = None; return }
        let ids: Vec<i64> = l.iter().map(|x| self.desk.screen(x.0)).collect();
        for (_, s) in self.alive.shown.extract_if(|k, _| !ids.contains(k)).collect::<Vec<_>>() { self.ui.close(s.key) }
        let open: Vec<(usize, Want)> = l.into_iter().filter(|x| !x.2).map(|x| (x.0, x.1)).collect();
        if open.is_empty() { self.alive.next = None; for s in self.alive.shown.values_mut() { s.glide = None } return }
        if self.alive.next.is_none_or(|n| n <= t) {
            self.alive.measure(&open.iter().map(|x| x.1.clone()).collect::<Vec<_>>());
            let wait = if self.alive.load.is_none() && self.alive.cpu.is_some() { 900 } else if self.alive.in_game() { 2500 } else if open.iter().any(|x| x.1.look() == "console") { 800 } else { 2500 };
            self.alive.next = Some(t + Duration::from_millis(wait));
            if !self.alive.asked && open.iter().any(|x| x.1.on("ShowMusic")) { self.alive.asked = true; self.parts.act("player", &json!(["open"])) }
            if self.alive.song["there"] == true && self.alive.song["cover"].is_null() { self.parts.act("player", &json!(["open"])) }
            for (n, w) in &open { self.live_draw(*n, w, t) }
        }
        self.live_move(t);
    }
    fn live_draw(&mut self, n: usize, w: &Want, t: Instant) {
        let (id, base, free, scale) = self.desk.place(n);
        if free.0 <= 0.0 { return }
        let game = self.alive.in_game();
        let blink = self.alive.shown.get(&id).is_none_or(|s| !s.blink || game);
        let b = self.alive.build(w, free, blink);
        let said = { use std::hash::{Hash, Hasher}; let mut h = std::collections::hash_map::DefaultHasher::new(); format!("{b:?}{scale}").hash(&mut h); h.finish() };
        let key = match self.alive.shown.get(&id) { Some(s) => s.key, None => {
            let key = self.ui.on(base, (0, 0));
            self.ui.lowest(key);
            self.alive.shown.insert(id, Shown { key, said: 0, at: (-1.0, -1.0), size: (0.0, 0.0), off: (0.0, 0.0), from: (0.0, 0.0), glide: None, moved: t, spot: (0.72, 0.4), blink }); key
        } };
        let size = (b.w.ceil().min(free.0), b.h.ceil().min(free.1));
        let Some(s) = self.alive.shown.get_mut(&id) else { return };
        s.blink = blink;
        // once a minute everything glides to a slightly different place
        if w.on("Move") && t - s.moved >= Duration::from_secs(60) {
            s.moved = t;
            let mut r = [0u8; 4];
            // SAFETY: room for four bytes
            unsafe { libc::getrandom(r.as_mut_ptr().cast(), 4, 0); }
            let r = [0, 2].map(|i| f32::from(u16::from_ne_bytes([r[i], r[i + 1]])) / 65535.0);
            (s.from, s.off, s.glide) = (s.now(t), ((r[0] * 2.0 - 1.0) * free.0 * 0.02, (r[1] * 2.0 - 1.0) * free.1 * 0.02), Some(t));
            if w.look() == "wander" { s.spot = (r[1], r[0]) }
        }
        if s.said == said { return }
        let steps = { let (mut a, mut b) = ((scale * 120.0).round() as u32, 120); while b != 0 { (a, b) = (b, a % b) } (120 / a) as f32 };
        let size = ((size.0 / steps).ceil() * steps, (size.1 / steps).ceil() * steps);
        let Some(p) = self.alive.draw(&Block { w: size.0, h: size.1, ops: b.ops }, scale, &mut self.theme) else { return };
        let Some(s) = self.alive.shown.get_mut(&id) else { return };
        (s.size, s.at) = (size, (-1.0, -1.0));
        self.ui.lay(key, (0, 0), (size.0 as u32, size.1 as u32));
        if self.ui.show(key, p.data(), 0, p.width(), true).is_ok_and(|x| x.is_some()) { s.said = said }
    }
    fn live_move(&mut self, t: Instant) {
        for (n, w) in self.desk.living() {
            let (id, base, free, _) = self.desk.place(n);
            let Some(s) = self.alive.shown.get_mut(&id) else { continue };
            let u = free.0.min(free.1 * 1.7) / 100.0 * w.num("Size", 100.0) / 100.0;
            let (edge, off, place) = (u * 3.4, s.now(t), w.num("Place", 0.0) as i32);
            if s.glide.is_some_and(|g| t - g >= Duration::from_secs(4)) { s.glide = None }
            let (x, y) = match w.look() {
                "clock" | "outline" => ((free.0 - s.size.0) / 2.0, (free.1 - s.size.1) / 2.0),
                "wander" => (free.0 * 0.04 + s.spot.0 * (free.0 * 0.92 - s.size.0).max(0.0), free.1 * 0.05 + s.spot.1 * (free.1 * 0.9 - s.size.1).max(0.0)),
                "console" => (edge, free.1 - s.size.1 - edge),
                _ => (if place % 2 == 1 { free.0 - s.size.0 - edge } else { edge }, if place > 1 { edge } else { free.1 - s.size.1 - edge }),
            };
            let at = ((x + off.0).round().max(0.0), (y + off.1).round().max(0.0));
            if at != s.at { s.at = at; let (k, size) = (s.key, (s.size.0 as u32, s.size.1 as u32)); self.ui.lay(k, (at.0 as i32, at.1 as i32), size); self.ui.settle(base) }
        }
    }
    pub fn heard_usage(&mut self) {
        for v in self.alive.usage.hear() {
            if let Some(f) = v.get("fps") { self.alive.frames = f.as_f64() }
            else if v.get("power").is_some() { self.alive.mode = v }
            else if v.get("shaped").is_some() { self.alive.net = v }
            else { if let Some(c) = v.get("card") { self.alive.card = c.clone() } self.alive.users = v }
        }
    }
    /// A song began, stopped or jumped
    pub fn live_song(&mut self) {
        let v = &self.parts.state_of("player")["now"];
        if *v != self.alive.song { let other = v["title"] != self.alive.song["title"] || v["status"] != self.alive.song["status"] || v["cover"] != self.alive.song["cover"]; self.alive.song = v.clone(); self.alive.heard = Instant::now(); if other && self.alive.next.is_some() { self.alive.next = Some(Instant::now()) } }
    }
}
impl Shown {
    /// Where it is on its way, slow at both ends
    fn now(&self, t: Instant) -> (f32, f32) {
        let Some(g) = self.glide else { return self.off };
        let k = ((t - g).as_secs_f32() / 4.0).min(1.0);
        let k = (1.0 - (k * std::f32::consts::PI).cos()) / 2.0;
        (self.from.0 + (self.off.0 - self.from.0) * k, self.from.1 + (self.off.1 - self.from.1) * k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words() {
        assert_eq!((speed(900_000.0), speed(3_140_000.0), gb(8_589_934_592.0), percent(31.6)), ("900 KB/s".into(), "3.1 MB/s".into(), "8.0 GB".into(), "32 %".into()));
        assert_eq!((played(0.0, 9e9), played(1000.0, 1030.0), played(1000.0, 1600.0), played(1000.0, 8500.0)), (String::new(), String::new(), "10 min".into(), "2:05 h".into()));
        let mode = json!({"power": 1, "game": "THE FINALS", "tuning": {"mode": "on", "clocks": true, "step": 4}});
        let net = json!({"shaped": true, "mode": "both", "ping": {"state": "loss"}, "live": 8.04, "waiting": false});
        assert_eq!(signs(&mode, &net), (vec![("NETWORK OPTIMIZED: GAME AND STREAM".into(), "good"), ("PACKET LOSS".into(), "bad"), ("LIVE 8.0 MBIT/S".into(), "good")], "OVERCLOCKED".into()));
        assert_eq!(signs(&json!({"power": 1, "game": ""}), &json!({"shaped": false, "mode": "game", "measured": 1})).0[0].0, "NETWORK READY: GAME ONLY");
        assert_eq!(signs(&Value::Null, &net).0, vec![]);
    }
    #[test]
    fn rates() {
        let (mut r, t) = (Rate::default(), Instant::now());
        assert_eq!(r.add(t, 1000), None);
        assert_eq!(r.add(t + Duration::from_secs(2), 3000), Some(1000.0));
        // another network: from the beginning
        assert_eq!(r.add(t + Duration::from_secs(4), 10), None);
    }
    #[test]
    fn letters() {
        let w = |l: &[(&str, &str)]| Want::new(l.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect());
        assert_eq!((w(&[]).letters(false), w(&[]).letters(true)), ("as".into(), "asf".into()));
        assert_eq!(w(&[("ShowWho", "true"), ("ShowGame", "false"), ("ShowGpu", "false"), ("ShowGpuTemp", "false")]).letters(true), "cr");
    }
}
