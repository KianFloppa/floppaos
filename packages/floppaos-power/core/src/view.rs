// SPDX-License-Identifier: GPL-3.0-or-later
//! What is known (batteries, monitors, profile, who keeps the PC awake, keyboard layouts) and how it is said to the panel.

use crate::value::{V, clean};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// What UPower says about a battery that we look at. Voltage and others change all the time and would only wake us
pub const WANTED: [&str; 21] = ["Type", "Model", "Vendor", "Serial", "NativePath", "PowerSupply", "IsPresent", "Percentage", "BatteryLevel", "State", "TimeToEmpty", "TimeToFull", "EnergyRate", "Capacity", "EnergyFull",
    "EnergyFullDesign", "ChargeCycles", "WarningLevel", "ChargeThresholdEnabled", "ChargeEndThreshold", "Online"];

#[derive(Default, Clone)]
pub struct Battery {
    pub all: HashMap<String, V>,
}

impl Battery {
    fn at(&self, k: &str) -> &V { self.all.get(k).unwrap_or(&V::Nothing) }
    /// New values; says whether what is shown can be different now
    pub fn put(&mut self, new: V) -> bool {
        let V::Map(new) = new else { return false };
        let mut other = false;
        for (k, v) in new.into_iter().filter(|(k, _)| WANTED.contains(&k.as_str())) {
            other |= self.all.get(&k) != Some(&v);
            self.all.insert(k, v);
        }
        other
    }
    pub fn kind(&self) -> &'static str {
        match self.at("Type").int() {
            2 if self.at("PowerSupply").yes() => "pc",
            1 => "plug",
            3 => "ups",
            5 => "mouse",
            6 => "keyboard",
            7 | 8 => "phone",
            10 | 13 => "tablet",
            12 => "gamepad",
            14 => "touchpad",
            17 => "headset",
            19 => "headphones",
            9 | 18 | 21 => "audio",
            22 => "remote",
            26 => "watch",
            _ => "other",
        }
    }
    /// The PC runs on it: a laptop's battery or a UPS
    pub fn pc(&self) -> bool { matches!(self.kind(), "pc" | "ups") }
    /// A battery that is there. The kernel tells of a mouse that sleeps or was just switched on with 0 percent and an unknown state: that is not known, not empty
    pub fn there(&self) -> bool { self.kind() != "plug" && self.at("Type").int() != 0 && (!self.pc() || self.at("IsPresent") != &V::Yes(false)) }
    pub fn percent(&self) -> Option<i64> {
        if self.at("BatteryLevel").int() > 1 {
            return None; // only a word is known; UPower makes a number up from it
        }
        let n = self.at("Percentage").int().clamp(0, 100);
        (n > 0 || matches!(self.at("State").int(), 1..=3)).then_some(n)
    }
    /// About how full, also where only a word is known: for the picture
    pub fn about(&self) -> Option<i64> {
        self.percent().or(match self.at("BatteryLevel").int() { 3 => Some(10), 4 => Some(3), 6 => Some(60), 7 => Some(80), 8 => Some(100), _ => None })
    }
    pub fn charging(&self) -> bool { matches!(self.at("State").int(), 1 | 5) }
    pub fn low(&self, at: i64) -> bool { !self.charging() && self.at("State").int() != 4 && self.about().is_some_and(|n| n <= at) }
    pub fn name(&self) -> String {
        let (model, vendor) = (clean(self.at("Model").text()), clean(self.at("Vendor").text()));
        match self.kind() {
            "pc" => "Battery".into(),
            _ if !model.is_empty() => model,
            "ups" => "UPS".into(),
            k => format!("{vendor} {}", word(k)).trim().to_string(),
        }
    }
    /// The same thing after it was away. The number in its path is another one each time
    pub fn same(&self) -> String {
        let s = self.at("Serial").text();
        let by = if s.trim_matches(['0', '-', ':', ' ']).is_empty() { "" } else { s };
        clean(&format!("{} {} {by}", self.kind(), self.name()))
    }
    fn says(&self) -> String {
        let left = |k: &str| self.at(k).int() / 60;
        let how = match (self.at("State").int(), self.at("BatteryLevel").int()) {
            (4, _) => "Full",
            (1, _) => "Charging",
            (5, _) => "Plugged in, not charging",
            (3, _) => "Empty",
            (_, 3) => "Low",
            (_, 4) => "Nearly empty",
            (_, 6) => "Good",
            (_, 7) => "High",
            (_, 8) => "Full",
            _ if self.about().is_none() => "Not known",
            _ => "",
        };
        let time = match self.at("State").int() {
            1 if left("TimeToFull") > 0 => format!("full in {}", time(left("TimeToFull"))),
            2 if left("TimeToEmpty") > 0 => format!("{} left", time(left("TimeToEmpty"))),
            _ => String::new(),
        };
        [how, &time].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ")
    }
    fn json(&self, key: &str, low: i64) -> Value {
        let (watt, health, full, new) = (self.at("EnergyRate").num(), self.at("Capacity").int(), self.at("EnergyFull").num(), self.at("EnergyFullDesign").num());
        let mut d: Vec<[String; 2]> = vec![];
        let mut add = |k: &str, v: String| d.push([k.into(), v]);
        if self.pc() {
            if watt > 0.05 { add(if self.charging() { "Charges with" } else { "Uses" }, format!("{watt:.1} W")) }
            if health > 0 && health <= 100 { add("Health", format!("{health} %")) }
            if full > 0.1 && new > 0.1 { add("Holds", format!("{full:.0} of {new:.0} Wh")) }
            if self.at("ChargeCycles").int() > 0 { add("Charged", format!("{} times", self.at("ChargeCycles").int())) }
            if self.at("ChargeThresholdEnabled").yes() && (1..100).contains(&self.at("ChargeEndThreshold").int()) { add("Charging stops at", format!("{} %", self.at("ChargeEndThreshold").int())) }
        }
        json!({"key": key, "name": self.name(), "kind": self.kind(), "pc": self.pc(), "percent": self.percent(), "says": self.says(), "charging": self.charging(), "low": self.low(low), "picture": picture(self.about(), self.charging()), "details": d})
    }
}

