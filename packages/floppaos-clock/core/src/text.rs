// SPDX-License-Identifier: GPL-3.0-or-later
//! Days since 1970 and back, and dates and times as words. The words and formats of the user's language and region come from Qt
//! (ui/clock.cpp); how a format is read is the same as in Qt, so what somebody typed for KDE's clock looks the same here.

use serde_json::Value;

/// A date of the calendar
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Day { pub y: i64, pub m: u32, pub d: u32 }

impl Day {
    pub fn new(y: i64, m: u32, d: u32) -> Self { Day { y, m, d } }
    /// "2026-12-30"
    pub fn read(s: &str) -> Option<Self> {
        let mut p = s.splitn(3, '-');
        let (y, m, d) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?);
        ((1..=9999).contains(&y) && (1..=12).contains(&m) && (1..=length(y, m)).contains(&d)).then_some(Day { y, m, d })
    }
    pub fn iso(self) -> String { format!("{:04}-{:02}-{:02}", self.y, self.m, self.d) }
    pub fn number(self) -> i64 {
        let y = if self.m <= 2 { self.y - 1 } else { self.y };
        let (era, m) = (y.div_euclid(400), i64::from(self.m));
        let (of_era, of_year) = (y.rem_euclid(400), (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(self.d) - 1);
        era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
    }
    pub fn from(number: i64) -> Self {
        let z = number + 719_468;
        let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        Day { y: yoe + era * 400 + i64::from(m <= 2), m: m as u32, d: (doy - (153 * mp + 2) / 5 + 1) as u32 }
    }
    /// 0 is Sunday
    pub fn weekday(self) -> usize { (self.number() + 4).rem_euclid(7) as usize }
    /// The week as in ISO 8601: weeks start on Monday, the first one has the first Thursday of the year
    pub fn week(self) -> u32 {
        let thursday = self.number() - (self.weekday() as i64 + 6) % 7 + 3;
        ((thursday - Day::new(Day::from(thursday).y, 1, 1).number()) / 7 + 1) as u32
    }
    /// Months later or earlier, on the last day when that month is shorter
    pub fn months(self, n: i64) -> Self {
        let all = self.y * 12 + i64::from(self.m) - 1 + n;
        let (y, m) = (all.div_euclid(12), all.rem_euclid(12) as u32 + 1);
        Day { y, m, d: self.d.min(length(y, m)) }
    }
}

pub fn length(y: i64, m: u32) -> u32 {
    match m { 2 => 28 + u32::from(y % 4 == 0 && y % 100 != 0 || y % 400 == 0), 4 | 6 | 9 | 11 => 30, _ => 31 }
}

/// A date and a time at some place
#[derive(Clone, Debug, Default)]
pub struct Moment { pub day: Day, pub h: u32, pub min: u32, pub s: u32, pub ms: u32, pub offset: i32, pub code: String, pub zone: String }

impl Moment {
    pub fn at(unix_ms: i64, offset: i32, code: &str, zone: &str) -> Self {
        let here = unix_ms + i64::from(offset) * 1000;
        let of = here.rem_euclid(86_400_000);
        Moment { day: Day::from(here.div_euclid(86_400_000)), h: (of / 3_600_000) as u32, min: (of / 60_000 % 60) as u32, s: (of / 1000 % 60) as u32, ms: (of % 1000) as u32, offset, code: code.into(), zone: zone.into() }
    }
}

/// The words of a language and the formats of a region
#[derive(Clone, Debug)]
pub struct Words {
    pub months: Vec<String>,
    pub months_short: Vec<String>,
    pub days: Vec<String>,
    pub days_short: Vec<String>,
    pub am: String,
    pub pm: String,
    pub date_short: String,
    pub date_long: String,
    pub time_short: String,
    pub time_long: String,
    /// what stands for 0: some languages have digits of their own
    pub zero: char,
    /// 0 is Sunday
    pub first_day: u32,
}

impl Default for Words {
    fn default() -> Self {
        let l = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        let (months, days) = (l("January February March April May June July August September October November December"), l("Sunday Monday Tuesday Wednesday Thursday Friday Saturday"));
        let short = |v: &[String]| v.iter().map(|w| w.chars().take(3).collect()).collect();
        Words {
            months_short: short(&months), days_short: short(&days), months, days, am: "AM".into(), pm: "PM".into(),
            date_short: "yyyy-MM-dd".into(), date_long: "dddd, d MMMM yyyy".into(), time_short: "HH:mm".into(), time_long: "HH:mm:ss".into(), zero: '0', first_day: 1,
        }
    }
}

