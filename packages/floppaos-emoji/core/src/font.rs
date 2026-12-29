//! The letters of the window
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
