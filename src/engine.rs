//! The maths. Fractions of whole numbers of any size, so 0.1 + 0.2 is 0.3 and 1/3*3 is 1; only roots, sines and the like are
//! rounded (f64, 14 digits shown).

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{FromPrimitive, One, Pow, Signed, ToPrimitive, Zero};

#[derive(Clone, Debug, PartialEq)]
pub enum Num {
    Exact(BigRational),
    Near(f64),
}
use Num::*;

type R<T> = Result<T, String>;
const TOO_BIG: &str = "Too large";
/// numbers with more bits than this take long and nobody can read them
const MOST_BITS: u64 = 40_000;

impl Num {
    pub fn int(i: i64) -> Num { Exact(BigRational::from_integer(i.into())) }
    pub fn f(&self) -> f64 {
        match self { Exact(r) => ratio_f64(r), Near(f) => *f }
    }
    fn zero(&self) -> bool { match self { Exact(r) => r.is_zero(), Near(f) => *f == 0.0 } }
    fn whole(&self) -> Option<BigInt> {
        match self {
            Exact(r) if r.is_integer() => Some(r.to_integer()),
            Near(f) if f.fract() == 0.0 && f.abs() < 9e15 => BigInt::from_f64(*f),
            _ => None,
        }
    }
    fn ok(self) -> R<Num> {
        match &self {
            Exact(r) if r.numer().bits() > MOST_BITS || r.denom().bits() > MOST_BITS => near(r_log(r)),
            Near(f) if f.is_nan() => Err("Not defined".into()),
            Near(f) if f.is_infinite() => Err(TOO_BIG.into()),
            _ => Ok(self),
        }
    }
    fn two(self, o: Num, exact: impl Fn(BigRational, BigRational) -> BigRational, close: impl Fn(f64, f64) -> f64) -> R<Num> {
        match (self, o) {
            (Exact(a), Exact(b)) => Exact(exact(a, b)).ok(),
            (a, b) => near(close(a.f(), b.f())),
        }
    }
    pub fn add(self, o: Num) -> R<Num> { self.two(o, |a, b| a + b, |a, b| a + b) }
    pub fn sub(self, o: Num) -> R<Num> { self.two(o, |a, b| a - b, |a, b| a - b) }
    pub fn mul(self, o: Num) -> R<Num> { self.two(o, |a, b| a * b, |a, b| a * b) }
    pub fn div(self, o: Num) -> R<Num> {
        if o.zero() { return Err("Can't divide by zero".into()); }
        self.two(o, |a, b| a / b, |a, b| a / b)
    }
    fn neg(self) -> Num { match self { Exact(r) => Exact(-r), Near(f) => Near(-f) } }
    fn modulo(self, o: Num) -> R<Num> {
        if o.zero() { return Err("Can't divide by zero".into()); }
        self.two(o, |a, b| { let q = (&a / &b).floor(); a - b * q }, |a, b| a - b * (a / b).floor())
    }
    fn pow(self, o: Num) -> R<Num> {
        if self.zero() && o.f() < 0.0 { return Err("Can't divide by zero".into()); }
        if let (Exact(a), Some(n)) = (&self, o.whole().filter(|_| matches!(o, Exact(_)))) {
            if a.is_one() || (a.is_zero() && !n.is_zero()) { return Ok(self); }
            let bits = a.numer().bits().max(a.denom().bits());
            if let Some(n) = n.to_i32().filter(|n| bits.saturating_mul(n.unsigned_abs() as u64) <= MOST_BITS) {
                return Exact(Pow::pow(a.clone(), n)).ok();
            }
        }
        // the third root of -8 is -2, not an imaginary number
        if let (Exact(b), true) = (&o, self.f() < 0.0)
            && b.denom().is_odd() && !b.is_integer() {
            let v = (-self.f()).powf(o.f());
            return near(if b.numer().is_odd() { -v } else { v });
        }
        near(self.f().powf(o.f()))
    }
    fn sqrt(self) -> R<Num> {
        if self.f() < 0.0 { return Err("No root of a negative number".into()); }
        if let Exact(r) = &self {
            let (n, d) = (r.numer().sqrt(), r.denom().sqrt());
            if &n * &n == *r.numer() && &d * &d == *r.denom() { return Ok(Exact(BigRational::new(n, d))); }
        }
        near(self.f().sqrt())
    }
}

fn near(f: f64) -> R<Num> { Near(f).ok() }
fn r_log(_: &BigRational) -> f64 { f64::INFINITY }

