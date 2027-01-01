// SPDX-License-Identifier: GPL-3.0-or-later
//! The start menu, drawn by the shell: search, pins, all apps, recent files, and the buttons of the session. What there is says the core of floppaos-startmenu.
//! Every time it is drawn it writes down what can be clicked where (Zone): the mouse only looks there.
use crate::{LEFT_BUTTON, RIGHT_BUTTON, Shell, Spot, What, child::Core, desk::Field, kinds, menu::{self, Do, Entry}, paint::{Canvas, DIM, Fonts, INK, Rgba}, s, short, tall, files};
use serde_json::{Value, json};
use std::path::Path;

const U: f32 = 18.0;
pub const SIZE: (f32, f32) = (35.0 * U, 34.0 * U);
const COLUMNS: usize = 6;
const PIN: f32 = 83.0;
const GROUPS: [&str; 10] = ["Games", "Internet", "Sound and video", "Pictures", "Office", "Developing", "Tools", "Settings", "System", "Other"];
const BACK: Rgba = [12, 12, 12, 255];

#[derive(Clone, Debug, PartialEq)]
enum Act { Thing(Value), Pin(usize, Value), Page(&'static str), Group(&'static str), Clear, Forget, Session(&'static str), Settings(&'static str), Home, Search }
struct Zone { r: (f32, f32, f32, f32), act: Act }
struct Menu { at: (f32, f32), size: (f32, f32), list: Vec<Entry>, over: Option<usize> }

pub struct Start {
    pub core: Core, state: Value, typed: Field, hits: Vec<Value>, page: &'static str, group: &'static str, at: Option<usize>, scroll: f32, most: f32, zones: Vec<Zone>, over: Option<usize>, mouse: Option<(f32, f32)>, menu: Option<Menu>,
    /// the pin that is dragged: which one, where it was taken, whether it has moved
    drag: Option<(usize, (f32, f32), bool)>, pub copied: (u32, String), set: bool,
}
fn hit(r: (f32, f32, f32, f32), x: f32, y: f32) -> bool { x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3 }

