//! Updates from the app's own website: only after a yes to "Allow automatic updates?", or by hand. A download is checked against the
//! SHA-256 in version.json before it replaces anything. As a system package (FloppaOS) the system updates it and this is all off.

use eframe::egui::{self, Color32, RichText, Ui};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

pub const SITE: &str = "https://floppacalculator.pages.dev";
const FILE: &str = if cfg!(windows) { "FloppaCalculator.exe" } else { "floppa-calculator-linux-x86_64" };
const ACCENT: Color32 = Color32::from_rgb(0xE0, 0x6C, 0x4C);
const DAY: u64 = 20 * 3600;

#[derive(Clone, PartialEq, Debug)]
pub struct Info { pub version: String, pub notes: String, sha: String }
enum Told { Found(Option<Info>), Done(String), Failed(String) }

pub struct Updates { file: PathBuf, exe: Option<PathBuf>, auto: bool, asked: bool, last: u64, busy: Option<Receiver<Told>>, by_hand: bool, found: Option<Info>, say: String }

fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

impl Updates {
    pub fn new(dir: &Path) -> Updates {
        let file = dir.join("updates.txt");
        let t = std::fs::read_to_string(&file).unwrap_or_default();
        let get = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)).unwrap_or_default().to_string();
        // looked up once: after an update Linux calls the running file "(deleted)"
        let exe = std::env::current_exe().ok().filter(|e| !e.starts_with("/usr") && !e.starts_with("/nix") && !cfg!(debug_assertions));
        if let Some(e) = &exe { let _ = std::fs::remove_file(e.with_extension("old")); }
        Updates { file, exe, auto: get("auto=") == "true", asked: !get("auto=").is_empty(), last: get("last=").parse().unwrap_or(0), busy: None, by_hand: false, found: None, say: String::new() }
    }
    /// None of this when the system looks after the app
    pub fn ours(&self) -> bool { self.exe.is_some() }

    fn save(&self) {
        if let Some(d) = self.file.parent() { let _ = std::fs::create_dir_all(d); }
        let _ = std::fs::write(&self.file, format!("auto={}\nlast={}\n", self.auto, self.last));
    }

    fn run(&mut self, ctx: &egui::Context, work: impl FnOnce() -> Told + Send + 'static) {
        let (to, from) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || { let _ = to.send(work()); ctx.request_repaint(); });
        self.busy = Some(from);
    }
    fn check(&mut self, ctx: &egui::Context, by_hand: bool) {
        if self.busy.is_some() { return; }
        self.by_hand = by_hand;
        self.last = now();
        if self.asked { self.save(); }
        self.say = "Looking...".into();
        self.run(ctx, || match fetch(&format!("{SITE}/version.json")).and_then(|b| read(&String::from_utf8_lossy(&b)).ok_or("The update server's answer can't be read.".into())) {
            Ok(i) => Told::Found(newer(&i.version, crate::VERSION).then_some(i)),
            Err(e) => Told::Failed(e),
        });
    }
    fn install(&mut self, ctx: &egui::Context) {
        let (Some(i), Some(exe)) = (self.found.take(), self.exe.clone()) else { return };
        self.say = format!("Getting version {}...", i.version);
        self.run(ctx, move || match fetch(&format!("{SITE}/{FILE}")).and_then(|b| swap(&exe, &b, &i.sha)) { Ok(()) => Told::Done(i.version), Err(e) => Told::Failed(e) });
    }

    /// Every picture: asks the first time, looks once a day after a yes
    pub fn tick(&mut self, ctx: &egui::Context) {
        if !self.ours() { return; }
        if let Some(t) = self.busy.as_ref().and_then(|b| b.try_recv().ok()) {
            self.busy = None;
            match t {
                Told::Found(None) => self.say = "You have the newest version.".into(),
                Told::Found(i) => { self.say.clear(); self.found = i; if self.auto && !self.by_hand { self.install(ctx); } }
                Told::Done(v) => self.say = format!("Version {v} is installed. It opens with the next start."),
                Told::Failed(e) => self.say = e,
            }
        }
        if self.asked { if self.auto && self.last + DAY < now() { self.check(ctx, false); } return; }
        egui::Modal::new(egui::Id::unique("ask-updates")).show(ctx, |ui| {
            ui.set_max_width((ctx.content_rect().width() - 40.0).min(400.0));
            ui.label(RichText::new("Allow automatic updates?").size(18.0));
            ui.add_space(6.0);
            ui.label("Yes: it looks for a new version once a day and installs it. Nothing closes while you use it, the new version opens with the next start.");
            ui.label("No: it never looks. You check by hand whenever you want.");
            ui.add_space(4.0);
            ui.label(RichText::new("Every update is checked before it replaces anything.").small().color(Color32::from_gray(0x94)));
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                let yes = ui.add(egui::Button::new(RichText::new("Yes, update by itself").color(Color32::BLACK)).fill(ACCENT)).clicked();
                if yes || ui.button("No, I do it myself").clicked() { self.asked = true; self.auto = yes; self.save(); }
            });
        });
    }
    /// the question is on the screen
    pub fn asking(&self) -> bool { self.ours() && !self.asked }

    pub fn page(&mut self, ui: &mut Ui) {
        ui.label(RichText::new(format!("{} {}", crate::NAME, crate::VERSION)).size(13.0));
        if !self.ours() { ui.label(RichText::new("Updates come with the system.").small().color(Color32::from_gray(0x94))); return; }
        if ui.checkbox(&mut self.auto, "Update by itself, once a day").changed() { self.asked = true; self.save(); }
        ui.horizontal_wrapped(|ui| {
            if let Some(i) = self.found.clone() {
                ui.label(format!("New: version {}. {}", i.version, i.notes));
                if ui.button("Install").clicked() { let c = ui.ctx().clone(); self.install(&c); }
            } else if ui.add_enabled(self.busy.is_none(), egui::Button::new("Check now")).clicked() { let c = ui.ctx().clone(); self.check(&c, true); }
            ui.label(RichText::new(&self.say).small().color(Color32::from_gray(0x94)));
        });
    }
}

