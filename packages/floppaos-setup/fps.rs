// How many pictures per second the game makes, for the living desktop. SPDX-License-Identifier: GPL-3.0-or-later
//   fps          listens for one second: {"fps":143}, or {} when no game shows pictures through X11
//
// A game hands each finished picture to the X server ("Present"), and that tells everybody who asked: this picture is done. Asking is
// all this does. Nothing gets into the game, it isn't slowed down and can't notice. Every picture counts, also those a screen with fewer
// Hz leaves out, and nothing but the game's: no pointer, no overlay, no other window. (0.6.31 counted what the screen showed: too much.)
use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

pub struct X { s: UnixStream, pub root: u32, base: u32, next: u32, events: Vec<Vec<u8>> }
fn u16_at(b: &[u8], i: usize) -> u16 { u16::from_ne_bytes([b[i], b[i + 1]]) }
fn u32_at(b: &[u8], i: usize) -> u32 { u32::from_ne_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) }

/// The key to the X server from the file XAUTHORITY: entries of family, address, display, name, data, each with its length (big endian)
fn cookie(file: &[u8], display: &str) -> Option<Vec<u8>> {
    let mut i = 0;
    let field = |i: &mut usize| -> Option<Vec<u8>> { let n = u16::from_be_bytes([*file.get(*i)?, *file.get(*i + 1)?]) as usize; let v = file.get(*i + 2..*i + 2 + n)?.to_vec(); *i += 2 + n; Some(v) };
    let mut any = None;
    while i + 2 <= file.len() {
        i += 2;
        let (_, number, name, data) = (field(&mut i)?, field(&mut i)?, field(&mut i)?, field(&mut i)?);
        if name != b"MIT-MAGIC-COOKIE-1" { continue }
        if number == display.as_bytes() { return Some(data) }
        if number.is_empty() { any = Some(data) }
    }
    any
}

impl X {
    pub fn open() -> Option<X> {
        let display = std::env::var("DISPLAY").ok()?;
        let n = display.rsplit(':').next()?.split('.').next()?.to_string();
        let mut s = UnixStream::connect(format!("/tmp/.X11-unix/X{n}")).ok()?;
        s.set_read_timeout(Some(Duration::from_millis(1500))).ok()?;
        let file = std::env::var("XAUTHORITY").ok().or_else(|| Some(format!("{}/.Xauthority", std::env::var("HOME").ok()?)));
        let key = file.and_then(|f| std::fs::read(f).ok()).and_then(|f| cookie(&f, &n)).unwrap_or_default();
        let name: &[u8] = if key.is_empty() { b"" } else { b"MIT-MAGIC-COOKIE-1" };
        let mut b = vec![if cfg!(target_endian = "big") { b'B' } else { b'l' }, 0];
        for v in [11u16, 0, name.len() as u16, key.len() as u16, 0] { b.extend(v.to_ne_bytes()) }
        for part in [name, &key] { b.extend(part); while b.len() % 4 != 0 { b.push(0) } }
        s.write_all(&b).ok()?;
        let mut h = [0u8; 8];
        s.read_exact(&mut h).ok()?;
        if h[0] != 1 { return None }
        let mut r = vec![0u8; u16_at(&h, 6) as usize * 4];
        s.read_exact(&mut r).ok()?;
        let vendor = u16_at(&r, 16) as usize;
        let screen = 32 + vendor.div_ceil(4) * 4 + r[21] as usize * 8;
        Some(X { base: u32_at(&r, 4), root: u32_at(&r, screen), next: 1, s, events: vec![] })
    }
    pub fn id(&mut self) -> u32 { self.next += 1; self.base | self.next }
    /// A request: its number, its second byte, and the rest
    pub fn send(&mut self, op: u8, small: u8, rest: &[u8]) -> Option<()> {
        let mut b = vec![op, small];
        b.extend(((4 + rest.len()) as u16 / 4).to_ne_bytes());
        b.extend(rest);
        self.s.write_all(&b).ok()
    }
    /// One message from the server: an answer, an error or an event
    fn message(&mut self) -> Option<Vec<u8>> {
        let mut b = vec![0u8; 32];
        self.s.read_exact(&mut b).ok()?;
        if b[0] == 1 || b[0] & 127 == 35 {
            let more = u32_at(&b, 4) as usize * 4;
            if more > 1 << 22 { return None }
            b.resize(32 + more, 0);
            self.s.read_exact(&mut b[32..]).ok()?;
        }
        Some(b)
    }
    /// The answer to the last request; None: an error (a window that is gone)
    pub fn answer(&mut self) -> Option<Vec<u8>> {
        loop {
            let m = self.message()?;
            match m[0] { 1 => return Some(m), 0 => return None, _ => self.events.push(m) }
        }
    }
    fn ask(&mut self, op: u8, small: u8, rest: &[u8]) -> Option<Vec<u8>> { self.send(op, small, rest)?; self.answer() }
    pub fn present(&mut self) -> Option<u8> {
        let mut b = vec![7, 0, 0, 0];
        b.extend(b"Present\0");
        let r = self.ask(98, 0, &b)?;
        if r[8] == 0 { return None }
        let op = r[9];
        self.ask(op, 0, &[1u32.to_ne_bytes(), 2u32.to_ne_bytes()].concat())?; // "I know version 1.2"
        Some(op)
    }
    fn children(&mut self, w: u32) -> Vec<u32> {
        let Some(r) = self.ask(15, 0, &w.to_ne_bytes()) else { return vec![] };
        (0..u16_at(&r, 16) as usize).filter_map(|i| r.get(32 + i * 4..36 + i * 4)).map(|b| u32_at(b, 0)).collect()
    }
    fn property(&mut self, w: u32, atom: u32, kind: u32) -> Vec<u8> {
        let b: Vec<u8> = [w, atom, kind, 0, 64].iter().flat_map(|v| v.to_ne_bytes()).collect();
        self.ask(20, 0, &b).map_or(vec![], |r| { let n = u32_at(&r, 16) as usize * r[1] as usize / 8; r.get(32..32 + n).unwrap_or(&[]).to_vec() })
    }
    fn atom(&mut self, name: &str) -> u32 {
        let mut b = (name.len() as u16).to_ne_bytes().to_vec();
        b.extend([0, 0]);
        b.extend(name.as_bytes());
        while b.len() % 4 != 0 { b.push(0) }
        self.ask(16, 0, &b).map_or(0, |r| u32_at(&r, 8))
    }
}

