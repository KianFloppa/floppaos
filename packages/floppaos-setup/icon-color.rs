// One color for all our icons, and for the folders, as the user wants it. For the page "Icons" in System Settings.
// SPDX-License-Identifier: GPL-3.0-or-later
//   icon-color --facts                what is chosen: {"color":"E06C4C","auto":false,"tile":true,"folders":false,"accent":"3DAEE9","count":24}
//   icon-color --set color RRGGBB     also: auto on|off (the system's color), tile on|off (the dark square behind them), folders on|off
//   icon-color --apply                at every login, and with "auto" when the system's color changes: only does something when something is new
// Our drawings all have the same orange on the same dark tile. Colored copies go into the user's own icon folders, where every program looks
// first. The system's files are never touched, and with the usual choice no copies are left.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, fs};
#[allow(dead_code)]
#[path = "../floppaos-fetch/core/src/picture.rs"]
mod picture;
use picture::{Image, Pixel};

type Rgb = [u8; 3];
const ORANGE: Rgb = [0xe0, 0x6c, 0x4c];
const TILES: [Rgb; 2] = [[0x24, 0x26, 0x2b], [0x23, 0x25, 0x2d]];
/// The blue of the folders in the icon pack
const FOLDER: Rgb = [0x19, 0x8e, 0xe6];
const PACK: &str = "Fluent-dark";

