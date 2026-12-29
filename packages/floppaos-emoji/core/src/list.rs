//! Which emoji there are, how they are found, and the ones used last.
use std::path::PathBuf;

pub struct Emoji {
    pub group: usize,
    pub plain: &'static str,
    /// light to dark, or empty
    pub tones: Vec<&'static str>,
    pub name: &'static str,
    /// English and German, the German name with a = in front
    words: &'static str,
}

/// name, and the emoji that stands for it; the numbers in emoji.txt
pub const GROUPS: [(usize, &str, &str); 9] = [
    (0, "Smileys", "😀"), (1, "People", "👋"), (3, "Animals and nature", "🐱"), (4, "Food", "🍕"), (5, "Travel", "🚗"),
    (6, "Activities", "🎮"), (7, "Things", "💡"), (8, "Symbols", "❤️"), (9, "Flags", "🏁"),
];

pub fn all() -> Vec<Emoji> {
    include_str!("emoji.txt").lines().filter_map(|l| {
        let mut p = l.split('\t');
        Some(Emoji { group: p.next()?.parse().ok()?, plain: p.next()?, tones: p.next()?.split_whitespace().collect(), name: p.next()?, words: p.next()? })
    }).collect()
}

impl Emoji {
    /// tone: 0 yellow, 1 to 5 light to dark
    pub fn with(&self, tone: usize) -> &'static str {
        if tone == 0 { self.plain } else { self.tones.get(tone - 1).copied().unwrap_or(self.plain) }
    }
}

/// The best ones first: the name itself, a word of it, another word for it, somewhere inside
pub fn find(all: &[Emoji], text: &str) -> Vec<usize> {
    let text = text.trim().trim_matches(':').to_lowercase().replace('_', " ");
    let parts: Vec<&str> = text.split_whitespace().collect();
    if parts.is_empty() {
        return vec![];
    }
    let rank = |e: &Emoji| -> Option<u32> {
        let name = e.name.to_lowercase();
        let german = e.words.split(", ").find_map(|w| w.strip_prefix('=')).unwrap_or("");
        parts.iter().map(|p| {
            let starts = |t: &str| t.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(p));
            let names = |f: &dyn Fn(&str) -> bool| f(&name) || f(german);
            if names(&|n| n == *p) { Some(0) }
            else if names(&|n| n.split_whitespace().any(|w| w == *p)) { Some(1) }
            else if names(&|n| n.starts_with(p)) { Some(2) }
            else if e.words.split(", ").any(|w| w == *p) { Some(3) }
            else if names(&starts) { Some(4) }
            else if starts(e.words) { Some(5) }
            else if p.len() > 2 && (name.contains(p) || e.words.contains(p)) { Some(7) }
            else { None }
        }).sum::<Option<u32>>()
    };
    let mut v: Vec<(u32, usize)> = all.iter().enumerate().filter_map(|(i, e)| Some((rank(e)?, i))).collect();
    v.sort();
    v.into_iter().map(|x| x.1).collect()
}

/// The used ones, newest first, and the skin tone
#[derive(Default, PartialEq, Debug)]
pub struct Used {
    pub tone: usize,
    pub last: Vec<String>,
}

const KEEP: usize = 36;

impl Used {
    fn file() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/state")))?;
        Some(base.join("floppaos/emoji"))
    }
    fn read(t: &str) -> Self {
        let mut l = t.lines();
        let tone = l.next().and_then(|t| t.parse().ok()).filter(|t| *t < 6).unwrap_or(0);
        Used { tone, last: l.filter(|e| !e.is_empty() && e.len() < 64).take(KEEP).map(String::from).collect() }
    }
    fn write(&self) -> String {
        format!("{}\n{}\n", self.tone, self.last.join("\n"))
    }
    pub fn load() -> Self {
        Self::file().and_then(|f| std::fs::read_to_string(f).ok()).map(|t| Self::read(&t)).unwrap_or_default()
    }
    pub fn save(&self) {
        if let Some(f) = Self::file() {
            let _ = std::fs::create_dir_all(f.parent().unwrap()).and_then(|()| std::fs::write(f, self.write()));
        }
    }
    pub fn add(&mut self, e: &str) {
        self.last.retain(|o| o != e);
        self.last.insert(0, e.into());
        self.last.truncate(KEEP);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_list() {
        let a = all();
        assert!(a.len() > 1800, "{}", a.len());
        for g in GROUPS {
            assert!(a.iter().filter(|e| e.group == g.0).count() > 50, "{}", g.1);
            assert!(a.iter().any(|e| e.plain == g.2), "{}", g.1);
        }
        assert!(a.iter().all(|e| e.tones.is_empty() || e.tones.len() == 5));
        let hand = a.iter().find(|e| e.plain == "👋").unwrap();
        assert_eq!((hand.with(0), hand.with(5)), ("👋", "👋🏿"));
        assert_eq!(a.iter().find(|e| e.plain == "🍕").unwrap().with(3), "🍕");
    }
    #[test]
    fn finding() {
        let a = all();
        let first = |t: &str| find(&a, t).first().map(|i| a[*i].plain).unwrap_or("");
        let has = |t: &str, e: &str| find(&a, t).iter().take(12).any(|i| a[*i].plain == e);
        assert_eq!((first("pizza"), first("skull"), first("fire")), ("🍕", "💀", "🔥"));
        assert_eq!((first("hund"), first("feuer"), first("katze"), first("sonne")), ("🐕", "🔥", "🐈", "☀️"));
        assert!(has("lachen", "😂") && has("herz", "❤️") && has("katze", "🐱") && has("germany", "🇩🇪") && has("deutschland", "🇩🇪"));
        assert!(has(":thumbs_up:", "👍️") || has(":thumbs_up:", "👍"));
        assert!(find(&a, "  ").is_empty() && find(&a, "xqzw").is_empty());
    }
    #[test]
    fn what_was_used() {
        let mut u = Used { tone: 3, last: vec![] };
        for i in 0..50 { u.add(&format!("e{i}")); }
        u.add("e20");
        assert_eq!((u.last.len(), u.last[0].as_str(), u.last[1].as_str(), u.last.iter().filter(|e| *e == "e20").count()), (KEEP, "e20", "e49", 1));
        assert_eq!(Used::read(&u.write()), u);
        assert_eq!(Used::read("9\n"), Used::default());
    }
}
