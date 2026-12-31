// SPDX-License-Identifier: GPL-3.0-or-later
//! A trial: the taskbar without Plasma, in one Rust program without Qt. Apps that are pinned, open windows, the clock. It draws into shared memory,
//! no graphics card is used for it. What it brings is measured in tools/desktoplab/shell.sh.
#![allow(dead_code)]
#[path = "../../../floppaos-tasks/core/src/apps.rs"] mod apps;
#[path = "../../../floppaos-tasks/core/src/files.rs"] mod files;
#[path = "../../../floppaos-tasks/core/src/icons.rs"] mod icons;
#[path = "../../../floppaos-tasks/core/src/windows.rs"] mod windows;
#[path = "../../../floppaos-tasks/core/src/wire.rs"] mod wire;
mod screen;
mod theme;

use apps::{Apps, Who};
use resvg::tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Transform};
use screen::{Said, Screen};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::{Windows, ACTIVE, ATTENTION, MINIMIZED};

const HIGH: u32 = 54;
const ICON: u32 = 30;
const CELL: f32 = 70.0;
const CLOCK: u32 = 120;

#[derive(Clone, PartialEq, Default)]
struct Tile { id: String, icon: String, launcher: String, windows: Vec<u32>, active: bool, asks: bool }

struct Shell { screen: Screen, windows: Windows, apps: Apps, icons: icons::Icons, theme: theme::Theme, font: fontdue::Font, pins: Vec<Who>, tiles: Vec<Tile>, over: Option<usize>, x: f64, stale: [bool; 2], second: u64 }

fn pins() -> Vec<String> {
    if let Ok(p) = std::env::var("FLOPPAOS_PINS") { return p.split(',').map(String::from).collect() }
    let i = files::read("plasma-org.kde.plasma.desktop-appletsrc");
    let mut l: Vec<_> = i.iter().filter(|(_, v)| v.get("plugin").is_some_and(|p| p == "org.floppaos.tasks" || p == "org.kde.plasma.icontasks")).filter_map(|(g, _)| Some((g, i.get(&format!("{g}][Configuration][General"))?.get("launchers")?))).collect();
    l.sort();
    l.first().map(|l| files::list(l.1, ',')).unwrap_or_default()
}
fn font() -> fontdue::Font {
    let f = ["/usr/share/fonts/noto/NotoSans-Regular.ttf", "/usr/share/fonts/TTF/DejaVuSans.ttf"].iter().find_map(|f| std::fs::read(f).ok()).expect("a font");
    fontdue::Font::from_bytes(f, fontdue::FontSettings::default()).expect("a font that can be read")
}
fn now() -> Duration { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default() }
fn local() -> libc::tm {
    let t = now().as_secs() as libc::time_t;
    // SAFETY: both live until the call is over
    unsafe { let mut m = std::mem::zeroed(); libc::localtime_r(&t, &mut m); m }
}

