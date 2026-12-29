// Leftovers on the Windows drive that can go, for "More space for FloppaOS" (used by the root helper space.rs).
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Only fixed places are looked at: folders whose content Windows and its programs make again by themselves, the versions
// before the last big update, the recycle bin and games Steam can download again. Links (Windows' junctions too) are never
// followed, so nothing outside these places can be reached. Windows itself, programs, settings and own files are not in the list.
use crate::json::{list, quoted};
use std::fs::{DirEntry, Metadata};
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const WEEK: i64 = 7 * 86400;
const CHROMIUM: [&str; 4] = ["Google/Chrome", "Microsoft/Edge", "BraveSoftware/Brave-Browser", "Vivaldi"];

struct Place {
    id: &'static str,
    name: &'static str,
    text: &'static str,
    /// ticked at first
    on: bool,
    /// only files older than this many seconds
    age: i64,
    /// * is any folder; what is IN them goes
    at: Vec<String>,
}

fn places() -> Vec<Place> {
    let own = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut browsers: Vec<String> = CHROMIUM.iter().flat_map(|b| ["Cache", "Code Cache", "GPUCache"].map(|c| format!("Users/*/AppData/Local/{b}/User Data/*/{c}"))).collect();
    browsers.push("Users/*/AppData/Local/Mozilla/Firefox/Profiles/*/cache2".into());
    vec![
        Place { id: "temp", name: "Temporary files", text: "Older than a week. Programs forgot to delete them.", on: true, age: WEEK, at: own(&["Windows/Temp", "Users/*/AppData/Local/Temp"]) },
        Place { id: "updates", name: "Downloaded updates", text: "Already installed. Windows downloads again what it still needs.", on: true, age: 0,
            at: own(&["Windows/SoftwareDistribution/Download", "Windows/SoftwareDistribution/DeliveryOptimization",
                "Windows/ServiceProfiles/NetworkService/AppData/Local/Microsoft/Windows/DeliveryOptimization/Cache"]) },
        Place { id: "crashes", name: "Crash files", text: "Copies of the memory from crashes, for error reports.", on: true, age: 0,
            at: own(&["Windows/Minidump", "Windows/LiveKernelReports", "ProgramData/Microsoft/Windows/WER/ReportArchive",
                "ProgramData/Microsoft/Windows/WER/ReportQueue", "Users/*/AppData/Local/CrashDumps"]) },
        Place { id: "shaders", name: "Graphics caches", text: "Games make them again, so their first start in Windows takes longer once.", on: true, age: 0,
            at: own(&["Users/*/AppData/Local/D3DSCache", "Users/*/AppData/Local/NVIDIA/DXCache", "Users/*/AppData/Local/NVIDIA/GLCache",
                "Users/*/AppData/LocalLow/NVIDIA/PerDriverVersion/DXCache", "Users/*/AppData/Local/AMD/DxCache",
                "Users/*/AppData/Local/AMD/DxcCache", "Users/*/AppData/Local/AMD/VkCache"]) },
        Place { id: "browsers", name: "Browser caches", text: "Copies of websites. Passwords, bookmarks and logins stay.", on: true, age: 0, at: browsers },
        Place { id: "old", name: "Old Windows versions", text: "From before the last big update. After this you can't go back to that version.", on: false, age: 0,
            at: own(&["Windows.old", "$WINDOWS.~BT", "$Windows.~WS", "$GetCurrent"]) },
        Place { id: "bin", name: "Recycle bin", text: "Everything in it, of every user. Gone for good.", on: false, age: 0, at: own(&["$Recycle.Bin/*"]) },
    ]
}
/// Single files that belong to a place
fn files(id: &str) -> &'static [&'static str] {
    if id == "crashes" { &["Windows/MEMORY.DMP"] } else { &[] }
}

fn look(p: &Path) -> Option<Metadata> { p.symlink_metadata().ok() }
fn real_dir(p: &Path) -> bool { look(p).is_some_and(|m| m.is_dir()) }
fn entries(p: &Path) -> Vec<DirEntry> { std::fs::read_dir(p).map(|d| d.flatten().collect()).unwrap_or_default() }
fn same(a: &str, b: &str) -> bool { a.to_lowercase() == b.to_lowercase() }

