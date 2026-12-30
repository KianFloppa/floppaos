// The colors of keyboard, mouse, RAM, mainboard, fans and graphics card. For the page "Lights" in System Settings and
// floppaos-lights.service. OpenRGB knows the devices; it is started for a moment to set them and is gone again, so nothing stays in
// memory. SPDX-License-Identifier: GPL-3.0-or-later
//   lights --facts                                       what was found last time, and what is chosen
//   lights --scan                                        looks for devices (some seconds)
//   lights --set all|NAME off|color|breathe|rainbow|leave RRGGBB 0..100
//   lights --install                                     brings OpenRGB
//   lights apply                                         the service: after the start and after sleep
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

const CONF: &str = "/etc/floppaos/lights";
const HOME: &str = "/var/lib/floppaos-lights";
/// Several writers must never talk to the devices at once
const LOCK: &str = "/run/floppaos-lights.lock";
#[path = "sys.rs"]
mod sys;

fn at(p: &str) -> PathBuf { env::var_os("FLOPPAOS_LIGHTS_ROOT").map_or_else(|| p.into(), |r| Path::new(&r).join(p.trim_start_matches('/'))) }
fn quoted(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars().filter(|c| !c.is_control()) { if matches!(c, '"' | '\\') { o.push('\\') } o.push(c) }
    o + "\""
}

#[derive(Clone, PartialEq, Debug)]
struct Device { n: usize, name: String, kind: String, modes: Vec<String> }

/// OpenRGB's list: "0: Name", then "  Type:   Keyboard", "  Modes: [Direct] Static 'Rainbow Wave'"
fn devices(t: &str) -> Vec<Device> {
    let mut l: Vec<Device> = vec![];
    for line in t.lines() {
        if !line.starts_with(' ') && let Some((n, name)) = line.split_once(": ") && let Ok(n) = n.parse() {
            l.push(Device { n, name: name.trim().into(), kind: String::new(), modes: vec![] });
        } else if let Some(d) = l.last_mut() && let Some((k, v)) = line.split_once(':') {
            match k.trim() { "Type" => d.kind = v.trim().into(), "Modes" => d.modes = words(v), _ => {} }
        }
    }
    l.retain(|d| !d.modes.is_empty());
    l
}
/// [Direct] Static 'Rainbow Wave' ['Color Cycle']
fn words(t: &str) -> Vec<String> {
    let (mut l, mut now, mut inside) = (vec![], String::new(), None);
    for c in t.chars() {
        match (c, inside) {
            ('\'' | '"', None) => inside = Some(c),
            (c, Some(q)) if c == q => inside = None,
            ('[' | ']', None) => {}
            (' ', None) => if !now.is_empty() { l.push(std::mem::take(&mut now)) },
            (c, _) => now.push(c),
        }
    }
    if !now.is_empty() { l.push(now) }
    l
}

#[derive(Clone, PartialEq, Debug)]
struct Wish { name: String, how: String, color: String, bright: u8 }
fn wishes(t: &str) -> Vec<Wish> {
    t.lines().filter_map(|l| { let f: Vec<&str> = l.split('\t').collect(); let [name, how, color, bright] = f[..] else { return None }; wish(name, how, color, bright) }).collect()
}
fn wish(name: &str, how: &str, color: &str, bright: &str) -> Option<Wish> {
    let good = !name.is_empty() && name.len() < 200 && !name.chars().any(char::is_control) && matches!(how, "off" | "color" | "breathe" | "rainbow" | "leave") && color.len() == 6 && color.bytes().all(|b| b.is_ascii_hexdigit());
    let bright = bright.parse().ok().filter(|b| *b <= 100)?;
    good.then(|| Wish { name: name.into(), how: how.into(), color: color.to_uppercase(), bright })
}

