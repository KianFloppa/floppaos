// SPDX-License-Identifier: GPL-3.0-or-later
//! From what BlueZ says to what the panel shows, and what went wrong in plain words.

use crate::radio::Lock;
use crate::world::{ADAPTER, BATTERY, DEVICE, NETWORK, PLAYER, World, chip, clean, kind};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

/// A device that is being paired, and what it wants to know
#[derive(Default, Clone)]
pub struct Pair {
    pub dev: String,
    /// "pairing", "connecting", "confirm" (is it the same number?), "show" (type this one there), "type" (type here what it shows), "pin", "allow"
    pub step: &'static str,
    pub code: String,
    /// how many numbers of the code were typed on the keyboard so far
    pub entered: i64,
    /// what it wants to do ("allow")
    pub wants: &'static str,
}

/// What the program itself knows on top
#[derive(Default)]
pub struct Own {
    pub ready: bool,
    pub lock: Lock,
    /// the list of new devices is open
    pub adding: bool,
    pub searching: bool,
    pub pair: Option<Pair>,
    pub error: String,
    /// true: connecting, false: disconnecting
    pub busy: HashMap<String, bool>,
    /// waits for the internet of these
    pub waits: HashSet<String>,
    /// seen in this search, and how near in coarse steps, so that rows do not jump
    pub near: HashMap<String, i64>,
}

const PUSH: u32 = 0x1105;
const FILES: u32 = 0x1106;
const DUN: u32 = 0x1103;
const NAP: u32 = 0x1116;
const PLAYS: [u32; 5] = [0x1108, 0x110b, 0x111e, 0x184e, 0x1850];

/// Three steps, and it takes more than a little to leave one
pub fn step(before: Option<i64>, dbm: i64) -> i64 {
    let of = |d: i64| if d >= -60 { 2 } else if d >= -78 { 1 } else { 0 };
    match before {
        Some(b) if of(dbm + 7) == b || of(dbm - 7) == b => b,
        _ => of(dbm),
    }
}

pub fn says(kind: &str) -> &'static str {
    match kind {
        "headset" => "Headset",
        "headphones" => "Headphones",
        "audio" => "Audio device",
        "keyboard" => "Keyboard",
        "mouse" => "Mouse",
        "gamepad" => "Controller",
        "tablet" => "Drawing tablet",
        "phone" => "Phone",
        "computer" => "Computer",
        "camera" => "Camera",
        "printer" => "Printer",
        "network" => "Network device",
        "modem" => "Modem",
        "watch" => "Watch",
        _ => "Other device",
    }
}

fn kind_of(w: &World, d: &str) -> &'static str {
    let get = |k| w.get(d, DEVICE, k);
    match kind(get("Class").num(), get("Appearance").num(), get("Icon").text()) {
        // it did not say what it is, but what it can do
        "other" if PLAYS.iter().any(|u| w.offers(d, *u)) => "audio",
        k => k,
    }
}

/// Its name, with the chip when two chips know the same device
fn name(w: &World, d: &str) -> String {
    let addr = w.get(d, DEVICE, "Address");
    let twice = w.each(DEVICE).iter().filter(|o| w.get(o, DEVICE, "Address") == addr && shown(w, o)).count() > 1;
    if twice { format!("{} ({})", w.name(d), chip(d)) } else { w.name(d) }
}

pub fn shown(w: &World, d: &str) -> bool {
    let get = |k| w.get(d, DEVICE, k).yes();
    (get("Paired") || get("Connected")) && !get("Blocked")
}

fn details(w: &World, d: &str, what: &str) -> Vec<[String; 2]> {
    let get = |k| w.get(d, DEVICE, k);
    let yes = |k| if get(k).yes() { "Yes" } else { "No" }.to_string();
    let own = clean(get("Name").text());
    let a = get("Adapter").text();
    let mut l = vec![["Kind".into(), says(what).into()]];
    if !own.is_empty() && own != w.name(d) {
        l.push(["Its own name".into(), own]);
    }
    l.push(["Address".into(), get("Address").text().into()]);
    l.push(["Paired".into(), yes("Paired")]);
    l.push(["Trusted".into(), yes("Trusted")]);
    l.push(["Adapter".into(), format!("{} ({})", clean(w.get(a, ADAPTER, "Alias").text()), chip(a))]);
    l
}

