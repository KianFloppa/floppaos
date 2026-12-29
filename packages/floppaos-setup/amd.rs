// Graphics card (AMD and NVIDIA): which card and driver this PC has, whether Anti-Lag 2 is there, and the newest FSR for games.
//
// Newest FSR: games with FSR 3.1 or 4 load AMD's upscaler from a driver file that only Windows has. GE-Proton (a build of Steam's
// Proton, github.com/GloriousEggroll/proton-ge-custom) brings the newest one when PROTON_FSR4_UPGRADE=1 is set. The switch
//   - keeps the newest GE-Proton in Steam's own folder for such tools, always under the same name, so no game has to be changed
//     after an update,
//   - makes it Steam's choice for all Windows games that have no choice of their own,
//   - writes the variables into the settings file of that Proton, which it reads at every start of a game, so a change needs no
//     restart of the PC; PROTON_FSR4_UPGRADE is also set for everything else the user starts (other launchers).
// Nothing is ever put into a game's folder: anti-cheat programs check it.
// On an RTX card the same switch is for DLSS: PROTON_ENABLE_NGX_UPDATER=1 lets NVIDIA's own updater, a part of the driver, get the
// newest DLSS; games load it instead of the one they come with.
//
//   floppaos-amd             opens the page Graphics card in System Settings
//   floppaos-amd --facts | --quick    what that page shows, as JSON (--quick: only what changes while it is open)
//   floppaos-amd --status    the same facts as text
//   floppaos-amd --on | --off | --update    without a window (--update: weekly, floppaos-amd.timer)
//   floppaos-amd --antilag on|off    THE FINALS' own switch; waits until the game is closed, because it writes the file then
//   floppaos-amd --set-antilag on|off | --show-fsr on|off | --no-label | --use GAME    the page's other buttons
// SPDX-License-Identifier: GPL-3.0-or-later
use std::io::{Read, Write};
use std::os::unix::{fs::{MetadataExt, PermissionsExt}, process::CommandExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use std::{env, fs, thread};
#[path = "json.rs"]
mod json;
use json::{Json, list, quoted};

const TOOL: &str = "FloppaOS-GE-Proton";
const TITLE: &str = "GE-Proton, newest (FloppaOS)";
const FINALS: &str = "2073850";
/// Linux games whose Windows version is no way out: their anti-cheat (VAC) does not accept it through Proton
const STAY: [&str; 3] = ["730", "570", "440"];
// how a line is doing: green, yellow, red; None only informs
type Tone = Option<&'static str>;
const GOOD: Tone = Some("good");
const BETTER: Tone = Some("better");
const BAD: Tone = Some("bad");
type Row = (String, String, String, Tone);
type Done<T> = Result<T, String>;
fn row(a: &str, b: impl Into<String>, c: impl Into<String>, d: Tone) -> Row { (a.into(), b.into(), c.into(), d) }

fn home() -> PathBuf { PathBuf::from(env::var_os("HOME").unwrap_or_default()) }
fn conf() -> PathBuf { env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map_or_else(|| home().join(".config"), PathBuf::from) }
fn env_file() -> PathBuf { conf().join("environment.d/60-floppaos-fsr.conf") }
fn text(p: &Path) -> String { fs::read(p).map_or(String::new(), |b| String::from_utf8_lossy(&b).into_owned()) }
fn no(e: std::io::Error) -> String { e.to_string() }
/// What a program says, at most 20 seconds long
fn out(cmd: &[&str]) -> String {
    let Ok(mut job) = Command::new(cmd[0]).args(&cmd[1..]).env("LC_ALL", "C").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return String::new() };
    let mut pipe = job.stdout.take().unwrap();
    let said = thread::spawn(move || { let mut b = vec![]; let _ = pipe.read_to_end(&mut b); b });
    let end = Instant::now() + Duration::from_secs(20);
    while matches!(job.try_wait(), Ok(None)) {
        if Instant::now() > end { let _ = job.kill(); let _ = job.wait(); return String::new() }
        thread::sleep(Duration::from_millis(3));
    }
    String::from_utf8_lossy(&said.join().unwrap_or_default()).into_owned()
}

// ---------------------------------------------------------------- the card and its driver

