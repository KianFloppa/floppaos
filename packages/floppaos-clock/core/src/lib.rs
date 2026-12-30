// SPDX-License-Identifier: GPL-3.0-or-later
//! The core of the clock: dates, time zones, words, the pages of the calendar, and when to wake up next. It lives inside the taskbar
//! (ui/clock.cpp links it in): a program of its own would have to wake up as well, every second, only to say what time it is.
//! What it is asked is a list, what it answers is JSON. main.rs offers the same over lines of text, for the tests.
//!
//!   ["words",REGION,LANGUAGE_WORDS,"de_DE"]  words and formats, from Qt     ["conf",{...}]  the settings, called as in applet/contents/config/main.xml
//!   ["need",0|1|2]   wake up never, every minute, every second              ["again"]       this PC may be in another time zone now
//!   ["now"]          what the taskbar shows                                 ["tip"]         what stands over it
//!   ["zones"]        the clocks of the other places                         ["copy"]        everything that can be copied
//!   ["page","days"|"months"|"years",YEAR,MONTH]                             ["day",ISO]     its long name, its week
//!   ["move",ISO,DAYS,MONTHS]                                                ["agenda",ISO,[EVENT ...]]

pub mod city;
pub mod text;
pub mod zone;

use serde_json::{Value, json};
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char};
use text::{Day, Moment, Words};
use zone::Zone;

/// The settings that matter here
#[derive(Default)]
struct Conf { seconds: u64, hours: u64, date: String, custom: String, zone: String, zones: Vec<String>, always: bool, zone_as: u64, first_day: i64 }

pub struct Core {
    region: Words,
    language: Words,
    cities: city::Cities,
    conf: Conf,
    zones: HashMap<String, Option<Zone>>,
    named: HashMap<String, String>,
    timer: i32,
    need: u64,
    /// the tests say what time it is
    pretend: Option<i64>,
}

const DAY: i64 = 86_400_000;

impl Default for Core { fn default() -> Self { Core::new() } }

impl Core {
    pub fn new() -> Core {
        Core {
            region: Words::default(), language: Words::default(), cities: city::Cities::new("en"), zones: HashMap::new(), named: HashMap::new(), need: 0, pretend: None,
            conf: Conf { seconds: 1, hours: 1, date: "shortDate".into(), zone: "Local".into(), zones: vec!["Local".into()], first_day: -1, ..Conf::default() },
            timer: unsafe { libc::timerfd_create(libc::CLOCK_REALTIME, libc::TFD_CLOEXEC | libc::TFD_NONBLOCK) },
        }
    }

    // ---- waking up

    pub fn timer(&self) -> i32 { self.timer }

    /// On the full second or minute of the clock on the wall, by the kernel's own count: never early, never a little later each time. It also
    /// wakes up when somebody sets the clock and after sleep
    fn arm(&self) {
        let each = match self.need { 0 => 0, 1 => 60, _ => 1 };
        let at = |s| libc::timespec { tv_sec: s, tv_nsec: 0 };
        let next = if each == 0 { 0 } else { (zone::now_ms().div_euclid(1000) / each + 1) * each };
        let t = libc::itimerspec { it_interval: at(each), it_value: at(next) };
        unsafe { libc::timerfd_settime(self.timer, libc::TFD_TIMER_ABSTIME | libc::TFD_TIMER_CANCEL_ON_SET, &t, std::ptr::null_mut()) };
    }

    /// The timer rang
    pub fn due(&self) {
        let mut n = 0u64;
        if unsafe { libc::read(self.timer, (&raw mut n).cast(), 8) } != 8 { self.arm(); }   // the clock was set
    }

    // ---- places

