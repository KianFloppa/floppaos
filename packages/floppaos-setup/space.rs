// Gives FloppaOS more of the disk and Windows less, without reinstalling. Root helper of the page "More space".
// SPDX-License-Identifier: GPL-3.0-or-later
//
// The disk is [Windows C:] [FloppaOS] (dualboot/README.md). A Linux file system can only grow at its end, and moving one
// to the left in place is lost if the power goes in the middle. So nothing is moved in place:
//
//   start GB   1. Windows' file system is made smaller (ntfsresize, first on a copy of its tables), then its partition
//              2. a new partition fills the space between Windows and FloppaOS; FloppaOS is copied into it while running
//   move       3. at the next start, before the desktop (systemd's offline update mode): copy what changed, compare
//                 every file's content, then point the start menu at the new copy. The old one is still complete.
//   finish     4. running from the new copy: delete the old partition, grow the new one over its place (online)
//   undo          running from the old copy: use it again, delete the new one, give the space back to Windows
//
// The new partition ends up with the old one's unique id and the same end, so the Windows app still knows it.
// Every step checks that the partitions are exactly the ones it expects and stops without writing otherwise.
mod json;
mod sys;
mod windows_clean;
use json::{Json, quoted};
use std::fmt::Display;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const STATE: &str = "/var/lib/floppaos/space.json";
const LOG: &str = "/run/floppaos-space.log";
const NEW: &str = "/run/floppaos-space/new";
const OLD: &str = "/run/floppaos-space/old";
const TRIGGER: &str = "/system-update";
const GIB: u64 = 1 << 30;
const MIB: u64 = 1 << 20;
const WINDOWS_FREE: u64 = 15 * GIB; // stays free on C:
const SPARE: u64 = 3 * GIB; // the new partition holds FloppaOS's files plus this
const LINUX: &str = "0FC63DAF-8483-4772-8E79-3D69D8477DE4";
const BASIC: &str = "EBD0A0A2-B9E5-4433-87C0-68B6B72699C7";
const PATHS: &str = "/usr/local/sbin:/usr/local/bin:/usr/bin:/usr/sbin:/sbin:/bin";

/// Something is not as expected; the text is shown to the user
#[derive(Debug, Default)]
struct Stop { text: String, said: String }
type Is<T> = Result<T, Stop>;
fn stop<T>(text: impl Into<String>) -> Is<T> { Err(Stop { text: text.into(), said: String::new() }) }
impl From<std::io::Error> for Stop {
    fn from(e: std::io::Error) -> Stop { Stop { text: format!("Something unexpected went wrong: {e}"), said: String::new() } }
}

fn log(text: impl Display) { println!("{text}"); }

/// The same tool with a quicker search (packages/floppaos-ntfsresize)
fn resizer() -> &'static str { let own = "/usr/lib/floppaos/ntfsresize"; if Path::new(own).exists() { own } else { "ntfsresize" } }
fn rehearsal() -> String { std::env::var("FLOPPAOS_REHEARSAL").unwrap_or("/usr/lib/floppaos/rehearsal.so".into()) }

fn command(cmd: &[&str]) -> Command {
    let mut c = Command::new(cmd[0]);
    // the program is looked for in our own list of places, whatever the caller's is
    if !cmd[0].contains('/') && let Some(p) = PATHS.split(':').map(|d| Path::new(d).join(cmd[0])).find(|p| p.exists()) {
        use std::os::unix::process::CommandExt;
        c = Command::new(p);
        c.arg0(cmd[0]);
    }
    c.args(&cmd[1..]).env("LC_ALL", "C").env("PATH", PATHS).stdin(Stdio::null());
    c
}
fn last(text: &str, n: usize) -> &str { let from = text.len().saturating_sub(n); &text[(from..=text.len()).find(|i| text.is_char_boundary(*i)).unwrap_or(0)..] }

