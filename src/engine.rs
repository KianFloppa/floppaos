//! Turns the song into sound, exact to the sample. The same code plays it and writes it to a file.

use crate::fx::State;
use crate::song::{BEAT, Channel, Drum, MIDDLE, Song, Sound, What};
use crate::voice::{Sample, Voice};
use std::collections::HashMap;
use std::sync::Arc;

pub type Samples = HashMap<String, Arc<Sample>>;
const PIECE: usize = 128;
const MOST: usize = 160;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode { Pattern(usize), Song }

pub struct Engine {
    pub song: Arc<Song>,
    pub samples: Arc<Samples>,
    pub mode: Mode,
    pub playing: bool,
    /// begins again at the end (while listening), or stops there (a file)
    pub again: bool,
    pub at: f64,
    pub click: bool,
    rate: f32,
    voices: Vec<Voice>,
    fx: Vec<Vec<State>>,
    bus: Vec<[[f32; 2]; PIECE]>,
    /// the loudest since it was last asked, for every mixer track
    pub peaks: Vec<[f32; 2]>,
    last: Vec<Option<f32>>,
    gains: Vec<[f32; 2]>,
}

fn sides(volume: f32, pan: f32) -> [f32; 2] { [volume * (1.0 - pan).min(1.0), volume * (1.0 + pan).min(1.0)] }

/// How loud a mixer track is, left and right
fn wanted(song: &Song, i: usize, solo: bool) -> [f32; 2] {
    let s = &song.strips[i];
    if s.mute || (i > 0 && solo && !s.solo) { [0.0; 2] } else { sides(s.volume, s.pan) }
}

impl Engine {
    pub fn new(song: Arc<Song>, samples: Arc<Samples>, rate: f32) -> Engine {
        let mut e = Engine { song: song.clone(), samples, mode: Mode::Song, playing: false, again: true, at: 0.0, click: false, rate, voices: Vec::with_capacity(MOST + 32), fx: vec![], bus: vec![], peaks: vec![], last: vec![], gains: vec![] };
        e.set(song);
        e
    }
    pub fn set(&mut self, song: Arc<Song>) {
        let n = song.strips.len();
        self.bus.resize(n, [[0.0; 2]; PIECE]);
        self.peaks.resize(n, [0.0; 2]);
        self.gains.resize(n, [0.0; 2]);
        self.fx.resize_with(n, Vec::new);
        for (s, f) in song.strips.iter().zip(&mut self.fx) {
            f.truncate(s.fx.len());
            for (i, x) in s.fx.iter().enumerate() {
                match f.get_mut(i) { Some(o) if o.fits(x) => {} Some(o) => *o = State::new(x, self.rate), None => f.push(State::new(x, self.rate)) }
            }
        }
        self.last.resize(song.channels.len(), None);
        // a channel that is gone takes its notes with it
        self.voices.retain(|v| v.clip.is_some() || v.channel < song.channels.len());
        self.song = song;
    }
    pub fn hush(&mut self) { for v in &mut self.voices { v.choke() } }
    pub fn seek(&mut self, tick: f64) { self.at = tick.max(0.0); self.hush() }
    pub fn end(&self) -> u32 { match self.mode { Mode::Pattern(p) => self.song.patterns.get(p).map_or(384, |p| p.len()), Mode::Song => self.song.end() } }

    /// A key that is held down by hand: from the piano, the keyboard or a click on a channel
    pub fn press(&mut self, channel: usize, key: u8, loud: f32) { self.start(channel, key, loud, 0, i64::MAX / 4) }
    pub fn let_go(&mut self, channel: usize, key: u8) { for v in &mut self.voices { if v.clip.is_none() && v.channel == channel && v.key == key { v.release() } } }

