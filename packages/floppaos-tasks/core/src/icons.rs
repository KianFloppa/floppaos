// SPDX-License-Identifier: GPL-3.0-or-later
//! Pictures of windows that no app of the start menu belongs to. KWin writes a QIcon into a pipe: PNG pictures of several sizes with Qt's
//! own words between them, or the name of one from the theme. The best one is put into a file.

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
const MOST: usize = 8 << 20;
/// Big enough for every taskbar and its previews
const SIZE: u32 = 96;

struct Coming { uuid: String, picture: u32, from: File, bytes: Vec<u8>, until: Instant }

#[derive(Default)]
pub struct Icons {
    coming: Vec<Coming>,
    /// window, its how many-th picture, file or name
    done: Vec<(String, u32, String)>,
}

fn folder() -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("floppaos-tasks")) }

/// The pictures in it: width and bytes
fn pngs(mut t: &[u8]) -> Vec<(u32, &[u8])> {
    let mut all = vec![];
    while let Some(i) = t.windows(8).position(|w| w == PNG) {
        t = &t[i..];
        let mut end = 8;
        // length, name, that many bytes, a sum
        let whole = loop {
            let Some(h) = t.get(end..end + 8) else { break false };
            end += u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as usize + 12;
            if t.len() < end { break false }
            if &h[4..] == b"IEND" { break true }
        };
        if !whole { break }
        if let Some(w) = t.get(16..20) { all.push((u32::from_be_bytes([w[0], w[1], w[2], w[3]]), &t[..end])) }
        t = &t[end..];
    }
    all
}

fn best(t: &[u8]) -> Option<&[u8]> { pngs(t).into_iter().min_by_key(|(w, _)| if *w >= SIZE { w - SIZE } else { 10_000 - w }).map(|p| p.1) }

/// Qt's texts: how many bytes, then two for each letter
fn name(t: &[u8]) -> Option<String> {
    let mut at = 0;
    let mut next = || {
        let n = u32::from_be_bytes(t.get(at..at + 4)?.try_into().ok()?) as usize;
        let s = t.get(at + 4..at + 4 + n.min(1 << 16))?;
        at += 4 + n;
        Some(String::from_utf16_lossy(&s.chunks_exact(2).map(|b| u16::from_be_bytes([b[0], b[1]])).collect::<Vec<_>>()))
    };
    // the first says what kind it is
    next().filter(|k| k.contains("Theme") || k.contains("Loader")).and_then(|_| next()).filter(|n| !n.is_empty() && !n.contains('\0'))
}

impl Icons {
    /// What a taskbar before us has left there
    pub fn tidy() {
        for f in folder().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
            let name = f.file_name();
            let pid = name.to_str().and_then(|n| n.split('-').next()?.parse::<u32>().ok());
            if pid.is_none_or(|p| p == std::process::id() || !PathBuf::from(format!("/proc/{p}")).exists()) { let _ = std::fs::remove_file(f.path()); }
        }
    }

    pub fn fds(&self) -> impl Iterator<Item = i32> { self.coming.iter().map(|c| c.from.as_raw_fd()) }
    pub fn due(&self) -> Option<Duration> { self.coming.iter().map(|c| c.until.saturating_duration_since(Instant::now())).min() }

    /// Has it, or says that it has to be asked for (the end that KWin writes into)
    pub fn of(&mut self, uuid: &str, picture: u32) -> Result<&str, Option<OwnedFd>> {
        let have = self.done.iter().rposition(|d| d.0 == uuid);
        let fresh = have.is_some_and(|i| self.done[i].1 == picture);
        let mut ask = None;
        if !fresh && !self.coming.iter().any(|c| c.uuid == uuid && c.picture == picture) && let Ok((from, to)) = crate::wire::pipe() {
            self.coming.retain(|c| c.uuid != uuid);
            self.coming.push(Coming { uuid: uuid.into(), picture, from: from.into(), bytes: vec![], until: Instant::now() + Duration::from_secs(5) });
            ask = Some(to);
        }
        // the old one stays until the new one is there
        match have { Some(i) if ask.is_none() => Ok(&self.done[i].2), _ => Err(ask) }
    }

    /// Reads what has come. true: a picture is there now
    pub fn hear(&mut self) -> bool {
        let (mut new, mut b) = (false, [0; 16384]);
        for mut c in std::mem::take(&mut self.coming) {
            let over = loop {
                match c.from.read(&mut b) {
                    Ok(0) => break true,
                    Ok(n) => c.bytes.extend_from_slice(&b[..n]),
                    Err(e) if e.kind() == ErrorKind::Interrupted => {}
                    Err(e) => break e.kind() != ErrorKind::WouldBlock,
                }
                if c.bytes.len() > MOST { c.bytes.clear(); break true }
            };
            if !over && c.until > Instant::now() { self.coming.push(c); continue }
            let what = best(&c.bytes).and_then(|p| write(&c.uuid, c.picture, p)).or_else(|| name(&c.bytes)).unwrap_or_default();
            self.drop(|u| u == c.uuid);
            self.done.push((c.uuid, c.picture, what));
            new = true;
        }
        new
    }

    fn drop(&mut self, which: impl Fn(&str) -> bool) {
        self.done.retain(|d| {
            let go = which(&d.0);
            if go && d.2.starts_with('/') { let _ = std::fs::remove_file(&d.2); }
            !go
        });
    }
    /// Only these windows are still there
    pub fn keep(&mut self, there: impl Fn(&str) -> bool) {
        self.coming.retain(|c| there(&c.uuid));
        self.drop(|u| !there(u));
    }
}

fn write(uuid: &str, picture: u32, png: &[u8]) -> Option<String> {
    use std::os::unix::fs::DirBuilderExt;
    let d = folder()?;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&d).ok()?;
    let safe: String = uuid.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    // a new name for every picture: who shows them keeps them by their name
    let f = d.join(format!("{}-{safe}-{picture}.png", std::process::id()));
    std::fs::write(&f, png).ok()?;
    f.to_str().map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn png(w: u32) -> Vec<u8> {
        let mut o = PNG.to_vec();
        o.extend(13u32.to_be_bytes()); o.extend(b"IHDR"); o.extend(w.to_be_bytes()); o.extend([0; 13]);
        o.extend(0u32.to_be_bytes()); o.extend(b"IEND"); o.extend([1; 4]);
        o
    }
    #[test]
    fn best_picture() {
        let all = [b"QPixmap".to_vec(), png(16), vec![0; 9], png(256), png(128), png(48)].concat();
        assert_eq!(pngs(&all).iter().map(|p| p.0).collect::<Vec<_>>(), [16, 256, 128, 48]);
        assert_eq!(best(&all), Some(&png(128)[..]));
        assert_eq!(best(&[png(16), png(48)].concat()), Some(&png(48)[..]));
        assert_eq!(best(&png(64)[..30]), None);
        assert_eq!(best(b""), None);
    }
    #[test]
    fn from_the_theme() {
        let q = |t: &str| [(t.len() as u32 * 2).to_be_bytes().to_vec(), t.encode_utf16().flat_map(u16::to_be_bytes).collect()].concat();
        assert_eq!(name(&[q("QThemeIconEngine"), q("firefox")].concat()).as_deref(), Some("firefox"));
        assert_eq!((name(&q("QPixmapIconEngine")), name(&[255; 4]), name(&[])), (None, None, None));
    }
}
