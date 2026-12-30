// SPDX-License-Identifier: GPL-3.0-or-later
//! Cities in the user's language ("Prag", "Mailand"). ICU knows them; Qt uses it, so it is in memory anyway. Its functions carry its
//! version in their names, so they are looked up when they are needed: a new ICU breaks nothing. Without it: the city from the name.

use std::ffi::{CString, c_char, c_void};

type Open = unsafe extern "C" fn(i32, i32, *const c_char, *const u16, i32, *const u16, i32, *mut i32) -> *mut c_void;
type Format = unsafe extern "C" fn(*const c_void, f64, *mut u16, i32, *mut c_void, *mut i32) -> i32;
type Close = unsafe extern "C" fn(*mut c_void);

pub struct Cities { icu: Option<(Open, Format, Close)>, language: CString }

impl Cities {
    /// "de_DE"
    pub fn new(language: &str) -> Cities {
        let find = || unsafe {
            let lib = libc::dlopen(c"libicui18n.so".as_ptr(), libc::RTLD_LAZY);
            let from = if lib.is_null() { libc::RTLD_DEFAULT } else { lib };
            (60..120).rev().find_map(|n| {
                let get = |name: &str| { let c = CString::new(format!("{name}_{n}")).ok()?; let p = libc::dlsym(from, c.as_ptr()); (!p.is_null()).then_some(p) };
                Some((std::mem::transmute::<*mut c_void, Open>(get("udat_open")?), std::mem::transmute::<*mut c_void, Format>(get("udat_format")?), std::mem::transmute::<*mut c_void, Close>(get("udat_close")?)))
            })
        };
        Cities { icu: find(), language: CString::new(language).unwrap_or_default() }
    }

    pub fn name(&self, zone: &str) -> String {
        let plain = || zone.rsplit('/').next().unwrap_or(zone).replace('_', " ");
        if !zone.contains('/') || zone.starts_with("Etc/") { return plain() }
        self.words(zone, "VVV", 0).unwrap_or_else(plain)
    }
    /// "Central European Summer Time"
    pub fn long(&self, zone: &str, ms: i64) -> String { self.words(zone, "zzzz", ms).unwrap_or(zone.into()) }

    fn words(&self, zone: &str, how: &str, ms: i64) -> Option<String> {
        let (open, format, close) = self.icu?;
        let (id, how): (Vec<u16>, Vec<u16>) = (zone.encode_utf16().collect(), how.encode_utf16().collect());
        let (mut to, mut e) = ([0u16; 120], 0i32);
        unsafe {
            // -2: by the pattern
            let f = open(-2, -2, self.language.as_ptr(), id.as_ptr(), id.len() as i32, how.as_ptr(), how.len() as i32, &mut e);
            if f.is_null() || e > 0 { return None }
            let n = format(f, ms as f64, to.as_mut_ptr(), to.len() as i32, std::ptr::null_mut(), &mut e);
            close(f);
            if e > 0 || n <= 0 || n as usize > to.len() { return None }
            Some(String::from_utf16_lossy(&to[..n as usize]))
        }
    }
}

/// The language of this program's surroundings, for the settings page
pub fn language() -> String {
    let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let l = get("LANGUAGE").and_then(|l| l.split(':').next().map(String::from)).or_else(|| get("LC_ALL")).or_else(|| get("LC_MESSAGES")).or_else(|| get("LANG")).unwrap_or("en".into());
    l.split(['.', '@']).next().unwrap_or("en").to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn city() {
        let c = super::Cities { icu: None, language: c"de".into() };
        assert_eq!([c.name("America/New_York"), c.name("UTC"), c.name("America/Argentina/Buenos_Aires")], ["New York", "UTC", "Buenos Aires"]);
        let c = super::Cities::new("de_DE");
        if c.icu.is_some() { assert_eq!([c.name("Europe/Prague"), c.name("Europe/Berlin")], ["Prag", "Berlin"]); }
    }
}
