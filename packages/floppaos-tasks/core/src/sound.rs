// SPDX-License-Identifier: GPL-3.0-or-later
//! Which windows make sound. Talks to PipeWire the way PulseAudio's programs do (its "native" protocol), because that is there on every PC
//! and says something only when a stream begins, ends or changes.

use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const VERSION: u32 = 32;
const REPLY: u32 = 2;
const AUTH: u32 = 8;
const NAME: u32 = 9;
const LIST: u32 = 30;
const SUBSCRIBE: u32 = 35;
const VOLUME: u32 = 37;
const EVENT: u32 = 66;
const MUTE: u32 = 69;
/// 100 % and the most that we set (150 %)
const FULL: u32 = 0x10000;
const TOP: u32 = FULL * 3 / 2;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Stream { number: u32, pub pid: u32, app: String, program: String, name: String, stopped: bool, pub muted: bool, volume: Vec<u32> }

#[derive(Default)]
pub struct Sound {
    socket: Option<UnixStream>,
    input: Vec<u8>,
    out: Vec<u8>,
    turn: u32,
    /// what the answers are for
    waits: Vec<(u32, u32)>,
    /// a list is on its way; and one more is needed after it
    again: bool,
    pub all: Vec<Stream>,
    /// streams of a window are found by its process or one above it
    parents: Vec<(u32, Vec<u32>)>,
    retry: Option<Instant>,
}

struct Put(Vec<u8>);
impl Put {
    fn u(mut self, n: u32) -> Put { self.0.push(b'L'); self.0.extend(n.to_be_bytes()); self }
    fn bytes(mut self, b: &[u8]) -> Put { self.0.push(b'x'); self.0.extend((b.len() as u32).to_be_bytes()); self.0.extend(b); self }
    fn yes(mut self, y: bool) -> Put { self.0.push(if y { b'1' } else { b'0' }); self }
    fn volume(mut self, v: &[u32]) -> Put { self.0.extend([b'v', v.len() as u8]); v.iter().for_each(|n| self.0.extend(n.to_be_bytes())); self }
    fn words(mut self, l: &[(&str, &str)]) -> Put {
        self.0.push(b'P');
        for (k, v) in l {
            self.0.push(b't'); self.0.extend(k.as_bytes()); self.0.push(0);
            self = self.u(v.len() as u32 + 1).bytes(&[v.as_bytes(), &[0]].concat());
        }
        self.0.push(b'N');
        self
    }
}

/// Every value has its kind before it
enum Got { U(u32), Text(String), Yes(bool), Volume(Vec<u32>), Words(Vec<(String, String)>), Other }

struct Take<'a>(&'a [u8]);
impl<'a> Take<'a> {
    fn n(&mut self, n: usize) -> Option<&'a [u8]> { let (a, b) = self.0.split_at_checked(n)?; self.0 = b; Some(a) }
    fn raw(&mut self) -> Option<u32> { Some(u32::from_be_bytes(self.n(4)?.try_into().ok()?)) }
    fn text(&mut self) -> Option<String> {
        let e = self.0.iter().position(|b| *b == 0)?;
        let t = String::from_utf8_lossy(&self.0[..e]).into_owned();
        self.0 = &self.0[e + 1..];
        Some(t)
    }
    fn next(&mut self) -> Option<Got> {
        Some(match self.n(1)?[0] {
            b'L' => Got::U(self.raw()?),
            b't' => Got::Text(self.text()?),
            b'N' => Got::Text(String::new()),
            b'1' => Got::Yes(true),
            b'0' => Got::Yes(false),
            b'B' => { self.n(1)?; Got::Other }
            b'V' => { self.n(4)?; Got::Other }
            b'U' | b'R' | b'r' | b'T' => { self.n(8)?; Got::Other }
            b'a' => { self.n(6)?; Got::Other }
            b'm' => { let n = self.n(1)?[0]; self.n(n.into())?; Got::Other }
            b'v' => { let n = self.n(1)?[0]; Got::Volume((0..n).map(|_| self.raw()).collect::<Option<_>>()?) }
            b'x' => { let n = self.raw()?; self.n(n as usize)?; Got::Other }
            b'f' => { self.next()?; self.next()?; Got::Other }
            b'P' => {
                let mut l = vec![];
                loop {
                    let Got::Text(k) = self.next()? else { return None };
                    if k.is_empty() { break Got::Words(l) }
                    self.next()?;
                    self.n(1)?;
                    let n = self.raw()?;
                    l.push((k, String::from_utf8_lossy(self.n(n as usize)?).trim_end_matches('\0').into()));
                }
            }
            _ => return None,
        })
    }
    fn u(&mut self) -> Option<u32> { if let Got::U(n) = self.next()? { Some(n) } else { None } }
    fn skip(&mut self, n: usize) -> Option<()> { for _ in 0..n { self.next()?; } Some(()) }
}

