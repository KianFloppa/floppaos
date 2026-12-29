//! The pictures of the emoji, out of the system's own emoji font. The file is only looked into, not loaded: it has 10 MB.
use harfrust::{Buffer, Direction, Font as Face, GlyphId, ShapeOptions, ShapePlan, ShaperFont, font::{Blob, glyph::bitmap::Pixels}};
use std::sync::Arc;

/// The letters: the same file as the rest of the desktop, so it is in memory already
pub fn letters(ctx: &egui::Context) {
    const PLACES: [&str; 4] = ["/usr/share/fonts/noto/NotoSans-Regular.ttf", "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", "/usr/share/fonts/google-noto/NotoSans-Regular.ttf", "/usr/share/fonts/TTF/DejaVuSans.ttf"];
    let Some(map) = PLACES.iter().find_map(|p| unsafe { memmap2::Mmap::map(&std::fs::File::open(p).ok()?) }.ok()) else { return };
    let mut f = egui::FontDefinitions::empty();
    // needed as long as the program runs
    f.font_data.insert("letters".into(), Arc::new(egui::FontData::from_static(Box::leak(Box::new(map)))));
    for kind in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        f.families.insert(kind, vec!["letters".into()]);
    }
    ctx.set_fonts(f);
}

pub struct Font {
    face: Face,
    plan: ShapePlan,
}

impl Font {
    pub fn load() -> Option<Self> {
        const PLACES: [&str; 4] = ["/usr/share/fonts/noto/NotoColorEmoji.ttf", "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf", "/usr/share/fonts/noto-emoji/NotoColorEmoji.ttf", "/usr/share/fonts/google-noto-color-emoji-fonts/NotoColorEmoji.ttf"];
        let file = PLACES.iter().find_map(|p| std::fs::File::open(p).ok())?;
        // an update puts a new file in its place and leaves this one as it is
        let data: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(unsafe { memmap2::Mmap::map(&file) }.ok()?);
        let face = Face::new(Blob::from(data), 0)?;
        let plan = ShapePlan::new(&face, Direction::LeftToRight, None, None, &[]);
        Some(Font { face, plan })
    }

    /// The glyph for a whole emoji, None when this font has none (then it would be several pictures side by side)
    fn glyph(&self, shaper: &ShaperFont, b: &mut Buffer, e: &str) -> Option<GlyphId> {
        b.clear();
        b.push_str(e);
        b.set_direction(Direction::LeftToRight);
        harfrust::shape(shaper, b, ShapeOptions::new().plan(Some(&self.plan))).ok()?;
        let mut ids = b.glyph_infos().iter().zip(b.glyph_positions()).filter(|(i, p)| i.glyph_id != 0 && p.x_advance != 0).map(|(i, _)| i.glyph_id);
        let id = ids.next()?;
        ids.next().is_none().then_some(GlyphId::new(id))
    }

    /// Keeps the ones that this font has a picture for
    pub fn keep(&self, all: &mut Vec<crate::list::Emoji>) {
        let (shaper, mut b) = (ShaperFont::new(&self.face), Buffer::new());
        all.retain(|e| self.glyph(&shaper, &mut b, e.plain).is_some());
    }

    /// As large as fits into `side` pixels
    pub fn picture(&self, e: &str, side: usize) -> Option<egui::ColorImage> {
        let id = self.glyph(&ShaperFont::new(&self.face), &mut Buffer::new(), e)?;
        let Pixels::Png(data) = self.face.bitmap_strikes().select_bitmap(id, None)?.pixels() else { return None };
        let mut i = image::load_from_memory(data).ok()?.to_rgba8();
        // first times alpha, then smaller: otherwise the edges get dark
        for p in i.pixels_mut() {
            let a = p.0[3] as u16;
            p.0[..3].iter_mut().for_each(|c| *c = ((*c as u16 * a + 127) / 255) as u8);
        }
        let by = side as f32 / i.width().max(i.height()) as f32;
        let small = |n: u32| ((n as f32 * by).round() as u32).max(1);
        let i = image::imageops::resize(&i, small(i.width()), small(i.height()), image::imageops::FilterType::CatmullRom);
        Some(egui::ColorImage::from_rgba_premultiplied([i.width() as usize, i.height() as usize], &i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_emoji_has_a_picture() {
        let Some(f) = Font::load() else { return eprintln!("no emoji font here") };
        let mut all = crate::list::all();
        let before = all.len();
        let t = std::time::Instant::now();
        f.keep(&mut all);
        eprintln!("{before} looked up in {:?}", t.elapsed());
        // the newest ones may be newer than the font
        assert!(before - all.len() < 40, "{} without", before - all.len());
        let t = std::time::Instant::now();
        for e in ["😀", "❤️", "👋🏿", "👨‍👩‍👧", "🇩🇪", "🏴‍☠️"] {
            assert!(f.picture(e, 60).is_some_and(|p| p.width() == 60), "{e}");
        }
        eprintln!("6 pictures in {:?}", t.elapsed());
        assert!(f.picture("😀😀", 60).is_none() && f.picture("a", 60).is_none());
    }
}