fn word(c: char) -> bool { c.is_alphanumeric() || c == '_' }
/// RDNA generation: 4 (RX 9000), 3, 2, 1; 0: older; None: not known. By the name first: the driver's name for the chip has changed
/// between versions (NAVI44, GFX1200)
fn series(name: &str, chip: &str) -> Option<u8> {
    for (i, _) in name.match_indices("RX") {
        let n = name[i + 2..].trim_start();
        let digits = n.chars().take_while(char::is_ascii_digit).count();
        if name[..i].chars().next_back().is_some_and(word) || !(3..=4).contains(&digits) || n[digits..].chars().next().is_some_and(word) { continue }
        if digits == 3 { return Some(0) }   // RX 400, 500
        return match n.as_bytes()[0] { b'9' => Some(4), b'7' => Some(3), b'6' => Some(2), b'5' => Some(1), _ => None };
    }
    if let Some(n) = chip.strip_prefix("NAVI").filter(|n| n.len() > 1 && n.bytes().take(2).all(|b| b.is_ascii_digit())) { return Some(n.as_bytes()[0] - b'0').filter(|n| (1..=4).contains(n)) }
    let n = chip.strip_prefix("GFX")?;
    match n.get(..2)? { "12" => Some(4), "11" => Some(3), "10" => Some(if n[2..].starts_with('3') { 2 } else { 1 }), _ => None }
}
fn vulkan() -> &'static str {
    static T: OnceLock<String> = OnceLock::new();
    T.get_or_init(|| env::var_os("FLOPPAOS_VULKANINFO").map_or_else(|| out(&["vulkaninfo"]), |f| text(Path::new(&f))))
}
/// The text of each graphics card, and what stands before the first
fn parts(t: &str) -> Vec<String> {
    let mut all = vec![String::new()];
    for l in t.lines() {
        if l.strip_prefix("GPU").and_then(|l| l.strip_suffix(':')).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) { all.push(String::new()) } else { let a = all.last_mut().unwrap(); a.push_str(l); a.push('\n') }
    }
    all
}
fn value<'a>(part: &'a str, key: &str) -> Option<&'a str> { part.match_indices(key).find_map(|(i, _)| part[i + key.len()..].trim_start().strip_prefix('=')?.trim_start().lines().next()) }
fn version(t: &str) -> &str { &t[..t.bytes().take_while(|b| b.is_ascii_digit() || *b == b'.').count()] }
struct Card { name: String, mesa: String, antilag: bool, own: bool, series: Option<u8> }
/// The AMD card
fn card() -> Option<&'static Card> {
    static C: OnceLock<Option<Card>> = OnceLock::new();
    C.get_or_init(|| {
        let mut all = parts(vulkan());
        if all.len() > 1 { all.remove(0); }
        let mut best: Option<Card> = None;
        for p in &all {
            let Some(n) = value(p, "deviceName").filter(|n| n.contains("RADV")) else { continue };
            let chip = n.split_once("(RADV ").and_then(|x| x.1.split_once(')')).map_or("", |x| x.0);
            let name = n.split_once("(RADV").map_or(n, |x| x.0).trim();
            let c = Card { name: name.into(), mesa: value(p, "driverInfo").and_then(|d| d.strip_prefix("Mesa ")).map_or("", version).into(), antilag: p.contains("VK_AMD_anti_lag"), own: p.contains("DISCRETE"), series: series(name, chip) };
            if best.as_ref().is_none_or(|b| c.own && !b.own) { best = Some(c) }   // the graphics card before the one inside the processor
        }
        best
    }).as_ref()
}
/// The rows for an NVIDIA card, none without one
fn nvidia() -> &'static [Row] {
    static N: OnceLock<Vec<Row>> = OnceLock::new();
    N.get_or_init(|| {
        let said = out(&[&env::var("FLOPPAOS_NVIDIA").unwrap_or("/usr/lib/floppaos/nvidia-driver".into()), "--card"]);
        let kind = said.trim().split(' ').next().unwrap_or("");
        if kind != "new" && kind != "old" { return vec![] }
        for p in parts(vulkan()) {
            let (Some(name), Some(driver)) = (value(&p, "deviceName"), value(&p, "driverInfo").map(version).filter(|v| !v.is_empty())) else { continue };
            if !value(&p, "driverID").is_some_and(|d| d.starts_with("DRIVER_ID_NVIDIA_PROPRIETARY")) { continue }
            return vec![row("Graphics card", name.trim(), "Found", GOOD), row("Driver", "The newest one comes with Update FloppaOS.", format!("NVIDIA {driver}"), GOOD),
                if name.contains("RTX") { row("DLSS", "Games that have it show it in their own settings.", "Ready", GOOD) } else { row("DLSS", "Only RTX cards can do it. Use FSR in your games.", "Not possible", None) }];
        }
        if kind == "old" {
            return vec![row("Graphics card", "NVIDIA, older than GTX 16.", "Found", None),
                row("Driver", "NVIDIA's current driver no longer supports this card. The desktop works, games will not run well.", "Too old", BAD)];
        }
        let there = !out(&["pacman", "-Qq", "nvidia-utils"]).trim().is_empty();
        vec![row("Graphics card", "NVIDIA", "Found", GOOD), if there { row("Driver", "Installed, but not running yet. Restart the PC once. If this stays, run Update FloppaOS", "Restart needed", BETTER) }
            else { row("Driver", "Not installed yet. Connect the PC to the internet and restart it. You get a message when it is done", "Not there yet", BETTER) }]
    })
}
/// An RTX card that runs with NVIDIA's own driver: it can do DLSS
fn geforce() -> bool { let n = nvidia(); n.len() == 3 && n[2].0 == "DLSS" && n[0].1.contains("RTX") }

// ---------------------------------------------------------------- Steam

fn steam() -> Option<PathBuf> { [".local/share/Steam", ".steam/steam"].iter().map(|p| home().join(p)).find(|p| p.join("config").is_dir()).and_then(|p| fs::canonicalize(p).ok()) }
fn me() -> u32 { fs::metadata("/proc/self").map_or(0, |m| m.uid()) }
fn processes() -> impl Iterator<Item = PathBuf> { fs::read_dir("/proc").into_iter().flatten().flatten().filter(|p| p.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit())).map(|p| p.path()) }
fn steam_runs() -> bool { let me = me(); processes().any(|p| text(&p.join("comm")).trim() == "steam" && fs::metadata(&p).is_ok_and(|m| m.uid() == me)) }
fn steam_closed() -> Done<()> { if steam_runs() { Err("Close Steam first (Steam menu, Exit), then try again.".into()) } else { Ok(()) } }

