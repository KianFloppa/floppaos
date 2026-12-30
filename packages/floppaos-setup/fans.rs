// Own fan curves: the processor's and the case's fans (mainboard chips from Nuvoton and ITE) and an AMD graphics card's fan. For the page
// "Fans" in System Settings and floppaos-fans.service. SPDX-License-Identifier: GPL-3.0-or-later
//   fans --facts                                 everything the page shows
//   fans --set ID bios|quiet|balanced|cool|full  ID: a fan from --facts, or "gpu"
//   fans --set ID own cpu|gpu|both T:P,T:P,...   five points: from this heat on this many percent
//   fans --name ID NAME      fans --zero on|off (the card's fan may stand still)      fans --find ID (5 seconds at the top, to hear which it is)
//   fans daemon | restore    the service
//
// Safe by design: without an own curve nothing is touched, the BIOS stays in charge. A processor close to its limit, or one whose heat
// can't be read, never waits for a slow fan. When the service ends, every fan goes back to the BIOS.
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, thread};

const CONF: &str = "/etc/floppaos/fan-curves";
/// "on" or "off": may the card's fan stand still? Not there: as the card wants it
const ZERO: &str = "/etc/floppaos/fan-zero";
const RUN: &str = "/run/floppaos-fans";
const FIND: &str = "/run/floppaos-fans-find";
const EVERY: Duration = Duration::from_secs(2);
/// From here on every fan of the mainboard goes to the top, whatever its curve says
const TOO_HOT: u64 = 92;
/// The slowest an own curve may ask for: many fans stop below it
const SLOWEST: u64 = 20;
/// A fan comes down this many percent at a time (every 2 seconds), so it is not heard
const DOWN: u64 = 2;

fn at(p: &str) -> PathBuf {
    std::env::var_os("FLOPPAOS_FANS_ROOT").map_or_else(|| p.into(), |r| Path::new(&r).join(p.trim_start_matches('/')))
}
fn read(p: &str) -> Option<String> { fs::read_to_string(at(p)).ok() }
fn num(p: &str) -> Option<u64> { read(p)?.trim().parse().ok() }
fn put(p: &str, v: &str) -> bool { fs::write(at(p), v).is_ok() }
fn quoted(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars().filter(|c| !c.is_control()) { if matches!(c, '"' | '\\') { o.push('\\') } o.push(c) }
    o + "\""
}
fn hwmons() -> Vec<(String, String)> {
    let mut l: Vec<_> = fs::read_dir(at("/sys/class/hwmon")).into_iter().flatten().flatten().filter_map(|e| {
        let d = format!("/sys/class/hwmon/{}", e.file_name().to_str()?);
        Some((read(&format!("{d}/name"))?.trim().to_string(), d))
    }).collect();
    l.sort();
    l
}

// ---------------------------------------------------------------- the curves
type Curve = [(u64, u64); 5];
#[derive(Clone, PartialEq, Debug)]
struct Wish { id: String, name: String, kind: String, by: String, curve: Curve }

