// What is in this PC, read from files. What is not known is left out, never guessed. SPDX-License-Identifier: GPL-3.0-or-later
use crate::packages::{self, version};
use std::ffi::{CStr, c_char, c_int, c_ulong, c_void};
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::{ffi::OsStrExt, fs::MetadataExt, net::UnixStream};
use std::path::{Path, PathBuf};
use std::{env, fs};

/// Another folder instead of / (FLOPPAFETCH_ROOT), to look at another system and for the tests
fn other_root() -> Option<PathBuf> { env::var_os("FLOPPAFETCH_ROOT").map(PathBuf::from) }
pub fn at(p: &str) -> PathBuf { other_root().map_or_else(|| p.into(), |r| r.join(p.trim_start_matches('/'))) }
pub fn read(p: &str) -> Option<String> {
    let mut t = String::from_utf8(fs::read(at(p)).ok()?).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
    t.truncate(t.trim_end().len());
    if t.starts_with(char::is_whitespace) { t = t.trim_start().into() }
    (!t.is_empty()).then_some(t)
}
pub fn names(p: &str) -> impl Iterator<Item = String> { fs::read_dir(at(p)).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()) }
fn list(p: &str) -> Vec<String> { let mut l: Vec<String> = names(p).collect(); l.sort(); l }
/// KEY="value" or "key : value"
fn field(t: &str, key: &str, by: char) -> Option<String> { t.lines().find_map(|l| { let (k, v) = l.split_once(by)?; (k.trim() == key).then(|| v.trim().trim_matches(['"', '\'']).to_string()) }).filter(|v| !v.is_empty()) }

