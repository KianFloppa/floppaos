//! Draws one screen and takes its keys and mouse.

use crate::prefs::{Caret, Prefs, SCHEMES, Scheme};
use crate::session::{Session, Size};
use crate::input;
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Direction, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::search::{Match, RegexSearch};
use alacritty_terminal::term::{TermMode, point_to_viewport, viewport_to_point};
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Rgb};
use eframe::egui::{self, Color32, FontFamily, FontId, Key, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use eframe::egui::text::{LayoutJob, TextFormat};

const PAD: f32 = 6.0;
pub const BOLD: &str = "bold";

#[derive(Default)]
pub struct View {
    pub cell: egui::Vec2,
    wheel: f32,
    /// the last place and button told to the program
    told: Option<(usize, usize)>,
    down: Option<u8>,
    marking: bool,
    link: Option<(Match, String)>,
    pub find: Option<Find>,
    /// with more than one, Alt+1 to 9 chooses a tab and is not for the program
    pub tabs: usize,
}

pub struct Find { pub text: String, pub regex: bool, search: Option<RegexSearch>, at: Option<Match>, pub focus: bool, pub missing: bool }
impl Default for Find { fn default() -> Find { Find { text: String::new(), regex: false, search: None, at: None, focus: true, missing: false } } }

pub fn rgb(c: u32) -> Color32 { Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8) }

/// Number `i` of the 256 colors; from 256 on the names that alacritty_terminal gives text, back and caret
pub fn color_at(i: usize, s: &Scheme) -> Color32 {
    match i {
        0..=15 => rgb(s.sixteen[i]),
        16..=231 => { let i = i - 16; let v = |n: usize| if n == 0 { 0 } else { 55 + 40 * n as u8 }; Color32::from_rgb(v(i / 36), v(i / 6 % 6), v(i % 6)) }
        232..=255 => Color32::from_gray(8 + 10 * (i - 232) as u8),
        257 | 268 => rgb(s.back),
        258 => rgb(s.caret),
        259..=266 => dim(rgb(s.sixteen[i - 259])),
        _ => rgb(s.text),
    }
}
fn dim(c: Color32) -> Color32 { let f = |v: u8| (v as u16 * 2 / 3) as u8; Color32::from_rgb(f(c.r()), f(c.g()), f(c.b())) }
pub fn to_rgb(c: Color32) -> Rgb { Rgb { r: c.r(), g: c.g(), b: c.b() } }

struct Shown { row: usize, col: usize, c: char, more: Option<Box<str>>, fg: Color32, bg: Color32, flags: Flags }

