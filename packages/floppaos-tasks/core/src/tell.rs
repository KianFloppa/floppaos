// SPDX-License-Identifier: GPL-3.0-or-later
//! What the taskbar is told: first everything, then only what is different from what it knows. A line is read and taken apart where Plasma draws, so
//! a short one is worth something.

use crate::apps::Who;
use crate::windows::Window;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::rc::Rc;

/// What a window is shown with that does not come from KWin as it is
#[derive(PartialEq, Clone, Default)]
pub struct Around { pub active: bool, pub attention: bool, pub screen: String, pub sound: bool, pub muted: bool, pub volume: Option<u32>, pub icon: Option<String> }

/// A window in words. Made anew only when something about it has changed
pub struct Words { of: Window, with: Around, pub words: Rc<Value> }

impl Words {
    pub fn new(w: &Window, with: Around) -> Words {
        use crate::windows::*;
        let on = |f: u32| w.flags & f != 0;
        let mut j = json!({
            "id": w.uuid, "title": w.title, "pid": w.pid, "active": with.active, "minimized": on(MINIMIZED), "maximized": on(MAXIMIZED), "fullscreen": on(FULLSCREEN), "above": on(ABOVE), "below": on(BELOW),
            "attention": with.attention, "border": !on(NO_BORDER), "hidden": on(HIDDEN), "desktops": w.desktops, "allDesktops": on(EVERYWHERE) || w.desktops.is_empty(), "screen": with.screen, "ready": w.painted, "sound": with.sound, "muted": with.muted,
            "canClose": on(CAN_CLOSE), "canMinimize": on(CAN_MINIMIZE), "canMaximize": on(CAN_MAXIMIZE), "canFullscreen": on(CAN_FULLSCREEN), "canMove": on(CAN_MOVE), "canResize": on(CAN_RESIZE), "canDesktop": on(CAN_DESKTOP), "canBorder": on(CAN_BORDER),
        });
        if let Some(v) = with.volume { j["volume"] = v.into() }
        if let Some(i) = &with.icon { j["icon"] = i.as_str().into() }
        Words { of: w.clone(), with, words: Rc::new(j) }
    }
    pub fn fits(&self, w: &Window, with: &Around) -> bool { self.of == *w && self.with == *with }
    pub fn id(&self) -> &str { &self.of.uuid }
}

pub struct App {
    pub key: String,
    pub who: Rc<Who>,
    pub name: String,
    pub icon: String,
    pub pinned: bool,
    pub urgent: bool,
    pub starting: bool,
    pub count: Option<i64>,
    pub progress: Option<f64>,
    /// menu, last files, places
    pub more: Rc<[Value; 3]>,
    pub windows: Vec<Rc<Value>>,
}

fn same<T: PartialEq + ?Sized>(a: &Rc<T>, b: &Rc<T>) -> bool { Rc::ptr_eq(a, b) || a == b }

impl App {
    /// Its words, or those that are different from "old". None: nothing is
    fn words(&self, old: Option<&App>) -> Option<String> {
        let mut o = String::new();
        let mut put = |key: &str, differs: bool, words: &dyn Fn() -> String| if differs { for t in [",\"", key, "\":", &words()] { o += t } };
        let (w, was) = (&self.who, old.map(|a| &a.who));
        let of = |f: fn(&Who) -> &str| was.is_none_or(|x| f(x) != f(w));
        let text = |t: &str| Value::from(t).to_string();
        put("id", of(|w| &w.id), &|| text(&w.id));
        put("launcher", of(|w| &w.launcher), &|| text(&w.launcher));
        put("file", was.is_none_or(|x| x.file != w.file), &|| text(&w.file.to_string_lossy()));
        put("new", was.is_none_or(|x| x.new != w.new), &|| w.new.to_string());
        put("name", old.is_none_or(|a| a.name != self.name), &|| text(&self.name));
        put("icon", old.is_none_or(|a| a.icon != self.icon), &|| text(&self.icon));
        put("pinned", old.is_none_or(|a| a.pinned != self.pinned), &|| self.pinned.to_string());
        put("urgent", old.is_none_or(|a| a.urgent != self.urgent), &|| self.urgent.to_string());
        for (i, key) in ["actions", "recent", "places"].into_iter().enumerate() { put(key, old.is_none_or(|a| !Rc::ptr_eq(&a.more, &self.more) && a.more[i] != self.more[i]), &|| self.more[i].to_string()) }
        put("windows", old.is_none_or(|a| a.windows.len() != self.windows.len() || a.windows.iter().zip(&self.windows).any(|(a, b)| !same(a, b))), &|| format!("[{}]", self.windows.iter().map(|w| w.to_string()).collect::<Vec<_>>().join(",")));
        // these are only there when there is something. null takes them away
        put("starting", old.is_some_and(|a| a.starting) != self.starting, &|| if self.starting { "true" } else { "null" }.into());
        put("count", old.and_then(|a| a.count) != self.count, &|| json!(self.count).to_string());
        put("progress", old.and_then(|a| a.progress) != self.progress, &|| json!(self.progress).to_string());
        (!o.is_empty()).then(|| format!("{{\"key\":{}{o}}}", text(&self.key)))
    }
}

