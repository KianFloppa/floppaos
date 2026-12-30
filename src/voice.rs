//! One sounding note: a drum, the synthesizer or a sample. Everything is made here, no sounds come with the program.

use crate::song::{Drum, MIDDLE, Synth, Wave};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

/// Left and right, at the rate of the file
pub struct Sample { pub rate: f32, pub data: Vec<[f32; 2]> }

pub struct Noise(u32);
impl Noise {
    pub fn new(seed: u32) -> Self { Noise(seed | 1) }
    pub fn next(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0 }
}

/// A filter that stays calm while it is turned (Zavalishin's form)
#[derive(Clone, Copy, Default)]
pub struct Svf { a: f32, b: f32 }
impl Svf {
    /// (low, band, high)
    pub fn run(&mut self, x: f32, g: f32, k: f32) -> (f32, f32, f32) {
        let h = (x - (g + k) * self.a - self.b) / (1.0 + g * (g + k));
        let band = g * h + self.a;
        self.a = g * h + band;
        let low = g * band + self.b;
        self.b = g * band + low;
        (low, band, h)
    }
}
pub fn bend(hz: f32, rate: f32) -> f32 { (PI * (hz / rate).clamp(0.0001, 0.45)).tan() }
/// 0 to 1 -> 20 Hz to 20 kHz
pub fn cut(x: f32) -> f32 { 20.0 * 1000f32.powf(x.clamp(0.0, 1.0)) }

enum Kind {
    Drum { what: Drum, noise: Noise, low: Svf, high: Svf, phases: [f32; 6] },
    Synth { s: Box<Synth>, phases: [f32; 7], second: f32, noise: Noise, left: Svf, right: Svf, from: f32 },
    Sample { data: Arc<Sample>, at: f64, whole: bool },
}

pub struct Voice {
    pub channel: usize,
    pub key: u8,
    /// the clip of the playlist it belongs to
    pub clip: Option<usize>,
    kind: Kind,
    loud: f32,
    rate: f32,
    /// samples since it began (below 0: it begins later in this piece), and until the note ends
    t: i64,
    left: i64,
    level: f32,
    gone: Option<f32>,
    pub done: bool,
    ratio: f32,
}

fn hz(key: f32) -> f32 { 440.0 * 2f32.powf((key - 69.0) / 12.0) }
/// Takes the hard edge out of saw and square, so they don't whistle
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt { let x = t / dt; x + x - x * x - 1.0 } else if t > 1.0 - dt { let x = (t - 1.0) / dt; x * x + x + x + 1.0 } else { 0.0 }
}
fn wave(w: Wave, t: f32, dt: f32, noise: &mut Noise) -> f32 {
    match w {
        Wave::Saw => 2.0 * t - 1.0 - blep(t, dt),
        Wave::Square => (if t < 0.5 { 1.0 } else { -1.0 }) + blep(t, dt) - blep((t + 0.5) % 1.0, dt),
        Wave::Triangle => 1.0 - 4.0 * (t - 0.5).abs(),
        Wave::Sine => (t * TAU).sin(),
        Wave::Noise => noise.next(),
    }
}

