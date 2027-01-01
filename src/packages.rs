// How many packages are installed, and which version some of them have, read from the files of the package managers. No program is started.
// SPDX-License-Identifier: GPL-3.0-or-later
use crate::facts::{at, names, read};
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::sync::OnceLock;

/// Arch and its family keep a folder for each package, Debian and Alpine one list. Fedora and openSUSE have a database that is only counted here
enum Kept { Folders(Vec<String>), List(Vec<(String, String)>), Counted(u64), Unknown }
fn kept() -> &'static Kept {
    static KEPT: OnceLock<Kept> = OnceLock::new();
    KEPT.get_or_init(|| {
        let l: Vec<String> = names("/var/lib/pacman/local").filter(|n| n.contains('-')).collect();
        if !l.is_empty() { return Kept::Folders(l) }
        // once through the list, which has megabytes: names and versions of what is installed ("install ok" or "hold ok")
        if let Some(t) = read("/var/lib/dpkg/status") { return Kept::List(listed(&t, "Package: ", "Version: ", Some("Status: "))) }
        if let Some(t) = read("/lib/apk/db/installed").or_else(|| read("/usr/lib/apk/db/installed")) { return Kept::List(listed(&t, "P:", "V:", None)) }
        let rpm = ["/usr/lib/sysimage/rpm", "/var/lib/rpm"].iter().find_map(|d| sqlite_rows(&format!("{d}/rpmdb.sqlite"), "Name").or_else(|| ndb(&format!("{d}/Packages.db"))));
        if let Some(n) = rpm.filter(|n| *n > 0) { return Kept::Counted(n) }
        match names("/var/db/pkg").map(|g| names(&format!("/var/db/pkg/{g}")).filter(|n| !n.starts_with('-')).count() as u64).sum() { 0 => Kept::Unknown, n => Kept::Counted(n) } // Gentoo
    })
}
fn listed(t: &str, name: &str, version: &str, status: Option<&str>) -> Vec<(String, String)> {
    let (mut all, mut one, mut there) = (vec![], ("", ""), status.is_none());
    for l in t.lines().chain([""]) {
        match l.as_bytes().first() {
            None => { if there && !one.0.is_empty() { all.push((one.0.into(), one.1.into())) } one = ("", ""); there = status.is_none() }
            Some(b' ') => {} // the long descriptions
            _ => if let Some(v) = l.strip_prefix(name) { one.0 = v } else if let Some(v) = l.strip_prefix(version) { one.1 = v } else if status.is_some_and(|s| l.starts_with(s)) { there = l.ends_with(" ok installed") },
        }
    }
    all
}
pub fn count() -> Option<String> {
    let n = match kept() {
        Kept::Folders(l) => l.len() as u64,
        Kept::List(l) => l.len() as u64,
        Kept::Counted(n) => *n, Kept::Unknown => 0,
    };
    (n > 0).then(|| n.to_string())
}
/// The version its makers gave it, without what the system adds: "1:26.3.3-1" and "1:26.3.3+dfsg-1ubuntu2~24.04" -> 26.3.3
pub fn version(package: &str) -> Option<String> {
    let number = |v: &str| v.starts_with(|c: char| c.is_ascii_digit());
    let bare = |v: &str| Some(v.split_once(':').map_or(v, |x| x.1)).map(|v| v.rsplit_once('-').map_or(v, |x| x.0)).map(|v| v.split(['+', '~']).next().unwrap_or(v).to_string()).filter(|v| number(v));
    match kept() {
        Kept::Folders(l) => l.iter().find_map(|n| { let v = n.strip_prefix(package)?.strip_prefix('-')?; (v.matches('-').count() == 1 && number(v)).then(|| v.split('-').next()?.rsplit(':').next().map(String::from))? }),
        Kept::List(l) => bare(&l.iter().find(|p| p.0 == package)?.1),
        _ => None,
    }
}

