// SPDX-License-Identifier: GPL-3.0-or-later
//! Wi-Fi & Internet: the program behind that page of System Settings (packages/floppaos-settings/internet). Runs only when asked.
//!
//!   internet --facts            what is connected, how, and with which chip (JSON)
//!   internet --driver           is the chip's driver and its software the newest, and one with a known problem (JSON)
//!   internet --near             looks for networks and access points now (JSON)
//!   internet --test             12 seconds of pings to the router and to the internet at the same time (JSON)
//!   internet --join NAME        connects; the password, if a new one is needed, comes in on stdin, never as an argument
//!   internet --forget | --radio on|off
//!   internet search on|off      may Linux look for other networks while it is connected? (as root, through polkit)
//!   internet stay BSSID|auto    which access point of the network, for example the router and not the repeater (as root)
//!   internet apply DEVICE       both choices, again after every connection (NetworkManager's dispatcher)
//!
//! Who searches: while connected NetworkManager itself never does. It tells wpa_supplicant to ("bgscan"): once a day with a good
//! signal, and every 30 seconds below -70 dBm. The chip leaves its channel for that, and a game waits. wpa_supplicant takes a new
//! "bgscan" while it runs, so switching it off needs no new connection, and when the connection is really lost everybody searches as
//! always. The list in the taskbar and our page still search when they are open.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

const CONF: &str = "/etc/floppaos/wifi";
const NM_SCAN: &str = "simple:30:-70:86400"; // what NetworkManager asks for
/// (driver, a part of its software's version, what is wrong with it)
const PROBLEMS: [(&str, &str, &str); 1] =
    [("mt7925", "20260813113118", "This version of the chip's own software loses packets when the signal is weak. Close to the router it is fine.")];

fn read(p: &str) -> Option<String> { fs::read_to_string(p).ok().map(|t| t.trim().to_string()) }
fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(cmd).args(args).env("LC_ALL", "C").stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}
fn quoted(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => { o.push('\\'); o.push(c) }
            c if (c as u32) < 32 => o.push(' '),
            c => o.push(c),
        }
    }
    o + "\""
}
fn or_null<T: ToString>(v: Option<T>) -> String { v.map_or("null".into(), |v| v.to_string()) }
fn list(v: impl IntoIterator<Item = String>) -> String { format!("[{}]", v.into_iter().collect::<Vec<_>>().join(",")) }
fn mac_ok(m: &str) -> bool { m.len() == 17 && m.split(':').count() == 6 && m.split(':').all(|x| x.len() == 2 && x.bytes().all(|b| b.is_ascii_hexdigit())) }

/// one line of "nmcli -t": fields between colons, a colon inside a field comes as "\:"
fn fields(l: &str) -> Vec<String> {
    let (mut v, mut c) = (vec![String::new()], l.chars());
    while let Some(x) = c.next() {
        match x {
            '\\' => v.last_mut().unwrap().extend(c.next()),
            ':' => v.push(String::new()),
            x => v.last_mut().unwrap().push(x),
        }
    }
    v
}
fn nmcli(args: &[&str]) -> Vec<Vec<String>> {
    run("nmcli", &[&["-t"], args].concat()).unwrap_or_default().lines().map(fields).collect()
}

struct Dev { name: String, kind: String, up: bool, con: String, uuid: String }
fn devices() -> Vec<Dev> {
    nmcli(&["-f", "DEVICE,TYPE,STATE,CONNECTION,CON-UUID", "device", "status"]).into_iter().filter(|f| f.len() == 5 && ["wifi", "ethernet"].contains(&f[1].as_str()))
        .map(|f| Dev { name: f[0].clone(), kind: f[1].clone(), up: f[2].starts_with("connected"), con: f[3].clone(), uuid: f[4].clone() }).collect()
}
/// the device the internet goes through: the default route with the smallest metric
fn way_out() -> Option<(String, String)> {
    let t = run("ip", &["-4", "route", "show", "default"])?;
    t.lines().filter_map(|l| {
        let w: Vec<&str> = l.split_whitespace().collect();
        let of = |k: &str| w.iter().position(|x| *x == k).and_then(|i| w.get(i + 1)).map(|s| s.to_string());
        Some((of("metric").and_then(|m| m.parse::<u32>().ok()).unwrap_or(0), of("dev")?, of("via").unwrap_or_default()))
    }).min().map(|(_, d, v)| (d, v))
}