fn hex(c: Rgb) -> String { format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2]) }
fn rgb(t: &str) -> Option<Rgb> {
    let t = t.trim().trim_start_matches('#');
    if t.len() != 6 || !t.bytes().all(|b| b.is_ascii_hexdigit()) { return None }
    let n = u32::from_str_radix(t, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

#[derive(Clone, PartialEq, Debug)]
struct Choice { color: Rgb, auto: bool, tile: bool, folders: bool }
impl Choice {
    const USUAL: Choice = Choice { color: ORANGE, auto: false, tile: true, folders: false };
    fn read(t: &str) -> Choice {
        let mut c = Choice::USUAL;
        for (k, v) in t.lines().filter_map(|l| l.split_once('=')) {
            match k.trim() {
                "color" => if let Some(v) = rgb(v) { c.color = v },
                "auto" => c.auto = v.trim() == "on",
                "tile" => c.tile = v.trim() != "off",
                "folders" => c.folders = v.trim() == "on",
                _ => {}
            }
        }
        c
    }
    fn write(&self) -> String {
        let on = |b| if b { "on" } else { "off" };
        format!("color={}\nauto={}\ntile={}\nfolders={}\n", hex(self.color), on(self.auto), on(self.tile), on(self.folders))
    }
    fn set(&mut self, key: &str, value: &str) -> Option<()> {
        let on = || match value { "on" => Some(true), "off" => Some(false), _ => None };
        match key {
            "color" => { self.color = rgb(value)?; self.auto = false }
            "auto" => self.auto = on()?,
            "tile" => self.tile = on()?,
            "folders" => self.folders = on()?,
            _ => return None,
        }
        Some(())
    }
}

/// The system's color: the one that was chosen, or that of the color scheme
fn accent(kdeglobals: &str) -> Rgb {
    let find = |group: &str, key: &str| {
        let mut here = false;
        kdeglobals.lines().find_map(|l| {
            let l = l.trim();
            if l.starts_with('[') { here = l == group; return None }
            let (k, v) = l.split_once('=').filter(|_| here)?;
            if k.trim() != key { return None }
            let n: Vec<u8> = v.split(',').filter_map(|n| n.trim().parse().ok()).collect();
            rgb(v).or_else(|| n.get(..3)?.try_into().ok())
        })
    };
    find("[General]", "AccentColor").or_else(|| find("[Colors:Selection]", "BackgroundNormal")).unwrap_or([61, 174, 233])
}

// ---- drawings

fn swap(t: &str, from: Rgb, to: Rgb) -> String {
    let (low, from, to) = (t.to_ascii_lowercase(), format!("#{}", hex(from).to_lowercase()), format!("#{}", hex(to).to_lowercase()));
    let (mut out, mut at) = (String::with_capacity(t.len()), 0);
    while let Some(i) = low[at..].find(&from) { out += &t[at..at + i]; out += &to; at += i + from.len() }
    out + &t[at..]
}
/// None: not one of ours
fn drawing(t: &str, color: Rgb, tile: bool) -> Option<String> {
    let low = t.to_ascii_lowercase();
    if !low.contains(&format!("#{}", hex(ORANGE).to_lowercase())) { return None }
    let mut t = t.to_string();
    if !tile {
        // the square behind everything is the first shape and as large as the picture
        let dark = format!("fill=\"#{}\"", hex(TILES[0]).to_lowercase());
        if let Some(from) = low.find("<rect width=\"64\" height=\"64\"") && let Some(len) = low[from..].find('>') && let Some(i) = low[from..from + len].find(&dark) {
            t.replace_range(from + i..from + i + dark.len(), "fill=\"none\"");
        }
    }
    Some(swap(&t, ORANGE, color))
}

/// Every pixel is a mix of our orange and something without color: the share of the orange says how much of the new color comes in.
/// Yellow, red and blue have another mix of the three and stay
fn recolor(p: Pixel, to: Rgb) -> Pixel {
    let f = |i: usize| p[i] as f32;
    let (far, high) = (f(0) - f(2), f(1) - f(2));
    let whole = (ORANGE[0] - ORANGE[2]) as f32;
    let share = far / whole;
    if p[3] == 0 || share < 0.06 || (high / far - (ORANGE[1] - ORANGE[2]) as f32 / whole).abs() > 0.2 { return p }
    let n = |i: usize| (f(i) + share.min(1.0) * (to[i] as f32 - ORANGE[i] as f32)).round().clamp(0.0, 255.0) as u8;
    [n(0), n(1), n(2), p[3]]
}
/// The tile becomes clear, and what is mixed with it at the edges becomes partly clear
fn untile(p: Pixel, tile: Rgb) -> Pixel {
    let away = (0..3).map(|i| { let (v, t) = (p[i] as f32, tile[i] as f32); if v > t { (v - t) / (255.0 - t) } else { (t - v) / t } }).fold(0.0, f32::max);
    let solid = (away / 0.3).min(1.0);
    if solid < 0.03 { return [0; 4] }
    let n = |i: usize| ((p[i] as f32 - tile[i] as f32 * (1.0 - solid)) / solid).round().clamp(0.0, 255.0) as u8;
    [n(0), n(1), n(2), (p[3] as f32 * solid).round() as u8]
}
fn painting(d: Vec<u8>, color: Rgb, tile: bool) -> Option<Vec<u8>> {
    let mut i = picture::decode(d, true).ok()?;
    let many = |c: Rgb| i.px.iter().filter(|p| p[..3] == c && p[3] == 255).count();
    let back = TILES.into_iter().find(|t| many(*t) * 5 > i.px.len())?;
    if many(ORANGE) * 200 < i.px.len() { return None }
    for p in &mut i.px { *p = recolor(if tile { *p } else { untile(*p, back) }, color) }
    Some(png(&i))
}
/// Not packed: a picture of ours has 256 KB then, and there are less than ten
fn png(i: &Image) -> Vec<u8> {
    let crc = |d: &[u8]| !d.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { 0xedb88320 ^ c >> 1 } else { c >> 1 }));
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut part = |name: &[u8], data: &[u8]| {
        let body = [name, data].concat();
        out.extend((data.len() as u32).to_be_bytes()); out.extend(&body); out.extend(crc(&body).to_be_bytes());
    };
    part(b"IHDR", &[&(i.w as u32).to_be_bytes()[..], &(i.h as u32).to_be_bytes(), &[8, 6, 0, 0, 0]].concat());
    let raw: Vec<u8> = i.px.chunks(i.w).flat_map(|l| std::iter::once(0).chain(l.iter().flatten().copied())).collect();
    let (mut z, n) = (vec![0x78, 1], raw.chunks(65535).count());
    for (k, c) in raw.chunks(65535).enumerate() { z.push((k + 1 == n) as u8); z.extend((c.len() as u16).to_le_bytes()); z.extend((!(c.len() as u16)).to_le_bytes()); z.extend(c) }
    let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), v| { let a = (a + *v as u32) % 65521; (a, (b + a) % 65521) });
    z.extend((b << 16 | a).to_be_bytes());
    part(b"IDAT", &z); part(b"IEND", b"");
    out
}

