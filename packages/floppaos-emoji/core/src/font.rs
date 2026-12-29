//! The pictures of the emoji, out of the system's own emoji font.
use rustybuzz::{Face, UnicodeBuffer};

pub struct Font(Face<'static>);

impl Font {
    pub fn load() -> Option<Self> {
        const PLACES: [&str; 4] = ["/usr/share/fonts/noto/NotoColorEmoji.ttf", "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf", "/usr/share/fonts/noto-emoji/NotoColorEmoji.ttf", "/usr/share/fonts/google-noto-color-emoji-fonts/NotoColorEmoji.ttf"];
        let data = PLACES.iter().find_map(|p| std::fs::read(p).ok())?;
        // it lives as long as the program
        Some(Font(Face::from_slice(Vec::leak(data), 0)?))
    }

    /// The glyph for a whole emoji, None when this font has none (then it would be several pictures side by side)
    fn glyph(&self, e: &str) -> Option<rustybuzz::ttf_parser::GlyphId> {
        let mut b = UnicodeBuffer::new();
        b.push_str(e);
        let out = rustybuzz::shape(&self.0, &[], b);
        let mut ids = out.glyph_infos().iter().zip(out.glyph_positions()).filter(|(i, p)| i.glyph_id != 0 && p.x_advance != 0).map(|(i, _)| i.glyph_id);
        let id = ids.next()?;
        ids.next().is_none().then_some(rustybuzz::ttf_parser::GlyphId(id as u16))
    }

    pub fn has(&self, e: &str) -> bool {
        self.glyph(e).is_some()
    }

    pub fn picture(&self, e: &str) -> Option<egui::ColorImage> {
        let i = self.0.glyph_raster_image(self.glyph(e)?, u16::MAX)?;
        let i = image::load_from_memory(i.data).ok()?.to_rgba8();
        // drawn at about 30 points: half the size is enough also for big screens, and a quarter of the memory
        let i = image::imageops::resize(&i, i.width() / 2, i.height() / 2, image::imageops::FilterType::Triangle);
        Some(egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_emoji_has_a_picture() {
        let Some(f) = Font::load() else { return eprintln!("no emoji font here") };
        let all = crate::list::all();
        let gone: Vec<&str> = all.iter().filter(|e| !f.has(e.plain)).map(|e| e.plain).collect();
        // the newest ones may be newer than the font
        assert!(gone.len() < 40, "{} without: {gone:?}", gone.len());
        for e in ["😀", "❤️", "👋🏿", "👨‍👩‍👧", "🇩🇪", "🏴‍☠️"] {
            assert!(f.picture(e).is_some_and(|p| p.width() > 40), "{e}");
        }
        assert!(!f.has("😀😀") && !f.has("a"));
    }
}
