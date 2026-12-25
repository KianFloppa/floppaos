// SPDX-License-Identifier: GPL-3.0-or-later
//! The file list of the drive ($Mft) can lie near its end, and Windows does not move it by itself when a drive gets
//! smaller. This moves it to the front with the same Windows command every defragmenter uses (FSCTL_MOVE_FILE): Windows
//! copies the data and only then switches over, also while it is running. Nothing is written around Windows.
use anyhow::Result;

/// The file list is in the way. "\$MftMirr" is another file.
pub fn is_mft(blocked_by: &str) -> bool {
    let f = blocked_by.to_ascii_lowercase();
    f == r"\$mft" || f.starts_with(r"\$mft:")
}

/// Where to put `need` clusters: the first free place that takes all of them, else the biggest one. Only below `limit`.
/// `used`: one bit for each cluster, starting with cluster 0.
pub fn place(used: &[u8], limit: u64, need: u64) -> Option<(u64, u64)> {
    let limit = limit.min(used.len() as u64 * 8);
    let (mut best, mut start) = (None::<(u64, u64)>, None);
    let mut at = 0;
    while at <= limit {
        let byte = used.get((at / 8) as usize).copied().unwrap_or(0xff);
        if at % 8 == 0 && at + 8 <= limit && (byte == 0xff && start.is_none() || byte == 0 && start.is_some()) {
            at += 8;
            continue;
        }
        let free = at < limit && byte & (1 << (at % 8)) == 0;
        match (free, start) {
            (true, None) => start = Some(at),
            (false, Some(s)) => {
                if at - s >= need {
                    return Some((s, need));
                }
                if best.is_none_or(|(_, n)| at - s > n) {
                    best = Some((s, at - s));
                }
                start = None;
            }
            _ => {}
        }
        at += 1;
    }
    best
}

#[cfg(not(windows))]
pub fn move_to_front(_letter: &str, _limit: u64) -> Result<u64> {
    anyhow::bail!("only on Windows")
}

#[cfg(windows)]
pub use win::{move_to_end, move_to_front};

