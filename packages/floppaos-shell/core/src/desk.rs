// SPDX-License-Identifier: GPL-3.0-or-later
//! The desktop: the wallpaper and the icons on it, one for each monitor. Which files there are and where they lie says our core (floppaos-desktop).
//! The wallpaper is drawn once and then lies with the window manager; the icons are a surface of their own on top of it, only as big as the part where there are some.
use crate::{HIGH, LEFT_BUTTON, RIGHT_BUTTON, Shell, Spot, What, child::Core, files, keys::Keys, kinds, launch, menu::{self, Do, Entry}, paint::{Canvas, INK, Rgba}, picture, s, living::Want, ui::{BOTTOM, CLICK_KEYS, LEFT, Look, RIGHT, TOP}, work::{self, How}};
use resvg::tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

type Conf = HashMap<String, String>;
#[derive(Clone, PartialEq, Debug)]
enum Wall { Color([u8; 3]), Living(Want), Picture(PathBuf, i64, [u8; 3]) }
struct Label { p: Pixmap, wide: f32, high: f32, cut: bool }
struct Item { key: String, name: String, title: String, odd: bool, dir: bool, link: bool, broken: bool, icon: String, kind: String, url: String, path: PathBuf, size: i64, time: i64, col: i32, row: i32, label: Option<Label>, icons: Vec<String>, small: Option<Option<Pixmap>> }
/// A name that is being written: the letters, where the mark is, where the chosen part begins
pub struct Field { key: String, text: Vec<char>, at: usize, from: usize }
/// The button is down: where, on which icon, what was chosen before, whether it is a frame already, whether only this icon stays chosen when it goes up
struct Press { at: (f32, f32), item: Option<String>, before: HashSet<String>, frame: bool, late: bool }
struct Carried { view: i64, keys: Vec<String>, from: (i32, i32), files: Vec<PathBuf>, source: u32, picture: u32 }
struct View {
    screen: i64, monitor: u32, base: u32, icons: u32, frame: [u32; 5], conf: Conf, wall: Wall, size: (f32, f32), scale: f32, grid: (i32, i32), cell: (f32, f32), icon: f32, lines: usize,
    items: Vec<Item>, there: bool, chosen: HashSet<String>, over: Option<usize>, current: Option<String>, anchor: Option<String>, keys: bool, press: Option<Press>, scroll: f32, most: f32, stale: bool, field: Option<Field>,
    /// dragged over this cell, or into this icon
    drop: Option<((i32, i32), Option<usize>)>,
}
enum For { Paste(i64, (i32, i32)), Drop(i64, (i32, i32), Option<String>), Name }
struct Reading { from: OwnedFd, got: Vec<u8>, what: For, cut: bool }

pub struct Desk {
    core: Core, views: Vec<View>, own: Value, work: work::Work, pub keys: Keys, unit: f32, pt: f32, twice: u128, single: bool, last: Option<(Instant, String)>, slow: Option<(Instant, String)>,
    pub held: Option<(u32, Instant)>, cut: HashSet<PathBuf>, clip: (u32, Vec<PathBuf>, bool), carried: Option<Carried>, reading: Vec<Reading>, walls: Vec<(i64, (u32, u32), picture::Work, OwnedFd)>, small: Option<(picture::Work, Vec<PathBuf>)>, tried: HashSet<(PathBuf, i64)>,
    /// a file that is just made gets its name as soon as it is there; where the menu was opened
    wish: Option<String>, rest: Option<Instant>, cell: (i64, (i32, i32)), pub here: Option<(f32, f32)>,
}

/// How big the field for a name is
const FIELD: (f32, f32) = (186.0, 28.0);
const ORDERS: [i64; 5] = [-1, 0, 1, 6, 2];
const SIZES: [f32; 7] = [22.0, 32.0, 48.0, 64.0, 96.0, 128.0, 256.0];
fn own_file() -> PathBuf { files::config().join("floppaos/desktop.json") }
pub fn rgb(t: &str) -> Option<[u8; 3]> {
    if let Some(h) = t.strip_prefix('#') { let n = u32::from_str_radix(h.get(h.len().checked_sub(6)?..)?, 16).ok()?; return Some([(n >> 16) as u8, (n >> 8) as u8, n as u8]) }
    let l: Vec<u8> = t.split(',').filter_map(|n| n.trim().parse().ok()).collect();
    (l.len() >= 3).then(|| [l[0], l[1], l[2]])
}
/// The settings that Plasma has for the desktop of this screen: its icons, its wallpaper
fn plasma(screen: i64) -> (Conf, Wall, Value) {
    let i = files::read("plasma-org.kde.plasma.desktop-appletsrc");
    let mut of: Vec<(i64, &String, &str)> = i.iter().filter_map(|(g, v)| { let p = v.get("plugin")?.as_str(); let n = ["org.floppaos.desktop", "org.kde.plasma.folder", "org.kde.desktopcontainment"].iter().position(|x| *x == p)?; (v.get("lastScreen").and_then(|s| s.parse().ok()).unwrap_or(0) == screen).then_some((n as i64, g, p)) }).collect();
    of.sort();
    let black = Wall::Color([0; 3]);
    let Some((_, g, _)) = of.first() else { return (Conf::new(), black, json!([])) };
    let get = |t: &str| i.get(&format!("{g}]{t}")).cloned().unwrap_or_default();
    let w = i[*g].get("wallpaperplugin").map(String::as_str).unwrap_or_default().to_string();
    let c = get(&format!("[Wallpaper][{w}][General"));
    let color = c.get("Color").and_then(|c| rgb(c)).unwrap_or([0; 3]);
    let wall = match w.as_str() {
        "org.kde.color" => Wall::Color(color),
        "org.kde.image" | "org.kde.slideshow" => c.get("Image").and_then(|u| files::from_url(u).or_else(|| u.starts_with('/').then(|| u.clone()))).and_then(|p| best(Path::new(&p))).map_or(black, |p| Wall::Picture(p, c.get("FillMode").and_then(|f| f.parse().ok()).unwrap_or(2), color)),
        "org.floppaos.living" => Wall::Living(Want::new(c)),
        _ => black,
    };
    let m = i.get("ScreenMapping").cloned().unwrap_or_default();
    let l = |k: &str| json!(m.get(k).map(|l| files::list(l, ',')).unwrap_or_default());
    (get("[General"), wall, json!(["screens", l("screenMapping"), l("itemsOnDisabledScreens")]))
}
/// A wallpaper can be a folder with the same picture in several sizes
fn best(p: &Path) -> Option<PathBuf> {
    if !p.is_dir() { return p.exists().then(|| p.into()) }
    let size = |f: &PathBuf| f.file_stem().and_then(|n| n.to_string_lossy().split_once('x').and_then(|(a, b)| Some(a.parse::<u64>().ok()? * b.parse::<u64>().ok()?))).unwrap_or(0);
    std::fs::read_dir(p.join("contents/images")).ok()?.flatten().map(|e| e.path()).max_by_key(size)
}
fn inside(r: (f32, f32, f32, f32), x: f32, y: f32) -> bool { x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3 }

impl Desk {
    pub fn new() -> Desk {
        let g = files::read("kdeglobals");
        let of = |a: &str, b: &str| g.get(a).and_then(|g| g.get(b)).cloned();
        let pt = of("General", "font").and_then(|f| f.split(',').nth(1).and_then(|n| n.trim().parse::<f32>().ok())).filter(|n| (5.0..40.0).contains(n)).unwrap_or(10.0);
        // the height of a line, as Plasma counts it: with other numbers the grid would be another one
        let unit = (pt * 4.0 / 3.0 * 1.362).round();
        Desk {
            core: Core::new("/usr/lib/floppaos/desktop", "FLOPPAOS_DESKTOP"), views: vec![], own: std::fs::read(own_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({})), work: work::Work::default(), keys: Keys::new(), unit: unit + unit % 2.0, pt: pt * 4.0 / 3.0,
            twice: of("KDE", "DoubleClickInterval").and_then(|n| n.parse().ok()).unwrap_or(400), single: files::yes(of("KDE", "SingleClick").as_ref(), false), last: None, slow: None, held: None, cut: HashSet::new(), clip: (0, vec![], false), carried: None, reading: vec![], walls: vec![], small: None, tried: HashSet::new(), wish: None, rest: None, cell: (0, (0, 0)), here: None,
        }
    }
    /// Which desktops are living ones
    pub fn living(&self) -> Vec<(usize, Want)> { self.views.iter().enumerate().filter_map(|(n, v)| if let Wall::Living(w) = &v.wall { Some((n, w.clone())) } else { None }).collect() }
    pub fn monitor(&self, n: usize) -> u32 { self.views[n].monitor }
    pub fn screen(&self, n: usize) -> i64 { self.views[n].screen }
    /// Its number, its surface, how much room there is above the taskbar, its scale
    pub fn place(&self, n: usize) -> (i64, u32, (f32, f32), f32) { let v = &self.views[n]; (v.screen, v.base, v.size, v.scale) }
    pub fn field(&self) -> Option<&Field> { self.views.iter().find_map(|v| v.field.as_ref()) }
    fn view(&self, id: i64) -> Option<usize> { self.views.iter().position(|v| v.screen == id) }
    pub fn of(&self, key: u32) -> Option<usize> { self.views.iter().position(|v| v.base == key && key != 0) }
    fn keep(&self) {
        let (f, t) = (own_file(), self.own.to_string());
        let new = f.with_extension("new");
        if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
        if let Err(e) = std::fs::write(&new, t).and_then(|()| std::fs::rename(&new, &f)) { eprintln!("shell: {}: {e}", f.display()) }
    }
    fn set(&mut self, n: usize, k: &str, v: String) {
        let id = self.views[n].screen.to_string();
        self.views[n].conf.insert(k.into(), v.clone());
        if !self.own["icons"][&id].is_object() { self.own["icons"][&id] = Value::Object(Map::new()) }
        self.own["icons"][&id][k] = v.into();
        self.keep();
    }
    pub fn fds(&self, into: &mut Vec<(i32, bool)>) {
        into.push((self.core.fd(), false));
        into.extend(self.walls.iter().map(|w| (w.2.fd(), false)));
        into.extend(self.small.iter().map(|w| (w.0.fd(), false)));
        into.extend(self.reading.iter().map(|r| (r.from.as_raw_fd(), false)));
    }
    pub fn again(&self) -> impl Iterator<Item = Instant> { self.core.again.into_iter().chain(self.held.map(|h| h.1)).chain(self.slow.as_ref().map(|s| s.0)).chain(self.rest) }
}

