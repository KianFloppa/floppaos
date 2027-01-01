// SPDX-License-Identifier: GPL-3.0-or-later
//! Drawing: boxes, icons, text. Everything is said in the units of the desktop, the scale makes pixels of it.
use crate::theme::Theme;
use ab_glyph::{Font, FontRef, ScaleFont};
use resvg::tiny_skia::{FillRule, FilterQuality, Paint, PathBuilder, Pixmap, PixmapPaint, Transform};
use std::collections::HashMap;

pub type Rgba = [u8; 4];
pub const INK: Rgba = [242, 242, 242, 255];
pub const DIM: Rgba = [160, 160, 160, 255];

/// Fonts lie on the disk and are only looked at where a letter is needed
pub struct Fonts { all: Vec<FontRef<'static>>, of: HashMap<char, usize> }
fn open(f: &str, index: u32) -> Option<FontRef<'static>> {
    let f = std::fs::File::open(f).ok()?;
    let n = f.metadata().ok()?.len() as usize;
    // SAFETY: the whole file, only for reading, and it stays until the program ends
    let b = unsafe {
        let p = libc::mmap(std::ptr::null_mut(), n, libc::PROT_READ, libc::MAP_PRIVATE, std::os::fd::AsRawFd::as_raw_fd(&f), 0);
        if p == libc::MAP_FAILED { return None }
        std::slice::from_raw_parts(p.cast::<u8>(), n)
    };
    FontRef::try_from_slice_and_index(b, index).ok()
}
fn ask(what: &str) -> Option<FontRef<'static>> {
    let o = std::process::Command::new("fc-match").args(["-f", "%{file}\n%{index}", what]).output().ok()?;
    let t = String::from_utf8(o.stdout).ok()?;
    let (f, i) = t.split_once('\n')?;
    open(f, i.trim().parse::<u32>().unwrap_or(0) & 0xffff)
}
impl Fonts {
    pub fn new(family: &str) -> Option<Fonts> { Some(Fonts { all: vec![ask(&format!("{family}:regular")).or_else(|| ask("sans"))?], of: HashMap::new() }) }
    /// Which font has this letter. Asked for once for each that the usual one does not have
    fn with(&mut self, c: char) -> usize {
        if self.all[0].glyph_id(c).0 != 0 || c.is_control() { return 0 }
        if let Some(n) = self.of.get(&c) { return *n }
        let n = self.all.iter().position(|f| f.glyph_id(c).0 != 0).or_else(|| { let f = ask(&format!("sans:charset={:x}", c as u32))?; (f.glyph_id(c).0 != 0).then(|| { self.all.push(f); self.all.len() - 1 }) }).unwrap_or(0);
        self.of.insert(c, n);
        n
    }
    pub fn wide(&mut self, t: &str, size: f32) -> f32 { t.chars().map(|c| { let n = self.with(c); let f = self.all[n].as_scaled(self.all[n].pt_to_px_scale(size * 0.75).unwrap_or(size.into())); f.h_advance(f.glyph_id(c)) }).sum() }
    /// A font for one weight, the first of these that is there
    pub fn heavy(names: &str, weight: u16) -> Option<Fonts> {
        let w = match weight { ..=200 => "extralight", ..=300 => "light", ..=400 => "regular", _ => "demibold" };
        let mut f = names.split(',').find_map(|n| { let o = std::process::Command::new("fc-match").args(["-f", "%{family}", n]).output().ok()?; (n == "sans" || n == "monospace" || String::from_utf8_lossy(&o.stdout).contains(n)).then(|| ask(&format!("{n}:{w}"))).flatten() })?;
        // one file with all weights
        ab_glyph::VariableFont::set_variation(&mut f, b"wght", weight.into());
        Some(Fonts { all: vec![f], of: HashMap::new() })
    }
    /// How far the letters go up from their line, and how high a line is
    pub fn line(&self, size: f32) -> (f32, f32) { let f = self.all[0].as_scaled(self.all[0].pt_to_px_scale(size * 0.75).unwrap_or(size.into())); (f.ascent(), f.ascent() - f.descent()) }
    /// even: every digit takes as much room as the others
    pub fn wide_as(&mut self, t: &str, size: f32, even: bool) -> f32 { if !even { return self.wide(t, size) } let n = self.wide("0", size); t.chars().map(|c| if c.is_ascii_digit() { n } else { self.wide(&c.to_string(), size) }).sum() }
    /// As much of it as fits
    pub fn cut(&mut self, t: &str, size: f32, most: f32) -> String {
        if self.wide(t, size) <= most { return t.into() }
        let mut l: Vec<char> = t.chars().take(400).collect();
        while !l.is_empty() && self.wide(&l.iter().collect::<String>(), size) + self.wide("...", size) > most { l.pop(); }
        l.iter().collect::<String>().trim_end().to_string() + "..."
    }
}