fn be(d: &[u8]) -> u64 { d.iter().fold(0, |v, b| v << 8 | *b as u64) }
/// SQLite's numbers of one to nine bytes: the value and what comes after it
fn number(d: &[u8]) -> Option<(u64, &[u8])> {
    let mut v = 0;
    for i in 0..8 { let b = *d.get(i)?; v = v << 7 | (b & 127) as u64; if b < 128 { return Some((v, &d[i + 1..])) } }
    Some((v << 8 | *d.get(8)? as u64, &d[9..]))
}
/// How many rows a table has (Fedora: one row in "Name" for each package). Only its own few pages are read, not the 100 MB around them.
/// Format: sqlite.org/fileformat2.html
fn sqlite_rows(path: &str, table: &str) -> Option<u64> {
    // something that is not written into the database yet: the number could be wrong, so none
    if std::fs::metadata(at(&format!("{path}-wal"))).is_ok_and(|m| m.len() > 0) { return None }
    let f = File::open(at(path)).ok()?;
    let mut head = [0; 100]; f.read_exact_at(&mut head, 0).ok()?;
    if !head.starts_with(b"SQLite format 3\0") { return None }
    let size = match be(&head[16..18]) { 1 => 65536, n if n >= 512 => n as usize, _ => return None };
    // goes through the pages of a table and hands every one with rows to `leaf`
    let walk = |root: u64, leaf: &mut dyn FnMut(&[u8], &[u8], usize) -> Option<()>| -> Option<()> {
        let (mut left, mut page, mut seen) = (vec![root], vec![0; size], 0);
        while let Some(n) = left.pop() {
            seen += 1; if seen > 20000 { return None } // a ring in a damaged file
            f.read_exact_at(&mut page, n.checked_sub(1)?.checked_mul(size as u64)?).ok()?;
            let h = &page[if n == 1 { 100 } else { 0 }..];
            let cells = be(&h[3..5]) as usize;
            match h[0] {
                13 => leaf(&page, h.get(8..8 + cells * 2)?, cells)?,
                5 => { left.push(be(&h[8..12])); for c in h.get(12..12 + cells * 2)?.chunks_exact(2) { let c = be(c) as usize; left.push(be(page.get(c..c + 4)?)) } }
                _ => return None,
            }
        }
        Some(())
    };
    let (mut root, mut rows) = (None, 0);
    // the list of tables: kind, name, table, first page, text
    walk(1, &mut |page, cells, _| {
        for c in cells.chunks_exact(2) {
            let d = number(number(page.get(be(c) as usize..)?)?.1)?.1;
            let (head, mut kinds) = number(d)?;
            let mut body = d.get(head as usize..)?;
            let mut parts = [&body[..0]; 4];
            for p in &mut parts {
                let (k, rest) = number(kinds)?; kinds = rest;
                let len = match k { 0 | 8 | 9 => 0, 1..=4 => k, 5 => 6, 6 | 7 => 8, k if k >= 12 => (k - 12) / 2, _ => return None } as usize;
                *p = body.get(..len)?; body = &body[len..];
            }
            if parts[0] == b"table" && parts[1] == table.as_bytes() { root = Some(be(parts[3])) }
        }
        Some(())
    })?;
    walk(root?, &mut |_, _, n| { rows += n as u64; Some(()) })?;
    Some(rows)
}
/// openSUSE's database starts with a list of 16 bytes for each place: "Slot", the number of the package (0: free), where it is
fn ndb(path: &str) -> Option<u64> {
    let f = File::open(at(path)).ok()?;
    let mut head = [0; 32]; f.read_exact_at(&mut head, 0).ok()?;
    let pages = u32::from_le_bytes(head[12..16].try_into().ok()?) as usize;
    if !head.starts_with(b"RpmP") || pages > 1024 { return None }
    let mut d = vec![0; pages * 4096]; f.read_exact_at(&mut d, 0).ok()?;
    Some(d[32.min(d.len())..].chunks_exact(16).filter(|s| s.starts_with(b"Slot") && s[4..8] != [0; 4]).count() as u64)
}