pub fn word(kind: &str) -> &'static str {
    match kind { "mouse" => "Mouse", "keyboard" => "Keyboard", "phone" => "Phone", "tablet" => "Pen or tablet", "gamepad" => "Controller", "touchpad" => "Touchpad", "headset" => "Headset", "headphones" => "Headphones", "audio" => "Speaker", "remote" => "Remote", "watch" => "Watch", _ => "Device" }
}
fn time(min: i64) -> String {
    match (min / 60, min % 60) { (0, m) => format!("{m} min"), (h, 0) => format!("{h} h"), (h, m) => format!("{h} h {m} min") }
}
fn picture(n: Option<i64>, charging: bool) -> String {
    let Some(n) = n else { return "battery-missing".into() };
    format!("battery-{:03}{}", ((n + 5) / 10 * 10).clamp(0, 100), if charging { "-charging" } else { "" })
}

/// One monitor whose brightness can be set
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Monitor {
    pub name: String,
    pub inside: bool,
    pub now: i64,
    pub max: i64,
    /// what was asked for, while the monitor is still busy with the last wish. Monitors take up to a second for one
    pub want: Option<i64>,
    pub busy: bool,
}

/// Everything
#[derive(Default)]
pub struct World {
    pub ready: bool,
    pub batteries: BTreeMap<String, Battery>,
    pub on_battery: bool,
    pub monitors: BTreeMap<String, Monitor>,
    pub keys: (i64, i64),
    pub profiles: Vec<String>,
    pub profile: String,
    /// why it is not as fast as it could be
    pub slow: String,
    pub holds: V2,
    pub mine: bool,
    pub requests: Vec<Request>,
    pub night: Night,
    pub layouts: Vec<[String; 3]>,
    pub layout: usize,
    pub low_at: i64,
    pub error: String,
}
pub type V2 = Vec<(String, String, String)>;
#[derive(Default, Clone, PartialEq)]
pub struct Request { pub who: String, pub why: String, pub what: String, pub active: bool, pub allowed: bool }
#[derive(Default, Clone, PartialEq)]
pub struct Night { pub there: bool, pub on: bool, pub paused: bool, pub mine: bool }

impl World {
    /// All profiles have a name that people understand; one that we do not know keeps its own
    fn profile_name(p: &str) -> &str { match p { "power-saver" => "Save power", "balanced" => "Balanced", "performance" => "Fast", x => x } }

    /// Devices whose battery is low and that were not told of yet. "told" is kept over a restart; a device leaves it when it was charged
    pub fn warn(&self, told: &mut BTreeSet<String>) -> (Vec<(String, String)>, bool) {
        let (mut say, before) = (vec![], told.clone());
        for b in self.batteries.values().filter(|b| b.there() && !b.pc()) {
            let Some(n) = b.about() else { continue };
            let same = b.same();
            if b.low(self.low_at) {
                if told.insert(same) {
                    say.push((b.name(), b.percent().map_or("Its battery is nearly empty.".into(), |n| format!("Its battery is at {n} %."))));
                }
            } else if b.charging() || n >= (self.low_at + 10).min(100) {
                // not already at one percent more: the number goes up and down a little
                told.remove(&same);
            }
        }
        let other = *told != before;
        (say, other)
    }

