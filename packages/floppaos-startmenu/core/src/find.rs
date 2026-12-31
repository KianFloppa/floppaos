// SPDX-License-Identifier: GPL-3.0-or-later
//! What somebody types: apps and settings first, then sums, files, a command, the web.

use crate::apps::{App, small};
use std::path::{Path, PathBuf};

/// How well a text fits, 0: not at all
fn fits(text: &str, q: &str) -> u32 {
    if text == q { return 100 }
    if text.starts_with(q) { return 90 }
    let words = || text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    if words().any(|w| w.starts_with(q)) { return 75 }
    // "tm": Task Manager
    if q.chars().count() > 1 && words().filter_map(|w| w.chars().next()).collect::<String>().starts_with(q) { return 65 }
    if q.chars().count() > 1 && text.contains(q) { return 50 }
    0
}
/// One letter wrong, missing, too much or two swapped, at the start of a word
fn near(w: &str, q: &str) -> bool {
    let (w, q): (Vec<char>, Vec<char>) = (w.chars().collect(), q.chars().collect());
    if w.first() != q.first() || w.len() + 1 < q.len() { return false }
    let n = w.iter().zip(&q).take_while(|(a, b)| a == b).count();
    let rest = |w: &[char], q: &[char]| w.len() >= q.len() && &w[..q.len()] == q;
    n >= q.len() || rest(w.get(n + 1..).unwrap_or_default(), &q[n + 1..]) || rest(&w[n.min(w.len())..], &q[n + 1..]) || rest(w.get(n + 1..).unwrap_or_default(), &q[n..])
        || n + 1 < q.len() && n + 1 < w.len() && w[n] == q[n + 1] && w[n + 1] == q[n] && rest(&w[n + 2..], &q[n + 2..])
}

/// used: how often each app was started here. Only when nothing fits, words with a slip count too
pub fn apps<'a>(all: &'a [App], typed: &str, used: impl Fn(&str) -> u32) -> Vec<&'a App> {
    let l = look(all, typed, &used, fits);
    if l.is_empty() { look(all, typed, &used, |t, q| if q.chars().count() > 3 && t.split(|c: char| !c.is_alphanumeric()).any(|w| near(w, q)) { 30 } else { fits(t, q) }) } else { l }
}
fn look<'a>(all: &'a [App], typed: &str, used: &impl Fn(&str) -> u32, fits: impl Fn(&str, &str) -> u32) -> Vec<&'a App> {
    let typed = small(typed.trim());
    let q: Vec<&str> = typed.split_whitespace().collect();
    if q.is_empty() { return vec![] }
    let mut l: Vec<(u32, &App)> = all.iter().filter_map(|a| {
        let name = small(&a.name);
        let whole = fits(&name, &typed);
        let n = if whole > 0 { whole } else {
            // every word has to be somewhere
            let each: Vec<u32> = q.iter().map(|q| fits(&name, q).max(a.words.iter().map(|w| if w == q { 45 } else if w.starts_with(q) { 40 } else { 0 }).max().unwrap_or(0))).collect();
            if each.contains(&0) { return None }
            each.iter().sum::<u32>() / each.len() as u32 * 9 / 10
        };
        // a page of the settings stands behind an app that fits as well, tools nobody opens too
        Some((n * 4 + used(&a.id).min(30) * 2 - if a.kind == "page" { n / 2 } else if a.kind.is_empty() { n * 2 } else { 0 }, a))
    }).collect();
    l.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.len().cmp(&b.1.name.len())));
    l.into_iter().map(|a| a.1).collect()
}

/// "12,5 * (3 + 4)^2", "15% of 80" is 15%*80. None: not a sum
pub fn sum(t: &str) -> Option<String> {
    let t = t.trim().trim_end_matches('=').trim_start_matches('=');
    if !t.chars().any(|c| c.is_ascii_digit()) || !t.chars().any(|c| "+-*/^%x×÷:".contains(c)) || t.starts_with('/') { return None }
    let mut s = Sum { t: t.replace(" of ", "*").replace(['×', 'x'], "*").replace(['÷', ':'], "/").chars().filter(|c| !c.is_whitespace()).collect(), at: 0, deep: 0 };
    let n = s.plus()?;
    if s.at != s.t.len() || !n.is_finite() || t.trim_start_matches('-').chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',') { return None }
    let r = (n * 1e10).round() / 1e10;
    if n.abs() >= 1e15 || n != 0.0 && n.abs() < 1e-6 { return Some(format!("{n:e}")) }
    Some(if r == r.trunc() { format!("{r:.0}") } else { format!("{r}") })
}
struct Sum { t: Vec<char>, at: usize, deep: u8 }
impl Sum {
    fn is(&mut self, c: char) -> bool { let y = self.t.get(self.at) == Some(&c); self.at += usize::from(y); y }
    fn plus(&mut self) -> Option<f64> { let mut n = self.times()?; loop { if self.is('+') { n += self.times()? } else if self.is('-') { n -= self.times()? } else { return Some(n) } } }
    fn times(&mut self) -> Option<f64> { let mut n = self.sign()?; loop { if self.is('*') { n *= self.sign()? } else if self.is('/') { n /= self.sign()? } else { return Some(n) } } }
    fn sign(&mut self) -> Option<f64> {
        self.deep += 1;
        if self.deep > 60 { return None }
        let n = if self.is('-') { -self.sign()? } else { let b = self.one()?; if self.is('^') { b.powf(self.sign()?) } else { b } };
        self.deep -= 1;
        Some(n)
    }
    fn one(&mut self) -> Option<f64> {
        let mut n = if self.is('(') { let n = self.plus()?; if !self.is(')') { return None } n } else {
            let from = self.at;
            while self.t.get(self.at).is_some_and(|c| c.is_ascii_digit() || *c == '.' || *c == ',') { self.at += 1 }
            self.t[from..self.at].iter().collect::<String>().replace(',', ".").parse().ok()?
        };
        while self.is('%') { n /= 100.0 }
        Some(n)
    }
}

