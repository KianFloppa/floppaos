// SPDX-License-Identifier: GPL-3.0-or-later
//! Sounds, each time in a program of their own that ends right after it: the library for them wants memory, and it reads files from apps.

use std::ffi::{CString, c_char, c_int, c_void};
use std::process::{Command, Stdio};

/// notifications --sound NAME FILE APP ENTRY
pub fn play(a: &[String]) {
    let theme = crate::config::read("kdeglobals").get("Sounds").and_then(|g| g.get("Theme")).cloned().unwrap_or_else(|| "ocean".into());
    let get = |i: usize| a.get(i).map(String::as_str).unwrap_or("");
    let all = [("event.id", get(0)), ("media.filename", get(1)), ("application.name", get(2)), ("application.id", get(3)), ("canberra.xdg-theme.name", &theme), ("canberra.cache-control", "never")];
    type Create = unsafe extern "C" fn(*mut *mut c_void) -> c_int;
    type Set = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int;
    type Done = unsafe extern "C" fn(*mut c_void, u32, c_int, *mut c_void);
    type Play = unsafe extern "C" fn(*mut c_void, u32, *mut c_void, Option<Done>, *mut c_void) -> c_int;
    unsafe extern "C" fn done(_: *mut c_void, _: u32, _: c_int, _: *mut c_void) { std::process::exit(0) }
    // SAFETY: the five functions as canberra.h describes them; everything lives until the program ends
    unsafe {
        let lib = libc::dlopen(c"libcanberra.so.0".as_ptr(), libc::RTLD_NOW);
        if lib.is_null() {
            return eprintln!("notifications: no libcanberra");
        }
        let f = |n: &std::ffi::CStr| libc::dlsym(lib, n.as_ptr());
        let (create, list, set, play) = (f(c"ca_context_create"), f(c"ca_proplist_create"), f(c"ca_proplist_sets"), f(c"ca_context_play_full"));
        if [create, list, set, play].iter().any(|p| p.is_null()) {
            return;
        }
        let (create, list, set, play): (Create, Create, Set, Play) = (std::mem::transmute(create), std::mem::transmute(list), std::mem::transmute(set), std::mem::transmute(play));
        let (mut c, mut p) = (std::ptr::null_mut(), std::ptr::null_mut());
        if create(&mut c) != 0 || list(&mut p) != 0 {
            return;
        }
        for (k, v) in all.iter().filter(|(_, v)| !v.is_empty()) {
            if let (Ok(k), Ok(v)) = (CString::new(*k), CString::new(*v)) {
                set(p, k.as_ptr(), v.as_ptr());
            }
        }
        if play(c, 0, p, Some(done), std::ptr::null_mut()) == 0 {
            std::thread::sleep(std::time::Duration::from_secs(30)); // "done" ends it; no app may play for longer
        }
    }
}

const PLACE: [&str; 4] = ["-n", "route-settings", "0", "restore.stream.Output/Audio.media.role:Notification"];

fn marker() -> std::path::PathBuf { crate::config::state_home().join("floppaos/notification-sounds-off") }

/// notifications --sounds off|on: the volume "Messages and warnings" of the sound panel, muted while nobody wants to be disturbed. On again
/// only when it was us
pub fn mute(off: bool) {
    if !off && !marker().exists() {
        return;
    }
    let ask = Command::new("pw-metadata").args(PLACE).stderr(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    // update: id:0 key:'restore...' value:'{"mute": false, "volumes": [1.0], "channels": ["MONO"]}' type:'...'
    let now = ask.split_once("value:'").and_then(|(_, v)| v.split_once("' type:")).and_then(|(v, _)| serde_json::from_str::<serde_json::Value>(v).ok());
    let mut now = now.filter(|v| v.is_object()).unwrap_or_else(|| serde_json::json!({"mute": false, "volumes": [1.0], "channels": ["MONO"]}));
    if off {
        if now["mute"] == true {
            return; // muted by hand: it stays so afterwards
        }
        let _ = std::fs::create_dir_all(marker().parent().expect("it has a folder")).and_then(|_| std::fs::write(marker(), ""));
    } else {
        let _ = std::fs::remove_file(marker());
    }
    now["mute"] = off.into();
    let _ = Command::new("pw-metadata").args(PLACE).args([&now.to_string(), "Spa:String:JSON"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
}