/// What stands in the list: words, or how much of something is used (in kB) with words behind it
#[derive(Debug, PartialEq)]
pub enum Value { Text(String), Used(u64, u64, String) }
impl Value {
    pub fn show(&self, colour: bool) -> String {
        match self {
            Value::Text(t) => clean(t),
            Value::Used(used, all, after) => {
                let p = (*used as u128 * 100 / (*all).max(1) as u128) as u64;
                let (on, off) = if colour { (if p < 50 { "\x1b[32m" } else if p < 80 { "\x1b[33m" } else { "\x1b[31m" }, "\x1b[0m") } else { ("", "") };
                format!("{} / {} ({on}{p}%{off}){}", gb(*used), gb(*all), clean(after))
            }
        }
    }
}
/// Names of hosts, screens and windows come from outside: nothing in them may steer the terminal or turn the direction of writing
pub fn clean(t: &str) -> String { t.chars().filter(|c| !c.is_control() && !matches!(*c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')).take(200).collect() }

fn system() -> Option<String> {
    let t = read("/etc/os-release").or_else(|| read("/usr/lib/os-release"))?;
    let name = field(&t, "PRETTY_NAME", '=').or_else(|| field(&t, "NAME", '='))?;
    Some(match read("/usr/share/floppaos/version") { Some(v) => format!("FloppaOS {v}"), None => name })
}
fn time(secs: u64) -> String {
    let (d, h, m) = (secs / 86400, secs / 3600 % 24, secs / 60 % 60);
    [(d, "d"), (h, "h"), (m, "min")].iter().filter(|x| x.0 > 0).map(|x| format!("{} {}", x.0, x.1)).collect::<Vec<_>>().join(" ")
}
/// "0-7,16-23": 16
fn in_ranges(t: &str) -> Option<usize> { t.split(',').map(|r| { let (a, b) = r.split_once('-').unwrap_or((r, r)); (b.trim().parse::<usize>().ok()? + 1).checked_sub(a.trim().parse().ok()?) }).sum() }
fn many(n: usize, what: &str) -> String { format!("{n} {what}{}", if n == 1 { "" } else { "s" }) }
fn processor() -> Option<String> {
    // The kernel asks every thread for its clock while this file is read, so only the start is read where the number of threads stands elsewhere too
    let online = read("/sys/devices/system/cpu/online").and_then(|t| in_ranges(&t));
    let mut t = String::new();
    if online.is_some() { let mut b = vec![0; 4096]; let n = fs::File::open(at("/proc/cpuinfo")).ok()?.read(&mut b).ok()?; t = String::from_utf8_lossy(&b[..n]).into_owned() }
    let whole = ["model name", "cpu cores"].iter().all(|k| field(&t, k, ':').is_some());
    if !whole { t = read("/proc/cpuinfo")? }
    let threads = online.filter(|_| whole).unwrap_or_else(|| t.lines().filter(|l| l.starts_with("processor")).count());
    let n = |k| field(&t, k, ':').and_then(|c| c.parse::<usize>().ok()).filter(|n| *n > 0);
    // "cpu cores" counts one processor, and some PCs and many virtual ones have several
    let cores = n("cpu cores").map(|c| c * n("siblings").map_or(1, |s| (threads / s).max(1))).filter(|c| *c <= threads);
    let count = match cores { Some(c) => format!("{}, {}", many(c, "core"), many(threads, "thread")), None if threads > 0 => many(threads, "thread"), None => return None };
    let Some(name) = field(&t, "model name", ':').or_else(|| field(&t, "Model Name", ':')).or_else(|| arm(&t)) else { return Some(count) };
    let name = [" with ", " w/ ", " @ "].iter().fold(name.as_str(), |n, by| n.split(by).next().unwrap_or(n)).replace("(R)", "").replace("(TM)", "").replace("(tm)", "").replace("(r)", "");
    // "AMD Ryzen 5 7500F 6-Core Processor": how many cores stands behind it anyway
    let made_up = name.starts_with("QEMU");
    let words: Vec<&str> = name.split_whitespace().filter(|w| made_up || *w != "Processor" && *w != "CPU" && !w.ends_with("-Core") && !w.ends_with("-Cores")).collect();
    Some(format!("{} ({count})", words.join(" ")))
}
/// ARM processors only say numbers about themselves. The names are those of ARM's and Linux's own lists
fn arm(t: &str) -> Option<String> {
    let name = |maker: u32, part: u32| Some(match (maker, part) {
        (0x41, p) => match p {
            0xc07 => "Cortex-A7", 0xc08 => "Cortex-A8", 0xc09 => "Cortex-A9", 0xc0f => "Cortex-A15", 0xd03 => "Cortex-A53", 0xd04 => "Cortex-A35", 0xd05 => "Cortex-A55", 0xd07 => "Cortex-A57", 0xd08 => "Cortex-A72", 0xd09 => "Cortex-A73", 0xd0a => "Cortex-A75", 0xd0b => "Cortex-A76", 0xd0d => "Cortex-A77",
            0xd41 => "Cortex-A78", 0xd44 => "Cortex-X1", 0xd46 => "Cortex-A510", 0xd47 => "Cortex-A710", 0xd48 => "Cortex-X2", 0xd4b => "Cortex-A78C", 0xd4d => "Cortex-A715", 0xd4e => "Cortex-X3", 0xd80 => "Cortex-A520", 0xd81 => "Cortex-A720", 0xd82 => "Cortex-X4",
            0xd0c => "Neoverse-N1", 0xd40 => "Neoverse-V1", 0xd49 => "Neoverse-N2", 0xd4f => "Neoverse-V2", _ => return None,
        },
        (0x61, 0x22 | 0x23) => "Apple M1", (0x61, 0x24 | 0x25) => "Apple M1 Pro", (0x61, 0x28 | 0x29) => "Apple M1 Max", (0x61, 0x32 | 0x33) => "Apple M2", (0x61, 0x34 | 0x35) => "Apple M2 Pro", (0x61, 0x38 | 0x39) => "Apple M2 Max",
        _ => return None,
    });
    let hex = |l: &str| u32::from_str_radix(l.split_once(':')?.1.trim().trim_start_matches("0x"), 16).ok();
    let (mut maker, mut found) = (0, Vec::<(&str, usize)>::new());
    for l in t.lines() {
        if l.starts_with("CPU implementer") { maker = hex(l)? }
        if l.starts_with("CPU part") { let n = name(maker, hex(l)?)?; match found.iter_mut().find(|f| f.0 == n) { Some(f) => f.1 += 1, None => found.push((n, 1)) } }
    }
    if found.len() < 2 { return found.first().map(|f| f.0.to_string()) }
    Some(found.iter().map(|f| format!("{} x {}", f.1, f.0)).collect::<Vec<_>>().join(", "))
}
fn hex(p: &str) -> Option<u32> { u32::from_str_radix(read(p)?.trim_start_matches("0x"), 16).ok() }
/// The list of names every Linux has: "1002  Advanced..." and below it "\t7590  Navi 44 [Radeon RX 9060 XT]"
fn from_list(t: &str, maker: u32, device: u32) -> Option<String> {
    let m = format!("{maker:04x}  ");
    let part = if t.starts_with(&m) { t } else { &t[t.find(&format!("\n{m}"))? + 1..] };
    let d = format!("\t{device:04x}  ");
    let name = part.lines().skip(1).take_while(|l| l.starts_with(['\t', '#'])).find_map(|l| l.strip_prefix(&d))?;
    Some(name.rsplit_once('[').and_then(|x| x.1.split_once(']')).map_or(name, |x| x.0).trim().to_string())
}
/// Folders of the graphics cards: as the graphics part of the kernel knows them, else (a card without a driver) from everything that is plugged in
fn card_folders() -> Vec<String> {
    let digits = |r: &str| r.bytes().all(|b| b.is_ascii_digit());
    let l: Vec<String> = list("/sys/class/drm").iter().filter(|n| n.strip_prefix("card").is_some_and(digits)).map(|n| format!("/sys/class/drm/{n}/device")).filter(|d| at(&format!("{d}/vendor")).exists()).collect();
    if !l.is_empty() { return l }
    list("/sys/bus/pci/devices").iter().map(|n| format!("/sys/bus/pci/devices/{n}")).filter(|d| read(&format!("{d}/class")).is_some_and(|c| c.starts_with("0x03"))).collect()
}
fn cards() -> Vec<String> {
    let mut names_of_all: Option<Option<String>> = None;
    const SHARE: [&str; 2] = ["/usr/share", "/run/current-system/sw/share"]; // the second is NixOS
    let mut all: Vec<(u64, String)> = card_folders().iter().filter_map(|d| {
        let (maker, device) = (hex(&format!("{d}/vendor"))?, hex(&format!("{d}/device"))?);
        let memory = read(&format!("{d}/mem_info_vram_total")).and_then(|t| t.parse::<u64>().ok()).unwrap_or(0);
        // AMD's own list tells apart what the big one puts together ("RX 9060 XT" and its sisters have one number)
        let amd = || { let r = hex(&format!("{d}/revision"))?; SHARE.iter().find_map(|s| read(&format!("{s}/libdrm/amdgpu.ids")))?.lines().find_map(|l| { let mut w = l.splitn(3, ',').map(str::trim); (u32::from_str_radix(w.next()?, 16).ok()? == device && u32::from_str_radix(w.next()?, 16).ok()? == r).then(|| w.next().map(String::from))? }) };
        // with two cards: the one in this place. The folder is called like the place on the board
        let nvidia = || {
            let model = |g: &str| field(&read(&format!("/proc/driver/nvidia/gpus/{g}/information"))?, "Model", ':');
            let l = list("/proc/driver/nvidia/gpus");
            if l.len() == 1 { return model(&l[0]) }
            model(fs::canonicalize(at(d)).ok()?.file_name()?.to_str()?)
        };
        let who = match maker { 0x1002 => "AMD", 0x10de => "NVIDIA", 0x8086 => "Intel", 0x15ad => "VMware", _ => "" };
        let name = match maker { 0x1002 => amd(), 0x10de => nvidia(), _ => None }
            .or_else(|| from_list(names_of_all.get_or_insert_with(|| SHARE.iter().find_map(|s| read(&format!("{s}/hwdata/pci.ids"))).or_else(|| read("/usr/share/misc/pci.ids"))).as_ref()?, maker, device))
            .or_else(|| (!who.is_empty()).then(|| format!("graphics ({maker:04x}:{device:04x})")))?; // no list with names here: the numbers, they can be looked up
        let name = if who.is_empty() || name.starts_with(who) { name } else { format!("{who} {name}") };
        Some((memory, if memory >= 2 << 30 { format!("{name} ({} GB)", (memory as f64 / (1u64 << 30) as f64).round()) } else { name }))
    }).collect();
    // the big card first, the processor's own graphics after it
    all.sort_by_key(|c| std::cmp::Reverse(c.0));
    all.into_iter().map(|c| c.1).collect()
}
fn driver() -> Option<String> {
    if let Some(v) = read("/sys/module/nvidia/version") { return Some(format!("NVIDIA {v}")) }
    if card_folders().is_empty() { return None }
    // Fedora, openSUSE and NixOS: the version is in the name of the file
    let file = || ["/run/opengl-driver/lib", "/usr/lib64", "/usr/lib"].iter().find_map(|d| names(d).find_map(|n| { let v = n.strip_prefix("libgallium-")?.strip_suffix(".so")?; v.starts_with(|c: char| c.is_ascii_digit()).then(|| v.split('-').next().map(String::from))? }));
    let v = ["vulkan-radeon", "mesa", "mesa-vulkan-drivers", "libgl1-mesa-dri"].iter().find_map(|p| version(p)).or_else(file)?;
    let fast = fs::symlink_metadata(at("/usr/lib/glibc-hwcaps/x86-64-v3/libvulkan_radeon.so")).is_ok() && read("/usr/lib/floppaos/radv/made-for").is_some();
    Some(format!("Mesa {v}{}", if fast { ", faster build" } else { "" }))
}
fn gb(kb: u64) -> String { format!("{:.2} GiB", kb as f64 / 1048576.0) }
fn memory(t: &str) -> (Option<Value>, Option<Value>) {
    let n = |k: &str| field(t, k, ':')?.split_whitespace().next()?.parse::<u64>().ok();
    let part = |all: Option<u64>, left: Option<u64>| all.filter(|a| *a > 0).zip(left).map(|(all, left)| Value::Used(all.saturating_sub(left), all, String::new()));
    (part(n("MemTotal"), n("MemAvailable")), part(n("SwapTotal"), n("SwapFree")))
}
#[cfg(not(target_pointer_width = "64"))]
compile_error!("the layout of Stat below is that of 64-bit Linux");
#[repr(C)]
struct Stat { bsize: u64, frsize: u64, blocks: u64, bfree: u64, bavail: u64, rest: [u64; 16] }
#[repr(C)]
struct Size { rows: u16, columns: u16, x: u16, y: u16 }
unsafe extern "C" {
    fn statvfs(path: *const c_char, out: *mut Stat) -> c_int;
    fn ioctl(fd: c_int, what: c_ulong, ...) -> c_int;
    fn getsockopt(fd: c_int, level: c_int, name: c_int, value: *mut c_void, len: *mut u32) -> c_int;
    fn geteuid() -> u32;
}
fn space(path: &CStr) -> Option<(u64, u64)> {
    let mut s = Stat { bsize: 0, frsize: 0, blocks: 0, bfree: 0, bavail: 0, rest: [0; 16] };
    if unsafe { statvfs(path.as_ptr(), &mut s) } != 0 || s.blocks == 0 { return None }
    let kb = |n: u64| (n as u128 * s.frsize as u128 / 1024) as u64;
    Some((kb(s.blocks.saturating_sub(s.bfree)), kb(s.blocks)))
}
fn drive() -> Option<Value> {
    let t = read("/proc/mounts").unwrap_or_default();
    let kind = |place: &str| t.lines().filter_map(|l| { let mut w = l.split(' ').skip(1); (w.next() == Some(place)).then(|| w.next())? }).next_back();
    // Fedora Silverblue and its family: / is a small fixed picture of the system that is always full, the drive itself is at /sysroot
    let (path, kind) = match (kind("/"), kind("/sysroot")) { (Some("overlay" | "composefs" | "erofs"), Some(k)) => (c"/sysroot", Some(k)), (k, _) => (c"/", k) };
    let (used, all) = space(path)?;
    Some(Value::Used(used, all, kind.map_or(String::new(), |k| format!(" - {k}"))))
}
/// Laptops. Mice and headsets with a battery say "Device" about themselves and are left out
fn batteries() -> Vec<String> {
    list("/sys/class/power_supply").iter().map(|n| format!("/sys/class/power_supply/{n}")).filter(|d| read(&format!("{d}/type")).as_deref() == Some("Battery") && read(&format!("{d}/scope")).as_deref() != Some("Device")).filter_map(|d| {
        let n: u32 = read(&format!("{d}/capacity"))?.parse().ok()?;
        Some(format!("{}%{}", n.min(100), match read(&format!("{d}/status")).as_deref() { Some("Charging") => ", charging", Some("Discharging") => ", in use", Some("Full") => ", full", Some("Not charging") => ", plugged in", _ => "" }))
    }).collect()
}
/// What the screen says about itself (EDID): four places of 18 bytes, the one with FC holds the name
fn screen_name(edid: &[u8]) -> Option<String> {
    (0..4).filter_map(|i| edid.get(54 + i * 18..72 + i * 18)).find(|d| d[..4] == [0, 0, 0, 0xfc]).map(|d| d[5..].iter().take_while(|b| **b != 10).map(|b| if (32..127).contains(b) { *b as char } else { ' ' }).collect::<String>().trim().to_string()).filter(|n| !n.is_empty())
}
fn screens() -> Vec<(String, String)> {
    list("/sys/class/drm").iter().filter(|n| n.contains('-')).filter(|n| read(&format!("/sys/class/drm/{n}/enabled")).as_deref() == Some("enabled")).filter_map(|n| {
        let size = read(&format!("/sys/class/drm/{n}/modes"))?.lines().next()?.to_string();
        let name = fs::read(at(&format!("/sys/class/drm/{n}/edid"))).ok().and_then(|e| screen_name(&e));
        Some((name.map_or("Display".into(), |x| format!("Display ({x})")), size))
    }).collect()
}
/// The name of a program that runs. The kernel keeps 15 letters of it
fn comm(p: &str) -> Option<String> {
    let (mut b, mut n) = ([0; 32], 0);
    if let Ok(mut f) = fs::File::open(at(&format!("/proc/{p}/comm"))) { n = f.read(&mut b).ok()? }
    Some(String::from_utf8_lossy(&b[..n]).trim().to_string()).filter(|c| !c.is_empty())
}
/// "gnome-terminal-" -> gnome-terminal, ".kitty-wrapped" (NixOS) -> kitty, "tmux: server" -> tmux
fn plain_name(p: &str, name: String) -> String {
    let long = || fs::read_link(at(&format!("/proc/{p}/exe"))).ok()?.file_name()?.to_str().filter(|l| l.starts_with(&name)).map(String::from);
    let full = if name.len() == 15 { long().unwrap_or(name) } else { name };
    let full = full.split(':').next().unwrap_or("");
    let full = full.strip_prefix('.').map_or(full, |w| w.rfind("-w").filter(|i| "-wrapped".starts_with(&w[*i..])).map_or(w, |i| &w[..i]));
    full.trim_end_matches("-server").trim_end_matches("-agent").trim_end_matches('-').into()
}
/// The shell this was started from, and the window around it: up the line of parents. What still hangs on our own terminal line (tty) is not the window
fn around() -> (Option<String>, Option<String>) {
    const SHELLS: [&str; 15] = ["bash", "zsh", "fish", "sh", "dash", "nu", "ash", "ksh", "mksh", "tcsh", "csh", "elvish", "xonsh", "osh", "pwsh"];
    // between shell and window, or no window at all
    let between = |n: &str| SHELLS.contains(&n) || ["su", "sudo", "sudo-rs", "doas", "run0", "login"].contains(&n);
    const NONE: [&str; 11] = ["systemd", "init", "sshd", "sshd-session", "sshd-auth", "dropbear", "agetty", "getty", "crond", "conmon", "containerd-shim"];
    let (mut here, mut own) = ("self".to_string(), None);
    let (mut shell, mut terminal) = (None, None);
    for step in 0..24 {
        let Some(t) = read(&format!("/proc/{here}/stat")) else { break };
        let mut w = t.rfind(')').map_or("", |i| &t[i + 1..]).split_whitespace().skip(1);
        let (parent, tty) = (w.next().map(String::from), w.nth(2).map(String::from));
        if step == 0 { own = tty.filter(|t| t != "0") }
        else if terminal.is_none() && own.is_some() && tty.is_some() && own != tty && comm(&here).is_some_and(|n| !between(&n)) { terminal = comm(&here).map(|n| plain_name(&here, n)); break }
        let Some(parent) = parent.filter(|p| p != "0" && p != "1") else { break };
        let name = comm(&parent).map(|n| plain_name(&parent, n)).unwrap_or_default();
        if shell.is_none() && SHELLS.contains(&name.as_str()) { shell = Some(version(&name).map_or(name.clone(), |v| format!("{name} {v}"))) }
        else if own.is_none() && shell.is_some() && !between(&name) { terminal = Some(name); break }
        here = parent;
    }
    (shell, terminal.filter(|t| !t.is_empty() && !NONE.contains(&t.as_str())))
}
fn desktop() -> Option<String> {
    const KNOWN: [(&str, &str); 19] = [("KDE", ""), ("Budgie", "Budgie"), ("X-Cinnamon", "Cinnamon"), ("Cinnamon", "Cinnamon"), ("Pantheon", "Pantheon"), ("Unity", "Unity"), ("GNOME", "GNOME"), ("XFCE", "Xfce"), ("MATE", "MATE"), ("LXQt", "LXQt"), ("LXDE", "LXDE"), ("COSMIC", "COSMIC"), ("Hyprland", "Hyprland"), ("sway", "Sway"), ("niri", "niri"), ("labwc", "labwc"), ("Deepin", "Deepin"), ("DDE", "Deepin"), ("Enlightenment", "Enlightenment")];
    let d = env::var("XDG_CURRENT_DESKTOP").ok().filter(|d| !d.is_empty())?;
    // "ubuntu:GNOME", "Budgie:GNOME": several names, the one of the desktop itself comes before the one it is built on
    let d = d.split(':').find_map(|n| KNOWN.iter().find(|k| k.0.eq_ignore_ascii_case(n))).map_or_else(|| d.split(':').rfind(|n| !n.is_empty()).unwrap_or("").to_string(), |k| if k.0 == "KDE" { "KDE".into() } else { k.1.into() });
    let with = |n: &str, v: Option<String>| v.map_or(n.into(), |v| format!("{n} {v}"));
    let plasma = || ["/usr/share", "/run/current-system/sw/share"].iter().flat_map(|s| ["wayland-sessions/plasma.desktop", "xsessions/plasmax11.desktop", "xsessions/plasma.desktop"].map(|f| format!("{s}/{f}"))).find_map(|f| field(&read(&f)?, "X-KDE-PluginInfo-Version", '='));
    Some(match d.as_str() { "" => return None, "KDE" => with("KDE Plasma", version("plasma-workspace").or_else(plasma)), "GNOME" => with("GNOME", version("gnome-shell")), _ => d })
}
fn floppa_desktop(d: String) -> String {
    // our own taskbar, tray, start menu and so on, which stand on Plasma
    if version("floppaos-tasks").is_some() && version("floppaos-startmenu").is_some() { format!("Floppa Desktop on {d}") } else { d }
}
/// Who draws the windows: the one at the other end of Wayland's connection, else the one that runs, by the name of its program
fn windows_by() -> Option<&'static str> {
    const KNOWN: [(&str, &str); 39] = [("kwin_wayland", "KWin"), ("kwin_wayland_wr", "KWin"), ("kwin_x11", "KWin"), ("gnome-shell", "Mutter"), ("Hyprland", "Hyprland"), ("sway", "Sway"), ("niri", "niri"), ("labwc", "labwc"), ("xfwm4", "Xfwm"), ("cosmic-comp", "COSMIC"), ("cinnamon", "Muffin"), ("marco", "Marco"), ("metacity", "Metacity"), ("gala", "Gala"), ("budgie-wm", "Budgie"), ("openbox", "Openbox"),
        ("i3", "i3"), ("bspwm", "bspwm"), ("awesome", "awesome"), ("dwm", "dwm"), ("dwl", "dwl"), ("herbstluftwm", "herbstluftwm"), ("qtile", "Qtile"), ("icewm", "IceWM"), ("fluxbox", "Fluxbox"), ("river", "river"), ("wayfire", "Wayfire"), ("weston", "Weston"), ("leftwm", "LeftWM"), ("spectrwm", "spectrwm"), ("enlightenment", "Enlightenment"), ("mutter", "Mutter"), ("miriway", "Miriway"), ("phoc", "phoc"), ("compiz", "Compiz"), ("fvwm3", "FVWM"), ("wmaker", "Window Maker"), ("swayfx", "SwayFX"), ("mangowc", "MangoWC")];
    let known = |p: &str| { let c = comm(p)?; let c = if c.starts_with('.') { plain_name(p, c) } else { c }; KNOWN.iter().find(|k| k.0.eq_ignore_ascii_case(&c)).map(|k| k.1) };
    if let Some(n) = wayland_process().and_then(|p| known(&p.to_string())) { return Some(n) }
    // the one of the person, not the one of the log-in screen
    let me = unsafe { geteuid() };
    fs::read_dir(at("/proc")).ok()?.flatten().filter_map(|e| { let n = e.file_name(); let p = n.to_str().filter(|n| n.bytes().all(|b| b.is_ascii_digit()))?; known(p).filter(|_| me == 0 || e.metadata().is_ok_and(|m| m.uid() == me)) }).next()
}
/// Connects to the one who draws the windows, says nothing, and asks the kernel who it is. Saves the look at every program that runs
fn wayland_process() -> Option<i32> {
    if other_root().is_some() { return None }
    let s = UnixStream::connect(Path::new(&env::var_os("XDG_RUNTIME_DIR")?).join(env::var_os("WAYLAND_DISPLAY").filter(|d| !d.as_bytes().is_empty())?)).ok()?;
    let (mut who, mut len) = ([0i32; 3], 12u32); // process, user, group
    (unsafe { getsockopt(s.as_raw_fd(), 1, 17, who.as_mut_ptr().cast(), &mut len) } == 0 && who[0] > 0).then_some(who[0])
}
fn game_mode() -> Option<String> {
    if !at("/usr/lib/floppaos/gamemode").exists() { return None }
    if at("/etc/floppaos/gamemode-off").exists() { return Some("off".into()) }
    let t = read("/run/floppaos-gamemode/status").unwrap_or_default();
    Some(t.strip_prefix("{\"game\":\"").and_then(|r| r.split('"').next()).map_or("ready".into(), |g| format!("on for {g}")))
}
fn proton() -> Option<String> {
    let t = fs::read_to_string(Path::new(&env::var_os("HOME")?).join(".local/share/Steam/compatibilitytools.d/FloppaOS-GE-Proton/version")).ok()?;
    t.split_whitespace().last().map(String::from)
}

pub fn all() -> Vec<(String, Value)> {
    let (shell, terminal) = around();
    let up = read("/proc/uptime").and_then(|t| t.split(['.', ' ']).next()?.parse().ok()).map(time).filter(|t| !t.is_empty());
    let (memory, swap) = read("/proc/meminfo").map_or((None, None), |t| memory(&t));
    let (mut desk, mut wm) = (desktop().map(floppa_desktop), windows_by().map(String::from));
    // Sway, Hyprland and so on are both: one line is enough
    let same = desk.is_some() && desk == wm;
    if same { let n = wm.take().unwrap_or_default(); desk = None; wm = Some(version(&n.to_lowercase()).map_or(n.clone(), |v| format!("{n} {v}"))) }
    let on = match env::var("XDG_SESSION_TYPE").as_deref() { Ok("wayland") => " (Wayland)", Ok("x11") => " (X11)", _ => "" };
    for l in [&mut desk, &mut wm].into_iter().take(if same { 2 } else { 1 }).flatten() { *l += on }
    let mut l: Vec<(String, Value)> = vec![];
    let mut add = |k: &str, v: Option<String>| if let Some(v) = v { l.push((k.into(), Value::Text(v))) };
    add("OS", system()); add("Computer", read("/proc/device-tree/model")); add("Kernel", read("/proc/sys/kernel/osrelease").map(|k| format!("Linux {k}"))); add("Uptime", up); add("Packages", packages::count()); add("Shell", shell);
    for (k, v) in screens() { add(&k, Some(v)) }
    add("Desktop", desk); add("Window Manager", wm); add("Terminal", terminal); add("CPU", processor());
    for c in cards() { add("GPU", Some(c)) }
    add("Driver", driver());
    for (k, v) in [("Memory", memory), ("Swap", swap), ("Disk (/)", drive())] { if let Some(v) = v { l.push((k.into(), v)) } }
    let mut add = |k: &str, v: Option<String>| if let Some(v) = v { l.push((k.into(), Value::Text(v))) };
    for b in batteries() { add("Battery", Some(b)) }
    add("Proton", proton()); add("Game Mode", game_mode());
    l
}
/// Name of the person and of the PC. Containers and cron say no name: then it stands in the list of users
pub fn who() -> (String, String) {
    let listed = || { let me = unsafe { geteuid() }.to_string(); read("/etc/passwd")?.lines().find_map(|l| { let w: Vec<&str> = l.split(':').collect(); (w.get(2) == Some(&me.as_str())).then(|| w[0].to_string()) }) };
    let user = ["USER", "LOGNAME"].iter().find_map(|k| env::var(k).ok().filter(|u| !u.is_empty())).or_else(listed).unwrap_or_default();
    (clean(&user), clean(&read("/proc/sys/kernel/hostname").unwrap_or_default()))
}
/// How wide the terminal is
pub fn columns() -> Option<usize> {
    let mut s = Size { rows: 0, columns: 0, x: 0, y: 0 };
    (unsafe { ioctl(1, 0x5413, &mut s) } == 0 && s.columns > 0).then_some(s.columns as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_from_the_list() {
        let t = "# x\n1002  Advanced Micro Devices, Inc.\n\t7590  Navi 44 [Radeon RX 9060 XT]\n\t\t1da2 1  Sub\n\t164e  Raphael\n8086  Intel\n\t7590  Wrong\n";
        assert_eq!((from_list(t, 0x1002, 0x7590).as_deref(), from_list(t, 0x1002, 0x164e).as_deref(), from_list(t, 0x1002, 1)), (Some("Radeon RX 9060 XT"), Some("Raphael"), None));
    }
    #[test]
    fn a_screens_name() {
        let mut e = vec![0u8; 128]; e[72..77].copy_from_slice(&[0, 0, 0, 0xfc, 0]); e[77..90].copy_from_slice(b"MO27Q28G\n    ");
        assert_eq!((screen_name(&e).as_deref(), screen_name(&e[..60])), (Some("MO27Q28G"), None));
    }
    #[test]
    fn times() { assert_eq!((time(59), time(3700), time(90061)), ("".into(), "1 h 1 min".into(), "1 d 1 h 1 min".into())) }
    #[test]
    fn fields() { assert_eq!((field("A=1\nNAME=\"B c\"", "NAME", '='), field("x : y", "x", ':'), field("x :", "x", ':')), (Some("B c".into()), Some("y".into()), None)) }
    #[test]
    fn thread_ranges() { assert_eq!((in_ranges("0-7,16-23"), in_ranges("0"), in_ranges("3-1"), in_ranges("x")), (Some(16), Some(1), None, None)) }
    #[test]
    fn nothing_steers_the_terminal() {
        assert_eq!(clean("a\x1b]0;x\x07b\u{9b}31mc\r\n\u{202e}d\u{7f}"), "a]0;xb31mcd");
        assert_eq!(Value::Used(1, 2, "\x1b[2Jx".into()).show(false), "0.00 GiB / 0.00 GiB (50%)[2Jx");
        assert_eq!(clean(&"x".repeat(5000)).len(), 200);
    }
    #[test]
    fn names_of_programs() {
        for (from, to) in [("gnome-terminal-", "gnome-terminal"), (".kitty-wrapped", "kitty"), (".alacritty-wra", "alacritty"), ("tmux: server", "tmux"), ("ptyxis-agent", "ptyxis"), ("konsole", "konsole"), ("floppa-terminal", "floppa-terminal")] { assert_eq!(plain_name("none", from.into()), to) }
    }
}