    pub fn awake(&self) -> bool { self.requests.iter().any(|r| r.active) }

    pub fn state(&self) -> String {
        let shown: Vec<(&String, &Battery)> = {
            let mut l: Vec<_> = self.batteries.iter().filter(|b| b.1.there()).collect();
            // the PC's own first, then what needs a look
            l.sort_by_key(|(k, b)| (!b.pc(), b.about().unwrap_or(101), (*k).clone()));
            l
        };
        // what the sign shows: the PC's battery, or that of the emptiest device
        let main = shown.iter().find(|b| b.1.pc()).or_else(|| shown.iter().find(|b| b.1.about().is_some())).or(shown.first());
        let devices_low = shown.iter().any(|b| b.1.low(self.low_at));
        let icon = main.map_or(if !self.monitors.is_empty() { "brightness-high".into() } else { "battery-profile-performance".into() }, |b| picture(b.1.about(), b.1.charging()));
        let mut tip: Vec<String> = shown.iter().map(|(_, b)| {
            let n = b.percent().map(|n| format!("{n} %"));
            format!("{}: {}", b.name(), [n, Some(b.says()).filter(|s| !s.is_empty())].into_iter().flatten().collect::<Vec<_>>().join(", "))
        }).collect();
        if self.monitors.len() == 1 { tip.extend(self.monitors.values().map(|m| format!("Brightness: {} %", percent(m)))) }
        else { tip.extend(self.monitors.values().map(|m| format!("{}: brightness {} %", m.name, percent(m)))) }
        if self.mine { tip.push("The PC is kept awake".into()) } else if self.awake() { tip.push("An app keeps the PC awake".into()) }
        json!({"type": "state", "ready": self.ready, "show": !(shown.is_empty() && self.monitors.is_empty() && self.keys.1 <= 0 && self.profiles.len() < 2 && self.requests.is_empty()),
            "icon": icon, "tip": tip.join("\n"), "low": devices_low, "percent": main.and_then(|b| b.1.percent()), "plugged": !self.on_battery, "error": self.error,
            "batteries": shown.iter().map(|(k, b)| b.json(k, self.low_at)).collect::<Vec<_>>(),
            "monitors": self.monitors.iter().map(|(k, m)| json!({"key": k, "name": m.name, "inside": m.inside, "now": percent(m)})).collect::<Vec<_>>(),
            "keys": if self.keys.1 > 0 { json!({"now": self.keys.0, "max": self.keys.1}) } else { Value::Null },
            "profile": if self.profiles.len() > 1 { json!({"now": self.profile, "slow": self.slow, "all": self.profiles.iter().map(|p| [p.as_str(), World::profile_name(p)]).collect::<Vec<_>>(),
                "holds": self.holds.iter().map(|(who, p, why)| format!("{} asks for \"{}\"{}", clean(who), World::profile_name(p), if why.is_empty() { String::new() } else { format!(": {}", clean(why)) })).collect::<Vec<_>>()}) } else { Value::Null },
            "awake": {"mine": self.mine, "all": self.requests.iter().map(|r| json!({"who": r.who, "why": r.why, "screen": r.what.contains("idle"), "active": r.active, "allowed": r.allowed})).collect::<Vec<_>>()},
            "night": if self.night.there { json!({"on": self.night.on, "paused": self.night.paused, "mine": self.night.mine}) } else { Value::Null },
            "layouts": self.layouts.iter().map(|l| json!({"code": l[0], "short": short(l), "name": l[2]})).collect::<Vec<_>>(), "layout": self.layout}).to_string()
    }
}

pub fn percent(m: &Monitor) -> i64 { if m.max <= 0 { 0 } else { (m.want.unwrap_or(m.now) as f64 * 100.0 / m.max as f64).round() as i64 } }
/// From percent to what the monitor counts in. More than 0 never becomes 0: a screen of a laptop may go out there
pub fn steps(m: &Monitor, percent: i64) -> i64 {
    let p = percent.clamp(0, 100);
    ((p as f64 * m.max as f64 / 100.0).round() as i64).clamp(i64::from(p > 0 && m.max > 0), m.max.max(0))
}
/// The letters of a layout: the ones the user gave it, or its own
fn short(l: &[String; 3]) -> String { if l[1].trim().is_empty() { l[0].to_uppercase() } else { clean(&l[1]) } }

