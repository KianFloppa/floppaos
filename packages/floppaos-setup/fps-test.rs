// SPDX-License-Identifier: GPL-3.0-or-later
//! Does it bring FPS on THIS PC? Switches one idea on and off while a game runs and compares the pictures of the game.
//!   sudo floppaos-fps-test            all ideas, about 9 minutes
//!   sudo floppaos-fps-test cores      only one: "cores" or "awake"
//!   floppaos-fps-test --auto         for the button on the page Game Mode (floppaos-fps-test.service): waits for a game, says how far it is in
//!                                    /var/lib/floppaos-gamemode/fps-test.json, and what is better stays on in Game Mode (/etc/floppaos/gamemode-extra)
//! Nothing gets into the game: pictures are counted at the X server (fps.rs), everything else is a setting of the system, put back at the
//! end, also after Ctrl+C. Off and on take turns (off on, on off, ...), so a scene that slowly gets heavier does not decide.
use std::fs;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
#[path = "fps.rs"]
mod fps;

const CG: &str = "/sys/fs/cgroup";
const PAIRS: usize = 8;
const SETTLE: Duration = Duration::from_secs(2);
const RESULT: &str = "/var/log/floppaos-fps-test";
const STATE: &str = "/var/lib/floppaos-gamemode/fps-test.json";
/// What Game Mode switches on in every game: gamemode.rs looks at it every 4 seconds
const EXTRA: &str = "/etc/floppaos/gamemode-extra";
/// How long one look takes; shorter only for its own test (tools/fpslab)
fn long() -> Duration { Duration::from_secs(std::env::var("FLOPPAOS_LOOK").ok().and_then(|t| t.parse().ok()).unwrap_or(14)) }
static STOP: AtomicBool = AtomicBool::new(false);
unsafe extern "C" { fn signal(n: i32, f: usize) -> usize; fn geteuid() -> u32; }
extern "C" fn stop(_: i32) { STOP.store(true, Ordering::Relaxed) }

fn read(p: &str) -> Option<String> { fs::read_to_string(p).ok().map(|t| t.trim().to_string()) }
/// "0,6" or "0-1": the threads of one core
fn list(t: &str) -> Vec<u32> {
    t.split(',').filter_map(|p| { let (a, b) = p.split_once('-').unwrap_or((p, p)); Some(a.trim().parse::<u32>().ok()?..=b.trim().parse().ok()?) }).flatten().collect()
}
/// The last two real cores with all their threads. None with fewer than six: the other apps would have nothing left
fn last_two(mut cores: Vec<Vec<u32>>) -> Option<String> {
    cores.sort(); cores.dedup();
    (cores.len() >= 6).then(|| cores[cores.len() - 2..].concat().iter().map(u32::to_string).collect::<Vec<_>>().join(","))
}
fn cores() -> Vec<Vec<u32>> { (0..512).filter_map(|n| read(&format!("/sys/devices/system/cpu/cpu{n}/topology/thread_siblings_list"))).map(|t| list(&t)).collect() }

/// The groups that Game Mode lets step back (cpu.idle): it already knows the game, voice, stream and music and leaves them out
fn others(dir: &str, out: &mut Vec<String>) {
    if read(&format!("{dir}/cpu.idle")).as_deref() == Some("1") { out.push(dir.into()); return }
    for e in fs::read_dir(dir).into_iter().flatten().flatten() { if e.file_type().is_ok_and(|t| t.is_dir()) { others(&e.path().to_string_lossy(), out) } }
}
/// cpuset has to be handed down from the top before a group has the file
fn hand_down(group: &str) {
    let mut at = CG.to_string();
    for part in group.trim_start_matches(CG).split('/').filter(|p| !p.is_empty()) { let _ = fs::write(format!("{at}/cgroup.subtree_control"), "+cpuset"); at = format!("{at}/{part}"); }
}

