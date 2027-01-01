// SPDX-License-Identifier: GPL-3.0-or-later
//! What a right click offers. Entries are built here for apps, those of the tray come from the app itself.
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub enum Do { Nothing, Tell(Vec<Value>), Launch { id: String, action: String, urls: Vec<String> }, Pin(String, bool), Settings(&'static str), Pick(String, i64), Part(&'static str, Value), Desk(&'static str, Value), Start(&'static str, Value) }
#[derive(Clone, Debug)]
pub struct Entry { pub text: String, pub icon: String, pub act: Do, pub sub: Vec<Entry>, pub line: bool, pub head: bool, pub on: bool, pub off: bool }

pub fn say(text: impl Into<String>, icon: &str, act: Do) -> Entry { Entry { text: text.into(), icon: icon.into(), act, sub: vec![], line: false, head: false, on: false, off: false } }
pub fn line() -> Entry { Entry { line: true, ..say("", "", Do::Nothing) } }
pub fn head(t: &str) -> Entry { Entry { head: true, ..say(t, "", Do::Nothing) } }
pub fn sub(t: &str, icon: &str, l: Vec<Entry>) -> Entry { Entry { sub: l, ..say(t, icon, Do::Nothing) } }
impl Entry {
    pub fn on(mut self, b: bool) -> Entry { self.on = b; self }
    pub fn off(mut self, b: bool) -> Entry { self.off = b; self }
    pub fn can(&self) -> bool { !self.line && !self.head && !self.off }
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or_default() }

/// window: only this one of its windows, "" for all
pub fn of_app(a: &Value, state: &Value, window: &str, kill: bool) -> Vec<Entry> {
    let none = vec![];
    let list = |k: &str| if window.is_empty() { a[k].as_array().unwrap_or(&none).as_slice() } else { &[] };
    let ws: Vec<&Value> = a["windows"].as_array().unwrap_or(&none).iter().filter(|w| window.is_empty() || w["id"] == window).collect();
    let every = |what: &str, more: &[Value]| Do::Tell(ws.iter().map(|w| Value::Array([json!(what), w["id"].clone()].into_iter().chain(more.iter().cloned()).collect())).collect());
    let is = |k: &str| !ws.is_empty() && ws.iter().all(|w| w[k] == true);
    let may = |k: &str| ws.iter().any(|w| w[k] != false);
    let id = s(a, "id").to_string();
    let open = |action: &str, urls: Vec<String>| Do::Launch { id: id.clone(), action: action.into(), urls };
    let mut o: Vec<Entry> = vec![];
    let split = |o: &mut Vec<Entry>| if o.last().is_some_and(|e| !e.line) { o.push(line()) };
    let (places, recent, actions) = (list("places"), list("recent"), list("actions"));
    if !places.is_empty() { o.push(head("Places")); o.extend(places.iter().map(|p| say(s(p, "name"), s(p, "icon"), open("", vec![s(p, "url").into()])))) }
    if !recent.is_empty() && places.is_empty() {
        o.push(head("Recent files"));
        o.extend(recent.iter().map(|p| say(s(p, "name"), "document-open-recent", open("", vec![s(p, "url").into()]))));
        o.push(say("Forget recent files", "edit-clear-history", Do::Tell(vec![json!(["forget", id])])));
    }
    if !actions.is_empty() { if !o.is_empty() { o.push(head("Actions")) } o.extend(actions.iter().map(|p| say(s(p, "name"), s(p, "icon"), open(s(p, "id"), vec![])))) }
    if ws.iter().any(|w| w["sound"] == true || w["muted"] == true || w["volume"].is_number()) { o.push(say("Mute", "audio-volume-muted", every("mute", &[json!(!is("muted"))])).on(is("muted"))) }
    split(&mut o);
    if window.is_empty() && a["new"] != false && !s(a, "launcher").is_empty() { o.push(say(if ws.is_empty() { "Open" } else { "Open new window" }, if ws.is_empty() { s(a, "icon") } else { "window-new" }, open("", vec![]))) }
    if !ws.is_empty() {
        let desks = state["desktops"].as_array().unwrap_or(&none);
        if desks.len() > 1 {
            let there = |w: &Value, d: &Value| w["allDesktops"] != true && w["desktops"].as_array().is_some_and(|l| l.contains(d));
            let mut l = vec![say("All desktops", "", if is("allDesktops") { every("desktop", &[state["desktop"].clone()]) } else { every("desktop", &[json!("all")]) }).on(is("allDesktops")), line()];
            l.extend(desks.iter().map(|d| say(s(d, "name"), "", every("desktop", &[d["id"].clone()])).on(ws.iter().all(|w| there(w, &d["id"])))));
            l.extend([line(), say("New desktop", "list-add", every("desktop", &[json!("new")]))]);
            o.push(sub("Move to desktop", "virtual-desktops", l).off(!may("canDesktop")));
        }
        let screens = state["screens"].as_array().unwrap_or(&none);
        if screens.len() > 1 { o.push(sub("Move to monitor", "video-display", screens.iter().map(|m| say(s(m, "name"), "", every("screen", &[m["name"].clone()])).on(ws.iter().all(|w| w["screen"] == m["name"]))).collect())) }
        let mut l = vec![];
        if ws.len() == 1 { l.extend([say("Move", "transform-move", every("move", &[])).off(!may("canMove")), say("Resize", "transform-scale", every("resize", &[])).off(!may("canResize"))]) }
        l.extend([say("Keep above others", "window-keep-above", every("above", &[])).on(is("above")), say("Keep below others", "window-keep-below", every("below", &[])).on(is("below")), say("Full screen", "view-fullscreen", every("fullscreen", &[])).on(is("fullscreen")).off(!may("canFullscreen")),
            say("Without a frame", "edit-none-border", every("border", &[])).on(ws.iter().all(|w| w["border"] == false)).off(!may("canBorder")), say("Hide in recordings", "view-private", every("capture", &[])).on(is("hidden"))]);
        o.push(sub("More", "view-more-symbolic", l));
        let small = is("minimized");
        o.push(say(if small { "Show" } else { "Minimize" }, if small { "window-restore" } else { "window-minimize" }, every(if small { "activate" } else { "minimize" }, &[])).off(!small && !may("canMinimize")));
        o.push(say(if is("maximized") { "Restore" } else { "Maximize" }, if is("maximized") { "window-restore" } else { "window-maximize" }, every("maximize", &[])).off(!may("canMaximize")));
    }
    split(&mut o);
    if window.is_empty() && !s(a, "launcher").is_empty() { let p = a["pinned"] == true; o.push(say(if p { "Unpin from taskbar" } else { "Pin to taskbar" }, if p { "window-unpin" } else { "window-pin" }, Do::Pin(id.clone(), !p))) }
    o.push(say("Taskbar settings", "configure", Do::Settings("kcm_floppaos_taskbar")));
    if !ws.is_empty() {
        split(&mut o);
        o.push(say(if ws.len() > 1 { format!("Close all {} windows", ws.len()) } else { "Close".into() }, "window-close", every("close", &[])).off(!may("canClose")));
        if kill { o.push(say("Kill", "process-stop", every("kill", &[]))) }
    }
    o
}