fn device(w: &World, o: &Own, d: &str) -> Value {
    let what = kind_of(w, d);
    let on = w.get(d, DEVICE, "Connected").yes();
    let state = match o.busy.get(d) { Some(true) => "connecting", Some(false) => "leaving", None if on => "on", None => "off" };
    let battery = w.get(d, BATTERY, "Percentage");
    let player = w.player(d).filter(|_| on).map(|p| {
        let track = w.get(p, PLAYER, "Track");
        let of = |k| clean(track.at(k).text());
        json!({"status": w.get(p, PLAYER, "Status").text(), "title": of("Title"), "artist": of("Artist"), "album": of("Album")})
    });
    json!({"key": d, "name": name(w, d), "kind": what, "says": says(what), "state": state, "battery": battery.there().then(|| battery.num()),
        "send": w.offers(d, PUSH), "browse": w.offers(d, FILES), "internet": if w.offers(d, NAP) { "nap" } else if w.offers(d, DUN) { "dun" } else { "" },
        "online": if w.get(d, NETWORK, "Connected").yes() { "on" } else if o.waits.contains(d) { "connecting" } else { "off" },
        "sound": on && PLAYS.iter().any(|u| w.offers(d, *u)), "player": player, "details": details(w, d, what)})
}

pub fn there(w: &World, o: &Own) -> bool { !w.adapters().is_empty() || o.lock.there }
pub fn on(w: &World, o: &Own) -> bool { o.ready && !o.lock.off && w.powered() }

pub fn state(w: &World, o: &Own) -> String {
    let on = on(w, o);
    let pairing = o.pair.as_ref().map_or("", |p| &p.dev);
    let mut known: Vec<(bool, String, &str)> = vec![];
    let mut found = vec![];
    for d in w.each(DEVICE) {
        let get = |k| w.get(d, DEVICE, k);
        if !on || d == pairing || !w.get(get("Adapter").text(), ADAPTER, "Powered").yes() {
            continue;
        }
        if shown(w, d) {
            known.push((!get("Connected").yes(), w.name(d).to_lowercase(), d));
        } else if let Some(near) = o.near.get(d).filter(|_| o.adding && !get("Blocked").yes()) {
            let (what, name) = (kind_of(w, d), name(w, d));
            found.push(((!w.named(d), -near, name.to_lowercase(), d), json!({"key": d, "name": name, "named": w.named(d), "kind": what, "says": says(what)})));
        }
    }
    known.sort();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    let devices: Vec<Value> = known.iter().map(|k| device(w, o, k.2)).collect();
    let (icon, tip) = tray(w, o, on, &devices);
    let pair = o.pair.as_ref().map(|p| {
        let what = kind_of(w, &p.dev);
        json!({"key": p.dev, "name": name(w, &p.dev), "kind": what, "says": says(what), "step": p.step, "code": p.code, "entered": p.entered, "wants": p.wants})
    });
    json!({"type": "state", "ready": o.ready, "there": there(w, o), "on": on, "hard": o.lock.hard, "airplane": o.lock.airplane, "icon": icon, "tip": tip,
        "devices": devices, "found": found.into_iter().map(|f| f.1).collect::<Vec<_>>(), "adding": o.adding, "searching": o.searching, "pair": pair, "error": o.error}).to_string()
}

fn tray(w: &World, o: &Own, on: bool, devices: &[Value]) -> (&'static str, String) {
    if !on {
        let tip = if !there(w, o) { "No Bluetooth in this PC" } else if o.lock.hard { "Bluetooth is off by a switch or key of this PC" } else if o.lock.airplane && o.lock.off { "Bluetooth is off (airplane mode)" } else { "Bluetooth is off" };
        return ("network-bluetooth-inactive", tip.into());
    }
    // a device that is being paired is connected too, but not yet of any use
    let here: Vec<String> = devices.iter().filter(|d| w.get(d["key"].as_str().unwrap_or(""), DEVICE, "Connected").yes())
        .map(|d| format!("{}{}", d["name"].as_str().unwrap_or(""), d["battery"].as_i64().map_or(String::new(), |b| format!(", battery {b} %")))).collect();
    match here.len() {
        0 => ("network-bluetooth", "Nothing connected".into()),
        1 => ("network-bluetooth-activated", format!("Connected: {}", here[0])),
        n => ("network-bluetooth-activated", format!("{n} devices connected\n{}", here.join("\n"))),
    }
}