impl View {
    fn num(&self, k: &str, or: i64) -> i64 { self.conf.get(k).and_then(|v| v.trim().parse().ok()).unwrap_or(or) }
    fn yes(&self, k: &str, or: bool) -> bool { files::yes(self.conf.get(k), or) }
    fn item(&self, key: &str) -> Option<usize> { self.items.iter().position(|i| i.key == key) }
    fn picked(&self) -> impl Iterator<Item = &Item> { self.items.iter().filter(|i| self.chosen.contains(&i.key)) }
    fn mirrored(&self) -> bool { self.num("alignment", 0) == 1 }
    fn corner(&self, col: i32, row: i32) -> (f32, f32) { (if self.mirrored() { self.size.0 - (col + 1) as f32 * self.cell.0 } else { col as f32 * self.cell.0 }, row as f32 * self.cell.1 - self.scroll) }
    fn cell_at(&self, x: f32, y: f32) -> (i32, i32) { ((((if self.mirrored() { self.size.0 - x } else { x }) / self.cell.0) as i32).max(0), (((y + self.scroll) / self.cell.1) as i32).max(0)) }
    /// The part of an icon that can be hit: not the empty rest of its cell
    fn body(&self, i: &Item) -> (f32, f32, f32, f32) {
        let ((x, y), (lw, lh)) = (self.corner(i.col, i.row), i.label.as_ref().map_or((0.0, 0.0), |l| (l.wide, l.high)));
        let w = (self.icon.max(lw) + 12.0).min(self.cell.0 - 4.0);
        (x + (self.cell.0 - w) / 2.0, y, w, self.icon + lh + 9.0)
    }
    fn hit(&self, x: f32, y: f32) -> Option<usize> { self.items.iter().rposition(|i| inside(self.body(i), x, y)) }
    /// The settings in the way the core wants them
    fn want(&self) -> Value {
        let sort = ORDERS.iter().position(|o| *o == self.num("sortMode", 0)).unwrap_or(0);
        let t = |k: &str, or: &str| self.conf.get(k).cloned().unwrap_or(or.into());
        json!({"url": t("url", "desktop:/"), "screen": self.screen, "activity": "", "size": format!("{}x{}", self.size.0.round(), (self.size.1 + HIGH).round()), "cols": self.grid.0, "rows": self.grid.1, "columns": self.num("arrangement", 0) == 1,
            "sort": sort, "desc": self.yes("sortDesc", false), "dirsFirst": self.yes("sortDirsFirst", true), "hidden": self.yes("showHiddenFiles", false), "filter": self.num("filterMode", 0), "pattern": t("filterPattern", "*"), "positions": t("positions", ""), "last": t("last", "")})
    }
}

/// Words over several lines, as many as there may be, the last one cut
fn wrap(f: &mut crate::paint::Fonts, t: &str, size: f32, most: f32, lines: usize) -> (Vec<String>, bool) {
    let c: Vec<char> = t.chars().map(|c| if c.is_control() { ' ' } else { c }).take(300).collect();
    let (mut l, mut at) = (vec![], 0);
    while at < c.len() {
        if l.len() + 1 == lines { let rest: String = c[at..].iter().collect(); let one = f.cut(rest.trim(), size, most); let cut = one != rest.trim(); l.push(one); return (l, cut) }
        let (mut end, mut w, mut good) = (at, 0.0, None);
        while end < c.len() {
            w += f.wide(&c[end].to_string(), size);
            if w > most && end > at { break }
            end += 1;
            if matches!(c[end - 1], ' ' | '-' | '_' | '.') { good = Some(end) }
        }
        let end = if end == c.len() { end } else { good.unwrap_or(end) };
        l.push(c[at..end].iter().collect::<String>().trim().to_string());
        at = end;
    }
    (l, false)
}
/// A name that can be read on every wallpaper: letters with a dark edge
fn label(f: &mut crate::paint::Fonts, th: &mut crate::theme::Theme, t: &str, d: (f32, f32, f32), lines: usize, scale: f32, ink: Rgba) -> Option<Label> {
    let (size, unit, most) = d;
    let (l, cut) = wrap(f, t, size, most, lines);
    let wide = l.iter().map(|t| f.wide(t, size)).fold(1.0, f32::max).ceil() + 2.0;
    let high = unit * l.len().max(1) as f32;
    let mut c = Canvas { p: Pixmap::new(((wide * scale).ceil() as u32).max(1), ((high * scale).ceil() as u32).max(1))?, s: scale, fonts: f, theme: th };
    for (i, t) in l.iter().enumerate() { c.text(t, size, wide / 2.0, unit * i as f32 + unit * 0.76, 0.5, ink) }
    let (w, h, letters) = (c.p.width() as i32, c.p.height() as i32, c.p);
    let mut out = letters.clone();
    let far = scale.round().max(1.0) as i32;
    let a: Vec<u8> = letters.data().chunks_exact(4).map(|p| p[3]).collect();
    for (i, p) in out.data_mut().chunks_exact_mut(4).enumerate() {
        let (x, y, own) = (i as i32 % w, i as i32 / w, u32::from(a[i]));
        let mut near = 0;
        for dy in -far..=far { for dx in -far..=far { let (x, y) = (x + dx, y + dy); if x >= 0 && y >= 0 && x < w && y < h { near = near.max(a[(y * w + x) as usize]) } } }
        // the edge below, the letter above it; the colours are already multiplied
        let edge = u32::from(near) * 190 / 255;
        p[3] = (own + edge * (255 - own) / 255) as u8;
    }
    Some(Label { p: out, wide, high, cut })
}

impl Shell {
    // ---- the monitors

    pub fn desks(&mut self) {
        if !self.ui.can() || !self.ui.can_lie() { return }
        let mut there: Vec<(u32, String)> = self.ui.monitors.iter().map(|m| (m.0, m.1.name.clone())).collect();
        // the order that is set in System Settings: the first one is Plasma's screen 0
        let order = self.ui.order.clone();
        there.sort_by_key(|t| order.iter().position(|o| *o == t.1).unwrap_or(usize::MAX));
        let now: Vec<(i64, u32)> = there.iter().enumerate().map(|(i, t)| (i as i64, t.0)).collect();
        for v in self.desk.views.extract_if(.., |v| !now.contains(&(v.screen, v.monitor))).collect::<Vec<_>>() {
            for k in v.frame.into_iter().chain([v.icons, v.base]) { self.ui.close(k) }
            self.desk.core.tell(&json!(["gone", v.screen]));
        }
        for (i, (monitor, _)) in there.into_iter().enumerate() {
            let screen = i as i64;
            if self.desk.view(screen).is_some() { continue }
            let base = self.ui.add(&Look { monitor, layer: 0, anchor: TOP | BOTTOM | LEFT | RIGHT, size: (0, 0), margin: [0; 4], zone: -1, keys: CLICK_KEYS, name: "desktop" });
            let (mut conf, wall, mapped) = plasma(screen);
            if self.desk.views.is_empty() { self.desk.core.tell(&if let Some(l) = self.desk.own.get("where") { json!(["screens", l, []]) } else { mapped }) }
            for (k, v) in self.desk.own["icons"][screen.to_string()].as_object().into_iter().flatten() { conf.insert(k.clone(), v.as_str().unwrap_or_default().into()); }
            self.desk.views.push(View { screen, monitor, base, icons: 0, frame: [0; 5], conf, wall, size: (0.0, 0.0), scale: 1.0, grid: (0, 0), cell: (1.0, 1.0), icon: 64.0, lines: 2, items: vec![], there: true, chosen: HashSet::new(), over: None, current: None, anchor: None, keys: false, press: None, scroll: 0.0, most: 0.0, stale: false, field: None, drop: None });
        }
        self.desk.views.sort_by_key(|v| v.screen);
    }
    /// The window manager took it away: it is made again
    pub fn desk_gone(&mut self, k: u32) { for v in self.desk.views.extract_if(.., |v| v.base == k).collect::<Vec<_>>() { for k in v.frame.into_iter().chain([v.icons, v.base]) { self.ui.close(k) } } self.desks() }
    /// The monitor has said how big it is
    pub fn desk_ready(&mut self, n: usize) {
        let v = &self.desk.views[n];
        let (key, (w, h), px, scale) = (v.base, self.ui.size(v.base), self.ui.pixels(v.base), self.ui.scale(v.base));
        let size = (w as f32, h as f32 - HIGH);
        if v.size == size && v.scale == scale || w == 0 { return }
        let v = &mut self.desk.views[n];
        (v.size, v.scale) = (size, scale);
        for i in &mut v.items { (i.label, i.small) = (None, None) }
        match v.wall.clone() {
            Wall::Living(_) => { let _ = self.ui.plain(key, [0, 0, 0, 255]); }
            Wall::Color(c) => { let _ = self.ui.plain(key, [c[0], c[1], c[2], 255]); }
            Wall::Picture(f, fill, c) => {
                let _ = self.ui.plain(key, [c[0], c[1], c[2], 255]);
                let id = v.screen;
                self.desk.walls.retain(|w| w.0 != id);
                if let Some((w, f)) = picture::wall(&f, fill, c, px) { self.desk.walls.push((id, px, w, f)) }
            }
        }
        self.desk_grid(n);
    }
    fn desk_grid(&mut self, n: usize) {
        let u = self.desk.unit;
        let v = &mut self.desk.views[n];
        (v.icon, v.lines) = (SIZES[v.num("iconSize", 3).clamp(0, 6) as usize], v.num("textLines", 2).clamp(1, 6) as usize);
        // as many cells as with Plasma, so the places of before fit
        let cols = (v.size.0 / (v.icon + 2.0 * u + 8.0).max(16.0 * (v.num("labelWidth", 1) as f32 * 2.0 + 4.0))).floor().max(1.0);
        let rows = (v.size.1 / (v.icon + u * v.lines as f32 + 12.0)).floor().max(1.0);
        (v.grid, v.cell, v.stale) = ((cols as i32, rows as i32), ((v.size.0 / cols).floor(), (v.size.1 / rows).floor()), true);
        for i in &mut v.items { (i.label, i.small) = (None, None) }
        let t = json!(["view", v.screen, v.want()]);
        self.desk.core.tell(&t);
    }
    pub fn desk_again(&mut self, t: Instant) {
        if self.desk.core.again.is_some_and(|a| a <= t) { self.desk.core.start(); for v in self.desk.views.iter().filter(|v| v.size.0 > 0.0) { let t = json!(["view", v.screen, v.want()]); self.desk.core.tell(&t) } }
        if let Some((k, a)) = self.desk.held && a <= t { self.desk.held = Some((k, t + Duration::from_millis(1000 / u64::from(self.ui.repeat.0.max(1))))); if self.starts() { self.start_key(k) } else { self.desk_key(k) } }
        // the mouse rests on a name that is not seen in full
        if self.desk.rest.take_if(|r| *r <= t).is_some() && self.pop.is_none() && let Some(v) = self.desk.views.iter().find(|v| v.over.is_some()) && let Some(i) = v.over.and_then(|i| v.items.get(i)) {
            let (base, tip, at) = (v.base, i.title.chars().take(200).collect::<String>(), self.ui.at);
            self.desk.here = Some((at.0 + 10.0, at.1 + 20.0));
            self.open(base, 0.0, Spot::Desk, What::Tip(tip));
        }
        if let Some((_, k)) = self.desk.slow.take_if(|s| s.0 <= t) && let Some(n) = self.desk.views.iter().position(|v| v.chosen.len() == 1 && v.chosen.contains(&k)) { self.desk_rename(n, &k) }
    }

