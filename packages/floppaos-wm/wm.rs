// Which window manager starts: ours (KDE's KWin, built by FloppaOS with a few changes) or the one of KDE's package. SPDX-License-Identifier: GPL-3.0-or-later
//   /usr/lib/floppaos/wm/bin/kwin_wayland ...    what KDE's kwin_wayland_wrapper starts instead of /usr/bin/kwin_wayland (floppaos-wm.conf)
//   floppaos-wm facts | off | on                 which one runs at the next login, and why
// KDE's own runs when: ours was built for another version of KWin or Qt; ours crashed (for the rest of the session, and until the next update of
// the package when that was within two minutes after the start); the desktop did not come up twice in a row; somebody switched it off.
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs};

const SOON: u64 = 120;

struct Here { own: PathBuf, kdes: PathBuf, pacman: PathBuf, state: PathBuf, run: PathBuf }

fn folder(name: &str, usual: &str) -> PathBuf { env::var_os(name).filter(|v| !v.is_empty()).map_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(usual), PathBuf::from) }
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

impl Here {
    fn new() -> Self {
        let state = folder("XDG_STATE_HOME", ".local/state").join("floppaos/wm");
        Here { own: "/usr/lib/floppaos/wm".into(), kdes: "/usr/bin/kwin_wayland".into(), pacman: "/var/lib/pacman/local".into(), run: env::var_os("XDG_RUNTIME_DIR").map_or_else(|| state.clone(), PathBuf::from).join("floppaos-wm-started"), state }
    }
    fn read(&self, name: &str) -> String { fs::read_to_string(self.state.join(name)).unwrap_or_default().trim().into() }
    fn write(&self, name: &str, text: &str) { let _ = fs::create_dir_all(&self.state).and_then(|()| fs::write(self.state.join(name), text)); }
    /// The build for this processor
    fn binary(&self) -> PathBuf {
        let v3 = self.own.join("v3/kwin_wayland");
        if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("bmi2") && is_x86_feature_detected!("fma") && is_x86_feature_detected!("lzcnt") && is_x86_feature_detected!("movbe") && v3.exists() { v3 } else { self.own.join("kwin_wayland") }
    }
    fn mark(&self) -> String { fs::metadata(self.binary()).map_or(String::new(), |m| format!("{}-{}-{}", m.ino(), m.size(), m.mtime())) }
    /// "kwin 6.8.4-3" and "qt6-base 6.12.": is a package installed whose version begins like that?
    fn fits(&self) -> bool {
        let want = fs::read_to_string(self.own.join("built-for")).unwrap_or_default();
        let there: Vec<String> = fs::read_dir(&self.pacman).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        let one = |l: &str| l.split_once(' ').is_some_and(|(n, v)| if v.ends_with('.') { there.iter().any(|t| t.starts_with(&format!("{n}-{v}"))) } else { there.contains(&format!("{n}-{v}")) });
        want.lines().count() > 0 && want.lines().all(one)
    }
    /// Why not ours, or nothing
    fn why(&self) -> &'static str {
        let mark = self.mark();
        if mark.is_empty() { "not installed" }
        else if self.state.join("off").exists() { "off" }
        else if !self.fits() { "made for another version" }
        else if self.read("broken") == mark { "it crashed" }
        else if self.read("trying").parse().unwrap_or(0) >= 2 { "the desktop did not come up" }
        else { "" }
    }
    /// What to start. again: KDE's wrapper starts it once more after a crash
    fn choose(&self, again: bool) -> PathBuf {
        if again {
            // ours only counts when it was ours that ran
            if let Some(t) = fs::read_to_string(&self.run).ok().and_then(|t| t.trim().parse::<u64>().ok()) && now().saturating_sub(t) < SOON { self.write("broken", &self.mark()) }
            let _ = fs::remove_file(&self.run);
            return self.kdes.clone();
        }
        let why = self.why();
        if !why.is_empty() {
            if why != "not installed" { eprintln!("floppaos-wm: KDE's window manager starts: {why}") }
            // the next login tries ours once more
            let _ = (fs::remove_file(self.state.join("trying")), fs::remove_file(&self.run));
            return self.kdes.clone();
        }
        // desktop-switch check takes this away when the desktop is there
        self.write("trying", &(self.read("trying").parse().unwrap_or(0) + 1).to_string());
        let _ = fs::write(&self.run, now().to_string());
        self.binary()
    }
}

