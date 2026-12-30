//! The window: tabs, the screens side by side in them, finding and the settings.

use crate::prefs::{self, Caret, FONTS, Prefs, SCHEMES};
use crate::session::{Session, Start, config};
use crate::view::{Act, BOLD, color_at, safe, to_rgb};
use alacritty_terminal::event::Event;
use alacritty_terminal::grid::Scroll;
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::grid::Dimensions;
use eframe::egui::{self, Align2, Color32, FontFamily, FontId, Key, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use std::collections::HashMap;
use std::sync::Arc;

const BAR: Color32 = Color32::from_rgb(0x0C, 0x0C, 0x0E);
const LINE: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x2F);
const HOVER: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x20);
const ACCENT: Color32 = Color32::from_rgb(0xE0, 0x6C, 0x4C);
const TEXT: Color32 = Color32::from_rgb(0xE8, 0xE8, 0xE8);
const DIM: Color32 = Color32::from_rgb(0x94, 0x94, 0x9C);
const TABS: f32 = 34.0;

/// How the screens share a tab
enum Node { One(u64), Two { beside: bool, part: f32, a: Box<Node>, b: Box<Node> } }
impl Node {
    fn all(&self, out: &mut Vec<u64>) { match self { Node::One(i) => out.push(*i), Node::Two { a, b, .. } => { a.all(out); b.all(out) } } }
    fn split(&mut self, at: u64, new: u64, beside: bool) {
        match self {
            Node::One(i) if *i == at => *self = Node::Two { beside, part: 0.5, a: Box::new(Node::One(at)), b: Box::new(Node::One(new)) },
            Node::One(_) => {}
            Node::Two { a, b, .. } => { a.split(at, new, beside); b.split(at, new, beside) }
        }
    }
    /// without `gone`; None when nothing is left
    fn without(self, gone: u64) -> Option<Node> {
        match self {
            Node::One(i) => (i != gone).then_some(Node::One(i)),
            Node::Two { beside, part, a, b } => match (a.without(gone), b.without(gone)) {
                (Some(a), Some(b)) => Some(Node::Two { beside, part, a: Box::new(a), b: Box::new(b) }),
                (a, b) => a.or(b),
            },
        }
    }
    fn places(&mut self, ui: &Ui, r: Rect, path: u64, out: &mut Vec<(u64, Rect)>) {
        match self {
            Node::One(i) => out.push((*i, r)),
            Node::Two { beside, part, a, b } => {
                let side = *beside;
                let whole = if side { r.width() } else { r.height() };
                let cut = (whole * *part).round();
                let (ra, rb, grab) = if side { let x = r.left() + cut; (Rect::from_min_max(r.min, pos2(x - 1.0, r.bottom())), Rect::from_min_max(pos2(x + 1.0, r.top()), r.max), Rect::from_x_y_ranges(x - 4.0..=x + 4.0, r.y_range())) }
                    else { let y = r.top() + cut; (Rect::from_min_max(r.min, pos2(r.right(), y - 1.0)), Rect::from_min_max(pos2(r.left(), y + 1.0), r.max), Rect::from_x_y_ranges(r.x_range(), y - 4.0..=y + 4.0)) };
                a.places(ui, ra, path * 2, out);
                b.places(ui, rb, path * 2 + 1, out);
                let g = ui.interact(grab, ui.scope_id().with(("split", path)), Sense::click_and_drag());
                if g.hovered() || g.dragged() { ui.ctx().set_cursor_icon(if side { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical }); }
                if g.double_clicked() { *part = 0.5; }
                else if let Some(m) = g.interact_pointer_pos().filter(|_| g.dragged()) { *part = (if side { m.x - r.left() } else { m.y - r.top() } / whole.max(1.0)).clamp(0.08, 0.92); }
            }
        }
    }
}

struct Tab { root: Option<Node>, active: u64 }

#[derive(Clone, Copy, PartialEq)]
enum Closing { Screen(u64), Tab(u64), Window }