    // ---- what the core, the clipboard and our helpers say

    pub fn heard_desk(&mut self) {
        for v in self.desk.core.hear() {
            let n = self.desk.view(v["view"].as_i64().unwrap_or(-1));
            match (s(&v, "type"), n) {
                ("items", Some(n)) => self.desk_items(n, &v),
                ("keep", Some(n)) => { self.desk.set(n, "positions", s(&v, "positions").into()); self.desk.set(n, "last", s(&v, "last").into()) }
                ("sort", Some(n)) => self.desk.set(n, "sortMode", "-1".into()),
                ("screens", _) => { self.desk.own["where"] = v["list"].clone(); self.desk.keep() }
                ("wrong", Some(n)) => if v["elsewhere"] != true { self.desk_wrong(n, s(&v, "text")) },
                _ => {}
            }
        }
        let (done, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.desk.walls).into_iter().partition(|w| ended(w.2.fd()));
        self.desk.walls = wait;
        for (id, px, w, f) in done {
            let ok = w.done();
            if let Some(n) = self.desk.view(id) && self.ui.pixels(self.desk.views[n].base) == px { if ok { self.ui.once(self.desk.views[n].base, f, px, true) } else { eprintln!("shell: this wallpaper could not be read: {:?}", self.desk.views[n].wall) } }
        }
        if let Some((w, _)) = self.desk.small.take_if(|w| ended(w.0.fd())) { w.done(); for v in &mut self.desk.views { for i in v.items.iter_mut().filter(|i| matches!(i.small, Some(None))) { i.small = None } v.stale = true } }
        let mut k = 0;
        while k < self.desk.reading.len() {
            let r = &mut self.desk.reading[k];
            let mut b = [0; 16384];
            // SAFETY: reads at most what fits; the pipe does not make us wait
            let n = unsafe { libc::read(r.from.as_raw_fd(), b.as_mut_ptr().cast(), b.len()) };
            if n > 0 { r.got.extend_from_slice(&b[..n as usize]); if r.got.len() < 4 << 20 { continue } }
            else if n < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::WouldBlock { k += 1; continue }
            let r = self.desk.reading.remove(k);
            self.desk_read(r);
        }
    }
    fn desk_items(&mut self, n: usize, o: &Value) {
        let dir = PathBuf::from(s(o, "path"));
        let cut = self.desk.unit;
        let v = &mut self.desk.views[n];
        v.there = o["there"] != false;
        let mut old: HashMap<String, Item> = std::mem::take(&mut v.items).into_iter().map(|i| (i.key.clone(), i)).collect();
        for i in o["items"].as_array().into_iter().flatten() {
            let (t, b, num) = (|k: &str| s(i, k).to_string(), |k: &str| i[k] == true, |k: &str| i[k].as_i64().unwrap_or(0));
            let name = t("name");
            let path = percent(&t("key")).map_or_else(|| dir.join(&name), |k| dir.join(k));
            let title = if t("title").is_empty() { name.clone() } else { t("title") };
            let mut new = Item { key: t("key"), name, title, odd: b("odd"), dir: b("dir"), link: b("link"), broken: b("broken"), icon: t("icon"), kind: t("kind"), url: t("url"), path, size: num("size"), time: num("time"), col: num("col") as i32, row: num("row") as i32, label: None, icons: vec![], small: None };
            match old.remove(&new.key) {
                Some(x) if x.size == new.size && x.time == new.time && x.title == new.title && x.icon == new.icon && x.dir == new.dir && x.broken == new.broken => (new.label, new.icons, new.small, new.kind) = (x.label, x.icons, x.small, x.kind),
                _ => {
                    let starter = !new.icon.is_empty() || !new.kind.is_empty();
                    if !starter { new.kind = kinds::of(&new.path) }
                    new.icons = if new.broken { vec!["emblem-unreadable".into(), "unknown".into()] } else if starter { vec![new.icon.clone(), if new.kind == "Link" { "text-html".into() } else { "application-x-executable".into() }] } else { kinds::icons(&new.kind) };
                }
            }
            v.items.push(new);
        }
        v.chosen.retain(|k| v.items.iter().any(|i| i.key == *k));
        (v.over, v.stale) = (None, true);
        let rows = v.items.iter().map(|i| i.row + 1).max().unwrap_or(0);
        v.most = (rows as f32 * v.cell.1 - v.size.1 - cut).max(0.0);
        v.scroll = v.scroll.min(v.most);
        if v.field.as_ref().is_some_and(|f| v.item(&f.key).is_none()) { v.field = None }
        if std::env::var_os("SHELL_DEBUG").is_some() { eprintln!("desk {} {}", v.screen, json!(v.items.iter().map(|i| { let b = v.corner(i.col, i.row); (&i.name, (b.0 + v.cell.0 / 2.0) as i64, (b.1 + 4.0 + v.icon / 2.0) as i64) }).collect::<Vec<_>>())) }
        if let Some(k) = self.desk.wish.clone() && self.desk.views[n].item(&k).is_some() { self.desk.wish = None; self.desk.views[n].chosen = HashSet::from([k.clone()]); self.desk_rename(n, &k) }
    }
    fn desk_wrong(&mut self, n: usize, t: &str) { let t = t.to_string(); self.desk_ask(n, &t, vec![menu::say("OK", "", Do::Desk("", Value::Null))]) }
    /// A question in the middle of the monitor
    fn desk_ask(&mut self, n: usize, t: &str, l: Vec<Entry>) {
        let v = &self.desk.views[n];
        let (x, y) = (v.size.0 / 2.0 - 170.0, v.size.1 / 2.0 - 60.0);
        let mut all: Vec<Entry> = wrap(&mut self.fonts, t, 11.5, 320.0, 6).0.iter().map(|t| menu::head(t)).collect();
        all.push(menu::line());
        all.extend(l);
        self.desk_open(n, (x, y), all);
    }
    fn desk_open(&mut self, n: usize, at: (f32, f32), l: Vec<Entry>) {
        let base = self.desk.views[n].base;
        self.desk.here = Some(at);
        self.open(base, 0.0, Spot::Desk, What::Menu { stack: vec![l], top: 0.0, tray: None });
    }
    fn tried<T>(&mut self, n: usize, r: Result<T, String>) -> Option<T> { match r { Ok(t) => Some(t), Err(e) => { self.desk_wrong(n, &e); None } } }

    // ---- drawing

