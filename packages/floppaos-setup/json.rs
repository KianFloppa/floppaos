// The little JSON our programs write. SPDX-License-Identifier: GPL-3.0-or-later

/// A text in quotes, as JSON wants it
pub fn quoted(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if c < ' ' => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// A list of things that are JSON already
#[allow(dead_code)]     // not every program has lists
pub fn list<I: IntoIterator<Item = String>>(all: I) -> String {
    format!("[{}]", all.into_iter().collect::<Vec<_>>().join(", "))
}
