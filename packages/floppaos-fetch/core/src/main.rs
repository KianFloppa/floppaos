// Floppa Fetch: what is in this PC, next to the Floppa cat. Only the standard library: everything is read from files, no other program is
// started. Works on every Linux; on FloppaOS it also knows Game Mode, Proton and the graphics driver. SPDX-License-Identifier: GPL-3.0-or-later
//   floppafetch              the picture and the list (only the list when it is not a terminal, or with NO_COLOR)
//   floppafetch --plain      only the list
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::{env, fs};

static CAT: &[u8] = include_bytes!("cat.bin"); // columns, rows, then for each place the letter (0: none) and its red, green and blue. Made by art/make.py
const INK: &str = "\x1b[38;2;255;154;46m\x1b[1m";

fn root() -> PathBuf { env::var_os("FLOPPAFETCH_ROOT").map_or("/".into(), PathBuf::from) }
fn at(p: &str) -> PathBuf { root().join(p.trim_start_matches('/')) }
fn read(p: &str) -> Option<String> { fs::read(at(p)).ok().map(|b| String::from_utf8_lossy(&b).trim().to_string()).filter(|t| !t.is_empty()) }
fn list(p: &str) -> Vec<String> { let mut l: Vec<String> = fs::read_dir(at(p)).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect(); l.sort(); l }
/// KEY="value" or "key : value"
fn field(t: &str, key: &str, by: char) -> Option<String> { t.lines().find_map(|l| { let (k, v) = l.split_once(by)?; (k.trim() == key).then(|| v.trim().trim_matches('"').to_string()) }).filter(|v| !v.is_empty()) }