    pub fn draw_desks(&mut self) -> std::io::Result<()> {
        for n in 0..self.desk.views.len() { if self.desk.views[n].stale && self.desk.views[n].size.0 > 0.0 { self.draw_desk(n)? } }
        Ok(())
    }
    fn draw_desk(&mut self, n: usize) -> std::io::Result<()> {
        let (accent, unit, pt) = (self.set.accent, self.desk.unit, self.desk.pt);
        let d = &mut self.desk;
        let v = &mut d.views[n];
        v.stale = false;
        if v.items.is_empty() && v.drop.is_none() { if v.icons != 0 { self.ui.hide(v.icons) } return Ok(()) }
        let (scale, cw, ink) = (v.scale, v.cell.0, v.conf.get("textColor").and_then(|c| rgb(c)).map_or(INK, |c| [c[0], c[1], c[2], 255]));
        for i in v.items.iter_mut().filter(|i| i.label.is_none()) { i.label = label(&mut self.fonts, &mut self.theme, &i.title, (pt, unit, cw - 12.0), v.lines, scale, if i.broken { [255, 138, 138, 255] } else { ink }) }
        // the part with icons
        let (left, right, low) = v.items.iter().map(|i| (i.col, i.row)).chain(v.drop.map(|d| d.0)).map(|c| v.corner(c.0, c.1)).fold((f32::MAX, 0.0f32, 0.0f32), |a, c| (a.0.min(c.0), a.1.max(c.0 + cw), a.2.max(c.1 + v.cell.1)));
        // edges that are whole pixels with every scale
        let steps = { let (mut a, mut b) = ((scale * 120.0).round() as u32, 120); while b != 0 { (a, b) = (b, a % b) } (120 / a) as f32 };
        let (left, right) = ((left / steps).floor() * steps, ((right / steps).ceil() * steps).min(v.size.0));
        let (w, h) = ((right - left).max(steps), ((low / steps).ceil() * steps).clamp(steps, (v.size.1 / steps).floor() * steps));
        let Some(p) = Pixmap::new((w * scale).round() as u32, (h * scale).round() as u32) else { return Ok(()) };
        // small pictures that are there already, and a list of those that are not
        let px = (v.icon * scale).round() as u32;
        let mut missing = vec![];
        if v.yes("previews", true) && v.icon >= 32.0 { for i in v.items.iter_mut().filter(|i| i.small.is_none() && !i.dir && !i.broken && !i.odd) {
            let can = i.size > 0 && (i.kind.starts_with("image/") && i.size < 60 << 20 || !i.kind.starts_with("image/") && i.kind.contains('/') && picture::program(&i.kind).is_some());
            i.small = Some(None);
            if !can { continue }
            match picture::there(&i.path, px > 128) { Some(f) => i.small = Some(std::fs::read(f).ok().and_then(|b| Pixmap::decode_png(&b).ok()).and_then(|p| fit(&p, px))), None => if d.tried.insert((i.path.clone(), i.time)) { missing.push(i.path.clone()) } }
        } }
        if !missing.is_empty() {
            if d.small.is_none() { missing.truncate(200); d.small = picture::make(&missing, px > 128).map(|w| (w, missing)) }
            else { for i in v.items.iter_mut().filter(|i| missing.contains(&i.path)) { d.tried.remove(&(i.path.clone(), i.time)); } }
        }
        let mut c = Canvas { p, s: scale, fonts: &mut self.fonts, theme: &mut self.theme };
        for (n, i) in v.items.iter().enumerate() {
            let b = v.body(i);
            if b.1 + b.3 < 0.0 || b.1 > h { continue }
            let (x, y) = v.corner(i.col, i.row);
            let (x, bx) = (x - left, b.0 - left);
            let (over, into, on) = (v.over == Some(n), v.drop.is_some_and(|d| d.1 == Some(n)), v.chosen.contains(&i.key));
            if on || into { c.shape(bx, b.1 + 1.0, b.2, b.3 - 1.0, 6.0, [accent[0], accent[1], accent[2], if over { 128 } else { 97 }]) } else if over { c.shape(bx, b.1 + 1.0, b.2, b.3 - 1.0, 6.0, [255, 255, 255, 30]) }
            if into { c.ring(bx, b.1 + 1.0, b.2, b.3 - 1.0, 6.0, accent) } else if v.keys && v.current.as_ref() == Some(&i.key) { c.ring(bx, b.1 + 1.0, b.2, b.3 - 1.0, 6.0, [255, 255, 255, 153]) }
            let faint = if d.cut.contains(&i.path) { 0.45 } else { 1.0 };
            let (ix, iy) = (x + (cw - v.icon) / 2.0, y + 4.0);
            if let Some(Some(p)) = &i.small { stamp(&mut c, p, ix, iy, faint) } else { i.icons.iter().any(|n| c.icon(n, ix, iy, v.icon, faint)); }
            if i.link { let k = (v.icon / 3.5).round().max(12.0); c.icon("emblem-symbolic-link", ix, iy + v.icon - k, k, 1.0); }
            if let Some(l) = i.label.as_ref().filter(|_| v.field.as_ref().is_none_or(|f| f.key != i.key)) { stamp(&mut c, &l.p, x + (cw - l.wide) / 2.0, iy + v.icon + 2.0, faint.max(0.6)) }
        }
        if let Some((cell, None)) = v.drop { let (x, y) = v.corner(cell.0, cell.1); c.shape(x - left + 2.0, y + 1.0, cw - 4.0, v.cell.1 - 2.0, 6.0, [255, 255, 255, 20]); c.ring(x - left + 2.0, y + 1.0, cw - 4.0, v.cell.1 - 2.0, 6.0, [255, 255, 255, 90]) }
        let p = c.p;
        if v.icons == 0 { v.icons = self.ui.on(v.base, (0, 0)) }
        self.ui.lay(v.icons, (left as i32, 0), (w as u32, h as u32));
        let (key, base) = (v.icons, v.base);
        // both pictures are still in use: Said::Free comes
        if self.ui.show(key, p.data(), 0, p.width(), true)?.is_none() { self.desk.views[n].stale = true }
        self.ui.settle(base);
        Ok(())
    }
    /// The frame that is pulled up with the mouse: five surfaces of one colour, nothing is drawn for it
    fn draw_frame(&mut self, n: usize, r: Option<(f32, f32, f32, f32)>) {
        let a = self.set.accent;
        let v = &mut self.desk.views[n];
        let Some((x, y, w, h)) = r.map(|r| (r.0 as i32, r.1 as i32, (r.2 as i32).max(2), (r.3 as i32).max(2))) else { if v.frame[0] != 0 { for k in std::mem::take(&mut v.frame) { self.ui.close(k) } let b = v.base; self.ui.settle(b) } return };
        let fresh = v.frame[0] == 0;
        if fresh { for k in &mut v.frame { *k = self.ui.on(v.base, (0, 0)) } }
        for (k, (x, y, w, h)) in v.frame.into_iter().zip([(x, y, w, h), (x, y, w, 1), (x, y + h - 1, w, 1), (x, y + 1, 1, h - 2), (x + w - 1, y + 1, 1, h - 2)]) {
            self.ui.lay(k, (x, y), (w as u32, (h as u32).max(1)));
            let c = if k == v.frame[0] { a.map(|c| (u32::from(c) * 51 / 255) as u8) } else { a };
            let _ = self.ui.plain(k, c);
        }
        let b = v.base;
        self.ui.settle(b);
    }

    // ---- the mouse

    pub fn desk_moved(&mut self, n: usize, x: f32, y: f32) {
        let v = &mut self.desk.views[n];
        if let Some(mut p) = v.press.take() {
            let far = (x - p.at.0).abs() + (y - p.at.1).abs() >= 10.0;
            if p.item.is_some() { if far { self.desk.slow = None; self.desk_drag(n) } else { v.press = Some(p) } return }
            if !p.frame && !far { v.press = Some(p); return }
            p.frame = true;
            let y = y.clamp(0.0, v.size.1);
            let r = (x.min(p.at.0), y.min(p.at.1), (x - p.at.0).abs(), (y - p.at.1).abs());
            let new: HashSet<String> = p.before.iter().cloned().chain(v.items.iter().filter(|i| { let b = v.body(i); b.0 < r.0 + r.2 && b.0 + b.2 > r.0 && b.1 < r.1 + r.3 && b.1 + b.3 > r.1 }).map(|i| i.key.clone())).collect();
            v.press = Some(p);
            if new != v.chosen { (v.chosen, v.stale) = (new, true) }
            return self.draw_frame(n, Some(r));
        }
        let o = v.hit(x, y);
        if o != v.over { (v.over, v.stale) = (o, true); self.desk.rest = o.filter(|i| v.yes("toolTips", false) || v.items[*i].label.as_ref().is_some_and(|l| l.cut)).map(|_| Instant::now() + Duration::from_millis(700)) }
    }
    pub fn desk_left(&mut self) { for v in &mut self.desk.views { if v.over.take().is_some() { v.stale = true } } }
    pub fn desk_wheel(&mut self, n: usize, steps: i32) { let v = &mut self.desk.views[n]; let new = (v.scroll - steps as f32 * 90.0).clamp(0.0, v.most); if new != v.scroll { (v.scroll, v.stale) = (new, true) } }

    pub fn desk_button(&mut self, n: usize, b: u32, down: bool, x: f32, y: f32) {
        let (ctrl, shift) = (self.desk.keys.ctrl(), self.desk.keys.shift());
        if !down {
            let Some(p) = self.desk.views[n].press.take() else { return };
            if p.frame { return self.draw_frame(n, None) }
            let Some(k) = p.item else { return };
            if p.late {
                let v = &mut self.desk.views[n];
                let only = v.chosen.len() == 1;
                (v.chosen, v.stale) = (HashSet::from([k.clone()]), true);
                // a second click on the name, slower than a double click
                let name = v.item(&k).is_some_and(|i| y > v.corner(0, v.items[i].row).1 + v.icon + 6.0);
                if only && name && v.yes("renameInline", true) && !self.desk.single { self.desk.slow = Some((Instant::now() + Duration::from_millis(self.desk.twice as u64 + 50), k)) }
            } else if self.desk.single && !ctrl && !shift { self.desk_run(n) }
            return;
        }
        self.desk.slow = None;
        let v = &mut self.desk.views[n];
        (v.stale, v.keys) = (true, false);
        let hit = v.hit(x, y).map(|i| v.items[i].key.clone());
        (v.current, v.anchor) = (hit.clone(), if shift { v.anchor.clone().or(hit.clone()) } else { hit.clone() });
        match (b, hit) {
            (LEFT_BUTTON, Some(k)) => {
                let late = v.chosen.contains(&k) && !ctrl && !shift;
                if ctrl { if !v.chosen.remove(&k) { v.chosen.insert(k.clone()); } } else if shift { let a = v.anchor.clone().unwrap_or(k.clone()); v.chosen = v.between(&a, &k) } else if !late { v.chosen = HashSet::from([k.clone()]) }
                let t = Instant::now();
                let twice = !ctrl && !shift && !self.desk.single && self.desk.last.as_ref().is_some_and(|l| l.1 == k && t.duration_since(l.0).as_millis() <= self.desk.twice);
                self.desk.last = if twice { None } else { Some((t, k.clone())) };
                if twice { return self.desk_run(n) }
                self.desk.views[n].press = Some(Press { at: (x, y), item: Some(k), before: HashSet::new(), frame: false, late });
            }
            (LEFT_BUTTON, None) => { if !ctrl && !shift { v.chosen.clear() } v.press = Some(Press { at: (x, y), item: None, before: v.chosen.clone(), frame: false, late: false }) }
            (RIGHT_BUTTON, Some(k)) => { if !v.chosen.contains(&k) { v.chosen = HashSet::from([k]) } self.desk_menu(n, (x, y)) }
            (RIGHT_BUTTON, None) => { v.chosen.clear(); self.desk.cell = (v.screen, v.cell_at(x, y)); self.desk_ground(n, (x, y)) }
            _ => {}
        }
    }