impl Words {
    /// What is missing stays as it is
    pub fn read(&mut self, v: &Value) {
        for (key, to, n) in [("months", &mut self.months, 12), ("months_short", &mut self.months_short, 12), ("days", &mut self.days, 7), ("days_short", &mut self.days_short, 7)] {
            if let Some(l) = v[key].as_array().filter(|l| l.len() == n) {
                *to = l.iter().map(|w| w.as_str().unwrap_or("").to_string()).collect();
            }
        }
        for (key, to) in [("am", &mut self.am), ("pm", &mut self.pm), ("date_short", &mut self.date_short), ("date_long", &mut self.date_long), ("time_short", &mut self.time_short), ("time_long", &mut self.time_long)] {
            if let Some(s) = v[key].as_str().filter(|s| !s.is_empty()) { *to = s.into(); }
        }
        if let Some(c) = v["zero"].as_str().and_then(|s| s.chars().next()) { self.zero = c; }
        if let Some(n) = v["first_day"].as_u64() { self.first_day = n as u32 % 7; }
    }

    pub fn digits(&self, s: &str) -> String {
        if self.zero == '0' { return s.into() }
        s.chars().map(|c| c.to_digit(10).and_then(|n| char::from_u32(self.zero as u32 + n)).unwrap_or(c)).collect()
    }

    /// The format of a clock without seconds and with them. "how": 0 with AM and PM, 1 as the region has it, 2 with 24 hours
    pub fn clock(&self, how: u64) -> (String, String) {
        let f = &self.time_short;
        let is = |c: char, w: char| c.eq_ignore_ascii_case(&w);
        // where AM and PM stand; in Chinese and Korean before the hours
        let half = f.to_lowercase().split('\'').step_by(2).any(|p| p.contains('a'));
        let front = half && f.starts_with(['A', 'a']);
        let parts = (|| {
            let from = f.find(|c| is(c, 'h'))?;
            let to = from + f[from..].find(|c| !is(c, 'h'))?;
            let min = f.to_lowercase().rfind("mm").filter(|m| *m > to)?;
            Some((f[from..to].to_lowercase(), f[to..min].to_string()))
        })();
        let (mut hours, between) = parts.unwrap_or(("hh".into(), ":".into()));
        if how == 2 && half { hours = "hh".into(); }
        let (start, end) = match (how == 0 || how == 1 && half, front) { (false, _) => ("", ""), (_, true) => (&f[..f.find(|c| is(c, 'h')).unwrap_or(0)], ""), _ => ("", " AP") };
        (format!("{start}{hours}{between}mm{end}"), format!("{start}{hours}{between}mm{between}ss{end}"))
    }