impl Start {
    pub fn new() -> Start { Start { core: Core::new("/usr/lib/floppaos/startmenu", "FLOPPAOS_STARTMENU"), state: Value::Null, typed: Field::empty(), hits: vec![], page: "", group: "", at: None, scroll: 0.0, most: 0.0, zones: vec![], over: None, mouse: None, menu: None, drag: None, copied: (0, String::new()), set: false } }
    fn words(&self) -> String { self.typed.text().trim().to_string() }
    fn list(&self, k: &str) -> &[Value] { self.state[k].as_array().map_or(&[], Vec::as_slice) }
    fn clear(&mut self) { self.typed = Field::empty(); self.hits.clear(); (self.at, self.scroll, self.over) = (None, 0.0, None) }
    fn turn(&mut self, page: &'static str) { self.page = page; self.group = ""; (self.at, self.scroll) = (None, 0.0) }
    /// What the keys go through right now, and how many stand next to each other
    fn now(&self) -> (Vec<Value>, usize) {
        if !self.words().is_empty() { return (self.hits.clone(), 1) }
        match self.page {
            "all" => (self.list("apps").iter().filter(|a| self.group.is_empty() || a["group"] == self.group).cloned().collect(), 2),
            "recent" => (self.list("recent").to_vec(), 2),
            _ => (self.list("pins").to_vec(), COLUMNS),
        }
    }

    pub fn draw(&mut self, c: &mut Canvas, accent: Rgba) {
        let (w, h) = SIZE;
        let (find, over) = (self.words(), self.over.and_then(|o| self.zones.get(o)).map(|z| z.act.clone()));
        let mut zones: Vec<Zone> = vec![];
        let is = |a: &Act| over.as_ref() == Some(a) && self.menu.is_none();
        let left = U;
        let wide = w - 2.0 * U;
        let (top, foot) = (U + U * 2.2 + U, h - U * 2.8);
        let (list, across) = self.now();
        let most;
        let mut wanted: Option<(f32, f32, f32, f32)> = None; // the chosen one and the part that is seen
        // ---- what is scrolled comes first, the rest is drawn over its ends
        if !find.is_empty() {
            let room = foot - U - top;
            let mut y = top - self.scroll;
            let mut last = String::new();
            for (i, v) in list.iter().enumerate() {
                let kind = s(v, "kind");
                if kind != last {
                    if i > 0 { y += U * 0.5 }
                    let name = match kind { "app" => "Apps", "page" => "Settings", "file" => "Files", "sum" => "Calculator", "run" => "Command", "web" => "Web", _ => "" };
                    if y > top - 30.0 && y < foot { c.text(name, 12.6, left, y + 13.0, 0.0, DIM) }
                    y += U * 1.1;
                    last = kind.into();
                }
                let high = (U * if i > 0 { 2.4 } else { 3.0 }).round();
                if y + high > top && y < foot { row(c, v, (left, y, wide, high), self.at == Some(i), is(&Act::Thing(v.clone())), accent); zones.push(Zone { r: (left, y.max(top), wide, (y + high).min(foot - U) - y.max(top)), act: Act::Thing(v.clone()) }) }
                if self.at == Some(i) { wanted = Some((y + self.scroll - top - if i == 0 { U * 1.1 } else { 0.0 }, high, room, 0.0)) }
                y += high;
            }
            most = (y + self.scroll - top - room).max(0.0);
        } else if self.page.is_empty() {
            let recents = self.list("recent");
            let (y0, room) = (top + U * 2.1, PIN * 3.0);
            for (i, v) in list.iter().enumerate() {
                if self.drag.is_some_and(|d| d.2 && d.0 == i) { continue }
                let r = pin_at(i, y0 - self.scroll);
                if r.1 + r.3 > y0 && r.1 < y0 + room { tile(c, v, r, self.at == Some(i), is(&Act::Pin(i, v.clone())), accent); zones.push(Zone { r: (r.0, r.1.max(y0), r.2, (r.1 + r.3).min(y0 + room) - r.1.max(y0)), act: Act::Pin(i, v.clone()) }) }
                if self.at == Some(i) { wanted = Some((r.1 + self.scroll - y0, r.3, room, 0.0)) }
            }
            most = (list.len().div_ceil(COLUMNS) as f32 * PIN - room).max(0.0);
            if !self.state.is_null() && list.is_empty() { c.text("Right-click an app and choose Pin to Start", 13.3, w / 2.0, y0 + room / 2.0, 0.5, DIM) }
            c.shape(1.0, top - U, w - 2.0, U * 3.1, 0.0, BACK);
            c.shape(1.0, y0 + room, w - 2.0, foot - y0 - room, 0.0, BACK);
            c.text("Pinned", 14.8, left, top + U * 1.1, 0.0, INK);
            push(c, &mut zones, &over, "All apps  \u{203a}", left + wide, top, Act::Page("all"), false, accent);
            let y = y0 + room + U * 0.5;
            c.text("Recent files", 14.8, left, y + U * 1.1, 0.0, INK);
            if recents.len() > 6 { push(c, &mut zones, &over, "Show more  \u{203a}", left + wide, y, Act::Page("recent"), false, accent) }
            if recents.is_empty() { c.text("Files you open show up here", 13.3, w / 2.0, y + U * 4.6, 0.5, DIM) }
            for (i, v) in recents.iter().take(6).enumerate() {
                let r = (left + (i % 2) as f32 * (wide / 2.0), y + U * 2.0 + (i / 2) as f32 * U * 2.6, wide / 2.0 - 4.0, U * 2.6);
                row(c, v, r, false, is(&Act::Thing(v.clone())), accent);
                zones.push(Zone { r, act: Act::Thing(v.clone()) });
            }
        } else {
            let all = self.page == "all";
            let groups: Vec<&'static str> = if all { std::iter::once("").chain(GROUPS.into_iter().filter(|g| self.list("apps").iter().any(|a| a["group"] == *g))).collect() } else { vec![] };
            // the buttons of the groups, over as many lines as they need
            let (mut lines, mut x) = (if all { 1.0 } else { 0.0 }, 0.0);
            let places: Vec<(f32, f32, &str)> = groups.iter().map(|g| { let t = if g.is_empty() { "All" } else { g }; let b = c.fonts.wide(t, 13.3) + U * 1.3; if x + b > wide { x = 0.0; lines += 1.0 } let at = (x, lines - 1.0, *g); x += b + U * 0.35; at }).collect();
            let y0 = top + U * 2.1 + lines * U * 1.95 + if all { U * 0.25 } else { 0.0 };
            let (room, high) = (foot - U * 0.6 - y0, (U * 2.7).round());
            for (i, v) in list.iter().enumerate() {
                let r = (left + (i % across) as f32 * (wide / across as f32), y0 - self.scroll + (i / across) as f32 * high, wide / across as f32 - 4.0, high);
                if r.1 + r.3 > y0 && r.1 < y0 + room { row(c, v, r, self.at == Some(i), is(&Act::Thing(v.clone())), accent); zones.push(Zone { r: (r.0, r.1.max(y0), r.2, (r.1 + r.3).min(y0 + room) - r.1.max(y0)), act: Act::Thing(v.clone()) }) }
                if self.at == Some(i) { wanted = Some((r.1 + self.scroll - y0, high, room, 0.0)) }
            }
            most = (list.len().div_ceil(across) as f32 * high - room).max(0.0);
            c.shape(1.0, top - U, w - 2.0, y0 - top + U, 0.0, BACK);
            c.shape(1.0, y0 + room, w - 2.0, foot - y0 - room, 0.0, BACK);
            c.text(if all { "All apps" } else { "Recent files" }, 14.8, left, top + U * 1.1, 0.0, INK);
            push(c, &mut zones, &over, "\u{2039}  Back", left + wide, top, Act::Page(""), false, accent);
            if !all { push(c, &mut zones, &over, "Clear the list", left + wide - 82.0, top, Act::Forget, false, accent) }
            for (x, l, g) in places { let t = if g.is_empty() { "All" } else { g }; let b = c.fonts.wide(t, 13.3) + U * 1.3; push(c, &mut zones, &over, t, left + x + b, top + U * 2.1 + l * U * 1.95, Act::Group(GROUPS.into_iter().find(|x| *x == g).unwrap_or("")), self.group == g, accent) }
        }
        if !find.is_empty() { c.shape(1.0, top - U, w - 2.0, U, 0.0, BACK); c.shape(1.0, foot - U, w - 2.0, U, 0.0, BACK) }
        if most > 0.0 { let (y, r) = (if find.is_empty() { top + U * 2.1 } else { top }, foot - U - if find.is_empty() { top + U * 2.1 } else { top }); let r = if self.page.is_empty() && find.is_empty() { PIN * 3.0 } else { r }; let k = (r * r / (r + most)).max(24.0); c.shape(w - 9.0, y + (r - k) * self.scroll / most, 4.0, k, 2.0, [255, 255, 255, 70]) }
        self.most = most;
        // ---- the search
        let (fy, fh) = (U, U * 2.2);
        c.shape(1.0, 1.0, w - 2.0, U - 1.0, 9.0, BACK);
        c.shape(left, fy, wide, fh, 7.0, [255, 255, 255, 16]);
        c.ring(left, fy, wide, fh, 7.0, accent);
        for n in ["search-symbolic", "edit-find-symbolic"] { if c.icon(n, left + U * 0.75, fy + (fh - 17.0) / 2.0, 17.0, 1.0) { break } }
        zones.push(Zone { r: (left, fy, wide - U * 2.0, fh), act: Act::Search });
        if self.typed.text().is_empty() { c.text("Search apps, settings, files and the web", 13.7, left + U * 2.2, fy + fh / 2.0 + 4.9, 0.0, DIM); c.shape(left + U * 2.2, fy + 10.0, 1.0, fh - 20.0, 0.0, INK) }
        else {
            self.typed.write(c, (left + U * 2.2, fy, wide - U * 4.4, fh), 13.7, accent);
            let (x, y) = (left + wide - U * 1.9, fy + U * 0.3);
            if is(&Act::Clear) { c.shape(x, y, U * 1.6, U * 1.6, 7.0, [255, 255, 255, 33]) }
            c.icon("edit-clear", x + 6.0, y + 6.0, 17.0, 1.0);
            zones.push(Zone { r: (x, y, U * 1.6, U * 1.6), act: Act::Clear });
        }
        // ---- who is here, and the session
        c.shape(1.0, foot, w - 2.0, 20.0, 0.0, BACK);
        c.shape(1.0, foot, w - 2.0, h - foot - 1.0, 9.0, BACK);
        c.shape(1.0, foot, w - 2.0, 1.0, 0.0, [255, 255, 255, 26]);
        let (y, b) = (foot + U * 0.45, U * 1.9);
        let name = c.fonts.cut(s(&self.state["user"], "name"), 14.0, U * 8.6);
        let long = U * 2.5 + c.fonts.wide(&name, 14.0);
        if is(&Act::Settings("kcm_users")) { c.shape(left, y, long, b, 7.0, [255, 255, 255, 26]) }
        let face = s(&self.state["user"], "face").to_string();
        if face.is_empty() || !c.icon(&face, left + 5.0, y + 4.5, 25.0, 1.0) { c.icon("user-identity", left + 5.0, y + 4.5, 25.0, 1.0); }
        c.text(&name, 14.0, left + U * 2.1, y + b / 2.0 + 5.0, 0.0, INK);
        zones.push(Zone { r: (left, y, long, b), act: Act::Settings("kcm_users") });
        let mut x = left + long + U * 0.4;
        for (i, (icon, act, tip)) in [("user-home-symbolic", Act::Home, "Your files"), ("configure", Act::Settings(""), "System Settings"), ("system-lock-screen-symbolic", Act::Session("lock"), "Lock"), ("system-suspend-symbolic", Act::Session("sleep"), "Sleep"), ("system-reboot-symbolic", Act::Session("restart"), "Restart"), ("system-shutdown-symbolic", Act::Session("off"), "Shut down")].into_iter().enumerate() {
            if i == 2 { x = left + wide - 4.0 * b - 3.0 * U * 0.4 }
            c.shape(x, y, b, b, 7.0, [255, 255, 255, if is(&act) { 33 } else { 15 }]);
            c.icon(icon, x + (b - 17.0) / 2.0, y + (b - 17.0) / 2.0, 17.0, 1.0);
            if is(&act) { let t = c.fonts.wide(tip, 12.5) + 16.0; let tx = (x + (b - t) / 2.0).min(w - t - 8.0); c.shape(tx, foot - 27.0, t, 23.0, 6.0, [48, 48, 48, 255]); c.text(tip, 12.5, tx + 8.0, foot - 11.0, 0.0, INK) }
            zones.push(Zone { r: (x, y, b, b), act });
            x += b + U * 0.4;
        }
        // ---- a pin in the hand
        if let Some((i, from, true)) = self.drag && let (Some(v), Some(m)) = (list.get(i), self.mouse) {
            let to = pin_at(self.target(m), top + U * 2.1 - self.scroll);
            c.ring(to.0 + 2.0, to.1 + 2.0, to.2 - 4.0, to.3 - 4.0, 7.0, accent);
            let r = pin_at(i, top + U * 2.1 - self.scroll);
            tile(c, v, (r.0 + m.0 - from.0, r.1 + m.1 - from.1, r.2, r.3), true, false, accent);
        }
        if let Some(m) = &self.menu {
            let (x, mut y) = m.at;
            c.shape(x - 1.0, y - 1.0, m.size.0 + 2.0, m.size.1 + 2.0, 10.0, [70, 70, 70, 255]);
            c.shape(x, y, m.size.0, m.size.1, 9.0, [22, 22, 22, 255]);
            y += 6.0;
            for (i, e) in m.list.iter().enumerate() {
                let t = tall(e);
                if e.line { c.shape(x + 10.0, y + 4.0, m.size.0 - 20.0, 1.0, 0.0, [60, 60, 60, 255]) } else {
                    if m.over == Some(i) { c.shape(x + 5.0, y, m.size.0 - 10.0, t, 6.0, [255, 255, 255, 30]) }
                    if !e.icon.is_empty() { c.icon(&e.icon, x + 12.0, y + 7.0, 16.0, 1.0); }
                    c.text(&short(&e.text), 13.5, x + 38.0, y + t / 2.0 + 4.8, 0.0, INK);
                }
                y += t;
            }
        }
        self.zones = zones;
        // the one that the keys have chosen has to be seen: then once more
        if let Some((y, h, room, _)) = wanted { let new = self.scroll.min(y).max(y + h - room).clamp(0.0, most.max(0.0)); if (new - self.scroll).abs() > 0.5 && self.follow() { self.scroll = new; self.again(c, accent) } }
        else if self.scroll > most { self.scroll = most; self.again(c, accent) }
    }
    fn follow(&self) -> bool { self.at.is_some() && self.over.is_none() }
    fn again(&mut self, c: &mut Canvas, accent: Rgba) { c.p.fill(resvg::tiny_skia::Color::TRANSPARENT); c.panel(SIZE.0, SIZE.1); self.draw(c, accent) }
    /// The place in the row under the mouse
    fn target(&self, m: (f32, f32)) -> usize {
        let (x, y) = ((m.0 - U) / ((SIZE.0 - 2.0 * U) / COLUMNS as f32), (m.1 - (U * 6.3) + self.scroll) / PIN);
        ((y.max(0.0) as usize) * COLUMNS + (x.max(0.0) as usize).min(COLUMNS - 1)).min(self.list("pins").len().saturating_sub(1))
    }
}
fn pin_at(i: usize, y: f32) -> (f32, f32, f32, f32) { let w = ((SIZE.0 - 2.0 * U) / COLUMNS as f32).floor(); (U + (i % COLUMNS) as f32 * w, y + (i / COLUMNS) as f32 * PIN, w, PIN) }
fn ground(c: &mut Canvas, r: (f32, f32, f32, f32), on: bool, over: bool, accent: Rgba) {
    if on || over { c.shape(r.0 + 1.0, r.1 + 1.0, r.2 - 2.0, r.3 - 2.0, 7.0, [255, 255, 255, if on { 36 } else { 23 }]) }
    if on { c.ring(r.0 + 1.0, r.1 + 1.0, r.2 - 2.0, r.3 - 2.0, 7.0, [accent[0], accent[1], accent[2], 204]) }
}
fn icon(c: &mut Canvas, v: &Value, x: f32, y: f32, size: f32, accent: Rgba) {
    if !c.icon(s(v, "icon"), x, y, size, 1.0) { c.icon("application-x-executable", x, y, size, 1.0); }
    if v["new"] == true { c.shape(x + size - 5.0, y - 4.0, 10.0, 10.0, 5.0, BACK); c.shape(x + size - 4.0, y - 3.0, 8.0, 8.0, 4.0, accent) }
}
/// Icon, name, what it is
fn row(c: &mut Canvas, v: &Value, r: (f32, f32, f32, f32), on: bool, over: bool, accent: Rgba) {
    ground(c, r, on, over, accent);
    let z = (U * 1.6).round();
    icon(c, v, r.0 + 11.0, r.1 + (r.3 - z) / 2.0, z, accent);
    let (x, room) = (r.0 + 11.0 + z + 11.0, r.2 - z - 32.0);
    let (name, about) = (c.fonts.cut(s(v, "name"), 14.0, room), c.fonts.cut(s(v, "about"), 11.9, room));
    let m = r.1 + r.3 / 2.0;
    c.text(&name, 14.0, x, if about.is_empty() { m + 5.0 } else { m - 2.5 }, 0.0, INK);
    c.text(&about, 11.9, x, m + 13.0, 0.0, DIM);
}
/// An icon above its name
fn tile(c: &mut Canvas, v: &Value, r: (f32, f32, f32, f32), on: bool, over: bool, accent: Rgba) {
    ground(c, r, on, over, accent);
    icon(c, v, r.0 + (r.2 - 38.0) / 2.0, r.1 + 9.0, 38.0, accent);
    for (i, t) in two(c.fonts, s(v, "name"), 12.6, r.2 - 8.0).iter().enumerate() { c.text(t, 12.6, r.0 + r.2 / 2.0, r.1 + 62.0 + i as f32 * 14.5, 0.5, INK) }
}
/// A name over two lines at most
fn two(f: &mut Fonts, t: &str, size: f32, most: f32) -> Vec<String> {
    if f.wide(t, size) <= most { return vec![t.into()] }
    let at = t.match_indices(' ').map(|m| m.0).filter(|i| f.wide(&t[..*i], size) <= most).last();
    match at { Some(i) => vec![t[..i].into(), f.cut(t[i..].trim(), size, most)], None => vec![f.cut(t, size, most)] }
}
/// A button with words; right: where it ends
#[allow(clippy::too_many_arguments)]
fn push(c: &mut Canvas, zones: &mut Vec<Zone>, over: &Option<Act>, t: &str, right: f32, y: f32, act: Act, main: bool, a: Rgba) {
    let w = c.fonts.wide(t, 13.3) + U * 1.3;
    let on = over.as_ref() == Some(&act);
    c.shape(right - w, y, w, U * 1.6, 7.0, if main { [a[0], a[1], a[2], if on { 77 } else { 51 }] } else { [255, 255, 255, if on { 33 } else { 15 }] });
    if main { c.ring(right - w, y, w, U * 1.6, 7.0, a) }
    c.text(t, 13.3, right - w / 2.0, y + U * 0.8 + 4.7, 0.5, INK);
    zones.push(Zone { r: (right - w, y, w, U * 1.6), act });
}

impl Shell {
    pub fn open_start(&mut self, bar: u32) {
        let st = &mut self.start;
        if !st.set { st.set = true; st.core.tell(&json!(["set", {"id": "", "pins": []}])) }
        st.clear();
        st.turn("");
        (st.menu, st.mouse, st.drag) = (None, None, None);
        st.core.tell(&json!(["open"]));
        self.open(bar, 0.0, Spot::Start, What::Start);
    }
    pub fn start_closed(&mut self) { self.start.core.tell(&json!(["close"])); self.start.menu = None }
    pub fn heard_start(&mut self) {
        let mut new = false;
        for v in self.start.core.hear() {
            new = true;
            if s(&v, "type") == "state" { self.start.state = v; continue }
            if s(&v, "words").trim() != self.start.words() { continue }
            let st = &mut self.start;
            // files come a moment later: what was chosen stays chosen
            let id = st.at.filter(|a| *a > 0).and_then(|a| st.hits.get(a)).map(|h| h["id"].clone());
            st.hits = v["hits"].as_array().cloned().unwrap_or_default();
            st.at = id.and_then(|i| st.hits.iter().position(|h| h["id"] == i)).or((!st.hits.is_empty()).then_some(0));
        }
        if new && self.starts() { let _ = self.draw_pop(); }
    }
    pub fn starts(&self) -> bool { self.pop.as_ref().is_some_and(|p| matches!(p.what, What::Start)) }
    fn typed(&mut self) {
        (self.start.at, self.start.scroll, self.start.over) = (None, 0.0, None);
        if self.start.words().is_empty() { self.start.hits.clear() } else { let t = json!(["find", self.start.typed.text()]); self.start.core.tell(&t) }
    }

