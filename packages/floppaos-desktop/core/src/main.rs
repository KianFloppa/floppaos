// SPDX-License-Identifier: GPL-3.0-or-later
//! The icons on the desktop: which files there are, in which order, and where each one lies. Watches the folder with inotify and sleeps until something
//! happens in it. What it is told, one list each (V: a desktop, one for every screen; KEY: a file, see files.rs):
//!
//!   ["view",V,{...}]                    a desktop with its settings (View::new), again whenever one of them is another
//!   ["gone",V]
//!   ["screens",[URL,SCREEN,ACTIVITY,...],[...]]   on which screen each icon lies: KDE's lists "screenMapping" and "itemsOnDisabledScreens"
//!   ["move",V,[[KEY,COL,ROW],...]]      icons were dragged
//!   ["take",V,[KEY,...],COL,ROW]        files that come from elsewhere (another screen, an app, just made) belong here
//!   ["rename",V,KEY,NAME]               only for names that Qt cannot read (no UTF-8). Never over another file
//!   ["again"]                           reads everything again
//!
//! What it says: "items" (everything that lies on one desktop), "keep" (the places, to be written into the settings), "screens" (that list),
//! "sort" (icons were dragged: from now on they lie as the user puts them), "wrong" (a sentence for the user).

mod files;
mod place;

use files::{Folder, Want};
use place::{Book, Grid, Places};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::ffi::{CString, OsStr, OsString};
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Files often come many at once: they are shown together when it was quiet for a moment, or when it has gone on for a while
const QUIET: Duration = Duration::from_millis(40);
const LONGEST: Duration = Duration::from_millis(250);

struct View {
    screen: i64, activity: String, base: String, folder: PathBuf, size: String, grid: Grid, want: Want,
    book: Book, own: Places, now: Places, said: String,
}

impl View {
    /// None: a folder that is not on this PC. That is for KDE's part
    fn new(o: &Value, old: Option<View>) -> Option<View> {
        let (n, t, b) = (|k: &str| o[k].as_i64().unwrap_or(0), |k: &str| o[k].as_str().unwrap_or("").to_string(), |k: &str| o[k] == true);
        let url = t("url");
        let (base, folder) = if url.is_empty() || url.starts_with("desktop:") { ("desktop:/".into(), files::desktop()) } else {
            let p = url.strip_prefix("file://").unwrap_or(&url);
            if !p.starts_with('/') { return None }
            // the address of the folder comes with %XX
            let p: PathBuf = p.split('/').filter(|p| !p.is_empty()).map(files::name).try_fold(PathBuf::from("/"), |a, p| Some(a.join(p?)))?;
            (format!("{}/", url.trim_end_matches('/')), p)
        };
        let grid = Grid::new(n("cols"), n("rows"), b("columns"));
        let want = Want { sort: n("sort").max(0), down: b("desc"), dirs_first: b("dirsFirst"), hidden: b("hidden"), filter: n("filter"), pattern: t("pattern") };
        let mut v = View { screen: n("screen"), activity: t("activity"), base, folder, size: t("size"), grid, want, book: Book::default(), own: Places::new(), now: Places::new(), said: String::new() };
        match old {
            // we know the places better than the settings do: they are written a moment later. Unless somebody else wrote them
            Some(x) if x.folder == v.folder && !b("fresh") => {
                let same = x.size == v.size && x.grid.columns == v.grid.columns;
                v.book = x.book;
                v.own = if same { x.own } else { v.book.places(&v.size, v.grid.columns) };
                v.said = x.said;
            }
            _ => { v.book = Book::read(&t("positions"), &t("last")); v.own = v.book.places(&v.size, v.grid.columns) }
        }
        Some(v)
    }
}

struct Core {
    ino: i32,
    watches: HashMap<i32, PathBuf>,
    folders: BTreeMap<PathBuf, Folder>,
    views: BTreeMap<i64, View>,
    /// (address, activity): screen
    screens: BTreeMap<(String, String), i64>,
    /// files that are on their way to a place: they may not be there yet when we hear of it
    coming: Vec<(PathBuf, OsString, i64, (i64, i64), Instant)>,
    /// the first half of a new name
    left: Option<(u32, PathBuf, OsString)>,
    dirty: Option<(Instant, Instant)>,
}