    fn ms(&self) -> i64 { self.pretend.unwrap_or_else(zone::now_ms) }
    fn zone(&mut self, id: &str) -> Option<&Zone> { self.zones.entry(id.into()).or_insert_with(|| Zone::open(id)).as_ref() }
    fn local(&mut self) -> String { self.zone("Local").map_or("UTC".into(), |z| z.id.clone()) }
    fn moment(&mut self, id: &str, ms: i64) -> Option<Moment> {
        let z = self.zone(id)?;
        let (o, code) = z.at(ms.div_euclid(1000));
        Some(Moment::at(ms, o, &code, &z.id))
    }
    fn here(&mut self) -> Moment { let (z, ms) = (self.conf.zone.clone(), self.ms()); self.moment(&z, ms).or_else(|| self.moment("UTC", ms)).unwrap_or_default() }
    fn place(&mut self, t: &Moment) -> String {
        match self.conf.zone_as {
            0 => t.code.clone(),
            1 => { let c = &self.cities; self.named.entry(t.zone.clone()).or_insert_with(|| c.name(&t.zone)).clone() }
            _ => zone::from_utc(t.offset),
        }
    }

    // ---- words

    fn date(&self, t: &Moment) -> String {
        let f = match self.conf.date.as_str() { "custom" => &self.conf.custom, "longDate" => &self.region.date_long, "isoDate" => return t.day.iso(), _ => &self.region.date_short };
        self.region.format(t, f)
    }
    fn time(&self, t: &Moment, seconds: bool) -> String { let (a, b) = self.region.clock(self.conf.hours); self.region.format(t, if seconds { &b } else { &a }) }
    /// In the order of the region, with the words of the language: the calendar and what stands over the clock speak one language
    fn long(&self, day: Day) -> String { capital(&self.language.format(&Moment { day, ..Moment::default() }, &self.region.date_long)) }

    fn now(&mut self) -> Value {
        let mut t = self.here();
        let (local, seconds) = (self.local(), self.conf.seconds == 2);
        let shown = self.conf.always || self.conf.zone != "Local" && t.zone != local;
        // the widest this clock can get, so that it never moves: 8 stands for all digits
        let wide: Vec<String> = [1, 13].iter().map(|h| self.time(&Moment { h: *h, ..t.clone() }, seconds).chars().map(|c| if c.is_numeric() { '0' } else { c }).collect()).collect();
        let (place, chosen) = (if shown { self.place(&t) } else { String::new() }, self.conf.zone.clone());
        let lost = self.zone(&chosen).is_none();
        // the long name of the time zone, for the few who write it in their date
        if self.conf.custom.contains("tttt") { t.zone = self.cities.long(&t.zone, self.ms()); }
        json!({"time": self.time(&t, seconds), "date": self.date(&t), "zone": place, "wide": wide, "zero": self.region.zero.to_string(), "day": t.day.iso(), "lost": lost})
    }

    /// The places somebody chose, from west to east. This PC's own city is there once, not twice
    fn clocks(&mut self, seconds: bool) -> Vec<Value> {
        let (ms, now, local) = (self.ms(), self.here(), self.local());
        let zones = self.conf.zones.clone();
        let twice = zones.iter().any(|z| z == "Local");
        let mut l: Vec<Moment> = zones.iter().filter(|z| !twice || *z == "Local" || **z != local).filter_map(|z| self.moment(z, ms)).collect();
        l.sort_by_key(|t| t.offset);
        l.into_iter().map(|t| {
            let mut time = self.time(&t, seconds);
            if t.day != now.day { time += &format!(" {}", self.language.days_short[t.day.weekday()]); }
            let m = (t.offset - now.offset) / 60;
            let (h, rest, word) = (m.abs() / 60, m.abs() % 60, if m > 0 { "later" } else { "earlier" });
            let later = if m == 0 { String::new() } else if rest == 0 { format!("{h} hour{} {word}", if h == 1 { "" } else { "s" }) } else { format!("{h}:{rest:02} hours {word}") };
            json!({"name": self.place(&t), "time": time, "later": later, "now": t.zone == now.zone})
        }).collect()
    }