/// Its exit code (127: not there) and everything it said
fn both(cmd: &[&str]) -> (i32, String) {
    let Ok((mut from, to)) = std::io::pipe() else { return (127, String::new()) };
    let mut c = command(cmd);
    let Ok(err) = to.try_clone() else { return (127, String::new()) };
    let child = c.stdout(to).stderr(err).spawn();
    drop(c); // our ends, or the reading would never end
    let Ok(mut child) = child else { return (127, format!("{}: not found", cmd[0])) };
    let mut b = vec![];
    let _ = from.read_to_end(&mut b);
    (child.wait().ok().and_then(|s| s.code()).unwrap_or(128), String::from_utf8_lossy(&b).into_owned())
}
/// Runs it, writes down what it said, and goes on in any case
fn try_run(cmd: &[&str]) -> (i32, String) {
    log(format!("$ {}", cmd.join(" ")));
    let (code, said) = both(cmd);
    if !said.trim().is_empty() {
        log(last(said.trim(), 4000));
    }
    (code, said)
}
fn run(cmd: &[&str]) -> Is<String> {
    let (code, said) = try_run(cmd);
    if code != 0 {
        return stop(format!("{} stopped with an error: {}", cmd[0], said.trim().lines().last().unwrap_or("no reason given")));
    }
    Ok(said)
}
fn out(cmd: &[&str]) -> String {
    command(cmd).stderr(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

/// The last "12.34 percent completed" (or "12%") in a text
fn percent(text: &str, sign: &str) -> Option<f64> {
    let mut upto = text.len();
    while let Some(i) = text[..upto].rfind(sign) {
        let digits = text[..i].bytes().rev().take_while(|c| c.is_ascii_digit() || *c == b'.' && sign != "%").count();
        if digits > 0 && let Ok(n) = text[i - digits..i].parse() { return Some(n) }
        upto = i;
    }
    None
}
const DONE: &str = " percent completed";

/// Runs a long command and turns its own percentage into PCT lines between `from` and `to`. count: the command goes from 0 to
/// 100 twice, first quickly (ntfsresize counts), then for the work; that much of the bar is for the first time.
fn follow(cmd: &[&str], sign: &str, from: f64, to: f64, ok: &[i32], more: Option<(&str, &str)>, count: f64) -> Is<()> {
    log(format!("$ {}", cmd.join(" ")));
    let (mut read, write) = std::io::pipe()?;
    let mut c = command(cmd);
    if let Some((k, v)) = more { c.env(k, v); }
    c.stdout(write.try_clone()?).stderr(write);
    let mut child = c.spawn()?;
    drop(c);
    let (mut text, mut told, mut began, mut said) = (Vec::<u8>::new(), -1i64, Instant::now(), Instant::now());
    let (mut high, mut second, mut first) = (0.0f64, count == 0.0, true);
    let mut b = vec![0; 65536];
    loop {
        let n = read.read(&mut b)?;
        if n == 0 { break }
        text.extend_from_slice(&b[..n]);
        let cut = text.len().saturating_sub(8000);
        text.drain(..cut);
        let Some(p) = percent(&String::from_utf8_lossy(&text), sign) else { continue };
        let part = p.min(100.0) / 100.0;
        if part < high - 0.5 { // the second time: time it on its own
            (began, high, second) = (Instant::now(), 0.0, true);
        }
        let now = (from + (to - from) * if second { count + (1.0 - count) * part } else { count * part }) as i64;
        high = high.max(part);
        if second && part > 0.02 && began.elapsed().as_secs_f64() > 15.0 && (first || said.elapsed().as_secs_f64() > 5.0) { // how long this step still takes at this speed
            (said, first) = (Instant::now(), false);
            log(format!("LEFT {}", (began.elapsed().as_secs_f64() * (1.0 - part) / part) as i64));
        }
        if now > told {
            told = now;
            log(format!("PCT {now}"));
        }
    }
    let code = child.wait()?.code().unwrap_or(128);
    if !ok.contains(&code) {
        let text = String::from_utf8_lossy(&text).into_owned();
        let lines: Vec<&str> = text.split(['\r', '\n']).filter(|l| !l.trim().is_empty() && percent(l, sign).is_none()).collect();
        log(lines[lines.len().saturating_sub(25)..].join("\n"));
        return stop(format!("{} stopped with an error: {}", cmd[0], lines.last().unwrap_or(&"no reason given").trim()));
    }
    Ok(())
}

fn step(text: &str, pct: i64) { log(format!("STEP {text}")); log(format!("PCT {pct}")); }

// ---- the disk ----

#[derive(Clone, Debug, Default, PartialEq)]
struct Part { node: String, start: u64, size: u64, end: u64, kind: String, uuid: String, number: u64 }

fn table(disk: &str) -> Is<(u64, Vec<Part>)> {
    let t = Json::read(&out(&["sfdisk", "--json", disk])).unwrap_or(Json::Nothing);
    let t = t.get("partitiontable");
    if t.get("label").text() != Some("gpt") {
        return stop("This only works on a disk with a GPT partition table.");
    }
    let num = |j: &Json| j.number().map(|n| n as u64);
    let mut parts = vec![];
    for p in t.get("partitions").list() {
        let node = p.get("node").text().unwrap_or("").to_string();
        let digits = node.bytes().rev().take_while(u8::is_ascii_digit).count();
        let (Some(start), Some(size), Ok(number)) = (num(p.get("start")), num(p.get("size")), node[node.len() - digits..].parse()) else { return stop("The list of partitions can't be read.") };
        let up = |k: &str| p.get(k).text().unwrap_or("").to_uppercase();
        parts.push(Part { start, size, end: start + size, kind: up("type"), uuid: up("uuid"), number, node }); // end: first sector after it
    }
    parts.sort_by_key(|p| p.start);
    Ok((num(t.get("sectorsize")).unwrap_or(512), parts))
}

fn by_uuid(parts: &[Part], wanted: &str) -> Is<Part> {
    let found: Vec<&Part> = parts.iter().filter(|p| p.uuid == wanted.to_uppercase()).collect();
    if let [one] = found[..] { Ok(one.clone()) } else { stop("A partition is not where it was. Nothing was changed.") }
}
fn by_node(parts: &[Part], node: &str) -> Is<Part> { parts.iter().find(|p| p.node == node).cloned().ok_or_else(|| Stop { text: "FloppaOS's own partition is not in the list.".into(), said: String::new() }) }

fn blkid(node: &str, tag: &str) -> String { out(&["blkid", "-p", "-o", "value", "-s", tag, node]) }
fn mounted(node: &str) -> Vec<String> { out(&["findmnt", "-rn", "-o", "TARGET", "-S", node]).lines().filter(|l| !l.is_empty()).map(sys::plain).collect() }

/// (disk, the partition FloppaOS runs from)
fn root_part() -> Is<(String, String)> {
    let (node, fs) = (out(&["findmnt", "-nvo", "SOURCE", "/"]), out(&["findmnt", "-no", "FSTYPE", "/"]));
    if fs != "ext4" || out(&["lsblk", "-ndo", "TYPE", &node]) != "part" {
        return stop("FloppaOS is not on a plain ext4 partition here, so its size can't be changed with this.");
    }
    if !Path::new("/sys/firmware/efi").is_dir() {
        return stop("This needs a PC that starts with UEFI.");
    }
    Ok((format!("/dev/{}", out(&["lsblk", "-ndo", "PKNAME", &node])), node))
}

/// FloppaOS's own partition, Windows' and the installer's (None once it is deleted), with the disk, sector size and all partitions
struct Disk { disk: String, sector: u64, parts: Vec<Part>, me: Part, win: Part, setup: Option<Part> }
fn neighbours() -> Is<Disk> {
    let (disk, node) = root_part()?;
    let (sector, parts) = table(&disk)?;
    let me = by_node(&parts, &node)?;
    if me.kind != LINUX {
        return stop("FloppaOS's partition has an unexpected type.");
    }
    let mut left: Vec<&Part> = parts.iter().filter(|p| p.end <= me.start).collect();
    let setup = left.last().is_some_and(|p| blkid(&p.node, "LABEL") == "FLOPPASETUP" && blkid(&p.node, "TYPE") == "vfat").then(|| left.pop().cloned()).flatten();
    let none = "There is no Windows drive directly in front of FloppaOS on this disk.";
    let Some(win) = left.last().map(|p| (*p).clone()).filter(|w| w.kind == BASIC) else { return stop(none) };
    match blkid(&win.node, "TYPE").as_str() {
        "ntfs" => Ok(Disk { disk, sector, me, win, setup, parts }),
        "BitLocker" => stop("The Windows drive is encrypted with BitLocker. Turn BitLocker off in Windows first."),
        _ => stop(none),
    }
}

fn windows_says(text: &str) -> Option<&'static str> {
    let low = text.to_lowercase();
    let has = |all: &[&str]| all.iter().any(|w| low.contains(w));
    if has(&["hibernat", "fast restart", "fast startup"]) {
        return Some("Windows is only asleep: its \"Shut down\" keeps part of it for a faster start. Start Windows, choose Restart (not Shut down) and pick FloppaOS in the menu.");
    }
    if has(&["chkdsk", "inconsisten", "unclean", "dirty", "corrupt", "scheduled for check"]) {
        return Some("The Windows drive has small errors in its list of files. Your files are most likely fine, but its size can't be \
            changed safely like this, and only Windows can repair it:\n\n1. Start Windows.\n2. Right-click the Start button, \
            choose Terminal (Admin), type  chkdsk C: /f  and confirm.\n3. Choose Restart (not Shut down). Windows repairs the \
            drive before it starts.\n4. Restart once more and pick FloppaOS in the menu.");
    }
    has(&["bad sector"]).then_some("The Windows drive has bad sectors. It is not safe to change its size.")
}

/// (bytes used on C:, smallest size C: could have)
fn windows_size(win: &Part) -> Is<(u64, u64)> {
    if let Some(at) = mounted(&win.node).first() {
        let used = sys::free(Path::new(at)).used;
        return Ok((used, used + GIB));
    }
    let info = |more: &[&str]| {
        let mut c = vec![resizer(), "--info"];
        c.extend(more);
        c.extend(["--no-progress-bar", &win.node]);
        command(&c).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr)).unwrap_or_default()
    };
    let mut text = info(&[]);
    // "Scheduled for check" is only a mark on the drive. Every size change sets it (undo too), so waiting for Windows to take
    // it away would allow one change per Windows start. With --force the same command still reads all tables and stops at
    // any real error; a Windows that is only asleep is refused with and without it.
    if text.to_lowercase().contains("scheduled for check") {
        text = info(&["--force"]);
    }
    let least = text.split_once("You might resize at ").and_then(|(_, r)| { let n = r.bytes().take_while(u8::is_ascii_digit).count(); r[n..].starts_with(" bytes").then(|| r[..n].parse().ok()).flatten() });
    match least {
        Some(n) => Ok((n, n)),
        None => Err(Stop {
            text: windows_says(&text).map(String::from).unwrap_or_else(|| format!("The Windows drive can't be read: {}", text.trim().lines().last().unwrap_or("?"))),
            said: last(text.trim(), 3000).into(), // word for word, for a report
        }),
    }
}

