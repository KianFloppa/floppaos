//! FloppaOS emoji picker (Win + .): search, the ones used last, and a click puts it into the text.
mod font;
mod insert;
mod list;

use egui::{Color32, CornerRadius, Key, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, pos2, vec2};
use floppa_window::emoji::Font;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const BACK: Color32 = Color32::from_rgb(0x0B, 0x0B, 0x0D);
const RAISED: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x20);
const HOVER: Color32 = Color32::from_rgb(0x2C, 0x2C, 0x33);
const INK: Color32 = Color32::from_rgb(0xEE, 0xEE, 0xF1);
const DIM: Color32 = Color32::from_rgb(0x9C, 0x9C, 0xA6);
const ACCENT: Color32 = Color32::from_rgb(0xFF, 0x9F, 0x2E);
const ACROSS: usize = 9;
const CELL: f32 = 44.0;
const SIZE: [f32; 2] = [ACROSS as f32 * CELL + 28.0, 430.0];

struct App {
    all: Vec<list::Emoji>,
    font: Option<Font>,
    pictures: HashMap<(String, usize), Option<TextureHandle>>,
    used: list::Used,
    search: String,
    /// 0 = used last, then GROUPS
    tab: usize,
    chosen: usize,
    /// several with Shift, or the one
    out: String,
    result: Rc<RefCell<String>>,
    tones_of: Option<(usize, Pos2)>,
    had_focus: bool,
    made: usize,
}

impl App {
    fn new(ctx: &egui::Context, result: Rc<RefCell<String>>) -> Self {
        font::letters(ctx);
        ctx.set_theme(egui::Theme::Dark);
        ctx.all_styles_mut(|s| {
            s.visuals.panel_fill = BACK;
            s.visuals.extreme_bg_color = RAISED;
            s.visuals.override_text_color = Some(INK);
            s.visuals.selection.stroke = Stroke::new(1.0, ACCENT);
            s.spacing.scroll = egui::style::ScrollStyle::thin();
            s.interaction.selectable_labels = false;
        });
        let font = Font::load();
        let mut all = list::all();
        if let Some(f) = &font {
            let mut has = f.has(all.iter().map(|e| e.plain)).into_iter();
            all.retain(|_| has.next().unwrap_or(true));
        }
        let used = list::Used::load();
        App { all, font, pictures: HashMap::new(), tab: usize::from(used.last.is_empty()), used, search: String::new(), chosen: 0, out: String::new(), result, tones_of: None, had_focus: false, made: 0 }
    }

