// SPDX-License-Identifier: GPL-3.0-or-later
//! A report about a problem. Never sent by itself: the window shows this exact text, and only the button sends it.
use crate::disk::Pc;
use crate::{update, GIB, VERSION};
use anyhow::{ensure, Context, Result};

const TO: &str = "https://floppaos.pages.dev/report";

/// "C:\Users\Kian\x" says who somebody is. The name goes, the rest stays useful.
pub fn without_names(text: &str) -> String {
    let lower = text.to_ascii_lowercase(); // same length, so places found here fit the text
    let (mut out, mut at) = (String::new(), 0);
    while let Some(i) = lower[at..].find(r"\users\") {
        let name = at + i + 7;
        let end = text[name..].find(['\\', '\r', '\n', '"', '\'']).map_or(text.len(), |n| name + n);
        out += &text[at..name];
        out += "(name)";
        at = end;
    }
    out + &text[at..]
}

fn windows() -> String {
    crate::disk::powershell("$w=Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion'; \"$($w.DisplayVersion) $($w.CurrentBuild).$($w.UBR) $($w.EditionID)\"")
        .unwrap_or_else(|_| "unknown".into())
}

pub fn text(pc: &Pc, problem: &str) -> String {
    compose(pc, problem, &windows())
}

fn compose(pc: &Pc, problem: &str, windows: &str) -> String {
    let yes = |b: bool| if b { "yes" } else { "no" };
    let mut t = format!("FloppaOS Dual Boot {VERSION}\nProblem: {problem}\nWindows: {windows}\nGraphics: {}\nMemory: {} GB\nUEFI: {}, Secure Boot: {}\n",
        pc.gpus.join(", "), (pc.ram + GIB / 2) / GIB, yes(pc.uefi), yes(pc.secure_boot));
    for d in &pc.drives {
        t += &format!("Drive {}: {} GB, {} GB free, can shrink by {} GB, healthy: {}, BitLocker: {}, in the way: {}{}\n", d.letter, d.size / GIB,
            d.free / GIB, d.size.saturating_sub(d.min) / GIB, yes(d.healthy), yes(d.locked),
            if d.blocked_by.is_empty() { "nothing named" } else { &d.blocked_by }, if d.min_error.is_empty() { String::new() } else { format!(", error: {}", d.min_error) });
    }
    let notes = crate::shrink::notes();
    if !notes.is_empty() {
        t += &format!("What was tried:\n{notes}");
    }
    let mut t = without_names(&t);
    let mut end = t.len().min(8000);
    while !t.is_char_boundary(end) {
        end -= 1;
    }
    t.truncate(end);
    t
}

/// Sends it and returns the number of the report.
pub fn send(text: &str) -> Result<String> {
    let number = update::agent()?.post(TO).set("Content-Type", "text/plain; charset=utf-8").send_string(text)
        .context("The report could not be sent")?.into_string()?.trim().to_string();
    ensure!(number.len() == 6 && number.chars().all(|c| c.is_ascii_alphanumeric()), "The report could not be sent: unexpected answer");
    Ok(number)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk::Drive;

    #[test]
    fn no_names() {
        assert_eq!(without_names(r"x C:\Users\Kian E\a.txt, D:\USERS\bob"), r"x C:\Users\(name)\a.txt, D:\USERS\(name)");
        assert_eq!(without_names("nö"), "nö");
        let pc = Pc { gpus: vec!["NVIDIA GeForce RTX 4060".into()], ram: 16 * GIB - 1, drives: vec![Drive {
            letter: "C".into(), size: 500 * GIB, free: 136 * GIB, min: 495 * GIB, blocked_by: r"\Users\Kian\big.bin".into(), healthy: true, ..Default::default()
        }], ..Default::default() };
        let t = compose(&pc, "The scan failed", "24H2");
        assert!(t.starts_with("FloppaOS Dual Boot ") && t.contains("Memory: 16 GB") && t.contains("shrink by 5 GB") && !t.contains("Kian"), "{t}");
        assert!(compose(&pc, &"ä".repeat(9000), "").len() <= 8000);
    }
}
