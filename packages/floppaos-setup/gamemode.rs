// SPDX-License-Identifier: GPL-3.0-or-later
//! FloppaOS Game Mode. A small system service: while a Steam game runs it changes a few things of the PC that cost
//! games performance, and puts every one of them back when the game ends. Only the standard library, nothing else.
//!
//!   gamemode daemon     the service (floppaos-gamemode.service)
//!   gamemode status     what it does right now, as JSON (for the page in System Settings)
//!   gamemode restore    puts everything back (the service's ExecStopPost, also after a crash)
//!   gamemode on | off   the switch (as root, through polkit)
//!   gamemode wait       comes back when no game runs and nobody streams: weekly jobs of the system ask this before they start
//!   gamemode extra test | stop | off   looks for more FPS in the next game, stops looking, forgets what it found (as root, through polkit)
//!   gamemode net ...    the network part's choices, see gamenet.rs
//!   gamemode tune off | power | back   graphics card tuning (as root, through polkit)
//!
//! What it changes:
//!   1. Power profile "performance", held at power-profiles-daemon: it falls back by itself when this program ends, and
//!      the user's own choice is never overwritten.
//!   2. kernel.split_lock_mitigate=0: by default the kernel slows a program down on purpose when it uses a certain
//!      kind of memory access that Windows games do use. Meant for shared servers.
//!   3. Video memory: the game's memory is protected, so other programs are moved out first when the card is full
//!      (the kernel's dmem cgroup controller).
//!   4. Ryzen X3D processors with two halves: the half with the big cache first.
//!   5. All other apps only get the processor time the game leaves (voice, stream and music excepted).
//!      Services of the system (a package that is built, a crash that is packed) get a tenth of the usual share.
//!   6. Memory: no tidying up in the middle of a game, big pages.
//!   7. Steam's own windows (friends, store, the overlay) only get a small share next to the game they started.
//!   8. AMD's own setting for games (clocks stay up between frames). Only if someone switched it on: graphics card tuning, see "tuning" below.
//!   9. What "More FPS for this PC" (fps-test.rs) has measured to be better here: other apps on two cores, cores that don't sleep deeply.
//! It never touches the game: it reads the process list and writes settings of the system.
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(4);
const UNIT: &str = "floppaos-gamemode.service";
const OFF: &str = "/etc/floppaos/gamemode-off";
type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// Every path goes through here, so the tests can use a folder of their own.
fn at(path: &str) -> PathBuf {
    match std::env::var_os("FLOPPAOS_GAMEMODE_ROOT") {
        Some(r) => Path::new(&r).join(path.trim_start_matches('/')),
        None => PathBuf::from(path),
    }
}
fn read(path: &str) -> Option<String> {
    fs::read_to_string(at(path)).ok()
}

// ---------------------------------------------------------------- the game

#[derive(Clone, PartialEq, Debug)]
struct Game {
    pid: u32,
    /// start time of the process: a number that is used again later is not the same game
    born: String,
    name: String,
    /// Proton's folder for this game
    prefix: Option<String>,
}

fn born(pid: u32) -> Option<String> {
    // the name in the brackets may hold spaces and brackets itself
    let s = read(&format!("/proc/{pid}/stat"))?;
    s[s.rfind(')')? + 1..].split_whitespace().nth(19).map(String::from)
}

/// Steam starts every game through its helper "reaper": reaper SteamLaunch AppId=2073850 -- ... /common/THE FINALS/...
fn steam_game(cmdline: &[u8]) -> Option<String> {
    let args: Vec<String> = cmdline.split(|b| *b == 0).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
    if !args.first()?.ends_with("reaper") || !args.iter().any(|a| a == "SteamLaunch") {
        return None;
    }
    let id = args.iter().find_map(|a| a.strip_prefix("AppId="))?;
    // the last path is the game's own, the ones before are Proton's
    let folder = args.iter().rev().find_map(|a| a.split_once("/steamapps/common/").and_then(|(_, r)| r.split('/').next()));
    let name = folder.filter(|f| !f.is_empty() && !f.starts_with("Proton") && !f.starts_with("SteamLinuxRuntime"));
    Some(name.map(String::from).unwrap_or_else(|| format!("Steam game {id}")))
}

/// Where Proton keeps this game's Windows: next to the game, .../steamapps/compatdata/2073850
fn prefix(cmdline: &[u8]) -> Option<String> {
    let args: Vec<String> = cmdline.split(|b| *b == 0).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
    let id = args.iter().find_map(|a| a.strip_prefix("AppId=")).filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit()))?;
    let library = args.iter().rev().find_map(|a| a.split_once("/steamapps/common/").map(|(l, _)| l)).filter(|l| l.starts_with('/') && !l.contains("/../"))?;
    Some(format!("{library}/steamapps/compatdata/{id}"))
}

/// Looks at each process only twice: when it is new, and one round later (it may not have become itself yet).
#[derive(Default)]
struct Watch {
    seen: HashMap<u32, u8>,
}

impl Watch {
    fn look(&mut self) -> Option<Game> {
        let mut now = HashMap::with_capacity(self.seen.len() + 16);
        let mut found = None;
        for e in fs::read_dir(at("/proc")).ok()?.flatten() {
            let Some(pid) = e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
            let times = self.seen.get(&pid).copied().unwrap_or(0);
            now.insert(pid, (times + 1).min(2));
            if times >= 2 || found.is_some() || read(&format!("/proc/{pid}/comm")).is_none_or(|c| c.trim() != "reaper") {
                continue;
            }
            let name = fs::read(at(&format!("/proc/{pid}/cmdline"))).ok().and_then(|c| steam_game(&c));
            if let (Some(name), Some(born)) = (name, born(pid)) {
                let prefix = fs::read(at(&format!("/proc/{pid}/cmdline"))).ok().and_then(|c| prefix(&c));
                found = Some(Game { pid, born, name, prefix });
            }
        }
        self.seen = now;
        found
    }
}

fn runs(g: &Game) -> bool {
    born(g.pid).as_ref() == Some(&g.born)
}

// ---------------------------------------------------------------- settings that are files, with their old value kept

const RUN: &str = "/run/floppaos-gamemode";

/// The old values, one "path<tab>value" per line, written before anything is changed.
fn kept() -> Vec<(String, String)> {
    let t = read(&format!("{RUN}/restore")).unwrap_or_default();
    t.lines().filter_map(|l| l.split_once('\t')).map(|(p, v)| (p.into(), v.into())).collect()
}

fn change(path: &str, value: &str, old: &str) -> bool {
    let line = format!("{path}\t{old}\n");
    let keep = fs::OpenOptions::new().create(true).append(true).open(at(&format!("{RUN}/restore")));
    if keep.and_then(|mut f| f.write_all(line.as_bytes())).is_err() {
        return false; // never change what can't be put back
    }
    match fs::write(at(path), value) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("{path}: {e}");
            false
        }
    }
}

fn restore() {
    restore_nvidia();
    // backwards, so the oldest value wins should a path be in there twice
    for (path, old) in kept().into_iter().rev() {
        if at(&path).exists()
            && let Err(e) = fs::write(at(&path), if old.is_empty() { "\n" } else { &old }) // an empty value has to be written too
        {
            eprintln!("{path}: {e}");
        }
    }
    let _ = fs::remove_file(at(&format!("{RUN}/restore")));
    let steam = format!("{RUN}/steam");
    if let Some(group) = read(&steam) {
        steam_steps(group.trim(), LESS, 0);
        let _ = fs::remove_file(at(&steam));
    }
}

/// The network part of Game Mode (gamenet.rs)
const NET: &str = "/usr/lib/floppaos/gamenet";
const SPLIT_LOCK: &str = "/proc/sys/kernel/split_lock_mitigate";

/// Can this processor notice split locks at all? If not, the kernel never slows anything down.
fn notices_split_locks() -> bool {
    read("/proc/cpuinfo").is_some_and(|c| {
        c.lines().find(|l| l.starts_with("flags")).is_some_and(|f| f.split_whitespace().any(|w| w == "bus_lock_detect" || w == "split_lock_detect"))
    })
}

fn split_lock() -> bool {
    notices_split_locks() && read(SPLIT_LOCK).is_some_and(|v| v.trim() == "0" || change(SPLIT_LOCK, "0", v.trim()))
}

fn x3d() -> bool {
    let dir = "/sys/bus/platform/drivers/amd_x3d_vcache";
    let Ok(all) = fs::read_dir(at(dir)) else { return false };
    let mut any = false;
    for e in all.flatten() {
        let path = format!("{dir}/{}/amd_x3d_mode", e.file_name().to_string_lossy());
        if let Some(old) = read(&path) {
            any |= old.trim() == "cache" || change(&path, "cache", old.trim());
        }
    }
    any
}

// ---------------------------------------------------------------- video memory

const CG: &str = "/sys/fs/cgroup";

/// The cards' own memory: (name in the kernel, bytes)
fn cards() -> Vec<(String, u64)> {
    let t = read(&format!("{CG}/dmem.capacity")).unwrap_or_default();
    t.lines().filter_map(|l| l.rsplit_once(' ')).filter(|(n, _)| n.contains("vram")).filter_map(|(n, b)| Some((n.into(), b.parse().ok()?))).collect()
}

/// A group and all groups above it (not the top one): /a/b/c -> /a, /a/b, /a/b/c
fn chain(group: &str) -> Vec<String> {
    let mut out = vec![];
    let mut p = String::new();
    for part in group.split('/').filter(|p| !p.is_empty() && *p != "..") {
        p = format!("{p}/{part}");
        out.push(p.clone());
    }
    out
}

/// Memory is only counted for programs that start after the counting was switched on. So this happens as soon as someone
/// signs in, not when the game starts.
fn count_memory() {
    if cards().is_empty() {
        return;
    }
    let on = |group: &str| {
        let f = format!("{CG}{group}/cgroup.subtree_control");
        if read(&f).is_some_and(|c| !c.split_whitespace().any(|w| w == "dmem")) {
            let _ = fs::write(at(&f), "+dmem");
        }
    };
    on("");
    on("/user.slice");
    for e in fs::read_dir(at(&format!("{CG}/user.slice"))).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if let Some(uid) = n.strip_prefix("user-").and_then(|n| n.strip_suffix(".slice")) {
            for g in [String::new(), format!("/user@{uid}.service"), format!("/user@{uid}.service/app.slice")] {
                on(&format!("/user.slice/{n}{g}"));
            }
        }
    }
}

/// The game (with Steam) gets three times the processor time of any other single program when all cores are busy. The desktop
/// and sound are in another group above and keep theirs.
fn processor_first(g: &Game) -> bool {
    let Some(group) = read(&format!("/proc/{}/cgroup", g.pid)).and_then(|c| c.lines().find_map(|l| l.strip_prefix("0::").map(String::from))) else {
        return false;
    };
    // only a group of its own, inside the one for programs: never the whole session
    if !group.contains("/app.slice/") {
        return false;
    }
    let file = format!("{CG}{group}/cpu.weight");
    // systemd only hands out shares where something asked for them: ask for the programs, when their group has one itself
    if let (false, Some((above, _))) = (at(&file).exists(), group.rsplit_once('/'))
        && at(&format!("{CG}{above}/cpu.weight")).exists()
    {
        let _ = fs::write(at(&format!("{CG}{above}/cgroup.subtree_control")), "+cpu");
    }
    match read(&file) {
        Some(old) if old.trim() == "100" => change(&file, "300", "100"),
        _ => false, // not there, or somebody chose it
    }
}

/// Apps that must not wait: voice, the stream and what belongs to it, music. By the name of their program
const LIVE: [&str; 21] = [
    "discord", "vesktop", "webcord", "ts3client", "teamspeak", "mumble", "obs", "floppa-studio", "floppa-streamchat", "floppa-stream", "finals-data",
    "floppaos-finals", "easyeffects", "spotify", "vlc", "mpv", "strawberry", "elisa", "floppa-media", "gamescope", "steam",
];
fn is_live(name: &str) -> bool {
    let n = name.trim().rsplit('/').next().unwrap_or("").to_lowercase();
    LIVE.iter().any(|w| n == *w || (w.len() > 4 && n.starts_with(w)))
}

/// Every process of a group and of the groups in it: the browser, Discord and Claude have some inside theirs (app-limits.rs)
fn members(group: &str) -> Vec<String> {
    let mut out: Vec<String> = read(&format!("{CG}{group}/cgroup.procs")).unwrap_or_default().lines().map(String::from).collect();
    for e in fs::read_dir(at(&format!("{CG}{group}"))).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
        out.extend(members(&format!("{group}/{}", e.file_name().to_string_lossy())));
    }
    out
}
/// An app that was a live one stays one for this game: its processes are not looked at again
fn stays_live(group: &str, live: &mut std::collections::HashSet<String>) -> bool {
    live.contains(group) || live_group(group) && live.insert(group.into())
}
fn live_group(group: &str) -> bool {
    members(group).iter().any(|p| {
        let exe = fs::read_link(at(&format!("/proc/{p}/exe"))).map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
        is_live(&read(&format!("/proc/{p}/comm")).unwrap_or_default()) || is_live(&exe)
    })
}