    // ---- the keys

    pub fn desk_focus(&mut self, key: u32) {
        self.desk.held = None;
        for v in &mut self.desk.views { if v.base != key && v.keys { (v.keys, v.stale) = (false, true) } }
    }
    pub fn desk_key(&mut self, k: u32) {
        let (ctrl, shift, alt) = (self.desk.keys.ctrl(), self.desk.keys.shift(), self.desk.keys.alt());
        if self.pop.as_ref().is_some_and(|p| matches!(p.what, What::Name)) { return if let Some(n) = self.desk.views.iter().position(|v| v.field.is_some()) { self.desk_type(n, k, ctrl, shift); let _ = self.draw_pop(); } }
        let Some(n) = self.desk.of(self.ui.focus) else { return };
        let v = &mut self.desk.views[n];
        v.stale = true;
        let at = v.current.as_ref().and_then(|k| v.item(k)).map_or((0, 0), |i| (v.items[i].col, v.items[i].row));
        // letters are where they are in the layout of the user: Ctrl+Z and Ctrl+A are elsewhere on some keyboards
        let letter = if ctrl && !alt { let t = [(30, 'a'), (46, 'c'), (47, 'v'), (45, 'x'), (44, 'z')]; self.desk.keys.text(k).chars().next().map(|c| c.to_ascii_lowercase()).filter(|c| t.iter().any(|x| x.1 == *c)) } else { None };
        let v = &mut self.desk.views[n];
        match k {
            105 | 106 | 103 | 108 if !alt => v.go(match k { 105 => (-1, 0), 106 => (1, 0), 103 => (0, -1), _ => (0, 1) }, shift),
            102 => { v.current = None; v.go((1, 0), false) }
            28 | 96 if !v.chosen.is_empty() => if alt { self.desk_do("properties", Value::Null) } else { self.desk_run(n) },
            57 if ctrl => if let Some(k) = v.current.clone() { v.keys = true; if !v.chosen.remove(&k) { v.chosen.insert(k); } },
            60 => if let Some(k) = v.chosen.iter().next().cloned().filter(|_| v.chosen.len() == 1) { self.desk_rename(n, &k) },
            111 if !v.chosen.is_empty() => self.desk_do(if shift { "erase?" } else { "trash" }, Value::Null),
            1 => { v.chosen.clear(); v.keys = false }
            63 => self.desk.core.tell(&json!(["again"])),
            _ => match letter {
                Some('a') => v.chosen = v.items.iter().map(|i| i.key.clone()).collect(),
                Some('c') => self.desk_do("copy", Value::Null),
                Some('x') => self.desk_do("cut", Value::Null),
                Some('v') => { self.desk.cell = (self.desk.views[n].screen, at); self.desk_do("paste", Value::Null) }
                Some('z') => self.desk_do("undo", Value::Null),
                _ => {}
            },
        }
    }
    fn desk_type(&mut self, n: usize, k: u32, ctrl: bool, shift: bool) {
        let v = &mut self.desk.views[n];
        v.stale = true;
        if v.field.is_none() { return }
        match k {
            1 => { v.field = None; self.close() }
            28 | 96 => self.close(),
            _ => {
                let t = self.desk.keys.text(k);
                let Some(f) = &mut self.desk.views[n].field else { return };
                if ctrl && t.eq_ignore_ascii_case("v") { self.start_paste() } else { f.key(k, if t.contains('/') { "" } else { &t }, ctrl, shift) }
            }
        }
    }
    /// Words from the clipboard, for the field that is open
    pub fn start_paste(&mut self) { let kind = self.ui.kinds(false).iter().find(|k| k.starts_with("text/plain") || *k == "UTF8_STRING").cloned(); if let Some(k) = kind && let Some(from) = self.ui.want(false, &k) { self.desk.reading.push(Reading { from, got: vec![], what: For::Name, cut: false }) } }
    fn desk_rename(&mut self, n: usize, key: &str) {
        let v = &mut self.desk.views[n];
        let Some(i) = v.item(key) else { return };
        let text: Vec<char> = v.items[i].name.chars().collect();
        // everything but the end is chosen: that is what people change
        let at = if v.items[i].dir { text.len() } else { text.iter().rposition(|c| *c == '.').filter(|i| *i > 0).unwrap_or(text.len()) };
        let (x, y) = v.corner(v.items[i].col, v.items[i].row);
        let (base, at2) = (v.base, (x + (v.cell.0 - FIELD.0) / 2.0, y + v.icon + 4.0));
        let f = Field { key: key.into(), text, at, from: 0 };
        // a window of its own, so that it has the keyboard, also after a menu. Closed: the name counts
        self.close();
        (self.desk.views[n].field, self.desk.views[n].stale, self.desk.here) = (Some(f), true, Some(at2));
        self.open(base, 0.0, Spot::Desk, What::Name);
    }
    pub fn desk_field_size(&self) -> (f32, f32) { FIELD }
    pub fn desk_field_click(&mut self, x: f32) {
        let shift = self.desk.keys.shift();
        if let Some(f) = self.desk.views.iter_mut().find_map(|v| v.field.as_mut()) { let at = f.near(&mut self.fonts, FIELD.0 - 16.0, 13.0, x - 8.0); (f.at, f.from) = (at, if shift { f.from } else { at }) }
        let _ = self.draw_pop();
    }
    pub fn desk_written(&mut self) { if let Some(n) = self.desk.views.iter().position(|v| v.field.is_some()) { self.desk_named(n) } }
    /// The name is written
    fn desk_named(&mut self, n: usize) {
        let v = &mut self.desk.views[n];
        v.stale = true;
        let Some(f) = v.field.take() else { return };
        let Some(i) = v.item(&f.key) else { return };
        let (p, new) = (v.items[i].path.clone(), f.text.iter().collect::<String>());
        if new != v.items[i].name { let r = self.desk.work.rename(&p, &new); if self.tried(n, r).is_some() { self.desk.views[n].chosen = HashSet::from([key(new.as_ref())]) } }
    }

    // ---- what can be done with the icons