impl Shell {
    fn tiles(&mut self) -> bool {
        let (mut l, mut asks): (Vec<Tile>, Vec<_>) = (self.pins.iter().map(|w| Tile { id: w.id.clone(), icon: w.icon.clone(), launcher: w.launcher.clone(), ..Tile::default() }).collect(), vec![]);
        for (id, w) in self.windows.shown() {
            let who = self.apps.window(&w.app, &w.class, w.pid);
            let n = l.iter().position(|t| t.id == who.id).unwrap_or_else(|| { l.push(Tile { id: who.id.clone(), icon: who.icon.clone(), launcher: who.launcher.clone(), ..Tile::default() }); l.len() - 1 });
            if l[n].icon.is_empty() { l[n].icon = if !w.icon.is_empty() || w.picture == 0 { w.icon.clone() } else { match self.icons.of(&w.uuid, w.picture) { Ok(i) => i.into(), Err(a) => { asks.extend(a.map(|a| (id, a))); String::new() } } } }
            let on = |f| self.windows.family(id).any(|w| w.1.flags & f != 0);
            l[n].active |= on(ACTIVE) && w.flags & MINIMIZED == 0;
            l[n].asks |= on(ATTENTION);
            l[n].windows.push(id);
        }
        for (id, a) in asks { self.windows.picture(id, a) }
        let _ = self.windows.flush();
        std::mem::replace(&mut self.tiles, l.clone()) != l
    }
    fn draw(&mut self) -> std::io::Result<()> {
        let (wide, over) = (self.screen.width, self.over);
        if wide == 0 { return Ok(()) }
        let clock = !self.stale.contains(&true);
        let Some((n, _)) = self.screen.free() else { return Ok(()) };
        // only the clock when nothing else has changed: a small picture of its own
        let (from, w) = if clock { (wide - CLOCK, CLOCK) } else { (0, wide) };
        let mut p = Pixmap::new(w, HIGH).expect("a size");
        p.fill(Color::BLACK);
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        if !clock {
            for (i, t) in self.tiles.iter().enumerate() {
                let x = 4.0 + CELL * i as f32;
                if t.active || t.asks || over == Some(i) {
                    paint.set_color_rgba8(255, 255, 255, if t.active { 34 } else { 20 });
                    if t.asks { paint.set_color_rgba8(230, 70, 70, 90) }
                    p.fill_path(&round(x + 4.0, 4.0, CELL - 8.0, HIGH as f32 - 8.0, 7.0), &paint, FillRule::Winding, Transform::identity(), None);
                }
                if let Some(i) = self.theme.icon(if t.icon.is_empty() { "application-x-executable" } else { &t.icon }, ICON) { p.draw_pixmap((x + (CELL - ICON as f32) / 2.0) as i32, ((HIGH - ICON) / 2) as i32, i.as_ref(), &PixmapPaint::default(), Transform::identity(), None) }
                if !t.windows.is_empty() {
                    let long = if t.active { 18.0 } else { 6.0 };
                    if t.active { paint.set_color_rgba8(255, 122, 26, 255) } else { paint.set_color_rgba8(170, 170, 170, 255) }
                    p.fill_path(&round(x + (CELL - long) / 2.0, HIGH as f32 - 6.0, long, 3.0, 1.5), &paint, FillRule::Winding, Transform::identity(), None);
                }
            }
        }
        let m = local();
        self.second = now().as_secs();
        let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][m.tm_mon.clamp(0, 11) as usize];
        let middle = (w - CLOCK / 2) as f32;
        text(&self.font, &mut p, &format!("{:02}:{:02}:{:02}", m.tm_hour, m.tm_min, m.tm_sec), 16.0, middle, 25.0);
        text(&self.font, &mut p, &format!("{} {month} {}", m.tm_mday, m.tm_year + 1900), 12.5, middle, 41.0);
        let Some((_, room)) = self.screen.free() else { return Ok(()) };
        for (y, line) in p.data().chunks_exact((w * 4) as usize).enumerate() {
            let to = &mut room[(y * wide as usize + from as usize) * 4..][..(w * 4) as usize];
            for (t, f) in to.chunks_exact_mut(4).zip(line.chunks_exact(4)) { t.copy_from_slice(&[f[2], f[1], f[0], f[3]]) }
        }
        if !clock { self.stale[n] = false }
        self.screen.show(n, from, w)
    }
    fn click(&mut self, button: u32) {
        let Some(t) = self.over.and_then(|o| self.tiles.get(o)) else { return };
        if t.windows.is_empty() || button == 274 {
            let _ = std::process::Command::new("kstart").args(["--application", t.id.trim_end_matches(".desktop")]).spawn();
        } else if button == 272 {
            let id = t.windows[0];
            if t.active && t.windows.len() == 1 { self.windows.set(id, MINIMIZED, true) } else { let n = t.windows.iter().position(|w| self.windows.get(*w).is_some_and(|w| w.flags & ACTIVE != 0)).map_or(0, |n| (n + 1) % t.windows.len()); let id = t.windows[n]; self.windows.activate(id) }
        }
        let _ = self.windows.flush();
    }
    fn run(&mut self) -> std::io::Result<()> {
        loop {
            let left = 1_000 - now().subsec_millis() as i32 + 1;
            let mut p: Vec<libc::pollfd> = [(self.screen.fd(), self.screen.waits()), (self.windows.fd(), self.windows.waits())].map(|(fd, w)| libc::pollfd { fd, events: libc::POLLIN | if w { libc::POLLOUT } else { 0 }, revents: 0 }).to_vec();
            p.extend(self.icons.fds().map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 }));
            // SAFETY: as many as there are
            unsafe { libc::poll(p.as_mut_ptr(), p.len() as _, left) };
            let mut again = false;
            if p[0].revents != 0 {
                let mut all = false;
                for s in self.screen.hear()? {
                    match s {
                        Said::Size => all = true,
                        Said::Free => again |= self.stale.contains(&true),
                        Said::Move(x, _) => { self.x = x; let o = Some(((x - 4.0) / f64::from(CELL)) as usize).filter(|o| *o < self.tiles.len()); if o != self.over { self.over = o; all = true } }
                        Said::Leave => all |= self.over.take().is_some(),
                        Said::Press(b) => self.click(b),
                        Said::Wheel(_) => {}
                    }
                }
                if all { self.stale = [true; 2]; again = true }
            }
            let picture = p.len() > 2 && self.icons.hear();
            if p[1].revents != 0 || picture {
                if p[1].revents != 0 { self.windows.hear()?; }
                if self.windows.whole() && self.tiles() || picture { self.stale = [true; 2]; again = true }
            }
            if again || now().as_secs() != self.second { self.draw()? }
        }
    }
}