fn tell(v: Value) {
    let mut o = std::io::stdout().lock();
    if writeln!(o, "{v}").and_then(|_| o.flush()).is_err() { std::process::exit(0) } // nobody listens any more
}

impl Core {
    fn watch(&mut self, dir: &PathBuf) {
        // a place that goes away and comes back must be seen: while it is not there its parent is watched
        let there = dir.is_dir();
        let Some(p) = (if there { Some(dir.as_path()) } else { dir.ancestors().skip(1).find(|p| p.is_dir()) }) else { return };
        let mask = libc::IN_ONLYDIR | if there { libc::IN_CREATE | libc::IN_DELETE | libc::IN_MOVED_FROM | libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE | libc::IN_ATTRIB | libc::IN_DELETE_SELF | libc::IN_MOVE_SELF } else { libc::IN_CREATE | libc::IN_MOVED_TO | libc::IN_DELETE_SELF | libc::IN_MOVE_SELF };
        let Ok(c) = CString::new(p.as_os_str().as_bytes()) else { return };
        // SAFETY: a valid descriptor and a text that ends with 0
        let wd = unsafe { libc::inotify_add_watch(self.ino, c.as_ptr(), mask) };
        if wd >= 0 { self.watches.insert(wd, dir.clone()); }
    }
    fn unwatch(&mut self, dir: &PathBuf) {
        for wd in self.watches.iter().filter(|w| w.1 == dir).map(|w| *w.0).collect::<Vec<_>>() {
            self.watches.remove(&wd);
            // SAFETY: at worst it is gone already
            unsafe { libc::inotify_rm_watch(self.ino, wd) };
        }
    }
    /// Watches first and reads then: what comes in between is seen twice, not never
    fn load(&mut self, dir: &PathBuf) {
        self.unwatch(dir);
        self.watch(dir);
        self.folders.insert(dir.clone(), Folder::read(dir.clone()));
        self.touch();
    }
    fn touch(&mut self) {
        let n = Instant::now();
        self.dirty = Some((self.dirty.map_or(n, |d| d.0), n));
    }
    fn due(&self) -> Option<Duration> { self.dirty.map(|(first, last)| (last + QUIET).min(first + LONGEST).saturating_duration_since(Instant::now())) }

    fn events(&mut self) {
        #[repr(align(8))]
        struct Room([u8; 16384]);
        let mut b = Room([0; 16384]);
        loop {
            // SAFETY: reads at most what fits
            let n = unsafe { libc::read(self.ino, b.0.as_mut_ptr().cast(), b.0.len()) };
            if n <= 0 { return }
            let (mut at, n) = (0, n as usize);
            let head = size_of::<libc::inotify_event>();
            while at + head <= n {
                // SAFETY: the kernel writes whole events, and the room is aligned for them
                let e = unsafe { &*b.0.as_ptr().add(at).cast::<libc::inotify_event>() };
                let name = &b.0[at + head..at + head + e.len as usize];
                let name = OsStr::from_bytes(&name[..name.iter().position(|c| *c == 0).unwrap_or(name.len())]).to_os_string();
                at += head + e.len as usize;
                self.event(e.wd, e.mask, e.cookie, name);
            }
        }
    }
    fn event(&mut self, wd: i32, mask: u32, cookie: u32, name: OsString) {
        if mask & libc::IN_Q_OVERFLOW != 0 { // so many that the kernel lost some
            for d in self.folders.keys().cloned().collect::<Vec<_>>() { self.load(&d) }
            return;
        }
        let Some(dir) = self.watches.get(&wd).cloned() else { return };
        if mask & libc::IN_IGNORED != 0 { self.watches.remove(&wd); }
        let here = self.folders.get(&dir).is_some_and(|f| f.there);
        if mask & (libc::IN_DELETE_SELF | libc::IN_MOVE_SELF | libc::IN_IGNORED | libc::IN_UNMOUNT) != 0 || !here {
            // the folder itself went or came
            if here || dir.is_dir() || mask & (libc::IN_DELETE_SELF | libc::IN_MOVE_SELF) != 0 || mask & libc::IN_CREATE != 0 { self.load(&dir) }
            return;
        }
        if name.is_empty() { return }
        if mask & libc::IN_MOVED_FROM != 0 { self.left = Some((cookie, dir.clone(), name.clone())) }
        if mask & libc::IN_MOVED_TO != 0 && let Some((_, _, old)) = self.left.take_if(|l| l.0 == cookie && l.1 == dir) { self.renamed(&dir, &old, &name) }
        if self.folders.get_mut(&dir).is_some_and(|f| f.again(&name)) { self.touch() }
    }
    /// The same file with another name stays where it is
    fn renamed(&mut self, dir: &PathBuf, old: &OsStr, new: &OsString) {
        let mut screens = false;
        for v in self.views.values_mut().filter(|v| v.folder == *dir) {
            // saved over a file that was there (that is how most apps save): that one's place
            if v.own.contains_key(new) && v.now.contains_key(new) { continue }
            if let Some(c) = v.own.get(old).copied() { v.own.insert(new.clone(), c); v.own.remove(old); v.said.push('!') }
            let k = |n: &OsStr| (format!("{}{}", v.base, files::kde(n)), v.activity.clone());
            if let Some(s) = self.screens.remove(&k(old)) { self.screens.insert(k(new), s); screens = true }
        }
        if screens { self.say_screens() }
    }