/// The order of the values is that of PulseAudio's list of streams
fn streams(t: &mut Take) -> Option<Vec<Stream>> {
    let mut all = vec![];
    while !t.0.is_empty() {
        let mut s = Stream { number: t.u()?, ..Default::default() };
        // title, module, client, output, what it sounds like, the channels
        t.skip(6)?;
        if let Got::Volume(v) = t.next()? { s.volume = v }
        // two delays, how it is converted, by whom
        t.skip(4)?;
        if let Got::Yes(m) = t.next()? { s.muted = m }
        let Got::Words(l) = t.next()? else { return None };
        for (k, v) in l {
            match k.as_str() {
                "application.process.id" => s.pid = v.parse().unwrap_or(0),
                "application.id" | "pipewire.access.portal.app_id" => s.app = v,
                "application.process.binary" => s.program = v,
                "application.name" => s.name = v,
                _ => {}
            }
        }
        if let Got::Yes(c) = t.next()? { s.stopped = c }
        // can its loudness be set, and how
        t.skip(3)?;
        all.push(s);
    }
    Some(all)
}

fn parents(mut pid: u32) -> Vec<u32> {
    let mut all = vec![];
    while pid > 1 && all.len() < 5 {
        all.push(pid);
        let Ok(t) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else { break };
        pid = t.rsplit(')').next().and_then(|t| t.split_whitespace().nth(1)?.parse().ok()).unwrap_or(0);
    }
    all
}

impl Sound {
    pub fn open() -> Sound { let mut s = Sound::default(); s.connect(); s }

    fn connect(&mut self) {
        *self = Sound::default();
        let Some(run) = std::env::var_os("XDG_RUNTIME_DIR") else { return };
        let Ok(s) = UnixStream::connect(PathBuf::from(run).join("pulse/native")) else { return };
        let _ = s.set_nonblocking(true);
        self.socket = Some(s);
        let key = std::fs::read(crate::files::config().join("pulse/cookie")).ok().filter(|k| k.len() == 256).unwrap_or_else(|| vec![0; 256]);
        self.ask(AUTH, |p| p.u(VERSION).bytes(&key));
        self.ask(NAME, |p| p.words(&[("application.name", "FloppaOS taskbar")]));
        // 4: only the streams of programs
        self.ask(SUBSCRIBE, |p| p.u(4));
        self.list();
    }

    fn ask(&mut self, what: u32, f: impl FnOnce(Put) -> Put) {
        self.turn += 1;
        let b = f(Put(vec![]).u(what).u(self.turn)).0;
        for n in [b.len() as u32, u32::MAX, 0, 0, 0] { self.out.extend(n.to_be_bytes()) }
        self.out.extend(b);
        self.waits.push((self.turn, what));
        self.flush();
    }
    fn list(&mut self) { if self.waits.iter().any(|w| w.1 == LIST) { self.again = true } else { self.ask(LIST, |p| p) } }

    pub fn flush(&mut self) {
        while let Some(s) = self.socket.as_mut().filter(|_| !self.out.is_empty()) {
            match s.write(&self.out) {
                Ok(n) if n > 0 => drop(self.out.drain(..n)),
                Err(e) if e.kind() == ErrorKind::WouldBlock => return,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                _ => return self.lost(),
            }
        }
    }
    pub fn fd(&self) -> i32 { self.socket.as_ref().map_or(-1, |s| s.as_raw_fd()) }
    pub fn waits(&self) -> bool { !self.out.is_empty() }
    /// PipeWire starts again: look a little later. Not for ever, then its folder tells when it is back
    fn lost(&mut self) { *self = Sound { retry: Some(Instant::now() + Duration::from_secs(1)), ..Default::default() } }
    pub fn due(&self) -> Option<Duration> { self.retry.map(|r| r.saturating_duration_since(Instant::now())) }
    pub fn try_again(&mut self) { if self.socket.is_none() { self.connect() } }

