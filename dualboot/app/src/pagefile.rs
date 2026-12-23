// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows cannot move the page file and the hibernation file, so they can stop a drive from getting smaller. This turns
//! them off for a short time. What was set before is saved first, and put back exactly like that.
use crate::disk::powershell;
use crate::GIB;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const KEY: &str = r"HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management";
const POWER: &str = r"HKLM:\SYSTEM\CurrentControlSet\Control\Power";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Before {
    /// "?:\pagefile.sys" means "Automatically manage"; else "C:\pagefile.sys 4096 8192"
    pub paging_files: Vec<String>,
    pub hibernation: bool,
}

fn file(dir: &Path) -> PathBuf {
    dir.join("pagefile.json")
}

/// Is it turned off by this app right now?
pub fn is_off(dir: &Path) -> bool {
    file(dir).is_file()
}

/// The change journal (a log of file changes, none of the files themselves) is in the way.
pub fn is_journal(blocked_by: &str) -> bool {
    blocked_by.to_ascii_lowercase().contains("$usnjrnl")
}

/// Deletes the change journal and waits until it is gone. Windows and its programs make a new one. No restart needed.
pub fn delete_journal(letter: &str) -> Result<()> {
    anyhow::ensure!(letter.len() == 1 && letter.chars().all(|c| c.is_ascii_alphabetic()), "bad drive letter");
    powershell(&format!("$o=& fsutil.exe usn deletejournal /d /n {letter}: ; if($LASTEXITCODE -ne 0){{ throw ($o -join ' ') }}"))
        .context("The change journal could not be deleted")?;
    Ok(())
}

/// Restore points (shadow copies) are in the way.
pub fn is_restore_points(blocked_by: &str) -> bool {
    blocked_by.to_ascii_lowercase().contains("system volume information")
}

/// Deletes the restore points of this drive. Files stay, but Windows cannot go back to an earlier state: ask first.
pub fn delete_restore_points(letter: &str) -> Result<()> {
    anyhow::ensure!(letter.len() == 1 && letter.chars().all(|c| c.is_ascii_alphabetic()), "bad drive letter");
    powershell(&format!("$o=& vssadmin.exe delete shadows /for={letter}: /all /quiet; if($LASTEXITCODE -ne 0){{ throw (($o | Where-Object {{ $_ }} | Select-Object -Last 1) -join ' ') }}"))
        .context("The restore points could not be deleted")?;
    Ok(())
}

/// Can the button help here? Without a page file Windows needs enough memory.
pub fn can_help(blocked_by: &str, ram: u64) -> bool {
    let f = blocked_by.to_ascii_lowercase();
    (f.contains("pagefile.sys") || f.contains("hiberfil.sys")) && ram >= 15 * GIB
}

pub fn current() -> Result<Before> {
    let text = powershell(&format!(
        "$p=@((Get-ItemProperty '{KEY}').PagingFiles | Where-Object {{ $_ }})\n\
         $h=(Get-ItemProperty '{POWER}' -Name HibernateEnabled -EA SilentlyContinue).HibernateEnabled -eq 1\n\
         ConvertTo-Json -Compress @{{ pagingFiles=@($p); hibernation=$h }}"
    ))?;
    serde_json::from_str(&text).with_context(|| format!("unexpected answer from Windows: {text}"))
}

/// What stays when the page file leaves this drive. Page files on other drives are kept.
fn without(files: &[String], letter: &str) -> Vec<String> {
    files.iter().filter(|f| !f.starts_with('?') && !f.to_ascii_uppercase().starts_with(&format!("{letter}:"))).cloned().collect()
}

fn write(files: &[String]) -> Result<()> {
    let list: Vec<String> = files.iter().map(|f| format!("'{}'", f.replace('\'', "''"))).collect();
    powershell(&format!("Set-ItemProperty '{KEY}' -Name PagingFiles -Type MultiString -Value ([string[]]@({}))", list.join(",")))?;
    Ok(())
}

fn hibernation(on: bool) -> Result<()> {
    powershell(&format!("$o=& powercfg.exe /hibernate {} 2>&1; if($LASTEXITCODE -ne 0){{ throw ($o -join ' ') }}", if on { "on" } else { "off" }))?;
    Ok(())
}

/// Turns both off for this drive. The page file is gone after the next restart.
pub fn turn_off(dir: &Path, letter: &str) -> Result<()> {
    if !is_off(dir) {
        let before = current()?;
        fs::create_dir_all(dir)?;
        let tmp = dir.join("pagefile.tmp");
        let f = fs::File::create(&tmp)?;
        serde_json::to_writer_pretty(&f, &before)?;
        f.sync_all()?;
        drop(f);
        fs::rename(tmp, file(dir))?;
    }
    let before = current()?;
    write(&without(&before.paging_files, letter)).context("The page file could not be turned off")?;
    if before.hibernation {
        hibernation(false).context("Hibernation could not be turned off")?;
    }
    Ok(())
}

/// Puts back what was set before. The page file is back after the next restart.
pub fn restore(dir: &Path) -> Result<()> {
    if !is_off(dir) {
        return Ok(());
    }
    let before: Before = serde_json::from_slice(&fs::read(file(dir))?).context("the saved page file setting is damaged")?;
    write(&before.paging_files).context("The page file could not be turned on again")?;
    if before.hibernation {
        hibernation(true).context("Hibernation could not be turned on again")?;
    }
    fs::remove_file(file(dir))?;
    Ok(())
}

/// After the restart: Windows can leave the old, now unused file behind. In use it cannot be deleted, so this is safe.
pub fn delete_leftover(dir: &Path, letter: &str) {
    if is_off(dir) && letter.len() == 1 && letter.chars().all(|c| c.is_ascii_uppercase()) {
        for name in ["pagefile.sys", "swapfile.sys"] {
            let _ = powershell(&format!("Remove-Item -LiteralPath '{letter}:\\{name}' -Force"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_drive() {
        let v = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(without(&v(&[r"?:\pagefile.sys"]), "C").is_empty());
        assert_eq!(without(&v(&[r"c:\pagefile.sys 0 0", r"D:\pagefile.sys 1 2"]), "C"), v(&[r"D:\pagefile.sys 1 2"]));
        assert!(can_help(r"\pagefile.sys", 32 * GIB) && can_help(r"\hiberfil.sys", 32 * GIB));
        assert!(!can_help(r"\pagefile.sys", 8 * GIB) && !can_help(r"\$Mft", 32 * GIB));
        assert!(is_journal(r"\$Extend\$UsnJrnl") && !is_journal(r"\$Mft"));
        assert!(is_restore_points(r"\System Volume Information\{a}{b}") && !is_restore_points(r"\$Mft"));
    }
}