// ---- what is under way: /var/lib/floppaos/space.json ----

#[derive(Clone, Debug, Default, PartialEq)]
struct Keep { uuid: String, start: u64, size: u64, number: u64 }
impl Keep {
    fn of(p: &Part) -> Keep { Keep { uuid: p.uuid.clone(), start: p.start, size: p.size, number: p.number } }
    fn read(j: &Json) -> Option<Keep> {
        let n = |k: &str| j.get(k).number().map(|n| n as u64);
        Some(Keep { uuid: j.get("uuid").text()?.into(), start: n("start")?, size: n("size")?, number: n("number")? })
    }
    fn write(&self) -> String { format!("{{\"uuid\": {}, \"start\": {}, \"size\": {}, \"number\": {}}}", quoted(&self.uuid), self.start, self.size, self.number) }
}
#[derive(Clone, Debug, Default, PartialEq)]
struct State { stage: String, disk: String, old: Keep, windows: Keep, new: Keep, touched: bool, copy: Option<String>, problem: Option<String> }
impl State {
    fn read(text: &str) -> Option<State> {
        let j = Json::read(text)?;
        let t = |k: &str| j.get(k).text().map(String::from);
        Some(State { stage: t("stage")?, disk: t("disk")?, old: Keep::read(j.get("old"))?, windows: Keep::read(j.get("windows"))?, new: Keep::read(j.get("new"))?,
            touched: *j.get("touched") != Json::Is(false), copy: t("copy"), problem: t("problem") })
    }
    fn write(&self) -> String {
        let more = |k: &str, v: &Option<String>| v.as_ref().map(|v| format!(", \"{k}\": {}", quoted(v))).unwrap_or_default();
        format!("{{\"stage\": {}, \"disk\": {}, \"old\": {}, \"windows\": {}, \"touched\": {}, \"new\": {}{}{}}}", quoted(&self.stage), quoted(&self.disk),
            self.old.write(), self.windows.write(), self.touched, self.new.write(), more("copy", &self.copy), more("problem", &self.problem))
    }
}
fn load() -> Option<State> { State::read(&fs::read_to_string(STATE).ok()?) }
/// at: "" or the mounted new copy
fn save(s: &State, at: &str) -> Is<()> {
    let f = format!("{at}{STATE}");
    let tmp = f.replace(".json", ".tmp");
    fs::create_dir_all(Path::new(&f).parent().unwrap_or(Path::new("/")))?;
    let mut h = fs::File::create(&tmp)?;
    h.write_all(s.write().as_bytes())?;
    h.sync_all()?;
    fs::set_permissions(&tmp, fs::Permissions::from_mode(0o644))?;
    fs::rename(&tmp, &f)?;
    Ok(())
}
fn forget() -> Is<()> { match fs::remove_file(STATE) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()), _ => Ok(()) } }
fn is_link(p: &str) -> bool { fs::symlink_metadata(p).is_ok_and(|m| m.is_symlink()) }
/// Is the next start ours?
fn armed() -> bool { fs::read_link(TRIGGER).is_ok_and(|l| l == Path::new(STATE)) }

/// new: runs from the new copy. old: could, but runs from the old one. copied: waits for the restart. failed: the move did not
/// work. making: stopped halfway (power cut), the copy is not usable. none: nothing is under way
fn stage_of(s: Option<&State>, here: &Part, parts: &[Part], linked: bool) -> String {
    let Some(s) = s.filter(|s| here.start == s.new.start || parts.iter().any(|p| p.uuid == s.new.uuid)) else { return "none".into() };
    if here.start == s.new.start { "new" } else if s.stage == "moved" { "old" } else if s.stage == "copied" && !linked { "failed" } else { &s.stage }.into()
}
fn stage() -> Is<String> {
    let (disk, node) = root_part()?;
    let (_, parts) = table(&disk)?;
    Ok(stage_of(load().as_ref(), &by_node(&parts, &node)?, &parts, is_link(TRIGGER)))
}

fn status() -> Is<String> {
    let s = load();
    let (disk, node) = root_part()?;
    let (sector, parts) = table(&disk)?;
    let here = by_node(&parts, &node)?;
    let root = sys::free(Path::new("/"));
    let stage = stage_of(s.as_ref(), &here, &parts, is_link(TRIGGER));
    let head = format!("{{\"stage\": {}, \"floppaos\": {{\"size\": {}, \"used\": {}, \"free\": {}}}", quoted(&stage), here.size * sector, root.used, root.for_users);
    if let Some(s) = s.filter(|_| stage != "none") {
        return Ok(format!("{head}, \"problem\": {}, \"after\": {}}}", quoted(s.problem.as_deref().unwrap_or("")), (s.old.size + s.new.size) * sector));
    }
    let d = neighbours()?;
    let (used, least) = windows_size(&d.win)?;
    let gap = (d.me.start - d.win.end) * d.sector;
    let size = d.win.size * d.sector;
    let at = mounted(&d.win.node);
    let trash: u64 = trashes(&at).iter().filter_map(|t| out(&["du", "-sb", &t.to_string_lossy()]).split_whitespace().next()?.parse::<u64>().ok()).sum();
    Ok(format!("{head}, \"windows\": {{\"size\": {size}, \"used\": {used}, \"node\": {}, \"mounted\": {}}}, \"min\": {}, \"max\": {}, \"gap\": {gap}, \"trash\": {trash}}}",
        quoted(&d.win.node), json::list(at.iter().map(|m| quoted(m))),
        (root.used + SPARE).saturating_sub(gap), // the copy has to fit in the new space
        size.saturating_sub(least + WINDOWS_FREE)))
}
fn trashes(at: &[String]) -> Vec<PathBuf> {
    at.iter().filter_map(|w| fs::read_dir(w).ok()).flat_map(|d| d.flatten()).filter(|e| e.file_name().to_string_lossy().starts_with(".Trash-")).map(|e| e.path()).collect()
}

/// Tells the kernel about one changed partition while others on the disk are in use
fn reread(disk: &str, what: &str, number: u64) {
    try_run(&["partx", what, "--nr", &number.to_string(), disk]);
    try_run(&["udevadm", "settle"]);
}

