// SPDX-License-Identifier: GPL-3.0-or-later
//! The bytes of Wayland: a socket that never makes us wait. What cannot be sent now stays here until the other side has room.

use std::collections::VecDeque;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;

/// Somebody who does not read for so long is not worth waiting for
const FULL: usize = 1 << 20;

pub struct Wire {
    socket: UnixStream,
    out: VecDeque<u8>,
    /// files that go along, and how many bytes have to go before them
    files: VecDeque<(usize, OwnedFd)>,
    input: Vec<u8>,
    /// files that came, in the order of their messages
    pub got: VecDeque<OwnedFd>,
    next: u32,
    free: Vec<u32>,
}

/// One word of a message to KWin
pub enum A<'a> { U(u32), S(&'a str) }

/// The words of a message from KWin. A message that is shorter than it should be gives zeros and empty texts
pub struct Words<'a>(pub &'a [u8]);

impl<'a> Words<'a> {
    pub fn u(&mut self) -> u32 {
        let Some((n, rest)) = self.0.split_first_chunk::<4>() else { self.0 = &[]; return 0 };
        self.0 = rest;
        u32::from_ne_bytes(*n)
    }
    pub fn i(&mut self) -> i32 { self.u() as i32 }
    pub fn s(&mut self) -> String {
        let n = self.u() as usize;
        let all = self.0;
        let text = all.get(..n.saturating_sub(1)).unwrap_or_default();
        self.0 = all.get(n.div_ceil(4) * 4..).unwrap_or_default();
        String::from_utf8_lossy(text).into_owned()
    }
}

/// Where the desktop's Wayland is
pub fn place() -> Option<std::path::PathBuf> {
    let name = std::env::var_os("WAYLAND_DISPLAY").filter(|n| !n.is_empty()).unwrap_or_else(|| "wayland-0".into());
    if name.as_encoded_bytes().starts_with(b"/") {
        return Some(name.into());
    }
    Some(std::path::PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join(name))
}

impl Wire {
    pub fn open() -> io::Result<Wire> {
        let socket = UnixStream::connect(place().ok_or(io::ErrorKind::NotFound)?)?;
        socket.set_nonblocking(true)?;
        // 1 is the display itself
        Ok(Wire { socket, out: VecDeque::new(), files: VecDeque::new(), input: vec![], got: VecDeque::new(), next: 2, free: vec![] })
    }

    pub fn fd(&self) -> RawFd { self.socket.as_raw_fd() }
    pub fn waits(&self) -> bool { !self.out.is_empty() }

    pub fn id(&mut self) -> u32 {
        self.free.pop().unwrap_or_else(|| { self.next += 1; self.next - 1 })
    }
    /// KWin has forgotten it: the number can be used again
    pub fn gone(&mut self, id: u32) { self.free.push(id); }

    pub fn send(&mut self, to: u32, what: u16, words: &[A]) {
        let mut body = Vec::with_capacity(64);
        for w in words {
            match w {
                A::U(n) => body.extend(n.to_ne_bytes()),
                A::S(t) => {
                    body.extend((t.len() as u32 + 1).to_ne_bytes());
                    body.extend(t.as_bytes());
                    body.resize(body.len() / 4 * 4 + 4, 0);
                }
            }
        }
        // longer ones do not exist in Wayland. Only an order from outside could be that long
        if body.len() > 4000 {
            return;
        }
        self.out.extend(to.to_ne_bytes());
        self.out.extend((((body.len() as u32 + 8) << 16) | u32::from(what)).to_ne_bytes());
        self.out.extend(body);
    }

    pub fn send_file(&mut self, to: u32, what: u16, file: OwnedFd) { self.send_with(to, what, &[], file) }
    /// The file does not stand among the words, Wayland carries it next to them
    pub fn send_with(&mut self, to: u32, what: u16, words: &[A], file: OwnedFd) {
        self.files.push_back((self.out.len(), file));
        self.send(to, what, words);
    }

