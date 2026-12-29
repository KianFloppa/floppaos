// More space for FloppaOS: what is behind the page More space in System Settings. It makes FloppaOS bigger and Windows smaller,
// without reinstalling. The work itself is done by /usr/lib/floppaos/space (space.rs, pkexec); reading the sizes needs no password.
// SPDX-License-Identifier: GPL-3.0-or-later
//
//   floppaos-space                   opens the page
//   floppaos-space --login           opens it only when there is something to finish (after the restart in the middle of the work)
//   floppaos-space --facts | --clean-list    what the page shows, as JSON
//   floppaos-space --do DRIVE start GB | again | finish | undo | empty-trash | clean THING...    says how far it is
//   floppaos-space --open-windows DRIVE      opens the Windows drive in the file manager
//   floppaos-space --into-windows            restarts into Windows
mod json;
mod sys;
use json::Json;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

fn set(name: &str, usual: &str) -> String { std::env::var(name).unwrap_or(usual.into()) }
/// What the user sees of the helper's STEP lines, in this order; the page has their names and what they mean
const STAGES: [&str; 5] = ["Checking the Windows drive", "Rehearsing the move", "Making Windows smaller", "Making the new space", "Copying FloppaOS"];

/// nvme0n1p3 -> nvme0n1, sda3 -> sda
fn disk_of(node: &str) -> &str {
    let name = node.rsplit('/').next().unwrap_or("");
    let disk = name.trim_end_matches(|c: char| c.is_ascii_digit());
    if disk.len() == name.len() { return name }
    match disk.strip_suffix('p') {
        Some(d) if d.ends_with(|c: char| c.is_ascii_digit()) => d,
        _ if disk.ends_with(|c: char| c.is_ascii_lowercase()) => disk,
        _ => name,
    }
}
/// Bytes read and written on the disk of a partition since the PC started: proof that something is happening
fn moved_bytes(node: &str) -> Option<u64> {
    let disk = disk_of(node);
    std::fs::read_to_string("/proc/diskstats").ok()?.lines().find_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        (*f.get(2)? == disk).then(|| Some((f.get(5)?.parse::<u64>().ok()? + f.get(9)?.parse::<u64>().ok()?) * 512))?
    })
}

/// The helper's answer: one line of JSON, the last one
fn asked(what: &[&str]) -> String {
    let o = Command::new("pkexec").arg(set("FLOPPAOS_SPACE_STATUS", "/usr/lib/floppaos/space-status")).args(what).stderr(Stdio::null()).output();
    o.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).trim().lines().last().filter(|l| Json::read(l).is_some()).map(String::from))
        .unwrap_or(r#"{"stage": "none", "error": "The drive could not be read."}"#.into())
}

/// Everything behind a word at the start of a line
fn after<'a>(text: &'a str, word: &str) -> Vec<&'a str> { text.lines().filter_map(|l| l.strip_prefix(word)).collect() }
fn count(text: &str, word: &str) -> Vec<u64> { after(text, word).iter().filter_map(|n| n.parse().ok()).collect() }

/// Lines like " 40% Copy FloppaOS" say how far it is; "STAGE 2" which of the steps it is at; "FREED 123" what it brought
fn work(node: &str, what: &[String]) -> u8 {
    let file = PathBuf::from(set("FLOPPAOS_SPACE_LOG", "/run/floppaos-space.log"));
    let when = |f: &Path| f.metadata().and_then(|m| m.modified()).ok();
    let old = when(&file);
    let log = || if when(&file) == old { String::new() } else { std::fs::read(&file).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default() };
    println!("  0% Type your password in the window that opens");
    let Ok(mut job) = Command::new("pkexec").arg(set("FLOPPAOS_SPACE_HELPER", "/usr/lib/floppaos/space")).args(what).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return 126 };
    let began = Instant::now();
    let (mut seen, mut before) = (began, moved_bytes(node));
    let (mut told, mut stage, mut said, mut rate) = (None, None, String::new(), None);
    let code = loop {
        if let Ok(Some(s)) = job.try_wait() { break s.code().unwrap_or(1) }
        std::thread::sleep(Duration::from_millis(500));
        let text = log();
        let Some(step) = after(&text, "STEP ").pop() else { continue };
        let now = STAGES.iter().position(|s| step.starts_with(s));
        if let Some(n) = now.filter(|_| now != stage) {
            stage = now;
            println!("STAGE {n}");
        }
        let left = count(&text[text.rfind("STEP ").unwrap_or(0)..], "LEFT ");
        if let Some(n) = left.last() && told.is_none_or(|(l, m, _)| (l, m) != (left.len(), *n)) {
            told = Some((left.len(), *n, Instant::now()));
        }
        if seen.elapsed().as_secs_f64() >= 1.0 {
            let total = moved_bytes(node);
            rate = total.zip(before).map(|(t, b)| t.saturating_sub(b) as f64 / seen.elapsed().as_secs_f64());
            (before, seen) = (total, Instant::now());
        }
        // The end of a step can take far longer than its start promised: without a new estimate for 20 seconds, say so
        let wait = match (left.last(), told) {
            (Some(_), Some((_, _, t))) if t.elapsed().as_secs() >= 20 => " The last part of this step has no time estimate.".into(),
            (Some(n), _) if *n < 60 => " This step: less than a minute left.".into(),
            (Some(n), _) => format!(" This step: about {} minute{} left.", (*n as f64 / 60.0).round_ties_even(), if *n >= 90 { "s" } else { "" }),
            _ => String::new(),
        };
        let disk = match rate {
            None => String::new(),
            Some(r) if r > 5e5 => format!(" The disk is working: {:.0} MB per second.", r / 1e6),
            _ => " The processor is working, the disk is quiet.".into(),
        };
        let ran = began.elapsed().as_secs();
        let name = if now.is_some() { String::new() } else { format!("{step}. ") };
        let line = format!("{:3}% {name}Running for {}:{:02}.{wait}{disk}", count(&text, "PCT ").last().unwrap_or(&0), ran / 60, ran % 60);
        if line != said {
            println!("{line}");
            said = line;
        }
    };
    let text = log();
    if let Some(n) = count(&text, "FREED ").last() {
        println!("FREED {n}");
    }
    match code {
        0 => 0,
        _ if text.is_empty() => 126, // without a log it never began: the password
        _ => {
            println!("error: {}", after(&text, "ERROR ").last().map_or("It stopped with an error (/run/floppaos-space.log).".into(), |w| w.replace("\\n", " ")));
            1
        }
    }
}

