//! The window: the line you type, the result under it while you type, and the keys of the chosen mode.

use crate::engine::{self, Angle, Env, Num};
use eframe::egui::{self, Align2, Color32, FontId, Key, Rect, Sense, Ui, pos2, vec2};
use std::path::PathBuf;
use std::sync::Arc;

const BG: Color32 = Color32::BLACK;
const PANEL: Color32 = Color32::from_rgb(0x0C, 0x0C, 0x0E);
const KEY: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x20);
const KEY_DIM: Color32 = Color32::from_rgb(0x11, 0x11, 0x14);
const HOVER: Color32 = Color32::from_rgb(0x2C, 0x2C, 0x32);
const ACCENT: Color32 = Color32::from_rgb(0xE0, 0x6C, 0x4C);
const TEXT: Color32 = Color32::from_rgb(0xF0, 0xF0, 0xF0);
const DIM: Color32 = Color32::from_rgb(0x94, 0x94, 0x9C);
const DIGITS: usize = 20;
/// from this width on the history has its own place on the right
const WIDE: f32 = 640.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode { Standard, Scientific, Programmer }
const MODES: [(Mode, &str); 3] = [(Mode::Standard, "Standard"), (Mode::Scientific, "Scientific"), (Mode::Programmer, "Programmer")];

const CONSTANTS: [(&str, &str, &str); 12] = [
    ("Speed of light", "299792458", "m/s"), ("Gravity on Earth", "9.80665", "m/s²"), ("Gravitational constant", "6.6743e-11", "m³/kg s²"),
    ("Planck constant", "6.62607015e-34", "J s"), ("Elementary charge", "1.602176634e-19", "C"), ("Electron mass", "9.1093837139e-31", "kg"),
    ("Proton mass", "1.67262192595e-27", "kg"), ("Avogadro constant", "6.02214076e23", "1/mol"), ("Boltzmann constant", "1.380649e-23", "J/K"),
    ("Gas constant", "8.31446261815324", "J/mol K"), ("Absolute zero", "-273.15", "°C"), ("Standard atmosphere", "101325", "Pa"),
];

pub struct App {
    mode: Mode,
    line: Vec<char>,
    caret: usize,
    env: Env,
    memory: Option<Num>,
    /// what was typed and what came out, the newest last
    history: Vec<(String, String)>,
    show_history: bool,
    /// the line is a result: a digit starts a new one, an operator goes on with it
    fresh: bool,
    error: String,
    second: bool,
    radix: u32,
    bits: u32,
    signed: bool,
    saved: String,
    updates: crate::update::Updates,
    about: bool,
}

