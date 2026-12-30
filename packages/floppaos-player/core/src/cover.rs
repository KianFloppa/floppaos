// SPDX-License-Identifier: GPL-3.0-or-later
//! The picture of a song. It comes from a player or from the internet, so it is opened in a process of its own that lives for this one
//! picture, with little memory and little time, and only what this process has drawn anew and small is ever shown.
//! The small ones are in the memory of this session ($XDG_RUNTIME_DIR), nothing is written to the disk.

use image::{ImageReader, Limits};
use std::fs;
use std::io::{Cursor, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

const MOST: u64 = 12 << 20;     // bytes of the original
const SIDE: u32 = 512;          // of the small one
const KEPT: usize = 12;

/// The folder of the small ones
pub fn folder() -> Option<PathBuf> { std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_absolute()).map(|p| p.join("floppaos-player")) }

/// Is this something we look at at all?
pub fn possible(url: &str) -> bool { url.len() < 24 << 20 && ["file:///", "http://", "https://", "data:image/", "/"].iter().any(|s| url.starts_with(s)) }

/// The answer comes as one line: file, width, height
pub fn start(url: &str) -> Option<Child> {
    let mut c = Command::new(std::env::current_exe().ok()?).arg("--cover").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut to = c.stdin.take()?;
    if url.len() < 60_000 {
        let _ = to.write_all(url.as_bytes()); // it fits into the pipe
    } else {
        let url = url.to_string();
        std::thread::spawn(move || drop(to.write_all(url.as_bytes())));
    }
    Some(c)
}

fn hash(parts: &[&[u8]]) -> u64 { parts.iter().flat_map(|p| p.iter().chain(&[0u8])).fold(0xcbf29ce484222325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)) }

fn base64(t: &str) -> Option<Vec<u8>> {
    let (mut out, mut have, mut bits) = (vec![], 0u32, 0);
    for c in t.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        let n = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, _ => return None };
        have = have << 6 | u32::from(n);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((have >> bits) as u8);
        }
    }
    Some(out)
}

/// Not another redirect to a file or a strange protocol, not endless, not too big. No cookies, nothing about us
fn fetch(url: &str) -> Option<Vec<u8>> {
    let mut c = Command::new("curl").args(["--silent", "--fail", "--globoff", "--location", "--max-redirs", "4", "--proto", "=http,https", "--proto-redir", "=http,https", "--connect-timeout", "8", "--max-time", "15",
        "--max-filesize", &MOST.to_string(), "--url", url]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut b = vec![];
    let _ = c.stdout.take()?.take(MOST + 1).read_to_end(&mut b);
    let well = b.len() as u64 <= MOST;
    if !well {
        let _ = c.kill();
    }
    (c.wait().ok()?.success() && well).then_some(b)
}

fn local(path: &Path) -> Option<(fs::File, fs::Metadata)> {
    // a pipe or a device would never end
    let f = fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(path).ok()?;
    let m = f.metadata().ok()?;
    (m.is_file() && m.len() <= MOST).then_some((f, m))
}

/// Small, as JPEG; with its size. None: no picture, or one that is not worth it
fn draw(b: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let mut r = ImageReader::new(Cursor::new(b)).with_guessed_format().ok()?;
    let mut l = Limits::default();
    (l.max_image_width, l.max_image_height, l.max_alloc) = (Some(8192), Some(8192), Some(160 << 20));
    r.limits(l);
    let p = r.decode().ok()?;
    // the small sign of a web page is no cover
    if p.width().min(p.height()) < 48 {
        return None;
    }
    let p = if p.width().max(p.height()) > SIDE { p.thumbnail(SIDE, SIDE) } else { p };
    // what can be seen through is black, like everything around it
    let mut rgba = p.to_rgba8();
    rgba.pixels_mut().for_each(|x| for i in 0..3 { x.0[i] = (u16::from(x.0[i]) * u16::from(x.0[3]) / 255) as u8 });
    let rgb = image::DynamicImage::ImageRgba8(rgba).to_rgb8();
    let mut out = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90).encode_image(&rgb).ok()?;
    Some((out, rgb.width(), rgb.height()))
}