/// When the memory runs full, Linux ends one program: the biggest, so the game. Tabs of a browser and the like say about themselves
/// that they can go first (oom_score_adj 200 to 300), but that is too little against a game. During one it is 900, so they do go first.
/// And before it comes to that, the other apps' memory that was not used for long is packed away.
/// looked: how often each process was looked at. A new one says a moment after its start what it is, so twice is enough
/// back: apps that step back already, so they are not live ones. Without news every third look is enough, as long as there is memory
fn room_for_the_game(g: &Game, round: u32, looked: &mut HashMap<String, u8>, back: &std::collections::HashSet<String>, live: &mut std::collections::HashSet<String>) {
    let own = read(&format!("/proc/{}/cgroup", g.pid)).and_then(|c| c.lines().find_map(|l| l.strip_prefix("0::").map(String::from)));
    let Some((above, own)) = own.as_deref().and_then(|c| c.rsplit_once('/')).filter(|(a, _)| a.ends_with("/app.slice")) else { return };
    let meminfo = read("/proc/meminfo").unwrap_or_default();
    let kb = |what: &str| meminfo.lines().find_map(|l| l.strip_prefix(what)?.trim_start_matches(':').split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0);
    let low = kb("MemAvailable") < kb("MemTotal") / 10;
    if !low && round % 3 != 0 { return }
    for e in fs::read_dir(at(&format!("{CG}{above}"))).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
        let name = e.file_name().to_string_lossy().into_owned();
        let group = format!("{above}/{name}");
        if name == own || !back.contains(&group) && stays_live(&group, live) {
            continue;
        }
        for p in members(&group) {
            let f = format!("/proc/{p}/oom_score_adj");
            if looked.get(&p).is_some_and(|n| *n > 1) { continue }
            *looked.entry(p).or_default() += 1;
            if let Some(old) = read(&f).and_then(|t| t.trim().parse::<i32>().ok()).filter(|n| (100..900).contains(n)) {
                change(&f, "900", &old.to_string());
            }
        }
        if low && kb("SwapFree") > 400_000 {
            // less than asked for is an error for the kernel, not for us
            let _ = fs::write(at(&format!("{CG}{group}/memory.reclaim")), "128M");
        }
    }
}

/// All other open apps step back: the kernel gives them only the processor time that the game leaves (cpu.idle, a class of its
/// own below everybody else). They go on working, a video on the second screen too, but the game never waits for them.
/// Called again and again, for apps that are opened during the game. Returns how many step back.
fn others_step_back(g: &Game, already: &mut std::collections::HashSet<String>, live: &mut std::collections::HashSet<String>) -> usize {
    let own = read(&format!("/proc/{}/cgroup", g.pid)).and_then(|c| c.lines().find_map(|l| l.strip_prefix("0::").map(String::from)));
    let Some((above, own)) = own.as_deref().and_then(|c| c.rsplit_once('/')).filter(|(a, _)| a.ends_with("/app.slice")) else { return 0 };
    let mut groups: Vec<String> = fs::read_dir(at(&format!("{CG}{above}"))).into_iter().flatten().flatten().filter(|e| e.path().join("cpu.idle").exists())
        .map(|e| format!("{above}/{}", e.file_name().to_string_lossy())).filter(|p| !p.ends_with(&format!("/{own}"))).collect();
    // the desktop's own background work: the search for files and the like
    if let Some((user, _)) = above.rsplit_once('/') {
        groups.push(format!("{user}/background.slice"));
    }
    groups.retain(|p| !already.contains(p) && !live.contains(p));
    for group in groups {
        let file = format!("{CG}{group}/cpu.idle");
        // somebody who gave it a share of its own wanted that
        let usual = read(&format!("{CG}{group}/cpu.weight")).is_some_and(|w| w.trim() == "100") && read(&file).is_some_and(|i| i.trim() == "0");
        if usual && !stays_live(&group, live) && change(&file, "1", "0") {
            already.insert(group);
        }
    }
    already.len()
}

// ---------------------------------------------------------------- what was measured to be better on this PC

/// One word in each line, written by fps-test.rs and only when it was better in a real game on this PC
const EXTRA: &str = "/etc/floppaos/gamemode-extra";
const TEST: &str = "floppaos-fps-test.service";
fn extras() -> Vec<String> { read(EXTRA).unwrap_or_default().lines().map(str::trim).filter(|l| ["cores", "awake"].contains(l)).map(String::from).collect() }

/// The last two real cores with all their threads, where the other apps go. None with fewer than six cores
fn two_cores() -> Option<String> {
    let mut all: Vec<Vec<u32>> = (0..512).filter_map(|n| read(&format!("/sys/devices/system/cpu/cpu{n}/topology/thread_siblings_list"))).map(|t| {
        t.trim().split(',').filter_map(|p| { let (a, b) = p.split_once('-').unwrap_or((p, p)); Some(a.parse::<u32>().ok()?..=b.parse().ok()?) }).flatten().collect()
    }).collect();
    all.sort();
    all.dedup();
    (all.len() >= 6).then(|| all[all.len() - 2..].concat().iter().map(u32::to_string).collect::<Vec<_>>().join(","))
}

#[derive(Default)]
struct Extra { awake: Option<fs::File>, cores: std::collections::HashSet<String> }
impl Extra {
    /// Looked at every round: the test switches these on and off while a game runs. back: the groups of the apps that step back
    fn look(&mut self, back: &std::collections::HashSet<String>) {
        let want = extras();
        let on = |k: &str| want.iter().any(|w| w == k);
        if !on("awake") { self.awake = None } else if self.awake.is_none() {
            // no sleep from which a core needs longer than 50 millionths of a second to wake. The kernel forgets it when the file is closed
            self.awake = fs::OpenOptions::new().write(true).open(at("/dev/cpu_dma_latency")).ok().and_then(|mut f| f.write_all(&50i32.to_ne_bytes()).ok().map(|()| f));
        }
        if !on("cores") {
            for g in self.cores.drain() { let _ = fs::write(at(&format!("{CG}{g}/cpuset.cpus")), "\n"); }
            return;
        }
        let new: Vec<&String> = back.iter().filter(|g| !self.cores.contains(*g)).collect();
        if new.is_empty() { return }
        let Some(two) = two_cores() else { return };
        let new: Vec<String> = new.into_iter().cloned().collect();
        for g in new {
            // handed down from the top before a group has the file
            let mut here = CG.to_string();
            for part in g.split('/').filter(|p| !p.is_empty()) { let _ = fs::write(at(&format!("{here}/cgroup.subtree_control")), "+cpuset"); here = format!("{here}/{part}"); }
            let file = format!("{CG}{g}/cpuset.cpus");
            // one with cores of its own: somebody wanted that
            if read(&file).is_some_and(|t| t.trim().is_empty()) { change(&file, &two, ""); }
            self.cores.insert(g);
        }
    }
}

/// The services of the system are one group next to everything the user started, with the same share: one that is busy (a package being
/// built, a crash being packed, a container) could take half of the processor. During a game they get a tenth of the game's share
/// when all cores are busy. Not only what is left: the network and Bluetooth are in there too
fn system_waits() -> bool {
    let file = format!("{CG}/system.slice/cpu.weight");
    read(&file).is_some_and(|w| w.trim() == "100") && change(&file, "10", "100")
}

/// Floppa Studio or OBS is open: maybe live, so nothing big starts by itself either
fn streaming_app_open() -> bool {
    fs::read_dir(at("/proc")).into_iter().flatten().flatten().any(|e| {
        e.file_name().as_encoded_bytes()[0].is_ascii_digit() && fs::read_to_string(e.path().join("comm")).is_ok_and(|c| ["obs", "floppa-studio"].contains(&c.trim()))
    })
}

/// Steam's windows are web pages (steamwebhelper) and live in the same group as the game, so nothing above reaches them: a busy one takes
/// as much processor time as a part of the game does. With this they get about a tenth of that when all cores are busy.
const LESS: i32 = 10;
const STEAMS: [&str; 2] = ["steamwebhelper", "fossilize_repla"]; // the kernel keeps 15 letters

/// Every thread of Steam's windows in this group that is at "from" goes to "to". Somebody else's choice stays. Returns how many changed.
fn steam_steps(group: &str, from: i32, to: i32) -> usize {
    let mut changed = 0;
    for pid in read(&format!("{CG}{group}/cgroup.procs")).unwrap_or_default().lines() {
        if read(&format!("/proc/{pid}/comm")).is_some_and(|c| STEAMS.contains(&c.trim())) {
            changed += nice_all(pid, from, to);
        }
    }
    changed
}

/// Linux keeps this for every thread, not for the whole program
fn nice_all(pid: &str, from: i32, to: i32) -> usize {
    let mut changed = 0;
    for t in fs::read_dir(at(&format!("/proc/{pid}/task"))).into_iter().flatten().flatten() {
        let Some(id) = t.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        let now = fs::read_to_string(t.path().join("stat")).ok().and_then(|s| s[s.rfind(')')? + 1..].split_whitespace().nth(16)?.parse::<i32>().ok());
        if now == Some(from) && unsafe { setpriority(0, id, to) } == 0 {
            changed += 1;
        }
    }
    changed
}

fn steam_steps_back(g: &Game) -> usize {
    let Some(group) = read(&format!("/proc/{}/cgroup", g.pid)).and_then(|c| c.lines().find_map(|l| l.strip_prefix("0::").map(String::from))) else { return 0 };
    // written first: what can't be put back is not changed
    if fs::write(at(&format!("{RUN}/steam")), &group).is_err() { 0 } else { steam_steps(&group, 0, LESS) }
}

/// Linux tidies up its memory in the background, which can hold a game up for a moment. Not during a game (as SteamOS does it).
/// With enough memory games also get big pages, which are found faster than many small ones.
fn calm_memory() -> bool {
    let to = |path: &str, value: &str| read(path).is_some_and(|old| old.trim() == value || change(path, value, old.trim()));
    let mut ok = to("/proc/sys/vm/compaction_proactiveness", "0");
    ok &= to("/proc/sys/vm/watermark_boost_factor", "0");
    to("/proc/sys/kernel/nmi_watchdog", "0"); // a guard for servers, it wakes every core
    let gb = read("/proc/meminfo").and_then(|t| t.split_whitespace().nth(1)?.parse::<u64>().ok()).unwrap_or(0) >> 20;
    let huge = "/sys/kernel/mm/transparent_hugepage/enabled";
    // "always [madvise] never": the word in brackets is the current one
    // they cost memory too: with 16 GB that was what made a game fail in the end
    if gb >= 23
        && let Some(now) = read(huge).and_then(|t| Some(t.split_once('[')?.1.split_once(']')?.0.to_string()))
        && now == "madvise"
    {
        ok &= change(huge, "always", &now);
    }
    ok
}

/// How much of the card's memory other programs may not push the game out of. Not all of it: up to 0.6.45 it was, and on a full card KWin
/// then got no memory for a new picture of the desktop ("Failed to allocate a graphics buffer for a swapchain", a screenshot during
/// THE FINALS, 2026-12-29). An eighth stays free for that, at least 512 MB and at most 1.5 GB. The game may still use it
fn for_the_game(bytes: u64) -> u64 {
    bytes.saturating_sub((bytes / 8).clamp(512 << 20, 1536 << 20))
}

/// A full card is normal for a game: it keeps there whatever it may need. It is worth a word only when another app holds much of it, because
/// that is something one can close. Said once for each game, after the card was full for a while
#[derive(Default)]
struct FullCard { looks: u32, said: bool }
impl FullCard {
    /// (all, used) of the biggest card in bytes. None: the driver doesn't say it in /sys (NVIDIA)
    fn card() -> Option<(u64, u64)> {
        let n = |d: &std::path::Path, f: &str| fs::read_to_string(d.join(f)).ok()?.trim().parse::<u64>().ok();
        fs::read_dir(at("/sys/class/drm")).ok()?.flatten().map(|e| e.path().join("device")).filter_map(|d| Some((n(&d, "mem_info_vram_total")?, n(&d, "mem_info_vram_used")?))).max()
    }
    fn look(&mut self, game: &str) {
        let full = !self.said && Self::card().is_some_and(|(all, used)| all >= 2 << 30 && all.saturating_sub(used) < 300 << 20);
        self.looks = if full { self.looks + 1 } else { 0 };
        if self.looks < 5 { return }
        self.looks = 0;
        let Some((app, bytes)) = ask_usage(b"v").and_then(|t| other_app(&t, game)) else { return };
        self.said = true;
        println!("the card is full, {app} holds {} MB", bytes >> 20);
        note("The graphics card's memory is full", &format!("{app} uses {:.1} GB of it. Close it if the game stutters.", bytes as f64 / 1073741824.0));
    }
}
/// What usage.rs says: the letter is the question
fn ask_usage(what: &[u8]) -> Option<String> {
    let mut s = UnixStream::connect(at("/run/floppaos-usage.sock")).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(4))).ok()?;
    s.write_all(what).ok()?;
    let mut t = String::new();
    s.read_to_string(&mut t).ok()?;
    Some(t)
}
/// The list of one letter: {"gpu":[["THE FINALS",88.0],["Desktop",3.1]]} -> the pairs
fn pairs(t: &str, key: &str) -> Vec<(String, f64)> {
    let mut out = vec![];
    let Some((_, mut rest)) = t.split_once(&format!("\"{key}\":[")) else { return out };
    while let Some(r) = rest.strip_prefix('[').or_else(|| rest.strip_prefix(",[")) {
        let Some((name, (number, more))) = r.strip_prefix('"').and_then(|r| r.split_once("\",")).and_then(|(n, a)| Some((n, a.split_once(']')?))) else { break };
        let Ok(n) = number.trim().parse() else { break };
        out.push((name.replace("\\\"", "\"").replace("\\\\", "\\"), n));
        rest = more;
    }
    out
}

/// What the other programs take from the graphics card during the game, on average: a full card gives it to them instead of the game.
/// Looked at twice a minute, and only while the game really plays
#[derive(Default)]
struct Others { looks: u32, sums: HashMap<String, f64> }
impl Others {
    fn add(&mut self, answer: &str, game: &str) {
        let all = pairs(answer, "gpu");
        // without the game in it the card was not counted for each program, or the game was not there yet
        if !all.iter().any(|(n, _)| n == game) { return }
        self.looks += 1;
        for (n, x) in all.into_iter().filter(|(n, _)| n != game && !n.is_empty()) { *self.sums.entry(n).or_default() += x }
    }
    fn look(&mut self, load: &Load, game: &str) {
        if load.busy_now >= 60 && let Some(t) = ask_usage(b"g") { self.add(&t, game) }
    }
    /// The three that took the most, from half a percent on
    fn text(&self) -> String {
        if self.looks < 3 { return "null".into() }
        let mut all: Vec<(&String, f64)> = self.sums.iter().map(|(n, x)| (n, x / f64::from(self.looks))).filter(|x| x.1 >= 0.5).collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        format!("[{}]", all.iter().take(3).map(|(n, x)| format!("[{},{x:.1}]", quoted(n))).collect::<Vec<_>>().join(","))
    }
}