// ---- files

struct Places { system: PathBuf, user: PathBuf, choice: PathBuf, state: PathBuf, globals: PathBuf, cache: PathBuf }
impl Places {
    fn usual() -> Places {
        let home = PathBuf::from(env::var_os("HOME").unwrap_or_default());
        let at = |name: &str, usual: &str| env::var_os(name).filter(|v| !v.is_empty()).map_or_else(|| home.join(usual), PathBuf::from);
        let config = at("XDG_CONFIG_HOME", ".config");
        Places { system: env::var_os("FLOPPAOS_ICONS").map_or("/usr/share/icons".into(), PathBuf::from), user: at("XDG_DATA_HOME", ".local/share").join("icons"), choice: config.join("floppaos-icons"),
            state: at("XDG_STATE_HOME", ".local/state").join("floppaos/icon-files"), globals: config.join("kdeglobals"), cache: at("XDG_CACHE_HOME", ".cache").join("icon-cache.kcache") }
    }
    fn chosen(&self) -> Choice { Choice::read(&fs::read_to_string(&self.choice).unwrap_or_default()) }
    fn accent(&self) -> Rgb { accent(&fs::read_to_string(&self.globals).unwrap_or_default()) }

    /// Our icons in the system: (folder below "icons", name)
    fn ours(&self) -> Vec<(PathBuf, String)> {
        let sizes = fs::read_dir(self.system.join("hicolor")).into_iter().flatten().flatten().map(|d| PathBuf::from("hicolor").join(d.file_name()).join("apps"));
        let mut all: Vec<_> = sizes.flat_map(|d| names(&self.system.join(&d)).into_iter().map(move |n| (d.clone(), n))).filter(|f| f.1.starts_with("floppa") && (f.1.ends_with(".svg") || f.1.ends_with(".png"))).collect();
        all.sort();
        all
    }
    fn folders(&self) -> Vec<(PathBuf, String)> {
        // a pack of the same name that the user has himself (the Setup Pack) is his
        if self.user.join(PACK).join("index.theme").exists() { return vec![] }
        let d = PathBuf::from(PACK).join("scalable/places");
        names(&self.system.join(&d)).into_iter().filter(|n| n.ends_with(".svg")).map(|n| (d.clone(), n)).collect()
    }
    fn copies(&self, c: &Choice, color: Rgb) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out = vec![];
        if color != ORANGE || !c.tile {
            for (d, n) in self.ours() {
                let Ok(was) = fs::read(self.system.join(&d).join(&n)) else { continue };
                let new = if n.ends_with(".svg") { drawing(&String::from_utf8_lossy(&was), color, c.tile).map(String::into_bytes) } else { painting(was, color, c.tile) };
                if let Some(new) = new { out.push((d.join(n), new)) }
            }
        }
        if c.folders {
            for (d, n) in self.folders() {
                let Ok(was) = fs::read_to_string(self.system.join(&d).join(&n)) else { continue };
                let new = swap(&was, FOLDER, color);
                if new != was { out.push((d.join(n), new.into_bytes())) }
            }
        }
        out
    }
    /// True: something is different now
    fn apply(&self) -> std::io::Result<bool> {
        let c = self.chosen();
        let color = if c.auto { self.accent() } else { c.color };
        let before: BTreeSet<PathBuf> = fs::read_to_string(&self.state).unwrap_or_default().lines().map(PathBuf::from).filter(|p| safe(p)).collect();
        let mut new = false;
        let mut now = BTreeSet::new();
        for (p, d) in self.copies(&c, color) {
            let to = self.user.join(&p);
            // a file somebody put there himself stays
            if !before.contains(&p) && to.symlink_metadata().is_ok() { continue }
            now.insert(p);
            if fs::read(&to).is_ok_and(|o| o == d) { continue }
            fs::create_dir_all(to.parent().unwrap())?;
            let part = to.with_extension("part");
            fs::write(&part, d)?;
            fs::rename(part, to)?;
            new = true;
        }
        for p in before.difference(&now) {
            let to = self.user.join(p);
            if fs::remove_file(&to).is_ok() { new = true }
            // the folders go with the last file, as far as they are empty
            for d in p.ancestors().skip(1).filter(|d| !d.as_os_str().is_empty()) { if fs::remove_dir(self.user.join(d)).is_err() { break } }
        }
        // the sizes for screens at 200 % are links in the pack; without them those screens would show the old folders
        let (big, at) = (["scalable@2x", "scalable@3x"], self.user.join(PACK));
        for b in big {
            if now.iter().any(|p| p.starts_with(PACK)) { if at.join(b).symlink_metadata().is_err() { let _ = std::os::unix::fs::symlink("scalable", at.join(b)); new = true } }
            else if before.iter().any(|p| p.starts_with(PACK)) { let _ = fs::remove_file(at.join(b)); }
        }
        let _ = fs::remove_dir(&at);
        if now.is_empty() { let _ = fs::remove_file(&self.state); } else {
            fs::create_dir_all(self.state.parent().unwrap())?;
            fs::write(&self.state, now.iter().map(|p| format!("{}\n", p.display())).collect::<String>())?;
        }
        Ok(new)
    }
}
fn names(d: &Path) -> Vec<String> { let mut l: Vec<String> = fs::read_dir(d).into_iter().flatten().flatten().filter_map(|f| f.file_name().into_string().ok()).collect(); l.sort(); l }
/// Only below the user's icons, whatever the list says
fn safe(p: &Path) -> bool { p.components().count() > 2 && p.components().all(|c| matches!(c, std::path::Component::Normal(_))) }

