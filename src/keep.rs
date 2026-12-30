//! A copy of the song that is being made, for the case that the PC or the program stops. The file is locked while its program
//! runs, so a second window never takes it. After a normal end it is gone.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub struct Keep { path: PathBuf, file: File }
impl Keep {
    /// The own copy, and the song that another start could not save
    pub fn new(dir: &Path) -> Option<(Keep, Option<String>)> {
        std::fs::create_dir_all(dir).ok()?;
        let mut left = None;
        for e in std::fs::read_dir(dir).ok()?.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("unsaved-")) {
            let Ok(mut f) = OpenOptions::new().read(true).write(true).open(e.path()) else { continue };
            if f.try_lock().is_err() { continue }
            let mut t = String::new();
            let whole = f.read_to_string(&mut t).is_ok() && !t.is_empty();
            // one at a time: more than one waits for the next start
            if whole && left.is_some() { continue }
            if whole { left = Some(t) }
            drop(f);
            let _ = std::fs::remove_file(e.path());
        }
        let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let path = dir.join(format!("unsaved-{}-{when}.fbeat", std::process::id()));
        let file = OpenOptions::new().create(true).truncate(true).read(true).write(true).open(&path).ok()?;
        file.try_lock().ok()?;
        let mut k = Keep { path, file };
        if let Some(t) = &left { k.write(t) }
        Some((k, left))
    }
    pub fn write(&mut self, t: &str) { let _ = self.file.set_len(0).and_then(|()| self.file.seek(SeekFrom::Start(0))).and_then(|_| self.file.write_all(t.as_bytes())).and_then(|()| self.file.sync_data()); }
    pub fn done(self) { let Keep { path, file } = self; drop(file); let _ = std::fs::remove_file(path); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comes_back_only_after_a_crash() {
        let d = std::env::temp_dir().join(format!("beats-keep-{}", std::process::id()));
        let (mut a, none) = Keep::new(&d).unwrap();
        assert!(none.is_none());
        a.write("a long song");
        a.write("song");
        let (b, other) = Keep::new(&d).unwrap();
        assert!(other.is_none(), "a second window leaves it alone");
        b.done();
        drop(a); // like a crash: the file stays
        let (c, back) = Keep::new(&d).unwrap();
        assert_eq!(back.as_deref(), Some("song"));
        c.done();
        assert!(Keep::new(&d).unwrap().1.is_none());
        std::fs::remove_dir_all(d).unwrap();
    }
}
