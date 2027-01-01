// Apps: what is behind the page Apps in System Settings. SPDX-License-Identifier: GPL-3.0-or-later
//   floppaos-apps                        opens the page
//   floppaos-apps --uninstall X.desktop  opens it and asks about this app ("Uninstall" in the start menu)
//   floppaos-apps --facts | --updates    what the page shows, as JSON
//   floppaos-apps --add PACKAGE... | --update PACKAGE... | --remove PACKAGE    asks for the password and does it
use std::collections::{BTreeMap, HashMap, HashSet};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::{env, fs, process::Command};
#[path = "json.rs"]
mod json;
use json::{Json, list, quoted};

const HELPER: &str = "/usr/lib/floppaos/remove-app";
const INSTALLER: &str = "/usr/lib/floppaos/install-app";
/// Not offered any more, but still there for whoever has it: it has no menu entry of its own
const MANGOHUD: (&str, &str, &str) = ("FPS overlay for games (MangoHud)", "mangohud", "speedometer");
/// Our faster build of AMD's driver (packages/floppaos-radv): no menu entry either. Only for AMD cards
const DRIVER: (&str, &str, &str) = ("Faster AMD driver (trial)", "floppaos-radv", "speedometer");
const DRIVER_ON: &str = "On by itself, there is nothing to switch. Helps when the processor is the limit, not the graphics card. After a new driver the first minutes of each game can stutter once";
const DRIVER_ADD: &str = "For when the processor is the limit, not the graphics card. Same picture. Install it and that is all";
/// Apps that can be added with one button (name, package, icon); install-app accepts exactly these packages
const CATALOGUE: [(&str, &str, &str); 20] = [("Steam", "steam", "steam"), ("Epic Games", "floppaos-epic", "applications-games"),
    ("Claude", "floppaos-claude", "applications-internet"), ("Discord", "discord", "discord"),
    ("Floppa Browser", "floppa-browser", "floppa-browser"), ("Floppa Studio", "floppa-studio", "floppa-studio"),
    ("Floppa StreamChat", "floppaos-streamchat", "floppa-streamchat"), ("Floppa Cut (video editor)", "floppaos-cut", "floppa-cut"),
    ("Floppa Beats (music)", "floppaos-beats", "floppa-beats"),
    ("FINALS-DATA", "floppaos-finals-data", "floppaos-finals-data"), ("Floppa Shot", "floppaos-shot", "floppa-shot"),
    ("Floppad", "floppaos-notepad", "floppa-notepad"), ("Floppa Media", "floppaos-media", "floppa-media"),
    ("Floppa Files", "floppaos-files", "floppa-files"), ("Floppa Task Manager", "floppaos-task-manager", "floppa-task-manager"),
    ("Floppa Terminal", "floppaos-terminal", "floppa-terminal"), ("Floppa Calculator", "floppaos-calculator", "floppa-calculator"),
    DRIVER,
    // last on purpose: FloppaOS does not advertise its maker's own games and chat
    ("FloppaChat", "floppaos-chat", "floppaos-chat"), ("Floppa Launcher", "floppaos-launcher", "floppa-launcher")];
/// Sets of apps that are ticked with one click; the installer's page has the same ones (branding/floppaos/extra-apps.qml)
const SETS: [(&str, &[&str]); 4] = [("Gaming", &["steam", "discord", "floppaos-epic"]), ("Streaming", &["discord", "floppa-studio", "floppaos-streamchat"]),
    ("Making videos", &["floppaos-cut", "floppa-studio"]), ("Making music", &["floppaos-beats"])];
const OURS: [&str; 16] = ["floppaos-files", "floppaos-terminal", "floppaos-calculator", "floppaos-task-manager", "floppaos-shot", "floppaos-notepad", "floppaos-media", "floppaos-launcher", "floppaos-chat",
    "floppaos-streamchat", "floppaos-finals-data", "floppaos-epic", "floppaos-claude", "floppaos-cut", "floppaos-beats", DRIVER.1];
/// They come with a small package that fetches the real app, whose version pacman does not know
const FETCHED: [&str; 2] = ["floppaos-epic", "floppaos-claude"];
const SYSTEM: [&str; 3] = ["floppaos-", "plasma-", "linux"];
const KEEP: [&str; 7] = ["kwin", "systemsettings", "pacman", "base", "sudo", "systemd", "grub"];

fn removable(p: &str) -> bool { OURS.contains(&p) || !(SYSTEM.iter().any(|s| p.starts_with(s)) || KEEP.contains(&p)) }
fn text(p: &Path) -> Option<String> { fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned()) }
fn pacman(args: &[&str]) -> String {
    Command::new("pacman").args(args).env("LC_ALL", "C").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}