    pub fn start_moved(&mut self, x: f32, y: f32) {
        let st = &mut self.start;
        // things also appear under a mouse that lies still: that chooses nothing
        let moved = st.mouse.is_some_and(|m| (m.0 - x).abs() + (m.1 - y).abs() > 1.0);
        let first = st.mouse.replace((x, y)).is_none();
        if first || !moved { return }
        if let Some(d) = &mut st.drag { if d.2 || (d.1.0 - x).abs() + (d.1.1 - y).abs() > 11.0 { d.2 = true; let _ = self.draw_pop(); } return }
        if let Some(m) = &mut st.menu {
            let o = if hit((m.at.0, m.at.1, m.size.0, m.size.1), x, y) { let mut at = m.at.1 + 6.0; m.list.iter().position(|e| { at += tall(e); y < at }).filter(|i| m.list[*i].can()) } else { None };
            if o != m.over { m.over = o; let _ = self.draw_pop(); }
            return;
        }
        let o = st.zones.iter().rposition(|z| hit(z.r, x, y));
        if o != st.over { st.over = o; if self.start.words().is_empty() { self.start.at = None } let _ = self.draw_pop(); }
    }
    pub fn start_button(&mut self, b: u32, down: bool, x: f32, y: f32) {
        if !down {
            if let Some((i, _, moved)) = self.start.drag.take() {
                let pins = self.start.list("pins").to_vec();
                let Some(v) = pins.get(i) else { return };
                if moved { let to = self.start.target((x, y)); if to != i { let t = json!(["move", v["id"], to]); self.start.core.tell(&t) } let _ = self.draw_pop(); } else { self.start_run(v.clone(), "") }
            }
            return;
        }
        if let Some(m) = self.start.menu.take() {
            let _ = self.draw_pop();
            if let Some(e) = m.over.and_then(|o| m.list.get(o)) { let d = e.act.clone(); self.act(d) }
            return;
        }
        let Some(z) = self.start.zones.iter().rev().find(|z| hit(z.r, x, y)) else { return };
        let act = z.act.clone();
        match (b, act) {
            (LEFT_BUTTON, Act::Pin(i, _)) => self.start.drag = Some((i, (x, y), false)),
            (LEFT_BUTTON, Act::Thing(v)) => self.start_run(v, ""),
            (RIGHT_BUTTON, Act::Pin(_, v) | Act::Thing(v)) => {
                let list = self.start_entries(&v);
                if list.is_empty() { return }
                let w = list.iter().map(|e| self.fonts.wide(&short(&e.text), 13.5) + 62.0).fold(170.0, f32::max).ceil();
                let h = list.iter().map(tall).sum::<f32>() + 12.0;
                self.start.menu = Some(Menu { at: (x.min(SIZE.0 - w - 6.0), y.min(SIZE.1 - h - 6.0)), size: (w, h), list, over: None });
                let _ = self.draw_pop();
            }
            (LEFT_BUTTON, Act::Page(p)) => { self.start.turn(p); let _ = self.draw_pop(); }
            (LEFT_BUTTON, Act::Group(g)) => { self.start.group = g; (self.start.at, self.start.scroll) = (None, 0.0); let _ = self.draw_pop(); }
            (LEFT_BUTTON, Act::Clear) => { self.start.clear(); let _ = self.draw_pop(); }
            (LEFT_BUTTON, Act::Forget) => { self.start.core.tell(&json!(["forget", ""])); self.start.turn(""); let _ = self.draw_pop(); }
            (LEFT_BUTTON, Act::Session(w)) => { self.close(); self.start.core.tell(&json!(["do", w])) }
            (LEFT_BUTTON, Act::Settings(p)) => { self.close(); self.act(Do::Settings(p)) }
            (LEFT_BUTTON, Act::Home) => { self.close(); self.start_file(&files::home()) }
            (LEFT_BUTTON, Act::Search) => { let at = self.start.typed.near(&mut self.fonts, SIZE.0 - 2.0 * U - U * 4.4, 13.7, x - U * 3.2); self.start.typed.mark(at); let _ = self.draw_pop(); }
            _ => {}
        }
    }
    pub fn start_wheel(&mut self, n: i32) { let st = &mut self.start; if st.menu.is_some() { return } let new = (st.scroll - n as f32 * 80.0).clamp(0.0, st.most); if new != st.scroll { st.scroll = new; st.at = st.at.filter(|_| !st.words().is_empty()); st.over = None; let _ = self.draw_pop(); } }