fn sfdisk(args: &[&str], text: &str) -> Is<()> {
    let mut cmd = vec!["sfdisk", "--no-reread", "--no-tell-kernel", "--force", "--lock"];
    cmd.extend(args);
    log(format!("$ {}{}", cmd.join(" "), if text.is_empty() { String::new() } else { format!("   <- {text}") }));
    let (mut from, to) = std::io::pipe()?;
    let mut c = command(&cmd);
    c.stdin(Stdio::piped()).stdout(to.try_clone()?).stderr(to);
    let mut child = c.spawn()?;
    drop(c);
    if let Some(mut i) = child.stdin.take() {
        let _ = i.write_all(text.as_bytes());
    }
    let mut b = vec![];
    from.read_to_end(&mut b)?;
    log(last(String::from_utf8_lossy(&b).trim(), 2000));
    if child.wait()?.success() { Ok(()) } else { stop("The partition table could not be changed.") }
}

fn on_battery() -> bool {
    let read = |p: PathBuf| fs::read_to_string(p).map(|s| s.trim().to_string());
    let (mut battery, mut plugged) = (false, false);
    for d in fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten().map(|e| e.path()) {
        if read(d.join("scope")).is_ok_and(|s| s == "Device") { continue } // a mouse or headset
        match read(d.join("type")).as_deref() {
            Ok("Battery") => battery = true,
            Ok("Mains" | "USB") => plugged |= read(d.join("online")).is_ok_and(|o| o == "1"),
            _ => {}
        }
    }
    battery && !plugged
}

const IN_USE: &str = "The Windows drive is in use. Close all windows and programs that use it (also Steam) and try again.";
/// Keeps everybody else (file manager, media app) from opening the drive while it changes: mounting it fails then
fn hold(node: &str) -> Is<fs::File> {
    const O_EXCL: i32 = 0o200;
    fs::OpenOptions::new().read(true).custom_flags(O_EXCL).open(node).or_else(|_| stop(IN_USE))
}

/// The number after a name, everywhere in a text: "Allocated size:   123"
fn numbers(text: &str, name: &str) -> Vec<u64> {
    text.split(name).skip(1).filter_map(|r| { let v = r.trim_start(); let n = v.bytes().take_while(u8::is_ascii_digit).count(); if v.len() < r.len() { v[..n].parse().ok() } else { None } }).collect()
}

/// The rehearsal failed, nothing was changed: which file is in the way, and the other way to do it
fn rehearsal_says(text: &str, node: &str) -> String {
    log(text);
    let inode = text.split_once("in inode ").map(|(_, r)| r.chars().take_while(char::is_ascii_digit).collect::<String>()).filter(|n| !n.is_empty());
    let name = inode.map(|i| {
        let names = out(&["ntfsinfo", "--force", "--inode", &i, node]);
        names.lines().filter_map(|l| l.trim().strip_prefix("Filename:")?.trim().strip_prefix('\'')?.strip_suffix('\'')).last().map_or(format!("file number {i}"), String::from)
    });
    format!("The rehearsal found a file that can't be moved{}. Nothing was changed.\n\n\
        Windows can make itself smaller instead: start Windows, right-click the Start button, Disk Management, \
        right-click C:, Shrink Volume. Leave the free space as it is, restart into FloppaOS and open this window \
        again. It takes the free space without touching Windows.", name.map(|n| format!(" ({n})")).unwrap_or_default())
}

/// The real move, on a throwaway copy of the Windows drive that only has the file system's own tables (every file's
/// contents are holes). ntfsresize's own dry run is not enough: it forgets its changes to the tables between two steps and
/// then stops at files in very many pieces ("Numerical result out of range"), which the real move handles.
fn rehearse(node: &str, size: &str) -> Is<()> {
    let table = numbers(&out(&["ntfsinfo", "--force", "--inode", "0", node]), "Allocated size:").into_iter().max().unwrap_or(0);
    let need = 3 * table + GIB;
    let memory = numbers(&fs::read_to_string("/proc/meminfo")?, "MemAvailable:").first().unwrap_or(&0) * 1024;
    let free = |p: &str| sys::free(Path::new(p)).for_users;
    let place = if free("/var/tmp").saturating_sub(GIB) > need { Some("/var/tmp") } else if free("/dev/shm").min(memory / 2) > need { Some("/dev/shm") } else { None };
    let Some(place) = place.filter(|_| table > 0 && Path::new(&rehearsal()).exists()) else {
        log(format!("No room for the copy ({} MB), using ntfsresize's dry run", need / MIB));
        return follow(&[resizer(), "--no-action", "--force", "--force", "--size", size, node], DONE, 3.0, 20.0, &[0], None, 0.0);
    };
    struct Gone(String);
    impl Drop for Gone { fn drop(&mut self) { let _ = fs::remove_file(&self.0); } }
    let copy = Gone(format!("{place}/floppaos-rehearsal.img"));
    let _ = fs::remove_file(&copy.0);
    // its own check would stop at clusters that belong to no file; ours before and after this one knows better (orphans.patch)
    follow(&["ntfsclone", "--metadata", "--force", "--ignore-fs-check", "--output", &copy.0, node], DONE, 3.0, 6.0, &[0], None, 0.0)?;
    follow(&[resizer(), "--force", "--force", "--size", size, &copy.0], DONE, 6.0, 19.0, &[0], Some(("LD_PRELOAD", &rehearsal())), 0.1)?;
    follow(&[resizer(), "--info", "--force", &copy.0], DONE, 19.0, 20.0, &[0], None, 0.0) // checks all tables again
}

fn not_now() -> Is<()> {
    if on_battery() {
        return stop("Plug in the charger first.");
    }
    if Path::new("/var/lib/pacman/db.lck").exists() {
        return stop("An update is running. Wait until it is done.");
    }
    Ok(())
}

/// (first sector of the new partition, its size, Windows' new size), in sectors. gb 0: only the space that is free already
fn plan(win: &Part, me: &Part, sector: u64, gb: u64) -> (u64, u64, u64) {
    let align = MIB / sector;
    let mut new_win = if gb > 0 { win.size.saturating_sub(gb * GIB / sector) / align * align } else { win.size };
    let new_start = (win.start + new_win).div_ceil(align) * align;
    if gb > 0 {
        new_win = new_start - win.start;
    }
    (new_start, me.start.saturating_sub(new_start), new_win)
}