/// The app, not the game and not the desktop itself, that holds the most: from {"vram":[["THE FINALS",9.1e9],["Discord",8e8]]}. Less than 600 MB is not worth a word
fn other_app(t: &str, game: &str) -> Option<(String, u64)> {
    let (name, bytes) = pairs(t, "vram").into_iter().find(|(n, _)| n != game && !["Desktop", "Steam"].contains(&n.as_str()))?;
    (bytes as u64 >= 600 << 20).then_some((name, bytes as u64))
}
/// A message on the desktop. This service may not become another user, so systemd watches this file and starts a small unit that shows it
/// (floppaos-note.path)
fn note(title: &str, text: &str) { if let Err(e) = fs::write(at(&format!("{RUN}/note")), format!("{title}\n{text}\n")) { eprintln!("note: {e}") } }
fn show_note() {
    use std::os::unix::fs::MetadataExt;
    let t = read(&format!("{RUN}/note")).unwrap_or_default();
    let Some((title, text)) = t.trim().split_once('\n') else { return };
    for bus in fs::read_dir("/run/user").into_iter().flatten().flatten().map(|e| e.path().join("bus")) {
        let Some(id) = fs::metadata(&bus).ok().map(|m| m.uid()).filter(|id| *id >= 1000) else { continue };
        let _ = std::process::Command::new("setpriv").args(["--reuid", &id.to_string(), "--regid", &id.to_string(), "--clear-groups", "--", "notify-send", "-a", "FloppaOS", "-i", "floppaos", title, text])
            .env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}", bus.display())).status();
    }
}

fn protect_memory(g: &Game) -> bool {
    let Some(group) = read(&format!("/proc/{}/cgroup", g.pid)).and_then(|c| c.lines().find_map(|l| l.strip_prefix("0::").map(String::from))) else {
        return false;
    };
    let groups = chain(&group);
    // the last one is the game's own (with Steam in it). One without a file means: not counted, so no protection either.
    let files: Vec<String> = groups.iter().map(|g| format!("{CG}{g}/dmem.low")).collect();
    // Steam may sit deeper than usual (started by another program): count there too
    for (g, f) in std::iter::once("").chain(groups.iter().map(String::as_str)).zip(&files) {
        if !at(f).exists()
            && let Err(e) = fs::write(at(&format!("{CG}{g}/cgroup.subtree_control")), "+dmem")
        {
            eprintln!("video memory: {CG}{g}: {e}");
        }
    }
    if let Some(f) = files.iter().find(|f| !at(f).exists()) {
        eprintln!("video memory: no {f}");
        return false;
    }
    if files.is_empty() {
        return false;
    }
    let mut ok = false;
    for (card, bytes) in cards() {
        let bytes = for_the_game(bytes);
        let done = files.iter().all(|f| {
            let old = read(f).and_then(|t| t.lines().find_map(|l| l.strip_prefix(&format!("{card} ")).map(String::from))).unwrap_or("0".into());
            change(f, &format!("{card} {bytes}"), &format!("{card} {old}"))
        });
        ok |= done;
    }
    ok
}

// ---------------------------------------------------------------- the power profile: the few bytes of D-Bus it takes

struct Bus(UnixStream);

fn pad(b: &mut Vec<u8>, to: usize) {
    while b.len() % to != 0 {
        b.push(0);
    }
}
fn text(b: &mut Vec<u8>, s: &str) {
    pad(b, 4);
    b.extend((s.len() as u32).to_le_bytes());
    b.extend(s.as_bytes());
    b.push(0);
}

/// One method call with only strings as arguments.
fn message(serial: u32, dest: &str, path: &str, iface: &str, member: &str, args: &[&str]) -> Vec<u8> {
    let mut body = vec![];
    args.iter().for_each(|a| text(&mut body, a));
    let mut fields = vec![];
    for (code, kind, value) in [(1u8, b'o', path), (2, b's', iface), (3, b's', member), (6, b's', dest)] {
        pad(&mut fields, 8);
        fields.extend([code, 1, kind, 0]);
        text(&mut fields, value);
    }
    if !args.is_empty() {
        pad(&mut fields, 8);
        fields.extend([8, 1, b'g', 0, args.len() as u8]);
        fields.extend(std::iter::repeat_n(b's', args.len()));
        fields.push(0);
    }
    let mut m = vec![b'l', 1, 0, 1];
    m.extend((body.len() as u32).to_le_bytes());
    m.extend(serial.to_le_bytes());
    m.extend((fields.len() as u32).to_le_bytes());
    m.extend(fields);
    pad(&mut m, 8);
    m.extend(body);
    m
}

impl Bus {
    fn open() -> Res<Bus> {
        let path = std::env::var("FLOPPAOS_GAMEMODE_BUS").unwrap_or("/run/dbus/system_bus_socket".into());
        let mut s = UnixStream::connect(path)?;
        s.set_read_timeout(Some(Duration::from_secs(5)))?;
        s.set_write_timeout(Some(Duration::from_secs(5)))?;
        // the bus asks the kernel who we are, an empty name means "take that"
        s.write_all(b"\0AUTH EXTERNAL\r\nDATA\r\nBEGIN\r\n")?;
        let (mut line, mut b) = (String::new(), [0u8; 1]);
        while !line.ends_with("\r\n") || !line.contains("OK ") {
            s.read_exact(&mut b)?;
            line.push(b[0] as char);
            if line.contains("REJECTED") || line.len() > 500 {
                return Err("the system bus refused us".into());
            }
        }
        let mut bus = Bus(s);
        bus.call(1, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "Hello", &[])?;
        Ok(bus)
    }
    /// Sends and waits for the answer. Its contents don't matter here, only whether it is an error.
    fn call(&mut self, serial: u32, dest: &str, path: &str, iface: &str, member: &str, args: &[&str]) -> Res<()> {
        self.0.write_all(&message(serial, dest, path, iface, member, args))?;
        for _ in 0..50 {
            let mut h = [0u8; 16];
            self.0.read_exact(&mut h)?;
            let n = |i: usize| {
                let b = [h[i], h[i + 1], h[i + 2], h[i + 3]];
                (if h[0] == b'l' { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) }) as usize
            };
            let (body, fields) = (n(4), n(12));
            if body + fields > 1 << 20 {
                return Err("an answer that makes no sense".into());
            }
            let mut rest = vec![0u8; fields.div_ceil(8) * 8 + body];
            self.0.read_exact(&mut rest)?;
            match h[1] {
                2 => return Ok(()),
                3 => {
                    let words: String = rest.iter().map(|b| if (32..127).contains(b) { *b as char } else { ' ' }).collect();
                    return Err(words.split_whitespace().collect::<Vec<_>>().join(" ").into());
                }
                _ => {} // a signal
            }
        }
        Err("no answer".into())
    }
}

/// Holds "performance" for as long as the connection lives.
fn power(game: &str) -> Option<Bus> {
    let name = "org.freedesktop.UPower.PowerProfiles";
    let path = "/org/freedesktop/UPower/PowerProfiles";
    let r = Bus::open().and_then(|mut b| b.call(2, name, path, name, "HoldProfile", &["performance", game, "floppaos-gamemode"]).map(|_| b));
    r.map_err(|e| eprintln!("power profile: {e}")).ok()
}

// ---------------------------------------------------------------- the RAM's speed, for the page's speed check

/// The modules in the mainboard's own list (SMBIOS, type 17): (kind, MT/s it can do, MT/s it runs at). Only root may read it.
fn ram(table: &[u8]) -> Vec<(&'static str, u16, u16)> {
    let mut out = vec![];
    let mut t = table;
    while t.len() >= 4 && (t[1] as usize) >= 4 && t.len() >= t[1] as usize {
        let (kind, len) = (t[0], t[1] as usize);
        let word = |i: usize| if i + 2 <= len { u16::from_le_bytes([t[i], t[i + 1]]) } else { 0 };
        if kind == 17 && word(0x0c) != 0 && len > 0x12 {
            let name = match t[0x12] {
                0x1a => "DDR4",
                0x1e => "LPDDR4",
                0x22 => "DDR5",
                0x23 => "LPDDR5",
                _ => "",
            };
            out.push((name, word(0x15), word(0x20)));
        }
        if kind == 127 {
            break;
        }
        // behind each entry: its texts, ended by two zero bytes
        let Some(end) = t[len..].windows(2).position(|w| w == [0, 0]) else { break };
        t = &t[len + end + 2..];
    }
    out
}

fn ram_text() -> String {
    let all = ram(&fs::read(at("/sys/firmware/dmi/tables/DMI")).unwrap_or_default());
    let each: Vec<String> = all.iter().map(|(k, can, now)| format!("[\"{k}\",{can},{now}]")).collect();
    format!("[{}]", each.join(","))
}

// ---------------------------------------------------------------- tuning of AMD graphics cards, off unless switched on
//
// "power" (on the page: Full speed): the power limit goes to the highest value the card itself allows, 50 mV less voltage
// leaves more of that for speed, and the clock may go 200 MHz higher (what owners of these cards report as running). It does
// not search for a card's limit: that differs from game to game. From there the user goes up or down, one step at a time.
// It never gets weaker by itself (up to 0.6.11 it did, after a crash): a crash is only written down, and the page shows it.
// Everything is only set while a game runs, and the card forgets it at every restart. So a bad value can't keep a PC from
// starting. The kernel only allows any of it with the "overdrive" bit of amdgpu.ppfeaturemask, which needs a restart.

const TUNE: &str = "/etc/floppaos/gpu-tuning";
const MODPROBE: &str = "/etc/modprobe.d/floppaos-amdgpu.conf";
const MASK: &str = "/sys/module/amdgpu/parameters/ppfeaturemask";
/// The user's level, 1 to 5. Until 0.6.25 it was a number of steps ("level", 0 to 12), which means something else: it no longer
/// counts, so everybody starts in the middle.
const LEVEL: &str = "/var/lib/floppaos-gamemode/stage";
/// The level at the last crash that has to do with the card
const CRASHED: &str = "/var/lib/floppaos-gamemode/stage-crashed";
/// What older versions left
const OLD: [&str; 4] = ["level", "tuning", "crashed-at", "tuning-running"];
const MEMORY: &str = "/etc/floppaos/gpu-memory";
const RUNNING: &str = "/var/lib/floppaos-gamemode/stage-running";
const OVERDRIVE: u32 = 0x4000;
/// Ultra efficient, Efficient, Recommended, Overclocked, Maximum
const MIDDLE: i32 = 3;
const HIGHEST: i32 = 5;
/// One level: millivolts less, MHz more at the top, and percent of the normal power (0: all the card allows)
type Level = (i32, i32, u64);
/// RX 9000. Less voltage is what brings the speed: within the same power the card then clocks higher by itself. The MHz only move the
/// end of its range, where it is in light scenes; an RX 9060 XT is at 3.4 GHz there already. Both together, 70 mV and 280 MHz, crashed
/// on the first card although it was cool. Average cards of this series run with 40 to 60 mV less, some games only take 50, so that
/// is the end, and the middle stays well away from it and leaves the MHz alone.
const RX_9000: [Level; 5] = [(30, -200, 75), (30, 0, 90), (30, 0, 0), (40, 50, 0), (50, 100, 0)];
/// NVIDIA has no voltage to set: a higher clock at the same voltage is the same thing. RTX 20 to 40 take 100 to 200 MHz,
/// RTX 50 about 200; games crash earlier than benchmarks.
const RTX: [Level; 5] = [(0, 50, 75), (0, 50, 90), (0, 50, 0), (0, 100, 0), (0, 150, 0)];
const RTX_50: [Level; 5] = [(0, 100, 75), (0, 100, 90), (0, 100, 0), (0, 150, 0), (0, 200, 0)];
/// In the driver's own counting. GDDR6 moves 16 bits per count: 50 are 0.8 Gbit/s more, on a card with 20 about 4 %.
const MEMORY_MHZ: i32 = 50;
/// The temperature people see (the chip's edge) stays under 90 degrees, and the hottest spot, which is always a good deal
/// warmer and made for about 110, under 100: from HOT on it gets less power, under COOL more again. Never less than normal.
const SPOT_MORE: u64 = 10;
/// The fan goes up well before that, at once and as far as the heat asks for, and comes down slowly. Only then the power goes down.
const FAN_FROM: u64 = 60;
const FAN_FULL: u64 = 84;
const FAN_MOST: u64 = 90;
const HOT: u64 = 87;
const COOL: u64 = 85;

fn mode() -> String {
    read(TUNE).map(|t| t.trim().to_string()).filter(|m| m != "off").map(|_| "power".into()).unwrap_or("off".into())
}

fn mask() -> Option<u32> {
    let t = read(MASK)?;
    let t = t.trim();
    match t.strip_prefix("0x") {
        Some(h) => u32::from_str_radix(h, 16).ok(),
        None => t.parse::<i64>().ok().map(|n| n as u32),
    }
}

fn level() -> i32 {
    read(LEVEL).and_then(|t| t.trim().parse().ok()).unwrap_or(MIDDLE).clamp(1, highest())
}

fn crashed_at() -> i32 {
    read(CRASHED).and_then(|t| t.trim().parse().ok()).unwrap_or(0)
}

