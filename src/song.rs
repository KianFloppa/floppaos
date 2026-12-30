//! The song: everything that is saved (`.fbeat`, plain JSON) and nothing that sounds.
//! Time is counted in ticks: 96 for a beat, 24 for a step, 384 for a bar.

use serde::{Deserialize, Serialize};

pub const BEAT: u32 = 96;
pub const STEP: u32 = BEAT / 4;
pub const BAR: u32 = BEAT * 4;
pub const TRACKS: usize = 24;
/// The middle C, how a sample sounds unchanged
pub const MIDDLE: u8 = 60;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Wave { Saw, Square, Triangle, Sine, Noise }
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Drum { Kick, Snare, Clap, Hat, OpenHat, Tom, Rim, Crash }
impl Drum {
    pub const ALL: [(Drum, &'static str); 8] = [(Drum::Kick, "Kick"), (Drum::Snare, "Snare"), (Drum::Clap, "Clap"), (Drum::Hat, "Hat"), (Drum::OpenHat, "Open hat"), (Drum::Tom, "Tom"), (Drum::Rim, "Rim"), (Drum::Crash, "Crash")];
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Synth {
    pub wave: Wave,
    /// a second one next to it: how loud, how many half tones away
    pub second: Wave,
    pub blend: f32,
    pub apart: f32,
    /// several copies a little out of tune, 1 to 7
    pub voices: u8,
    pub detune: f32,
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    /// low pass filter: 0 to 1 (20 Hz to 20 kHz), how sharp, how far the envelope opens it
    pub cutoff: f32,
    pub sharp: f32,
    pub opens: f32,
    /// slides from the note before, in seconds
    pub glide: f32,
}
impl Default for Synth {
    fn default() -> Self {
        Synth { wave: Wave::Saw, second: Wave::Square, blend: 0.0, apart: 0.0, voices: 1, detune: 0.15, attack: 0.004, decay: 0.25, sustain: 0.6, release: 0.15, cutoff: 0.7, sharp: 0.15, opens: 0.2, glide: 0.0 }
    }
}
impl Synth {
    pub fn ready() -> Vec<(&'static str, Synth)> {
        let d = Synth::default;
        vec![
            ("Bass", Synth { wave: Wave::Saw, second: Wave::Square, blend: 0.5, apart: -12.0, cutoff: 0.42, sharp: 0.3, opens: 0.35, decay: 0.22, sustain: 0.35, release: 0.08, ..d() }),
            ("808", Synth { wave: Wave::Sine, blend: 0.0, cutoff: 0.6, opens: 0.0, attack: 0.002, decay: 1.4, sustain: 0.0, release: 0.35, glide: 0.06, ..d() }),
            ("Pluck", Synth { voices: 3, detune: 0.12, cutoff: 0.4, opens: 0.5, sharp: 0.25, decay: 0.18, sustain: 0.0, release: 0.2, ..d() }),
            ("Lead", Synth { voices: 5, detune: 0.2, cutoff: 0.82, opens: 0.1, sustain: 0.8, release: 0.12, glide: 0.03, ..d() }),
            ("Pad", Synth { voices: 7, detune: 0.25, cutoff: 0.55, opens: 0.1, attack: 0.5, decay: 1.0, sustain: 0.8, release: 0.9, ..d() }),
            ("Keys", Synth { wave: Wave::Triangle, second: Wave::Sine, blend: 0.5, apart: 12.0, cutoff: 0.75, opens: 0.15, decay: 0.7, sustain: 0.15, release: 0.25, ..d() }),
        ]
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Sound {
    Drum(Drum),
    Synth(Synth),
    /// a file; `whole`: plays to its end, not only as long as the note
    Sample { path: String, whole: bool },
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Channel {
    pub name: String,
    pub color: u8,
    pub sound: Sound,
    pub volume: f32,
    pub pan: f32,
    /// half tones up or down
    pub pitch: f32,
    pub mute: bool,
    pub solo: bool,
    /// the mixer track it goes to (0: the master)
    pub strip: usize,
}
impl Default for Channel {
    fn default() -> Self { Channel { name: String::new(), color: 0, sound: Sound::Synth(Synth::default()), volume: 0.8, pan: 0.0, pitch: 0.0, mute: false, solo: false, strip: 0 } }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Note { pub channel: usize, pub start: u32, pub len: u32, pub key: u8, pub loud: f32 }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Pattern { pub name: String, pub color: u8, pub bars: u32, pub notes: Vec<Note> }
impl Pattern {
    pub fn len(&self) -> u32 { self.bars.max(1) * BAR }
    pub fn step(&self, channel: usize, n: u32) -> Option<usize> { self.notes.iter().position(|x| x.channel == channel && x.start / STEP == n) }
    /// Switches one step of the grid; steps are short notes on the middle C
    pub fn toggle(&mut self, channel: usize, n: u32) {
        if self.step(channel, n).is_some() { self.notes.retain(|x| !(x.channel == channel && x.start / STEP == n)) } else { self.notes.push(Note { channel, start: n * STEP, len: STEP, key: MIDDLE, loud: 0.8 }) }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum What { Pattern(usize), File { path: String, volume: f32 } }
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Clip { pub track: usize, pub start: u32, pub len: u32, pub what: What }
impl Clip { pub fn end(&self) -> u32 { self.start + self.len } }

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Fx {
    /// low, middle, high in decibels
    Eq { low: f32, mid: f32, high: f32 },
    /// -1 to 0 takes the high away, 0 to 1 the low
    Filter { at: f32, sharp: f32 },
    Drive { amount: f32 },
    Press { from: f32, ratio: f32, more: f32 },
    /// ducks with every kick, in time with the song
    Pump { amount: f32 },
    /// in beats
    Echo { beats: f32, again: f32, mix: f32 },
    Room { size: f32, mix: f32 },
}
impl Fx {
    pub fn all() -> [(&'static str, Fx); 7] {
        [("Equalizer", Fx::Eq { low: 0.0, mid: 0.0, high: 0.0 }), ("Filter", Fx::Filter { at: 0.0, sharp: 0.2 }), ("Drive", Fx::Drive { amount: 0.3 }), ("Compressor", Fx::Press { from: -18.0, ratio: 4.0, more: 4.0 }), ("Pump", Fx::Pump { amount: 0.6 }), ("Echo", Fx::Echo { beats: 0.75, again: 0.4, mix: 0.3 }), ("Reverb", Fx::Room { size: 0.6, mix: 0.25 })]
    }
    pub fn name(&self) -> &'static str { Fx::all().iter().find(|f| std::mem::discriminant(&f.1) == std::mem::discriminant(self)).map_or("", |f| f.0) }
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Strip { pub name: String, pub volume: f32, pub pan: f32, pub mute: bool, pub solo: bool, pub fx: Vec<Fx> }
impl Default for Strip { fn default() -> Self { Strip { name: String::new(), volume: 1.0, pan: 0.0, mute: false, solo: false, fx: vec![] } } }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Song {
    pub version: u32,
    pub tempo: f32,
    /// 0 to 1: every second step comes later
    pub swing: f32,
    pub channels: Vec<Channel>,
    pub patterns: Vec<Pattern>,
    pub clips: Vec<Clip>,
    pub muted: Vec<bool>,
    pub strips: Vec<Strip>,
}
impl Default for Song {
    fn default() -> Self {
        let drums = [Drum::Kick, Drum::Clap, Drum::Hat, Drum::Snare];
        let mut channels: Vec<Channel> = drums.iter().enumerate().map(|(i, d)| Channel { name: Drum::ALL.iter().find(|x| x.0 == *d).unwrap().1.into(), color: i as u8, sound: Sound::Drum(*d), strip: i + 1, ..Default::default() }).collect();
        channels.push(Channel { name: "Bass".into(), color: 4, sound: Sound::Synth(Synth::ready()[0].1.clone()), strip: 5, ..Default::default() });
        let mut strips = vec![Strip { name: "Master".into(), ..Default::default() }];
        strips.extend((1..=15).map(|i| Strip { name: channels.get(i - 1).map_or(format!("Track {i}"), |c| c.name.clone()), ..Default::default() }));
        Song { version: 1, tempo: 128.0, swing: 0.0, channels, patterns: vec![Pattern { name: "Pattern 1".into(), color: 0, bars: 1, notes: vec![] }], clips: vec![], muted: vec![false; TRACKS], strips }
    }
}

impl Song {
    pub fn save(&self) -> String { serde_json::to_string_pretty(self).unwrap_or_default() }
    pub fn load(t: &str) -> Result<Song, String> {
        let mut s: Song = serde_json::from_str(t).map_err(|e| format!("This is not a Floppa Beats song: {e}"))?;
        if s.version > 1 { return Err("This song was made with a newer version of Floppa Beats.".into()) }
        s.mend();
        Ok(s)
    }
    /// Whatever a file says, the rest can rely on it
    pub fn mend(&mut self) {
        let ok = |x: f32, a: f32, b: f32, plain: f32| if x.is_finite() { x.clamp(a, b) } else { plain };
        self.tempo = ok(self.tempo, 40.0, 300.0, 120.0);
        self.swing = ok(self.swing, 0.0, 1.0, 0.0);
        if self.strips.is_empty() { self.strips = Song::default().strips }
        if self.patterns.is_empty() { self.patterns = Song::default().patterns }
        self.muted.resize(TRACKS, false);
        let (nc, np, ns) = (self.channels.len(), self.patterns.len(), self.strips.len());
        for c in &mut self.channels { c.strip = c.strip.min(ns - 1); c.volume = ok(c.volume, 0.0, 1.5, 0.8); c.pan = ok(c.pan, -1.0, 1.0, 0.0); c.pitch = ok(c.pitch, -48.0, 48.0, 0.0); }
        for s in &mut self.strips { s.volume = ok(s.volume, 0.0, 2.0, 1.0); s.pan = ok(s.pan, -1.0, 1.0, 0.0); }
        for p in &mut self.patterns {
            p.bars = p.bars.clamp(1, 32);
            p.notes.retain(|n| n.channel < nc && n.key < 128 && n.start < 32 * BAR && n.loud.is_finite());
            for n in &mut p.notes { n.len = n.len.clamp(1, 32 * BAR); n.loud = n.loud.clamp(0.0, 1.0) }
        }
        self.clips.retain(|c| c.track < TRACKS && c.len > 0 && c.start < 10_000 * BAR && !matches!(c.what, What::Pattern(p) if p >= np));
        for c in &mut self.clips { c.len = c.len.min(10_000 * BAR) }
    }
    pub fn end(&self) -> u32 { self.clips.iter().map(Clip::end).max().unwrap_or(0) }
    pub fn seconds(&self, ticks: u32) -> f64 { ticks as f64 / BEAT as f64 * 60.0 / self.tempo as f64 }
    pub fn remove_channel(&mut self, i: usize) {
        self.channels.remove(i);
        for p in &mut self.patterns { p.notes.retain(|n| n.channel != i); for n in &mut p.notes { if n.channel > i { n.channel -= 1 } } }
    }
    pub fn remove_pattern(&mut self, i: usize) {
        if self.patterns.len() < 2 { self.patterns[0].notes.clear(); return }
        self.patterns.remove(i);
        self.clips.retain(|c| c.what != What::Pattern(i));
        for c in &mut self.clips { if let What::Pattern(p) = &mut c.what && *p > i { *p -= 1 } }
    }
    /// Where a tick really sounds: with swing every second step is late
    pub fn swung(&self, tick: u32) -> u32 { if tick / STEP % 2 == 1 { tick + (self.swing * STEP as f32 * 0.66) as u32 } else { tick } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_and_back() {
        let mut s = Song::default();
        s.patterns[0].toggle(0, 0);
        s.patterns[0].toggle(0, 4);
        s.patterns[0].toggle(0, 4);
        s.clips.push(Clip { track: 0, start: 0, len: BAR, what: What::Pattern(0) });
        s.strips[1].fx.push(Fx::all()[5].1);
        assert_eq!(s.patterns[0].notes.len(), 1);
        assert_eq!(Song::load(&s.save()).unwrap(), s);
        assert!(Song::load("{\"version\":2}").is_err() && Song::load("x").is_err());
    }
    #[test]
    fn a_broken_file_is_mended() {
        let s = Song::load(r#"{"tempo":1e9,"channels":[{"name":"a","strip":99}],"patterns":[{"name":"p","color":0,"bars":0,"notes":[{"channel":7,"start":0,"len":1,"key":60,"loud":1},{"channel":0,"start":0,"len":0,"key":60,"loud":9}]}],"clips":[{"track":0,"start":0,"len":384,"what":{"Pattern":3}}],"strips":[{}]}"#).unwrap();
        assert_eq!((s.tempo, s.channels[0].strip, s.patterns[0].notes.len(), s.patterns[0].notes[0].len, s.clips.len(), s.patterns[0].bars), (300.0, 0, 1, 1, 0, 1));
    }
    #[test]
    fn removing_keeps_the_rest_right() {
        let mut s = Song::default();
        for c in 0..3 { s.patterns[0].toggle(c, 0) }
        s.remove_channel(1);
        assert_eq!(s.patterns[0].notes.iter().map(|n| n.channel).collect::<Vec<_>>(), [0, 1]);
        s.patterns.push(s.patterns[0].clone());
        s.clips = vec![Clip { track: 0, start: 0, len: BAR, what: What::Pattern(0) }, Clip { track: 1, start: 0, len: BAR, what: What::Pattern(1) }];
        s.remove_pattern(0);
        assert_eq!((s.clips.len(), &s.clips[0].what), (1, &What::Pattern(0)));
    }
}
