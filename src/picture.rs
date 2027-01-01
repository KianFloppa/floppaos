// A reader for PNG files and the way to make a picture small enough for a terminal. SPDX-License-Identifier: GPL-3.0-or-later
// The file can be anything somebody downloaded, so: every length is checked, nothing panics, and the memory stays small whatever the file says
// about itself. The picture is unpacked line by line and made smaller right then; it never stands in memory in full.

pub const FILE_LIMIT: u64 = 64 << 20;
const SIDE_LIMIT: usize = 16384;
const PIXEL_LIMIT: usize = 100_000_000;
const KEEP: usize = 640; // the longest side that is kept. A terminal shows 200 at most

/// Red, green, blue and how solid it is
pub type Pixel = [u8; 4];
#[derive(Debug, PartialEq)]
pub struct Image { pub w: usize, pub h: usize, pub px: Vec<Pixel> }

const SHORT: &str = "the file ends too early";
const BROKEN: &str = "the file is damaged";
type Res<T> = Result<T, &'static str>;

// ---- inflate (RFC 1951) ----
struct Bits<'a> { from: &'a [u8], at: usize, hold: u64, n: u32 }
impl Bits<'_> {
    fn fill(&mut self) { while self.n <= 56 && self.at < self.from.len() { self.hold |= (self.from[self.at] as u64) << self.n; self.at += 1; self.n += 8 } }
    fn take(&mut self, n: u32) -> Res<usize> {
        if self.n < n { self.fill(); if self.n < n { return Err(SHORT) } }
        let v = self.hold & ((1 << n) - 1); self.hold >>= n; self.n -= n; Ok(v as usize)
    }
}
/// A code as a table: the next `bits` bits are the place, what stands there is the symbol * 16 + its length (0: no such code)
struct Code { bits: u32, table: Vec<u16> }
impl Code {
    fn new(lengths: &[u8]) -> Res<Code> {
        let bits = lengths.iter().copied().max().unwrap_or(0).clamp(1, 15) as u32;
        let (mut table, mut code) = (vec![0u16; 1 << bits], 0u32);
        for len in 1..=bits {
            for (symbol, _) in lengths.iter().enumerate().filter(|l| *l.1 as u32 == len) {
                if code >> len != 0 { return Err(BROKEN) } // more codes than fit
                let mut i = (code.reverse_bits() >> (32 - len)) as usize;
                while i < table.len() { table[i] = (symbol as u16) << 4 | len as u16; i += 1 << len }
                code += 1;
            }
            code <<= 1;
        }
        Ok(Code { bits, table })
    }
    fn next(&self, b: &mut Bits) -> Res<usize> {
        if b.n < self.bits { b.fill() }
        let e = self.table[b.hold as usize & (self.table.len() - 1)];
        let len = e as u32 & 15;
        if len == 0 { return Err(if b.n < self.bits { SHORT } else { BROKEN }) }
        if len > b.n { return Err(SHORT) }
        b.hold >>= len; b.n -= len; Ok(e as usize >> 4)
    }
}
const WINDOW: usize = 32768;
/// What is unpacked: the last 32 KB stay for copies, everything goes on to `sink`
struct Out<F> { buf: Vec<u8>, sent: usize, sink: F }
impl<F: FnMut(&[u8]) -> Res<()>> Out<F> {
    fn room(&mut self) -> Res<()> {
        if self.buf.len() < WINDOW * 4 { return Ok(()) }
        self.flush()?; let from = self.buf.len() - WINDOW; self.buf.copy_within(from.., 0); self.buf.truncate(WINDOW); self.sent = WINDOW; Ok(())
    }
    fn flush(&mut self) -> Res<()> { (self.sink)(&self.buf[self.sent..])?; self.sent = self.buf.len(); Ok(()) }
}
/// Returns how many bytes of `from` were used
fn inflate(from: &[u8], sink: impl FnMut(&[u8]) -> Res<()>) -> Res<usize> {
    const LEN: [(u16, u8); 29] = [(3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2), (31, 2), (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5), (163, 5), (195, 5), (227, 5), (258, 0)];
    const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
    let mut b = Bits { from, at: 0, hold: 0, n: 0 };
    let mut out = Out { buf: Vec::with_capacity(WINDOW * 4 + 258), sent: 0, sink };
    loop {
        let last = b.take(1)?;
        let (symbols, far) = match b.take(2)? {
            0 => {
                let skip = b.n % 8; b.take(skip)?;
                let (mut len, not) = (b.take(16)?, b.take(16)?);
                if len != !not & 0xffff { return Err(BROKEN) }
                while len > 0 { out.room()?; out.buf.push(b.take(8)? as u8); len -= 1 }
                if last == 1 { break } else { continue }
            }
            1 => { let mut l = [8u8; 288]; l[144..256].fill(9); l[256..280].fill(7); (Code::new(&l)?, Code::new(&[5; 30])?) }
            2 => {
                let (n, far, order) = (b.take(5)? + 257, b.take(5)? + 1, b.take(4)? + 4);
                if n > 286 || far > 30 { return Err(BROKEN) }
                let mut l = [0u8; 19];
                for i in &ORDER[..order] { l[*i] = b.take(3)? as u8 }
                let code = Code::new(&l)?;
                let (mut l, mut i) = ([0u8; 316], 0);
                while i < n + far {
                    let (v, times) = match code.next(&mut b)? {
                        16 => (*l.get(i.wrapping_sub(1)).ok_or(BROKEN)?, 3 + b.take(2)?), 17 => (0, 3 + b.take(3)?), 18 => (0, 11 + b.take(7)?), v => (v as u8, 1),
                    };
                    if i + times > n + far { return Err(BROKEN) }
                    l[i..i + times].fill(v); i += times;
                }
                (Code::new(&l[..n])?, Code::new(&l[n..n + far])?)
            }
            _ => return Err(BROKEN),
        };
        loop {
            out.room()?;
            let s = symbols.next(&mut b)?;
            if s < 256 { out.buf.push(s as u8); continue }
            if s == 256 { break }
            let (len, more) = *LEN.get(s - 257).ok_or(BROKEN)?;
            let len = len as usize + b.take(more as u32)?;
            let d = far.next(&mut b)?;
            let back = if d < 4 { d + 1 } else { let more = d as u32 / 2 - 1; ((2 + d % 2) << more) + 1 + b.take(more)? };
            let start = out.buf.len().checked_sub(back).ok_or(BROKEN)?;
            if back >= len { out.buf.extend_from_within(start..start + len) } else { for i in start..start + len { let v = out.buf[i]; out.buf.push(v) } }
        }
        if last == 1 { break }
    }
    out.flush()?;
    Ok(b.at - b.n as usize / 8)
}