    fn start(&mut self, channel: usize, key: u8, loud: f32, wait: i64, len: i64) {
        let song = self.song.clone();
        let Some(c) = song.channels.get(channel) else { return };
        let v = match &c.sound {
            Sound::Drum(d) => {
                if *d == Drum::Hat { for v in self.voices.iter_mut().filter(|v| v.is_open_hat()) { v.choke() } }
                Voice::drum(channel, *d, key, c.pitch, loud, wait, self.rate)
            }
            Sound::Synth(s) => {
                // with glide one note at a time, it slides from the last one
                let from = self.last[channel].filter(|_| s.glide > 0.0 && self.voices.iter().any(|v| v.channel == channel && v.clip.is_none()));
                if s.glide > 0.0 { for v in self.voices.iter_mut().filter(|v| v.channel == channel && v.clip.is_none()) { v.choke() } }
                self.last[channel] = Some(key as f32 + c.pitch);
                Voice::synth(channel, s, key, c.pitch, loud, wait, len, self.rate, from)
            }
            Sound::Sample { path, whole } => match self.samples.get(path) { Some(d) => Voice::sample(channel, d.clone(), key, c.pitch, loud, wait, len, *whole, self.rate, 0.0), None => return },
        };
        if self.voices.len() >= MOST { self.voices.remove(0); }
        self.voices.push(v);
    }

    /// Everything that begins from tick `a` up to `b`
    fn events(&mut self, a: f64, b: f64, per: f64) {
        let song = self.song.clone();
        let heard = |c: &Channel, solo: bool| !c.mute && (!solo || c.solo);
        let solo = song.channels.iter().any(|c| c.solo);
        let samples = |t: f64| (t / per).round() as i64;
        let pattern = |e: &mut Engine, p: usize, from: f64, to: f64| {
            let Some(pat) = song.patterns.get(p) else { return };
            let len = pat.len() as f64;
            for n in &pat.notes {
                if n.start as f64 >= len || !song.channels.get(n.channel).is_some_and(|c| heard(c, solo)) { continue }
                let at = song.swung(n.start) as f64;
                // a clip longer than its pattern repeats it
                let mut t = from + at + ((a - from - at) / len).ceil().max(0.0) * len;
                while t < b && t < to {
                    if t >= a { e.start(n.channel, n.key, n.loud, samples(t - a), samples(n.len as f64).max(1)) }
                    t += len;
                }
            }
        };
        match self.mode {
            Mode::Pattern(p) => pattern(self, p, 0.0, f64::MAX),
            Mode::Song => for (i, c) in song.clips.iter().enumerate() {
                let (s, e) = (c.start as f64, c.end() as f64);
                if e <= a || s >= b || song.muted.get(c.track) == Some(&true) { continue }
                match &c.what {
                    What::Pattern(p) => pattern(self, *p, s, e),
                    What::File { path, volume } => if !self.voices.iter().any(|v| v.clip == Some(i)) && let Some(d) = self.samples.get(path).cloned() {
                        let skip = (a - s).max(0.0) / per / self.rate as f64 * d.rate as f64;
                        let from = s.max(a);
                        let mut v = Voice::sample(usize::MAX, d, MIDDLE, 0.0, volume.sqrt(), samples(from - a), samples(e - from), false, self.rate, skip);
                        v.clip = Some(i);
                        self.voices.push(v);
                    },
                }
            },
        }
    }