pub enum Act { Copy(String), Paste, Open(String), Menu(&'static str) }

impl Session {
    /// `active`: has the keyboard. Returns what the window has to do
    pub fn show(&mut self, ui: &mut Ui, r: Rect, p: &Prefs, active: bool, keys: bool, time: f64) -> Vec<Act> {
        let mut acts = Vec::new();
        let s = &SCHEMES[p.scheme];
        let (font, bold) = (FontId::monospace(p.size), FontId::new(p.size, FontFamily::Name(BOLD.into())));
        // whole pixels, so that lines and boxes join without gaps
        let ppp = ui.ctx().pixels_per_point();
        let (own, own_bold, high) = ui.ctx().fonts_mut(|f| (f.glyph_width(&font, 'M'), f.glyph_width(&bold, 'M'), f.row_height(&font)));
        let cell = vec2((own * ppp).round().max(1.0) / ppp, (high * ppp).round().max(1.0) / ppp);
        self.view.cell = cell;
        let inner = r.shrink(PAD);
        let size = Size { cols: ((inner.width() - 6.0) / cell.x).floor().max(2.0) as usize, rows: (inner.height() / cell.y).floor().max(1.0) as usize, cell: ((cell.x * ppp) as u16, (cell.y * ppp) as u16) };
        self.resize(size);
        let origin = pos2((inner.left() * ppp).round() / ppp, (inner.top() * ppp).round() / ppp);

        let id = ui.scope_id().with(("screen", self.id));
        let resp = ui.interact(r, id, Sense::click_and_drag());
        if active && keys {
            ui.memory_mut(|m| { m.request_focus(id); m.set_focus_lock_filter(id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true }); });
        }

        // copied out in one go: the program in it waits meanwhile
        let mut cells: Vec<Shown> = Vec::with_capacity(size.cols * size.rows / 2);
        let term = self.term.lock();
        let (mode, offset, history) = (*term.mode(), term.grid().display_offset(), term.history_size());
        let content = term.renderable_content();
        let pick = |c: Color| match c { Color::Named(n) => content.colors[n].map_or_else(|| color_at(n as usize, s), |c| Color32::from_rgb(c.r, c.g, c.b)), Color::Indexed(i) => content.colors[i as usize].map_or_else(|| color_at(i as usize, s), |c| Color32::from_rgb(c.r, c.g, c.b)), Color::Spec(c) => Color32::from_rgb(c.r, c.g, c.b) };
        let back = pick(Color::Named(NamedColor::Background));
        let marked = content.selection;
        let caret = content.cursor;
        let mark = if s.back > 0x800000 { Color32::from_rgb(0xF3, 0xC9, 0xB8) } else { Color32::from_rgb(0x5A, 0x34, 0x28) };
        let caret_color = pick(Color::Named(NamedColor::Cursor));
        for i in content.display_iter {
            let Some(at) = point_to_viewport(offset, i.point) else { continue };
            if at.line >= size.rows || at.column.0 >= size.cols { continue; }
            let c = i.cell;
            let f = c.flags;
            if f.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) { continue; }
            // bold makes the eight dark colors bright, as in most terminals
            let front = match c.fg { Color::Named(n) if f.contains(Flags::BOLD) && !f.contains(Flags::DIM) && (n as usize) < 8 => Color::Named(n.to_bright()), c => c };
            let (mut fg, mut bg) = (pick(front), pick(c.bg));
            if f.contains(Flags::DIM) { fg = dim(fg); }
            if f.contains(Flags::INVERSE) { std::mem::swap(&mut fg, &mut bg); }
            if marked.is_some_and(|m| m.contains(i.point)) { bg = mark; if s.back <= 0x800000 && fg == back { fg = rgb(s.text); } }
            if f.contains(Flags::HIDDEN) { fg = bg; }
            let blank = c.c == ' ' || c.c == '\t' || c.c == '\0';
            if blank && bg == back && !f.intersects(Flags::ALL_UNDERLINES | Flags::STRIKEOUT) { continue; }
            cells.push(Shown { row: at.line, col: at.column.0, c: if blank { ' ' } else { c.c }, more: c.zerowidth().map(|z| z.iter().collect::<String>().into()), fg, bg, flags: f });
        }
        drop(term);

        let painter = ui.painter().with_clip_rect(r);
        painter.rect_filled(r, 0.0, back);
        let place = |row: usize, col: usize| origin + vec2(col as f32 * cell.x, row as f32 * cell.y);
        let wide = |f: Flags| if f.contains(Flags::WIDE_CHAR) { 2 } else { 1 };
        // the backs, joined along the line
        let mut i = 0;
        while i < cells.len() {
            let (a, mut end) = (&cells[i], cells[i].col + wide(cells[i].flags));
            let mut k = i + 1;
            while k < cells.len() && cells[k].row == a.row && cells[k].col == end && cells[k].bg == a.bg { end += wide(cells[k].flags); k += 1; }
            if a.bg != back { painter.rect_filled(Rect::from_min_max(place(a.row, a.col), place(a.row + 1, end)), 0.0, a.bg); }
            i = k;
        }
        self.found(&painter, offset, size, &place);

        // the letters, joined where they look the same; everything unusual alone in its place
        let style = Flags::BOLD | Flags::ITALIC;
        let mut i = 0;
        while i < cells.len() {
            let a = &cells[i];
            let is_bold = a.flags.contains(Flags::BOLD);
            let format = |c: Color32| TextFormat { font_id: if is_bold { bold.clone() } else { font.clone() }, extra_letter_spacing: cell.x - if is_bold { own_bold } else { own }, color: c, italics: a.flags.contains(Flags::ITALIC), ..Default::default() };
            let mut k = i + 1;
            if a.c.is_ascii() && a.more.is_none() {
                let mut t = String::from(a.c);
                while k < cells.len() && cells[k].row == a.row && cells[k].col == a.col + (k - i) && cells[k].fg == a.fg && cells[k].flags & style == a.flags & style && cells[k].c.is_ascii() && cells[k].more.is_none() { t.push(cells[k].c); k += 1; }
                if !t.trim().is_empty() { painter.galley(place(a.row, a.col), painter.layout_job(LayoutJob::single_section(t, format(a.fg))), a.fg); }
            } else if !boxes(&painter, a.c, Rect::from_min_size(place(a.row, a.col), cell), a.fg, ppp) {
                let mut t = String::from(a.c);
                if let Some(m) = &a.more { t += m; }
                let g = painter.layout_job(LayoutJob::single_section(t, TextFormat { extra_letter_spacing: 0.0, ..format(a.fg) }));
                let room = cell.x * wide(a.flags) as f32;
                // a sign from another font may be wider than its place
                if g.size().x > room * 1.15 {
                    let mut f = format(a.fg);
                    f.extra_letter_spacing = 0.0;
                    f.font_id.size *= room / g.size().x;
                    let mut t = String::from(a.c);
                    if let Some(m) = &a.more { t += m; }
                    let g = painter.layout_job(LayoutJob::single_section(t, f));
                    painter.galley(place(a.row, a.col) + vec2(0.0, (cell.y - g.size().y) / 2.0), g, a.fg);
                } else { painter.galley(place(a.row, a.col) + vec2((room - g.size().x) / 2.0, (cell.y - g.size().y) / 2.0), g, a.fg); }
            }
            i = k;
        }
        for a in cells.iter().filter(|a| a.flags.intersects(Flags::ALL_UNDERLINES | Flags::STRIKEOUT)) {
            let (x, end) = (place(a.row, a.col).x, place(a.row, a.col + wide(a.flags)).x);
            let y = place(a.row + 1, 0).y - 1.5;
            let line = |y: f32| painter.line_segment([pos2(x, y), pos2(end, y)], Stroke::new(1.0, a.fg));
            if a.flags.contains(Flags::STRIKEOUT) { line(y - cell.y * 0.42); }
            if a.flags.contains(Flags::UNDERCURL) { let n = 6; painter.add(egui::Shape::line((0..=n).map(|i| pos2(x + (end - x) * i as f32 / n as f32, y - 1.0 + if i % 3 == 1 { -1.2 } else if i % 3 == 2 { 0.8 } else { 0.0 })).collect(), Stroke::new(1.0, a.fg))); }
            else if a.flags.intersects(Flags::ALL_UNDERLINES) { line(y); if a.flags.contains(Flags::DOUBLE_UNDERLINE) { line(y - 2.0); } }
        }

        // the cursor
        let has_focus = active && ui.input(|i| i.viewport().focused.unwrap_or(true));
        if let Some(at) = point_to_viewport(offset, caret.point).filter(|a| a.line < size.rows) && self.ended.is_none() && caret.shape != CursorShape::Hidden {
            let under = cells.iter().find(|c| c.row == at.line && c.col == at.column.0);
            let a = place(at.line, at.column.0);
            let b = Rect::from_min_size(a, vec2(cell.x * under.map_or(1, |c| wide(c.flags)) as f32, cell.y));
            // still while typing
            let typed = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(_) | egui::Event::Key { pressed: true, .. })));
            let beat = ui.data_mut(|d| { let t = d.get_temp_mut_or(id, time); if typed { *t = time; } time - *t });
            let on = !p.blink || !has_focus || (beat / 0.53) as i64 % 2 == 0;
            if p.blink && has_focus { ui.ctx().request_repaint_after_secs((0.53 - beat % 0.53) as f32 + 0.01); }
            let shape = match caret.shape { CursorShape::Block => match p.caret { Caret::Block => CursorShape::Block, Caret::Beam => CursorShape::Beam, Caret::Line => CursorShape::Underline }, s => s };
            if !has_focus { painter.rect_stroke(b, 0.0, Stroke::new(1.0, caret_color), egui::StrokeKind::Inside); }
            else if on {
                match shape {
                    CursorShape::Beam => { painter.rect_filled(Rect::from_min_size(a, vec2(2.0, cell.y)), 0.0, caret_color); }
                    CursorShape::Underline => { painter.rect_filled(Rect::from_min_max(pos2(b.left(), b.bottom() - 2.0), b.max), 0.0, caret_color); }
                    _ => {
                        painter.rect_filled(b, 0.0, caret_color);
                        if let Some(c) = under.filter(|c| c.c != ' ') { painter.text(b.center(), egui::Align2::CENTER_CENTER, c.c, font.clone(), back); }
                    }
                }
            }
            if active && keys {
                // letters with accents and other scripts are put together by the system next to the cursor
                ui.output_mut(|o| o.ime = Some(egui::output::IMEOutput { purpose: egui::IMEPurpose::Terminal, rect: b, cursor_rect: b, should_interrupt_composition: false }));
            }
        }
        // where in the past we are
        if history > 0 && (offset > 0 || resp.hovered()) {
            let all = (history + size.rows) as f32;
            let h = (r.height() * size.rows as f32 / all).max(24.0);
            let y = r.top() + (r.height() - h) * (1.0 - offset as f32 / history as f32);
            let bar = Rect::from_min_size(pos2(r.right() - 9.0, r.top()), vec2(9.0, r.height()));
            let grab = ui.interact(bar, id.with("bar"), Sense::click_and_drag());
            painter.rect_filled(Rect::from_min_size(pos2(r.right() - 6.0, y), vec2(4.0, h)), 2.0, Color32::from_gray(if grab.hovered() || grab.dragged() { 0x88 } else { 0x50 }));
            if let Some(m) = grab.interact_pointer_pos().filter(|_| grab.dragged() || grab.clicked()) {
                let to = ((1.0 - (m.y - r.top() - h / 2.0) / (r.height() - h).max(1.0)).clamp(0.0, 1.0) * history as f32).round() as i32;
                self.term.lock().scroll_display(Scroll::Delta(to - offset as i32));
            }
        }
        if self.ended.is_some() {
            let t = match self.ended { Some(Some(0)) | Some(None) => "Finished. Enter closes it".to_string(), Some(Some(c)) => format!("Ended with error {c}. Enter closes it"), None => String::new() };
            let g = painter.layout_no_wrap(t, FontId::proportional(13.0), Color32::from_gray(0xB0));
            let b = Rect::from_min_size(pos2(r.right() - g.size().x - 26.0, r.bottom() - 34.0), g.size() + vec2(16.0, 10.0));
            painter.rect_filled(b, 6.0, Color32::from_rgb(0x1C, 0x1C, 0x20));
            painter.galley(b.min + vec2(8.0, 5.0), g, Color32::from_gray(0xB0));
        }

        self.pointer(ui, &resp, origin, cell, size, offset, mode, p, &mut acts);
        if active && keys { self.keyboard(ui, mode, p, size, &mut acts); }
        let has = marked.is_some();
        let menu = !mode.intersects(TermMode::MOUSE_MODE) || ui.input(|i| i.modifiers.shift);
        if menu {
            resp.context_menu(|ui| {
                ui.set_min_width(210.0);
                if let Some((_, u)) = &self.view.link && ui.button("Open link").clicked() { acts.push(Act::Open(u.clone())); }
                let mut b = |ui: &mut Ui, on: bool, name: &'static str, key: &str| if ui.add_enabled(on, egui::Button::new(name).shortcut_text(key)).clicked() { acts.push(Act::Menu(name)); ui.close(); };
                b(ui, has, "Copy", "Ctrl+Shift+C");
                b(ui, true, "Paste", "Ctrl+Shift+V");
                b(ui, true, "Select all", "Ctrl+Shift+A");
                b(ui, true, "Find", "Ctrl+Shift+F");
                ui.separator();
                b(ui, true, "Split right", "Ctrl+Shift+D");
                b(ui, true, "Split down", "Ctrl+Shift+E");
                b(ui, true, "Open this folder", "");
                b(ui, true, "Clear", "Ctrl+Shift+K");
                ui.separator();
                b(ui, true, "Close", "Ctrl+Shift+W");
            });
        }
        acts
    }

    #[allow(clippy::too_many_arguments)]
    fn pointer(&mut self, ui: &Ui, resp: &egui::Response, origin: Pos2, cell: egui::Vec2, size: Size, offset: usize, mode: TermMode, p: &Prefs, acts: &mut Vec<Act>) {
        let Some(m) = resp.interact_pointer_pos().or(resp.hover_pos()) else { self.view.link = None; return };
        let mods = ui.input(|i| i.modifiers);
        let f = (m - origin) / cell;
        let (col, row) = ((f.x.max(0.0) as usize).min(size.cols - 1), (f.y.max(0.0) as usize).min(size.rows - 1));
        let side = if f.x.rem_euclid(1.0) < 0.5 { Side::Left } else { Side::Right };
        let point = viewport_to_point(offset, Point::new(row, Column(col)));
        // Shift takes the mouse back from a program
        let theirs = mode.intersects(TermMode::MOUSE_MODE) && !mods.shift && offset == 0;

        // links: with Ctrl
        self.view.link = if mods.command || resp.secondary_clicked() || resp.context_menu_opened() { if resp.context_menu_opened() && !mods.command { self.view.link.take() } else { self.link_at(point) } } else { None };
        if let Some((l, u)) = &self.view.link && mods.command {
            let u = u.clone();
            for line in l.start().line.0..=l.end().line.0 {
                let Some(v) = point_to_viewport(offset, Point::new(Line(line), Column(0))) else { continue };
                let a = if line == l.start().line.0 { l.start().column.0 } else { 0 };
                let b = if line == l.end().line.0 { l.end().column.0 + 1 } else { size.cols };
                let y = origin.y + (v.line + 1) as f32 * cell.y - 1.0;
                ui.painter().line_segment([pos2(origin.x + a as f32 * cell.x, y), pos2(origin.x + b as f32 * cell.x, y)], Stroke::new(1.5, Color32::from_rgb(0xE0, 0x6C, 0x4C)));
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if resp.clicked() { acts.push(Act::Open(u)); return; }
        } else if !theirs && resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::Text); }

        // the wheel
        let (lines, zoom) = ui.input(|i| {
            let mut d = 0.0;
            for e in &i.raw.events { if let egui::Event::MouseWheel { unit, delta, .. } = e { d += match unit { egui::MouseWheelUnit::Line => delta.y * 3.0, egui::MouseWheelUnit::Page => delta.y * size.rows as f32, egui::MouseWheelUnit::Point => delta.y / cell.y }; } }
            (d, i.modifiers.command)
        });
        if resp.hovered() && lines != 0.0 && !zoom {
            self.view.wheel += lines;
            let n = self.view.wheel.trunc() as i32;
            self.view.wheel -= n as f32;
            if theirs {
                for _ in 0..(n.unsigned_abs() as usize).div_ceil(3).min(10) { self.write(input::mouse(if n > 0 { 64 } else { 65 }, col, row, true, false, mods, mode)); }
            } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) && !mods.shift {
                // less and man have no mouse: arrow keys
                let k = input::key(if n > 0 { Key::ArrowUp } else { Key::ArrowDown }, egui::Modifiers::NONE, mode).unwrap_or_default();
                self.write(k.repeat(n.unsigned_abs() as usize));
            } else { self.term.lock().scroll_display(Scroll::Delta(n)); }
            ui.ctx().request_repaint();
        }

        let events = ui.input(|i| i.pointer.clone());
        if theirs || self.view.down.is_some() {
            for (n, b) in [(0, egui::PointerButton::Primary), (1, egui::PointerButton::Middle), (2, egui::PointerButton::Secondary)] {
                if events.button_pressed(b) && resp.contains_pointer() && theirs { self.write(input::mouse(n, col, row, true, false, mods, mode)); self.view.down = Some(n); self.view.told = Some((col, row)); }
                if events.button_released(b) && self.view.down == Some(n) { self.write(input::mouse(n, col, row, false, false, mods, mode)); self.view.down = None; }
            }
            let follows = mode.contains(TermMode::MOUSE_MOTION) || (mode.contains(TermMode::MOUSE_DRAG) && self.view.down.is_some());
            if follows && self.view.told != Some((col, row)) { self.view.told = Some((col, row)); self.write(input::mouse(self.view.down.unwrap_or(3), col, row, true, true, mods, mode)); }
            return;
        }

        let mut t = self.term.lock();
        if resp.triple_clicked() { t.selection = Some(Selection::new(SelectionType::Lines, point, side)); }
        else if resp.double_clicked() { t.selection = Some(Selection::new(SelectionType::Semantic, point, side)); }
        else if events.button_pressed(egui::PointerButton::Primary) && resp.contains_pointer() {
            if mods.shift && t.selection.is_some() { if let Some(s) = &mut t.selection { s.update(point, side); } }
            else {
                let kind = if mods.alt { SelectionType::Block } else { SelectionType::Simple };
                t.selection = Some(Selection::new(kind, point, side));
            }
            self.view.marking = true;
        } else if self.view.marking && events.primary_down() {
            // past the edge it scrolls along
            let over = if f.y < 0.0 { 1 } else if f.y > size.rows as f32 { -1 } else { 0 };
            if over != 0 { t.scroll_display(Scroll::Delta(over)); ui.ctx().request_repaint_after_secs(0.03); }
            if resp.dragged() { let point = viewport_to_point(t.grid().display_offset(), Point::new(row, Column(col))); if let Some(s) = &mut t.selection { s.update(point, side); } }
        }
        if events.primary_released() && self.view.marking {
            self.view.marking = false;
            match t.selection_to_string() { Some(s) if !s.is_empty() => if p.copy_marked { acts.push(Act::Copy(s)); }, _ => t.selection = None }
        }
        let text = t.selection_to_string();
        drop(t);
        if resp.middle_clicked() { match text.filter(|t| !t.is_empty()) { Some(t) => self.paste(&t), None => acts.push(Act::Paste) } }
    }

    fn keyboard(&mut self, ui: &Ui, mode: TermMode, p: &Prefs, size: Size, acts: &mut Vec<Act>) {
        let marked = || self.term.lock().selection_to_string().filter(|s| !s.is_empty());
        for e in ui.input(|i| i.events.clone()) {
            match e {
                egui::Event::Text(t) => { let alt = ui.input(|i| i.modifiers.alt && !i.modifiers.ctrl); if alt && self.view.tabs > 1 && matches!(t.as_bytes(), [b'1'..=b'9']) { continue; } self.type_in(if alt { format!("\x1b{t}") } else { t }.into_bytes()); }
                egui::Event::Ime(egui::ImeEvent::Commit(t)) => self.type_in(t.into_bytes()),
                egui::Event::Copy => match marked() { Some(t) if p.easy_copy => { acts.push(Act::Copy(t)); self.term.lock().selection = None; } _ => self.type_in(vec![3]) },
                egui::Event::Cut => self.type_in(vec![0x18]),
                egui::Event::Paste(t) => {
                    let asked = ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique("paste")).is_some());
                    if p.easy_copy || asked { self.paste(&t) } else { self.type_in(vec![0x16]) }
                }
                egui::Event::Key { key: k, pressed: true, modifiers: m, .. } => {
                    if m.ctrl && m.shift {
                        match k {
                            Key::C => { if let Some(t) = marked() { acts.push(Act::Copy(t)); } continue }
                            Key::V => { acts.push(Act::Paste); continue }
                            Key::A => { acts.push(Act::Menu("Select all")); continue }
                            k if (k >= Key::A && k <= Key::Z) || matches!(k, Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight | Key::Tab) => continue,
                            _ => {}
                        }
                    }
                    if m.ctrl && matches!(k, Key::Tab | Key::Plus | Key::Equals | Key::Minus | Key::Num0 | Key::Comma) && !(m.shift && k == Key::Minus) { continue; }
                    if m.shift && !m.ctrl && !m.alt && !mode.contains(TermMode::ALT_SCREEN) {
                        let s = match k { Key::PageUp => Scroll::PageUp, Key::PageDown => Scroll::PageDown, Key::Home => Scroll::Top, Key::End => Scroll::Bottom, Key::Insert => { acts.push(Act::Paste); continue } _ => Scroll::Delta(0) };
                        if !matches!(s, Scroll::Delta(_)) { self.term.lock().scroll_display(s); continue; }
                    }
                    if k == Key::F11 && !m.any() { continue; }
                    if self.ended.is_some() { if k == Key::Enter { acts.push(Act::Menu("Close")); } continue; }
                    if let Some(b) = input::key(k, m, mode) { self.type_in(b); }
                }
                egui::Event::WindowFocused(on) if mode.contains(TermMode::FOCUS_IN_OUT) => self.write(if on { &b"\x1b[I"[..] } else { &b"\x1b[O"[..] }),
                _ => {}
            }
        }
        let _ = size;
    }

    /// What Ctrl+click opens: a link the program marked as one, or an address in the text
    fn link_at(&self, p: Point) -> Option<(Match, String)> {
        let t = self.term.lock();
        let g = t.grid();
        if let Some(h) = g[p].hyperlink() {
            let same = |c: usize| g[Point::new(p.line, Column(c))].hyperlink().as_ref() == Some(&h);
            let (mut a, mut b) = (p.column.0, p.column.0);
            while a > 0 && same(a - 1) { a -= 1; }
            while b + 1 < t.columns() && same(b + 1) { b += 1; }
            return safe(h.uri()).then(|| (Point::new(p.line, Column(a))..=Point::new(p.line, Column(b)), h.uri().to_string()));
        }
        let (start, end) = (t.line_search_left(p), t.line_search_right(p));
        if end.line.0 - start.line.0 > 30 { return None; }
        let text: Vec<char> = (start.line.0..=end.line.0).flat_map(|l| (0..t.columns()).map(move |c| (l, c))).map(|(l, c)| g[Point::new(Line(l), Column(c))].c).collect();
        let at = (p.line.0 - start.line.0) as usize * t.columns() + p.column.0;
        let (a, b) = address(&text, at)?;
        let place = |i: usize| Point::new(Line(start.line.0 + (i / t.columns()) as i32), Column(i % t.columns()));
        Some((place(a)..=place(b - 1), text[a..b].iter().collect()))
    }

    pub fn search(&mut self, back: bool, fresh: bool) {
        let Some(f) = &mut self.view.find else { return };
        if fresh {
            let t = if f.regex { f.text.clone() } else { f.text.chars().flat_map(|c| if c.is_alphanumeric() || c == ' ' || c == '_' { vec![c] } else { vec!['\\', c] }).collect() };
            f.search = if t.is_empty() { None } else { RegexSearch::new(&t).ok() };
            f.at = None;
        }
        let mut t = self.term.lock();
        let Some(s) = &mut f.search else { f.missing = !f.text.is_empty(); return };
        let bottom = Point::new(Line(t.screen_lines() as i32 - 1), t.last_column());
        use alacritty_terminal::index::Boundary;
        let (from, dir, side) = match (&f.at, back) {
            (None, _) => (bottom, Direction::Left, Side::Right),
            (Some(m), true) => (m.start().sub(&*t, Boundary::None, 1), Direction::Left, Side::Right),
            (Some(m), false) => (m.end().add(&*t, Boundary::None, 1), Direction::Right, Side::Left),
        };
        f.at = t.search_next(s, from, dir, side, None);
        f.missing = f.at.is_none();
        if let Some(m) = &f.at { t.scroll_to_point(*m.start()); }
    }

    /// marks what was found, as far as it is in sight
    fn found(&mut self, p: &egui::Painter, offset: usize, size: Size, place: &impl Fn(usize, usize) -> Pos2) {
        let Some(f) = &mut self.view.find else { return };
        let (Some(s), at) = (&mut f.search, f.at.clone()) else { return };
        let t = self.term.lock();
        let (mut from, end) = (viewport_to_point(offset, Point::new(0, Column(0))), viewport_to_point(offset, Point::new(size.rows - 1, t.last_column())));
        for _ in 0..2000 {
            let Some(m) = t.regex_search_right(s, from, end) else { break };
            let now = at.as_ref() == Some(&m);
            for l in m.start().line.0..=m.end().line.0 {
                let Some(v) = point_to_viewport(offset, Point::new(Line(l), Column(0))).filter(|v| v.line < size.rows) else { continue };
                let a = if l == m.start().line.0 { m.start().column.0 } else { 0 };
                let b = if l == m.end().line.0 { m.end().column.0 + 1 } else { size.cols };
                p.rect_filled(Rect::from_min_max(place(v.line, a), place(v.line + 1, b)), 2.0, if now { Color32::from_rgb(0xB0, 0x4A, 0x2C) } else { Color32::from_rgb(0x5C, 0x48, 0x14) });
            }
            use alacritty_terminal::index::Boundary;
            let next = m.end().add(&*t, Boundary::Grid, 1);
            if next <= from || next > end { break; }
            from = next;
        }
    }
}

