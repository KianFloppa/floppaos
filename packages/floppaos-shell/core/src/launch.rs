// SPDX-License-Identifier: GPL-3.0-or-later
//! Starts apps as their .desktop files say it, each in a group of its own (so that limits and the task manager know it), with a token that lets it come to the front.
use crate::files::{self, Ini};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn file(id: &str) -> Option<PathBuf> {
    if id.starts_with('/') { return Some(id.into()) }
    files::data_dirs().iter().map(|d| d.join("applications").join(id)).find(|f| f.exists()).or_else(|| files::data_dirs().iter().find_map(|d| {
        // "kde-x.desktop" can be kde/x.desktop
        id.match_indices('-').map(|(i, _)| d.join("applications").join(&id[..i]).join(&id[i + 1..])).find(|f| f.exists())
    }))
}

/// The words of an Exec line, with everything in the place of its %
fn words(exec: &str, urls: &[String], name: &str, icon: &str, path: &str) -> Vec<Vec<String>> {
    let (mut l, mut now, mut quoted, mut any) = (vec![], String::new(), false, false);
    let mut c = exec.chars();
    while let Some(x) = c.next() {
        match x {
            '"' => { quoted = !quoted; any = true }
            '\\' if quoted => if let Some(n) = c.next() { now.push(n) },
            ' ' | '\t' if !quoted => if any || !now.is_empty() { l.push(std::mem::take(&mut now)); any = false },
            _ => now.push(x),
        }
    }
    if any || !now.is_empty() { l.push(now) }
    let local = |u: &String| files::from_url(u).unwrap_or_else(|| u.clone());
    let single = l.iter().any(|w| w == "%f" || w == "%u") && urls.len() > 1;
    let runs: Vec<Vec<String>> = if single { urls.iter().map(|u| vec![u.clone()]).collect() } else { vec![urls.to_vec()] };
    runs.into_iter().map(|u| l.iter().flat_map(|w| match w.as_str() {
        "%f" => u.first().map(local).into_iter().collect(),
        "%u" => u.first().cloned().into_iter().collect(),
        "%F" => u.iter().map(local).collect(),
        "%U" => u.clone(),
        "%i" => if icon.is_empty() { vec![] } else { vec!["--icon".into(), icon.into()] },
        _ => {
            let (mut o, mut c) = (String::new(), w.chars());
            while let Some(x) = c.next() {
                if x != '%' { o.push(x); continue }
                match c.next() { Some('%') => o.push('%'), Some('c') => o += name, Some('k') => o += path, Some('u' | 'U') => o += &u.first().cloned().unwrap_or_default(), Some('f' | 'F') => o += &u.first().map(local).unwrap_or_default(), _ => {} }
            }
            vec![o]
        }
    }).collect()).collect()
}

pub fn start(id: &str, action: &str, urls: &[String], token: &str) -> bool {
    if let Some(u) = id.strip_prefix("steam:").map(|_| id) { return run("steam", vec!["xdg-open".into(), u.into()], token, "") }
    let Some(f) = file(id) else { return false };
    let mut i = Ini::default();
    files::parse(&std::fs::read_to_string(&f).unwrap_or_default(), &mut i);
    let Some(g) = i.get("Desktop Entry") else { return false };
    let get = |k: &str| g.get(k).map(|v| files::plain(v)).unwrap_or_default();
    let exec = if action.is_empty() { get("Exec") } else { i.get(&format!("Desktop Action {action}")).and_then(|a| a.get("Exec")).map(|v| files::plain(v)).unwrap_or_default() };
    let mut ok = false;
    for mut w in words(&exec, urls, &get("Name"), &get("Icon"), &f.to_string_lossy()) {
        if w.is_empty() { continue }
        if files::yes(g.get("Terminal"), false) { w = ["floppa-terminal", "-e"].map(String::from).into_iter().chain(w).collect() }
        ok |= run(id.trim_end_matches(".desktop"), w, token, &get("Path"));
    }
    ok
}

/// A program of the system with these words
pub fn with(p: &str, w: &[&str]) { run(p, std::iter::once(p).chain(w.iter().copied()).map(String::from).collect(), "", ""); }
/// A file in its folder, chosen, in the file manager
pub fn show(p: &str) {
    let u = files::to_url(p);
    let c = Command::new("busctl").args(["--user", "call", "org.freedesktop.FileManager1", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1", "ShowItems", "ass", "1", &u, ""]).stdin(Stdio::null()).stdout(Stdio::null()).spawn();
    if let Ok(mut p) = c { std::thread::spawn(move || p.wait()); }
}

/// A program itself, in its own folder
pub fn program(p: &str) -> bool { run(p, vec![p.into()], "", &Path::new(p).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default()) }

fn run(name: &str, w: Vec<String>, token: &str, dir: &str) -> bool {
    let name: String = name.rsplit('/').next().unwrap_or(name).chars().map(|c| if c.is_ascii_alphanumeric() || "._".contains(c) { c.to_string() } else { format!("\\x{:02x}", c as u32) }).collect();
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let unit = format!("app-{name}-{}{}.scope", std::process::id(), COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let systemd = Path::new("/run/systemd/system").exists() && std::env::var_os("SHELL_NO_SCOPE").is_none();
    let mut c = if systemd { let mut c = Command::new("systemd-run"); c.args(["--user", "--scope", "--quiet", "--collect", "--slice=app.slice", "--unit", &unit, "--"]).args(&w); c } else { let mut c = Command::new(&w[0]); c.args(&w[1..]); c };
    if !token.is_empty() { c.env("XDG_ACTIVATION_TOKEN", token).env("DESKTOP_STARTUP_ID", token); }
    c.current_dir(if dir.is_empty() { files::home() } else { dir.into() }).stdin(Stdio::null()).stdout(Stdio::null());
    match c.spawn() { Ok(mut p) => { std::thread::spawn(move || p.wait()); true } Err(e) => { eprintln!("shell: {}: {e}", w[0]); false } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exec_lines() {
        let u = ["file:///a%20b".to_string(), "https://x".to_string()];
        let w = |e: &str, u: &[String]| words(e, u, "Name", "pic", "/p.desktop");
        assert_eq!(w("a \"b c\" \"\\\"\\$\" --x=%c %i 100%% %k", &[]), [["a", "b c", "\"$", "--x=Name", "--icon", "pic", "100%", "/p.desktop"]]);
        assert_eq!(w("a %U", &u), [["a", "file:///a%20b", "https://x"]]);
        assert_eq!(w("a %f", &u), [["a", "/a b"], ["a", "https://x"]]);
        assert_eq!((w("a %F", &[]), w("", &[])), (vec![vec!["a".to_string()]], vec![Vec::<String>::new()]));
    }
}