    fn copy(&mut self) -> Value {
        let (t, s) = (self.here(), self.conf.seconds == 2);
        let (long, short) = (self.region.format(&t, &self.region.time_long.replace("tttt", "t")), self.region.format(&t, &self.region.time_short));
        let time = if s { &long } else { &short };
        let (day, iso) = (self.region.format(&t, &self.region.date_long), t.day.iso());
        let ms = self.ms();
        let julian = 2_440_587.5 + ms as f64 / DAY as f64;
        let mut l = vec![time.clone(), if s { short.clone() } else { long.clone() }, self.region.format(&t, &self.region.date_short), self.date(&t), day.clone(), format!("{day} {time}"), iso.clone(), format!("{iso} {time}")];
        let mut seen = std::collections::HashSet::new();
        l.retain(|x| seen.insert(x.clone()));
        json!({"list": l, "other": [["UNIX time", ms.div_euclid(1000).to_string()], ["Julian date", format!("{julian:.5}")]]})
    }

    // ---- the calendar

    fn first_day(&self) -> u32 { u32::try_from(self.conf.first_day).map_or(self.region.first_day, |d| d % 7) }

    /// One page: 42 days, 12 months or 12 years. "here" is false for those that belong to the page before or after
    fn page(&self, kind: &str, y: i64, m: i64) -> Value {
        // the month before January is December
        let day = Day { y: y.clamp(1, 9999), m: 1, d: 1 }.months(m - 1);
        let (y, m) = if day.y < 1 { (1, 1) } else if day.y > 9999 { (9999, 12) } else { (day.y, day.m) };
        let w = &self.language;
        let year = self.region.digits(&y.to_string());
        let cell = |id: String, text: String, here: bool| json!({"id": id, "text": text, "here": here});
        let (title, cells, heads, weeks) = match kind {
            "days" => {
                let (first, one) = (self.first_day(), Day::new(y, m, 1));
                let before = (one.weekday() as u32 + 7 - first) % 7;
                let start = one.number() - i64::from(before);
                let cells = (0..42).map(|i| { let d = Day::from(start + i); cell(d.iso(), self.region.digits(&d.d.to_string()), d.m == m) }).collect::<Vec<_>>();
                // a week has the number of its Monday
                let monday = i64::from((8 - first) % 7);
                let weeks = (0..6).map(|i| self.region.digits(&Day::from(start + i * 7 + monday).week().to_string())).collect();
                (format!("{} {year}", w.months[m as usize - 1]), cells, (0..7).map(|i| w.days_short[(first as usize + i) % 7].clone()).collect(), weeks)
            }
            "months" => (year, (1..=12).map(|n| cell(format!("{y:04}-{n:02}"), w.months[n - 1].clone(), true)).collect(), vec![], vec![]),
            _ => {
                let ten = y - y % 10;
                (format!("{} \u{2013} {}", self.region.digits(&ten.max(1).to_string()), self.region.digits(&(ten + 9).to_string())), (ten - 1..=ten + 10).map(|n| cell(format!("{n:04}"), self.region.digits(&n.to_string()), n >= ten && n < ten + 10)).collect(), vec![], vec![])
            }
        };
        json!({"kind": kind, "y": y, "m": m, "title": capital(&title), "cells": cells, "heads": heads, "weeks": weeks})
    }

    /// The events of a day in their order, with the words for when. What began long before says its day, not its time
    fn agenda(&mut self, day: Day, events: &[Value]) -> Value {
        let from = day.number() * DAY;
        let year = |c: char| c == 'y' || c == 'Y';
        let f = self.region.date_short.clone();
        let short = match (f.find(year), f.rfind(year)) { (Some(a), Some(b)) => format!("{}{}", f[..a].trim_end_matches(['.', '/', ' ', '-']), if a == 0 { f[b + 1..].trim_start_matches(['.', '/', ' ', '-']) } else { &f[b + 1..] }), _ => f };
        let mut l: Vec<(i64, i64, Value)> = events.iter().map(|e| {
            let (a, b) = (whole(&e["start"]).unwrap_or(0), whole(&e["end"]).unwrap_or(0));
            // on the clock of this PC
            let mut wall = |ms: i64| self.moment("Local", ms).map(|t| (ms + i64::from(t.offset) * 1000, t)).unwrap_or_default();
            let ((wa, ta), (wb, tb)) = (wall(a), wall(b));
            let all_day = e["whole"] == true || wa < from && wb > from + DAY || wa == wb && wa % DAY == 0;
            let word = |time: bool, t: &Moment| if time { self.time(t, false) } else { self.region.format(t, &short) };
            let mut e = e.clone();
            e["from"] = json!(if all_day { String::new() } else { word(wa >= from - DAY / 2, &ta) });
            e["to"] = json!(if all_day || wb == wa { String::new() } else { word(wb <= from + DAY * 3 / 2, &tb) });
            (whole(&e["kind"]).unwrap_or(0), a, e)
        }).collect();
        l.sort_by_key(|e| (e.0, e.1));
        l.into_iter().map(|e| e.2).collect()
    }