/// "1:26.3.3-1" is 26.3.3 for everybody but pacman
fn short(v: &str) -> &str { let v = v.split_once(':').map_or(v, |x| x.1); v.rsplit_once('-').map_or(v, |x| x.0) }
fn names(args: &[&str]) -> HashSet<String> { pacman(args).split_whitespace().map(String::from).collect() }

/// (name, icon) of a menu entry that the app menu shows
fn entry(file: &str, stem: &str) -> Option<(String, String)> {
    let mut d: HashMap<String, &str> = HashMap::new();
    let mut inside = false;
    for l in file.lines().map(str::trim) {
        if l.starts_with('[') { inside = l == "[Desktop Entry]"; continue }
        if inside && !l.starts_with('#') && let Some((k, v)) = l.split_once('=') { d.insert(k.trim().to_lowercase(), v.trim()); }
    }
    let is = |k: &str| d.get(k) == Some(&"true");
    if is("nodisplay") || is("hidden") || d.get("type") != Some(&"Application") { return None }
    Some((d.get("name").unwrap_or(&stem).to_string(), d.get("icon").unwrap_or(&"application-x-executable").to_string()))
}

struct App { name: String, icon: String, pkg: String, desktop: String }

/// The apps that can be uninstalled. menu: the folder with the menu entries, own: the one whose entries win over it
fn apps(menu: &Path, own: &Path) -> Vec<App> {
    let mut found = BTreeMap::new();
    for e in fs::read_dir(menu).into_iter().flatten().flatten() {
        let file = e.file_name().to_string_lossy().into_owned();
        let Some(stem) = file.strip_suffix(".desktop") else { continue };
        // hidden on this PC: a copy with NoDisplay wins over the package's entry (floppaos-look's left-out makes some)
        if text(&own.join(&file)).is_some_and(|t| t.lines().any(|l| l == "NoDisplay=true")) { continue }
        if let Some(it) = text(&e.path()).and_then(|t| entry(&t, stem)) { found.insert(e.path().to_string_lossy().into_owned(), (it, file.clone())); }
    }
    if found.is_empty() { return vec![] }
    let owners = pacman(&["-Qo"].into_iter().chain(found.keys().map(String::as_str)).collect::<Vec<_>>());
    // parts of other programs cannot be uninstalled on their own
    let (parts, loose) = (names(&["-Qdq"]), names(&["-Qdtq"]));
    let mut by_pkg: HashMap<&str, App> = HashMap::new();
    for l in owners.lines() {
        let Some((path, rest)) = l.split_once(" is owned by ") else { continue };
        let (Some(((name, icon), desktop)), Some(pkg)) = (found.get(path), rest.split_whitespace().next()) else { continue };
        // a package with several menu entries is one app here
        if removable(pkg) && (!parts.contains(pkg) || loose.contains(pkg)) && by_pkg.get(pkg).is_none_or(|a| *name < a.name) {
            by_pkg.insert(pkg, App { name: name.clone(), icon: icon.clone(), pkg: pkg.into(), desktop: desktop.clone() });
        }
    }
    let mut all: Vec<App> = by_pkg.into_values().collect();
    all.sort_by_key(|a| (a.name.to_lowercase(), a.pkg.clone()));
    all
}

fn facts() -> String {
    let all = pacman(&["-Q"]);
    let there: HashMap<&str, &str> = all.lines().filter_map(|l| l.split_once(' ')).collect();
    let missing = |p: &str| !there.contains_key(p);
    let line = |n: &str, i: &str, p: &str, d: &str, note: &str| format!("{{\"name\": {}, \"icon\": {}, \"pkg\": {}, \"desktop\": {}, \"note\": {}, \"version\": {}, \"alone\": {}}}", quoted(n), quoted(i), quoted(p), quoted(d), quoted(note),
        quoted(if FETCHED.contains(&p) { "" } else { short(there.get(p).unwrap_or(&"")) }), alone(p));
    let mut installed: Vec<String> = apps(Path::new("/usr/share/applications"), Path::new("/usr/local/share/applications")).iter().map(|a| line(&a.name, &a.icon, &a.pkg, &a.desktop, "")).collect();
    if !missing(MANGOHUD.1) { installed.push(line(MANGOHUD.0, MANGOHUD.2, MANGOHUD.1, "", "Launch options in Steam: mangohud %command%")) }
    if !missing(DRIVER.1) { installed.push(line(DRIVER.0, DRIVER.2, DRIVER.1, "", DRIVER_ON)) }
    // an app's own icon only comes with the app: before that, the copy that floppaos-setup brings
    let picture = |p: &str, i: &str| { let f = format!("/usr/share/floppaos/app-icons/{p}.png"); if Path::new(&f).is_file() { f } else { i.into() } };
    let add = CATALOGUE.iter().filter(|a| missing(a.1) && (a.1 != DRIVER.1 || Path::new("/sys/module/amdgpu").exists() && !missing("vulkan-radeon"))).map(|(n, p, i)| format!("{{\"name\": {}, \"icon\": {}, \"pkg\": {}, \"note\": {}}}", quoted(n), quoted(&picture(p, i)), quoted(p), quoted(if *p == DRIVER.1 { DRIVER_ADD } else { "" })));
    let sets = SETS.iter().filter_map(|(n, all)| {
        let left: Vec<String> = all.iter().filter(|p| missing(p)).map(|p| quoted(p)).collect();
        (!left.is_empty()).then(|| format!("{{\"name\": {}, \"pkgs\": {}}}", quoted(n), list(left)))
    });
    format!("{{\"installed\": {}, \"missing\": {}, \"sets\": {}}}", list(installed), list(add), list(sets))
}