pub struct App {
    all: HashMap<u64, Session>,
    tabs: Vec<Tab>,
    now: usize,
    next: u64,
    prefs: Prefs,
    saved: Prefs,
    settings: bool,
    ask: Option<(Closing, String)>,
    sure: bool,
    error: Option<String>,
    size_now: f32,
    title: String,
    full: bool,
    fonts: Vec<&'static str>,
    updates: crate::update::Updates,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, start: Start) -> Result<App, Box<dyn std::error::Error + Send + Sync>> {
        let ctx = &cc.egui_ctx;
        let prefs = Prefs::load();
        fonts(ctx, &prefs.font);
        ctx.set_theme(egui::Theme::Dark);
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        ctx.all_styles_mut(|s| {
            let v = &mut s.visuals;
            v.panel_fill = Color32::BLACK;
            v.window_fill = BAR;
            v.extreme_bg_color = Color32::from_rgb(0x17, 0x17, 0x1A);
            v.override_text_color = Some(TEXT);
            v.selection.bg_fill = Color32::from_rgb(0x5A, 0x34, 0x28);
            v.selection.stroke = Stroke::new(1.0, ACCENT);
            s.spacing.button_padding = vec2(10.0, 5.0);
        });
        let mut names: Vec<&str> = FONTS.iter().filter(|f| prefs::font_file(f.1).is_some()).map(|f| f.0).collect();
        names.push("Hack");
        let mut a = App { all: HashMap::new(), tabs: vec![], now: 0, next: 1, size_now: prefs.size, saved: prefs.clone(), prefs, settings: false, ask: None, sure: false, error: None, title: String::new(), full: false, fonts: names, updates: crate::update::Updates::new(&prefs::dir()) };
        let id = a.start(start, ctx)?;
        a.tabs.push(Tab { root: Some(Node::One(id)), active: id });
        Ok(a)
    }

    fn start(&mut self, s: Start, ctx: &egui::Context) -> std::io::Result<u64> {
        let id = self.next;
        let s = Session::new(id, s, self.prefs.lines, ctx)?;
        self.next += 1;
        self.all.insert(id, s);
        Ok(id)
    }
    fn dir(&self) -> Option<std::path::PathBuf> { self.all.get(&self.tabs.get(self.now)?.active)?.dir() }

    fn open(&mut self, ctx: &egui::Context, split: Option<bool>) {
        let s = Start { dir: self.dir(), ..Start::default() };
        match self.start(s, ctx) {
            Ok(id) => match split {
                Some(beside) if !self.tabs.is_empty() => {
                    let t = &mut self.tabs[self.now];
                    if let Some(r) = &mut t.root { r.split(t.active, id, beside); }
                    t.active = id;
                }
                _ => { let at = (self.now + 1).min(self.tabs.len()); self.tabs.insert(at, Tab { root: Some(Node::One(id)), active: id }); self.now = at; }
            },
            Err(e) => self.error = Some(format!("The shell couldn't start: {e}")),
        }
    }

    fn drop_screen(&mut self, id: u64) {
        self.all.remove(&id);
        for t in &mut self.tabs {
            t.root = t.root.take().and_then(|r| r.without(id));
            if t.active == id { let mut v = vec![]; if let Some(r) = &t.root { r.all(&mut v); } t.active = v.first().copied().unwrap_or(0); }
        }
        let before = self.tabs[..self.now.min(self.tabs.len())].iter().filter(|t| t.root.is_none()).count();
        self.tabs.retain(|t| t.root.is_some());
        self.now = (self.now - before.min(self.now)).min(self.tabs.len().saturating_sub(1));
    }
    fn screens(&self, tab: usize) -> Vec<u64> { let mut v = vec![]; if let Some(r) = self.tabs.get(tab).and_then(|t| t.root.as_ref()) { r.all(&mut v); } v }

    /// asks first when a program is still running in it
    fn close(&mut self, what: Closing, ctx: &egui::Context) {
        let ids: Vec<u64> = match what { Closing::Screen(i) => vec![i], Closing::Tab(i) => (0..self.tabs.len()).map(|t| self.screens(t)).find(|v| v.contains(&i)).unwrap_or_default(), Closing::Window => self.all.keys().copied().collect() };
        let busy: Vec<String> = ids.iter().filter_map(|i| self.all.get(i)?.running()).map(|r| r.1).collect();
        if self.prefs.ask_close && !self.sure && !busy.is_empty() { self.ask = Some((what, busy.join(", "))); return; }
        if what == Closing::Window { self.sure = true; ctx.send_viewport_cmd(egui::ViewportCommand::Close); return; }
        for i in ids { self.drop_screen(i); }
        self.sure = false;
    }

    fn events(&mut self, ctx: &egui::Context, time: f64) {
        let scheme = &SCHEMES[self.prefs.scheme];
        let mut gone = vec![];
        for s in self.all.values_mut() {
            while let Ok(e) = s.events.try_recv() {
                match e {
                    Event::Title(t) => s.title = Some(t.chars().filter(|c| !c.is_control()).take(200).collect()),
                    Event::ResetTitle => s.title = None,
                    Event::ClipboardStore(_, t) => ctx.copy_text(t),
                    Event::ColorRequest(i, f) => { let own = s.term.lock().colors()[i]; s.write(f(own.unwrap_or_else(|| to_rgb(color_at(i, scheme)))).into_bytes()); }
                    Event::Bell => { s.bell = Some(time); if !ctx.input(|i| i.viewport().focused.unwrap_or(true)) { ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational)); } }
                    Event::ChildExit(c) => {
                        s.ended = Some(c.code());
                        // a program that isn't there should be readable, a shell left with "exit" is done
                        if !s.hold && !matches!(c.code(), Some(126 | 127)) { gone.push(s.id); }
                    }
                    _ => {}
                }
            }
        }
        for i in gone { self.drop_screen(i); }
        if self.all.is_empty() && !self.sure { self.sure = true; ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
    }

    fn act(&mut self, id: u64, a: Act, ctx: &egui::Context) {
        match a {
            Act::Copy(t) => ctx.copy_text(t),
            Act::Paste => paste(ctx),
            Act::Open(u) => if safe(&u) { open(&u) },
            Act::Menu(m) => {
                let Some(s) = self.all.get_mut(&id) else { return };
                match m {
                    "Copy" => if let Some(t) = s.term.lock().selection_to_string() { ctx.copy_text(t) },
                    "Paste" => paste(ctx),
                    "Select all" => {
                        let mut t = s.term.lock();
                        let (top, end) = (Point::new(t.topmost_line(), Column(0)), Point::new(Line(t.screen_lines() as i32 - 1), t.last_column()));
                        let mut n = Selection::new(SelectionType::Simple, top, Side::Left);
                        n.update(end, Side::Right);
                        t.selection = Some(n);
                    }
                    "Find" => { s.view.find.get_or_insert_default().focus = true; }
                    "Clear" => { let mut t = s.term.lock(); t.grid_mut().clear_history(); t.scroll_display(Scroll::Bottom); drop(t); if s.running().is_none() { s.write(&b"\x0c"[..]); } }
                    "Open this folder" => if let Some(d) = s.dir() { open(&d.to_string_lossy()) },
                    "Split right" => self.open(ctx, Some(true)),
                    "Split down" => self.open(ctx, Some(false)),
                    "Close" => self.close(Closing::Screen(id), ctx),
                    _ => {}
                }
            }
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context, places: &[(u64, Rect)]) {
        let id = self.tabs.get(self.now).map_or(0, |t| t.active);
        let keys: Vec<(Key, egui::Modifiers)> = ctx.input(|i| i.events.iter().filter_map(|e| match e { egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)), _ => None }).collect());
        for (k, m) in keys {
            let menu = |s: &mut App, n| s.act(id, Act::Menu(n), ctx);
            match k {
                Key::F11 if !m.any() => { self.full = !self.full; ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.full)); }
                Key::Tab if m.ctrl => { let n = self.tabs.len().max(1); self.now = (self.now + if m.shift { n - 1 } else { 1 }) % n; }
                Key::Plus | Key::Equals if m.ctrl => self.size_now = (self.size_now + 1.0).min(48.0),
                Key::Minus if m.ctrl && !m.shift => self.size_now = (self.size_now - 1.0).max(6.0),
                Key::Num0 if m.ctrl && !m.shift => self.size_now = self.prefs.size,
                Key::Comma if m.ctrl => self.settings = !self.settings,
                Key::PageUp | Key::PageDown if m.ctrl && !m.shift && self.tabs.len() > 1 => {}
                n if m.alt && !m.ctrl && (Key::Num1..=Key::Num9).contains(&n) => { let i = n as usize - Key::Num1 as usize; if self.tabs.len() > 1 && i < self.tabs.len() { self.now = i; } }
                _ if !(m.ctrl && m.shift) => {}
                Key::T => self.open(ctx, None),
                Key::N => { if let Ok(e) = std::env::current_exe() { let mut c = std::process::Command::new(e); if let Some(d) = self.dir() { c.arg("--workdir").arg(d); } let _ = c.spawn(); } }
                Key::W => menu(self, "Close"),
                Key::D => menu(self, "Split right"),
                Key::E => menu(self, "Split down"),
                Key::F => menu(self, "Find"),
                Key::K => menu(self, "Clear"),
                Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown => {
                    // the nearest screen on that side
                    let Some(own) = places.iter().find(|p| p.0 == id).map(|p| p.1) else { continue };
                    let far = |r: &Rect| match k { Key::ArrowLeft => own.left() - r.right(), Key::ArrowRight => r.left() - own.right(), Key::ArrowUp => own.top() - r.bottom(), _ => r.top() - own.bottom() };
                    let across = |r: &Rect| if matches!(k, Key::ArrowLeft | Key::ArrowRight) { (r.center().y - own.center().y).abs() } else { (r.center().x - own.center().x).abs() };
                    if let Some(p) = places.iter().filter(|p| far(&p.1) > -1.0 && p.0 != id).min_by(|a, b| (far(&a.1) + across(&a.1)).total_cmp(&(far(&b.1) + across(&b.1)))) { self.tabs[self.now].active = p.0; }
                }
                _ => {}
            }
        }
        // Ctrl and the wheel
        let z = ctx.input(|i| if i.modifiers.command { i.raw.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y.signum() } else { 0.0 }).sum::<f32>() } else { 0.0 });
        if z != 0.0 { self.size_now = (self.size_now + z).clamp(6.0, 48.0); }
    }

    fn bar(&mut self, ui: &mut Ui, r: Rect, time: f64) {
        ui.painter().rect_filled(r, 0.0, BAR);
        let ctx = ui.ctx().clone();
        let room = r.width() - 84.0;
        let w = (room / self.tabs.len().max(1) as f32).clamp(48.0, 210.0);
        let mut go = None;
        let mut close = None;
        let mut swap = None;
        for i in 0..self.tabs.len() {
            let b = Rect::from_min_size(pos2(r.left() + i as f32 * w, r.top()), vec2(w, r.height()));
            if b.right() > r.right() - 74.0 && i != self.now && i as f32 * w > room { continue; }
            let resp = ui.interact(b, ui.scope_id().with(("tab", self.tabs[i].active)), Sense::click_and_drag());
            let on = i == self.now;
            let name = self.all.get(&self.tabs[i].active).map(|s| s.name()).unwrap_or_default();
            let rang = self.screens(i).iter().filter_map(|s| self.all.get(s)?.bell).fold(f64::MIN, f64::max);
            if on { ui.painter().rect_filled(b, 0.0, Color32::BLACK); ui.painter().rect_filled(Rect::from_min_size(b.min, vec2(w, 2.0)), 0.0, ACCENT); }
            else if resp.hovered() { ui.painter().rect_filled(b, 0.0, HOVER); }
            ui.painter().line_segment([b.right_top() + vec2(0.0, 8.0), b.right_bottom() - vec2(0.0, 8.0)], Stroke::new(1.0, LINE));
            let x = Rect::from_center_size(pos2(b.right() - 17.0, b.center().y), vec2(20.0, 20.0));
            let xr = ui.interact(x, ui.scope_id().with(("close", self.tabs[i].active)), Sense::click());
            let p = ui.painter().with_clip_rect(Rect::from_min_max(b.min, pos2(if w > 80.0 { x.left() - 2.0 } else { b.right() }, b.bottom())));
            if !on && rang > f64::MIN && time - rang < 1e9 { p.circle_filled(pos2(b.left() + 8.0, b.center().y), 3.0, ACCENT); }
            p.text(pos2(b.left() + 15.0, b.center().y), Align2::LEFT_CENTER, &name, FontId::proportional(13.0), if on { TEXT } else { DIM });
            if w > 80.0 && (on || resp.hovered() || xr.hovered()) {
                if xr.hovered() { ui.painter().rect_filled(x, 4.0, LINE); }
                let c = x.center();
                for d in [vec2(3.5, 3.5), vec2(3.5, -3.5)] { ui.painter().line_segment([c - d, c + d], Stroke::new(1.3, if xr.hovered() { TEXT } else { DIM })); }
            }
            if on { for s in self.screens(i) { if let Some(s) = self.all.get_mut(&s) { s.bell = None; } } }
            if resp.clicked() { go = Some(i); }
            if xr.clicked() || resp.middle_clicked() { close = Some(self.tabs[i].active); }
            if resp.dragged() && let Some(m) = resp.interact_pointer_pos() { let to = (((m.x - r.left()) / w).max(0.0) as usize).min(self.tabs.len() - 1); if to != i { swap = Some((i, to)); } }
            let _ = resp.on_hover_text(name);
        }
        let end = (r.left() + self.tabs.len() as f32 * w).min(r.right() - 74.0);
        let button = |x: f32, name: &str, hint: &str| {
            let b = Rect::from_min_size(pos2(x, r.top() + 3.0), vec2(32.0, r.height() - 6.0));
            let resp = ui.interact(b, ui.scope_id().with(name), Sense::click());
            if resp.hovered() { ui.painter().rect_filled(b, 5.0, HOVER); }
            let (c, s) = (b.center(), Stroke::new(1.4, if resp.hovered() { TEXT } else { DIM }));
            if name == "new" { ui.painter().line_segment([c - vec2(5.5, 0.0), c + vec2(5.5, 0.0)], s); ui.painter().line_segment([c - vec2(0.0, 5.5), c + vec2(0.0, 5.5)], s); }
            else { for (y, k) in [(-4.5, 3.0), (0.5, -2.5), (5.5, 1.0)] { ui.painter().line_segment([c + vec2(-7.0, y), c + vec2(7.0, y)], s); ui.painter().circle(c + vec2(k, y), 2.2, BAR, s); } }
            resp.on_hover_text(hint).clicked()
        };
        if button(end + 3.0, "new", "New tab (Ctrl+Shift+T)") { self.open(&ctx, None); }
        if button(r.right() - 36.0, "settings", "Settings (Ctrl+,)") { self.settings = !self.settings; }
        if let Some(i) = go { self.now = i.min(self.tabs.len() - 1); }
        if let Some((a, b)) = swap { self.tabs.swap(a, b); if self.now == a { self.now = b } else if self.now == b { self.now = a } }
        if let Some(i) = close { self.close(Closing::Tab(i), &ctx); }
    }

    fn find_bar(&mut self, ui: &mut Ui, id: u64, r: Rect) {
        let Some(s) = self.all.get_mut(&id) else { return };
        if s.view.find.is_none() { return; }
        let b = Rect::from_min_size(pos2((r.right() - 372.0).max(r.left()), r.top() + 6.0), vec2(360.0f32.min(r.width()), 38.0));
        ui.painter().rect_filled(b, 8.0, Color32::from_rgb(0x1A, 0x1A, 0x1E));
        ui.painter().rect_stroke(b, 8.0, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(b.shrink2(vec2(8.0, 5.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let (mut again, mut go, mut close) = (false, None, false);
        if let Some(f) = &mut s.view.find {
            let color = if f.missing { ACCENT } else { TEXT };
            let e = child.add(egui::TextEdit::singleline(&mut f.text).desired_width(178.0).hint_text("Find").text_color(color));
            if f.focus { e.request_focus(); f.focus = false; }
            again = e.changed();
            if e.lost_focus() && child.input(|i| i.key_pressed(Key::Enter)) { go = Some(!child.input(|i| i.modifiers.shift)); f.focus = true; }
            if child.input(|i| i.key_pressed(Key::Escape)) { close = true; }
            if child.selectable_label(f.regex, ".*").on_hover_text("Regular expression").clicked() { f.regex = !f.regex; again = true; }
            if arrow(&mut child, true).on_hover_text("Further up (Enter)").clicked() { go = Some(true); }
            if arrow(&mut child, false).on_hover_text("Further down (Shift+Enter)").clicked() { go = Some(false); }
            if child.small_button("×").clicked() { close = true; }
        }
        if again { s.search(true, true); } else if let Some(up) = go { s.search(up, false); }
        if close { s.view.find = None; }
    }

    fn settings_page(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut p = self.prefs.clone();
        egui::Window::new("Settings").open(&mut open).collapsible(false).resizable(false).default_width(420.0).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            egui::ScrollArea::vertical().max_height((ctx.content_rect().height() - 120.0).max(120.0)).show(ui, |ui| {
                egui::Grid::new("prefs").num_columns(2).spacing(vec2(26.0, 12.0)).show(ui, |ui| {
                    ui.label("Colors");
                    egui::ComboBox::from_id_salt("scheme").width(190.0).selected_text(SCHEMES[p.scheme].name).show_ui(ui, |ui| for (i, s) in SCHEMES.iter().enumerate() { ui.selectable_value(&mut p.scheme, i, s.name); });
                    ui.end_row();
                    ui.label("Font");
                    egui::ComboBox::from_id_salt("font").width(190.0).selected_text(self.fonts.iter().find(|f| **f == p.font).copied().unwrap_or(self.fonts[0])).show_ui(ui, |ui| for f in &self.fonts { ui.selectable_value(&mut p.font, f.to_string(), *f); });
                    ui.end_row();
                    ui.label("Text size");
                    ui.add(egui::Slider::new(&mut p.size, 8.0..=32.0).step_by(1.0));
                    ui.end_row();
                    ui.label("Cursor");
                    ui.horizontal(|ui| { for (c, n) in [(Caret::Block, "Block"), (Caret::Beam, "Line"), (Caret::Line, "Underline")] { ui.selectable_value(&mut p.caret, c, n); } });
                    ui.end_row();
                    ui.label("");
                    ui.checkbox(&mut p.blink, "The cursor blinks");
                    ui.end_row();
                    ui.label("Lines to scroll back");
                    ui.add(egui::DragValue::new(&mut p.lines).range(0..=1_000_000).speed(100));
                    ui.end_row();
                });
                ui.add_space(6.0);
                ui.checkbox(&mut p.easy_copy, "Ctrl+C copies marked text, Ctrl+V pastes").on_hover_text("With nothing marked, Ctrl+C stops the program as always. Off: only Ctrl+Shift+C and Ctrl+Shift+V.");
                ui.checkbox(&mut p.copy_marked, "Copy text as soon as it is marked");
                ui.checkbox(&mut p.ask_close, "Ask before closing while a program is running");
                ui.add_space(8.0);
                ui.separator();
                self.updates.page(ui);
            });
        });
        if p.font != self.prefs.font { fonts(ctx, &p.font); }
        if p.size != self.prefs.size { self.size_now = p.size; }
        if p.lines != self.prefs.lines { for s in self.all.values() { s.term.lock().set_options(config(p.lines)); } }
        self.prefs = p;
        if !open || ctx.input(|i| i.key_pressed(Key::Escape)) { self.settings = false; }
        if self.prefs != self.saved && !ctx.input(|i| i.pointer.any_down()) { self.prefs.save(); self.saved = self.prefs.clone(); }
    }

    fn question(&mut self, ctx: &egui::Context) {
        let Some((what, names)) = self.ask.clone() else { return };
        let mut done = None;
        egui::Modal::new(egui::Id::unique("ask")).show(ctx, |ui| {
            ui.set_width(330.0);
            ui.label(RichText::new("Close it?").size(17.0));
            ui.add_space(4.0);
            ui.label(format!("Still running: {names}. Closing ends it."));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new("Close").color(Color32::BLACK)).fill(ACCENT)).clicked() || ui.input(|i| i.key_pressed(Key::Enter)) { done = Some(true); }
                if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) { done = Some(false); }
            });
        });
        if let Some(yes) = done { self.ask = None; if yes { self.sure = true; self.close(what, ctx); } }
    }
}

