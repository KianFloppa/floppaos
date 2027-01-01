// SPDX-License-Identifier: GPL-3.0-or-later. The files and their pixels come from tools/make_tests.py
use super::*;
static PNGS: &[u8] = include_bytes!("../tests/data/png.bin");
struct Case { name: String, file: Vec<u8>, px: Vec<u8>, w: usize, h: usize }
fn cases() -> Vec<Case> {
    let (mut d, mut out) = (PNGS, vec![]);
    while !d.is_empty() {
        let le = |d: &[u8]| d.iter().rev().fold(0, |v, b| v << 8 | *b as usize);
        let (n, w, h, f, p) = (le(&d[..2]), le(&d[2..4]), le(&d[4..6]), le(&d[6..10]), le(&d[10..14]));
        let b = &d[14..];
        out.push(Case { name: String::from_utf8_lossy(&b[..n]).into(), file: b[n..n + f].into(), px: b[n + f..n + f + p].into(), w, h });
        d = &b[n + f + p..];
    }
    out
}
/// Xorshift: the same "random" numbers every time
struct Dice(u64);
impl Dice { fn roll(&mut self, n: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 % n.max(1) as u64) as usize } }

#[test]
fn every_kind_pixel_by_pixel() {
    let all = cases(); assert_eq!(all.len(), 92);
    for c in all { let i = decode(c.file, true).expect(&c.name); assert_eq!((i.w, i.h), (c.w, c.h), "{}", c.name); assert!(if c.px.len() == 4 { i.px.iter().all(|p| *p == c.px[..]) } else { i.px.as_flattened() == c.px }, "{}", c.name) }
}
#[test]
fn cut_files_say_so() {
    for c in cases() { for n in (0..c.file.len() - 16).step_by(1 + c.file.len() / 300) { assert!(decode(c.file[..n].into(), true).is_err() && decode(c.file[..n].into(), false).is_err(), "{} {n}", c.name) } }
}
#[test]
fn damaged_files_never_panic() {
    // without the checksums, so that the damage gets as far in as possible. FUZZ=1000 goes on for longer
    let times = std::env::var("FUZZ").ok().and_then(|n| n.parse().ok()).unwrap_or(40);
    let mut dice = Dice(std::env::var("SEED").ok().and_then(|n| n.parse().ok()).unwrap_or(42));
    let (mut good, mut all) = (0, 0);
    for c in cases() { for _ in 0..times {
        let mut f = c.file.clone();
        for _ in 0..1 + dice.roll(4) { let (i, v) = (dice.roll(f.len()), dice.roll(256) as u8); match dice.roll(4) { 0 => { f.insert(i, v) } 1 => { f.remove(i); } 2 => f[i] ^= 1 << (v & 7), _ => f[i] = v } }
        if dice.roll(8) == 0 { f.truncate(dice.roll(f.len())) }
        all += 1;
        if let Ok(i) = decode(f.clone(), false) { good += 1; assert_eq!(i.px.len(), i.w * i.h); let (w, l) = (4 + dice.roll(60), dice.roll(2) == 0); if let Some(d) = i.draw(Some(w), l) { assert_eq!(Drawn::unpack(&d.pack()), Some(d)) } }
        let _ = decode(f, true);
    } }
    assert!(good > all / 50, "{good} of {all}"); // else the test would not get past the start of the files
}
#[test]
fn damaged_packing_never_panics() {
    let mut dice = Dice(7);
    for _ in 0..3000 { let n = dice.roll(300); let d: Vec<u8> = (0..n).map(|_| dice.roll(256) as u8).collect(); let mut out = 0; let _ = inflate(&d, |p| { out += p.len(); if out > 1 << 20 { Err(BROKEN) } else { Ok(()) } }); }
}
fn file(head: [u8; 13], packed: &[u8]) -> Vec<u8> {
    let chunk = |k: &[u8], d: &[u8]| [&(d.len() as u32).to_be_bytes(), k, d, &crc(&[k, d].concat()).to_be_bytes()].concat();
    [b"\x89PNG\r\n\x1a\n".to_vec(), chunk(b"IHDR", &head), chunk(b"IDAT", packed), chunk(b"IEND", b"")].concat()
}
fn head(w: u32, h: u32, depth: u8, kind: u8) -> [u8; 13] { let (w, h) = (w.to_be_bytes(), h.to_be_bytes()); [w[0], w[1], w[2], w[3], h[0], h[1], h[2], h[3], depth, kind, 0, 0, 0] }
#[test]
fn false_sizes() {
    for h in [head(0, 5, 8, 0), head(u32::MAX, 1, 8, 6), head(16384, 16384, 16, 6), head(1, 1, 3, 0), head(1, 1, 4, 2), head(1, 1, 16, 3), head(1, 1, 8, 5), head(1, 1, 8, 3)] { assert!(decode(file(h, b"\x78\x9c\x03\0\0\0\0\x01"), true).is_err()) }
    // says it is big and brings nothing, and the other way round: says it is small and brings much
    assert_eq!(decode(file(head(10000, 10000, 8, 6), b"\x78\x9c\x03\0\0\0\0\x01"), true), Err(SHORT));
    let big = cases().pop().unwrap(); let z = big.file.windows(4).position(|w| w == b"IDAT").unwrap() + 4;
    assert_eq!(decode(file(head(4, 4, 8, 2), &big.file[z..big.file.len() - 16]), true), Err(BROKEN));
    assert_eq!(decode(include_bytes!("../tests/data/interlaced.png").to_vec(), true), Err(INTERLACED));
    assert_eq!(decode(b"hello".to_vec(), true), Err("it is not a PNG picture"));
}
#[test]
fn big_ones_get_smaller_while_they_are_read() {
    // 1300 x 1950 black and white points next to each other: grey, in the right size
    let (w, h) = (1300usize, 1950usize);
    let raw: Vec<u8> = (0..h).flat_map(|y| std::iter::once(0).chain((0..w.div_ceil(8)).map(move |_| if y % 2 == 0 { 0xaa } else { 0x55 }))).collect();
    let (mut z, mut a, mut b) = (b"\x78\x01".to_vec(), 1u32, 0u32);
    for (i, c) in raw.chunks(65535).enumerate() { z.push(((i + 1) * 65535 >= raw.len()) as u8); z.extend((c.len() as u16).to_le_bytes()); z.extend((!(c.len() as u16)).to_le_bytes()); z.extend(c) }
    for v in &raw { a = (a + *v as u32) % 65521; b = (b + a) % 65521 }
    z.extend((b << 16 | a).to_be_bytes());
    let i = decode(file(head(w as u32, h as u32, 1, 0), &z), true).unwrap();
    assert_eq!((i.w, i.h, i.px.len()), (325, 488, 325 * 488));
    assert!(i.px[..325 * 487].iter().all(|p| p[0] == 128 && p[3] == 255), "{:?}", i.px[0]);
}
fn image(w: usize, h: usize, f: impl Fn(usize, usize) -> Pixel) -> Image { Image { w, h, px: (0..w * h).map(|i| f(i % w, i / w)).collect() } }
#[test]
fn sizes() {
    let size = |w, h, n, l| { let d = image(w, h, |_, _| [1, 2, 3, 255]).draw(n, l).unwrap(); (d.w, d.places.len() / d.w) };
    assert_eq!((size(600, 600, None, false), size(600, 300, None, false), size(200, 640, None, false)), ((44, 22), (44, 11), (16, 26)));
    assert_eq!((size(600, 600, Some(60), false), size(1, 640, Some(200), false), size(640, 1, None, true)), ((60, 30), (1, 100), (44, 1)));
    assert_eq!((size(16, 16, None, false), size(44, 52, None, false), size(30, 30, None, false)), ((32, 16), (44, 26), (30, 15))); // little ones in whole steps
}
#[test]
fn averages_and_borders() {
    // the see-through part is cut off and does not darken the colour: red at the left, half of it nothing (black, see-through) at the right
    let i = image(100, 100, |x, y| if (10..90).contains(&x) && (10..90).contains(&y) && (x + y) % 2 == 0 { [200, 10, 10, 255] } else { [0; 4] });
    let d = i.draw(Some(20), false).unwrap();
    assert_eq!((d.w, d.places.len()), (20, 200)); assert!(d.places.iter().all(|p| *p == Place::Blocks(Some([200, 10, 10]), Some([200, 10, 10]))));
    assert_eq!(image(9, 9, |_, _| [255, 255, 255, 3]).draw(None, false), None);
    let half = image(2, 2, |x, _| [(x * 100) as u8, 0, 0, 255]).areas((0, 0, 2, 2), 1, 1); assert_eq!(half, [([50.0, 0.0, 0.0], 1.0)]);
}
#[test]
fn lines_for_the_terminal() {
    let d = Drawn { w: 3, places: vec![Place::Blocks(Some([1, 2, 3]), None), Place::Blocks(None, None), Place::Blocks(Some([1, 2, 3]), Some([4, 5, 6])), Place::Blocks(None, Some([4, 5, 6])), Place::Blocks(None, None), Place::Blocks(None, None)] };
    assert_eq!(d.lines(), ["\x1b[38;2;1;2;3m▀ \x1b[48;2;4;5;6m▀\x1b[0m", "\x1b[38;2;4;5;6m▄  \x1b[0m"]);
    let l = image(40, 40, |x, _| if x < 20 { [255; 4] } else { [90, 60, 30, 255] }).draw(Some(4), true).unwrap();
    assert_eq!(l.lines()[0], "\x1b[1m\x1b[38;2;255;255;255m@@\x1b[38;2;110;73;36m::\x1b[0m");
}
#[test]
fn kept_pictures_are_checked() {
    for d in [&[][..], &[0, 1], &[0, 0, 1], &[0, 1, 0], &[2, 1, 1, 0, 0, 0, 0], &[1, 1, 1, 65, 0, 0], &[0, 200, 200, 1]] { assert_eq!(Drawn::unpack(d), None) }
    assert_eq!(Drawn::unpack(&[1, 1, 1, 27, 1, 2, 3]).unwrap().places, [Place::Letter(0, [1, 2, 3])]); // no control letters out of a kept file
}
#[test]
fn others_by_their_name() { assert_eq!((other_kind(b"\xff\xd8\xff\xe0"), other_kind(b"RIFF1234WEBPVP8 "), other_kind(b"\0\0\0\x20ftypavif"), other_kind(b"<?xml?><svg>"), other_kind(b"\x89PNG")), (Some("JPEG"), Some("WebP"), Some("AVIF"), Some("SVG"), None)) }