/// On the drive at once: this has to survive the very crash it is about.
fn store(path: &str, text: &str) {
    let go = || -> std::io::Result<()> {
        let mut f = fs::File::create(at(path))?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        at(path).parent().map_or(Ok(()), |d| fs::File::open(d)?.sync_all())
    };
    if let Err(e) = go() {
        eprintln!("{path}: {e}");
    }
}

/// The five levels on this card. What it can't change is 0: RX 7000 only take less voltage, older ones only another power limit.
fn levels() -> [Level; 5] {
    static KNOWN: std::sync::OnceLock<[Level; 5]> = std::sync::OnceLock::new();
    if let Some(k) = KNOWN.get() {
        return *k;
    }
    if at("/sys/module/nvidia").exists() {
        let name = maker().1;
        let is = if name.contains("RTX 50") { RTX_50 } else { RTX };
        return if name.is_empty() { is } else { *KNOWN.get_or_init(|| is) };
    }
    let dir = fs::read_dir(at("/sys/class/drm")).into_iter().flatten().flatten().map(|e| e.path().join("device"));
    // the card with the most memory, as everywhere here
    let best = dir.filter_map(|d| Some((fs::read_to_string(d.join("mem_info_vram_total")).ok()?.trim().parse::<u64>().ok()?, d))).max();
    let table = best.and_then(|(_, d)| fs::read_to_string(d.join("pp_od_clk_voltage")).ok()).filter(|t| t.contains("OD_RANGE"));
    // no table yet: it comes with the restart after switching it on
    let Some(t) = table else { return RX_9000 };
    let (volt, clock) = (i32::from(lowest_offset(&t).is_some()), i32::from(highest_clock(&t).is_some()));
    *KNOWN.get_or_init(|| RX_9000.map(|(mv, mhz, w)| (mv * volt, mhz * clock, w)))
}
/// A card that only has a power limit has nothing above the middle
fn highest() -> i32 {
    if levels()[HIGHEST as usize - 1] == levels()[MIDDLE as usize - 1] { MIDDLE } else { HIGHEST }
}
fn chosen() -> Level {
    levels()[level() as usize - 1]
}
/// The power limit of a level, all in the same unit. Never under what the card allows
fn power_of(percent: u64, normal: u64, least: u64, most: u64) -> u64 {
    if percent == 0 { most.max(normal) } else { (normal * percent / 100).max(least).min(normal) }
}

fn crashed(step: i32) {
    println!("tuning: a crash at level {step}");
    store(CRASHED, &format!("{step}\n"));
}

/// The PC went off or hung in the middle of a tuned game (a normal shutdown takes the note away).
fn after_a_crash() {
    for f in OLD {
        let _ = fs::remove_file(at(&format!("/var/lib/floppaos-gamemode/{f}")));
    }
    if let Some(step) = read(RUNNING).and_then(|t| t.trim().parse().ok()) {
        if step > 0 {
            crashed(step);
        }
        let _ = fs::remove_file(at(RUNNING));
    }
}

/// The driver saves a report when the card hung and had to be restarted.
fn card_hung() -> bool {
    fs::read_dir(at("/sys/class/devcoredump")).is_ok_and(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with("devcd")))
}

/// Games made with Unreal Engine write a report when they crash. Does one from this game (newer than its start) blame the
/// graphics card? A card with too little voltage often only loses the game, without the driver noticing anything.
fn blamed(g: &Game, since: std::time::SystemTime) -> bool {
    use std::io::Read as _;
    use std::os::unix::fs::OpenOptionsExt as _;
    let Some(prefix) = &g.prefix else { return false };
    let dirs = |p: PathBuf| fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).take(200);
    let local = at(&format!("{prefix}/pfx/drive_c/users/steamuser/AppData/Local"));
    dirs(local).flat_map(|d| dirs(d.join("Saved/Crashes"))).any(|d| {
        let mut text = Vec::new();
        // the player's own folder, read as root: no links, nothing that isn't a normal file, not more than 1 MB
        let f = fs::OpenOptions::new().read(true).custom_flags(0o400000 | 0o4000).open(d.join("CrashContext.runtime-xml"));
        let Ok(f) = f else { return false };
        f.metadata().is_ok_and(|m| m.is_file() && m.modified().is_ok_and(|t| t >= since))
            && f.take(1 << 20).read_to_end(&mut text).is_ok()
            && card_in_report(&String::from_utf8_lossy(&text))
    })
}

fn card_in_report(t: &str) -> bool {
    ["<CrashType>GPUCrash", "DEVICE_REMOVED", "DEVICE_HUNG", "GPU Crash", "D3D device being lost"].iter().any(|w| t.contains(w))
}

/// What it does right now: (power limit in watts, millivolts less)
#[derive(Default, Clone, Copy)]
struct Tuned {
    watts: u64,
    less_mv: i32,
    more_mhz: i32,
    step: i32,
    memory_mhz: i32,
    normal_w: u64,
    most_w: u64,
    /// at the last look
    heat: u64,
    fan: u64,
    fan_normal: u64,
    fan_most: u64,
    clocks: bool,
}

/// The next power limit in watts. Never under the normal one (or the lower one of an efficient level): whatever this does, the card
/// must not get slower than was asked for.
/// "before" is the heat at the last look: a card that warms up fast is braked before it gets there.
fn steer(now: u64, normal: u64, most: u64, hottest: u64, before: u64) -> u64 {
    // a jump while it is still cool is just a game starting
    let soon = if hottest < COOL - 5 { hottest } else { hottest + 2 * hottest.saturating_sub(before) };
    if soon >= HOT {
        // the closer to 90, the harder
        now.saturating_sub(if soon >= HOT + 2 { 15 } else { 5 }).max(normal)
    } else if soon < COOL {
        (now + 3).min(most)
    } else {
        now
    }
}

/// The two temperatures as one number that has to stay under 90.
fn heat(hw: &str) -> Option<u64> {
    let t = |n: u8| num(&format!("{hw}/temp{n}_input")).map(|m| m / 1000);
    t(1).into_iter().chain(t(2).map(|s| s.saturating_sub(SPOT_MORE))).max()
}

/// A file of the driver's fan settings: (the value now, the highest one allowed)
/// "FAN_MINIMUM_PWM:\n20\nOD_RANGE:\nMINIMUM_PWM: 20 100"
fn fan_file(text: &str) -> Option<(u64, u64)> {
    let (now, range) = text.split_once("OD_RANGE")?;
    let ints = |t: &str| t.split(|c: char| !c.is_ascii_digit()).filter_map(|w| w.parse::<u64>().ok()).last();
    Some((ints(now)?, ints(range)?))
}

/// The slowest the fan may turn, in percent: 35 at FAN_FROM, the most at FAN_FULL.
fn steer_fan(now: u64, normal: u64, most: u64, heat: u64) -> u64 {
    let want = match heat {
        h if h >= FAN_FULL => most,
        h if h >= FAN_FROM => 35 + (most.max(35) - 35) * (h - FAN_FROM) / (FAN_FULL - FAN_FROM),
        _ => normal,
    };
    // up at once; down 2 per look, so it does not go up and down all the time
    (if want > now { want } else { want.max(now.saturating_sub(2)) }).clamp(normal, most.max(normal))
}

/// While the game runs: as much power as the heat allows, and the fan helps first.
fn mind_the_heat(load: &Load, t: &mut Tuned) -> bool {
    if let (Some(n), true) = (&load.nvidia, t.watts > 0) {
        // its fan has a good curve of its own; only the power has to follow the heat
        let h = n.ask(c"nvmlDeviceGetTemperature", Some(0));
        let want = if h == 0 { t.normal_w.min(t.most_w) } else { steer(t.watts, t.normal_w.min(t.most_w), t.most_w, h, if t.heat == 0 { h } else { t.heat }) };
        t.heat = h;
        if want == t.watts || !n.set_power(want * 1000) {
            return false;
        }
        t.watts = want;
        return true;
    }
    let (Some(temp), true) = (&load.gpu_temp, t.watts > 0) else { return false };
    let hw = temp.trim_end_matches("/temp1_input");
    let now = heat(hw);
    // a lowest speed would switch the card's own curve off
    if let (Some(h), true) = (now, t.fan_most > 0 && !own_curve("gpu")) {
        let want = steer_fan(t.fan, t.fan_normal, t.fan_most, h);
        if want != t.fan {
            let file = format!("{}/{FAN}", hw.split("/hwmon/").next().unwrap_or(hw));
            let ok = fs::write(at(&file), format!("{want}\n")).is_ok() && fs::write(at(&file), "c\n").is_ok();
            // a driver that does not take it: leave the fan alone from here on
            if !ok || read(&file).as_deref().and_then(fan_file).is_none_or(|f| f.0 != want) {
                let _ = fs::write(at(&file), "r\n");
                eprintln!("fan: the driver did not take {want} %");
                (t.fan, t.fan_most) = (t.fan_normal, 0);
            } else {
                t.fan = want;
            }
        }
    }
    let want = now.map_or(t.normal_w.min(t.most_w), |h| steer(t.watts, t.normal_w.min(t.most_w), t.most_w, h, if t.heat == 0 { h } else { t.heat }));
    t.heat = now.unwrap_or(0);
    if want == t.watts {
        return false;
    }
    if let Err(e) = fs::write(at(&format!("{hw}/power1_cap")), (want * 1_000_000).to_string()) {
        eprintln!("power limit: {e}");
        return false;
    }
    t.watts = want;
    true
}

const FAN: &str = "gpu_od/fan_ctrl/fan_minimum_pwm";

fn keep(path: &str, old: &str) -> bool {
    let f = fs::OpenOptions::new().create(true).append(true).open(at(&format!("{RUN}/restore")));
    f.and_then(|mut f| f.write_all(format!("{path}\t{old}\n").as_bytes())).is_ok()
}

/// "OD_RANGE: ... SCLK_OFFSET: -500Mhz 1000Mhz" -> 1000
fn highest_clock(table: &str) -> Option<i32> {
    let l = table.split("OD_RANGE").nth(1)?.lines().find(|l| l.trim_start().starts_with("SCLK_OFFSET"))?;
    l.split(':').nth(1)?.split_whitespace().nth(1)?.to_lowercase().trim_end_matches("mhz").parse().ok()
}

/// The clock offset the card has right now: the line below "OD_SCLK_OFFSET:"
fn clock_offset(table: &str) -> Option<i32> {
    let mut l = table.lines().skip_while(|l| !l.trim_start().starts_with("OD_SCLK_OFFSET")).skip(1);
    l.next()?.trim().to_lowercase().trim_end_matches("mhz").parse().ok()
}

/// The memory's highest clock and how far the driver lets it go: "OD_MCLK:\n0: 97Mhz\n1: 1259MHz", "OD_RANGE: ... MCLK: 97Mhz 1500Mhz"
fn memory_clock(table: &str) -> Option<(i32, i32)> {
    let mhz = |w: &str| w.to_lowercase().trim_end_matches("mhz").parse::<i32>().ok();
    let (now, range) = table.split_once("OD_RANGE")?;
    let now = now.lines().skip_while(|l| !l.trim_start().starts_with("OD_MCLK")).skip(1).find_map(|l| l.trim().strip_prefix("1:"))?;
    let most = range.lines().find_map(|l| l.trim_start().strip_prefix("MCLK:"))?;
    Some((mhz(now.trim())?, mhz(most.split_whitespace().last()?)?))
}

/// "OD_RANGE: ... VDDGFX_OFFSET: -200mv 0mv" -> -200
fn lowest_offset(table: &str) -> Option<i32> {
    let l = table.split("OD_RANGE").nth(1)?.lines().find(|l| l.trim_start().starts_with("VDDGFX_OFFSET"))?;
    let v = l.split(':').nth(1)?.split_whitespace().next()?.to_lowercase();
    v.trim_end_matches("mv").parse().ok()
}

/// The driver's own setting for games: (its number, the number in use). A line is " 1 3D_FULL_SCREEN*:", the star marks the one in use.
fn game_profile(table: &str) -> Option<(u32, u32)> {
    let (mut game, mut now) = (None, None);
    for l in table.lines() {
        let mut w = l.trim_start().splitn(2, ' ');
        let Some(n) = w.next().and_then(|n| n.parse::<u32>().ok()) else { continue };
        let name = w.next().unwrap_or("").trim_start();
        // the lines below a name have numbers too, but no name
        if !name.starts_with(|c: char| c.is_ascii_uppercase() || c == '3') || !name.contains('_') && !name.starts_with("VR") && !name.starts_with("VIDEO") && !name.starts_with("COMPUTE") && !name.starts_with("CUSTOM") {
            continue;
        }
        if name.starts_with("3D_FULL_SCREEN") {
            game = Some(n);
        }
        if name.contains('*') {
            now = Some(n);
        }
    }
    Some((game?, now?))
}

/// Works without any restart: the card keeps its clocks up between frames, instead of dropping them to save power.
fn game_clocks(dir: &str) -> bool {
    let (level, file) = (format!("{dir}/power_dpm_force_performance_level"), format!("{dir}/pp_power_profile_mode"));
    let Some((game, now)) = read(&file).as_deref().and_then(game_profile) else { return false };
    let Some(old) = read(&level) else { return false };
    // someone set the card by hand: leave it alone
    if old.trim() != "auto" {
        return false;
    }
    // put back from the last to the first: the profile, then the level
    change(&level, "manual", old.trim()) && (game == now || change(&file, &game.to_string(), &now.to_string()))
}