/// Steam's text format, in order
#[derive(Clone, Debug, PartialEq)]
enum Vdf { Word(String), Tree(Tree) }
type Tree = Vec<(String, Vdf)>;
fn vdf_read(t: &str) -> Done<Tree> {
    let bad = || Err("Steam's settings file is not in order".to_string());
    let (b, mut i) = (t.as_bytes(), 0);
    let mut stack: Vec<(String, Tree)> = vec![(String::new(), vec![])];
    let mut key: Option<String> = None;
    while i < b.len() {
        match b[i] {
            b'"' => {
                let mut e = i + 1;
                while e < b.len() && b[e] != b'"' { e += if b[e] == b'\\' { 2 } else { 1 } }
                if e >= b.len() { i += 1; continue }
                let w = t[i + 1..e].to_string();
                i = e;
                match key.take() { None => key = Some(w), Some(k) => stack.last_mut().unwrap().1.push((k, Vdf::Word(w))) }
            }
            b'{' => { let Some(k) = key.take() else { return bad() }; stack.push((k, vec![])) }
            b'}' => {
                let (k, tree) = stack.pop().unwrap();
                if stack.is_empty() || key.is_some() { return bad() }
                stack.last_mut().unwrap().1.push((k, Vdf::Tree(tree)));
            }
            b'/' if b.get(i + 1) == Some(&b'/') => while i + 1 < b.len() && b[i + 1] != b'\n' { i += 1 },
            _ => {}
        }
        i += 1;
    }
    if stack.len() != 1 || key.is_some() { return bad() }
    Ok(stack.pop().unwrap().1)
}
fn vdf_write(tree: &Tree, depth: usize) -> String {
    let tab = "\t".repeat(depth);
    tree.iter().map(|(k, v)| match v { Vdf::Tree(v) => format!("{tab}\"{k}\"\n{tab}{{\n{}{tab}}}\n", vdf_write(v, depth + 1)), Vdf::Word(v) => format!("{tab}\"{k}\"\t\t\"{v}\"\n") }).collect()
}
fn sub<'a>(tree: &'a mut Tree, name: &str, make: bool) -> Option<&'a mut Tree> {
    let at = tree.iter().position(|(k, v)| k.eq_ignore_ascii_case(name) && matches!(v, Vdf::Tree(_))).or_else(|| make.then(|| { tree.push((name.into(), Vdf::Tree(vec![]))); tree.len() - 1 }))?;
    if let Vdf::Tree(t) = &mut tree[at].1 { Some(t) } else { None }
}
fn mapping(tree: &mut Tree, make: bool) -> Option<&mut Tree> { ["InstallConfigStore", "Software", "Valve", "Steam", "CompatToolMapping"].iter().try_fold(tree, |t, n| sub(t, n, make)) }
fn tool_of(v: &Vdf) -> &str { if let Vdf::Tree(t) = v { t.iter().find_map(|(n, x)| if let (true, Vdf::Word(w)) = (n == "name", x) { Some(w.as_str()) } else { None }).unwrap_or("") } else { "" } }
/// (game id, tool) as set in Steam; "0" is all games without a choice of their own
fn choices() -> Vec<(String, String)> {
    let all = || { let mut t = vdf_read(&fs::read_to_string(steam()?.join("config/config.vdf")).ok()?).ok()?; Some(mapping(&mut t, false)?.iter().filter(|e| matches!(e.1, Vdf::Tree(_))).map(|(k, v)| (k.clone(), tool_of(v).to_string())).collect()) };
    all().unwrap_or_default()
}
fn chosen<'a>(all: &'a [(String, String)], game: &str) -> Option<&'a str> { all.iter().rev().find(|c| c.0 == game).map(|c| c.1.as_str()) }
/// A new file next to the old one, then swapped in; the old one stays as a backup
fn swap_in(file: &Path, new: &[u8]) -> Done<()> {
    let near = |end: &str| file.with_file_name(format!("{}.floppaos-{end}", file.file_name().unwrap_or_default().to_string_lossy()));
    fs::copy(file, near("backup")).map_err(no)?;
    let mode = fs::metadata(file).map_err(no)?.mode() & 0o777;
    fs::write(near("new"), new).and_then(|()| fs::set_permissions(near("new"), fs::Permissions::from_mode(mode))).and_then(|()| fs::rename(near("new"), file)).map_err(no)
}
/// (game id, tool, or None to take our choice back)
fn choose(changes: &[(String, Option<String>)]) -> Done<()> {
    steam_closed()?;
    let file = steam().ok_or("Start Steam once and sign in, then try again.")?.join("config/config.vdf");
    let mut tree = vdf_read(&fs::read_to_string(&file).map_err(no)?)?;
    let table = mapping(&mut tree, true).unwrap();
    for (game, tool) in changes {
        let ours = table.iter().find(|e| e.0 == *game).is_some_and(|e| tool_of(&e.1) == TOOL);
        if tool.is_some() || ours { table.retain(|e| e.0 != *game) }
        if let Some(tool) = tool {
            let w = |k: &str, v: &str| (k.to_string(), Vdf::Word(v.into()));
            table.push((game.clone(), Vdf::Tree(vec![w("name", tool), w("config", ""), w("priority", if game == "0" { "75" } else { "250" })])));
        }
    }
    swap_in(&file, vdf_write(&tree, 0).as_bytes())
}

// ---------------------------------------------------------------- GE-Proton

fn tools() -> Option<PathBuf> { Some(steam()?.join("compatibilitytools.d")) }
fn ours() -> Option<PathBuf> { Some(tools()?.join(TOOL)) }
fn installed() -> String { ours().map_or(String::new(), |t| text(&t.join("floppaos-version")).trim().into()) }
fn is_on() -> bool { env_file().exists() && !installed().is_empty() }
fn say(what: &str, percent: u64) { println!("{percent:3}% {what}"); let _ = std::io::stdout().flush(); }
fn curl(url: &str) -> Command { let mut c = Command::new("curl"); c.args(["-qfsSL", "--connect-timeout", "30", "--speed-limit", "1", "--speed-time", "60", "-A", "FloppaOS"]).arg(url).stdin(Stdio::null()); c }
fn fetch(url: &str) -> Done<String> {
    let o = curl(url).output().map_err(no)?;
    if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).into_owned()) } else { Err(format!("No connection to GitHub ({})", String::from_utf8_lossy(&o.stderr).trim())) }
}
struct New { tag: String, url: String, size: u64, sum: String, file: String }
fn newest() -> Done<New> {
    let d = Json::read(&fetch(&env::var("FLOPPAOS_AMD_API").unwrap_or("https://api.github.com/repos/GloriousEggroll/proton-ge-custom/releases/latest".into()))?).ok_or("GitHub's answer could not be read")?;
    let files: Vec<(&str, &str, u64)> = d.get("assets").list().iter().filter_map(|a| Some((a.get("name").text()?, a.get("browser_download_url").text()?, a.get("size").number().unwrap_or(0.0) as u64))).collect();
    let lost = "The newest GE-Proton has no file for this PC";
    let pack = files.iter().find(|f| f.0.ends_with(".tar.gz") && !f.0.to_lowercase().contains("arm") && !f.0.to_lowercase().contains("aarch")).ok_or(lost)?;
    let sums = files.iter().find(|f| f.0 == pack.0.replace(".tar.gz", ".sha512sum") || f.0 == format!("{}.sha512sum", pack.0)).ok_or(lost)?;
    let sum = fetch(sums.1)?.lines().find(|l| l.trim().ends_with(pack.0)).and_then(|l| l.split_whitespace().next()).unwrap_or("").to_string();
    if sum.len() != 128 || !sum.bytes().all(|b| b.is_ascii_hexdigit()) { return Err("The download has no checksum".into()) }
    let tag = d.get("tag_name").text().filter(|t| !t.is_empty()).ok_or(lost)?;
    Ok(New { tag: tag.into(), url: pack.1.into(), size: pack.2, sum, file: pack.0.into() })
}
/// Puts the newest GE-Proton in place. true when something changed
fn install() -> Done<bool> {
    say("Looking for the newest GE-Proton", 0);
    let n = newest()?;
    if installed() == n.tag { return Ok(false) }
    steam_closed()?;
    let place = tools().ok_or("Start Steam once and sign in, then try again.")?;
    fs::create_dir_all(&place).map_err(no)?;
    let need: u64 = env::var("FLOPPAOS_AMD_SPACE").ok().and_then(|s| s.parse().ok()).unwrap_or(3 << 30);   // download plus unpacked
    let free = out(&["df", "--output=avail", "-B1", &place.to_string_lossy()]).lines().nth(1).and_then(|l| l.trim().parse::<u64>().ok()).unwrap_or(u64::MAX);
    if free < need { return Err("Not enough space: about 3 GB have to be free.".into()) }
    let work = place.join(".floppaos-new");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir(&work).map_err(no)?;
    let done = unpack(&n, &place, &work);
    let _ = fs::remove_dir_all(&work);
    done.map(|()| true)
}
fn unpack(n: &New, place: &Path, work: &Path) -> Done<()> {
    let pack = work.join("pack.tar.gz");
    let mut job = curl(&n.url).arg("-o").arg(&pack).stderr(Stdio::null()).spawn().map_err(no)?;
    let end = loop {
        let end = job.try_wait().map_err(no)?;
        let got = fs::metadata(&pack).map_or(0, |m| m.len());
        say(&format!("Downloading {}: {} of {} MB", n.tag, got >> 20, n.size.max(got) >> 20), (80 * got).checked_div(n.size).unwrap_or(0).min(80));
        if let Some(e) = end { break e }
        thread::sleep(Duration::from_millis(400));
    };
    if !end.success() { return Err("The download stopped. Try again.".into()) }
    if out(&["timeout", "120", "sha512sum", "--", &pack.to_string_lossy()]).split_whitespace().next() != Some(&n.sum.to_lowercase()) { return Err("The download arrived damaged. Try again.".into()) }
    say(&format!("Unpacking {}", n.tag), 82);
    if !Command::new("tar").arg("-xzf").arg(&pack).arg("-C").arg(work).arg("--no-same-owner").status().is_ok_and(|s| s.success()) { return Err(format!("{} could not be unpacked. Is there enough space?", n.file)) }
    fs::remove_file(&pack).map_err(no)?;
    let new = fs::read_dir(work).map_err(no)?.flatten().map(|e| e.path()).find(|p| p.join("compatibilitytool.vdf").is_file()).ok_or("The download is not a GE-Proton")?;
    // always the same name for Steam, whatever version is inside
    let about = new.join("compatibilitytool.vdf");
    let mut tree = vdf_read(&fs::read_to_string(&about).map_err(no)?)?;
    let entry = sub(&mut tree, "compatibilitytools", false).and_then(|t| sub(t, "compat_tools", false)).and_then(|t| t.first_mut()).ok_or("The download is not a GE-Proton")?;
    entry.0 = TOOL.into();
    if let Vdf::Tree(t) = &mut entry.1 { for p in t.iter_mut().filter(|p| p.0 == "display_name") { p.1 = Vdf::Word(TITLE.into()) } }
    fs::write(&about, vdf_write(&tree, 0)).and_then(|()| fs::write(new.join("floppaos-version"), format!("{}\n", n.tag))).map_err(no)?;
    write_settings(&new)?;
    say("Finishing", 96);
    let old = place.join(TOOL);
    if old.exists() { fs::rename(&old, work.join("old")).map_err(no)? }
    fs::rename(new, old).map_err(no)
}