impl Voice {
    #[allow(clippy::too_many_arguments)]
    fn new(channel: usize, key: u8, pitch: f32, loud: f32, wait: i64, len: i64, rate: f32, kind: Kind) -> Voice {
        Voice { channel, key, clip: None, kind, loud: loud * loud, rate, t: -wait, left: len, level: 0.0, gone: None, done: false, ratio: 2f32.powf((key as f32 - MIDDLE as f32 + pitch) / 12.0) }
    }
    pub fn drum(channel: usize, what: Drum, key: u8, pitch: f32, loud: f32, wait: i64, rate: f32) -> Voice {
        Voice::new(channel, key, pitch, loud, wait, i64::MAX / 4, rate, Kind::Drum { what, noise: Noise::new(0x9E37_79B9 ^ (key as u32) << 8), low: Svf::default(), high: Svf::default(), phases: [0.0; 6] })
    }
    /// `from`: the pitch it slides from
    #[allow(clippy::too_many_arguments)]
    pub fn synth(channel: usize, s: &Synth, key: u8, pitch: f32, loud: f32, wait: i64, len: i64, rate: f32, from: Option<f32>) -> Voice {
        let mut phases = [0.0; 7];
        for (i, p) in phases.iter_mut().enumerate().skip(1) { *p = (i as f32 * 0.618_034).fract() }
        let to = key as f32 + pitch;
        Voice::new(channel, key, pitch, loud, wait, len, rate, Kind::Synth { s: Box::new(s.clone()), phases, second: 0.0, noise: Noise::new(77 + key as u32), left: Svf::default(), right: Svf::default(), from: from.unwrap_or(to) - to })
    }
    #[allow(clippy::too_many_arguments)]
    pub fn sample(channel: usize, data: Arc<Sample>, key: u8, pitch: f32, loud: f32, wait: i64, len: i64, whole: bool, rate: f32, skip: f64) -> Voice {
        Voice::new(channel, key, pitch, loud, wait, len, rate, Kind::Sample { data, at: skip, whole })
    }
    /// Begins that many samples later in this piece
    pub fn later(&mut self, n: i64) { self.t -= n }
    pub fn is_open_hat(&self) -> bool { matches!(self.kind, Kind::Drum { what: Drum::OpenHat, .. }) }
    pub fn release(&mut self) { self.left = self.left.min(self.t.max(0)) }
    /// Out of the way at once, in 4 milliseconds and without a click
    pub fn choke(&mut self) { if self.gone.is_none() { self.gone = Some(1.0) } }

