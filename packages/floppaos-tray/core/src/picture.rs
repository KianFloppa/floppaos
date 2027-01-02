// SPDX-License-Identifier: GPL-3.0-or-later
//! The pictures of apps. Raw pixels become small PNG files in a folder in memory, because the taskbar shows files; a file is named after
//! what is in it, so the same picture is written once. Icons that an app keeps in a folder of its own are looked up here.

use crate::value::V;
use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

/// More is never shown, not even on a very large taskbar
const SIDE: usize = 128;

fn root() -> PathBuf {
    let run = std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()).map_or_else(std::env::temp_dir, PathBuf::from);
    run.join("floppaos-tray")
}

/// The files of one tray, with how many items show each
pub struct Shelf {
    dir: PathBuf,
    used: HashMap<String, u32>,
    /// nobody needs them any more, but the taskbar may be reading them right now: they go with the next change
    old: Vec<String>,
}

impl Shelf {
    pub fn new() -> Shelf {
        // what a tray that ended has left behind
        for d in fs::read_dir(root()).into_iter().flatten().flatten() {
            if d.file_name().to_str().is_some_and(|n| n.parse::<u32>().is_ok() && !Path::new("/proc").join(n).exists()) {
                let _ = fs::remove_dir_all(d.path());
            }
        }
        Shelf { dir: root().join(std::process::id().to_string()), used: HashMap::new(), old: vec![] }
    }

    fn keep(&mut self, data: &[u8]) -> Option<String> {
        // FNV: only to tell pictures apart
        let sum = data.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3));
        let p = self.dir.join(format!("{sum:016x}.png"));
        let name = p.to_str()?.to_string();
        if !p.exists() {
            fs::DirBuilder::new().mode(0o700).recursive(true).create(&self.dir).ok()?;
            fs::write(&p, data).ok()?;
        }
        *self.used.entry(name.clone()).or_default() += 1;
        Some(name)
    }

    pub fn drop(&mut self, name: &str) {
        let Some(n) = self.used.get_mut(name) else { return };
        *n -= 1;
        if *n > 0 {
            return;
        }
        self.used.remove(name);
        let old = std::mem::replace(&mut self.old, vec![name.to_string()]);
        for o in old.iter().filter(|o| !self.used.contains_key(*o) && *o != name) {
            let _ = fs::remove_file(o);
        }
    }

    /// A picture that is a PNG already (icons in menus)
    pub fn png(&mut self, data: &[u8]) -> Option<String> { if data.starts_with(b"\x89PNG") && data.len() < 1 << 20 { self.keep(data) } else { None } }

    /// "a(iiay)": the same picture in several sizes, ARGB with the biggest byte first
    pub fn pixmaps(&mut self, l: &V) -> Option<String> {
        let sizes = l.list().iter().filter_map(|p| {
            let (w, h) = (usize::try_from(p.nth(0).num()).ok()?, usize::try_from(p.nth(1).num()).ok()?);
            ((1..=4096).contains(&w) && (1..=4096).contains(&h) && p.nth(2).bytes().len() >= w * h * 4).then(|| (w, h, p.nth(2).bytes()))
        });
        // the smallest one that is sharp at 48 pixels, else the largest
        let (w, h, argb) = sizes.min_by_key(|(w, h, _)| { let s = *w.max(h); if s >= 48 { s } else { 100_000 - s } })?;
        let (w, h, rgba) = shrink(w, h, argb);
        self.keep(&png(w, h, &rgba))
    }
}

/// Our own apps put a sign into their picture: a red dot for unread words (Chat) and while live or recording (Studio), yellow while paused.
/// The taskbar shows their icon from the theme, in the color that was chosen, and draws this sign over it
pub fn sign(l: &V) -> Option<&'static str> {
    let p = l.list().iter().max_by_key(|p| p.nth(0).num())?;
    let (w, h) = (usize::try_from(p.nth(0).num()).ok()?, usize::try_from(p.nth(1).num()).ok()?);
    let b = p.nth(2).bytes();
    if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) || b.len() < w * h * 4 {
        return None;
    }
    let near = |x: f32, y: f32, c: [u8; 3]| {
        let i = ((h as f32 * y) as usize * w + (w as f32 * x) as usize) * 4;
        b[i] > 200 && (0..3).all(|n| b[i + 1 + n].abs_diff(c[n]) < 40)
    };
    if near(0.77, 0.23, [237, 66, 69]) || near(0.8, 0.8, [255, 71, 87]) { Some("#ff4757") } else if near(0.44, 0.5, [240, 180, 60]) { Some("#f0b43c") } else { None }
}

impl Drop for Shelf {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.dir); }
}