fn tune(load: &Load) -> Tuned {
    let mut t = Tuned::default();
    // LACT looks after the card already: two programs must not pull at it
    if at("/run/lactd.sock").exists() {
        return t;
    }
    // the driver's own setting for games is no tuning: nothing leaves what the card was made for. So it is there for everybody
    if let (None, Some(busy), Some(_)) = (&load.nvidia, &load.gpu_file, &load.gpu_temp) {
        t.clocks = game_clocks(busy.trim_end_matches("/gpu_busy_percent"));
    }
    if mode() == "off" {
        return t;
    }
    if let Some(n) = &load.nvidia {
        return tune_nvidia(n);
    }
    let (Some(busy), Some(temp)) = (&load.gpu_file, &load.gpu_temp) else { return t };
    let dir = busy.trim_end_matches("/gpu_busy_percent");
    let hw = temp.trim_end_matches("/temp1_input");
    if mask().is_none_or(|m| m & OVERDRIVE == 0) {
        println!("tuning: game clocks {}, the rest after the next restart", t.clocks);
        return t;
    }
    let (step, (less, more, percent)) = (level(), chosen());
    store(RUNNING, &format!("{step}\n"));
    let cap = format!("{hw}/power1_cap");
    if let (Some(now), Some(max)) = (num(&cap), num(&format!("{hw}/power1_cap_max")))
        && let want = power_of(percent, now, num(&format!("{hw}/power1_cap_min")).unwrap_or(now), max)
        && (want == now || change(&cap, &want.to_string(), &now.to_string()))
    {
        t.watts = want / 1_000_000;
        (t.normal_w, t.most_w) = (now / 1_000_000, t.watts);
    }
    let fan = format!("{dir}/{FAN}");
    if !own_curve("gpu")
        && let Some((now, most)) = read(&fan).as_deref().and_then(fan_file)
        && keep(&fan, "c")
        && keep(&fan, "r")
    {
        (t.fan, t.fan_normal, t.fan_most) = (now, now, most.min(FAN_MOST));
    }
    let od = format!("{dir}/pp_od_clk_voltage");
    let memory = read(&od).as_deref().and_then(memory_clock).filter(|_| at(MEMORY).exists());
    // before the rest, which is one "c" (use it) for everything
    let faster = |now: i32, most: i32| fs::write(at(&od), format!("m 1 {}\n", (now + MEMORY_MHZ).min(most))).is_ok();
    t.step = step;
    if (less > 0 || more != 0)
        && let Some(table) = read(&od)
        && let Some(lowest) = lowest_offset(&table)
    {
        let mv = (-less).max(lowest);
        let mhz = highest_clock(&table).map_or(0, |h| more.min(h));
        // put back from the last line to the first: "r" (the card's own values), then "c" (use them)
        if mv < 0 && keep(&od, "c") && keep(&od, "r") {
            let set = |s: &str| fs::write(at(&od), s).map_err(|e| eprintln!("{od} {s}: {e}")).is_ok();
            // the driver has had two ways to write this, depending on its version
            // and the wrong one may set something else without an error, so only the answer counts
            let clock = mhz != 0
                && [format!("s {mhz}\n"), format!("s 1 {mhz}\n")].iter().any(|w| {
                    fs::write(at(&od), w).is_ok() && read(&od).as_deref().and_then(clock_offset) == Some(mhz)
                });
            if mhz != 0 && !clock {
                set("r\n"); // nothing half-set
            }
            if let Some((now, most)) = memory {
                faster(now, most);
            }
            if set(&format!("vo {mv}\n")) && set("c\n") {
                // what the card says afterwards counts, not what was asked for
                t.more_mhz = if clock { read(&od).as_deref().and_then(clock_offset).unwrap_or(0) } else { 0 };
                t.less_mv = -mv;
                t.memory_mhz = memory.zip(read(&od).as_deref().and_then(memory_clock)).map_or(0, |(old, new)| new.0 - old.0);
            }
        }
    }
    println!("tuning: {} W, {} mV less, {} MHz more, memory {} MHz more", t.watts, t.less_mv, t.more_mhz, t.memory_mhz);
    t
}

/// NVIDIA's memory counts both edges: 600 are 300 MHz in the tools for Windows, a value nearly every card takes
const NVIDIA_MEMORY_MHZ: i32 = 600;
/// What an NVIDIA card had before: "power in mW, clock, memory". Its driver keeps what was set until the next restart of the PC
const NVIDIA_BEFORE: &str = "/run/floppaos-gamemode/nvidia";

fn tune_nvidia(n: &Nvidia) -> Tuned {
    let mut t = Tuned::default();
    let now = n.ask(c"nvmlDeviceGetPowerManagementLimit", None);
    let (clock, memory) = (n.offset(GRAPHICS), n.offset(VIDEO_MEMORY));
    let before = format!("{now} {} {}\n", clock.map_or(0, |c| c.0), memory.map_or(0, |m| m.0));
    if fs::write(at(NVIDIA_BEFORE), before).is_err() {
        return t; // never change what can't be put back
    }
    let (step, (_, more, percent)) = (level(), chosen());
    store(RUNNING, &format!("{step}\n"));
    // laptops often don't let anybody change it
    let (least, most) = n.power_range();
    if now > 0 {
        let want = power_of(percent, now, if least > 0 { least } else { now }, most);
        let set = want != now && n.set_power(want);
        (t.normal_w, t.most_w) = (now / 1000, if set { want / 1000 } else { now / 1000 });
        t.watts = t.most_w;
    }
    // what the card says afterwards counts, not what was asked for
    let add = |kind: u32, was: Option<(i32, i32)>, mhz: i32| match was {
        Some((old, most)) if mhz > 0 && n.set_offset(kind, (old + mhz).min(most)) => n.offset(kind).map_or(0, |o| o.0 - old),
        _ => 0,
    };
    t.more_mhz = add(GRAPHICS, clock, more);
    if at(MEMORY).exists() {
        t.memory_mhz = add(VIDEO_MEMORY, memory, NVIDIA_MEMORY_MHZ);
    }
    t.step = step;
    println!("tuning: {} W (normally {}), {} MHz more, memory {} MHz more", t.watts, t.normal_w, t.more_mhz, t.memory_mhz);
    t
}

fn restore_nvidia() {
    let Some(old) = read(NVIDIA_BEFORE) else { return };
    let v: Vec<i64> = old.split_whitespace().filter_map(|w| w.parse().ok()).collect();
    if let (Some(n), &[power, clock, memory]) = (Nvidia::open(), v.as_slice()) {
        n.set_offset(GRAPHICS, clock as i32);
        n.set_offset(VIDEO_MEMORY, memory as i32);
        if power > 0 {
            n.set_power(power as u64);
        }
    }
    let _ = fs::remove_file(at(NVIDIA_BEFORE));
}

/// The game is over.
fn learn(t: Tuned, hung: bool) {
    let _ = fs::remove_file(at(RUNNING));
    if hung && t.step > 0 {
        crashed(t.step);
    }
}

fn tuning_text(t: Tuned) -> String {
    let nvidia = at("/sys/module/nvidia").exists();
    let ready = nvidia || mask().is_some_and(|m| m & OVERDRIVE != 0);
    let all: Vec<String> = levels()[..highest() as usize].iter().map(|(mv, mhz, w)| format!("[{mv},{mhz},{w}]")).collect();
    format!("{{\"mode\":\"{}\",\"ready\":{ready},\"lact\":{},\"watts\":{},\"less_mv\":{},\"step\":{},\"levels\":[{}],\"crashed_at\":{},\"memory\":{},\"memory_mhz\":{},\"fan\":{},\"held\":{},\"clocks\":{},\"nvidia\":{nvidia},\"normal_w\":{},\"most_w\":{},\"more_mhz\":{}}}",
        mode(), at("/run/lactd.sock").exists(), t.watts, t.less_mv, level(), all.join(","), crashed_at(), at(MEMORY).exists(), t.memory_mhz, if t.fan > t.fan_normal { t.fan } else { 0 }, t.watts < t.most_w, t.clocks, t.normal_w, t.most_w, t.more_mhz)
}

