// SPDX-License-Identifier: GPL-3.0-or-later
//! What "other apps step back" is worth: a pretend game (one main thread and helpers that have to finish together, about 4 ms a
//! picture) next to pretend apps that want every core. Each in a cgroup of its own, as on a desktop. Needs root and cgroup v2.
//! rustc -O bench.rs && sudo ./bench
use std::{fs, hint::black_box, process::Command, sync::{Arc, Barrier}, thread, time::{Duration, Instant}};
fn work(n: u64) { let mut x = 1u64; for i in 0..n { x = black_box(x.wrapping_mul(6364136223846793005).wrapping_add(i)) } black_box(x); }
fn game(n: u64, sec: u64) {
    let helpers = thread::available_parallelism().unwrap().get().max(2) - 1;
    let (start, end) = (Arc::new(Barrier::new(helpers + 1)), Arc::new(Barrier::new(helpers + 1)));
    for _ in 0..helpers { let (s, e) = (start.clone(), end.clone()); thread::spawn(move || loop { s.wait(); work(n / 2); e.wait(); }); }
    let (t0, mut all) = (Instant::now(), vec![]);
    while t0.elapsed().as_secs() < sec {
        let t = Instant::now();
        start.wait(); work(n); end.wait();
        all.push(t.elapsed().as_secs_f64() * 1000.0);
        thread::sleep(Duration::from_micros(300));
    }
    all.sort_by(f64::total_cmp);
    let low = &all[all.len() * 99 / 100..];
    println!("{:.0} FPS, 1 % low {:.0} FPS, longest picture {:.0} ms", 1000.0 / (all.iter().sum::<f64>() / all.len() as f64 + 0.3), 1000.0 / (low.iter().sum::<f64>() / low.len() as f64 + 0.3), all[all.len() - 1]);
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("game") => return game(a[2].parse().unwrap(), 12),
        // an app: short pieces of work all the time on every core
        Some("app") => { for _ in 0..thread::available_parallelism().unwrap().get() { thread::spawn(|| loop { work(400_000); thread::sleep(Duration::from_micros(50)) }); } thread::sleep(Duration::from_secs(300)); return }
        _ => {}
    }
    let t = Instant::now(); work(50_000_000); let n = (50_000_000.0 * 0.004 / t.elapsed().as_secs_f64()) as u64;
    let root = "/sys/fs/cgroup/cpulab";
    let put = |p: &str, v: &str| fs::write(format!("{root}/{p}"), v).unwrap_or_else(|e| panic!("{p}: {e}"));
    let _ = fs::write("/sys/fs/cgroup/cgroup.subtree_control", "+cpu");
    for d in ["", "/game", "/a", "/b", "/c"] { let _ = fs::create_dir(format!("{root}{d}")); if d.is_empty() { put("cgroup.subtree_control", "+cpu") } }
    let start = |group: &str, args: &[&str]| Command::new("/bin/sh").args(["-c", &format!("echo $$ > {root}/{group}/cgroup.procs; exec \"$@\""), "x", &a[0]]).args(args).spawn().unwrap();
    let play = || { start("game", &["game", &n.to_string()]).wait().unwrap(); };
    print!("game alone:                               "); play();
    let mut apps: Vec<_> = ["a", "b", "c"].iter().map(|g| start(g, &["app"])).collect();
    print!("three busy apps, nothing done:            "); play();
    put("game/cpu.weight", "300");
    print!("game three times the share (until 0.6.24): "); play();
    for g in ["a", "b", "c"] { put(&format!("{g}/cpu.idle"), "1") }
    print!("other apps step back (0.6.25):            "); play();
    // Steam's own windows (steamwebhelper) run in the game's group, so nothing above reaches them
    let mut steam = start("game", &["app"]);
    print!("the same, Steam's windows busy too:       "); play();
    let _ = steam.kill(); let _ = steam.wait();
    let mut steam = Command::new("/bin/sh").args(["-c", &format!("echo $$ > {root}/game/cgroup.procs; exec nice -n 10 \"$@\""), "x", &a[0], "app"]).spawn().unwrap();
    print!("Steam's windows step back (nice 10):      "); play();
    let _ = steam.kill(); let _ = steam.wait();
    // a busy service of the system: one level higher, next to everything the user started (system.slice)
    let system = "/sys/fs/cgroup/cpulab-system";
    let _ = fs::create_dir(system);
    let mut service = Command::new("/bin/sh").args(["-c", &format!("echo $$ > {system}/cgroup.procs; exec \"$@\""), "x", &a[0], "app"]).spawn().unwrap();
    print!("a system service busy too, same share:    "); play();
    fs::write(format!("{system}/cpu.weight"), "10").unwrap();
    print!("system services get a tenth:              "); play();
    let _ = service.kill(); let _ = service.wait();
    // another scheduler (sched_ext), when one is given: bench <program> [arguments]
    if let Some(program) = a.get(1) {
        let mut other = Command::new(program).args(&a[2..]).spawn().unwrap();
        thread::sleep(Duration::from_secs(4));
        println!("sched_ext: {}", fs::read_to_string("/sys/kernel/sched_ext/state").unwrap_or("not in this kernel".into()).trim());
        print!("other scheduler, other apps step back:    "); play();
        for g in ["a", "b", "c"] { put(&format!("{g}/cpu.idle"), "0") }
        print!("other scheduler, nothing done:            "); play();
        for p in &mut apps { let _ = p.kill(); let _ = p.wait(); }
        apps.clear();
        print!("other scheduler, game alone:              "); play();
        let _ = other.kill(); let _ = other.wait();
    }
    for p in &mut apps { let _ = p.kill(); let _ = p.wait(); }
}
