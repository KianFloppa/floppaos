// SPDX-License-Identifier: GPL-3.0-or-later
//! From what NetworkManager says to what the panel shows.

use crate::world::{CABLE, V, WIFI, World, word};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// What the program itself knows on top
#[derive(Default)]
pub struct Own {
    pub ready: bool,
    pub airplane: bool,
    pub password: Option<String>,
    pub busy: String,
    pub error: String,
    pub scanning: bool,
    /// how strong each Wi-Fi was, in coarse steps, so that rows do not jump
    pub steps: HashMap<String, i64>,
    /// the signal that the picture in the tray shows: a little more or less does not change it
    pub picture: i64,
}

const ACT: &str = ".Connection.Active";

fn kind(t: &str) -> &'static str { match t { WIFI => "wifi", CABLE => "cable", "vpn" | "wireguard" => "vpn", _ => "other" } }

/// Four steps, and it takes more than a little to leave one
fn step(before: Option<i64>, signal: i64) -> i64 {
    let of = |s: i64| (s.clamp(0, 99)) / 25;
    match before {
        Some(b) if of(signal + 5) == b || of(signal - 5) == b => b,
        _ => of(signal),
    }
}

fn bars(signal: i64) -> &'static str { match signal { 80.. => "excellent", 55.. => "good", 30.. => "ok", 5.. => "weak", _ => "none" } }
pub fn channel(mhz: i64) -> i64 { match mhz { 2484 => 14, ..2484 => (mhz - 2407) / 5, 5950.. => (mhz - 5950) / 5, _ => (mhz - 5000) / 5 } }
fn band(mhz: i64) -> &'static str { match mhz { ..3000 => "2.4 GHz", ..5925 => "5 GHz", _ => "6 GHz" } }

pub fn wifi_on(w: &World) -> Option<bool> {
    let there = !w.wifi_devices().is_empty() || w.main("RadioFlags").num() & 1 != 0;
    there.then(|| w.main("WirelessEnabled").yes() && *w.main("WirelessHardwareEnabled") != V::Yes(false))
}

pub fn hotspot_active(w: &World) -> Option<&str> { w.active().into_iter().find(|a| w.makes_network(a)) }

/// Not: what other programs made (Docker, virtual machines), the PC talking to itself, and our own hotspot, which has its own switch
fn shown(w: &World, a: &str) -> bool {
    let t = w.get(a, ACT, "Type").text();
    (w.get(a, ACT, "StateFlags").num() & 0x80 == 0 || kind(t) == "vpn") && t != "loopback" && !w.makes_network(a)
}

/// The devices of what is shown as active
pub fn devices(w: &World) -> BTreeSet<String> {
    w.active().into_iter().filter(|a| shown(w, a)).filter_map(|a| w.get(a, ACT, "Devices").list().first()).map(|d| w.get(d.text(), ".Device", "Interface").text().to_string()).filter(|d| !d.is_empty()).collect()
}

fn can_hotspot(w: &World) -> bool {
    if hotspot_active(w).is_some() {
        return true;
    }
    let able: Vec<&str> = w.wifi_devices().into_iter().filter(|d| w.get(d, ".Device.Wireless", "WirelessCapabilities").num() & 0x40 != 0).collect();
    // like KDE: a free Wi-Fi chip, or the internet comes from somewhere else
    wifi_on(w) == Some(true) && !able.is_empty()
        && (able.iter().any(|d| w.get(d, ".Device", "State").num() <= 30) || !["", WIFI].contains(&w.get(w.main("PrimaryConnection").text(), ACT, "Type").text()))
}

fn online(w: &World) -> &'static str {
    match (w.main("Connectivity").num(), w.main("State").num()) {
        (4, _) | (0, 70) => "full",
        (3, _) | (0, 50 | 60) => "limited",
        (2, _) => "portal",
        _ => "none",
    }
}