#[cfg(windows)]
mod win {
    use super::*;
    use anyhow::{bail, ensure, Context};
    use std::fs::{File, OpenOptions};
    use std::io::Error;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::ERROR_MORE_DATA;
    use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, SYNCHRONIZE};
    use windows_sys::Win32::System::Ioctl::{
        FSCTL_GET_NTFS_VOLUME_DATA, FSCTL_GET_RETRIEVAL_POINTERS, FSCTL_GET_VOLUME_BITMAP, FSCTL_MOVE_FILE, MOVE_FILE_DATA,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;

    /// The answer, and whether there is more.
    fn control(f: &File, code: u32, input: &[u8], out: &mut [u8]) -> std::io::Result<(usize, bool)> {
        let mut n = 0u32;
        // SAFETY: both buffers are valid for the lengths given, for the whole call
        let ok = unsafe {
            DeviceIoControl(f.as_raw_handle() as _, code, input.as_ptr().cast(), input.len() as u32,
                out.as_mut_ptr().cast(), out.len() as u32, &mut n, std::ptr::null_mut())
        };
        if ok != 0 {
            return Ok((n as usize, false));
        }
        let e = Error::last_os_error();
        if e.raw_os_error() == Some(ERROR_MORE_DATA as i32) { Ok((n as usize, true)) } else { Err(e) }
    }

    fn num(b: &[u8], at: usize) -> i64 {
        i64::from_le_bytes(b[at..at + 8].try_into().unwrap())
    }

    /// Pieces of a file: (first cluster in the file, first cluster on the drive, how many)
    fn pieces(f: &File) -> Result<Vec<(i64, i64, i64)>> {
        let (mut list, mut from, mut out) = (vec![], 0i64, vec![0u8; 65536]);
        loop {
            let (n, more) = control(f, FSCTL_GET_RETRIEVAL_POINTERS, &from.to_le_bytes(), &mut out).context("ask where the file list is")?;
            ensure!(n >= 16, "Windows gave no answer");
            let count = u32::from_le_bytes(out[0..4].try_into().unwrap()) as usize;
            let mut vcn = num(&out, 8);
            for i in 0..count {
                let (next, lcn) = (num(&out, 16 + i * 16), num(&out, 24 + i * 16));
                if lcn >= 0 {
                    list.push((vcn, lcn, next - vcn));
                }
                vcn = next;
            }
            if !more || vcn <= from {
                return Ok(list);
            }
            from = vcn;
        }
    }

    fn used_clusters(volume: &File, total: u64) -> Result<Vec<u8>> {
        let mut out = vec![0u8; 16 + (total as usize).div_ceil(8) + 8];
        let (n, _) = control(volume, FSCTL_GET_VOLUME_BITMAP, &0i64.to_le_bytes(), &mut out).context("ask which space is free")?;
        out.truncate(n);
        ensure!(n > 16 && num(&out, 0) == 0, "Windows gave no map of the free space");
        Ok(out.split_off(16))
    }

    struct Volume {
        file: File,
        total: u64,
        cluster: u64,
        streams: Vec<File>,
    }

    fn open(letter: &str) -> Result<Volume> {
        ensure!(letter.len() == 1 && letter.chars().all(|c| c.is_ascii_alphabetic()), "bad drive letter");
        let file = OpenOptions::new().read(true).write(true).open(format!(r"\\.\{letter}:")).context("open the drive")?;
        let mut info = [0u8; 256];
        control(&file, FSCTL_GET_NTFS_VOLUME_DATA, &[], &mut info).context("ask about the drive")?;
        let (total, cluster) = (num(&info, 16) as u64, u32::from_le_bytes(info[44..48].try_into().unwrap()) as u64);
        ensure!(total > 0 && cluster >= 512, "Windows gave no size of the drive");
        let mut streams = vec![];
        for s in ["$DATA", "$BITMAP"] {
            streams.push(OpenOptions::new().access_mode(FILE_READ_ATTRIBUTES | SYNCHRONIZE).share_mode(7)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
                .open(format!(r"\\.\{letter}:\$MFT::{s}")).with_context(|| format!("open the file list {s}"))?);
        }
        Ok(Volume { file, total, cluster, streams })
    }

    fn step(v: &Volume, f: &File, vcn: i64, to: u64, count: u64) -> std::io::Result<()> {
        let job = MOVE_FILE_DATA { FileHandle: f.as_raw_handle() as _, StartingVcn: vcn, StartingLcn: to as i64, ClusterCount: count as u32 };
        // SAFETY: a plain struct, read as bytes while it lives
        let bytes = unsafe { std::slice::from_raw_parts((&job as *const MOVE_FILE_DATA).cast::<u8>(), std::mem::size_of::<MOVE_FILE_DATA>()) };
        control(&v.file, FSCTL_MOVE_FILE, bytes, &mut []).map(|_| ())
    }

    /// Moves every part of the file list that lies behind `limit` (bytes from the start of the drive) in front of it.
    /// Returns how many bytes were moved.
    pub fn move_to_front(letter: &str, limit: u64) -> Result<u64> {
        let v = open(letter)?;
        let limit = (limit / v.cluster).min(v.total);
        let mut moved = 0;
        for f in &v.streams {
            while let Some((vcn, lcn, count)) = pieces(f)?.into_iter().find(|p| (p.1 + p.2) as u64 > limit) {
                let skip = (limit as i64 - lcn).max(0); // this much of the piece already lies in front
                let need = ((count - skip) as u64).min((1 << 30) / v.cluster); // at most 1 GB at once
                let mut used = used_clusters(&v.file, v.total)?;
                let mut tries = 0;
                moved += loop {
                    let Some((to, n)) = place(&used, limit, need) else { bail!("there is no free space at the front of the drive") };
                    match step(&v, f, vcn + skip, to, n) {
                        Ok(()) => break n,
                        Err(e) if tries == 8 => return Err(e).context("Windows did not move the file list"),
                        // Just taken by another program, perhaps: try the next place
                        Err(_) => (to..to + n).for_each(|c| used[(c / 8) as usize] |= 1 << (c % 8)),
                    }
                    tries += 1;
                };
            }
        }
        Ok(moved * v.cluster)
    }

    /// Only for the test: puts the last part of the file list near the end of the drive, where it is in the way.
    pub fn move_to_end(letter: &str) -> Result<()> {
        let v = open(letter)?;
        let (vcn, _, count) = pieces(&v.streams[0])?.pop().context("no file list")?;
        let n = (count / 2).clamp(1, 256);
        step(&v, &v.streams[0], vcn + count - n, v.total - 4096, n as u64).context("move the file list to the end")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_file_list() {
        assert!(is_mft(r"\$Mft") && is_mft(r"\$Mft::$DATA") && is_mft(r"\$MFT"));
        assert!(!is_mft(r"\$MftMirr") && !is_mft(r"\pagefile.sys") && !is_mft(""));
    }

    #[test]
    fn finds_a_place() {
        // 0-7 used, 8-11 free, 12-15 used, 16-31 free, 32-39 used, 40-63 free
        let used = [0xff, 0xf0, 0, 0, 0xff, 0, 0, 0];
        assert_eq!(place(&used, 64, 4), Some((8, 4)));
        assert_eq!(place(&used, 64, 10), Some((16, 10)));
        assert_eq!(place(&used, 64, 20), Some((40, 20)));
        assert_eq!(place(&used, 64, 100), Some((40, 24)));
        assert_eq!(place(&used, 28, 100), Some((16, 12))); // never behind the limit
        assert_eq!(place(&used, 8, 1), None);
        assert_eq!(place(&[0; 4], 1000, 40), Some((0, 32)));
    }
}