/// The switch on the page. The overdrive bit has to be there when the driver loads, so it goes into the start image.
fn set_tuning(what: &str) -> Res<()> {
    fs::create_dir_all(at("/etc/floppaos"))?;
    fs::create_dir_all(at("/var/lib/floppaos-gamemode"))?;
    let level = what.strip_prefix("level ").and_then(|n| n.parse::<i32>().ok());
    if let Some(level) = level {
        store(LEVEL, &format!("{}\n", level.clamp(1, highest())));
        let _ = fs::remove_file(at(CRASHED));
        return Ok(());
    }
    if what == "memory on" {
        return Ok(fs::write(at(MEMORY), "")?);
    }
    if what == "memory off" {
        let _ = fs::remove_file(at(MEMORY));
        return Ok(());
    }
    let had = at(MODPROBE).exists();
    if what == "off" {
        let _ = fs::remove_file(at(TUNE));
        let _ = fs::remove_file(at("/etc/systemd/system/floppaos-gamemode.service.d/nvidia.conf")); // counts from the next start on
        // The kernel's permission stays: alone it changes nothing, and taking it away meant building the start image, twice for
        // off and on, and a restart. The level stays too.
        let _ = fs::remove_file(at(CRASHED));
    } else if at("/sys/module/nvidia").exists() {
        fs::write(at(TUNE), "power\n")?;
        // NVIDIA's driver lets nobody change the card without this right. The service only gets it when somebody wants the overclock
        let dir = "/etc/systemd/system/floppaos-gamemode.service.d";
        fs::create_dir_all(at(dir))?;
        fs::write(at(&format!("{dir}/nvidia.conf")), "# FloppaOS, Game Mode: overclock of an NVIDIA card\n[Service]\nCapabilityBoundingSet=CAP_SYS_ADMIN\n")?;
        if std::env::var_os("FLOPPAOS_GAMEMODE_ROOT").is_none() {
            for args in [&["daemon-reload"][..], &["try-restart", UNIT]] {
                let _ = std::process::Command::new("/usr/bin/systemctl").args(args).status();
            }
        }
    } else {
        let now = mask().ok_or("no AMD or NVIDIA graphics card")?;
        fs::write(at(TUNE), "power\n")?;
        if now & OVERDRIVE == 0 {
            fs::create_dir_all(at("/etc/modprobe.d"))?;
            fs::write(at(MODPROBE), format!("# FloppaOS, Game Mode: graphics card tuning\noptions amdgpu ppfeaturemask={:#x}\n", now | OVERDRIVE))?;
        }
    }
    if had != at(MODPROBE).exists() && std::env::var_os("FLOPPAOS_GAMEMODE_ROOT").is_none() {
        let ok = std::process::Command::new("/usr/bin/mkinitcpio").arg("-P").status()?;
        if !ok.success() {
            return Err("the start image could not be built".into());
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- the fans on the mainboard (processor and case)
//
// The BIOS keeps control of them. All this does is to turn them up while a game runs: to the top when the processor gets close
// to the heat at which it slows itself down (95 degrees on most), or all the time when the user wants that. Never down: a fan
// is only given back to the BIOS. After a hard crash the BIOS takes over at the next start of the PC anyway.

const FANS: &str = "/etc/floppaos/fans";
const CPU_HOT: u64 = 86;
const CPU_COOL: u64 = 78;
/// How many looks (4 seconds each) it has to stay cool, so the fans don't go up and down all the time
const COOL_LOOKS: u32 = 8;

/// Fans with a curve of their own (fans.rs) are its business alone. id: "nct6799-pwm2", or "gpu"
fn own_curve(id: &str) -> bool {
    read("/etc/floppaos/fan-curves").is_some_and(|t| t.lines().any(|l| {
        let mut f = l.split('\t');
        f.next() == Some(id) && f.next().is_some_and(|kind| kind != "bios")
    }))
}

/// "hot": when the processor gets hot, "full": all the time in games, "bios": never
fn fans_mode() -> &'static str {
    match read(FANS).unwrap_or_default().trim() {
        "full" => "full",
        "bios" => "bios",
        _ => "hot",
    }
}

/// Fans that turn and that the mainboard lets us set: (folder and number, turns a minute, 0 to 255)
fn board_fans() -> Vec<(String, u64, u64)> {
    let mut out = vec![];
    for e in fs::read_dir(at("/sys/class/hwmon")).into_iter().flatten().flatten() {
        let dir = format!("/sys/class/hwmon/{}", e.file_name().to_string_lossy());
        let Some(chip) = read(&format!("{dir}/name")).map(|n| n.trim().to_string()).filter(|n| n.starts_with("nct6") || n.starts_with("it8")) else { continue };
        for n in 1..=8 {
            if let (Some(rpm @ 1..), Some(pwm), Some(_)) = (num(&format!("{dir}/fan{n}_input")), num(&format!("{dir}/pwm{n}")), num(&format!("{dir}/pwm{n}_enable"))) {
                if !own_curve(&format!("{chip}-pwm{n}")) {
                    out.push((format!("{dir}/pwm{n}"), rpm, pwm));
                }
            }
        }
    }
    out.sort();
    out
}

#[derive(Default)]
struct Fans {
    /// what the BIOS had: (file, 0 to 255, its mode)
    ours: Vec<(String, String, String)>,
    cool: u32,
}

impl Fans {
    /// Should they be at the top now?
    fn want(&mut self, mode: &str, heat: u64) -> bool {
        match mode {
            "full" => true,
            "bios" => false,
            _ if heat >= CPU_HOT => {
                self.cool = 0;
                true
            }
            _ if self.ours.is_empty() => false,
            _ => {
                self.cool = if heat > 0 && heat < CPU_COOL { self.cool + 1 } else { 0 };
                self.cool < COOL_LOOKS
            }
        }
    }
    /// True when something changed
    fn look(&mut self, heat: u64) -> bool {
        let want = self.want(fans_mode(), heat);
        if want == !self.ours.is_empty() {
            return false;
        }
        if !want {
            // one that got a curve of its own meanwhile belongs to fans.rs now
            let taken = |file: &str| file.rsplit_once('/').is_some_and(|(dir, n)| own_curve(&format!("{}-{n}", read(&format!("{dir}/name")).unwrap_or_default().trim())));
            for (file, pwm, mode) in self.ours.drain(..).filter(|f| !taken(&f.0)) {
                let _ = fs::write(at(&file), pwm);
                let _ = fs::write(at(&format!("{file}_enable")), mode);
            }
            self.cool = 0;
            println!("fans: back to the BIOS");
            return true;
        }
        for (file, _, _) in board_fans() {
            let enable = format!("{file}_enable");
            let (Some(pwm), Some(mode)) = (read(&file), read(&enable)) else { continue };
            let (pwm, mode) = (pwm.trim().to_string(), mode.trim().to_string());
            // noted first, so they also go back when this service ends; put back from the last to the first
            if change(&enable, "1", &mode) && change(&file, "255", &pwm) {
                self.ours.push((file, pwm, mode));
            } else {
                let _ = fs::write(at(&enable), &mode);
            }
        }
        if !self.ours.is_empty() {
            println!("fans: {} at the top, the processor has {heat} degrees", self.ours.len());
        }
        !self.ours.is_empty()
    }
}

fn fans_text() -> String {
    let all: Vec<String> = board_fans().iter().map(|(_, rpm, pwm)| format!("[{rpm},{}]", pwm * 100 / 255)).collect();
    format!("{{\"mode\":\"{}\",\"all\":[{}],\"own\":{},\"hot\":{CPU_HOT}}}", fans_mode(), all.join(","), read("/etc/floppaos/fan-curves").is_some_and(|t| t.lines().any(|l| !l.starts_with("gpu\t") && !l.contains("\tbios\t"))))
}

// ---------------------------------------------------------------- how busy and how hot, while a game runs

/// NVIDIA's library for the card's numbers (NVML). It comes with the driver, so it is only looked for while a game runs.
struct Nvidia {
    lib: usize,
    card: usize,
}
unsafe extern "C" {
    fn dlopen(file: *const std::ffi::c_char, flags: i32) -> usize;
    fn dlsym(lib: usize, name: *const std::ffi::c_char) -> usize;
    fn dlclose(lib: usize) -> i32;
    fn setpriority(which: i32, who: u32, nice: i32) -> i32;
}
/// nvmlClockOffset_v1_t: how much faster (or slower) a clock runs than the card's own curve says
#[repr(C)]
#[derive(Default)]
struct Offset { version: u32, kind: u32, pstate: u32, mhz: i32, least: i32, most: i32 }
const GRAPHICS: u32 = 0;
const VIDEO_MEMORY: u32 = 2;

/// Changing the card. Works on Wayland too: it goes to the driver, not through the screen
impl Nvidia {
    fn call_offset(&self, name: &std::ffi::CStr, o: &mut Offset) -> bool {
        let Some(f) = self.find(name) else { return false };
        unsafe { std::mem::transmute::<usize, extern "C" fn(usize, *mut Offset) -> i32>(f)(self.card, o) == 0 }
    }
    fn new_offset(kind: u32) -> Offset {
        Offset { version: std::mem::size_of::<Offset>() as u32 | 1 << 24, kind, ..Default::default() }
    }
    /// (now, the most the driver takes)
    fn offset(&self, kind: u32) -> Option<(i32, i32)> {
        let mut o = Nvidia::new_offset(kind);
        self.call_offset(c"nvmlDeviceGetClockOffsets", &mut o).then_some((o.mhz, o.most))
    }
    fn set_offset(&self, kind: u32, mhz: i32) -> bool {
        let mut o = Nvidia::new_offset(kind);
        o.mhz = mhz;
        self.call_offset(c"nvmlDeviceSetClockOffsets", &mut o)
    }
    /// The least and the most, in milliwatts. 0: it doesn't say
    fn power_range(&self) -> (u64, u64) {
        let Some(f) = self.find(c"nvmlDeviceGetPowerManagementLimitConstraints") else { return (0, 0) };
        let (mut least, mut most) = (0u32, 0u32);
        let ok = unsafe { std::mem::transmute::<usize, extern "C" fn(usize, *mut u32, *mut u32) -> i32>(f)(self.card, &mut least, &mut most) };
        if ok == 0 { (least.into(), most.into()) } else { (0, 0) }
    }
    fn set_power(&self, mw: u64) -> bool {
        let Some(f) = self.find(c"nvmlDeviceSetPowerManagementLimit") else { return false };
        let code = unsafe { std::mem::transmute::<usize, extern "C" fn(usize, u32) -> i32>(f)(self.card, mw as u32) };
        if code != 0 {
            eprintln!("NVIDIA: the power limit was not taken (code {code})");
        }
        code == 0
    }
}
impl Nvidia {
    fn open() -> Option<Nvidia> {
        if !at("/sys/module/nvidia").exists() {
            return None;
        }
        let file = std::env::var("FLOPPAOS_GAMEMODE_NVML").unwrap_or("libnvidia-ml.so.1".into());
        let file = std::ffi::CString::new(file).ok()?;
        // 2: RTLD_NOW. Every function used here returns 0 when it worked.
        let lib = unsafe { dlopen(file.as_ptr(), 2) };
        if lib == 0 {
            return None;
        }
        let mut n = Nvidia { lib, card: 0 };
        let init = n.find(c"nvmlInit_v2")?;
        let first = n.find(c"nvmlDeviceGetHandleByIndex_v2")?;
        let ok = unsafe {
            let init: extern "C" fn() -> i32 = std::mem::transmute(init);
            let first: extern "C" fn(u32, *mut usize) -> i32 = std::mem::transmute(first);
            init() == 0 && first(0, &mut n.card) == 0
        };
        ok.then_some(n)
    }
    fn find(&self, name: &std::ffi::CStr) -> Option<usize> {
        let f = unsafe { dlsym(self.lib, name.as_ptr()) };
        (f != 0).then_some(f)
    }
    /// One number: f(card, &out), or f(card, kind, &out). 0 when the card does not tell.
    fn ask(&self, name: &std::ffi::CStr, kind: Option<u32>) -> u64 {
        let Some(f) = self.find(name) else { return 0 };
        let mut out = [0u32; 2]; // the load comes as two: chip, memory
        let ok = unsafe {
            match kind {
                Some(k) => std::mem::transmute::<usize, extern "C" fn(usize, u32, *mut u32) -> i32>(f)(self.card, k, out.as_mut_ptr()),
                None => std::mem::transmute::<usize, extern "C" fn(usize, *mut u32) -> i32>(f)(self.card, out.as_mut_ptr()),
            }
        };
        if ok == 0 { out[0].into() } else { 0 }
    }
}
impl Drop for Nvidia {
    fn drop(&mut self) {
        if let Some(f) = self.find(c"nvmlShutdown") {
            unsafe { std::mem::transmute::<usize, extern "C" fn() -> i32>(f)() };
        }
        unsafe { dlclose(self.lib) };
    }
}

/// Sums over the match, for the page: is the graphics card or the processor the one that can't keep up?
#[derive(Default)]
struct Load {
    gpu_file: Option<String>,
    gpu_temp: Option<String>,
    nvidia: Option<Nvidia>,
    cpu_temp: Option<String>,
    n: u64,
    busy: u64,
    /// at the last look
    busy_now: u64,
    gpu_hot: u64,
    cpu_hot: u64,
    cpu_heat: u64,
    /// highest of the hottest spot; sums of clock and power
    spot_hot: u64,
    mhz: u64,
    watts: u64,
}

/// The last game's numbers, kept over updates and restarts
const LAST: &str = "/var/lib/floppaos-gamemode/last-game";

fn num(path: &str) -> Option<u64> {
    read(path)?.trim().parse().ok()
}

impl Load {
    fn new() -> Load {
        let mut l = Load::default();
        // the card with the most memory: next to it there may be the processor's own graphics
        let mut most = 0;
        for e in fs::read_dir(at("/sys/class/drm")).into_iter().flatten().flatten() {
            let dir = format!("/sys/class/drm/{}/device", e.file_name().to_string_lossy());
            let size = num(&format!("{dir}/mem_info_vram_total")).unwrap_or(0);
            if size > most && num(&format!("{dir}/gpu_busy_percent")).is_some() {
                most = size;
                l.gpu_file = Some(format!("{dir}/gpu_busy_percent"));
                let hw = fs::read_dir(at(&format!("{dir}/hwmon"))).ok().and_then(|mut d| d.next()).and_then(|h| h.ok());
                l.gpu_temp = hw.map(|h| format!("{dir}/hwmon/{}/temp1_input", h.file_name().to_string_lossy()));
            }
        }
        // next to an NVIDIA card there may be the processor's own graphics, games run on the card
        l.nvidia = Nvidia::open();
        if l.nvidia.is_some() {
            (l.gpu_file, l.gpu_temp) = (None, None);
        }
        for e in fs::read_dir(at("/sys/class/hwmon")).into_iter().flatten().flatten() {
            let dir = format!("/sys/class/hwmon/{}", e.file_name().to_string_lossy());
            if read(&format!("{dir}/name")).is_some_and(|n| matches!(n.trim(), "k10temp" | "zenpower" | "coretemp")) {
                l.cpu_temp = Some(format!("{dir}/temp1_input"));
            }
        }
        l
    }
    fn look(&mut self) {
        let get = |f: &Option<String>| f.as_deref().and_then(num);
        let nvidia = self.nvidia.as_ref().map(|n| n.ask(c"nvmlDeviceGetUtilizationRates", None));
        let Some(busy) = nvidia.or(get(&self.gpu_file)) else { return };
        self.busy_now = busy;
        // menus, loading and the game in the background say nothing about its speed
        if busy < 25 {
            return;
        }
        let (gpu, cpu) = (get(&self.gpu_temp).unwrap_or(0) / 1000, get(&self.cpu_temp).unwrap_or(0) / 1000);
        let gpu = self.nvidia.as_ref().map_or(gpu, |n| n.ask(c"nvmlDeviceGetTemperature", Some(0)));
        self.n += 1;
        self.busy += busy;
        self.gpu_hot = self.gpu_hot.max(gpu);
        self.cpu_hot = self.cpu_hot.max(cpu);
        self.cpu_heat += cpu;
        if let Some(hw) = self.gpu_temp.as_deref().and_then(|t| t.strip_suffix("/temp1_input")) {
            let of = |n: &str| num(&format!("{hw}/{n}")).unwrap_or(0);
            self.spot_hot = self.spot_hot.max(of("temp2_input") / 1000);
            self.mhz += of("freq1_input") / 1_000_000;
            self.watts += of("power1_average").max(of("power1_input")) / 1_000_000;
        }
        if let Some(n) = &self.nvidia {
            self.mhz += n.ask(c"nvmlDeviceGetClockInfo", Some(0));
            self.watts += n.ask(c"nvmlDeviceGetPowerUsage", None) / 1000;
        }
    }
    /// Nothing until there are two minutes of it.
    fn text(&self, game: &str, others: &Others) -> Option<String> {
        (self.n >= 30).then(|| {
            format!("{{\"game\":{},\"gpu\":{},\"gpu_hot\":{},\"cpu_heat\":{},\"cpu_hot\":{},\"minutes\":{},\"spot_hot\":{},\"mhz\":{},\"watts\":{},\"others\":{}}}",
                quoted(game), self.busy / self.n, self.gpu_hot, self.cpu_heat / self.n, self.cpu_hot, self.n * EVERY.as_secs() / 60, self.spot_hot, self.mhz / self.n, self.watts / self.n, others.text())
        })
    }
}

// ---------------------------------------------------------------- the page's look at the PC, as the user ("gamemode page")

fn hex(path: &std::path::Path) -> Option<u32> {
    u32::from_str_radix(fs::read_to_string(path).ok()?.trim().strip_prefix("0x")?, 16).ok()
}

/// Is the whole video memory within reach (Resizable BAR), and how many lanes has the slot: (now, the most)?
fn slot() -> Option<(bool, u64, u64)> {
    let lanes = |d: &std::path::Path, n: &str| fs::read_to_string(d.join(n)).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
    let entries = |p: &str| fs::read_dir(at(p)).into_iter().flatten().flatten().map(|e| e.path());
    let n = |p: PathBuf| fs::read_to_string(p).ok().and_then(|t| t.trim().parse::<u64>().ok()).unwrap_or(0);
    let nvidia = entries("/sys/bus/pci/devices").find(|d| hex(&d.join("vendor")) == Some(0x10de) && hex(&d.join("class")).is_some_and(|c| c >> 16 == 3));
    if let Some(d) = nvidia {
        // without Resizable BAR it is 256 MB on every card
        let window = fs::metadata(d.join("resource1")).ok()?.len();
        return Some((window > 256 << 20, lanes(&d, "current_link_width"), lanes(&d, "max_link_width")));
    }
    let card = entries("/sys/class/drm").map(|e| e.join("device")).filter(|d| n(d.join("mem_info_vram_total")) >= 2 << 30).max_by_key(|d| n(d.join("mem_info_vram_total")))?;
    let all = n(card.join("mem_info_vis_vram_total")) * 10 >= n(card.join("mem_info_vram_total")) * 9;
    // AMD cards have a small switch of their own: the outermost AMD part is the one in the slot
    let real = card.canonicalize().ok()?;
    let slot = real.ancestors().filter(|d| hex(&d.join("vendor")) == Some(0x1002) && d.join("max_link_width").exists()).last();
    Some((all, slot.map_or(0, |d| lanes(d, "current_link_width")), slot.map_or(0, |d| lanes(d, "max_link_width"))))
}

/// The newest crash report of a Windows game (Unreal Engine): (the game's folder, seconds since 1970, does it name the card?)
fn last_crash() -> Option<(String, u64, bool)> {
    let home = std::env::var("HOME").ok()?;
    let dirs = |p: PathBuf| fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path());
    let (time, file) = dirs(at(&format!("{home}/.local/share/Steam/steamapps/compatdata")))
        .flat_map(|d| dirs(d.join("pfx/drive_c/users/steamuser/AppData/Local")))
        .flat_map(|d| dirs(d.join("Saved/Crashes")))
        .map(|d| d.join("CrashContext.runtime-xml"))
        .filter_map(|f| Some((fs::metadata(&f).ok()?.modified().ok()?, f)))
        .max()?;
    let mut text = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(fs::File::open(&file).ok()?, 1 << 20), &mut text).ok()?;
    let game = file.ancestors().nth(4)?.file_name()?.to_string_lossy().into_owned();
    Some((game, time.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs(), card_in_report(&String::from_utf8_lossy(&text))))
}