fn config() -> PathBuf {
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) { var("APPDATA").unwrap_or_else(std::env::temp_dir).join("FloppaCalculator") }
    else { var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config"))).unwrap_or_else(std::env::temp_dir).join("floppa-calculator") }
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> App {
        let ctx = &cc.egui_ctx;
        let files: &[&str] = if cfg!(windows) { &["C:\\Windows\\Fonts\\segoeui.ttf"] } else { &["/usr/share/fonts/noto/NotoSans-Regular.ttf", "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"] };
        if let Some(font) = files.iter().find_map(|f| floppa_window::font(std::path::Path::new(f))) {
            let mut d = egui::FontDefinitions::default();
            d.font_data.insert("ui".into(), Arc::new(font));
            if let Some(f) = d.families.get_mut(&egui::FontFamily::Proportional) { f.insert(0, "ui".into()); }
            ctx.set_fonts(d);
        }
        ctx.set_theme(egui::Theme::Dark);
        ctx.all_styles_mut(|s| {
            let v = &mut s.visuals;
            v.panel_fill = BG;
            v.window_fill = PANEL;
            v.extreme_bg_color = PANEL;
            v.override_text_color = Some(TEXT);
            s.spacing.button_padding = vec2(10.0, 6.0);
        });
        let mut a = App { mode: Mode::Standard, line: vec![], caret: 0, env: Env::default(), memory: None, history: vec![], show_history: false, fresh: false, error: String::new(), second: false, radix: 10, bits: 64, signed: true, saved: String::new(), updates: crate::update::Updates::new(&config()), about: false };
        a.read(&std::fs::read_to_string(config().join("settings.txt")).unwrap_or_default());
        a.saved = a.write();
        a
    }

    fn write(&self) -> String {
        let mut s = format!("mode={}\nangle={:?}\nradix={}\nbits={}\nsigned={}\n", MODES.iter().find(|m| m.0 == self.mode).map_or("", |m| m.1), self.env.angle, self.radix, self.bits, self.signed);
        for (a, b) in &self.history { s += &format!("did={a}\t{b}\n"); }
        s
    }
    fn read(&mut self, text: &str) {
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            match k {
                "mode" => self.mode = MODES.iter().find(|m| m.1 == v).map_or(self.mode, |m| m.0),
                "angle" => self.env.angle = match v { "Rad" => Angle::Rad, "Grad" => Angle::Grad, _ => Angle::Deg },
                "radix" => self.radix = v.parse().ok().filter(|r| [2, 8, 10, 16].contains(r)).unwrap_or(10),
                "bits" => self.bits = v.parse().ok().filter(|b| [8, 16, 32, 64].contains(b)).unwrap_or(64),
                "signed" => self.signed = v != "false",
                "did" => if let Some((a, b)) = v.split_once('\t') { self.history.push((a.into(), b.into())); },
                _ => {}
            }
        }
    }
    fn save(&mut self) {
        let now = self.write();
        if now != self.saved {
            let (d, f) = (config(), config().join("settings.txt"));
            let t = d.join("settings.new");
            // first beside it, so a full disk never leaves half a file
            if std::fs::create_dir_all(&d).is_ok() && std::fs::write(&t, &now).is_ok() { let _ = std::fs::rename(&t, &f); }
            self.saved = now;
        }
    }

    fn text(&self) -> String { self.line.iter().collect() }
    fn set(&mut self, s: &str) { self.line = s.chars().collect(); self.caret = self.line.len(); self.error.clear(); }

    fn result(&self) -> Result<String, String> {
        if self.mode == Mode::Programmer { engine::eval_bits(&self.text(), self.radix, self.bits, self.signed).map(|v| self.plain(v, self.radix)) }
        else { engine::eval(&self.text(), &self.env).map(|n| engine::show(&n, DIGITS)) }
    }
    /// a number of the programmer mode the way it is typed
    fn plain(&self, v: u64, radix: u32) -> String {
        if radix == 10 { engine::meant(v, self.bits, self.signed).to_string() } else { engine::in_base(v, radix, 64, false).replace(' ', "") }
    }

    fn type_in(&mut self, s: &str) {
        let s = match s { "*" => "×", "/" if self.mode != Mode::Programmer || self.radix == 10 => "÷", "-" => "−", s => s };
        if self.fresh {
            let goes_on = s.starts_with(['+', '−', '×', '÷', '^', '%', '!', '²', '³', '&', '|', '<', '>', ' ', ')', '*', '/']);
            if !goes_on { self.line.clear(); self.caret = 0; self.env.carry = None; }
            else { self.caret = self.line.len(); }
            self.fresh = false;
        }
        self.error.clear();
        for c in s.chars().filter(|c| !c.is_control()) {
            if self.line.len() >= 2000 { break; }
            self.line.insert(self.caret, c);
            self.caret += 1;
        }
    }
    /// a function: sin( in front of the caret, or around a result
    fn function(&mut self, f: &str) {
        if self.fresh {
            let whole = format!("{f}({})", self.text());
            let ans = format!("{f}(ans)");
            let same = self.mode != Mode::Programmer && self.env.ans.is_some();
            self.fresh = false;
            self.set(if same { &ans } else { &whole });
        } else { self.type_in(&format!("{f}(")); }
    }
    fn back(&mut self) {
        self.fresh = false;
        self.error.clear();
        if self.caret > 0 { self.caret -= 1; self.line.remove(self.caret); }
    }
    fn clear(&mut self) { self.set(""); self.fresh = false; self.env.carry = None; }

    fn enter(&mut self) {
        if self.line.is_empty() || self.fresh { return; }
        match self.result() {
            Ok(r) => {
                let typed = self.text();
                if self.mode != Mode::Programmer && let Ok(n) = engine::eval(&typed, &self.env) {
                    self.env.ans = Some(n.clone());
                    self.env.carry = Some((r.clone(), n));
                }
                if typed != r {
                    self.history.push((typed, r.clone()));
                    let old = self.history.len().saturating_sub(200);
                    self.history.drain(..old);
                }
                self.set(&r);
                self.fresh = true;
                self.save();
            }
            Err(e) => self.error = if e.is_empty() { "Not finished yet".into() } else { e },
        }
    }

    fn memorize(&mut self, sign: i64) {
        let Ok(n) = engine::eval(&self.text(), &self.env) else { return };
        let old = if sign == 0 { Num::int(0) } else { self.memory.clone().unwrap_or(Num::int(0)) };
        if let Ok(m) = if sign < 0 { old.sub(n) } else { old.add(n) } { self.memory = Some(m); }
    }

    fn switch(&mut self, m: Mode) {
        if m == self.mode { return; }
        // a whole number comes along
        let value: Option<i128> = if self.mode == Mode::Programmer { engine::eval_bits(&self.text(), self.radix, self.bits, self.signed).ok().map(|v| engine::meant(v, self.bits, self.signed)) }
            else { engine::eval(&self.text(), &self.env).ok().and_then(|n| engine::show(&n, 24).parse().ok()) };
        self.mode = m;
        self.clear();
        if let Some(v) = value {
            self.env.ans = i64::try_from(v).ok().map(Num::int).or(self.env.ans.take());
            self.fresh = true;
            if m != Mode::Programmer { self.set(&v.to_string()); }
            else if v >= -(1i128 << (self.bits - 1)) && v < 1i128 << self.bits { let t = self.plain(v as u64 & (u64::MAX >> (64 - self.bits)), self.radix); self.set(&t); }
        }
        self.save();
    }

    fn keys(&mut self, ctx: &egui::Context) {
        for e in ctx.input(|i| i.events.clone()) {
            match e {
                egui::Event::Text(_) if ctx.input(|i| i.modifiers.alt && !i.modifiers.ctrl) => {}
                egui::Event::Text(t) => { if t == "=" { self.enter() } else { self.type_in(&t) } }
                egui::Event::Paste(t) => {
                    // numbers from websites come with all kinds of spaces and lines
                    let t: String = t.trim().chars().map(|c| if c.is_whitespace() { ' ' } else { c }).collect();
                    self.type_in(&t);
                }
                egui::Event::Copy | egui::Event::Cut => { let t = self.result().unwrap_or_else(|_| self.text()); ctx.copy_text(t); if matches!(e, egui::Event::Cut) { self.clear(); } }
                egui::Event::Key { key, pressed: true, modifiers: m, .. } => match key {
                    Key::Enter => self.enter(),
                    Key::Backspace if m.command => self.clear(),
                    Key::Backspace => self.back(),
                    Key::Delete => { self.fresh = false; if self.caret < self.line.len() { self.line.remove(self.caret); } }
                    Key::Escape => self.clear(),
                    Key::ArrowLeft => { self.fresh = false; self.caret = self.caret.saturating_sub(1); }
                    Key::ArrowRight => { self.fresh = false; self.caret = (self.caret + 1).min(self.line.len()); }
                    Key::Home => { self.fresh = false; self.caret = 0; }
                    Key::End => { self.fresh = false; self.caret = self.line.len(); }
                    // the last calculation again, to change it
                    Key::ArrowUp => if let Some(h) = self.history.last().map(|h| h.0.clone()) { self.env.carry = None; self.fresh = false; self.set(&h); },
                    Key::H if m.command => self.show_history = !self.show_history,
                    Key::Num1 if m.alt => self.switch(Mode::Standard),
                    Key::Num2 if m.alt => self.switch(Mode::Scientific),
                    Key::Num3 if m.alt => self.switch(Mode::Programmer),
                    Key::Q | Key::W if m.command => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    _ => {}
                },
                _ => {}
            }
        }
    }

    fn top(&mut self, ui: &mut Ui, r: Rect, wide: bool) {
        let mut x = r.left();
        for (m, name) in MODES {
            let w = ui.painter().layout_no_wrap(name.into(), FontId::proportional(13.5), TEXT).size().x + 20.0;
            let b = Rect::from_min_size(pos2(x, r.top()), vec2(w, r.height()));
            let resp = ui.interact(b, ui.scope_id().with(name), Sense::click()).on_hover_text(format!("Alt+{}", MODES.iter().position(|k| k.0 == m).unwrap_or(0) + 1));
            let on = self.mode == m;
            if resp.hovered() { ui.painter().rect_filled(b.shrink2(vec2(0.0, 2.0)), 6.0, KEY); }
            ui.painter().text(b.center(), Align2::CENTER_CENTER, name, FontId::proportional(13.5), if on { TEXT } else { DIM });
            if on { ui.painter().rect_filled(Rect::from_center_size(pos2(b.center().x, b.bottom() - 1.0), vec2(w - 20.0, 2.5)), 1.0, ACCENT); }
            if resp.clicked() { self.switch(m); }
            x += w;
        }
        // about and updates
        let b = Rect::from_min_size(pos2(r.right() - if wide { 26.0 } else { 58.0 }, r.top()), vec2(24.0, r.height()));
        let resp = ui.interact(b, ui.scope_id().with("about"), Sense::click()).on_hover_text("About and updates");
        for y in [-5.0, 0.0, 5.0] { ui.painter().circle_filled(b.center() + vec2(0.0, y), 1.6, if resp.hovered() { ACCENT } else { DIM }); }
        if resp.clicked() { self.about = true; }
        if !wide {
            let b = Rect::from_min_size(pos2(r.right() - 34.0, r.top()), vec2(34.0, r.height()));
            let resp = ui.interact(b, ui.scope_id().with("history"), Sense::click()).on_hover_text("History (Ctrl+H)");
            let c = if self.show_history || resp.hovered() { ACCENT } else { DIM };
            let s = egui::Stroke::new(1.6, c);
            ui.painter().circle_stroke(b.center(), 7.5, s);
            ui.painter().line_segment([b.center(), b.center() - vec2(0.0, 4.5)], s);
            ui.painter().line_segment([b.center(), b.center() + vec2(3.5, 2.0)], s);
            if resp.clicked() { self.show_history = !self.show_history; }
        }
    }

    fn about_page(&mut self, ctx: &egui::Context) {
        if !self.about { return; }
        let r = egui::Modal::new(egui::Id::unique("about")).show(ctx, |ui| {
            ui.set_max_width((ctx.content_rect().width() - 40.0).min(340.0));
            self.updates.page(ui);
            ui.add_space(6.0);
            ui.hyperlink_to("Website and source code", crate::update::SITE);
        });
        if r.should_close() { self.about = false; }
    }

    fn display(&mut self, ui: &mut Ui, r: Rect) {
        let shown = self.result();
        // the line, smaller when it is long, and moved so that the caret is in sight
        let text = self.text();
        let head: String = self.line[..self.caret].iter().collect();
        let (whole, before) = if self.mode == Mode::Programmer { (text.clone(), head) } else {
            // thin spaces between thousands; the caret counts them along
            let g = engine::grouped(&text);
            let (mut n, mut at) = (0, g.len());
            for (i, c) in g.char_indices() { if n == self.caret { at = i; break; } if c != '\u{2009}' || self.line.get(n) == Some(&c) { n += 1; } }
            (g.clone(), g[..at].to_string())
        };
        let measure = |s: &str, size: f32| ui.painter().layout_no_wrap(s.into(), FontId::proportional(size), TEXT);
        let room = r.width() - 28.0;
        let full = if self.fresh { 40.0 } else { 34.0 };
        let need = measure(&whole, full).size().x;
        let size = if need > room { (full * room / need).max(18.0) } else { full };
        let line = measure(&whole, size);
        let y = r.top() + r.height() * 0.44;
        let caret_at = measure(&before, size).size().x;
        let mut left = r.right() - 14.0 - line.size().x;
        if line.size().x > room { left = (r.left() + 14.0 + room * 0.7 - caret_at).clamp(r.right() - 14.0 - line.size().x, r.left() + 14.0); }
        let p = ui.painter().with_clip_rect(r);
        let hit = ui.interact(r, ui.scope_id().with("line"), Sense::click());
        if hit.clicked() && let Some(m) = hit.interact_pointer_pos() {
            let mut best = (f32::MAX, self.caret);
            for i in 0..=self.line.len() {
                let t: String = self.line[..i].iter().collect();
                let t = if self.mode == Mode::Programmer { t } else { engine::grouped(&t) };
                let d = (left + measure(&t, size).size().x - m.x).abs();
                if d < best.0 { best = (d, i); }
            }
            self.caret = best.1;
            self.fresh = false;
        }
        p.galley(pos2(left, y - line.size().y / 2.0), line, TEXT);
        if !self.fresh { p.rect_filled(Rect::from_center_size(pos2(left + caret_at + 1.0, y), vec2(2.0, size * 1.05)), 0.0, ACCENT); }

        // over it what was calculated, under it the result so far
        let small = |s: &str, y: f32, c: Color32, mut size: f32| {
            let w = p.layout_no_wrap(s.into(), FontId::proportional(size), c).size().x;
            if w > room { size = (size * room / w).max(11.0); }
            p.text(pos2(r.right() - 14.0, y), Align2::RIGHT_CENTER, s, FontId::proportional(size), c);
        };
        if self.fresh && let Some(h) = self.history.last() { small(&format!("{} =", engine::grouped(&h.0)), r.top() + 16.0, DIM, 15.0); }
        let y = r.bottom() - 20.0;
        if !self.error.is_empty() { small(&self.error.clone(), y, ACCENT, 15.0); }
        else if self.fresh && self.mode != Mode::Programmer { if let Some(f) = self.env.ans.as_ref().and_then(engine::fraction) { small(&format!("= {f}"), y, DIM, 17.0); } }
        else if let Ok(s) = shown && s != text && self.mode != Mode::Programmer { small(&format!("= {}", engine::grouped(&s)), y, DIM, 21.0); }
        if let Some(m) = &self.memory && self.mode != Mode::Programmer {
            p.text(pos2(r.left() + 14.0, r.top() + 16.0), Align2::LEFT_CENTER, format!("M  {}", engine::grouped(&engine::show(m, 10))), FontId::proportional(13.0), DIM);
        }
        hit.context_menu(|ui| {
            if ui.button("Copy").clicked() { ui.ctx().copy_text(self.result().unwrap_or_else(|_| self.text())); ui.close(); }
            if ui.button("Paste").clicked() { ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste); ui.close(); }
        });
    }

    /// Rows of keys that fill the place. "" leaves a hole
    fn pad(&mut self, ui: &mut Ui, r: Rect, rows: &[&[&str]]) {
        let gap = 4.0;
        let h = (r.height() - gap * (rows.len() - 1) as f32) / rows.len() as f32;
        for (y, row) in rows.iter().enumerate() {
            let w = (r.width() - gap * (row.len() - 1) as f32) / row.len() as f32;
            for (x, k) in row.iter().enumerate() {
                if k.is_empty() { continue; }
                let b = Rect::from_min_size(pos2(r.left() + x as f32 * (w + gap), r.top() + y as f32 * (h + gap)), vec2(w, h));
                let digit = k.chars().all(|c| c.is_ascii_hexdigit() || c == '.') && k.len() == 1 && *k != "e";
                let off = self.mode == Mode::Programmer && (k.len() == 1 && k.chars().all(|c| c.is_ascii_hexdigit()) && u32::from_str_radix(k, 16).is_ok_and(|d| d >= self.radix));
                let resp = ui.interact(b, ui.scope_id().with(("key", y, x)), if off { Sense::hover() } else { Sense::click() });
                let on = (*k == "2nd" && self.second) || (*k == "=" );
                let fill = if on { if resp.hovered() { ACCENT.gamma_multiply(0.85) } else { ACCENT } } else if resp.hovered() && !off { HOVER } else if digit { KEY } else { KEY_DIM };
                ui.painter().rect_filled(b, 7.0, if resp.is_pointer_button_down_on() { fill.gamma_multiply(0.75) } else { fill });
                let size = (h * 0.42).min(if k.chars().count() > 3 { w * 0.24 } else { w * 0.36 }).clamp(12.0, 24.0);
                let color = if on { Color32::BLACK } else if off { Color32::from_rgb(0x44, 0x44, 0x4A) } else if matches!(*k, "÷" | "×" | "−" | "+") { ACCENT } else { TEXT };
                label(ui.painter(), b.center(), k, size, color);
                if resp.clicked() { self.press(k, y); }
            }
        }
    }

    fn press(&mut self, k: &str, row: usize) {
        match k {
            "=" => self.enter(),
            "AC" => self.clear(),
            "⌫" => self.back(),
            "2nd" => self.second = !self.second,
            "MC" => self.memory = None,
            "MR" => if let Some(m) = &self.memory { let t = engine::show(m, DIGITS); let t = if t.starts_with('-') || t.contains('e') { format!("({t})") } else { t }; self.type_in(&t); },
            "M+" => self.memorize(1),
            "M−" => self.memorize(-1),
            "±" => {
                let t = self.text();
                let new = t.strip_prefix("−(").and_then(|x| x.strip_suffix(')')).map(String::from).or_else(|| t.strip_prefix(['−', '-']).filter(|x| x.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')).map(String::from))
                    .unwrap_or_else(|| if t.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') { format!("−{t}") } else { format!("−({t})") });
                self.env.carry = None;
                self.fresh = false;
                self.set(&new);
            }
            "x²" => self.type_after("²"), "x³" => self.type_after("³"), "x^y" => self.type_after("^"), "^y√x" => self.function("root"),
            "√" => self.type_in(k),
            "^3√x" => self.function("cbrt"),
            "1/x" => { if self.line.is_empty() { self.type_in("1÷"); } else { let t = if self.fresh && self.env.ans.is_some() { "1÷ans".into() } else { format!("1÷({})", self.text()) }; self.fresh = false; self.set(&t); } }
            "n!" => self.type_after("!"),
            "10^x" => self.type_in("10^"), "e^x" => self.type_in("e^"), "EE" => self.type_after("e"),
            "sin^−1" => self.function("asin"), "cos^−1" => self.function("acos"), "tan^−1" => self.function("atan"),
            "|x|" => self.function("abs"), "log2" => self.function("log2"), "nCr" => self.function("ncr"), "nPr" => self.function("npr"),
            "sin" | "cos" | "tan" | "sinh" | "cosh" | "tanh" | "ln" | "log" | "avg" | "median" | "stdev" | "gcd" | "lcm" => self.function(k),
            ";" => self.type_in("; "),
            "mod" => self.type_in(" mod "),
            "AND" | "OR" | "XOR" => self.type_in(&format!(" {} ", k.to_lowercase())),
            "NOT" => self.type_in("not "),
            "<<" | ">>" => self.type_in(k),
            _ => { let _ = row; self.type_in(k) }
        }
    }
    fn type_after(&mut self, s: &str) { if self.fresh { self.caret = self.line.len(); self.fresh = false; } self.error.clear(); for c in s.chars() { self.line.insert(self.caret, c); self.caret += 1; } }

    fn chips<T: PartialEq + Copy>(ui: &mut Ui, x: &mut f32, y: f32, all: &[(T, &str)], now: T) -> Option<T> {
        let mut hit = None;
        for (v, name) in all {
            let w = ui.painter().layout_no_wrap((*name).into(), FontId::proportional(12.5), TEXT).size().x + 16.0;
            let b = Rect::from_min_size(pos2(*x, y), vec2(w, 24.0));
            let resp = ui.interact(b, ui.scope_id().with(("chip", *name)), Sense::click());
            let on = *v == now;
            if on || resp.hovered() { ui.painter().rect_filled(b, 6.0, KEY); }
            ui.painter().text(b.center(), Align2::CENTER_CENTER, *name, FontId::proportional(12.5), if on { ACCENT } else { DIM });
            if resp.clicked() { hit = Some(*v); }
            *x += w + 2.0;
        }
        hit
    }

    fn programmer(&mut self, ui: &mut Ui, r: Rect) -> f32 {
        let value = engine::eval_bits(&self.text(), self.radix, self.bits, self.signed).unwrap_or(0);
        let mut y = r.top();
        for (radix, name) in [(16, "HEX"), (10, "DEC"), (8, "OCT"), (2, "BIN")] {
            let s = engine::in_base(value, radix, self.bits, self.signed);
            let room = r.width() - 64.0;
            let b = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 25.0));
            let resp = ui.interact(b, ui.scope_id().with(name), Sense::click()).on_hover_text("Click: type in this system. Right-click: copy");
            let on = self.radix == radix;
            if on || resp.hovered() { ui.painter().rect_filled(b, 5.0, if on { KEY } else { KEY_DIM }); }
            ui.painter().text(pos2(b.left() + 10.0, b.center().y), Align2::LEFT_CENTER, name, FontId::proportional(12.5), if on { ACCENT } else { DIM });
            let need = ui.painter().layout_no_wrap(s.clone(), FontId::monospace(13.5), TEXT).size().x;
            ui.painter().text(pos2(b.left() + 54.0, b.center().y), Align2::LEFT_CENTER, &s, FontId::monospace((13.5 * room / need.max(1.0)).min(13.5)), TEXT);
            if resp.secondary_clicked() { ui.ctx().copy_text(self.plain(value, radix)); }
            if resp.clicked() && !on {
                let had = !self.line.is_empty();
                self.radix = radix;
                let t = self.plain(value, radix);
                self.set(if had { &t } else { "" });
                self.fresh = false;
                self.save();
            }
            y += 26.0;
        }
        // every bit can be clicked
        y += 4.0;
        let rows = if self.bits > 32 { 2 } else { 1 };
        let per = (self.bits / rows).min(32);
        let w = r.width() / (per as f32 + (per / 4 - 1) as f32 * 0.5);
        let h = 20.0;
        for i in 0..self.bits {
            let bit = self.bits - 1 - i;
            let (row, col) = (i / per, i % per);
            let b = Rect::from_min_size(pos2(r.left() + (col as f32 + (col / 4) as f32 * 0.5) * w, y + row as f32 * h), vec2(w, h));
            let resp = ui.interact(b, ui.scope_id().with(("bit", bit)), Sense::click()).on_hover_text(format!("Bit {bit}"));
            let set = value >> bit & 1 == 1;
            ui.painter().text(b.center(), Align2::CENTER_CENTER, if set { "1" } else { "0" }, FontId::monospace((w * 1.35).min(15.0)), if resp.hovered() { TEXT } else if set { ACCENT } else { Color32::from_rgb(0x55, 0x55, 0x5C) });
            if resp.clicked() { let t = self.plain(value ^ 1 << bit, self.radix); self.fresh = false; self.set(&t); }
        }
        y += rows as f32 * h + 6.0;
        let mut x = r.left();
        if let Some(b) = Self::chips(ui, &mut x, y, &[(64, "64 bit"), (32, "32 bit"), (16, "16 bit"), (8, "8 bit")], self.bits) {
            // what doesn't fit is cut off, as in a program
            self.bits = b;
            let t = self.plain(value & (u64::MAX >> (64 - b)), self.radix);
            if !self.line.is_empty() { self.set(&t); }
            self.save();
        }
        if let Some(s) = Self::chips(ui, &mut x, y, &[(true, "Signed"), (false, "Unsigned")], self.signed) {
            self.signed = s;
            let t = self.plain(value, self.radix);
            if !self.line.is_empty() { self.set(&t); }
            self.save();
        }
        y + 30.0
    }

    fn past(&mut self, ui: &mut Ui, r: Rect) {
        ui.painter().rect_filled(r, 8.0, PANEL);
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(10.0)));
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("History").size(14.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.history.is_empty() && ui.add(egui::Button::new(egui::RichText::new("Clear").color(DIM).size(12.5)).frame(false)).clicked() { self.history.clear(); self.save(); }
            });
        });
        if self.history.is_empty() { ui.label(egui::RichText::new("Your calculations appear here.").color(DIM).size(13.0)); return; }
        let mut take = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(&mut ui, |ui| {
            for (i, (a, b)) in self.history.iter().enumerate().rev() {
                let w = ui.available_width();
                let (r, resp) = ui.allocate_exact_size(vec2(w, 48.0), Sense::click());
                if resp.hovered() { ui.painter().rect_filled(r, 6.0, KEY); }
                let p = ui.painter().with_clip_rect(r);
                p.text(pos2(r.right() - 8.0, r.top() + 14.0), Align2::RIGHT_CENTER, engine::grouped(a), FontId::proportional(13.0), DIM);
                p.text(pos2(r.right() - 8.0, r.top() + 33.0), Align2::RIGHT_CENTER, engine::grouped(b), FontId::proportional(18.0), TEXT);
                if resp.clicked() { take = Some((i, false)); }
                resp.context_menu(|ui| {
                    if ui.button("Copy result").clicked() { ui.ctx().copy_text(b.clone()); ui.close(); }
                    if ui.button("Change this calculation").clicked() { take = Some((i, true)); ui.close(); }
                });
            }
        });
        if let Some((i, edit)) = take {
            let (a, b) = self.history[i].clone();
            if edit { self.env.carry = None; self.fresh = false; self.set(&a); }
            else if self.fresh || self.line.is_empty() { self.clear(); self.set(&b); }
            else { self.type_in(&b); }
        }
    }
}

