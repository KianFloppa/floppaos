// SPDX-License-Identifier: GPL-3.0-or-later
//! The clock's settings, for its page in System Settings, and the change-over from KDE's clock.
//!   clock --facts                       every clock with its settings
//!   clock --places                      all time zones: name, city, country
//!   clock --set WHICH KEY VALUE ...     WHICH: the number of a clock, or "all". Lists with "," between; "shortcut" is the key that opens it
//!   clock --script ...                  only shows what Plasma would be sent (tests)
//!   clock --take-over                   KDE's clocks in the taskbar become this one, in the same place, with all their settings. Only while
//!                                       the taskbar does not run: the system calls it right before each start (floppaos-clock.conf)
//!   clock --lines                       the core over lines of text (test.py)
mod settings;

use floppaclock::{Core, city, zone};
use serde_json::{Value, json};
use std::io::{Read, Write};

fn lines() {
    let mut core = Core::new();
    let (mut rest, mut buf) = (Vec::new(), [0u8; 65536]);
    let mut p = [libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 }, libc::pollfd { fd: core.timer(), events: libc::POLLIN, revents: 0 }];
    let say = |what: Value| { let mut o = std::io::stdout().lock(); if writeln!(o, "{what}").and_then(|()| o.flush()).is_err() { std::process::exit(0) } };
    loop {
        if unsafe { libc::poll(p.as_mut_ptr(), 2, -1) } < 0 { continue }
        if p[1].revents != 0 { core.due(); say(json!({"tick": core.ask(&json!(["now"]))})); }
        if p[0].revents != 0 {
            let n = std::io::stdin().read(&mut buf).unwrap_or(0);
            if n == 0 { return }
            rest.extend_from_slice(&buf[..n]);
            while let Some(i) = rest.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = rest.drain(..=i).collect();
                say(json!({"answer": core.ask(&serde_json::from_slice(&line).unwrap_or(Value::Null))}));
            }
        }
    }
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let show = args.first().is_some_and(|a| a == "--script");
    if show { args.remove(0); }
    let all: Vec<&str> = args.iter().map(String::as_str).collect();
    let script = match all.as_slice() {
        ["--lines"] => return lines(),
        ["--places"] => {
            let c = city::Cities::new(&city::language());
            return println!("{}", json!({"places": zone::all().iter().map(|(id, land)| json!([id, c.name(id), land])).collect::<Vec<_>>()}));
        }
        ["--take-over"] => return settings::take_over(),
        ["--facts"] => Some(settings::FACTS.to_string()),
        ["--set", which, pairs @ ..] => settings::set(which, pairs),
        _ => None,
    };
    let Some(script) = script else { eprintln!("clock --facts | --places | --set WHICH KEY VALUE ... | --take-over"); std::process::exit(2) };
    if show { return println!("{script}") }
    let said = settings::plasma(&script);
    if all[0] == "--facts" { return println!("{}", settings::facts(said.as_deref())) }
    let well = said.as_deref().is_some_and(|t| t.trim().is_empty());
    if !well { eprintln!("{}", said.unwrap_or_default()) }
    println!("{}", json!({"wrong": if well { "" } else { "The taskbar did not answer. Try again in a moment." }}));
}
