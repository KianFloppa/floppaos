#![allow(dead_code)]
//! Colors, small drawn icons and buttons

use egui::{Color32, Painter, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};

pub const BACK: Color32 = Color32::from_rgb(0x0A, 0x0A, 0x0C);
pub const PANEL: Color32 = Color32::from_rgb(0x14, 0x14, 0x17);
pub const RAISED: Color32 = Color32::from_rgb(0x20, 0x20, 0x25);
pub const HOVER: Color32 = Color32::from_rgb(0x2C, 0x2C, 0x33);
pub const LINE: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x30);
pub const INK: Color32 = Color32::from_rgb(0xEE, 0xEE, 0xF1);
pub const DIM: Color32 = Color32::from_rgb(0x9C, 0x9C, 0xA6);
pub const ACCENT: Color32 = Color32::from_rgb(0xFF, 0xC8, 0x3D);
pub const VIDEO: Color32 = Color32::from_rgb(0x23, 0x4B, 0x5C);
pub const SOUND: Color32 = Color32::from_rgb(0x2B, 0x4F, 0x3A);
pub const STILL: Color32 = Color32::from_rgb(0x4B, 0x3A, 0x5E);
pub const TEXT: Color32 = Color32::from_rgb(0x5E, 0x46, 0x1E);
/// from here on yellow, from here on red (1 = the most a video can hold)
pub const LOUD: f32 = 0.7;
pub const TOO_LOUD: f32 = 0.95;
pub const WARN: Color32 = Color32::from_rgb(0xFF, 0xD2, 0x3D);
pub const GOOD: Color32 = Color32::from_rgb(0x55, 0xC9, 0x84);
pub const BAD: Color32 = Color32::from_rgb(0xFF, 0x6B, 0x5E);

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Play,
    Pause,
    Start,
    End,
    Cut,
    Trash,
    Undo,
    Redo,
    Magnet,
    Snap,
    Eye,
    Speaker,
    Plus,
    Minus,
    Left,
    Right,
    Fit,
    Copy,
    Paste,
    Twice,
}

pub fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        let v = &mut s.visuals;
        v.panel_fill = PANEL;
        v.window_fill = PANEL;
        v.extreme_bg_color = Color32::from_rgb(0x0D, 0x0D, 0x10);
        v.override_text_color = Some(INK);
        v.window_stroke = Stroke::new(1.0, LINE);
        v.selection.bg_fill = Color32::from_rgb(0x6B, 0x52, 0x10);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        v.widgets.inactive.weak_bg_fill = RAISED;
        v.widgets.inactive.bg_fill = RAISED;
        v.widgets.hovered.weak_bg_fill = HOVER;
        v.widgets.hovered.bg_fill = HOVER;
        v.widgets.active.weak_bg_fill = HOVER;
        s.spacing.window_margin = egui::Margin::same(14);
        s.spacing.item_spacing = vec2(8.0, 7.0);
        s.spacing.button_padding = vec2(11.0, 6.0);
        s.spacing.interact_size.y = 28.0;
        s.interaction.selectable_labels = false;
        for (style, size) in [(egui::TextStyle::Body, 14.0), (egui::TextStyle::Button, 14.0), (egui::TextStyle::Small, 12.0), (egui::TextStyle::Heading, 17.0), (egui::TextStyle::Monospace, 13.0)] {
            if let Some(f) = s.text_styles.get_mut(&style) {
                f.size = size;
            }
        }
    });
}