#[derive(Default, Debug, PartialEq)]
struct Air { bssid: String, mhz: u32, signal: Option<i32>, down: f32, up: f32, width: u32, generation: u8 }
/// Wi-Fi 4 to 7, from how "iw" names the speed
fn generation(rate: &str) -> u8 { if rate.contains("EHT") { 7 } else if rate.contains("HE-") { 6 } else if rate.contains("VHT") { 5 } else if rate.contains("MCS") { 4 } else { 0 } }
fn air(t: &str) -> Option<Air> {
    let mut a = Air { bssid: t.strip_prefix("Connected to ")?.get(..17)?.to_uppercase(), ..Air::default() };
    for l in t.lines().map(str::trim) {
        let num = |s: &str| s.split_whitespace().next().and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
        if let Some(v) = l.strip_prefix("freq: ") { a.mhz = num(v) as u32 }
        else if let Some(v) = l.strip_prefix("signal: ") { a.signal = Some(num(v) as i32).filter(|n| *n < 0) }
        else if let Some((dir, v)) = l.split_once(" bitrate: ") {
            if dir == "rx" { a.down = num(v) } else { a.up = num(v) }
            a.generation = a.generation.max(generation(v));
            let wide = v.split_whitespace().find_map(|x| x.strip_suffix("MHz")?.parse::<u32>().ok());
            a.width = a.width.max(wide.unwrap_or(if generation(v) > 0 { 20 } else { 0 }));
        }
    }
    Some(a)
}
fn channel(mhz: u32) -> u32 { match mhz { 2484 => 14, 2407..=2483 => (mhz - 2407) / 5, 5950.. => (mhz - 5950) / 5, _ => mhz.saturating_sub(5000) / 5 } }
fn band(mhz: u32) -> &'static str { match mhz { 0 => "", ..3000 => "2.4 GHz", ..5925 => "5 GHz", _ => "6 GHz" } }

/// Do both addresses belong to the same box? One box counts its own addresses up, and marks some as made up (the second bit).
fn same_box(a: &str, b: &str) -> bool {
    let n = |m: &str| m.split(':').filter_map(|x| i64::from_str_radix(x, 16).ok()).collect::<Vec<_>>();
    let (a, b) = (n(a), n(b));
    a.len() == 6 && b.len() == 6 && {
        let end = |v: &[i64]| v[3] << 16 | v[4] << 8 | v[5];
        a[1..3] == b[1..3] && (a[0] & 0xfc) == (b[0] & 0xfc) && (end(&a) - end(&b)).abs() < 64 || a[1..] == b[1..]
    }
}

/// The router's own address, when the way out is this device
fn router(dev: &str) -> Option<String> {
    let (d, via) = way_out()?;
    (d == dev).then(|| run("ip", &["neigh", "show", &via, "dev", dev])).flatten().and_then(|t| Some(t.split("lladdr ").nth(1)?.get(..17)?.to_uppercase()))
}

/// the name of a chip in the list of all chips (hwdata): "vendor  Name" and below it, with a tab, "device  Name"
fn chip_in(ids: &str, vendor: &str, device: &str) -> Option<String> {
    let mut inside: Option<&str> = None;
    for l in ids.lines() {
        if l.starts_with('#') || l.is_empty() || l.starts_with("\t\t") { continue }
        match (l.strip_prefix('\t'), inside) {
            (Some(d), Some(v)) if d.starts_with(device) => return Some(format!("{} {}", v.split([',', '(']).next()?.trim(), d[device.len()..].trim())),
            (Some(_), _) => {}
            (None, Some(v)) => return Some(v.trim().to_string()),
            (None, None) => inside = l.strip_prefix(vendor),
        }
    }
    None
}
fn chip(dev: &str) -> Option<String> {
    let d = format!("/sys/class/net/{dev}/device");
    let id = |f: &str| read(&format!("{d}/{f}")).map(|t| t.trim_start_matches("0x").to_string());
    let (file, v, p) = match (id("vendor"), id("device")) {
        (Some(v), Some(p)) => ("pci", v, p),
        _ => ("usb", id("../idVendor")?, id("../idProduct")?),
    };
    chip_in(&String::from_utf8_lossy(&fs::read(format!("/usr/share/hwdata/{file}.ids")).ok()?), &v, &p)
}
fn driver(dev: &str) -> String { fs::read_link(format!("/sys/class/net/{dev}/device/driver")).ok().and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).unwrap_or_default() }