fn ready(kind: &str) -> Option<Curve> {
    Some(match kind {
        "quiet" => [(45, 25), (60, 32), (72, 45), (82, 70), (90, 100)],
        "balanced" => [(40, 30), (55, 42), (68, 58), (78, 80), (86, 100)],
        "cool" => [(35, 40), (48, 55), (60, 72), (70, 88), (80, 100)],
        "full" => [(20, 100), (40, 100), (60, 100), (80, 100), (90, 100)],
        _ => return None,
    })
}
fn curve(t: &str) -> Option<Curve> {
    let l: Vec<(u64, u64)> = t.split(',').map(|p| { let (a, b) = p.split_once(':')?; Some((a.parse().ok()?, b.parse().ok()?)) }).collect::<Option<_>>()?;
    let c: Curve = l.try_into().ok()?;
    let good = c.iter().all(|&(t, p)| (20..=100).contains(&t) && (SLOWEST..=100).contains(&p)) && c.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 <= w[1].1);
    good.then_some(c)
}
fn curve_text(c: &Curve) -> String { c.iter().map(|(t, p)| format!("{t}:{p}")).collect::<Vec<_>>().join(",") }
/// Percent at this heat: straight lines between the points
fn percent(c: &Curve, heat: u64) -> u64 {
    if heat <= c[0].0 { return c[0].1 }
    for w in c.windows(2) {
        let ((a, p), (b, q)) = (w[0], w[1]);
        if heat <= b { return p + (q - p) * (heat - a) / (b - a) }
    }
    c[4].1
}
fn known_id(id: &str) -> bool {
    id == "gpu" || id.rsplit_once("-pwm").is_some_and(|(chip, n)| (chip.starts_with("nct6") || chip.starts_with("it8")) && chip.bytes().all(|b| b.is_ascii_alphanumeric()) && matches!(n.as_bytes(), [b'1'..=b'9']))
}
/// One line for each fan somebody touched: id, kind, by, curve, name, with tabs between them
fn wishes(t: &str) -> Vec<Wish> {
    t.lines().filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        let [id, kind, by, points, name] = f[..] else { return None };
        (known_id(id) && matches!(by, "cpu" | "gpu" | "both") && (kind == "bios" || kind == "own" || ready(kind).is_some())).then_some(())?;
        Some(Wish { id: id.into(), kind: kind.into(), by: by.into(), curve: ready(kind).or_else(|| curve(points)).or_else(|| (kind == "bios").then(|| ready("balanced")).flatten())?, name: name.into() })
    }).collect()
}
fn wished() -> Vec<Wish> { wishes(&read(CONF).unwrap_or_default()) }
fn save(l: &[Wish]) -> bool {
    let t: String = l.iter().map(|w| format!("{}\t{}\t{}\t{}\t{}\n", w.id, w.kind, w.by, curve_text(&w.curve), w.name)).collect();
    fs::create_dir_all(at("/etc/floppaos")).is_ok() && put(&format!("{CONF}.new"), &t) && fs::rename(at(&format!("{CONF}.new")), at(CONF)).is_ok()
}