/// What is on right now. Dropping it puts everything back
enum On { Cores(Vec<String>), Awake(#[allow(dead_code)] fs::File) }
impl Drop for On { fn drop(&mut self) { if let On::Cores(g) = self { for f in g { let _ = fs::write(f, "\n"); } } } }
fn switch_on(idea: &str) -> Result<On, String> {
    if idea == "awake" {
        // no sleep that takes longer than 50 millionths of a second to wake from. The kernel forgets it when the file is closed
        let mut f = fs::OpenOptions::new().write(true).open("/dev/cpu_dma_latency").map_err(|e| e.to_string())?;
        f.write_all(&50i32.to_ne_bytes()).map_err(|e| e.to_string())?;
        return Ok(On::Awake(f));
    }
    let two = last_two(cores()).ok_or("this processor has fewer than six cores")?;
    let mut groups = vec![]; others(CG, &mut groups);
    let mut on = vec![];
    for g in &groups { hand_down(g); let f = format!("{g}/cpuset.cpus"); if read(&f).is_some_and(|t| t.is_empty()) && fs::write(&f, &two).is_ok() { on.push(f) } }
    if on.is_empty() { return Err("no other app steps back. Is Game Mode on and does it see the game?".into()) }
    Ok(On::Cores(on))
}

/// FPS, and FPS of the slowest hundredth of the pictures
fn judge(ms: &mut [f64]) -> Option<(f64, f64)> {
    if ms.len() < 200 { return None }
    let all = ms.len() as f64 * 1000.0 / ms.iter().sum::<f64>();
    ms.sort_by(|a, b| b.total_cmp(a));
    let slow = &ms[..ms.len() / 100];
    Some((all, slow.len() as f64 * 1000.0 / slow.iter().sum::<f64>()))
}
fn look() -> Option<(f64, f64)> {
    let end = Instant::now() + SETTLE;
    while Instant::now() < end && !STOP.load(Ordering::Relaxed) { std::thread::sleep(Duration::from_millis(100)) }
    let p = fps::pictures(long())?;
    judge(&mut p.windows(2).map(|w| w[1].duration_since(w[0]).as_secs_f64() * 1000.0).collect::<Vec<_>>())
}
/// The change in percent, how sure (one standard error), from pairs of off and on
fn change(pairs: &[(f64, f64)]) -> (f64, f64) {
    let d: Vec<f64> = pairs.iter().map(|(off, on)| (on / off - 1.0) * 100.0).collect();
    let n = d.len() as f64; let m = d.iter().sum::<f64>() / n;
    (m, (d.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0) / n).sqrt())
}
/// 2.4 standard errors: with eight pairs, chance alone gets there about once in twenty times
fn verdict((m, e): (f64, f64)) -> &'static str {
    if m.abs() < 1.0 || m.abs() < 2.4 * e { "no difference that counts" } else if m > 0.0 { "BETTER" } else { "WORSE" }
}

/// Stays on in Game Mode: more FPS or faster slowest pictures, and the other one not worse
fn keeps(fps: &str, low: &str) -> bool { (fps == "BETTER" && low != "WORSE") || (low == "BETTER" && fps != "WORSE") }

/// For the page. state: wait (for a game), run, done, stopped
fn tell(state: &str, step: usize, of: usize, found: &[String], why: &str) {
    let t = format!("{{\"state\":\"{state}\",\"step\":{step},\"of\":{of},\"why\":\"{why}\",\"found\":[{}]}}\n", found.join(","));
    let new = format!("{STATE}.new");
    if fs::write(&new, t).and_then(|()| fs::rename(&new, STATE)).is_err() { eprintln!("{STATE} could not be written") }
}
fn keep(on: &[&str]) {
    let _ = fs::create_dir_all("/etc/floppaos");
    if let Err(e) = if on.is_empty() { fs::remove_file(EXTRA).or(Ok(())) } else { fs::write(EXTRA, on.join("\n") + "\n") } { eprintln!("{EXTRA}: {e}") }
}
fn playing() -> bool { read("/run/floppaos-gamemode/status").is_some_and(|t| t.starts_with("{\"game\":\"")) }
/// Seconds, or until it is told to stop
fn rest(secs: u64) { let b = Instant::now(); while b.elapsed().as_secs() < secs && !STOP.load(Ordering::Relaxed) { std::thread::sleep(Duration::from_millis(200)) } }