/// To RGBA, and not larger than SIDE: every pixel is the middle of those that it stands for
fn shrink(w: usize, h: usize, argb: &[u8]) -> (usize, usize, Vec<u8>) {
    let by = (w.max(h) as f64 / SIDE as f64).max(1.0);
    let (nw, nh) = (((w as f64 / by).round() as usize).max(1), ((h as f64 / by).round() as usize).max(1));
    let mut out = Vec::with_capacity(nw * nh * 4);
    for y in 0..nh {
        let (y0, y1) = (y * h / nh, ((y + 1) * h / nh).max(y * h / nh + 1));
        for x in 0..nw {
            let (x0, x1) = (x * w / nw, ((x + 1) * w / nw).max(x * w / nw + 1));
            let (mut sum, mut all) = ([0u32; 3], 0u32);
            for sy in y0..y1 {
                for p in argb[(sy * w + x0) * 4..(sy * w + x1) * 4].chunks_exact(4) {
                    all += u32::from(p[0]);
                    (0..3).for_each(|i| sum[i] += u32::from(p[i + 1]) * u32::from(p[0]));
                }
            }
            out.extend(sum.map(|s| (s + all / 2).checked_div(all).unwrap_or(0) as u8));
            out.push((all / ((y1 - y0) * (x1 - x0)) as u32) as u8);
        }
    }
    (nw, nh, out)
}

/// PNG without packing: it only lives in memory
fn png(w: usize, h: usize, rgba: &[u8]) -> Vec<u8> {
    let mut o = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut part = |name: &[u8], data: &[u8]| {
        o.extend((data.len() as u32).to_be_bytes());
        let from = o.len();
        o.extend(name);
        o.extend(data);
        let sum = !o[from..].iter().fold(!0u32, |c, b| (0..8).fold(c ^ u32::from(*b), |c, _| if c & 1 == 1 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 }));
        o.extend(sum.to_be_bytes());
    };
    let mut head = [(w as u32).to_be_bytes(), (h as u32).to_be_bytes()].concat();
    head.extend([8, 6, 0, 0, 0]);
    part(b"IHDR", &head);
    let rows: Vec<u8> = rgba.chunks(w * 4).flat_map(|r| std::iter::once(0).chain(r.iter().copied())).collect();
    let mut z = vec![0x78, 1];
    let mut left = rows.chunks(0xffff).peekable();
    while let Some(c) = left.next() {
        z.push(u8::from(left.peek().is_none()));
        z.extend((c.len() as u16).to_le_bytes());
        z.extend((!(c.len() as u16)).to_le_bytes());
        z.extend(c);
    }
    let (a, b) = rows.iter().fold((1u32, 0u32), |(a, b), r| { let a = (a + u32::from(*r)) % 65521; (a, (b + a) % 65521) });
    z.extend((b << 16 | a).to_be_bytes());
    part(b"IDAT", &z);
    part(b"IEND", &[]);
    o
}

/// The file of an icon in the folder of an app: right in it, or in one of the usual folders for sizes below it
pub fn find(folder: &str, name: &str) -> Option<String> {
    if name.is_empty() || name.contains('/') || !folder.starts_with('/') {
        return None;
    }
    let mut best: Option<(u32, PathBuf)> = None;
    let mut look = |dir: &Path, size: u32| {
        for (end, more) in [("svg", 1), ("svgz", 1), ("png", 0), ("xpm", 0)] {
            let f = dir.join(format!("{name}.{end}"));
            if best.as_ref().is_none_or(|b| b.0 < size + more) && f.is_file() {
                best = Some((size + more, f));
            }
        }
    };
    let dirs = |d: &Path| fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).take(100).collect::<Vec<_>>();
    look(Path::new(folder), 2);
    for theme in std::iter::once(PathBuf::from(folder)).chain(dirs(Path::new(folder))) {
        for size in dirs(&theme) {
            let n = size.file_name().and_then(|n| n.to_str()).unwrap_or("");
            // above 128 there is nothing to gain
            let n = if n == "scalable" { 1000 } else { n.split('x').next().and_then(|n| n.parse::<u32>().ok()).map_or(1, |n| if n > 128 { 4 } else { n * 4 }) };
            look(&size, n);
            dirs(&size).iter().for_each(|d| look(d, n));
        }
    }
    best.and_then(|b| b.1.to_str().map(String::from))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pixels() {
        let (w, h, p) = shrink(1, 1, &[255, 1, 2, 3]);
        assert_eq!((w, h, p), (1, 1, vec![1, 2, 3, 255]));
        let (w, h, p) = shrink(512, 256, &[128, 9, 8, 7].repeat(512 * 256));
        assert_eq!((w, h, p.len(), &p[..4]), (128, 64, 128 * 64 * 4, &[9, 8, 7, 128][..]));
        assert!(png(1, 1, &[1, 2, 3, 4]).ends_with(&[0xae, 0x42, 0x60, 0x82]));
    }
}