    pub fn render(&mut self, out: &mut [[f32; 2]]) {
        for piece in out.chunks_mut(PIECE) { self.piece(piece) }
    }
    fn piece(&mut self, out: &mut [[f32; 2]]) {
        let n = out.len();
        let per = self.song.tempo as f64 / 60.0 * BEAT as f64 / self.rate as f64;
        let beat = self.at / BEAT as f64;
        if self.playing {
            let (end, to) = (self.end() as f64, self.at + n as f64 * per);
            let end = if end <= 0.0 { f64::MAX } else { end };
            let a = self.at;
            if to < end || !self.again { self.events(a, to.min(end.max(a)), per); self.at = to } else {
                // around the corner, without losing a sample
                self.events(a, end, per);
                let first = ((end - a) / per).round() as i64;
                let before = self.voices.len();
                for v in &mut self.voices { if v.clip.is_some() { v.choke() } }
                let rest = to - end;
                self.events(0.0, rest, per);
                for v in &mut self.voices[before.min(MOST)..] { v.later(first) }
                self.at = rest;
            }
            if self.click {
                let next = beat.ceil();
                let i = ((next - beat) * BEAT as f64 / per).round() as i64;
                if i < n as i64 { let bar = next as u64 % 4 == 0; let mut v = Voice::drum(usize::MAX, Drum::Rim, if bar { 67 } else { 60 }, 0.0, 0.7, i, self.rate); v.clip = Some(usize::MAX); self.voices.push(v); }
            }
        }
        for b in &mut self.bus { b[..n].fill([0.0; 2]) }
        let song = self.song.clone();
        for v in &mut self.voices {
            let (to, g) = match song.channels.get(v.channel) { Some(c) => (c.strip, sides(c.volume, c.pan)), None => (0, [1.0; 2]) };
            v.add(&mut self.bus[to.min(song.strips.len() - 1)][..n], g);
        }
        self.voices.retain(|v| !v.done);
        let solo = song.strips.iter().skip(1).any(|s| s.solo);
        for i in (0..song.strips.len()).rev() {
            let s = &song.strips[i];
            let (head, tail) = self.bus.split_at_mut(i);
            let buf = &mut tail[0][..n];
            for (f, st) in s.fx.iter().zip(&mut self.fx[i]) { st.run(f, buf, self.rate, beat, per / BEAT as f64) }
            let want = wanted(&song, i, solo);
            let from = self.gains[i];
            let mut top = self.peaks[i];
            for (k, f) in buf.iter_mut().enumerate() {
                // never in one jump
                let t = (k + 1) as f32 / n as f32;
                for x in 0..2 { f[x] *= from[x] + (want[x] - from[x]) * t; if !f[x].is_finite() { f[x] = 0.0 } top[x] = top[x].max(f[x].abs()) }
                if i > 0 { head[0][k][0] += f[0]; head[0][k][1] += f[1] }
            }
            self.gains[i] = want;
            self.peaks[i] = top;
        }
        for (o, f) in out.iter_mut().zip(&self.bus[0]) {
            // too loud is bent softly instead of cut off
            *o = f.map(|x| { let a = x.abs(); if a > 0.85 { x.signum() * (0.85 + 0.15 * ((a - 0.85) / 0.15).tanh()) } else { x } });
        }
    }
}

