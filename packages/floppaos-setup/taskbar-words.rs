// "Pin to taskbar" instead of "Pin to Task Manager" when you right-click an app on the taskbar. The words are compiled into KDE's taskbar,
// so they are changed there: shorter text in the same place, nothing else moves. Runs after each install or update of plasma-desktop
// (pacman hook in floppaos-look). If KDE changes the words, nothing happens. SPDX-License-Identifier: GPL-3.0-or-later
use std::os::unix::fs::{MetadataExt, PermissionsExt, chown};
use std::path::Path;
use std::{env, fs, io};

// the second one is ours, with "Kill" (floppaos-taskbar)
const FILES: [&str; 2] = ["usr/lib/qt6/plugins/plasma/applets/org.kde.plasma.taskmanager.so", "usr/lib/floppaos/taskbar-kde/plasma/applets/org.kde.plasma.taskmanager.so"];
const INFO: &str = "usr/share/plasma/plasmoids/org.kde.plasma.icontasks/metadata.json";
const WORDS: [(&str, &str); 2] = [("&Pin to Task Manager", "&Pin to taskbar"), ("Unpin from Task Manager", "Unpin from taskbar")];

fn replace(data: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
    let (mut out, mut i) = (Vec::with_capacity(data.len()), 0);
    while i < data.len() { if data[i..].starts_with(old) { out.extend(new); i += old.len() } else { out.push(data[i]); i += 1 } }
    out
}
/// Qt stores a text as its length (4 bytes), the letters (2 bytes each) and a zero
fn stored(t: &str, room: usize) -> Vec<u8> {
    let mut b = (t.len() as u32).to_le_bytes().to_vec();
    b.extend(t.encode_utf16().flat_map(u16::to_le_bytes));
    b.resize(4 + room * 2 + 2, 0);
    b
}
fn change(data: &[u8]) -> Vec<u8> { WORDS.iter().fold(data.to_vec(), |d, (old, new)| replace(&d, &stored(old, old.len()), &stored(new, old.len()))) }
/// Its settings entry: "Configure Taskbar Apps..." instead of "Configure Icons-Only Task Manager..."
fn rename(data: &[u8]) -> Vec<u8> { replace(data, br#""Name": "Icons-Only Task Manager""#, br#""Name": "Taskbar Apps""#) }
/// Other languages look their translation up by KDE's words, so those stay as they are
fn english(locale: &str) -> bool {
    let l = locale.lines().find_map(|l| l.strip_prefix("LANG=")).unwrap_or("").trim().trim_matches('"');
    l.is_empty() || l.starts_with("en") || l.starts_with('C') || l.starts_with("POSIX")
}
fn write(path: &Path, how: fn(&[u8]) -> Vec<u8>) -> io::Result<()> {
    let Ok(old) = fs::read(path) else { return Ok(()) };
    let new = how(&old);
    if new == old { return Ok(()) }
    let m = fs::metadata(path)?;
    // a new file next to it, then swapped in: a running desktop keeps the one it has open
    let next = path.with_extension(format!("new{}", std::process::id()));
    let done = fs::write(&next, new).and_then(|()| chown(&next, Some(m.uid()), Some(m.gid()))).and_then(|()| fs::set_permissions(&next, fs::Permissions::from_mode(m.mode() & 0o7777))).and_then(|()| fs::rename(&next, path));
    if done.is_err() { let _ = fs::remove_file(&next); }
    done
}
fn main() -> io::Result<()> {
    let root = env::var("FLOPPAOS_ROOT").unwrap_or("/".into());
    let root = Path::new(&root);
    if !english(&fs::read_to_string(root.join("etc/locale.conf")).unwrap_or_default()) { return Ok(()) }
    for f in FILES { write(&root.join(f), change)?; }
    write(&root.join(INFO), rename)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_words_change() {
        let old = [b"abc".to_vec(), stored("&Pin to Task Manager", 20), b"def".to_vec()].concat();
        let new = change(&old);
        assert_eq!((new.len(), &new[..3], &new[new.len() - 3..], new[3]), (old.len(), &b"abc"[..], &b"def"[..], 15));
        assert_eq!(change(&new), new);
        assert_eq!((english(""), english("LANG=en_US.UTF-8\n"), english("LANG=\"de_DE.UTF-8\"")), (true, true, false));
    }
}