    pub fn hear(&mut self) -> bool {
        if self.retry.is_some_and(|r| r <= Instant::now()) { self.connect() }
        let mut b = [0; 16384];
        while let Some(s) = &mut self.socket {
            match s.read(&mut b) {
                Ok(n) if n > 0 => self.input.extend_from_slice(&b[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                _ => { self.lost(); return true }
            }
            if self.input.len() > 4 << 20 { self.lost(); return true }
        }
        let mut new = false;
        while let Some(h) = self.input.get(..20) {
            let size = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as usize;
            if self.input.len() < 20 + size { break }
            let m: Vec<u8> = self.input.drain(..20 + size).skip(20).collect();
            new |= self.one(&mut Take(&m)).unwrap_or(false);
        }
        new
    }

    fn one(&mut self, t: &mut Take) -> Option<bool> {
        let (what, turn) = (t.u()?, t.u()?);
        if what == EVENT { self.list(); return Some(false) }
        let i = self.waits.iter().position(|w| w.0 == turn)?;
        if self.waits.remove(i).1 != LIST || what != REPLY { return Some(false) }
        if std::mem::take(&mut self.again) { self.list() }
        let mut all = streams(t)?;
        if self.waits.iter().any(|w| w.1 == VOLUME) {
            // this list is older than what we have just set
            for s in &mut all { if let Some(o) = self.all.iter().find(|o| o.number == s.number) { s.volume.clone_from(&o.volume) } }
        }
        let old = std::mem::replace(&mut self.all, all);
        self.parents = self.all.iter().map(|s| self.parents.iter().find(|p| p.0 == s.pid).cloned().unwrap_or_else(|| (s.pid, parents(s.pid)))).collect();
        let seen = |l: &[Stream]| l.iter().map(|s| (s.pid, s.app.clone(), s.stopped, s.muted, s.volume.clone())).collect::<Vec<_>>();
        Some(seen(&old) != seen(&self.all))
    }

    /// The streams that belong to a window; "pids": those of all windows
    fn of<'a>(&'a self, pid: u32, id: &'a str, name: &'a str, pids: &'a [u32]) -> impl Iterator<Item = &'a Stream> {
        let stem = id.strip_suffix(".desktop").unwrap_or(id);
        self.all.iter().zip(&self.parents).filter(move |(s, (_, up))| match up.iter().find(|p| pids.contains(p)) {
            // the nearest window above it
            Some(p) => *p == pid,
            // in a sandbox its number means nothing out here
            None => s.app.eq_ignore_ascii_case(stem) || !s.program.is_empty() && s.program.eq_ignore_ascii_case(stem) || !s.name.is_empty() && s.name.eq_ignore_ascii_case(name),
        }).map(|s| s.0)
    }
    /// It makes sound; and all of that is muted
    pub fn state(&self, pid: u32, id: &str, name: &str, pids: &[u32]) -> (bool, bool) {
        let mut l = self.of(pid, id, name, pids).filter(|s| !s.stopped).peekable();
        let there = l.peek().is_some();
        (there, there && l.all(|s| s.muted))
    }
    /// Percent of the loudest one, also while it pauses
    pub fn volume(&self, pid: u32, id: &str, name: &str, pids: &[u32]) -> Option<u32> { self.of(pid, id, name, pids).filter_map(|s| s.volume.iter().max()).max().map(|v| ((u64::from(*v) * 100 + 0x8000) >> 16) as u32) }
    pub fn mute(&mut self, pid: u32, id: &str, name: &str, pids: &[u32], on: bool) {
        for n in self.of(pid, id, name, pids).map(|s| s.number).collect::<Vec<_>>() { self.ask(MUTE, |p| p.u(n).yes(on)) }
    }
    pub fn louder(&mut self, pid: u32, id: &str, name: &str, pids: &[u32], percent: i64) {
        let change = percent.clamp(-100, 100) * i64::from(FULL) / 100;
        let new: Vec<_> = self.of(pid, id, name, pids).map(|s| (s.number, s.volume.iter().map(|v| (i64::from(*v) + change).clamp(0, i64::from(TOP.max(*v))) as u32).collect::<Vec<_>>())).collect();
        for (n, v) in new {
            // several steps of the wheel come before the first answer
            let Some(s) = self.all.iter_mut().find(|s| s.number == n && s.volume != v) else { continue };
            s.volume.clone_from(&v);
            self.ask(VOLUME, |p| p.u(n).volume(&v));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_list() {
        let one = |n: u32, pid: &str, id: &str| {
            let mut p = Put(vec![]).u(n);
            p.0.extend(b"tTitle\0"); p = p.u(1).u(2).u(3); p.0.extend(b"a\x03\x02\0\0\xbb\x80m\x02\x01\x02"); p = p.volume(&[FULL, FULL]);
            p.0.extend([b'U', 0, 0, 0, 0, 0, 0, 0, 1, b'U', 0, 0, 0, 0, 0, 0, 0, 1]); p.0.extend(b"tcopy\0N");
            p = p.yes(false).words(&[("application.process.id", pid), ("application.id", id)]).yes(false).yes(true).yes(true);
            p.0.extend(b"f\x42\x01N"); // a format: which one, and no words
            p.0.truncate(p.0.len() - 1); p.words(&[]).0
        };
        let b = [one(7, "42", ""), one(8, "3", "org.mozilla.firefox")].concat();
        let mut s = Sound { all: streams(&mut Take(&b)).unwrap(), ..Default::default() };
        assert_eq!((s.all.len(), s.all[0].pid, s.all[0].volume.len()), (2, 42, 2));
        s.parents = vec![(42, vec![42, 40]), (3, vec![3])];
        assert_eq!(s.state(40, "x.desktop", "X", &[40, 9]), (true, false));
        assert_eq!(s.state(9, "x.desktop", "X", &[40, 9]), (false, false));
        assert_eq!(s.state(9, "org.mozilla.firefox.desktop", "Firefox", &[40, 9]), (true, false));
        assert_eq!((s.volume(40, "", "", &[40]), s.volume(9, "x", "X", &[40, 9])), (Some(100), None));
        s.louder(40, "", "", &[40], -10);
        assert_eq!(s.all[0].volume, [58983; 2]);
        assert!(streams(&mut Take(&b[..b.len() - 3])).is_none());
    }
}
