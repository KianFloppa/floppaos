// SPDX-License-Identifier: GPL-3.0-or-later
//! Pictures from files: the wallpaper and the small pictures of files. Read in a process of its own, so that a broken file can do no harm
//! and the memory is free again after it.
use crate::files;
use image::{DynamicImage, ImageDecoder, ImageReader, RgbaImage, imageops::FilterType};
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

fn load(f: &Path) -> Option<DynamicImage> {
    let mut r = ImageReader::open(f).ok()?.with_guessed_format().ok()?;
    let mut l = image::Limits::default();
    l.max_alloc = Some(1 << 30);
    r.limits(l);
    let mut d = r.into_decoder().ok()?;
    // how the camera was held
    let turned = d.orientation().ok();
    let mut i = DynamicImage::from_decoder(d).ok()?;
    if let Some(t) = turned { i.apply_orientation(t) }
    Some(i)
}

/// Calms a process that works on files from anywhere
fn quiet() {
    // SAFETY: numbers only
    unsafe {
        libc::nice(10);
        for (what, most) in [(libc::RLIMIT_AS, 4 << 30), (libc::RLIMIT_CPU, 60)] { libc::setrlimit(what, &libc::rlimit { rlim_cur: most, rlim_max: most }); }
    }
}

/// A process of ours and a file that says when it ends
pub struct Work { child: Child, end: OwnedFd }
impl Work {
    fn begin(mut c: Command) -> Option<Work> {
        let child = c.spawn().ok()?;
        // SAFETY: a new descriptor or an error
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, child.id(), 0) } as i32;
        // SAFETY: it is ours alone
        (fd >= 0).then(|| Work { child, end: unsafe { OwnedFd::from_raw_fd(fd) } })
    }
    pub fn fd(&self) -> i32 { self.end.as_raw_fd() }
    /// Was it done well? Waits only when the file above did not say anything yet
    pub fn done(mut self) -> bool { self.child.wait().is_ok_and(|s| s.success()) }
}
/// One that is not wanted any more, or is done: nothing of it stays
impl Drop for Work { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }
fn me(what: &str) -> Option<Command> { let mut c = Command::new(std::env::current_exe().ok()?); c.arg(what).stdin(Stdio::null()); Some(c) }

// ---- the wallpaper

/// Draws a picture for a monitor into a file in memory. fill: as in Qt (0 stretched, 1 whole, 2 filled, 3 side by side, 6 as it is)
pub fn wall(f: &Path, fill: i64, color: [u8; 3], px: (u32, u32)) -> Option<(Work, OwnedFd)> {
    // SAFETY: a new file that is ours alone
    let to = unsafe { let fd = libc::memfd_create(c"floppaos-wallpaper".as_ptr(), libc::MFD_CLOEXEC); if fd < 0 { return None } OwnedFd::from_raw_fd(fd) };
    let mut c = me("--wall")?;
    c.arg(f).args([fill.to_string(), format!("{:02x}{:02x}{:02x}", color[0], color[1], color[2]), px.0.to_string(), px.1.to_string()]).stdout(to.try_clone().ok()?);
    Some((Work::begin(c)?, to))
}
fn wall_here(a: &[String]) -> Option<()> {
    let (f, fill, c) = (Path::new(a.first()?), a.get(1)?.as_str(), u32::from_str_radix(a.get(2)?, 16).ok()?);
    let (w, h): (u32, u32) = (a.get(3)?.parse().ok()?, a.get(4)?.parse().ok()?);
    let mut b = onto(load(f)?, fill, [(c >> 16) as u8, (c >> 8) as u8, c as u8], w, h).into_raw();
    for p in b.chunks_exact_mut(4) { p.swap(0, 2) }
    std::io::stdout().write_all(&b).ok()
}
fn onto(i: DynamicImage, fill: &str, c: [u8; 3], w: u32, h: u32) -> RgbaImage {
    let mut to = RgbaImage::from_pixel(w, h, image::Rgba([c[0], c[1], c[2], 255]));
    let (iw, ih) = (i.width(), i.height());
    let size = |k: f64| (((iw as f64 * k).round() as u32).max(1), ((ih as f64 * k).round() as u32).max(1));
    let (kx, ky) = (w as f64 / iw as f64, h as f64 / ih as f64);
    let sized = |i: DynamicImage, (a, b): (u32, u32)| if (a, b) == (iw, ih) { i } else { i.resize_exact(a, b, FilterType::Lanczos3) };
    let i = match fill { "0" => sized(i, (w, h)), "1" => sized(i, size(kx.min(ky))), "3" | "6" => i, _ => sized(i, size(kx.max(ky))) };
    let at = |x: i64, y: i64, to: &mut RgbaImage| image::imageops::overlay(to, &i, x, y);
    if fill == "3" { for y in (0..h).step_by(ih as usize) { for x in (0..w).step_by(iw as usize) { at(x.into(), y.into(), &mut to) } } }
    else { at((i64::from(w) - i64::from(i.width())) / 2, (i64::from(h) - i64::from(i.height())) / 2, &mut to) }
    to
}

// ---- small pictures of files, where all programs keep them (freedesktop.org)