// ---- PNG ----
const fn crc_table() -> [u32; 256] {
    let (mut t, mut i) = ([0u32; 256], 0);
    while i < 256 { let (mut c, mut k) = (i as u32, 0); while k < 8 { c = if c & 1 == 1 { 0xedb88320 ^ c >> 1 } else { c >> 1 }; k += 1 } t[i] = c; i += 1 }
    t
}
static CRC: [u32; 256] = crc_table();
fn crc(d: &[u8]) -> u32 { !d.iter().fold(!0u32, |c, b| CRC[(c as u8 ^ b) as usize] ^ c >> 8) }
fn be(d: &[u8]) -> usize { d.iter().fold(0, |v, b| v << 8 | *b as usize) }

/// How one line of the file becomes pixels
struct Form { kind: u8, depth: usize, colours: Vec<Pixel>, clear: Option<[u16; 3]> }
impl Form {
    fn channels(&self) -> usize { match self.kind { 2 => 3, 4 => 2, 6 => 4, _ => 1 } }
    fn value(&self, row: &[u8], n: usize) -> u16 {
        match self.depth { 16 => (row[n * 2] as u16) << 8 | row[n * 2 + 1] as u16, 8 => row[n] as u16, d => (row[n * d / 8] >> (8 - d - n * d % 8)) as u16 & ((1 << d) - 1) }
    }
    fn pixel(&self, row: &[u8], x: usize) -> Pixel {
        let v = |i| self.value(row, x * self.channels() + i);
        let small = |v: u16| match self.depth { 16 => (v >> 8) as u8, 8 => v as u8, 4 => v as u8 * 17, 2 => v as u8 * 85, _ => v as u8 * 255 };
        match self.kind {
            0 => { let g = v(0); let s = small(g); [s, s, s, if self.clear.is_some_and(|c| c[0] == g) { 0 } else { 255 }] }
            2 => { let c = [v(0), v(1), v(2)]; [small(c[0]), small(c[1]), small(c[2]), if self.clear == Some(c) { 0 } else { 255 }] }
            3 => self.colours.get(v(0) as usize).copied().unwrap_or([0, 0, 0, 255]), // a colour that is not in the list: black, as other programs do
            4 => { let s = small(v(0)); [s, s, s, small(v(1))] }
            _ => [small(v(0)), small(v(1)), small(v(2)), small(v(3))],
        }
    }
}
/// Collects lines and puts `by` x `by` pixels together to one. See-through ones do not count for the colour
struct Shrink { w: usize, by: usize, lines: usize, sums: Vec<[u32; 4]>, px: Vec<Pixel> }
impl Shrink {
    fn line(&mut self, pixel: impl Fn(usize) -> Pixel) {
        if self.by == 1 { self.px.extend((0..self.w).map(pixel)); return }
        for x in 0..self.w { let (p, s) = (pixel(x), &mut self.sums[x / self.by]); let a = p[3] as u32; for i in 0..3 { s[i] += p[i] as u32 * a } s[3] += a }
        self.lines += 1;
        if self.lines == self.by { self.done() }
    }
    fn done(&mut self) {
        if self.lines == 0 { return }
        for (i, s) in self.sums.iter_mut().enumerate() {
            let n = (self.by.min(self.w - i * self.by) * self.lines) as u32;
            let c = |i: usize| ((s[i] + s[3] / 2) / s[3].max(1)) as u8;
            self.px.push([c(0), c(1), c(2), ((s[3] + n / 2) / n) as u8]);
            *s = [0; 4];
        }
        self.lines = 0;
    }
}
fn unfilter(kind: u8, row: &mut [u8], above: &[u8], bpp: usize) -> Res<()> {
    let n = row.len();
    match kind {
        0 => {}
        1 => for i in bpp..n { row[i] = row[i].wrapping_add(row[i - bpp]) },
        2 => for i in 0..n { row[i] = row[i].wrapping_add(above[i]) },
        3 => for i in 0..n { let left = if i >= bpp { row[i - bpp] as u16 } else { 0 }; row[i] = row[i].wrapping_add(((left + above[i] as u16) / 2) as u8) },
        4 => for i in 0..n {
            let (a, b, c) = if i >= bpp { (row[i - bpp] as i16, above[i] as i16, above[i - bpp] as i16) } else { (0, above[i] as i16, 0) };
            let (pa, pb, pc) = ((b - c).abs(), (a - c).abs(), (a + b - 2 * c).abs());
            row[i] = row[i].wrapping_add(if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c } as u8);
        },
        _ => return Err(BROKEN),
    }
    Ok(())
}

