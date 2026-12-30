// SPDX-License-Identifier: GPL-3.0-or-later
//! What the players say about themselves (MPRIS2), and which one is shown. Everything in here comes from other programs, web pages too:
//! words are cut and cleaned, numbers are checked.

use dbus::arg::{ArgType, Iter};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::time::Instant;

pub const PREFIX: &str = "org.mpris.MediaPlayer2.";

/// Any value of D-Bus, without its exact kind of number
#[derive(Debug, Clone, PartialEq)]
pub enum V {
    Nothing,
    Yes(bool),
    Num(f64),
    Text(String),
    List(Vec<V>),
    Map(HashMap<String, V>),
}

static NOTHING: V = V::Nothing;

impl V {
    pub fn read(i: &mut Iter) -> V { V::deep(i, 0) }
    fn deep(i: &mut Iter, depth: u8) -> V {
        if depth > 8 {
            return V::Nothing;
        }
        match i.arg_type() {
            ArgType::Variant => i.recurse(ArgType::Variant).map_or(V::Nothing, |mut i| V::deep(&mut i, depth + 1)),
            ArgType::Boolean => V::Yes(i.get().unwrap_or(false)),
            ArgType::String => V::Text(i.get().unwrap_or_default()),
            ArgType::ObjectPath => V::Text(i.get::<dbus::Path>().map(|p| p.to_string()).unwrap_or_default()),
            ArgType::Byte => V::Num(i.get::<u8>().unwrap_or(0).into()),
            ArgType::Int16 => V::Num(i.get::<i16>().unwrap_or(0).into()),
            ArgType::UInt16 => V::Num(i.get::<u16>().unwrap_or(0).into()),
            ArgType::Int32 => V::Num(i.get::<i32>().unwrap_or(0).into()),
            ArgType::UInt32 => V::Num(i.get::<u32>().unwrap_or(0).into()),
            ArgType::Int64 => V::Num(i.get::<i64>().unwrap_or(0) as f64),
            ArgType::UInt64 => V::Num(i.get::<u64>().unwrap_or(0) as f64),
            ArgType::Double => V::Num(i.get::<f64>().filter(|n| n.is_finite()).unwrap_or(0.0)),
            t @ (ArgType::Array | ArgType::Struct) => {
                let Some(mut inside) = i.recurse(t) else { return V::Nothing };
                if inside.arg_type() == ArgType::DictEntry {
                    let mut all = HashMap::new();
                    while let Some(mut e) = inside.recurse(ArgType::DictEntry) {
                        let k = V::deep(&mut e, depth + 1).text().to_string();
                        e.next();
                        all.insert(k, V::deep(&mut e, depth + 1));
                        inside.next();
                    }
                    return V::Map(all);
                }
                let mut all = vec![];
                while inside.arg_type() != ArgType::Invalid {
                    all.push(V::deep(&mut inside, depth + 1));
                    inside.next();
                }
                V::List(all)
            }
            _ => V::Nothing,
        }
    }
    pub fn text(&self) -> &str { if let V::Text(t) = self { t } else { "" } }
    pub fn num(&self) -> f64 { if let V::Num(n) = self { *n } else { 0.0 } }
    pub fn yes(&self) -> bool { *self == V::Yes(true) }
    pub fn at(&self, key: &str) -> &V { if let V::Map(m) = self { m.get(key).unwrap_or(&NOTHING) } else { &NOTHING } }
    /// One word or many: some players send the artist as a plain word
    fn words(&self) -> String {
        match self {
            V::List(l) => l.iter().map(V::text).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", "),
            v => v.text().into(),
        }
    }
}

/// Words from outside: one line, not too long, without signs that turn the text around or cannot be seen
pub fn clean(t: &str) -> String {
    let bad = |c: char| c.is_control() || matches!(c, '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}' | '\u{2028}' | '\u{2029}');
    let one: String = t.chars().take(1200).map(|c| if bad(c) { ' ' } else { c }).collect();
    let mut out: String = one.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect();
    out.truncate(out.trim_end().len());
    out
}