pub struct Canvas<'a> { pub p: Pixmap, pub s: f32, pub fonts: &'a mut Fonts, pub theme: &'a mut Theme }
impl Canvas<'_> {
    pub fn shape(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgba) {
        let (x, y, w, h) = (x * self.s, y * self.s, w * self.s, h * self.s);
        let r = (r * self.s).min(w / 2.0).min(h / 2.0);
        if w <= 0.0 || h <= 0.0 { return }
        let (mut b, k) = (PathBuilder::new(), r * 0.448);
        b.move_to(x + r, y); b.line_to(x + w - r, y); b.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
        b.line_to(x + w, y + h - r); b.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
        b.line_to(x + r, y + h); b.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
        b.line_to(x, y + r); b.cubic_to(x, y + k, x + k, y, x + r, y); b.close();
        let mut p = Paint { anti_alias: true, ..Paint::default() };
        p.set_color_rgba8(c[0], c[1], c[2], c[3]);
        if let Some(b) = b.finish() { self.p.fill_path(&b, &p, FillRule::Winding, Transform::identity(), None) }
    }
    /// Only the edge of a box
    pub fn ring(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgba) {
        let e = (self.s.round().max(1.0)) / self.s;
        let mut p = Paint { anti_alias: true, ..Paint::default() };
        p.set_color_rgba8(c[0], c[1], c[2], c[3]);
        let (x, y, w, h, r, k) = ((x + e / 2.0) * self.s, (y + e / 2.0) * self.s, (w - e) * self.s, (h - e) * self.s, r * self.s, r * self.s * 0.448);
        let mut b = PathBuilder::new();
        b.move_to(x + r, y); b.line_to(x + w - r, y); b.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
        b.line_to(x + w, y + h - r); b.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
        b.line_to(x + r, y + h); b.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
        b.line_to(x, y + r); b.cubic_to(x, y + k, x + k, y, x + r, y); b.close();
        if let Some(b) = b.finish() { self.p.stroke_path(&b, &p, &resvg::tiny_skia::Stroke { width: e * self.s, ..Default::default() }, Transform::identity(), None) }
    }
    /// A box with a thin edge, as all our panels have
    pub fn panel(&mut self, w: f32, h: f32) { let e = 1.0 / self.s.max(1.0) * self.s.round().max(1.0); self.shape(0.0, 0.0, w, h, 10.0, [58, 58, 58, 255]); self.shape(e, e, w - 2.0 * e, h - 2.0 * e, 9.0, [12, 12, 12, 255]) }
    pub fn icon(&mut self, name: &str, x: f32, y: f32, size: f32, alpha: f32) -> bool {
        let n = (size * self.s).round() as u32;
        let Some(i) = self.theme.icon(name, n) else { return false };
        self.p.draw_pixmap((x * self.s).round() as i32, (y * self.s).round() as i32, i.as_ref(), &PixmapPaint { opacity: alpha, ..PixmapPaint::default() }, Transform::identity(), None);
        true
    }
    /// A picture of a window, as big as it can be in this box
    pub fn film(&mut self, i: &Pixmap, x: f32, y: f32, w: f32, h: f32) {
        let k = (w * self.s / i.width() as f32).min(h * self.s / i.height() as f32);
        let (dx, dy) = ((w * self.s - i.width() as f32 * k) / 2.0, (h * self.s - i.height() as f32 * k) / 2.0);
        self.p.draw_pixmap(0, 0, i.as_ref(), &PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() }, Transform::from_row(k, 0.0, 0.0, k, x * self.s + dx, y * self.s + dy), None);
    }
    /// middle: 0 begins at x, 0.5 is centred there, 1 ends there. y: the line the letters stand on
    pub fn text(&mut self, t: &str, size: f32, x: f32, y: f32, middle: f32, c: Rgba) { self.write(t, size, x, y, middle, c, false) }
    pub fn arrow(&mut self, x: f32, y: f32, u: f32, up: bool, c: Rgba) {
        let (w, h, k) = (u * 0.8, u * 1.1, (u / 8.0).max(1.5));
        let f = |v: f32| (y + if up { h - v } else { v }) * self.s;
        let mut b = PathBuilder::new();
        let (m, tip) = ((x + w / 2.0) * self.s, h * 0.84);
        b.move_to(m, f(h * 0.14)); b.line_to(m, f(tip));
        b.move_to(m - u * 0.3 * self.s, f(tip - u * 0.3)); b.line_to(m, f(tip)); b.line_to(m + u * 0.3 * self.s, f(tip - u * 0.3));
        let mut p = Paint { anti_alias: true, ..Paint::default() };
        p.set_color_rgba8(c[0], c[1], c[2], c[3]);
        let s = resvg::tiny_skia::Stroke { width: k * self.s, line_cap: resvg::tiny_skia::LineCap::Round, line_join: resvg::tiny_skia::LineJoin::Round, ..Default::default() };
        if let Some(b) = b.finish() { self.p.stroke_path(&b, &p, &s, Transform::identity(), None) }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn write(&mut self, t: &str, size: f32, x: f32, y: f32, middle: f32, c: Rgba, even: bool) {
        let size = size * self.s;
        let zero = if even { self.fonts.wide("0", size) } else { 0.0 };
        let mut at = x * self.s - if middle > 0.0 { self.fonts.wide_as(t, size, even) * middle } else { 0.0 };
        let (w, h, base) = (self.p.width() as i32, self.p.height() as i32, (y * self.s).round());
        for l in t.chars() {
            let n = self.fonts.with(l);
            let f = self.fonts.all[n].as_scaled(self.fonts.all[n].pt_to_px_scale(size * 0.75).unwrap_or(size.into()));
            let mut g = f.scaled_glyph(l);
            g.position = ab_glyph::point(at, base);
            let own = f.h_advance(g.id);
            if even && l.is_ascii_digit() { g.position.x += (zero - own) / 2.0; at += zero } else { at += own }
            let Some(o) = f.outline_glyph(g) else { continue };
            let (left, top) = (o.px_bounds().min.x as i32, o.px_bounds().min.y as i32);
            let data = self.p.data_mut();
            o.draw(|gx, gy, a| {
                let (px, py) = (left + gx as i32, top + gy as i32);
                if a <= 0.0 || !(0..w).contains(&px) || !(0..h).contains(&py) { return }
                // light letters on black look too thin with plain numbers
                let a = a.min(1.0).powf(0.8) * f32::from(c[3]) / 255.0;
                let d = &mut data[((py * w + px) * 4) as usize..][..4];
                for i in 0..3 { d[i] = (f32::from(d[i]) * (1.0 - a) + f32::from(c[i]) * a) as u8 }
                d[3] = (f32::from(d[3]) * (1.0 - a) + 255.0 * a) as u8;
            });
        }
    }
}