/// What another kind of picture is called, so that the message can say it
pub fn other_kind(d: &[u8]) -> Option<&'static str> {
    let brand = d.get(4..12).filter(|b| b.starts_with(b"ftyp")).map(|b| &b[4..]);
    Some(match d {
        _ if d.starts_with(&[0xff, 0xd8, 0xff]) => "JPEG", _ if d.starts_with(b"GIF8") => "GIF", _ if d.starts_with(b"RIFF") && d.get(8..12) == Some(b"WEBP") => "WebP",
        _ if d.starts_with(b"BM") => "BMP", _ if matches!(brand, Some(b"avif" | b"avis")) => "AVIF", _ if matches!(brand, Some(b"heic" | b"heix" | b"mif1")) => "HEIC",
        _ if d.starts_with(&[0xff, 0x0a]) || d.starts_with(b"\0\0\0\x0cJXL ") => "JPEG XL", _ if d.starts_with(b"II*\0") || d.starts_with(b"MM\0*") => "TIFF",
        _ if d[..d.len().min(300)].windows(4).any(|w| w == b"<svg") => "SVG", _ => return None,
    })
}
pub const INTERLACED: &str = "it is an interlaced PNG, which Floppa Fetch does not read. Save it again without interlacing (Adam7)";

/// `check` false leaves out the checksums, for tests with damaged files
pub fn decode(mut d: Vec<u8>, check: bool) -> Res<Image> {
    if !d.starts_with(b"\x89PNG\r\n\x1a\n") { return Err("it is not a PNG picture") }
    let (mut at, mut packed, mut head) = (8, 0, None);
    let (mut colours, mut clear): (Vec<Pixel>, Vec<u8>) = (vec![], vec![]);
    // the packed parts are moved together at the start of the same memory
    while let Some(h) = d.get(at..at + 8) {
        let (len, kind) = (be(&h[..4]), [h[4], h[5], h[6], h[7]]);
        let body = at + 8..(at + 8).checked_add(len).ok_or(SHORT)?;
        if kind == *b"IEND" { break }
        if head.is_none() && kind != *b"IHDR" { return Err(BROKEN) }
        if matches!(&kind, b"IHDR" | b"PLTE" | b"tRNS" | b"IDAT") {
            let sum = d.get(body.end..body.end + 4).ok_or(SHORT)?;
            if check && be(sum) != crc(&d[at + 4..body.end]) as usize { return Err(BROKEN) }
            let b = &d[body.clone()];
            match &kind {
                b"IHDR" => { if len != 13 || head.is_some() { return Err(BROKEN) } head = Some((be(&b[..4]), be(&b[4..8]), b[8] as usize, b[9], b[10], b[11], b[12])) }
                b"PLTE" => { if len % 3 != 0 || len > 768 { return Err(BROKEN) } colours = b.chunks_exact(3).map(|c| [c[0], c[1], c[2], 255]).collect() }
                b"tRNS" => clear = b[..len.min(256)].to_vec(),
                _ => { d.copy_within(body.clone(), packed); packed += len }
            }
        }
        at = body.end + 4;
    }
    let (w, h, depth, kind, pack, filter, lace) = head.ok_or(SHORT)?;
    if !(matches!(kind, 0 | 3) && matches!(depth, 1 | 2 | 4 | 8) || matches!(kind, 0 | 2 | 4 | 6) && matches!(depth, 8 | 16) ) || pack != 0 || filter != 0 || lace > 1 || w == 0 || h == 0 { return Err(BROKEN) }
    if lace == 1 { return Err(INTERLACED) }
    if w > SIDE_LIMIT || h > SIDE_LIMIT || w * h > PIXEL_LIMIT { return Err("it is too big (up to 16384 pixels a side and 100 million in all)") }
    if kind == 3 && colours.is_empty() { return Err(BROKEN) }
    let clear_colour = match kind {
        3 => { for (c, a) in colours.iter_mut().zip(&clear) { c[3] = *a } None }
        0 if clear.len() >= 2 => Some([be(&clear[..2]) as u16, 0, 0]), 2 if clear.len() >= 6 => Some([0, 2, 4].map(|i| be(&clear[i..i + 2]) as u16)), _ => None,
    };
    let form = Form { kind, depth, colours, clear: clear_colour };
    let bits = form.channels() * depth;
    let (stride, bpp) = ((w * bits).div_ceil(8), bits.div_ceil(8));
    let by = w.max(h).div_ceil(KEEP);
    let mut small = Shrink { w, by, lines: 0, sums: vec![[0; 4]; w.div_ceil(by)], px: Vec::with_capacity(w.div_ceil(by) * h.div_ceil(by)) };
    let (mut row, mut above, mut filled, mut rows) = (vec![0u8; stride + 1], vec![0u8; stride + 1], 0, 0);
    let (mut a, mut b) = (1u32, 0u32);

    let d = &d[..packed];
    let z = d.get(..2).ok_or(SHORT)?;
    if z[0] & 15 != 8 || z[0] >> 4 > 7 || z[1] & 32 != 0 || be(z) % 31 != 0 { return Err(BROKEN) }
    let used = inflate(&d[2..], |mut part| {
        if check { for c in part.chunks(5552) { for v in c { a += *v as u32; b += a } a %= 65521; b %= 65521 } }
        while !part.is_empty() {
            if rows == h { return Err(BROKEN) } // more than the picture has: stop here, whatever still comes
            let n = part.len().min(stride + 1 - filled);
            row[filled..filled + n].copy_from_slice(&part[..n]); filled += n; part = &part[n..];
            if filled <= stride { break }
            let (kind, line) = row.split_at_mut(1);
            unfilter(kind[0], line, &above[1..], bpp)?;
            small.line(|x| form.pixel(line, x));
            std::mem::swap(&mut row, &mut above); filled = 0; rows += 1;
        }
        Ok(())
    })?;
    if rows != h { return Err(SHORT) }
    if check && d.get(2 + used..6 + used).ok_or(SHORT)? != (b << 16 | a).to_be_bytes() { return Err(BROKEN) }
    small.done();
    Ok(Image { w: w.div_ceil(by), h: h.div_ceil(by), px: small.px })
}