/// Also right when numerator and denominator are both too large for f64
fn ratio_f64(r: &BigRational) -> f64 {
    if r.is_zero() { return 0.0; }
    let shift = r.numer().bits() as i64 - r.denom().bits() as i64 - 64;
    let q = if shift > 0 { r.numer() / (r.denom() << shift as usize) } else { (r.numer() << (-shift) as usize) / r.denom() };
    let f = q.to_f64().unwrap_or(f64::INFINITY);
    // in two steps, so that very small numbers don't become 0 halfway
    let half = (shift / 2).clamp(-2000, 2000) as i32;
    f * 2f64.powi(half) * 2f64.powi((shift - shift / 2).clamp(-2000, 2000) as i32)
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Angle { #[default] Deg, Rad, Grad }

#[derive(Clone, Default)]
pub struct Env {
    pub angle: Angle,
    /// the last result, for "ans"
    pub ans: Option<Num>,
    /// The line begins with this text, which stands for exactly this number (a result shown with fewer digits than it has)
    pub carry: Option<(String, Num)>,
}

#[derive(Clone, Debug, PartialEq)]
enum Tok { N(Num), Id(String), Op(char) }

fn scan(s: &str, env: &Env) -> R<Vec<Tok>> {
    let mut out = Vec::new();
    let mut c: Vec<char> = s.chars().collect();
    let mut i = 0;
    if let Some((t, n)) = &env.carry && !t.is_empty() && let Some(rest) = s.strip_prefix(t.as_str())
        && !rest.starts_with(|x: char| x.is_alphanumeric() || x == '.' || x == ',') {
        out.push(Tok::N(n.clone()));
        c = rest.chars().collect();
    }
    // the commas inside sum(1, 2) separate, all others are decimal commas
    let mut inside: Vec<bool> = Vec::new();
    while i < c.len() {
        let x = c[i];
        let listed = inside.last().copied().unwrap_or(false);
        if x.is_whitespace() || x == '\'' || x == '_' { i += 1; continue; }
        if x == '0' && matches!(c.get(i + 1), Some('x' | 'b' | 'o')) {
            let radix = match c[i + 1] { 'x' => 16, 'b' => 2, _ => 8 };
            let end = (i + 2..c.len()).find(|&k| !c[k].is_digit(radix)).unwrap_or(c.len());
            let t: String = c[i + 2..end].iter().collect();
            out.push(Tok::N(Exact(BigRational::from_integer(BigInt::parse_bytes(t.as_bytes(), radix).ok_or("Unfinished number")?))));
            i = end;
            continue;
        }
        let point = |k: usize| c.get(k) == Some(&'.') || (c.get(k) == Some(&',') && !listed);
        if x.is_ascii_digit() || (point(i) && c.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let (mut digits, mut after, mut dot) = (String::new(), 0i64, false);
            while i < c.len() {
                if c[i].is_ascii_digit() { digits.push(c[i]); after += dot as i64; }
                else if point(i) { if dot { return Err("Two decimal points".into()); } dot = true; }
                else if !(matches!(c[i], ' ' | '\'' | '_') && c.get(i + 1).is_some_and(|d| d.is_ascii_digit())) { break; }
                i += 1;
            }
            // 2e5, but not 2e (2 times e)
            if matches!(c.get(i), Some('e' | 'E')) {
                let sign = matches!(c.get(i + 1), Some('+' | '-' | '−'));
                let from = i + 1 + sign as usize;
                let end = (from..c.len()).find(|&k| !c[k].is_ascii_digit()).unwrap_or(c.len());
                if end > from {
                    let e: i64 = c[from..end].iter().collect::<String>().parse().map_err(|_| TOO_BIG)?;
                    after -= if sign && c[i + 1] != '+' { -e } else { e };
                    i = end;
                }
            }
            if after.abs() > 10_000 { return Err(TOO_BIG.into()); }
            let n = BigInt::parse_bytes(digits.as_bytes(), 10).ok_or("Unfinished number")?;
            let ten = Pow::pow(BigInt::from(10), after.unsigned_abs() as u32);
            out.push(Tok::N(Exact(if after > 0 { BigRational::new(n, ten) } else { BigRational::from_integer(n * ten) })));
            continue;
        }
        if x.is_alphabetic() {
            // log2, log10 and atan2 end in digits
            let mut end = (i..c.len()).find(|&k| !c[k].is_alphabetic()).unwrap_or(c.len());
            let mut w: String = c[i..end].iter().collect::<String>().to_lowercase();
            if w == "log" {
                for d in ["10", "2"] {
                    let n = end + d.len();
                    if n < c.len() && c[end..n].iter().collect::<String>() == d && c[n] == '(' { w += d; end = n; break; }
                }
            }
            out.push(Tok::Id(w));
            i = end;
            continue;
        }
        i += 1;
        let op = match x {
            '×' | '·' | '∙' => '*', '÷' | ':' => '/', '−' | '–' => '-', '[' | '{' => '(', ']' | '}' => ')',
            '*' if c.get(i) == Some(&'*') => { i += 1; '^' }
            '²' => { out.extend([Tok::Op('^'), Tok::N(Num::int(2))]); continue }
            '³' => { out.extend([Tok::Op('^'), Tok::N(Num::int(3))]); continue }
            'π' => { out.push(Tok::Id("pi".into())); continue }
            ',' => ';',
            '+' | '-' | '*' | '/' | '^' | '(' | ')' | '!' | '%' | ';' | '√' | '∛' => x,
            '=' if out.last().is_some() && c[i..].iter().all(|c| c.is_whitespace()) => continue,
            _ => return Err(format!("I don't know \"{x}\"")),
        };
        if op == '(' { inside.push(matches!(out.last(), Some(Tok::Id(f)) if is_list(f))); }
        if op == ')' { inside.pop(); }
        out.push(Tok::Op(op));
    }
    Ok(out)
}

fn is_list(f: &str) -> bool {
    matches!(f, "sum" | "avg" | "mean" | "median" | "min" | "max" | "stdev" | "stdevp" | "ncr" | "npr" | "gcd" | "lcm" | "root" | "logb" | "mod" | "atan2" | "hypot")
}

struct Parser<'a> { t: Vec<Tok>, i: usize, env: &'a Env, deep: usize }

/// A value, and whether it was written as a percentage: 200 + 10% is 220
type Val = (Num, bool);

pub fn eval(s: &str, env: &Env) -> R<Num> {
    let t = scan(s, env)?;
    if t.is_empty() { return Err(String::new()); }
    let mut p = Parser { t, i: 0, env, deep: 0 };
    let v = p.sum()?;
    if p.i < p.t.len() { return Err("Something is left over at the end".into()); }
    Ok(v)
}

impl Parser<'_> {
    fn op(&self) -> Option<char> { match self.t.get(self.i) { Some(Tok::Op(c)) => Some(*c), _ => None } }
    fn eat(&mut self, c: char) -> bool { let y = self.op() == Some(c); self.i += y as usize; y }

    fn sum(&mut self) -> R<Num> {
        self.deep += 1;
        if self.deep > 200 { return Err("Too many brackets".into()); }
        let mut a = self.product()?.0;
        while let Some(o @ ('+' | '-')) = self.op() {
            self.i += 1;
            let (mut b, percent) = self.product()?;
            if percent { b = b.mul(a.clone())?; }
            a = if o == '+' { a.add(b)? } else { a.sub(b)? };
        }
        self.deep -= 1;
        Ok(a)
    }

    fn product(&mut self) -> R<Val> {
        let mut a = self.sign()?;
        loop {
            let o = match self.t.get(self.i) {
                Some(Tok::Op('*')) => { self.i += 1; '*' }
                Some(Tok::Op('/')) => { self.i += 1; '/' }
                Some(Tok::Id(w)) if w == "mod" && self.t.get(self.i + 1) != Some(&Tok::Op('(')) => { self.i += 1; 'm' }
                // 2π, 3(4+5), 2sin(30)
                Some(Tok::Id(_) | Tok::N(_) | Tok::Op('(' | '√' | '∛')) => '*',
                _ => return Ok(a),
            };
            let b = self.sign()?.0;
            a = (match o { '*' => a.0.mul(b)?, '/' => a.0.div(b)?, _ => a.0.modulo(b)? }, false);
        }
    }

    fn sign(&mut self) -> R<Val> {
        self.deep += 1;
        if self.deep > 400 { return Err("Too many signs".into()); }
        let r = if self.eat('-') { let v = self.sign()?; (v.0.neg(), v.1) } else if self.eat('+') { self.sign()? } else { self.power()? };
        self.deep -= 1;
        Ok(r)
    }

    fn power(&mut self) -> R<Val> {
        let (a, percent) = self.after()?;
        if self.eat('^') {
            let b = self.sign()?.0; // from the right: 2^3^2 is 2^9
            return Ok((a.pow(b)?, false));
        }
        Ok((a, percent))
    }

    fn after(&mut self) -> R<Val> {
        let (mut a, mut percent) = (self.atom()?, false);
        loop {
            if self.eat('!') { a = factorial(a)?; percent = false; }
            else if self.op() == Some('%') { self.i += 1; a = a.div(Num::int(100))?; percent = true; }
            else { return Ok((a, percent)); }
        }
    }

    /// up to the closing bracket, which may be missing at the end of the line
    fn list(&mut self) -> R<Vec<Num>> {
        let mut v = vec![self.sum()?];
        while self.eat(';') { v.push(self.sum()?); }
        if !self.eat(')') && self.i < self.t.len() { return Err("A bracket is missing".into()); }
        Ok(v)
    }

    fn atom(&mut self) -> R<Num> {
        let t = self.t.get(self.i).cloned().ok_or("Not finished yet")?;
        self.i += 1;
        match t {
            Tok::N(n) => Ok(n),
            Tok::Op('(') => { let mut v = self.list()?; if v.len() == 1 { Ok(v.remove(0)) } else { Err("One number expected in the brackets".into()) } }
            Tok::Op('√') => self.power_free()?.sqrt(),
            Tok::Op('∛') => cbrt(self.power_free()?),
            Tok::Op(c) => Err(format!("A number is missing before \"{c}\"")),
            Tok::Id(w) => match w.as_str() {
                "pi" | "π" => Ok(Near(std::f64::consts::PI)),
                "tau" => Ok(Near(std::f64::consts::TAU)),
                "e" => Ok(Near(std::f64::consts::E)),
                "phi" | "φ" => Ok(Near((1.0 + 5f64.sqrt()) / 2.0)),
                "ans" => self.env.ans.clone().ok_or("No result yet".into()),
                _ if !known(&w) => Err(format!("I don't know \"{w}\"")),
                _ => {
                    let v = if self.eat('(') { self.list()? } else { vec![self.power_free()?] };
                    call(&w, v, self.env.angle)
                }
            },
        }
    }
    /// √9 + 1 is 4, √-1 an error and √2! the root of 2!
    fn power_free(&mut self) -> R<Num> {
        self.deep += 1;
        if self.deep > 400 { return Err("Too many roots".into()); }
        let r = if self.eat('-') { self.after()?.0.neg() } else { self.after()?.0 };
        self.deep -= 1;
        Ok(r)
    }
}