    /// Sends what goes. An error: the connection is over
    pub fn flush(&mut self) -> io::Result<()> {
        while !self.out.is_empty() {
            // a file is carried by the first byte of its message, so what comes before it goes alone
            let with = self.files.front().is_some_and(|f| f.0 == 0);
            let until = self.files.iter().map(|f| f.0).find(|n| *n > 0).unwrap_or(usize::MAX);
            let part = self.out.as_slices().0;
            let part = &part[..part.len().min(until)];
            match push(self.socket.as_raw_fd(), part, with.then(|| self.files[0].1.as_raw_fd())) {
                Ok(n) => {
                    self.out.drain(..n);
                    if with {
                        self.files.pop_front();
                    }
                    self.files.iter_mut().for_each(|f| f.0 -= n);
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return if self.out.len() > FULL { Err(e) } else { Ok(()) },
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// Reads what is there. An error or the end: the connection is over
    pub fn fill(&mut self) -> io::Result<()> {
        let mut b = [0; 16384];
        loop {
            match pull(self.socket.as_raw_fd(), &mut b, &mut self.got) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => {
                    self.input.extend_from_slice(&b[..n]);
                    // the rest comes with the next round, so that nobody can keep us here
                    if n < b.len() || self.input.len() > FULL {
                        return Ok(());
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
    }

    /// All whole messages that have come, one after the other
    pub fn take(&mut self) -> io::Result<Vec<u8>> {
        let mut end = 0;
        while let Some(h) = self.input.get(end..end + 8) {
            let size = (u32::from_ne_bytes([h[4], h[5], h[6], h[7]]) >> 16) as usize;
            if size < 8 || size % 4 != 0 {
                return Err(io::ErrorKind::InvalidData.into());
            }
            if self.input.len() < end + size {
                break;
            }
            end += size;
        }
        let rest = self.input.split_off(end);
        Ok(std::mem::replace(&mut self.input, rest))
    }
}

/// Goes through what "take" gave: who, what, the words
pub fn each(mut all: &[u8], mut f: impl FnMut(u32, u16, Words)) {
    while let Some(h) = all.get(..8) {
        let (who, what) = (u32::from_ne_bytes([h[0], h[1], h[2], h[3]]), u32::from_ne_bytes([h[4], h[5], h[6], h[7]]));
        let size = (what >> 16) as usize;
        f(who, what as u16, Words(&all[8..size]));
        all = &all[size..];
    }
}

fn push(fd: RawFd, bytes: &[u8], file: Option<RawFd>) -> io::Result<usize> {
    let mut io = libc::iovec { iov_base: bytes.as_ptr() as *mut _, iov_len: bytes.len() };
    let mut room = [0u64; 4];
    // SAFETY: plain numbers and pointers to what lives until the call is over; "room" is big enough for one file and aligned for its header
    let n = unsafe {
        let mut m: libc::msghdr = std::mem::zeroed();
        m.msg_iov = &mut io;
        m.msg_iovlen = 1;
        if let Some(f) = file {
            m.msg_control = room.as_mut_ptr().cast();
            m.msg_controllen = libc::CMSG_SPACE(4) as _;
            let c = libc::CMSG_FIRSTHDR(&m);
            (*c).cmsg_level = libc::SOL_SOCKET;
            (*c).cmsg_type = libc::SCM_RIGHTS;
            (*c).cmsg_len = libc::CMSG_LEN(4) as _;
            libc::CMSG_DATA(c).cast::<RawFd>().write_unaligned(f);
        }
        libc::sendmsg(fd, &m, libc::MSG_NOSIGNAL | libc::MSG_DONTWAIT)
    };
    if n < 0 { Err(io::Error::last_os_error()) } else { Ok(n as usize) }
}

/// Reads, also the files that come along. Nobody sends us more than a few at once; what is too many closes the kernel itself
fn pull(fd: RawFd, b: &mut [u8], got: &mut VecDeque<OwnedFd>) -> io::Result<usize> {
    let mut io = libc::iovec { iov_base: b.as_mut_ptr().cast(), iov_len: b.len() };
    let mut room = [0u64; 20];
    // SAFETY: as in "push"; every file that the kernel names is ours from then on
    unsafe {
        let mut m: libc::msghdr = std::mem::zeroed();
        m.msg_iov = &mut io;
        m.msg_iovlen = 1;
        m.msg_control = room.as_mut_ptr().cast();
        m.msg_controllen = size_of_val(&room) as _;
        let n = libc::recvmsg(fd, &mut m, libc::MSG_CMSG_CLOEXEC | libc::MSG_DONTWAIT);
        if n < 0 { return Err(io::Error::last_os_error()) }
        let mut c = libc::CMSG_FIRSTHDR(&m);
        while !c.is_null() {
            if (*c).cmsg_level == libc::SOL_SOCKET && (*c).cmsg_type == libc::SCM_RIGHTS {
                let many = ((*c).cmsg_len as usize - libc::CMSG_LEN(0) as usize) / 4;
                for i in 0..many { got.push_back(OwnedFd::from_raw_fd(libc::CMSG_DATA(c).cast::<RawFd>().add(i).read_unaligned())) }
            }
            c = libc::CMSG_NXTHDR(&m, c);
        }
        Ok(n as usize)
    }
}

/// Two ends: what KWin writes into the second comes out of the first
pub fn pipe() -> io::Result<(OwnedFd, OwnedFd)> {
    let mut p = [0; 2];
    // SAFETY: room for two numbers, and both are ours alone after that
    unsafe {
        if libc::pipe2(p.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) != 0 {
            return Err(io::Error::last_os_error());
        }
        // only our end must not wait: KWin writes from a thread of its own and expects a normal one
        libc::fcntl(p[1], libc::F_SETFL, 0);
        Ok((OwnedFd::from_raw_fd(p[0]), OwnedFd::from_raw_fd(p[1])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pair() -> (Wire, UnixStream) {
        let (a, b) = UnixStream::pair().unwrap();
        a.set_nonblocking(true).unwrap();
        (Wire { socket: a, out: VecDeque::new(), files: VecDeque::new(), input: vec![], got: VecDeque::new(), next: 2, free: vec![] }, b)
    }
    #[test]
    fn there_and_back() {
        let ((mut a, sa), text) = (pair(), "Größe");
        let mut b = Wire { socket: sa, ..pair().0 };
        b.socket.set_nonblocking(true).unwrap();
        for t in ["", "abc", "abcd", text] { a.send(7, 3, &[A::U(5), A::S(t), A::U(9)]); }
        let (r, w) = pipe().unwrap();
        a.send_file(8, 1, w);
        a.send(8, 2, &[]);
        a.flush().unwrap();
        b.fill().unwrap();
        let mut seen = vec![];
        each(&b.take().unwrap(), |who, what, mut w| seen.push((who, what, w.u(), w.s(), w.u())));
        assert_eq!(seen[..4], ["", "abc", "abcd", text].map(|t| (7, 3, 5, t.to_string(), 9)));
        assert_eq!((seen[4].0, seen[5].1, seen.len()), (8, 2, 6));
        assert!(!a.waits() && a.files.is_empty() && b.got.len() == 1);
        drop(r);
    }
    #[test]
    fn halves_and_rubbish() {
        let (mut a, mut o) = pair();
        use std::io::Write;
        let mut m = 1u32.to_ne_bytes().to_vec();
        m.extend((12u32 << 16 | 4).to_ne_bytes());
        m.extend(77u32.to_ne_bytes());
        o.write_all(&m[..9]).unwrap();
        a.fill().unwrap();
        assert!(a.take().unwrap().is_empty());
        o.write_all(&m[9..]).unwrap();
        a.fill().unwrap();
        let mut n = 0;
        each(&a.take().unwrap(), |_, _, mut w| n = w.u());
        assert_eq!(n, 77);
        o.write_all(&[0; 8]).unwrap();
        a.fill().unwrap();
        assert!(a.take().is_err());
        drop(o);
        assert!(a.fill().is_err());
        // a text that says it is longer than the message
        assert_eq!(Words(&[255, 0, 0, 0, 65]).s(), "");
    }
    #[test]
    fn nobody_reads() {
        let (mut a, _o) = pair();
        let mut over = false;
        for _ in 0..20_000 {
            a.send(1, 1, &[A::S(&"x".repeat(100))]);
            over |= a.flush().is_err();
        }
        assert!(over);
    }
    #[test]
    fn numbers_come_back() {
        let (mut a, _o) = pair();
        assert_eq!((a.id(), a.id()), (2, 3));
        a.gone(2);
        assert_eq!((a.id(), a.id()), (2, 4));
    }
}