fn start(gb: u64) -> Is<()> {
    if load().is_some() && stage()? != "none" {
        return stop("A change is already under way. Finish or undo it first.");
    }
    not_now()?;
    if out(&["dumpe2fs", "-h", &out(&["findmnt", "-nvo", "SOURCE", "/"])]).contains("casefold") {
        return stop("FloppaOS's file system uses a feature this can't copy yet.");
    }
    step("Checking the Windows drive", 1);
    let Disk { disk, sector, parts, me, win, setup } = neighbours()?;
    for at in mounted(&win.node) {
        try_run(&["umount", &at]);
    }
    if !mounted(&win.node).is_empty() {
        return stop(IN_USE);
    }
    if let Some(s) = &setup { // before anything is changed: it is deleted further down
        for at in mounted(&s.node) {
            try_run(&["umount", &at]);
        }
        if !mounted(&s.node).is_empty() {
            return stop("The old installer drive (FLOPPASETUP) is in use. Close the file manager and try again.");
        }
    }
    let lock = hold(&win.node)?;
    let least = if gb > 0 { windows_size(&win)?.1 } else { 0 };
    let used = sys::free(Path::new("/")).used;
    let (new_start, new_size, new_win) = plan(&win, &me, sector, gb);
    if gb > 0 && (new_win * sector < least + WINDOWS_FREE || new_win >= win.size) {
        return stop("Windows needs more space than that would leave. Choose less or delete more files.");
    }
    if new_size * sector < used + SPARE {
        return stop("FloppaOS's files don't fit in the new space. Choose more.");
    }
    let backup = out(&["sfdisk", "--dump", &disk]);
    fs::create_dir_all("/var/lib/floppaos")?;
    fs::write("/var/lib/floppaos/partitions-before.txt", backup + "\n")?;
    if gb > 0 {
        let size = (new_win * sector).to_string();
        step("Rehearsing the move", 3); // writes nothing to the drive
        rehearse(&win.node, &size).or_else(|e| stop(rehearsal_says(&e.text, &win.node)))?;
        step("Making Windows smaller", 20);
        // --force twice skips the mark (windows_size) and "are you sure?"
        follow(&[resizer(), "--force", "--force", "--size", &size, &win.node], DONE, 20.0, 65.0, &[0], None, 0.05)?;
        sfdisk(&["-N", &win.number.to_string(), &disk], &format!("start={}, size={new_win}\n", win.start))?;
        reread(&disk, "--update", win.number);
    }
    drop(lock);
    if let Some(s) = &setup { // our own installer partition, not needed any more
        sfdisk(&["--delete", &disk, &s.number.to_string()], "")?;
        reread(&disk, "--delete", s.number);
    }
    step("Making the new space for FloppaOS", 66);
    let Some(number) = (1..129).find(|n| parts.iter().all(|p| p.number != *n)) else { return stop("The disk has no room for one more partition.") };
    let uuid = fs::read_to_string("/proc/sys/kernel/random/uuid")?.trim().to_uppercase();
    let mut s = State {
        stage: "making".into(), disk: disk.clone(), old: Keep::of(&me), windows: Keep { size: new_win, ..Keep::of(&win) }, touched: gb > 0,
        new: Keep { uuid: uuid.clone(), start: new_start, size: new_size, number }, copy: None, problem: None,
    };
    save(&s, "")?; // before the partition exists, so that undo knows it after a power cut
    sfdisk(&["-N", &number.to_string(), &disk], &format!("start={new_start}, size={new_size}, type={LINUX}, uuid={uuid}, name=\"FloppaOS\"\n"))?;
    reread(&disk, "--add", number);
    let (_, after) = table(&disk)?;
    let (new, check) = (by_uuid(&after, &uuid)?, by_uuid(&after, &win.uuid)?);
    if (new.start, new.end, check.end) != (new_start, me.start, win.start + new_win) || by_uuid(&after, &me.uuid)?.start != me.start {
        return stop("The partitions are not as planned. FloppaOS and Windows still start as before.");
    }
    s.copy = Some(copy_id(&new.node)?);
    save(&s, "")?;
    step("Copying FloppaOS (you can keep using the PC)", 67);
    {
        let _open = mount(&new.node)?;
        copy(67.0, 98.0, &[], &[0, 24])?; // 24: files that went away meanwhile; the second copy fixes everything
        run(&["sync"])?;
    }
    s.stage = "copied".into();
    save(&s, "")?;
    arm()?;
    step("Ready. Restart the PC to finish.", 100);
    Ok(())
}

fn copy_id(node: &str) -> Is<String> {
    run(&["wipefs", "--all", node])?;
    run(&["mkfs.ext4", "-q", "-L", "FloppaOS", node])?;
    let id = blkid(node, "UUID");
    if id.is_empty() { stop("The new space could not be prepared.") } else { Ok(id) }
}

fn arm() -> Is<()> {
    if fs::symlink_metadata(TRIGGER).is_ok() {
        return stop("Another update is already waiting for a restart. Restart once and try again.");
    }
    Ok(std::os::unix::fs::symlink(STATE, TRIGGER)?)
}

/// The new copy and the running system, open at NEW and OLD; closed again at the end
struct Mounted;
fn mount(node: &str) -> Is<Mounted> {
    let open = Mounted;
    for d in [NEW, OLD] {
        fs::create_dir_all(d)?;
    }
    run(&["mount", node, NEW])?;
    run(&["mount", "--bind", "/", OLD])?; // the root partition alone, also what lies under other mounts
    run(&["mount", "--make-private", OLD])?;
    Ok(open)
}
impl Drop for Mounted {
    fn drop(&mut self) {
        for d in [NEW, OLD] {
            if !out(&["findmnt", "-rn", "-o", "TARGET", "-M", d]).is_empty() {
                try_run(&["umount", "--recursive", d]);
            }
        }
    }
}

fn copy(from: f64, to: f64, more: &[&str], ok: &[i32]) -> Is<()> {
    let (old, new) = (format!("{OLD}/"), format!("{NEW}/"));
    let mut c = vec!["rsync", "-aHAXS", "--one-file-system", "--numeric-ids", "--delete", "--exclude=/lost+found", "--exclude=/system-update", "--info=progress2", "--no-inc-recursive"];
    c.extend(more);
    c.extend([old.as_str(), &new]);
    follow(&c, "%", from, to, ok, None, 0.0)
}

fn text_left(seconds: f64) -> String {
    if seconds < 60.0 { "less than a minute left".into() } else { format!("about {} minute{} left", (seconds / 60.0).round_ties_even(), if seconds >= 90.0 { "s" } else { "" }) }
}

/// Size of all files on the file system at top, as rsync reads them
fn file_bytes(top: &Path) -> u64 {
    let Ok(dev) = fs::symlink_metadata(top).map(|m| m.dev()) else { return 0 };
    let (mut total, mut todo) = (0, vec![top.to_path_buf()]);
    while let Some(d) = todo.pop() {
        for e in fs::read_dir(d).into_iter().flatten().flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.is_file() { total += m.len() } else if m.is_dir() && m.dev() == dev { todo.push(e.path()) }
        }
    }
    total
}

/// Bytes that all running rsync processes have read
fn read_so_far() -> u64 {
    fs::read_dir("/proc").into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| fs::read_to_string(p.join("comm")).is_ok_and(|c| c.trim() == "rsync"))
        .filter_map(|p| fs::read_to_string(p.join("io")).ok()).filter_map(|t| numbers(&t, "rchar:").first().copied()).sum()
}

/// The start screen's percentage while rsync compares: it says nothing itself until it is through. It reads every file
/// twice, the original and the copy.
fn show_comparing(done: std::sync::mpsc::Receiver<()>) {
    let (whole, began, mut high) = ((2 * file_bytes(Path::new(OLD))).max(1), Instant::now(), 0.0f64);
    while let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = done.recv_timeout(Duration::from_secs(1)) {
        high = high.max((read_so_far() as f64 / whole as f64).min(0.99));
        let ran = began.elapsed().as_secs_f64();
        let left = if high > 0.03 && ran > 8.0 { format!(", {}", text_left(ran * (1.0 - high) / high)) } else { String::new() };
        splash(&format!("Moving FloppaOS: {}. Do not turn off the PC.", if high >= 0.01 { format!("{}%{left}", (high * 100.0) as u32) } else { "getting ready".into() }));
    }
    splash("Moving FloppaOS: finishing. Do not turn off the PC.");
}

