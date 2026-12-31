// SPDX-License-Identifier: GPL-3.0-or-later
//! Says which of our files have changed (inotify), so that nobody has to look.

use crate::files;
use std::collections::HashMap;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub struct Changed { pub apps: bool, pub recent: bool, pub wishes: bool, pub sound: bool }

#[derive(Clone, Copy, PartialEq)]
enum Of { Apps, Config, Data, Sound }

pub struct Watch { fd: i32, of: HashMap<i32, Of> }

impl Watch {
    pub fn new() -> Watch {
        // SAFETY: no pointers
        let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
        let mut w = Watch { fd, of: HashMap::new() };
        w.look();
        w
    }
    pub fn fd(&self) -> i32 { self.fd }

    /// Again after every change: folders come and go. One that is watched already stays as it is
    pub fn look(&mut self) {
        self.add(&files::data(), Of::Data);
        for d in files::config_dirs() { self.add(&d, Of::Config) }
        for d in files::data_dirs() { self.tree(&d.join("applications"), 0) }
        if let Some(r) = std::env::var_os("XDG_RUNTIME_DIR") { self.add(&PathBuf::from(r).join("pulse"), Of::Sound) }
    }
    fn tree(&mut self, d: &Path, deep: u8) {
        self.add(d, Of::Apps);
        for f in std::fs::read_dir(d).into_iter().flatten().flatten().filter(|_| deep < 5) {
            if f.file_type().is_ok_and(|t| t.is_dir()) { self.tree(&f.path(), deep + 1) }
        }
    }
    fn add(&mut self, d: &Path, of: Of) {
        let Ok(p) = std::ffi::CString::new(d.as_os_str().as_bytes()) else { return };
        // SAFETY: a text with its end
        let n = unsafe { libc::inotify_add_watch(self.fd, p.as_ptr(), libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_MOVED_FROM | libc::IN_DELETE | libc::IN_CREATE | libc::IN_ONLYDIR) };
        if n >= 0 { self.of.insert(n, of); }
    }

    pub fn hear(&mut self) -> Changed {
        let (mut c, mut b) = (Changed::default(), [0u8; 8192]);
        loop {
            // SAFETY: at most what fits
            let n = unsafe { libc::read(self.fd, b.as_mut_ptr().cast(), b.len()) };
            let Some(mut l) = usize::try_from(n).ok().filter(|n| *n > 0).map(|n| &b[..n]) else { return c };
            while let Some(h) = l.get(..16) {
                let n = |i: usize| u32::from_ne_bytes([h[i], h[i + 1], h[i + 2], h[i + 3]]);
                let (who, what, long) = (n(0) as i32, n(4), n(12) as usize);
                let name = l.get(16..16 + long).unwrap_or_default();
                let name = std::str::from_utf8(name.split(|b| *b == 0).next().unwrap_or_default()).unwrap_or_default();
                l = l.get(16 + long..).unwrap_or_default();
                if what & libc::IN_Q_OVERFLOW != 0 { return Changed { apps: true, recent: true, wishes: true, sound: false } }
                if what & libc::IN_IGNORED != 0 { self.of.remove(&who); continue }
                // a new file is only interesting when it has been written
                let made = what & libc::IN_CREATE != 0 && what & libc::IN_ISDIR == 0;
                match self.of.get(&who) {
                    Some(Of::Sound) => c.sound |= name == "native",
                    _ if made => {}
                    Some(Of::Apps) => c.apps |= name.ends_with(".desktop") || name.ends_with("mimeapps.list") || name == "mimeinfo.cache" || what & libc::IN_ISDIR != 0,
                    Some(Of::Data) => { c.recent |= name == "recently-used.xbel" || name == "user-places.xbel"; c.apps |= name == "applications" }
                    Some(Of::Config) => {
                        c.wishes |= name == "plasmanotifyrc" || name == "taskmanagerrulesrc";
                        c.recent |= name == "kactivitymanagerd-pluginsrc";
                        c.apps |= name.ends_with("mimeapps.list") || name == "kdeglobals";
                    }
                    None => {}
                }
            }
        }
    }
}
