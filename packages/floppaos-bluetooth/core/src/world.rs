// SPDX-License-Identifier: GPL-3.0-or-later
//! What BlueZ has told us: a copy of the few properties that are shown, kept fresh by its signals.

use dbus::arg::{ArgType, Iter};
use std::collections::HashMap;

/// Any value of D-Bus, without its exact kind of number. The same as in the network panel
#[derive(Debug, Clone, PartialEq)]
pub enum V {
    Nothing,
    Yes(bool),
    Num(i64),
    Text(String),
    List(Vec<V>),
    Map(HashMap<String, V>),
}

static NOTHING: V = V::Nothing;

impl V {
    pub fn read(i: &mut Iter) -> V {
        match i.arg_type() {
            ArgType::Variant => i.recurse(ArgType::Variant).map_or(V::Nothing, |mut i| V::read(&mut i)),
            ArgType::Boolean => V::Yes(i.get().unwrap_or(false)),
            ArgType::String => V::Text(i.get().unwrap_or_default()),
            ArgType::ObjectPath => V::Text(i.get::<dbus::Path>().map(|p| p.to_string()).unwrap_or_default()),
            ArgType::Byte => V::Num(i.get::<u8>().unwrap_or(0).into()),
            ArgType::Int16 => V::Num(i.get::<i16>().unwrap_or(0).into()),
            ArgType::UInt16 => V::Num(i.get::<u16>().unwrap_or(0).into()),
            ArgType::Int32 => V::Num(i.get::<i32>().unwrap_or(0).into()),
            ArgType::UInt32 => V::Num(i.get::<u32>().unwrap_or(0).into()),
            ArgType::Int64 => V::Num(i.get().unwrap_or(0)),
            ArgType::UInt64 => V::Num(i.get::<u64>().unwrap_or(0) as i64),
            t @ (ArgType::Array | ArgType::Struct) => {
                let Some(mut inside) = i.recurse(t) else { return V::Nothing };
                if inside.arg_type() == ArgType::DictEntry {
                    return V::Map(entries(inside).collect());
                }
                let mut all = vec![];
                while inside.arg_type() != ArgType::Invalid {
                    all.push(V::read(&mut inside));
                    inside.next();
                }
                V::List(all)
            }
            _ => V::Nothing,
        }
    }
    pub fn text(&self) -> &str { if let V::Text(t) = self { t } else { "" } }
    pub fn num(&self) -> i64 { if let V::Num(n) = self { *n } else { 0 } }
    pub fn yes(&self) -> bool { *self == V::Yes(true) }
    pub fn there(&self) -> bool { *self != V::Nothing }
    pub fn list(&self) -> &[V] { if let V::List(l) = self { l } else { &[] } }
    pub fn at(&self, key: &str) -> &V { if let V::Map(m) = self { m.get(key).unwrap_or(&NOTHING) } else { &NOTHING } }
}

/// The pairs of a dictionary whose keys are words or paths
fn entries(mut i: Iter) -> impl Iterator<Item = (String, V)> {
    std::iter::from_fn(move || {
        let mut e = i.recurse(ArgType::DictEntry)?;
        let k = V::read(&mut e).text().to_string();
        e.next();
        let v = V::read(&mut e);
        i.next();
        Some((k, v))
    })
}

pub const ADAPTER: &str = "org.bluez.Adapter1";
pub const DEVICE: &str = "org.bluez.Device1";
pub const BATTERY: &str = "org.bluez.Battery1";
pub const CONTROL: &str = "org.bluez.MediaControl1";
pub const PLAYER: &str = "org.bluez.MediaPlayer1";
pub const NETWORK: &str = "org.bluez.Network1";
/// Only these wake us: heart rates and other values of devices come over the same bus
pub const KNOWN: [&str; 6] = [ADAPTER, DEVICE, BATTERY, CONTROL, PLAYER, NETWORK];

/// The properties we look at; everything else is thrown away
fn wanted(iface: &str) -> &'static [&'static str] {
    match iface {
        ADAPTER => &["Address", "Alias", "Powered", "Pairable"],
        DEVICE => &["Address", "Name", "Alias", "Icon", "Class", "Appearance", "Paired", "Trusted", "Blocked", "Connected", "UUIDs", "RSSI", "Adapter"],
        BATTERY => &["Percentage"],
        CONTROL => &["Player"],
        PLAYER => &["Status", "Track", "Device"],
        NETWORK => &["Connected"],
        _ => &[],
    }
}

#[derive(Default)]
pub struct World {
    /// path, then interface, then property
    pub all: HashMap<String, HashMap<String, HashMap<String, V>>>,
}

impl World {
    pub fn get(&self, path: &str, iface: &str, key: &str) -> &V { self.all.get(path).and_then(|o| o.get(iface)).and_then(|p| p.get(key)).unwrap_or(&NOTHING) }
    pub fn has(&self, path: &str, iface: &str) -> bool { self.all.get(path).is_some_and(|o| o.contains_key(iface)) }

    /// Every object with this interface, always in the same order
    pub fn each(&self, iface: &str) -> Vec<&str> {
        let mut l: Vec<&str> = self.all.iter().filter(|o| o.1.contains_key(iface)).map(|o| o.0.as_str()).collect();
        l.sort_unstable();
        l
    }