/// Who made the graphics card games run on, and its name for people
fn maker() -> (&'static str, String) {
    if at("/sys/module/nvidia").exists() {
        let name = fs::read_dir(at("/proc/driver/nvidia/gpus")).into_iter().flatten().flatten().find_map(|e| {
            let t = fs::read_to_string(e.path().join("information")).ok()?;
            t.lines().find_map(|l| l.strip_prefix("Model:").map(|n| n.trim().to_string()))
        });
        return ("nvidia", name.unwrap_or_default());
    }
    let card = Load::new().gpu_file;
    let Some(dir) = card.as_deref().and_then(|f| f.strip_suffix("/gpu_busy_percent")) else {
        let intel = fs::read_dir(at("/sys/class/drm")).into_iter().flatten().flatten().any(|e| hex(&e.path().join("device/vendor")) == Some(0x8086));
        return (if intel { "intel" } else { "" }, String::new());
    };
    // "7590,\tC0,\tAMD Radeon RX 9060 XT", the list every program uses for these names
    let (Some(device), Some(revision)) = (hex(&at(&format!("{dir}/device"))), hex(&at(&format!("{dir}/revision")))) else { return ("amd", String::new()) };
    let list = read("/usr/share/libdrm/amdgpu.ids").unwrap_or_default();
    let name = list.lines().find_map(|l| {
        let mut w = l.splitn(3, ',').map(str::trim);
        let same = |w: Option<&str>, n: u32| w.and_then(|w| u32::from_str_radix(w, 16).ok()) == Some(n);
        (same(w.next(), device) && same(w.next(), revision)).then(|| w.next().unwrap_or("").to_string())
    });
    ("amd", name.unwrap_or_default())
}

fn cpu_heat() -> u64 {
    for e in fs::read_dir(at("/sys/class/hwmon")).into_iter().flatten().flatten() {
        let dir = format!("/sys/class/hwmon/{}", e.file_name().to_string_lossy());
        if read(&format!("{dir}/name")).is_some_and(|n| matches!(n.trim(), "k10temp" | "zenpower" | "coretemp")) {
            return num(&format!("{dir}/temp1_input")).unwrap_or(0) / 1000;
        }
    }
    0
}

fn page() -> String {
    let status = read(&format!("{RUN}/status")).filter(|t| t.trim().starts_with('{')).unwrap_or("null".into());
    // next to an NVIDIA card there is nothing of AMD to look at, and asking its library every 2 seconds costs too much
    let load = if at("/sys/module/nvidia").exists() { Load::default() } else { Load::new() };
    let mut card = "null".to_string();
    if let Some(hw) = load.gpu_temp.as_deref().and_then(|t| t.strip_suffix("/temp1_input")) {
        let of = |n: &str, by: u64| num(&format!("{hw}/{n}")).unwrap_or(0) / by;
        let dir = hw.split("/hwmon/").next().unwrap_or(hw);
        let table = read(&format!("{dir}/pp_od_clk_voltage")).unwrap_or_default();
        let or_null = |n: Option<i32>| n.map_or("null".into(), |n| n.to_string());
        let mv = table.lines().skip_while(|l| !l.trim_start().starts_with("OD_VDDGFX_OFFSET")).nth(1);
        let mv = mv.and_then(|l| l.trim().to_lowercase().trim_end_matches("mv").trim().parse().ok());
        card = format!("{{\"cap\":{},\"most\":{},\"normal\":{},\"mv\":{},\"mhz\":{},\"busy\":{},\"clock\":{},\"watts\":{},\"heat\":{},\"spot\":{},\"rpm\":{}}}",
            of("power1_cap", 1_000_000), of("power1_cap_max", 1_000_000), of("power1_cap_default", 1_000_000), or_null(mv), or_null(clock_offset(&table)),
            load.gpu_file.as_deref().and_then(num).unwrap_or(0), of("freq1_input", 1_000_000), of("power1_average", 1_000_000).max(of("power1_input", 1_000_000)),
            of("temp1_input", 1000), of("temp2_input", 1000), of("fan1_input", 1));
    }
    let slot = slot().map_or("null".into(), |(all, now, most)| format!("{{\"bar\":{all},\"lanes\":{now},\"most\":{most}}}"));
    let crash = last_crash().map_or("null".into(), |(game, time, card)| format!("{{\"game\":{},\"time\":{time},\"card\":{card}}}", quoted(&game)));
    // the test writes at least every 20 seconds while it looks: an older "run" was cut off
    let found = "/var/lib/floppaos-gamemode/fps-test.json";
    let busy = fs::metadata(at(found)).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() < 60));
    let extra = format!("{{\"on\":[{}],\"fresh\":{busy},\"test\":{}}}", extras().iter().map(|e| quoted(e)).collect::<Vec<_>>().join(","), read(found).filter(|t| t.trim().starts_with('{') && t.trim().ends_with('}')).unwrap_or("null".into()).trim());
    let (maker, name) = maker();
    // the network part is a program of its own
    let net = if std::env::var_os("FLOPPAOS_GAMEMODE_ROOT").is_some() { None } else { std::process::Command::new(NET).arg("--facts").output().ok() };
    let net = net.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|t| t.starts_with('{') && t.ends_with('}')).unwrap_or("null".into());
    format!("{{\"net\":{net},\"maker\":\"{maker}\",\"name\":{},\"on\":{},\"amd\":{},\"status\":{},\"tuning\":{},\"fans\":{},\"cpu\":{},\"card\":{card},\"slot\":{slot},\"ntsync\":{},\"crash\":{crash},\"extra\":{extra}}}",
        quoted(&name), !at(OFF).exists(), at("/sys/module/amdgpu").exists(), status.trim(), tuning_text(Tuned::default()), fans_text(), cpu_heat(), at("/dev/ntsync").exists())
}

// ---------------------------------------------------------------- the service

fn quoted(s: &str) -> String {
    let inner: String = s.chars().filter(|c| !c.is_control()).flat_map(|c| if matches!(c, '"' | '\\') { vec!['\\', c] } else { vec![c] }).collect();
    format!("\"{inner}\"")
}

/// When the game was started, in seconds since 1970: right also when this service was started later (an update in between)
fn started(g: &Game) -> Option<u64> {
    let boot: u64 = read("/proc/stat")?.lines().find_map(|l| l.strip_prefix("btime "))?.trim().parse().ok()?;
    let ticks: u64 = g.born.parse().ok()?; // 100 a second on every PC
    Some(boot + ticks / 100)
}

/// What is on for the game that runs
#[derive(Default, Clone, Copy)]
struct Done { power: bool, split_lock: bool, vram: bool, x3d: bool, first: bool, memory: bool, quiet: usize }

fn tell(game: Option<(&str, u64)>, done: Done, ram: &str, last: &str, tuned: Tuned) {
    let b = |x: bool| if x { "true" } else { "false" };
    let vram = cards().iter().map(|c| c.1).max().unwrap_or(0);
    let t = format!(
        "{{\"game\":{},\"since\":{},\"power\":{},\"split_lock\":{},\"vram\":{},\"x3d\":{},\"first\":{},\"calm\":{},\"quiet\":{},\"cpu_notices_split_locks\":{},\"vram_bytes\":{vram},\"ram\":{ram},\"last\":{last},\"tuning\":{}}}\n",
        game.map_or("null".into(), |g| quoted(g.0)), game.map_or(0, |g| g.1), b(done.power), b(done.split_lock), b(done.vram), b(done.x3d), b(done.first), b(done.memory), done.quiet, b(notices_split_locks()), tuning_text(tuned)
    );
    let _ = fs::write(at(&format!("{RUN}/status.new")), t);
    let _ = fs::rename(at(&format!("{RUN}/status.new")), at(&format!("{RUN}/status")));
}

