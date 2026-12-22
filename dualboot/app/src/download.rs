// SPDX-License-Identifier: GPL-3.0-or-later
//! Downloads the released FloppaOS image (continues a stopped download) and checks its SHA-256.
use anyhow::{ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

// A new FloppaOS release: change these four and run the tests in ../README.md again.
pub const OS_VERSION: &str = "0.1.2-preview";
pub const SHA256: &str = "cc8b7a65049658287ee78ceb5222e3b1b99740542ab3c9b758edc05b48f76a30";
pub const SIZE: u64 = 2_527_887_360;
pub const URL: &str = "https://floppaos.pages.dev/download/floppaos-0.1.2-preview-x86_64.iso";

pub fn file_name() -> &'static str {
    URL.rsplit('/').next().unwrap_or("floppaos.iso")
}

fn checksum(path: &Path, progress: &dyn Fn(f32)) -> Result<String> {
    let mut f = File::open(path)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 4 << 20];
    let mut done = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            return Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect());
        }
        hash.update(&buf[..n]);
        done += n as u64;
        progress(done as f32 / SIZE as f32);
    }
}

/// Returns the checked image. `say` gets the current action and its progress.
pub fn get(dir: &Path, say: &dyn Fn(&str, f32)) -> Result<PathBuf> {
    let path = dir.join(file_name());
    let part = path.with_extension("iso.part");
    if fs::metadata(&path).map(|m| m.len()).ok() == Some(SIZE)
        && checksum(&path, &|p| say("Checking FloppaOS", p))? == SHA256
    {
        return Ok(path);
    }
    fs::create_dir_all(dir)?;
    let agent = ureq::AgentBuilder::new()
        .tls_connector(Arc::new(native_tls::TlsConnector::new()?))
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .build();
    let mut tries = 0;
    loop {
        let mut have = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if have > SIZE {
            fs::remove_file(&part)?;
            have = 0;
        }
        if have == SIZE {
            break;
        }
        match fetch(&agent, &part, have, say) {
            Ok(()) => {}
            Err(e) => {
                let now = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                tries = if now > have { 0 } else { tries + 1 };
                if tries >= 5 {
                    return Err(e.context("The download did not work. Check the internet connection and try again"));
                }
                std::thread::sleep(Duration::from_secs(3));
            }
        }
    }
    if checksum(&part, &|p| say("Checking FloppaOS", p))? != SHA256 {
        fs::remove_file(&part)?;
        anyhow::bail!("The downloaded file is damaged and was deleted. Please try again");
    }
    fs::rename(&part, &path).context("save the download")?;
    Ok(path)
}

fn fetch(agent: &ureq::Agent, part: &Path, have: u64, say: &dyn Fn(&str, f32)) -> Result<()> {
    let mut request = agent.get(URL);
    if have > 0 {
        request = request.set("Range", &format!("bytes={have}-"));
    }
    let response = request.call()?;
    let resume = have > 0 && response.status() == 206;
    let mut done = if resume { have } else { 0 };
    let mut out = OpenOptions::new().create(true).write(true).append(resume).truncate(!resume).open(part)?;
    let mut input = response.into_reader();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        done += n as u64;
        ensure!(done <= SIZE, "the download is bigger than expected");
        say("Downloading FloppaOS", done as f32 / SIZE as f32);
    }
    ensure!(done == SIZE, "the connection was lost");
    Ok(())
}
