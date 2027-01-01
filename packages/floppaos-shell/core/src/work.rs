// SPDX-License-Identifier: GPL-3.0-or-later
//! The work on files. Rules: nothing is ever replaced, nothing is deleted for good without a question, everything else can be undone.
//! What is quick is done here. What takes long or needs a question (a name that is taken, another disk) does KDE's "kioclient", which shows how far it is.
use crate::files;
use std::ffi::{CString, OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How { Move, Copy, Link }
/// What can be taken back
#[derive(Debug)]
enum Did { Moved(Vec<(PathBuf, PathBuf)>), Made(Vec<PathBuf>), Trashed(Vec<(PathBuf, PathBuf, PathBuf)>) }
#[derive(Default)]
pub struct Work { did: Vec<(&'static str, Did)> }

fn c(p: &Path) -> Option<CString> { CString::new(p.as_os_str().as_bytes()).ok() }
/// Another name or place on the same disk. Never over something that is there: the kernel itself refuses
fn shift(from: &Path, to: &Path) -> std::io::Result<()> {
    let (Some(a), Some(b)) = (c(from), c(to)) else { return Err(std::io::ErrorKind::InvalidInput.into()) };
    // SAFETY: two texts that end with 0
    if unsafe { libc::renameat2(libc::AT_FDCWD, a.as_ptr(), libc::AT_FDCWD, b.as_ptr(), libc::RENAME_NOREPLACE) } == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}
pub fn taken(p: &Path) -> bool { p.symlink_metadata().is_ok() }
/// "a.txt", "a (1).txt", "a (2).txt": the first that is free
pub fn free(dir: &Path, name: &OsStr) -> PathBuf {
    if !taken(&dir.join(name)) { return dir.join(name) }
    let n = name.to_string_lossy();
    let (a, b) = match n.rfind('.').filter(|i| *i > 0) { Some(i) => n.split_at(i), None => (&*n, "") };
    (1..).map(|i| dir.join(format!("{a} ({i}){b}"))).find(|p| !taken(p)).expect("one is free")
}
fn kio(what: &str, l: &[PathBuf], to: Option<String>) -> Result<(), String> {
    let p = std::env::var("FLOPPAOS_KIOCLIENT").unwrap_or("kioclient".into());
    let mut c = Command::new(&p);
    c.arg(what).args(l.iter().map(|f| files::to_url(&f.to_string_lossy()))).args(to).stdin(Stdio::null()).stdout(Stdio::null());
    match c.spawn() { Ok(mut p) => { std::thread::spawn(move || p.wait()); Ok(()) } Err(e) => Err(format!("{p} could not be started: {e}")) }
}
/// The same disk?
fn disk(p: &Path) -> Option<u64> { p.symlink_metadata().ok().map(|m| m.dev()) }

fn bin() -> PathBuf { files::data().join("Trash") }
/// The time as the trash wants it
fn when() -> String {
    // SAFETY: both live until the call is over
    unsafe { let t = libc::time(std::ptr::null_mut()); let mut m = std::mem::zeroed(); libc::localtime_r(&t, &mut m); format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", m.tm_year + 1900, m.tm_mon + 1, m.tm_mday, m.tm_hour, m.tm_min, m.tm_sec) }
}
fn bin_one(f: &Path) -> std::io::Result<(PathBuf, PathBuf, PathBuf)> {
    let b = bin();
    for d in ["files", "info"] { std::fs::DirBuilder::new().recursive(true).mode(0o700).create(b.join(d))? }
    let name = f.file_name().ok_or(std::io::ErrorKind::InvalidInput)?;
    let text = format!("[Trash Info]\nPath={}\nDeletionDate={}\n", files::to_url(&f.to_string_lossy()).trim_start_matches("file://"), when());
    for i in 0..10_000 {
        let n: OsString = if i == 0 { name.into() } else { let n = name.to_string_lossy(); let (a, e) = match n.rfind('.').filter(|i| *i > 0) { Some(i) => n.split_at(i), None => (&*n, "") }; format!("{a} {i}{e}").into() };
        let mut info = n.clone();
        info.push(".trashinfo");
        let (info, to) = (b.join("info").join(info), b.join("files").join(&n));
        // the note comes first: it reserves the name
        match std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&info) {
            Ok(mut o) => match std::io::Write::write_all(&mut o, text.as_bytes()).and_then(|()| shift(f, &to)) {
                Ok(()) => return Ok((to, info, f.into())),
                Err(e) => { let _ = std::fs::remove_file(&info); if e.kind() != std::io::ErrorKind::AlreadyExists { return Err(e) } }
            },
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

impl Work {
    fn keep(&mut self, what: &'static str, d: Did) {
        if match &d { Did::Moved(l) => l.is_empty(), Did::Made(l) => l.is_empty(), Did::Trashed(l) => l.is_empty() } { return }
        self.did.push((what, d));
        if self.did.len() > 50 { self.did.remove(0); }
    }
    /// What "Undo" would take back
    pub fn last(&self) -> Option<&'static str> { self.did.last().map(|d| d.0) }

    pub fn rename(&mut self, f: &Path, name: &str) -> Result<(), String> {
        if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\0']) { return Err("This is no name for a file.".into()) }
        let to = f.with_file_name(name);
        if to == f { return Ok(()) }
        shift(f, &to).map_err(|e| match e.raw_os_error() { Some(libc::EEXIST) => format!("There is already a file with the name \"{name}\"."), Some(libc::ENAMETOOLONG) => "This name is too long.".into(), _ => format!("It could not get this name: {e}") })?;
        self.keep("the new name", Did::Moved(vec![(f.into(), to)]));
        Ok(())
    }
    pub fn folder(&mut self, dir: &Path) -> Result<PathBuf, String> {
        let p = free(dir, OsStr::new("New folder"));
        std::fs::create_dir(&p).map_err(|e| e.to_string())?;
        self.keep("the new folder", Did::Made(vec![p.clone()]));
        Ok(p)
    }
    /// like: one of the user's templates
    pub fn file(&mut self, dir: &Path, like: Option<&Path>) -> Result<PathBuf, String> {
        let p = free(dir, like.and_then(Path::file_name).unwrap_or(OsStr::new("New text file.txt")));
        let mut to = std::fs::OpenOptions::new().write(true).create_new(true).open(&p).map_err(|e| e.to_string())?;
        if let Some(l) = like { std::fs::File::open(l).and_then(|mut f| std::io::copy(&mut f, &mut to)).map_err(|e| e.to_string())?; }
        self.keep("the new file", Did::Made(vec![p.clone()]));
        Ok(p)
    }
    pub fn trash(&mut self, l: &[PathBuf]) -> Result<(), String> {
        let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(bin());
        let home = disk(&bin());
        let (near, far): (Vec<_>, Vec<_>) = l.iter().cloned().partition(|f| disk(f) == home);
        let (mut did, mut wrong) = (vec![], None);
        for f in near { match bin_one(&f) { Ok(d) => did.push(d), Err(e) => wrong = Some(format!("{} could not go to the trash: {e}", f.file_name().unwrap_or_default().to_string_lossy())) } }
        self.keep("moving to the trash", Did::Trashed(did));
        if !far.is_empty() { kio("move", &far, Some("trash:/".into()))? }
        wrong.map_or(Ok(()), Err)
    }
    /// Gives back the names that they have there
    pub fn bring(&mut self, l: &[PathBuf], dir: &Path, how: How) -> Result<Vec<OsString>, String> {
        let l: Vec<PathBuf> = l.iter().filter(|f| taken(f)).cloned().collect();
        if l.is_empty() { return Err("These files are not there any more.".into()) }
        if let Some(f) = l.iter().find(|f| dir.starts_with(f) && f.is_dir()) { return Err(format!("A folder cannot go into itself: {}", f.file_name().unwrap_or_default().to_string_lossy())) }
        let (mut names, mut did, mut made, mut rest) = (vec![], vec![], vec![], vec![]);
        let to_disk = disk(dir);
        let mut size = 0;
        for f in &l {
            let Some(n) = f.file_name() else { continue };
            let (to, here) = (dir.join(n), f.parent() == Some(dir));
            names.push(n.to_os_string());
            let m = f.symlink_metadata().map_err(|e| e.to_string())?;
            size += m.len();
            match how {
                How::Move if here => {}
                How::Move => match if taken(&to) || disk(f) != to_disk { Err(()) } else { shift(f, &to).map_err(|_| ()) } { Ok(()) => did.push((f.clone(), to)), Err(()) => rest.push(f.clone()) },
                How::Link => { let to = free(dir, n); std::os::unix::fs::symlink(f, &to).map_err(|e| e.to_string())?; names.pop(); names.extend(to.file_name().map(OsStr::to_os_string)); made.push(to) }
                // small ones at once; another name when it stays in its folder
                How::Copy if m.is_file() && size < 32 << 20 && (here || !taken(&to)) => {
                    let to = free(dir, n);
                    copy(f, &to).map_err(|e| format!("{} could not be copied: {e}", n.to_string_lossy()))?;
                    names.pop();
                    names.extend(to.file_name().map(OsStr::to_os_string));
                    made.push(to);
                }
                How::Copy if here => { let to = free(dir, n); names.pop(); names.extend(to.file_name().map(OsStr::to_os_string)); kio("copy", &[f.clone()], Some(files::to_url(&to.to_string_lossy())))? }
                How::Copy => rest.push(f.clone()),
            }
        }
        self.keep("moving", Did::Moved(did));
        self.keep(if how == How::Link { "the link" } else { "copying" }, Did::Made(made));
        if !rest.is_empty() { kio(if how == How::Move { "move" } else { "copy" }, &rest, Some(files::to_url(&dir.to_string_lossy())))? }
        Ok(names)
    }
    pub fn undo(&mut self) -> Result<(), String> {
        let Some((_, d)) = self.did.pop() else { return Ok(()) };
        let mut wrong = None;
        let mut say = |p: &Path, e: std::io::Error| wrong = Some(format!("{} could not go back: {}", p.file_name().unwrap_or_default().to_string_lossy(), if e.raw_os_error() == Some(libc::EEXIST) { "something else has its name now".into() } else { e.to_string() }));
        match d {
            Did::Moved(l) => for (from, to) in l { if let Err(e) = shift(&to, &from) { say(&from, e) } },
            // what was made goes to the trash, not away: somebody may have written into it
            Did::Made(l) => for p in l { if taken(&p) && let Err(e) = bin_one(&p) { say(&p, e) } },
            Did::Trashed(l) => for (file, info, old) in l { match shift(&file, &old) { Ok(()) => { let _ = std::fs::remove_file(info); } Err(e) => say(&old, e) } },
        }
        wrong.map_or(Ok(()), Err)
    }
}
fn copy(f: &Path, to: &Path) -> std::io::Result<()> {
    let mut a = std::fs::File::open(f)?;
    let m = a.metadata()?;
    let mut b = std::fs::OpenOptions::new().write(true).create_new(true).mode(m.permissions().mode() & 0o777).open(to)?;
    std::io::copy(&mut a, &mut b)?;
    if let Ok(t) = m.modified() { let _ = b.set_modified(t); }
    Ok(())
}
/// For good. Only after a question
pub fn erase(l: Vec<PathBuf>) {
    std::thread::spawn(move || for f in l {
        let r = if f.symlink_metadata().is_ok_and(|m| m.is_dir()) { std::fs::remove_dir_all(&f) } else { std::fs::remove_file(&f) };
        if let Err(e) = r { eprintln!("shell: {}: {e}", f.display()) }
    });
}
pub fn empty_bin() { erase_bin(&bin()) }
fn erase_bin(b: &Path) { erase(["files", "info"].iter().filter_map(|d| std::fs::read_dir(b.join(d)).ok()).flatten().flatten().map(|e| e.path()).chain([b.join("directorysizes")].into_iter().filter(|p| p.exists())).collect()) }
pub fn properties(l: &[PathBuf]) -> Result<(), String> { for f in l.iter().take(8) { kio("openProperties", &[f.clone()], None)? } Ok(()) }

// ---- the clipboard

pub const LIST: &str = "text/uri-list";
pub const CUT: &str = "application/x-kde-cutselection";
pub const GNOME: &str = "x-special/gnome-copied-files";
pub fn say(l: &[PathBuf], kind: &str, cut: bool) -> String {
    let urls = l.iter().map(|f| files::to_url(&f.to_string_lossy()));
    match kind {
        LIST => urls.map(|u| u + "\r\n").collect(),
        CUT => if cut { "1" } else { "0" }.into(),
        GNOME => std::iter::once(if cut { "cut".to_string() } else { "copy".into() }).chain(urls).collect::<Vec<_>>().join("\n"),
        _ => l.iter().map(|f| f.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n"),
    }
}
/// Files and whether they were cut, from the list of addresses or GNOME's way
pub fn read(t: &str) -> (Vec<PathBuf>, bool) {
    let l = t.lines().map(str::trim).filter_map(files::from_url).map(PathBuf::from).collect();
    (l, t.starts_with("cut\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let t = std::env::temp_dir().join(format!("floppaos-work-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(t.join("d")).unwrap();
        // SAFETY: the only test that looks at it
        unsafe { std::env::set_var("XDG_DATA_HOME", t.join("data")); }
        std::fs::write(t.join("a b.txt"), "one").unwrap();
        let (mut w, f) = (Work::default(), t.join("a b.txt"));
        assert!(w.rename(&f, "x/y").is_err());
        std::fs::write(t.join("z"), "").unwrap();
        assert!(w.rename(&f, "z").unwrap_err().contains("already"));
        w.rename(&f, "c.txt").unwrap();
        assert!(taken(&t.join("c.txt")) && !taken(&f));
        w.undo().unwrap();
        assert!(taken(&f));
        // trash and back
        w.trash(&[f.clone()]).unwrap();
        assert!(!taken(&f));
        let info = std::fs::read_to_string(t.join("data/Trash/info/a b.txt.trashinfo")).unwrap();
        assert!(info.contains("a%20b.txt\nDeletionDate=2"), "{info}");
        std::fs::write(&f, "another").unwrap();
        assert!(w.undo().is_err());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "another");
        // moved, copied, linked
        assert_eq!(w.bring(&[f.clone()], &t.join("d"), How::Move).unwrap(), ["a b.txt"]);
        assert_eq!(w.bring(&[t.join("d/a b.txt")], &t.join("d"), How::Copy).unwrap(), ["a b (1).txt"]);
        assert_eq!(w.bring(&[t.join("d/a b.txt")], &t, How::Link).unwrap(), ["a b.txt"]);
        assert!(w.bring(&[t.clone()], &t.join("d"), How::Move).unwrap_err().contains("itself"));
        for _ in 0..3 { w.undo().unwrap() }
        assert!(std::fs::read_to_string(&f).unwrap() == "another" && !taken(&t.join("d/a b (1).txt")) && !f.is_symlink());
        assert_eq!(w.folder(&t).unwrap().file_name(), w.folder(&t).unwrap().with_file_name("New folder").file_name());
        assert!(taken(&t.join("New folder (1)")));
        assert_eq!(read(&say(&[f.clone()], LIST, false)), (vec![f.clone()], false));
        assert_eq!(read(&say(&[f.clone()], GNOME, true)), (vec![f], true));
        std::fs::remove_dir_all(t).unwrap();
    }
}