/// Real folders (or, as the last part, files) that a place stands for. Windows doesn't care about capital letters, Linux does.
fn find(root: &Path, place: &str) -> Vec<PathBuf> {
    let mut at = vec![root.to_path_buf()];
    for part in place.split('/') {
        at = at.iter().filter(|d| real_dir(d)).flat_map(|d| entries(d)).filter(|e| {
            let Ok(t) = e.file_type() else { return false };
            !t.is_symlink() && (part == "*" && t.is_dir() || same(&e.file_name().to_string_lossy(), part))
        }).map(|e| e.path()).collect();
    }
    at
}

/// Bytes on the disk of a file or folder, links not followed
fn weigh(p: &Path) -> u64 {
    let Some(m) = look(p) else { return 0 };
    let own = if m.is_symlink() { 0 } else { m.blocks() * 512 };
    own + if m.is_dir() { entries(p).iter().map(|e| weigh(&e.path())).sum() } else { 0 }
}

/// When something in it was last changed
fn newest(p: &Path) -> i64 {
    let Some(m) = look(p) else { return 0 };
    if m.is_dir() { entries(p).iter().map(|e| newest(&e.path())).fold(m.mtime(), i64::max) } else { m.mtime() }
}

/// What would be deleted for one line of the list
fn things(root: &Path, id: &str) -> Vec<PathBuf> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let mut out = vec![];
    for p in places().iter().filter(|p| p.id == id) {
        for d in p.at.iter().flat_map(|at| find(root, at)).filter(|d| real_dir(d)) {
            // the recycle bin's own small file stays, or Windows calls the bin damaged
            out.extend(entries(&d).iter().filter(|e| !same(&e.file_name().to_string_lossy(), "desktop.ini")).map(|e| e.path()).filter(|e| p.age == 0 || now - newest(e) > p.age));
        }
        out.extend(files(id).iter().flat_map(|f| find(root, f)).filter(|f| look(f).is_some_and(|m| m.is_file())));
    }
    out
}

/// The real folder for a path in Windows' own writing (C:\Games\Steam), only on this drive and without links
fn inside(root: &Path, path: &str) -> Option<PathBuf> {
    let rest = path.strip_prefix(['C', 'c'])?.strip_prefix(':')?.strip_prefix(['\\', '/'])?;
    let parts: Vec<&str> = rest.split(['\\', '/']).filter(|p| !p.is_empty()).collect();
    if parts.is_empty() || rest.contains('\n') || parts.iter().any(|p| [".", "..", "*"].contains(p)) {
        return None;
    }
    find(root, &parts.join("/")).into_iter().next().filter(|d| real_dir(d))
}

/// The first MB of a text file
fn read(p: &Path) -> Option<String> {
    let mut b = vec![];
    std::fs::File::open(p).ok()?.take(4 << 20).read_to_end(&mut b).ok()?;
    Some(String::from_utf8_lossy(&b).chars().take(1 << 20).collect())
}

/// All values of a name in Steam's own text files: "name"   "value"
fn values(text: &str, name: &str) -> Vec<String> {
    let (key, mut out, mut at) = (format!("\"{name}\""), vec![], 0);
    while let Some(i) = text[at..].find(&key) {
        at += i + key.len();
        let rest = &text[at..];
        let value = rest.trim_start();
        if value.len() < rest.len() && let Some(v) = value.strip_prefix('"') && let Some(end) = v.find('"') {
            out.push(v[..end].to_string());
            at = text.len() - v.len() + end + 1;
        }
    }
    out
}

struct Game { id: String, name: String, folder: PathBuf, manifest: PathBuf }

