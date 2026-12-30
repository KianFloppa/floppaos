// SPDX-License-Identifier: GPL-3.0-or-later
//! The menu of an app (com.canonical.dbusmenu): from what D-Bus says to what the taskbar draws.

use crate::item::Icon;
use crate::picture::Shelf;
use crate::text::{label, line};
use crate::value::V;
use serde_json::{Value, json};

/// "Control+Shift+Q", from [["Control", "Shift", "q"]]
fn keys(v: &V) -> String {
    let l: Vec<String> = v.nth(0).list().iter().map(|k| match k.text() { "Control" => "Ctrl".into(), "Super" => "Meta".into(), k => { let k = line(k); if k.chars().count() == 1 { k.to_uppercase() } else { k } } }).collect();
    l.join("+")
}

/// The entries below one entry, "node" being (number, properties, entries)
pub fn entries(node: &V, folder: &str, shelf: &mut Shelf, kept: &mut Vec<Icon>) -> Vec<Value> {
    let mut l: Vec<Value> = vec![];
    for e in node.nth(2).list() {
        let (id, p) = (e.nth(0).num(), e.nth(1));
        let not = |k: &str| *p.at(k) == V::Yes(false);
        if not("visible") {
            continue;
        }
        if p.at("type").text() == "separator" {
            // never first and never two of them
            if l.last().is_some_and(|e| e["line"].is_null()) {
                l.push(json!({"id": id, "line": true}));
            }
            continue;
        }
        let below = p.at("children-display").text() == "submenu" || !e.nth(2).list().is_empty();
        let icon = Icon::new(shelf, p.at("icon-name").text(), folder, &V::Nothing);
        let icon = if icon.some() { icon } else { Icon::png(shelf, "", p.at("icon-data").bytes()) };
        let mut o = json!({"id": id, "text": label(p.at("label").text()), "can": !not("enabled"), "icon": icon.json()});
        let mark = p.at("toggle-type").text();
        if mark == "checkmark" || mark == "radio" {
            o["mark"] = json!(mark);
            o["on"] = json!(p.at("toggle-state").num() == 1);
        }
        let k = keys(p.at("shortcut"));
        if !k.is_empty() {
            o["keys"] = json!(k);
        }
        if below {
            o["below"] = json!(entries(e, folder, shelf, kept));
        }
        kept.push(icon);
        l.push(o);
    }
    if l.last().is_some_and(|e| !e["line"].is_null()) {
        l.pop();
    }
    l
}