fn details(w: &World, a: &str, dev: &str, ap: &str, vpn: bool) -> Vec<[String; 2]> {
    let mut d: Vec<[String; 2]> = vec![];
    let mut add = |k: &str, v: String| if !v.is_empty() { d.push([k.into(), v]) };
    if w.all.contains_key(ap) {
        let mhz = w.get(ap, ".AccessPoint", "Frequency").num();
        add("Signal", format!("{} %", w.strength(ap)));
        add("Security", w.lock(ap).says().into());
        if mhz > 0 {
            add("Band and channel", format!("{}, channel {}", band(mhz), channel(mhz)));
        }
        add("Access point", w.get(ap, ".AccessPoint", "HwAddress").text().into());
    }
    let speed = w.get(dev, ".Device.Wireless", "Bitrate").num() / 1000 + w.get(dev, ".Device.Wired", "Speed").num();
    // a VPN names the device below it
    if speed > 0 && !vpn {
        add("Link speed", format!("{speed} Mbit/s"));
    }
    let (c4, c6) = (w.get(a, ACT, "Ip4Config").text(), w.get(a, ACT, "Ip6Config").text());
    let joined = |l: &V, key: &str| l.list().iter().map(|x| x.at(key).text()).filter(|t| !t.is_empty() && !t.starts_with("fe80")).collect::<Vec<_>>().join(", ");
    add("IPv4 address", joined(w.get(c4, ".IP4Config", "AddressData"), "address"));
    add("Gateway", w.get(c4, ".IP4Config", "Gateway").text().into());
    let mut dns = joined(w.get(c4, ".IP4Config", "NameserverData"), "address");
    for n in w.get(c6, ".IP6Config", "Nameservers").list() {
        if let Ok(b) = <[u8; 16]>::try_from(n.bytes()) {
            dns += &format!("{}{}", if dns.is_empty() { "" } else { ", " }, std::net::Ipv6Addr::from(b));
        }
    }
    add("DNS", dns);
    add("IPv6 address", joined(w.get(c6, ".IP6Config", "AddressData"), "address"));
    if vpn {
        return d;
    }
    let mac = [".Device", ".Device.Wireless", ".Device.Wired"].iter().map(|i| w.get(dev, i, "HwAddress").text()).find(|t| !t.is_empty());
    add("Hardware address", mac.unwrap_or("").into());
    d
}

