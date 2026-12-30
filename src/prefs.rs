//! What is remembered: a small text file, one "key=value" per line.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Caret { Block, Beam, Line }

#[derive(Clone, PartialEq, Debug)]
pub struct Prefs {
    pub size: f32,
    pub font: String,
    pub caret: Caret,
    pub blink: bool,
    pub lines: usize,
    pub scheme: usize,
    /// Ctrl+C copies while something is marked and Ctrl+V pastes, as on Windows
    pub easy_copy: bool,
    pub copy_marked: bool,
    pub ask_close: bool,
}
impl Default for Prefs {
    fn default() -> Prefs { Prefs { size: 14.0, font: String::new(), caret: Caret::Block, blink: true, lines: 10_000, scheme: 0, easy_copy: true, copy_marked: false, ask_close: true } }
}

const CARETS: [(Caret, &str); 3] = [(Caret::Block, "block"), (Caret::Beam, "beam"), (Caret::Line, "line")];

impl Prefs {
    pub fn write(&self) -> String {
        format!("size={}\nfont={}\ncaret={}\nblink={}\nlines={}\nscheme={}\neasy_copy={}\ncopy_marked={}\nask_close={}\n", self.size, self.font, CARETS.iter().find(|c| c.0 == self.caret).map_or("", |c| c.1), self.blink, self.lines, SCHEMES[self.scheme].name, self.easy_copy, self.copy_marked, self.ask_close)
    }
    pub fn read(text: &str) -> Prefs {
        let mut p = Prefs::default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            match k {
                "size" => p.size = v.parse().ok().filter(|s: &f32| s.is_finite()).unwrap_or(p.size).clamp(6.0, 48.0),
                "font" => p.font = v.into(),
                "caret" => p.caret = CARETS.iter().find(|c| c.1 == v).map_or(p.caret, |c| c.0),
                "blink" => p.blink = v == "true",
                "lines" => p.lines = v.parse().unwrap_or(p.lines).min(1_000_000),
                "scheme" => p.scheme = SCHEMES.iter().position(|s| s.name == v).unwrap_or(0),
                "easy_copy" => p.easy_copy = v == "true",
                "copy_marked" => p.copy_marked = v == "true",
                "ask_close" => p.ask_close = v == "true",
                _ => {}
            }
        }
        p
    }
    pub fn load() -> Prefs { Prefs::read(&std::fs::read_to_string(dir().join("settings.txt")).unwrap_or_default()) }
    pub fn save(&self) {
        let (d, t) = (dir(), dir().join("settings.new"));
        if std::fs::create_dir_all(&d).is_ok() && std::fs::write(&t, self.write()).is_ok() { let _ = std::fs::rename(t, d.join("settings.txt")); }
    }
}

pub fn dir() -> PathBuf {
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) { var("APPDATA").unwrap_or_else(std::env::temp_dir).join("FloppaTerminal") }
    else { var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config"))).unwrap_or_else(std::env::temp_dir).join("floppa-terminal") }
}

pub struct Scheme { pub name: &'static str, pub back: u32, pub text: u32, pub caret: u32, pub sixteen: [u32; 16] }
pub const SCHEMES: [Scheme; 4] = [
    Scheme { name: "Floppa Black", back: 0x000000, text: 0xE8E8E8, caret: 0xE06C4C, sixteen: [0x1E1E22, 0xF0524F, 0x5FC46B, 0xE5B73B, 0x4C8DF0, 0xC678DD, 0x3FBFCB, 0xD0D0D4, 0x6B6B74, 0xFF7B72, 0x85E08F, 0xFFD866, 0x79AEFF, 0xDDA0F0, 0x6FDDE6, 0xFFFFFF] },
    Scheme { name: "Soft Grey", back: 0x17181C, text: 0xD6D8DE, caret: 0xD6D8DE, sixteen: [0x24262C, 0xE06C75, 0x98C379, 0xDDB66A, 0x61A5E8, 0xBF7AD6, 0x56B6C2, 0xB4B8C2, 0x646A78, 0xF08890, 0xB2D998, 0xEFCB85, 0x84BDF4, 0xD398E6, 0x7ACDD7, 0xF2F3F6] },
    Scheme { name: "Green Screen", back: 0x000000, text: 0x4AF078, caret: 0x4AF078, sixteen: [0x0A1A0E, 0xF0524F, 0x4AF078, 0xD8E05A, 0x3FA0C8, 0xA88CE0, 0x4AD8B8, 0xB8E8C4, 0x3A6B48, 0xFF7B72, 0x8CFFA8, 0xF0F78A, 0x74C8E8, 0xC8B0F4, 0x84F0D8, 0xE8FFEE] },
    Scheme { name: "Paper", back: 0xFAFAF7, text: 0x26282C, caret: 0xC2492A, sixteen: [0x26282C, 0xC22F2F, 0x2B8038, 0x946800, 0x2460C0, 0x8B3FA8, 0x0F7A88, 0xC8C8C4, 0x6E7076, 0xD94848, 0x3A9A48, 0xAD7D10, 0x3D7AE0, 0xA45AC2, 0x1F94A3, 0xFFFFFF] },
];

pub const FONTS: [(&str, &str, &str); 9] = [
    ("Noto Sans Mono", "noto/NotoSansMono-Regular.ttf", "noto/NotoSansMono-Bold.ttf"), ("Noto Sans Mono", "truetype/noto/NotoSansMono-Regular.ttf", "truetype/noto/NotoSansMono-Bold.ttf"),
    ("Cascadia Mono", "CascadiaMono.ttf", ""), ("Consolas", "consola.ttf", "consolab.ttf"),
    ("JetBrains Mono", "TTF/JetBrainsMono-Regular.ttf", "TTF/JetBrainsMono-Bold.ttf"), ("DejaVu Sans Mono", "TTF/DejaVuSansMono.ttf", "TTF/DejaVuSansMono-Bold.ttf"), ("DejaVu Sans Mono", "truetype/dejavu/DejaVuSansMono.ttf", "truetype/dejavu/DejaVuSansMono-Bold.ttf"),
    ("Liberation Mono", "liberation/LiberationMono-Regular.ttf", "liberation/LiberationMono-Bold.ttf"), ("Liberation Mono", "truetype/liberation/LiberationMono-Regular.ttf", "truetype/liberation/LiberationMono-Bold.ttf"),
];
pub fn font_file(f: &str) -> Option<PathBuf> {
    let p = Path::new(if cfg!(windows) { "C:\\Windows\\Fonts" } else { "/usr/share/fonts" }).join(f);
    (!f.is_empty() && p.is_file()).then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let p = Prefs { size: 17.5, font: "Consolas".into(), caret: Caret::Beam, blink: false, lines: 500, scheme: 2, easy_copy: false, copy_marked: true, ask_close: false };
        assert_eq!(Prefs::read(&p.write()), p);
        assert_eq!(Prefs::read("size=NaN\nlines=x\nscheme=?\nrubbish"), Prefs::default());
    }
}