/// Is Windows' memory saved on this drive (sleep to disk, or "Shut down" with fast startup)?
fn asleep(at: &str) -> bool {
    let mut b = [0; 4];
    std::fs::File::open(Path::new(at).join("hiberfil.sys")).and_then(|mut f| f.read_exact(&mut b)).is_ok() && matches!(&b.map(|c| c.to_ascii_lowercase()), b"hibr" | b"rstr")
}

fn quiet(cmd: &[&str]) -> Command { let mut c = Command::new(cmd[0]); c.args(&cmd[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()); c }

fn open_windows(node: &str) -> u8 {
    let ask = |what: &str| Command::new("findmnt").args(["-rno", what, "-S", node]).stderr(Stdio::null()).output().ok().and_then(|o| Some(String::from_utf8_lossy(&o.stdout).lines().next()?.to_string()));
    let place = || ask("TARGET").map(|t| sys::plain(&t));
    let only_looking = || ask("OPTIONS").is_some_and(|o| o.split(',').any(|w| w == "ro"));
    let no = |why: &str| { println!("error: {why}"); 1 };
    if place().is_none() {
        // The kernel's own driver refuses a drive that Windows did not close cleanly; "ntfs" is ntfs-3g, which can open most of
        // them. Last way: only for looking.
        let mut said = String::new();
        let ways: [&[&str]; 4] = [&[], &["-t", "ntfs"], &["-o", "ro"], &["-t", "ntfs", "-o", "ro"]];
        if !ways.iter().any(|how| {
            if let Ok(o) = Command::new("udisksctl").args(["mount", "-b", node]).args(*how).output() {
                said += &(String::from_utf8_lossy(&o.stdout) + String::from_utf8_lossy(&o.stderr));
            }
            place().is_some()
        }) {
            println!("{said}");
            return no("The Windows drive could not be opened. Start Windows once, choose Restart there (not Shut down), and pick FloppaOS in the menu.");
        }
    }
    if place().is_some_and(|at| asleep(&at)) && !only_looking() {
        // Windows would write its old state over everything that is changed here
        let _ = quiet(&["udisksctl", "unmount", "-b", node]).status();
        let _ = quiet(&["udisksctl", "mount", "-b", node, "-o", "ro"]).status();
        if place().is_none() || !only_looking() {
            return no("Windows is only asleep. Start Windows, choose Restart there (not Shut down), and pick FloppaOS in the menu.");
        }
    }
    if only_looking() {
        println!("LOOK"); // the page says that nothing can be deleted
    }
    use std::os::unix::process::CommandExt;
    let _ = quiet(&["xdg-open", &place().unwrap_or_default()]).process_group(0).spawn();
    0
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let is = |what: &str| args.first().is_some_and(|a| a == what);
    let code = match &args[..] {
        _ if is("--facts") => { println!("{{\"drive\": {}}}", asked(&[])); 0 }
        _ if is("--clean-list") => { println!("{{\"clean\": {}}}", asked(&["clean-list"])); 0 }
        [_, node, what @ ..] if is("--do") && !what.is_empty() => work(node, what),
        [_, node, ..] if is("--open-windows") => open_windows(node),
        _ if is("--into-windows") => {
            let code = Command::new("pkexec").args(["/usr/lib/floppaos/restart-into", "windows"]).status().ok().and_then(|s| s.code()).unwrap_or(1);
            if code == 0 {
                let _ = Command::new("gdbus").args(["call", "--session", "--dest", "org.kde.Shutdown", "--object-path", "/Shutdown", "--method", "org.kde.Shutdown.logoutAndReboot"]).status();
            }
            code as u8
        }
        _ => {
            if is("--login") && !(Path::new("/var/lib/floppaos/space.json").exists() && Json::read(&asked(&[])).is_some_and(|j| ["new", "old", "failed"].contains(&j.get("stage").text().unwrap_or("")))) {
                return ExitCode::SUCCESS;
            }
            use std::os::unix::process::CommandExt;
            eprintln!("systemsettings: {}", Command::new("systemsettings").arg("kcm_floppaos_space").exec());
            1
        }
    };
    ExitCode::from(code)
}

#[cfg(test)]
mod tests {
    #[test]
    fn disks() {
        for (part, disk) in [("/dev/nvme0n1p3", "nvme0n1"), ("/dev/sda3", "sda"), ("/dev/mmcblk0p2", "mmcblk0"), ("/dev/sdaa12", "sdaa"), ("sda", "sda"), ("", "")] { assert_eq!(super::disk_of(part), disk) }
    }
}