#[cfg(test)]
mod tests {
    use super::*;
    fn bat(l: &[(&str, V)]) -> Battery { Battery { all: l.iter().map(|(k, v)| (k.to_string(), v.clone())).collect() } }
    fn n(x: i64) -> V { V::Num(x as f64) }
    fn mouse(percent: i64, state: i64) -> Battery { bat(&[("Type", n(5)), ("Model", V::Text("G Pro".into())), ("Percentage", n(percent)), ("State", n(state))]) }
    fn see(w: &World) -> Value { serde_json::from_str(&w.state()).unwrap() }

    #[test]
    fn told_once() {
        let (mut w, mut told) = (World { low_at: 10, ..World::default() }, BTreeSet::new());
        let mut at = |w: &mut World, b: Battery, path: &str| { w.batteries.clear(); w.batteries.insert(path.into(), b); w.warn(&mut told).0.len() };
        assert_eq!(at(&mut w, mouse(11, 2), "/1"), 0);
        assert_eq!(at(&mut w, mouse(10, 2), "/1"), 1);
        assert_eq!(at(&mut w, mouse(11, 2), "/1"), 0); // up and down around the line
        assert_eq!(at(&mut w, mouse(9, 2), "/1"), 0);
        assert_eq!(at(&mut w, mouse(0, 0), "/2"), 0); // it sleeps
        assert_eq!(at(&mut w, mouse(8, 2), "/3"), 0); // it is back, with another number
        assert_eq!(at(&mut w, mouse(9, 1), "/3"), 0); // on the cable
        assert_eq!(at(&mut w, mouse(80, 2), "/3"), 0);
        assert_eq!(at(&mut w, mouse(10, 2), "/3"), 1); // the next time
    }
    #[test]
    fn not_known_is_not_empty() {
        assert_eq!((mouse(0, 0).percent(), mouse(0, 2).percent(), mouse(55, 0).percent()), (None, Some(0), Some(55)));
        assert!(!mouse(0, 0).low(10) && mouse(5, 0).low(10) && !mouse(5, 1).low(10) && !mouse(5, 4).low(10));
        let word = bat(&[("Type", n(12)), ("Model", V::Text("Xbox".into())), ("Percentage", n(5)), ("BatteryLevel", n(4)), ("State", n(2))]);
        assert_eq!((word.percent(), word.says().as_str(), word.low(10)), (None, "Nearly empty", true));
    }
    #[test]
    fn nothing_to_show() {
        let mut w = World::default();
        assert_eq!(see(&w)["show"], false);
        w.batteries.insert("/ac".into(), bat(&[("Type", n(1)), ("PowerSupply", V::Yes(true))]));
        assert_eq!(see(&w)["show"], false);
        w.batteries.insert("/m".into(), mouse(80, 2));
        let s = see(&w);
        assert_eq!((s["show"].as_bool(), s["icon"].as_str(), s["tip"].as_str()), (Some(true), Some("battery-080"), Some("G Pro: 80 %")));
    }
    #[test]
    fn laptop_first() {
        let mut w = World { low_at: 10, ..World::default() };
        w.batteries.insert("/a".into(), mouse(5, 2));
        w.batteries.insert("/b".into(), bat(&[("Type", n(2)), ("PowerSupply", V::Yes(true)), ("IsPresent", V::Yes(true)), ("Percentage", V::Num(71.6)), ("State", n(2)), ("TimeToEmpty", n(9000)), ("EnergyRate", V::Num(12.34)), ("Capacity", n(93))]));
        let s = see(&w);
        assert_eq!((s["batteries"][0]["says"].as_str(), s["percent"].as_i64(), s["low"].as_bool()), (Some("2 h 30 min left"), Some(72), Some(true)));
        assert_eq!(s["batteries"][0]["details"][0][1], "12.3 W");
    }
    #[test]
    fn brightness() {
        let m = |now, max| Monitor { now, max, ..Monitor::default() };
        assert_eq!((percent(&m(5000, 10000)), percent(&m(1, 0)), steps(&m(0, 7), 1), steps(&m(0, 7), 0), steps(&m(0, 100), 250), steps(&m(0, 0), 50)), (50, 0, 1, 0, 100, 0));
    }
    #[test]
    fn only_what_is_shown_wakes() {
        let mut b = mouse(50, 2);
        let map = |k: &str, v: V| V::Map([(k.to_string(), v)].into());
        assert!(!b.put(map("Voltage", n(4))) && !b.put(map("Percentage", n(50))) && b.put(map("Percentage", n(49))));
    }
    #[test]
    fn letters() {
        assert_eq!((short(&["us".into(), "".into(), "English".into()]), short(&["de".into(), "GER".into(), "".into()])), ("US".into(), "GER".into()));
    }
}