// ---------------------------------------------------------------- the games

/// The FSR a file brings, the best first. Only the first two can be raised to the newest FSR 4, by the driver file GE-Proton brings
const FSR: [&str; 5] = ["4", "3.1", "3.1 for Vulkan", "3.0", "2"];
fn fsr_of(file: &str) -> Option<usize> {
    let any = |n: &str| { let f = file.strip_prefix("lib").unwrap_or(file); f.starts_with(n) && (f.ends_with(".dll") || f.ends_with(".so")) };
    match file { "amd_fidelityfx_loader_dx12.dll" | "amd_fidelityfx_upscaler_dx12.dll" => Some(0), "amd_fidelityfx_dx12.dll" => Some(1), "amd_fidelityfx_vk.dll" => Some(2), _ if any("ffx_fsr3") => Some(3), _ if any("ffx_fsr2") => Some(4), _ => None }
}
fn libraries() -> Vec<PathBuf> {
    let Some(root) = steam() else { return vec![] };
    let t = text(&root.join("steamapps/libraryfolders.vdf"));
    let mut seen: Vec<PathBuf> = vec![];
    for p in [root].into_iter().chain(all_of(&t, "path").map(PathBuf::from)) {
        if let Ok(p) = fs::canonicalize(p) && !seen.contains(&p) && p.join("steamapps").is_dir() { seen.push(p) }
    }
    seen
}
/// The values after "key"
fn all_of<'a>(t: &'a str, key: &str) -> impl Iterator<Item = &'a str> { let k = format!("\"{key}\""); t.match_indices(&k).map(|m| m.0 + k.len()).collect::<Vec<_>>().into_iter().filter_map(|i| { let r = t[i..].strip_prefix(char::is_whitespace)?.trim_start().strip_prefix('"')?; Some(r.split_once('"')?.0) }) }
/// (FSR or, on NVIDIA, DLSS it comes with or "", has a Windows program): file names only, nothing is opened
fn look(folder: &Path, dlss_card: bool) -> (&'static str, bool) {
    let (mut best, mut windows, mut dlss, mut todo) = (FSR.len(), false, false, vec![folder.to_path_buf()]);
    while let Some(d) = todo.pop() {
        for e in fs::read_dir(d).into_iter().flatten().flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir()) { todo.push(e.path()); continue }
            let n = e.file_name().to_string_lossy().to_lowercase();
            windows |= n.ends_with(".exe");
            dlss |= n == "nvngx_dlss.dll";
            best = best.min(fsr_of(&n).unwrap_or(best));
        }
    }
    (if dlss_card { if dlss { "DLSS" } else { "" } } else { FSR.get(best).copied().unwrap_or("") }, windows)
}
/// act: words for a button that gives this game our Proton, or ""
struct Game { id: String, name: String, text: String, good: Option<bool>, act: &'static str }
/// The installed Steam games, THE FINALS first
fn games() -> Vec<Game> {
    let (on, all, dlss_card) = (is_on(), choices(), geforce());
    let best = if dlss_card { "DLSS" } else { "FSR" };
    let newest = if dlss_card { "Use the newest DLSS" } else { "Use the newest FSR" };
    let mut rows = vec![];
    for lib in libraries() {
        for f in fs::read_dir(lib.join("steamapps")).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            if !n.starts_with("appmanifest_") || !n.ends_with(".acf") { continue }
            let t = text(&f.path());
            let (Some(app), Some(name), Some(folder)) = (all_of(&t, "appid").next(), all_of(&t, "name").next(), all_of(&t, "installdir").next()) else { continue };
            if ["proton", "steam linux runtime", "steamworks", "steamvr"].iter().any(|w| name.to_lowercase().starts_with(w)) { continue }
            let (fsr, exe) = look(&lib.join("steamapps/common").join(folder), dlss_card);
            let prefix = lib.join("steamapps/compatdata").join(app).join("pfx/drive_c/windows/system32");
            let own = chosen(&all, app);
            let tool = own.filter(|t| !t.is_empty()).or(chosen(&all, "0")).unwrap_or("");
            let (text, good, act): (String, Option<bool>, &str) = if !exe && !prefix.exists() {
                let stay = STAY.contains(&app);
                let act = if on && !stay { "Use the Windows version" } else { "" };
                if own == Some(TOOL) { (format!("Steam gets the Windows version, for the newest {best}"), None, "") }
                else if stay { ("Runs as a Linux game. That is right: its anti-cheat wants that".into(), Some(true), act) }
                else { (format!("Linux version: the {best} inside can't be exchanged"), None, act) }
            } else if fsr == "DLSS" {
                if on && tool == TOOL { ("Gets the newest DLSS. Choose NVIDIA DLSS in the game's video settings".into(), Some(true), "") }
                else if on { ("Stays on its own DLSS: it has another Proton chosen in Steam".into(), Some(false), newest) }
                else { ("Has DLSS. Turn on the switch above for the newest version".into(), Some(false), "") }
            } else if fsr == "4" || fsr == "3.1" {
                if on && tool == TOOL { (if prefix.join("amdxcffx64.dll").exists() { "Set up for FSR 4. Choose AMD FSR in the game's video settings" } else { "Gets set up for FSR 4 at its next start" }.into(), Some(true), "") }
                else if on { (format!("Stays on its own FSR {fsr}: it has another Proton chosen in Steam"), Some(false), newest) }
                else { (format!("Comes with FSR {fsr}. Turn on the switch above for the newest FSR 4"), Some(false), "") }
            } else if !fsr.is_empty() { (format!("Only has FSR {fsr}, which can't be raised to FSR 4"), None, "") }
            else if app == FINALS && !dlss_card {
                if on && tool != TOOL { ("Has another Proton chosen in Steam, so it keeps its own FSR".into(), Some(false), newest) }
                else { ("Its FSR is not a file of its own. Switch on the FSR version on screen to see what runs".into(), None, "") }
            } else { (String::new(), None, "") };
            rows.push(Game { id: app.into(), name: name.into(), text, good, act });
        }
    }
    rows.sort_by_key(|g| (g.id != FINALS, g.text.is_empty(), g.name.to_lowercase()));
    rows
}