const ONE: [&str; 28] = ["sin", "cos", "tan", "asin", "acos", "atan", "sinh", "cosh", "tanh", "asinh", "acosh", "atanh", "ln", "log", "lg", "log10", "log2", "ld", "exp", "sqrt", "cbrt", "abs", "floor", "ceil", "round", "int", "frac", "fact"];
fn known(w: &str) -> bool { ONE.contains(&w) || is_list(w) || matches!(w, "arcsin" | "arccos" | "arctan" | "sign") }

fn cbrt(a: Num) -> R<Num> {
    if let Exact(r) = &a {
        let (n, d) = (r.numer().cbrt(), r.denom().cbrt());
        if &n * &n * &n == *r.numer() && &d * &d * &d == *r.denom() { return Ok(Exact(BigRational::new(n, d))); }
    }
    near(a.f().cbrt())
}

fn factorial(a: Num) -> R<Num> {
    match a.whole() {
        Some(n) if n.is_negative() => Err("Not defined".into()),
        Some(n) => {
            let n = n.to_u32().filter(|n| *n <= 3000).ok_or(TOO_BIG)?;
            Ok(Exact(BigRational::from_integer((2..=n).fold(BigInt::one(), |a, b| a * b))))
        }
        None if a.f() > 170.7 => Err(TOO_BIG.into()),
        None => near(gamma(a.f() + 1.0)),
    }
}

