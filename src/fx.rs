//! The effects of a mixer track

use crate::song::Fx;
use crate::voice::{Svf, bend, cut};

#[derive(Clone, Copy, Default)]
struct Biquad { b: [f32; 3], a: [f32; 2], z: [[f32; 2]; 2] }
impl Biquad {
    fn set(&mut self, kind: u8, hz: f32, db: f32, rate: f32) {
        let (a, w) = (10f32.powf(db / 40.0), std::f32::consts::TAU * (hz / rate).min(0.45));
        let (c, s) = (w.cos(), w.sin());
        let (b, d) = if kind == 1 {
            let al = s / 1.4;
            ([1.0 + al * a, -2.0 * c, 1.0 - al * a], [1.0 + al / a, -2.0 * c, 1.0 - al / a])
        } else {
            let (q, k) = (2.0 * a.sqrt() * s / 1.414, if kind == 0 { 1.0 } else { -1.0 });
            ([a * (a + 1.0 - k * (a - 1.0) * c + q), k * 2.0 * a * (a - 1.0 - k * (a + 1.0) * c), a * (a + 1.0 - k * (a - 1.0) * c - q)], [a + 1.0 + k * (a - 1.0) * c + q, -k * 2.0 * (a - 1.0 + k * (a + 1.0) * c), a + 1.0 + k * (a - 1.0) * c - q])
        };
        self.b = b.map(|x| x / d[0]);
        self.a = [d[1] / d[0], d[2] / d[0]];
    }
    fn run(&mut self, x: f32, s: usize) -> f32 {
        let z = &mut self.z[s];
        let y = self.b[0] * x + z[0];
        z[0] = self.b[1] * x - self.a[0] * y + z[1];
        z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

struct Line { data: Vec<f32>, at: usize, dull: f32 }
impl Line {
    fn new(n: usize) -> Self { Line { data: vec![0.0; n.max(1)], at: 0, dull: 0.0 } }
    fn comb(&mut self, x: f32, back: f32) -> f32 {
        let y = self.data[self.at];
        self.dull = y * 0.75 + self.dull * 0.25;
        self.data[self.at] = x + self.dull * back;
        self.at = (self.at + 1) % self.data.len();
        y
    }
    fn pass(&mut self, x: f32) -> f32 {
        let b = self.data[self.at];
        self.data[self.at] = x + b * 0.5;
        self.at = (self.at + 1) % self.data.len();
        b - x
    }
}

/// What an effect remembers from one piece to the next
pub struct State { of: std::mem::Discriminant<Fx>, eq: [Biquad; 3], svf: [Svf; 2], level: f32, echo: Vec<[f32; 2]>, at: usize, combs: Vec<Line>, passes: Vec<Line> }
impl State {
    pub fn new(fx: &Fx, rate: f32) -> State {
        let n = |k: f32| (k * rate / 44100.0) as usize;
        let mut s = State { of: std::mem::discriminant(fx), eq: Default::default(), svf: Default::default(), level: 0.0, echo: vec![], at: 0, combs: vec![], passes: vec![] };
        match fx {
            Fx::Echo { .. } => s.echo = vec![[0.0; 2]; (rate * 6.0) as usize],
            Fx::Room { .. } => for wide in [0.0, 23.0] {
                s.combs.extend([1116.0, 1188.0, 1277.0, 1356.0, 1422.0, 1491.0, 1557.0, 1617.0].map(|k| Line::new(n(k + wide))));
                s.passes.extend([556.0, 441.0, 341.0, 225.0].map(|k| Line::new(n(k + wide))));
            },
            _ => {}
        }
        s
    }
    pub fn fits(&self, fx: &Fx) -> bool { self.of == std::mem::discriminant(fx) }
    /// `beat`: where in the song this piece begins, `per`: beats a sample
    pub fn run(&mut self, fx: &Fx, buf: &mut [[f32; 2]], rate: f32, beat: f64, per: f64) {
        match *fx {
            Fx::Eq { low, mid, high } => {
                self.eq[0].set(0, 130.0, low, rate);
                self.eq[1].set(1, 1100.0, mid, rate);
                self.eq[2].set(2, 6500.0, high, rate);
                for f in buf { for (s, x) in f.iter_mut().enumerate() { for e in &mut self.eq { *x = e.run(*x, s) } } }
            }
            Fx::Filter { at, sharp } => {
                if at.abs() < 0.01 { return }
                let (g, k) = (bend(cut(if at < 0.0 { 1.0 + at * 0.85 } else { at * 0.85 }), rate), 2.0 - 1.8 * sharp);
                for f in buf { for (s, x) in f.iter_mut().enumerate() { let r = self.svf[s].run(*x, g, k); *x = if at < 0.0 { r.0 } else { r.2 } } }
            }
            Fx::Drive { amount } => {
                let k = 1.0 + amount * 14.0;
                let even = 1.0 / (k * 0.5).tanh() * 0.5;
                for f in buf { for x in f { *x = (*x * k).tanh() * even } }
            }
            Fx::Press { from, ratio, more } => {
                let (up, down, gain) = ((-1.0 / (0.004 * rate)).exp(), (-1.0 / (0.12 * rate)).exp(), 10f32.powf(more / 20.0));
                for f in buf {
                    let p = f[0].abs().max(f[1].abs());
                    let k = if p > self.level { up } else { down };
                    self.level = p + (self.level - p) * k;
                    let over = 20.0 * self.level.max(1e-6).log10() - from;
                    let g = if over > 0.0 { 10f32.powf(-over * (1.0 - 1.0 / ratio.max(1.0)) / 20.0) } else { 1.0 } * gain;
                    *f = [f[0] * g, f[1] * g];
                }
            }
            Fx::Pump { amount } => for (i, f) in buf.iter_mut().enumerate() {
                let p = ((beat + i as f64 * per).fract() as f32 / 0.62).min(1.0);
                let g = 1.0 - amount * (1.0 - p * p * (3.0 - 2.0 * p));
                *f = [f[0] * g, f[1] * g];
            },
            Fx::Echo { beats, again, mix } => {
                let n = self.echo.len();
                let back = ((beats as f64 / per.max(1e-9)) as usize).clamp(1, n - 1);
                for f in buf {
                    let y = self.echo[(self.at + n - back) % n];
                    // from side to side
                    self.echo[self.at] = [f[0] * 0.5 + f[1] * 0.5 + y[1] * again.min(0.95), y[0] * again.min(0.95)];
                    self.at = (self.at + 1) % n;
                    *f = [f[0] + y[0] * mix, f[1] + y[1] * mix];
                }
            }
            Fx::Room { size, mix } => {
                let back = 0.7 + size.clamp(0.0, 1.0) * 0.27;
                for f in buf {
                    let x = (f[0] + f[1]) * 0.018;
                    let mut wet = [0.0f32; 2];
                    for (i, c) in self.combs.iter_mut().enumerate() { wet[i / 8] += c.comb(x, back) }
                    for (i, p) in self.passes.iter_mut().enumerate() { wet[i / 4] = p.pass(wet[i / 4]) }
                    *f = [f[0] * (1.0 - mix * 0.4) + wet[0] * mix * 2.4, f[1] * (1.0 - mix * 0.4) + wet[1] * mix * 2.4];
                }
            }
        }
    }
}