    fn desk_run(&mut self, n: usize) {
        let l: Vec<(PathBuf, String, String, bool)> = self.desk.views[n].picked().take(30).map(|i| (i.path.clone(), i.kind.clone(), i.url.clone(), i.odd)).collect();
        for (p, kind, url, odd) in l {
            if odd { return self.desk_wrong(n, "The name of this file cannot be read. Give it another name first.") }
            let t = p.to_string_lossy().into_owned();
            let runs = std::os::unix::fs::PermissionsExt::mode(&p.metadata().map(|m| m.permissions()).unwrap_or_else(|_| std::os::unix::fs::PermissionsExt::from_mode(0))) & 0o111 != 0;
            let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            match kind.as_str() {
                "Link" => if url.starts_with("trash:") { self.desk_with(&["inode/directory"], "trash:/") } else { self.desk_address(n, &url) },
                // a starter that did not come with the system and that nobody has allowed is asked about first
                "Application" => if runs || std::fs::canonicalize(&p).is_ok_and(|p| std::os::unix::fs::MetadataExt::uid(&p.metadata().expect("it is there")) == 0) { self.launch(&t, "", vec![]) } else { self.desk_ask(n, &format!("Start {name}? This starter did not come with the system. Only start it if you know where it is from."), vec![menu::say("Start", "media-playback-start", Do::Desk("allow", json!(t))), menu::say("Cancel", "dialog-cancel", Do::Desk("", Value::Null))]) },
                k if runs && ["application/x-executable", "application/x-pie-executable", "application/x-sharedlib", "application/vnd.appimage", "application/x-iso9660-appimage"].contains(&k) => self.desk_ask(n, &format!("Run the program {name}?"), vec![menu::say("Run", "media-playback-start", Do::Desk("run", json!(t))), menu::say("Cancel", "dialog-cancel", Do::Desk("", Value::Null))]),
                k if runs && k.ends_with("script") => self.desk_ask(n, &format!("{name} is a program in the form of text. What should happen?"), vec![menu::say("Run", "media-playback-start", Do::Desk("run", json!(t))), menu::say("Open as text", "document-open", Do::Desk("text", json!(t))), menu::say("Cancel", "dialog-cancel", Do::Desk("", Value::Null))]),
                k => match kinds::apps(k).first() { Some(a) => { let a = a.id.clone(); self.launch(&a, "", vec![files::to_url(&t)]) } None => self.desk_wrong(n, &format!("No app is there that opens {name}.")) },
            }
        }
    }
    fn desk_with(&mut self, kinds: &[&str], url: &str) { if let Some(a) = kinds.iter().find_map(|k| kinds::apps(k).first().cloned()) { self.launch(&a.id, "", vec![url.into()]) } }
    fn desk_address(&mut self, n: usize, url: &str) {
        let what = url.split(':').next().unwrap_or_default().to_string();
        if what == "file" { let p = files::from_url(url).unwrap_or_default(); return self.desk_with(&[&kinds::of(Path::new(&p))], url) }
        match kinds::apps(&format!("x-scheme-handler/{what}")).first() { Some(a) => { let a = a.id.clone(); self.launch(&a, "", vec![url.into()]) } None => self.desk_wrong(n, "No app is there that opens this address.") }
    }
    fn desk_menu(&mut self, n: usize, at: (f32, f32)) {
        let (v, shift) = (&self.desk.views[n], self.desk.keys.shift());
        let l: Vec<&Item> = v.picked().collect();
        let Some(first) = l.first() else { return };
        let (one, odd) = (l.len() == 1, l.iter().any(|i| i.odd));
        let d = |w: &'static str| Do::Desk(w, Value::Null);
        let mut o = vec![];
        if !odd {
            o.push(menu::say("Open", "document-open", d("open")));
            let same = l.iter().all(|i| i.kind == first.kind) && first.kind.contains('/');
            if same { let a = kinds::apps(&first.kind); if a.len() > 1 { o.push(menu::sub("Open with", "system-run", a.iter().map(|a| menu::say(&a.name, &a.icon, Do::Desk("with", json!(a.id)))).collect())) } }
            o.extend([menu::line(), menu::say("Cut", "edit-cut", d("cut")), menu::say("Copy", "edit-copy", d("copy"))]);
            if one && first.dir && self.desk_files() { o.push(menu::say("Paste into this folder", "edit-paste", Do::Desk("into", json!(first.key)))) }
        }
        if one { o.push(menu::say("Rename", "edit-rename", Do::Desk("rename", json!(first.key)))) }
        if !odd {
            o.push(menu::line());
            if l.iter().any(|i| i.url.starts_with("trash:")) { o.push(menu::say("Empty the trash", "trash-empty", d("empty?"))) }
            o.push(if shift { menu::say("Delete for good", "edit-delete", d("erase?")) } else { menu::say("Move to the trash", "user-trash", d("trash")) });
            o.extend([menu::line(), menu::say("Properties", "document-properties", d("properties"))]);
        }
        self.desk.cell.0 = v.screen;
        self.desk_open(n, at, o);
    }
    fn desk_files(&self) -> bool { self.desk.clip.0 != 0 || self.ui.kinds(false).iter().any(|k| k == work::LIST || k == work::GNOME) }
    fn desk_ground(&mut self, n: usize, at: (f32, f32)) {
        let v = &self.desk.views[n];
        let d = |w: &'static str| Do::Desk(w, Value::Null);
        let set = |k: &str, v: String| Do::Desk("set", json!([k, v]));
        let flag = |t: &str, k: &str, or: bool| menu::say(t, "", set(k, (!v.yes(k, or)).to_string())).on(v.yes(k, or));
        let mut fresh = vec![menu::say("Folder", "folder-new", d("folder")), menu::say("Text file", "text-plain", d("file"))];
        // what the user has in the folder "Templates"
        let mut t: Vec<PathBuf> = templates().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file() && !p.file_name().is_some_and(|n| n.as_encoded_bytes().starts_with(b"."))).collect();
        t.sort();
        if !t.is_empty() { fresh.push(menu::line()) }
        fresh.extend(t.iter().take(30).map(|p| menu::say(p.file_stem().unwrap_or_default().to_string_lossy(), &kinds::icons(&kinds::of(p))[0], Do::Desk("file", json!(p.to_string_lossy())))));
        let sort = ORDERS.iter().position(|o| *o == v.num("sortMode", 0)).unwrap_or(0);
        let mut sorts: Vec<Entry> = ["As I put them", "Name", "Size", "Type", "Date"].iter().enumerate().map(|(i, t)| menu::say(*t, "", set("sortMode", ORDERS[i].to_string())).on(i == sort)).collect();
        sorts.extend([menu::line(), flag("The other way round", "sortDesc", false), flag("Folders first", "sortDirsFirst", true)]);
        let size = v.num("iconSize", 3);
        let mut looks: Vec<Entry> = ["Tiny", "Very small", "Small", "Medium", "Large", "Very large", "Huge"].iter().enumerate().map(|(i, t)| menu::say(*t, "", set("iconSize", i.to_string())).on(i as i64 == size)).collect();
        looks.extend([menu::line(), flag("Lock their places", "locked", false), flag("Small pictures of files", "previews", true), menu::say("Select all", "", d("all")), menu::say("Look again", "", d("again"))]);
        let undo = self.desk.work.last();
        let l = vec![menu::sub("New", "document-new", fresh), menu::say("Paste", "edit-paste", d("paste")).off(!self.desk_files()), menu::say(undo.map_or("Undo".into(), |u| format!("Undo {u}")), "edit-undo", d("undo")).off(undo.is_none()), menu::line(),
            menu::sub("Sort by", "view-sort", sorts), menu::sub("Icons", "view-list-icons", looks), menu::say("Open the desktop folder", "folder-open", d("show")), menu::line(), menu::say("Display settings", "video-display", Do::Settings("kcm_kscreen")), menu::say("Wallpaper", "preferences-desktop-wallpaper", Do::Settings("kcm_wallpaper"))];
        self.desk_open(n, at, l);
    }

    pub fn desk_do(&mut self, what: &str, a: Value) {
        // the monitor where the menu was, or the one with the keys
        let n = self.desk.of(self.ui.focus).filter(|_| self.pop.is_none()).or(self.pop.as_ref().and_then(|p| self.desk.of(p.bar))).or(self.desk.view(self.desk.cell.0));
        let Some(n) = n else { return };
        // what opens next must not be closed with the menu that said it
        self.close();
        let text = a.as_str().unwrap_or_default().to_string();
        let (cell, dir) = (self.desk.cell.1, self.desk_folder(n));
        let picked: Vec<PathBuf> = self.desk.views[n].picked().filter(|i| !i.odd).map(|i| i.path.clone()).collect();
        self.desk.views[n].stale = true;
        match what {
            "open" => self.desk_run(n),
            "with" => { let l = picked.iter().map(|p| files::to_url(&p.to_string_lossy())).collect(); self.launch(&text, "", l) }
            "allow" => { use std::os::unix::fs::PermissionsExt; if let Ok(m) = std::fs::metadata(&text) { let _ = std::fs::set_permissions(&text, std::fs::Permissions::from_mode(m.permissions().mode() | 0o100)); } self.launch(&text, "", vec![]) }
            "run" => { let t = text.clone(); if !launch::program(&t) { self.desk_wrong(n, "This program could not be started.") } }
            "text" => self.desk_with(&["text/plain"], &files::to_url(&text)),
            "show" => self.desk_with(&["inode/directory"], &files::to_url(&dir.to_string_lossy())),
            "cut" | "copy" => if !picked.is_empty() {
                let cut = what == "cut";
                let id = self.ui.give(&[work::LIST, work::GNOME, work::CUT, "text/plain;charset=utf-8", "UTF8_STRING"], None);
                self.desk.cut = if cut { picked.iter().cloned().collect() } else { HashSet::new() };
                self.desk.clip = (id, picked, cut);
                for v in &mut self.desk.views { v.stale = true }
            },
            "paste" | "into" => {
                let (to, cell) = if what == "into" { (self.desk.views[n].item(&text).map(|i| self.desk.views[n].items[i].path.clone()).unwrap_or(dir), None) } else { (dir, Some(cell)) };
                // our own: no way around over the window manager
                if self.desk.clip.0 != 0 { let (l, cut) = (self.desk.clip.1.clone(), self.desk.clip.2); return self.desk_bring(n, l, &to, if cut { How::Move } else { How::Copy }, cell) }
                let k = self.ui.kinds(false);
                let kind = if k.iter().any(|k| k == work::GNOME) { work::GNOME } else { work::LIST };
                let cell = cell.unwrap_or((-1, 0));
                if cell.0 < 0 { self.desk.cell = (self.desk.views[n].screen, cell); self.desk.wish = Some(format!("/{}", to.to_string_lossy())) }
                let id = self.desk.views[n].screen;
                if let Some(from) = self.ui.want(false, kind) { self.desk.reading.push(Reading { from, got: vec![], what: For::Paste(id, cell), cut: false }) }
            }
            "rename" => self.desk_rename(n, &text),
            "folder" => { let r = self.desk.work.folder(&dir); self.desk_made(n, r) }
            "file" => { let r = self.desk.work.file(&dir, (!text.is_empty()).then_some(Path::new(&text))); self.desk_made(n, r) }
            "trash" => { let r = self.desk.work.trash(&picked); self.tried(n, r); }
            "erase?" => if !picked.is_empty() { let t = if picked.len() == 1 { format!("Delete \"{}\" for good? This cannot be undone.", picked[0].file_name().unwrap_or_default().to_string_lossy()) } else { format!("Delete {} files for good? This cannot be undone.", picked.len()) }; self.desk_ask(n, &t, vec![menu::say("Delete for good", "edit-delete", Do::Desk("erase", json!(picked.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>()))), menu::say("Cancel", "dialog-cancel", Do::Desk("", Value::Null))]) },
            "erase" => work::erase(a.as_array().into_iter().flatten().filter_map(|p| p.as_str().map(PathBuf::from)).collect()),
            "empty?" => self.desk_ask(n, "Empty the trash? Everything in it is gone for good then.", vec![menu::say("Empty the trash", "trash-empty", Do::Desk("empty", Value::Null)), menu::say("Cancel", "dialog-cancel", Do::Desk("", Value::Null))]),
            "empty" => work::empty_bin(),
            "undo" => { let r = self.desk.work.undo(); self.tried(n, r); }
            "properties" => { let r = work::properties(&if picked.is_empty() { vec![dir] } else { picked }); self.tried(n, r); }
            "all" => self.desk.views[n].chosen = self.desk.views[n].items.iter().map(|i| i.key.clone()).collect(),
            "again" => self.desk.core.tell(&json!(["again"])),
            "set" => { self.desk.set(n, a[0].as_str().unwrap_or_default(), a[1].as_str().unwrap_or_default().into()); self.desk_grid(n) }
            // files that were let go here: what should happen with them
            "move" | "copied" | "link" => {
                let l = a["files"].as_array().into_iter().flatten().filter_map(|p| p.as_str().map(PathBuf::from)).collect();
                let cell = a["cell"].as_array().map(|c| (c[0].as_i64().unwrap_or(0) as i32, c[1].as_i64().unwrap_or(0) as i32));
                self.desk_bring(n, l, Path::new(s(&a, "to")), match what { "move" => How::Move, "link" => How::Link, _ => How::Copy }, cell)
            }
            _ => {}
        }
    }
    fn desk_folder(&self, n: usize) -> PathBuf {
        let u = self.desk.views[n].conf.get("url").cloned().unwrap_or_default();
        files::from_url(&u).map(PathBuf::from).or_else(|| u.starts_with('/').then(|| u.into())).unwrap_or_else(|| user_dir("DESKTOP").unwrap_or_else(|| files::home().join("Desktop")))
    }
    fn desk_made(&mut self, n: usize, r: Result<PathBuf, String>) {
        let Some(p) = self.tried(n, r) else { return };
        let Some(k) = p.file_name().map(key) else { return };
        let (id, c) = (self.desk.views[n].screen, self.desk.cell.1);
        self.desk.wish = Some(k.clone());
        self.desk.core.tell(&json!(["take", id, [k], c.0, c.1]));
    }
    /// Files go into a folder; when that is the desktop itself, from this cell on
    fn desk_bring(&mut self, n: usize, l: Vec<PathBuf>, to: &Path, how: How, cell: Option<(i32, i32)>) {
        let r = self.desk.work.bring(&l, to, how);
        if how == How::Move && self.desk.clip.2 && l == self.desk.clip.1 { self.desk.cut.clear(); self.desk.clip = (0, vec![], false) }
        let Some(names) = self.tried(n, r) else { return };
        if let Some(c) = cell { let k: Vec<String> = names.iter().map(|n| key(n)).collect(); let id = self.desk.views[n].screen; self.desk.core.tell(&json!(["take", id, k, c.0, c.1])) }
    }

    // ---- clipboard and dragging

    pub fn desk_send(&mut self, id: u32, kind: &str, to: OwnedFd) {
        if self.start.copied.0 == id && id != 0 { let t = self.start.copied.1.clone(); std::thread::spawn(move || { let _ = std::io::Write::write_all(&mut std::fs::File::from(to), t.as_bytes()); }); return }
        let (l, cut) = match &self.desk.carried { Some(c) if c.source == id => (&c.files, false), _ if self.desk.clip.0 == id => (&self.desk.clip.1, self.desk.clip.2), _ => return };
        let t = work::say(l, kind, cut);
        // the other side may be slow
        std::thread::spawn(move || { let _ = std::io::Write::write_all(&mut std::fs::File::from(to), t.as_bytes()); });
    }
    pub fn desk_over(&mut self, id: u32) {
        if self.desk.clip.0 == id { self.desk.clip = (0, vec![], false); if !self.desk.cut.is_empty() { self.desk.cut.clear(); for v in &mut self.desk.views { v.stale = true } } }
        if let Some(c) = self.desk.carried.take_if(|c| c.source == id) { self.ui.close(c.picture) }
    }
    fn desk_drag(&mut self, n: usize) {
        let v = &mut self.desk.views[n];
        let l: Vec<&Item> = v.picked().filter(|i| !i.odd).collect();
        let Some(first) = v.current.as_ref().and_then(|k| l.iter().find(|i| i.key == *k)).or(l.first()).copied() else { return };
        // the icons as they lie, those that are near
        let (cw, ch, scale) = (v.cell.0, v.cell.1, v.scale);
        let Some(p) = Pixmap::new((cw * 5.0 * scale) as u32, (ch * 5.0 * scale) as u32) else { return };
        let mut c = Canvas { p, s: scale, fonts: &mut self.fonts, theme: &mut self.theme };
        let side = if v.mirrored() { -1 } else { 1 };
        for i in &l {
            let (x, y) = ((i.col - first.col) * side + 2, i.row - first.row + 2);
            if !(0..5).contains(&x) || !(0..5).contains(&y) { continue }
            let (x, y) = (x as f32 * cw + (cw - v.icon) / 2.0, y as f32 * ch + 4.0);
            if let Some(Some(p)) = &i.small { stamp(&mut c, p, x, y, 0.75) } else { i.icons.iter().any(|n| c.icon(n, x, y, v.icon, 0.75)); }
        }
        let p = c.p;
        let (keys, all, from, id, base) = (l.iter().map(|i| i.key.clone()).collect(), l.iter().map(|i| i.path.clone()).collect(), (first.col, first.row), v.screen, v.base);
        let picture = self.ui.on(0, (-(cw * 2.5) as i32, -(ch * 2.0 + 4.0 + v.icon / 2.0) as i32));
        self.ui.lay(picture, (0, 0), ((cw * 5.0) as u32, (ch * 5.0) as u32));
        self.ui.scale_as(picture, base);
        let source = self.ui.give(&[work::LIST, "text/plain;charset=utf-8", "UTF8_STRING"], Some((base, picture)));
        let _ = self.ui.show(picture, p.data(), 0, p.width(), true);
        if let Some(c) = self.desk.carried.replace(Carried { view: id, keys, from, files: all, source, picture }) { self.ui.close(c.picture) }
        self.desk_left();
    }
    pub fn desk_dragged(&mut self, on: u32, x: f32, y: f32) {
        let n = self.desk.of(on);
        let can = self.desk.carried.is_some() || self.ui.kinds(true).iter().any(|k| k == work::LIST);
        for i in 0..self.desk.views.len() {
            let v = &self.desk.views[i];
            let new = (Some(i) == n && can).then(|| {
                // a folder, an app or the trash takes it. Not one that is dragged itself
                let into = v.hit(x, y).filter(|h| { let t = &v.items[*h]; (t.dir || t.kind == "Application" || t.url.starts_with("trash:")) && !self.desk.carried.as_ref().is_some_and(|c| c.view == v.screen && c.keys.contains(&t.key)) });
                (v.cell_at(x, y), into)
            });
            if new != v.drop { let v = &mut self.desk.views[i]; (v.drop, v.stale) = (new, true) }
        }
        self.ui.accept(if n.is_some() && can { Some(work::LIST) } else { None });
    }
    pub fn desk_drag_out(&mut self) { for v in &mut self.desk.views { if v.drop.take().is_some() { v.stale = true } } }
    pub fn desk_dropped(&mut self) {
        let Some(n) = self.desk.views.iter().position(|v| v.drop.is_some()) else { return self.ui.finish() };
        let Some((cell, into)) = self.desk.views[n].drop.take() else { return };
        self.desk.views[n].stale = true;
        let (id, into) = (self.desk.views[n].screen, into.map(|i| self.desk.views[n].items[i].key.clone()));
        if let Some(c) = self.desk.carried.take() {
            self.ui.finish();
            self.ui.close(c.picture);
            if into.is_some() { return self.desk_into(n, into, cell, c.files, false) }
            if self.desk.views[n].yes("locked", false) { return }
            if c.view != id { return self.desk.core.tell(&json!(["take", id, c.keys, cell.0, cell.1])) }
            let (dx, dy) = (cell.0 - c.from.0, cell.1 - c.from.1);
            let v = &self.desk.views[n];
            if dx == 0 && dy == 0 { return }
            let l: Vec<Value> = c.keys.iter().filter_map(|k| v.item(k)).map(|i| json!([v.items[i].key, (v.items[i].col + dx).max(0), (v.items[i].row + dy).max(0)])).collect();
            return self.desk.core.tell(&json!(["move", id, l]));
        }
        match self.ui.want(true, work::LIST) { Some(from) => self.desk.reading.push(Reading { from, got: vec![], what: For::Drop(id, cell, into), cut: false }), None => self.ui.finish() }
    }
    /// Files from elsewhere, or onto an icon
    fn desk_into(&mut self, n: usize, into: Option<String>, cell: (i32, i32), l: Vec<PathBuf>, ask: bool) {
        if l.is_empty() { return self.desk_wrong(n, "Only files can be put here.") }
        let (mut to, mut at) = (self.desk_folder(n), Some(cell));
        if let Some(i) = into.and_then(|k| self.desk.views[n].item(&k)) {
            let i = &self.desk.views[n].items[i];
            if i.url.starts_with("trash:") { let r = self.desk.work.trash(&l); self.tried(n, r); return }
            if i.kind == "Application" { let p = i.path.to_string_lossy().into_owned(); return self.launch(&p, "", l.iter().map(|p| files::to_url(&p.to_string_lossy())).collect()) }
            (to, at) = (i.path.clone(), None);
        }
        if !ask { return self.desk_bring(n, l, &to, How::Move, at) }
        let a = json!({"files": l.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>(), "to": to.to_string_lossy(), "cell": at.map(|c| [c.0, c.1])});
        self.desk.cell.0 = self.desk.views[n].screen;
        let p = self.ui.at;
        self.desk_open(n, p, vec![menu::say("Move here", "go-jump", Do::Desk("move", a.clone())), menu::say("Copy here", "edit-copy", Do::Desk("copied", a.clone())), menu::say("Link here", "edit-link", Do::Desk("link", a)), menu::line(), menu::say("Cancel", "dialog-cancel", Do::Desk("", Value::Null))]);
    }
    fn desk_read(&mut self, r: Reading) {
        let t = String::from_utf8_lossy(&r.got).into_owned();
        let (l, cut) = work::read(&t);
        match r.what {
            For::Name if self.starts() => self.start_written(&t),
            For::Name => if let Some(v) = self.desk.views.iter_mut().find(|v| v.field.is_some()) && let Some(f) = &mut v.field { f.put(&t.lines().next().unwrap_or_default().replace('/', "")); let _ = self.draw_pop(); },
            For::Drop(id, cell, into) => { self.ui.finish(); if let Some(n) = self.desk.view(id) { self.desk_into(n, into, cell, l, true) } }
            For::Paste(id, cell) => {
                let Some(n) = self.desk.view(id) else { return };
                let kinds = self.ui.kinds(false);
                // KDE says in a kind of its own whether they were cut
                if !r.cut && !kinds.iter().any(|k| k == work::GNOME) && kinds.iter().any(|k| k == work::CUT) && !l.is_empty() { if let Some(from) = self.ui.want(false, work::CUT) { self.desk.clip = (0, l, false); self.desk.reading.push(Reading { from, got: vec![], what: For::Paste(id, cell), cut: true }) } return }
                let (l, cut) = if r.cut { (std::mem::take(&mut self.desk.clip.1), t.starts_with('1')) } else { (l, cut) };
                let to = if cell.0 < 0 { self.desk.wish.take().map(|w| PathBuf::from(&w[1..])) } else { None };
                let (to, at) = match to { Some(t) => (t, None), None => (self.desk_folder(n), Some(cell)) };
                self.desk_bring(n, l, &to, if cut { How::Move } else { How::Copy }, at)
            }
        }
    }
}

