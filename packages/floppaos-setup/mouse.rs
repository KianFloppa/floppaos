// The Mouse page of System Settings. SPDX-License-Identifier: GPL-3.0-or-later
//   mouse --facts                  every mouse with its settings, and what the middle button does
//   mouse --set DEVICE KEY VALUE   one setting, at once and for good (the desktop, KWin, keeps it for this mouse)
//   mouse --middle scroll|paste    like Windows: click and move to scroll, or Linux's way: paste what is selected
//   mouse --hardware               DPI and polling rate of a Logitech mouse (floppaos-mouse, asks the mouse itself)
//   mouse --dpi N | --rate NAME    changes them
use std::{env, fs, path::PathBuf, process::Command};

const PATH: &str = "/org/kde/KWin/InputDevice";
const ONE: &str = "org.kde.KWin.InputDevice";
/// what the page shows and may change: name, its D-Bus type
const KEYS: [(&str, &str); 10] = [
    ("enabled", "b"), ("leftHanded", "b"), ("middleEmulation", "b"), ("pointerAcceleration", "d"), ("pointerAccelerationProfileFlat", "b"),
    ("pointerAccelerationProfileAdaptive", "b"), ("scrollFactor", "d"), ("naturalScroll", "b"), ("scrollOnButtonDown", "b"), ("scrollButtonLock", "b"),
];
const ALSO: [&str; 4] = ["supportsDisableEvents", "supportsPointerAccelerationProfileAdaptive", "supportsScrollOnButtonDown", "supportsLeftHanded"];

fn busctl(args: &[&str]) -> Option<String> {
    let o = Command::new("busctl").args(["--user", "--json=short", "--timeout=5", "--"]).args(args)   // "--": a speed below 0 is no option
        .output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// The texts of the first list in an answer: {"type":"as","data":[["event3","event5"]]}
fn list(json: &str) -> Vec<String> {
    json.split_once("[[").and_then(|(_, r)| r.split_once("]]")).map(|(l, _)| l.split(',').map(|s| s.trim().trim_matches('"').to_string()).filter(|s| is_device(s)).collect()).unwrap_or_default()
}

/// One value of GetAll's answer, as it stands there: "name":{"type":"s","data":"..."}
fn value<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let rest = json.split_once(&format!("\"{key}\":{{\"type\":\""))?.1.split_once("\"data\":")?.1;
    if let Some(text) = rest.strip_prefix('"') {
        let mut before = false;
        let end = text.find(|c| { let stop = c == '"' && !before; before = c == '\\' && !before; stop })?;
        return Some(&rest[..end + 2]);
    }
    Some(rest[..rest.find(['}', ','])?].trim())
}

fn is_device(s: &str) -> bool { s.strip_prefix("event").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) }

/// A keyboard's own "mouse" is no mouse: many gaming keyboards report one, and media keys that count as a pointer.
/// The receiver of a wireless mouse looks the same, and that is a real mouse.
fn part_of_keyboard(name: &str, keyboards: &[String]) -> bool {
    let name = name.trim_matches('"');
    if name.ends_with(" Consumer Control") || name.ends_with(" System Control") { return true }
    let Some(base) = name.strip_suffix(" Mouse") else { return false };
    let low = base.to_lowercase();
    !["receiver", "wireless", "dongle", "2.4g", "combo", "bluetooth", "unifying"].iter().any(|w| low.contains(w))
        && keyboards.iter().any(|k| { let k = k.trim_matches('"'); k == base || k.strip_suffix(" Keyboard") == Some(base) })
}

fn valid(key: &str, value: &str) -> Option<&'static str> {
    let kind = KEYS.iter().find(|k| k.0 == key)?.1;
    match kind {
        "b" => matches!(value, "true" | "false").then_some(kind),
        _ => {
            let v: f64 = value.parse().ok()?;
            let (low, high) = if key == "scrollFactor" { (0.1, 20.0) } else { (-1.0, 1.0) };
            (low..=high).contains(&v).then_some(kind)
        }
    }
}

fn config() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".config"))
}

/// There when the middle button should paste: "scroll-like-windows" looks for it
fn paste_file() -> PathBuf { config().join("floppaos/middle-pastes") }