/// The apps in their order, and the rest: desktops, desktop, screens, pins, wrong
pub struct State { pub apps: Vec<App>, pub rest: [(&'static str, Value); 5] }

impl State {
    /// A line for somebody who knows "old" (None: nothing yet). None: he knows everything
    pub fn line(&self, old: Option<&State>) -> Option<String> {
        let apps: Vec<String> = self.apps.iter().enumerate().filter_map(|(i, a)| a.words(old.and_then(|o| o.apps.get(i).filter(|x| x.key == a.key).or_else(|| o.apps.iter().find(|x| x.key == a.key))))).collect();
        let moved = old.is_some_and(|o| o.apps.len() != self.apps.len() || o.apps.iter().zip(&self.apps).any(|(a, b)| a.key != b.key));
        let mut o = String::from("{");
        if old.is_some() {
            o += "\"part\":";
            o += &if moved { self.apps.iter().map(|a| a.key.as_str()).collect::<Value>().to_string() } else { "null".into() };
            o.push(',');
        }
        o += "\"apps\":[";
        o += &apps.join(",");
        o.push(']');
        let mut new = old.is_none() || moved || !apps.is_empty();
        for (i, (key, v)) in self.rest.iter().enumerate() {
            if old.is_some_and(|o| o.rest[i].1 == *v) { continue }
            new = true;
            for t in [",\"", key, "\":", &v.to_string()] { o += t }
        }
        o.push('}');
        new.then_some(o)
    }
}

/// The taskbar can be busy. Then it gets what has changed until it listens again, not everything one after the other
#[derive(Default)]
pub struct Out { now: VecDeque<u8>, pub late: bool }

impl Out {
    pub fn busy(&self) -> bool { !self.now.is_empty() }
    pub fn say(&mut self, line: &str) {
        self.now.extend(line.bytes());
        self.now.push_back(b'\n');
        self.flush();
    }
    pub fn flush(&mut self) {
        while !self.now.is_empty() {
            let part = self.now.as_slices().0;
            // SAFETY: what is there and not more
            let n = unsafe { libc::write(1, part.as_ptr().cast(), part.len()) };
            if n > 0 { self.now.drain(..n as usize); continue }
            match std::io::Error::last_os_error().kind() {
                std::io::ErrorKind::WouldBlock => return,
                std::io::ErrorKind::Interrupted => {}
                _ => std::process::exit(0), // nobody listens any more
            }
        }
        // a very long line can have been in it
        self.now.shrink_to(1 << 16);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app(key: &str) -> App { App { key: key.into(), who: Rc::new(Who { id: key.into(), ..Default::default() }), name: key.into(), icon: String::new(), pinned: false, urgent: false, starting: false, count: None, progress: None, more: Rc::new([json!([]), json!([]), json!([])]), windows: vec![] } }
    fn state(keys: &[&str]) -> State { State { apps: keys.iter().map(|k| app(k)).collect(), rest: ["desktops", "desktop", "screens", "pins", "wrong"].map(|k| (k, json!(""))) } }
    fn said(new: &State, old: Option<&State>) -> Value { new.line(old).map_or(Value::Null, |l| serde_json::from_str(&l).expect("JSON")) }

    #[test]
    fn everything_and_nothing() {
        let a = state(&["a", "b\"\n"]);
        let all = said(&a, None);
        assert_eq!((all.get("part"), all["apps"][1]["name"].as_str(), all["apps"][0].get("count"), all["wrong"].as_str()), (None, Some("b\"\n"), None, Some("")));
        assert_eq!(said(&state(&["a", "b\"\n"]), Some(&a)), Value::Null);
    }

    #[test]
    fn only_what_is_different() {
        let (a, mut b) = (state(&["a", "b"]), state(&["a", "b"]));
        b.apps[1].count = Some(3);
        assert_eq!(said(&b, Some(&a)), json!({"part": null, "apps": [{"key": "b", "count": 3}]}));
        assert_eq!(said(&a, Some(&b)), json!({"part": null, "apps": [{"key": "b", "count": null}]}));
        b = state(&["a", "b"]);
        b.rest[1].1 = json!("two");
        b.apps[0].windows.push(Rc::new(json!({"id": 1})));
        assert_eq!(said(&b, Some(&a)), json!({"part": null, "apps": [{"key": "a", "windows": [{"id": 1}]}], "desktop": "two"}));
        // moved, gone, all gone
        assert_eq!(said(&state(&["b", "a"]), Some(&a)), json!({"part": ["b", "a"], "apps": []}));
        assert_eq!(said(&state(&["b"]), Some(&a)), json!({"part": ["b"], "apps": []}));
        assert_eq!(said(&state(&[]), Some(&a)), json!({"part": [], "apps": []}));
        let more = said(&state(&["c", "a", "b"]), Some(&a));
        assert_eq!((&more["part"], more["apps"].as_array().map(Vec::len), more["apps"][0]["id"].as_str()), (&json!(["c", "a", "b"]), Some(1), Some("c")));
    }
}