fn main() {
    let here = Here::new();
    let args: Vec<std::ffi::OsString> = env::args_os().collect();
    if args.first().is_some_and(|a| Path::new(a).file_name().is_some_and(|n| n == "floppaos-wm")) {
        match args.get(1).and_then(|a| a.to_str()) {
            Some("facts") => {}
            Some("off") => here.write("off", ""),
            Some("on") => for f in ["off", "broken", "trying"] { let _ = fs::remove_file(here.state.join(f)); },
            _ => { eprintln!("floppaos-wm facts | off | on   (counts from the next login)"); std::process::exit(2) }
        }
        let why = here.why();
        println!("{{\"ours\":{},\"why\":\"{why}\"}}", why.is_empty());
        return;
    }
    // programs that are started from here get the usual PATH
    if let Some(p) = env::var_os("PATH") {
        let rest: Vec<PathBuf> = env::split_paths(&p).filter(|d| *d != here.own.join("bin")).collect();
        if let Ok(p) = env::join_paths(rest) { unsafe { env::set_var("PATH", p) } }
    }
    let again = env::var("KWIN_RESTART_COUNT").ok().and_then(|n| n.parse::<u32>().ok()).unwrap_or(0) > 0;
    let which = here.choose(again);
    let e = Command::new(&which).arg0("kwin_wayland").args(&args[1..]).exec();
    eprintln!("floppaos-wm: {}: {e}", which.display());
    let e = Command::new(&here.kdes).args(&args[1..]).exec();
    eprintln!("floppaos-wm: {}: {e}", here.kdes.display());
    std::process::exit(127);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ours_and_kdes() {
        let d = env::temp_dir().join(format!("floppaos-wm-{}", std::process::id()));
        let h = Here { own: d.join("own"), kdes: d.join("kde"), pacman: d.join("local"), state: d.join("state"), run: d.join("started") };
        for f in [&h.own, &h.pacman.join("kwin-6.8.4-3"), &h.pacman.join("qt6-base-6.12.1-2")] { fs::create_dir_all(f).unwrap() }
        assert_eq!((h.choose(false), h.why()), (h.kdes.clone(), "not installed"));
        fs::write(h.own.join("kwin_wayland"), "x").unwrap();
        for (built, well) in [("", false), ("kwin 6.8.4-2\n", false), ("kwin 6.8.4-3\nqt6-base 6.12.\n", true), ("kwin 6.8.4-3\nqt6-base 6.11.\n", false), ("kwin 6.8.4\n", false)] {
            fs::write(h.own.join("built-for"), built).unwrap();
            assert_eq!(h.fits(), well, "{built}");
        }
        fs::write(h.own.join("built-for"), "kwin 6.8.4-3\nqt6-base 6.12.").unwrap();
        let ours = h.own.join("kwin_wayland");
        // twice without a desktop, then KDE's once, then ours again
        assert_eq!([h.choose(false), h.choose(false), h.choose(false), h.choose(false)], [ours.clone(), ours.clone(), h.kdes.clone(), ours.clone()]);
        // a crash long after the start: KDE's now, ours at the next login
        fs::write(&h.run, (now() - 500).to_string()).unwrap();
        assert_eq!([h.choose(true), h.choose(false)], [h.kdes.clone(), ours.clone()]);
        // a crash right after the start: KDE's until there is a new one
        assert_eq!([h.choose(true), h.choose(true), h.choose(false)], [h.kdes.clone(), h.kdes.clone(), h.kdes.clone()]);
        assert_eq!(h.why(), "it crashed");
        fs::write(&ours, "newer").unwrap();
        assert_eq!(h.choose(false), ours);
        h.write("off", "");
        assert_eq!(h.why(), "off");
        let _ = fs::remove_dir_all(d);
    }
}