impl View {
    /// Everything between two icons, as a block of cells
    fn between(&self, a: &str, b: &str) -> HashSet<String> {
        let (Some(a), Some(b)) = (self.item(a), self.item(b)) else { return HashSet::from([b.to_string()]) };
        let (a, b) = (&self.items[a], &self.items[b]);
        self.items.iter().filter(|i| i.col >= a.col.min(b.col) && i.col <= a.col.max(b.col) && i.row >= a.row.min(b.row) && i.row <= a.row.max(b.row)).map(|i| i.key.clone()).collect()
    }
    fn go(&mut self, d: (i32, i32), shift: bool) {
        self.keys = true;
        let from = self.current.as_ref().and_then(|k| self.item(k)).map(|i| (self.items[i].col, self.items[i].row));
        let dx = if self.mirrored() { -d.0 } else { d.0 };
        let near = self.items.iter().filter_map(|i| {
            let Some(f) = from else { return Some((i.col + i.row, i)) };
            let (x, y) = (i.col - f.0, i.row - f.1);
            let (ahead, aside) = (x * dx + y * d.1, (x * d.1).abs() + (y * dx).abs());
            (ahead > 0).then_some((ahead + aside * 3, i))
        }).min_by_key(|x| x.0).map(|x| (x.1.key.clone(), x.1.row));
        let Some((k, row)) = near else { return };
        self.current = Some(k.clone());
        if shift { let a = self.anchor.clone().unwrap_or(k.clone()); self.chosen = self.between(&a, &k) } else { self.anchor = Some(k.clone()); self.chosen = HashSet::from([k]) }
        let y = row as f32 * self.cell.1;
        self.scroll = self.scroll.min(y).max(y + self.cell.1 - self.size.1).clamp(0.0, self.most);
    }
}
impl Field {
    pub fn empty() -> Field { Field { key: String::new(), text: vec![], at: 0, from: 0 } }
    pub fn text(&self) -> String { self.text.iter().collect() }
    pub fn mark(&mut self, at: usize) { (self.at, self.from) = (at, at) }
    /// The keys that every field knows. t: what the key writes
    pub fn key(&mut self, k: u32, t: &str, ctrl: bool, shift: bool) {
        let word = |f: &Field, left: bool| { let mut i = f.at; if left { while i > 0 && !f.text[i - 1].is_alphanumeric() { i -= 1 } while i > 0 && f.text[i - 1].is_alphanumeric() { i -= 1 } } else { while i < f.text.len() && !f.text[i].is_alphanumeric() { i += 1 } while i < f.text.len() && f.text[i].is_alphanumeric() { i += 1 } } i };
        let chosen = self.at != self.from && !shift;
        let to = match k { 105 => Some(if ctrl { word(self, true) } else if chosen { self.at.min(self.from) } else { self.at.saturating_sub(1) }), 106 => Some(if ctrl { word(self, false) } else if chosen { self.at.max(self.from) } else { (self.at + 1).min(self.text.len()) }), 102 => Some(0), 107 => Some(self.text.len()), _ => None };
        if let Some(t) = to { self.at = t; if !shift { self.from = t } return }
        match k {
            14 => { if self.at == self.from { self.from = if ctrl { word(self, true) } else { self.at.saturating_sub(1) } } self.put("") }
            111 => { if self.at == self.from { self.from = if ctrl { word(self, false) } else { (self.at + 1).min(self.text.len()) } } self.put("") }
            _ if !ctrl => if !t.is_empty() { self.put(t) },
            _ => if t.eq_ignore_ascii_case("a") { (self.from, self.at) = (0, self.text.len()) },
        }
    }
    pub fn put(&mut self, t: &str) { let (a, b) = (self.at.min(self.from), self.at.max(self.from)); let new: Vec<char> = t.chars().collect(); self.at = a + new.len(); self.from = self.at; self.text.splice(a..b, new); }
    pub fn draw(&self, c: &mut Canvas, (w, h): (f32, f32), accent: Rgba) {
        c.shape(0.0, 0.0, w, h, 7.0, accent);
        c.shape(1.0, 1.0, w - 2.0, h - 2.0, 6.0, [12, 12, 12, 255]);
        self.write(c, (8.0, 0.0, w - 16.0, h), 13.0, accent);
    }
    /// Only the words, the mark and what is chosen, in this place
    pub fn write(&self, c: &mut Canvas, (x0, y0, room, h): (f32, f32, f32, f32), z: f32, accent: Rgba) {
        let (skip, at) = self.seen(c.fonts, room, z);
        // as many letters as fit
        let (mut end, mut wide) = (skip, 0.0);
        while end < self.text.len() { wide += c.fonts.wide(&self.text[end].to_string(), z); if wide > room { break } end += 1 }
        let text = |a: usize, b: usize| self.text[a..b].iter().collect::<String>();
        let (a, b) = (self.at.min(self.from).max(skip), self.at.max(self.from).min(end));
        if b > a { let (x, w) = (c.fonts.wide(&text(skip, a), z), c.fonts.wide(&text(a, b), z)); c.shape(x0 + x, y0 + h / 2.0 - 9.0, w, 18.0, 2.0, [accent[0], accent[1], accent[2], 120]) }
        c.text(&text(skip, end), z, x0, y0 + h / 2.0 + z * 0.355, 0.0, INK);
        c.shape(x0 + at, y0 + h / 2.0 - 8.0, 1.0, 16.0, 0.0, INK);
    }
    /// The first letter that is seen, so that the mark is too, and where the mark is
    fn seen(&self, f: &mut crate::paint::Fonts, room: f32, z: f32) -> (usize, f32) {
        let mut skip = 0;
        loop { let w = f.wide(&self.text[skip..self.at].iter().collect::<String>(), z); if w <= room || skip == self.at { return (skip, w) } skip += 1 }
    }
    pub fn near(&self, f: &mut crate::paint::Fonts, room: f32, z: f32, x: f32) -> usize {
        let skip = self.seen(f, room, z).0;
        let mut w = 0.0;
        for (i, c) in self.text.iter().enumerate().skip(skip) { let one = f.wide(&c.to_string(), z); if x < w + one / 2.0 { return i } w += one }
        self.text.len()
    }
}

