// SPDX-License-Identifier: GPL-3.0-or-later
//! How the built-in drives are doing, as they say themselves (SMART), asked from udisks, which runs anyway. No password.
//!
//!   drive-health          JSON for the page About this PC: [[name, "good" | "bad" | "unknown", what]]
//!   drive-health --warn   at login and once a day (floppaos-drive-health.timer): a message, only when a drive says it is failing
use std::collections::BTreeMap;
use std::process::{Command, Stdio};

const U: &str = "org.freedesktop.UDisks2";

/// Just enough JSON for busctl's answers
#[derive(Clone, Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Text(String),
    List(Vec<Json>),
    Map(BTreeMap<String, Json>),
}

impl Json {
    fn get(&self, key: &str) -> &Json {
        match self { Json::Map(m) => m.get(key).unwrap_or(&Json::Null), _ => &Json::Null }
    }
    fn num(&self) -> f64 { if let Json::Num(n) = self { *n } else { 0.0 } }
    fn text(&self) -> &str { if let Json::Text(t) = self { t } else { "" } }
    fn yes(&self) -> bool {
        match self { Json::Bool(b) => *b, Json::Num(n) => *n != 0.0, Json::List(l) => !l.is_empty(), Json::Text(t) => !t.is_empty(), _ => false }
    }
}

struct Reader<'a> { s: &'a [u8], at: usize }

impl Reader<'_> {
    fn next(&mut self) -> Option<u8> {
        while self.s.get(self.at)?.is_ascii_whitespace() { self.at += 1 }
        self.s.get(self.at).copied()
    }
    fn eat(&mut self, c: u8) -> Option<()> { (self.next()? == c).then(|| self.at += 1) }
    fn word(&mut self, w: &str, v: Json) -> Option<Json> { self.s[self.at..].starts_with(w.as_bytes()).then(|| { self.at += w.len(); v }) }
    fn text(&mut self) -> Option<String> {
        self.eat(b'"')?;
        let mut out = vec![];
        loop {
            let c = *self.s.get(self.at)?;
            self.at += 1;
            match c {
                b'"' => return Some(String::from_utf8_lossy(&out).into_owned()),
                b'\\' => {
                    let e = *self.s.get(self.at)?;
                    self.at += 1;
                    match e {
                        b'n' | b't' | b'r' | b'b' | b'f' => out.push(b' '),
                        b'u' => {
                            let n = u32::from_str_radix(std::str::from_utf8(self.s.get(self.at..self.at + 4)?).ok()?, 16).ok()?;
                            self.at += 4;
                            out.extend(char::from_u32(n).unwrap_or('?').to_string().bytes());
                        }
                        other => out.push(other),
                    }
                }
                c => out.push(c),
            }
        }
    }
    fn value(&mut self) -> Option<Json> {
        match self.next()? {
            b'"' => self.text().map(Json::Text),
            b't' => self.word("true", Json::Bool(true)),
            b'f' => self.word("false", Json::Bool(false)),
            b'n' => self.word("null", Json::Null),
            b'[' => {
                self.at += 1;
                let mut l = vec![];
                while self.next()? != b']' {
                    if !l.is_empty() { self.eat(b',')? }
                    l.push(self.value()?);
                }
                self.at += 1;
                Some(Json::List(l))
            }
            b'{' => {
                self.at += 1;
                let mut m = BTreeMap::new();
                while self.next()? != b'}' {
                    if !m.is_empty() { self.eat(b',')? }
                    self.next()?;
                    let k = self.text()?;
                    self.eat(b':')?;
                    m.insert(k, self.value()?);
                }
                self.at += 1;
                Some(Json::Map(m))
            }
            _ => {
                let from = self.at;
                while self.s.get(self.at).is_some_and(|c| b"+-.eE0123456789".contains(c)) { self.at += 1 }
                std::str::from_utf8(&self.s[from..self.at]).ok()?.parse().ok().map(Json::Num)
            }
        }
    }
}

