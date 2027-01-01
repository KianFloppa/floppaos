// SPDX-License-Identifier: GPL-3.0-or-later
//! Which app stands where, and which are pinned. Only here: everybody else asks, or says what the user did.

use crate::apps::Who;
use std::rc::Rc;

/// A pin in KDE's words, and the app it means now: none when that is not installed
type Pin = (String, Option<Rc<Who>>);

#[derive(Default)]
pub struct Order {
    pins: Vec<Pin>,
    /// the ids of all apps with a window, pinned or not, in the order they came or as the user put them
    came: Vec<String>,
}

fn means(p: &Pin, id: &str) -> bool { p.1.as_ref().is_some_and(|w| w.id == id) }

impl Order {
    pub fn raw(&self) -> Vec<&str> { self.pins.iter().map(|p| p.0.as_str()).collect() }
    pub fn apps(&self) -> impl Iterator<Item = &Rc<Who>> { self.pins.iter().filter_map(|p| p.1.as_ref()) }
    /// The pins that can be shown. Two can mean the same app ("the browser" and Firefox): the first counts
    pub fn pinned(&self) -> Vec<Rc<Who>> {
        let mut all: Vec<Rc<Who>> = vec![];
        for w in self.apps() { if !all.iter().any(|a| a.id == w.id) { all.push(w.clone()) } }
        all
    }
    pub fn others(&self) -> impl Iterator<Item = &String> { self.came.iter().filter(|o| !self.apps().any(|w| w.id == **o)) }

    pub fn set(&mut self, pins: Vec<Pin>) { self.pins = pins }
    pub fn pin(&mut self, words: String, who: Rc<Who>) { if !self.pins.iter().any(|p| means(p, &who.id)) { self.pins.push((words, Some(who))) } }
    /// By its words or by its app
    pub fn unpin(&mut self, what: &str) { self.pins.retain(|p| p.0 != what && !means(p, what)) }

    /// Which apps have a window now: new ones stand at the end, those that are gone lose their place
    pub fn open<'a>(&mut self, now: impl Iterator<Item = &'a str> + Clone) {
        self.came.retain(|o| now.clone().any(|n| n == o));
        for n in now { if !self.came.iter().any(|o| o == n) { self.came.push(n.into()) } }
    }

    /// The user moved one: "all" is what his taskbar shows now, from the left. One that it does not show (no app for a pin, windows on another
    /// monitor) cannot be meant: a pin stays behind the one before it, an app keeps its place
    pub fn put(&mut self, all: &[String]) {
        // "app#window" when the windows of an app stand apart
        let at = |id: &str| all.iter().position(|k| k == id || k.strip_prefix(id).is_some_and(|k| k.starts_with('#')));
        let mut last = 0;
        let mut pins: Vec<(usize, Pin)> = std::mem::take(&mut self.pins).into_iter().map(|p| { if let Some(n) = p.1.as_ref().and_then(|w| at(&w.id)) { last = n } (last, p) }).collect();
        pins.sort_by_key(|p| p.0);
        self.pins = pins.into_iter().map(|p| p.1).collect();

        let (places, mut moved): (Vec<usize>, Vec<(usize, String)>) = self.came.iter().enumerate().filter_map(|(i, o)| Some((i, (at(o)?, o.clone())))).unzip();
        moved.sort_by_key(|m| m.0);
        for (i, m) in places.into_iter().zip(moved) { self.came[i] = m.1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn who(id: &str) -> Rc<Who> { Rc::new(Who { id: id.into(), ..Default::default() }) }
    fn words(l: &[&str]) -> Vec<String> { l.iter().map(|w| w.to_string()).collect() }
    fn order(pins: &[(&str, &str)], open: &[&str]) -> Order {
        let mut o = Order::default();
        o.set(pins.iter().map(|(p, w)| (p.to_string(), (!w.is_empty()).then(|| who(w)))).collect());
        o.open(open.iter().copied());
        o
    }
    fn pinned(o: &Order) -> Vec<String> { o.pinned().iter().map(|w| w.id.clone()).collect() }
    fn others(o: &Order) -> Vec<&str> { o.others().map(String::as_str).collect() }

    #[test]
    fn they_come_and_go() {
        let mut o = order(&[("a", "a"), ("gone", ""), ("b", "b")], &["x", "b", "y"]);
        assert_eq!((pinned(&o), others(&o)), (words(&["a", "b"]), vec!["x", "y"]));
        o.open(["y", "z", "x", "z"].into_iter());
        assert_eq!(others(&o), ["x", "y", "z"]);
        // closed and opened again: at the end
        o.open(["y", "z"].into_iter());
        o.open(["x", "y", "z"].into_iter());
        assert_eq!(others(&o), ["y", "z", "x"]);
    }

    #[test]
    fn the_user_moves_them() {
        let mut o = order(&[("browser", "a"), ("gone", ""), ("b", "b"), ("c", "c")], &["x", "y", "z", "a"]);
        o.put(&words(&["c", "z", "a", "b", "x", "y"]));
        assert_eq!((o.raw(), others(&o)), (vec!["c", "browser", "gone", "b"], vec!["z", "x", "y"]));
        // the same once more changes nothing
        o.put(&words(&["c", "z", "a", "b", "x", "y"]));
        assert_eq!((o.raw(), others(&o)), (vec!["c", "browser", "gone", "b"], vec!["z", "x", "y"]));
        o.put(&[]);
        assert_eq!((o.raw(), others(&o)), (vec!["c", "browser", "gone", "b"], vec!["z", "x", "y"]));
    }

    #[test]
    fn what_a_taskbar_does_not_show_keeps_its_place() {
        let mut o = order(&[], &["elsewhere", "x", "y", "far", "z"]);
        o.put(&words(&["z", "x", "y"]));
        assert_eq!(others(&o), ["elsewhere", "z", "x", "far", "y"]);
    }

    #[test]
    fn windows_apart_and_rubbish() {
        let mut o = order(&[], &["x", "y", "xy"]);
        o.put(&words(&["y#{2}", "xy#{9}", "x#{1}", "y#{3}", "", "#", "nobody"]));
        assert_eq!(others(&o), ["y", "xy", "x"]);
    }

    #[test]
    fn pins() {
        let mut o = order(&[("browser", "a"), ("a", "a")], &["a", "b"]);
        assert_eq!(pinned(&o), ["a"]);
        o.pin("again".into(), who("a"));
        o.pin("b".into(), who("b"));
        assert_eq!((o.raw(), others(&o).len()), (vec!["browser", "a", "b"], 0));
        o.unpin("a");
        assert_eq!((o.raw(), others(&o)), (vec!["b"], vec!["a"]));
        o.unpin("nobody");
        assert_eq!(o.raw(), ["b"]);
    }
}