#[derive(Default, Debug, PartialEq, Clone)]
struct Conf { search: Option<bool>, stay: Option<(String, String)> } // stay: (access point, name of its network)
fn conf_from(t: &str) -> Conf {
    let mut c = Conf::default();
    for l in t.lines() {
        match l.split_once(' ') {
            Some(("search", v)) => c.search = Some(v == "on"),
            Some(("stay", v)) => c.stay = v.split_once(' ').filter(|(m, _)| mac_ok(m)).map(|(m, n)| (m.to_uppercase(), n.to_string())),
            _ => {}
        }
    }
    c
}
fn conf() -> Conf { conf_from(&read(CONF).unwrap_or_default()) }
/// A PC that is carried around needs the search, to change from one access point to the next.
fn laptop() -> bool {
    fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten().any(|d| {
        let of = |f: &str| read(&d.path().join(f).to_string_lossy());
        of("type").as_deref() == Some("Battery") && of("scope").as_deref() != Some("Device")
    })
}
fn searches(c: &Conf) -> bool { c.search.unwrap_or_else(laptop) }

fn ssid_of(uuid: &str) -> Option<String> { run("nmcli", &["-g", "802-11-wireless.ssid", "-e", "no", "connection", "show", uuid]).map(|t| t.trim_end_matches('\n').to_string()).filter(|t| !t.is_empty()) }
/// (name of the network, number of the saved connection)
fn saved() -> Vec<(String, String)> {
    nmcli(&["-f", "UUID,TYPE", "connection", "show"]).into_iter().filter(|f| f.len() == 2 && f[1] == "802-11-wireless").filter_map(|f| Some((ssid_of(&f[0])?, f[0].clone()))).collect()
}

fn facts() -> String {
    let (all, out) = (devices(), way_out());
    let wifi = all.iter().find(|d| d.kind == "wifi" && d.up).or(all.iter().find(|d| d.kind == "wifi"));
    let main = out.as_ref().and_then(|o| all.iter().find(|d| d.name == o.0));
    let c = conf();
    let mut s = format!("{{\"online\":{},\"kind\":{},\"radio\":{},\"search\":{},\"laptop\":{}", main.is_some(), quoted(main.map_or("", |d| &d.kind)),
        run("nmcli", &["radio", "wifi"]).is_none_or(|t| t.trim() == "enabled"), searches(&c), laptop());
    if let Some(d) = main {
        let get = |f: &str| run("nmcli", &["-g", f, "-e", "no", "device", "show", &d.name]).unwrap_or_default();
        let first = |t: String| quoted(t.lines().next().unwrap_or("").split([' ', '/']).next().unwrap_or(""));
        let v6 = get("IP6.ADDRESS").split([' ', '|', '\n']).any(|a| a.starts_with(['2', '3']));
        s += &format!(",\"device\":{},\"address\":{},\"router\":{},\"names\":{},\"v6\":{v6}", quoted(&d.name), first(get("IP4.ADDRESS")), quoted(&out.as_ref().unwrap().1), first(get("IP4.DNS")));
        if d.kind == "ethernet" { s += &format!(",\"cable\":{}", or_null(read(&format!("/sys/class/net/{}/speed", d.name)).and_then(|v| v.parse::<i32>().ok()).filter(|n| *n > 0))) }
    }
    if let Some(d) = wifi {
        s += &format!(",\"wifi\":{},\"chip\":{},\"driver\":{},\"can\":{}", quoted(&d.name), quoted(&chip(&d.name).unwrap_or_default()), quoted(&driver(&d.name)), {
            let p = read(&format!("/sys/class/net/{}/phy80211/name", d.name)).and_then(|p| run("iw", &["phy", &p, "info"])).unwrap_or_default();
            if p.contains("EHT ") { 7 } else if p.contains("HE Iftypes") || p.contains("HE Capabilities") { 6 } else if p.contains("VHT Capabilities") { 5 } else if p.contains("HT20") { 4 } else { 0 }
        });
        if d.up && let Some(a) = run("iw", &["dev", &d.name, "link"]).and_then(|t| air(&t)) {
            let ssid = ssid_of(&d.uuid).unwrap_or(d.con.clone());
            // another box than the access point? Then something is in between
            let gate = router(&d.name);
            let stay = c.stay.filter(|(_, n)| *n == ssid).map(|(m, _)| m);
            s += &format!(",\"air\":{{\"name\":{},\"uuid\":{},\"bssid\":{},\"signal\":{},\"band\":{},\"channel\":{},\"width\":{},\"down\":{},\"up\":{},\"generation\":{},\"between\":{},\"stay\":{}}}",
                quoted(&ssid), quoted(&d.uuid), quoted(&a.bssid), or_null(a.signal), quoted(band(a.mhz)), channel(a.mhz), a.width, a.down, a.up, a.generation,
                or_null(gate.map(|g| !same_box(&g, &a.bssid))), stay.map_or("null".into(), |m| quoted(&m)));
        } else { s += ",\"air\":null" }
    }
    s + "}"
}

