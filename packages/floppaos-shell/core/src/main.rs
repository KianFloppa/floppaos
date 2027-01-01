// SPDX-License-Identifier: GPL-3.0-or-later
//! Floppa Shell: the taskbar without Plasma, one Rust program without Qt. Which windows and icons there are say our cores (floppaos-tasks, floppaos-tray);
//! here is what is seen, and what a click does. It draws into shared memory and sleeps until something happens. Plan: docs/floppa-shell.md.
#[allow(dead_code)]
#[path = "../../../floppaos-tasks/core/src/files.rs"] mod files;
#[allow(dead_code)]
#[path = "../../../floppaos-tasks/core/src/wire.rs"] mod wire;
mod child;
mod desk;
mod keys;
mod kinds;
mod launch;
mod living;
mod menu;
mod paint;
mod parts;
mod picture;
mod shot;
mod start;
mod theme;
mod ui;
mod work;

use child::Core;
use menu::{Do, Entry};
use parts::{News, Parts};
use paint::{Canvas, DIM, Fonts, INK, Rgba};
use resvg::tiny_skia::Pixmap;
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use ui::{ALL_KEYS, BOTTOM, LEFT, Look, NO_KEYS, RIGHT, Said, TOP, Ui};

const HIGH: f32 = 54.0;
const START: f32 = 62.0;
const ITEM: f32 = 30.0;
const CARD: (f32, f32) = (226.0, 166.0);
/// Cards that would be smaller than this become a list with rows of this size
const NARROW: f32 = 130.0;
const ROW: (f32, f32) = (340.0, 32.0);
const LEFT_BUTTON: u32 = 272;
const RIGHT_BUTTON: u32 = 273;
const MIDDLE_BUTTON: u32 = 274;

#[derive(Clone, PartialEq, Debug)]
enum Spot { Start, App(String), Arrow, Item(String), Clock, Desk }
struct Bar { key: u32, monitor: u32, name: String, spots: Vec<(f32, f32, Spot)>, stale: [bool; 2] }

