// SPDX-License-Identifier: GPL-3.0-or-later
//! Where each icon is. A place is a cell of the grid. What the user chose is kept for every size of the screen, also when an icon cannot be there at the
//! moment (a smaller screen, a file that is gone for a while): it goes to the next free cell, and back when it can. The words are those of KDE's settings
//! ("positions"), so the places of before are taken over and KDE's own desktop still finds them.

use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};

pub type Cell = (i64, i64);
pub type Places = BTreeMap<OsString, Cell>;

/// columns: icons are put below each other first
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Grid { pub cols: i64, pub rows: i64, pub columns: bool }

impl Grid {
    pub fn new(cols: i64, rows: i64, columns: bool) -> Grid { Grid { cols: cols.clamp(1, 500), rows: rows.clamp(1, 500), columns } }
    /// The n-th cell in the order icons are put down. Goes on behind the edge when the screen is full
    fn nth(&self, n: i64) -> Cell { if self.columns { (n / self.rows, n % self.rows) } else { (n % self.cols, n / self.cols) } }
    fn inside(&self, c: Cell) -> bool { (0..self.cols).contains(&c.0) && (0..self.rows).contains(&c.1) }
    fn clamp(&self, c: Cell) -> Cell { (c.0.clamp(0, self.cols - 1), c.1.clamp(0, self.rows - 1)) }

    /// The free cell that is nearest; behind the edge only when all are taken
    fn near(&self, to: Cell, taken: &BTreeSet<Cell>) -> Cell {
        let to = self.clamp(to);
        let mut best = None;
        for far in 0..self.cols.max(self.rows) {
            for x in to.0 - far..=to.0 + far {
                for y in to.1 - far..=to.1 + far {
                    let c = (x, y);
                    if (x - to.0).abs().max((y - to.1).abs()) != far || !self.inside(c) || taken.contains(&c) { continue }
                    let d = (x - to.0).pow(2) + (y - to.1).pow(2);
                    if best.is_none_or(|(b, _)| d < b) { best = Some((d, c)) }
                }
            }
            if let Some((_, c)) = best { return c }
        }
        self.free(taken)
    }
    fn free(&self, taken: &BTreeSet<Cell>) -> Cell { (0..).map(|n| self.nth(n)).find(|c| !taken.contains(c)).expect("the grid has no end") }

    /// One after the other
    pub fn row(&self, order: &[OsString]) -> Places { order.iter().enumerate().map(|(n, f)| (f.clone(), self.nth(n as i64))).collect() }

    /// Everything to its own place. New ones get the next free cell, and that is their place from then on (says whether there were any)
    pub fn put(&self, order: &[OsString], own: &mut Places) -> (Places, bool) {
        let (mut out, mut taken, mut wait, mut new) = (Places::new(), BTreeSet::new(), vec![], vec![]);
        for f in order {
            match own.get(f) {
                Some(c) if self.inside(*c) && taken.insert(*c) => drop(out.insert(f.clone(), *c)),
                Some(c) => wait.push((f, *c)),
                None => new.push(f),
            }
        }
        for (f, c) in wait {
            let c = self.near(c, &taken);
            taken.insert(c);
            out.insert(f.clone(), c);
        }
        for f in &new {
            let c = self.free(&taken);
            taken.insert(c);
            out.insert((*f).clone(), c);
            own.insert((*f).clone(), c);
        }
        (out, !new.is_empty())
    }

    /// Icons that were dragged go where they were let go, or right next to it when somebody is there. now: where all are
    pub fn drop_at(&self, now: &Places, moved: &[(OsString, Cell)], own: &mut Places) {
        let away: BTreeSet<&OsString> = moved.iter().map(|m| &m.0).collect();
        // what is seen now is what the user wants for the others, too: nothing else jumps
        let mut taken: BTreeSet<Cell> = now.iter().filter(|(f, _)| !away.contains(f)).map(|(_, c)| *c).collect();
        for (f, c) in moved {
            let c = self.near(*c, &taken);
            taken.insert(c);
            own.insert(f.clone(), c);
        }
    }
}

/// All places of one screen, by the size of the screen, as KDE writes them:
/// {"1920x1080": [stripes, cells in a stripe, address, stripe, cell in it, address, ...]}. A stripe is a row, or a column with "columns"
#[derive(Default, Clone)]
pub struct Book { all: Map<String, Value>, last: String }

/// More are not kept of files that are gone
const GONE: usize = 500;