fn driver_facts() -> String {
    let Some(d) = devices().into_iter().find(|d| d.kind == "wifi") else { return "{\"check\":null}".into() };
    let (drv, info) = (driver(&d.name), run("ethtool", &["-i", &d.name]).unwrap_or_default());
    let fw = info.lines().find_map(|l| l.strip_prefix("firmware-version:")).unwrap_or("").trim().replace("N/A", "");
    // both come from packages: is a newer one waiting? (the list of the last look, Update FloppaOS keeps it fresh)
    let waits = run("pacman", &["-Qu"]).unwrap_or_default().lines().any(|l| l == "linux" || l.starts_with("linux ") || l.starts_with("linux-firmware"));
    let bad = PROBLEMS.iter().find(|p| drv.starts_with(p.0) && fw.contains(p.1)).map(|p| quoted(p.2));
    format!("{{\"check\":{{\"driver\":{},\"software\":{},\"linux\":{},\"waits\":{waits},\"problem\":{}}}}}", quoted(&drv), quoted(&fw), quoted(&read("/proc/sys/kernel/osrelease").unwrap_or_default()), or_null(bad))
}

struct Point { ssid: String, bssid: String, mhz: u32, signal: u32, safe: String, now: bool }
fn points(look: bool) -> Vec<Point> {
    nmcli(&["-f", "IN-USE,BSSID,FREQ,SIGNAL,SECURITY,SSID", "device", "wifi", "list", "--rescan", if look { "yes" } else { "no" }]).into_iter().filter(|f| f.len() == 6 && !f[5].is_empty())
        .map(|f| Point { now: f[0] == "*", bssid: f[1].to_uppercase(), mhz: f[2].split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0), signal: f[3].parse().unwrap_or(0), safe: f[4].clone(), ssid: f[5].clone() }).collect()
}
/// Which Wi-Fi each access point can do, from what the last search heard
fn generations(t: &str) -> BTreeMap<String, u8> {
    let (mut all, mut now) = (BTreeMap::new(), String::new());
    for l in t.lines() {
        if let Some(m) = l.strip_prefix("BSS ").and_then(|m| m.get(..17)).filter(|m| mac_ok(m)) { now = m.to_uppercase(); all.insert(now.clone(), 0); continue }
        let l = l.trim_start();
        let g = if l.starts_with("EHT capabilities") { 7 } else if l.starts_with("HE capabilities") { 6 } else if l.starts_with("VHT capabilities") { 5 } else if l.starts_with("HT capabilities") { 4 } else { 0 };
        if let Some(n) = all.get_mut(&now) { *n = g.max(*n) }
    }
    all
}
fn near() -> String {
    let known = saved();
    let dev = devices().into_iter().find(|d| d.kind == "wifi");
    let gate = dev.as_ref().filter(|d| d.up).and_then(|d| router(&d.name));
    let box_of = |m: &str| or_null(gate.as_ref().map(|g| same_box(g, m)));
    let mut by: BTreeMap<String, Vec<Point>> = BTreeMap::new();
    for p in points(true) { by.entry(p.ssid.clone()).or_default().push(p) }
    let can = dev.and_then(|d| run("iw", &["dev", &d.name, "scan", "dump"])).map(|t| generations(&t)).unwrap_or_default();
    let mut all: Vec<_> = by.into_iter().collect();
    for (_, v) in &mut all { v.sort_by_key(|p| std::cmp::Reverse(p.signal)) }
    all.sort_by_key(|(_, v)| (std::cmp::Reverse(v.iter().any(|p| p.now)), std::cmp::Reverse(v[0].signal)));
    format!("{{\"near\":{}}}", list(all.iter().map(|(n, v)| format!("{{\"name\":{},\"signal\":{},\"safe\":{},\"company\":{},\"known\":{},\"now\":{},\"points\":{}}}", quoted(n), v[0].signal,
        !v[0].safe.is_empty(), v[0].safe.contains("802.1X"), known.iter().any(|k| k.0 == *n), v.iter().any(|p| p.now),
        list(v.iter().map(|p| format!("[{},{},{},{},{},{}]", quoted(&p.bssid), p.signal, quoted(band(p.mhz)), p.now, box_of(&p.bssid), can.get(&p.bssid).unwrap_or(&0))))))))
}