    /// Adds its sound to `out`
    pub fn add(&mut self, out: &mut [[f32; 2]], gain: [f32; 2]) {
        let (rate, dt) = (self.rate, 1.0 / self.rate);
        for o in out.iter_mut() {
            if self.t < 0 { self.t += 1; continue }
            if self.done { return }
            let t = self.t as f32 * dt;
            let mut v = match &mut self.kind {
                Kind::Drum { what, noise, low, high, phases } => {
                    let k = self.ratio;
                    let mut turn = |i: usize, hz: f32| { phases[i] = (phases[i] + hz * dt).fract(); phases[i] };
                    let (x, end) = match what {
                        Drum::Kick => {
                            let p = turn(0, k * (47.0 + 190.0 * (-t * 38.0).exp() + 40.0 * (-t * 9.0).exp()));
                            let click = noise.next() * (-t * 900.0).exp() * 0.35;
                            (((p * TAU).sin() * (-t * 6.5).exp() * 1.5 + click).tanh(), 0.9)
                        }
                        Drum::Snare => {
                            let body = (turn(0, k * (185.0 + 90.0 * (-t * 60.0).exp())) * TAU).sin() * 0.6 + (turn(1, k * 331.0) * TAU).sin() * 0.3;
                            let (_, _, h) = high.run(noise.next(), bend(1600.0 * k, rate), 1.2);
                            (body * (-t * 22.0).exp() * 0.9 + h * (-t * 15.0).exp() * 0.75, 0.5)
                        }
                        Drum::Clap => {
                            let burst = if t < 0.034 { (-(t % 0.0113) * 220.0).exp() } else { (-(t - 0.034) * 17.0).exp() };
                            let (_, b, _) = low.run(noise.next(), bend(1250.0 * k, rate), 0.75);
                            let (_, _, h) = high.run(b, bend(550.0, rate), 1.4);
                            (h * burst * 1.5, 0.5)
                        }
                        Drum::Hat | Drum::OpenHat | Drum::Crash => {
                            let m: f32 = [263.0, 400.0, 421.0, 474.0, 587.0, 845.0].iter().enumerate().map(|(i, f)| if turn(i, f * k * 1.42) < 0.5 { 1.0 } else { -1.0 }).sum::<f32>() / 6.0;
                            let mix = if *what == Drum::Crash { m * 0.35 + noise.next() * 0.55 } else { m * 0.6 + noise.next() * 0.4 };
                            let (_, _, h) = high.run(mix, bend(if *what == Drum::Crash { 3800.0 } else { 7400.0 }, rate), 1.0);
                            let (fast, end) = match what { Drum::Hat => (62.0, 0.12), Drum::OpenHat => (9.0, 0.6), _ => (2.6, 2.2) };
                            (h * (-t * fast).exp() * 0.85, end)
                        }
                        Drum::Tom => ((turn(0, k * (105.0 + 75.0 * (-t * 18.0).exp())) * TAU).sin() * (-t * 7.5).exp() * 0.95, 0.7),
                        Drum::Rim => (((turn(0, k * 1720.0) * TAU).sin() * 0.6 + (turn(1, k * 495.0) * TAU).sin() * 0.6) * (-t * 95.0).exp(), 0.09),
                    };
                    if t > end { self.done = true }
                    // the last hundredth of a second to nothing
                    let x = x * ((end - t) * 100.0).clamp(0.0, 1.0);
                    [x, x]
                }
                Kind::Synth { s, phases, second, noise, left, right, from } => {
                    let on = self.t < self.left;
                    let near = |sec: f32| 1.0 - (-dt * 5.0 / sec.max(0.001)).exp();
                    if on {
                        if t < s.attack { self.level = (self.level + dt / s.attack.max(0.001)).min(1.0) } else { self.level += (s.sustain - self.level) * near(s.decay) }
                    } else {
                        self.level -= self.level * near(s.release);
                    }
                    if self.level < 0.0004 && t > s.attack { self.done = true }
                    if s.glide > 0.0 { *from -= *from * near(s.glide) } else { *from = 0.0 }
                    let base = hz(self.key as f32) * self.ratio / 2f32.powf((self.key as f32 - MIDDLE as f32) / 12.0) * 2f32.powf(*from / 12.0);
                    let n = s.voices.clamp(1, 7) as usize;
                    let mut x = [0.0f32; 2];
                    for (i, p) in phases.iter_mut().enumerate().take(n) {
                        let side = if n == 1 { 0.0 } else { i as f32 / (n - 1) as f32 * 2.0 - 1.0 };
                        let step = (base * 2f32.powf(side * s.detune / 12.0) * dt).min(0.45);
                        let w = wave(s.wave, *p, step, noise);
                        *p = (*p + step).fract();
                        x[0] += w * (1.0 - side * 0.7).min(1.0);
                        x[1] += w * (1.0 + side * 0.7).min(1.0);
                    }
                    let many = 0.5 / (n as f32).sqrt();
                    let step = (base * 2f32.powf(s.apart / 12.0) * dt).min(0.45);
                    let w = if s.blend > 0.0 { wave(s.second, *second, step, noise) * 0.5 } else { 0.0 };
                    *second = (*second + step).fract();
                    let g = bend(cut(s.cutoff + s.opens * self.level), rate);
                    let k = 2.0 - 1.9 * s.sharp.clamp(0.0, 1.0);
                    let y = [left.run(x[0] * many * (1.0 - s.blend) + w * s.blend, g, k).0, right.run(x[1] * many * (1.0 - s.blend) + w * s.blend, g, k).0];
                    [y[0] * self.level, y[1] * self.level]
                }
                Kind::Sample { data, at, whole } => {
                    let i = *at as usize;
                    if i + 1 >= data.data.len() { self.done = true; return }
                    // a curve through four points
                    let f = (*at - i as f64) as f32;
                    let p = |k: isize| data.data[(i as isize + k).clamp(0, data.data.len() as isize - 1) as usize];
                    let (a, b, c, d) = (p(-1), p(0), p(1), p(2));
                    let one = |s: usize| b[s] + 0.5 * f * (c[s] - a[s] + f * (2.0 * a[s] - 5.0 * b[s] + 4.0 * c[s] - d[s] + f * (3.0 * (b[s] - c[s]) + d[s] - a[s])));
                    *at += (data.rate / rate * self.ratio) as f64;
                    if !*whole && self.t >= self.left && self.gone.is_none() { self.gone = Some(1.0) }
                    [one(0), one(1)]
                }
            };
            if let Some(g) = &mut self.gone {
                *g -= dt / 0.004;
                if *g <= 0.0 { self.done = true; return }
                v = [v[0] * *g, v[1] * *g];
            }
            self.t += 1;
            o[0] += v[0] * self.loud * gain[0];
            o[1] += v[1] * self.loud * gain[1];
        }
    }
}