// ---- for the terminal ----
/// One place in the terminal: a letter in a colour (0: nothing), or two pixels above each other
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place { Letter(u8, [u8; 3]), Blocks(Option<[u8; 3]>, Option<[u8; 3]>) }
#[derive(PartialEq, Debug)]
pub struct Drawn { pub w: usize, pub places: Vec<Place> }

pub const WIDTH: usize = 44;
const ROWS: usize = 26;
pub const MOST: usize = 200;

impl Image {
    /// The part that is not see-through: x, y, width, height
    fn seen(&self) -> Option<(usize, usize, usize, usize)> {
        let (mut l, mut t, mut r, mut b) = (usize::MAX, usize::MAX, 0, 0);
        for (i, p) in self.px.iter().enumerate() { if p[3] >= 16 { let (x, y) = (i % self.w, i / self.w); l = l.min(x); r = r.max(x + 1); t = t.min(y); b = b.max(y + 1) } }
        (r > 0).then(|| (l, t, r - l, b - t))
    }
    /// The average of each area, `w` by `h` of them: the colour, and how solid it is (0 to 1)
    fn areas(&self, (left, top, sw, sh): (usize, usize, usize, usize), w: usize, h: usize) -> Vec<([f32; 3], f32)> {
        // which pixels lie in piece i of n, and with how much of them
        let cut = |i: usize, n: usize, all: usize| { let (a, b) = (i as f32 * all as f32 / n as f32, (i + 1) as f32 * all as f32 / n as f32); (a as usize..(b.ceil() as usize).min(all)).map(move |p| (p, b.min(p as f32 + 1.0) - a.max(p as f32))).filter(|p| p.1 > 1e-4).collect::<Vec<_>>() };
        let (xs, mut out) = ((0..w).map(|x| cut(x, w, sw)).collect::<Vec<_>>(), Vec::with_capacity(w * h));
        for y in 0..h {
            let ys = cut(y, h, sh);
            for x in &xs {
                let (mut c, mut solid, mut all) = ([0f32; 3], 0f32, 0f32);
                for (py, fy) in &ys { for (px, fx) in x { let p = self.px[(top + py) * self.w + left + px]; let (f, a) = (fx * fy, fx * fy * p[3] as f32 / 255.0); all += f; solid += a; for i in 0..3 { c[i] += p[i] as f32 * a } } }
                out.push((if solid > 0.0 { c.map(|v| v / solid) } else { [0.0; 3] }, if all > 0.0 { solid / all } else { 0.0 }));
            }
        }
        out
    }
    /// `width`: as the person wants it, else what fits well
    pub fn draw(&self, width: Option<usize>, letters: bool) -> Option<Drawn> {
        let seen = self.seen()?;
        let (sw, sh) = (seen.2, seen.3);
        // a letter is twice as high as wide, so half a place is a square
        let (mut w, mut h);
        match width {
            Some(n) => { w = n; h = (sh * n + sw / 2) / sw; if h > MOST { h = MOST; w = ((sw * h + sh / 2) / sh).max(1) } }
            None if sw <= WIDTH && sh <= ROWS * 2 && !letters => { let n = (WIDTH / sw).min(ROWS * 2 / sh); (w, h) = (sw * n, sh * n) } // little pictures keep their sharp pixels
            None => { w = WIDTH; h = (sh * w + sw / 2) / sw; if h > ROWS * 2 { h = ROWS * 2; w = ((sw * h + sh / 2) / sh).max(1) } }
        }
        h = h.max(1);
        let round = |c: [f32; 3]| c.map(|v| v.round() as u8);
        if letters {
            let rows = h.div_ceil(2);
            let q = self.areas(seen, w * 2, rows * 2);
            return Some(Drawn { w, places: (0..w * rows).map(|i| { let p = i / w * 2 * w * 2 + i % w * 2; letter([q[p], q[p + 1], q[p + w * 2], q[p + w * 2 + 1]]) }).collect() });
        }
        let q = self.areas(seen, w, h);
        let at = |x: usize, y: usize| q.get(y * w + x).filter(|p| p.1 >= 0.5).map(|p| round(p.0));
        Some(Drawn { w, places: (0..w * h.div_ceil(2)).map(|i| Place::Blocks(at(i % w, i / w * 2), at(i % w, i / w * 2 + 1))).collect() })
    }
}
/// The letter for a place, as art/make.py does it for the caracal. The four quarters: above left, above right, below left, below right
fn letter(q: [([f32; 3], f32); 4]) -> Place {
    const RAMP: &[u8] = b"  .:+osS8&#@";
    let solid: f32 = q.iter().map(|p| p.1).sum();
    let c = [0, 1, 2].map(|i| if solid > 0.0 { q.iter().map(|p| p.0[i] * p.1).sum::<f32>() / solid } else { 0.0 });
    let light = (c[0] * 3.0 + c[1] * 6.0 + c[2]) / 2550.0;
    let (up, down, left, right) = (q[0].1 + q[1].1, q[2].1 + q[3].1, q[0].1 + q[2].1, q[1].1 + q[3].1);
    let (up, down, left, right) = (up > down + 0.5, down > up + 0.5, left > right + 0.5, right > left + 0.5);
    let l = if solid / 4.0 < 0.14 { b' ' } else if solid / 4.0 < 0.72 { // the edge: a thin letter that lies where the picture is
        match (up, down, left, right) { (true, _, true, _) => b'`', (true, _, _, true) => b'\'', (_, true, true, _) => b'.', (_, true, _, true) => b',', (true, ..) => b'"', (_, true, ..) => b'.', (_, _, true, _) | (_, _, _, true) => b':', _ => b'+' }
    } else { RAMP[((light.powf(0.9) * RAMP.len() as f32) as usize).min(RAMP.len() - 1)] };
    if l == b' ' { return Place::Letter(0, [0; 3]) }
    let more = (110.0 / c[0].max(c[1]).max(c[2]).max(1.0)).max(1.0); // dark parts have to be seen on black as well
    Place::Letter(l, c.map(|v| (v * more).min(255.0) as u8))
}