/// Open programs look again
fn announce(p: &Places) {
    let _ = fs::remove_file(&p.cache);
    for group in 0..6 { run("gdbus", &["emit", "--session", "--object-path", "/KIconLoader", "--signal", "org.kde.KIconLoader.iconChanged", &group.to_string()]) }
}
fn run(program: &str, with: &[&str]) { let _ = Command::new(program).args(with).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status(); }

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let p = Places::usual();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--facts"] => {
            let (c, a) = (p.chosen(), p.accent());
            println!("{{\"color\":\"{}\",\"auto\":{},\"tile\":{},\"folders\":{},\"accent\":\"{}\",\"count\":{}}}", hex(if c.auto { a } else { c.color }), c.auto, c.tile, c.folders, hex(a), p.ours().len());
        }
        ["--apply"] => match p.apply() { Ok(true) => announce(&p), Ok(false) => {} Err(e) => { eprintln!("error: {e}"); std::process::exit(1) } },
        ["--set", key, value] => {
            let mut c = p.chosen();
            let was = c.auto;
            if c.set(key, value).is_none() { eprintln!("error: unknown choice"); std::process::exit(2) }
            let done = fs::create_dir_all(p.choice.parent().unwrap()).and_then(|_| if c == Choice::USUAL { fs::remove_file(&p.choice).or(Ok(())) } else { fs::write(&p.choice, c.write()) }).and_then(|_| p.apply());
            if was != c.auto { run("systemctl", &["--user", if c.auto { "enable" } else { "disable" }, "--now", "floppaos-icons.path"]) }
            if matches!(done, Ok(true)) { announce(&p) }
            println!("{{\"wrong\":\"{}\"}}", if done.is_ok() { "" } else { "The icons could not be written. Is the drive full?" });
        }
        _ => { eprintln!("icon-color --facts | --set color|auto|tile|folders VALUE | --apply"); std::process::exit(2) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FAN: &str = "<svg viewBox=\"0 0 64 64\">\n  <rect width=\"64\" height=\"64\" rx=\"14.5\" fill=\"#24262b\"/>\n<path fill=\"#E06C4C\"/><path stroke=\"#e06c4c\" fill=\"#24262b\"/></svg>";

    fn places(name: &str) -> Places {
        let d = env::temp_dir().join(format!("icon-color-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let put = |p: &str, t: &[u8]| { let p = d.join("sys").join(p); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, t).unwrap() };
        put("hicolor/scalable/apps/floppaos-fans.svg", FAN.as_bytes());
        put("hicolor/scalable/apps/floppaos.svg", b"<svg fill=\"#ff7a1a\"/>");
        put("hicolor/scalable/apps/steam.svg", FAN.as_bytes());
        let mut px = vec![[36, 38, 43, 255]; 64]; px[..8].fill([224, 108, 76, 255]); px[8] = [0; 4]; px[9] = [255, 200, 61, 255];
        put("hicolor/256x256/apps/floppa-files.png", &png(&Image { w: 8, h: 8, px }));
        put("Fluent-dark/scalable/places/folder.svg", b"<svg fill=\"#198ee6\"/>");
        put("Fluent-dark/scalable/places/network.svg", b"<svg fill=\"#ffffff\"/>");
        Places { system: d.join("sys"), user: d.join("user/icons"), choice: d.join("choice"), state: d.join("state/list"), globals: d.join("globals"), cache: d.join("cache") }
    }
    fn all(d: &Path) -> Vec<String> { let mut l = vec![]; for n in names(d) { let p = d.join(&n); if p.is_symlink() { l.push(n + "@") } else if p.is_dir() { l.extend(all(&p).into_iter().map(|x| format!("{n}/{x}"))) } else { l.push(n) } } l }

    #[test]
    fn colors_and_choices() {
        assert_eq!((rgb("#e06c4c"), rgb("E06C4"), rgb("E06C4G"), rgb("é6c4c")), (Some(ORANGE), None, None, None));
        let mut c = Choice::USUAL;
        assert!(c.set("color", "4AA8FF").is_some() && c.set("tile", "off").is_some() && c.set("auto", "x").is_none() && c.set("x", "on").is_none());
        assert_eq!(Choice::read(&c.write()), c);
        assert_eq!(Choice::read("nonsense\ncolor=zz\n"), Choice::USUAL);
        // a color of one's own ends "as the system"
        c.set("auto", "on"); assert!(c.auto); c.set("color", "FFFFFF"); assert!(!c.auto);
        assert_eq!(accent("[Colors:Selection]\nBackgroundNormal=1,2,3\n[General]\nAccentColor=9,8,7\n"), [9, 8, 7]);
        assert_eq!(accent("[Colors:Selection]\nBackgroundNormal=1,2,3\n[Other]\nAccentColor=9,8,7\n"), [1, 2, 3]);
        assert_eq!(accent("[General]\nAccentColor=\n"), [61, 174, 233]);
    }
    #[test]
    fn a_drawing() {
        let d = drawing(FAN, [0x4a, 0xa8, 0xff], true).unwrap();
        assert!(d.matches("#4aa8ff").count() == 2 && !d.to_lowercase().contains("e06c4c") && d.matches("#24262b").count() == 2);
        let d = drawing(FAN, [0x4a, 0xa8, 0xff], false).unwrap();
        assert!(d.contains("rx=\"14.5\" fill=\"none\"") && d.matches("#24262b").count() == 1);
        assert!(drawing("<svg fill=\"#ff0000\"/>", ORANGE, true).is_none());
    }
    #[test]
    fn a_painting() {
        let blue = [0x4a, 0xa8, 0xff];
        assert_eq!(recolor([224, 108, 76, 255], blue), [0x4a, 0xa8, 0xff, 255]);
        for p in [[36, 38, 43, 255], [250, 243, 230, 255], [255, 200, 61, 255], [255, 59, 78, 255], [0; 4]] { assert_eq!(recolor(p, blue), p) }
        // half orange, half tile: half blue, half tile
        let half = recolor([130, 73, 60, 255], blue);
        assert!(half.iter().zip([55u8, 103, 149, 255]).all(|(a, b)| a.abs_diff(b) <= 5), "{half:?}");
        assert_eq!(untile([36, 38, 43, 255], TILES[0]), [0; 4]);
        assert_eq!(untile([224, 108, 76, 255], TILES[0]), [224, 108, 76, 255]);
        let i = Image { w: 3, h: 2, px: vec![[1, 2, 3, 255], [0; 4], [9, 9, 9, 128], [255; 4], [7, 0, 7, 255], [5, 5, 5, 255]] };
        assert_eq!(picture::decode(png(&i), true).unwrap(), i);
    }
    #[test]
    fn there_and_back() {
        let p = places("back");
        assert!(!p.apply().unwrap() && !p.user.exists());
        let set = |t: &str| fs::write(&p.choice, t).unwrap();
        set("color=4AA8FF\n"); assert!(p.apply().unwrap());
        assert_eq!(all(&p.user), ["hicolor/256x256/apps/floppa-files.png", "hicolor/scalable/apps/floppaos-fans.svg"]);
        let px = picture::decode(fs::read(p.user.join("hicolor/256x256/apps/floppa-files.png")).unwrap(), true).unwrap().px;
        assert_eq!((px[0], px[8], px[9], px[20]), ([0x4a, 0xa8, 0xff, 255], [0; 4], [255, 200, 61, 255], [36, 38, 43, 255]));
        assert!(!p.apply().unwrap(), "nothing is new");
        set("color=4AA8FF\nfolders=on\n"); assert!(p.apply().unwrap());
        assert_eq!(all(&p.user)[..3], ["Fluent-dark/scalable/places/folder.svg", "Fluent-dark/scalable@2x@", "Fluent-dark/scalable@3x@"]);
        // as the system
        fs::write(&p.globals, "[General]\nAccentColor=1,2,3\n").unwrap(); set("auto=on\n"); assert!(p.apply().unwrap());
        assert!(fs::read_to_string(p.user.join("hicolor/scalable/apps/floppaos-fans.svg")).unwrap().contains("#010203"));
        fs::remove_file(&p.choice).unwrap(); assert!(p.apply().unwrap());
        assert_eq!((all(&p.user), p.state.exists()), (vec![], false));
    }
    #[test]
    fn what_is_not_ours_stays() {
        let p = places("stays");
        let (own, pack) = (p.user.join("hicolor/scalable/apps/floppaos-fans.svg"), p.user.join("Fluent-dark/index.theme"));
        for f in [&own, &pack] { fs::create_dir_all(f.parent().unwrap()).unwrap(); fs::write(f, "mine").unwrap() }
        fs::write(&p.choice, "color=4AA8FF\nfolders=on\n").unwrap(); p.apply().unwrap();
        assert_eq!(fs::read_to_string(&own).unwrap(), "mine"); assert!(!p.user.join("Fluent-dark/scalable").exists());
        fs::write(&p.state, "../../choice\n/etc/x/y\nhicolor/256x256/apps/floppa-files.png\n").unwrap(); fs::write(&p.choice, "").unwrap(); p.apply().unwrap();
        assert!(p.choice.exists() && own.exists() && pack.exists() && !p.user.join("hicolor/256x256").exists());
    }
}
