// DPI and polling rate of a Logitech mouse, asked and changed in the mouse itself (Logitech's HID++ 2.0). For System Settings, Mouse; it takes
// the place of Solaar, a Python program that stayed in memory for this. Only std, one file, no root: works on any Linux.
//   floppaos-mouse get | dpi NUMBER | rate NAME   every call prints the state as JSON; a change is kept in ~/.config/floppaos/logitech
//   floppaos-mouse stay                           at login: puts the kept values back, also after the mouse was switched off. Ends when nothing is kept
// The mouse needs to be readable (70-floppaos-logitech.rules). SPDX-License-Identifier: GPL-3.0-or-later
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::{fd::AsRawFd, unix::fs::OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{env, thread};

const DPI: u16 = 0x2201;
const DPI_EXTENDED: u16 = 0x2202;
const RATE: u16 = 0x8060;
const RATE_EXTENDED: u16 = 0x8061;
const PROFILES: u16 = 0x8100;
const NAME: u16 = 0x0005;
const RATES: [&str; 8] = ["1ms", "2ms", "3ms", "4ms", "5ms", "6ms", "7ms", "8ms"];
const RATES_EXTENDED: [&str; 7] = ["8ms", "4ms", "2ms", "1ms", "500us", "250us", "125us"];
/// Every question carries this number, so its answer is not mistaken for one to another program
const OURS: u8 = 0x0b;
type Answer = [u8; 16];

/// Why there was no answer. Receiver: the thing behind the file is no mouse but a receiver, which speaks the older language
#[derive(Debug, PartialEq, Clone, Copy)]
enum No { Receiver, Refused, Silent }

trait Wire { fn ask(&self, to: u8, feature: u8, function: u8, data: &[u8]) -> Result<Answer, No>; }

#[repr(C)]
struct PollFd { fd: i32, events: i16, seen: i16 }
unsafe extern "C" {
    fn poll(fds: *mut PollFd, n: u64, ms: i32) -> i32;
    fn socket(domain: i32, kind: i32, protocol: i32) -> i32;
    fn bind(fd: i32, address: *const [u32; 3], len: u32) -> i32;
}
/// Waits until there is something to read
fn ready(fd: i32, wait: Duration) -> bool {
    let mut p = PollFd { fd, events: 1, seen: 0 };
    (unsafe { poll(&mut p, 1, wait.as_millis().min(i32::MAX as u128) as i32) }) > 0 && p.seen & 1 != 0
}

struct Node(File);
impl Wire for Node {
    fn ask(&self, to: u8, feature: u8, function: u8, data: &[u8]) -> Result<Answer, No> {
        let mut m = [0u8; 20];
        (m[0], m[1], m[2], m[3]) = (0x11, to, feature, function << 4 | OURS);
        m[4..4 + data.len()].copy_from_slice(data);
        let mut b = [0u8; 64];
        while ready(self.0.as_raw_fd(), Duration::ZERO) && (&self.0).read(&mut b).is_ok_and(|n| n > 0) {}   // what came before
        (&self.0).write_all(&m).map_err(|_| No::Silent)?;
        let end = Instant::now() + Duration::from_millis(if feature == 0 { 500 } else { 1200 });
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            if !ready(self.0.as_raw_fd(), left) { break }
            let Ok(n) = (&self.0).read(&mut b) else { return Err(No::Silent) };
            if let Some(a) = answer(&b[..n], &m) { return a }
        }
        Err(No::Silent)
    }
}
/// Is this the answer to that question? The mouse's movements come through the same file
fn answer(b: &[u8], m: &[u8; 20]) -> Option<Result<Answer, No>> {
    if b.len() < 7 || !matches!(b[0], 0x10 | 0x11) || b[1] != m[1] && b[1] != m[1] ^ 0xff { return None }
    if b[2] == 0x8f && b[3..5] == m[2..4] { return Some(Err(if m[1] == 0xff && b[5] == 1 { No::Receiver } else { No::Refused })) }
    if b[2] == 0xff && b[3..5] == m[2..4] { return Some(Err(No::Refused)) }
    if b[2..4] != m[2..4] { return None }
    let mut a = [0; 16];
    let n = (b.len() - 4).min(16);
    a[..n].copy_from_slice(&b[4..4 + n]);
    Some(Ok(a))
}