/// Can it be updated without the rest of the system? Ours, and those that bring everything they need
/// The driver has to fit the system's, so it comes with the system update
fn alone(p: &str) -> bool { p != DRIVER.1 && CATALOGUE.iter().any(|a| a.1 == p) }

/// No password needed. "Update FloppaOS" looks, so that both pages say the same
fn updates() -> String {
    let said = Command::new("timeout").args(["200", "floppaos-update", "--check"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let (looked, new) = answer(said.lines().last().unwrap_or(""));
    format!("{{\"updates\": {{{new}}}, \"looked\": \"{looked}\"}}")
}
fn answer(line: &str) -> (&'static str, String) {
    let a = Json::read(line).unwrap_or(Json::Nothing);
    (match a.get("found").text() { Some("some") => "some", Some("none") => "none", _ => "failed" }, new_ones(a.get("output").text().unwrap_or("")))
}
/// "steam 1.0-1 -> 1.1-1" and so on
fn new_ones(t: &str) -> String {
    let words = t.lines().filter(|l| l.contains(" -> ")).map(|l| l.split_whitespace().collect::<Vec<_>>());
    words.map(|w| format!("{}: {}", quoted(w[0]), quoted(short(w[w.len() - 1])))).collect::<Vec<_>>().join(", ")
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let become_ = |c: &mut Command| { eprintln!("{}", c.exec()); std::process::exit(127) };   // only comes back when the program is missing
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--facts", ..] => println!("{}", facts()),
        ["--updates", ..] => println!("{}", updates()),
        ["--add", _, ..] => become_(Command::new("pkexec").arg(INSTALLER).args(&args[1..])),
        ["--update", _, ..] => become_(Command::new("pkexec").args([INSTALLER, "--update"]).args(&args[1..])),
        ["--remove", p] => become_(Command::new("pkexec").args([HELPER, p])),
        ref other => {
            if let ["--uninstall", app, ..] = other && let Some(d) = env::var_os("XDG_RUNTIME_DIR") {
                let _ = fs::write(Path::new(&d).join("floppaos-page-apps.wanted"), app.strip_prefix("applications:").unwrap_or(app));
            }
            become_(Command::new("systemsettings").arg("kcm_floppaos_apps"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn menu_entries() {
        let e = "[Desktop Entry]\nType=Application\nName=Foo \"x\"\nName[de]=Fu\nIcon = foo\n[Desktop Action new]\nName=New window\nNoDisplay=true\n";
        assert_eq!(entry(e, "foo"), Some(("Foo \"x\"".into(), "foo".into())));
        assert_eq!(entry("[Desktop Entry]\nType=Application\n", "foo"), Some(("foo".into(), "application-x-executable".into())));
        assert_eq!(entry("[Desktop Entry]\nType=Link\nName=a\n", "foo"), None);
        assert_eq!(entry("[Desktop Entry]\nType=Application\nNoDisplay=true\n", "foo"), None);
    }
    #[test]
    fn what_stays() { assert!(removable("steam") && removable("floppaos-cut") && removable("floppaos-beats") && !removable("floppaos-setup") && !removable("linux-zen") && !removable("kwin")) }
    #[test]
    fn updates_are_read() { assert_eq!(new_ones("steam 1.0-1 -> 1.1-1\n:: nothing\n"), "\"steam\": \"1.1\"");
        assert_eq!(answer(r#"{"found": "some", "names": "x", "output": "steam 1.0-1 -> 1:1.1-1\nmesa 1-1 -> 2-1\n"}"#), ("some", "\"steam\": \"1.1\", \"mesa\": \"2\"".into()));
        assert_eq!([answer("{\"found\": \"none\", \"output\": \"\"}").0, answer("{\"found\": \"slow\"}").0, answer("").0], ["none", "failed", "failed"]);
    }
    #[test]
    fn on_their_own() { assert!(alone("steam") && alone("floppaos-files") && !alone("gimp") && !alone("floppaos-setup")) }
}