/// The device's own name for an effect
fn mode<'a>(d: &'a Device, how: &str) -> Option<&'a str> {
    let any = |l: &[&str]| l.iter().find_map(|w| d.modes.iter().find(|m| m.eq_ignore_ascii_case(w))).map(String::as_str);
    match how {
        "off" => any(&["Off", "Static", "Direct", "Custom"]),
        "color" => any(&["Static", "Direct", "Custom", "Fixed", "Solid", "On"]),
        "breathe" => any(&["Breathing", "Breathe", "Pulse", "Pulsing", "Fading"]),
        _ => any(&["Rainbow Wave", "Rainbow", "Spectrum Cycle", "Color Cycle", "Spectrum Wave", "Color Wave", "Wave", "Colorshift", "Cycle"]),
    }
}
fn faded(color: &str, bright: u8) -> String {
    (0..3).map(|i| format!("{:02X}", u8::from_str_radix(&color[i * 2..i * 2 + 2], 16).unwrap_or(0) as u32 * bright as u32 / 100)).collect()
}
/// What OpenRGB is told, everything in one start
fn order(l: &[Device], w: &[Wish]) -> Vec<String> {
    let mut a = vec![];
    for d in l {
        // its own wish first, then the one for all
        let Some(x) = w.iter().find(|x| x.name == d.name).or_else(|| w.iter().find(|x| x.name == "all")).filter(|x| x.how != "leave") else { continue };
        let Some(m) = mode(d, &x.how) else { continue };
        a.extend(["-d".into(), d.n.to_string(), "-m".into(), m.to_string()]);
        match x.how.as_str() {
            "off" => if !m.eq_ignore_ascii_case("off") { a.extend(["-c".into(), "000000".into()]) },
            // brightness by the color itself: only few devices know another one
            "color" | "breathe" => a.extend(["-c".into(), faded(&x.color, x.bright), "-b".into(), "100".into()]),
            _ => a.extend(["-b".into(), x.bright.to_string()]),
        }
    }
    a
}

fn openrgb(args: &[String]) -> Result<String, String> {
    let _ = fs::create_dir_all(at(HOME));
    let _ = Command::new("modprobe").args(["-a", "-q", "i2c-dev", "i2c-piix4", "i2c-i801"]).status();
    let o = Command::new("timeout").args(["60", "openrgb", "--noautoconnect"]).args(args)
        .env("HOME", at(HOME)).env("XDG_CONFIG_HOME", at(HOME)).env("QT_QPA_PLATFORM", "offscreen").output().map_err(|e| e.to_string())?;
    let t = String::from_utf8_lossy(&o.stdout).into_owned();
    if o.status.success() { return Ok(t) }
    Err(t.lines().chain(String::from_utf8_lossy(&o.stderr).lines()).find(|l| l.contains("Error")).unwrap_or("OpenRGB did not finish.").into())
}
fn there() -> bool { env::var_os("PATH").is_some_and(|p| env::split_paths(&p).any(|d| d.join("openrgb").exists())) }
fn list_file() -> String { format!("{HOME}/devices") }
fn scan() -> Result<Vec<Device>, String> {
    let t = openrgb(&["--list-detailed".into()])?;
    let l = devices(&t);
    // the page runs without rights and reads it: only names and modes, no serial numbers
    let s: String = l.iter().map(|d| format!("{}: {}\n  Type: {}\n  Modes: {}\n", d.n, d.name, d.kind, d.modes.iter().map(|m| format!("'{}'", m.replace('\'', " "))).collect::<Vec<_>>().join(" "))).collect();
    fs::write(at(&list_file()), s).map_err(|e| e.to_string())?;
    Ok(l)
}
fn apply(w: &[Wish]) -> Result<(), String> {
    let l = scan()?;
    let a = order(&l, w);
    if a.is_empty() { return Ok(()) }
    openrgb(&a).map(|_| ())
}

fn facts() -> String {
    let t = fs::read_to_string(at(&list_file())).ok();
    let w = wishes(&fs::read_to_string(at(CONF)).unwrap_or_default());
    let one = |x: Option<&Wish>| x.map_or("null".into(), |x| format!("{{\"how\":\"{}\",\"color\":\"{}\",\"bright\":{}}}", x.how, x.color, x.bright));
    let l: Vec<String> = devices(t.as_deref().unwrap_or("")).iter().map(|d| {
        let can: Vec<String> = ["off", "color", "breathe", "rainbow"].iter().filter(|h| mode(d, h).is_some()).map(|h| format!("\"{h}\"")).collect();
        format!("{{\"name\":{},\"kind\":{},\"can\":[{}],\"now\":{}}}", quoted(&d.name), quoted(&d.kind), can.join(","), one(w.iter().find(|x| x.name == d.name)))
    }).collect();
    format!("{{\"there\":{},\"looked\":{},\"devices\":[{}],\"all\":{}}}", there(), t.is_some(), l.join(","), one(w.iter().find(|x| x.name == "all")))
}