    fn say_screens(&self) { tell(json!({"type": "screens", "list": self.screens.iter().flat_map(|((u, a), s)| [u.clone(), s.to_string(), a.clone()]).collect::<Vec<_>>()})) }

    /// On which desktop a file lies: the one it was put on, if its screen is there, or the first one
    fn on(&self, v: &View, name: &OsStr) -> i64 {
        let all = || self.views.values().filter(|x| x.folder == v.folder && x.activity == v.activity).map(|x| x.screen);
        match self.screens.get(&(format!("{}{}", v.base, files::kde(name)), v.activity.clone())) {
            Some(s) if all().any(|x| x == *s) => *s,
            _ => all().min().unwrap_or(v.screen),
        }
    }

    fn say(&mut self) {
        self.dirty = None;
        // what was on its way and is there now
        let now = Instant::now();
        let (come, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.coming).into_iter().partition(|c| self.folders.get(&c.0).is_some_and(|f| f.all.contains_key(&c.1)));
        self.coming = wait.into_iter().filter(|c| now.duration_since(c.4) < Duration::from_secs(600)).collect();
        for (_, name, v, at, _) in come { self.settle(v, vec![name], at) }
        for id in self.views.keys().copied().collect::<Vec<_>>() { self.say_view(id) }
    }
    fn say_view(&mut self, id: i64) {
        let Some(v) = self.views.get(&id) else { return };
        let Some(folder) = self.folders.get(&v.folder) else { return };
        let mut l: Vec<_> = folder.all.iter().filter(|(n, _)| v.want.shows(n) && self.on(v, n) == v.screen).collect();
        l.sort_by(|a, b| v.want.order(*a, *b));
        let order: Vec<OsString> = l.iter().map(|x| x.0.clone()).collect();
        let v = self.views.get_mut(&id).expect("it was there");
        let mut keep = v.said.ends_with('!');
        if v.want.sort > 0 { v.now = v.grid.row(&order) } else {
            let (now, new) = v.grid.put(&order, &mut v.own);
            v.now = now;
            keep |= new;
        }
        let items: Vec<Value> = l.iter().map(|(n, f)| {
            let c = v.now[*n];
            json!({"key": files::key(n), "name": n.to_string_lossy(), "odd": n.to_str().is_none(), "title": f.title, "icon": f.icon, "kind": f.kind, "url": f.url, "dir": f.dir, "link": f.link, "broken": f.broken, "size": f.size, "time": f.time, "col": c.0, "row": c.1})
        }).collect();
        let (cols, rows) = v.now.values().fold((v.grid.cols, v.grid.rows), |a, c| (a.0.max(c.0 + 1), a.1.max(c.1 + 1)));
        let line = json!({"type": "items", "view": id, "path": v.folder.to_string_lossy(), "there": folder.there, "cols": cols, "rows": rows, "items": items});
        let text = line.to_string();
        if keep { self.keep(id) }
        let v = self.views.get_mut(&id).expect("it was there");
        if v.said != text { tell(line); v.said = text }
    }
    fn keep(&mut self, id: i64) {
        let Some(v) = self.views.get_mut(&id) else { return };
        let there = |n: &OsStr| self.folders.get(&v.folder).is_some_and(|f| f.all.contains_key(n));
        // while the folder is away every file would count as gone
        if !self.folders.get(&v.folder).is_some_and(|f| f.there) || v.size.is_empty() { return }
        let text = v.book.write(&v.size, &v.base, v.grid, &v.own, there);
        tell(json!({"type": "keep", "view": id, "positions": text, "last": v.size}));
    }