fn make(url: &str) -> Option<(PathBuf, u32, u32)> {
    if !possible(url) {
        return None;
    }
    let dir = folder()?;
    let _ = fs::DirBuilder::new().mode(0o700).create(&dir);
    let path = if url.starts_with('/') { Some(url.as_bytes().to_vec()) } else { url.strip_prefix("file://").map(crate::mpris::plain) };
    let mut file = None;
    let key = if let Some(p) = path {
        let (f, m) = local(Path::new(<std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(&p)))?;
        file = Some(f);
        // some players write every cover into the same file
        hash(&[url.as_bytes(), &m.mtime_nsec().to_le_bytes(), &m.mtime().to_le_bytes(), &m.len().to_le_bytes()])
    } else {
        hash(&[url.as_bytes()])
    };
    let mine = |name: &str| name.starts_with(&format!("{key:016x}-"));
    let old: Vec<_> = fs::read_dir(&dir).ok()?.flatten().collect();
    if let Some(o) = old.iter().find(|o| mine(&o.file_name().to_string_lossy())) {
        let name = o.file_name().to_string_lossy().into_owned();
        let mut n = name.trim_end_matches(".jpg").split('-').skip(1).filter_map(|n| n.parse().ok());
        return Some((o.path(), n.next()?, n.next()?));
    }
    let b = if let Some(f) = file {
        let mut b = vec![];
        f.take(MOST + 1).read_to_end(&mut b).ok()?;
        b
    } else if let Some(d) = url.strip_prefix("data:") {
        let (kind, d) = d.split_once(',')?;
        if kind.ends_with(";base64") { base64(&String::from_utf8_lossy(&crate::mpris::plain(d)))? } else { crate::mpris::plain(d) }
    } else {
        fetch(url)?
    };
    let (small, w, h) = draw(&b)?;
    let to = dir.join(format!("{key:016x}-{w}-{h}.jpg"));
    // first under another name: never half a picture
    let half = dir.join(format!("{}.part", std::process::id()));
    fs::write(&half, small).ok()?;
    fs::rename(&half, &to).ok()?;
    let mut old: Vec<_> = old.iter().filter_map(|o| Some((o.metadata().ok()?.modified().ok()?, o.path()))).collect();
    old.sort();
    let over = (old.len() + 1).saturating_sub(KEPT);
    old.iter().take(over).for_each(|o| drop(fs::remove_file(&o.1)));
    Some((to, w, h))
}

/// The process for one picture
pub fn process() {
    // SAFETY: only limits for this process itself
    unsafe {
        libc::nice(10);
        libc::alarm(25);
        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
        libc::setrlimit(libc::RLIMIT_AS, &libc::rlimit { rlim_cur: 600 << 20, rlim_max: 600 << 20 });
        libc::setrlimit(libc::RLIMIT_CORE, &libc::rlimit { rlim_cur: 0, rlim_max: 0 });
    }
    let mut url = String::new();
    if std::io::stdin().take(24 << 20).read_to_string(&mut url).is_ok() && let Some((p, w, h)) = make(&url) {
        println!("{}\t{w}\t{h}", p.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = vec![];
        image::RgbaImage::from_fn(w, h, |x, y| image::Rgba([x as u8, y as u8, 90, 255])).write_to(&mut Cursor::new(&mut b), image::ImageFormat::Png).unwrap();
        b
    }
    #[test]
    fn small_and_checked() {
        let (b, w, h) = draw(&png(1280, 720)).unwrap();
        assert_eq!((w, h), (512, 288));
        assert!(b.len() < 100_000 && b.starts_with(&[0xff, 0xd8]));
        assert_eq!(draw(&png(200, 200)).map(|d| (d.1, d.2)), Some((200, 200)));     // never made bigger
        assert!(draw(&png(32, 32)).is_none() && draw(b"<svg onload=x>").is_none() && draw(b"").is_none());
        let mut lie = png(64, 64);
        lie[16..20].copy_from_slice(&60000u32.to_be_bytes());       // says that it is 60000 wide
        assert!(draw(&lie).is_none());
    }
    #[test]
    fn addresses() {
        assert!(possible("file:///a.jpg") && possible("https://x/y") && possible("data:image/png;base64,AA"));
        assert!(!possible("ftp://x/y") && !possible("qrc:/x") && !possible("image://icon/x") && !possible("") && !possible("data:text/html,x"));
        assert_eq!(base64("SGk h\nIQ==").as_deref(), Some(&b"Hi!!"[..]));
        assert_eq!(base64("a*"), None);
        assert!(local(Path::new("/dev/zero")).is_none() && local(Path::new("/proc")).is_none());
    }
}
