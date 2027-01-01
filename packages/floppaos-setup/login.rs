// floppaos-user-defaults: at every login. System Settings without pages for hardware this PC does not have, its size on this screen, and a
// taskbar on a monitor that is new. What happens only once per user is in first-login, which starts only while something of it is left.
// (Looking at the drives once a day: floppaos-drive-health.timer.) SPDX-License-Identifier: GPL-3.0-or-later
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, fs};
#[path = "json.rs"]
mod json;
use json::Json;

/// (its mark, what it needs): the parts of first-login. A part whose need is not there is left for later
const ONCE: [(&str, &str); 17] = [("search-keys-1", "/usr/share/applications/floppaos-search.desktop"), ("search-1", "/usr/bin/balooctl6"), ("taskbar-2", "/usr/share/plasma/plasmoids/org.floppaos.spacer"), ("wallet-off-1", "/usr/bin/kwriteconfig6"), ("media-1", "/usr/share/applications/floppa-media.desktop"), ("scale-1", "/usr/bin/kscreen-doctor"),
    ("splash-animations-1", "/usr/bin/kwriteconfig6"), ("taskmanager-1", "/usr/share/applications/floppa-task-manager.desktop"), ("taskbar-1", "/usr/share/applications/floppaos-taskbar.desktop"), ("files-1", "/usr/share/applications/floppa-files.desktop"), ("terminal-1", "/usr/share/applications/floppa-terminal.desktop"),
    ("alt-tab-1", "/usr/share/kwin/tabbox/floppaos"), ("pages-1", "/usr/bin/kwriteconfig6"), ("mail-1", "/usr/share/applications/floppaos-mail.desktop"), ("emoji-1", "/usr/share/applications/floppaos-emoji.desktop"), ("user-defaults-2", "/usr/bin/kwriteconfig6"),
    // asked only when Windows is here too, and then once
    ("starts-1", "/usr/bin/kdialog")];
const GROUP: &str = "KDE Control Module Restrictions";

fn folder(name: &str, usual: &str) -> PathBuf { env::var_os(name).filter(|v| !v.is_empty()).map_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(usual), PathBuf::from) }
fn said(c: &[&str]) -> Option<String> { let o = Command::new(c[0]).args(&c[1..]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?; o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned()) }