pub fn safe(u: &str) -> bool { ["http://", "https://", "mailto:", "ftp://"].iter().any(|s| u.to_lowercase().starts_with(s)) }

/// from and to of the web address around place `at`
fn address(t: &[char], at: usize) -> Option<(usize, usize)> {
    let part = |c: char| !c.is_whitespace() && !c.is_control() && !"<>\"'`{}|\\^│┃".contains(c);
    if !t.get(at).copied().is_some_and(part) { return None; }
    let mut a = at;
    while a > 0 && part(t[a - 1]) { a -= 1; }
    let mut b = at;
    while b < t.len() && part(t[b]) { b += 1; }
    let s: String = t[a..b].iter().collect::<String>().to_lowercase();
    // "(see https://a.b)" starts at the h
    let i = ["https://", "http://", "ftp://", "mailto:"].iter().filter_map(|k| s.rfind(k)).min()?;
    a += s[..i].chars().count();
    while b > a && (".,;:!?".contains(t[b - 1]) || [('(', ')'), ('[', ']')].iter().any(|(o, c)| t[b - 1] == *c && t[a..b].iter().filter(|x| *x == c).count() > t[a..b].iter().filter(|x| *x == o).count())) { b -= 1; }
    (at >= a && at < b && b - a > 9).then_some((a, b))
}

