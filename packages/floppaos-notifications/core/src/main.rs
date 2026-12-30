// SPDX-License-Identifier: GPL-3.0-or-later
//! All messages of the PC: the service that apps talk to (org.freedesktop.Notifications, KDE's progress of copying and downloading, the part
//! for sandboxed apps), what is remembered of them, and Do not disturb. It runs on its own (floppaos-notifications.service), so nothing gets
//! lost while the taskbar restarts. What is seen is drawn by the taskbar (../ui), which talks to it over a socket, one JSON text per line.
//!
//! It says: "state" (numbers, Do not disturb, settings), "popups" (what is on the screen now), "history" (all by app, only while the list is
//! open), "note" (one of them changed), "show" (please open the list). What it is told, one list each:
//!
//!   ["open"] ["close"]                             the list of all messages
//!   ["shown",[KEY,...]] ["hold",KEY,BOOL]          popups that can be seen, and one that stays because the mouse is over it
//!   ["seen",KEY] ["dismiss",KEY] ["expire",KEY] ["dismiss-group",GROUP] ["clear"] ["hide",KEY,BOOL]
//!   ["action",KEY,NAME,TOKEN] ["reply",KEY,TEXT]   NAME "default": a click on the message itself
//!   ["pause",KEY,BOOL] ["cancel",KEY]
//!   ["dnd",UNTIL] ["dnd-toggle"]                   UNTIL: milliseconds since 1970, 0: off
//!   ["fullscreen",BOOL] ["mirrored",BOOL]          what is on the screen

mod apps;
mod bus;
mod clock;
mod config;
mod core;
mod job;
mod note;
mod panel;
mod picture;
mod sound;
mod text;
mod value;

pub fn uid() -> u32 {
    // SAFETY: cannot fail
    unsafe { libc::getuid() }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("--sound") => sound::play(&a[1..]),
        Some("--sounds") => sound::mute(a.get(1).is_some_and(|w| w == "off")),
        Some(_) => println!("The service for messages on the desktop. It starts by itself: systemctl --user status floppaos-notifications"),
        None => core::run(),
    }
}