/// Lanczos' approximation, for 0.5!
fn gamma(x: f64) -> f64 {
    use std::f64::consts::PI;
    if x < 0.5 { return PI / ((PI * x).sin() * gamma(1.0 - x)); }
    const G: [f64; 9] = [0.999_999_999_999_809_9, 676.520_368_121_885_1, -1_259.139_216_722_402_8, 771.323_428_777_653_1, -176.615_029_162_140_6, 12.507_343_278_686_905, -0.138_571_095_265_720_12, 9.984_369_578_019_572e-6, 1.505_632_735_149_311_6e-7];
    let x = x - 1.0;
    let s = G.iter().enumerate().skip(1).fold(G[0], |s, (i, g)| s + g / (x + i as f64));
    let t = x + 7.5;
    (2.0 * PI).sqrt() * t.powf(x + 0.5) * (-t).exp() * s
}

/// Quarter turns and 30° are exact: sin(180°) is 0, not 1.2e-16
fn trig(f: &str, a: Num, angle: Angle) -> R<Num> {
    let turn = match angle { Angle::Deg => 360, Angle::Grad => 400, Angle::Rad => 0 };
    if turn != 0 && let Exact(r) = &a {
        let t = BigRational::from_integer(turn.into());
        // how many twelfths of a turn
        let twelfth = (Exact(r.clone()).modulo(Exact(t.clone()))?).mul(Num::int(12))?.div(Exact(t.clone()))?;
        if let Some(k) = twelfth.whole().and_then(|k| k.to_i64()) {
            let half = |n: i64| Exact(BigRational::new(n.into(), 2.into()));
            let sin = |k: i64| match k.rem_euclid(12) { 0 | 6 => Some(0), 1 | 5 => Some(1), 3 => Some(2), 7 | 11 => Some(-1), 9 => Some(-2), _ => None };
            match f {
                "sin" => if let Some(v) = sin(k) { return Ok(half(v)); },
                "cos" => if let Some(v) = sin(k + 3) { return Ok(half(v)); },
                _ => match k.rem_euclid(6) { 0 => return Ok(Num::int(0)), 3 => return Err("Not defined".into()), _ => {} },
            }
        }
        let eighth = (Exact(r.clone()).modulo(Exact(t.clone()))?).mul(Num::int(8))?.div(Exact(t))?;
        if f == "tan" && let Some(k) = eighth.whole().and_then(|k| k.to_i64()) && k % 2 == 1 { return Ok(Num::int(if k % 4 == 1 { 1 } else { -1 })); }
        // near 0, so that large angles stay exact
        let small = Exact(r.clone()).modulo(Num::int(turn))?.f().to_radians() * if angle == Angle::Grad { 0.9 } else { 1.0 };
        return near(match f { "sin" => small.sin(), "cos" => small.cos(), _ => small.tan() });
    }
    let x = a.f() * match angle { Angle::Deg => std::f64::consts::PI / 180.0, Angle::Grad => std::f64::consts::PI / 200.0, Angle::Rad => 1.0 };
    let v = match f { "sin" => x.sin(), "cos" => x.cos(), _ => x.tan() };
    if f == "tan" && v.abs() > 1e15 { return Err("Not defined".into()); }
    near(if v.abs() < 4e-16 { 0.0 } else { v })
}