// ---------------------------------------------------------------- what is there
struct Fan { id: String, file: String, rpm: u64, percent: u64 }
/// Fans that turn, or are ours and stand still at the moment
fn board() -> Vec<Fan> {
    let ours = wished();
    let mut l: Vec<Fan> = vec![];
    for (chip, d) in hwmons().into_iter().filter(|(n, _)| n.starts_with("nct6") || n.starts_with("it8")) {
        for n in 1..=9 {
            let (id, file) = (format!("{chip}-pwm{n}"), format!("{d}/pwm{n}"));
            let (Some(rpm), Some(pwm), Some(_)) = (num(&format!("{d}/fan{n}_input")), num(&file), num(&format!("{file}_enable"))) else { continue };
            if (rpm > 0 || ours.iter().any(|w| w.id == id)) && !l.iter().any(|f| f.id == id) { l.push(Fan { id, file, rpm, percent: (pwm * 100 + 127) / 255 }) }
        }
    }
    l
}
fn processor() -> Option<u64> {
    let m = hwmons();
    let d = ["k10temp", "zenpower", "coretemp"].iter().find_map(|n| m.iter().find(|x| x.0 == *n))?;
    num(&format!("{}/temp1_input", d.1)).map(|t| t / 1000).filter(|t| (1..150).contains(t))
}
/// The AMD card with its own fan: (hwmon folder, the driver's fan folder)
fn card() -> Option<(String, String)> {
    let all: Vec<String> = hwmons().into_iter().filter(|m| m.0 == "amdgpu" && at(&format!("{}/fan1_input", m.1)).exists()).map(|m| m.1).collect();
    let own = |d: &String| format!("{d}/device/gpu_od/fan_ctrl");
    let d = all.iter().find(|d| at(&own(d)).exists()).or(all.first())?;
    Some((d.clone(), own(d)))
}
/// The hottest spot, which the card's own curve counts too
fn card_heat(d: &str) -> Option<u64> { num(&format!("{d}/temp2_input")).or_else(|| num(&format!("{d}/temp1_input"))).map(|t| t / 1000) }
/// "FAN_CURVE(fan speed): 20% 100%" -> (20, 100)
fn range(t: &str, what: &str) -> Option<(u64, u64)> {
    let l = t.lines().find(|l| l.contains(what))?.rsplit_once(':')?.1;
    let mut n = l.split_whitespace().filter_map(|w| w.trim_end_matches(|c: char| !c.is_ascii_digit()).parse().ok());
    Some((n.next()?, n.next()?))
}
/// "0: 45C 30%" ...
fn points(t: &str) -> Vec<(u64, u64)> {
    t.lines().filter_map(|l| { let (n, r) = l.split_once(": ")?; n.trim().parse::<u8>().ok()?; let mut w = r.split_whitespace(); Some((w.next()?.trim_end_matches('C').parse().ok()?, w.next()?.trim_end_matches('%').parse().ok()?)) }).collect()
}
/// The curve inside what this card allows
fn fitted(c: &Curve, t: &str) -> Option<Curve> {
    let ((a, b), (p, q)) = (range(t, "temp")?, range(t, "speed")?);
    if b < a + 5 || q < p { return None }
    let mut o = *c;
    let mut last = a.max(1) - 1;
    for (i, x) in o.iter_mut().enumerate() { x.0 = x.0.clamp(last + 1, b - (4 - i as u64)); x.1 = x.1.clamp(p, q); last = x.0; }
    Some(o)
}
fn set_card(c: &Curve) -> bool {
    let Some((_, d)) = card() else { return false };
    let f = format!("{d}/fan_curve");
    let Some(now) = read(&f) else { return false };
    let Some(c) = fitted(c, &now) else { return false };
    if points(&now) == c { return true }
    // each point is its own write, the last one makes them count
    c.iter().enumerate().all(|(i, (t, p))| put(&f, &format!("{i} {t} {p}\n"))) && put(&f, "c\n")
}
fn set_zero(how: &str) -> bool {
    let Some(f) = card().map(|c| format!("{}/fan_zero_rpm_enable", c.1)).filter(|f| at(f).exists()) else { return false };
    put(&f, if how == "on" { "1\n" } else { "0\n" }) && put(&f, "c\n")
}
fn card_back() {
    if let Some((_, d)) = card() { let f = format!("{d}/fan_curve"); if at(&f).exists() { put(&f, "r\n"); put(&f, "c\n"); } }
}

fn facts() -> String {
    let (w, cpu, c) = (wished(), processor(), card());
    let of = |id: &str| w.iter().find(|x| x.id == id);
    let row = |id: &str, name: &str, rpm: u64, pct: u64| {
        let x = of(id);
        let kind = x.map_or("bios", |x| &x.kind);
        let pts = x.map_or_else(|| ready("balanced").unwrap(), |x| x.curve).iter().map(|(t, p)| format!("[{t},{p}]")).collect::<Vec<_>>().join(",");
        format!("{{\"id\":{},\"name\":{},\"rpm\":{rpm},\"percent\":{pct},\"kind\":\"{kind}\",\"by\":\"{}\",\"points\":[{pts}]}}", quoted(id), quoted(x.map(|x| x.name.as_str()).filter(|n| !n.is_empty()).unwrap_or(name)), x.map_or("cpu", |x| &x.by))
    };
    let fans: Vec<String> = board().iter().enumerate().map(|(i, f)| row(&f.id, &format!("Fan {}", i + 1), f.rpm, f.percent)).collect();
    let mut o = format!("{{\"cpu\":{},\"fans\":[{}],\"lact\":{},\"laptop\":{}", cpu.unwrap_or(0), fans.join(","), at("/run/lactd.sock").exists(),
        fs::read_dir(at("/sys/class/power_supply")).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().starts_with("BAT")));
    match &c {
        Some((d, od)) => {
            let max = num(&format!("{d}/pwm1")).map_or(0, |p| (p * 100 + 127) / 255);
            let zero = read(&format!("{od}/fan_zero_rpm_enable")).and_then(|t| t.lines().find_map(|l| l.trim().parse::<u8>().ok()));
            let _ = write!(o, ",\"heat\":{},\"card\":{},\"can\":{},\"zero\":{}", card_heat(d).unwrap_or(0), row("gpu", "Graphics card", num(&format!("{d}/fan1_input")).unwrap_or(0), max), at(&format!("{od}/fan_curve")).exists(), zero.map_or("null".into(), |z| (z == 1).to_string()));
        }
        None => o += ",\"card\":null,\"can\":false,\"heat\":0,\"zero\":null",
    }
    o + "}"
}

