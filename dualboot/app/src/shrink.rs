// SPDX-License-Identifier: GPL-3.0-or-later
//! Makes the Windows drive smaller, patiently. Windows says how far it can shrink a drive, and then sometimes gives up on
//! the way ("There are not enough resources to complete the operation", report YPCBZW: 171 GB promised). Smaller steps, a
//! pause and moving what is in the way get further. If nothing helps, the drive gets its old size back.
use crate::disk::{self, powershell, Drive};
use crate::{mft, GIB, MIB};
use anyhow::{Context, Result};
use std::sync::Mutex;

/// What Windows said on the way, for the problem report
static NOTES: Mutex<String> = Mutex::new(String::new());

pub fn notes() -> String {
    NOTES.lock().map(|n| n.clone()).unwrap_or_default()
}

fn note(t: &str) {
    if let Ok(mut n) = NOTES.lock() {
        if n.len() < 5000 {
            *n += t.trim();
            n.push('\n');
        }
    }
}

const TRIES: u32 = 14;

/// Goes from size `from` to `to`. `change(from, to)` does one step. After a failure the next step is half as big, after a
/// success the rest is tried at once. `between(n)` is called after failure number n in a row; false: give up.
/// Returns the size reached and what went wrong last.
fn in_steps(from: u64, to: u64, change: &mut dyn FnMut(u64, u64) -> Result<()>, between: &mut dyn FnMut(u32) -> bool) -> (u64, Option<anyhow::Error>) {
    let (mut now, mut goal, mut failed, mut last) = (from, to, 0, None);
    for _ in 0..TRIES {
        if now <= to {
            return (now, None);
        }
        match change(now, goal) {
            Ok(()) => (now, goal, failed) = (goal, to, 0),
            Err(e) => {
                last = Some(e);
                failed += 1;
                if !between(failed) {
                    break;
                }
                // at least 1 GB, so it gets somewhere
                let step = ((now - goal) / 2).max(GIB).min(now - to);
                goal = if step == now - to { to } else { (now - step) / MIB * MIB };
            }
        }
    }
    (now, if now <= to { None } else { last })
}

/// The last words of Windows' storage optimizer (it does the moving) since `minutes` ago
fn events(minutes: u32) -> String {
    powershell(&format!(
        "$t=(Get-Date).AddMinutes(-{minutes}); foreach($e in (Get-WinEvent -FilterHashtable @{{LogName='Application';ProviderName='Microsoft-Windows-Defrag';StartTime=$t}} -MaxEvents 3 -EA SilentlyContinue)){{ \"$($e.Id): $($e.Message -replace '\\s+',' ')\" }}"
    ))
    .unwrap_or_default()
}

/// Makes the drive `to` bytes big, or puts the old size back and says why.
pub fn shrink(d: &Drive, to: u64, say: &dyn Fn(&str, f32)) -> Result<()> {
    if let Ok(mut n) = NOTES.lock() {
        n.clear();
    }
    note(&format!("Wanted: {} GB smaller", (d.size - to) / GIB));
    let (reached, error) = in_steps(
        d.size,
        to,
        &mut |from, goal| {
            let r = disk::resize(d.disk, &d.guid, from, goal);
            note(&format!("{} MB smaller: {}", (from - goal) / MIB, r.as_ref().map_or_else(|e| format!("{e:#}"), |()| "ok".into())));
            r
        },
        &mut |failed| {
            note(&events(3));
            say("Making room next to Windows", failed as f32 / 7.0);
            match failed {
                // a copy that Windows made for the check of the drive goes away by itself
                1 | 3 | 6 => std::thread::sleep(std::time::Duration::from_secs(8)),
                2 => note(&match mft::move_to_front(&d.letter, d.size.saturating_sub(d.free) + crate::steps::KEEP_FREE) {
                    Ok(n) => format!("file list: {} MB moved", n / MIB),
                    Err(e) => format!("file list: {e:#}"),
                }),
                // Windows' own tool puts the free space together
                4 => {
                    say("Making room next to Windows: moving files together. This can take a while", 0.6);
                    note(&powershell(&format!("$null=& defrag.exe {}: /X 2>&1; \"defrag: $LASTEXITCODE\"", d.letter)).unwrap_or_else(|e| format!("defrag: {e:#}")));
                }
                5 => {}
                _ => return false,
            }
            true
        },
    );
    let Some(e) = error else { return Ok(()) };
    let most = (d.size - reached) / GIB;
    if reached < d.size {
        disk::grow(d.disk, &d.guid, d.size).context("The drive could not get its old size back. Undo does that")?;
    }
    let less = if most > (crate::steps::MIN_ROOT + crate::steps::LIVE) / GIB + 1 {
        format!("It got {most} GB smaller, so a FloppaOS of {} GB should work.", most.saturating_sub(5))
    } else {
        "Restart the PC, open nothing else, and try again with a smaller size for FloppaOS.".into()
    };
    Err(e.context(format!("Windows could not make the drive smaller, also not in small steps. It has its old size again. {less} Windows says")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::bail;

    /// A Windows that only manages steps up to `most`, and nothing below `end`
    fn run(most: u64, end: u64) -> (u64, bool, u32) {
        let (mut size, mut calls) = (900 * GIB, 0);
        let (got, e) = in_steps(size, 800 * GIB, &mut |from, to| {
            assert_eq!(from, size);
            assert!(to < from && to >= 800 * GIB);
            calls += 1;
            if from - to > most || to < end {
                bail!("There are not enough resources to complete the operation.");
            }
            size = to;
            Ok(())
        }, &mut |n| n < 7);
        assert_eq!(got, size);
        (got / GIB, e.is_some(), calls)
    }

    #[test]
    fn small_steps_get_there() {
        assert_eq!(run(1000 * GIB, 0), (800, false, 1));
        assert_eq!(run(60 * GIB, 0), (800, false, 3));
        let (got, failed, calls) = run(0, 0);
        assert!(got == 900 && failed && calls == 7);
        // stuck half way: says how far it came
        let (got, failed, calls) = run(1000 * GIB, 850 * GIB);
        assert!((850..=852).contains(&got) && failed && calls <= TRIES, "{got} {calls}");
    }
}