fn call(w: &str, v: Vec<Num>, angle: Angle) -> R<Num> {
    let n = v.len();
    let count = Num::int(n as i64);
    let two = || if n == 2 { Ok((v[0].clone(), v[1].clone())) } else { Err(format!("{w} needs two numbers: {w}(a; b)")) };
    let back = |x: f64| near(match angle { Angle::Deg => x.to_degrees(), Angle::Grad => x.to_degrees() / 0.9, Angle::Rad => x });
    let total = || v.iter().cloned().try_fold(Num::int(0), Num::add);
    let by_size = || { let mut s = v.clone(); s.sort_by(|a, b| match (a, b) { (Exact(a), Exact(b)) => a.cmp(b), _ => a.f().total_cmp(&b.f()) }); s };
    let whole = |a: Num| a.whole().ok_or_else(|| format!("{w} needs whole numbers"));
    match w {
        "sum" => return total(),
        "avg" | "mean" => return total()?.div(count),
        "min" => return Ok(by_size().remove(0)),
        "max" => return Ok(by_size().remove(n - 1)),
        "median" => { let s = by_size(); return s[(n - 1) / 2].clone().add(s[n / 2].clone())?.div(Num::int(2)); }
        "stdev" | "stdevp" => {
            let less = (w == "stdev") as i64;
            if n as i64 <= less { return Err("Needs more numbers".into()); }
            let mean = total()?.div(count)?;
            let q = v.iter().cloned().try_fold(Num::int(0), |q, x| { let d = x.sub(mean.clone())?; q.add(d.clone().mul(d)?) })?;
            return q.div(Num::int(n as i64 - less))?.sqrt();
        }
        "gcd" | "lcm" => {
            let mut it = v.iter().cloned().map(whole);
            let mut a = it.next().ok_or("Needs numbers")??;
            for b in it { let b = b?; a = if w == "gcd" { a.gcd(&b) } else { a.lcm(&b) }; }
            return Exact(BigRational::from_integer(a)).ok();
        }
        "ncr" | "npr" => {
            let (a, b) = two()?;
            let (a, b) = (whole(a)?.to_u64().ok_or(TOO_BIG)?, whole(b)?.to_u64().ok_or(TOO_BIG)?);
            if b > a { return Ok(Num::int(0)); }
            let k = if w == "ncr" { b.min(a - b) } else { b };
            if k > 3000 { return Err(TOO_BIG.into()); }
            let mut r = BigInt::one();
            for i in 0..k { r *= a - i; if w == "ncr" { r /= i + 1; } }
            return Exact(BigRational::from_integer(r)).ok();
        }
        "mod" => { let (a, b) = two()?; return a.modulo(b); }
        "root" => { let (a, b) = two()?; return a.pow(Num::int(1).div(b)?).map(tidy); }
        "logb" => { let (a, b) = two()?; return log(a.f(), b.f().ln()); }
        "atan2" => { let (a, b) = two()?; return back(a.f().atan2(b.f())); }
        "hypot" => { let (a, b) = two()?; return a.clone().mul(a)?.add(b.clone().mul(b)?)?.sqrt(); }
        _ => {}
    }
    if n != 1 { return Err(format!("{w} takes one number")); }
    let a = v[0].clone();
    let x = a.f();
    let part = |f: fn(&BigRational) -> BigRational, g: fn(f64) -> f64| match &a { Exact(r) => Ok(Exact(f(r))), Near(x) => near(g(*x)) };
    match w {
        "sin" | "cos" | "tan" => trig(w, a, angle),
        "asin" | "arcsin" => back(x.asin()).map(tidy),
        "acos" | "arccos" => back(x.acos()).map(tidy),
        "atan" | "arctan" => back(x.atan()).map(tidy),
        "sinh" => near(x.sinh()), "cosh" => near(x.cosh()), "tanh" => near(x.tanh()),
        "asinh" => near(x.asinh()), "acosh" => near(x.acosh()), "atanh" => near(x.atanh()),
        "ln" => log(x, 1.0),
        "log" | "lg" | "log10" => if x > 0.0 { near(x.log10()).map(tidy) } else { log(x, 1.0) },
        "log2" | "ld" => if x > 0.0 { near(x.log2()).map(tidy) } else { log(x, 1.0) },
        "exp" => near(x.exp()),
        "sqrt" => a.sqrt(),
        "cbrt" => cbrt(a),
        "abs" => Ok(if x < 0.0 { a.neg() } else { a }),
        "floor" => part(|r| r.floor(), f64::floor),
        "ceil" => part(|r| r.ceil(), f64::ceil),
        "round" => part(|r| r.round(), f64::round),
        "int" => part(|r| r.trunc(), f64::trunc),
        "frac" => part(|r| r.fract(), f64::fract),
        "fact" => factorial(a),
        "sign" => Ok(Num::int(if x > 0.0 { 1 } else if x < 0.0 { -1 } else { 0 })),
        _ => Err(format!("I don't know \"{w}\"")),
    }
}

