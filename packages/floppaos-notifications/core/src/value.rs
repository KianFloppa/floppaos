// SPDX-License-Identifier: GPL-3.0-or-later
//! Any value of D-Bus, without its exact kind of number. Long lists of bytes (pictures) are left out.

use dbus::arg::{ArgType, Iter};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Default)]
pub enum V {
    #[default]
    Nothing,
    Yes(bool),
    Num(i64),
    Real(f64),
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
            ArgType::Int64 => V::Num(i.get().unwrap_or(0)),
            ArgType::UInt64 => V::Num(i64::try_from(i.get::<u64>().unwrap_or(0)).unwrap_or(i64::MAX)),
            ArgType::Double => V::Real(i.get().unwrap_or(0.0)),
            t @ (ArgType::Array | ArgType::Struct) => {
                let Some(mut inside) = i.recurse(t) else { return V::Nothing };
                match inside.arg_type() {
                    ArgType::DictEntry => return V::Map(entries(inside).collect()),
                    ArgType::Byte if t == ArgType::Array => return V::Nothing,
                    _ => {}
                }
                let mut all = vec![];
                while inside.arg_type() != ArgType::Invalid && all.len() < 1000 {
                    all.push(V::read(&mut inside));
                    inside.next();
                }
                V::List(all)
            }
            _ => V::Nothing,
        }
    }
    pub fn text(&self) -> &str { if let V::Text(t) = self { t } else { "" } }
    pub fn number(&self) -> Option<i64> { match self { V::Num(n) => Some(*n), V::Real(n) => Some(*n as i64), V::Yes(y) => Some((*y).into()), V::Text(t) => t.parse().ok(), _ => None } }
    /// some send 1 or "true" for yes
    pub fn yes(&self) -> bool { match self { V::Yes(y) => *y, V::Num(n) => *n != 0, V::Text(t) => t == "true" || t == "1", _ => false } }
    pub fn list(&self) -> &[V] { if let V::List(l) = self { l } else { &[] } }
    pub fn at(&self, key: &str) -> &V { if let V::Map(m) = self { m.get(key).unwrap_or(&NOTHING) } else { &NOTHING } }
    pub fn has(&self, key: &str) -> bool { *self.at(key) != V::Nothing }
}

/// The pairs of a dictionary whose keys are words
fn entries(mut i: Iter) -> impl Iterator<Item = (String, V)> {
    std::iter::from_fn(move || {
        let mut e = i.recurse(ArgType::DictEntry)?;
        let k = V::read(&mut e).text().to_string();
        e.next();
        let v = V::read(&mut e);
        i.next();
        Some((k, v))
    })
}
