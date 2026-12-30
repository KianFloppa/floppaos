// SPDX-License-Identifier: GPL-3.0-or-later
//! What programs are called, KDE's settings for the volume keys, and own names for devices

use pulse::proplist::{Proplist, properties as key};
use serde_json::{Map, Value, json};
use std::path::PathBuf;

pub struct App {
    pub name: String,
    pub icon: String,
    /// what it plays, "" when that says nothing
    pub what: String,
}

/// Programs that call themselves by the name of a part, or by the file name of a game
const KNOWN: &[(&str, &str, &str)] = &[
    ("discovery", "THE FINALS", "steam_icon_2073850"), ("discord", "Discord", "discord"), ("vesktop", "Discord", "vesktop"), ("legcord", "Discord", "legcord"), ("webcord", "Discord", "webcord"),
    ("chrome", "Google Chrome", "google-chrome"), ("chromium", "Chromium", "chromium"), ("floppa-browser", "Floppa Browser", "floppa-browser"), ("firefox", "Firefox", "firefox"),
    ("brave", "Brave", "brave-browser"), ("steamwebhelper", "Steam", "steam"), ("steam", "Steam", "steam"), ("spotify", "Spotify", "spotify"), ("obs", "OBS Studio", "com.obsproject.Studio"),
    ("floppa-studio", "Floppa Studio", "floppa-studio"), ("floppacut", "Floppa Cut", "floppa-cut"), ("floppabeats", "Floppa Beats", "floppa-beats"), ("cs2", "Counter-Strike 2", "steam_icon_730"), ("pioneergame", "ARC Raiders", "steam_icon_1808500"),
    ("mpv", "mpv", "mpv"), ("vlc", "VLC", "vlc"), ("teamspeak", "TeamSpeak", "teamspeak3"), ("fortniteclient-win64-shipping", "Fortnite", "applications-games"),
];

fn get(p: &Proplist, k: &str) -> String {
    p.get_str(k).unwrap_or_default().trim().to_string()
}

pub fn app(p: &Proplist, stream: &str) -> Option<App> {
    let id = get(p, key::APPLICATION_ID);
    let role = get(p, key::MEDIA_ROLE);
    // level meters, the sounds of the system (they have a volume of their own) and parts of the sound system itself
    if id == "org.PulseAudio.pavucontrol" || get(p, "stream.monitor") == "true" || role == "event" || role == "filter" || stream == "Peak detect" || stream == "Speaker test" || get(p, key::APPLICATION_NAME) == "libcanberra" {
        return None;
    }
    let (said, binary, media) = (get(p, key::APPLICATION_NAME), get(p, key::APPLICATION_PROCESS_BINARY), get(p, key::MEDIA_NAME));
    let plain = |s: &str| {
        let s = s.rsplit(['/', '\\']).next().unwrap_or(s).to_lowercase();
        s.trim_end_matches(".exe").trim_end_matches("-bin").to_string()
    };
    let known = [&binary, &said, &id].into_iter().find_map(|s| {
        let s = plain(s);
        KNOWN.iter().find(|k| s == k.0 || s.starts_with(k.0) && matches!(s.as_bytes().get(k.0.len()), Some(b'-' | b'.' | b'_' | b' ')))
    });
    let general = |s: &str| {
        let s = s.to_lowercase();
        s.is_empty() || s.contains("voiceengine") || s.starts_with("wine") || s.starts_with("alsa plug-in") || s.starts_with("electron") || s == "pipewire" || s == "sdl application" || s == "audiostream"
    };
    let own = [&said, &binary, &media].into_iter().find(|s| !general(s)).cloned().unwrap_or_else(|| if said.is_empty() { "A program".into() } else { said.clone() });
    let own = own.strip_suffix(".exe").unwrap_or(&own).to_string();
    let icon = get(p, key::APPLICATION_ICON_NAME);
    let steam = get(p, "application.process.id").parse::<u32>().ok().filter(|_| known.is_none()).and_then(steam_game);
    let (name, icon) = match (known, steam) {
        (Some(k), _) => (k.1.to_string(), k.2.to_string()),
        (_, Some((n, i))) => (n.unwrap_or(own), i),
        _ => (own, if icon.is_empty() { plain(&binary) } else { icon }),
    };
    let what = if general(&media) || media == name || media == said || ["playback", "audio stream", "output", "record", "playstream", "audio-volume-change", "recordstream", "input"].contains(&media.to_lowercase().as_str()) { String::new() } else { media };
    Some(App { name, icon, what })
}