/// Steam's games and everything through Proton is steam_app_<number>, other Windows programs keep their name.exe (as in Floppa Studio)
fn game_name(class: &str) -> bool { let c = class.to_ascii_lowercase(); c.starts_with("steam_app_") || c == "gamescope" || c.len() > 4 && c.ends_with(".exe") }
/// A game made for Linux: its program is in Steam's folder of games
fn from_steam(pid: u32) -> bool {
    std::fs::read_link(format!("/proc/{pid}/exe")).is_ok_and(|p| { let p = p.to_string_lossy(); p.contains("/steamapps/common/") && !p.contains("/common/Proton") && !p.contains("/common/SteamLinuxRuntime") })
}

/// All windows of games, with everything inside them: which of those gets the pictures only the game knows
fn windows(x: &mut X) -> Vec<u32> {
    let pid = x.atom("_NET_WM_PID");
    let (mut out, mut look) = (vec![], vec![(x.root, false, 0)]);
    while let Some((w, mut game, deep)) = look.pop() {
        if deep > 0 && !game {
            let class = String::from_utf8_lossy(&x.property(w, 67, 31)).into_owned(); // WM_CLASS, a STRING
            game = class.split('\0').any(game_name) || !class.is_empty() && { let p = x.property(w, pid, 6); p.len() >= 4 && from_steam(u32_at(&p, 0)) };
        }
        if game { out.push(w) }
        if deep < 7 && out.len() < 400 { look.extend(x.children(w).into_iter().map(|c| (c, game, deep + 1))) }
    }
    out
}

pub fn count(time: Duration) -> Option<f64> {
    let mut x = X::open()?;
    let op = x.present()?;
    let all = windows(&mut x);
    if all.is_empty() { return None }
    for w in all {
        let id = x.id();
        x.send(op, 3, &[id.to_ne_bytes(), w.to_ne_bytes(), 2u32.to_ne_bytes()].concat())?; // tell me when a picture is done
    }
    let (start, mut seen, mut ends) = (Instant::now(), HashMap::<u32, u32>::new(), HashMap::<u32, (Instant, Instant)>::new());
    while let Some(left) = time.checked_sub(start.elapsed()).filter(|l| l.as_millis() > 0) {
        x.s.set_read_timeout(Some(left)).ok()?;
        let Some(m) = (if x.events.is_empty() { x.message() } else { x.events.pop() }) else { break };
        // a generic event of "Present", number 1 (done), of a picture (0) and not of a mere question for the time (1)
        if m[0] & 127 == 35 && m[1] == op && u16_at(&m, 8) == 1 && m[10] == 0 {
            let (w, now) = (u32_at(&m, 16), Instant::now());
            *seen.entry(w).or_default() += 1;
            ends.entry(w).and_modify(|e| e.1 = now).or_insert((now, now));
        }
    }
    // the window with the most pictures. From the first to the last one, so a second that begins in the middle of a picture doesn't matter
    let (w, n) = seen.into_iter().max_by_key(|s| s.1)?;
    let (a, b) = ends[&w];
    let secs = b.duration_since(a).as_secs_f64();
    if n < 3 || secs < 0.2 { return Some(f64::from(n) / time.as_secs_f64()) }
    Some(f64::from(n - 1) / secs)
}

#[allow(dead_code)] // the test program brings its own
fn main() {
    match count(Duration::from_millis(1000)) { Some(n) => println!("{{\"fps\":{n:.0}}}"), None => println!("{{}}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn which_windows_are_games() {
        for yes in ["steam_app_2073850", "gamescope", "Discovery.exe"] { assert!(game_name(yes), "{yes}") }
        for no in ["firefox", "plasmashell", ".exe", ""] { assert!(!game_name(no), "{no}") }
    }
    #[test]
    fn the_key() {
        let entry = |n: &str, d: &[u8]| { let mut b = vec![1, 0]; for f in [&b"pc"[..], n.as_bytes(), b"MIT-MAGIC-COOKIE-1", d] { b.extend((f.len() as u16).to_be_bytes()); b.extend(f) } b };
        let f = [entry("1", b"one"), entry("0", b"zero"), entry("", b"any")].concat();
        assert_eq!((cookie(&f, "0"), cookie(&f, "7"), cookie(&f[..9], "0")), (Some(b"zero".to_vec()), Some(b"any".to_vec()), None));
    }
}