fn log(x: f64, base: f64) -> R<Num> {
    if x <= 0.0 { return Err("No logarithm of 0 or less".into()); }
    near(x.ln() / base).map(tidy)
}

/// 2.9999999999999996 is 3 when it is only the last bit
fn tidy(n: Num) -> Num {
    match n { Near(f) if (f - f.round()).abs() < 4e-16 * f.abs().max(1.0) => Near(f.round()), n => n }
}

/// `digits` significant digits, rounded; an exponent where the number would not be readable
pub fn show(n: &Num, digits: usize) -> String {
    let (r, digits) = match n {
        Exact(r) => (r.clone(), digits),
        Near(f) => match BigRational::from_float(*f) { Some(r) => (r, digits.min(14)), None => return "?".into() },
    };
    if r.is_zero() { return "0".into(); }
    let sign = if r.is_negative() { "-" } else { "" };
    let r = r.abs();
    if matches!(n, Exact(_)) && r.is_integer() {
        let s = r.to_integer().to_string();
        if s.len() <= digits.max(24) { return format!("{sign}{s}"); }
    }
    let ten = |n: i64| -> BigRational { let p = BigRational::from_integer(Pow::pow(BigInt::from(10), n.unsigned_abs() as u32)); if n < 0 { p.recip() } else { p } };
    // the place of the first digit: 1 for 0.0x is -2
    let mut e = ((r.numer().bits() as f64 - r.denom().bits() as f64) * std::f64::consts::LOG10_2).floor() as i64;
    while r >= ten(e + 1) { e += 1; }
    while r < ten(e) { e -= 1; }
    let mut m = (&r * ten(digits as i64 - 1 - e)).round().to_integer();
    if m == Pow::pow(BigInt::from(10), digits as u32) { m /= 10; e += 1; }
    let s = m.to_string();
    let s = s.trim_end_matches('0');
    if e >= digits as i64 || e < -7 {
        let (a, b) = s.split_at(1);
        return format!("{sign}{a}{}{b}e{e}", if b.is_empty() { "" } else { "." });
    }
    if e < 0 { return format!("{sign}0.{}{s}", "0".repeat((-e - 1) as usize)); }
    let e = e as usize + 1;
    if s.len() <= e { return format!("{sign}{s}{}", "0".repeat(e - s.len())); }
    format!("{sign}{}.{}", &s[..e], &s[e..])
}

/// The result as a fraction ("7/12"), when it is one that says something
pub fn fraction(n: &Num) -> Option<String> {
    let Exact(r) = n else { return None };
    (!r.is_integer() && r.denom() <= &BigInt::from(100_000) && r.numer().abs() <= BigInt::from(100_000_000)).then(|| format!("{}/{}", r.numer(), r.denom()))
}

/// 1234567.891 -> 1 234 567.891 with a thin space; anything that is not a number stays
pub fn grouped(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        let alone = i == 0 || !(c[i - 1].is_alphanumeric() || c[i - 1] == '.' || c[i - 1] == ',');
        if c[i].is_ascii_digit() && alone {
            let end = (i..c.len()).find(|&k| !c[k].is_ascii_digit()).unwrap_or(c.len());
            for k in i..end {
                if k > i && (end - k) % 3 == 0 && end - i > 3 { out.push('\u{2009}'); }
                out.push(c[k]);
            }
            i = end;
        } else { out.push(c[i]); i += 1; }
    }
    out
}

// ---- programmer mode: whole numbers of 8 to 64 bits ----

/// `radix` is the one numbers are typed in. The result is cut to `bits` like in a program
pub fn eval_bits(s: &str, radix: u32, bits: u32, signed: bool) -> R<u64> {
    let mut t: Vec<(String, u64)> = Vec::new();
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if c[i].is_whitespace() { i += 1; continue; }
        if c[i].is_ascii_alphanumeric() {
            let end = (i..c.len()).find(|&k| !c[k].is_ascii_alphanumeric()).unwrap_or(c.len());
            let w: String = c[i..end].iter().collect::<String>().to_lowercase();
            i = end;
            let op = match w.as_str() { "and" => "&", "or" => "|", "xor" => "^", "not" => "~", "mod" => "%", "shl" => "<", "shr" => ">", _ => "" };
            if !op.is_empty() { t.push((op.into(), 0)); continue; }
            let (r, d) = match w.get(..2) { Some("0x") => (16, &w[2..]), Some("0b") if radix != 16 => (2, &w[2..]), Some("0o") => (8, &w[2..]), _ => (radix, &w[..]) };
            let n = u128::from_str_radix(d, r).map_err(|_| format!("\"{w}\" is not a number here"))?;
            if n > (u64::MAX >> (64 - bits)) as u128 { return Err(format!("Doesn't fit into {bits} bits")); }
            t.push((String::new(), n as u64));
            continue;
        }
        let op = match c[i] { '×' => '*', '÷' => '/', '−' => '-', x => x };
        i += 1;
        if matches!(op, '<' | '>') { if c.get(i) != Some(&op) { return Err("Not finished yet".into()); } i += 1; }
        if !"+-*/%&|^~<>()=".contains(op) { return Err(format!("I don't know \"{op}\"")); }
        if op != '=' { t.push((op.to_string(), 0)); }
    }
    if t.is_empty() { return Err(String::new()); }
    let mut p = Bits { t, i: 0, bits, signed, deep: 0 };
    let v = p.level(0)?;
    if p.i < p.t.len() { return Err("Something is left over at the end".into()); }
    Ok(v)
}

