// SPDX-License-Identifier: GPL-3.0-or-later
//! The line to the taskbar: a socket that only this user can open. One JSON text on each line, in both directions. The taskbar may go and
//! come back at any time.

use std::io::{ErrorKind, Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::{UnixListener, UnixStream};

/// A panel that does not read what it gets is thrown out at this point
const MOST: usize = 16 << 20;

struct Client {
    line: UnixStream,
    came: Vec<u8>,
    goes: Vec<u8>,
}

pub struct Panels {
    door: UnixListener,
    all: Vec<Client>,
}

impl Panels {
    /// Is there one of us already?
    pub fn taken() -> bool { UnixStream::connect(crate::picture::dir().join("panel")).is_ok() }

    pub fn open() -> std::io::Result<Panels> {
        let p = crate::picture::dir().join("panel");
        let _ = std::fs::remove_file(&p);
        let door = UnixListener::bind(p)?;
        door.set_nonblocking(true)?;
        Ok(Panels { door, all: vec![] })
    }

    pub fn fds(&self) -> impl Iterator<Item = (RawFd, bool)> { std::iter::once((self.door.as_raw_fd(), false)).chain(self.all.iter().map(|c| (c.line.as_raw_fd(), !c.goes.is_empty()))) }
    pub fn none(&self) -> bool { self.all.is_empty() }

    pub fn say(&mut self, line: &str) {
        for c in &mut self.all {
            c.goes.extend(line.as_bytes());
            c.goes.push(b'\n');
        }
        self.push();
    }

    fn push(&mut self) {
        self.all.retain_mut(|c| {
            while !c.goes.is_empty() {
                match c.line.write(&c.goes) {
                    Ok(0) => return false,
                    Ok(n) => drop(c.goes.drain(..n)),
                    Err(e) if e.kind() == ErrorKind::WouldBlock => return c.goes.len() < MOST,
                    Err(e) if e.kind() == ErrorKind::Interrupted => {}
                    Err(_) => return false,
                }
            }
            true
        });
    }

    /// What they said, and whether somebody came or went
    pub fn hear(&mut self) -> (Vec<Vec<u8>>, bool) {
        let before = self.all.len();
        self.push();
        let mut lines = vec![];
        self.all.retain_mut(|c| {
            let mut b = [0; 4096];
            loop {
                match c.line.read(&mut b) {
                    Ok(0) => return false,
                    Ok(n) => c.came.extend(&b[..n]),
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(e) if e.kind() == ErrorKind::Interrupted => {}
                    Err(_) => return false,
                }
                if c.came.len() > 1 << 20 {
                    return false;
                }
            }
            while let Some(i) = c.came.iter().position(|b| *b == b'\n') {
                lines.push(c.came.drain(..=i).collect());
            }
            true
        });
        let mut change = self.all.len() != before;
        while let Ok((line, _)) = self.door.accept() {
            if line.set_nonblocking(true).is_ok() {
                self.all.push(Client { line, came: vec![], goes: vec![] });
                change = true;
            }
        }
        (lines, change)
    }
}