// ---------------------------------------------------------------- what is remembered, and the settings file of that Proton

fn state() -> Json { Json::read(&text(&conf().join("floppaos-amd.json"))).filter(|j| matches!(j, Json::Map(_))).unwrap_or(Json::Map(vec![])) }
fn remember(key: &str, value: Json) -> Done<()> {
    let Json::Map(mut m) = state() else { unreachable!() };
    m.retain(|x| x.0 != key);
    m.push((key.into(), value));
    fs::create_dir_all(conf()).and_then(|()| fs::write(conf().join("floppaos-amd.json"), Json::Map(m).write())).map_err(no)
}
fn wanted() -> Option<bool> { if let Json::Is(b) = state().get("antilag") { Some(*b) } else { None } }
fn for_dlss() -> bool { *state().get("dlss") == Json::Is(true) }

const ONCE: &str = "floppaos-show-fsr-once";
/// GE-Proton runs this file as a program at every start of a game (Proton itself is written in Python). For an RTX card the same, but for DLSS
fn settings(dlss: bool) -> String {
    let t = r#"# written by floppaos-amd (Graphics card in System Settings)
import os
import sys
user_settings = {'@MAIN@': '1', '@MARK@': '0'}
try:
    # a variable that is already set would win over this file
    for name in ('@MARK@', 'FSR_WATERMARK', 'FSR_FG_WATERMARK'):
        sys.modules['__main__'].g_session.env.pop(name, None)
    # the @WHAT@ version on screen: for the one start it was asked for. Steam's small helper programs before a game don't count.
    if sys.argv[1:2] == ['waitforexitandrun'] and 'iscriptevaluator' not in ' '.join(sys.argv).lower():
        os.remove(os.path.join(os.path.dirname(os.path.abspath(__file__)), '@ONCE@'))
        user_settings['@MARK@'] = '1'
except Exception:
    pass
"#;
    let (main, mark, what) = if dlss { ("PROTON_ENABLE_NGX_UPDATER", "PROTON_DLSS_INDICATOR", "DLSS") } else { ("PROTON_FSR4_UPGRADE", "PROTON_FSR4_INDICATOR", "FSR") };
    t.replace("@MAIN@", main).replace("@MARK@", mark).replace("@WHAT@", what).replace("@ONCE@", ONCE)
}
fn write_settings(folder: &Path) -> Done<()> { let new = folder.join("user_settings.py.new"); fs::write(&new, settings(for_dlss())).and_then(|()| fs::rename(new, folder.join("user_settings.py"))).map_err(no) }
fn write_env() -> Done<()> {
    fs::create_dir_all(env_file().parent().unwrap()).and_then(|()| fs::write(env_file(), format!("# written by floppaos-amd (Graphics card in System Settings)\n{}=1\n", if for_dlss() { "PROTON_ENABLE_NGX_UPDATER" } else { "PROTON_FSR4_UPGRADE" }))).map_err(no)
}
/// The FSR version is shown at the next start of a game
fn armed() -> bool { is_on() && ours().is_some_and(|t| t.join(ONCE).exists()) }
fn arm(on: bool) -> Done<()> {
    let f = ours().filter(|t| t.is_dir()).ok_or("Turn on the switch above first.")?.join(ONCE);
    if on { fs::write(f, "").map_err(no) } else { let _ = fs::remove_file(f); Ok(()) }
}
/// After an update of this program: the file as this version writes it. Up to 0.4.4 the text on the screen was switched for the whole session
fn move_mark() -> Done<()> {
    if !is_on() { return Ok(()) }
    let t = ours().unwrap();
    if text(&env_file()).contains("PROTON_FSR4_INDICATOR=1") || text(&t.join("user_settings.py")) != settings(for_dlss()) { write_env()?; write_settings(&t)? }
    Ok(())
}

