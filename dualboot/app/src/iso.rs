// SPDX-License-Identifier: GPL-3.0-or-later
//! Reads single files out of an ISO 9660 image, so Windows does not have to mount it.
use anyhow::{bail, ensure, Context, Result};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const SECTOR: u64 = 2048;

pub struct Iso {
    file: File,
    root: Entry,
}

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    sector: u32,
    pub size: u32,
    dir: bool,
}

/// ISO 9660 stores "initramfs-linux.img" as "INITRAMFS_LINUX.IMG;1".
fn plain(name: &str) -> String {
    let name = name.split(';').next().unwrap_or("");
    let up: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' { c.to_ascii_uppercase() } else { '_' })
        .collect();
    up.trim_end_matches('.').to_string()
}

fn le32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

fn record(b: &[u8]) -> Result<Entry> {
    ensure!(b.len() >= 34, "damaged ISO folder");
    Ok(Entry { sector: le32(&b[2..]), size: le32(&b[10..]), dir: b[25] & 2 != 0 })
}

impl Iso {
    pub fn open(path: &Path) -> Result<Iso> {
        let mut file = File::open(path).with_context(|| format!("open {}", path.display()))?;
        let mut head = [0u8; SECTOR as usize];
        file.seek(SeekFrom::Start(16 * SECTOR))?;
        file.read_exact(&mut head).context("not an ISO image")?;
        ensure!(&head[..6] == b"\x01CD001", "not an ISO image");
        let root = record(&head[156..190])?;
        Ok(Iso { file, root })
    }

    fn child(&mut self, dir: Entry, want: &str) -> Result<Entry> {
        ensure!(dir.dir && dir.size < 1 << 20, "damaged ISO folder");
        let mut b = vec![0; dir.size as usize];
        self.file.seek(SeekFrom::Start(dir.sector as u64 * SECTOR))?;
        self.file.read_exact(&mut b)?;
        let mut p = 0;
        while p < b.len() {
            let len = b[p] as usize;
            if len == 0 {
                p = (p / SECTOR as usize + 1) * SECTOR as usize;
                continue;
            }
            let rec = b.get(p..p + len).context("damaged ISO folder")?;
            let entry = record(rec)?;
            let name = rec.get(33..33 + rec[32] as usize).context("damaged ISO folder")?;
            if plain(&String::from_utf8_lossy(name)) == want {
                ensure!(rec[25] & 0x80 == 0, "file is split into parts");
                return Ok(entry);
            }
            p += len;
        }
        bail!("{want} is not in the ISO")
    }

    pub fn find(&mut self, path: &str) -> Result<Entry> {
        let mut at = self.root;
        for part in path.split('/') {
            at = self.child(at, &plain(part))?;
        }
        ensure!(!at.dir, "{path} is a folder");
        Ok(at)
    }

    pub fn reader(&mut self, entry: Entry) -> Result<impl Read + '_> {
        self.file.seek(SeekFrom::Start(entry.sector as u64 * SECTOR))?;
        Ok((&mut self.file).take(entry.size as u64))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn names() {
        assert_eq!(super::plain("initramfs-linux.img"), "INITRAMFS_LINUX.IMG");
        assert_eq!(super::plain("VMLINUZ_LINUX.;1"), "VMLINUZ_LINUX");
        assert_eq!(super::plain("BOOTx64.EFI;1"), "BOOTX64.EFI");
    }
}