// ---------------------------------------------------------------- the service
#[derive(Default)]
struct Ours { id: String, file: String, now: u64, still: u32, floor: u64 }

/// How a fan goes back to the BIOS. "1" would only be left over from somebody who set it by hand: then the chip's own automatic
fn automatic(id: &str, enable: &str) -> String {
    match enable.trim() { "0" | "1" => if id.starts_with("nct") { "5" } else { "2" }.into(), x => x.into() }
}
fn take(f: &Fan) -> Option<Ours> {
    let line = format!("{}\t{}\t{}\n", f.file, read(&f.file)?.trim(), automatic(&f.id, &read(&format!("{}_enable", f.file))?));
    let all = read(&format!("{RUN}/restore")).unwrap_or_default();
    // never change what can't be put back
    if !all.lines().any(|l| l.split('\t').next() == Some(&f.file)) && !put(&format!("{RUN}/restore"), &(all + &line)) { return None }
    Some(Ours { id: f.id.clone(), file: f.file.clone(), now: f.percent, ..Default::default() })
}
fn give_back(only: Option<&str>) {
    let all = read(&format!("{RUN}/restore")).unwrap_or_default();
    let mut rest = String::new();
    for l in all.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        let [file, pwm, enable] = f[..] else { continue };
        if only.is_some_and(|o| o != file) { rest += l; rest.push('\n'); continue }
        put(file, pwm);
        put(&format!("{file}_enable"), enable);
    }
    put(&format!("{RUN}/restore"), &rest);
}
/// The next step: up at once, down slowly
fn step(now: u64, want: u64) -> u64 { if want >= now { want } else if now - want <= DOWN { want } else { now - DOWN } }

fn daemon() {
    let _ = fs::create_dir_all(at(RUN));
    give_back(None); // left over from a crash
    let (mut ours, mut old, mut stamp): (Vec<Ours>, Vec<Wish>, _) = (vec![], vec![], None);
    let mut n = 0u32;
    if let Some(how) = read(ZERO) { set_zero(how.trim()); }
    loop {
        let t = fs::metadata(at(CONF)).and_then(|m| m.modified()).ok();
        let fresh = t != stamp || n == 0;
        if fresh {
            stamp = t;
            let new = wished();
            let runs = |id: &str| new.iter().any(|w| w.id == id && w.kind != "bios");
            for o in ours.extract_if(.., |o| !runs(&o.id)) { give_back(Some(&o.file)); }
            let there = board();
            for w in new.iter().filter(|w| w.id != "gpu" && w.kind != "bios") {
                if !ours.iter().any(|o| o.id == w.id) && let Some(o) = there.iter().find(|f| f.id == w.id).and_then(take) { ours.push(o) }
            }
            let gpu = |l: &[Wish]| l.iter().find(|w| w.id == "gpu" && w.kind != "bios").map(|w| w.curve);
            if gpu(&old).is_some() && gpu(&new).is_none() { card_back() }
            old = new;
            println!("fans: {} of the mainboard{}", ours.len(), if gpu(&old).is_some() { ", and the graphics card's" } else { "" });
            if ours.is_empty() && gpu(&old).is_none() { return } // nothing to do: the page starts it again
        }
        // the card's own chip follows the curve; it only has to be there still (after sleep, a reset, another program)
        if (fresh || n % 15 == 0) && let Some(w) = old.iter().find(|w| w.id == "gpu" && w.kind != "bios") && !at("/run/lactd.sock").exists() && !set_card(&w.curve) && fresh {
            eprintln!("fans: the graphics card did not take the curve");
        }
        n = n.wrapping_add(1).max(1);
        let cpu = processor();
        let gpu = card().and_then(|c| card_heat(&c.0));
        // Any question to the mainboard's chip makes its driver read all of the chip, over a slow line, while the core waits. The heat
        // comes from the processor itself, so the chip is only asked every third time
        let ask = fresh || n % 3 == 0;
        let looked_for = read(FIND).unwrap_or_default();
        for o in &mut ours {
            if looked_for.trim() == o.id { continue }
            let Some(w) = old.iter().find(|w| w.id == o.id) else { continue };
            let by = |h: Option<u64>| h.map_or(100, |h| percent(&w.curve, h));
            let mut want = match w.by.as_str() { "gpu" => by(gpu), "both" => by(cpu).max(gpu.map_or(0, |h| percent(&w.curve, h))), _ => by(cpu) };
            if cpu.is_none_or(|h| h >= TOO_HOT) { want = 100 }
            // it stands still although it should turn: this fan needs more
            let file = &o.file;
            if ask { o.still = if num(&file.replace("/pwm", "/fan").add("_input")) == Some(0) { o.still + 1 } else { 0 } }
            if o.still > 1 { o.floor = (o.now + 10).min(100); o.still = 0 }
            let next = step(o.now, want.max(o.floor));
            // the BIOS or Game Mode may have taken it back, for example after sleep
            let hand = !ask || num(&format!("{file}_enable")) == Some(1);
            if !hand { put(&format!("{file}_enable"), "1"); }
            if next != o.now || !hand || n % 15 == 0 { put(file, &(next * 255 / 100).to_string()); }
            o.now = next;
        }
        thread::sleep(EVERY);
    }
}
trait Add { fn add(self, more: &str) -> String; }
impl Add for String { fn add(mut self, more: &str) -> String { self.push_str(more); self } }