/// Why a connection did not work: BlueZ's word for it, or for old versions its text. None: that is no error
pub fn why(name: &str, error: &str, text: &str) -> Option<String> {
    let has = |l: &[&str]| l.iter().any(|t| text.contains(t) || error.ends_with(t));
    Some(if has(&["AlreadyConnected", "already-connected", "canceled"]) {
        return None;
    } else if has(&["key-missing", "KeyMissing"]) {
        format!("{name} does not know this PC any more. Forget it here and pair it again.")
    } else if has(&["page-timeout", "connection-timeout", "Host is down", "Page Timeout", "abort-by-local", "aborted-by-local", "create-socket", "ConnectionAttemptFailed", ".NoReply"]) {
        format!("{name} does not answer. Is it switched on and near this PC?")
    } else if has(&["refused", "abort-by-remote", "aborted-by-remote", "AuthenticationRejected"]) {
        format!("{name} refused the connection. It may be connected to something else.")
    } else if has(&["profile-unavailable", "ProfileUnavailable", "NotAvailable", "not-supported", "Protocol not available"]) {
        format!("{name} offers nothing that this PC can connect to.")
    } else if has(&["busy", "InProgress", "concurrent-connection-limit"]) {
        format!("{name} is busy. Try it again in a moment.")
    } else if has(&["NotReady", "not-powered"]) {
        "Bluetooth is not ready yet. Try it again in a moment.".into()
    } else if has(&["DoesNotExist", "UnknownObject", "UnknownMethod"]) {
        format!("{name} is not there any more.")
    } else if has(&["AccessDenied", "NotAuthorized"]) {
        "You are not allowed to use Bluetooth.".into()
    } else {
        format!("Could not connect to {name}.")
    })
}

/// And why pairing did not
pub fn why_pair(name: &str, error: &str, text: &str) -> Option<String> {
    let is = |e: &str| error.ends_with(e);
    Some(if is("AuthenticationCanceled") {
        format!("{name} stopped the pairing.")
    } else if is("AuthenticationFailed") {
        format!("{name} did not accept the code, or it is no longer in pairing mode.")
    } else if is("AuthenticationTimeout") {
        format!("Pairing with {name} took too long. Try it again.")
    } else if is("AuthenticationRejected") {
        format!("{name} refused to pair.")
    } else if is("ConnectionAttemptFailed") {
        format!("{name} does not answer. Is it in pairing mode and near this PC?")
    } else {
        return why(name, error, text).map(|w| if w.starts_with("Could not") { format!("Could not pair with {name}.") } else { w });
    })
}

/// What a device wants to do with this PC, from the number of the service
pub fn service(uuid: &str) -> &'static str {
    match uuid.get(4..8).unwrap_or("").to_lowercase().as_str() {
        "1124" | "1812" => "control this PC as a keyboard, mouse or controller",
        "1108" | "110a" | "110b" | "110d" | "110c" | "110e" | "111e" | "1112" | "111f" => "play sound or make calls",
        "1105" | "1106" => "send files",
        "1115" | "1116" | "1117" => "use the network",
        _ => "",
    }
}

