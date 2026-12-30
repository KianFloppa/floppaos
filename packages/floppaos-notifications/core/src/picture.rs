// SPDX-License-Identifier: GPL-3.0-or-later
//! Pictures that apps send along. Raw ones are made small and written as PNG into a folder in memory; files are copied there, because
//! many apps delete theirs a moment later.

use std::fs;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::PathBuf;

const SIDE: usize = 256;
/// The biggest file that is shown at all, and the biggest that is copied
const BIG: u64 = 40 << 20;
const COPY: u64 = 4 << 20;

/// Where the pictures and the line to the panel are: only this user can look in, and it is gone after signing out
pub fn dir() -> PathBuf {
    let run = std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()).map_or_else(|| PathBuf::from(format!("/tmp/floppaos-{}", crate::uid())), PathBuf::from);
    run.join("floppaos-notifications")
}

pub fn prepare() -> std::io::Result<()> {
    let d = dir();
    match fs::DirBuilder::new().mode(0o700).recursive(true).create(&d) {
        Ok(()) if fs::symlink_metadata(&d)?.is_dir() && fs::metadata(&d)?.uid() == crate::uid() => Ok(()),
        Ok(()) => Err(std::io::Error::other("the folder belongs to somebody else")),
        Err(e) => Err(e),
    }
}

/// Is it a file with something in it, and not too big?
pub fn fits(path: &str) -> bool { fs::metadata(path).is_ok_and(|m| m.is_file() && (1..=BIG).contains(&m.len())) }

/// A file of the app: ours from now on
pub fn keep(path: &str, name: &str) -> Option<String> {
    let m = fs::metadata(path).ok()?;
    if !m.is_file() || m.len() == 0 || m.len() > BIG {
        return None;
    }
    // things that belong to the system stay where they are
    if m.len() > COPY || path.starts_with("/usr/") {
        return Some(path.to_string());
    }
    let end = path.rsplit_once('.').map(|(_, e)| e).filter(|e| e.len() < 6 && e.bytes().all(|b| b.is_ascii_alphanumeric())).unwrap_or("img");
    let to = dir().join(format!("{name}.{end}"));
    fs::copy(path, &to).ok()?;
    Some(to.to_string_lossy().into_owned())
}

/// Raw pixels as in the hint "image-data"
pub struct Raw<'a> {
    pub width: i32,
    pub height: i32,
    pub stride: i32,
    pub bits: i32,
    pub channels: i32,
    pub pixels: &'a [u8],
}

/// Small enough to show: every pixel is the middle of those that it stands for
pub fn shrink(r: &Raw) -> Option<(usize, usize, Vec<u8>)> {
    let sane = |n: i32| usize::try_from(n).ok().filter(|n| (1..4096).contains(n));
    let (w, h, stride) = (sane(r.width)?, sane(r.height)?, usize::try_from(r.stride).ok()?);
    let c = r.channels as usize;
    if r.bits != 8 || !(r.channels == 3 || r.channels == 4) || stride < w * c || r.pixels.len() < stride.checked_mul(h - 1)? + w * c {
        return None;
    }
    let by = (w.max(h) as f64 / SIDE as f64).max(1.0);
    let (nw, nh) = (((w as f64 / by).round() as usize).max(1), ((h as f64 / by).round() as usize).max(1));
    let mut out = Vec::with_capacity(nw * nh * 4);
    for y in 0..nh {
        let (y0, y1) = (y * h / nh, ((y + 1) * h / nh).max(y * h / nh + 1));
        for x in 0..nw {
            let (x0, x1) = (x * w / nw, ((x + 1) * w / nw).max(x * w / nw + 1));
            let (mut sum, mut all) = ([0u32; 3], 0u32);
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let p = &r.pixels[sy * stride + sx * c..][..c];
                    let a = if c == 4 { p[3] as u32 } else { 255 };
                    all += a;
                    for i in 0..3 {
                        sum[i] += p[i] as u32 * a;
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            out.extend(sum.map(|s| (s + all / 2).checked_div(all).unwrap_or(0) as u8));
            out.push((all / n) as u8);
        }
    }
    Some((nw, nh, out))
}

fn crc(parts: [&[u8]; 2]) -> u32 {
    let mut c = !0u32;
    for b in parts.into_iter().flatten() {
        c ^= *b as u32;
        for _ in 0..8 {
            c = if c & 1 == 1 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 };
        }
    }
    !c
}

/// PNG without packing: it only lives in memory, and a small picture is not worth the time
pub fn png(w: usize, h: usize, rgba: &[u8]) -> Vec<u8> {
    let mut o = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut part = |name: &[u8], data: &[u8]| {
        o.extend((data.len() as u32).to_be_bytes());
        o.extend(name);
        o.extend(data);
        o.extend(crc([name, data]).to_be_bytes());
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
    let (mut a, mut b) = (1u32, 0u32);
    for r in &rows {
        a = (a + *r as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend((b << 16 | a).to_be_bytes());
    part(b"IDAT", &z);
    part(b"IEND", &[]);
    o
}

pub fn write(r: &Raw, name: &str) -> Option<String> {
    let (w, h, rgba) = shrink(r)?;
    let to = dir().join(format!("{name}.png"));
    fs::write(&to, png(w, h, &rgba)).ok()?;
    Some(to.to_string_lossy().into_owned())
}

/// Away with a picture that nobody shows any more, if it is one of ours
pub fn drop(path: &str) {
    if path.starts_with('/') && std::path::Path::new(path).parent() == Some(&dir()) {
        let _ = fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes() {
        let px = vec![200u8; 1000 * 500 * 4];
        let r = Raw { width: 1000, height: 500, stride: 4000, bits: 8, channels: 4, pixels: &px };
        let (w, h, p) = shrink(&r).unwrap();
        assert_eq!((w, h, p.len()), (256, 128, 256 * 128 * 4));
        assert_eq!(&p[..4], &[200; 4]);
        // more than there is, sizes that are none, a stride that is too short
        assert!(shrink(&Raw { height: 501, pixels: &px, ..r }).is_none());
        assert!(shrink(&Raw { width: -1, pixels: &px, ..r }).is_none());
        assert!(shrink(&Raw { stride: 100, pixels: &px, ..r }).is_none());
        assert!(shrink(&Raw { width: i32::MAX, stride: i32::MAX, pixels: &px, ..r }).is_none());
        assert!(shrink(&Raw { channels: 9, pixels: &px, ..r }).is_none());
        assert!(shrink(&Raw { width: 1, height: 1, stride: 3, bits: 8, channels: 3, pixels: &[1, 2, 3] }).unwrap().2 == [1, 2, 3, 255]);
    }
    #[test]
    fn a_real_png() {
        assert_eq!(crc([b"IEND", b""]), 0xae42_6082);
        let p = png(1, 1, &[1, 2, 3, 4]);
        assert!(p.starts_with(b"\x89PNG") && p.ends_with(&[0xae, 0x42, 0x60, 0x82]));
    }
}