/// Which kinds of input devices there are, as udev marks them: [touch screen, tablet, touchpad]
fn devices(udev: &Path) -> [bool; 3] {
    let mut has = [false; 3];
    for f in fs::read_dir(udev).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with("c13:")) {
        let t = fs::read_to_string(f.path()).unwrap_or_default();
        for (h, k) in has.iter_mut().zip(["TOUCHSCREEN", "TABLET", "TOUCHPAD"]) { *h |= t.lines().any(|l| l.strip_prefix("E:ID_INPUT_").and_then(|l| l.strip_prefix(k)) == Some("=1")) }
    }
    has
}
/// The pages that are hidden in a kdeglobals
fn hidden(kdeglobals: &str) -> Vec<(String, bool)> {
    let mut here = false;
    kdeglobals.lines().filter_map(|l| {
        let l = l.trim();
        if l.starts_with('[') { here = l == format!("[{GROUP}]"); return None }
        let (k, v) = l.split_once('=').filter(|_| here)?;
        Some((k.trim().to_string(), v.trim() == "false"))
    }).collect()
}
/// "--small", for first-login: the screens with 2560 x 1440 that are at 100 %
fn small(outputs: &str) -> Vec<String> {
    let size = |o: &Json, k: &str| o.get("modes").list().iter().find(|m| m.get("id") == o.get("currentModeId")).and_then(|m| m.get("size").get(k).number());
    let all = Json::read(outputs).unwrap_or(Json::Nothing);
    all.get("outputs").list().iter().filter(|o| *o.get("enabled") == Json::Is(true) && size(o, "width") == Some(2560.0) && size(o, "height") == Some(1440.0) && o.get("scale").number() == Some(1.0))
        .filter_map(|o| if let Json::Text(n) = o.get("name") { Some(n.clone()) } else { None }).collect()
}
/// 1.25 when every screen has room for it
fn factor(outputs: &str) -> &'static str {
    let all = Json::read(outputs).unwrap_or(Json::Nothing);
    let room = all.get("outputs").list().iter().filter(|o| *o.get("enabled") == Json::Is(true)).filter_map(|o| {
        let m = o.get("modes").list().iter().find(|m| m.get("id") == o.get("currentModeId"))?.get("size");
        Some(m.get("width").number()?.min(m.get("height").number()?) / o.get("scale").number().filter(|s| *s > 0.0).unwrap_or(1.0))
    }).reduce(f64::min);
    if room.is_some_and(|r| r >= 1100.0) { "1.25" } else { "1" }
}
fn pages() {
    let [touch, tablet, pad] = devices(&env::var_os("FLOPPAOS_UDEV").map_or("/run/udev/data".into(), PathBuf::from));
    // on-screen keyboards, and the programs for typing Chinese, Japanese and so on, are chosen on that page
    let keyboard = touch || fs::read_dir("/usr/share/applications").into_iter().flatten().flatten().any(|f| f.path().extension().is_some_and(|e| e == "desktop") && fs::read(f.path()).is_ok_and(|t| String::from_utf8_lossy(&t).lines().any(|l| l == "X-KDE-Wayland-VirtualKeyboard=true")));
    let mut now = hidden(&fs::read_to_string("/etc/xdg/kdeglobals").unwrap_or_default());
    now.extend(hidden(&fs::read_to_string(folder("XDG_CONFIG_HOME", ".config").join("kdeglobals")).unwrap_or_default()));
    for (page, show) in [("kcm_kwintouchscreen", touch), ("kcm_touchscreen", touch), ("kcm_tablet", tablet), ("kcm_touchpad", pad), ("kcm_virtualkeyboard", keyboard)] {
        let is = now.iter().rev().find(|x| x.0 == page).is_some_and(|x| x.1);
        if is == show { let _ = Command::new("kwriteconfig6").args(["--file", "kdeglobals", "--group", GROUP, "--key", page, if show { "--delete" } else { "false" }]).status(); }
    }
}
fn main() {
    if env::args().nth(1).as_deref() == Some("--small") { for n in small(&said(&["kscreen-doctor", "-j"]).unwrap_or_default()) { println!("{n}") } return }
    let state = folder("XDG_STATE_HOME", ".local/state").join("floppaos");
    let _ = fs::create_dir_all(&state);
    // an update can have brought new icons: they get the chosen color too
    if folder("XDG_CONFIG_HOME", ".config").join("floppaos-icons").exists() { let _ = Command::new("/usr/lib/floppaos/icon-color").arg("--apply").status(); }
    if state.join("taskbar-every").exists() { let _ = Command::new("/usr/lib/floppaos/taskbar-look").arg("--login").status(); }
    if Path::new("/usr/bin/kwriteconfig6").exists() || env::var_os("FLOPPAOS_UDEV").is_some() { pages() }
    if let Some(o) = said(&["kscreen-doctor", "-j"]) {
        let (f, new) = (state.join("settings-scale"), format!("{}\n", factor(&o)));
        if fs::read_to_string(&f).ok().as_ref() != Some(&new) { let _ = fs::write(f, new); }
    }
    let left = |(mark, need): &(&str, &str)| !state.join(mark).exists() && Path::new(need).exists() &&
        (*mark != "starts-1" || !Path::new("/run/archiso").exists() && !Path::new("/var/lib/floppaos/starts").exists() && said(&["/usr/lib/floppaos/restart-into", "starts"]).is_some_and(|s| !s.trim().is_empty()));
    if ONCE.iter().any(left) { let _ = Command::new("bash").arg("/usr/lib/floppaos/first-login").status(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn json_is_read() {
        let j = Json::read(r#" {"a": [1, -2.5e1, "x\"\u00e4\n", null, true], "b": {}, "c": []} "#).unwrap();
        assert_eq!(j.get("a").list(), [Json::Number(1.0), Json::Number(-25.0), Json::Text("x\"ä\n".into()), Json::Nothing, Json::Is(true)]);
        for bad in ["", "{", "[1,", "{\"a\" 1}", "[1] x", "\"\\u12", "nul", &"[".repeat(500)] { assert!(Json::read(bad).is_none(), "{bad}") }
    }
    #[test]
    fn how_big_the_settings_are() {
        let o = |on: bool, w: u32, h: u32, s: f64| format!(r#"{{"enabled": {on}, "scale": {s}, "currentModeId": "2", "modes": [{{"id": "1", "size": {{"width": 9999, "height": 9999}}}}, {{"id": "2", "size": {{"width": {w}, "height": {h}}}}}]}}"#);
        let f = |l: &[String]| factor(&format!(r#"{{"outputs": [{}]}}"#, l.join(",")));
        assert_eq!(small(&format!(r#"{{"outputs": [{}, {}]}}"#, o(true, 2560, 1440, 1.0).replace("{\"enabled\"", "{\"name\": \"DP-1\", \"enabled\""), o(true, 2560, 1440, 1.25))), ["DP-1"]);
        assert_eq!([f(&[o(true, 2560, 1440, 1.25)]), f(&[o(true, 1920, 1080, 1.0)]), f(&[o(true, 3840, 2160, 1.5), o(true, 1920, 1080, 1.0)]), f(&[o(true, 2560, 1440, 1.0), o(false, 800, 600, 1.0)]), f(&[]), factor("x")], ["1.25", "1", "1", "1.25", "1", "1"]);
    }
    #[test]
    fn every_part_of_first_login_is_known() {
        let t = include_str!("first-login");
        for (m, _) in ONCE { assert!(t.contains(&format!("floppaos/{m}\"")), "{m}") }
        assert_eq!(t.matches("/.local/state}/floppaos/").count(), ONCE.len());
    }
    #[test]
    fn hidden_pages() { assert_eq!(hidden("[A]\nx=false\n[KDE Control Module Restrictions]\nkcm_tablet=false\nkcm_a=true\n\n[B]\ny=false"), [("kcm_tablet".to_string(), true), ("kcm_a".to_string(), false)]) }
}