fn round(x: f32, y: f32, w: f32, h: f32, r: f32) -> resvg::tiny_skia::Path {
    let mut b = PathBuilder::new();
    let k = r * 0.45;
    b.move_to(x + r, y); b.line_to(x + w - r, y); b.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
    b.line_to(x + w, y + h - r); b.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
    b.line_to(x + r, y + h); b.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
    b.line_to(x, y + r); b.cubic_to(x, y + k, x + k, y, x + r, y); b.close();
    b.finish().unwrap_or_else(|| PathBuilder::from_rect(Rect::from_xywh(0.0, 0.0, 1.0, 1.0).expect("a square")))
}
fn text(f: &fontdue::Font, p: &mut Pixmap, t: &str, size: f32, middle: f32, base: f32) {
    let l: Vec<_> = t.chars().map(|c| f.rasterize(c, size)).collect();
    let mut x = middle - l.iter().map(|g| g.0.advance_width).sum::<f32>() / 2.0;
    let (w, h) = (p.width() as i32, p.height() as i32);
    for (m, b) in l {
        let (left, top) = ((x + m.xmin as f32).round() as i32, base as i32 - m.height as i32 - m.ymin);
        for (i, a) in b.iter().enumerate() {
            let (px, py) = (left + (i % m.width) as i32, top + (i / m.width) as i32);
            if *a > 0 && (0..w).contains(&px) && (0..h).contains(&py) {
                let at = ((py * w + px) * 4) as usize;
                for c in &mut p.data_mut()[at..at + 3] { *c = (u32::from(*c) * (255 - u32::from(*a)) / 255 + 242 * u32::from(*a) / 255) as u8 }
            }
        }
        x += m.advance_width;
    }
}

fn main() -> std::io::Result<()> {
    let (apps, screen, windows) = (Apps::load(), Screen::open(HIGH)?, Windows::open()?);
    let pins = pins().iter().filter_map(|p| apps.pin(p)).collect();
    let mut s = Shell { screen, windows, apps, icons: icons::Icons::default(), theme: theme::Theme::load(), font: font(), pins, tiles: vec![], over: None, x: 0.0, stale: [true; 2], second: 0 };
    s.tiles();
    s.run()
}