/// "x^y" is an x with a small raised y; the key for deleting is drawn, few fonts have it
fn label(p: &egui::Painter, c: egui::Pos2, k: &str, size: f32, color: Color32) {
    if k == "⌫" {
        let (h, s) = (size * 0.36, egui::Stroke::new(1.6, color));
        let x = c.x - h * 0.6;
        p.add(egui::Shape::closed_line(vec![pos2(x - h, c.y), pos2(x, c.y - h), pos2(x + h * 2.2, c.y - h), pos2(x + h * 2.2, c.y + h), pos2(x, c.y + h)], s));
        let (m, d) = (pos2(x + h * 1.05, c.y), h * 0.42);
        p.line_segment([m - vec2(d, d), m + vec2(d, d)], s);
        p.line_segment([m + vec2(d, -d), m + vec2(-d, d)], s);
        return;
    }
    let Some((a, b)) = k.split_once('^') else { p.text(c, Align2::CENTER_CENTER, k, FontId::proportional(size), color); return };
    // "^y√x": the raised part is in front
    let n = if a.is_empty() { b.chars().next().map_or(0, char::len_utf8) } else { b.len() };
    let part = |t: &str, k: f32| p.layout_no_wrap(t.into(), FontId::proportional(size * k), color);
    let (one, up, two) = (part(a, 1.0), part(&b[..n], 0.62), part(&b[n..], 1.0));
    let (h, mut x) = (one.size().y.max(two.size().y), c.x - (one.size().x + up.size().x + two.size().x) / 2.0);
    for (g, y) in [(one, -h / 2.0), (up, -h * 0.55), (two, -h / 2.0)] { let w = g.size().x; p.galley(pos2(x, c.y + y), g, color); x += w; }
}

