// SPDX-License-Identifier: GPL-3.0-or-later
//! Keeps the app itself up to date: at the start, before anything else, it looks at site/dualboot.json. A newer version
//! is downloaded, checked (SHA-256), put in this file's place and started. Never while the app is working on a drive.
//! No internet or any other problem: the app simply goes on with the version it is.
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

const MANIFEST: &str = "https://floppaos.pages.dev/dualboot.json";
const FROM: &str = "https://floppaos.pages.dev/download/FloppaOS-Dual-Boot-";
const MAX: u64 = 64 << 20;

/// Tests build the app as an old version to see it update (FLOPPA_FAKE_VERSION).
const HERE: &str = match option_env!("FLOPPA_FAKE_VERSION") {
    Some(v) => v,
    None => crate::VERSION,
};

#[derive(Clone, Debug, Deserialize)]
pub struct Manifest {
    pub version: String,
    pub sha256: String,
    pub url: String,
}

fn number(v: &str) -> Option<[u32; 3]> {
    let parts: Vec<u32> = v.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    parts.try_into().ok()
}

fn newer(there: &str, here: &str) -> bool {
    matches!((number(there), number(here)), (Some(t), Some(h)) if t > h)
}

pub(crate) fn agent() -> Result<ureq::Agent> {
    Ok(ureq::AgentBuilder::new()
        .tls_connector(Arc::new(native_tls::TlsConnector::new()?))
        .https_only(true)
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(15))
        .build())
}

fn beside(exe: &Path, ending: &str) -> PathBuf {
    let mut name = OsString::from(exe);
    name.push(ending);
    name.into()
}

/// The newer version, if there is one.
pub fn look() -> Result<Option<Manifest>> {
    let text = agent()?.get(MANIFEST).call()?.into_string()?;
    let m: Manifest = serde_json::from_str(&text)?;
    Ok(newer(&m.version, HERE).then_some(m))
}

pub fn fetch(m: &Manifest) -> Result<Vec<u8>> {
    ensure!(m.url.starts_with(FROM) && m.url.ends_with(".exe"), "unexpected address");
    let mut data = vec![];
    agent()?.get(&m.url).call()?.into_reader().take(MAX).read_to_end(&mut data)?;
    let have: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
    ensure!(have == m.sha256.to_ascii_lowercase(), "the new version is damaged");
    Ok(data)
}

/// Puts the new version in the place of `exe`. Windows lets a running program be renamed, but not overwritten.
pub fn replace(exe: &Path, data: &[u8]) -> Result<()> {
    let (new, old) = (beside(exe, ".new"), beside(exe, ".old"));
    let _ = fs::remove_file(&old);
    let mut f = fs::File::create(&new)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    fs::rename(exe, &old).context("rename the old version")?;
    if let Err(e) = fs::rename(&new, exe) {
        let _ = fs::rename(&old, exe); // back to how it was
        return Err(e.into());
    }
    Ok(())
}

/// Looks, downloads and replaces. True: the new version is in place and should be started.
pub fn run(say: &dyn Fn(&str)) -> Result<bool> {
    let exe = std::env::current_exe()?;
    let _ = fs::remove_file(beside(&exe, ".old")); // from the last update
    say("Looking for a newer version of this app");
    let Some(m) = look()? else { return Ok(false) };
    say(&format!("Updating this app to {}", m.version));
    replace(&exe, &fetch(&m)?)?;
    Ok(true)
}

/// What the window says about this version.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Look {
    #[default]
    Looking,
    Newest,
    /// A newer one is there but was not put in place
    Older,
    NoAnswer,
}

pub fn start_new() -> Result<()> {
    std::process::Command::new(std::env::current_exe()?).spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(newer("0.1.10", "0.1.9") && newer("0.2.0", "0.1.99") && newer("1.0.0", "0.9.9"));
        assert!(!newer("0.1.5", "0.1.5") && !newer("0.1.4", "0.1.5") && !newer("x", "0.1.5") && !newer("0.1", "0.0.1"));
    }

    #[test]
    fn only_from_our_site() {
        let m = Manifest { version: "9.0.0".into(), sha256: "".into(), url: "https://example.com/a.exe".into() };
        assert!(fetch(&m).is_err());
    }

    #[test]
    fn replaces_the_file() {
        let dir = std::env::temp_dir().join(format!("floppa-update-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("App 1.exe");
        fs::write(&exe, b"old").unwrap();
        replace(&exe, b"new").unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"new");
        assert_eq!(fs::read(beside(&exe, ".old")).unwrap(), b"old");
        fs::remove_dir_all(&dir).unwrap();
    }
}
