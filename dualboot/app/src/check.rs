// SPDX-License-Identifier: GPL-3.0-or-later
//! Is the drive's file system fine? Asked before anything on a drive is changed. First Windows' check while it runs.
//! On some PCs that check cannot run at all; then Windows checks (and repairs) the drive at the next start.
use crate::disk::powershell;
use crate::steps;
use anyhow::{bail, ensure, Context, Result};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const DAY: u64 = 24 * 60 * 60;
const CANNOT: &str = "Windows could not check drive ";
const ERRORS: &str = "Windows found errors on drive ";

fn letter_ok(letter: &str) -> Result<()> {
    ensure!(letter.len() == 1 && letter.chars().all(|c| c.is_ascii_alphabetic()), "bad drive letter");
    Ok(())
}

fn file(dir: &Path, letter: &str) -> PathBuf {
    dir.join(format!("check-{letter}.txt"))
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Windows' mark "check this drive at the start". It goes away only when a check has ended well.
pub fn marked(letter: &str) -> Result<bool> {
    letter_ok(letter)?;
    let r = powershell(&format!("[string](Get-CimInstance Win32_Volume -Filter \"DriveLetter='{letter}:'\").DirtyBitSet"))?;
    match r.as_str() {
        "True" => Ok(true),
        "False" => Ok(false),
        _ => bail!("Windows did not say whether drive {letter}: is marked for a check"),
    }
}

/// Asks Windows to check and repair the drive at the next start.
pub fn at_next_start(dir: &Path, letter: &str) -> Result<()> {
    letter_ok(letter)?;
    powershell(&format!("$o=& fsutil.exe dirty set {letter}: ; if($LASTEXITCODE -ne 0){{ throw ($o -join ' ') }}"))
        .context("The check could not be planned")?;
    ensure!(marked(letter)?, "Windows did not accept the check. Open Terminal (Admin), type chkdsk {letter}: /f, confirm it and restart the PC.");
    std::fs::create_dir_all(dir)?;
    std::fs::write(file(dir, letter), now().to_string())?;
    Ok(())
}

/// When this Windows was started.
fn started() -> Result<u64> {
    Ok(powershell("[string][DateTimeOffset]::new((Get-CimInstance Win32_OperatingSystem).LastBootUpTime).ToUnixTimeSeconds()")?.parse()?)
}

/// Did the planned check run? We marked the drive, the PC was started after that, today, and the mark is gone.
fn counts(planned: u64, started: u64, now: u64, marked: bool) -> bool {
    !marked && started > planned && now >= started && now - started < DAY
}

pub fn done_at_start(dir: &Path, letter: &str, started: u64) -> bool {
    let planned = std::fs::read_to_string(file(dir, letter)).ok().and_then(|t| t.trim().parse().ok());
    planned.is_some_and(|p| marked(letter).is_ok_and(|m| counts(p, started, now(), m)))
}

/// Windows reads through the file system without changing it. A damaged one must not be made smaller.
pub fn filesystem(letter: &str) -> Result<()> {
    letter_ok(letter)?;
    let dir = steps::folder();
    if file(&dir, letter).is_file() && started().is_ok_and(|s| done_at_start(&dir, letter, s)) {
        return Ok(());
    }
    let found = powershell(&format!("[string](Repair-Volume -DriveLetter {letter} -Scan)"))
        .map_err(|e| anyhow::anyhow!("{CANNOT}{letter}: while it is running ({e:#}). Nothing was changed."))?;
    ensure!(found == "NoErrorsFound", "{ERRORS}{letter}: ({found}). Nothing was changed.");
    Ok(())
}

/// The drive this error is about, when the check at the next start is what helps.
pub fn helps(error: &str) -> Option<String> {
    let rest = [CANNOT, ERRORS].iter().find_map(|s| error.split_once(s))?.1;
    rest.get(..1).filter(|l| letter_ok(l).is_ok()).map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_check_that_ran() {
        assert!(counts(100, 200, 300, false));
        assert!(!counts(100, 200, 300, true)); // skipped with a key, or not repaired
        assert!(!counts(100, 50, 300, false)); // no restart since
        assert!(!counts(100, 200, 200 + DAY, false)); // too long ago
    }

    #[test]
    fn knows_what_helps() {
        assert_eq!(helps(&format!("x: {CANNOT}C: while it is running (The scan failed).")), Some("C".into()));
        assert_eq!(helps(&format!("{ERRORS}D: (ErrorsFound).")), Some("D".into()));
        assert_eq!(helps("The drive has changed in the meantime"), None);
    }
}
