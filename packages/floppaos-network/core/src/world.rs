// SPDX-License-Identifier: GPL-3.0-or-later
//! What NetworkManager has told us: a copy of the few properties that are shown, kept fresh by its signals.

use dbus::arg::{ArgType, Iter};
use std::collections::HashMap;

pub const NM: &str = "org.freedesktop.NetworkManager";

/// Any value of D-Bus, without its exact kind of number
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
    pub fn list(&self) -> &[V] { if let V::List(l) = self { l } else { &[] } }
    pub fn bytes(&self) -> Vec<u8> { self.list().iter().map(|v| v.num() as u8).collect() }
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

/// The properties we look at; everything else is thrown away and wakes nobody
fn wanted(iface: &str) -> &'static [&'static str] {
    match iface {
        "" => &["WirelessEnabled", "WirelessHardwareEnabled", "WwanEnabled", "RadioFlags", "Connectivity", "ConnectivityCheckEnabled", "State", "PrimaryConnection"],
        ".Device" => &["Interface", "DeviceType", "State", "HwAddress"],
        ".Device.Wired" => &["Speed", "HwAddress"],
        ".Device.Wireless" => &["AccessPoints", "ActiveAccessPoint", "Bitrate", "LastScan", "WirelessCapabilities", "HwAddress"],
        ".AccessPoint" => &["Ssid", "Strength", "Flags", "WpaFlags", "RsnFlags", "Frequency", "HwAddress"],
        ".Connection.Active" => &["Connection", "SpecificObject", "Id", "Uuid", "Type", "Devices", "State", "StateFlags", "Ip4Config", "Ip6Config"],
        ".IP4Config" => &["AddressData", "Gateway", "NameserverData"],
        ".IP6Config" => &["AddressData", "Gateway", "Nameservers"],
        _ => &[],
    }
}

type Props = HashMap<String, V>;

/// One saved connection
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Saved {
    pub uuid: String,
    pub name: String,
    pub kind: String,
    pub ssid: Vec<u8>,
    /// it makes a network instead of joining one
    pub hotspot: bool,
    pub hidden: bool,
    pub keys: String,
    pub last: i64,
}

impl Saved {
    pub fn from(v: &V) -> Saved {
        let (c, w) = (v.at("connection"), v.at("802-11-wireless"));
        Saved {
            uuid: c.at("uuid").text().into(),
            name: c.at("id").text().into(),
            kind: c.at("type").text().into(),
            last: c.at("timestamp").num(),
            ssid: w.at("ssid").bytes(),
            hotspot: w.at("mode").text() == "ap",
            hidden: w.at("hidden").yes(),
            keys: v.at("802-11-wireless-security").at("key-mgmt").text().into(),
        }
    }
    pub fn joins(&self, ssid: &[u8]) -> bool { self.kind == WIFI && !self.hotspot && self.ssid == ssid }
}

pub const WIFI: &str = "802-11-wireless";
pub const CABLE: &str = "802-3-ethernet";

#[derive(Default)]
pub struct World {
    /// path, then interface (without its long beginning), then property
    pub all: HashMap<String, HashMap<String, Props>>,
    pub saved: HashMap<String, Saved>,
}

impl World {
    pub fn get(&self, path: &str, iface: &str, key: &str) -> &V {
        self.all.get(path).and_then(|o| o.get(iface)).and_then(|p| p.get(key)).unwrap_or(&NOTHING)
    }
    pub fn main(&self, key: &str) -> &V { self.get("/org/freedesktop/NetworkManager", "", key) }

    /// Every object with this interface, always in the same order
    pub fn each(&self, iface: &str) -> Vec<&str> {
        let mut l: Vec<&str> = self.all.iter().filter(|o| o.1.contains_key(iface)).map(|o| o.0.as_str()).collect();
        l.sort_by_key(|p| (p.len(), *p));
        l
    }

    /// New values; says whether one of them is another one than before
    pub fn put(&mut self, path: &str, iface: &str, new: V) -> bool {
        let (Some(short), V::Map(new)) = (iface.strip_prefix(NM), new) else { return false };
        let want = wanted(short);
        if want.is_empty() {
            return false;
        }
        let there = self.all.entry(path.into()).or_default().entry(short.into()).or_default();
        let mut other = false;
        for (k, v) in new.into_iter().filter(|(k, _)| want.contains(&k.as_str())) {
            other |= there.get(&k) != Some(&v);
            there.insert(k, v);
        }
        other
    }