fn folder(big: bool) -> PathBuf { std::env::var_os("XDG_CACHE_HOME").filter(|d| !d.is_empty()).map_or_else(|| files::home().join(".cache"), PathBuf::from).join("thumbnails").join(if big { "large" } else { "normal" }) }
pub fn small(path: &Path, big: bool) -> PathBuf { folder(big).join(format!("{:x}.png", md5::compute(files::to_url(&path.to_string_lossy())))) }
fn time(f: &Path) -> Option<u64> { f.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs()) }
/// The picture, if there is one that is as new as the file
pub fn there(path: &Path, big: bool) -> Option<PathBuf> {
    let f = small(path, big);
    let mut head = vec![];
    std::io::Read::read_to_end(&mut std::io::Read::take(std::fs::File::open(&f).ok()?, 4096), &mut head).ok()?;
    let i = head.windows(13).position(|w| w == b"Thumb::MTime\0")? + 13;
    let of: u64 = String::from_utf8_lossy(&head[i..]).chars().skip_while(|c| *c == '\0').take_while(char::is_ascii_digit).collect::<String>().parse().ok()?;
    (time(path)? == of).then_some(f)
}
/// Makes them, one after the other
pub fn make(all: &[PathBuf], big: bool) -> Option<Work> { let mut c = me("--small")?; c.arg(if big { "256" } else { "128" }).args(all).stdout(Stdio::null()); Work::begin(c) }
fn make_here(a: &[String]) {
    let size: u32 = a.first().and_then(|s| s.parse().ok()).unwrap_or(128);
    for f in a[1..].iter().map(Path::new) {
        let Some(when) = time(f) else { continue };
        let to = small(f, size > 128);
        let Some(d) = to.parent() else { continue };
        let _ = std::os::unix::fs::DirBuilderExt::mode(std::fs::DirBuilder::new().recursive(true), 0o700).create(d);
        let i = match load(f) { Some(i) => i, None => { let Some(i) = by_program(f, size, d) else { continue }; i } };
        let i = if i.width().max(i.height()) > size { i.resize(size, size, FilterType::CatmullRom) } else { i }.into_rgba8();
        let new = d.join(format!(".floppaos-{}", std::process::id()));
        let wrote = (|| -> Option<()> {
            let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&new).ok()?), i.width(), i.height());
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.add_text_chunk("Thumb::URI".into(), files::to_url(&f.to_string_lossy())).ok()?;
            e.add_text_chunk("Thumb::MTime".into(), when.to_string()).ok()?;
            e.add_text_chunk("Software".into(), "FloppaOS".into()).ok()?;
            e.write_header().ok()?.write_image_data(&i).ok()
        })();
        if wrote.is_none() || std::fs::rename(&new, &to).is_err() { let _ = std::fs::remove_file(&new); }
    }
}
/// Films, documents: the programs that say they can do it (/usr/share/thumbnailers)
pub fn program(kind: &str) -> Option<String> {
    files::data_dirs().iter().filter_map(|d| std::fs::read_dir(d.join("thumbnailers")).ok()).flatten().flatten().find_map(|e| {
        let mut i = files::Ini::default();
        files::parse(&std::fs::read_to_string(e.path()).ok()?, &mut i);
        let g = i.get("Thumbnailer Entry")?;
        files::list(g.get("MimeType")?, ';').iter().any(|m| m == kind).then(|| g.get("Exec").cloned()).flatten()
    })
}
fn by_program(f: &Path, size: u32, d: &Path) -> Option<DynamicImage> {
    let out = d.join(format!(".floppaos-{}.png", std::process::id()));
    let w: Vec<String> = program(&crate::kinds::of(f))?.split_whitespace().map(|w| match w { "%i" => f.to_string_lossy().into(), "%u" => files::to_url(&f.to_string_lossy()), "%o" => out.to_string_lossy().into(), "%s" => size.to_string(), w => w.trim_matches(['"', '\'']).into() }).collect();
    let mut p = Command::new(&w[0]).args(&w[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()?;
    for _ in 0..150 { if p.try_wait().ok()?.is_some() { break } std::thread::sleep(std::time::Duration::from_millis(100)) }
    let _ = p.kill();
    let _ = p.wait();
    let i = load(&out);
    let _ = std::fs::remove_file(&out);
    i
}

/// Started only for this? Then it is done here
pub fn here() -> Option<bool> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first()?.as_str() { "--wall" => { quiet(); Some(wall_here(&a[1..]).is_some()) } "--small" if a.len() > 1 => { quiet(); make_here(&a[1..]); Some(true) } _ => None }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fills() {
        // left half red, right half blue
        let i = || DynamicImage::from(RgbaImage::from_fn(40, 10, |x, _| image::Rgba(if x < 20 { [255, 0, 0, 255] } else { [0, 0, 255, 255] })));
        let at = |f: &str, x, y| onto(i(), f, [1, 2, 3], 20, 20).get_pixel(x, y).0;
        assert_eq!((at("0", 1, 1)[0], at("0", 18, 18)[2]), (255, 255));
        assert_eq!((at("1", 1, 1), at("1", 2, 10)[0]), ([1, 2, 3, 255], 255));
        assert_eq!((at("2", 1, 1)[0], at("2", 18, 18)[2]), (255, 255));
        assert_eq!((at("6", 1, 1), at("6", 12, 10)[2]), ([1, 2, 3, 255], 255));
        assert_eq!(at("3", 1, 19)[0], 255);
    }
}