const STANDARD: [&[&str]; 6] = [&["MC", "MR", "M+", "M−"], &["AC", "(", ")", "⌫"], &["%", "√", "x²", "÷"], &["7", "8", "9", "×"], &["4", "5", "6", "−"], &["1", "2", "3", "+"]];
const LAST: &[&str] = &["±", "0", ".", "="];
const SCIENCE: [&[&str]; 9] = [
    &["2nd", "MC", "MR", "M+", "M−"], &["sin", "cos", "tan", "π", "e"], &["ln", "log", "x^y", "√", "x²"], &["n!", "1/x", "|x|", "mod", "EE"],
    &["(", ")", ";", "AC", "⌫"], &["7", "8", "9", "%", "÷"], &["4", "5", "6", "ans", "×"], &["1", "2", "3", "avg", "−"], &["±", "0", ".", "=", "+"]];
const SECOND: [&[&str]; 9] = [
    &["2nd", "MC", "MR", "M+", "M−"], &["sin^−1", "cos^−1", "tan^−1", "sinh", "cosh"], &["e^x", "10^x", "^y√x", "^3√x", "x³"], &["log2", "nCr", "nPr", "gcd", "lcm"],
    &["(", ")", ";", "AC", "⌫"], &["7", "8", "9", "%", "÷"], &["4", "5", "6", "median", "×"], &["1", "2", "3", "stdev", "−"], &["±", "0", ".", "=", "+"]];