impl Drawn {
    /// As it is kept: kind, width, rows, then for each place the letter and its colour, or both pixels with 255 or 0 (nothing) before the colour
    pub fn pack(&self) -> Vec<u8> {
        let letters = matches!(self.places.first(), Some(Place::Letter(..)));
        let mut d = vec![letters as u8, self.w as u8, (self.places.len() / self.w) as u8];
        for p in &self.places { match *p {
            Place::Letter(l, c) => d.extend([l, c[0], c[1], c[2]]),
            Place::Blocks(a, b) => for c in [a, b] { let v = c.unwrap_or_default(); d.extend([if c.is_some() { 255 } else { 0 }, v[0], v[1], v[2]]) },
        } }
        d
    }
    pub fn unpack(d: &[u8]) -> Option<Drawn> {
        let (kind, w, rows) = (*d.first()?, *d.get(1)? as usize, *d.get(2)? as usize);
        let (d, size) = (&d[3..], if kind == 1 { 4 } else { 8 });
        if kind > 1 || w == 0 || rows == 0 || d.len() != w * rows * size { return None }
        let c = |p: &[u8]| [p[1], p[2], p[3]];
        Some(Drawn { w, places: d.chunks_exact(size).map(|p| if kind == 1 { Place::Letter(if p[0].is_ascii_graphic() { p[0] } else { 0 }, c(p)) } else { Place::Blocks((p[0] > 0).then(|| c(p)), (p[4] > 0).then(|| c(&p[4..]))) }).collect() })
    }
    /// The lines for the terminal, each as wide as the picture. A colour is only said again when it changes
    pub fn lines(&self) -> Vec<String> {
        // by hand: write!() took a sixth of the whole time of the program here
        let colour = |s: &mut String, kind: &str, c: [u8; 3]| { s.push_str(kind); for (i, v) in c.into_iter().enumerate() { if i > 0 { s.push(';') } if v > 99 { s.push((b'0' + v / 100) as char) } if v > 9 { s.push((b'0' + v / 10 % 10) as char) } s.push((b'0' + v % 10) as char) } s.push('m') };
        self.places.chunks(self.w).map(|row| {
            let (mut s, mut front, mut back) = (String::with_capacity(self.w * 24), None, None);
            if matches!(row[0], Place::Letter(..)) { s += "\x1b[1m" }
            for p in row {
                let (ch, f, b) = match *p { Place::Letter(0, _) | Place::Blocks(None, None) => (' ', front, None), Place::Letter(l, c) => (l as char, Some(c), None), Place::Blocks(Some(a), b) => ('▀', Some(a), b), Place::Blocks(None, Some(b)) => ('▄', Some(b), None) };
                if f != front && let Some(c) = f { colour(&mut s, "\x1b[38;2;", c); front = f }
                if b != back { match b { Some(c) => colour(&mut s, "\x1b[48;2;", c), None => s.push_str("\x1b[49m") } back = b }
                s.push(ch);
            }
            s + "\x1b[0m"
        }).collect()
    }
}

#[cfg(test)]
#[path = "picture_tests.rs"]
mod tests;
