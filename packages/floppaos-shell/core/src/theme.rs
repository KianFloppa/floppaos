// SPDX-License-Identifier: GPL-3.0-or-later
//! Finds the picture of an icon in the theme that is chosen, and draws it once in the size that is needed.
use crate::files;
use resvg::{tiny_skia::{Pixmap, Transform}, usvg};
use std::collections::HashMap;
use std::path::PathBuf;

pub struct Theme { places: Vec<(PathBuf, u32, bool)>, drawn: HashMap<(String, u32), Option<Pixmap>> }

fn index(name: &str) -> Vec<(PathBuf, files::Ini)> {
    files::data_dirs().into_iter().map(|d| d.join("icons").join(name)).filter_map(|d| { let mut i = files::Ini::default(); files::parse(&std::fs::read_to_string(d.join("index.theme")).ok()?, &mut i); Some((d, i)) }).collect()
}

impl Theme {
    pub fn load() -> Theme {
        let first = files::read("kdeglobals").get("Icons").and_then(|g| g.get("Theme")).cloned().unwrap_or("breeze-dark".into());
        let (mut todo, mut seen, mut places) = (std::collections::VecDeque::from([first]), vec![], vec![]);
        while let Some(t) = todo.pop_front() {
            if seen.contains(&t) { continue }
            for (dir, i) in index(&t) {
                let Some(head) = i.get("Icon Theme") else { continue };
                if let Some(l) = head.get("Inherits") { todo.extend(files::list(l, ',')) }
                for sub in head.get("Directories").map(|l| files::list(l, ',')).unwrap_or_default() {
                    let Some(g) = i.get(&sub) else { continue };
                    if g.get("Context").is_some_and(|c| !["Applications", "Apps", "Categories", "Places", "Devices", "Preferences"].contains(&c.as_str())) || g.get("Scale").is_some_and(|s| s != "1") { continue }
                    let size = g.get("Size").and_then(|s| s.parse().ok()).unwrap_or(48);
                    places.push((dir.join(&sub), size, g.get("Type").is_some_and(|t| t == "Scalable")));
                }
            }
            seen.push(t);
            if todo.is_empty() && !seen.iter().any(|s| s == "hicolor") { todo.push_back("hicolor".into()) }
        }
        Theme { places, drawn: HashMap::new() }
    }
    fn find(&self, name: &str, size: u32) -> Option<PathBuf> {
        if name.starts_with('/') { return Some(name.into()) }
        // the first theme that has it, there the size that fits best
        let mut best: Option<(u32, PathBuf, PathBuf)> = None;
        for (dir, s, free) in &self.places {
            let theme = dir.ancestors().nth(2).unwrap_or(dir).to_path_buf();
            if best.as_ref().is_some_and(|b| b.1 != theme) && best.as_ref().is_some_and(|b| b.0 < 1000) { break }
            for end in ["svg", "png"] {
                let f = dir.join(format!("{name}.{end}"));
                let far = if *free || end == "svg" && *s >= size { 0 } else if *s >= size { s - size + 1 } else { 200 + size - s };
                if best.as_ref().is_none_or(|b| far < b.0) && f.exists() { best = Some((far, theme.clone(), f)) }
            }
        }
        best.map(|b| b.2).or_else(|| ["svg", "png"].iter().map(|e| PathBuf::from(format!("/usr/share/pixmaps/{name}.{e}"))).find(|f| f.exists()))
    }
    pub fn icon(&mut self, name: &str, size: u32) -> Option<&Pixmap> {
        let key = (name.to_string(), size);
        if !self.drawn.contains_key(&key) { let p = self.find(name, size).and_then(|f| draw(&f, size)); self.drawn.insert(key.clone(), p); }
        self.drawn[&key].as_ref()
    }
}

fn draw(f: &std::path::Path, size: u32) -> Option<Pixmap> {
    let b = std::fs::read(f).ok()?;
    let mut to = Pixmap::new(size, size)?;
    if b.starts_with(b"\x89PNG") {
        let from = Pixmap::decode_png(&b).ok()?;
        let s = size as f32 / from.width().max(from.height()) as f32;
        let paint = resvg::tiny_skia::PixmapPaint { quality: resvg::tiny_skia::FilterQuality::Bicubic, ..Default::default() };
        to.draw_pixmap(0, 0, from.as_ref(), &paint, Transform::from_scale(s, s), None);
        return Some(to);
    }
    let t = usvg::Tree::from_data(&b, &usvg::Options::default()).ok()?;
    let s = size as f32 / t.size().width().max(t.size().height());
    resvg::render(&t, Transform::from_scale(s, s), &mut to.as_mut());
    Some(to)
}
