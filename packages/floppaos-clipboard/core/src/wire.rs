// SPDX-License-Identifier: GPL-3.0-or-later
//! As much of Wayland as a clipboard needs, spoken directly: messages are numbers and words in blocks of four bytes, files travel beside them.

use std::collections::VecDeque;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

pub struct Wire {
    s: UnixStream,
    got: Vec<u8>,
    fds: VecDeque<OwnedFd>,
    next: u32,
}

/// One message from the window manager
pub struct Event {
    pub from: u32,
    pub what: u16,
    body: Vec<u8>,
    at: usize,
}

impl Event {
    pub fn num(&mut self) -> u32 {
        let n = self.body.get(self.at..self.at + 4).map_or(0, |b| u32::from_ne_bytes([b[0], b[1], b[2], b[3]]));
        self.at += 4;
        n
    }
    pub fn text(&mut self) -> String {
        let n = self.num() as usize;
        let t = self.body.get(self.at..self.at + n.saturating_sub(1)).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
        self.at += n.div_ceil(4) * 4;
        t
    }
}

pub enum Arg<'a> {
    Num(u32),
    Text(&'a str),
    File(RawFd),
}

impl Wire {
    pub fn open() -> io::Result<Wire> {
        // KDE gives a program that it starts itself a line of its own
        let s = match std::env::var("WAYLAND_SOCKET").ok().and_then(|n| n.parse::<i32>().ok()) {
            // SAFETY: that is what this variable is for, and nobody else in here takes it
            Some(fd) => unsafe { UnixStream::from_raw_fd(fd) },
            None => {
                let name = std::env::var_os("WAYLAND_DISPLAY").unwrap_or_else(|| "wayland-0".into());
                UnixStream::connect(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_default()).join(name))?
            }
        };
        s.set_nonblocking(true)?;
        Ok(Wire { s, got: vec![], fds: VecDeque::new(), next: 2 })
    }
    pub fn fd(&self) -> RawFd { self.s.as_raw_fd() }
    /// A number for something new
    pub fn new_id(&mut self) -> u32 {
        self.next += 1;
        self.next - 1
    }
    pub fn file(&mut self) -> Option<OwnedFd> { self.fds.pop_front() }

    pub fn send(&mut self, to: u32, what: u16, args: &[Arg]) -> io::Result<()> {
        let (mut b, mut file) = (vec![0u8; 8], None);
        for a in args {
            match a {
                Arg::Num(n) => b.extend(n.to_ne_bytes()),
                Arg::Text(t) => {
                    b.extend((t.len() as u32 + 1).to_ne_bytes());
                    b.extend(t.as_bytes());
                    b.push(0);
                    b.resize(b.len().div_ceil(4) * 4, 0);
                }
                Arg::File(f) => file = Some(*f),
            }
        }
        if b.len() > 4096 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let head = (b.len() as u32) << 16 | u32::from(what);
        b[..4].copy_from_slice(&to.to_ne_bytes());
        b[4..8].copy_from_slice(&head.to_ne_bytes());
        let mut sent = 0;
        while sent < b.len() {
            let mut part = libc::iovec { iov_base: b[sent..].as_mut_ptr().cast(), iov_len: b.len() - sent };
            let mut room = [0u64; 4];
            // SAFETY: an empty message, filled below; everything it points to lives until the call is over
            let mut m: libc::msghdr = unsafe { std::mem::zeroed() };
            (m.msg_iov, m.msg_iovlen) = (&mut part, 1);
            if let Some(f) = file {
                m.msg_control = room.as_mut_ptr().cast();
                // SAFETY: "room" is large enough for one file
                unsafe {
                    m.msg_controllen = libc::CMSG_SPACE(4) as _;
                    let c = libc::CMSG_FIRSTHDR(&m);
                    ((*c).cmsg_level, (*c).cmsg_type, (*c).cmsg_len) = (libc::SOL_SOCKET, libc::SCM_RIGHTS, libc::CMSG_LEN(4) as _);
                    libc::CMSG_DATA(c).cast::<i32>().write_unaligned(f);
                }
            }
            // SAFETY: see above
            match unsafe { libc::sendmsg(self.fd(), &m, libc::MSG_NOSIGNAL) } {
                n if n > 0 => {
                    sent += n as usize;
                    file = None;
                }
                _ => {
                    let e = io::Error::last_os_error();
                    if !matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) {
                        return Err(e);
                    }
                    let mut p = libc::pollfd { fd: self.fd(), events: libc::POLLOUT, revents: 0 };
                    // SAFETY: one entry
                    unsafe { libc::poll(&mut p, 1, 1000) };
                }
            }
        }
        Ok(())
    }

    /// Takes what has come. An error: the window manager is gone
    pub fn read(&mut self) -> io::Result<()> {
        loop {
            let (mut b, mut room) = ([0u8; 8192], [0u64; 32]);
            let mut part = libc::iovec { iov_base: b.as_mut_ptr().cast(), iov_len: b.len() };
            // SAFETY: as above; the kernel says how much of "room" it used
            let n = unsafe {
                let mut m: libc::msghdr = std::mem::zeroed();
                (m.msg_iov, m.msg_iovlen, m.msg_control, m.msg_controllen) = (&mut part, 1, room.as_mut_ptr().cast(), std::mem::size_of_val(&room) as _);
                let n = libc::recvmsg(self.fd(), &mut m, libc::MSG_CMSG_CLOEXEC);
                let mut c = if n > 0 { libc::CMSG_FIRSTHDR(&m) } else { std::ptr::null_mut() };
                while !c.is_null() {
                    if ((*c).cmsg_level, (*c).cmsg_type) == (libc::SOL_SOCKET, libc::SCM_RIGHTS) {
                        let many = ((*c).cmsg_len as usize - libc::CMSG_LEN(0) as usize) / 4;
                        (0..many).for_each(|i| self.fds.push_back(OwnedFd::from_raw_fd(libc::CMSG_DATA(c).cast::<i32>().add(i).read_unaligned())));
                    }
                    c = libc::CMSG_NXTHDR(&m, c);
                }
                n
            };
            match n {
                0 => return Err(io::ErrorKind::UnexpectedEof.into()),
                n if n > 0 => self.got.extend_from_slice(&b[..n as usize]),
                _ => {
                    let e = io::Error::last_os_error();
                    return if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) { Ok(()) } else { Err(e) };
                }
            }
        }
    }

    pub fn event(&mut self) -> Option<Event> {
        let n = |i: usize| self.got.get(i..i + 4).map(|b| u32::from_ne_bytes([b[0], b[1], b[2], b[3]]));
        let (from, head) = (n(0)?, n(4)?);
        let long = ((head >> 16) as usize).max(8);
        let body = self.got.get(8..long)?.to_vec();
        self.got.drain(..long);
        Some(Event { from, what: head as u16, body, at: 0 })
    }
}