/// Launch options without the words that show the FSR version, None when none of them is switched on. Everything else stays as it is
fn without_label(o: &[u8]) -> Option<Vec<u8>> {
    let (mut new, mut i, mut on) = (vec![], 0, false);
    'all: while i < o.len() {
        for w in ["PROTON_FSR4_INDICATOR=", "FSR_WATERMARK=", "FSR_FG_WATERMARK="] {
            if !o[i..].starts_with(w.as_bytes()) { continue }
            let v = o[i + w.len()..].iter().take_while(|c| !c.is_ascii_whitespace() && !b"\"\\".contains(c)).count();
            on |= &o[i + w.len()..i + w.len() + v] != b"0" && !o[i..i + w.len() + v].ends_with(b"=0");
            i += w.len() + v;
            i += o[i..].iter().take_while(|c| b" \t".contains(c)).count();
            continue 'all;
        }
        new.push(o[i]);
        i += 1;
    }
    on.then_some(new)
}
/// The same for a file of Steam's: only lines with "LaunchOptions"
fn file_without_label(b: &[u8]) -> Option<Vec<u8>> {
    let (mut new, mut any) = (vec![], false);
    for l in b.split_inclusive(|c| *c == b'\n') {
        let space = |i: usize| l[i..].iter().take_while(|c| b" \t".contains(c)).count();
        let at = space(0);
        let part = || {
            let at = at + l[at..].strip_prefix(b"\"LaunchOptions\"").map(|_| 15)?;
            let from = at + space(at) + 1;
            if from == at + 1 || l.get(from - 1) != Some(&b'"') { return None }
            let mut to = from;
            while *l.get(to)? != b'"' { to += if l[to] == b'\\' { 2 } else { 1 } }
            Some((from, to, without_label(&l[from..to])?))
        };
        match part() { Some((from, to, o)) => { any = true; new.extend(&l[..from]); new.extend(o); new.extend(&l[to..]) } None => new.extend(l) }
    }
    any.then_some(new)
}
fn options_files() -> Vec<PathBuf> { steam().map_or(vec![], |s| fs::read_dir(s.join("userdata")).into_iter().flatten().flatten().map(|u| u.path().join("config/localconfig.vdf")).filter(|f| f.is_file()).collect()) }
/// A game's launch options in Steam show the FSR version at every start (often pasted from a guide)
fn label_in_steam() -> bool { options_files().iter().any(|f| fs::read(f).is_ok_and(|b| file_without_label(&b).is_some())) }
fn take_label_out() -> Done<()> {
    steam_closed()?;
    for f in options_files() { if let Some(new) = file_without_label(&fs::read(&f).map_err(no)?) { swap_in(&f, &new)? } }
    Ok(())
}

fn timer(on: bool) { let _ = Command::new("systemctl").args(["--user", if on { "enable" } else { "disable" }, "--now", "floppaos-amd.timer"]).stdout(Stdio::null()).stderr(Stdio::null()).status(); }
fn turn_on() -> Done<()> {
    if steam().is_none() { return Err("Start Steam once and sign in, then try again.".into()) }
    steam_closed()?;
    remember("dlss", Json::Is(geforce()))?;   // which of the two the files are written for
    install()?;
    let all = choices();
    let before = chosen(&all, "0").unwrap_or("");
    if before != TOOL { remember("before", Json::Text(before.into()))? }
    choose(&[("0".into(), Some(TOOL.into()))])?;
    write_env()?;
    write_settings(&ours().unwrap())?;
    timer(true);
    Ok(())
}
fn turn_off() -> Done<()> {
    if steam().is_some() {
        let before = state().get("before").text().filter(|b| !b.is_empty()).map(String::from);
        let all: Vec<_> = choices().into_iter().filter(|c| c.1 == TOOL).map(|(g, _)| { let b = if g == "0" { before.clone() } else { None }; (g, b) }).collect();
        if !all.is_empty() { choose(&all)? }
        if let Some(t) = ours().filter(|t| t.exists()) { fs::remove_dir_all(t).map_err(no)? }
    }
    let _ = fs::remove_file(env_file());
    timer(false);
    Ok(())
}

// ---------------------------------------------------------------- THE FINALS' own settings (the file its menu writes, nothing else)