/// Files in the folders of the user, by their name. Read once when the menu opens and somebody types
pub fn walk(home: &Path) -> Vec<PathBuf> {
    fn into(d: &Path, deep: u8, all: &mut Vec<PathBuf>) {
        let mut l: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().collect();
        l.sort_by_key(|f| f.file_name());
        for f in l {
            let n = f.file_name();
            let n = n.to_string_lossy();
            if n.starts_with('.') || ["node_modules", "target", "__pycache__"].contains(&&*n) || all.len() >= 30_000 { continue }
            all.push(f.path());
            if deep < 5 && f.file_type().is_ok_and(|t| t.is_dir()) { into(&f.path(), deep + 1, all) }
        }
    }
    let mut all = vec![];
    // what is directly in the home folder, and in its folders
    into(home, 0, &mut all);
    all
}
pub fn files<'a>(all: &'a [PathBuf], typed: &str, most: usize) -> Vec<&'a PathBuf> {
    let q: Vec<String> = small(typed.trim()).split_whitespace().map(String::from).collect();
    if q.concat().chars().count() < 2 { return vec![] }
    let mut l: Vec<(u32, usize, &PathBuf)> = all.iter().filter_map(|p| {
        let n = small(&p.file_name()?.to_string_lossy());
        let each: Vec<u32> = q.iter().map(|q| if n.contains(q.as_str()) { fits(&n, q).max(40) } else { 0 }).collect();
        (!each.contains(&0)).then(|| (each.iter().sum::<u32>(), p.components().count(), p))
    }).collect();
    l.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(b.2)));
    l.into_iter().take(most).map(|f| f.2).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn a(name: &str, kind: &'static str, words: &str) -> App { App { id: format!("{name}.desktop"), name: name.into(), kind, words: words.split(' ').map(small).collect(), ..App::default() } }
    #[test]
    fn best_first() {
        let l = [a("Floppa Files", "System", "explorer folder"), a("Firefox", "Internet", "browser web"), a("Floppa Task Manager", "System", "processes kill"), a("Taskbar", "page", "panel clock"), a("Terminal", "System", "console"), a("Vim", "", "text")];
        let f = |q: &str| apps(&l, q, |_| 0).iter().map(|a| a.name.clone()).collect::<Vec<_>>();
        assert_eq!(f("fire"), ["Firefox"]);
        assert_eq!(f("task"), ["Taskbar", "Floppa Task Manager"]);
        assert_eq!(f("browser"), ["Firefox"]);
        assert_eq!(f("ftm"), ["Floppa Task Manager"]);
        assert_eq!(f("terminla"), ["Terminal"]);
        assert_eq!(f("manager floppa"), ["Floppa Task Manager"]);
        assert!(f("zzz").is_empty() && f(" ").is_empty() && f("fire zzz").is_empty());
        assert_eq!(apps(&l, "f", |i| if i.starts_with("Floppa Task") { 20 } else { 0 })[0].name, "Floppa Task Manager");
    }
    #[test]
    fn sums() {
        for (t, r) in [("2+2", "4"), ("12,5 * (3 + 4)^2 =", "612.5"), ("15% of 80", "12"), ("0.1+0.2", "0.3"), ("-3^2", "-9"), ("10:4", "2.5"), ("2^10", "1024"), ("1920x1080", "2073600")] { assert_eq!(sum(t).as_deref(), Some(r), "{t}") }
        for t in ["5", "-5", "abc", "1/0", "2+", "(2", "c++", "/usr/bin", "3d-print", "2024-", "1.2.3+1", ""] { assert_eq!(sum(t), None, "{t}") }
        assert_eq!(sum(&"(".repeat(5000)), None);
        assert_eq!(sum(&("-".repeat(5000) + "1")), None);
    }
    #[test]
    fn by_name() {
        let l: Vec<PathBuf> = ["/h/Videos/Finals clip 3.mp4", "/h/finals.txt", "/h/a/b/other.txt"].map(PathBuf::from).into();
        assert_eq!(files(&l, "finals", 5), [&l[1], &l[0]]);
        assert_eq!(files(&l, "clip fin", 5), [&l[0]]);
        assert!(files(&l, "f", 5).is_empty());
    }
}