    fn draw(&mut self, ui: &Ui, e: &str, r: Rect) {
        // made exactly as large as it is shown. A few new ones for each picture on the screen, so it never stutters
        let scale = ui.pixels_per_point();
        let key = (e.to_string(), (r.width() * scale).round() as usize);
        if !self.pictures.contains_key(&key) {
            if self.made >= 24 {
                ui.ctx().request_repaint();
                return;
            }
            self.made += 1;
            let t = self.font.as_ref().and_then(|f| f.picture(e, key.1)).map(|p| ui.ctx().load_texture(e, p, egui::TextureOptions::LINEAR));
            self.pictures.insert(key.clone(), t);
        }
        match &self.pictures[&key] {
            Some(t) => {
                let s = t.resolution_vec2() / scale;
                let at = ((r.center() - s / 2.0).to_vec2() * scale).round() / scale;
                ui.painter().image(t.id(), Rect::from_min_size(at.to_pos2(), s), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            _ => drop(ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "?", egui::FontId::proportional(16.0), DIM)),
        }
    }

    fn take(&mut self, ctx: &egui::Context, e: &str) {
        self.used.add(e);
        self.used.save();
        self.out.push_str(e);
        if !ctx.input(|i| i.modifiers.shift) {
            self.close(ctx);
        }
    }

    fn close(&mut self, ctx: &egui::Context) {
        *self.result.borrow_mut() = std::mem::take(&mut self.out);
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

impl floppa_window::App for App {
    fn ui(&mut self, root: &mut Ui) {
        let ctx = root.ctx().clone();
        self.made = 0;
        // a click somewhere else closes it, like every menu
        let focus = ctx.input(|i| i.focused);
        if self.had_focus && !focus {
            return self.close(&ctx);
        }
        self.had_focus |= focus;
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
            if self.tones_of.take().is_none() {
                self.out.clear();
                return self.close(&ctx);
            }
        }
        // ---- what is shown
        let searching = !self.search.trim().is_empty();
        let shown: Vec<(Option<usize>, String)> = if searching {
            list::find(&self.all, &self.search).into_iter().map(|i| (Some(i), self.all[i].with(self.used.tone).to_string())).collect()
        } else if self.tab == 0 {
            self.used.last.iter().map(|e| (None, e.clone())).collect()
        } else {
            let g = list::GROUPS[self.tab - 1].0;
            self.all.iter().enumerate().filter(|(_, e)| e.group == g).map(|(i, e)| (Some(i), e.with(self.used.tone).to_string())).collect()
        };
        // ---- keys: the arrows walk through the pictures, everything else is the search
        let mut step = 0i64;
        ctx.input_mut(|i| {
            let none = egui::Modifiers::NONE;
            for (k, by) in [(Key::ArrowDown, ACROSS as i64), (Key::ArrowUp, -(ACROSS as i64)), (Key::ArrowRight, 1), (Key::ArrowLeft, -1)] {
                if i.consume_key(none, k) {
                    step += by;
                }
            }
            for (m, by) in [(egui::Modifiers::SHIFT, list::GROUPS.len()), (none, 1)] {
                if i.consume_key(m, Key::Tab) {
                    self.tab = (self.tab + by) % (list::GROUPS.len() + 1);
                    self.chosen = 0;
                    self.search.clear();
                }
            }
        });
        let last = shown.len().saturating_sub(1);
        self.chosen = (self.chosen as i64 + step).clamp(0, last as i64) as usize;
        let enter = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter) || i.consume_key(egui::Modifiers::SHIFT, Key::Enter));

        egui::CentralPanel::default().frame(egui::Frame::new().fill(BACK).inner_margin(12.0).stroke(Stroke::new(1.0, HOVER)).corner_radius(CornerRadius::same(12))).show(root, |ui| {
            let field = ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search, in English or German").desired_width(f32::INFINITY).margin(vec2(12.0, 8.0)).font(egui::FontId::proportional(15.0)));
            if field.changed() {
                self.chosen = 0;
            }
            field.request_focus();
            ui.add_space(6.0);
            // ---- the groups
            let mut to = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let w = ui.available_width() / (list::GROUPS.len() + 1) as f32;
                for n in 0..=list::GROUPS.len() {
                    let (r, resp) = ui.allocate_exact_size(vec2(w, 34.0), Sense::click());
                    let on = !searching && self.tab == n;
                    if resp.hovered() || on {
                        ui.painter().rect_filled(r.shrink(1.0), 8.0, if resp.hovered() { HOVER } else { RAISED });
                    }
                    if on {
                        ui.painter().hline(r.center().x - 8.0..=r.center().x + 8.0, r.bottom() - 2.0, Stroke::new(2.0, ACCENT));
                    }
                    if n == 0 {
                        // a clock
                        let (c, s) = (r.center(), Stroke::new(1.6, if on { INK } else { DIM }));
                        ui.painter().circle_stroke(c, 8.0, s);
                        ui.painter().line_segment([c, c - vec2(0.0, 5.0)], s);
                        ui.painter().line_segment([c, c + vec2(4.0, 1.5)], s);
                    } else {
                        self.draw(ui, list::GROUPS[n - 1].2, Rect::from_center_size(r.center(), vec2(20.0, 20.0)));
                    }
                    if resp.on_hover_text(if n == 0 { "Used last" } else { list::GROUPS[n - 1].1 }).clicked() {
                        to = Some(n);
                    }
                }
            });
            if let Some(n) = to {
                (self.tab, self.chosen) = (n, 0);
                self.search.clear();
            }
            ui.add_space(4.0);
            // ---- the pictures
            let foot = 40.0;
            let mut under = None;
            let mut took = None;
            egui::ScrollArea::vertical().id_salt((self.tab, searching)).auto_shrink(false).max_height(ui.available_height() - foot).show_rows(ui, CELL - ui.spacing().item_spacing.y, shown.len().div_ceil(ACROSS), |ui, rows| {
                let cell = ui.available_width() / ACROSS as f32;
                for row in rows {
                    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), CELL - ui.spacing().item_spacing.y), Sense::hover());
                    for n in row * ACROSS..((row + 1) * ACROSS).min(shown.len()) {
                        let r = Rect::from_min_size(line.min + vec2((n % ACROSS) as f32 * cell, 0.0), vec2(cell, line.height()));
                        let resp = ui.interact(r, ui.scope_id().with(("e", n)), Sense::click());
                        if resp.hovered() || n == self.chosen {
                            ui.painter().rect_filled(r.shrink(1.0), 8.0, if resp.hovered() { HOVER } else { RAISED });
                        }
                        if n == self.chosen {
                            ui.painter().rect_stroke(r.shrink(1.0), 8.0, Stroke::new(1.5, ACCENT), StrokeKind::Inside);
                        }
                        self.draw(ui, &shown[n].1, Rect::from_center_size(r.center(), vec2(30.0, 30.0)));
                        if resp.hovered() {
                            under = Some(n);
                        }
                        if resp.clicked() {
                            took = Some(n);
                        }
                        if resp.secondary_clicked() && let Some(i) = shown[n].0.filter(|i| !self.all[*i].tones.is_empty()) {
                            self.tones_of = Some((i, r.left_top()));
                        }
                    }
                }
            });
            if shown.is_empty() {
                ui.painter().text(ui.max_rect().center(), egui::Align2::CENTER_CENTER, if searching { "Nothing found" } else { "Nothing used yet" }, egui::FontId::proportional(14.0), DIM);
            }
            // ---- the name below
            let n = under.unwrap_or(self.chosen);
            let bottom = Rect::from_min_max(pos2(ui.max_rect().left(), ui.max_rect().bottom() - foot + 6.0), ui.max_rect().max);
            let says = match shown.get(n) {
                _ if !self.out.is_empty() => format!("{} chosen. A click without Shift puts them in", self.out.chars().filter(|c| !matches!(*c, '\u{200D}' | '\u{FE0F}')).count()),
                Some((i, e)) => {
                    let known = i.map(|i| &self.all[i]).or_else(|| self.all.iter().find(|x| x.plain == e || x.tones.iter().any(|t| t == e)));
                    known.map_or(String::new(), |k| { let mut c = k.name.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() })
                }
                None => String::new(),
            };
            ui.painter().text(bottom.left_center(), egui::Align2::LEFT_CENTER, says, egui::FontId::proportional(13.0), DIM);
            if enter && let Some(t) = shown.get(self.chosen) {
                took = Some(self.chosen);
                let _ = t;
            }
            if let Some(n) = took {
                let e = shown[n].1.clone();
                self.take(&ctx, &e);
            }
        });
        // ---- skin tones, with a right click
        if let Some((i, at)) = self.tones_of {
            let mut done = false;
            let area = egui::Area::new(egui::Id::unique("tones")).order(egui::Order::Foreground).fixed_pos(pos2(at.x.min(ctx.content_rect().right() - 6.0 * 40.0 - 20.0), at.y - 50.0)).show(&ctx, |ui| {
                egui::Frame::new().fill(RAISED).corner_radius(10.0).stroke(Stroke::new(1.0, HOVER)).inner_margin(6.0).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for t in 0..6 {
                            let (r, resp) = ui.allocate_exact_size(vec2(40.0, 38.0), Sense::click());
                            if resp.hovered() || self.used.tone == t {
                                ui.painter().rect_filled(r, 8.0, HOVER);
                            }
                            let e = self.all[i].with(t);
                            self.draw(ui, e, Rect::from_center_size(r.center(), vec2(28.0, 28.0)));
                            if resp.clicked() {
                                // it stays the tone for all of them
                                self.used.tone = t;
                                self.take(&ctx, e);
                                done = true;
                            }
                        }
                    });
                    ui.label(RichText::new("Stays for all of them").size(11.0).color(DIM));
                });
            });
            if done || ctx.input(|i| i.pointer.primary_pressed()) && !area.response.contains_pointer() {
                self.tones_of = None;
            }
        }
    }
}

