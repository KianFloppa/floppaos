// SPDX-License-Identifier: GPL-3.0-or-later
//! Any value of D-Bus, without its exact kind of number.

use dbus::arg::{ArgType, Iter};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum V {
    Nothing,
    Yes(bool),
    Num(f64),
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
            ArgType::Int64 => V::Num(i.get::<i64>().unwrap_or(0) as f64),
            ArgType::UInt64 => V::Num(i.get::<u64>().unwrap_or(0) as f64),
            ArgType::Double => V::Num(i.get::<f64>().filter(|n| n.is_finite()).unwrap_or(0.0)),
            t @ (ArgType::Array | ArgType::Struct) => {
                let Some(mut inside) = i.recurse(t) else { return V::Nothing };
                if inside.arg_type() == ArgType::DictEntry {
                    let mut all = HashMap::new();
                    while let Some(mut e) = inside.recurse(ArgType::DictEntry) {
                        let k = V::read(&mut e).text().to_string();
                        e.next();
                        all.insert(k, V::read(&mut e));
                        inside.next();
                    }
                    return V::Map(all);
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
    /// Everything a message says, one after the other
    pub fn all(m: &dbus::Message) -> Vec<V> {
        let (mut i, mut l) = (m.iter_init(), vec![]);
        while i.arg_type() != ArgType::Invalid {
            l.push(V::read(&mut i));
            i.next();
        }
        l
    }
    pub fn text(&self) -> &str { if let V::Text(t) = self { t } else { "" } }
    pub fn num(&self) -> f64 { if let V::Num(n) = self { *n } else { 0.0 } }
    pub fn int(&self) -> i64 { self.num().round() as i64 }
    pub fn yes(&self) -> bool { *self == V::Yes(true) }
    pub fn list(&self) -> &[V] { if let V::List(l) = self { l } else { &[] } }
    pub fn nth(&self, n: usize) -> &V { self.list().get(n).unwrap_or(&NOTHING) }
    pub fn at(&self, key: &str) -> &V { if let V::Map(m) = self { m.get(key).unwrap_or(&NOTHING) } else { &NOTHING } }
    pub fn words(&self) -> Vec<String> { self.list().iter().map(|w| w.text().to_string()).collect() }
}

/// A name or a sentence from outside, on one line and not too long. The marks that turn the direction of writing go: with them one name could look like another
pub fn clean(t: &str) -> String {
    let t: String = t.chars().map(|c| if c.is_whitespace() || c.is_control() { ' ' } else { c })
        .filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')).take(120).collect();
    t.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}