    pub fn start_key(&mut self, k: u32) {
        let (ctrl, shift, alt) = (self.desk.keys.ctrl(), self.desk.keys.shift(), self.desk.keys.alt());
        if let Some(m) = &mut self.start.menu {
            match k {
                1 => self.start.menu = None,
                103 | 108 => { let n = m.list.len() as i64; let d = if k == 103 { -1 } else { 1 }; let mut at = m.over.map_or(if d > 0 { -1 } else { n }, |o| o as i64); for _ in 0..n { at = (at + d).rem_euclid(n); if m.list[at as usize].can() { break } } m.over = Some(at as usize) }
                28 | 96 => if let Some(e) = m.over.and_then(|o| m.list.get(o)) { let d = e.act.clone(); self.start.menu = None; self.act(d) },
                _ => {}
            }
            if self.starts() { let _ = self.draw_pop(); }
            return;
        }
        let finds = !self.start.words().is_empty();
        let (list, across) = self.start.now();
        let step = |at: Option<usize>, by: i64| -> Option<usize> { (!list.is_empty()).then(|| at.map_or(0, |a| (a as i64 + by).clamp(0, list.len() as i64 - 1) as usize)) };
        match k {
            1 => if !self.start.typed.text().is_empty() { self.start.clear() } else if !self.start.page.is_empty() { self.start.turn("") } else { return self.close() },
            28 | 96 => { if let Some(v) = self.start.at.or(finds.then_some(0)).and_then(|a| list.get(a)) { let v = v.clone(); self.start_run(v, "") } return }
            103 | 108 => { let d = if k == 103 { -(across as i64) } else { across as i64 }; self.start.at = step(self.start.at, d); self.start.over = None }
            105 | 106 if !finds && self.start.typed.text().is_empty() => { self.start.at = step(self.start.at, if k == 105 { -1 } else { 1 }); self.start.over = None }
            // the menu key
            127 => if let Some(v) = self.start.at.and_then(|a| list.get(a)) { let l = self.start_entries(v); let w = l.iter().map(|e| self.fonts.wide(&short(&e.text), 13.5) + 62.0).fold(170.0, f32::max).ceil(); let h = l.iter().map(tall).sum::<f32>() + 12.0; self.start.menu = Some(Menu { at: ((SIZE.0 - w) / 2.0, (SIZE.1 - h) / 2.0), size: (w, h), list: l, over: None }) },
            _ if alt => return,
            _ => {
                let before = self.start.typed.text();
                let t = self.desk.keys.text(k);
                if ctrl && t.eq_ignore_ascii_case("v") { self.start_paste(); return }
                self.start.typed.key(k, &t, ctrl, shift);
                if self.start.typed.text() != before { self.typed() }
            }
        }
        let _ = self.draw_pop();
    }
    /// What was copied comes into the search
    pub fn start_written(&mut self, t: &str) { self.start.typed.put(t.lines().next().unwrap_or_default()); self.typed(); let _ = self.draw_pop(); }