fn splash(text: &str) {
    if PATHS.split(':').any(|d| Path::new(d).join("plymouth").exists()) {
        let _ = command(&["plymouth", "display-message", &format!("--text={text}")]).stderr(Stdio::null()).status();
    }
}

fn esp() -> Is<&'static str> {
    ["/boot/efi", "/efi", "/boot"].into_iter().find(|p| out(&["findmnt", "-no", "FSTYPE", "-M", p]) == "vfat").ok_or_else(|| Stop { text: "The EFI partition is not mounted.".into(), said: String::new() })
}

/// Makes the PC's FloppaOS start entry load the system at root ("" or the mounted new copy)
fn boot_from(root: &str) -> Is<()> {
    let efi = esp()?;
    let (loader, fallback) = (format!("{efi}/EFI/FloppaOS/grubx64.efi"), format!("{efi}/EFI/BOOT/BOOTX64.EFI"));
    let ours = matches!((fs::read(&loader), fs::read(&fallback)), (Ok(a), Ok(b)) if a == b);
    let mut pre = vec![];
    if !root.is_empty() {
        for d in ["dev", "proc", "sys", "run"] {
            let at = format!("{root}/{d}");
            run(&["mount", "--rbind", &format!("/{d}"), &at])?;
            run(&["mount", "--make-rslave", &at])?;
        }
        run(&["mount", "--bind", efi, &format!("{root}{efi}")])?;
        pre = vec!["chroot", root];
    }
    let there = |c: &[&str]| run(&[&pre[..], c].concat());
    there(&["grub-mkconfig", "-o", "/boot/grub/grub.cfg"])?;
    if Path::new(&format!("{root}/var/lib/floppaos-secureboot/MOK.key")).exists() {
        there(&["floppaos-secureboot", "update"])?;
    } else {
        there(&["grub-install", "--target=x86_64-efi", &format!("--efi-directory={efi}"), "--bootloader-id=FloppaOS", "--force"])?;
    }
    if ours {
        fs::write(&fallback, fs::read(&loader)?)?;
    }
    run(&["sync"])?;
    Ok(())
}

/// What differs between the system and its copy. Left out: what running services write all the time, and their private
/// temporary folders, which come and go with each service.
fn differences() -> Is<Vec<String>> {
    let (old, new) = (format!("{OLD}/"), format!("{NEW}/"));
    let r = command(&["rsync", "-aHAXn", "--one-file-system", "--numeric-ids", "--delete", "--exclude=/lost+found",
        "--exclude=/system-update", "--exclude=/var/log", "--exclude=/var/lib/systemd", "--exclude=/run",
        "--exclude=/tmp/*", "--exclude=/var/tmp/systemd-private-*", "--out-format=%i %n", &old, &new]).output()?;
    if !matches!(r.status.code(), Some(0 | 24)) { // no answer is not "the same"
        return stop(format!("The copy could not be compared with the original: {}", last(String::from_utf8_lossy(&r.stderr).trim(), 200)));
    }
    Ok(String::from_utf8_lossy(&r.stdout).lines().filter(|l| [">f", "*deleting", "cL"].iter().any(|s| l.starts_with(s))).map(String::from).collect())
}

/// The list of drives (fstab) with the new place for /, when it has exactly one line for the old one
fn new_fstab(text: &str, was: &str, now: &str) -> Option<String> {
    let root = |l: &str| { let mut w = l.split_whitespace(); w.next() == Some(&format!("UUID={was}")) && w.next() == Some("/") && w.next().is_some() };
    (!was.is_empty() && text.lines().filter(|l| root(l)).count() == 1).then(|| text.replace(was, now))
}

fn bring_over(s: &mut State) -> Is<()> {
    if s.stage != "copied" {
        return stop("There is nothing to move.");
    }
    let (disk, node) = root_part()?;
    let (_, parts) = table(&disk)?;
    let (new, old) = (by_uuid(&parts, &s.new.uuid)?, by_uuid(&parts, &s.old.uuid)?);
    let Some(id) = s.copy.clone().filter(|id| old.node == node && blkid(&new.node, "UUID") == *id) else { return stop("FloppaOS did not start from the place that was copied.") };
    splash("Moving FloppaOS. Do not turn off the PC.");
    let _open = mount(&new.node)?;
    let (done, wait) = std::sync::mpsc::channel();
    let screen = std::thread::spawn(move || show_comparing(wait));
    let compared = copy(0.0, 100.0, &["--checksum"], &[0, 24]); // compares the content of every file; 24: one went away meanwhile
    drop(done);
    let _ = screen.join();
    compared?;
    // a service that is still running may have changed a file meanwhile: bring that over and look again
    for more in [true, true, false] {
        let changed = differences()?;
        let Some(first) = changed.first() else { break };
        log(format!("changed meanwhile: {}", changed.iter().take(5).cloned().collect::<Vec<_>>().join("; ")));
        if !more {
            return stop(format!("The copy is not the same as the original: {first}"));
        }
        copy(99.0, 100.0, &[], &[0, 24])?;
    }
    let fstab = format!("{NEW}/etc/fstab");
    let Some(text) = new_fstab(&fs::read_to_string(&fstab)?, &blkid(&node, "UUID"), &id) else { return stop("FloppaOS's list of drives (fstab) looks different than expected.") };
    fs::write(&fstab, text)?;
    s.stage = "moved".into();
    save(s, NEW)?;
    save(s, "")?;
    boot_from(NEW)
}

/// Runs instead of the desktop at the start after start(). Whatever goes wrong: the old copy still starts.
fn moving() -> Is<()> {
    if !armed() {
        return Ok(()); // somebody else's update
    }
    fs::remove_file(TRIGGER)?; // first, so that a problem can't come back at every start
    sys::sync_all(); // on the drive now, not later: after a power cut the desktop starts normally
    let mut s = load().unwrap_or_default();
    match bring_over(&mut s) {
        Ok(()) => log("moved"),
        Err(e) => {
            log(format!("ERROR {}", e.text)); // a reason for the window
            (s.stage, s.problem) = ("copied".into(), Some(e.text));
            if let Err(e) = save(&s, "") {
                log(format!("ERROR {}", e.text));
            }
            if let Err(e) = boot_from("") {
                log(format!("ERROR start menu: {}", e.text));
            }
        }
    }
    try_run(&["systemctl", "--no-block", "reboot"]);
    Ok(())
}

const NOT_AS_EXPECTED: &str = "The partitions are not as expected. Nothing was changed.";

fn finish() -> Is<()> {
    let (disk, node) = root_part()?;
    let (sector, parts) = table(&disk)?;
    let here = by_node(&parts, &node)?;
    let Some(s) = load().filter(|s| here.uuid == s.new.uuid) else { return stop("FloppaOS does not run from the new place. Nothing was changed.") };
    let old = by_uuid(&parts, &s.old.uuid)?;
    if (old.start, old.size, old.number) != (s.old.start, s.old.size, s.old.number) || here.end != old.start || here.start != s.new.start {
        return stop(NOT_AS_EXPECTED);
    }
    for at in mounted(&old.node) {
        run(&["umount", &at])?;
    }
    step("Joining the old and the new space", 20);
    sfdisk(&["--delete", &disk, &old.number.to_string()], "")?;
    reread(&disk, "--delete", old.number);
    let size = old.end - here.start;
    sfdisk(&["-N", &here.number.to_string(), &disk], &format!("start={}, size={size}\n", here.start))?;
    reread(&disk, "--update", here.number);
    step("Growing FloppaOS", 50);
    if out(&["blockdev", "--getsize64", &node]).parse() != Ok(size * sector) {
        return stop("The PC has not noticed the new size yet. Restart it and press Finish again.");
    }
    grow_last(&s, &disk, &node, here.number)
}