/// The ways a headset can work, from what "pactl -f json list cards" says: (its card, [id, name], the one that is on)
pub fn sound(all: &str, address: &str) -> Option<(String, Vec<[String; 2]>, String)> {
    let all: Value = serde_json::from_str(all).ok()?;
    let want = format!("bluez_card.{}", address.replace(':', "_"));
    let c = all.as_array()?.iter().find(|c| c["name"].as_str() == Some(&want))?;
    let mut l: Vec<(i64, [String; 2])> = vec![];
    for (id, p) in c["profiles"].as_object()? {
        let of = match id.as_str() {
            _ if p["available"] == false => continue,
            i if i.starts_with("a2dp-sink") || i == "bap-sink" => "Music",
            i if i.starts_with("headset-head-unit") || i.starts_with("handsfree") => "Calls with microphone",
            i if i.starts_with("bap-duplex") => "Music with microphone",
            i if i.starts_with("audio-gateway") || i.starts_with("a2dp-source") || i.starts_with("bap-source") => "Its sound on this PC",
            _ => continue,
        };
        let codec = p["description"].as_str().unwrap_or("").rsplit_once("codec ").map(|c| c.1.trim_end_matches(')'));
        l.push((-p["priority"].as_i64().unwrap_or(0), [id.clone(), codec.map_or(of.to_string(), |c| format!("{of} ({c})"))]));
    }
    l.sort();
    Some((want, l.into_iter().map(|p| p.1).collect(), c["active_profile"].as_str().unwrap_or("").into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::V;

    fn t(s: &str) -> V { V::Text(s.into()) }
    fn put(w: &mut World, p: &str, i: &str, l: &[(&str, V)]) -> bool { w.put(p, i, V::Map(l.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()), &V::Nothing) }
    fn world() -> World {
        let mut w = World::default();
        for h in ["hci0", "hci1"] {
            put(&mut w, &format!("/org/bluez/{h}"), ADAPTER, &[("Powered", V::Yes(true)), ("Alias", t("floppa-pc"))]);
        }
        w
    }
    fn dev(w: &mut World, h: &str, n: usize, name: &str, more: &[(&str, V)]) -> String {
        let p = format!("/org/bluez/{h}/dev_{n}");
        put(w, &p, DEVICE, &[("Adapter", t(&format!("/org/bluez/{h}"))), ("Alias", t(name)), ("Name", t(name)), ("Address", t(&format!("00:00:00:00:00:{n:02}")))]);
        put(w, &p, DEVICE, more);
        p
    }
    fn own() -> Own { Own { ready: true, ..Own::default() } }
    fn see(w: &World, o: &Own) -> Value { serde_json::from_str(&state(w, o)).unwrap() }
    fn names(v: &Value) -> Vec<&str> { v.as_array().unwrap().iter().map(|d| d["name"].as_str().unwrap()).collect() }

    #[test]
    fn connected_first_then_by_name() {
        let mut w = world();
        let paired = ("Paired", V::Yes(true));
        dev(&mut w, "hci0", 1, "zebra", &[paired.clone()]);
        dev(&mut w, "hci0", 2, "Apple", &[paired.clone()]);
        let p = dev(&mut w, "hci0", 3, "Xbox", &[paired.clone(), ("Connected", V::Yes(true)), ("Class", V::Num(0x508))]);
        dev(&mut w, "hci0", 4, "blocked", &[paired.clone(), ("Blocked", V::Yes(true))]);
        dev(&mut w, "hci0", 5, "stranger", &[]);
        put(&mut w, &p, BATTERY, &[("Percentage", V::Num(80))]);
        let s = see(&w, &own());
        assert_eq!(names(&s["devices"]), ["Xbox", "Apple", "zebra"]);
        assert_eq!((s["devices"][0]["kind"].as_str(), s["tip"].as_str(), s["icon"].as_str()), (Some("gamepad"), Some("Connected: Xbox, battery 80 %"), Some("network-bluetooth-activated")));
        assert!(s["found"].as_array().unwrap().is_empty());
    }
    #[test]
    fn the_same_on_two_chips() {
        let mut w = world();
        for h in ["hci0", "hci1"] {
            dev(&mut w, h, 1, "Mouse", &[("Paired", V::Yes(true))]);
        }
        assert_eq!(names(&see(&w, &own())["devices"]), ["Mouse (hci0)", "Mouse (hci1)"]);
        put(&mut w, "/org/bluez/hci1", ADAPTER, &[("Powered", V::Yes(false))]);
        assert_eq!(see(&w, &own())["devices"].as_array().unwrap().len(), 1);
    }
    #[test]
    fn new_ones_by_how_near() {
        let mut w = world();
        let mut o = Own { adding: true, ..own() };
        for (n, name, near) in [(1, "far", 0), (2, "near", 2), (3, "also near", 2)] {
            let p = dev(&mut w, "hci0", n, name, &[]);
            o.near.insert(p, near);
        }
        let p = dev(&mut w, "hci0", 9, "", &[("Alias", t("00-00-00-00-00-09"))]);
        o.near.insert(p, 2);
        assert_eq!(names(&see(&w, &o)["found"]), ["also near", "near", "far", "00-00-00-00-00-09"]);
        assert_eq!((step(None, -50), step(Some(2), -65), step(Some(2), -70), step(None, -90)), (2, 2, 1, 0));
    }
    #[test]
    fn off() {
        let mut w = world();
        dev(&mut w, "hci0", 1, "a", &[("Paired", V::Yes(true))]);
        let mut o = Own { lock: Lock { there: true, off: true, hard: false, airplane: true }, ..own() };
        let s = see(&w, &o);
        assert_eq!((s["on"].as_bool(), names(&s["devices"]).len(), s["tip"].as_str()), (Some(false), 0, Some("Bluetooth is off (airplane mode)")));
        o.lock = Lock::default();
        assert_eq!(see(&World::default(), &o)["tip"], "No Bluetooth in this PC");
    }
    #[test]
    fn kinds() {
        assert_eq!([kind(0x240404, 0, ""), kind(0x240418, 0, ""), kind(0x240414, 0, ""), kind(0x5a020c, 0, "phone"), kind(0x2540, 0, ""), kind(0x2580, 0, ""), kind(0x2508, 0, ""), kind(0x2594, 0, "")], ["headset", "headphones", "audio", "phone", "keyboard", "mouse", "gamepad", "tablet"]);
        assert_eq!([kind(0, 961, ""), kind(0, 962, ""), kind(0, 964, "input-gaming"), kind(0, 192, ""), kind(0, 0, "audio-headset"), kind(0, 0, "")], ["keyboard", "mouse", "gamepad", "watch", "headset", "other"]);
    }
    #[test]
    fn names_from_strangers() {
        assert_eq!(clean("a\nb\t c\u{202e}\u{0}  "), "a b c");
        assert_eq!(clean(&"x".repeat(500)).len(), 80);
        assert_eq!(clean("<b>Tom's</b> Kopfhörer 耳机"), "<b>Tom's</b> Kopfhörer 耳机");
    }
    #[test]
    fn errors() {
        let e = |t: &str| why("X", "org.bluez.Error.Failed", t);
        assert!(e("br-connection-canceled").is_none() && why("X", "org.bluez.Error.AlreadyConnected", "").is_none());
        assert!(e("br-connection-page-timeout").unwrap().contains("does not answer") && e("Host is down").unwrap().contains("does not answer"));
        assert!(e("le-connection-key-missing").unwrap().contains("pair it again"));
        assert_eq!(e("something new").unwrap(), "Could not connect to X.");
        assert!(why("X", "org.bluez.Error.BREDR.ProfileUnavailable", "").unwrap().contains("offers nothing"));
        assert_eq!(why_pair("X", "org.bluez.Error.Failed", "?").unwrap(), "Could not pair with X.");
        assert!(why_pair("X", "org.bluez.Error.AuthenticationTimeout", "").unwrap().contains("too long"));
    }
    #[test]
    fn sound_modes() {
        let t = r#"[{"name":"alsa_card.x","profiles":{}},{"name":"bluez_card.AA_BB","active_profile":"a2dp-sink","profiles":{"off":{"description":"Off","priority":0,"available":true},
            "a2dp-sink-sbc":{"description":"High Fidelity Playback (A2DP Sink, codec SBC)","priority":16,"available":true},"a2dp-sink":{"description":"High Fidelity Playback (A2DP Sink, codec AAC)","priority":20,"available":true},
            "headset-head-unit":{"description":"Headset Head Unit (HSP/HFP, codec mSBC)","priority":3,"available":true}}}]"#;
        let (card, l, now) = sound(t, "AA:BB").unwrap();
        assert_eq!((card.as_str(), now.as_str()), ("bluez_card.AA_BB", "a2dp-sink"));
        assert_eq!(l.iter().map(|p| p[1].as_str()).collect::<Vec<_>>(), ["Music (AAC)", "Music (SBC)", "Calls with microphone (mSBC)"]);
        assert!(sound(t, "CC:DD").is_none() && sound("nonsense", "AA:BB").is_none());
    }
    #[test]
    fn only_what_is_shown_wakes() {
        let mut w = world();
        let p = dev(&mut w, "hci0", 1, "a", &[]);
        assert!(!put(&mut w, &p, DEVICE, &[("ManufacturerData", V::Num(5))]) && !put(&mut w, &p, DEVICE, &[("Alias", t("a"))]) && put(&mut w, &p, DEVICE, &[("Alias", t("b"))]));
        assert!(put(&mut w, &p, DEVICE, &[("RSSI", V::Num(-50))]) && w.put(&p, DEVICE, V::Map(HashMap::new()), &V::List(vec![t("RSSI")])));
    }
}