    fn start_file(&mut self, p: &Path) {
        if let Some(a) = kinds::apps(&kinds::of(p)).first() { let (id, u) = (a.id.clone(), files::to_url(&p.to_string_lossy())); self.launch(&id, "", vec![u]) }
    }
    fn start_run(&mut self, v: Value, action: &str) {
        let (kind, id) = (s(&v, "kind").to_string(), s(&v, "id").to_string());
        match kind.as_str() {
            "app" => { self.launch(&id, action, vec![]); self.start.core.tell(&json!(["used", id])) }
            "page" => { crate::launch::with("systemsettings", &[s(&v, "page")]); self.start.core.tell(&json!(["used", id])) }
            "sum" => { let n = self.ui.give(&["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"], None); self.start.copied = (n, s(&v, "text").into()) }
            "run" => crate::launch::with("floppa-terminal", &["-e", "bash", "-c", &format!("{}; echo; read -rsn1 -p 'Press a key to close'", s(&v, "text"))]),
            "web" => if let Some(a) = kinds::apps("x-scheme-handler/https").first() { let a = a.id.clone(); self.launch(&a, "", vec![s(&v, "url").into()]) },
            _ => if let Some(p) = files::from_url(s(&v, "url")) { self.start_file(Path::new(&p)) },
        }
        self.close();
    }
    fn start_entries(&self, v: &Value) -> Vec<Entry> {
        let d = |w: &'static str| Do::Start(w, v.clone());
        let mut l = vec![menu::say("Open", if s(v, "kind") == "file" { "document-open" } else { s(v, "icon") }, d("open"))];
        match s(v, "kind") {
            "file" => {
                l.push(menu::say("Show in its folder", "folder-open", d("show")));
                if self.start.list("recent").iter().any(|r| r["url"] == v["url"]) { l.extend([menu::line(), menu::say("Take off this list", "edit-delete-remove", d("forget")), menu::say("Clear the whole list", "edit-clear-history", Do::Start("forget all", Value::Null))]) }
            }
            "app" => {
                for a in v["actions"].as_array().into_iter().flatten() { let mut w = v.clone(); w["action"] = a["id"].clone(); l.push(menu::say(s(a, "name"), "", Do::Start("open", w))) }
                let id = s(v, "id");
                let (on, bar, gone) = (self.start.list("pins").iter().any(|p| p["id"] == id), self.apps().iter().any(|a| a["id"] == id && a["pinned"] == true), self.start.list("hidden").iter().any(|p| p["id"] == id));
                let sign = |on: bool| if on { "window-unpin" } else { "window-pin" };
                l.extend([menu::line(), menu::say(if on { "Unpin from Start" } else { "Pin to Start" }, sign(on), d(if on { "unpin" } else { "pin" })), menu::say(if bar { "Unpin from taskbar" } else { "Pin to taskbar" }, sign(bar), Do::Pin(id.into(), !bar)), menu::line(),
                    menu::say("Show its file", "folder-open", d("show")), menu::say(if gone { "Show in All apps" } else { "Hide from All apps" }, if gone { "view-visible" } else { "view-hidden" }, d(if gone { "unhide" } else { "hide" })), menu::say("Uninstall", "edit-delete", Do::Settings("kcm_floppaos_apps"))]);
            }
            _ => {}
        }
        l
    }
    pub fn start_do(&mut self, what: &str, v: Value) {
        match what {
            "open" => { let a = s(&v, "action").to_string(); self.start_run(v, &a) }
            "show" => { let p = if s(&v, "kind") == "file" { s(&v, "id") } else { s(&v, "file") }.to_string(); self.close(); crate::launch::show(&p) }
            "forget" => self.start.core.tell(&json!(["forget", v["url"]])),
            "forget all" => self.start.core.tell(&json!(["forget", ""])),
            "pin" | "unpin" => self.start.core.tell(&json!(["pin", v["id"], what == "pin"])),
            "hide" | "unhide" => self.start.core.tell(&json!(["hide", v["id"], what == "hide"])),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use resvg::tiny_skia::Pixmap;
    fn drawn(st: &mut Start) -> Option<()> {
        let (mut f, mut t) = (Fonts::new("sans")?, crate::theme::Theme::load());
        let mut c = Canvas { p: Pixmap::new(SIZE.0 as u32, SIZE.1 as u32)?, s: 1.0, fonts: &mut f, theme: &mut t };
        st.draw(&mut c, [255, 122, 26, 255]);
        Some(())
    }
    #[test]
    fn what_is_where() {
        let app = |n: usize| json!({"kind": "app", "id": format!("a{n}"), "name": format!("App {n}"), "icon": "x", "group": "Tools"});
        let mut st = Start::new();
        st.state = json!({"apps": (0..60).map(app).collect::<Vec<_>>(), "pins": (0..20).map(app).collect::<Vec<_>>(), "recent": [], "user": {"name": "K", "face": ""}});
        if drawn(&mut st).is_none() { return }
        // three rows of six are seen, the fourth after scrolling
        assert_eq!(st.zones.iter().filter(|z| matches!(z.act, Act::Pin(..))).count(), 18);
        assert!(st.most > 0.0);
        st.at = Some(19);
        drawn(&mut st);
        assert!(st.scroll > 0.0 && st.zones.iter().any(|z| matches!(z.act, Act::Pin(19, _))));
        st.turn("all");
        drawn(&mut st);
        assert!(st.zones.iter().any(|z| z.act == Act::Group("Tools")) && !st.zones.iter().any(|z| z.act == Act::Group("Games")));
        // nothing that is clicked lies outside, and the pins' places fit to the mouse
        assert!(st.zones.iter().all(|z| z.r.0 >= 0.0 && z.r.0 + z.r.2 <= SIZE.0 && z.r.3 > 0.0), "{:?}", st.zones.iter().map(|z| z.r).collect::<Vec<_>>());
        (st.scroll, st.page) = (0.0, "");
        let r = pin_at(8, U * 6.3);
        assert_eq!(st.target((r.0 + 5.0, r.1 + 5.0)), 8);
    }
}
