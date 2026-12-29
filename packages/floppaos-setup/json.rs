// The little JSON our programs write. SPDX-License-Identifier: GPL-3.0-or-later

/// A text in quotes, as JSON wants it
#[allow(dead_code)]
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

/// JSON that was read. Numbers are all f64
#[allow(dead_code)]
#[derive(Debug, PartialEq)]
pub enum Json { Nothing, Is(bool), Number(f64), Text(String), List(Vec<Json>), Map(Vec<(String, Json)>) }
#[allow(dead_code)]
impl Json {
    pub fn read(t: &str) -> Option<Json> { let (b, mut i) = (t.as_bytes(), 0); let v = value(t, b, &mut i, 0)?; space(b, &mut i); (i == b.len()).then_some(v) }
    pub fn get(&self, k: &str) -> &Json { match self { Json::Map(m) => m.iter().find(|x| x.0 == k).map_or(&Json::Nothing, |x| &x.1), _ => &Json::Nothing } }
    pub fn list(&self) -> &[Json] { if let Json::List(l) = self { l } else { &[] } }
    pub fn text(&self) -> Option<&str> { if let Json::Text(s) = self { Some(s) } else { None } }
    pub fn write(&self) -> String {
        match self {
            Json::Nothing => "null".into(), Json::Is(b) => b.to_string(), Json::Number(n) => n.to_string(), Json::Text(s) => quoted(s), Json::List(l) => list(l.iter().map(Json::write)),
            Json::Map(m) => format!("{{{}}}", m.iter().map(|(k, v)| format!("{}: {}", quoted(k), v.write())).collect::<Vec<_>>().join(", ")),
        }
    }
    pub fn number(&self) -> Option<f64> { if let Json::Number(n) = self { Some(*n) } else { None } }
}
#[allow(dead_code)]
fn space(b: &[u8], i: &mut usize) { while b.get(*i).is_some_and(u8::is_ascii_whitespace) { *i += 1 } }
#[allow(dead_code)]
fn value(t: &str, b: &[u8], i: &mut usize, deep: u8) -> Option<Json> {
    if deep > 64 { return None }
    space(b, i);
    let word = |w: &str, v: Json, i: &mut usize| t.get(*i..)?.starts_with(w).then(|| { *i += w.len(); v });
    let next = |i: &mut usize| { space(b, i); let c = b.get(*i).copied(); *i += 1; c };
    match b.get(*i)? {
        b'n' => word("null", Json::Nothing, i), b't' => word("true", Json::Is(true), i), b'f' => word("false", Json::Is(false), i),
        b'"' => {
            let mut s = String::new();
            *i += 1;
            loop {
                let c = t.get(*i..)?.chars().next()?;
                *i += c.len_utf8();
                match c {
                    '"' => return Some(Json::Text(s)),
                    '\\' => { let e = *b.get(*i)?; *i += 1; s.push(match e { b'n' => '\n', b't' => '\t', b'r' => '\r', b'b' => '\u{8}', b'f' => '\u{c}', b'u' => { let h = u32::from_str_radix(t.get(*i..*i + 4)?, 16).ok()?; *i += 4; char::from_u32(h).unwrap_or('\u{fffd}') } e => e as char }) }
                    c => s.push(c),
                }
            }
        }
        b'[' => { *i += 1; let mut l = vec![]; space(b, i); if b.get(*i) == Some(&b']') { *i += 1; return Some(Json::List(l)) } loop { l.push(value(t, b, i, deep + 1)?); match next(i)? { b',' => {} b']' => return Some(Json::List(l)), _ => return None } } }
        b'{' => { *i += 1; let mut m = vec![]; space(b, i); if b.get(*i) == Some(&b'}') { *i += 1; return Some(Json::Map(m)) } loop { space(b, i); let Json::Text(k) = value(t, b, i, deep + 1)? else { return None }; if next(i)? != b':' { return None } m.push((k, value(t, b, i, deep + 1)?)); match next(i)? { b',' => {} b'}' => return Some(Json::Map(m)), _ => return None } } }
        _ => { let n = t[*i..].bytes().take_while(|c| b"+-.eE0123456789".contains(c)).count(); let v = t[*i..*i + n].parse().ok()?; *i += n; Some(Json::Number(v)) }
    }
}
