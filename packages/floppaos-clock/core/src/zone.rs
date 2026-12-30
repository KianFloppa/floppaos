// SPDX-License-Identifier: GPL-3.0-or-later
//! Time zones, from the files of the system (/usr/share/zoneinfo). "Local" is the one of this PC (/etc/localtime).

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tz::TimeZone;

pub const PLACE: &str = "/usr/share/zoneinfo";

pub struct Zone { pub id: String, rules: TimeZone }

fn local_file() -> PathBuf { std::env::var_os("FLOPPAOS_LOCALTIME").map_or("/etc/localtime".into(), PathBuf::from) }

/// The name of this PC's time zone
pub fn local_id() -> Option<String> {
    let real = std::fs::canonicalize(local_file()).ok()?;
    // "/usr/share/zoneinfo/Europe/Berlin", also under another root
    let s = real.to_str()?.rsplit_once("zoneinfo/")?.1;
    Some(s.trim_start_matches("posix/").trim_start_matches("right/").to_string())
}

/// A name from a file or a setting never leads out of the folder
pub fn fits(id: &str) -> bool { !id.is_empty() && id.len() < 64 && !id.starts_with(['/', '-']) && !id.contains("..") && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"/_+-".contains(&b)) }

pub fn known(id: &str) -> bool { fits(id) && std::path::Path::new(PLACE).join(id).is_file() }

impl Zone {
    pub fn open(id: &str) -> Option<Zone> {
        let (file, name) = if id == "Local" { (local_file(), local_id()) } else { (fits(id).then(|| PathBuf::from(PLACE).join(id))?, None) };
        match std::fs::read(&file) {
            Ok(b) => Some(Zone { id: name.unwrap_or(id.into()), rules: TimeZone::from_tz_data(&b).ok()? }),
            // a system where nobody has chosen one counts in UTC
            Err(e) if id == "Local" && e.kind() == std::io::ErrorKind::NotFound => Some(Zone { id: "UTC".into(), rules: TimeZone::utc() }),
            Err(_) => None,
        }
    }
    /// How far from UTC, in seconds, and its short name at that time
    pub fn at(&self, unix: i64) -> (i32, String) {
        let Ok(t) = self.rules.find_local_time_type(unix) else { return (0, "UTC".into()) };
        let code = t.time_zone_designation();
        // many places have no short name, only "+03"
        let code = if code.starts_with(['+', '-']) { format!("UTC{}", offset(t.ut_offset())) } else { code.into() };
        (t.ut_offset(), code)
    }
}

/// "+1", "-3:30"
fn offset(s: i32) -> String {
    let m = s.unsigned_abs() / 60;
    let sign = if s < 0 { '-' } else { '+' };
    if m % 60 == 0 { format!("{sign}{}", m / 60) } else { format!("{sign}{}:{:02}", m / 60, m % 60) }
}
pub fn from_utc(s: i32) -> String { if s == 0 { "UTC".into() } else { format!("UTC{}", offset(s)) } }

pub fn now_ms() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or_else(|e| -(e.duration().as_millis() as i64), |d| d.as_millis() as i64) }

/// Every place there is, with its country: (name, country), from the system's own list
pub fn all() -> Vec<(String, String)> {
    let read = |f: &str| std::fs::read_to_string(format!("{PLACE}/{f}")).unwrap_or_default();
    let (names, list) = (read("iso3166.tab"), read("zone.tab"));
    let country = |code: &str| names.lines().find_map(|l| l.split_once('\t').filter(|(c, _)| *c == code)).map_or("", |(_, n)| n).to_string();
    let mut l: Vec<_> = list.lines().filter(|l| !l.starts_with('#')).filter_map(|l| { let mut p = l.split('\t'); let c = p.next()?; Some((p.nth(1)?.to_string(), country(c))) }).collect();
    l.push(("UTC".into(), String::new()));
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{Day, Moment};
    fn at(id: &str, day: (i64, u32, u32), h: i64, m: i64) -> (String, String) {
        let unix = Day::new(day.0, day.1, day.2).number() * 86400 + h * 3600 + m * 60;
        let (o, c) = Zone::open(id).unwrap().at(unix);
        let t = Moment::at(unix * 1000, o, &c, id);
        (format!("{} {:02}:{:02}", t.day.iso(), t.h, t.min), c)
    }
    fn is(a: (String, String), b: &str, c: &str) { assert_eq!((a.0.as_str(), a.1.as_str()), (b, c)); }

    #[test]
    fn summer_time() {
        is(at("Europe/Berlin", (2027, 3, 28), 0, 59), "2027-03-28 01:59", "CET");
        is(at("Europe/Berlin", (2027, 3, 28), 1, 0), "2027-03-28 03:00", "CEST");
        is(at("Europe/Berlin", (2027, 10, 31), 0, 59), "2027-10-31 02:59", "CEST");
        is(at("Europe/Berlin", (2027, 10, 31), 1, 0), "2027-10-31 02:00", "CET");
        // long after the last line of the file: only the rule at its end knows
        is(at("Europe/Berlin", (2090, 7, 1), 12, 0), "2090-07-01 14:00", "CEST");
        is(at("Australia/Lord_Howe", (2027, 1, 1), 0, 0), "2027-01-01 11:00", "UTC+11");
        is(at("America/New_York", (2027, 1, 1), 3, 0), "2026-12-31 22:00", "EST");
        is(at("Asia/Kathmandu", (2026, 12, 31), 18, 30), "2027-01-01 00:15", "UTC+5:45");
    }

    #[test]
    fn names() {
        assert!(fits("America/Argentina/Buenos_Aires") && fits("Etc/GMT+5") && !fits("../../etc/passwd") && !fits("/etc/passwd") && !fits("") && !fits("a b"));
        assert!(Zone::open("Europe/Nowhere").is_none());
        assert_eq!([from_utc(0), from_utc(-12600), from_utc(3600)], ["UTC", "UTC-3:30", "UTC+1"]);
        assert!(all().iter().any(|z| z == &("Europe/Berlin".to_string(), "Germany".to_string())));
    }
}