struct Mouse<W: Wire> { wire: W, to: u8, name: String, dpi: Option<(u8, bool)>, rate: Option<(u8, bool)>, profiles: Option<u8> }
fn two(b: &[u8]) -> u16 { u16::from_be_bytes([b[0], b[1]]) }

impl<W: Wire> Mouse<W> {
    /// The mouse with this number behind the file. None: nothing answers, or it is no mouse
    fn find(wire: W, to: u8) -> Result<Self, (W, No)> {
        // is somebody there who speaks HID++ 2.0? The third byte comes back
        match wire.ask(to, 0, 1, &[0, 0, 0x5a]) {
            Ok(a) if a[0] >= 2 && a[2] == 0x5a => {}
            Ok(_) => return Err((wire, No::Refused)),
            Err(e) => return Err((wire, e)),
        }
        let has = |f: u16| wire.ask(to, 0, 0, &f.to_be_bytes()).ok().map(|a| a[0]).filter(|i| *i != 0);
        let dpi = has(DPI_EXTENDED).map(|i| (i, true)).or_else(|| has(DPI).map(|i| (i, false)));
        if dpi.is_none() { return Err((wire, No::Refused)) }   // a keyboard
        let rate = has(RATE_EXTENDED).map(|i| (i, true)).or_else(|| has(RATE).map(|i| (i, false)));
        let profiles = has(PROFILES);
        let mut name = vec![];
        if let Some(i) = has(NAME) && let Ok(n) = wire.ask(to, i, 0, &[]) {
            while name.len() < n[0] as usize {
                let Ok(part) = wire.ask(to, i, 1, &[name.len() as u8]) else { break };
                name.extend(&part[..(n[0] as usize - name.len()).min(16)]);
            }
        }
        name.retain(|c| *c >= b' ');
        let name = if name.is_empty() { "Logitech mouse".into() } else { String::from_utf8_lossy(&name).into_owned() };
        Ok(Mouse { wire, to, name, dpi, rate, profiles })
    }
    fn ask(&self, feature: u8, function: u8, data: &[u8]) -> Option<Answer> { self.wire.ask(self.to, feature, function, data).ok() }