fn daemon() {
    let _ = fs::create_dir_all(at(RUN));
    restore(); // left over from a crash
    let ram = ram_text();
    let mut last = read(LAST).map(|t| t.trim().to_string()).filter(|t| t.starts_with('{') && t.ends_with('}')).unwrap_or("null".into());
    after_a_crash();
    let idle = Tuned::default();
    tell(None, Done::default(), &ram, &last, idle);
    let mut watch = Watch::default();
    let mut shown = tuning_text(idle);
    loop {
        // the switch was used meanwhile
        let t = tuning_text(idle);
        if t != shown {
            shown = t;
            tell(None, Done::default(), &ram, &last, idle);
        }
        count_memory();
        if let Some(g) = watch.look() {
            let hold = power(&g.name);
            let mut back = std::collections::HashSet::new();
            let (mut looked, mut live) = (HashMap::new(), std::collections::HashSet::new());
            room_for_the_game(&g, 0, &mut looked, &back, &mut live);
            system_waits();
            let mut done = Done { power: hold.is_some(), split_lock: split_lock(), memory: calm_memory(), vram: protect_memory(&g), x3d: x3d(), first: processor_first(&g), quiet: 0 };
            done.quiet = others_step_back(&g, &mut back, &mut live);
            let mut extra = Extra::default();
            extra.look(&back);
            println!("Steam's windows: {} threads step back", steam_steps_back(&g));
            println!("on: {} (power {}, split lock {}, video memory {}, x3d {}, first {}, memory {}, {} apps step back)", g.name, done.power, done.split_lock, done.vram, done.x3d, done.first, done.memory, done.quiet);
            let mut load = Load::new();
            let already = card_hung(); // an old report says nothing about this game
            let mut tuned = tune(&load);
            let mut hung = false;
            let mut fans = Fans::default();
            let mut full = FullCard::default();
            let mut others = Others::default();
            let mut round = 0u32;
            let since = std::time::SystemTime::now();
            let began = started(&g).unwrap_or_else(|| since.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()));
            tell(Some((&g.name, began)), done, &ram, &last, tuned);
            while runs(&g) {
                std::thread::sleep(EVERY);
                load.look();
                hung |= !already && card_hung();
                fans.look(load.cpu_temp.as_deref().and_then(num).unwrap_or(0) / 1000);
                let quiet = others_step_back(&g, &mut back, &mut live);
                extra.look(&back);
                round += 1;
                room_for_the_game(&g, round, &mut looked, &back, &mut live);
                full.look(&g.name);
                if round % 8 == 0 { others.look(&load, &g.name) }
                if round % 5 == 0 {
                    steam_steps_back(&g); // Steam opens new ones: the overlay, a chat
                }
                if quiet != done.quiet {
                    done.quiet = quiet;
                    tell(Some((&g.name, began)), done, &ram, &last, tuned);
                }
                let fan = tuned.fan;
                if mind_the_heat(&load, &mut tuned) || tuned.fan != fan {
                    tell(Some((&g.name, began)), done, &ram, &last, tuned);
                }
                if load.n % 30 == 0
                    && let Some(t) = load.text(&g.name, &others)
                    && t != last
                {
                    last = t;
                    store(LAST, &last); // an update may end this service in the middle of a game
                    tell(Some((&g.name, began)), done, &ram, &last, tuned);
                }
            }
            if let Some(t) = load.text(&g.name, &others) {
                store(LAST, &t);
                last = t;
            }
            drop(hold);
            drop(extra);
            restore();
            learn(tuned, hung || blamed(&g, since));
            tell(None, Done::default(), &ram, &last, idle);
            println!("off: {}", g.name);
            watch = Watch::default(); // a second game may have started meanwhile
        }
        std::thread::sleep(EVERY);
    }
}

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    match arg.as_str() {
        "daemon" => daemon(),
        "note" => show_note(),
        "note-test" => note("FloppaOS", "This is a test."),
        "restore" => {
            restore();
            // stopped in an orderly way (shutdown, update): nothing went wrong
            if std::env::var("SERVICE_RESULT").is_ok_and(|r| r == "success") {
                let _ = fs::remove_file(at(RUNNING));
            }
        }
        "tune" => {
            let what = std::env::args().skip(2).collect::<Vec<_>>().join(" ");
            if !matches!(what.as_str(), "off" | "power" | "memory on" | "memory off") && !what.strip_prefix("level ").is_some_and(|n| n.parse::<u8>().is_ok()) {
                std::process::exit(2);
            }
            if let Err(e) = set_tuning(&what) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        "page" => println!("{}", page()),
        "fans" => {
            let what = std::env::args().nth(2).unwrap_or_default();
            if !matches!(what.as_str(), "hot" | "full" | "bios") {
                std::process::exit(2);
            }
            let done = fs::create_dir_all(at("/etc/floppaos")).and_then(|_| fs::write(at(FANS), format!("{what}\n")));
            std::process::exit(if done.is_ok() { 0 } else { 1 });
        }
        "extra" => {
            let run = |w: &[&str]| std::process::Command::new("/usr/bin/systemctl").args(w).status().is_ok_and(|s| s.success());
            let ok = match std::env::args().nth(2).as_deref() {
                Some("test") => run(&["restart", "--no-block", TEST]),
                Some("stop") => run(&["stop", TEST]),
                Some("off") => { let a = fs::remove_file(at(EXTRA)).is_ok() || !at(EXTRA).exists(); let _ = fs::remove_file(at("/var/lib/floppaos-gamemode/fps-test.json")); a }
                _ => std::process::exit(2),
            };
            std::process::exit(if ok { 0 } else { 1 });
        }
        // net mode both|game|own|off, net order A,B, net hold on|off, net test
        "net" => {
            let mut a = std::env::args().skip(2);
            let what = format!("--{}", a.next().unwrap_or_default());
            std::process::exit(std::process::Command::new(NET).arg(what).args(a).status().ok().and_then(|s| s.code()).unwrap_or(1));
        }
        // at most 12 hours: a job that waits forever would never be done
        "wait" => {
            for _ in 0..720 {
                if !streaming_app_open() && read(&format!("{RUN}/status")).is_none_or(|t| !t.starts_with("{\"game\":\"")) {
                    break;
                }
                std::thread::sleep(Duration::from_secs(60));
            }
        }
        "status" => print!("{}", read(&format!("{RUN}/status")).unwrap_or("{}\n".into())),
        "on" | "off" => {
            // the service itself checks for this file (ConditionPathExists), so "off" also holds after a restart and an update
            let set = if arg == "off" { fs::create_dir_all(at("/etc/floppaos")).and_then(|_| fs::write(at(OFF), "")) } else { fs::remove_file(at(OFF)) };
            let set = set.is_ok() || (arg == "on" && !at(OFF).exists());
            let what = if arg == "on" { "start" } else { "stop" };
            let ok = set && std::process::Command::new("/usr/bin/systemctl").args([what, UNIT]).status().is_ok_and(|s| s.success());
            std::process::exit(if ok { 0 } else { 1 });
        }
        _ => {
            eprintln!("gamemode daemon | status | page | extra | restore | wait | on | off");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_must_not_wait() {
        for yes in ["Discord\n", "/opt/floppa-studio/bin/obs", "obs", "mpv", "/usr/lib/floppa-streamchat", "floppaos-finals"] {
            assert!(is_live(yes), "{yes}");
        }
        for no in ["firefox", "/opt/floppa-browser/chrome", "obsidian", "mpvpaper", "", "dolphin"] {
            assert!(!is_live(no), "{no}");
        }
    }

    #[test]
    fn steams_windows_step_back() {
        let mut p = std::process::Command::new("sleep").arg("20").spawn().unwrap();
        let id = p.id().to_string();
        let nice = || fs::read_to_string(format!("/proc/{id}/stat")).unwrap().rsplit(')').next().unwrap().split_whitespace().nth(16).unwrap().parse::<i32>().unwrap();
        let was = nice();
        assert_eq!(nice_all(&id, was + 1, 19), 0, "somebody else's choice stays");
        assert_eq!((nice_all(&id, was, 15), nice()), (1, 15));
        let _ = p.kill();
        let _ = p.wait();
    }

    fn cmd(a: &[&str]) -> Vec<u8> {
        a.join("\0").into_bytes()
    }
    #[test]
    fn finds_the_game_in_steams_command() {
        let s = "/home/k/.local/share/Steam";
        let f = cmd(&[&format!("{s}/ubuntu12_32/reaper"), "SteamLaunch", "AppId=2073850", "--", &format!("{s}/ubuntu12_32/steam-launch-wrapper"), "--",
            &format!("{s}/steamapps/common/SteamLinuxRuntime_4/_v2-entry-point"), "--", &format!("{s}/compatibilitytools.d/FloppaOS-GE-Proton/proton"), "waitforexitandrun",
            "/mnt/games/steamapps/common/THE FINALS/Discovery.exe", "-steam"]);
        assert_eq!(steam_game(&f).as_deref(), Some("THE FINALS"));
        assert_eq!(steam_game(&cmd(&["reaper", "SteamLaunch", "AppId=9", "--", "/x/game"])).as_deref(), Some("Steam game 9"));
        assert_eq!(steam_game(&cmd(&["/usr/bin/reaper", "--daemon"])), None);
        assert_eq!(steam_game(b""), None);
    }
    #[test]
    fn reads_the_ram_modules() {
        let module = |size: u16, can: u16, now: u16| {
            let mut m = vec![0u8; 0x28];
            (m[0], m[1], m[0x12]) = (17, 0x28, 0x22);
            m[0x0c..0x0e].copy_from_slice(&size.to_le_bytes());
            m[0x15..0x17].copy_from_slice(&can.to_le_bytes());
            m[0x20..0x22].copy_from_slice(&now.to_le_bytes());
            m.extend(b"DIMM 1\0Maker\0\0");
            m
        };
        let bios = [vec![0, 4, 0, 0, 0, 0]].concat(); // an entry without texts
        let t = [bios, module(16384, 6000, 4800), module(0, 0, 0), module(16384, 6000, 4800), vec![127, 4, 0, 0, 0, 0]].concat();
        assert_eq!(ram(&t), [("DDR5", 6000, 4800), ("DDR5", 6000, 4800)]);
        assert!(ram(b"").is_empty() && ram(&t[..30]).is_empty());
    }
    #[test]
    fn says_nothing_about_a_short_game() {
        let mut l = Load { n: 29, busy: 29 * 60, cpu_heat: 29 * 90, cpu_hot: 91, gpu_hot: 68, ..Default::default() };
        assert_eq!(l.text("A", &Others::default()), None);
        (l.n, l.busy, l.cpu_heat) = (30, 30 * 60, 30 * 90);
        assert_eq!(l.text("A", &Others::default()).unwrap(), r#"{"game":"A","gpu":60,"gpu_hot":68,"cpu_heat":90,"cpu_hot":91,"minutes":2,"spot_hot":0,"mhz":0,"watts":0,"others":null}"#);
    }
    #[test]
    fn reads_the_drivers_profiles() {
        let t = "PROFILE_INDEX(NAME) CLOCK_TYPE(NAME) FPS MinActiveFreqType\n 0 BOOTUP_DEFAULT*:\n                    0(       GFXCLK)       0       5\n 1 3D_FULL_SCREEN :\n                    0(       GFXCLK)       0       5\n 2   POWER_SAVING :\n";
        assert_eq!(game_profile(t), Some((1, 0)));
        assert_eq!(game_profile("NUM        MODE_NAME BUSY_SET_POINT FPS\n  0   BOOTUP_DEFAULT :             70  60\n  1 3D_FULL_SCREEN *:             70  60\n"), Some((1, 1)));
        assert_eq!(game_profile(""), None);
    }
    #[test]
    fn reads_the_cards_voltage_range() {
        let t = "OD_SCLK_OFFSET:\n0Mhz\nOD_VDDGFX_OFFSET:\n0mV\nOD_RANGE:\nSCLK_OFFSET:    -500Mhz       1000Mhz\nVDDGFX_OFFSET:    -200mv          0mv\n";
        assert_eq!(lowest_offset(t), Some(-200));
        assert_eq!((highest_clock(t), clock_offset(t)), (Some(1000), Some(0)));
        assert_eq!(lowest_offset("OD_VDDGFX_OFFSET:\n0mV\n"), None);
        assert_eq!(memory_clock(t), None);
        let t = "OD_SCLK_OFFSET:\n0Mhz\nOD_MCLK:\n0: 97Mhz\n1: 1259MHz\nOD_VDDGFX_OFFSET:\n0mV\nOD_RANGE:\nSCLK_OFFSET:    -500Mhz       1000Mhz\nMCLK:      97Mhz       1500Mhz\n";
        assert_eq!(memory_clock(t), Some((1259, 1500)));
    }
    #[test]
    fn stays_under_90_degrees() {
        assert_eq!(steer(200, 160, 200, 70, 70), 200); // cool: all it may
        assert_eq!(steer(190, 160, 200, 86, 86), 190); // in between: leave it
        assert_eq!(steer(200, 160, 200, 87, 87), 195);
        assert_eq!(steer(200, 160, 200, 89, 89), 185);
        assert_eq!(steer(165, 160, 200, 95, 95), 160);
        assert_eq!(steer(180, 160, 200, 75, 80), 183); // back up slowly
        assert_eq!(steer(200, 160, 200, 78, 50), 200); // a game starts
        assert_eq!(steer(200, 160, 200, 82, 77), 185); // 5 degrees more in 4 seconds: brake now
    }
    #[test]
    fn never_slower_than_without_it() {
        // 0.5.2 to 0.5.4 held a real card at 117 of its normal 160 W because its hottest spot had 88 degrees
        for heat in 0..150 {
            for before in 0..150 {
                for now in 160..=200 {
                    assert!(steer(now, 160, 200, heat, before) >= 160);
                }
            }
        }
        for heat in 0..150 {
            assert!((20..=90).contains(&steer_fan(50, 20, 90, heat)) && steer_fan(20, 20, 90, heat) >= 20);
        }
    }
    #[test]
    fn pretend_cards_get_what_their_cooler_allows() {
        // degrees per watt at a slow and at a fast fan; the hottest spot is 20 to 30 degrees above the edge
        for (slow, spot) in [(0.25, 18.0), (0.3, 22.0), (0.35, 25.0), (0.4, 30.0)] {
            let (mut w, mut fan, mut t, mut before) = (200u64, 20u64, 45.0f64, 0u64);
            for _ in 0..900 {
                let cooler = slow * (1.25 - fan as f64 / 170.0);
                t += ((25.0 + w as f64 * cooler) - t) * 0.08;
                let h = (t as u64).max((t + spot) as u64 - SPOT_MORE);
                fan = steer_fan(fan, 20, 90, h);
                w = steer(w, 160, 200, h, if before == 0 { h } else { before });
                before = h;
                assert!(w >= 160);
            }
            assert!(slow > 0.3 || w == 200, "{slow}: {w} W, fan {fan} %, {t}");
            assert!(slow > 0.35 || w > 165, "{slow}: {w} W, fan {fan} %, {t}");
        }
    }
    #[test]
    fn board_fans_go_up_and_come_back_calmly() {
        let mut f = Fans::default();
        assert!(!f.want("hot", 85) && f.want("hot", 86) && !f.want("bios", 99) && f.want("full", 30));
        f.ours.push(("x".into(), "90".into(), "5".into()));
        assert!(f.want("hot", 80)); // in between: stay
        for _ in 1..COOL_LOOKS {
            assert!(f.want("hot", 70));
        }
        assert!(!f.want("hot", 70));
        f.cool = 5;
        assert!(f.want("hot", 0)); // no reading: stay
    }
    #[test]
    fn the_fan_is_there_in_time() {
        // 0.5.5 on a real card: 107 degrees at the hottest spot with the fan at 1163 rpm
        assert_eq!(steer_fan(20, 20, 90, 97), 90); // at once, not in steps
        assert_eq!(steer_fan(20, 20, 90, 72), 62);
        assert_eq!(steer_fan(90, 20, 90, 60), 88); // slowly down
        assert_eq!(steer_fan(20, 20, 90, 45), 20);
    }
    #[test]
    fn reads_the_fan_file() {
        assert_eq!(fan_file("FAN_MINIMUM_PWM:\n20\nOD_RANGE:\nMINIMUM_PWM: 20 100\n"), Some((20, 100)));
        assert_eq!(fan_file("nothing"), None);
    }
    #[test]
    fn groups_from_the_top() {
        assert_eq!(chain("/user.slice/a.scope"), ["/user.slice", "/user.slice/a.scope"]);
        assert!(chain("/").is_empty());
    }
    #[test]
    fn status_is_valid_json_text() {
        assert_eq!(quoted("A \"B\" \\ C\n"), "\"A \\\"B\\\" \\\\ C\"");
    }

    #[test]
    fn the_desktop_keeps_some_graphics_memory() {
        let t = r#"{"vram":[["THE FINALS",9100000000],["Desktop",900000000],["A \"b\"",1932735283]]}"#;
        assert_eq!((other_app(t, "THE FINALS"), other_app(t, "x")), (Some(("A \"b\"".into(), 1932735283)), Some(("THE FINALS".into(), 9100000000))));
        assert_eq!((other_app(r#"{"vram":[["Discord",300000000]]}"#, "x"), other_app("{}", "x"), other_app(r#"{"vram":[]}"#, "x")), (None, None, None));
        assert_eq!(for_the_game(16 << 30), (16 << 30) - (1536 << 20));
        assert_eq!(for_the_game(8 << 30), 7 << 30);
        assert_eq!(for_the_game(2 << 30), (2 << 30) - (512 << 20));
        assert_eq!(for_the_game(256 << 20), 0);
    }
    #[test]
    fn who_else_uses_the_card() {
        let mut o = Others::default();
        o.add(r#"{"gpu":[["Desktop",9.0]]}"#, "G"); // the game is not there: counts for nothing
        for x in [2.0, 4.0] { o.add(&format!(r#"{{"gpu":[["G",88.0],["Desktop",{x}],["A \"b\"",1.0]]}}"#), "G") }
        assert_eq!(o.text(), "null");
        o.add(r#"{"gpu":[["G",90.0],["Desktop",3.0],["Small",0.3]]}"#, "G");
        assert_eq!(o.text(), r#"[["Desktop",3.0],["A \"b\"",0.7]]"#);
        assert!(pairs("{}", "gpu").is_empty() && pairs(r#"{"gpu":[]}"#, "gpu").is_empty() && pairs(r#"{"gpu":[["x"#, "gpu").is_empty());
    }
    #[test]
    fn crash_reports() {
        let p = |t: &str| prefix(t.replace(' ', "\0").as_bytes());
        assert_eq!(p("/x/reaper SteamLaunch AppId=2073850 -- /s/steamapps/common/Proton/proton waitforexitandrun /g/lib/steamapps/common/F/a.exe"), Some("/g/lib/steamapps/compatdata/2073850".into()));
        assert_eq!((p("/x/reaper SteamLaunch AppId=1/2 -- /g/steamapps/common/F/a"), p("/x/reaper AppId=5 -- /usr/bin/a")), (None, None));
        assert!(card_in_report("<CrashType>GPUCrash</CrashType>") && card_in_report("with error DXGI_ERROR_DEVICE_REMOVED with Reason"));
        assert!(!card_in_report("<CrashType>Crash</CrashType><ErrorMessage>Unhandled Exception: EXCEPTION_ACCESS_VIOLATION</ErrorMessage>"));
    }
}