/// The number as it is meant: 0xFF in 8 signed bits is -1
pub fn meant(v: u64, bits: u32, signed: bool) -> i128 {
    if signed { (((v << (64 - bits)) as i64) >> (64 - bits)) as i128 } else { v as i128 }
}

struct Bits { t: Vec<(String, u64)>, i: usize, bits: u32, signed: bool, deep: usize }
impl Bits {
    fn cut(&self, v: i128) -> u64 { v as u64 & (u64::MAX >> (64 - self.bits)) }
    fn level(&mut self, l: usize) -> R<u64> {
        // as in C
        const LEVELS: [&[&str]; 6] = [&["|"], &["^"], &["&"], &["<", ">"], &["+", "-"], &["*", "/", "%"]];
        if l == LEVELS.len() { return self.atom(); }
        let mut a = self.level(l + 1)?;
        while let Some(o) = self.t.get(self.i).map(|t| t.0.clone()).filter(|o| LEVELS[l].contains(&o.as_str())) {
            self.i += 1;
            let b = self.level(l + 1)?;
            let (x, y) = (meant(a, self.bits, self.signed), meant(b, self.bits, self.signed));
            a = self.cut(match o.as_str() {
                "|" => x | y, "^" => x ^ y, "&" => x & y,
                "<" => if (0..64).contains(&y) { ((a as u128) << y) as i128 } else { 0 },
                ">" => if y >= 0 { x >> y.min(127) } else { 0 },
                "+" => x + y, "-" => x - y, "*" => x.wrapping_mul(y),
                _ if y == 0 => return Err("Can't divide by zero".into()),
                "/" => x / y, _ => x % y,
            });
        }
        Ok(a)
    }
    fn atom(&mut self) -> R<u64> {
        self.deep += 1;
        if self.deep > 200 { return Err("Too many brackets".into()); }
        let (o, n) = self.t.get(self.i).cloned().ok_or("Not finished yet")?;
        self.i += 1;
        let r = match o.as_str() {
            "" => n,
            "-" => { let v = self.atom()?; self.cut(-(v as i128)) }
            "+" => self.atom()?,
            "~" => { let v = self.atom()?; self.cut(!(v as i128)) }
            "(" => { let v = self.level(0)?; if self.t.get(self.i).is_some_and(|t| t.0 == ")") { self.i += 1; } v }
            _ => return Err(format!("A number is missing before \"{o}\"")),
        };
        self.deep -= 1;
        Ok(r)
    }
}