/// The one changed last, when there are several Steam libraries
fn finals_file() -> Option<PathBuf> {
    libraries().iter().map(|l| l.join("steamapps/compatdata").join(FINALS).join("pfx/drive_c/users/steamuser/AppData/Local/Discovery/Saved/Config/WindowsClient/GameUserSettings.ini"))
        .filter(|f| f.is_file()).max_by_key(|f| fs::metadata(f).and_then(|m| m.modified()).ok())
}
fn finals_in(t: &str) -> Vec<(String, String)> {
    let part = t.split_once("[/Script/EmbarkUserSettings.EmbarkGameUserSettings]").map_or(t, |x| x.1);
    let mut all: Vec<(String, String)> = vec![];
    for (k, v) in part.split("\n[").next().unwrap_or("").lines().filter_map(|l| l.split_once('=')).filter(|x| !x.1.is_empty()) {
        match all.iter_mut().find(|a| a.0 == k.trim()) { Some(a) => a.1 = v.trim().into(), None => all.push((k.trim().into(), v.trim().into())) }
    }
    all
}
fn finals() -> Vec<(String, String)> { finals_file().map_or(vec![], |f| finals_in(text(&f).trim_start_matches('\u{feff}'))) }
fn finals_runs() -> bool { let id = format!("AppId={FINALS}"); processes().any(|p| fs::read(p.join("cmdline")).is_ok_and(|c| c.split(|b| *b == 0).any(|a| a == id.as_bytes()))) }
fn finals_locked() -> bool { finals_file().and_then(|f| fs::metadata(f).ok()).is_some_and(|m| m.mode() & 0o200 == 0) }
fn unlocked() -> Done<()> { if finals_locked() { Err("FINALS-DATA has locked the game's settings. Unlock them there first.".into()) } else { Ok(()) } }
/// What was asked for while the game runs counts. None: not known
fn antilag() -> Option<bool> { wanted().or_else(|| match finals().iter().find(|x| x.0 == "bAntiLag2Enabled")?.1.to_lowercase().as_str() { "true" => Some(true), "false" => Some(false), _ => None }) }
fn write_antilag(on: bool) -> Done<()> {
    let f = finals_file().ok_or("Start THE FINALS once, then try again.")?;
    unlocked()?;
    let (old, key) = (fs::read(&f).map_err(no)?, b"bAntiLag2Enabled=");
    let (mut new, mut any) = (vec![], false);
    for l in old.split_inclusive(|c| *c == b'\n') {
        if l.len() < key.len() || !l[..key.len()].eq_ignore_ascii_case(key) { new.extend(l); continue }
        any = true;
        new.extend(&l[..key.len()]);
        new.extend(if on { &b"True"[..] } else { b"False" });
        new.extend(&l[l.iter().position(|c| b"\r\n".contains(c)).unwrap_or(l.len())..]);
    }
    if !any { return Err("This version of THE FINALS has no Anti-Lag 2 switch.".into()) }
    fs::write(conf().join("floppaos-amd-GameUserSettings.ini"), &old).and_then(|()| fs::write(f, new)).map_err(no)
}
/// At once, or as soon as the game is closed: it writes its settings at the end and would undo it
fn set_antilag(on: bool) -> Done<()> {
    unlocked()?;
    if !finals_runs() { remember("antilag", Json::Nothing)?; return write_antilag(on) }
    remember("antilag", Json::Is(on))?;
    Command::new(env::current_exe().map_err(no)?).args(["--antilag", if on { "on" } else { "off" }]).process_group(0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ()).map_err(no)
}
fn antilag_later(on: bool) -> Done<()> {
    while finals_runs() {
        thread::sleep(Duration::from_secs(3));
        if wanted() != Some(on) { return Ok(()) }   // changed again meanwhile
    }
    thread::sleep(Duration::from_secs(3));
    if wanted() == Some(on) { remember("antilag", Json::Nothing)?; write_antilag(on)? }
    Ok(())
}
/// Asked for in a game that ended together with the PC
fn left_over() -> Done<()> {
    if let Some(want) = wanted() && !finals_runs() { let _ = write_antilag(want); remember("antilag", Json::Nothing)? }
    Ok(())
}
fn finals_rows(d: &[(String, String)], ready: bool, dlss_card: bool) -> Vec<Row> {
    let get = |k: &str| d.iter().find(|x| x.0 == k).map_or("", |x| x.1.as_str());
    let (method, mut rows) = (get("ResolutionScalingMethod"), vec![]);
    let state = |what: &str, mode: &str| if mode.is_empty() { what.to_string() } else { format!("{what}, {mode}") };
    let tone = if ready { GOOD } else { BETTER };
    if dlss_card {
        if method.to_uppercase().starts_with("DLSS") { rows.push(row("Upscaling", if ready { "The game uses NVIDIA DLSS, and gets the newest one." } else { "The game uses the DLSS it comes with." }, state("DLSS", get("DLSSMode")), tone)) }
        else if !method.is_empty() { rows.push(row("Upscaling", "DLSS looks sharper on this card. Choose NVIDIA DLSS in the game's video settings.", method, BETTER)) }
        if let Some(r) = d.iter().find(|x| x.0.to_lowercase().contains("reflex")).filter(|r| !r.1.is_empty()) {
            let off = ["off", "false", "0", "disabled"].contains(&r.1.to_lowercase().as_str());
            rows.push(if off { row("NVIDIA Reflex", "Less delay between your mouse and the picture. Turn it on in the game's video settings.", "Off", BETTER) } else { row("NVIDIA Reflex", "Less delay between your mouse and the picture.", "On", GOOD) });
        }
        return rows;
    }
    if method.to_uppercase().starts_with("FSR") {
        let mode = get("FSRMode");
        rows.push(row("Upscaling", if ready { "The game uses AMD FSR, and gets the newest FSR 4." } else { "The game uses AMD FSR, but its own older version." }, state("FSR", if mode == "NativeAA" { "Native AA" } else { mode }), tone));
    } else if !method.is_empty() { rows.push(row("Upscaling", "FSR 4 looks sharper on this card. Choose AMD FSR in the game's video settings.", method, BETTER)) }
    let frames = get("FSRFrameGenerationMode");
    if frames.eq_ignore_ascii_case("off") { rows.push(row("Frame generation", "Off is right for shooters: it adds delay.", frames, GOOD)) }
    else if !frames.is_empty() { rows.push(row("Frame generation", "Adds delay. Off is better for aiming.", frames, BETTER)) }
    rows
}
fn game_rows(all: &[Game]) -> Vec<Row> { let d = finals(); if d.is_empty() { return vec![] } finals_rows(&d, all.iter().find(|g| g.id == FINALS).is_some_and(|g| g.good == Some(true)), geforce()) }

// ---------------------------------------------------------------- what the page shows

fn facts() -> Vec<Row> {
    let through = || format!("Through {}, which updates itself.", installed());
    let n = nvidia();
    if !n.is_empty() {
        if !geforce() { return n.to_vec() }
        return [&n[..2], &[if is_on() { row("Newest DLSS", through(), "On", GOOD) } else { row("Newest DLSS", "Games use the DLSS they come with, often an old one.", "Off", BETTER) }]].concat();
    }
    let Some(c) = card() else { return vec![row("Graphics card", "No AMD or NVIDIA graphics card found.", "Missing", BAD)] };
    vec![row("Graphics card", c.name.as_str(), "Found", GOOD), row("Driver", "The newest one comes with Update FloppaOS.", format!("Mesa {}", c.mesa), GOOD),
        if c.antilag { row("Anti-Lag 2", "The driver can do it. Each game has its own switch.", "Ready", GOOD) } else { row("Anti-Lag 2", "Missing in this driver. Run Update FloppaOS.", "Missing", BETTER) },
        // an unknown card gets the switch
        if c.series.is_some_and(|s| s < 2) { row("FSR 4", "This card can't run it. Games use FSR 3 or older.", "Not possible", None) }
        else if is_on() { row("Newest FSR", through(), "On", GOOD) }
        else { row("Newest FSR", "Games use the FSR they come with, and may fall back to FSR 3 without saying so.", "Off", BETTER) }]
}
fn as_json(r: &[Row]) -> String { list(r.iter().map(|r| list([quoted(&r.0), quoted(&r.1), quoted(&r.2), r.3.map_or("null".into(), quoted)]))) }
/// What changes while the page is open: the game was started or closed, or its menu changed something
fn quick() -> String {
    format!("\"on\": {}, \"runs\": {}, \"armed\": {}, \"antilag\": {}, \"pending\": {}, \"locked\": {}, \"label\": {}", is_on(), finals_runs(), armed(), antilag().map_or("null".into(), |a| a.to_string()), wanted().is_some(), finals_locked(), label_in_steam())
}
fn everything() -> String {
    let can = geforce() || nvidia().is_empty() && card().is_some_and(|c| c.series.is_none_or(|s| s >= 2));
    let all = if can { games() } else { vec![] };
    let game = if can { game_rows(&all) } else { vec![] };
    let others: Vec<&Game> = all.iter().filter(|g| g.id != FINALS || game.is_empty()).collect();
    let shown = others.iter().filter(|g| !g.text.is_empty()).map(|g| { let good = g.good == Some(true); list([quoted(&g.name), quoted(&g.text), quoted(if good { "Ready" } else { "" }), if good { "\"good\"".into() } else { "null".into() }, quoted(g.act), quoted(&g.id)]) });
    format!("{{{}, \"can\": {can}, \"nv\": {}, \"rows\": {}, \"finals\": {}, \"others\": {}, \"without\": {}}}", quick(), geforce(), as_json(&facts()), as_json(&game), list(shown), others.iter().filter(|g| g.text.is_empty()).count())
}
fn status() {
    let all = games();
    for r in facts().iter().chain(&game_rows(&all)) { println!("{}: {}. {}", r.0, r.2, r.1) }
    println!("THE FINALS Anti-Lag 2: {}", match antilag() { Some(true) => "on", Some(false) => "off", None => "not known" });
    for g in &all { println!("  {}: {}", g.name, if g.text.is_empty() { "no FSR found" } else { &g.text }) }
}