    fn dpi_now(&self) -> Option<u16> {
        let (i, extended) = self.dpi?;
        let a = self.ask(i, if extended { 5 } else { 2 }, &[0])?;
        Some(if two(&a[1..]) != 0 { two(&a[1..]) } else { two(&a[3..]) })   // 0: the one it was made with
    }
    fn dpi_list(&self) -> Vec<u16> {
        let Some((i, extended)) = self.dpi else { return vec![] };
        let mut all = vec![];
        for page in 0..=255 {
            let Some(a) = self.ask(i, if extended { 2 } else { 1 }, &[0, 0, page]) else { break };
            all.extend(&a[if extended { 3 } else { 1 }..]);
            // it ends with a zero. An older mouse has one page and says the same again
            if all.ends_with(&[0, 0]) || !extended { break }
        }
        numbers(&all)
    }
    fn rates(&self) -> Vec<&'static str> {
        let Some((i, extended)) = self.rate else { return vec![] };
        let Some(a) = self.ask(i, extended as u8, &[0]) else { return vec![] };
        let (bits, names): (u16, &[&str]) = if extended { (two(&a), &RATES_EXTENDED) } else { (a[0] as u16, &RATES) };
        names.iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|x| *x.1).collect()
    }
    fn rate_now(&self) -> Option<&'static str> {
        let (i, extended) = self.rate?;
        let a = self.ask(i, if extended { 2 } else { 1 }, &[0])?[0] as usize;
        if extended { RATES_EXTENDED.get(a).copied() } else { RATES.get(a.checked_sub(1)?).copied() }
    }

    /// A profile stored in the mouse would override both values
    fn no_profile(&self) {
        if let Some(i) = self.profiles && self.ask(i, 2, &[]).is_some_and(|a| a[0] == 1) { self.ask(i, 1, &[2]); }
    }
    fn set_dpi(&self, n: u16) -> bool {
        let (Some((i, extended)), true) = (self.dpi, self.dpi_list().contains(&n)) else { return false };
        self.no_profile();
        let [a, b] = n.to_be_bytes();
        if !extended { return self.ask(i, 3, &[0, a, b]).is_some() }
        let (Some(can), Some(now)) = (self.ask(i, 1, &[0]), self.ask(i, 5, &[0])) else { return false };
        // up and down as fast as left and right, where the mouse knows both; and how high it may be lifted stays as it is
        let (c, d) = if can[2] & 1 != 0 { (a, b) } else { (0, 0) };
        self.ask(i, 6, &[0, a, b, c, d, if can[2] & 2 != 0 { now[9] } else { 0 }]).is_some()
    }
    fn set_rate(&self, name: &str) -> bool {
        let (Some((i, extended)), true) = (self.rate, self.rates().contains(&name)) else { return false };
        self.no_profile();
        let at = |all: &[&str]| all.iter().position(|r| *r == name).unwrap_or(0) as u8;
        if extended { self.ask(i, 3, &[at(&RATES_EXTENDED)]).is_some() } else { self.ask(i, 2, &[at(&RATES) + 1]).is_some() }
    }
    fn state(&self) -> String {
        let mut o = format!("{{\"found\": true, \"name\": \"{}\"", self.name.replace(['"', '\\'], ""));
        let list = self.dpi_list();
        if let (Some(d), false) = (self.dpi_now(), list.is_empty()) { o += &format!(", \"dpi\": {d}, \"dpiList\": {list:?}"); }
        if let Some(r) = self.rate_now() { o += &format!(", \"rate\": \"{r}\", \"rates\": {:?}", self.rates()); }
        o + "}"
    }
}
/// The DPI a mouse can do: single numbers, or "in steps of" (over 0xE000) up to the next number
fn numbers(b: &[u8]) -> Vec<u16> {
    let (mut out, mut step): (Vec<u16>, u16) = (vec![], 0);
    for v in b.chunks_exact(2).map(two) {
        if v == 0 { break }
        if v >> 13 == 7 { step = v & 0x1fff; continue }
        if step > 0 && let Some(&last) = out.last() { out.extend((last as u32 + step as u32..v as u32).step_by(step as usize).map(|n| n as u16)) }
        step = 0;
        out.push(v);
    }
    out.retain(|n| *n >= 50);
    out.sort_unstable();
    out.dedup();
    out
}

// ---------------------------------------------------------------- where the mouse is

/// Every Logitech thing that is plugged in, and whether it speaks HID++ (it then has a report number 0x11)
fn nodes() -> Vec<(PathBuf, bool)> {
    let mut all: Vec<_> = fs::read_dir("/sys/class/hidraw").into_iter().flatten().flatten().filter_map(|e| {
        let d = e.path().join("device");
        fs::read_to_string(d.join("uevent")).ok()?.to_uppercase().contains(":0000046D:").then(|| {
            let speaks = fs::read(d.join("report_descriptor")).is_ok_and(|r| r.windows(2).any(|w| w == [0x85, 0x11]));
            (Path::new("/dev").join(e.file_name()), speaks)
        })
    }).collect();
    all.sort();
    all
}
fn open(p: &Path) -> Option<File> { OpenOptions::new().read(true).write(true).custom_flags(0o4000 | 0o2000000).open(p).ok() }   // never waits; not for programs we start
fn look() -> Option<Mouse<Node>> {
    for p in nodes().into_iter().filter(|n| n.1).map(|n| n.0) {
        let Some(f) = open(&p) else { continue };
        let mut wire = match Mouse::find(Node(f), 0xff) {
            Ok(m) => return Some(m),
            Err((w, No::Receiver)) => w,
            Err(_) => continue,
        };
        for n in 1..=6 {
            match Mouse::find(wire, n) { Ok(m) => return Some(m), Err((w, _)) => wire = w }
        }
    }
    None
}
fn reason() -> &'static str {
    let all = nodes();
    if all.is_empty() { return "No Logitech mouse or receiver is plugged in." }
    if !all.iter().any(|n| open(&n.0).is_some()) { return "FloppaOS may not talk to the mouse yet. Restart the PC once." }
    "The mouse does not answer. Move it, then press Try again."
}

// ---------------------------------------------------------------- what is kept