/// "%20" and the like
pub fn plain(t: &str) -> Vec<u8> {
    let (b, mut out, mut i) = (t.as_bytes(), vec![], 0);
    while i < b.len() {
        let hex = |n: usize| b.get(n).and_then(|c| (*c as char).to_digit(16));
        match (b[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (c, ..) => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Status {
    #[default]
    Stopped,
    Paused,
    Playing,
}

impl Status {
    pub fn word(self) -> &'static str { ["stopped", "paused", "playing"][self as usize] }
}

#[derive(Debug, Default)]
pub struct Player {
    pub name: String,
    pub icon: String,
    pub pid: u32,
    /// the address of the program on D-Bus
    pub owner: String,
    /// both answers are there
    pub loaded: bool,
    pub props: HashMap<String, V>,
    /// where it was, and when that was: from then on it is only counted
    pub pos: Option<(f64, Instant)>,
}

/// What we look at; everything else is thrown away and wakes nobody
const WANTED: [&str; 19] = ["Identity", "DesktopEntry", "CanRaise", "CanQuit", "PlaybackStatus", "LoopStatus", "Shuffle", "Rate", "MinimumRate", "MaximumRate", "Volume", "Metadata",
    "CanControl", "CanSeek", "CanGoNext", "CanGoPrevious", "CanPlay", "CanPause", "Position"];

/// Did something change, and does the position have to be asked again?
#[derive(Debug, Default, PartialEq)]
pub struct News {
    pub new: bool,
    pub ask: bool,
}

impl Player {
    pub fn get(&self, key: &str) -> &V { self.props.get(key).unwrap_or(&NOTHING) }
    fn meta(&self, key: &str) -> &V { self.get("Metadata").at(key) }

    pub fn put(&mut self, new: V, now: Instant) -> News {
        let V::Map(new) = new else { return News::default() };
        let (mut n, track, moves) = (News::default(), self.track().to_string(), (self.status(), self.rate()));
        let told = new.get("Position").map(|p| p.num());
        // what it was until now was counted with the old speed
        let was = self.position(now);
        for (k, v) in new {
            if !WANTED.contains(&k.as_str()) || k == "Position" {
                continue;
            }
            if self.props.get(&k) != Some(&v) {
                match k.as_str() {
                    "Identity" => self.name = clean(v.text()),
                    "DesktopEntry" => self.icon = crate::icon(v.text()),
                    _ => {}
                }
                self.props.insert(k, v);
                n.new = true;
            }
        }
        let other = self.track() != track;
        if let Some(p) = told {
            // some say it every second: nobody has to hear that everything is as expected
            n.new |= other || (p - was).abs() > 1_500_000.0;
            self.pos = Some((p, now));
        } else if other || moves != (self.status(), self.rate()) {
            self.pos = Some((if other || self.status() == Status::Stopped { 0.0 } else { was }, now));
            n.ask = true;
        }
        n
    }
    pub fn at(&mut self, pos: f64, now: Instant) { self.pos = Some((pos.max(0.0), now)); }

    pub fn status(&self) -> Status {
        match self.get("PlaybackStatus").text() {
            "Playing" => Status::Playing,
            "Paused" => Status::Paused,
            _ => Status::Stopped,
        }
    }
    pub fn rate(&self) -> f64 { if let V::Num(n) = self.get("Rate") && *n > 0.0 { *n } else { 1.0 } }
    pub fn length(&self) -> f64 { self.meta("mpris:length").num().clamp(0.0, 3.6e12) }
    /// Counted, never asked again and again
    pub fn position(&self, now: Instant) -> f64 {
        let Some((p, at)) = self.pos else { return 0.0 };
        let p = if self.status() == Status::Playing { p + now.saturating_duration_since(at).as_micros() as f64 * self.rate() } else { p };
        if self.length() > 0.0 { p.min(self.length()) } else { p }
    }
    pub fn track(&self) -> &str { self.meta("mpris:trackid").text() }
    pub fn art(&self) -> &str { self.meta("mpris:artUrl").text() }
    /// The program that this one only speaks for (KDE's extension for browsers says it)
    pub fn stands_for(&self) -> u32 { self.meta("kde:pid").num() as u32 }

    /// The end of the address: the name of the file, or the folder it is in
    fn address(&self, back: usize) -> String {
        let url = self.meta("xesam:url").text().split(['?', '#']).next().unwrap_or("");
        clean(&String::from_utf8_lossy(&plain(url.rsplit('/').nth(back).unwrap_or(""))))
    }
    pub fn title(&self) -> String {
        let t = clean(self.meta("xesam:title").text());
        if t.is_empty() { self.address(0) } else { t }
    }
    pub fn artist(&self) -> String {
        let a = clean(&self.meta("xesam:artist").words());
        if a.is_empty() { clean(&self.meta("xesam:albumArtist").words()) } else { a }
    }
    pub fn album(&self) -> String {
        let a = clean(self.meta("xesam:album").text());
        if a.is_empty() && self.meta("xesam:url").text().starts_with("file:///") { self.address(1) } else { a }
    }
    /// Only when it can be controlled at all
    pub fn can(&self, what: &str) -> bool {
        match what {
            "CanRaise" | "CanQuit" => self.get(what).yes(),
            "Stop" => self.get("CanControl").yes() && self.status() != Status::Stopped,
            _ => self.get("CanControl").yes() && (what == "CanControl" || self.get(what).yes()),
        }
    }
    /// Is there anything to see or to press? A browser that has played once stays in the list without a word
    pub fn there(&self) -> bool { self.status() == Status::Playing || self.status() == Status::Paused && (!self.title().is_empty() || self.can("CanPlay")) }

    /// "position" is left out of what counts as new
    pub fn view(&self, now: Instant) -> Value {
        let (lo, hi) = (self.get("MinimumRate").num(), self.get("MaximumRate").num());
        json!({
            "name": self.name, "icon": self.icon, "status": self.status().word(), "there": self.there(),
            "title": self.title(), "artist": self.artist(), "album": self.album(),
            "length": (self.length() / 1000.0) as i64, "position": (self.position(now) / 1000.0) as i64, "rate": self.rate(),
            "slowest": if lo > 0.0 { lo } else { 1.0 }, "fastest": if hi > 0.0 { hi } else { 1.0 },
            "volume": if let V::Num(n) = self.get("Volume") && self.can("CanControl") { json!((n.clamp(0.0, 10.0) * 100.0).round()) } else { Value::Null },
            "shuffle": if let V::Yes(b) = self.get("Shuffle") && self.can("CanControl") { json!(b) } else { Value::Null },
            "loop": match self.get("LoopStatus").text() {
                _ if !self.can("CanControl") => Value::Null,
                "" => Value::Null,
                "Track" => json!("track"),
                "Playlist" => json!("playlist"),
                _ => json!("none"),
            },
            "can": {
                "play": self.can("CanPlay"), "pause": self.can("CanPause"), "stop": self.can("Stop"), "next": self.can("CanGoNext"), "previous": self.can("CanGoPrevious"),
                "seek": self.can("CanSeek") && self.length() > 0.0, "raise": self.can("CanRaise"), "quit": self.can("CanQuit"),
            },
        })
    }
}

/// All players in the order they came
#[derive(Default)]
pub struct All {
    pub list: Vec<(String, Player)>,
    /// chosen by hand
    pub picked: Option<String>,
    /// who it is when nobody chose
    auto: Option<String>,
}

impl All {
    pub fn find(&mut self, key: &str) -> Option<&mut Player> { self.list.iter_mut().find(|p| p.0 == key).map(|p| &mut p.1) }
    /// Without doubles: a browser that KDE's extension speaks for already
    pub fn shown(&self) -> Vec<&(String, Player)> {
        let doubles: Vec<u32> = self.list.iter().map(|p| p.1.stands_for()).filter(|p| *p > 0).collect();
        self.list.iter().filter(|p| p.1.loaded && !p.1.name.is_empty()).filter(|p| p.1.stands_for() > 0 || p.1.pid == 0 || !doubles.contains(&p.1.pid)).collect()
    }
    /// The one that plays stays; when it pauses it stays too, until another one plays
    pub fn decide(&mut self) {
        let shown = self.shown();
        let of = |k: &Option<String>| shown.iter().find(|p| Some(&p.0) == k.as_ref());
        let now = of(&self.auto);
        let new = if now.is_some_and(|p| p.1.status() == Status::Playing) { now } else {
            shown.iter().find(|p| p.1.status() == Status::Playing).or(now.filter(|p| p.1.there())).or(shown.iter().find(|p| p.1.there())).or(now).or(shown.first())
        };
        let (new, gone) = (new.map(|p| p.0.clone()), of(&self.picked).is_none());
        self.auto = new;
        if gone {
            self.picked = None;
        }
    }
    pub fn now(&self) -> Option<&(String, Player)> {
        let key = self.picked.as_ref().or(self.auto.as_ref())?;
        self.list.iter().find(|p| p.0 == *key)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::time::Duration;
    pub fn map(l: &[(&str, V)]) -> V { V::Map(l.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()) }
    pub fn t(s: &str) -> V { V::Text(s.into()) }
    fn yes(k: &'static str) -> (&'static str, V) { (k, V::Yes(true)) }
    fn song(title: &str, id: &str) -> V { map(&[("xesam:title", t(title)), ("mpris:trackid", t(id)), ("mpris:length", V::Num(200e6)), ("xesam:artist", V::List(vec![t("A"), t("B")]))]) }
    fn player(status: &str, name: &str) -> Player {
        let mut p = Player { loaded: true, ..Default::default() };
        p.put(map(&[("Identity", t(name)), ("PlaybackStatus", t(status)), ("Metadata", song("Song", "/1")), yes("CanControl"), yes("CanPlay"), yes("CanSeek")]), Instant::now());
        p
    }

    #[test]
    fn words_from_outside() {
        assert_eq!(clean("  a\n\tb\u{202e}c \u{0}"), "a b c");
        assert_eq!(clean(&"x".repeat(5000)).len(), 300);
        assert_eq!(clean("<b>Fat</b>"), "<b>Fat</b>");     // shown as it is
        assert_eq!(plain("a%20b%zz%4"), b"a b%zz%4");
    }

    #[test]
    fn counts_the_time() {
        let (mut p, s) = (player("Playing", "P"), Instant::now());
        p.at(10e6, s);
        assert_eq!(p.position(s + Duration::from_secs(5)), 15e6);
        assert_eq!(p.position(s + Duration::from_secs(900)), 200e6);                        // not over the end
        // twice as fast from second 5 on
        let n = p.put(map(&[("Rate", V::Num(2.0))]), s + Duration::from_secs(5));
        assert!(n.new && n.ask);
        assert_eq!(p.position(s + Duration::from_secs(10)), 25e6);
        p.put(map(&[("PlaybackStatus", t("Paused"))]), s + Duration::from_secs(10));
        assert_eq!(p.position(s + Duration::from_secs(60)), 25e6);
        // a new song starts at the beginning
        assert!(p.put(map(&[("Metadata", song("Other", "/2"))]), s + Duration::from_secs(61)).ask);
        assert_eq!(p.position(s + Duration::from_secs(61)), 0.0);
        // the same thing once more is no news, and neither is a position that was expected
        assert_eq!(p.put(map(&[("Metadata", song("Other", "/2")), ("Position", V::Num(1.0)), ("Unknown", V::Num(1.0))]), s), News::default());
        assert!(p.put(map(&[("Position", V::Num(50e6))]), s).new);
        assert_eq!(p.view(s)["position"], 50000);
    }

    #[test]
    fn what_is_shown() {
        let mut p = player("Playing", "VLC");
        let v = p.view(Instant::now());
        assert_eq!((v["title"].as_str(), v["artist"].as_str(), v["length"].as_i64()), (Some("Song"), Some("A, B"), Some(200_000)));
        assert!(v["volume"].is_null() && v["shuffle"].is_null() && v["loop"].is_null() && v["can"]["seek"] == true && v["can"]["next"] == false && v["can"]["stop"] == true);
        // no title: the name of the file, and its folder as the album
        p.put(map(&[("Metadata", map(&[("xesam:url", t("file:///home/t/My%20Music/One%20song.mp3")), ("xesam:artist", t("Alone"))])), ("Volume", V::Num(0.5)), ("LoopStatus", t("Track")), ("Shuffle", V::Yes(false))]), Instant::now());
        let v = p.view(Instant::now());
        assert_eq!((v["title"].as_str(), v["album"].as_str(), v["artist"].as_str()), (Some("One song.mp3"), Some("My Music"), Some("Alone")));
        assert!(v["volume"] == 50.0 && v["loop"] == "track" && v["shuffle"] == false && v["can"]["seek"] == false);
        // nothing may be pressed when it cannot be controlled
        p.put(map(&[("CanControl", V::Yes(false))]), Instant::now());
        let v = p.view(Instant::now());
        assert!(v["volume"].is_null() && v["can"]["play"] == false && v["can"]["stop"] == false);
        // a browser after its last video
        let mut b = Player::default();
        b.put(map(&[("Identity", t("Browser")), ("PlaybackStatus", t("Stopped")), yes("CanPlay"), yes("CanControl")]), Instant::now());
        assert!(!b.there());
        b.put(map(&[("Metadata", t("rubbish")), ("PlaybackStatus", V::Num(3.0))]), Instant::now());
        assert!(!b.there() && b.title().is_empty());
    }

    #[test]
    fn which_one() {
        let mut a = All::default();
        let name = |a: &mut All| { a.decide(); a.now().map(|p| p.0.clone()).unwrap_or_default() };
        assert_eq!(name(&mut a), "");
        a.list.push(("one".into(), player("Paused", "One")));
        a.list.push(("two".into(), player("Playing", "Two")));
        assert_eq!(name(&mut a), "two");
        a.find("one").unwrap().put(map(&[("PlaybackStatus", t("Playing"))]), Instant::now());
        assert_eq!(name(&mut a), "two");        // it was first
        a.find("two").unwrap().put(map(&[("PlaybackStatus", t("Paused"))]), Instant::now());
        assert_eq!(name(&mut a), "one");
        a.find("one").unwrap().put(map(&[("PlaybackStatus", t("Paused"))]), Instant::now());
        assert_eq!(name(&mut a), "one");        // both pause: no jumping
        a.picked = Some("two".into());
        assert_eq!(name(&mut a), "two");
        a.list.pop();
        assert_eq!(name(&mut a), "one");        // the chosen one is gone
        assert!(a.picked.is_none());
    }

    #[test]
    fn a_browser_only_once() {
        let mut a = All::default();
        let mut own = player("Playing", "Chromium");
        own.pid = 77;
        let mut kde = player("Playing", "Chromium");
        kde.pid = 90;
        kde.put(map(&[("Metadata", map(&[("kde:pid", V::Num(77.0)), ("xesam:title", t("Video"))]))]), Instant::now());
        a.list = vec![("chromium".into(), own), ("plasma-browser-integration".into(), kde)];
        assert_eq!(a.shown().len(), 1);
        a.decide();
        assert_eq!(a.now().unwrap().0, "plasma-browser-integration");
        a.list.pop();
        a.decide();
        assert_eq!(a.now().unwrap().0, "chromium");
    }
}
