// SPDX-License-Identifier: GPL-3.0-or-later
//! Any value of D-Bus, without its exact kind of number. As in the Bluetooth panel, and pictures stay one block of bytes.

use dbus::arg::{ArgType, Iter};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum V {
    Nothing,
    Yes(bool),
    Num(i64),
    Text(String),
    Bytes(Vec<u8>),
    List(Vec<V>),
    Map(HashMap<String, V>),
}

static NOTHING: V = V::Nothing;

impl V {
    pub fn read(i: &mut Iter) -> V { V::deep(i, 0) }

    fn deep(i: &mut Iter, depth: u8) -> V {
        // menus can be as deep as they like, our stack cannot
        if depth > 60 {
            return V::Nothing;
        }
        match i.arg_type() {
            ArgType::Variant => i.recurse(ArgType::Variant).map_or(V::Nothing, |mut i| V::deep(&mut i, depth + 1)),
            ArgType::Boolean => V::Yes(i.get().unwrap_or(false)),
            ArgType::String => V::Text(i.get().unwrap_or_default()),
            ArgType::ObjectPath => V::Text(i.get::<dbus::Path>().map(|p| p.to_string()).unwrap_or_default()),
            ArgType::Byte => V::Num(i.get::<u8>().unwrap_or(0).into()),
            ArgType::Int16 => V::Num(i.get::<i16>().unwrap_or(0).into()),
            ArgType::UInt16 => V::Num(i.get::<u16>().unwrap_or(0).into()),
            ArgType::Int32 => V::Num(i.get::<i32>().unwrap_or(0).into()),
            ArgType::UInt32 => V::Num(i.get::<u32>().unwrap_or(0).into()),
            ArgType::Int64 => V::Num(i.get().unwrap_or(0)),
            ArgType::UInt64 => V::Num(i.get::<u64>().unwrap_or(0) as i64),
            t @ (ArgType::Array | ArgType::Struct) => {
                if let Some(b) = i.get::<&[u8]>() {
                    return V::Bytes(b.to_vec());
                }
                let Some(mut inside) = i.recurse(t) else { return V::Nothing };
                if inside.arg_type() == ArgType::DictEntry {
                    let mut all = HashMap::new();
                    while let Some(mut e) = inside.recurse(ArgType::DictEntry) {
                        let k = V::deep(&mut e, depth + 1).text().to_string();
                        e.next();
                        all.insert(k, V::deep(&mut e, depth + 1));
                        inside.next();
                    }
                    return V::Map(all);
                }
                let mut all = vec![];
                while inside.arg_type() != ArgType::Invalid {
                    all.push(V::deep(&mut inside, depth + 1));
                    inside.next();
                }
                V::List(all)
            }
            _ => V::Nothing,
        }
    }

    pub fn text(&self) -> &str { if let V::Text(t) = self { t } else { "" } }
    pub fn num(&self) -> i64 { if let V::Num(n) = self { *n } else { 0 } }
    pub fn yes(&self) -> bool { *self == V::Yes(true) }
    pub fn list(&self) -> &[V] { if let V::List(l) = self { l } else { &[] } }
    pub fn bytes(&self) -> &[u8] { if let V::Bytes(b) = self { b } else { &[] } }
    pub fn at(&self, key: &str) -> &V { if let V::Map(m) = self { m.get(key).unwrap_or(&NOTHING) } else { &NOTHING } }
    pub fn nth(&self, n: usize) -> &V { self.list().get(n).unwrap_or(&NOTHING) }
}

/// All arguments of a message
pub fn all(m: &dbus::Message) -> V {
    let (mut i, mut l) = (m.iter_init(), vec![]);
    while i.arg_type() != ArgType::Invalid {
        l.push(V::read(&mut i));
        i.next();
    }
    V::List(l)
}