const BITS: [&[&str]; 6] = [
    &["AND", "OR", "XOR", "NOT", "<<", ">>"], &["A", "B", "(", ")", "AC", "⌫"], &["C", "D", "7", "8", "9", "÷"], &["E", "F", "4", "5", "6", "×"], &["mod", "±", "1", "2", "3", "−"], &["", "", "0", "", "=", "+"]];

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.updates.asking() && !self.about { self.keys(&ctx); }
        self.updates.tick(&ctx);
        self.about_page(&ctx);
        let all = ctx.content_rect();
        ui.painter().rect_filled(all, 0.0, BG);
        let wide = all.width() >= WIDE;
        let mut r = all.shrink(8.0);
        if wide {
            let w = (all.width() * 0.36).min(380.0);
            self.past(ui, Rect::from_min_max(pos2(r.right() - w, r.top()), r.max));
            r.max.x -= w + 8.0;
        }
        self.top(ui, Rect::from_min_size(r.min, vec2(r.width(), 34.0)), wide);
        let mut y = r.top() + 38.0;
        let h = (r.height() * if self.mode == Mode::Standard { 0.24 } else { 0.17 }).clamp(92.0, 170.0);
        self.display(ui, Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), h)));
        y += h + 4.0;
        let below = Rect::from_min_max(pos2(r.left(), y), r.max);
        if self.show_history && !wide { return self.past(ui, below); }
        match self.mode {
            Mode::Standard => { let mut rows = STANDARD.to_vec(); rows.push(LAST); self.pad(ui, below, &rows) }
            Mode::Scientific => {
                let mut x = r.left();
                if let Some(a) = Self::chips(ui, &mut x, y, &[(Angle::Deg, "Degrees"), (Angle::Rad, "Radians"), (Angle::Grad, "Gradians")], self.env.angle) { self.env.angle = a; self.save(); }
                let b = Rect::from_min_max(pos2(r.right() - 84.0, y), pos2(r.right(), y + 24.0));
                let resp = ui.interact(b, ui.scope_id().with("constants"), Sense::click());
                ui.painter().text(b.center(), Align2::CENTER_CENTER, "Constants", FontId::proportional(12.5), if resp.hovered() { TEXT } else { DIM });
                egui::Popup::menu(&resp).show(|ui| {
                    for (name, v, unit) in CONSTANTS {
                        if ui.button(name).on_hover_text(format!("{v} {unit}")).clicked() { self.type_in(&if v.contains(['e', '-']) { format!("({v})") } else { v.to_string() }); }
                    }
                });
                self.pad(ui, Rect::from_min_max(pos2(r.left(), y + 30.0), r.max), if self.second { &SECOND } else { &SCIENCE });
            }
            Mode::Programmer => { let y = self.programmer(ui, below); self.pad(ui, Rect::from_min_max(pos2(r.left(), y), r.max), &BITS) }
        }
    }
}
