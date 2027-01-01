// Floppa Fetch: what is in this PC, next to a picture made of letters. Only the standard library: everything is read from files, no other program
// is started. Works on every Linux; on FloppaOS it also knows Game Mode, Proton and the graphics driver. SPDX-License-Identifier: GPL-3.0-or-later
mod facts;
mod packages;
mod picture;

use picture::{Drawn, Place};
use std::ffi::{OsStr, OsString};
use std::io::{IsTerminal, Read, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::{env, fs, process};

static CAT: &[u8] = include_bytes!("cat.bin"); // columns, rows, then for each place the letter (0: none) and its red, green and blue. Made by art/make.py
const INK: &str = "\x1b[38;2;255;154;46m\x1b[1m";
const HELP: &str = "\
Floppa Fetch shows what is in this PC.

  floppafetch                     the picture and the list
  floppafetch --picture FILE.png  use your own picture from now on
  floppafetch --picture caracal   back to the caracal
  floppafetch --width N           your own picture N columns wide (4 to 200, normally up to 44)
  floppafetch --letters           your own picture made of letters
  floppafetch --blocks            your own picture made of coloured blocks (normal)
  floppafetch --plain             only the list, without colours
  floppafetch --color             keep picture and colours when the output is not a terminal
  floppafetch --help, --version

The picture, its width and its kind are remembered in ~/.config/floppafetch.
With NO_COLOR set, or when the output goes to a file or another program, only the list is shown.
";

fn cat() -> Drawn { Drawn { w: CAT[0] as usize, places: CAT[2..].chunks_exact(4).map(|p| Place::Letter(p[0], [p[1], p[2], p[3]])).collect() } }

// ---- the own picture ----
// Kept as it is shown, so that a normal start reads a few KB and no PNG: "FFP1", the places (Drawn::pack) with their length before them, and where
// the PNG was, for --width and --letters later on
const MARK: &[u8] = b"FFP1";
fn kept_at() -> Option<PathBuf> {
    let set = |k| env::var_os(k).map(PathBuf::from).filter(|p| p.is_absolute());
    Some(set("XDG_CONFIG_HOME").or_else(|| set("HOME").map(|h| h.join(".config")))?.join("floppafetch/picture"))
}
fn kept() -> Option<(Drawn, PathBuf)> {
    let mut d = vec![]; fs::File::open(kept_at()?).ok()?.take(1 << 20).read_to_end(&mut d).ok()?;
    let d = d.strip_prefix(MARK)?;
    let (len, d) = d.split_at_checked(4)?;
    let (places, from) = d.split_at_checked(u32::from_le_bytes(len.try_into().ok()?) as usize)?;
    Some((Drawn::unpack(places)?, OsString::from_vec(from.to_vec()).into()))
}
fn keep(d: &Drawn, from: &Path) -> std::io::Result<()> {
    let p = kept_at().ok_or_else(|| std::io::Error::other("there is no home folder"))?;
    fs::create_dir_all(p.parent().unwrap_or(&p))?;
    let places = d.pack();
    // written beside it and then moved, so that it is never half there
    let new = p.with_extension(format!("{}", process::id()));
    fs::write(&new, [MARK, &(places.len() as u32).to_le_bytes(), &places, from.as_os_str().as_bytes()].concat()).and_then(|_| fs::rename(&new, &p)).inspect_err(|_| { let _ = fs::remove_file(&new); })
}
fn own(path: &Path, width: Option<usize>, letters: bool) -> Result<Drawn, String> {
    let name = facts::clean(&path.to_string_lossy());
    let say = |e: std::io::Error| match e.kind() { std::io::ErrorKind::NotFound => format!("There is no file {name}"), std::io::ErrorKind::PermissionDenied => format!("{name} may not be read"), _ => format!("{name} could not be read") };
    let m = fs::metadata(path).map_err(say)?;
    if !m.is_file() { return Err(format!("{name} is not a file")) }
    let mut d = Vec::with_capacity(m.len().min(picture::FILE_LIMIT) as usize + 1);
    fs::File::open(path).and_then(|f| f.take(picture::FILE_LIMIT + 1).read_to_end(&mut d)).map_err(say)?;
    if d.len() as u64 > picture::FILE_LIMIT { return Err(format!("{name} is too big (up to 64 MB)")) }
    if let Some(k) = picture::other_kind(&d) { return Err(format!("{name} is a {k} picture. Floppa Fetch reads PNG.\nOpen it in a picture program and save it as PNG, or with ImageMagick:  magick \"{name}\" picture.png")) }
    picture::decode(d, true).map_err(|e| format!("{name} cannot be used: {e}"))?.draw(width, letters).ok_or_else(|| format!("{name} is see-through everywhere, there is nothing to show"))
}

// ---- the page ----
/// Columns a text takes: letters of Chinese, Japanese and Korean and most little pictures take two, colours none
fn width(t: &str) -> usize {
    let (mut n, mut c) = (0, t.chars());
    while let Some(ch) = c.next() {
        n += match ch as u32 { 0x1b => { c.find(|c| *c == 'm'); 0 } 0x300..=0x36f | 0xfe00..=0xfe0f => 0, 0x1100..=0x115f | 0x2e80..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff | 0xfe30..=0xfe6f | 0xff00..=0xff60 | 0xffe0..=0xffe6 | 0x1f300..=0x1faff | 0x20000..=0x3fffd => 2, _ => 1 };
    }
    n
}
/// Not wider than `most`: the end goes, and dots say so
fn cut(t: &str, most: usize) -> String {
    if width(t) <= most { return t.into() }
    let (mut out, mut n, mut c) = (String::new(), 0, t.chars());
    while let Some(ch) = c.next() {
        out.push(ch);
        if ch == '\x1b' { for x in c.by_ref() { out.push(x); if x == 'm' { break } } continue }
        n += width(ch.encode_utf8(&mut [0; 4]));
        if n + 3 > most { out.pop(); break }
    }
    out + &"..."[..most.min(3)] + "\x1b[0m"
}
/// Picture and list next to each other. In a terminal too narrow for both only the list
fn page(picture: &Drawn, list: &[String], columns: Option<usize>) -> String {
    let widest = list.iter().map(|l| width(l)).max().unwrap_or(0);
    let mut out = String::from("\n");
    if columns.is_some_and(|c| picture.w + 5 + widest > c) {
        let most = columns.unwrap_or(usize::MAX);
        for l in list { out += &cut(l, most); out.push('\n') }
    } else {
        let left = picture.lines();
        let (rows, top, none) = (left.len().max(list.len()), list.len().saturating_sub(left.len()) / 2, " ".repeat(picture.w));
        for r in 0..rows { for t in ["  ", r.checked_sub(top).and_then(|r| left.get(r)).unwrap_or(&none), "   ", list.get(r).map_or("", String::as_str), "\n"] { out += t } }
    }
    out.push('\n');
    out
}

fn stop(code: i32, text: &str) -> ! { let _ = writeln!(std::io::stderr(), "floppafetch: {text}"); process::exit(code) }
fn print(text: &str) { let _ = std::io::stdout().write_all(text.as_bytes()); } // a closed pipe is no error

fn main() {
    let (mut plain, mut colour, mut file, mut wide, mut letters) = (false, false, None::<OsString>, None, None);
    let mut args = env::args_os().skip(1);
    while let Some(a) = args.next() {
        // --name VALUE and --name=VALUE
        let (name, mut value) = match a.as_bytes().iter().position(|b| *b == b'=').filter(|_| a.as_bytes().starts_with(b"--")) { Some(i) => (OsStr::from_bytes(&a.as_bytes()[..i]).to_os_string(), Some(OsStr::from_bytes(&a.as_bytes()[i + 1..]).to_os_string())), None => (a.clone(), None) };
        match name.to_str() {
            Some("--picture") => file = Some(value.take().or_else(|| args.next()).filter(|v| !v.is_empty()).unwrap_or_else(|| stop(2, "--picture needs a PNG file, or the word caracal"))),
            Some("--width") => wide = Some(value.take().or_else(|| args.next()).and_then(|v| v.to_str()?.parse::<usize>().ok()).filter(|n| (4..=picture::MOST).contains(n)).unwrap_or_else(|| stop(2, "--width needs a number from 4 to 200"))),
            Some("--letters") => letters = Some(true), Some("--blocks") => letters = Some(false),
            Some("--plain") => plain = true, Some("--color" | "--colour") => colour = true,
            Some("--help" | "-h") => return print(HELP), Some("--version" | "-V") => return print(concat!("floppafetch ", env!("CARGO_PKG_VERSION"), "\n")),
            _ => value = Some(a.clone()),
        }
        if value.is_some() { stop(2, &format!("unknown option {}\nfloppafetch --help shows what there is", facts::clean(&a.to_string_lossy()))) }
    }
    let back = file.as_deref() == Some(OsStr::new("caracal"));
    let mut failed = false;
    let mut own_one = None;
    if back {
        if wide.is_some() || letters.is_some() { stop(2, "--width, --letters and --blocks are for your own picture") }
        if let Some(p) = kept_at() && let Err(e) = fs::remove_file(p) && e.kind() != std::io::ErrorKind::NotFound { stop(1, "the old picture could not be taken away") }
    } else if file.is_some() || wide.is_some() || letters.is_some() {
        let old = kept();
        let path = file.map(|f| fs::canonicalize(&f).unwrap_or(f.into())).or_else(|| old.as_ref().map(|o| o.1.clone())).unwrap_or_else(|| stop(2, "--width, --letters and --blocks are for your own picture: add --picture FILE.png"));
        let letters = letters.unwrap_or_else(|| old.is_some_and(|o| matches!(o.0.places[0], Place::Letter(..))));
        let d = own(&path, wide, letters).unwrap_or_else(|e| stop(1, &e));
        if let Err(e) = keep(&d, &path) { eprintln!("floppafetch: the picture could not be remembered: {e}"); failed = true }
        own_one = Some(d);
    }
    let set = env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    if plain || set || !colour && (!std::io::stdout().is_terminal() || env::var_os("TERM").is_some_and(|t| t == "dumb")) {
        print(&facts::all().iter().map(|(k, v)| format!("{}: {}\n", facts::clean(k), v.show(false))).collect::<String>());
    } else {
        let (user, host) = facts::who();
        let mut list = vec![if user.is_empty() { format!("{INK}{host}\x1b[0m") } else { format!("{INK}{user}\x1b[0m@{INK}{host}\x1b[0m") }];
        list.push("-".repeat(width(&list[0])));
        list.extend(facts::all().iter().map(|(k, v)| format!("{INK}{}\x1b[0m: {}", facts::clean(k), v.show(true))));
        list.push(String::new());
        for bright in [40, 100] { list.push((0..8).map(|c| format!("\x1b[{}m   ", bright + c)).collect::<String>() + "\x1b[0m") }
        let picture = own_one.or_else(|| kept().map(|k| k.0)).unwrap_or_else(cat);
        print(&page(&picture, &list, facts::columns()));
    }
    if failed { process::exit(1) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bare(t: &str) -> Vec<String> { t.lines().map(|l| { let (mut o, mut c) = (String::new(), l.chars()); while let Some(x) = c.next() { if x == '\x1b' { c.find(|c| *c == 'm'); } else { o.push(x) } } o }).collect() }
    #[test]
    fn widths() {
        assert_eq!((width("abc"), width("\x1b[38;2;1;2;3mab\x1b[0m"), width("漢字"), width("e\u{301}")), (3, 2, 4, 1));
        assert_eq!((cut("abcdef", 6).as_str(), bare(&cut("\x1b[1mabcdefg", 6))[0].as_str(), width(&cut("漢字漢字", 6)), width(&cut("abcdef", 2))), ("abcdef", "abc...", 5, 2));
    }
    #[test]
    fn no_line_is_wider_than_the_terminal() {
        let list: Vec<String> = ["k@host", "------", "\x1b[1mCPU\x1b[0m: a rather long name of a processor (6 cores, 12 threads)", "漢字漢字漢字漢字漢字漢字"].map(String::from).into();
        for c in 1..140 {
            let p = bare(&page(&cat(), &list, Some(c)));
            assert!(p.iter().all(|l| width(l) <= c), "{c}");
            assert_eq!(p.iter().any(|l| l.contains('@') && l.len() > 20), c >= 58 + 5 + width(&list[2]), "{c}");
        }
    }
    #[test]
    fn the_caracal_is_whole() { let c = cat(); assert_eq!(c.places.len(), c.w * CAT[1] as usize); assert!(c.lines().iter().all(|l| width(l) == c.w)) }
    #[test]
    fn caracal_kept() { let c = cat(); assert_eq!(Drawn::unpack(&c.pack()), Some(c)) }
}