fn go(args: &[&str]) -> Done<()> {
    move_mark()?;
    if args.first() != Some(&"--antilag") { left_over()? }
    let on = args.get(1) == Some(&"on");
    match args {
        ["--status"] => status(),
        ["--facts"] => println!("{}", everything()),
        ["--quick"] => println!("{{{}}}", quick()),
        ["--set-antilag", "on" | "off"] => set_antilag(on)?,
        ["--show-fsr", "on" | "off"] => arm(on)?,
        ["--no-label"] => take_label_out()?,
        ["--use", game] if !game.is_empty() && game.bytes().all(|b| b.is_ascii_digit()) => choose(&[(game.to_string(), Some(TOOL.into()))])?,
        ["--on"] => turn_on()?,
        ["--off"] => turn_off()?,
        ["--antilag", "on" | "off"] => antilag_later(on)?,
        ["--update"] => if is_on() && !steam_runs() { println!("{}", if install()? { "updated" } else { "already the newest" }) },
        // the page in System Settings (packages/floppaos-settings/amd)
        _ => return Err(no(Command::new("systemsettings").arg("kcm_floppaos_amd").exec())),
    }
    Ok(())
}
fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Err(e) = go(&args.iter().map(String::as_str).collect::<Vec<_>>()) { println!("error: {e}"); std::process::exit(1) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cards() {
        for (n, c, s) in [("AMD Radeon RX 9060 XT", "GFX1200", Some(4)), ("AMD Radeon RX 7800 XT", "", Some(3)), ("AMD Radeon RX 580 Series", "POLARIS10", Some(0)), ("AMD Radeon Graphics", "NAVI33", Some(3)), ("AMD Radeon Graphics", "GFX1036", Some(2)),
            ("AMD Radeon Graphics", "GFX1010", Some(1)), ("AMD Radeon Graphics", "GFX1150", Some(3)), ("AMD Ryzen 5", "RAPHAEL_MENDOCINO", None), ("RX 65000", "", None), ("XRX 6600", "", None)] { assert_eq!(series(n, c), s, "{n} {c}") }
    }
    #[test]
    fn steams_file() {
        let t = "\"A\"\n{\n\t\"path\"\t\t\"C:\\\\x \\\"y\\\"\"\n\t\"B\"\n\t{\n\t}\n}\n";
        assert_eq!(vdf_write(&vdf_read(t).unwrap(), 0), t);
        assert_eq!(vdf_read("\"a\" // \"x\" {\n { \"b\" \"c\" }").unwrap(), [("a".to_string(), Vdf::Tree(vec![("b".into(), Vdf::Word("c".into()))]))]);
        for bad in ["{", "\"a\"", "\"a\" { ", "}", "\"a\" { \"b\" }", "{ }"] { assert!(vdf_read(bad).is_err(), "{bad}") }
    }
    #[test]
    fn only_the_label_goes() {
        let t = b"\"x\"\n\t\"LaunchOptions\"\t\t\"PROTON_FSR4_UPGRADE=1 PROTON_FSR4_INDICATOR=1 A=\\\"x y\\\" %command% -dx12\"\r\n\t\"LaunchOptions\" \"FSR_WATERMARK=0 %command%\"\n\t\"Name\" \"FSR_WATERMARK=1 \xff\"\n";
        let new = file_without_label(t).unwrap();
        let (w, s) = (b"PROTON_FSR4_INDICATOR=1 ", t.to_vec());
        let i = s.windows(w.len()).position(|x| x == w).unwrap();
        assert_eq!(new, [&s[..i], &s[i + w.len()..]].concat());
        assert!(file_without_label(&new).is_none());
    }
    #[test]
    fn dlss_on_rtx_cards() {
        let s = settings(true);
        assert!(s.contains("'PROTON_ENABLE_NGX_UPDATER': '1'") && s.contains("PROTON_DLSS_INDICATOR'] = '1'") && !s.contains("FSR4") && !s.contains('@'));
        let d = env::temp_dir().join(format!("fos-amd-{}", std::process::id()));
        fs::create_dir_all(d.join("in")).unwrap();
        for f in ["x.exe", "nvngx_dlss.dll", "in/AMD_FidelityFX_dx12.dll", "in/libffx_fsr2_x.so"] { fs::write(d.join(f), "").unwrap() }
        assert_eq!((look(&d, true), look(&d, false)), (("DLSS", true), ("3.1", true)));
        fs::remove_dir_all(d).unwrap();
        let r = finals_rows(&finals_in("[/Script/EmbarkUserSettings.EmbarkGameUserSettings]\r\nResolutionScalingMethod=DLSS\r\nDLSSMode=Quality\r\nNvReflexMode=Off\r\n\r\n[Other]\r\nDLSSMode=x\r\n"), true, true);
        assert_eq!((r[0].2.as_str(), r[0].3, r[1].2.as_str(), r[1].3), ("DLSS, Quality", GOOD, "Off", BETTER));
    }
}
