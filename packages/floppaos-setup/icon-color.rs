// One look for the icons of all our apps, as the user wants it: the color of the symbols, one background behind all of them, and the folders.
// For the page "Icon colors" in System Settings. SPDX-License-Identifier: GPL-3.0-or-later
//   icon-color --facts                what is chosen: {"color":"E06C4C","auto":false,"tile":true,"back":"24262B","apps":true,"folders":false,...}
//   icon-color --set color RRGGBB     also: auto on|off (the system's color), tile RRGGBB|on|off (the background; off: none), folders on|off,
//                                     apps on|off (Studio, FINALS DATA, Cut and the others with a logo of their own take the color too)
//   icon-color --apply                at every login, and when an app or the system's color changes: only does something when something is new
// Our drawings all have the same orange on the same dark tile. Apps with a logo have pictures with tiles of their own: the symbol is taken off it
// and put on the same background as all others. The copies go into the user's own icon folders, where every program looks first. The system's
// files are never touched.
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
struct Choice { color: Rgb, auto: bool, tile: Option<Rgb>, apps: bool, folders: bool }
impl Choice {
    const USUAL: Choice = Choice { color: ORANGE, auto: false, tile: Some(TILES[0]), apps: true, folders: false };
    fn read(t: &str) -> Choice {
        let mut c = Choice::USUAL;
        for (k, v) in t.lines().filter_map(|l| l.split_once('=')) {
            match k.trim() {
                "color" => if let Some(v) = rgb(v) { c.color = v },
                "auto" => c.auto = v.trim() == "on",
                // 0.7.14 knew only "on" and "off"
                "tile" => c.tile = if v.trim() == "off" { None } else { rgb(v).or(c.tile) },
                "apps" => c.apps = v.trim() != "off",
                "folders" => c.folders = v.trim() == "on",
                _ => {}
            }
        }
        c
    }
    fn write(&self) -> String {
        let on = |b| if b { "on" } else { "off" };
        format!("color={}\nauto={}\ntile={}\napps={}\nfolders={}\n", hex(self.color), on(self.auto), self.tile.map_or("off".into(), hex), on(self.apps), on(self.folders))
    }
    fn set(&mut self, key: &str, value: &str) -> Option<()> {
        let on = || match value { "on" => Some(true), "off" => Some(false), _ => None };
        match key {
            "color" => { self.color = rgb(value)?; self.auto = false }
            "auto" => self.auto = on()?,
            "tile" => self.tile = match value { "on" => Some(TILES[0]), "off" => None, v => Some(rgb(v)?) },
            "apps" => self.apps = on()?,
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
/// 0 black, 1 white
fn light(c: Rgb) -> f32 { (c[0] as f32 * 0.299 + c[1] as f32 * 0.587 + c[2] as f32 * 0.114) / 255.0 }
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb { std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round().clamp(0.0, 255.0) as u8) }
fn bright(t: Option<Rgb>) -> bool { t.is_some_and(|t| light(t) > 0.6) }
/// A symbol in nearly the color of its background would be gone: as much lighter or darker as it takes
fn seen(color: Rgb, tile: Option<Rgb>) -> Rgb {
    let Some(t) = tile else { return color };
    let to = if light(t) > 0.5 { [0; 3] } else { [255; 3] };
    (0..=10).map(|i| mix(color, to, i as f32 / 10.0)).find(|c| (light(*c) - light(t)).abs() >= 0.25).unwrap_or(to)
}
/// The whites and greys of a symbol: on a light background the other way round, and without their warm tint next to a color that is white or grey
fn grey(c: Rgb, tile: Option<Rgb>, color: Rgb) -> Rgb {
    // a yellow sun in a black and white picture would be the only color left
    if spread(c) >= 0.3 { return if plain(color) { [(light(c) * 245.0) as u8; 3] } else { c } }
    if bright(tile) { return [((1.0 - light(c)) * 235.0) as u8; 3] }
    if plain(color) { [(light(c) * 245.0) as u8; 3] } else { c }
}
fn plain(c: Rgb) -> bool { spread(c) < 0.1 }
/// Next to whites a color that is white or grey itself is a little quieter, or the two parts of a symbol would be one
fn beside(color: Rgb, tile: Option<Rgb>) -> Rgb { if plain(color) { mix(color, tile.unwrap_or(TILES[0]), 0.38) } else { color } }
fn spread(c: Rgb) -> f32 { (*c.iter().max().unwrap() - *c.iter().min().unwrap()) as f32 / 255.0 }

/// None: not one of ours
fn drawing(t: &str, color: Rgb, tile: Option<Rgb>) -> Option<String> {
    let low = t.to_ascii_lowercase();
    let (orange, dark) = (format!("#{}", hex(ORANGE).to_lowercase()), format!("#{}", hex(TILES[0]).to_lowercase()));
    if !low.contains(&orange) { return None }
    let mut color = seen(color, tile);
    if low.contains("#faf3e6") { color = beside(color, tile) }
    // the square behind everything is the first shape and as large as the picture
    let square = low.find("<rect width=\"64\" height=\"64\"").and_then(|from| Some(from + low[from..from + low[from..].find('>')?].find(&dark)?));
    let (mut out, mut at) = (String::with_capacity(t.len()), 0);
    while let Some(i) = low[at..].find('#').map(|i| i + at) {
        out += &t[at..i];
        let Some(c) = low.get(i + 1..i + 7).and_then(rgb) else { out.push('#'); at = i + 1; continue };
        let new = match tile {
            None if Some(i) == square => { out += "none"; at = i + 7; continue }
            Some(b) if c == TILES[0] => b,
            _ if c == ORANGE => color,
            _ if c == TILES[0] => c,
            _ => grey(c, tile, color),
        };
        out += &format!("#{}", hex(new).to_lowercase());
        at = i + 7;
    }
    Some(out + &t[at..])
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
/// A part of a picture in another size; every new dot is the mean of what lies below it
fn part(i: &Image, from: [f32; 4], side: usize) -> Image {
    let [x0, y0, x1, y1] = from;
    let (sx, sy) = ((x1 - x0) / side as f32, (y1 - y0) / side as f32);
    let n = (sx.max(sy).ceil() as usize * 2).clamp(2, 32);
    let at = |x: f32, y: f32| -> [f32; 4] {
        let (x, y) = ((x - 0.5).clamp(0.0, i.w as f32 - 1.0), (y - 0.5).clamp(0.0, i.h as f32 - 1.0));
        let (a, b, fx, fy) = (x as usize, y as usize, x.fract(), y.fract());
        let mut o = [0.0; 4];
        for (px, py, k) in [(a, b, (1.0 - fx) * (1.0 - fy)), (a + 1, b, fx * (1.0 - fy)), (a, b + 1, (1.0 - fx) * fy), (a + 1, b + 1, fx * fy)] {
            let p = i.px[py.min(i.h - 1) * i.w + px.min(i.w - 1)];
            let s = p[3] as f32 / 255.0 * k;
            for c in 0..3 { o[c] += p[c] as f32 * s }
            o[3] += s;
        }
        o
    };
    let mut px = Vec::with_capacity(side * side);
    for y in 0..side { for x in 0..side {
        let mut o = [0.0f32; 4];
        for v in 0..n { for u in 0..n { let p = at(x0 + (x as f32 + (u as f32 + 0.5) / n as f32) * sx, y0 + (y as f32 + (v as f32 + 0.5) / n as f32) * sy); for c in 0..4 { o[c] += p[c] } } }
        let s = o[3].max(1e-6);
        px.push(if o[3] < 1e-3 { [0; 4] } else { [0, 1, 2, 3].map(|c| if c == 3 { o[3] * 255.0 / (n * n) as f32 } else { o[c] / s }.round().clamp(0.0, 255.0) as u8) });
    } }
    Image { w: side, h: side, px }
}
/// How far a dot lies outside of the tile all our icons have (below 0: inside), in 64ths of the side
fn outside(x: usize, y: usize, side: usize) -> f32 {
    let p = |v: usize| ((v as f32 + 0.5) * 64.0 / side as f32 - 32.0).abs() - 17.5;
    let (x, y) = (p(x), p(y));
    (x.max(0.0).powi(2) + y.max(0.0).powi(2)).sqrt() + x.max(y).min(0.0) - 14.5
}

/// The picture of an app in our look, `side` dots wide. None: it has no tile, or it looks like that already.
/// `color`: None leaves a logo in its own colors
fn painting(d: &[u8], color: Rgb, tile: Option<Rgb>, apps: bool, side: usize) -> Option<Vec<u8>> {
    let i = picture::decode(d.to_vec(), true).ok()?;
    if i.w != i.h || i.w < 16 { return None }
    // the color there is most of is the tile
    let mut count = std::collections::HashMap::<Rgb, usize>::new();
    for p in i.px.iter().filter(|p| p[3] == 255) { *count.entry([p[0], p[1], p[2]]).or_default() += 1 }
    let (back, n) = count.iter().map(|(c, n)| (*c, *n)).max_by_key(|(c, n)| (*n, *c))?;
    if n * 4 < i.px.len() { return None }
    let ours = TILES.contains(&back) && count.get(&ORANGE).is_some_and(|n| n * 200 > i.px.len());
    // some tiles do not fill their picture
    let solid = |k: &usize| i.px[*k][3] > 127;
    let all = || (0..i.px.len()).filter(solid);
    let (x0, x1) = (all().map(|k| k % i.w).min()?, all().map(|k| k % i.w).max()? + 1);
    let (y0, y1) = (all().map(|k| k / i.w).min()?, all().map(|k| k / i.w).max()? + 1);
    if x1 - x0 < i.w / 2 || (x1 - x0).abs_diff(y1 - y0) > 2 { return None }
    let full = x1 - x0 + 2 >= i.w;
    if ours && full && back == TILES[0] && color == ORANGE && tile == Some(TILES[0]) { return None }
    let from = if full { [0.0, 0.0, i.w as f32, i.h as f32] } else { [x0 as f32, y0 as f32, x1 as f32, y1 as f32] };
    let mut o = part(&i, from, side);

    let solid_back = [back[0], back[1], back[2]];
    let colored_tile = spread(back) > 0.35;
    // the colors of a logo, and the brightest of them: it becomes the new color, the others stay as much darker as they are
    let strong = |p: &Pixel| spread([p[0], p[1], p[2]]) > 0.35;
    let apart = |p: &Pixel| (0..3).map(|k| p[k].abs_diff(back[k])).max().unwrap() > 60;
    let free: Vec<&Pixel> = o.px.iter().filter(|p| p[3] == 255 && apart(p)).collect();
    let top = free.iter().filter(|p| strong(p)).map(|p| light([p[0], p[1], p[2]])).fold(0.0, f32::max);
    let whites = free.iter().filter(|p| !strong(p) && light([p[0], p[1], p[2]]) > 0.7).count() * 5 > free.len();
    let usual = color == ORANGE;
    let to = seen(color, tile);
    let part_color = if whites { beside(to, tile) } else { to };
    let own = seen(solid_back, tile);
    for (k, p) in o.px.iter_mut().enumerate() {
        let out = outside(k % side, k / side, side);
        let was = *p;
        let flat = if was[3] == 0 { [0; 4] } else { [was[0], was[1], was[2], 255] };
        let mut f = if was[3] == 0 { [0; 4] } else { untile(flat, solid_back) };
        // a thin frame around a tile, and what its rounder corner leaves
        if out > -4.0 && (was[3] < 250 || (0..3).map(|k| was[k].abs_diff(back[k])).max().unwrap() < 50) { f = [0; 4] }
        if f[3] > 0 {
            let c = [f[0], f[1], f[2]];
            let c = if ours { let q = recolor([c[0], c[1], c[2], 255], part_color); if q[..3] == c { grey(c, tile, color) } else { [q[0], q[1], q[2]] } }
                else if colored_tile { if apps && !usual { to } else { own } }
                else if apps && !usual {
                    let share = ((spread(c) - 0.1) / 0.2).clamp(0.0, 1.0);
                    let quiet = if top > 0.0 { (light(c) / top).clamp(0.0, 1.0) } else { 1.0 };
                    mix(grey(c, tile, color), mix(tile.unwrap_or(TILES[0]), part_color, 0.35 + 0.65 * quiet), share)
                } else { grey(c, tile, ORANGE) };
            f = [c[0], c[1], c[2], f[3]];
        }
        let cover = (0.5 - out * side as f32 / 64.0).clamp(0.0, 1.0);
        *p = match tile {
            Some(t) => { let c = mix(t, [f[0], f[1], f[2]], f[3] as f32 / 255.0); [c[0], c[1], c[2], (cover * 255.0).round() as u8] }
            None => [f[0], f[1], f[2], (f[3] as f32 * cover).round() as u8],
        };
        if p[3] == 0 { *p = [0; 4] }
    }
    Some(png(&o))
}
/// Not packed: a picture of ours has 256 KB then, and there are about twenty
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
        let mut all: Vec<_> = sizes.flat_map(|d| names(&self.system.join(&d)).into_iter().map(move |n| (d.clone(), n))).filter(|f| (f.1.starts_with("floppa") || f.1.starts_with("io.github.kianfloppa.")) && (f.1.ends_with(".svg") || f.1.ends_with(".png"))).collect();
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
        for (d, n) in self.ours() {
            let read = |d: &Path| fs::read(self.system.join(d).join(&n));
            let Ok(was) = read(&d) else { continue };
            let new = if n.ends_with(".svg") {
                if color == ORANGE && c.tile == Some(TILES[0]) { continue }
                drawing(&String::from_utf8_lossy(&was), color, c.tile).map(String::into_bytes)
            } else {
                // "hicolor/48x48/apps": small ones are made from the large one, if there is one
                let Some(side) = d.iter().nth(1).and_then(|s| s.to_str()?.split('x').next()?.parse::<usize>().ok()).filter(|s| (16..=512).contains(s)) else { continue };
                let large = read(Path::new("hicolor/256x256/apps")).unwrap_or(was);
                painting(&large, color, c.tile, c.apps, side)
            };
            if let Some(new) = new { out.push((d.join(n), new)) }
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
    /// What the copies are made from: the same again means there is nothing to do, and no picture has to be read
    fn key(&self, c: &Choice, color: Rgb) -> String {
        let about = |(d, n): (PathBuf, String)| {
            let p = d.join(n);
            let m = fs::metadata(self.system.join(&p)).ok();
            let time = m.as_ref().and_then(|m| m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_nanos());
            format!("{} {time} {}\n", p.display(), m.map_or(0, |m| m.len()))
        };
        format!("2 {}\n{}{}", hex(color), c.write(), self.ours().into_iter().chain(if c.folders { self.folders() } else { vec![] }).map(about).collect::<String>())
    }
    /// True: something is different now
    fn apply(&self) -> std::io::Result<bool> {
        let c = self.chosen();
        let color = if c.auto { self.accent() } else { c.color };
        let before: BTreeSet<PathBuf> = fs::read_to_string(&self.state).unwrap_or_default().lines().map(PathBuf::from).filter(|p| safe(p)).collect();
        let (key, kept) = (self.key(&c, color), self.state.with_extension("key"));
        if fs::read_to_string(&kept).is_ok_and(|k| k == key) && before.iter().all(|p| self.user.join(p).exists()) { return Ok(false) }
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
        fs::create_dir_all(kept.parent().unwrap())?;
        fs::write(kept, key)?;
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
            let mut have: Vec<String> = p.ours().into_iter().filter_map(|f| Some(f.1.rsplit_once('.')?.0.to_string())).collect();
            have.sort(); have.dedup();
            println!("{{\"color\":\"{}\",\"auto\":{},\"tile\":{},\"back\":\"{}\",\"apps\":{},\"folders\":{},\"accent\":\"{}\",\"have\":\" {} \"}}", hex(if c.auto { a } else { c.color }), c.auto, c.tile.is_some(), c.tile.map_or(String::new(), hex), c.apps, c.folders, hex(a), have.join(" "));
        }
        ["--apply"] => match p.apply() { Ok(true) => announce(&p), Ok(false) => {} Err(e) => { eprintln!("error: {e}"); std::process::exit(1) } },
        ["--set", key, value] => {
            let mut c = p.chosen();
            if c.set(key, value).is_none() { eprintln!("error: unknown choice"); std::process::exit(2) }
            let done = fs::create_dir_all(p.choice.parent().unwrap()).and_then(|_| if c == Choice::USUAL { fs::remove_file(&p.choice).or(Ok(())) } else { fs::write(&p.choice, c.write()) }).and_then(|_| p.apply());
            if matches!(done, Ok(true)) { announce(&p) }
            // also right after the update that brought it, without signing in again
            run("systemctl", &["--user", "--no-block", "start", "floppaos-icons.path"]);
            println!("{{\"wrong\":\"{}\"}}", if done.is_ok() { "" } else { "The icons could not be written. Is the drive full?" });
        }
        _ => { eprintln!("icon-color --facts | --set color|auto|tile|apps|folders VALUE | --apply"); std::process::exit(2) }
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
        let mut px = vec![[36, 38, 43, 255]; 4096]; for y in 20..44 { px[y * 64 + 20..y * 64 + 44].fill([224, 108, 76, 255]) } px[30 * 64 + 50..30 * 64 + 54].fill([255, 200, 61, 255]);
        put("hicolor/256x256/apps/floppa-files.png", &png(&Image { w: 64, h: 64, px }));
        put("Fluent-dark/scalable/places/folder.svg", b"<svg fill=\"#198ee6\"/>");
        put("Fluent-dark/scalable/places/network.svg", b"<svg fill=\"#ffffff\"/>");
        Places { system: d.join("sys"), user: d.join("user/icons"), choice: d.join("choice"), state: d.join("state/list"), globals: d.join("globals"), cache: d.join("cache") }
    }
    fn all(d: &Path) -> Vec<String> { let mut l = vec![]; for n in names(d) { let p = d.join(&n); if p.is_symlink() { l.push(n + "@") } else if p.is_dir() { l.extend(all(&p).into_iter().map(|x| format!("{n}/{x}"))) } else { l.push(n) } } l }

    #[test]
    fn colors_and_choices() {
        assert_eq!((rgb("#e06c4c"), rgb("E06C4"), rgb("E06C4G"), rgb("é6c4c")), (Some(ORANGE), None, None, None));
        let mut c = Choice::USUAL;
        assert!(c.set("color", "4AA8FF").is_some() && c.set("tile", "off").is_some() && c.set("apps", "off").is_some() && c.set("tile", "black").is_none() && c.set("auto", "x").is_none() && c.set("x", "on").is_none());
        assert_eq!(Choice::read(&c.write()), c);
        assert_eq!(Choice::read("nonsense\ncolor=zz\n"), Choice::USUAL);
        c.set("tile", "000000"); assert_eq!((c.tile, Choice::read(&c.write()) == c), (Some([0; 3]), true));
        c.set("tile", "on"); assert_eq!(c.tile, Some(TILES[0]));
        // what 0.7.14 wrote
        assert_eq!((Choice::read("tile=on\n").tile, Choice::read("tile=off\n").tile), (Some(TILES[0]), None));
        // a color of one's own ends "as the system"
        c.set("auto", "on"); assert!(c.auto); c.set("color", "FFFFFF"); assert!(!c.auto);
        assert_eq!(accent("[Colors:Selection]\nBackgroundNormal=1,2,3\n[General]\nAccentColor=9,8,7\n"), [9, 8, 7]);
        assert_eq!(accent("[Colors:Selection]\nBackgroundNormal=1,2,3\n[Other]\nAccentColor=9,8,7\n"), [1, 2, 3]);
        assert_eq!(accent("[General]\nAccentColor=\n"), [61, 174, 233]);
    }
    #[test]
    fn a_drawing() {
        let (blue, dark) = ([0x4a, 0xa8, 0xff], Some(TILES[0]));
        let d = drawing(FAN, blue, dark).unwrap();
        assert!(d.matches("#4aa8ff").count() == 2 && !d.to_lowercase().contains("e06c4c") && d.matches("#24262b").count() == 2);
        let d = drawing(FAN, blue, None).unwrap();
        assert!(d.contains("rx=\"14.5\" fill=\"none\"") && d.matches("#24262b").count() == 1);
        // full black, and what is cut out of a symbol shows it too
        assert_eq!(drawing(FAN, blue, Some([0; 3])).unwrap().matches("#000000").count(), 2);
        // whites on a white background turn dark
        let d = drawing(&FAN.replace("</svg>", "<path fill=\"#faf3e6\"/></svg>"), blue, Some([255; 3])).unwrap();
        assert!(!d.contains("#faf3e6") && d.contains("url(#a)") == false && d.matches("#ffffff").count() == 2);
        assert!(drawing("<svg fill=\"#ff0000\"/>", ORANGE, dark).is_none());
        assert_eq!(drawing("<svg fill=\"#e06c4c\" x=\"url(#é)#\"/>", ORANGE, dark).unwrap(), "<svg fill=\"#e06c4c\" x=\"url(#é)#\"/>");
    }
    #[test]
    fn always_to_be_seen() {
        for tile in [[0; 3], [255; 3], TILES[0], [0x4a, 0xa8, 0xff], [128; 3]] { for c in [[0; 3], [255; 3], ORANGE, [0x4a, 0xa8, 0xff], [128; 3]] {
            assert!((light(seen(c, Some(tile))) - light(tile)).abs() > 0.24, "{c:?} on {tile:?}");
        } }
        assert_eq!((seen(ORANGE, Some(TILES[0])), seen([0; 3], None)), (ORANGE, [0; 3]));
    }
    /// A tile with a symbol in the middle; `edge`: how far the tile stays away from the edge of the picture
    fn logo(tile: Rgb, symbol: Rgb, edge: usize) -> Vec<u8> {
        let on = |v: usize, from: usize| (from..64 - from).contains(&v);
        png(&Image { w: 64, h: 64, px: (0..4096).map(|k| (k % 64, k / 64)).map(|(x, y)| if on(x, 22) && on(y, 22) { [symbol[0], symbol[1], symbol[2], 255] } else if on(x, edge) && on(y, edge) { [tile[0], tile[1], tile[2], 255] } else { [0; 4] }).collect() })
    }
    #[test]
    fn logos_get_the_same_background() {
        let (red, yellow) = ([255, 59, 78], [255, 200, 40]);
        for (tile, symbol, edge) in [([15, 15, 18], red, 0), ([26, 29, 33], red, 4), (yellow, [20, 20, 22], 0)] {
            for back in [[0; 3], TILES[0], [255; 3]] {
                let see = |color, apps| picture::decode(painting(&logo(tile, symbol, edge), color, Some(back), apps, 64).unwrap(), true).unwrap().px;
                let px = see([0x4a, 0xa8, 0xff], true);
                let want = seen([0x4a, 0xa8, 0xff], Some(back));
                assert_eq!((px[0], px[64 * 4 + 32], px[64 * 32 + 1]), ([0; 4], [back[0], back[1], back[2], 255], [back[0], back[1], back[2], 255]), "{tile:?}");
                assert_eq!(px[64 * 32 + 32], [want[0], want[1], want[2], 255], "{tile:?} on {back:?}");
                // its own colors: as they were, and a symbol on a colored tile takes the color of the tile
                let own = if tile == yellow { seen(yellow, Some(back)) } else { red };
                for px in [see(ORANGE, true), see([0x4a, 0xa8, 0xff], false)] { assert_eq!(px[64 * 32 + 32], [own[0], own[1], own[2], 255]) }
            }
            let px = picture::decode(painting(&logo(tile, symbol, edge), red, None, true, 48).unwrap(), true).unwrap();
            assert_eq!((px.w, px.px[48 * 24 + 1], px.px[48 * 24 + 24][3]), (48, [0; 4], 255));
        }
        // no tile, or hardly anything there: left alone
        assert!(painting(&logo([0; 3], red, 20), red, None, true, 64).is_none() && painting(b"no picture", red, None, true, 64).is_none());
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
        assert_eq!((px[256 * 128 + 128], px[0], px[256 * 40 + 128]), ([0x4a, 0xa8, 0xff, 255], [0; 4], [36, 38, 43, 255]));
        assert!(!p.apply().unwrap(), "nothing is new");
        fs::remove_file(p.user.join("hicolor/scalable/apps/floppaos-fans.svg")).unwrap(); assert!(p.apply().unwrap(), "a lost copy comes back");
        set("color=4AA8FF\nfolders=on\n"); assert!(p.apply().unwrap());
        assert_eq!(all(&p.user)[..3], ["Fluent-dark/scalable/places/folder.svg", "Fluent-dark/scalable@2x@", "Fluent-dark/scalable@3x@"]);
        // as the system
        fs::write(&p.globals, "[General]\nAccentColor=90,200,20\n").unwrap(); set("auto=on\n"); assert!(p.apply().unwrap());
        assert!(fs::read_to_string(p.user.join("hicolor/scalable/apps/floppaos-fans.svg")).unwrap().contains("#5ac814"));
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