/// A game started by Steam: its number stands in the environment of the program
fn steam_game(pid: u32) -> Option<(Option<String>, String)> {
    let e = std::fs::read(format!("/proc/{pid}/environ")).ok()?;
    let id = e.split(|b| *b == 0).find_map(|v| std::str::from_utf8(v).ok()?.strip_prefix("SteamAppId=").map(String::from)).filter(|i| i != "0" && !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit()))?;
    let home = PathBuf::from(std::env::var_os("HOME")?).join(".local/share/Steam");
    let folders = std::fs::read_to_string(home.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    let quoted = |l: &str, k: &str| l.trim().strip_prefix(&format!("\"{k}\"")).map(|r| r.trim().trim_matches('"').to_string());
    let name = std::iter::once(home).chain(folders.lines().filter_map(|l| quoted(l, "path")).map(PathBuf::from)).find_map(|f| {
        let t = std::fs::read_to_string(f.join(format!("steamapps/appmanifest_{id}.acf"))).ok()?;
        t.lines().find_map(|l| quoted(l, "name"))
    });
    Some((name, format!("steam_icon_{id}")))
}

fn config(f: &str) -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")).join(f)
}

/// (name in KDE's file, what it is when nothing stands there)
const KEYS: &[(&str, &str)] = &[("VolumeStep", "5"), ("RaiseMaximumVolume", "false"), ("AudioFeedback", "true"), ("VolumeOsd", "true"), ("MicrophoneSensitivityOsd", "true"), ("MuteOsd", "true"), ("PushToTalkOsd", "true"), ("MutedMicrophoneReminderOsd", "true"), ("DefaultOutputDeviceOsd", "true")];

pub fn settings() -> Value {
    let t = std::fs::read_to_string(config("plasmaparc")).unwrap_or_default();
    let general = t.split("[General]").nth(1).unwrap_or("").split("\n[").next().unwrap_or("").to_string();
    Value::Object(KEYS.iter().map(|(k, d)| {
        let v = general.lines().find_map(|l| l.strip_prefix(k)?.trim_start_matches("[$i]").strip_prefix('=')).unwrap_or(d).trim();
        ((*k).to_string(), v.parse::<i64>().map_or(json!(v == "true"), |n| json!(n)))
    }).collect::<Map<_, _>>())
}

pub fn set(k: &str, v: &str) {
    let fits = KEYS.iter().any(|x| x.0 == k && if x.1 == "true" || x.1 == "false" { v == "true" || v == "false" } else { v.parse::<u32>().is_ok_and(|n| (1..=25).contains(&n)) });
    if fits {
        // KDE's service for the keys hears about it at once
        let _ = std::process::Command::new("kwriteconfig6").args(["--notify", "--file", "plasmaparc", "--group", "General", "--key", k, v]).status();
    }
}

// ---- own names for devices: the same file and form as KDE's, so names given there stay

fn file() -> PathBuf {
    config("wireplumber/wireplumber.conf.d/00-plasma-pa.conf")
}

fn section(name: &str) -> &'static str {
    if name.starts_with("bluez_") { "monitor.bluez.rules" } else { "monitor.alsa.rules" }
}

fn rules() -> Map<String, Value> {
    let t = std::fs::read_to_string(file()).unwrap_or_default();
    serde_json::from_str::<Value>(&t).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

pub fn renamed() -> Map<String, Value> {
    let mut out = Map::new();
    for list in rules().values().filter_map(Value::as_array) {
        for r in list {
            for m in r["matches"].as_array().into_iter().flatten() {
                if let (Some(n), Some(d)) = (m["node.name"].as_str(), r["actions"]["update-props"]["node.description"].as_str()) {
                    out.insert(n.into(), json!(d));
                }
            }
        }
    }
    out
}

pub fn rename(name: &str, to: &str) {
    let mut all = rules();
    let to: String = to.chars().filter(|c| !c.is_control()).take(80).collect();
    let list = all.entry(section(name)).or_insert_with(|| json!([]));
    if let Some(l) = list.as_array_mut() {
        l.retain(|r| !r["matches"].as_array().is_some_and(|m| m.iter().any(|m| m["node.name"] == name)));
        if !to.trim().is_empty() {
            l.push(json!({"matches": [{"node.name": name, "port.monitor": "!true"}], "actions": {"update-props": {"node.description": to.trim(), "node.nick": to.trim()}}}));
        }
    }
    let f = file();
    let part = f.with_extension("part");
    let ok = f.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::write(&part, serde_json::to_string_pretty(&Value::Object(all)).unwrap_or_default()).is_ok() && std::fs::rename(&part, &f).is_ok();
    if ok {
        // the names are given when a device is found: the part that finds them starts again, the sound is away for a moment
        let _ = std::process::Command::new("systemctl").args(["--user", "restart", "wireplumber.service", "pipewire.service"]).status();
    }
}