/// Waits for a game that runs for a while, then tries one idea after the other. What was better before stays on while the next one is tried
fn auto() {
    let ideas = ["cores", "awake"];
    let (of, mut found, mut on, mut report) = (ideas.len() * PAIRS, vec![], vec![], String::new());
    // everything from an earlier test is off, or "off" would not be off
    keep(&[]);
    let begin = Instant::now();
    tell("wait", 0, of, &found, "");
    while !playing() {
        rest(5);
        if STOP.load(Ordering::Relaxed) { return tell("stopped", 0, of, &found, "") }
        if begin.elapsed().as_secs() > 30 * 60 { return tell("stopped", 0, of, &found, "No Steam game was started.") }
        tell("wait", 0, of, &found, "");
    }
    // menus and the way into the game
    for _ in 0..long().as_secs().min(9) { tell("wait", 0, of, &found, "game"); rest(10); }
    find_screen();
    for (i, idea) in ideas.iter().enumerate() {
        let (mut fps, mut low, mut why) = (vec![], vec![], String::new());
        let mut empty = 0;
        for n in 0..PAIRS {
            tell("run", i * PAIRS + n, of, &found, "");
            let mut pair = [None, None];
            for side in if n % 2 == 0 { [false, true] } else { [true, false] } {
                if STOP.load(Ordering::Relaxed) || !playing() { keep(&on); return tell("stopped", i * PAIRS + n, of, &found, if STOP.load(Ordering::Relaxed) { "" } else { "The game was closed too early." }) }
                let kept = if side { match switch_on(idea) { Ok(k) => Some(k), Err(e) => { why = e; break } } } else { None };
                pair[usize::from(side)] = look();
                drop(kept);
            }
            if !why.is_empty() { break }
            // the game was not in front, or loads: this pair says nothing
            let (Some(a), Some(b)) = (pair[0], pair[1]) else { empty += 1; if empty > 3 { why = "The game was not in front.".into(); break } continue };
            fps.push((a.0, b.0)); low.push((a.1, b.1));
        }
        if fps.len() < 4 { eprintln!("{idea}: {why}"); found.push(format!("{{\"idea\":\"{idea}\",\"word\":\"none\",\"kept\":false}}")); continue }
        let (f, l) = (change(&fps), change(&low));
        let stays = keeps(verdict(f), verdict(l));
        if stays { on.push(*idea); keep(&on) }
        report += &format!("{idea}: FPS {:+.1} % (+-{:.1}) {}, 1% low {:+.1} % (+-{:.1}) {}{}\n", f.0, f.1, verdict(f), l.0, l.1, verdict(l), if stays { ", stays on" } else { "" });
        found.push(format!("{{\"idea\":\"{idea}\",\"fps\":{:.1},\"low\":{:.1},\"word\":\"{}\",\"kept\":{stays}}}", f.0, l.0, if stays { "better" } else { "same" }));
    }
    let _ = fs::write(RESULT, &report);
    print!("{report}");
    tell("done", of, of, &found, "");
}