/// Lines, boxes and blocks are drawn, so that they join between the letters whatever the font. False: it is something else
fn boxes(p: &egui::Painter, c: char, r: Rect, col: Color32, ppp: f32) -> bool {
    let fill = |x0: f32, y0: f32, x1: f32, y1: f32| { p.rect_filled(Rect::from_min_max(pos2(r.left() + r.width() * x0, r.top() + r.height() * y0), pos2(r.left() + r.width() * x1, r.top() + r.height() * y1)), 0.0, col); };
    let n = c as u32;
    match n {
        0x2580 => fill(0.0, 0.0, 1.0, 0.5),
        0x2581..=0x2588 => fill(0.0, 1.0 - (n - 0x2580) as f32 / 8.0, 1.0, 1.0),
        0x2589..=0x258F => fill(0.0, 0.0, 1.0 - (n - 0x2588) as f32 / 8.0, 1.0),
        0x2590 => fill(0.5, 0.0, 1.0, 1.0),
        0x2591..=0x2593 => { p.rect_filled(r, 0.0, col.gamma_multiply((n - 0x2590) as f32 * 0.25)); }
        0x2594 => fill(0.0, 0.0, 1.0, 0.125),
        0x2595 => fill(0.875, 0.0, 1.0, 1.0),
        0x2596..=0x259F => {
            // which quarters: top left 1, top right 2, bottom left 4, bottom right 8
            let q = [4, 8, 1, 13, 9, 7, 11, 2, 6, 14][(n - 0x2596) as usize];
            for (bit, x, y) in [(1, 0.0, 0.0), (2, 0.5, 0.0), (4, 0.0, 0.5), (8, 0.5, 0.5)] { if q & bit != 0 { fill(x, y, x + 0.5, y + 0.5); } }
        }
        0x2500..=0x257F => {
            // left, right, up, down: 1 thin, 2 thick, 3 double
            let Some(a) = arms(c) else { return false };
            let px = 1.0 / ppp;
            let thin = (r.height() / 16.0 * ppp).round().max(1.0) * px;
            let m = pos2((r.center().x * ppp).floor() * px, (r.center().y * ppp).floor() * px);
            let w = |k: u8| if k == 2 { thin * 2.0 } else { thin };
            let gap = thin * 1.5;
            let round = matches!(c, '╭' | '╮' | '╯' | '╰');
            if round {
                let x = if a[1] > 0 { r.right() } else { r.left() };
                let y = if a[3] > 0 { r.bottom() } else { r.top() };
                let h = thin / 2.0;
                let (mx, my) = (m.x + h, m.y + h);
                let pts: Vec<Pos2> = (0..=8).map(|i| { let t = i as f32 / 8.0; let k = 1.0 - t; pos2(k * k * mx + 2.0 * k * t * mx + t * t * x, k * k * y + 2.0 * k * t * my + t * t * my) }).collect();
                p.add(egui::Shape::line(pts, Stroke::new(thin, col)));
                return true;
            }
            let bar = |x0: f32, y0: f32, x1: f32, y1: f32| { p.rect_filled(Rect::from_min_max(pos2(x0, y0), pos2(x1, y1)), 0.0, col); };
            let (across, down) = (a[0].max(a[1]), a[2].max(a[3]));
            for (i, k) in a.iter().enumerate().filter(|(_, k)| **k > 0) {
                let offs: &[f32] = if *k == 3 { &[-1.0, 1.0] } else { &[0.0] };
                for o in offs {
                    let t = w(*k);
                    let o = o * gap;
                    // up to the far side of the line it meets
                    let other = if i < 2 { down } else { across };
                    let reach = if other == 3 { gap + thin } else { w(other.max(1)) };
                    let near = if other == 3 { -gap } else { 0.0 };
                    match i {
                        0 => bar(r.left(), m.y + o, m.x + reach, m.y + o + t),
                        1 => bar(m.x + near, m.y + o, r.right(), m.y + o + t),
                        2 => bar(m.x + o, r.top(), m.x + o + t, m.y + reach),
                        _ => bar(m.x + o, m.y + near, m.x + o + t, r.bottom()),
                    }
                }
            }
        }
        _ => return false,
    }
    true
}

