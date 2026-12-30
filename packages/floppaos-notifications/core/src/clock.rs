// SPDX-License-Identifier: GPL-3.0-or-later
//! Times: milliseconds since 1970, and how KDE writes one into its files (local time: "2026,12,30,18,0,0").

use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) }

pub fn from_kde(t: &str) -> Option<i64> {
    let p: Vec<&str> = t.split(',').map(str::trim).collect();
    if p.len() < 6 {
        return None;
    }
    let n = |i: usize| p[i].parse::<i32>().ok();
    let s: f64 = p[5].parse().ok().filter(|s| (0.0..61.0).contains(s))?;
    // SAFETY: a plain struct of numbers
    let mut m: libc::tm = unsafe { std::mem::zeroed() };
    (m.tm_year, m.tm_mon, m.tm_mday, m.tm_hour, m.tm_min, m.tm_sec, m.tm_isdst) = (n(0)?.checked_sub(1900)?, n(1)?.checked_sub(1)?, n(2)?, n(3)?, n(4)?, s as i32, -1);
    let utc = p.get(6).is_some_and(|z| *z == "UTC");
    // SAFETY: "m" is ours
    let t = unsafe { if utc { libc::timegm(&mut m) } else { libc::mktime(&mut m) } };
    (t != -1).then_some(t * 1000 + ((s - s.floor()) * 1000.0).round() as i64)
}

pub fn to_kde(ms: i64) -> String {
    let t: libc::time_t = ms.div_euclid(1000);
    // SAFETY: both are ours
    let m = unsafe {
        let mut m: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut m);
        m
    };
    format!("{},{},{},{},{},{}", m.tm_year + 1900, m.tm_mon + 1, m.tm_mday, m.tm_hour, m.tm_min, m.tm_sec)
}

#[cfg(test)]
mod tests {
    #[test]
    fn there_and_back() {
        let t = super::now() / 1000 * 1000;
        assert_eq!(super::from_kde(&super::to_kde(t)), Some(t));
        assert_eq!(super::from_kde("2026,12,30,7,14,51.5,UTC"), Some(1_798_614_891_500));
        assert_eq!(super::from_kde("2026,12,30"), None);
        assert_eq!(super::from_kde("a,b,c,d,e,f"), None);
    }
}
