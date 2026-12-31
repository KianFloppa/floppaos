// SPDX-License-Identifier: GPL-3.0-or-later
//! Our cores (windows, tray): programs of their own that say one line of JSON for every change. One that ends is started again.
use serde_json::Value;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub struct Core { program: String, child: Option<Child>, rest: Vec<u8>, pub again: Option<Instant>, failed: u32 }

impl Core {
    pub fn new(program: &str, var: &str) -> Core { let mut c = Core { program: std::env::var(var).unwrap_or(program.into()), child: None, rest: vec![], again: None, failed: 0 }; c.start(); c }
    pub fn start(&mut self) {
        self.again = None;
        self.rest.clear();
        match Command::new(&self.program).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn() {
            Ok(c) => {
                // SAFETY: only a flag of our own end
                unsafe { let fd = c.stdout.as_ref().map_or(-1, |o| o.as_raw_fd()); libc::fcntl(fd, libc::F_SETFL, libc::fcntl(fd, libc::F_GETFL) | libc::O_NONBLOCK); }
                self.child = Some(c);
            }
            Err(e) => { eprintln!("shell: {}: {e}", self.program); self.ended() }
        }
    }
    fn ended(&mut self) {
        if let Some(mut c) = self.child.take() { let _ = c.kill(); let _ = c.wait(); }
        self.failed += 1;
        self.again = Some(Instant::now() + Duration::from_millis(if self.failed < 4 { 200 } else { 5000 }));
    }
    pub fn fd(&self) -> i32 { self.child.as_ref().and_then(|c| c.stdout.as_ref()).map_or(-1, |o| o.as_raw_fd()) }
    pub fn tell(&mut self, v: &Value) {
        let Some(i) = self.child.as_mut().and_then(|c| c.stdin.as_mut()) else { return };
        if i.write_all(format!("{v}\n").as_bytes()).is_err() { self.ended() }
    }
    /// All whole lines that have come
    pub fn hear(&mut self) -> Vec<Value> {
        let mut b = [0; 32768];
        loop {
            let Some(o) = self.child.as_mut().and_then(|c| c.stdout.as_mut()) else { break };
            match o.read(&mut b) {
                Ok(0) => { self.ended(); break }
                Ok(n) => { self.failed = 0; self.rest.extend_from_slice(&b[..n]) }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => { if e.kind() != std::io::ErrorKind::WouldBlock { self.ended() } break }
            }
        }
        let Some(end) = self.rest.iter().rposition(|b| *b == b'\n') else { return vec![] };
        let l = self.rest.drain(..=end).collect::<Vec<_>>();
        l.split(|b| *b == b'\n').filter_map(|l| serde_json::from_slice(l).ok()).collect()
    }
}