/// To hear which fan it is
fn find(id: &str) -> Result<(), &'static str> {
    let f = board().into_iter().find(|f| f.id == id).ok_or("This fan was not found.")?;
    let (pwm, enable) = (read(&f.file).unwrap_or_default(), read(&format!("{}_enable", f.file)).unwrap_or_default());
    put(FIND, id);
    let well = put(&format!("{}_enable", f.file), "1") && put(&f.file, "255");
    if well { thread::sleep(Duration::from_secs(5)) }
    put(&f.file, pwm.trim());
    put(&format!("{}_enable", f.file), enable.trim());
    let _ = fs::remove_file(at(FIND));
    if well { Ok(()) } else { Err("The mainboard did not let this fan be set.") }
}

fn change(a: &[&str]) -> Result<(), &'static str> {
    const NO: &str = "That setting is not known.";
    let mut l = wished();
    let get = |l: &mut Vec<Wish>, id: &str| -> Result<usize, &'static str> {
        if !known_id(id) { return Err(NO) }
        Ok(l.iter().position(|w| w.id == id).unwrap_or_else(|| { l.push(Wish { id: id.into(), name: String::new(), kind: "bios".into(), by: if id == "gpu" { "gpu" } else { "cpu" }.into(), curve: ready("balanced").unwrap() }); l.len() - 1 }))
    };
    match a {
        ["--find", id] if known_id(id) && *id != "gpu" => return find(id),
        ["--zero", how @ ("on" | "off")] => {
            return if !set_zero(how) { Err("The graphics card did not take it.") } else if fs::create_dir_all(at("/etc/floppaos")).is_ok() && put(ZERO, how) { Ok(()) } else { Err("It could not be saved.") };
        }
        ["--name", id, name] => {
            let name: String = name.chars().filter(|c| !c.is_control()).take(24).collect();
            let i = get(&mut l, id)?;
            l[i].name = name.trim().into();
        }
        ["--set", id, "own", by @ ("cpu" | "gpu" | "both"), points] => {
            let c = curve(points).ok_or("The points have to go up from left to right.")?;
            let i = get(&mut l, id)?;
            (l[i].kind, l[i].by, l[i].curve) = ("own".into(), (*by).into(), c);
        }
        ["--set", id, kind] if *kind == "bios" || ready(kind).is_some() => {
            let i = get(&mut l, id)?;
            l[i].kind = (*kind).into();
            if let Some(c) = ready(kind) { l[i].curve = c }
        }
        _ => return Err(NO),
    }
    if !save(&l) { return Err("It could not be saved.") }
    if a[0] == "--set" && std::env::var_os("FLOPPAOS_FANS_ROOT").is_none() {
        // it reads the file by itself while it runs, and ends when there is nothing left to do
        let ok = std::process::Command::new("systemctl").args(["start", "floppaos-fans.service"]).status().is_ok_and(|s| s.success());
        if !ok { return Err("The fan service did not start.") }
    }
    Ok(())
}