/// what "ping" said: (sent, lost, usual, worst) in ms
fn pings(t: &str) -> (u32, u32, f32, f32) {
    let mut ms: Vec<f32> = t.lines().filter_map(|l| l.split("time=").nth(1)?.split(' ').next()?.parse().ok()).collect();
    let sent = t.lines().find_map(|l| l.split(" packets transmitted").next().filter(|x| x.len() < l.len())?.trim().parse().ok()).unwrap_or(0u32);
    ms.sort_by(f32::total_cmp);
    (sent, sent.saturating_sub(ms.len() as u32), ms.get(ms.len() / 2).copied().unwrap_or(0.0), ms.last().copied().unwrap_or(0.0))
}
/// Where is the problem? The way to the router is Wi-Fi (or the cable), everything after it is the line and the provider.
fn verdict(home: (u32, u32, f32, f32), far: (u32, u32, f32, f32)) -> &'static str {
    let bad = |p: (u32, u32, f32, f32), late: f32| p.1 >= 2 || p.3 > late;
    if far.0 == 0 || far.1 == far.0 { if home.0 > 0 && home.1 < home.0 { "offline" } else { "nothing" } }
    else if home.1 < home.0 && bad(home, home.2 + 40.0) { "home" } // a router that never answers pings says nothing
    else if bad(far, far.2 + 60.0) { "line" } else { "good" }
}
fn test() -> String {
    // where: the access point, so that the page can compare two of them
    let at = way_out().and_then(|(d, _)| run("iw", &["dev", &d, "link"])).and_then(|t| air(&t)).map_or(String::new(), |a| a.bssid);
    let go = |to: &str| Command::new("ping").args(["-n", "-i", "0.2", "-c", "60", "-w", "13", "-W", "1", to]).env("LC_ALL", "C").stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok();
    let (a, b) = (way_out().filter(|o| !o.1.is_empty()).and_then(|o| go(&o.1)), go("1.1.1.1"));
    let end = |c: Option<std::process::Child>| c.and_then(|c| c.wait_with_output().ok()).map_or((0, 0, 0.0, 0.0), |o| pings(&String::from_utf8_lossy(&o.stdout)));
    let (home, far) = (end(a), end(b));
    let one = |p: (u32, u32, f32, f32)| format!("[{},{},{:.0},{:.0}]", p.0, p.1, p.2, p.3);
    format!("{{\"test\":{{\"at\":{},\"home\":{},\"far\":{},\"where\":\"{}\"}}}}", quoted(&at), one(home), one(far), verdict(home, far))
}