    pub fn format(&self, t: &Moment, f: &str) -> String {
        let c: Vec<char> = f.chars().collect();
        // with AM or PM anywhere, "h" counts to 12
        let mut quoted = false;
        let half = c.iter().any(|&x| { if x == '\'' { quoted = !quoted } !quoted && (x == 'a' || x == 'A') });
        let (mut out, mut i) = (String::new(), 0);
        while i < c.len() {
            let x = c[i];
            if x == '\'' {
                // '' is a single one, inside of a quote too
                if c.get(i + 1) == Some(&'\'') { out.push('\''); i += 2; continue }
                i += 1;
                while i < c.len() {
                    if c[i] == '\'' { if c.get(i + 1) == Some(&'\'') { out.push('\''); i += 2; continue } break }
                    out.push(c[i]);
                    i += 1;
                }
                i += 1;
                continue;
            }
            let run = c[i..].iter().take_while(|y| **y == x).count();
            let num = |n: u32, wide: usize| self.digits(&format!("{n:0wide$}"));
            let (used, text) = match x {
                'd' | 'M' => {
                    let n = run.min(4);
                    let (v, long, short) = if x == 'd' { (t.day.d, &self.days[t.day.weekday()], &self.days_short[t.day.weekday()]) } else { (t.day.m, &self.months[t.day.m as usize - 1], &self.months_short[t.day.m as usize - 1]) };
                    (n, match n { 4 => long.clone(), 3 => short.clone(), n => num(v, n) })
                }
                'y' if run >= 4 => (4, self.digits(&format!("{:04}", t.day.y))),
                'y' if run >= 2 => (2, num((t.day.y % 100) as u32, 2)),
                'h' | 'H' | 'm' | 's' => {
                    let n = run.min(2);
                    let v = match x { 'h' if half => (t.h + 11) % 12 + 1, 'h' | 'H' => t.h, 'm' => t.min, _ => t.s };
                    (n, num(v, n))
                }
                'z' => {
                    let n = if run >= 3 { 3 } else { 1 };
                    let s = format!("{:03}", t.ms);
                    (n, self.digits(if n == 3 || t.ms == 0 { if n == 3 { &s } else { "0" } } else { s.trim_end_matches('0') }))
                }
                'a' | 'A' => {
                    let w = if t.h < 12 { &self.am } else { &self.pm };
                    let next = c.get(i + 1).copied().filter(|p| p.eq_ignore_ascii_case(&'p'));
                    (1 + usize::from(next.is_some()), match (x, next) { ('A', None | Some('P')) => w.to_uppercase(), ('a', None | Some('p')) => w.to_lowercase(), _ => w.clone() })
                }
                't' => {
                    let n = run.min(4);
                    let o = t.offset.unsigned_abs() / 60;
                    let sign = if t.offset < 0 { '-' } else { '+' };
                    (n, match n { 1 => t.code.clone(), 2 => format!("{sign}{:02}{:02}", o / 60, o % 60), 3 => format!("{sign}{:02}:{:02}", o / 60, o % 60), _ => t.zone.clone() })
                }
                _ => (1, x.to_string()),
            };
            out += &text;
            i += used;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(y: i64, m: u32, d: u32, h: u32, min: u32, s: u32) -> Moment { Moment { day: Day::new(y, m, d), h, min, s, ms: 50, offset: 3600, code: "CET".into(), zone: "Europe/Berlin".into() } }

    #[test]
    fn days_and_back() {
        assert_eq!(Day::new(1970, 1, 1).number(), 0);
        assert_eq!(Day::new(2026, 12, 30).weekday(), 3);
        for n in (-719_162..2_932_896).step_by(37) { assert_eq!(Day::from(n).number(), n); }
        for (a, b) in [("2026-12-31", "2027-01-01"), ("2028-02-28", "2028-02-29"), ("2027-02-28", "2027-03-01")] { assert_eq!(Day::from(Day::read(a).unwrap().number() + 1).iso(), b); }
        assert_eq!([Day::read("2027-02-29"), Day::read("2026-13-01"), Day::read("x")], [None; 3]);
        assert_eq!(Day::new(2026, 12, 31).months(2), Day::new(2027, 2, 28));
        assert_eq!(Day::new(2026, 1, 31).months(-13), Day::new(2024, 12, 31));
    }

    #[test]
    fn weeks_of_the_year() {
        // the ones around a new year are where it goes wrong
        for (d, w) in [("2026-12-30", 53), ("2027-01-01", 53), ("2027-01-03", 53), ("2027-01-04", 1), ("2024-12-30", 1), ("2021-01-03", 53), ("2023-01-01", 52), ("2026-01-01", 1), ("2018-12-31", 1), ("2020-12-31", 53)] {
            assert_eq!(Day::read(d).unwrap().week(), w, "{d}");
        }
    }

    #[test]
    fn formats() {
        let (w, t) = (Words { months_short: "Jan. Feb. März Apr. Mai Juni Juli Aug. Sept. Okt. Nov. Dez.".split(' ').map(String::from).collect(), ..Words::default() }, at(2026, 12, 30, 5, 44, 28));
        for (f, s) in [("d MMM yyyy", "30 Dez. 2026"), ("ddd d", "Wed 30"), ("dddd, dd.MM.yy", "Wednesday, 30.12.26"), ("hh:mm:ss", "05:44:28"), ("h:mm AP", "5:44 AM"), ("h 'o''clock' ap", "5 o'clock am"), ("'yyyy' y", "yyyy y"),
            ("t tt ttt tttt", "CET +0100 +01:00 Europe/Berlin"), ("zzz z", "050 05"), ("MMMMM", "December12"), ("yyyyMMddd", "202612Wed"), ("''", "'"), ("", ""), ("'open", "open"), ("Woche", "Woc5e")] {
            assert_eq!(w.format(&t, f), s, "{f}");
        }
        for (h, s) in [(0, "12 AM"), (11, "11 AM"), (12, "12 PM"), (23, "11 PM")] { assert_eq!(w.format(&at(2026, 1, 1, h, 0, 0), "h AP"), s); }
        assert_eq!(Words { zero: '٠', ..w }.format(&t, "d.M."), "٣٠.١٢.");
    }

    #[test]
    fn clock_of_the_region() {
        let of = |f: &str, how| Words { time_short: f.into(), ..Words::default() }.clock(how);
        let is = |a: (String, String), b: (&str, &str)| assert_eq!((a.0.as_str(), a.1.as_str()), b);
        is(of("HH:mm", 1), ("hh:mm", "hh:mm:ss"));
        is(of("h:mm Ap", 1), ("h:mm AP", "h:mm:ss AP"));
        is(of("h:mm Ap", 2), ("hh:mm", "hh:mm:ss"));
        is(of("H.mm", 0), ("h.mm AP", "h.mm.ss AP"));
        is(of("Ah:mm", 1), ("Ah:mm", "Ah:mm:ss"));
        is(of("AP h:mm", 1), ("AP h:mm", "AP h:mm:ss"));
        is(of("AP h:mm", 2), ("hh:mm", "hh:mm:ss"));
        is(of("strange", 1), ("hh:mm", "hh:mm:ss"));
    }
}