    /// Puts files that are there on a desktop, from this cell on
    fn settle(&mut self, id: i64, names: Vec<OsString>, at: (i64, i64)) {
        let Some(v) = self.views.get(&id) else { return };
        let (screen, activity, base) = (v.screen, v.activity.clone(), v.base.clone());
        let mut other = false;
        for n in &names {
            let k = (format!("{base}{}", files::kde(n)), activity.clone());
            other |= self.screens.insert(k, screen) != Some(screen);
        }
        // the way icons that are put down go on: to the right, or down
        let v = self.views.get_mut(&id).expect("it was there");
        let g = v.grid;
        let moved: Vec<_> = names.into_iter().enumerate().map(|(n, f)| (f, if g.columns { (at.0, at.1 + n as i64) } else { (at.0 + n as i64, at.1) })).collect();
        g.drop_at(&v.now, &moved, &mut v.own);
        for (f, _) in &moved { if let Some(c) = v.own.get(f) { v.now.insert(f.clone(), *c); } }
        if v.want.sort == 0 { v.said.push('!') }
        if other { self.say_screens() }
        self.touch();
    }

    fn order(&mut self, line: &[u8]) {
        let Ok(Value::Array(a)) = serde_json::from_slice(line) else { return };
        let (num, text) = (|n: usize| a.get(n).and_then(Value::as_i64).unwrap_or(-1), |n: usize| a.get(n).and_then(Value::as_str).unwrap_or(""));
        let names = |v: Option<&Value>| v.and_then(Value::as_array).into_iter().flatten().filter_map(|k| files::name(k.as_str()?)).collect::<Vec<_>>();
        let id = num(1);
        match text(0) {
            "view" => {
                let old = self.views.remove(&id);
                let before = old.as_ref().map(|v| v.folder.clone());
                let Some(v) = a.get(2).and_then(|o| View::new(o, old)) else {
                    return tell(json!({"type": "wrong", "view": id, "elsewhere": true, "text": "This folder is not on this PC."}));
                };
                let dir = v.folder.clone();
                self.views.insert(id, v);
                if !self.folders.contains_key(&dir) { self.load(&dir) }
                if let Some(b) = before.filter(|b| *b != dir) { self.leave(&b) }
                self.say();
            }
            "gone" => if let Some(v) = self.views.remove(&id) { self.leave(&v.folder); self.say() },
            "screens" => {
                let read = |t: &str| -> Option<String> { let (d, n) = t.rsplit_once('/')?; Some(format!("{d}/{}", files::kde(&files::name(n)?))) };
                let l = |n: usize| a.get(n).and_then(Value::as_array).map(|l| l.iter().map(|v| v.as_str().map_or_else(|| v.to_string(), String::from)).collect::<Vec<_>>()).unwrap_or_default();
                // screens that were not there: screen, activity, how many, that many addresses
                let off = l(2);
                let mut i = 0;
                while i + 2 < off.len() {
                    let (Ok(s), Ok(n)) = (off[i].parse::<i64>(), off[i + 2].parse::<usize>()) else { break };
                    for u in off.iter().skip(i + 3).take(n).filter_map(|u| read(u)) { self.screens.insert((u, off[i + 1].clone()), s); }
                    i += 3 + n;
                }
                for c in l(1).chunks_exact(3) { if let (Some(u), Ok(s)) = (read(&c[0]), c[1].parse()) { self.screens.insert((u, c[2].clone()), s); } }
                self.say();
            }
            "move" => {
                let l: Vec<(OsString, (i64, i64))> = a.get(2).and_then(Value::as_array).into_iter().flatten().filter_map(|m| Some((files::name(m[0].as_str()?)?, (m[1].as_i64()?, m[2].as_i64()?)))).collect();
                let Some(v) = self.views.get_mut(&id) else { return };
                let l: Vec<_> = l.into_iter().filter(|m| v.now.contains_key(&m.0)).collect();
                if l.is_empty() { return }
                if v.want.sort > 0 {
                    // they were in order until now: all stay where they are, except the ones that were moved
                    v.own.extend(v.now.clone());
                    v.want.sort = 0;
                    tell(json!({"type": "sort", "view": id, "mode": 0}));
                }
                let now = v.now.clone();
                v.grid.drop_at(&now, &l, &mut v.own);
                v.said.push('!');
                self.say();
            }
            "take" => {
                let Some(v) = self.views.get(&id) else { return };
                let (dir, at) = (v.folder.clone(), (num(3).max(0), num(4).max(0)));
                let (there, wait): (Vec<_>, Vec<_>) = names(a.get(2)).into_iter().partition(|n| self.folders.get(&dir).is_some_and(|f| f.all.contains_key(n)));
                self.coming.extend(wait.into_iter().map(|n| (dir.clone(), n, id, at, Instant::now())));
                if !there.is_empty() { self.settle(id, there, at); self.say() }
            }
            "rename" => {
                let (Some(v), Some(old)) = (self.views.get(&id), files::name(text(2))) else { return };
                let new = text(3);
                let wrong = if new.is_empty() || new == "." || new == ".." || new.contains(['/', '\0']) { Some("This is no name for a file.".to_string()) } else {
                    let c = |n: &OsStr| CString::new(v.folder.join(n).as_os_str().as_bytes()).ok();
                    match (c(&old), c(OsStr::new(new))) {
                        // SAFETY: two texts that end with 0. The kernel itself refuses when the new name is taken
                        (Some(a), Some(b)) => if unsafe { libc::renameat2(libc::AT_FDCWD, a.as_ptr(), libc::AT_FDCWD, b.as_ptr(), libc::RENAME_NOREPLACE) } == 0 { None } else {
                            let e = std::io::Error::last_os_error();
                            Some(match e.raw_os_error() { Some(libc::EEXIST) => format!("There is already a file with the name \"{new}\"."), Some(libc::ENAMETOOLONG) => "This name is too long.".into(), _ => format!("It could not get this name: {e}") })
                        },
                        _ => Some("This is no name for a file.".into()),
                    }
                };
                if let Some(t) = wrong { tell(json!({"type": "wrong", "view": id, "text": t})) }
            }
            "again" => { for d in self.folders.keys().cloned().collect::<Vec<_>>() { self.load(&d) } for v in self.views.values_mut() { v.said.clear() } self.say() }
            _ => {}
        }
    }
    fn leave(&mut self, dir: &PathBuf) {
        if self.views.values().any(|v| v.folder == *dir) { return }
        self.unwatch(dir);
        self.folders.remove(dir);
    }
}