/// The whole song, with what still rings at its end
pub fn whole(song: &Song, samples: &Arc<Samples>, mode: Mode, rate: u32, mut progress: impl FnMut(f32) -> bool) -> Option<Vec<[f32; 2]>> {
    let mut e = Engine::new(Arc::new(song.clone()), samples.clone(), rate as f32);
    (e.mode, e.playing, e.again) = (mode, true, false);
    // the volumes are there from the first sample on
    let solo = song.strips.iter().skip(1).any(|s| s.solo);
    for (i, g) in e.gains.iter_mut().enumerate() { *g = wanted(song, i, solo) }
    let n = (song.seconds(e.end()) * rate as f64).round() as usize;
    let mut out = vec![[0.0; 2]; n];
    for (i, c) in out.chunks_mut(rate as usize).enumerate() { e.render(c); if !progress((i as f32 + 1.0) * rate as f32 / n as f32) { return None } }
    e.playing = false;
    let mut tail = vec![[0.0; 2]; rate as usize / 4];
    for _ in 0..48 {
        e.render(&mut tail);
        let loud = tail.iter().any(|f| f[0].abs().max(f[1].abs()) > 0.0005);
        if !loud { break }
        out.extend_from_slice(&tail);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::{BAR, Clip, Fx, Note, STEP, Synth};
    const RATE: u32 = 48000;
    fn song(steps: &[u32]) -> Song {
        let mut s = Song { tempo: 120.0, ..Default::default() };
        for n in steps { s.patterns[0].toggle(3, *n) }
        s.clips.push(Clip { track: 0, start: 0, len: BAR, what: What::Pattern(0) });
        s
    }
    fn go(s: &Song) -> Vec<[f32; 2]> { whole(s, &Default::default(), Mode::Song, RATE, |_| true).unwrap() }
    fn loud(x: &[[f32; 2]]) -> f32 { x.iter().map(|f| f[0].abs().max(f[1].abs())).fold(0.0, f32::max) }

    #[test]
    fn a_step_sounds_at_its_exact_sample() {
        // 120 beats a minute: a step is 6000 samples
        for n in [0, 3, 7] {
            let o = go(&song(&[n]));
            let first = o.iter().position(|f| f[0] != 0.0).unwrap();
            assert!((first as i64 - n as i64 * 6000).abs() <= 2, "{n}: {first}");
        }
        assert_eq!(loud(&go(&song(&[]))), 0.0);
    }
    #[test]
    fn swing_moves_only_every_second_step() {
        let at = |n| { let mut s = song(&[n]); s.swing = 1.0; go(&s).iter().position(|f| f[0] != 0.0).unwrap() };
        assert!(at(2).abs_diff(12000) <= 2 && at(1) > 9000);
    }
    #[test]
    fn listening_goes_around_without_a_gap() {
        let s = Arc::new(song(&[0]));
        let mut e = Engine::new(s, Default::default(), RATE as f32);
        (e.mode, e.playing) = (Mode::Pattern(0), true);
        let mut o = vec![[0.0; 2]; 96000 * 3 + 5000];
        for c in o.chunks_mut(441) { e.render(c) }
        for k in 1..3 { let q = &o[96000 * k - 400..96000 * k]; assert!(loud(q) < 1e-3); assert!(loud(&o[96000 * k..96000 * k + 600]) > 0.1, "{k}") }
    }
    #[test]
    fn mute_solo_and_volume() {
        let mut s = song(&[0]);
        s.channels[3].mute = true;
        assert_eq!(loud(&go(&s)), 0.0);
        s.channels[3].mute = false;
        s.strips[2].solo = true;
        assert_eq!(loud(&go(&s)), 0.0);
        s.strips[2].solo = false;
        let a = loud(&go(&s));
        s.strips[4].volume = 0.5;
        assert!((loud(&go(&s)) / a - 0.5).abs() < 0.02);
        s.muted[0] = true;
        assert_eq!(loud(&go(&s)), 0.0);
    }
    #[test]
    fn every_sound_and_effect_stays_in_bounds() {
        let mut s = Song { tempo: 140.0, ..Default::default() };
        s.channels = Drum::ALL.iter().map(|d| Channel { sound: Sound::Drum(d.0), ..Default::default() }).chain(Synth::ready().into_iter().map(|x| Channel { sound: Sound::Synth(x.1), ..Default::default() })).collect();
        s.clips.push(Clip { track: 0, start: 0, len: BAR, what: What::Pattern(0) });
        for c in 0..s.channels.len() {
            s.patterns[0].notes = (0..4).map(|i| Note { channel: c, start: i * 4 * STEP, len: 3 * STEP, key: [36, 60, 84, 100][i as usize], loud: 1.0 }).collect();
            let o = go(&s);
            let l = loud(&o);
            assert!(l > 0.05 && l <= 1.0, "channel {c}: {l}");
            assert!(o.len() < 48000 * 6 && loud(&o[o.len() - 100..]) < 0.02, "{c} does not end");
        }
        for (name, f) in Fx::all() {
            s.strips[0].fx = vec![f];
            let l = loud(&go(&s));
            assert!(l > 0.02 && l <= 1.0, "{name}: {l}");
        }
        s.strips[0].fx = Fx::all().iter().map(|f| f.1).collect();
        assert!(loud(&go(&s)) <= 1.0);
    }
    #[test]
    fn notes_have_the_right_pitch() {
        let mut s = song(&[]);
        s.channels[3].sound = Sound::Synth(Synth { wave: crate::song::Wave::Sine, sustain: 1.0, cutoff: 1.0, ..Default::default() });
        s.patterns[0].notes.push(Note { channel: 3, start: 0, len: BAR, key: 69, loud: 1.0 });
        let o = go(&s);
        let ups = o[4800..52800].windows(2).filter(|w| w[0][0] <= 0.0 && w[1][0] > 0.0).count();
        assert!((439..=441).contains(&ups), "{ups}");
    }
    #[test]
    fn a_file_on_the_playlist() {
        let mut s = Song { tempo: 120.0, ..Default::default() };
        let d = Sample { rate: 24000.0, data: vec![[0.5, -0.5]; 48000] };
        s.clips.push(Clip { track: 1, start: BEAT, len: BEAT * 2, what: What::File { path: "x".into(), volume: 1.0 } });
        let o = whole(&s, &Arc::new(HashMap::from([("x".to_string(), Arc::new(d))])), Mode::Song, RATE, |_| true).unwrap();
        assert!(loud(&o[..23990]) == 0.0 && (o[40000][0] - 0.5).abs() < 0.01 && (o[40000][1] + 0.5).abs() < 0.01, "{:?}", o[40000]);
        assert!(o.len() < 73000 || loud(&o[73000..]) == 0.0);
    }
}