/// in groups that are easy to read: FF 00, 1010 0101
pub fn in_base(v: u64, radix: u32, bits: u32, signed: bool) -> String {
    let (s, by) = match radix { 16 => (format!("{v:X}"), 4), 8 => (format!("{v:o}"), 3), 2 => (format!("{v:b}"), 4), _ => return grouped(&meant(v, bits, signed).to_string()) };
    s.as_bytes().rchunks(by).rev().map(|c| std::str::from_utf8(c).unwrap_or("")).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn e(s: &str) -> String { match eval(s, &Env::default()) { Ok(n) => show(&n, 20), Err(e) => format!("! {e}") } }

    #[test]
    fn everyday() {
        for (a, b) in [("0.1+0.2", "0.3"), ("1/3*3", "1"), ("2+3*4", "14"), ("(2+3)*4", "20"), ("2^3^2", "512"), ("-2^2", "-4"), ("(-2)^2", "4"), ("2^-2", "0.25"),
            ("200+10%", "220"), ("200-10%", "180"), ("50%", "0.5"), ("200*10%", "20"), ("2(3+4)", "14"), ("1,5+1,5", "3"), ("1 000 000+1", "1000001"), ("5!", "120"),
            ("2−−3", "5"), ("10 mod 3", "1"), ("-1 mod 3", "2"), ("3×4÷2", "6"), ("1e3", "1000"), ("1.5e-3", "0.0015"), ("(1+2", "3"), ("7=", "7"), ("0x1F+1", "32"), ("3²+4²", "25"),
            ("99999999999*99999999999", "9999999999800000000001"), ("1/3", "0.33333333333333333333"), ("2/3", "0.66666666666666666667"), ("1/1e9", "1e-9"), ("10^30", "1e30")] {
            assert_eq!(e(a), b, "{a}");
        }
    }
    #[test]
    fn science() {
        for (a, b) in [("sin(30)", "0.5"), ("sin(180)", "0"), ("cos(60)", "0.5"), ("cos(90)", "0"), ("tan(45)", "1"), ("tan(135)", "-1"), ("sin 90", "1"), ("asin(0.5)", "30"), ("acos(0.5)", "60"),
            ("√16", "4"), ("√(1/4)", "0.5"), ("√2", "1.4142135623731"), ("∛27", "3"), ("sqrt(16)+1", "5"), ("root(8;3)", "2"), ("(-8)^(1/3)", "-2"), ("ln(e)", "1"), ("log(1000)", "3"), ("log2(8)", "3"), ("logb(8;2)", "3"),
            ("0.5!", "0.88622692545276"), ("ncr(5;2)", "10"), ("npr(5,2)", "20"), ("gcd(12;18)", "6"), ("lcm(4,6)", "12"), ("2π", "6.2831853071796"), ("2pi", "6.2831853071796"),
            ("avg(1,2,3,4)", "2.5"), ("median(3;1;2)", "2"), ("stdev(2,4,4,4,5,5,7,9)", "2.1380899352994"), ("stdevp(2,4,4,4,5,5,7,9)", "2"), ("max(1.5, 2.5)", "2.5"), ("abs(-3)", "3"), ("round(2.5)", "3"), ("sin(360000000000030)", "0.5"), ("√9+1", "4")] {
            assert_eq!(e(a), b, "{a}");
        }
        let rad = Env { angle: Angle::Rad, ..Env::default() };
        assert_eq!(show(&eval("sin(pi)", &rad).unwrap(), 20), "0");
        assert_eq!(show(&eval("sin(1)", &rad).unwrap(), 20), "0.8414709848079");
    }
    #[test]
    fn mistakes_get_an_answer() {
        for s in ["1/0", "√-1", "ln(0)", "tan(90)", "0^-1", "2+", "*2", "foo(2)", "1..2", "9^9^9^9", "99999!", "1e99999999", ")", "2)", "ncr(5)", "sum(", "0x", "ans", "gcd(1.5;2)", "$", "asin(2)", "10^400*1.1^0.5*10^10000", "1 mod 0"] {
            assert!(e(s).starts_with('!'), "{s}: {}", e(s));
        }
        for c in ["(", "-", "√", "sin", "2^", "sin("] { let _ = e(&c.repeat(5000)); let _ = eval_bits(&c.repeat(5000), 10, 64, true); }
    }
    #[test]
    fn a_result_goes_on_with_all_its_digits() {
        let third = eval("1/3", &Env::default()).unwrap();
        let env = Env { ans: Some(third.clone()), carry: Some((show(&third, 20), third)), ..Env::default() };
        assert_eq!(show(&eval("0.33333333333333333333*3", &env).unwrap(), 20), "1");
        assert_eq!(show(&eval("ans*3", &env).unwrap(), 20), "1");
        assert_eq!(fraction(env.ans.as_ref().unwrap()).unwrap(), "1/3");
    }
    #[test]
    fn numbers_look_right() {
        assert_eq!(grouped("1234567.8912+100"), "1\u{2009}234\u{2009}567.8912+100");
        assert_eq!(show(&Near(1.0 / 3.0), 20), "0.33333333333333");
        assert_eq!(show(&Near(1e-300), 20), "1e-300");
        assert_eq!(e("2^200"), "1.6069380442589902755e60");
        assert_eq!(e("999999999999999999999999.9999"), "1e24");
    }
    #[test]
    fn bits() {
        let b = |s: &str, r, n, g| eval_bits(s, r, n, g).map(|v| meant(v, n, g)).map_err(|_| ());
        assert_eq!(b("FF and 0F", 16, 64, true), Ok(15));
        assert_eq!(b("127+1", 10, 8, true), Ok(-128));
        assert_eq!(b("255+1", 10, 8, false), Ok(0));
        assert_eq!(b("not 0", 10, 8, true), Ok(-1));
        assert_eq!(b("not 0", 10, 64, false), Ok(u64::MAX as i128));
        assert_eq!(b("1<<4|1", 10, 32, true), Ok(17));
        assert_eq!(b("-8>>1", 10, 32, true), Ok(-4));
        assert_eq!(b("1010 xor 11", 2, 8, false), Ok(9));
        assert_eq!(b("7 mod 0", 10, 8, true), Err(()));
        assert_eq!(b("256", 10, 8, true), Err(()));
        assert_eq!(b("FFFFFFFFFFFFFFFF * FFFFFFFFFFFFFFFF", 16, 64, false), Ok(1));
        assert_eq!(in_base(0xFF00, 16, 64, true), "FF00");
        assert_eq!(in_base(0xA5, 2, 8, true), "1010 0101");
    }
}