fn change(a: &[&str]) -> Result<(), String> {
    match a {
        ["--scan"] => scan().map(|_| ()),
        ["--set", name, how, color, bright] => {
            let x = wish(name, how, color, bright).ok_or("That setting is not known.")?;
            let mut w = wishes(&fs::read_to_string(at(CONF)).unwrap_or_default());
            // "all" means all: no device keeps something else
            if x.name == "all" { w.clear() } else { w.retain(|o| o.name != x.name) }
            w.push(x);
            let t: String = w.iter().map(|x| format!("{}\t{}\t{}\t{}\n", x.name, x.how, x.color, x.bright)).collect();
            fs::create_dir_all(at("/etc/floppaos")).and_then(|()| fs::write(at(CONF), t)).map_err(|e| e.to_string())?;
            apply(&w)
        }
        _ => Err("That setting is not known.".into()),
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let test = env::var_os("FLOPPAOS_LIGHTS_ROOT").is_some();
    match a[..] {
        ["--facts"] => println!("{}", facts()),
        ["--install"] => {
            use std::os::unix::process::CommandExt;
            println!(" 0% Installing OpenRGB");
            println!("error: {}", Command::new("pkexec").args(["/usr/lib/floppaos/install-app", "openrgb"]).exec());
            std::process::exit(1);
        }
        ["apply"] => {
            let w = wishes(&fs::read_to_string(at(CONF)).unwrap_or_default());
            if w.is_empty() || !there() { return }
            let _one = fs::File::create(at(LOCK)).inspect(|f| { sys::alone(f); });
            if let Err(e) = apply(&w) { eprintln!("lights: {e}"); std::process::exit(1) }
        }
        ["--scan"] | ["--set", ..] => {
            if !sys::is_root() && !test {
                use std::os::unix::process::CommandExt;
                println!("{{\"wrong\":{}}}", quoted(&Command::new("pkexec").arg("/usr/lib/floppaos/lights").args(&args).exec().to_string()));
                return;
            }
            let _ = fs::create_dir_all(at("/run"));
            let f = fs::File::create(at(LOCK));
            let free = f.as_ref().is_ok_and(sys::alone);
            println!("{{\"wrong\":{}}}", quoted(&if free { change(&a).err().unwrap_or_default() } else { "The lights are being set already. Try again in a moment.".into() }));
        }
        _ => { eprintln!("lights --facts | --scan | --set all|NAME off|color|breathe|rainbow|leave RRGGBB 0..100 | --install | apply"); std::process::exit(2) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const LIST: &str = "0: Corsair Vengeance RGB DDR5\n  Type:           DRAM\n  Description:    RAM: with a colon\n  Modes: [Direct] 'Color Shift' 'Rainbow Wave' Static Off\n  Zones: Stick\n  LEDs: 'LED 1' 'LED 2'\n\n1: Wooting 60HE\n  Type:           Keyboard\n  Serial:         ABC\n  Modes: [Direct]\n\n2: Odd\n  Type: Unknown\n\n";
    #[test]
    fn reads_the_list() {
        let l = devices(LIST);
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].name.as_str(), l[0].kind.as_str(), l[0].modes.len()), ("Corsair Vengeance RGB DDR5", "DRAM", 5));
        assert_eq!((mode(&l[0], "rainbow"), mode(&l[0], "color"), mode(&l[0], "breathe"), mode(&l[1], "off")), (Some("Rainbow Wave"), Some("Static"), None, Some("Direct")));
        assert_eq!(words("['A B'] C"), ["A B", "C"]);
    }
    #[test]
    fn one_order_for_all() {
        let l = devices(LIST);
        let w = |n: &str, h: &str| wish(n, h, "ff8000", "50").unwrap();
        assert_eq!(order(&l, &[w("all", "color")]).join(" "), "-d 0 -m Static -c 7F4000 -b 100 -d 1 -m Direct -c 7F4000 -b 100");
        assert_eq!(order(&l, &[w("all", "off"), w("Wooting 60HE", "leave")]).join(" "), "-d 0 -m Off");
        assert_eq!(order(&l, &[w("Wooting 60HE", "off")]).join(" "), "-d 1 -m Direct -c 000000");
        assert!(order(&l, &[w("Wooting 60HE", "rainbow")]).is_empty());
    }
    #[test]
    fn only_what_is_known() {
        assert!(wish("all", "color", "FFFFFF", "100").is_some());
        for (n, h, c, b) in [("", "color", "FFFFFF", "1"), ("a\tb", "color", "FFFFFF", "1"), ("a", "boom", "FFFFFF", "1"), ("a", "color", "FFFFF", "1"), ("a", "color", "GGGGGG", "1"), ("a", "color", "FFFFFF", "101"), ("a", "color", "FFFFFF", "-1")] { assert!(wish(n, h, c, b).is_none(), "{n} {h} {c} {b}") }
    }
}