    /// New values, and those that are gone; says whether that changed anything
    pub fn put(&mut self, path: &str, iface: &str, new: V, gone: &V) -> bool {
        let V::Map(new) = new else { return false };
        let want = wanted(iface);
        if want.is_empty() {
            return false;
        }
        let there = self.all.entry(path.into()).or_default().entry(iface.into()).or_default();
        let mut other = false;
        for (k, v) in new.into_iter().filter(|(k, _)| want.contains(&k.as_str())) {
            other |= there.get(&k) != Some(&v);
            there.insert(k, v);
        }
        for k in gone.list() {
            other |= there.remove(k.text()).is_some();
        }
        other
    }

    /// Takes away parts of an object, or all of it
    pub fn gone(&mut self, path: &str, ifaces: &V) -> bool {
        let Some(o) = self.all.get_mut(path) else { return false };
        let before = o.len();
        ifaces.list().iter().for_each(|i| drop(o.remove(i.text())));
        let other = o.len() != before;
        if o.is_empty() {
            self.all.remove(path);
        }
        other
    }

    pub fn adapters(&self) -> Vec<&str> { self.each(ADAPTER) }
    pub fn powered(&self) -> bool { self.usable().is_some() }
    /// The first Bluetooth chip that is on: the one that searches
    pub fn usable(&self) -> Option<&str> { self.adapters().into_iter().find(|a| self.get(a, ADAPTER, "Powered").yes()) }

    pub fn name(&self, dev: &str) -> String {
        let a = self.get(dev, DEVICE, "Alias").text();
        clean(if a.trim().is_empty() { self.get(dev, DEVICE, "Address").text() } else { a })
    }
    /// BlueZ writes the address with dashes when a device does not say its name
    pub fn named(&self, dev: &str) -> bool { !self.get(dev, DEVICE, "Name").text().trim().is_empty() }
    pub fn offers(&self, dev: &str, uuid: u32) -> bool {
        let start = format!("{uuid:08x}-0000-1000-8000-00805f9b34fb");
        self.get(dev, DEVICE, "UUIDs").list().iter().any(|u| u.text().eq_ignore_ascii_case(&start))
    }
    pub fn player(&self, dev: &str) -> Option<&str> {
        Some(self.get(dev, CONTROL, "Player").text()).filter(|p| self.has(p, PLAYER)).or_else(|| self.each(PLAYER).into_iter().find(|p| self.get(p, PLAYER, "Device").text() == dev))
    }
}

/// A name comes from the device itself, so from anybody nearby: one line of real letters, and not without end
pub fn clean(t: &str) -> String {
    // the marks that turn the direction of writing could make one name look like another
    let bad = |c: char| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}');
    let t: String = t.chars().map(|c| if c.is_whitespace() || c.is_control() { ' ' } else { c }).filter(|c| !bad(*c)).take(80).collect();
    t.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// "hci0" from "/org/bluez/hci0/dev_..."
pub fn chip(path: &str) -> &str { path.split('/').find(|p| p.starts_with("hci")).unwrap_or("") }

/// What a device is: from its class (classic Bluetooth), its appearance (Low Energy), or the name of its picture. As BluezQt does it
pub fn kind(class: i64, appearance: i64, icon: &str) -> &'static str {
    let minor = (class & 0xfc) >> 2;
    let by = match (class & 0x1f00) >> 8 {
        1 => "computer",
        2 if minor == 4 => "modem",
        2 => "phone",
        3 => "network",
        4 => match minor { 1 | 2 => "headset", 6 => "headphones", _ => "audio" },
        5 => match ((class & 0xc0) >> 6, (class & 0x3c) >> 2) { (1 | 3, _) => "keyboard", (_, 1 | 2) => "gamepad", (_, 5) => "tablet", (2, _) => "mouse", _ => "" },
        6 if class & 0x80 != 0 => "printer",
        6 if class & 0x20 != 0 => "camera",
        7 if minor == 1 => "watch",
        _ => "",
    };
    if !by.is_empty() {
        return by;
    }
    let by = match (appearance >> 6, appearance & 0x3f) {
        (1, _) => "phone",
        (2, _) => "computer",
        (3, _) => "watch",
        (5 | 0xa | 0x21, _) => "audio",
        (0x25, 3) => "headphones",
        (0x25, _) => "headset",
        (0xf, 1) => "keyboard",
        (0xf, 2) => "mouse",
        (0xf, 3 | 4) => "gamepad",
        (0xf, 5) => "tablet",
        _ => "",
    };
    if !by.is_empty() {
        return by;
    }
    match icon {
        "audio-headset" => "headset",
        "audio-headphones" => "headphones",
        "audio-card" | "multimedia-player" | "video-display" => "audio",
        "input-keyboard" => "keyboard",
        "input-mouse" => "mouse",
        "input-gaming" => "gamepad",
        "input-tablet" => "tablet",
        "phone" => "phone",
        "computer" => "computer",
        "camera-photo" | "camera-video" => "camera",
        "printer" => "printer",
        "network-wireless" => "network",
        "modem" => "modem",
        _ => "other",
    }
}