fn grow_last(s: &State, disk: &str, node: &str, number: u64) -> Is<()> {
    run(&["resize2fs", node])?;
    // the old partition's id: the Windows app finds FloppaOS by it
    sfdisk(&["--part-uuid", disk, &number.to_string(), &s.old.uuid], "")?;
    forget()?;
    step("Updating the start menu", 80);
    try_run(&["grub-mkconfig", "-o", "/boot/grub/grub.cfg"]);
    step("Done", 100);
    Ok(())
}

/// finish() was cut off after the old partition was deleted: only the growing is left. false: it was not
fn resume_finish() -> Is<bool> {
    let (disk, node) = root_part()?;
    let (_, parts) = table(&disk)?;
    let here = by_node(&parts, &node)?;
    let Some(s) = load().filter(|s| here.start == s.new.start && !parts.iter().any(|p| *p != here && p.uuid == s.old.uuid)) else { return Ok(false) };
    let end = s.old.start + s.old.size;
    if parts.iter().any(|p| here.end <= p.start && p.start < end) {
        return Ok(false);
    }
    step("Growing FloppaOS", 50);
    if here.end != end {
        sfdisk(&["-N", &here.number.to_string(), &disk], &format!("start={}, size={}\n", here.start, end - here.start))?;
    }
    reread(&disk, "--update", here.number);
    grow_last(&s, &disk, &node, here.number)?;
    Ok(true)
}

/// After a move that did not work: the copy is still there, so only the part at the restart runs again. It compares every
/// file with the system as it is then, so it does not matter what changed since.
fn again() -> Is<()> {
    let Some(mut s) = load().filter(|_| stage().is_ok_and(|s| s == "failed")) else { return stop("There is no copy to go on with.") };
    not_now()?;
    let (_, parts) = table(&s.disk)?;
    if !parts.iter().any(|p| p.uuid == s.new.uuid && s.copy.as_ref().is_some_and(|c| blkid(&p.node, "UUID") == *c)) {
        return stop("The copy is not there any more. Press Undo, then start again.");
    }
    s.problem = None;
    save(&s, "")?;
    arm()?;
    step("Ready. Restart the PC to finish.", 100);
    Ok(())
}

fn undo() -> Is<()> {
    let (disk, node) = root_part()?;
    let (_, parts) = table(&disk)?;
    let here = by_node(&parts, &node)?;
    let Some(s) = load().filter(|s| ["copied", "moved", "making"].contains(&s.stage.as_str()) && here.uuid == s.old.uuid) else { return stop("FloppaOS runs from the new place already, so this can't be undone here.") };
    let (new, win) = (by_uuid(&parts, &s.new.uuid)?, by_uuid(&parts, &s.windows.uuid)?);
    if (new.start, new.end) != (s.new.start, here.start) || win.end > new.start || parts.iter().any(|p| win.end <= p.start && p.start < new.start) {
        return stop(NOT_AS_EXPECTED);
    }
    if armed() {
        fs::remove_file(TRIGGER)?;
    }
    step("Using the old place again", 10);
    for at in mounted(&new.node).iter().chain(&mounted(&win.node)) {
        run(&["umount", at])?;
    }
    if s.stage != "making" {
        boot_from("")?;
    }
    step("Giving the space back", 50);
    sfdisk(&["--delete", &disk, &new.number.to_string()], "")?;
    reread(&disk, "--delete", new.number);
    if s.touched { // otherwise the space was free before, and Windows is left alone
        sfdisk(&["-N", &win.number.to_string(), &disk], &format!("start={}, size={}\n", win.start, here.start - win.start))?;
        reread(&disk, "--update", win.number);
    }
    forget()?;
    if s.touched {
        let _lock = hold(&win.node)?;
        run(&["ntfsresize", "--force", "--force", &win.node])?;
    }
    try_run(&["grub-mkconfig", "-o", "/boot/grub/grub.cfg"]);
    step("Done", 100);
    Ok(())
}

fn empty_trash() -> Is<()> {
    for t in trashes(&mounted(&neighbours()?.win.node)) {
        if fs::symlink_metadata(&t).is_ok_and(|m| m.is_dir()) {
            run(&["rm", "-rf", "--one-file-system", "--", &t.to_string_lossy()])?;
        }
    }
    Ok(())
}

/// The Windows drive as a folder: where it is open already, or opened here and closed again
struct WindowsDrive { at: PathBuf, own: bool }
impl WindowsDrive {
    fn open(write: bool) -> Is<WindowsDrive> {
        let node = neighbours()?.win.node;
        let there = mounted(&node).into_iter().next().map(PathBuf::from).filter(|at| !(write && sys::free(at).read_only));
        let d = match there {
            Some(at) => WindowsDrive { at, own: false },
            None => {
                let at = PathBuf::from(format!("/run/floppaos-space/windows-{}", std::process::id()));
                fs::create_dir_all(&at)?;
                fs::set_permissions(&at, fs::Permissions::from_mode(0o700))?;
                let to = at.to_string_lossy();
                // the kernel's driver refuses a drive that Windows did not close; ntfs-3g opens it, and refuses to write when Windows is asleep
                if !["ntfs3", "ntfs-3g"].iter().any(|t| both(&["mount", "-t", t, "-o", if write { "rw" } else { "ro" }, &node, &to]).0 == 0) {
                    let _ = fs::remove_dir(&at);
                    return stop("The Windows drive could not be opened. Start Windows, choose Restart (not Shut down) and pick FloppaOS in the menu.");
                }
                WindowsDrive { at, own: true }
            }
        };
        let mut b = [0; 4];
        let asleep = fs::File::open(d.at.join("hiberfil.sys")).and_then(|mut f| f.read_exact(&mut b)).is_ok() && b.eq_ignore_ascii_case(b"hibr");
        if asleep || write && sys::free(&d.at).read_only {
            return stop(windows_says("hibernated").unwrap_or(""));
        }
        Ok(d)
    }
}
impl Drop for WindowsDrive {
    fn drop(&mut self) {
        if self.own {
            both(&["umount", &self.at.to_string_lossy()]);
            let _ = fs::remove_dir(&self.at);
        }
    }
}