fn with_input(args: &[&str], text: &str) -> bool {
    let Ok(mut c) = Command::new("nmcli").args(args).env("LC_ALL", "C").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return false };
    let _ = c.stdin.take().map(|mut i| i.write_all(text.as_bytes()));
    c.wait().is_ok_and(|s| s.success())
}
fn join(ssid: &str, pass: &str) -> Result<(), String> {
    let up = |u: &str| run("nmcli", &["-w", "35", "connection", "up", "uuid", u]).is_some();
    let edit = |u: &str| with_input(&["connection", "edit", "uuid", u], &format!("set 802-11-wireless-security.psk {pass}\nsave persistent\nquit\n"));
    if pass.contains(['\n', '\r']) || !pass.is_empty() && !(8..=64).contains(&pass.len()) { return Err("A Wi-Fi password has at least 8 characters.".into()) }
    if let Some((_, u)) = saved().into_iter().find(|k| k.0 == ssid) {
        if !pass.is_empty() { edit(&u); }
        return if up(&u) { Ok(()) } else { Err("It did not connect. Is the password still right?".into()) };
    }
    let safe = points(false).into_iter().find(|p| p.ssid == ssid).map(|p| p.safe).ok_or("This network is not there any more.")?;
    if safe.contains("802.1X") { return Err("This network wants a name and a password of a company or school. Use \"VPN and special settings\".".into()) }
    let kind: &[&str] = if safe.is_empty() || safe == "--" { &[] } else if safe.contains("WPA2") || safe.contains("WPA1") { &["802-11-wireless-security.key-mgmt", "wpa-psk"] }
        else if safe.contains("OWE") { &["802-11-wireless-security.key-mgmt", "owe"] } else { &["802-11-wireless-security.key-mgmt", "sae"] };
    // for this person only, like the desktop itself does it: then nobody has to type the PC's password
    let who = std::env::var("USER").ok().filter(|u| !u.is_empty() && u != "root").map(|u| format!("user:{u}")).unwrap_or_default();
    let made = run("nmcli", &[&["connection", "add", "type", "wifi", "con-name", ssid, "ssid", ssid, "connection.autoconnect", "no", "connection.permissions", &who], kind].concat()).ok_or("It could not be saved.")?;
    let u = made.rsplit('(').next().and_then(|t| t.get(..36)).unwrap_or("").to_string();
    if (kind.is_empty() || safe.contains("OWE") || edit(&u)) && up(&u) {
        run("nmcli", &["connection", "modify", "uuid", &u, "connection.autoconnect", "yes"]);
        return Ok(());
    }
    run("nmcli", &["connection", "delete", "uuid", &u]);
    Err(if kind.is_empty() { "It did not connect." } else { "It did not connect. Is the password right?" }.into())
}