/// Steam's games on this drive
fn games(root: &Path) -> Vec<Game> {
    let mut libraries: Vec<PathBuf> = ["Program Files (x86)/Steam", "Program Files/Steam", "Steam", "SteamLibrary"].iter().flat_map(|s| find(root, s)).collect();
    for steam in libraries.clone() {
        for f in ["steamapps/libraryfolders.vdf", "config/libraryfolders.vdf"].iter().flat_map(|f| find(&steam, f)) {
            let Some(text) = read(&f) else { continue };
            libraries.extend(values(&text, "path").iter().filter(|p| !p.is_empty()).filter_map(|p| inside(root, &p.replace("\\\\", "\\"))));
        }
    }
    let mut out: Vec<Game> = vec![];
    let mut seen = vec![];
    for lib in libraries {
        if seen.contains(&lib) { continue }
        for apps in find(&lib, "steamapps") {
            for e in entries(&apps) {
                let file = e.file_name().to_string_lossy().into_owned();
                let Some(id) = file.strip_prefix("appmanifest_").and_then(|r| r.strip_suffix(".acf")).filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit())) else { continue };
                if !e.file_type().is_ok_and(|t| t.is_file()) { continue }
                let Some(text) = read(&e.path()) else { continue };
                let get = |k: &str| values(&text, k).into_iter().next().unwrap_or_default();
                let folder = get("installdir");
                // one plain folder name, nothing that leads somewhere else
                if id == "228980" || folder.is_empty() || folder.contains(['\\', '/', '*']) || folder == "." || folder == ".." { continue }
                for d in find(&apps, &format!("common/{folder}")).into_iter().filter(|d| real_dir(d)) {
                    let name: String = get("name").chars().filter(|c| c.is_alphanumeric() || " _.,:;!?&'+()-".contains(*c)).take(60).collect();
                    let g = Game { id: id.into(), name: if name.is_empty() { folder.clone() } else { name }, folder: d, manifest: e.path() };
                    match out.iter_mut().find(|o| o.id == id) { Some(o) => *o = g, None => out.push(g) }
                }
            }
        }
        seen.push(lib);
    }
    out
}

/// [{id, name, text, size, on}] with everything that is worth it, the largest first
pub fn listing(root: &Path) -> String {
    let line = |id: &str, name: &str, text: &str, on: bool, size: u64| format!("{{\"id\": {}, \"name\": {}, \"text\": {}, \"on\": {on}, \"size\": {size}}}", quoted(id), quoted(name), quoted(text));
    let mut left: Vec<(u64, Place)> = places().into_iter().map(|p| (things(root, p.id).iter().map(|t| weigh(t)).sum(), p)).filter(|x: &(u64, Place)| x.0 >= 10 << 20).collect();
    let mut play: Vec<(u64, Game)> = games(root).into_iter().map(|g| (weigh(&g.folder), g)).filter(|x| x.0 >= 100 << 20).collect();
    left.sort_by_key(|x| std::cmp::Reverse(x.0));
    play.sort_by_key(|x| std::cmp::Reverse(x.0));
    list(left.iter().map(|(n, p)| line(p.id, p.name, p.text, p.on, *n))
        .chain(play.iter().map(|(n, g)| line(&format!("game-{}", g.id), &g.name, "Game. Steam in Windows can download it again. Saves inside the game's folder go too.", false, *n))))
}

/// Deletes one thing. Still on this drive, and a link only as a link.
fn remove(root: &Path, path: &Path) -> bool {
    let there = |p: &Path| p.canonicalize().ok();
    match (there(root), path.parent().and_then(there)) { (Some(r), Some(p)) if p.starts_with(&r) => {} _ => return false }
    // remove_dir_all does not follow links and is safe against swapped folders
    let r = if real_dir(path) { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) };
    if let Err(e) = &r {
        println!("left: {}: {e}", path.display());
    }
    r.is_ok()
}

/// Deletes the chosen lines; the bytes that became free
pub fn clean(root: &Path, wanted: &[String], tell: impl Fn(&str, f64)) -> u64 {
    let (before, known, play) = (crate::sys::free(root).free, places(), games(root));
    for (n, i) in wanted.iter().enumerate() {
        let part = n as f64 / wanted.len() as f64;
        if let Some(p) = known.iter().find(|p| p.id == i) {
            tell(p.name, part);
            for t in things(root, i) {
                remove(root, &t);
            }
        } else if let Some(g) = i.strip_prefix("game-").and_then(|i| play.iter().find(|g| g.id == i)) {
            tell(&g.name, part);
            if remove(root, &g.folder) {
                remove(root, &g.manifest); // or Steam believes the game is still there
            }
        }
    }
    crate::sys::sync_all();
    crate::sys::free(root).free.saturating_sub(before)
}