unsafe extern "C" { safe fn geteuid() -> u32; }
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a[..] {
        ["--facts"] => println!("{}", facts()),
        ["daemon"] => daemon(),
        ["restore"] => { give_back(None); if wished().iter().any(|w| w.id == "gpu" && w.kind != "bios") { card_back() } }
        [w, ..] if w.starts_with("--") => {
            if geteuid() != 0 && std::env::var_os("FLOPPAOS_FANS_ROOT").is_none() {
                use std::os::unix::process::CommandExt;
                let e = std::process::Command::new("pkexec").arg("/usr/lib/floppaos/fans").args(&args).exec();
                println!("{{\"wrong\":{}}}", quoted(&e.to_string()));
                return;
            }
            println!("{{\"wrong\":{}}}", quoted(change(&a).err().unwrap_or("")));
        }
        _ => { eprintln!("fans --facts | --set ID KIND | --name ID NAME | --zero on|off | --find ID"); std::process::exit(2) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const CARD: &str = "OD_FAN_CURVE:\n0: 0C 0%\n1: 0C 0%\n2: 0C 0%\n3: 0C 0%\n4: 0C 0%\nOD_RANGE:\nFAN_CURVE(hotspot temp): 25C 100C\nFAN_CURVE(fan speed): 23% 100%\n";
    #[test]
    fn curves() {
        let c = curve("40:30,55:40,70:60,80:80,90:100").unwrap();
        assert_eq!([20, 40, 47, 55, 75, 90, 120].map(|t| percent(&c, t)), [30, 30, 34, 40, 70, 100, 100]);
        for bad in ["", "40:30", "40:30,55:40,70:60,80:80", "40:30,40:40,70:60,80:80,90:100", "40:50,55:40,70:60,80:80,90:100", "40:10,55:40,70:60,80:80,90:100", "40:30,55:40,70:60,80:80,90:101", "4x:30,55:40,70:60,80:80,90:100"] { assert!(curve(bad).is_none(), "{bad}") }
        for k in ["quiet", "balanced", "cool", "full"] { let c = ready(k).unwrap(); assert_eq!(curve(&curve_text(&c)), Some(c), "{k}"); assert_eq!(c[4].1, 100) }
        assert_eq!((step(30, 80), step(80, 30), step(31, 30)), (80, 78, 30));
    }
    #[test]
    fn only_what_is_known() {
        for id in ["gpu", "nct6799-pwm2", "it8689-pwm1"] { assert!(known_id(id), "{id}") }
        for id in ["", "nct6799-pwm", "nct6799-pwm12", "../x-pwm1", "nct6/../x-pwm1", "amdgpu-pwm1"] { assert!(!known_id(id), "{id}") }
        assert!(wishes("nct6799-pwm2\town\tcpu\t40:30,55:40,70:60,80:80,90:100\tFront\nrubbish\nnct6799-pwm3\town\tcpu\tx\t\n").len() == 1);
    }
    #[test]
    fn reads_the_card() {
        assert_eq!((range(CARD, "temp"), range(CARD, "speed"), points(CARD).len()), (Some((25, 100)), Some((23, 100)), 5));
        let c = fitted(&[(20, 20), (21, 20), (60, 50), (99, 90), (100, 100)], CARD).unwrap();
        assert_eq!(c, [(25, 23), (26, 23), (60, 50), (99, 90), (100, 100)]);
        assert_eq!(fitted(&[(96, 20), (97, 30), (98, 50), (99, 90), (100, 100)], CARD).unwrap()[0].0, 96);
    }
}