    // ---- what it is asked

    pub fn ask(&mut self, what: &Value) -> Value {
        let text = |n: usize| what[n].as_str().unwrap_or("");
        match text(0) {
            "now" => self.now(),
            "need" => {
                self.need = whole(&what[1]).map(i64::unsigned_abs).unwrap_or(0);
                self.arm();
                Value::Null
            }
            "again" => { self.zones.clear(); Value::Null }
            "words" => {
                self.region.read(&what[1]);
                self.language.read(&what[2]);
                if !text(3).is_empty() { self.cities = city::Cities::new(text(3)); }
                self.named.clear();
                Value::Null
            }
            "conf" => {
                let c = &what[1];
                let list = c["selectedTimeZones"].as_array().map(|l| l.iter().filter_map(|z| z.as_str().map(String::from)).collect::<Vec<_>>()).filter(|l| !l.is_empty());
                let words = |k: &str, or: &str| c[k].as_str().filter(|s| !s.is_empty()).unwrap_or(or).to_string();
                self.conf = Conf {
                    seconds: whole(&c["showSeconds"]).map(i64::unsigned_abs).unwrap_or(1), hours: whole(&c["use24hFormat"]).map(i64::unsigned_abs).unwrap_or(1), date: words("dateFormat", "shortDate"), custom: words("customDateFormat", ""), zone: words("lastSelectedTimezone", "Local"),
                    zones: list.unwrap_or(vec!["Local".into()]), always: c["showLocalTimezone"] == true, zone_as: whole(&c["displayTimezoneFormat"]).map(i64::unsigned_abs).unwrap_or(0), first_day: whole(&c["firstDayOfWeek"]).unwrap_or(-1),
                };
                Value::Null
            }
            "tip" => { let day = self.here().day; json!({"title": self.long(day), "zones": self.clocks(self.conf.seconds > 0)}) }
            "zones" => json!(self.clocks(self.conf.seconds == 2)),
            "sorted" => {
                let ms = self.ms();
                let mut l: Vec<(i32, String)> = self.conf.zones.clone().into_iter().map(|z| (self.moment(&z, ms).map_or(0, |t| t.offset), z)).collect();
                l.sort_by_key(|z| z.0);
                l.into_iter().map(|z| z.1).collect()
            }
            "copy" => self.copy(),
            "page" => self.page(text(1), whole(&what[2]).unwrap_or(1970), whole(&what[3]).unwrap_or(1)),
            "day" => Day::read(text(1)).map_or(Value::Null, |d| json!({"title": self.long(d), "week": self.region.digits(&d.week().to_string())})),
            "move" => Day::read(text(1)).map_or(Value::Null, |d| {
                let to = Day::from(d.months(whole(&what[3]).unwrap_or(0)).number() + whole(&what[2]).unwrap_or(0));
                json!(if (1..=9999).contains(&to.y) { to } else { d }.iso())
            }),
            "agenda" => Day::read(text(1)).map_or(json!([]), |d| self.agenda(d, what[2].as_array().map_or(&[], |l| l))),
            "pretend" => { self.pretend = whole(&what[1]); Value::Null }
            _ => Value::Null,
        }
    }
}