/// The X server and its key: sudo may have taken them away, the desktop's panel has them
fn find_screen() {
    for d in fs::read_dir("/proc").into_iter().flatten().flatten() {
        if read(&format!("{}/comm", d.path().display())).as_deref() != Some("plasmashell") { continue }
        for v in fs::read(d.path().join("environ")).unwrap_or_default().split(|b| *b == 0) {
            let v = String::from_utf8_lossy(v);
            if let Some((k @ ("DISPLAY" | "XAUTHORITY"), v)) = v.split_once('=') { unsafe { std::env::set_var(k, v) } }
        }
        return;
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--auto") {
        if unsafe { geteuid() } != 0 { std::process::exit(1) }
        unsafe { signal(15, stop as *const () as usize); }
        return auto();
    }
    let ideas: Vec<String> = std::env::args().skip(1).collect();
    let ideas: Vec<&str> = if ideas.is_empty() { vec!["cores", "awake"] } else { ideas.iter().map(String::as_str).collect() };
    if ideas.iter().any(|i| !["cores", "awake"].contains(i)) { println!("sudo floppaos-fps-test [cores] [awake]"); return }
    if unsafe { geteuid() } != 0 { println!("This changes settings of the system for a moment, so please start it with sudo:\n  sudo floppaos-fps-test"); std::process::exit(1) }
    unsafe { signal(2, stop as *const () as usize); signal(15, stop as *const () as usize); signal(1, stop as *const () as usize); }
    find_screen();
    println!("Start your game and stand in a quiet spot, for example the practice range. Don't move while it measures.\nTurn off the FPS limit and V-Sync in the game: with a limit both sides show the same.\nIt begins in 25 seconds and takes about {} minutes. Ctrl+C stops it within 15 seconds and puts everything back.", (ideas.len() * PAIRS * 2 * 17).div_ceil(60));
    let begin = Instant::now(); while begin.elapsed().as_secs() < 25 && !STOP.load(Ordering::Relaxed) { std::thread::sleep(Duration::from_millis(200)) }
    let mut report = String::new();
    for idea in ideas {
        let what = if idea == "cores" { "Other apps only on two cores" } else { "Cores don't sleep deeply" };
        println!("\n{what}");
        let (mut fps, mut low) = (vec![], vec![]);
        for n in 0..PAIRS {
            let mut pair = [None, None];
            for on in if n % 2 == 0 { [false, true] } else { [true, false] } {
                if STOP.load(Ordering::Relaxed) { println!("\nStopped, everything is as before."); return }
                let kept = if on { match switch_on(idea) { Ok(k) => Some(k), Err(e) => { println!("  can't be tested here: {e}"); break } } } else { None };
                pair[usize::from(on)] = look();
                drop(kept);
                if pair[usize::from(on)].is_none() { println!("  no pictures from a game. Is it running, and in front?"); break }
            }
            let (Some(a), Some(b)) = (pair[0], pair[1]) else { break };
            println!("  {}/{PAIRS}  off {:.0} FPS, 1% low {:.0}   on {:.0} FPS, 1% low {:.0}", n + 1, a.0, a.1, b.0, b.1);
            fps.push((a.0, b.0)); low.push((a.1, b.1));
        }
        if fps.len() < 4 { report += &format!("{what}: not enough to say anything\n"); continue }
        let (f, l) = (change(&fps), change(&low));
        report += &format!("{what}: FPS {:+.1} % (+-{:.1}) {}, 1% low {:+.1} % (+-{:.1}) {}\n", f.0, f.1, verdict(f), l.0, l.1, verdict(l));
    }
    println!("\n{report}"); if fs::write(RESULT, &report).is_ok() { println!("Also in {RESULT}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn which_cores() {
        assert_eq!((list("0,6"), list("0-1"), list("x")), (vec![0, 6], vec![0, 1], vec![]));
        let six: Vec<Vec<u32>> = (0..12).map(|n| vec![n % 6, n % 6 + 6]).collect();
        assert_eq!(last_two(six), Some("4,10,5,11".into()));
        assert_eq!(last_two((0..4).map(|n| vec![n]).collect()), None);
    }
    #[test]
    fn what_stays() {
        let n = "no difference that counts";
        assert!(keeps("BETTER", n) && keeps(n, "BETTER") && keeps("BETTER", "BETTER"));
        assert!(!keeps(n, n) && !keeps("BETTER", "WORSE") && !keeps("WORSE", "BETTER"));
    }
    #[test]
    fn numbers() {
        let mut ms = vec![5.0; 990]; ms.extend([20.0; 10]);
        let (f, l) = judge(&mut ms).unwrap(); assert!((f - 194.17).abs() < 0.1 && (l - 50.0).abs() < 0.01, "{f} {l}");
        assert!(judge(&mut [5.0; 50]).is_none());
        assert_eq!(verdict(change(&[(100.0, 105.0), (100.0, 104.0), (100.0, 106.0), (100.0, 105.0)])), "BETTER");
        assert_eq!(verdict(change(&[(100.0, 110.0), (100.0, 91.0), (100.0, 108.0), (100.0, 94.0)])), "no difference that counts");
        assert_eq!(verdict(change(&[(100.0, 95.0), (100.0, 94.0), (100.0, 95.0), (100.0, 96.0)])), "WORSE");
    }
}