    pub fn gone(&mut self, path: &str) -> bool { self.all.remove(path).is_some() | self.saved.remove(path).is_some() }

    pub fn wifi_devices(&self) -> Vec<&str> { self.each(".Device").into_iter().filter(|d| self.get(d, ".Device", "DeviceType").num() == 2).collect() }

    /// (device, access point) of everything in the air
    pub fn air(&self) -> Vec<(&str, &str)> {
        self.wifi_devices().into_iter().flat_map(|d| self.get(d, ".Device.Wireless", "AccessPoints").list().iter().map(move |a| (d, a.text()))).filter(|(_, a)| self.all.contains_key(*a)).collect()
    }
    pub fn ssid(&self, ap: &str) -> Vec<u8> { self.get(ap, ".AccessPoint", "Ssid").bytes() }
    pub fn strength(&self, ap: &str) -> i64 { self.get(ap, ".AccessPoint", "Strength").num() }
    /// The strongest access point of a network
    pub fn best(&self, key: &str) -> Option<(&str, &str)> { self.air().into_iter().filter(|(_, a)| word(&self.ssid(a)) == key).max_by_key(|(_, a)| self.strength(a)) }
    pub fn lock(&self, ap: &str) -> Lock {
        let n = |k| self.get(ap, ".AccessPoint", k).num();
        Lock { flags: n("Flags"), wpa: n("WpaFlags"), rsn: n("RsnFlags") }
    }

    /// The saved connection behind a key: the number of one, or the name of a Wi-Fi (then the one used last)
    pub fn find(&self, key: &str) -> Option<(&str, &Saved)> {
        let all = || self.saved.iter().map(|(p, s)| (p.as_str(), s));
        all().find(|(_, s)| s.uuid == key).or_else(|| all().filter(|(_, s)| s.joins(&s.ssid) && !s.ssid.is_empty() && word(&s.ssid) == key).max_by_key(|(p, s)| (s.last, *p)))
    }
    pub fn hotspot(&self) -> Option<(&str, &Saved)> { self.saved.iter().map(|(p, s)| (p.as_str(), s)).filter(|(_, s)| s.kind == WIFI && s.hotspot).max_by_key(|(p, s)| (s.last, *p)) }
    /// Active connections that are starting, there or leaving
    pub fn active(&self) -> Vec<&str> { self.each(".Connection.Active").into_iter().filter(|a| (1..=3).contains(&self.get(a, ".Connection.Active", "State").num())).collect() }
    pub fn makes_network(&self, active: &str) -> bool { self.saved.get(self.get(active, ".Connection.Active", "Connection").text()).is_some_and(|s| s.hotspot) }
}

/// The name of a Wi-Fi as it is shown
pub fn word(ssid: &[u8]) -> String { String::from_utf8_lossy(ssid).into_owned() }

/// How a Wi-Fi is locked: what its access point says about itself
#[derive(Clone, Copy, Debug)]
pub struct Lock { flags: i64, wpa: i64, rsn: i64 }

impl Lock {
    fn has(&self, bits: i64) -> bool { (self.wpa | self.rsn) & bits != 0 }
    pub fn password(&self) -> bool { self.has(0x100 | 0x400) }
    pub fn company(&self) -> bool { self.has(0x200 | 0x2000) && !self.password() }
    fn owe(&self) -> bool { self.has(0x800 | 0x1000) }
    fn wep(&self) -> bool { self.flags & 1 != 0 && self.wpa == 0 && self.rsn == 0 }
    pub fn secured(&self) -> bool { self.password() || self.company() || self.wep() }
    /// NetworkManager's word for it; nothing for an open one
    pub fn keys(&self) -> Option<&'static str> {
        if self.has(0x100) { Some("wpa-psk") } else if self.has(0x400) { Some("sae") } else if self.has(0x800) { Some("owe") } else if self.wep() { Some("none") } else { None }
    }
    pub fn says(&self) -> &'static str {
        match () {
            _ if self.company() => "WPA for companies",
            _ if self.has(0x400) && self.has(0x100) => "WPA2 and WPA3",
            _ if self.has(0x400) => "WPA3",
            _ if self.rsn & 0x100 != 0 => "WPA2",
            _ if self.password() => "WPA",
            _ if self.wep() => "WEP (old, not safe)",
            _ if self.owe() => "No password, but encrypted",
            _ => "None",
        }
    }
}
#[cfg(test)]
impl Lock { pub fn new(flags: i64, wpa: i64, rsn: i64) -> Lock { Lock { flags, wpa, rsn } } }