impl Drop for Core { fn drop(&mut self) { unsafe { libc::close(self.timer) }; } }

/// A script has only one kind of numbers: 5 may come as 5.0
fn whole(v: &Value) -> Option<i64> { v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)) }
fn capital(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }

// ---- for ui/clock.cpp. A mistake in here must never take the taskbar with it: it answers "null"

#[unsafe(no_mangle)]
pub extern "C" fn floppaclock_new() -> *mut Core { Box::into_raw(Box::new(Core::new())) }
/// # Safety
/// The pointer is from floppaclock_new and is not used again
#[unsafe(no_mangle)]
pub unsafe extern "C" fn floppaclock_free(c: *mut Core) { drop(unsafe { Box::from_raw(c) }) }
/// # Safety
/// As above, and the text ends with a 0
#[unsafe(no_mangle)]
pub unsafe extern "C" fn floppaclock_ask(c: *mut Core, what: *const c_char) -> *mut c_char {
    let (c, what) = unsafe { (&mut *c, CStr::from_ptr(what)) };
    let said = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| c.ask(&serde_json::from_slice(what.to_bytes()).unwrap_or(Value::Null)).to_string()));
    CString::new(said.unwrap_or("null".into())).unwrap_or_default().into_raw()
}
/// # Safety
/// The text is from floppaclock_ask
#[unsafe(no_mangle)]
pub unsafe extern "C" fn floppaclock_done(text: *mut c_char) { drop(unsafe { CString::from_raw(text) }) }
/// # Safety
/// As above
#[unsafe(no_mangle)]
pub unsafe extern "C" fn floppaclock_timer(c: *const Core) -> i32 { unsafe { (*c).timer } }
/// # Safety
/// As above
#[unsafe(no_mangle)]
pub unsafe extern "C" fn floppaclock_due(c: *const Core) { unsafe { (*c).due() } }

#[cfg(test)]
mod tests {
    use super::*;
    fn core(conf: Value, day: (i64, u32, u32), h: i64) -> Core {
        let mut c = Core::new();
        c.ask(&json!(["conf", conf]));
        c.ask(&json!(["pretend", Day::new(day.0, day.1, day.2).number() * DAY + h * 3_600_000 + 44 * 60_000 + 28_000]));
        c
    }

    #[test]
    fn as_the_taskbar_shows_it() {
        let mut c = core(json!({"showSeconds": 2, "use24hFormat": 2, "dateFormat": "custom", "customDateFormat": "d MMM yyyy", "lastSelectedTimezone": "Europe/Berlin", "selectedTimeZones": ["Europe/Berlin", "America/New_York", "Asia/Kolkata"]}), (2026, 12, 31), 23);
        let n = c.ask(&json!(["now"]));
        assert_eq!((n["time"].as_str(), n["date"].as_str(), n["day"].as_str(), n["wide"][0].as_str()), (Some("00:44:28"), Some("1 Jan 2027"), Some("2027-01-01"), Some("00:00:00")));
        let z = c.ask(&json!(["zones"]));
        assert_eq!((z[0]["name"].as_str(), z[0]["time"].as_str(), z[0]["later"].as_str(), &z[0]["now"]), (Some("EST"), Some("18:44:28 Thu"), Some("6 hours earlier"), &json!(false)));
        assert_eq!((z[1]["now"].clone(), z[2]["later"].as_str()), (json!(true), Some("4:30 hours later")));
        assert_eq!(c.ask(&json!(["sorted"])), json!(["America/New_York", "Europe/Berlin", "Asia/Kolkata"]));
        c.ask(&json!(["conf", {"lastSelectedTimezone": "Europe/Nowhere"}]));
        assert_eq!(c.ask(&json!(["now"]))["lost"], true);
    }