fn arms(c: char) -> Option<[u8; 4]> {
    const A: &str = "─1100 ━2200 │0011 ┃0022 ┌0101 ┏0202 ┐1001 ┓2002 └0110 ┗0220 ┘1010 ┛2020 ├0111 ┣0222 ┤1011 ┫2022 ┬1101 ┳2202 ┴1110 ┻2220 ┼1111 ╋2222 ═3300 ║0033 ╔0303 ╗3003 ╚0330 ╝3030 ╠0333 ╣3033 ╦3303 ╩3330 ╬3333 ╭0101 ╮1001 ╯1010 ╰0110 ╴1000 ╵0010 ╶0100 ╷0001 ╸2000 ╹0020 ╺0200 ╻0002 ╼1200 ╽0012 ╾2100 ╿0021 ╒0301 ╕3001 ╘0310 ╛3010 ╞0311 ╡3011 ╤3301 ╧3310 ╪3311 ╓0103 ╖1003 ╙0130 ╜1030 ╟0133 ╢1033 ╥1103 ╨1130 ╫1133 ┝0211 ┥2011 ┯2201 ┷2210 ┿2211 ┠0122 ┨1022 ┰1102 ┸1120 ╂1122";
    let i = A.find(c)?;
    let mut d = A[i + c.len_utf8()..].bytes().take(4).map(|b| b - b'0');
    Some([d.next()?, d.next()?, d.next()?, d.next()?])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses() {
        let f = |s: &str, at: usize| { let t: Vec<char> = s.chars().collect(); address(&t, at).map(|(a, b)| t[a..b].iter().collect::<String>()) };
        assert_eq!(f("see https://a.example/x?y=1. Then", 10).as_deref(), Some("https://a.example/x?y=1"));
        assert_eq!(f("(https://a.example/x_(y))", 5).as_deref(), Some("https://a.example/x_(y)"));
        assert_eq!(f("see https://a.example", 1), None);
        assert_eq!(f("no address here", 4), None);
        assert!(!safe("file:///etc/passwd") && !safe("javascript:1") && safe("HTTPS://a.b"));
    }
    #[test]
    fn colors() {
        let s = &SCHEMES[0];
        assert_eq!(color_at(196, s), Color32::from_rgb(255, 0, 0));
        assert_eq!(color_at(255, s), Color32::from_gray(238));
        assert_eq!(color_at(257, s), Color32::BLACK);
        assert_eq!(arms('╬'), Some([3; 4]));
        assert_eq!(arms('┌'), Some([0, 1, 0, 1]));
    }
}