fn facts() -> String {
    let all = |what: &str| busctl(&["call", "org.kde.KWin", PATH, "org.kde.KWin.InputDeviceManager", what]);
    let Some(pointers) = all("ListPointers") else { return "{\"mice\":[],\"missing\":true}".into() };
    let pointers = list(&pointers);
    let get = |d: &String| busctl(&["call", "org.kde.KWin", &format!("{PATH}/{d}"), "org.freedesktop.DBus.Properties", "GetAll", "s", ONE]);
    let keyboards: Vec<String> = all("ListKeyboards").map(|l| list(&l)).unwrap_or_default().iter().filter(|k| !pointers.contains(k)).filter_map(get).filter_map(|j| value(&j, "name").map(str::to_string)).collect();
    let answers: Vec<(&String, String)> = pointers.iter().filter_map(|d| Some((d, get(d)?))).collect();
    let own = |j: &str| value(j, "name").is_none_or(|n| part_of_keyboard(n, &keyboards));
    // never an empty page: with no other mouse, the keyboard's one stays
    let only = answers.iter().all(|(_, j)| own(j));
    let mice: Vec<String> = answers.iter().filter_map(|(d, j)| {
        let name = value(j, "name")?;
        if value(j, "touchpad") == Some("true") || value(j, "isVirtual") == Some("true") || !only && own(j) || name.contains(" Control\"") { return None }
        let rest: String = KEYS.iter().map(|k| k.0).chain(ALSO).filter_map(|k| Some(format!(",\"{k}\":{}", value(j, k)?))).collect();
        Some(format!("{{\"id\":\"{d}\",\"name\":{name}{rest}}}"))
    }).collect();
    format!("{{\"mice\":[{}],\"middle\":\"{}\"}}", mice.join(","), if paste_file().exists() { "paste" } else { "scroll" })
}

fn middle(paste: bool) -> bool {
    let f = paste_file();
    let kept = if paste { fs::create_dir_all(f.parent().unwrap()).and_then(|()| fs::write(&f, "")).is_ok() } else { fs::remove_file(&f).is_ok() || !f.exists() };
    kept && Command::new("kwriteconfig6").args(["--file", "kwinrc", "--group", "Wayland", "--key", "EnablePrimarySelection", "--type", "bool", if paste { "true" } else { "false" }]).status().is_ok_and(|s| s.success())
}

fn hardware(args: &[&str]) -> String {
    let said = Command::new("floppaos-mouse").args(args).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|t| t.starts_with('{') && t.ends_with('}'));
    format!("{{\"hw\":{}}}", said.unwrap_or("{\"found\":false,\"reason\":\"The mouse could not be read.\"}".into()))
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = |well: bool| println!("{{\"wrong\":\"{}\"}}", if well { "" } else { "That did not work. Unplug the mouse, plug it in again and try once more." });
    match words[..] {
        ["--facts"] => println!("{}", facts()),
        ["--set", device, key, v] if is_device(device) && valid(key, v).is_some() => done(busctl(&["set-property", "org.kde.KWin", &format!("{PATH}/{device}"), ONE, key, valid(key, v).unwrap(), v]).is_some()),
        ["--middle", how @ ("scroll" | "paste")] => done(middle(how == "paste")),
        ["--hardware"] => println!("{}", hardware(&["get"])),
        ["--dpi", n] if n.parse::<u32>().is_ok() => println!("{}", hardware(&["dpi", n])),
        ["--rate", n] if !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric()) => println!("{}", hardware(&["rate", n])),
        _ => { eprintln!("mouse --facts | --set DEVICE KEY VALUE | --middle scroll|paste | --hardware | --dpi N | --rate NAME"); std::process::exit(2) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_the_desktops_answer() {
        assert_eq!(list(r#"{"type":"as","data":[["event3","event12","x;y"]]}"#), ["event3", "event12"]);
        assert!(list(r#"{"type":"as","data":[[]]}"#).is_empty());
        let j = r#"{"type":"a{sv}","data":[{"name":{"type":"s","data":"A \"B\" C"},"enabled":{"type":"b","data":true},"scrollFactor":{"type":"d","data":1.5},"touchpad":{"type":"b","data":false}}]}"#;
        assert_eq!((value(j, "name"), value(j, "enabled"), value(j, "scrollFactor"), value(j, "touchpad"), value(j, "no")), (Some(r#""A \"B\" C""#), Some("true"), Some("1.5"), Some("false"), None));
    }
    #[test]
    fn only_mice_and_only_known_settings() {
        let k = ["\"Keychron K2\"".to_string(), "\"SteelSeries Apex\"".to_string()];
        for n in ["\"Keychron K2 Mouse\"", "\"SteelSeries Apex Mouse\"", "\"SteelSeries Apex Consumer Control\""] { assert!(part_of_keyboard(n, &k), "{n}") }
        for n in ["\"Logitech PRO X 2\"", "\"Razer Mouse\"", "\"Keychron K2 Wireless Mouse\"", "\"SteelSeries Rival\""] { assert!(!part_of_keyboard(n, &k), "{n}") }
        assert!(valid("pointerAcceleration", "-0.35").is_some() && valid("scrollFactor", "3").is_some() && valid("leftHanded", "true").is_some());
        for (k, v) in [("pointerAcceleration", "2"), ("scrollFactor", "0"), ("scrollFactor", "NaN"), ("leftHanded", "1"), ("name", "x")] { assert!(valid(k, v).is_none(), "{k} {v}") }
    }
}