fn config() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".config"))
}
#[derive(Debug, PartialEq, Clone)]
struct Kept { name: String, dpi: Option<u16>, rate: Option<String> }
/// One mouse in each line: DPI, rate and name, "-" for "not chosen"
fn read_kept(t: &str) -> Vec<Kept> {
    t.lines().filter_map(|l| { let mut w = l.splitn(3, ' '); Some(Kept { dpi: w.next()?.parse().ok(), rate: w.next().filter(|r| *r != "-").map(String::from), name: w.next()?.into() }) }).collect()
}
fn write_kept(all: &[Kept]) -> String {
    all.iter().map(|k| format!("{} {} {}\n", k.dpi.map_or("-".into(), |d| d.to_string()), k.rate.as_deref().unwrap_or("-"), k.name)).collect()
}
/// What somebody chose while Solaar did this
fn from_solaar(t: &str) -> Vec<Kept> {
    let mut out = vec![];
    for block in t.split("\n- ").skip(1) {
        let get = |k: &str| block.lines().find_map(|l| l.trim_start().strip_prefix(k)?.strip_prefix(':')).map(|v| v.trim().trim_matches(['\'', '"']));
        let whole = |k: &str| get(k).and_then(|v| v.trim_start_matches(['{', '0', ':', ' ']).split(|c: char| !c.is_ascii_digit()).next()?.parse::<u16>().ok());
        let rate = get("report_rate_extended").and_then(|v| v.parse::<usize>().ok()).and_then(|n| RATES_EXTENDED.get(n)).or_else(|| get("report_rate").and_then(|v| v.parse::<usize>().ok()).and_then(|n| RATES.get(n.checked_sub(1)?)));
        let k = Kept { name: get("_NAME").unwrap_or("").into(), dpi: whole("dpi_extended").or_else(|| whole("dpi")).filter(|d| *d >= 50), rate: rate.map(|r| r.to_string()) };
        if !k.name.is_empty() && (k.dpi.is_some() || k.rate.is_some()) { out.push(k) }
    }
    out
}
fn kept() -> Vec<Kept> {
    if let Ok(t) = fs::read_to_string(config().join("floppaos/logitech")) { return read_kept(&t) }
    from_solaar(&format!("\n{}", fs::read_to_string(config().join("solaar/config.yaml")).unwrap_or_default()))
}
fn keep(name: &str, dpi: Option<u16>, rate: Option<&str>) {
    let mut all = kept();
    let at = all.iter().position(|k| k.name == name).unwrap_or_else(|| { all.push(Kept { name: name.into(), dpi: None, rate: None }); all.len() - 1 });
    if dpi.is_some() { all[at].dpi = dpi }
    if let Some(r) = rate { all[at].rate = Some(r.into()) }
    let _ = fs::create_dir_all(config().join("floppaos"));
    let _ = fs::write(config().join("floppaos/logitech"), write_kept(&all));
}
/// Puts the kept values into the mouse where it has others. False: it does not answer
fn restore<W: Wire>(m: &Mouse<W>, all: &[Kept]) -> bool {
    let Some(now) = m.dpi_now() else { return false };
    if let Some(k) = all.iter().find(|k| k.name == m.name) {
        if let Some(d) = k.dpi && d != now { m.set_dpi(d); }
        if let Some(r) = &k.rate && m.rate_now().is_some_and(|n| n != r) { m.set_rate(r); }
    }
    true
}