fn clean(wanted: &[String]) -> Is<()> {
    step("Opening the Windows drive", 0);
    let d = WindowsDrive::open(true)?;
    let n = windows_clean::clean(&d.at, wanted, |name, part| step(&format!("Deleting: {name}"), (5.0 + part * 90.0) as i64));
    drop(d);
    log(format!("FREED {n}"));
    step("Done", 100);
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let end = |text: &str| -> ! { eprintln!("{text}"); std::process::exit(1) };
    // for the tests: the Windows part on any folder, the rehearsal on any image
    if let [what, root, wanted @ ..] = &args[..] && what == "--clean-test" {
        if wanted.is_empty() { println!("{}", windows_clean::listing(Path::new(root))) } else { println!("{}", windows_clean::clean(Path::new(root), wanted, |_, _| ())) }
        return;
    }
    if let [what, image, size] = &args[..] && what == "--rehearse-test" {
        return rehearse(image, size).unwrap_or_else(|e| end(&e.text));
    }
    if !sys::is_root() {
        end("run as root");
    }
    let what = args.first().map_or("", String::as_str);
    if ["start", "again", "finish", "undo"].contains(&what) && std::env::var_os("FLOPPAOS_AWAKE").is_none() && let Ok(me) = std::env::current_exe() {
        // no shutdown, restart or sleep from the menu while partitions change
        use std::os::unix::process::CommandExt;
        let _ = Command::new("systemd-inhibit").env("FLOPPAOS_AWAKE", "1").args(["--what=shutdown:sleep:idle", "--who=More space for FloppaOS",
            "--why=The size of your drives is being changed", "--mode=block"]).arg(me).args(&args).exec();
        // only here when there is no systemd-inhibit
    }
    if ["", "status"].contains(&what) { // also the password-free helper space-status
        return println!("{}", status().unwrap_or_else(|e| format!("{{\"stage\": \"none\", \"error\": {}, \"said\": {}}}", quoted(&e.text), quoted(&e.said))));
    }
    if what == "clean-list" { // reads only, also through space-status
        return println!("{}", WindowsDrive::open(false).map_or_else(|e| format!("{{\"error\": {}}}", quoted(&e.text)), |d| format!("{{\"list\": {}}}", windows_clean::listing(&d.at))));
    }
    let Ok(lock) = fs::File::create("/run/floppaos-space.lock") else { end("/run is not writable") };
    if !sys::alone(&lock) {
        end("already running");
    }
    sys::files_like(0o022);
    if what != "move" {
        let Ok(f) = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o644).open(LOG) else { end("/run is not writable") }; // the window reads this file
        sys::say_into(&f);
    }
    std::panic::set_hook(Box::new(|i| println!("ERROR Something unexpected went wrong: {}", i.to_string().replace('\n', " "))));
    log(format!("{} {}", out(&["date", "+%F %T"]), args.join(" ")));
    let known = |x: &String| !x.is_empty() && x.bytes().all(|b| b.is_ascii_lowercase()) || x.strip_prefix("game-").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    let r = match (what, &args[1.min(args.len())..]) {
        ("start", [gb]) if gb.bytes().all(|b| b.is_ascii_digit()) && gb.parse::<u32>().is_ok() => start(gb.parse().unwrap_or(0)),
        ("move", _) => moving(),
        ("finish", _) => resume_finish().and_then(|done| if done { Ok(()) } else { finish() }),
        ("again", _) => again(),
        ("undo", _) => undo(),
        ("clean", wanted) if wanted.iter().all(known) => clean(wanted),
        ("empty-trash", _) => empty_trash(),
        _ => end("usage: space status | start GB | move | again | finish | undo | empty-trash | clean-list | clean THING..."),
    };
    if let Err(e) = r {
        log(format!("ERROR {}", windows_says(&e.text).unwrap_or(&e.text).replace('\n', "\\n"))); // one line for the window
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn percents() {
        assert_eq!(percent("0.00 percent completed\r 12.50 percent completed\r", DONE), Some(12.5));
        assert_eq!(percent("  1,234,567  45%   12.3MB/s 0:00:12 (xfr#5)\r", "%"), Some(45.0));
        assert_eq!(percent("no % here, percent completed", "%"), None);
    }
    #[test]
    fn the_file_of_a_change_under_way() {
        // written by the Python version: a change that was begun before the update goes on after it
        let old = r#"{"stage": "copied", "disk": "/dev/nvme0n1", "old": {"uuid": "A", "start": 5000, "size": 900, "number": 5}, "windows": {"uuid": "W", "start": 100, "size": 300, "number": 3}, "touched": true, "new": {"uuid": "N", "start": 400, "size": 4600, "number": 4}, "copy": "id"}"#;
        let s = State::read(old).unwrap();
        assert_eq!(s.write(), old);
        assert_eq!((s.new.start, s.touched, s.copy.as_deref(), s.problem.as_deref()), (400, true, Some("id"), None));
        assert!(State::read(&old.replace("\"touched\": true, ", "")).unwrap().touched && !State::read(&old.replace("true", "false")).unwrap().touched);
        assert!(State::read("{}").is_none() && State::read("").is_none());
        let (at, there) = (|start| Part { start, uuid: "X".into(), ..Part::default() }, |uuid: &str| vec![Part { uuid: uuid.into(), ..Part::default() }]);
        let stage = |s: &State, start, uuid: &str, linked| stage_of(Some(s), &at(start), &there(uuid), linked);
        assert_eq!([stage(&s, 5000, "N", true), stage(&s, 5000, "N", false), stage(&s, 400, "Z", false), stage(&s, 5000, "Z", true)], ["copied", "failed", "new", "none"]);
        assert_eq!(stage(&State { stage: "moved".into(), ..s.clone() }, 5000, "N", false), "old");
        assert_eq!(stage(&State { stage: "making".into(), ..s }, 5000, "N", false), "making");
    }
    #[test]
    fn plans() {
        let (win, me) = (Part { start: 239616, size: 700_000_001, end: 700_239_617, ..Part::default() }, Part { start: 701_300_736, size: 21_000_000, ..Part::default() });
        for gb in 0..300 {
            let (start, size, new_win) = plan(&win, &me, 512, gb);
            assert_eq!(start % 2048, 0);
            assert!(start >= win.start + new_win && start + size == me.start && new_win <= win.size);
            if gb > 0 { assert!(win.size - new_win >= gb * GIB / 512 - 2048 && win.size - new_win < gb * GIB / 512 + 4096, "{gb}") } else { assert_eq!(new_win, win.size) }
        }
    }
    #[test]
    fn drives() {
        let t = "# /\nUUID=aa-1 / ext4 rw,relatime 0 1\nUUID=BB /boot/efi vfat rw 0 2\n";
        assert_eq!(new_fstab(t, "aa-1", "cc-2").unwrap(), t.replace("aa-1", "cc-2"));
        assert!(new_fstab(t, "BB", "x").is_none() && new_fstab(t, "", "x").is_none() && new_fstab(&format!("{t}UUID=aa-1 / ext4 x\n"), "aa-1", "x").is_none());
        assert_eq!((text_left(59.0).as_str(), text_left(61.0).as_str(), text_left(200.0).as_str()), ("less than a minute left", "about 1 minute left", "about 3 minutes left"));
        assert_eq!((sys::plain(r"/run/media/kian/My\x20Drive\xc3\xa4"), sys::plain(r"a\b\x2")), ("/run/media/kian/My Driveä".into(), r"a\b\x2".into()));
        assert_eq!(numbers("Allocated size:\t 12 (x)\n Allocated size: 400 ", "Allocated size:"), [12, 400]);
    }
}