fn main() {
    // SAFETY: only makes a descriptor
    let ino = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
    if ino < 0 { eprintln!("desktop: no inotify"); std::process::exit(3) }
    let mut c = Core { ino, watches: HashMap::new(), folders: BTreeMap::new(), views: BTreeMap::new(), screens: BTreeMap::new(), coming: vec![], left: None, dirty: None };
    let mut rest: Vec<u8> = vec![];
    loop {
        if c.due() == Some(Duration::ZERO) { c.say() }
        let wait = c.due().map_or(-1, |d| d.as_millis() as i32 + 1);
        let mut p = [0, ino].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
        // SAFETY: two entries, and the kernel only writes to "revents"
        if unsafe { libc::poll(p.as_mut_ptr(), 2, wait) } <= 0 { continue }
        if p[1].revents != 0 { c.events() }
        if p[0].revents != 0 {
            let mut b = [0; 16384];
            // SAFETY: reads at most what fits. Not Rust's stdin: that one keeps lines in a buffer of its own, where poll cannot see them
            match unsafe { libc::read(0, b.as_mut_ptr().cast(), b.len()) } {
                n if n > 0 => {
                    rest.extend_from_slice(&b[..n as usize]);
                    while let Some(i) = rest.iter().position(|b| *b == b'\n') {
                        let line: Vec<u8> = rest.drain(..=i).collect();
                        c.order(&line);
                    }
                }
                _ => std::process::exit(0), // the desktop is gone
            }
        }
    }
}