/// A mouse that was switched off forgets both values. The kernel says when it is back (its battery changes); a look every 30 seconds is for the rest
fn stay() {
    if kept().is_empty() { return }
    // the kernel's messages about devices; nobody needs to be root for them
    let news = unsafe { socket(16, 3 | 0o4000 | 0o2000000, 15) };
    if news >= 0 { unsafe { bind(news, &[16, 0, 1], 12) }; }
    let mut news = (news >= 0).then(|| unsafe { <File as std::os::fd::FromRawFd>::from_raw_fd(news) });
    let mut mouse: Option<Mouse<Node>> = None;
    loop {
        let all = kept();
        if all.is_empty() { return }
        if !mouse.as_ref().is_some_and(|m| restore(m, &all)) {
            mouse = look();
            if let Some(m) = &mouse { restore(m, &all); }
        }
        let end = Instant::now() + Duration::from_secs(30);
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            let Some(f) = &mut news else { thread::sleep(left); break };
            if !ready(f.as_raw_fd(), left) { break }
            let mut b = [0u8; 8192];
            let n = f.read(&mut b).unwrap_or(0);
            let about = |w: &[u8]| b[..n].windows(w.len()).any(|x| x == w);
            if about(b"SUBSYSTEM=power_supply") || about(b"SUBSYSTEM=hidraw") { thread::sleep(Duration::from_millis(400)); break }
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().eq(["stay"]) { return stay() }
    // a mouse that just woke up misses the first question
    let mouse = [0, 400, 1000].iter().take_while(|_| !nodes().is_empty()).find_map(|w| { thread::sleep(Duration::from_millis(*w)); look() });
    let Some(m) = mouse else { return println!("{{\"found\": false, \"reason\": \"{}\"}}", reason()) };
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["dpi", n] => if let Ok(n) = n.parse() && m.set_dpi(n) { keep(&m.name, Some(n), None) },
        ["rate", r] => if m.set_rate(r) { keep(&m.name, None, Some(r)) },
        _ => {}
    }
    println!("{}", m.state());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    /// A pretend mouse, by the book. new: the features of newer mice
    struct Pretend { new: bool, dpi: RefCell<(u16, u16)>, rate: RefCell<u8>, profile: RefCell<u8>, asleep: RefCell<bool>, lod: RefCell<u8> }
    impl Pretend { fn new(new: bool) -> Self { Pretend { new, dpi: RefCell::new((0, 0)), rate: RefCell::new(if new { 3 } else { 1 }), profile: RefCell::new(1), asleep: RefCell::new(false), lod: RefCell::new(2) } } }
    impl Wire for &Pretend {
        fn ask(&self, to: u8, feature: u8, function: u8, d: &[u8]) -> Result<Answer, No> {
            if *self.asleep.borrow() { return Err(No::Silent) }
            if to == 0xff { return Err(No::Receiver) }
            if to != 1 { return Err(No::Refused) }
            let mut a = [0u8; 16];
            let mut put = |at: usize, b: &[u8]| a[at..at + b.len()].copy_from_slice(b);
            let host = *self.profile.borrow() == 2;
            match (feature, function) {
                (0, 1) => put(0, &[4, 2, d[2]]),
                (0, 0) => put(0, &[match (two(d), self.new) { (NAME, _) => 3, (DPI, false) => 7, (DPI_EXTENDED, true) => 8, (RATE, false) => 9, (RATE_EXTENDED, true) => 10, (PROFILES, _) => 11, _ => 0 }]),
                (3, 0) => put(0, &[24]),
                (3, 1) => { let n = &b"PRO X Wireless Superligh"[d[0] as usize..]; put(0, &n[..n.len().min(16)]) }
                (7, 1) => put(1, &[0, 100, 0xe0, 50, 0x0f, 0xa0, 0, 0]),
                (7, 2) => { put(1, &self.dpi.borrow().0.to_be_bytes()); put(3, &800u16.to_be_bytes()) }
                (7, 3) => { assert!(host, "the profile in the mouse is still on"); self.dpi.borrow_mut().0 = two(&d[1..]) }
                (8, 1) => put(2, &[3]),
                (8, 2) => { put(0, d); if d[2] == 0 { put(3, &[0, 100, 0xe0, 1, 0, 200, 0xe0, 2, 1, 0xf4, 0xe0, 5, 3]) } else { put(3, &[0xe8, 0, 0]) } }
                (8, 5) => { let v = self.dpi.borrow(); put(1, &v.0.to_be_bytes()); put(3, &800u16.to_be_bytes()); put(5, &v.1.to_be_bytes()); put(9, &[*self.lod.borrow()]) }
                (8, 6) => { assert!(host); *self.dpi.borrow_mut() = (two(&d[1..]), two(&d[3..])); *self.lod.borrow_mut() = d[5] }
                (9, 0) => put(0, &[0b1000_1011]),
                (9, 1) | (10, 2) => put(0, &[*self.rate.borrow()]),
                (9, 2) | (10, 3) => { assert!(host); *self.rate.borrow_mut() = d[0] }
                (10, 1) => put(0, &0b111_1111u16.to_be_bytes()),
                (11, 2) => put(0, &[*self.profile.borrow()]),
                (11, 1) => *self.profile.borrow_mut() = d[0],
                _ => return Err(No::Refused),
            }
            Ok(a)
        }
    }
    #[test]
    fn an_older_mouse() {
        let p = Pretend::new(false);
        let Err((w, No::Receiver)) = Mouse::find(&p, 0xff) else { panic!() };
        let m = Mouse::find(w, 1).ok().unwrap();
        assert_eq!((m.name.as_str(), m.dpi_now(), m.rate_now(), m.rates()), ("PRO X Wireless Superligh", Some(800), Some("1ms"), vec!["1ms", "2ms", "4ms", "8ms"]));
        let l = m.dpi_list();
        assert_eq!((l[0], l[1], l.len(), *l.last().unwrap()), (100, 150, 79, 4000));
        assert!(!m.set_dpi(125) && !m.set_rate("125us") && *p.profile.borrow() == 1);   // what it can't do changes nothing
        assert!(m.set_dpi(1600) && m.set_rate("4ms"));
        assert_eq!((m.dpi_now(), m.rate_now(), *p.profile.borrow()), (Some(1600), Some("4ms"), 2));
    }
    #[test]
    fn a_newer_mouse() {
        let p = Pretend::new(true);
        let m = Mouse::find(&p, 1).ok().unwrap();
        let l = m.dpi_list();   // its list goes over two pages, and a number lies on both
        assert_eq!((l[0], l[1], l[100], l[101], l.last()), (100, 101, 200, 202, Some(&1000)));
        assert!(m.set_dpi(505) && m.set_rate("125us"));
        assert_eq!((*p.dpi.borrow(), *p.rate.borrow(), *p.lod.borrow(), m.rate_now()), ((505, 505), 6, 2, Some("125us")));
        assert!(m.state().starts_with("{\"found\": true, \"name\": \"PRO X Wireless Superligh\", \"dpi\": 505, \"dpiList\": [100, 101,"));
    }
    #[test]
    fn it_gets_its_values_back() {
        let p = Pretend::new(true);
        let m = Mouse::find(&p, 1).ok().unwrap();
        let all = read_kept("1000 500us PRO X Wireless Superligh\n400 - Other mouse\n");
        assert!(restore(&m, &all) && m.dpi_now() == Some(1000) && m.rate_now() == Some("500us"));
        *p.asleep.borrow_mut() = true;
        assert!(!restore(&m, &all));
        *p.asleep.borrow_mut() = false;
        *p.dpi.borrow_mut() = (0, 0);
        *p.profile.borrow_mut() = 1;   // switched off and on
        assert!(restore(&m, &all) && m.dpi_now() == Some(1000));
        assert_eq!(write_kept(&all), "1000 500us PRO X Wireless Superligh\n400 - Other mouse\n");
    }
    #[test]
    fn only_the_right_answer() {
        let mut m = [0u8; 20];
        m[..4].copy_from_slice(&[0x11, 1, 7, 0x2b]);
        assert_eq!(answer(&[0x01, 0, 5, 5, 0, 0, 0, 0], &m), None);                       // a movement
        assert_eq!(answer(&[0x11, 1, 7, 0x2c, 9, 9, 9], &m), None);                       // to another program
        assert_eq!(answer(&[0x11, 1, 7, 0x2b, 9, 8, 7], &m).unwrap().unwrap()[..3], [9, 8, 7]);
        assert_eq!(answer(&[0x11, 1, 0xff, 7, 0x2b, 2, 0], &m), Some(Err(No::Refused)));
        m[1] = 0xff; m[2] = 0; m[3] = 0x1b;
        assert_eq!(answer(&[0x10, 0xff, 0x8f, 0, 0x1b, 1, 0], &m), Some(Err(No::Receiver)));
    }
    #[test]
    fn choices_made_with_solaar() {
        let y = "- 1.1.20\n- _NAME: G PRO\n  _serial: X\n  dpi: 1600\n  report_rate: 2\n- _NAME: PRO X 2\n  dpi_extended: {0: 850, 1: 850, 2: 1}\n  report_rate_extended: 4\n- _NAME: MX Keys\n  backlight: true\n";
        let k = |n: &str, d, r: &str| Kept { name: n.into(), dpi: Some(d), rate: Some(r.into()) };
        assert_eq!(from_solaar(&format!("\n{y}")), [k("G PRO", 1600, "2ms"), k("PRO X 2", 850, "500us")]);
    }
}
