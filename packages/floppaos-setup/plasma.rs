// Asks the running desktop. Only Plasma itself may change its desktop and taskbar: it gets a few lines of its own scripting language.
// Used by living.rs and taskbar_look.rs. SPDX-License-Identifier: GPL-3.0-or-later
use std::process::Command;

/// The text in busctl's answer: {"type":"s","data":["..."]}
pub fn answer(json: &str) -> Option<String> {
    let mut c = json.split_once("\"data\"")?.1.split_once('"')?.1.chars();
    let mut out = String::new();
    loop {
        match c.next()? {
            '"' => return Some(out),
            '\\' => match c.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'u' => out.push(char::from_u32(u32::from_str_radix(&c.by_ref().take(4).collect::<String>(), 16).ok()?)?),
                x => out.push(x),
            },
            x => out.push(x),
        }
    }
}

pub fn run(script: &str) -> Option<String> {
    let o = Command::new("busctl").args(["--user", "--json=short", "--timeout=8", "call", "org.kde.plasmashell", "/PlasmaShell", "org.kde.PlasmaShell", "evaluateScript", "s", script]).output().ok()?;
    o.status.success().then(|| answer(&String::from_utf8_lossy(&o.stdout))).flatten()
}