pub fn icon(p: &Painter, c: Pos2, r: f32, what: Icon, color: Color32) {
    let s = Stroke::new((r / 5.5).max(1.3), color);
    let at = |x: f32, y: f32| pos2(c.x + x * r, c.y + y * r);
    let line = |a: (f32, f32), b: (f32, f32)| {
        p.line_segment([at(a.0, a.1), at(b.0, b.1)], s);
    };
    let fill = |pts: &[(f32, f32)]| {
        p.add(egui::Shape::convex_polygon(pts.iter().map(|q| at(q.0, q.1)).collect(), color, Stroke::NONE));
    };
    let arc = |m: (f32, f32), k: f32, a: f32, b: f32| {
        let pts = (0..=14).map(|i| {
            let t = (a + (b - a) * i as f32 / 14.0).to_radians();
            at(m.0 + k * t.cos(), m.1 + k * t.sin())
        }).collect();
        p.add(egui::Shape::line(pts, s));
    };
    match what {
        Icon::Play => fill(&[(-0.6, -0.9), (0.95, 0.0), (-0.6, 0.9)]),
        Icon::Pause => {
            fill(&[(-0.7, -0.85), (-0.2, -0.85), (-0.2, 0.85), (-0.7, 0.85)]);
            fill(&[(0.2, -0.85), (0.7, -0.85), (0.7, 0.85), (0.2, 0.85)]);
        }
        Icon::Start | Icon::Left => {
            fill(&[(0.7, -0.75), (0.7, 0.75), (-0.45, 0.0)]);
            if what == Icon::Start {
                line((-0.7, -0.75), (-0.7, 0.75));
            }
        }
        Icon::End | Icon::Right => {
            fill(&[(-0.7, -0.75), (0.45, 0.0), (-0.7, 0.75)]);
            if what == Icon::End {
                line((0.7, -0.75), (0.7, 0.75));
            }
        }
        Icon::Cut => {
            line((0.0, -1.0), (0.0, 1.0));
            line((-0.95, -0.55), (-0.4, -0.55));
            line((-0.95, 0.55), (-0.4, 0.55));
            line((-0.95, -0.55), (-0.95, 0.55));
            line((0.95, -0.55), (0.4, -0.55));
            line((0.95, 0.55), (0.4, 0.55));
            line((0.95, -0.55), (0.95, 0.55));
        }
        Icon::Trash => {
            line((-0.85, -0.6), (0.85, -0.6));
            line((-0.3, -0.95), (0.3, -0.95));
            line((-0.62, -0.6), (-0.5, 0.95));
            line((0.62, -0.6), (0.5, 0.95));
            line((-0.5, 0.95), (0.5, 0.95));
        }
        Icon::Undo | Icon::Redo => {
            let k = if what == Icon::Undo { 1.0 } else { -1.0 };
            line((-0.9 * k, -0.25), (0.25 * k, -0.25));
            line((-0.9 * k, -0.25), (-0.45 * k, -0.7));
            line((-0.9 * k, -0.25), (-0.45 * k, 0.2));
            if k > 0.0 { arc((0.25, 0.25), 0.5, -90.0, 90.0) } else { arc((-0.25, 0.25), 0.5, 90.0, 270.0) }
            line((0.25 * k, 0.75), (-0.3 * k, 0.75));
        }
        Icon::Magnet => {
            arc((0.0, 0.05), 0.75, 0.0, 180.0);
            line((-0.75, 0.05), (-0.75, -0.85));
            line((0.75, 0.05), (0.75, -0.85));
            line((-1.0, -0.4), (-0.5, -0.4));
            line((0.5, -0.4), (1.0, -0.4));
        }
        Icon::Snap => {
            line((0.0, -1.0), (0.0, 1.0));
            fill(&[(-0.95, -0.4), (-0.25, 0.0), (-0.95, 0.4)]);
            fill(&[(0.95, -0.4), (0.25, 0.0), (0.95, 0.4)]);
        }
        Icon::Eye => {
            arc((0.0, 0.75), 1.2, -140.0, -40.0);
            arc((0.0, -0.75), 1.2, 40.0, 140.0);
            p.circle_filled(c, r * 0.32, color);
        }
        Icon::Speaker => {
            fill(&[(-0.9, -0.35), (-0.5, -0.35), (-0.5, 0.35), (-0.9, 0.35)]);
            fill(&[(-0.5, -0.35), (0.0, -0.8), (0.0, 0.8), (-0.5, 0.35)]);
            arc((0.05, 0.0), 0.45, -50.0, 50.0);
            arc((0.05, 0.0), 0.85, -50.0, 50.0);
        }
        Icon::Copy | Icon::Twice => {
            let b = |x: f32, y: f32| {
                let q = [(x, y), (x + 1.2, y), (x + 1.2, y + 1.3), (x, y + 1.3)];
                (0..4).for_each(|i| line(q[i], q[(i + 1) % 4]));
            };
            b(-0.35, -0.35);
            line((-0.95, -0.95), (0.3, -0.95));
            line((-0.95, -0.95), (-0.95, 0.4));
            if what == Icon::Twice {
                line((-0.05, 0.3), (0.55, 0.3));
                line((0.25, 0.0), (0.25, 0.6));
            } else {
                line((-0.95, 0.4), (-0.7, 0.4));
                line((0.3, -0.95), (0.3, -0.7));
            }
        }
        Icon::Paste => {
            line((-0.75, -0.7), (-0.75, 0.95));
            line((-0.75, 0.95), (0.75, 0.95));
            line((0.75, 0.95), (0.75, -0.7));
            line((-0.75, -0.7), (0.75, -0.7));
            fill(&[(-0.38, -1.0), (0.38, -1.0), (0.38, -0.4), (-0.38, -0.4)]);
            line((-0.35, 0.05), (0.35, 0.05));
            line((-0.35, 0.45), (0.35, 0.45));
        }
        Icon::Plus => {
            line((-0.75, 0.0), (0.75, 0.0));
            line((0.0, -0.75), (0.0, 0.75));
        }
        Icon::Minus => line((-0.75, 0.0), (0.75, 0.0)),
        Icon::Fit => {
            line((-0.95, -0.7), (-0.95, 0.7));
            line((0.95, -0.7), (0.95, 0.7));
            line((-0.65, 0.0), (0.65, 0.0));
            line((-0.65, 0.0), (-0.35, -0.3));
            line((-0.65, 0.0), (-0.35, 0.3));
            line((0.65, 0.0), (0.35, -0.3));
            line((0.65, 0.0), (0.35, 0.3));
        }
    }
}