pub fn newer(a: &str, b: &str) -> bool {
    let n = |s: &str| { let mut v: Vec<u32> = s.split('.').map(|x| x.parse().unwrap_or(0)).collect(); v.resize(4, 0); v };
    n(a) > n(b)
}

/// version.json is written by release.sh: {"version", "notes", "windows": {"file", "sha256"}, "linux": {...}}
fn read(t: &str) -> Option<Info> {
    let text = |from: &str, key: &str| -> Option<String> {
        let rest = from.split_once(&format!("\"{key}\""))?.1.split_once(':')?.1.trim_start().strip_prefix('"')?;
        let mut out = String::new();
        let mut c = rest.chars();
        loop { match c.next()? { '"' => return Some(out), '\\' => match c.next()? { 'n' => out.push(' '), x => out.push(x) }, x => out.push(x) } }
    };
    let own = t.split_once(if cfg!(windows) { "\"windows\"" } else { "\"linux\"" })?.1;
    let i = Info { version: text(t, "version")?, notes: text(t, "notes")?, sha: text(own, "sha256")?.to_lowercase() };
    (i.sha.len() == 64 && i.sha.bytes().all(|b| b.is_ascii_hexdigit()) && i.version.bytes().all(|b| b.is_ascii_digit() || b == b'.')).then_some(i)
}

/// The system's own curl (part of Windows 10 and 11 and of every Linux), so the app needs no encryption library of its own
fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let mut c = std::process::Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    c.args(["-fsSL", "--max-time", "120", "--proto", "=https", "-A"]).arg(format!("FloppaCalculator/{}", crate::VERSION)).arg(url);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    let o = c.output().map_err(|e| format!("curl isn't there: {e}"))?;
    if o.status.success() { Ok(o.stdout) } else { Err("No connection to the update server.".into()) }
}

fn swap(exe: &Path, bytes: &[u8], sha: &str) -> Result<(), String> {
    let got: String = Sha256::digest(bytes).iter().map(|x| format!("{x:02x}")).collect();
    if got != sha { return Err("The download didn't match its checksum, so nothing was changed.".into()); }
    let new = exe.with_extension("new");
    std::fs::write(&new, bytes).map_err(|e| format!("Couldn't write the update: {e}"))?;
    #[cfg(unix)]
    let _ = std::fs::set_permissions(&new, std::os::unix::fs::PermissionsExt::from_mode(0o755));
    // Windows lets a running program be renamed, not replaced
    #[cfg(windows)]
    { let old = exe.with_extension("old"); let _ = std::fs::remove_file(&old); std::fs::rename(exe, &old).map_err(|e| format!("Couldn't replace the app: {e}"))?; }
    std::fs::rename(&new, exe).map_err(|e| {
        #[cfg(windows)]
        let _ = std::fs::rename(exe.with_extension("old"), exe);
        format!("Couldn't replace the app: {e}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_and_answers() {
        assert!(newer("0.1.1", "0.1.0") && newer("0.10", "0.9.9") && !newer("0.1.0", "0.1.0") && !newer("0.1", "0.1.0"));
        let s = "a".repeat(64);
        let t = format!("{{\"version\": \"0.2.0\", \"notes\": \"It \\\"works\\\"\", \"windows\": {{\"file\": \"x\", \"sha256\": \"{s}\"}}, \"linux\": {{\"file\": \"y\", \"sha256\": \"{s}\"}}}}");
        assert_eq!(read(&t), Some(Info { version: "0.2.0".into(), notes: "It \"works\"".into(), sha: s }));
        assert!(read("<html>").is_none() && read("{\"version\": \"0.2\", \"notes\": \"\", \"linux\": {\"sha256\": \"1\"}, \"windows\": {\"sha256\": \"1\"}}").is_none());
    }
    #[test]
    fn only_the_right_file_replaces_the_app() {
        let d = std::env::temp_dir().join(format!("floppa-update-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let exe = d.join("app");
        std::fs::write(&exe, "old").unwrap();
        assert!(swap(&exe, b"bad", &"0".repeat(64)).is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"old");
        let sha: String = Sha256::digest(b"new").iter().map(|x| format!("{x:02x}")).collect();
        swap(&exe, b"new", &sha).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        let _ = std::fs::remove_dir_all(&d);
    }
}