/// drawn: not every font has arrows
fn arrow(ui: &mut Ui, up: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(24.0, 22.0), Sense::click());
    if resp.hovered() { ui.painter().rect_filled(r, 5.0, LINE); }
    let (c, h) = (r.center(), if up { -3.0 } else { 3.0 });
    ui.painter().add(egui::Shape::line(vec![c + vec2(-5.0, -h * 0.7), c + vec2(0.0, h), c + vec2(5.0, -h * 0.7)], Stroke::new(1.6, TEXT)));
    resp
}

fn paste(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("paste"), true));
    ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
}
/// with the system's own program for it
fn open(what: &str) {
    let mut c = std::process::Command::new(if cfg!(windows) { "explorer.exe" } else { "xdg-open" });
    c.arg(what).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(target_os = "linux")]
    floppa_window::start(c);
    #[cfg(not(target_os = "linux"))]
    let _ = c.spawn();
}

fn fonts(ctx: &egui::Context, name: &str) {
    let mut d = egui::FontDefinitions::default();
    let put = |d: &mut egui::FontDefinitions, key: &str, file: std::path::PathBuf| floppa_window::font(&file).map(|f| d.font_data.insert(key.into(), Arc::new(f))).is_some();
    let ui = if cfg!(windows) { "segoeui.ttf" } else { "noto/NotoSans-Regular.ttf" };
    if let Some(f) = prefs::font_file(ui).or_else(|| prefs::font_file("truetype/noto/NotoSans-Regular.ttf")) && put(&mut d, "ui", f) { d.families.entry(FontFamily::Proportional).or_default().insert(0, "ui".into()); }
    let found = |f: &&(&str, &str, &str)| prefs::font_file(f.1).is_some();
    let chosen = if name == "Hack" { None } else { FONTS.iter().filter(found).find(|f| f.0 == name).or_else(|| FONTS.iter().find(found)) };
    let mut mono = d.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    let mut bold = mono.clone();
    if let Some(f) = chosen {
        if let Some(file) = prefs::font_file(f.1) && put(&mut d, "mono", file) { mono.insert(0, "mono".into()); bold.insert(0, "mono".into()); }
        if let Some(file) = prefs::font_file(f.2) && put(&mut d, "mono-bold", file) { bold.insert(0, "mono-bold".into()); }
    }
    // signs and other scripts
    for (i, f) in ["noto/NotoSansSymbols2-Regular.ttf", "noto/NotoSansSymbols-Regular.ttf", "truetype/noto/NotoSansSymbols2-Regular.ttf", "noto-cjk/NotoSansCJK-Regular.ttc", "opentype/noto/NotoSansCJK-Regular.ttc", "TTF/DejaVuSans.ttf", "truetype/dejavu/DejaVuSans.ttf", "seguisym.ttf", "msyh.ttc"].iter().enumerate() {
        let key = format!("more{i}");
        if let Some(file) = prefs::font_file(f) && put(&mut d, &key, file) { mono.push(key.clone()); bold.push(key); }
    }
    d.families.insert(FontFamily::Monospace, mono);
    d.families.insert(FontFamily::Name(BOLD.into()), bold);
    ctx.set_fonts(d);
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let time = ctx.input(|i| i.time);
        self.events(ctx, time);
        if ctx.input(|i| i.viewport().close_requested()) && !self.sure {
            self.close(Closing::Window, ctx);
            if self.ask.is_some() { ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose); }
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let all = ctx.content_rect();
        ui.painter().rect_filled(all, 0.0, Color32::BLACK);
        if self.tabs.is_empty() { return; }
        let time = ctx.input(|i| i.time);
        let top = if self.full && self.tabs.len() == 1 { 0.0 } else { TABS };
        if top > 0.0 { self.bar(ui, Rect::from_min_size(all.min, vec2(all.width(), top)), time); }
        if self.tabs.is_empty() { return; }
        self.now = self.now.min(self.tabs.len() - 1);
        let mut places = vec![];
        let r = Rect::from_min_max(pos2(all.left(), all.top() + top), all.max);
        let t = &mut self.tabs[self.now];
        if let Some(n) = &mut t.root { n.places(ui, r, 1, &mut places); }
        let busy = self.settings || self.ask.is_some() || self.updates.asking();
        if !busy { self.shortcuts(&ctx, &places); }
        if places.len() > 1 { ui.painter().rect_filled(r, 0.0, LINE); }
        let mut p = self.prefs.clone();
        p.size = self.size_now;
        let active = self.tabs.get(self.now).map_or(0, |t| t.active);
        let pressed = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten()).filter(|_| !busy);
        let mut acts = vec![];
        let tabs = self.tabs.len();
        for (id, place) in &places {
            let finding = self.all.get(&active).is_some_and(|s| s.view.find.is_some());
            let Some(s) = self.all.get_mut(id) else { continue };
            s.view.tabs = tabs;
            for a in s.show(ui, *place, &p, *id == active, !busy && !finding, time) { acts.push((*id, a)); }
            if pressed.is_some_and(|m| place.contains(m)) && let Some(t) = self.tabs.get_mut(self.now) { t.active = *id; }
            if places.len() > 1 && *id == active { ui.painter().rect_stroke(*place, 0.0, Stroke::new(1.0, ACCENT.gamma_multiply(0.7)), egui::StrokeKind::Inside); }
        }
        if let Some(place) = places.iter().find(|p| p.0 == active) { self.find_bar(ui, active, place.1); }
        for (id, a) in acts { self.act(id, a, &ctx); }
        if self.settings { self.settings_page(&ctx); }
        self.question(&ctx);
        self.updates.tick(&ctx);
        if let Some(e) = self.error.clone() { egui::Modal::new(egui::Id::unique("error")).show(&ctx, |ui| { ui.label(e); if ui.button("OK").clicked() { self.error = None; } }); }
        let title = self.all.get(&active).map(|s| s.name()).unwrap_or_else(|| crate::NAME.into());
        if title != self.title { ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone())); self.title = title; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn splitting() {
        let ids = |n: &Node| { let mut v = vec![]; n.all(&mut v); v };
        let mut n = Node::One(1);
        n.split(1, 2, true);
        n.split(2, 3, false);
        assert_eq!(ids(&n), [1, 2, 3]);
        let n = n.without(2).unwrap();
        assert_eq!(ids(&n), [1, 3]);
        assert!(n.without(1).unwrap().without(3).is_none());
    }
}
