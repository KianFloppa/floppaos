// Restarts the taskbar (Plasma's desktop shell), like "Restart Windows Explorer" in the Task Manager of Windows. Open windows and
// games are not touched: they belong to KWin. Runs as a service of the user (floppaos-taskbar.service): started out of the taskbar
// itself it would be stopped together with it.
//   taskbar               restart it now (right-click menu of the taskbar, Win+Ctrl+Shift+B)
//   taskbar after-reset   after a crash report of the kernel: only when it was the graphics card, whose reset freezes the taskbar
// SPDX-License-Identifier: GPL-3.0-or-later
use std::os::unix::fs::MetadataExt;
use std::process::Command;
use std::time::{Duration, Instant};
use std::{fs, thread};

const SHELL: &str = "plasma-plasmashell.service";
const PATIENCE: Duration = Duration::from_secs(3);
const KILL: i32 = 9;

unsafe extern "C" {
    safe fn kill(pid: i32, signal: i32) -> i32;
}

fn systemctl(args: &[&str]) -> bool {
    Command::new("systemctl").arg("--user").args(args).status().is_ok_and(|s| s.success())
}

/// This user's taskbars. One is normal; one that was started by hand counts too
fn shells() -> Vec<i32> {
    let me = fs::metadata("/proc/self").map_or(u32::MAX, |m| m.uid());
    let all = fs::read_dir("/proc").into_iter().flatten().flatten();
    all.filter_map(|e| {
        let pid = e.file_name().to_str()?.parse().ok()?;
        let name = fs::read_to_string(e.path().join("comm")).ok()?;
        // a dead one that nobody has cleared away yet has no memory map any more
        let alive = fs::read_link(e.path().join("exe")).is_ok();
        (name.trim_end() == "plasmashell" && alive && e.metadata().ok()?.uid() == me).then_some(pid)
    })
    .collect()
}

fn wait(most: Duration, done: impl Fn() -> bool) -> bool {
    let end = Instant::now() + most;
    while !done() {
        if Instant::now() > end {
            return false;
        }
        thread::sleep(Duration::from_millis(50));
    }
    true
}

/// Wi-Fi cards write such crash reports too: only a graphics driver counts
fn graphics_reset() -> bool {
    let reports = fs::read_dir("/sys/class/devcoredump").into_iter().flatten().flatten();
    reports.filter_map(|r| fs::read_link(r.path().join("failing_device/driver")).ok())
        .any(|d| d.file_name().is_some_and(|n| n == "amdgpu" || n == "xe" || n == "i915"))
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("after-reset") {
        if !graphics_reset() {
            return;
        }
        thread::sleep(Duration::from_secs(4)); // the card and KWin first
    }
    let old = shells();
    let _ = systemctl(&["reset-failed", SHELL]); // after a few crashes in a row systemd would refuse to start it
    systemctl(&["--no-block", "restart", SHELL]);
    if !wait(PATIENCE, || shells().iter().all(|p| !old.contains(p))) {
        // it hangs
        for pid in shells().into_iter().filter(|p| old.contains(p)) {
            kill(pid, KILL);
        }
    }
    let new = || shells().iter().any(|p| !old.contains(p));
    // one started by hand was in the way of the first try
    if !wait(PATIENCE, new) && !(systemctl(&["restart", SHELL]) && wait(PATIENCE, new)) {
        eprintln!("the taskbar did not come back");
        std::process::exit(1);
    }
}