enum What { Menu { stack: Vec<Vec<Entry>>, top: f32, tray: Option<String> }, Films { app: String, top: f32 }, Hidden, Tip(String), Panel(&'static str), Name, Start }
/// What is open above the bar. x: the middle of what it belongs to
struct Pop { key: u32, glass: Vec<u32>, bar: u32, x: f32, size: (f32, f32), what: What, over: Option<usize>, spot: Spot, place: Option<(f32, f32)>, late: bool }

struct Set { pins: Vec<String>, screen_only: bool, desk_only: bool, group: bool, tips: bool, wheel: i64, middle: i64, minimize: bool, sound: bool, kill: bool, room: f32, seconds: bool, day24: bool, accent: Rgba, tray: Value, clock: Value, which: &'static str, plugged: bool }
enum Later { Launch(String, String, Vec<String>), Tray(Vec<Value>), Front(u32) }

struct Shell {
    ui: Ui, fonts: Fonts, theme: theme::Theme, tasks: Core, tray: Core, parts: Parts, panels: Core, popups: bool, shots: shot::Shots, set: Set,
    state: Value, raw: Vec<Value>, items: Vec<Value>, applets: Value, bars: Vec<Bar>, pop: Option<Pop>, films: HashMap<String, Option<Pixmap>>,
    spot: Option<(u32, Spot)>, since: Instant, away: Option<Instant>, film_next: Option<Instant>,
    /// pressed, where, and whether it is a drag already
    held: Option<(String, f32, bool)>, order: Vec<String>, later: VecDeque<Later>, starting: Vec<(String, Instant)>, last: HashMap<String, String>, second: u64, desk: desk::Desk, alive: living::Living, start: start::Start,
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or_default() }
fn now() -> Duration { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default() }
fn clock() -> libc::tm {
    let t = now().as_secs() as libc::time_t;
    // SAFETY: both live until the call is over
    unsafe { let mut m = std::mem::zeroed(); libc::localtime_r(&t, &mut m); m }
}
fn own() -> std::path::PathBuf { files::config().join("floppaos/shell.json") }

impl Set {
    /// The settings of the taskbar that is there now; pins are kept in a file of our own from the first change on
    fn load() -> Set {
        let i = files::read("plasma-org.kde.plasma.desktop-appletsrc");
        let mut of: Vec<(&String, &str)> = i.iter().filter_map(|(g, v)| Some((g, v.get("plugin")?.as_str()))).collect();
        of.sort();
        let group = |names: &[&str], tail: &str| names.iter().find_map(|n| of.iter().find(|x| x.1 == *n)).and_then(|(g, _)| i.get(&format!("{g}]{tail}"))).cloned().unwrap_or_default();
        let (t, c, d, y) = (group(&["org.floppaos.tasks", "org.kde.plasma.icontasks"], "[Configuration][General"), group(&["org.floppaos.clock", "org.kde.plasma.digitalclock"], "[Configuration][Appearance"), group(&["org.floppaos.drives", "org.kde.plasma.devicenotifier"], "[Configuration][General"), group(&["org.floppaos.tray", "org.kde.plasma.systemtray"], "[General"));
        let mine: Value = std::fs::read(own()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let pins = mine["pins"].as_array().map(|l| l.iter().filter_map(|p| p.as_str().map(String::from)).collect()).or_else(|| std::env::var("FLOPPAOS_PINS").ok().map(|p| p.split(',').map(String::from).collect())).unwrap_or_else(|| t.get("launchers").map(|l| files::list(l, ',')).unwrap_or_else(|| ["preferred://filemanager", "preferred://browser", "applications:systemsettings.desktop"].map(String::from).to_vec()));
        let pick = |k: &str, names: &[&str], or: i64| t.get(k).map_or(or, |v| v.parse().unwrap_or_else(|_| names.iter().position(|n| n == v).map_or(or, |n| n as i64)));
        let l = |k: &str| json!(y.get(k).map(|l| files::list(l, ',')).unwrap_or_default());
        let g = files::read("kdeglobals");
        let accent = g.get("General").and_then(|g| g.get("AccentColor")).map(|c| c.split(',').filter_map(|n| n.trim().parse().ok()).collect::<Vec<u8>>()).filter(|c| c.len() >= 3).map_or([255, 122, 26, 255], |c| [c[0], c[1], c[2], 255]);
        Set {
            pins, screen_only: files::yes(t.get("showOnlyCurrentScreen"), false), desk_only: files::yes(t.get("showOnlyCurrentDesktop"), true), group: pick("groupingStrategy", &[], 1) > 0, tips: files::yes(t.get("showToolTips"), true),
            wheel: pick("wheelEnabled", &["None", "AllTask", "TaskOnly", "AdjustVolume"], 0), middle: pick("middleClickAction", &["None", "Close", "NewInstance", "ToggleMinimized", "ToggleGrouping", "BringToCurrentDesktop"], 2),
            minimize: files::yes(t.get("minimizeActiveTaskOnClick"), true), sound: files::yes(t.get("indicateAudioStreams"), true), kill: files::yes(t.get("showKill"), false), room: pick("iconSpacing", &[], 1).clamp(0, 3) as f32,
            seconds: c.get("showSeconds").is_none_or(|v| ["always", "2"].contains(&v.to_lowercase().as_str())), day24: c.get("use24hFormat").is_none_or(|v| v != "0"), accent,
            tray: json!(["set", {"shown": l("shownItems"), "hidden": l("hiddenItems"), "off": l("disabledStatusNotifiers"), "all": files::yes(y.get("showAllItems"), false)}]),
            clock: json!(c), which: if files::yes(d.get("allDevices"), false) { "all" } else if files::yes(d.get("nonRemovableDevices"), false) { "fixed" } else { "removable" }, plugged: files::yes(d.get("popupOnNewDevice"), true),
        }
    }
    fn keep(&self) {
        let f = own();
        let new = f.with_extension("new");
        if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
        if let Err(e) = std::fs::write(&new, json!({"pins": self.pins}).to_string()).and_then(|()| std::fs::rename(&new, &f)) { eprintln!("shell: {}: {e}", f.display()) }
    }
}

impl Shell {
    // ---- what there is

    fn apps(&self) -> &[Value] { self.state["apps"].as_array().map_or(&[], Vec::as_slice) }
    fn app(&self, key: &str) -> Option<&Value> { self.apps().iter().find(|a| a["key"] == key) }
    /// Its windows that belong on this bar
    fn windows<'a>(&'a self, a: &'a Value, bar: &str) -> Vec<&'a Value> {
        a["windows"].as_array().into_iter().flatten().filter(|w| (!self.set.screen_only || s(w, "screen") == bar || s(w, "screen").is_empty())
            && (!self.set.desk_only || w["attention"] == true || w["allDesktops"] == true || { let d = self.state["screens"].as_array().into_iter().flatten().find(|m| m["name"] == w["screen"]).map_or(&self.state["desktop"], |m| &m["desktop"]); w["desktops"].as_array().is_none_or(|l| l.is_empty() || l.contains(d)) })).collect()
    }
    fn stale(&mut self) { for b in &mut self.bars { b.stale = [true; 2] } }
    fn bar(&self, key: u32) -> Option<&Bar> { self.bars.iter().find(|b| b.key == key) }

    fn monitors(&mut self) {
        if !self.ui.can() { return }
        let there: Vec<(u32, String)> = self.ui.monitors.iter().map(|m| (m.0, m.1.name.clone())).collect();
        for b in self.bars.extract_if(.., |b| !there.iter().any(|t| t.0 == b.monitor)).collect::<Vec<_>>() { self.ui.close(b.key) }
        for (id, name) in there {
            if self.bars.iter().any(|b| b.monitor == id) { continue }
            let key = self.ui.add(&Look { monitor: id, layer: 2, anchor: BOTTOM | LEFT | RIGHT, size: (0, HIGH as u32), margin: [0; 4], zone: HIGH as i32, keys: NO_KEYS, name: "dock" });
            self.bars.push(Bar { key, monitor: id, name, spots: vec![], stale: [true; 2] });
        }
    }

    // ---- the bar

    fn draw(&mut self, n: usize, only_clock: bool) -> std::io::Result<()> {
        let (key, name) = (self.bars[n].key, self.bars[n].name.clone());
        let ((wide, _), px, scale) = (self.ui.size(key), self.ui.pixels(key), self.ui.scale(key));
        if wide == 0 || !self.ui.can() { return Ok(()) }
        let wide = wide as f32;
        let m = clock();
        let (h, half) = if self.set.day24 { (m.tm_hour, "") } else { ((m.tm_hour + 11) % 12 + 1, if m.tm_hour < 12 { " AM" } else { " PM" }) };
        let time = if self.set.seconds { format!("{h:02}:{:02}:{:02}{half}", m.tm_min, m.tm_sec) } else { format!("{h:02}:{:02}{half}", m.tm_min) };
        let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][m.tm_mon.clamp(0, 11) as usize];
        let clock_wide = if self.set.day24 { 92.0 } else { 112.0 };
        // only the clock: a small picture at the end
        let only_clock = only_clock && !self.bars[n].stale.contains(&true);
        let from = if only_clock { ((wide - clock_wide) * scale).floor() } else { 0.0 };
        let Some(mut p) = Pixmap::new(px.0 - from as u32, px.1) else { return Ok(()) };
        p.fill(resvg::tiny_skia::Color::BLACK);
        let left = from / scale;
        let mut spots = vec![(0.0, START, Spot::Start)];
        if !only_clock {
            let over = self.spot.as_ref().filter(|o| o.0 == key).map(|o| o.1.clone());
            // from the right: clock, tray, arrow
            let mut x = wide - clock_wide;
            spots.push((x, wide, Spot::Clock));
            let hidden = self.items.iter().any(|i| i["place"] == "behind");
            if hidden { x -= 24.0; spots.push((x, x + 24.0, Spot::Arrow)) }
            for i in self.items.iter().rev().filter(|i| i["place"] == "bar") { x -= ITEM; spots.push((x, x + ITEM, Spot::Item(s(i, "key").into()))) }
            let tray = x;
            // the apps, closer together when there are too many
            let mut l: Vec<(String, Value, usize)> = vec![];
            for a in self.apps() { let w = self.windows(a, &name).len(); if w > 0 || a["pinned"] == true || a["starting"] == true { l.push((s(a, "key").into(), a.clone(), w)) } }
            if let Some((k, at, true)) = &self.held && let Some(i) = l.iter().position(|a| a.0 == *k) {
                // the one that is dragged stands where the mouse is
                let cell = (HIGH * (1.0 + 0.3 * self.set.room)).round();
                let a = l.remove(i);
                l.insert((((at - START) / cell).max(0.0) as usize).min(l.len()), a);
                self.order = l.iter().map(|a| a.0.clone()).collect();
            }
            let cell = (HIGH * (1.0 + 0.3 * self.set.room)).round().min((tray - START - 8.0) / l.len().max(1) as f32);
            let starting: Vec<String> = self.starting.iter().map(|x| x.0.clone()).collect();
            let (accent, sound) = (self.set.accent, self.set.sound);
            let mut c = Canvas { p, s: scale, fonts: &mut self.fonts, theme: &mut self.theme };
            if over == Some(Spot::Start) { c.shape(6.0, 5.0, START - 12.0, HIGH - 10.0, 7.0, [255, 255, 255, 26]) }
            if !c.icon("floppaos", (START - 30.0) / 2.0, (HIGH - 30.0) / 2.0, 30.0, 1.0) { c.icon("start-here", (START - 30.0) / 2.0, (HIGH - 30.0) / 2.0, 30.0, 1.0); }
            for (i, (k, a, windows)) in l.iter().enumerate() {
                let x = START + cell * i as f32;
                spots.push((x, x + cell, Spot::App(k.clone())));
                let ws: Vec<&Value> = a["windows"].as_array().into_iter().flatten().collect();
                let (active, asks) = (*windows > 0 && ws.iter().any(|w| w["active"] == true && w["minimized"] != true), a["urgent"] == true);
                let inset = 3.0_f32.min(cell * 0.06);
                if active || asks || over == Some(Spot::App(k.clone())) { c.shape(x + inset, 4.0, cell - 2.0 * inset, HIGH - 8.0, 7.0, if asks { [214, 60, 60, 110] } else if active { [255, 255, 255, 36] } else { [255, 255, 255, 22] }) }
                let size = 30.0_f32.min(cell - 6.0);
                let (ix, iy) = (x + (cell - size) / 2.0, (HIGH - size) / 2.0);
                let faint = if a["starting"] == true || starting.contains(k) { 0.55 } else { 1.0 };
                if !c.icon(s(a, "icon"), ix, iy, size, faint) { c.icon("application-x-executable", ix, iy, size, faint); }
                if *windows > 0 {
                    let long = if active { 20.0 } else { 6.0 };
                    let (y, at) = (HIGH - 5.0, x + cell / 2.0);
                    let many = *windows > 1;
                    c.shape(at - long / 2.0 - if many { 4.0 } else { 0.0 }, y, long, 3.0, 1.5, if active { accent } else { [170, 170, 170, 255] });
                    if many { c.shape(at + long / 2.0 - 1.0, y, 6.0, 3.0, 1.5, [170, 170, 170, 255]) }
                }
                if let Some(p) = a["progress"].as_f64() { c.shape(x + 8.0, HIGH - 5.0, cell - 16.0, 3.0, 1.5, [60, 60, 60, 255]); c.shape(x + 8.0, HIGH - 5.0, (cell - 16.0) * p.clamp(0.0, 1.0) as f32, 3.0, 1.5, accent) }
                if let Some(n) = a["count"].as_i64() {
                    let t = if n > 99 { "99+".into() } else { n.to_string() };
                    let w = (c.fonts.wide(&t, 10.5) + 8.0).max(16.0);
                    c.shape(ix + size - w * 0.55, iy - 5.0, w, 16.0, 8.0, accent);
                    c.text(&t, 10.5, ix + size - w * 0.05, iy + 6.8, 0.5, [0, 0, 0, 255]);
                } else if sound && ws.iter().any(|w| w["sound"] == true || w["muted"] == true) {
                    let quiet = ws.iter().any(|w| w["muted"] == true);
                    c.shape(ix + size - 11.0, iy - 5.0, 17.0, 17.0, 8.5, [30, 30, 30, 255]);
                    c.icon(if quiet { "audio-volume-muted-symbolic" } else { "audio-volume-high-symbolic" }, ix + size - 8.5, iy - 2.5, 12.0, 1.0);
                }
            }
            for i in self.items.iter().filter(|i| i["place"] == "bar") {
                let Some((x, _, _)) = spots.iter().find(|z| z.2 == Spot::Item(s(i, "key").into())).cloned() else { continue };
                tray_icon(&mut c, i, x, (HIGH - ITEM) / 2.0, 20.0, over == Some(Spot::Item(s(i, "key").into())), accent);
            }
            if hidden {
                let x = tray + ITEM * self.items.iter().filter(|i| i["place"] == "bar").count() as f32;
                if over == Some(Spot::Arrow) || matches!(&self.pop, Some(Pop { what: What::Hidden, .. })) { c.shape(x, 12.0, 24.0, 30.0, 6.0, [255, 255, 255, 26]) }
                c.icon("go-up-symbolic", x + 4.0, 19.0, 16.0, 1.0);
            }
            if over == Some(Spot::Clock) { c.shape(wide - clock_wide + 2.0, 5.0, clock_wide - 6.0, HIGH - 10.0, 7.0, [255, 255, 255, 22]) }
            p = c.p;
        }
        let mut c = Canvas { p, s: scale, fonts: &mut self.fonts, theme: &mut self.theme };
        let middle = wide - clock_wide / 2.0 - 1.0 - left;
        c.text(&time, 15.0, middle, 25.5, 0.5, INK);
        c.text(&format!("{} {month} {}", m.tm_mday, m.tm_year + 1900), 11.5, middle, 41.0, 0.5, INK);
        let p = c.p;
        let shown = self.ui.show(key, p.data(), from as u32, p.width(), !only_clock)?;
        if !only_clock && let Some(i) = shown { if std::env::var_os("SHELL_DEBUG").is_some() && self.bars[n].spots != spots { eprintln!("spots {}", json!(spots.iter().map(|z| (((z.0 + z.1) / 2.0) as i64, format!("{:?}", z.2))).collect::<Vec<_>>())) } self.bars[n].spots = spots; self.bars[n].stale[i] = false; }
        Ok(())
    }

    // ---- what opens

    fn close(&mut self) {
        self.film_next = None;
        self.away = None;
        let Some(p) = self.pop.take() else { return };
        // the keyboard goes back to the desktop, not to the last window. Only who has it now may say so
        if p.spot == Spot::Desk && !matches!(p.what, What::Tip(_)) { self.later.push_back(Later::Front(p.bar)); if !self.ui.token(p.key) { self.later.pop_back(); } }
        for g in &p.glass { self.ui.close(*g) }
        self.ui.close(p.key);
        match &p.what { What::Menu { tray: Some(k), .. } => self.tray.tell(&json!(["shut", k])), What::Hidden => self.tray.tell(&json!(["close"])), What::Panel(_) => self.panels.tell(&json!({"shut": true})), What::Start => self.start_closed(), _ => {} }
        self.films.clear();
        self.stale();
        let _ = self.ui.flush();
        if matches!(p.what, What::Name) { self.desk_written() }
    }
    /// Opens above the bar, in the middle of x, never over the edge of the monitor
    fn open(&mut self, bar: u32, x: f32, spot: Spot, what: What) {
        self.close();
        let monitor = self.ui.monitor(bar);
        let caught = matches!(what, What::Menu { .. } | What::Hidden | What::Panel(_) | What::Name | What::Start);
        let panel = matches!(what, What::Panel(_));
        // a click anywhere else closes it
        let glass = if caught { self.ui.monitors.iter().map(|m| m.0).collect::<Vec<_>>().into_iter().map(|m| self.ui.add(&Look { monitor: m, layer: 2, anchor: TOP | BOTTOM | LEFT | RIGHT, size: (0, 0), margin: [0; 4], zone: -1, keys: NO_KEYS, name: "floppaos-glass" })).collect() } else { vec![] };
        let size = self.measure(&what, monitor);
        let place = self.desk.here.take();
        // a panel has a window of its own
        let key = if panel { 0 } else { self.ui.add(&Look { monitor, layer: 3, anchor: LEFT | if place.is_some() { TOP } else { BOTTOM }, size: (size.0 as u32, size.1 as u32), margin: self.margin(bar, x, size, place), zone: 0, keys: if caught { ALL_KEYS } else { NO_KEYS }, name: "floppaos-popup" }) };
        self.pop = Some(Pop { key, glass, bar, x, size, what, over: None, spot, place, late: false });
        self.stale();
        let _ = self.ui.flush();
    }
    /// Above the bar, or with its corner at this place of the desktop
    fn margin(&self, bar: u32, x: f32, size: (f32, f32), place: Option<(f32, f32)>) -> [i32; 4] {
        let (wide, all) = (size.0, self.ui.size(bar));
        if let Some((x, y)) = place { return [y.min(all.1 as f32 - HIGH - size.1 - 6.0).max(6.0) as i32, 0, 0, x.min(all.0 as f32 - wide - 6.0).max(6.0) as i32] }
        [0, 0, 6, (x - wide / 2.0).min(self.ui.size(bar).0 as f32 - wide - 6.0).max(6.0) as i32]
    }
    fn again(&mut self) {
        let Some(p2) = self.pop.as_ref().map(|p| (p.key, p.bar, p.x, p.size, p.place)) else { return };
        let size = self.measure_open();
        if size != p2.3 { let m = self.margin(p2.1, p2.2, size, p2.4); self.ui.change(p2.0, (size.0 as u32, size.1 as u32), m); if let Some(p) = &mut self.pop { p.size = size } let _ = self.ui.flush(); } else { let _ = self.draw_pop(); }
    }
    fn measure_open(&mut self) -> (f32, f32) { let Some(p) = self.pop.take() else { return (1.0, 1.0) }; let m = self.ui.monitor(p.bar); let r = self.measure(&p.what, m); self.pop = Some(p); r }
    fn room(&self, monitor: u32) -> f32 { let s = self.bars.iter().find(|b| b.monitor == monitor).map_or(1.0, |b| self.ui.scale(b.key)); self.ui.monitors.iter().find(|m| m.0 == monitor).map_or(700.0, |m| m.1.size.1 as f32 / s - HIGH - 24.0).max(200.0) }
    fn measure(&mut self, w: &What, monitor: u32) -> (f32, f32) {
        match w {
            What::Menu { stack, .. } => {
                let l = stack.last().map_or(&[][..], Vec::as_slice);
                let wide = l.iter().map(|e| self.fonts.wide(&short(&e.text), 13.5) + if e.sub.is_empty() { 62.0 } else { 86.0 }).fold(170.0, f32::max).ceil();
                (wide, (l.iter().map(tall).sum::<f32>() + 12.0).min(self.room(monitor)))
            }
            What::Films { app, .. } => {
                let n = self.film_windows(app).len();
                if n == 0 { let t = self.app(app).map(|a| s(a, "name").to_string()).unwrap_or_default(); return ((self.fonts.wide(&t, 13.0) + 24.0).ceil(), 32.0) }
                let most = self.bars.iter().find(|b| b.monitor == monitor).map_or(1200.0, |b| self.ui.size(b.key).0 as f32 - 12.0);
                if (most - 12.0) / (n as f32) < NARROW { return (ROW.0, (n as f32 * ROW.1 + 12.0).min(self.room(monitor))) }
                (((n as f32) * CARD.0 + 12.0).min(most), CARD.1 + 12.0)
            }
            What::Hidden => { let n = self.behind().len().max(1); let c = n.min(5); (c as f32 * 44.0 + 12.0, n.div_ceil(c) as f32 * 44.0 + 12.0) }
            What::Panel(_) => (1.0, 1.0),
            What::Name => self.desk_field_size(),
            What::Start => start::SIZE,
            What::Tip(t) => (t.lines().map(|l| self.fonts.wide(l, 13.0)).fold(0.0, f32::max).ceil() + 24.0, t.lines().count() as f32 * 18.0 + 14.0),
        }
    }
    fn behind(&self) -> Vec<Value> { self.items.iter().filter(|i| i["place"] == "behind").cloned().collect() }
    fn film_windows(&self, app: &str) -> Vec<Value> { let bar = self.pop.as_ref().and_then(|p| self.bar(p.bar)).or(self.bars.first()).map(|b| b.name.clone()).unwrap_or_default(); self.app(app).map(|a| self.windows(a, &bar).into_iter().cloned().collect()).unwrap_or_default() }

    fn draw_pop(&mut self) -> std::io::Result<()> {
        let Some(p) = self.pop.take_if(|p| !matches!(p.what, What::Panel(_))) else { return Ok(()) };
        let (px, scale, (w, h)) = (self.ui.pixels(p.key), self.ui.scale(p.key), p.size);
        let windows = if let What::Films { app, .. } = &p.what { self.film_windows(app) } else { vec![] };
        let (behind, name, accent) = (self.behind(), if let What::Films { app, .. } = &p.what { self.app(app).map(|a| s(a, "name").to_string()).unwrap_or_default() } else { String::new() }, self.set.accent);
        let icon = if let What::Films { app, .. } = &p.what { self.app(app).map(|a| s(a, "icon").to_string()).unwrap_or_default() } else { String::new() };
        let Some(map) = Pixmap::new(px.0, px.1) else { self.pop = Some(p); return Ok(()) };
        let mut c = Canvas { p: map, s: scale, fonts: &mut self.fonts, theme: &mut self.theme };
        c.panel(w, h);
        match &p.what {
            What::Menu { stack, top, .. } => {
                let mut y = 6.0 - top;
                for (i, e) in stack.last().into_iter().flatten().enumerate() {
                    let t = tall(e);
                    if y + t < 0.0 || y > h { y += t; continue }
                    if e.line { c.shape(10.0, y + 4.0, w - 20.0, 1.0, 0.0, [52, 52, 52, 255]) }
                    else if e.head { c.text(&e.text, 11.5, 14.0, y + 17.0, 0.0, DIM) }
                    else {
                        if p.over == Some(i) && e.can() { c.shape(5.0, y, w - 10.0, t, 6.0, [255, 255, 255, 30]) }
                        let ink = if e.off { [110, 110, 110, 255] } else { INK };
                        if e.on { c.shape(16.0, y + t / 2.0 - 4.0, 8.0, 8.0, 4.0, accent) } else if !e.icon.is_empty() { c.icon(&e.icon, 12.0, y + (t - 16.0) / 2.0, 16.0, if e.off { 0.4 } else { 1.0 }); }
                        c.text(&short(&e.text), 13.5, 38.0, y + t / 2.0 + 4.8, 0.0, ink);
                        if !e.sub.is_empty() { c.icon("go-next-symbolic", w - 26.0, y + (t - 14.0) / 2.0, 14.0, 1.0); }
                    }
                    y += t;
                }
                // the edges again over what was scrolled
                if *top > 0.0 { c.shape(1.0, 1.0, w - 2.0, 5.0, 4.0, [12, 12, 12, 255]) }
            }
            What::Films { .. } if windows.is_empty() => c.text(&name, 13.0, w / 2.0, 21.0, 0.5, INK),
            // too many for pictures: a list
            What::Films { top, .. } if listed(p.size, windows.len()) => {
                for (i, v) in windows.iter().enumerate() {
                    let y = 6.0 + ROW.1 * i as f32 - top;
                    if y + ROW.1 < 0.0 || y > h { continue }
                    let here = p.over == Some(i);
                    if here || v["active"] == true { c.shape(5.0, y, w - 10.0, ROW.1, 6.0, [255, 255, 255, if here { 30 } else { 16 }]) }
                    c.icon(&icon, 12.0, y + (ROW.1 - 16.0) / 2.0, 16.0, if v["minimized"] == true { 0.5 } else { 1.0 });
                    let t = c.fonts.cut(s(v, "title"), 13.0, w - 76.0);
                    c.text(&t, 13.0, 38.0, y + ROW.1 / 2.0 + 4.6, 0.0, if v["minimized"] == true { DIM } else { INK });
                    if here { c.icon("window-close-symbolic", w - 28.0, y + (ROW.1 - 16.0) / 2.0, 16.0, 1.0); }
                }
                if *top > 0.0 { c.shape(1.0, 1.0, w - 2.0, 5.0, 4.0, [12, 12, 12, 255]) }
            }
            What::Films { .. } => {
                let one = (w - 12.0) / windows.len() as f32;
                for (i, v) in windows.iter().enumerate() {
                    let x = 6.0 + one * i as f32;
                    if p.over == Some(i) || v["active"] == true { c.shape(x, 6.0, one, CARD.1, 7.0, [255, 255, 255, if p.over == Some(i) { 34 } else { 18 }]) }
                    let t = c.fonts.cut(s(v, "title"), 12.5, one - 44.0);
                    c.text(&t, 12.5, x + 10.0, 24.0, 0.0, INK);
                    if p.over == Some(i) { c.icon("window-close-symbolic", x + one - 26.0, 11.0, 16.0, 1.0); }
                    let (bx, by, bw, bh) = (x + 8.0, 34.0, one - 16.0, CARD.1 - 36.0);
                    match self.films.get(s(v, "id")) { Some(Some(f)) => c.film(f, bx, by, bw, bh), Some(None) => { c.icon(&icon, bx + (bw - 48.0) / 2.0, by + (bh - 48.0) / 2.0, 48.0, 0.8); } None => {} }
                }
            }
            What::Hidden => {
                let n = (((w - 12.0) / 44.0) as usize).max(1);
                for (i, v) in behind.iter().enumerate() { tray_icon(&mut c, v, 6.0 + (i % n) as f32 * 44.0 + 7.0, 6.0 + (i / n) as f32 * 44.0 + 7.0, 22.0, p.over == Some(i), accent) }
                if behind.is_empty() { c.text("-", 13.0, w / 2.0, h / 2.0 + 4.0, 0.5, DIM) }
            }
            What::Tip(t) => for (i, l) in t.lines().enumerate() { c.text(l, 13.0, 12.0, 20.0 + 18.0 * i as f32, 0.0, if i == 0 { INK } else { DIM }) },
            What::Start => self.start.draw(&mut c, accent),
            What::Name => if let Some(f) = self.desk.field() { f.draw(&mut c, (w, h), accent) },
            What::Panel(_) => {}
        }
        let map = c.p;
        // both pictures are in use: once more when one is free
        let r = self.ui.show(p.key, map.data(), 0, map.width(), true)?;
        self.pop = Some(Pop { late: r.is_none(), ..p });
        Ok(())
    }

    /// The entry, card or icon under the mouse
    fn under(&self, x: f32, y: f32) -> Option<usize> {
        let p = self.pop.as_ref()?;
        match &p.what {
            What::Menu { stack, top, .. } => { let mut at = 6.0 - top; stack.last()?.iter().position(|e| { at += tall(e); y < at }).filter(|_| y >= 6.0) }
            What::Films { app, top } if listed(p.size, self.film_windows(app).len()) => (y >= 6.0).then(|| ((y - 6.0 + top) / ROW.1) as usize).filter(|i| *i < self.film_windows(app).len()),
            What::Films { app, .. } => { let n = self.film_windows(app).len(); (n > 0 && x >= 6.0).then(|| ((x - 6.0) / ((p.size.0 - 12.0) / n as f32)) as usize).filter(|i| *i < n) }
            What::Hidden => { let n = (((p.size.0 - 12.0) / 44.0) as usize).max(1); let (c, r) = (((x - 6.0) / 44.0) as usize, ((y - 6.0) / 44.0) as usize); (x >= 6.0 && y >= 6.0 && c < n).then_some(r * n + c).filter(|i| *i < self.behind().len()) }
            What::Tip(_) | What::Panel(_) | What::Name | What::Start => None,
        }
    }

    fn act(&mut self, d: Do) {
        match d {
            Do::Nothing => {}
            Do::Tell(l) => for v in l { self.tasks.tell(&v) },
            Do::Launch { id, action, urls } => self.launch(&id, &action, urls),
            Do::Pin(id, on) => {
                self.tasks.tell(&json!([if on { "pin" } else { "unpin" }, id]));
                // the core says the new list, that one is kept
                self.set.pins = vec![];
            }
            Do::Settings(page) => { let _ = std::process::Command::new("systemsettings").arg(page).stdout(std::process::Stdio::null()).spawn().map(|mut p| std::thread::spawn(move || p.wait())); }
            Do::Part(n, v) => self.parts.act(n, &v),
            Do::Desk(w, v) => self.desk_do(w, v),
            Do::Start(w, v) => self.start_do(w, v),
            Do::Pick(key, id) => self.with_token(Later::Tray(vec![json!("pick"), json!(key), json!(id)])),
        }
    }
    fn launch(&mut self, id: &str, action: &str, urls: Vec<String>) {
        if !self.starting.iter().any(|x| x.0 == id) { self.starting.push((id.into(), Instant::now() + Duration::from_secs(8))) }
        self.stale();
        self.with_token(Later::Launch(id.into(), action.into(), urls));
    }
    /// A token first, so that the app may come to the front
    fn with_token(&mut self, l: Later) {
        let key = self.pop.as_ref().map(|p| if p.key != 0 { p.key } else { p.bar }).or(self.spot.as_ref().map(|x| x.0)).or(self.bars.first().map(|b| b.key)).unwrap_or(0);
        self.later.push_back(l);
        if !self.ui.token(key) { self.token("") }
    }
    fn token(&mut self, t: &str) {
        match self.later.pop_front() {
            Some(Later::Launch(id, action, urls)) => if !launch::start(&id, &action, &urls, t) { self.starting.retain(|x| x.0 != id); self.stale() },
            Some(Later::Tray(mut v)) => { v.push(json!(t)); self.tray.tell(&Value::Array(v)) }
            Some(Later::Front(k)) => self.ui.front(k, t),
            None => {}
        }
    }

    // ---- the mouse

    fn spot_at(&self, bar: u32, x: f32) -> Option<Spot> { self.bar(bar)?.spots.iter().find(|z| x >= z.0 && x < z.1).map(|z| z.2.clone()) }
    fn middle_of(&self, bar: u32, spot: &Spot) -> f32 { self.bar(bar).and_then(|b| b.spots.iter().find(|z| z.2 == *spot)).map_or(0.0, |z| (z.0 + z.1) / 2.0) }

    fn moved(&mut self, on: u32, x: f32, y: f32) {
        if self.bar(on).is_some() {
            if let Some((_, from, drag)) = &mut self.held {
                if !*drag && (x - *from).abs() > 9.0 { *drag = true }
                if *drag { *from = x; self.close(); self.stale(); return }
            }
            let new = self.spot_at(on, x).map(|z| (on, z));
            if new != self.spot { self.spot = new; self.since = Instant::now(); self.stale() }
            // from one app to the next the preview goes along at once
            if let (Some((bar, Spot::App(k))), Some(Pop { what: What::Films { app, .. }, .. })) = (self.spot.clone(), &self.pop) && *app != k { self.film(bar, Spot::App(k.clone()), k) }
        } else if self.pop.as_ref().is_some_and(|p| p.key == on) {
            if self.spot.take().is_some() { self.stale() }
            if self.starts() { return self.start_moved(x, y) }
            let o = self.under(x, y);
            if let Some(p) = &mut self.pop && p.over != o { p.over = o; let _ = self.draw_pop(); }
        } else if self.spot.take().is_some() { self.stale() }
        if let Some(n) = self.desk.of(on) { self.desk_moved(n, x, y) } else { self.desk_left() }
        let inside = self.pop.as_ref().is_none_or(|p| on == p.key || self.spot.as_ref().is_some_and(|x| x.1 == p.spot));
        self.away = if inside { None } else { self.away.or(Some(Instant::now())) };
    }
    fn film(&mut self, bar: u32, spot: Spot, app: String) {
        let x = self.middle_of(bar, &spot);
        self.open(bar, x, spot, What::Films { app, top: 0.0 });
        self.ask_films();
    }
    fn ask_films(&mut self) {
        let Some(What::Films { app, .. }) = self.pop.as_ref().map(|p| &p.what) else { return };
        if self.pop.as_ref().is_some_and(|p| listed(p.size, self.film_windows(app).len())) { self.film_next = None; return }
        let l: Vec<String> = self.film_windows(app).iter().filter(|w| w["minimized"] != true).map(|w| s(w, "id").to_string()).collect();
        for w in self.film_windows(app).iter().filter(|w| w["minimized"] == true) { self.films.entry(s(w, "id").into()).or_insert(None); }
        if !l.is_empty() { self.shots.ask(l) }
        self.film_next = None;
    }

    fn button(&mut self, b: u32, down: bool) {
        let (on, (x, y)) = (self.ui.over(), self.ui.at);
        if let Some(n) = self.desk.of(on) { if down { self.close() } return self.desk_button(n, b, down, x, y) }
        if self.starts() && self.pop.as_ref().is_some_and(|p| p.key == on) { return self.start_button(b, down, x, y) }
        if !down {
            if let Some((k, _, drag)) = self.held.take() {
                if drag { return self.dropped() }
                if self.bar(on).is_some() && self.spot_at(on, x) == Some(Spot::App(k.clone())) { self.click_app(on, &k) }
            }
            return;
        }
        if let Some(p) = &self.pop {
            if on == p.key && matches!(p.what, What::Name) { return self.desk_field_click(x) }
            if on == p.key { return self.click_pop(b, x, y) }
            let same = self.bar(on).is_some() && self.spot_at(on, x).as_ref() == Some(&p.spot) && !matches!(p.what, What::Films { .. } | What::Tip(_));
            self.close();
            if same || self.bar(on).is_none() { return }
        }
        let Some(spot) = self.spot_at(on, x).filter(|_| self.bar(on).is_some()) else { return };
        match (&spot, b) {
            (Spot::App(k), LEFT_BUTTON) => self.held = Some((k.clone(), x, false)),
            (Spot::App(k), RIGHT_BUTTON) => if let Some(a) = self.app(k) {
                let l = menu::of_app(a, &self.state, "", self.set.kill);
                let at = self.middle_of(on, &spot);
                self.open(on, at, spot, What::Menu { stack: vec![l], top: 0.0, tray: None });
            },
            (Spot::App(k), MIDDLE_BUTTON) => self.middle_app(on, &k.clone()),
            (Spot::Item(k), _) => self.click_item(b, &k.clone(), x),
            (Spot::Clock, LEFT_BUTTON) => self.panel("clock"),
            (Spot::Start, LEFT_BUTTON) => self.open_start(on),
            (Spot::Arrow, LEFT_BUTTON) => { self.tray.tell(&json!(["open"])); let at = self.middle_of(on, &spot); self.open(on, at, spot, What::Hidden) }
            (Spot::Clock | Spot::Start, RIGHT_BUTTON) => { let at = self.middle_of(on, &spot); let l = vec![menu::say("Task Manager", "utilities-system-monitor", Do::Launch { id: "floppa-task-manager.desktop".into(), action: String::new(), urls: vec![] }), menu::say("Taskbar settings", "configure", Do::Settings("kcm_floppaos_taskbar"))]; self.open(on, at, spot, What::Menu { stack: vec![l], top: 0.0, tray: None }) }
            _ => {}
        }
    }
    fn click_app(&mut self, bar: u32, key: &str) {
        let Some(a) = self.app(key) else { return };
        let name = self.bar(bar).map(|b| b.name.clone()).unwrap_or_default();
        let (id, ws): (String, Vec<String>) = (s(a, "id").into(), self.windows(a, &name).iter().map(|w| s(w, "id").to_string()).collect());
        match ws.len() {
            0 => { self.close(); self.launch(&id, "", vec![]) }
            1 => { self.close(); self.tasks.tell(&json!(["toggle", ws[0]])) }
            _ => self.film(bar, Spot::App(key.into()), key.into()),
        }
    }
    fn middle_app(&mut self, bar: u32, key: &str) {
        let Some(a) = self.app(key).cloned() else { return };
        let ws: Vec<String> = self.windows(&a, &self.bar(bar).map(|b| b.name.clone()).unwrap_or_default()).iter().map(|w| s(w, "id").to_string()).collect();
        match self.set.middle {
            1 => for w in ws { self.tasks.tell(&json!(["close", w])) },
            2 => if a["new"] != false || ws.is_empty() { self.launch(s(&a, "id"), "", vec![]) },
            3 => for w in ws { self.tasks.tell(&json!(["minimize", w])) },
            5 => { let d = self.state["desktop"].clone(); for w in ws { self.tasks.tell(&json!(["desktop", w, d])) } }
            _ => {}
        }
    }
    fn click_item(&mut self, b: u32, key: &str, x: f32) {
        if let Some(n) = Parts::name(key) { return self.click_part(b, n) }
        let at = [json!(x as i64), json!(0)];
        self.with_token(Later::Tray([json!(match b { LEFT_BUTTON => "activate", MIDDLE_BUTTON => "second", _ => "menu" }), json!(key)].into_iter().chain(at).collect()));
    }
    /// Where a sign is: in the bar that the mouse is on, or behind the arrow
    fn where_is(&self, spot: &Spot) -> Option<(u32, f32)> {
        let bar = self.pop.as_ref().map(|p| p.bar).or(self.spot.as_ref().map(|x| x.0)).filter(|b| self.bar(*b).is_some()).or(self.bars.first().map(|b| b.key))?;
        let there = self.bar(bar)?.spots.iter().any(|z| z.2 == *spot);
        Some((bar, self.middle_of(bar, if there { spot } else { &Spot::Arrow })))
    }
    fn click_part(&mut self, b: u32, n: &'static str) {
        match b {
            LEFT_BUTTON => if !self.parts.click(n) { self.panel(n) },
            MIDDLE_BUTTON => self.parts.middle(n),
            _ => {
                let (spot, l) = (Spot::Item(parts::id(n)), self.parts.menu(n));
                if !l.is_empty() && let Some((bar, x)) = self.where_is(&spot) { self.open(bar, x, spot, What::Menu { stack: vec![l], top: 0.0, tray: None }) }
            }
        }
    }
    /// Lets the program with the panels show one. It is started when it does not run
    fn panel(&mut self, n: &'static str) {
        let spot = if n == "clock" { Spot::Clock } else { Spot::Item(parts::id(n)) };
        let Some((bar, x)) = self.where_is(&spot) else { return };
        self.open(bar, x, spot, What::Panel(n));
        let screen = self.bar(bar).map(|b| b.name.clone()).unwrap_or_default();
        let conf = match n { "clock" => self.set.clock.clone(), "drives" => json!({"which": self.set.which}), _ => Value::Null };
        self.warm();
        self.panels.tell(&json!({"open": n, "screen": screen, "x": x, "conf": conf}));
    }
    fn warm(&mut self) { if !self.panels.runs() { self.panels.start(); if self.popups { self.panels.tell(&json!({"popups": true})) } } }
    fn heard_panels(&mut self) {
        for v in self.panels.hear() { if let Some(Pop { what: What::Panel(n), .. }) = &self.pop && s(&v, "gone") == *n { self.close() } }
        // it ended with something open
        if !self.panels.runs() { if matches!(&self.pop, Some(Pop { what: What::Panel(_), .. })) { self.close() } if self.popups { self.warm() } }
    }
    fn heard_parts(&mut self) {
        let mut signs = false;
        for n in self.parts.hear() {
            match n {
                News::Sign => signs = true,
                News::Open(n) => if !matches!(&self.pop, Some(Pop { what: What::Panel(p), .. }) if *p == n) { self.panel(n) },
                News::Popups(on) => if self.popups != on { self.popups = on; if on && !self.panels.runs() { self.warm() } else { self.panels.tell(&json!({"popups": on})) } },
            }
        }
        if signs { self.signs(); self.live_song() }
    }
    fn signs(&mut self) {
        let a = self.parts.applets();
        if a != self.applets { self.tray.tell(&a); self.applets = a }
        let new = self.raw.iter().map(|i| self.parts.dress(i)).collect();
        if self.items != new { self.items = new; self.stale(); if matches!(&self.pop, Some(Pop { what: What::Hidden, .. })) { self.again() } }
    }
    fn click_pop(&mut self, b: u32, x: f32, y: f32) {
        let Some(i) = self.under(x, y) else { return };
        let Some(p) = &mut self.pop else { return };
        match &mut p.what {
            What::Menu { .. } => self.choose(i),
            What::Films { app, .. } => {
                let app = app.clone();
                let ws = self.film_windows(&app);
                let (Some(w), Some(size)) = (ws.get(i), self.pop.as_ref().map(|p| p.size.0)) else { return };
                let id = s(w, "id").to_string();
                let one = (size - 12.0) / ws.len() as f32;
                let cross = if self.pop.as_ref().is_some_and(|p| listed(p.size, ws.len())) { x > size - 36.0 } else { x > 6.0 + one * (i + 1) as f32 - 30.0 && y < 32.0 };
                if b == MIDDLE_BUTTON || cross { return self.tasks.tell(&json!(["close", id])) }
                if b == RIGHT_BUTTON { if let Some(a) = self.app(&app) { let l = menu::of_app(a, &self.state, &id, self.set.kill); let (bar, at, spot) = self.pop.as_ref().map(|p| (p.bar, p.x, p.spot.clone())).expect("it is open"); self.open(bar, at, spot, What::Menu { stack: vec![l], top: 0.0, tray: None }) } return }
                self.close();
                self.tasks.tell(&json!(["activate", id]));
            }
            What::Hidden => { let l = self.behind(); if let Some(k) = l.get(i).map(|i| s(i, "key").to_string()) { let at = self.pop.as_ref().map_or(0.0, |p| p.x); if b != RIGHT_BUTTON { self.close() } self.click_item(b, &k, at) } }
            What::Tip(_) | What::Panel(_) | What::Name | What::Start => {}
        }
    }
    /// An entry of the menu: a menu in it opens in the same place
    fn choose(&mut self, i: usize) {
        let Some(Pop { what: What::Menu { stack, top, .. }, over, .. }) = &mut self.pop else { return };
        let Some(e) = stack.last().and_then(|l| l.get(i)).filter(|e| e.can()).cloned() else { return };
        if e.act == Do::Nothing && e.text == BACK { stack.pop(); }
        else if !e.sub.is_empty() { let mut l = vec![menu::say(BACK, "go-previous-symbolic", Do::Nothing), menu::line()]; l.extend(e.sub); stack.push(l) }
        else { if let Some(Pop { what: What::Menu { tray, .. }, .. }) = &mut self.pop && matches!(e.act, Do::Pick(..)) { *tray = None } let desk = matches!(e.act, Do::Desk(..)); self.act(e.act); if desk { return } return self.close() }
        *top = 0.0;
        *over = None;
        self.again();
    }
    fn dropped(&mut self) {
        let l = std::mem::take(&mut self.order);
        if !l.is_empty() { self.tasks.tell(&json!(["order", l])); self.set.pins = vec![] }
        self.stale();
    }
    fn wheel(&mut self, n: i32) {
        let (on, x, steps) = (self.ui.over(), self.ui.at.0, n);
        if self.starts() && self.pop.as_ref().is_some_and(|p| p.key == on) { return self.start_wheel(n) }
        if let Some(p) = &mut self.pop && p.key == on {
            if let What::Menu { stack, top, .. } = &mut p.what { let all = stack.last().map_or(0.0, |l| l.iter().map(tall).sum::<f32>()) + 12.0; *top = (*top - n as f32 * 60.0).clamp(0.0, (all - p.size.1).max(0.0)); }
            else if let What::Films { app, .. } = &p.what {
                let len = { let app = app.clone(); self.film_windows(&app).len() };
                if let Some(Pop { what: What::Films { top, .. }, size, .. }) = &mut self.pop && listed(*size, len) { *top = (*top - n as f32 * 60.0).clamp(0.0, (len as f32 * ROW.1 + 12.0 - size.1).max(0.0)) }
            }
            let y = self.ui.at.1;
            let o = self.under(x, y);
            if let Some(p) = &mut self.pop { p.over = o }
            let _ = self.draw_pop();
            return;
        }
        if let Some(n) = self.desk.of(on) { return self.desk_wheel(n, steps) }
        match self.spot_at(on, x).filter(|_| self.bar(on).is_some()) {
            Some(Spot::Item(k)) if Parts::name(&k).is_some() => if let Some(n) = Parts::name(&k) { self.parts.wheel(n, steps) },
            Some(Spot::Item(k)) => self.tray.tell(&json!(["scroll", k, n * 120, "vertical"])),
            Some(Spot::App(k)) => {
                let ws: Vec<Value> = self.app(&k).and_then(|a| a["windows"].as_array().cloned()).unwrap_or_default();
                if self.set.wheel == 3 { if let Some(w) = ws.iter().find(|w| w["volume"].is_number()) { self.tasks.tell(&json!(["volume", w["id"], n * 5])) } return }
                let l: Vec<Value> = if self.set.wheel == 1 { self.apps().iter().flat_map(|a| a["windows"].as_array().cloned().unwrap_or_default()).collect() } else if self.set.wheel == 2 { ws } else { return };
                let l: Vec<&Value> = l.iter().filter(|w| w["minimized"] != true).collect();
                if l.is_empty() { return }
                let at = l.iter().position(|w| w["active"] == true).unwrap_or(0) as i64;
                self.tasks.tell(&json!(["activate", l[(at - i64::from(n)).rem_euclid(l.len() as i64) as usize]["id"]]));
            }
            _ => {}
        }
    }
    fn key(&mut self, k: u32) {
        let Some(p) = &mut self.pop else { return };
        let (n, len): (Option<i64>, usize) = match (k, &p.what) { (1, _) => return self.close(), (_, What::Menu { stack, .. }) => (match k { 103 => Some(-1), 108 | 15 => Some(1), _ => None }, stack.last().map_or(0, Vec::len)), _ => return };
        if let (Some(d), What::Menu { stack, .. }) = (n, &p.what) {
            let l = stack.last().expect("a menu");
            let mut at = p.over.map_or(if d > 0 { -1 } else { len as i64 }, |o| o as i64);
            for _ in 0..len { at = (at + d).rem_euclid(len as i64); if l[at as usize].can() { break } }
            p.over = Some(at as usize);
            // it has to be seen
            let y: f32 = l[..at as usize].iter().map(tall).sum();
            let (h, t) = (p.size.1, tall(&l[at as usize]));
            if let What::Menu { top, .. } = &mut p.what { *top = top.min(y).max(y + t + 12.0 - h) }
            let _ = self.draw_pop();
        } else if let Some(o) = p.over.filter(|_| [28, 96, 57, 106].contains(&k)) { self.choose(o) }
        else if k == 105 && let What::Menu { stack, .. } = &mut p.what && stack.len() > 1 { stack.pop(); p.over = None; self.again() }
    }

    // ---- the cores

    fn set_tasks(&mut self) { self.tasks.tell(&json!(["set", {"pins": self.set.pins, "group": self.set.group, "desk": false, "here": "", "minimize": self.set.minimize}])) }
    fn heard_tasks(&mut self) {
        let Some(new) = self.tasks.hear().pop() else { return };
        self.state = new;
        let pins: Vec<String> = self.state["pins"].as_array().into_iter().flatten().filter_map(|p| p.as_str().map(String::from)).collect();
        if self.set.pins.is_empty() && !pins.is_empty() { self.set.pins = pins; self.set.keep() }
        let open: Vec<String> = self.apps().iter().filter(|a| a["windows"].as_array().is_some_and(|w| !w.is_empty())).map(|a| s(a, "id").to_string()).collect();
        self.starting.retain(|x| !open.contains(&x.0));
        for a in self.state["apps"].as_array().into_iter().flatten() { for w in a["windows"].as_array().into_iter().flatten().filter(|w| w["active"] == true) { self.last.insert(s(a, "key").into(), s(w, "id").into()); } }
        self.stale();
        if let Some(Pop { what: What::Films { app, .. }, .. }) = &self.pop {
            if self.film_windows(&app.clone()).is_empty() && self.app(app).is_none() { self.close() } else { self.again() }
        }
    }
    fn heard_tray(&mut self) {
        for v in self.tray.hear() {
            match s(&v, "type") {
                "state" => { self.raw = v["items"].as_array().cloned().unwrap_or_default(); self.signs() }
                "menu" => {
                    let key = s(&v, "key").to_string();
                    let l = menu::of_tray(&v["entries"], &key);
                    if l.is_empty() { continue }
                    if let Some(Pop { what: What::Menu { stack, tray: Some(k), .. }, .. }) = &mut self.pop && *k == key { if stack.len() == 1 { stack[0] = l; self.again() } continue }
                    let spot = Spot::Item(key.clone());
                    let bar = self.pop.as_ref().map(|p| p.bar).or(self.spot.as_ref().map(|x| x.0)).or(self.bars.first().map(|b| b.key)).unwrap_or(0);
                    let at = if self.bar(bar).is_some_and(|b| b.spots.iter().any(|z| z.2 == spot)) { self.middle_of(bar, &spot) } else { self.middle_of(bar, &Spot::Arrow) };
                    self.open(bar, at, spot, What::Menu { stack: vec![l], top: 0.0, tray: Some(key) });
                }
                "gone" => if let Some(Pop { what: What::Menu { tray: Some(k), .. }, .. }) = &self.pop && k == s(&v, "key") { self.close() },
                _ => {}
            }
        }
    }

    // ---- time

    /// What is due, and how long there is nothing to do then
    fn due(&mut self) -> i32 {
        let t = Instant::now();
        let mut next = Duration::from_millis(if self.set.seconds { 1001 - u64::from(now().subsec_millis()) } else { (60 - now().as_secs() % 60) * 1000 - u64::from(now().subsec_millis()) + 1 });
        let mut at = |when: Instant| -> bool { if when <= t { true } else { next = next.min(when - t); false } };
        let hover = self.set.tips && self.held.is_none() && self.pop.is_none() && matches!(&self.spot, Some((_, Spot::App(_) | Spot::Item(_)))) && at(self.since + Duration::from_millis(450));
        let gone = matches!(&self.pop, Some(Pop { what: What::Films { .. } | What::Tip(_), .. })) && self.away.is_some_and(|a| at(a + Duration::from_millis(280)));
        let film = self.film_next.is_some_and(&mut at);
        let tasks = self.tasks.again.is_some_and(&mut at);
        let tray = self.tray.again.is_some_and(&mut at);
        let start = self.start.core.again.is_some_and(&mut at);
        let mut parts = false;
        for a in self.parts.again() { parts |= at(a) }
        let mut desk = false;
        for a in self.desk.again() { desk |= at(a) }
        let old = self.starting.len();
        self.starting.retain(|x| x.1 > t);
        if let Some(m) = self.starting.iter().map(|x| x.1).min() { at(m); }
        if old != self.starting.len() { self.stale() }
        if gone { self.close() }
        if film { self.ask_films() }
        if tasks { self.tasks.start(); self.set_tasks() }
        if tray { self.tray.start(); let v = self.set.tray.clone(); self.tray.tell(&v); let a = self.applets.clone(); self.tray.tell(&a) }
        if start { self.start.core.start() }
        if parts { self.parts.restart() }
        if desk { self.desk_again(t) }
        self.live(t);
        if let Some(a) = self.alive.again() { next = next.min(a.saturating_duration_since(t)) }
        if hover && let Some((bar, spot)) = self.spot.clone() {
            // not again until the mouse has moved to something else
            self.since = t + Duration::from_secs(86_400);
            match &spot {
                Spot::App(k) => self.film(bar, spot.clone(), k.clone()),
                Spot::Item(k) => if let Some(i) = self.items.iter().find(|i| i["key"] == *k) {
                    let l: Vec<&str> = i["tip"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|t| !t.is_empty()).collect();
                    let tip = if l.is_empty() { s(i, "title").to_string() } else { l.join("\n") };
                    if !tip.is_empty() { let x = self.middle_of(bar, &spot); let tip = tip.lines().take(8).map(short).collect::<Vec<_>>().join("\n"); self.open(bar, x, spot, What::Tip(tip)) }
                },
                _ => {}
            }
        }
        if tasks || tray || start || parts || desk || film || gone || hover { 0 } else { next.as_micros().div_ceil(1000) as i32 }
    }

    fn run(&mut self) -> std::io::Result<()> {
        self.set_tasks();
        let v = self.set.tray.clone();
        self.tray.tell(&v);
        self.signs();
        loop {
            let tick = if self.set.seconds { now().as_secs() } else { now().as_secs() / 60 };
            let time = std::mem::replace(&mut self.second, tick) != tick;
            for n in 0..self.bars.len() { if self.bars[n].stale == [true; 2] || time { self.draw(n, time)? } }
            let wait = self.due();
            self.draw_desks()?;
            if self.bars.iter().any(|b| b.stale == [true; 2]) { for n in 0..self.bars.len() { if self.bars[n].stale == [true; 2] { self.draw(n, false)? } } }
            let mut fds = vec![(self.ui.fd(), self.ui.waits()), (self.tasks.fd(), false), (self.tray.fd(), false), (self.shots.fd(), false), (self.panels.fd(), false), (self.alive.fd(), false), (self.start.core.fd(), false)];
            self.parts.fds(&mut fds);
            let desk = fds.len();
            self.desk.fds(&mut fds);
            let mut p: Vec<libc::pollfd> = fds.into_iter().map(|(fd, w)| libc::pollfd { fd, events: libc::POLLIN | if w { libc::POLLOUT } else { 0 }, revents: 0 }).collect();
            // SAFETY: as many as there are
            unsafe { libc::poll(p.as_mut_ptr(), p.len() as _, wait) };
            if p[1].revents != 0 { self.heard_tasks() }
            if p[2].revents != 0 { self.heard_tray() }
            if p[5].revents != 0 { self.heard_usage() }
            if p[6].revents != 0 { self.heard_start() }
            if p[4].revents != 0 { self.heard_panels() }
            if p[desk..].iter().any(|p| p.revents != 0) { self.heard_desk() }
            if p[7..desk].iter().any(|p| p.revents != 0) { self.heard_parts() }
            if p[3].revents != 0 {
                for (w, f) in self.shots.take() { if f.is_some() || !self.films.contains_key(&w) { self.films.insert(w, f); } }
                if matches!(&self.pop, Some(Pop { what: What::Films { .. }, .. })) { self.draw_pop()?; self.film_next = Some(Instant::now() + Duration::from_millis(500)) } else { self.films.clear() }
            }
            if p[0].revents == 0 { continue }
            for e in self.ui.hear()? {
                match e {
                    Said::Monitors => { self.desks(); self.monitors(); self.stale() }
                    Said::Ready(k) | Said::Free(k) => {
                        if let Some(n) = self.bars.iter().position(|b| b.key == k) { if matches!(e, Said::Ready(_)) { self.bars[n].stale = [true; 2] } else if self.bars[n].stale.contains(&true) { self.draw(n, false)? } }
                        else if self.pop.as_ref().is_some_and(|p| p.glass.contains(&k)) { if matches!(e, Said::Ready(_)) { self.ui.glass(k)? } }
                        else if let Some(n) = self.desk.of(k) { self.desk_ready(n) }
                        else if matches!(e, Said::Ready(_)) || self.pop.as_ref().is_some_and(|p| p.late && p.key == k) { self.draw_pop()? }
                    }
                    Said::Gone(k) => { if self.pop.as_ref().is_some_and(|p| p.key == k) { self.close() } else if self.bar(k).is_some() { self.bars.retain(|b| b.key != k); self.ui.close(k); self.monitors() } else if self.desk.of(k).is_some() { self.desk_gone(k) } }
                    Said::Move(k, x, y) => self.moved(k, x, y),
                    Said::Leave => self.moved(0, -1.0, -1.0),
                    Said::Button(b, down) => self.button(b, down),
                    Said::Wheel(n) => self.wheel(n),
                    Said::Key(k) => if self.pop.as_ref().is_some_and(|p| matches!(p.what, What::Menu { .. } | What::Hidden)) { self.key(k) } else if self.pop.as_ref().is_some_and(|p| matches!(p.what, What::Name | What::Start)) || self.desk.of(self.ui.focus).is_some() { self.desk.held = Some((k, Instant::now() + Duration::from_millis(self.ui.repeat.1.into()))); if self.starts() { self.start_key(k) } else { self.desk_key(k) } },
                    Said::KeyUp(k) => { self.desk.held.take_if(|h| h.0 == k); }
                    Said::Map(f, n) => self.desk.keys.map(f, n),
                    Said::Mods(m) => self.desk.keys.mods(m),
                    Said::Focus(k) => self.desk_focus(k),
                    Said::Drag(k, x, y) => self.desk_dragged(k, x, y),
                    Said::DragOut => self.desk_drag_out(),
                    Said::Drop => self.desk_dropped(),
                    Said::Send(id, kind, f) => self.desk_send(id, &kind, f),
                    Said::Over(id) => self.desk_over(id),
                    Said::Token(t) => self.token(&t),
                }
            }
            self.ui.flush()?;
        }
    }
}

const BACK: &str = "Back";
/// A preview that is a list, by its size
fn listed(size: (f32, f32), windows: usize) -> bool { windows > 1 && size.0 == ROW.0 }
fn tall(e: &Entry) -> f32 { if e.line { 9.0 } else if e.head { 24.0 } else { 30.0 } }
fn short(t: &str) -> String { let t = t.split_whitespace().collect::<Vec<_>>().join(" "); if t.chars().count() > 60 { t.chars().take(58).collect::<String>() + "..." } else { t } }
/// An icon of the tray in a box of ITEM
fn tray_icon(c: &mut Canvas, i: &Value, x: f32, y: f32, size: f32, over: bool, accent: Rgba) {
    if over { c.shape(x, y, ITEM, ITEM, 6.0, [255, 255, 255, 26]) }
    let (ix, iy) = (x + (ITEM - size) / 2.0, y + (ITEM - size) / 2.0);
    let of = |v: &Value| [s(v, "file"), s(v, "name")].into_iter().find(|i| !i.is_empty()).unwrap_or_default().to_string();
    let letters = s(i, "text");
    if !letters.is_empty() { c.text(&letters.to_uppercase(), 12.5, x + ITEM / 2.0, y + ITEM / 2.0 + 4.6, 0.5, INK) }
    else if !c.icon(&of(&i["icon"]), ix, iy, size, 1.0) { let t: String = s(i, "title").chars().take(1).collect::<String>().to_uppercase(); c.shape(ix, iy, size, size, 5.0, [52, 52, 52, 255]); c.text(&t, 13.0, x + ITEM / 2.0, y + ITEM / 2.0 + 4.7, 0.5, INK) }
    let o = of(&i["over"]);
    if !o.is_empty() { c.icon(&o, ix + size * 0.5, iy + size * 0.5, size * 0.5, 1.0); }
    let badge = s(i, "badge");
    if !badge.is_empty() { let w = (c.fonts.wide(badge, 10.0) + 7.0).max(14.0); c.shape(ix + size - w * 0.6, iy - 4.0, w, 14.0, 7.0, accent); c.text(badge, 10.0, ix + size - w * 0.1, iy + 6.5, 0.5, [0, 0, 0, 255]) }
    if i["dot"] == true { c.shape(ix + size - 6.0, iy - 1.0, 7.0, 7.0, 3.5, accent) }
    if i["alarm"] == true { c.shape(ix + size - 6.0, iy - 2.0, 8.0, 8.0, 4.0, [235, 70, 70, 255]) }
}

fn main() -> std::io::Result<()> {
    // SAFETY: no pointers. A core that ends comes to us as an error of "write"
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN); }
    if let Some(ok) = picture::here() { std::process::exit(i32::from(!ok)) }
    // started as relay/NAME: only a line between a panel and its core
    let me = std::env::args_os().next().map(std::path::PathBuf::from).unwrap_or_default();
    if me.parent().and_then(|p| p.file_name()).is_some_and(|d| d == "relay") { return parts::relay(&me.file_name().unwrap_or_default().to_string_lossy()) }
    let relay = std::env::var("FLOPPAOS_RELAY").unwrap_or("/usr/lib/floppaos/relay".into());
    let env = ["network", "sound", "bluetooth", "power", "drives", "player", "clipboard"].iter().map(|n| (format!("FLOPPAOS_{}", n.to_uppercase()), format!("{relay}/{n}"))).collect();
    let set = Set::load();
    let family = files::read("kdeglobals").get("General").and_then(|g| g.get("font")).and_then(|f| f.split(',').next().map(String::from)).unwrap_or("Noto Sans".into());
    let mut s = Shell {
        ui: Ui::open()?, fonts: Fonts::new(&family).ok_or_else(|| std::io::Error::other("no font"))?, theme: theme::Theme::load(), tasks: Core::new("/usr/lib/floppaos/tasks", "FLOPPAOS_TASKS"), tray: Core::new("/usr/lib/floppaos/tray", "FLOPPAOS_TRAY"), parts: Parts::new(set.which, set.plugged), panels: Core::idle("/usr/lib/floppaos/panels", "FLOPPAOS_PANELS", env), popups: false, shots: shot::Shots::new(), set,
        state: json!({}), raw: vec![], items: vec![], applets: Value::Null, bars: vec![], pop: None, films: HashMap::new(), spot: None, since: Instant::now(), away: None, film_next: None, held: None, order: vec![], later: VecDeque::new(), starting: vec![], last: HashMap::new(), second: 0, desk: desk::Desk::new(), alive: living::Living::new(), start: start::Start::new(),
    };
    s.run()
}