fn main() {
    // for the test in a real desktop, without the window
    if let [_, how, text] = std::env::args().collect::<Vec<_>>().as_slice() && how == "--insert" {
        return insert::insert(text);
    }
    let result = Rc::new(RefCell::new(String::new()));
    let window = egui::ViewportBuilder::default().with_app_id("floppaos-emoji").with_title("Emoji").with_inner_size(SIZE).with_resizable(false).with_decorations(false).with_transparent(true).with_always_on_top();
    let r = result.clone();
    if let Err(e) = floppa_window::run(window, |ctx, _| Ok(App::new(ctx, r))) {
        eprintln!("the window could not be opened: {e}");
    }
    let text = result.take();
    if !text.is_empty() {
        insert::insert(&text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_emoji_has_a_picture() {
        let Some(f) = Font::load() else { return eprintln!("no emoji font here") };
        let all = list::all();
        let gone: Vec<&str> = f.has(all.iter().map(|e| e.plain)).iter().zip(&all).filter(|(h, _)| !**h).map(|(_, e)| e.plain).collect();
        // the newest ones may be newer than the font
        assert!(gone.len() < 40, "{} without: {gone:?}", gone.len());
    }

    /// Draws it without a window. With PICTURES=<folder> the pictures are kept
    #[test]
    fn draws() {
        for (name, scale, search) in [("groups", 1.0f32, ""), ("search", 1.0, "heart"), ("large", 2.0, "")] {
            let size = SIZE.map(|n| (n * scale) as usize);
            let px = floppa_window::picture(size, scale, |ctx| {
                let mut a = App::new(ctx, Default::default());
                (a.search, a.tab) = (search.into(), 1);
                a
            }, 8);
            assert_eq!(px[0] >> 24, 0, "the corners are round");
            assert!(px.iter().filter(|p| **p >> 24 == 255).count() > px.len() * 9 / 10);
            assert!(px.iter().collect::<std::collections::HashSet<_>>().len() > 1000, "no pictures");
            if let Ok(to) = std::env::var("PICTURES") {
                let raw: Vec<u8> = px.iter().flat_map(|p| { let [b, g, r, a] = p.to_le_bytes(); [r, g, b, a] }).collect();
                image::save_buffer(format!("{to}/{name}.png"), &raw, size[0] as u32, size[1] as u32, image::ColorType::Rgba8).unwrap();
            }
        }
    }
}