impl Book {
    pub fn read(text: &str, last: &str) -> Book {
        // very old settings have backslashes before the commas
        let v = serde_json::from_str(text).or_else(|_| serde_json::from_str(&text.replace("\\,", ","))).unwrap_or(Value::Null);
        Book { all: if let Value::Object(m) = v { m } else { Map::new() }, last: last.into() }
    }
    fn at(&self, size: &str, columns: bool) -> Option<Places> {
        let l: Vec<String> = self.all.get(size)?.as_array()?.iter().map(|v| v.as_str().map_or_else(|| v.to_string(), String::from)).collect();
        if l.len() < 2 || (l.len() - 2) % 3 != 0 { return None }
        Some(l[2..].chunks(3).filter_map(|c| {
            let f = crate::files::name(c[0].rsplit('/').next()?)?;
            let (s, p) = (c[1].parse::<i64>().ok()?, c[2].parse::<i64>().ok()?);
            (s >= 0 && p >= 0).then_some((f, if columns { (s, p) } else { (p, s) }))
        }).collect())
    }
    /// The places for this size. For a new size those of the last one
    pub fn places(&self, size: &str, columns: bool) -> Places {
        self.at(size, columns).filter(|p| !p.is_empty()).or_else(|| self.at(&self.last, columns)).filter(|p| !p.is_empty())
            .or_else(|| self.all.keys().filter_map(|k| self.at(k, columns)).max_by_key(Places::len)).unwrap_or_default()
    }
    pub fn write(&mut self, size: &str, base: &str, g: Grid, own: &Places, there: impl Fn(&OsStr) -> bool) -> String {
        let mut l: Vec<Value> = if g.columns { [g.cols, g.rows] } else { [g.rows, g.cols] }.iter().map(|n| n.to_string().into()).collect();
        let mut gone = 0;
        for (f, (x, y)) in own {
            if !there(f) { gone += 1; if gone > GONE { continue } }
            let (s, p) = if g.columns { (x, y) } else { (y, x) };
            l.extend([format!("{base}{}", crate::files::kde(f)).into(), s.to_string().into(), p.to_string().into()]);
        }
        self.all.insert(size.into(), l.into());
        self.last = size.into();
        Value::Object(self.all.clone()).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn f(l: &[&str]) -> Vec<OsString> { l.iter().map(OsString::from).collect() }
    fn p(l: &[(&str, Cell)]) -> Places { l.iter().map(|(n, c)| (n.into(), *c)).collect() }
    const G: Grid = Grid { cols: 4, rows: 3, columns: false };

    #[test]
    fn own_places_and_new_ones() {
        let mut own = p(&[("b", (0, 0)), ("c", (3, 2))]);
        let (now, new) = G.put(&f(&["a", "b", "c"]), &mut own);
        assert!(new && now == p(&[("a", (1, 0)), ("b", (0, 0)), ("c", (3, 2))]) && own == now);
        assert!(!G.put(&f(&["a", "b", "c"]), &mut own).1);
    }
    #[test]
    fn a_smaller_screen_forgets_nothing() {
        let own = p(&[("a", (9, 7)), ("b", (3, 2)), ("c", (0, 0))]);
        let mut o = own.clone();
        let (now, _) = G.put(&f(&["a", "b", "c"]), &mut o);
        assert_eq!((now[OsStr::new("a")], now[OsStr::new("b")], &o), ((2, 2), (3, 2), &own));
        assert_eq!(Grid::new(20, 10, false).put(&f(&["a", "b", "c"]), &mut o).0, own);
    }
    #[test]
    fn never_two_in_one_cell_and_never_lost() {
        let names: Vec<String> = (0..40).map(|n| format!("f{n:02}")).collect();
        let l: Vec<OsString> = names.iter().map(OsString::from).collect();
        for g in [G, Grid::new(1, 1, true), Grid::new(5, 2, true)] {
            let mut own: Places = l.iter().take(20).map(|n| (n.clone(), (1, 1))).collect();
            let (now, _) = g.put(&l, &mut own);
            assert_eq!((now.len(), now.values().collect::<BTreeSet<_>>().len()), (40, 40));
        }
    }
    #[test]
    fn dragged() {
        let now = p(&[("a", (0, 0)), ("b", (1, 0)), ("c", (2, 0))]);
        let mut own = now.clone();
        G.drop_at(&now, &[("a".into(), (1, 0)), ("b".into(), (2, 0))], &mut own);     // two together: b's old cell is free for a, c stays
        assert_eq!((own[OsStr::new("a")], own[OsStr::new("c")]), ((1, 0), (2, 0)));
        assert!(!now.values().any(|c| *c == own[OsStr::new("b")] && *c == (2, 0)) && own[OsStr::new("b")] != (2, 0));
    }
    #[test]
    fn kdes_words() {
        let mut b = Book::read(r#"{"1920x1080":["2","3","desktop:/a.txt","1","2","desktop:/x%23 y","0","1"],"bad":["1"],"800x600":["1","1"]}"#, "1920x1080");
        assert_eq!(b.places("1920x1080", false), p(&[("a.txt", (2, 1)), ("x# y", (1, 0))]));
        assert_eq!(b.places("1920x1080", true)[OsStr::new("a.txt")], (1, 2));
        assert_eq!((b.places("2560x1440", false).len(), b.places("800x600", false).len()), (2, 2));
        let own = b.places("1920x1080", false);
        let t = b.write("2560x1440", "desktop:/", Grid::new(20, 10, false), &own, |_| true);
        let v: Value = serde_json::from_str(&t).unwrap();
        assert_eq!((v["1920x1080"][0].as_str(), v["2560x1440"].to_string().as_str()), (Some("2"), r#"["10","20","desktop:/a.txt","1","2","desktop:/x%23 y","0","1"]"#));
        assert!(Book::read("nonsense", "").places("1x1", false).is_empty());
    }
}