/// Two lines: the one for the panel, and the same without what always moves a little. While the panel is closed only the second counts
pub fn state(w: &World, o: &mut Own) -> (String, String) {
    let mut active = vec![];
    let mut here: Vec<Vec<u8>> = vec![];
    let mut uuids: Vec<&str> = vec![];
    let main = w.main("PrimaryConnection").text();
    for a in w.active() {
        let get = |k| w.get(a, ACT, k);
        let of = kind(get("Type").text());
        uuids.push(get("Uuid").text());
        if !shown(w, a) {
            continue;
        }
        let dev = get("Devices").list().first().map_or("", |d| d.text());
        let saved = w.saved.get(get("Connection").text());
        let (mut ap, mut name) = ("/", get("Id").text().to_string());
        if of == "wifi" {
            ap = Some(w.get(dev, ".Device.Wireless", "ActiveAccessPoint").text()).filter(|p| w.all.contains_key(*p)).unwrap_or(get("SpecificObject").text());
            let ssid = saved.map(|s| s.ssid.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| w.ssid(ap));
            if !ssid.is_empty() {
                name = word(&ssid);
                here.push(ssid);
            }
        }
        let there = w.all.contains_key(ap);
        let state = match get("State").num() { 1 => "connecting", 2 => "on", _ => "leaving" };
        let rank = (of == "vpn", a != main, ["wifi", "cable", "other", "vpn"].iter().position(|k| *k == of));
        active.push((rank, json!({"key": get("Uuid").text(), "name": name, "kind": of, "signal": there.then(|| w.strength(ap)),
            "secured": if of == "vpn" { true } else if there { w.lock(ap).secured() } else { saved.is_some_and(|s| !s.keys.is_empty() && s.keys != "owe") },
            "device": w.get(dev, ".Device", "Interface").text(), "state": state, "details": details(w, a, dev, ap, of == "vpn")})));
    }
    active.sort_by_key(|a| a.0);
    let active: Vec<Value> = active.into_iter().map(|a| a.1).collect();

    // one row for each name, from its strongest access point
    let wifi = wifi_on(w);
    let mut by: BTreeMap<Vec<u8>, &str> = BTreeMap::new();
    if wifi == Some(true) {
        for (_, ap) in w.air() {
            let s = w.ssid(ap);
            if s.iter().all(|b| *b == 0) || here.contains(&s) {
                continue;
            }
            let e = by.entry(s).or_insert(ap);
            if w.strength(ap) > w.strength(e) {
                *e = ap;
            }
        }
    }
    let mut rows = vec![];
    let mut steps = HashMap::new();
    for (ssid, ap) in by {
        let (name, signal, lock) = (word(&ssid), w.strength(ap), w.lock(ap));
        let s = step(o.steps.get(&name).copied(), signal);
        let known = w.saved.values().any(|c| c.joins(&ssid));
        steps.insert(name.clone(), s);
        rows.push(((!known, 0, -s, name.to_lowercase(), name.clone()), json!({"key": name, "name": name, "kind": "wifi", "signal": signal, "secured": lock.secured(), "known": known, "enterprise": lock.company()})));
    }
    o.steps = steps;
    for s in w.saved.values() {
        let k = kind(&s.kind);
        if (k == "cable" || k == "vpn") && !uuids.contains(&s.uuid.as_str()) {
            let place = if k == "cable" { 1 } else { 2 };
            rows.push(((false, place, 0, s.name.to_lowercase(), s.uuid.clone()), json!({"key": s.uuid, "name": s.name, "kind": k, "signal": null, "secured": k == "vpn", "known": true, "enterprise": false})));
        }
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    let available: Vec<Value> = rows.into_iter().map(|r| r.1).collect();

    let on = hotspot_active(w);
    let spot = on.and_then(|a| w.saved.get(w.get(a, ACT, "Connection").text())).or_else(|| w.hotspot().map(|h| h.1));
    let mut online = online(w);
    let (icon, tip) = tray(o, wifi, &active, online, on.and(spot).map(|s| word(&s.ssid)));
    if !o.ready {
        online = "none";
    }
    let mut all = json!({"type": "state", "ready": o.ready, "wifi": wifi, "airplane": o.airplane,
        "hotspot": {"can": can_hotspot(w), "on": on.is_some(), "name": spot.map_or(String::new(), |s| word(&s.ssid)), "password": on.and(o.password.as_ref())},
        "online": online, "icon": icon, "tip": tip, "active": active, "available": available, "busy": o.busy, "error": o.error, "scanning": o.scanning});
    let line = all.to_string();
    for list in ["active", "available"] {
        for x in all[list].as_array_mut().into_iter().flatten() {
            x["signal"] = Value::Null;
            if let Some(d) = x["details"].as_array_mut() {
                d.retain(|d| d[0] != "Signal" && d[0] != "Link speed");
            }
        }
    }
    (line, all.to_string())
}

fn tray(o: &mut Own, wifi: Option<bool>, active: &[Value], online: &str, hotspot: Option<String>) -> (String, String) {
    let first = |state: &str| active.iter().find(|a| a["state"] == state && a["kind"] != "vpn");
    let name = |a: &Value| a["name"].as_str().unwrap_or("").to_string();
    if !o.ready {
        return ("network-disconnect".into(), "The network service is not running".into());
    }
    if let Some(a) = first("connecting").filter(|_| first("on").is_none()) {
        return (if a["kind"] == "wifi" { "network-wireless-acquiring" } else { "network-wired" }.into(), format!("Connecting to {}", name(a)));
    }
    if let Some(a) = first("on") {
        let signal = a["signal"].as_i64().unwrap_or(0);
        if (signal - o.picture).abs() >= 5 {
            o.picture = signal;
        }
        let icon = match (online, a["kind"].as_str()) {
            ("full", Some("wifi")) => format!("network-wireless-signal-{}", bars(o.picture)),
            ("full", _) => "network-wired-activated".into(),
            _ => "network-limited".into(),
        };
        let mut tip = format!("Connected to {}", name(a));
        if let Some(v) = active.iter().find(|a| a["kind"] == "vpn" && a["state"] == "on") {
            tip += &format!(", with {}", name(v));
        }
        tip += match online { "full" => "", "portal" => ", this network wants you to sign in", _ => ", no internet" };
        return (icon, tip);
    }
    let (icon, tip) = match (o.airplane, hotspot, wifi) {
        (_, Some(h), _) => return ("network-wireless-hotspot".into(), format!("Hotspot {h} is on")),
        (true, ..) => ("network-flightmode-on", "Airplane mode"),
        (_, _, Some(false)) => ("network-wireless-disconnected", "Wi-Fi is off"),
        (_, _, Some(true)) => ("network-wireless-disconnected", "Not connected"),
        _ => ("network-disconnect", "Not connected"),
    };
    (icon.into(), tip.into())
}

/// The text that phones read from a QR code
pub fn share(ssid: &str, password: &str, keys: &str, hidden: bool) -> String {
    let safe = |t: &str| t.chars().flat_map(|c| ['\\'].into_iter().filter(move |_| "\\;,:\"".contains(c)).chain([c])).collect::<String>();
    let t = if password.is_empty() { "nopass" } else if keys == "none" { "WEP" } else { "WPA" };
    let p = if password.is_empty() { String::new() } else { format!("P:{};", safe(password)) };
    format!("WIFI:T:{t};S:{};{p}{};", safe(ssid), if hidden { "H:true;" } else { "" })
}

pub fn qr(text: &str) -> Vec<String> {
    let Ok(q) = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium) else { return vec![] };
    (0..q.size()).map(|y| (0..q.size()).map(|x| if q.get_module(x, y) { '1' } else { '0' }).collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Lock, NM, Saved};

    fn map(l: &[(&str, V)]) -> V { V::Map(l.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()) }
    fn t(s: &str) -> V { V::Text(s.into()) }
    fn b(s: &str) -> V { V::List(s.bytes().map(|b| V::Num(b.into())).collect()) }
    fn put(w: &mut World, p: &str, i: &str, l: &[(&str, V)]) -> bool { w.put(p, &format!("{NM}{i}"), map(l)) }

    fn world(aps: &[(&str, i64, i64)]) -> World {
        let mut w = World::default();
        put(&mut w, "/org/freedesktop/NetworkManager", "", &[("WirelessEnabled", V::Yes(true)), ("State", V::Num(20))]);
        put(&mut w, "/d", ".Device", &[("DeviceType", V::Num(2)), ("Interface", t("wlan0"))]);
        let list = (0..aps.len()).map(|n| t(&format!("/ap{n}"))).collect();
        put(&mut w, "/d", ".Device.Wireless", &[("AccessPoints", V::List(list))]);
        for (n, (s, p, rsn)) in aps.iter().enumerate() {
            put(&mut w, &format!("/ap{n}"), ".AccessPoint", &[("Ssid", b(s)), ("Strength", V::Num(*p)), ("RsnFlags", V::Num(*rsn))]);
        }
        w
    }
    fn names(w: &World, o: &mut Own) -> Vec<(String, i64)> {
        let v: Value = serde_json::from_str(&state(w, o).0).unwrap();
        v["available"].as_array().unwrap().iter().map(|a| (a["name"].as_str().unwrap().into(), a["signal"].as_i64().unwrap_or(-1))).collect()
    }

    #[test]
    fn one_row_for_each_name() {
        let mut w = world(&[("Home", 40, 0x100), ("Home", 70, 0x100), ("", 90, 0), ("\0\0", 90, 0), ("Cafe", 90, 0), ("Old", 10, 0x100)]);
        w.saved.insert("/s".into(), Saved { uuid: "u".into(), kind: WIFI.into(), ssid: b"Old".into(), ..Saved::default() });
        w.saved.insert("/v".into(), Saved { uuid: "v".into(), name: "Work".into(), kind: "wireguard".into(), ..Saved::default() });
        assert_eq!(names(&w, &mut Own::default()), [("Old".into(), 10), ("Work".into(), -1), ("Cafe".into(), 90), ("Home".into(), 70)]);
    }
    #[test]
    fn rows_do_not_jump() {
        let mut o = Own::default();
        assert_eq!(names(&world(&[("A", 52, 0), ("B", 60, 0)]), &mut o)[0].0, "A");
        assert_eq!(names(&world(&[("A", 47, 0), ("B", 70, 0)]), &mut o)[0].0, "A");
        assert_eq!(names(&world(&[("A", 30, 0), ("B", 70, 0)]), &mut o)[0].0, "B");
        assert_eq!((step(None, 100), step(Some(3), 71), step(Some(3), 60), step(None, 0)), (3, 3, 2, 0));
    }
    #[test]
    fn a_little_more_signal_is_no_news_when_closed() {
        let mut o = Own::default();
        let (a, b) = (state(&world(&[("A", 52, 0)]), &mut o), state(&world(&[("A", 53, 0)]), &mut o));
        assert!(a.0 != b.0 && a.1 == b.1);
    }
    #[test]
    fn only_what_is_shown_wakes() {
        let mut w = world(&[("A", 52, 0)]);
        assert!(!put(&mut w, "/ap0", ".AccessPoint", &[("LastSeen", V::Num(5))]));
        assert!(!put(&mut w, "/ap0", ".AccessPoint", &[("Strength", V::Num(52))]));
        assert!(put(&mut w, "/ap0", ".AccessPoint", &[("Strength", V::Num(53))]));
    }
    #[test]
    fn locks() {
        let k = |f, w, r| { let l = Lock::new(f, w, r); (l.keys(), l.secured(), l.company()) };
        assert_eq!(k(0, 0, 0), (None, false, false));
        assert_eq!(k(1, 0, 0), (Some("none"), true, false));
        assert_eq!(k(1, 0, 0x188), (Some("wpa-psk"), true, false));
        assert_eq!(k(1, 0, 0x588), (Some("wpa-psk"), true, false));
        assert_eq!(k(1, 0, 0x488), (Some("sae"), true, false));
        assert_eq!(k(1, 0, 0x288), (None, true, true));
        assert_eq!(k(0, 0, 0x888), (Some("owe"), false, false));
    }
    #[test]
    fn channels() { assert_eq!([2412, 2472, 2484, 5180, 5745, 5955, 6135].map(channel), [1, 13, 14, 36, 149, 1, 37]) }
    #[test]
    fn shared() {
        assert_eq!(share("Ho;me", r#"a\b:c,"d"#, "wpa-psk", false), r#"WIFI:T:WPA;S:Ho\;me;P:a\\b\:c\,\"d;;"#);
        assert_eq!(share("Cafe", "", "", true), "WIFI:T:nopass;S:Cafe;H:true;;");
        let q = qr("WIFI:T:nopass;S:Cafe;;");
        assert!(q.len() >= 21 && q.iter().all(|r| r.len() == q.len()) && q[0].starts_with("1111111"));
    }
}