fn system() -> Option<String> {
    let t = read("/etc/os-release").or_else(|| read("/usr/lib/os-release"))?;
    let name = field(&t, "PRETTY_NAME", '=').or_else(|| field(&t, "NAME", '='))?;
    Some(match read("/usr/share/floppaos/version") { Some(v) => format!("FloppaOS {v}"), None => name })
}
fn time(secs: u64) -> String {
    let (d, h, m) = (secs / 86400, secs / 3600 % 24, secs / 60 % 60);
    [(d, "d"), (h, "h"), (m, "min")].iter().filter(|x| x.0 > 0).map(|x| format!("{} {}", x.0, x.1)).collect::<Vec<_>>().join(" ")
}
fn processor() -> Option<String> {
    let t = read("/proc/cpuinfo")?;
    let name = field(&t, "model name", ':')?;
    let name = name.split(" with ").next()?.split(" @ ").next()?.replace("(R)", "").replace("(TM)", "");
    // "AMD Ryzen 5 7500F 6-Core Processor": how many cores stands behind it anyway
    let words: Vec<&str> = name.split_whitespace().filter(|w| *w != "Processor" && *w != "CPU" && !w.ends_with("-Core")).collect();
    let threads = t.lines().filter(|l| l.starts_with("processor")).count();
    let cores = field(&t, "cpu cores", ':').and_then(|c| c.parse::<usize>().ok()).filter(|c| *c <= threads);
    Some(format!("{} ({})", words.join(" "), cores.map_or(format!("{threads} threads"), |c| format!("{c} cores, {threads} threads"))))
}
fn hex(p: &str) -> Option<u32> { u32::from_str_radix(read(p)?.trim_start_matches("0x"), 16).ok() }
/// The list of names every Linux has: "1002  Advanced..." and below it "\t7590  Navi 44 [Radeon RX 9060 XT]"
fn from_list(t: &str, maker: u32, device: u32) -> Option<String> {
    let (m, d) = (format!("{maker:04x}  "), format!("\t{device:04x}  "));
    let name = t.lines().skip_while(|l| !l.starts_with(&m)).skip(1).take_while(|l| l.starts_with('\t') || l.starts_with('#')).find_map(|l| l.strip_prefix(&d))?;
    Some(name.rsplit_once('[').and_then(|x| x.1.split_once(']')).map_or(name, |x| x.0).trim().to_string())
}
fn cards() -> Vec<String> {
    let mut all: Vec<(u64, String)> = list("/sys/class/drm").iter().filter(|n| n.strip_prefix("card").is_some_and(|r| r.bytes().all(|b| b.is_ascii_digit()))).filter_map(|n| {
        let d = format!("/sys/class/drm/{n}/device");
        let (maker, device) = (hex(&format!("{d}/vendor"))?, hex(&format!("{d}/device"))?);
        let memory = read(&format!("{d}/mem_info_vram_total")).and_then(|t| t.parse::<u64>().ok()).unwrap_or(0);
        // AMD's own list tells apart what the big one puts together ("RX 9060 XT" and its sisters have one number)
        let amd = || { let r = hex(&format!("{d}/revision"))?; read("/usr/share/libdrm/amdgpu.ids")?.lines().find_map(|l| { let mut w = l.splitn(3, ',').map(str::trim); (u32::from_str_radix(w.next()?, 16).ok()? == device && u32::from_str_radix(w.next()?, 16).ok()? == r).then(|| w.next().map(String::from))? }) };
        let nvidia = || list("/proc/driver/nvidia/gpus").iter().find_map(|g| field(&read(&format!("/proc/driver/nvidia/gpus/{g}/information"))?, "Model", ':'));
        let who = match maker { 0x1002 => "AMD", 0x10de => "NVIDIA", 0x8086 => "Intel", _ => "" };
        let name = match maker { 0x1002 => amd(), 0x10de => nvidia(), _ => None }.or_else(|| from_list(&read("/usr/share/hwdata/pci.ids").or_else(|| read("/usr/share/misc/pci.ids"))?, maker, device))?;
        let name = if who.is_empty() || name.starts_with(who) { name } else { format!("{who} {name}") };
        Some((memory, if memory >= 2 << 30 { format!("{name} ({} GB)", (memory as f64 / (1u64 << 30) as f64).round()) } else { name }))
    }).collect();
    // the big card first, the processor's own graphics after it
    all.sort_by_key(|c| std::cmp::Reverse(c.0));
    all.into_iter().map(|c| c.1).collect()
}
/// Arch and its family keep a folder for each package, Debian's one list, others are left out
fn packages() -> Option<String> {
    let n = list("/var/lib/pacman/local").iter().filter(|n| n.contains('-')).count();
    if n > 0 { return Some(format!("{n}")) }
    read("/var/lib/dpkg/status").map(|t| t.lines().filter(|l| *l == "Status: install ok installed").count().to_string())
}
/// "vulkan-radeon-1:26.3.3-1" -> 26.3.3
fn version(package: &str) -> Option<String> {
    list("/var/lib/pacman/local").iter().find_map(|n| { let v = n.strip_prefix(package)?.strip_prefix('-')?; (v.matches('-').count() == 1 && v.starts_with(|c: char| c.is_ascii_digit())).then(|| v.rsplit_once('-').unwrap().0.rsplit(':').next().unwrap().to_string()) })
}
fn driver() -> Option<String> {
    if let Some(v) = read("/sys/module/nvidia/version") { return Some(format!("NVIDIA {v}")) }
    let v = version("vulkan-radeon").or_else(|| version("mesa"))?;
    let fast = fs::symlink_metadata(at("/usr/lib/glibc-hwcaps/x86-64-v3/libvulkan_radeon.so")).is_ok() && read("/usr/lib/floppaos/radv/made-for").is_some();
    Some(format!("Mesa {v}{}", if fast { ", faster build" } else { "" }))
}
fn gb(kb: u64) -> String { format!("{:.2} GiB", kb as f64 / 1048576.0) }
fn part(used: u64, all: u64) -> String { let p = used * 100 / all.max(1); format!("{} / {} (\x1b[{}m{p}%\x1b[0m)", gb(used), gb(all), if p < 50 { 32 } else if p < 80 { 33 } else { 31 }) }
fn memory() -> Option<String> {
    let t = read("/proc/meminfo")?;
    let n = |k: &str| field(&t, k, ':')?.split_whitespace().next()?.parse::<u64>().ok();
    let all = n("MemTotal")?;
    Some(part(all.saturating_sub(n("MemAvailable")?), all))
}
#[repr(C)]
struct Stat { bsize: u64, frsize: u64, blocks: u64, bfree: u64, bavail: u64, rest: [u64; 16] }
unsafe extern "C" { fn statvfs(path: *const std::ffi::c_char, out: *mut Stat) -> i32; }
fn drive() -> Option<String> {
    let mut s = Stat { bsize: 0, frsize: 0, blocks: 0, bfree: 0, bavail: 0, rest: [0; 16] };
    if unsafe { statvfs(c"/".as_ptr(), &mut s) } != 0 || s.blocks == 0 { return None }
    let kind = read("/proc/mounts").and_then(|t| t.lines().filter_map(|l| { let w: Vec<&str> = l.split(' ').collect(); (w.get(1) == Some(&"/")).then(|| w[2].to_string()) }).next_back());
    Some(part((s.blocks - s.bfree) * s.frsize / 1024, s.blocks * s.frsize / 1024) + &kind.map_or(String::new(), |k| format!(" - {k}")))
}
fn swap() -> Option<String> {
    let t = read("/proc/meminfo")?;
    let n = |k: &str| field(&t, k, ':')?.split_whitespace().next()?.parse::<u64>().ok();
    n("SwapTotal").filter(|a| *a > 0).map(|a| part(a.saturating_sub(n("SwapFree").unwrap_or(a)), a))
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
/// The shell this was started from, and the window around it: up the line of parents
fn around() -> (Option<String>, Option<String>) {
    let mut at_ = "self".to_string();
    let (mut shell, mut terminal) = (None, None);
    for _ in 0..12 {
        let Some(t) = read(&format!("/proc/{at_}/stat")) else { break };
        let Some(parent) = t.rfind(')').and_then(|i| t[i + 1..].split_whitespace().nth(1)).map(String::from) else { break };
        if parent == "0" || parent == "1" { break }
        let name = read(&format!("/proc/{parent}/comm")).unwrap_or_default();
        if shell.is_none() && ["bash", "zsh", "fish", "sh", "dash", "nu"].contains(&name.as_str()) { shell = Some(version(&name).map_or(name.clone(), |v| format!("{name} {v}"))) }
        else if shell.is_some() && !["su", "sudo", "login", "systemd", "bash", "sh"].contains(&name.as_str()) { terminal = Some(name); break }
        at_ = parent;
    }
    (shell, terminal)
}
fn desktop() -> Option<String> {
    let d = env::var("XDG_CURRENT_DESKTOP").ok().filter(|d| !d.is_empty())?;
    let d = d.split(':').next_back()?.to_string();
    let d = if d == "KDE" { version("plasma-workspace").map_or("KDE Plasma".into(), |v| format!("KDE Plasma {v}")) } else { d };
    // our own taskbar, tray, start menu and so on, which stand on Plasma
    let d = if version("floppaos-tasks").is_some() && version("floppaos-startmenu").is_some() { format!("Floppa Desktop on {d}") } else { d };
    Some(match env::var("XDG_SESSION_TYPE").as_deref() { Ok("wayland") => format!("{d} (Wayland)"), Ok("x11") => format!("{d} (X11)"), _ => d })
}
/// Who draws the windows: the one that runs, by the name of its program
fn windows_by() -> Option<String> {
    const KNOWN: [(&str, &str); 9] = [("kwin_wayland", "KWin"), ("kwin_x11", "KWin"), ("gnome-shell", "Mutter"), ("Hyprland", "Hyprland"), ("sway", "Sway"), ("niri", "niri"), ("labwc", "labwc"), ("xfwm4", "Xfwm"), ("cosmic-comp", "COSMIC")];
    list("/proc").iter().filter(|p| p.bytes().all(|b| b.is_ascii_digit())).find_map(|p| { let c = read(&format!("/proc/{p}/comm"))?; KNOWN.iter().find(|k| k.0 == c).map(|k| k.1.into()) })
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

fn facts() -> Vec<(String, String)> {
    let (shell, terminal) = around();
    let up = read("/proc/uptime").and_then(|t| t.split('.').next()?.parse().ok()).map(time).filter(|t| !t.is_empty());
    let mut l: Vec<(String, Option<String>)> = vec![];
    let mut add = |k: &str, v: Option<String>| l.push((k.into(), v));
    add("OS", system()); add("Kernel", read("/proc/sys/kernel/osrelease").map(|k| format!("Linux {k}"))); add("Uptime", up); add("Packages", packages()); add("Shell", shell);
    for (k, v) in screens() { add(&k, Some(v)) }
    add("Desktop", desktop()); add("Window Manager", windows_by()); add("Terminal", terminal); add("CPU", processor());
    for c in cards() { add("GPU", Some(c)) }
    add("Driver", driver()); add("Memory", memory()); add("Swap", swap()); add("Disk (/)", drive()); add("Proton", proton()); add("Game Mode", game_mode());
    l.into_iter().filter_map(|(k, v)| Some((k, v?.chars().filter(|c| !c.is_control() || *c == '\x1b').collect()))).collect()
}

fn cat() -> (usize, Vec<String>) {
    let (w, h) = (CAT[0] as usize, CAT[1] as usize);
    (w, (0..h).map(|r| {
        let mut line = String::from("\x1b[1m");
        for p in CAT[2 + r * w * 4..][..w * 4].chunks_exact(4) { if p[0] == 0 { line.push(' ') } else { line += &format!("\x1b[38;2;{};{};{}m{}", p[1], p[2], p[3], p[0] as char) } }
        line + "\x1b[0m"
    }).collect())
}

fn main() {
    let plain = env::args().any(|a| a == "--plain") || env::var_os("NO_COLOR").is_some() || !std::io::stdout().is_terminal() && !env::args().any(|a| a == "--color");
    let user = env::var("USER").unwrap_or_default();
    let host = read("/proc/sys/kernel/hostname").unwrap_or_default();
    let all = facts();
    let mut out = String::new();
    if plain {
        for (k, v) in &all { out += &format!("{k}: {}\n", ["\x1b[31m", "\x1b[32m", "\x1b[33m", "\x1b[0m"].iter().fold(v.clone(), |v, c| v.replace(c, ""))) }
    } else {
        let mut right = vec![format!("{INK}{user}\x1b[0m@{INK}{host}\x1b[0m"), "-".repeat(user.len() + host.len() + 1)];
        right.extend(all.iter().map(|(k, v)| format!("{INK}{k}\x1b[0m: {v}")));
        right.push(String::new());
        for bright in [40, 100] { right.push((0..8).map(|c| format!("\x1b[{}m   ", bright + c)).collect::<String>() + "\x1b[0m") }
        let (w, left) = cat();
        let (rows, top) = (left.len().max(right.len()), right.len().saturating_sub(left.len()) / 2);
        out.push('\n');
        for r in 0..rows {
            let l = r.checked_sub(top).and_then(|r| left.get(r)).cloned().unwrap_or(" ".repeat(w));
            out += &format!("  {l}   {}\n", right.get(r).map_or("", String::as_str));
        }
        out.push('\n');
    }
    let _ = std::io::stdout().write_all(out.as_bytes()); // a closed pipe is no error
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
}