const WPA: &str = "fi.w1.wpa_supplicant1";
/// what "busctl" answers: o "/path"
fn path(t: Option<String>) -> Option<String> { t.and_then(|t| Some(t.split('"').nth(1)?.to_string())).filter(|p| p.len() > 1) }
fn apply(dev: &str) -> Result<(), String> {
    if !fs::exists(format!("/sys/class/net/{dev}/phy80211")).unwrap_or(false) { return Ok(()) }
    let c = conf();
    let i = path(run("busctl", &["call", WPA, "/fi/w1/wpa_supplicant1", WPA, "GetInterface", "s", dev])).ok_or("wpa_supplicant does not know this device")?;
    let net = path(run("busctl", &["get-property", WPA, &i, &format!("{WPA}.Interface"), "CurrentNetwork"])).ok_or("not connected")?;
    let how = if searches(&c) { NM_SCAN } else { "" };
    let done = run("busctl", &["set-property", WPA, &net, &format!("{WPA}.Network"), "Properties", "a{sv}", "1", "bgscan", "s", how]).is_some();
    if let Some((want, name)) = c.stay
        && let Some(d) = devices().into_iter().find(|d| d.name == dev && d.up)
        && ssid_of(&d.uuid).as_deref() == Some(&name)
        && run("iw", &["dev", dev, "link"]).and_then(|t| air(&t)).is_some_and(|a| a.bssid != want)
    {
        // only when it is there: a request, not a lock, so a new router never leaves anybody without internet
        if !points(false).iter().any(|p| p.bssid == want) && !points(true).iter().any(|p| p.bssid == want) { return Err("That access point is not in reach.".into()) }
        run("busctl", &["call", WPA, &i, &format!("{WPA}.Interface"), "Roam", "s", &want.to_lowercase()]).ok_or("It did not change over.")?;
    }
    if done { Ok(()) } else { Err("wpa_supplicant did not take it".into()) }
}
fn set(what: &str, v: &str) -> Result<(), String> {
    let mut c = conf();
    let dev = devices().into_iter().find(|d| d.kind == "wifi" && d.up);
    match (what, v) {
        ("search", "on" | "off") => c.search = Some(v == "on"),
        ("stay", "auto") => c.stay = None,
        ("stay", m) if mac_ok(m) => c.stay = Some((m.to_uppercase(), dev.as_ref().and_then(|d| ssid_of(&d.uuid)).ok_or("Wi-Fi is not connected.")?)),
        _ => return Err("That is not one of the choices.".into()),
    }
    let t = c.search.map_or(String::new(), |s| format!("search {}\n", if s { "on" } else { "off" })) + &c.stay.map_or(String::new(), |(m, n)| format!("stay {m} {}\n", n.replace('\n', " ")));
    fs::create_dir_all("/etc/floppaos").and_then(|_| fs::write(CONF, t)).map_err(|e| e.to_string())?;
    dev.map_or(Ok(()), |d| apply(&d.name))
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let w: Vec<&str> = a.iter().map(String::as_str).collect();
    let root = fs::metadata("/proc/self").is_ok_and(|m| { use std::os::unix::fs::MetadataExt; m.uid() == 0 });
    let answer = |r: Result<(), String>| println!("{{\"done\":{},\"wrong\":{}}}", r.is_ok(), quoted(&r.err().unwrap_or_default()));
    match w[..] {
        ["--facts"] => println!("{}", facts()),
        ["--driver"] => println!("{}", driver_facts()),
        ["--near"] => println!("{}", near()),
        ["--test"] => println!("{}", test()),
        ["--join", n] => { let mut p = String::new(); let _ = std::io::stdin().read_line(&mut p); answer(join(n, p.trim_end_matches(['\n', '\r']))) }
        ["--forget"] => answer(devices().iter().find(|d| d.kind == "wifi" && d.up).and_then(|d| run("nmcli", &["connection", "delete", "uuid", &d.uuid])).map(|_| ()).ok_or("It could not be removed.".into())),
        ["--radio", v @ ("on" | "off")] => answer(run("nmcli", &["radio", "wifi", v]).map(|_| ()).ok_or("It could not be switched.".into())),
        ["--search" | "--stay", v] => {
            let ok = Command::new("pkexec").args(["/usr/lib/floppaos/internet", &w[0][2..], v]).stdin(Stdio::null()).output();
            answer(ok.map_err(|e| e.to_string()).and_then(|o| if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stdout).trim().trim_start_matches("error: ").to_string()) }))
        }
        ["search" | "stay", _] | ["apply", _] if !root => { println!("error: only as root"); std::process::exit(1) }
        [k @ ("search" | "stay"), v] => if let Err(e) = set(k, v) { println!("error: {e}"); std::process::exit(1) },
        ["apply", d] => if let Err(e) = apply(d) { println!("{d}: {e}") },
        _ => { println!("internet --facts | --driver | --near | --test | --join NAME | --forget | --radio | --search | --stay"); std::process::exit(2) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_nmcli() { assert_eq!(fields(r"wlan0:wifi:Caf\: \\ x:"), ["wlan0", "wifi", r"Caf: \ x", ""]) }
    #[test]
    fn reads_iw() {
        let t = "Connected to 2c:91:ab:43:a3:c1 (on wlan0)\n\tSSID: Home\n\tfreq: 5180.0\n\tRX: 1 bytes (2 packets)\n\tsignal: -62 dBm\n\trx bitrate: 866.7 MBit/s VHT-MCS 9 80MHz short GI VHT-NSS 2\n\ttx bitrate: 780.0 MBit/s VHT-MCS 8 80MHz short GI VHT-NSS 2\n";
        assert_eq!(air(t), Some(Air { bssid: "2C:91:AB:43:A3:C1".into(), mhz: 5180, signal: Some(-62), down: 866.7, up: 780.0, width: 80, generation: 5 }));
        assert_eq!(air("Not connected.\n"), None);
        assert_eq!((generation("6.0 MBit/s"), generation("1200.9 MBit/s 80MHz HE-MCS 11 HE-NSS 2 HE-GI 0"), generation("2401.9 MBit/s 160MHz EHT-MCS 11"), generation("72.2 MBit/s MCS 7 short GI")), (0, 6, 7, 4));
        assert_eq!((channel(5180), channel(2412), channel(2484), channel(5955), band(5180), band(2412), band(5955)), (36, 1, 14, 1, "5 GHz", "2.4 GHz", "6 GHz"));
    }
    #[test]
    fn which_wifi() {
        let g = generations("BSS 2c:91:ab:43:a3:c1(on wlan0) -- associated\n\tfreq: 5180\n\tHT capabilities:\n\t\tHT20\n\tVHT capabilities:\nBSS 50:e6:36:ec:74:27(on wlan0)\n\tHT capabilities:\n\tVHT capabilities:\n\tHE capabilities:\nBSS 50:e6:36:ec:74:28(on wlan0)\n");
        assert_eq!(g.into_iter().collect::<Vec<_>>(), [("2C:91:AB:43:A3:C1".into(), 5), ("50:E6:36:EC:74:27".into(), 6), ("50:E6:36:EC:74:28".into(), 0)]);
    }
    #[test]
    fn repeater_or_not() {
        assert!(same_box("50:E6:36:EC:74:25", "50:E6:36:EC:74:29") && same_box("50:E6:36:EC:74:25", "52:E6:36:EC:74:2A"));
        assert!(!same_box("50:E6:36:EC:74:25", "2C:91:AB:43:A3:C1") && !same_box("2C:91:AB:43:A3:C1", "2C:91:AB:77:00:01") && !same_box("", ""));
    }
    #[test]
    fn names_the_chip() {
        let ids = "# x\n14c2  Other\n\t7925  wrong\n14c3  MEDIATEK Corp.\n\t0608  MT7921K\n\t7925  MT7925 (RZ717) Wi-Fi 7 160MHz\n\t\t14c3 1234  sub\n14c4  Next\n";
        assert_eq!(chip_in(ids, "14c3", "7925").as_deref(), Some("MEDIATEK Corp. MT7925 (RZ717) Wi-Fi 7 160MHz"));
        assert_eq!(chip_in(ids, "14c3", "9999").as_deref(), Some("MEDIATEK Corp."));
        assert_eq!(chip_in(ids, "ffff", "9999"), None);
    }
    #[test]
    fn choices() {
        assert_eq!(conf_from("search off\nstay 2c:91:ab:43:a3:c1 My  Home\n"), Conf { search: Some(false), stay: Some(("2C:91:AB:43:A3:C1".into(), "My  Home".into())) });
        assert_eq!(conf_from("stay ; rm x\n"), Conf::default());
        assert!(!mac_ok("2c:91:ab:43:a3") && !mac_ok("2c:91:ab:43:a3:zz"));
    }
    #[test]
    fn where_the_problem_is() {
        let t = "64 bytes from 1.1.1.1: icmp_seq=1 ttl=55 time=11.2 ms\n64 bytes from 1.1.1.1: icmp_seq=3 ttl=55 time=90 ms\n\n--- 1.1.1.1 ping statistics ---\n4 packets transmitted, 2 received, 50% packet loss, time 3003ms\n";
        assert_eq!(pings(t), (4, 2, 90.0, 90.0));
        let good = (60, 0, 3.0, 9.0);
        assert_eq!(verdict(good, (60, 0, 14.0, 30.0)), "good");
        assert_eq!(verdict((60, 4, 3.0, 9.0), (60, 5, 14.0, 30.0)), "home");
        assert_eq!(verdict(good, (60, 6, 14.0, 30.0)), "line");
        assert_eq!(verdict((60, 60, 0.0, 0.0), (60, 0, 14.0, 30.0)), "good"); // a router that ignores pings
        assert_eq!(verdict(good, (60, 60, 0.0, 0.0)), "offline");
        assert_eq!(verdict((0, 0, 0.0, 0.0), (0, 0, 0.0, 0.0)), "nothing");
    }
    #[test]
    fn json_stays_json() { assert_eq!(quoted("a\"b\\c\nd"), "\"a\\\"b\\\\c d\"") }
}