fn stamp(c: &mut Canvas, p: &Pixmap, x: f32, y: f32, alpha: f32) { c.p.draw_pixmap((x * c.s).round() as i32, (y * c.s).round() as i32, p.as_ref(), &PixmapPaint { opacity: alpha, ..PixmapPaint::default() }, Transform::identity(), None) }
/// As big as it can be in a square
fn fit(p: &Pixmap, px: u32) -> Option<Pixmap> {
    let mut o = Pixmap::new(px, px)?;
    let k = (px as f32 / p.width().max(p.height()) as f32).min(1.0);
    let (x, y) = (((px as f32 - p.width() as f32 * k) / 2.0).round(), ((px as f32 - p.height() as f32 * k) / 2.0).round());
    o.draw_pixmap(0, 0, p.as_ref(), &PixmapPaint { quality: FilterQuality::Bicubic, ..PixmapPaint::default() }, Transform::from_row(k, 0.0, 0.0, k, x, y), None);
    Some(o)
}
fn ended(fd: i32) -> bool { let mut p = libc::pollfd { fd, events: libc::POLLIN, revents: 0 }; /* SAFETY: one entry */ unsafe { libc::poll(&mut p, 1, 0) > 0 } }
/// The core's way to write a name, and back
fn key(n: &std::ffi::OsStr) -> String { std::os::unix::ffi::OsStrExt::as_bytes(n).iter().map(|b| if b.is_ascii_alphanumeric() || b"-._~ ()+,=@&!$;:".contains(b) { (*b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn percent(k: &str) -> Option<std::ffi::OsString> {
    let (b, mut o, mut i) = (k.as_bytes(), vec![], 0);
    while i < b.len() { if b[i] == b'%' { o.push(u8::from_str_radix(k.get(i + 1..i + 3)?, 16).ok()?); i += 3 } else { o.push(b[i]); i += 1 } }
    Some(std::os::unix::ffi::OsStringExt::from_vec(o))
}
fn user_dir(what: &str) -> Option<PathBuf> {
    let t = std::fs::read_to_string(files::config().join("user-dirs.dirs")).ok()?;
    let v = t.lines().find_map(|l| l.trim().strip_prefix(&format!("XDG_{what}_DIR=")).map(|v| v.trim_matches('"').to_string()))?;
    Some(v.strip_prefix("$HOME").map_or_else(|| PathBuf::from(&v), |r| files::home().join(r.trim_start_matches('/'))))
}
fn templates() -> Option<PathBuf> { user_dir("TEMPLATES").filter(|d| *d != files::home()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        use std::os::unix::ffi::OsStringExt;
        for n in [b"a b%.txt".to_vec(), "Größe".as_bytes().to_vec(), vec![b'x', 255, b'\n']] { let n = std::ffi::OsString::from_vec(n); assert_eq!(percent(&key(&n)), Some(n)) }
        assert_eq!((rgb("#ff102030"), rgb("1,2,3"), rgb("white")), (Some([16, 32, 48]), Some([1, 2, 3]), None));
    }
    #[test]
    fn writing() {
        let mut f = Field { key: String::new(), text: "abc.txt".chars().collect(), at: 3, from: 0 };
        f.put("Größe");
        assert_eq!((f.text.iter().collect::<String>(), f.at), ("Größe.txt".into(), 5));
        f.from = 4; f.put("");
        assert_eq!(f.text.iter().collect::<String>(), "Größ.txt");
    }
}