/// The entries that an app in the tray gave
pub fn of_tray(l: &Value, key: &str) -> Vec<Entry> {
    l.as_array().into_iter().flatten().map(|e| {
        if e["line"] == true { return line() }
        let icon = [s(&e["icon"], "file"), s(&e["icon"], "name")].into_iter().find(|i| !i.is_empty()).unwrap_or_default().to_string();
        let below = of_tray(&e["below"], key);
        // Qt's way to mark the letter for the keyboard
        let text = s(e, "text").replace("&&", "\u{1}").replace('&', "").replace('\u{1}', "&");
        Entry { on: e["on"] == true, off: e["can"] == false, sub: below, ..say(text, &icon, Do::Pick(key.into(), e["id"].as_i64().unwrap_or(0))) }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn from_the_tray() {
        let l = of_tray(&json!([{"id": 2, "text": "&Open && see", "can": true, "icon": {"name": "x", "file": ""}}, {"line": true}, {"id": 5, "text": "More", "can": false, "below": [{"id": 6, "text": "Deep"}]}]), "k");
        assert_eq!((l[0].text.as_str(), &l[0].act, l[0].can(), l[1].line, l[2].can(), l[2].sub[0].text.as_str()), ("Open & see", &Do::Pick("k".into(), 2), true, true, false, "Deep"));
    }
    #[test]
    fn an_app() {
        let st = json!({"desktops": [{"id": "1", "name": "One"}, {"id": "2", "name": "Two"}], "desktop": "1", "screens": []});
        let a = json!({"id": "a.desktop", "launcher": "applications:a.desktop", "pinned": true, "windows": [{"id": "w1", "desktops": ["1"], "minimized": true}, {"id": "w2", "desktops": ["1"], "canClose": false}], "actions": [{"id": "x", "name": "Private"}]});
        let t = |l: &[Entry]| l.iter().map(|e| if e.line { "-".into() } else { e.text.clone() }).collect::<Vec<_>>();
        let l = of_app(&a, &st, "", true);
        assert_eq!(t(&l), ["Private", "-", "Open new window", "Move to desktop", "More", "Minimize", "Maximize", "-", "Unpin from taskbar", "Taskbar settings", "-", "Close all 2 windows", "Kill"]);
        assert_eq!(l[11].act, Do::Tell(vec![json!(["close", "w1"]), json!(["close", "w2"])]));
        assert!(l[3].sub[2].on && !l[3].sub[3].on);
        assert_eq!(t(&of_app(&a, &st, "w2", false)).last().unwrap(), "Close");
        assert!(of_app(&a, &st, "w2", false).last().unwrap().off);
        assert_eq!(t(&of_app(&json!({"id": "b", "launcher": "x"}), &st, "", false)), ["Open", "-", "Pin to taskbar", "Taskbar settings"]);
    }
}