    #[test]
    fn pages() {
        let c = |first: i64, y: i64, m: i64| core(json!({"firstDayOfWeek": first}), (2026, 1, 1), 0).ask(&json!(["page", "days", y, m]));
        let p = c(1, 2026, 12);
        assert_eq!((p["cells"][0]["id"].as_str(), &p["cells"][0]["here"], &p["heads"][0], &p["weeks"]), (Some("2026-11-30"), &json!(false), &json!("Mon"), &json!(["49", "50", "51", "52", "53", "1"])));
        let p = c(0, 2026, 12);
        assert_eq!((p["cells"][0]["id"].as_str(), &p["heads"][0], &p["weeks"][0]), (Some("2026-11-29"), &json!("Sun"), &json!("49")));
        assert_eq!((c(6, 2027, 1)["cells"][0]["id"].clone(), c(6, 2027, 1)["weeks"][0].clone()), (json!("2026-12-26"), json!("53")));
        // February 2027 starts on a Monday
        assert_eq!(c(1, 2027, 2)["cells"][0]["id"], "2027-02-01");
        assert_eq!((c(1, 2026, 13)["title"].clone(), c(1, 2027, 0)["title"].clone()), (json!("January 2027"), json!("December 2026")));
        assert_eq!((c(1, 1, 0)["y"].clone(), c(1, 9999, 13)["m"].clone()), (json!(1), json!(12)));
        let p = core(json!({}), (2026, 1, 1), 0).ask(&json!(["page", "years", 2026, 5]));
        assert_eq!((&p["title"], &p["cells"][0]["here"], &p["cells"][1]["id"]), (&json!("2020 \u{2013} 2029"), &json!(false), &json!("2020")));
    }

    #[test]
    fn moving() {
        let mut c = Core::new();
        for (d, days, months, to) in [("2026-12-31", 1, 0, "2027-01-01"), ("2026-12-31", 0, 2, "2027-02-28"), ("2027-01-01", -7, 0, "2026-12-25"), ("9999-12-31", 1, 0, "9999-12-31")] { assert_eq!(c.ask(&json!(["move", d, days, months])), to); }
        assert_eq!(c.ask(&json!(["day", "2027-01-01"])), json!({"title": "Friday, 1 January 2027", "week": "53"}));
        assert_eq!([c.ask(&json!(["day", "x"])), c.ask(&json!(5)), c.ask(&json!(["page"]))["y"].clone()], [Value::Null, Value::Null, json!(1970)]);
    }

    #[test]
    fn events_of_a_day() {
        let mut c = core(json!({"use24hFormat": 2}), (2026, 12, 30), 0);
        let o = c.moment("Local", 0).unwrap().offset as i64 * 1000;
        let at = |d: i64, h: i64| (Day::new(2026, 12, 30).number() + d) * DAY + h * 3_600_000 - o;
        let e = |kind: i64, a: i64, b: i64, whole: bool| json!({"kind": kind, "start": a, "end": b, "whole": whole});
        let l = c.ask(&json!(["agenda", "2026-12-30", [e(1, at(0, 14), at(0, 15), false), e(1, at(-3, 9), at(0, 9), false), e(0, at(0, 0), at(0, 0), true), e(1, at(-1, 20), at(4, 9), false), e(1, at(0, 9), at(5, 9), false)]]));
        let l: Vec<_> = l.as_array().unwrap().iter().map(|e| (e["from"].as_str().unwrap(), e["to"].as_str().unwrap())).collect();
        assert_eq!(l, [("", ""), ("2026-12-27".trim_start_matches("2026-"), "09:00"), ("", ""), ("09:00", "01-04"), ("14:00", "15:00")]);
    }

    #[test]
    fn wakes_up_on_time() {
        let mut c = Core::new();
        c.ask(&json!(["need", 2]));
        let mut p = libc::pollfd { fd: c.timer, events: libc::POLLIN, revents: 0 };
        assert_eq!(unsafe { libc::poll(&mut p, 1, 1500) }, 1);
        let late = zone::now_ms().rem_euclid(1000);
        assert!(late < 200, "{late} ms late");
        c.due();
        c.ask(&json!(["need", 0]));
        assert_eq!(unsafe { libc::poll(&mut p, 1, 1200) }, 0);
    }
}