fn ask(call: &[&str]) -> Option<Json> {
    let busctl = std::env::var("FLOPPAOS_BUSCTL").unwrap_or_else(|_| "busctl".into());
    let out = Command::new(busctl).args(["--json=short", "--timeout=8", "call", U]).args(call).stderr(Stdio::null()).output().ok()?;
    if !out.status.success() { return None }
    match (Reader { s: &out.stdout, at: 0 }).value()?.get("data") { Json::List(l) => l.first().cloned(), _ => None }
}

/// 3200 -> "3 200"
fn grouped(n: u64) -> String { if n < 1000 { n.to_string() } else { format!("{} {:03}", grouped(n / 1000), n % 1000) } }

/// (name, state, what it says)
fn drives() -> Vec<(String, &'static str, String)> {
    let Some(Json::Map(all)) = ask(&["/org/freedesktop/UDisks2", "org.freedesktop.DBus.ObjectManager", "GetManagedObjects"]) else { return vec![] };
    let mut out = vec![];
    for (path, parts) in &all {
        let get = |part: &str, key: &str| parts.get(&format!("{U}.{part}")).get(key).get("data").clone();
        if get("Drive", "Removable").yes() || ["usb", "sdio"].contains(&get("Drive", "ConnectionBus").text()) || !get("Drive", "Size").yes() { continue }
        let mut name = get("Drive", "Model").text().split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() { name = "Drive".into() }
        let (mut state, mut said, mut hours) = ("unknown", vec![], 0);
        if get("NVMe.Controller", "SmartUpdated").yes() {
            // when the drive only gets hot, it is not a broken one
            let bad = matches!(get("NVMe.Controller", "SmartCriticalWarning"), Json::List(l) if l.iter().any(|w| w.text() != "temperature"));
            state = if bad { "bad" } else { "good" };
            let warm = get("NVMe.Controller", "SmartTemperature").num();
            if warm != 0.0 { said.push(format!("{:.0} °C", warm - 273.0)) }
            hours = get("NVMe.Controller", "SmartPowerOnHours").num() as u64;
            if let Some(more) = ask(&[path, &format!("{U}.NVMe.Controller"), "SmartGetAttributes", "a{sv}", "0"])
                && let Json::Num(used) = more.get("percent_used").get("data") { said.push(format!("{used} % of its life used")) }
        } else if ["SmartSupported", "SmartEnabled", "SmartUpdated"].iter().all(|k| get("Drive.Ata", k).yes()) {
            state = if get("Drive.Ata", "SmartFailing").yes() { "bad" } else { "good" };
            let warm = get("Drive.Ata", "SmartTemperature").num();
            if warm != 0.0 { said.push(format!("{:.0} °C", warm - 273.0)) }
            hours = get("Drive.Ata", "SmartPowerOnSeconds").num() as u64 / 3600;
        }
        if hours > 0 { said.push(format!("{} hours on", grouped(hours))) }
        out.push((name, state, said.join(", ")));
    }
    out
}

fn quoted(s: &str) -> String {
    format!("\"{}\"", s.chars().filter(|c| !c.is_control()).map(|c| if c == '"' || c == '\\' { format!("\\{c}") } else { c.to_string() }).collect::<String>())
}

fn main() {
    let found = drives();
    if std::env::args().nth(1).as_deref() != Some("--warn") {
        let list: Vec<_> = found.iter().map(|(n, s, w)| format!("[{}, \"{s}\", {}]", quoted(n), quoted(w))).collect();
        println!("{{\"drives\": [{}]}}", list.join(", "));
        return;
    }
    let bad: Vec<_> = found.into_iter().filter(|d| d.1 == "bad").map(|d| d.0).collect();
    if !bad.is_empty() {
        let text = format!("{} says that it will break soon. Copy your important files to another drive now.", bad.join(", "));
        let _ = Command::new("notify-send").args(["-a", "FloppaOS", "-u", "critical", "-i", "drive-harddisk", "A drive is failing", &text]).status();
    }
}