/// A square button with an icon; `on`: Some(true) is a switch that is on, None is no switch
pub fn button(ui: &mut Ui, what: Icon, size: f32, on: Option<bool>, works: bool, says: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), if works { Sense::click() } else { Sense::hover() });
    let hot = works && resp.hovered();
    if hot || on == Some(true) {
        ui.painter().rect_filled(r, 6.0, if hot { HOVER } else { RAISED });
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0, ACCENT), egui::StrokeKind::Inside);
    }
    let color = if !works { Color32::from_rgb(0x4A, 0x4A, 0x52) } else if on == Some(true) { ACCENT } else if on == Some(false) { DIM } else { INK };
    icon(ui.painter(), r.center(), size * 0.27, what, color);
    if on == Some(false) && matches!(what, Icon::Eye | Icon::Speaker) {
        let k = size * 0.27;
        ui.painter().line_segment([r.center() + vec2(-k, k), r.center() + vec2(k, -k)], Stroke::new(1.6, BAD));
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, works, says));
    resp.on_hover_text(says)
}

/// The one button that matters
pub fn main_button(ui: &mut Ui, says: &str, works: bool) -> Response {
    ui.add_enabled(works, egui::Button::new(egui::RichText::new(says).color(Color32::from_rgb(0x1A, 0x14, 0x02)).strong()).fill(ACCENT).min_size(vec2(84.0, 30.0)))
}

/// A part of a texture that fills the rectangle without being pulled out of shape
pub fn cover(size: Vec2, r: Rect) -> Rect {
    let (a, b) = (size.x / size.y.max(1.0), r.width() / r.height().max(1.0));
    let k = if a > b { vec2(b / a, 1.0) } else { vec2(1.0, a / b) };
    Rect::from_center_size(pos2(0.5, 0.5), k)
}

/// 1:02.35
pub fn time(frames: i64, fps: u32) -> String {
    let f = frames.max(0);
    let (s, rest) = (f / fps as i64, f % fps as i64);
    let hundred = rest * 100 / fps as i64;
    if s >= 3600 { format!("{}:{:02}:{:02}.{hundred:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}.{hundred:02}", s / 60, s % 60) }
}
