//! The window: sounds on the left, the playlist above, and below it the channel rack, the piano roll or the mixer

use crate::audio::{Audio, Say};
use crate::engine::{self, Mode, Samples};
use crate::files;
use crate::keep::Keep;
use crate::update;
use crate::look::{self, ACCENT, BACK, BAD, DIM, GOOD, HOVER, INK, Icon, LINE, PANEL, RAISED, WARN};
use crate::song::*;
use egui::{Align2, Color32, CornerRadius, FontId, Key, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

const COLORS: [Color32; 10] = [Color32::from_rgb(0xFF, 0x8A, 0x3D), Color32::from_rgb(0xF2, 0x5F, 0x6B), Color32::from_rgb(0xE8, 0xC5, 0x47), Color32::from_rgb(0x6C, 0xC6, 0x6A), Color32::from_rgb(0x4F, 0xA8, 0xE8), Color32::from_rgb(0xA9, 0x7B, 0xF0), Color32::from_rgb(0x3F, 0xC9, 0xB5), Color32::from_rgb(0xE8, 0x7B, 0xC3), Color32::from_rgb(0x9A, 0xB0, 0xC8), Color32::from_rgb(0xC8, 0x9A, 0x6A)];
fn color(i: u8) -> Color32 { COLORS[i as usize % COLORS.len()] }
fn key_name(k: u8) -> String { format!("{}{}", ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"][k as usize % 12], k as i32 / 12 - 1) }
fn black(k: u8) -> bool { matches!(k % 12, 1 | 3 | 6 | 8 | 10) }

#[derive(Clone, Copy, PartialEq)]
pub enum Tab { Rack, Piano, Mixer }
enum Drag { None, Note { list: Vec<usize>, from: (f64, i32), was: Vec<Note>, right: bool }, Clip { i: usize, from: (f64, i32), was: Clip, right: bool }, Box(egui::Pos2) }
#[derive(Clone, PartialEq)]
enum Want { Close, New, Open(PathBuf) }
/// Answers of the file windows and of the export
enum Heard { Open(PathBuf), SaveAs(PathBuf), Export(PathBuf), Folder(PathBuf), Add(Vec<PathBuf>), Loaded(String, Result<crate::voice::Sample, String>), Progress(f32), Done(Result<PathBuf, String>), Update(update::News) }

pub struct App {
    pub song: Song,
    sent: Arc<Song>,
    back: Vec<Arc<Song>>,
    forth: Vec<Arc<Song>>,
    kept: Arc<Song>,
    file: Option<PathBuf>,
    saved: Arc<Song>,
    audio: Audio,
    samples: Samples,
    asked: HashSet<String>,
    playing: bool,
    song_mode: bool,
    click: bool,
    pub pattern: usize,
    pub channel: usize,
    pub strip: usize,
    pub tab: Tab,
    drag: Drag,
    chosen: Vec<usize>,
    note_len: u32,
    clip_chosen: Option<usize>,
    zoom: f32,
    left: f32,
    p_zoom: f32,
    p_left: f32,
    p_top: f32,
    folder: Option<PathBuf>,
    held: HashMap<Key, (usize, u8)>,
    piano_key: Option<u8>,
    octave: i32,
    meters: Vec<[f32; 2]>,
    says: String,
    export: Option<f32>,
    /// What waits for the answer to "Save the song?"
    waits: Option<Want>,
    /// What happens as soon as the song is saved
    after: Option<Want>,
    to: mpsc::Sender<Heard>,
    from: mpsc::Receiver<Heard>,
    leaving: bool,
    keep: Option<Keep>,
    /// what the copy holds, and since when
    kept_copy: (Arc<Song>, f64),
    may_update: Option<bool>,
    about: bool,
    newer: Option<update::Info>,
}

/// The computer's keys as a piano: two rows, like in other music programs
const PIANO: [(Key, i32); 29] = [(Key::Z, 0), (Key::S, 1), (Key::X, 2), (Key::D, 3), (Key::C, 4), (Key::V, 5), (Key::G, 6), (Key::B, 7), (Key::H, 8), (Key::N, 9), (Key::J, 10), (Key::M, 11), (Key::Comma, 12), (Key::Q, 12), (Key::Num2, 13), (Key::W, 14), (Key::Num3, 15), (Key::E, 16), (Key::R, 17), (Key::Num5, 18), (Key::T, 19), (Key::Num6, 20), (Key::Y, 21), (Key::Num7, 22), (Key::U, 23), (Key::I, 24), (Key::Num9, 25), (Key::O, 26), (Key::P, 28)];

/// A round knob: drag up and down, double click for the plain value
fn knob(ui: &mut Ui, v: &mut f32, range: std::ops::RangeInclusive<f32>, plain: f32, size: f32, name: &str, says: impl Fn(f32) -> String) -> egui::Response {
    let (a, b) = (*range.start(), *range.end());
    let h = size + if name.is_empty() { 0.0 } else { 15.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(size.max(if name.is_empty() { 0.0 } else { 50.0 }), h), Sense::click_and_drag());
    if resp.dragged() { let slow = if ui.input(|i| i.modifiers.shift) { 0.2 } else { 1.0 }; *v = (*v - resp.drag_delta().y / 160.0 * slow * (b - a)).clamp(a, b) }
    if resp.double_clicked() { *v = plain }
    if resp.hovered() && !resp.dragged() { let s = ui.input(|i| i.smooth_scroll_delta().y); if s != 0.0 && ui.input(|i| i.modifiers.alt) { *v = (*v + s / 1500.0 * (b - a)).clamp(a, b) } }
    let (p, c, k) = (ui.painter(), pos2(r.center().x, r.top() + size / 2.0), size / 2.0 - 1.5);
    let (from, to) = (std::f32::consts::PI * 0.75, std::f32::consts::PI * 2.25);
    let arc = |x: f32, y: f32, s: Stroke| { let pts = (0..=20).map(|i| c + k * Vec2::angled(x + (y - x) * i as f32 / 20.0)).collect(); p.add(egui::Shape::line(pts, s)); };
    p.circle_filled(c, k - 3.0, if resp.hovered() || resp.dragged() { HOVER } else { RAISED });
    arc(from, to, Stroke::new(2.5, LINE));
    let at = |x: f32| from + (to - from) * ((x - a) / (b - a)).clamp(0.0, 1.0);
    let zero = if a < 0.0 && b > 0.0 { 0.0 } else { a };
    if (*v - zero).abs() > (b - a) * 0.004 { arc(at(zero), at(*v), Stroke::new(2.5, ACCENT)) }
    p.line_segment([c + (k * 0.35) * Vec2::angled(at(*v)), c + (k - 3.5) * Vec2::angled(at(*v))], Stroke::new(2.0, INK));
    if !name.is_empty() { p.text(pos2(c.x, r.bottom()), Align2::CENTER_BOTTOM, name, FontId::proportional(10.5), DIM); }
    if resp.dragged() || resp.hovered() { resp.clone().show_tooltip_text(says(*v)) }
    resp
}
fn percent(v: f32) -> String { format!("{:.0} %", v * 100.0) }
fn side(v: f32) -> String { if v.abs() < 0.01 { "Middle".into() } else if v < 0.0 { format!("{:.0} % left", -v * 100.0) } else { format!("{:.0} % right", v * 100.0) } }
fn seconds(v: f32) -> String { if v < 1.0 { format!("{:.0} ms", v * 1000.0) } else { format!("{v:.2} s") } }
fn decibel(v: f32) -> String { if v < 0.001 { "Silent".into() } else { format!("{:+.1} dB", 20.0 * v.log10()) } }
/// A small square with a letter that is on or off
fn letter(ui: &mut Ui, on: &mut bool, what: &str, lit: Color32, says: &str) {
    let (r, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
    if resp.clicked() { *on = !*on }
    ui.painter().rect_filled(r, 4.0, if *on { lit } else if resp.hovered() { HOVER } else { RAISED });
    ui.painter().text(r.center(), Align2::CENTER_CENTER, what, FontId::proportional(11.0), if *on { BACK } else { DIM });
    resp.on_hover_text(says);
}
fn tab(ui: &mut Ui, on: bool, says: &str) -> bool {
    ui.add(egui::Button::new(egui::RichText::new(says).color(if on { ACCENT } else { DIM }).strong()).fill(if on { RAISED } else { Color32::TRANSPARENT })).clicked()
}

impl App {
    pub fn new(ctx: &egui::Context, open: Option<PathBuf>, sound: bool) -> App {
        look::style(ctx);
        let song = Song::default();
        let a = Arc::new(song.clone());
        let (to, from) = mpsc::channel();
        let mut app = App {
            audio: if sound { Audio::new(a.clone()) } else { Audio::silent() }, sent: a.clone(), kept: a.clone(), saved: a, song, back: vec![], forth: vec![], file: None, samples: Samples::new(), asked: HashSet::new(), playing: false, song_mode: false, click: false,
            pattern: 0, channel: 0, strip: 1, tab: Tab::Rack, drag: Drag::None, chosen: vec![], note_len: STEP * 2, clip_chosen: None, zoom: 0.16, left: 0.0, p_zoom: 0.9, p_left: 0.0, p_top: 84.0, folder: None, held: HashMap::new(), piano_key: None, octave: 0,
            meters: vec![[0.0; 2]; 64], says: String::new(), export: None, waits: None, after: None, to, from, leaving: false, keep: None, kept_copy: (Arc::new(Song::default()), 0.0), may_update: if sound { update::allowed() } else { Some(false) }, about: false, newer: None,
        };
        app.says = app.audio.problem.clone();
        if let Some(p) = open { app.open(p) }
        if sound && let Some((k, left)) = Keep::new(&update::data_dir()) {
            app.keep = Some(k);
            if app.file.is_none() && let Some(s) = left.and_then(|t| Song::load(&t).ok()) {
                app.song_mode = s.end() > 0;
                app.fresh(s);
                app.saved = Arc::new(Song::default());
                app.says = "This song was not saved the last time. Here it is again".into();
            }
        }
        if app.may_update == Some(true) { app.look_for_updates(ctx, false) }
        app.mode();
        app
    }
    fn look_for_updates(&self, ctx: &egui::Context, by_hand: bool) { let (to, ctx) = (self.to.clone(), ctx.clone()); update::look(by_hand, move |n| { let _ = to.send(Heard::Update(n)); ctx.request_repaint() }) }
    fn mode(&self) { self.audio.say(Say::Mode(if self.song_mode { Mode::Song } else { Mode::Pattern(self.pattern) })) }
    fn play(&mut self, on: bool) { self.playing = on; self.audio.say(Say::Play(on)); if !on { self.audio.say(Say::Seek(0.0)) } }
    fn fresh(&mut self, s: Song) {
        self.play(false);
        self.song = s;
        let a = Arc::new(self.song.clone());
        (self.kept, self.saved) = (a.clone(), a);
        self.back.clear();
        self.forth.clear();
        (self.pattern, self.channel, self.strip, self.clip_chosen) = (0, 0, 1, None);
        self.chosen.clear();
        self.mode();
    }
    fn open(&mut self, p: PathBuf) {
        match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| Song::load(&t)) {
            Ok(s) => { self.song_mode = s.end() > 0; self.fresh(s); self.says = format!("Opened {}", files::name(&p.to_string_lossy())); self.file = Some(p) }
            Err(e) => self.says = e,
        }
    }
    fn save(&mut self, p: PathBuf) {
        let p = if p.extension().is_none() { p.with_extension("fbeat") } else { p };
        // first complete next to it, then in its place: a full disk never costs the song
        let new = p.with_extension("fbeat-new");
        match std::fs::write(&new, self.song.save()).and_then(|()| std::fs::rename(&new, &p)) {
            Ok(()) => { self.saved = Arc::new(self.song.clone()); self.says = "Saved".into(); self.file = Some(p) }
            Err(e) => self.says = format!("Not saved: {e}"),
        }
    }
    fn ask(&self, ctx: &egui::Context, f: impl FnOnce(rfd::FileDialog) -> Option<Heard> + Send + 'static) {
        let (to, ctx) = (self.to.clone(), ctx.clone());
        std::thread::spawn(move || { if let Some(h) = f(rfd::FileDialog::new()) { let _ = to.send(h); ctx.request_repaint() } });
    }
    fn ask_save(&self, ctx: &egui::Context) { self.ask(ctx, |d| d.add_filter("Floppa Beats song", &["fbeat"]).set_file_name("My song.fbeat").save_file().map(Heard::SaveAs)) }
    fn save_or_ask(&mut self, ctx: &egui::Context) { if let Some(p) = self.file.clone() { self.save(p) } else { self.ask_save(ctx) } }
    fn write(&mut self, ctx: &egui::Context, path: PathBuf) {
        let (song, samples, to, ctx) = (self.song.clone(), Arc::new(self.samples.clone()), self.to.clone(), ctx.clone());
        let mode = if song.end() > 0 { Mode::Song } else { Mode::Pattern(self.pattern) };
        self.export = Some(0.0);
        std::thread::spawn(move || {
            let r = engine::whole(&song, &samples, mode, 48000, |p| { ctx.request_repaint(); to.send(Heard::Progress(p)).is_ok() }).ok_or("stopped".to_string()).and_then(|d| files::write(&path, &d, 48000));
            let _ = to.send(Heard::Done(r.map(|()| path)));
            ctx.request_repaint();
        });
    }
    fn hear(&mut self, ctx: &egui::Context) {
        while let Ok(h) = self.from.try_recv() {
            match h {
                Heard::Open(p) => self.want(ctx, Want::Open(p)),
                Heard::SaveAs(p) => { self.save(p); self.go_on(ctx) }
                Heard::Export(p) => self.write(ctx, p),
                Heard::Folder(p) => self.folder = Some(p),
                Heard::Add(l) => for p in l { self.add_file(&p) },
                Heard::Loaded(p, Ok(s)) => { self.samples.insert(p, Arc::new(s)); self.audio.say(Say::Samples(Arc::new(self.samples.clone()))) }
                Heard::Loaded(_, Err(e)) => self.says = e,
                Heard::Update(update::News::New(i)) => { self.says = format!("Version {} is there", i.version); self.newer = Some(i) }
                Heard::Update(update::News::Placed(v)) => { self.newer = None; self.says = format!("Updated to {v}. It counts from the next start") }
                Heard::Update(update::News::Newest) => self.says = "This is the newest version".into(),
                Heard::Update(update::News::Failed(e)) => self.says = e,
                Heard::Progress(p) => if self.export.is_some() { self.export = Some(p) },
                Heard::Done(r) => { self.export = None; self.says = match r { Ok(p) => format!("Finished: {}", p.display()), Err(e) => format!("The export did not work: {e}") } }
            }
        }
        // files the song needs
        let need: Vec<String> = self.song.channels.iter().filter_map(|c| if let Sound::Sample { path, .. } = &c.sound { Some(path.clone()) } else { None }).chain(self.song.clips.iter().filter_map(|c| if let What::File { path, .. } = &c.what { Some(path.clone()) } else { None })).filter(|p| !self.asked.contains(p)).collect();
        for p in need { self.load(ctx, p) }
        for (i, m) in self.meters.iter_mut().enumerate() { let p = self.audio.now.peak(i); for s in 0..2 { m[s] = p[s].max(m[s] * 0.86) } }
    }
    fn load(&mut self, ctx: &egui::Context, p: String) {
        if !self.asked.insert(p.clone()) { return }
        let (to, ctx) = (self.to.clone(), ctx.clone());
        std::thread::spawn(move || { let r = files::read(Path::new(&p)); let _ = to.send(Heard::Loaded(p, r)); ctx.request_repaint() });
    }
    fn add_channel(&mut self, name: &str, sound: Sound) {
        let n = self.song.channels.len();
        let strip = (n + 1).min(self.song.strips.len() - 1);
        if self.song.strips[strip].name.starts_with("Track ") { self.song.strips[strip].name = name.into() }
        self.song.channels.push(Channel { name: name.into(), color: (n % COLORS.len()) as u8, sound, strip, ..Default::default() });
        self.channel = n;
    }
    fn add_file(&mut self, p: &Path) { let s = p.to_string_lossy().into_owned(); self.add_channel(&files::name(&s), Sound::Sample { path: s, whole: true }) }
    fn undo(&mut self, back: bool) {
        let (a, b) = if back { (&mut self.back, &mut self.forth) } else { (&mut self.forth, &mut self.back) };
        let Some(s) = a.pop() else { return };
        b.push(self.kept.clone());
        self.song = (*s).clone();
        self.kept = s;
        self.chosen.clear();
        self.clip_chosen = None;
        self.tidy();
    }
    fn tidy(&mut self) {
        self.pattern = self.pattern.min(self.song.patterns.len() - 1);
        self.channel = self.channel.min(self.song.channels.len().saturating_sub(1));
        self.strip = self.strip.min(self.song.strips.len() - 1);
        let n = self.song.patterns[self.pattern].notes.len();
        self.chosen.retain(|i| *i < n);
        if self.clip_chosen.is_some_and(|c| c >= self.song.clips.len()) { self.clip_chosen = None }
    }
    /// The sound card hears of every change at once; undo gets one step when the mouse is let go
    fn pass_on(&mut self, ctx: &egui::Context) {
        if *self.sent != self.song { self.sent = Arc::new(self.song.clone()); self.audio.say(Say::Song(self.sent.clone())) }
        if !ctx.input(|i| i.pointer.any_down()) && *self.kept != self.song {
            self.back.push(std::mem::replace(&mut self.kept, self.sent.clone()));
            if self.back.len() > 200 { self.back.remove(0); }
            self.forth.clear();
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() { return }
        let cmd = |k: Key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, k));
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, Key::Z)) || cmd(Key::Y) { self.undo(false) }
        if cmd(Key::Z) { self.undo(true) }
        if cmd(Key::S) { self.save_or_ask(ctx) }
        if cmd(Key::O) { self.ask(ctx, |d| d.add_filter("Floppa Beats song", &["fbeat"]).pick_file().map(Heard::Open)) }
        if cmd(Key::A) && self.tab == Tab::Piano { self.chosen = (0..self.song.patterns[self.pattern].notes.len()).filter(|i| self.song.patterns[self.pattern].notes[*i].channel == self.channel).collect() }
        if cmd(Key::B) { self.twice() }
        let plain = |k: Key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
        if plain(Key::Space) { self.play(!self.playing) }
        for (k, t) in [(Key::F6, Tab::Rack), (Key::F7, Tab::Piano), (Key::F9, Tab::Mixer)] { if plain(k) { self.tab = t } }
        if plain(Key::L) { self.song_mode = !self.song_mode; self.mode() }
        if plain(Key::Delete) || plain(Key::Backspace) {
            if self.tab == Tab::Piano && !self.chosen.is_empty() { let c = std::mem::take(&mut self.chosen); let mut i = 0; self.song.patterns[self.pattern].notes.retain(|_| { i += 1; !c.contains(&(i - 1)) }) }
            else if let Some(c) = self.clip_chosen.take() && c < self.song.clips.len() { self.song.clips.remove(c); }
        }
        if plain(Key::PageUp) { self.octave = (self.octave + 1).min(3) }
        if plain(Key::PageDown) { self.octave = (self.octave - 1).max(-3) }
        // the computer's keys play the chosen channel
        let events = ctx.input(|i| if i.modifiers.command || i.modifiers.alt { vec![] } else { i.events.iter().filter_map(|e| if let egui::Event::Key { key, physical_key, pressed, repeat: false, .. } = e { Some((physical_key.unwrap_or(*key), *pressed)) } else { None }).collect() });
        for (k, down) in events {
            if !down { if let Some((c, n)) = self.held.remove(&k) { self.audio.say(Say::LetGo(c, n)) } continue }
            if let Some((_, n)) = PIANO.iter().find(|x| x.0 == k) { let n = (48 + self.octave * 12 + n).clamp(0, 127) as u8; self.audio.say(Say::Press(self.channel, n, 0.85)); self.held.insert(k, (self.channel, n)); }
        }
        if !ctx.input(|i| i.focused) { for (_, (c, n)) in self.held.drain() { self.audio.say(Say::LetGo(c, n)) } }
    }
    /// The chosen notes or the chosen clip once more, right behind
    fn twice(&mut self) {
        if self.tab == Tab::Piano {
            let p = &mut self.song.patterns[self.pattern];
            let l: Vec<Note> = if self.chosen.is_empty() { p.notes.iter().filter(|n| n.channel == self.channel).copied().collect() } else { self.chosen.iter().map(|i| p.notes[*i]).collect() };
            let (Some(a), Some(b)) = (l.iter().map(|n| n.start).min(), l.iter().map(|n| n.start + n.len).max()) else { return };
            let by = (b - a).div_ceil(BEAT) * BEAT;
            let from = p.notes.len();
            p.notes.extend(l.iter().map(|n| Note { start: n.start + by, ..*n }).filter(|n| n.start < 32 * BAR));
            let end = p.notes.iter().map(|n| n.start + n.len).max().unwrap_or(0);
            p.bars = p.bars.max(end.div_ceil(BAR)).min(32);
            self.chosen = (from..p.notes.len()).collect();
        } else if let Some(c) = self.clip_chosen.and_then(|i| self.song.clips.get(i)).cloned() { self.song.clips.push(Clip { start: c.end(), ..c }); self.clip_chosen = Some(self.song.clips.len() - 1) }
    }

    fn top(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal_centered(|ui| {
            ui.menu_button("File", |ui| {
                ui.set_min_width(190.0);
                if ui.button("New song").clicked() { self.want(&ctx, Want::New) }
                if ui.button("Open").clicked() { self.ask(&ctx, |d| d.add_filter("Floppa Beats song", &["fbeat"]).pick_file().map(Heard::Open)) }
                if ui.button("Save").clicked() { self.save_or_ask(&ctx) }
                if ui.button("Save as").clicked() { self.ask_save(&ctx) }
                ui.separator();
                if ui.button("Add sound files").clicked() { self.ask(&ctx, |d| d.add_filter("Sounds", &files::KINDS).pick_files().map(Heard::Add)) }
                ui.separator();
                if ui.button("About and updates").clicked() { self.about = true }
            });
            ui.separator();
            if look::button(ui, if self.playing { Icon::Pause } else { Icon::Play }, 34.0, None, true, "Play or stop (Space)").clicked() { self.play(!self.playing) }
            if tab(ui, !self.song_mode, "Pattern") { self.song_mode = false; self.mode() }
            if tab(ui, self.song_mode, "Song") { self.song_mode = true; self.mode() }
            ui.separator();
            ui.add(egui::DragValue::new(&mut self.song.tempo).range(40.0..=300.0).speed(0.2).max_decimals(1).suffix(" BPM")).on_hover_text("Tempo: drag, or click and type");
            knob(ui, &mut self.song.swing, 0.0..=1.0, 0.0, 26.0, "", |v| format!("Swing {}", percent(v)));
            if tab(ui, self.click, "Click") { self.click = !self.click; self.audio.say(Say::Click(self.click)) }
            ui.separator();
            let at = self.audio.now.at() as u32;
            ui.label(egui::RichText::new(format!("{:>3}:{}:{}", at / BAR + 1, at / BEAT % 4 + 1, at / STEP % 4 + 1)).monospace().size(18.0).color(if self.playing { ACCENT } else { INK }));
            if look::button(ui, Icon::Undo, 30.0, None, !self.back.is_empty(), "Undo (Ctrl+Z)").clicked() { self.undo(true) }
            if look::button(ui, Icon::Redo, 30.0, None, !self.forth.is_empty(), "Redo (Ctrl+Y)").clicked() { self.undo(false) }
            let (r, _) = ui.allocate_exact_size(vec2(130.0, 18.0), Sense::hover());
            for s in 0..2 { meter(ui.painter(), Rect::from_min_size(r.min + vec2(0.0, s as f32 * 9.0), vec2(130.0, 7.0)), self.meters[0][s], false) }
            let room = (ui.available_width() - 330.0).max(0.0);
            ui.scope(|ui| { ui.set_max_width(room); ui.add(egui::Label::new(egui::RichText::new(&self.says).color(DIM).small()).truncate()) });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(p) = self.export { ui.add(egui::ProgressBar::new(p).desired_width(150.0).text("Exporting").animate(true)); }
                else if look::main_button(ui, "Export", self.song.end() > 0 || !self.song.patterns[self.pattern].notes.is_empty()).clicked() {
                    let name = self.file.as_ref().map_or("My song".into(), |f| files::name(&f.to_string_lossy()));
                    self.ask(&ctx, move |d| d.add_filter("WAV, the best quality", &["wav"]).add_filter("MP3", &["mp3"]).add_filter("FLAC", &["flac"]).set_file_name(format!("{name}.wav")).save_file().map(Heard::Export));
                }
                let name = self.file.as_ref().map_or("New song".into(), |f| files::name(&f.to_string_lossy()));
                ui.label(egui::RichText::new(if *self.saved != self.song { format!("{name}, not saved") } else { name }).color(DIM));
            });
        });
    }

    fn sounds(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let mut add = None;
            let row = |ui: &mut Ui, name: &str, c: Color32| {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
                if resp.hovered() { ui.painter().rect_filled(r, 4.0, HOVER); }
                ui.painter().circle_filled(r.left_center() + vec2(9.0, 0.0), 3.5, c);
                ui.painter().with_clip_rect(r).text(r.left_center() + vec2(20.0, 0.0), Align2::LEFT_CENTER, name, FontId::proportional(13.0), INK);
                resp.on_hover_text("Click: add it to the channel rack")
            };
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(egui::RichText::new("Drums").color(DIM).small());
            for (d, n) in Drum::ALL { if row(ui, n, COLORS[0]).clicked() { add = Some((n.to_string(), Sound::Drum(d))) } }
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Synthesizer").color(DIM).small());
            for (n, s) in Synth::ready() { if row(ui, n, COLORS[4]).clicked() { add = Some((n.into(), Sound::Synth(s))) } }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Your sounds").color(DIM).small());
                if ui.small_button("Folder").clicked() { self.ask(ui.ctx(), |d| d.pick_folder().map(Heard::Folder)) }
            });
            match self.folder.clone() {
                None => { ui.add(egui::Label::new(egui::RichText::new("Choose a folder with samples, or drop sound files into the window.").color(DIM).small()).wrap()); }
                Some(f) => {
                    if let Some(up) = f.parent() && row(ui, "..", DIM).clicked() { self.folder = Some(up.into()) }
                    for (p, dir) in files::list(&f) {
                        let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        if row(ui, &n, if dir { WARN } else { COLORS[3] }).clicked() { if dir { self.folder = Some(p) } else { add = Some((files::name(&n), Sound::Sample { path: p.to_string_lossy().into_owned(), whole: true })) } }
                    }
                }
            }
            if let Some((n, s)) = add { self.add_channel(&n, s); self.pass_on(ui.ctx()); self.audio.say(Say::Press(self.channel, MIDDLE, 0.85)); self.audio.say(Say::LetGo(self.channel, MIDDLE)) }
        });
    }

    // ---- the playlist
    fn playlist(&mut self, ui: &mut Ui) {
        let all = ui.available_rect_before_wrap();
        let (names, ruler, row) = (96.0, 20.0, 26.0);
        let body = Rect::from_min_max(all.min + vec2(names, ruler), all.max);
        let resp = ui.allocate_rect(all, Sense::click_and_drag());
        let p = ui.painter().with_clip_rect(all);
        p.rect_filled(all, 0.0, BACK);
        let (zoom, left) = (self.zoom, self.left);
        let x_of = |t: f64| body.left() + t as f32 * zoom - left;
        let tick = |x: f32| ((x - body.left() + left) / zoom).max(0.0) as f64;
        let rows = ((body.height() / row).ceil() as usize).min(TRACKS);
        for i in 0..rows {
            let y = body.top() + i as f32 * row;
            let r = Rect::from_min_size(pos2(all.left(), y), vec2(names - 2.0, row - 1.0));
            p.rect_filled(r, 3.0, PANEL);
            p.text(r.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, format!("Track {}", i + 1), FontId::proportional(11.5), if self.song.muted[i] { Color32::from_gray(80) } else { DIM });
            p.circle_filled(r.right_center() - vec2(11.0, 0.0), 4.0, if self.song.muted[i] { Color32::from_gray(60) } else { GOOD });
            p.hline(body.x_range(), y + row, Stroke::new(1.0, LINE));
        }
        let c = p.with_clip_rect(Rect::from_min_max(pos2(body.left(), all.top()), all.max));
        let every = [1u32, 2, 4, 8, 16, 32].into_iter().find(|n| *n as f32 * BAR as f32 * zoom > 38.0).unwrap_or(64);
        let mut b = tick(body.left()) as u32 / BAR;
        while x_of((b * BAR) as f64) < body.right() {
            let x = x_of((b * BAR) as f64);
            c.vline(x, body.y_range(), Stroke::new(1.0, if b % 4 == 0 { Color32::from_gray(58) } else { Color32::from_gray(30) }));
            if b % every == 0 { c.text(pos2(x + 4.0, all.top() + 3.0), Align2::LEFT_TOP, (b + 1).to_string(), FontId::proportional(11.0), DIM); }
            b += 1;
        }
        for (i, k) in self.song.clips.iter().enumerate() {
            let r = Rect::from_min_max(pos2(x_of(k.start as f64), body.top() + k.track as f32 * row + 1.0), pos2(x_of(k.end() as f64) - 1.0, body.top() + (k.track + 1) as f32 * row - 1.0));
            if r.right() < body.left() || r.left() > body.right() { continue }
            let (col, name) = match &k.what { What::Pattern(n) => (color(self.song.patterns[*n].color), self.song.patterns[*n].name.clone()), What::File { path, .. } => (COLORS[3], files::name(path)) };
            let c = c.with_clip_rect(body);
            c.rect_filled(r, 4.0, col.gamma_multiply(if self.song.muted[k.track] { 0.18 } else { 0.42 }));
            if let What::Pattern(n) = &k.what {
                let pat = &self.song.patterns[*n];
                let (lo, hi) = pat.notes.iter().fold((127, 0), |a, n| (a.0.min(n.key as i32 - n.channel as i32 * 3), a.1.max(n.key as i32 - n.channel as i32 * 3)));
                let span = (hi - lo).max(6) as f32;
                let mut o = 0;
                while o < k.len && pat.len() > 0 {
                    for n in &pat.notes {
                        let t = o + n.start;
                        if t >= k.len || n.start >= pat.len() { continue }
                        let y = r.bottom() - 3.0 - (n.key as i32 - n.channel as i32 * 3 - lo) as f32 / span * (r.height() - 8.0);
                        let x = r.left() + t as f32 * zoom;
                        c.rect_filled(Rect::from_min_max(pos2(x, y - 1.5), pos2((x + (n.len as f32 * zoom).max(1.5)).min(r.right()), y)), 0.0, col.gamma_multiply(1.1));
                    }
                    o += pat.len();
                }
            } else if let What::File { path, .. } = &k.what && let Some(s) = self.samples.get(path) {
                let per = self.song.seconds(1) * s.rate as f64;
                let mut x = r.left().max(body.left());
                while x < r.right().min(body.right()) {
                    let a = ((x - r.left()) / zoom) as f64 * per;
                    let b = a + 2.0 / zoom as f64 * per;
                    let top = s.data.get(a as usize..(b as usize).min(s.data.len())).into_iter().flatten().step_by(((b - a) as usize / 24).max(1)).fold(0.0f32, |m, v| m.max(v[0].abs()));
                    c.vline(x, r.center().y - top * r.height() * 0.45..=r.center().y + top * r.height() * 0.45, Stroke::new(1.5, col));
                    x += 2.0;
                }
            }
            c.rect_stroke(r, 4.0, Stroke::new(if self.clip_chosen == Some(i) { 2.0 } else { 1.0 }, if self.clip_chosen == Some(i) { INK } else { col }), StrokeKind::Inside);
            c.with_clip_rect(r.intersect(body)).text(r.left_top() + vec2(5.0, 2.0), Align2::LEFT_TOP, name, FontId::proportional(10.5), INK);
        }
        if self.song.clips.is_empty() { c.text(body.center(), Align2::CENTER_CENTER, "Click here to put the pattern on the playlist", FontId::proportional(14.0), DIM); }
        if self.song_mode { let x = x_of(self.audio.now.at()); c.vline(x, all.y_range(), Stroke::new(1.5, ACCENT)); }
        // the mouse
        let find = |s: &Self, q: egui::Pos2| { let (t, tr) = (tick(q.x), ((q.y - body.top()) / row) as usize); s.song.clips.iter().rposition(|k| k.track == tr && (k.start as f64) <= t && t < k.end() as f64) };
        let edge = |s: &Self, i: usize, q: egui::Pos2| (x_of(s.song.clips[i].end() as f64) - q.x) < 8.0;
        if let Some(q) = resp.hover_pos() && body.contains(q) && let Some(i) = find(self, q) { ui.set_cursor_icon(if edge(self, i, q) { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::Grab }) }
        let snap = |t: f64| if ui.input(|i| i.modifiers.alt) { t.round() as i64 } else { (t / BEAT as f64).round() as i64 * BEAT as i64 };
        let press = ui.input(|i| i.pointer.press_origin());
        if resp.drag_started_by(egui::PointerButton::Primary) && let Some(q) = press && body.contains(q) && let Some(i) = find(self, q) {
            let right = edge(self, i, q);
            let mut was = self.song.clips[i].clone();
            let mut i = i;
            // with Shift a copy comes along
            if ui.input(|i| i.modifiers.shift) && !right { self.song.clips.push(was.clone()); i = self.song.clips.len() - 1; was = self.song.clips[i].clone() }
            self.clip_chosen = Some(i);
            self.drag = Drag::Clip { i, from: (tick(q.x), ((q.y - body.top()) / row) as i32), was, right };
        }
        if let (Drag::Clip { i, from, was, right }, Some(q)) = (&self.drag, resp.interact_pointer_pos()) && let Some(k) = self.song.clips.get_mut(*i) {
            let by = tick(q.x) - from.0;
            if *right { k.len = (snap(was.end() as f64 + by) - was.start as i64).max(STEP as i64) as u32 } else {
                k.start = snap(was.start as f64 + by).max(0) as u32;
                k.track = (was.track as i32 + ((q.y - body.top()) / row) as i32 - from.1).clamp(0, TRACKS as i32 - 1) as usize;
            }
        }
        if resp.drag_stopped() { self.drag = Drag::None }
        if resp.clicked() && let Some(q) = resp.interact_pointer_pos() {
            let t = ((q.y - body.top()) / row).max(0.0) as usize;
            if q.y < body.top() { self.song_mode = true; self.mode(); self.audio.say(Say::Seek((tick(q.x) / BEAT as f64).round() * BEAT as f64)) }
            else if q.x < body.left() { if t < TRACKS { self.song.muted[t] = !self.song.muted[t] } }
            else if let Some(i) = find(self, q) { self.clip_chosen = Some(i); if let What::Pattern(n) = self.song.clips[i].what { self.pick(n) } }
            else if t < TRACKS { let bar = (tick(q.x) as u32 / BAR) * BAR; self.song.clips.push(Clip { track: t, start: bar, len: self.song.patterns[self.pattern].len(), what: What::Pattern(self.pattern) }); self.clip_chosen = Some(self.song.clips.len() - 1) }
        }
        if resp.double_clicked() && let Some(q) = resp.interact_pointer_pos() && body.contains(q) && find(self, q).is_some() { self.tab = Tab::Piano }
        if resp.secondary_clicked() && let Some(q) = resp.interact_pointer_pos() && body.contains(q) && let Some(i) = find(self, q) { self.song.clips.remove(i); self.clip_chosen = None }
        if resp.hovered() {
            let (s, m, q) = ui.input(|i| (i.smooth_scroll_delta(), i.modifiers, i.pointer.hover_pos()));
            let z = ui.input(|i| i.zoom_delta());
            if z != 1.0 && let Some(q) = q { let t = tick(q.x); self.zoom = (self.zoom * z).clamp(0.01, 2.0); self.left = t as f32 * self.zoom - (q.x - body.left()) } else { self.left -= if m.shift || s.x != 0.0 { s.x + s.y } else { s.y } }
            self.left = self.left.max(0.0);
        }
    }
    fn pick(&mut self, n: usize) { if n != self.pattern { self.pattern = n; self.chosen.clear(); if !self.song_mode { self.mode() } } }

    fn pattern_bar(&mut self, ui: &mut Ui) {
        for (t, n, k) in [(Tab::Rack, "Channel rack", "F6"), (Tab::Piano, "Piano roll", "F7"), (Tab::Mixer, "Mixer", "F9")] { if tab(ui, self.tab == t, n) { self.tab = t } let _ = k; }
        ui.separator();
        let c = color(self.song.patterns[self.pattern].color);
        egui::ComboBox::from_id_salt("pattern").width(150.0).selected_text(egui::RichText::new(&self.song.patterns[self.pattern].name).color(c)).show_ui(ui, |ui| {
            for i in 0..self.song.patterns.len() { let p = &self.song.patterns[i]; if ui.selectable_label(i == self.pattern, egui::RichText::new(&p.name).color(color(p.color))).clicked() { self.pick(i) } }
        });
        if look::button(ui, Icon::Plus, 26.0, None, true, "New pattern").clicked() { let n = self.song.patterns.len(); self.song.patterns.push(Pattern { name: format!("Pattern {}", n + 1), color: (n % COLORS.len()) as u8, bars: 1, notes: vec![] }); self.pick(n) }
        if look::button(ui, Icon::Twice, 26.0, None, true, "Copy this pattern into a new one").clicked() { let n = self.song.patterns.len(); let mut p = self.song.patterns[self.pattern].clone(); (p.name, p.color) = (format!("Pattern {}", n + 1), (n % COLORS.len()) as u8); self.song.patterns.push(p); self.pick(n) }
        if look::button(ui, Icon::Trash, 26.0, None, true, "Delete this pattern").clicked() { self.song.remove_pattern(self.pattern); self.chosen.clear(); self.tidy(); self.mode() }
        let mut name = self.song.patterns[self.pattern].name.clone();
        if ui.add(egui::TextEdit::singleline(&mut name).desired_width(110.0)).changed() { self.song.patterns[self.pattern].name = name }
        let bars = &mut self.song.patterns[self.pattern].bars;
        let word = if *bars == 1 { " bar" } else { " bars" };
        ui.add(egui::DragValue::new(bars).range(1..=32).speed(0.05).suffix(word)).on_hover_text("How long the pattern is");
    }

    // ---- the channel rack: 16 steps a bar
    fn rack(&mut self, ui: &mut Ui) {
        let steps = self.song.patterns[self.pattern].len() / STEP;
        let now = if self.playing && !self.song_mode { Some(self.audio.now.at() as u32 / STEP) } else { None };
        let mut gone = None;
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
            for i in 0..self.song.channels.len() {
                ui.horizontal(|ui| {
                    let c = &mut self.song.channels[i];
                    letter(ui, &mut c.mute, "M", WARN, "Mute");
                    letter(ui, &mut c.solo, "S", GOOD, "Solo: only this one");
                    knob(ui, &mut c.pan, -1.0..=1.0, 0.0, 24.0, "", side);
                    knob(ui, &mut c.volume, 0.0..=1.25, 0.8, 24.0, "", |v| format!("Volume {}", percent(v)));
                    let (r, resp) = ui.allocate_exact_size(vec2(122.0, 28.0), Sense::click());
                    let on = self.channel == i;
                    ui.painter().rect_filled(r, 5.0, if on || resp.hovered() { HOVER } else { RAISED });
                    ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(4.0, 28.0)), CornerRadius { nw: 5, sw: 5, ne: 0, se: 0 }, color(c.color));
                    if on { ui.painter().rect_stroke(r, 5.0, Stroke::new(1.0, ACCENT), StrokeKind::Inside); }
                    ui.painter().with_clip_rect(r).text(r.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, &c.name, FontId::proportional(13.0), if c.mute { DIM } else { INK });
                    if resp.clicked() { self.channel = i; self.strip = c.strip; self.chosen.clear(); self.audio.say(Say::Press(i, MIDDLE, 0.85)); self.audio.say(Say::LetGo(i, MIDDLE)) }
                    if resp.double_clicked() { self.tab = Tab::Piano }
                    resp.on_hover_text("Click to hear it, double click for the piano roll").context_menu(|ui| {
                        if ui.button("Piano roll").clicked() { self.channel = i; self.tab = Tab::Piano }
                        for (n, every) in [("Fill every 2 steps", 2), ("Fill every 4 steps", 4), ("Fill every 8 steps", 8)] { if ui.button(n).clicked() { let p = &mut self.song.patterns[self.pattern]; for s in (0..steps).step_by(every) { if p.step(i, s).is_none() { p.toggle(i, s) } } } }
                        if ui.button("Clear the steps").clicked() { self.song.patterns[self.pattern].notes.retain(|n| n.channel != i) }
                        if ui.button("Remove the channel").clicked() { gone = Some(i) }
                    });
                    let p = &mut self.song.patterns[self.pattern];
                    // notes with other lengths or keys: a small picture of the piano roll instead of steps
                    let roll = p.notes.iter().any(|n| n.channel == i && (n.key != MIDDLE || n.len != STEP || n.start % STEP != 0));
                    let (r, resp) = ui.allocate_exact_size(vec2(steps as f32 * 24.0 + (steps / 4) as f32 * 4.0, 28.0), Sense::click_and_drag());
                    let x = |s: u32| r.left() + s as f32 * 24.0 + (s / 4) as f32 * 4.0;
                    if roll {
                        ui.painter().rect_filled(r, 4.0, RAISED);
                        let (lo, hi) = p.notes.iter().filter(|n| n.channel == i).fold((127u8, 0u8), |a, n| (a.0.min(n.key), a.1.max(n.key)));
                        let w = r.width() / (steps * STEP) as f32;
                        for n in p.notes.iter().filter(|n| n.channel == i && n.start < steps * STEP) { let y = r.bottom() - 5.0 - (n.key - lo) as f32 / (hi - lo).max(1) as f32 * 18.0; ui.painter().rect_filled(Rect::from_min_size(pos2(r.left() + n.start as f32 * w, y - 1.5), vec2((n.len as f32 * w - 1.0).max(2.0), 3.0)), 1.0, color(self.song.channels[i].color)); }
                        if let Some(s) = now { ui.painter().vline(r.left() + s as f32 * STEP as f32 * w, r.y_range(), Stroke::new(1.5, ACCENT)); }
                        if resp.clicked() { self.channel = i; self.tab = Tab::Piano; self.chosen.clear() }
                    } else {
                        for s in 0..steps {
                            let b = Rect::from_min_size(pos2(x(s), r.top()), vec2(21.0, 28.0));
                            let n = p.step(i, s);
                            let col = if let Some(n) = n { color(self.song.channels[i].color).gamma_multiply(0.45 + p.notes[n].loud * 0.55) } else if s / 4 % 2 == 0 { Color32::from_gray(44) } else { Color32::from_gray(32) };
                            ui.painter().rect_filled(b, 4.0, col);
                            if now == Some(s) { ui.painter().rect_stroke(b, 4.0, Stroke::new(2.0, ACCENT), StrokeKind::Inside); }
                        }
                        // left puts steps in, right takes them out, also while dragging; the wheel makes one louder
                        let at = |q: egui::Pos2| (0..steps).find(|s| q.x >= x(*s) - 1.5 && q.x < x(*s) + 22.5);
                        let id = resp.id.with("on");
                        let (down, right) = ui.input(|i| (i.pointer.any_pressed(), i.pointer.secondary_down() || i.pointer.secondary_released()));
                        if let Some(q) = resp.interact_pointer_pos() && r.contains(q) && let Some(s) = at(q) && (resp.is_pointer_button_down_on() || right || down && resp.clicked()) {
                            let there = p.step(i, s).is_some();
                            if down { ui.data_mut(|d| d.insert_temp(id, !there && !right)); }
                            let want: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false);
                            if there != want { p.toggle(i, s) }
                        }
                        if let Some(q) = resp.hover_pos() && let Some(s) = at(q) && let Some(n) = p.step(i, s) { let d = ui.input(|i| if i.modifiers.alt { i.smooth_scroll_delta().y } else { 0.0 }); p.notes[n].loud = (p.notes[n].loud + d / 400.0).clamp(0.1, 1.0) }
                    }
                });
            }
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Click a sound on the left to add a channel. Right-click a channel for more. Alt + wheel on a step: louder or softer.").color(DIM).small());
        });
        if let Some(i) = gone { self.song.remove_channel(i); self.tidy() }
    }

    // ---- the piano roll
    fn piano(&mut self, ui: &mut Ui) {
        let all = ui.available_rect_before_wrap();
        let (kw, ruler, foot, h) = (54.0, 18.0, 54.0, 14.0);
        let body = Rect::from_min_max(all.min + vec2(kw, ruler), all.max - vec2(0.0, foot));
        let resp = ui.allocate_rect(all, Sense::click_and_drag());
        let p = ui.painter().with_clip_rect(all);
        p.rect_filled(all, 0.0, BACK);
        let (zoom, left, top) = (self.p_zoom, self.p_left, self.p_top);
        let x_of = |t: f64| body.left() + t as f32 * zoom - left;
        let y_of = |k: f32| body.top() + (top - k) * h;
        let tick = |x: f32| ((x - body.left() + left) / zoom).max(0.0) as f64;
        let key = |y: f32| (top - (y - body.top()) / h).ceil() as i32;
        let len = self.song.patterns[self.pattern].len();
        let grid = if ui.input(|i| i.modifiers.alt) { 1 } else { STEP };
        let c = p.with_clip_rect(body);
        let (lo, hi) = (key(body.bottom()).clamp(0, 127), key(body.top()).clamp(0, 127));
        for k in lo..=hi {
            let r = Rect::from_min_size(pos2(all.left(), y_of(k as f32)), vec2(all.width(), h));
            c.rect_filled(r, 0.0, if black(k as u8) { Color32::from_gray(15) } else { Color32::from_gray(23) });
            c.hline(body.x_range(), r.bottom(), Stroke::new(1.0, if k % 12 == 0 { Color32::from_gray(52) } else { Color32::from_gray(28) }));
            let kr = Rect::from_min_size(r.min, vec2(kw - 2.0, h - 1.0));
            let on = self.piano_key == Some(k as u8) || self.held.values().any(|x| x.1 == k as u8);
            let q = p.with_clip_rect(Rect::from_min_max(pos2(all.left(), body.top()), pos2(body.left(), body.bottom())));
            q.rect_filled(kr, 2.0, if on && !black(k as u8) { ACCENT } else { Color32::from_gray(205) });
            if black(k as u8) { q.rect_filled(Rect::from_min_size(r.min, vec2(kw * 0.62, h - 1.0)), 2.0, if on { ACCENT } else { Color32::from_gray(12) }); }
            if k % 12 == 0 { q.text(kr.right_center() - vec2(5.0, 0.0), Align2::RIGHT_CENTER, key_name(k as u8), FontId::proportional(10.0), BACK); }
        }
        let mut s = tick(body.left()) as u32 / STEP;
        while x_of((s * STEP) as f64) < body.right() {
            let x = x_of((s * STEP) as f64);
            c.vline(x, body.y_range(), Stroke::new(1.0, if s % 16 == 0 { Color32::from_gray(95) } else if s % 4 == 0 { Color32::from_gray(56) } else { Color32::from_gray(33) }));
            if s % 16 == 0 { p.with_clip_rect(Rect::from_min_max(pos2(body.left(), all.top()), all.max)).text(pos2(x + 3.0, all.top() + 2.0), Align2::LEFT_TOP, (s / 16 + 1).to_string(), FontId::proportional(11.0), DIM); }
            s += 1;
        }
        let end = x_of(len as f64);
        c.rect_filled(Rect::from_min_max(pos2(end.max(body.left()), body.top()), body.max), 0.0, Color32::from_black_alpha(130));
        let area = Rect::from_min_max(pos2(body.left(), body.bottom() + 3.0), all.max);
        p.rect_filled(area, 0.0, PANEL);
        p.text(pos2(all.left() + 4.0, area.center().y), Align2::LEFT_CENTER, "Loudness", FontId::proportional(10.0), DIM);
        let v = p.with_clip_rect(area);
        let note = |n: &Note| Rect::from_min_max(pos2(x_of(n.start as f64), y_of(n.key as f32) + 0.5), pos2(x_of((n.start + n.len) as f64) - 0.5, y_of(n.key as f32) + h - 1.5));
        for (i, n) in self.song.patterns[self.pattern].notes.iter().enumerate() {
            let mine = n.channel == self.channel;
            let col = color(self.song.channels[n.channel].color);
            let r = note(n);
            if !mine { c.rect_filled(r, 2.0, col.gamma_multiply(0.18)); continue }
            let on = self.chosen.contains(&i);
            c.rect_filled(r, 3.0, col.gamma_multiply(0.5 + n.loud * 0.5));
            if on { c.rect_stroke(r, 3.0, Stroke::new(1.5, INK), StrokeKind::Inside); }
            if r.width() > 26.0 { c.with_clip_rect(r.intersect(body)).text(r.left_center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, key_name(n.key), FontId::proportional(10.0), BACK); }
            let y = area.bottom() - 2.0 - n.loud * (area.height() - 8.0);
            v.vline(r.left() + 2.0, y..=area.bottom(), Stroke::new(if on { 4.0 } else { 2.5 }, col));
            v.circle_filled(pos2(r.left() + 2.0, y), 3.0, col);
        }
        if self.playing {
            let at = if self.song_mode { let t = self.audio.now.at(); self.song.clips.iter().find(|k| k.what == What::Pattern(self.pattern) && (k.start as f64) <= t && t < k.end() as f64).map(|k| (t - k.start as f64) % len as f64) } else { Some(self.audio.now.at()) };
            if let Some(t) = at { c.vline(x_of(t), body.y_range(), Stroke::new(1.5, ACCENT)); }
        }
        if self.song.channels.is_empty() { return }
        // ---- the mouse
        let find = |s: &Self, q: egui::Pos2| { let k = key(q.y); s.song.patterns[s.pattern].notes.iter().rposition(|n| n.channel == s.channel && n.key as i32 == k && note(n).expand2(vec2(1.0, 0.0)).x_range().contains(q.x)) };
        let press = ui.input(|i| i.pointer.press_origin());
        let hover = resp.hover_pos();
        if let Some(q) = hover && body.contains(q) && let Some(i) = find(self, q) { let r = note(&self.song.patterns[self.pattern].notes[i]); ui.set_cursor_icon(if r.right() - q.x < 7.0_f32.min(r.width() / 3.0) { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::Grab }) }
        let started = ui.input(|i| i.pointer.primary_pressed()) && hover.is_some();
        if started && let Some(q) = press {
            if body.contains(q) {
                let (m, k) = (ui.input(|i| i.modifiers), key(q.y).clamp(0, 127) as u8);
                if m.command { self.drag = Drag::Box(q); if !m.shift { self.chosen.clear() } } else {
                    let i = find(self, q).unwrap_or_else(|| {
                        let start = tick(q.x) as u32 / grid * grid;
                        let pat = &mut self.song.patterns[self.pattern];
                        pat.notes.push(Note { channel: self.channel, start: start.min(32 * BAR - 1), len: self.note_len, key: k, loud: 0.8 });
                        pat.bars = pat.bars.max((start + 1).div_ceil(BAR)).min(32);
                        pat.notes.len() - 1
                    });
                    if !self.chosen.contains(&i) { if !m.shift { self.chosen.clear() } self.chosen.push(i) }
                    let notes = &self.song.patterns[self.pattern].notes;
                    let r = note(&notes[i]);
                    self.audio.say(Say::Press(self.channel, notes[i].key, notes[i].loud));
                    self.piano_key = Some(notes[i].key);
                    self.drag = Drag::Note { was: self.chosen.iter().map(|j| notes[*j]).collect(), list: self.chosen.clone(), from: (tick(q.x), k as i32), right: r.right() - q.x < 7.0_f32.min(r.width() / 3.0) && r.width() > 8.0 && notes[i].len > 1 && r.x_range().contains(q.x) };
                }
            } else if q.x < body.left() && q.y > body.top() && q.y < body.bottom() { let k = key(q.y).clamp(0, 127) as u8; self.audio.say(Say::Press(self.channel, k, 0.85)); self.piano_key = Some(k) }
        }
        let now = ui.input(|i| i.pointer.interact_pos());
        if let (Drag::Note { list, from, was, right }, Some(q)) = (&self.drag, now) && ui.input(|i| i.pointer.primary_down()) {
            let (by, up) = (((tick(q.x) - from.0) / grid as f64).round() as i64 * grid as i64, key(q.y).clamp(0, 127) - from.1);
            let low = was.iter().map(|n| n.start).min().unwrap_or(0) as i64;
            let first = was.last().copied();
            for (i, w) in list.iter().zip(was) {
                let n = &mut self.song.patterns[self.pattern].notes[*i];
                if *right { n.len = (w.len as i64 + by).max(grid.min(w.len) as i64) as u32 } else { n.start = (w.start as i64 + by.max(-low)).min(32 * BAR as i64 - 1) as u32; n.key = (w.key as i32 + up).clamp(0, 127) as u8 }
            }
            if *right && let Some(i) = list.last() { self.note_len = self.song.patterns[self.pattern].notes[*i].len }
            // moved to another key: it sounds there
            if let (Some(w), Some(old)) = (first, self.piano_key) && !*right { let k = (w.key as i32 + up).clamp(0, 127) as u8; if k != old { self.audio.say(Say::LetGo(self.channel, old)); self.audio.say(Say::Press(self.channel, k, 0.8)); self.piano_key = Some(k) } }
        }
        if let (Drag::Box(a), Some(b)) = (&self.drag, now) {
            let r = Rect::from_two_pos(*a, b);
            c.rect(r, 0.0, ACCENT.gamma_multiply(0.1), Stroke::new(1.0, ACCENT), StrokeKind::Inside);
            self.chosen = self.song.patterns[self.pattern].notes.iter().enumerate().filter(|(_, n)| n.channel == self.channel && note(n).intersects(r)).map(|x| x.0).collect();
        }
        if ui.input(|i| i.pointer.any_released()) { if let Some(k) = self.piano_key.take() { self.audio.say(Say::LetGo(self.channel, k)) } self.drag = Drag::None }
        // right takes notes out, also while dragging
        if ui.input(|i| i.pointer.secondary_down() || i.pointer.secondary_released()) && let Some(q) = hover && body.contains(q) && let Some(i) = find(self, q) { self.song.patterns[self.pattern].notes.remove(i); self.chosen.clear() }
        // the loudness below
        if ui.input(|i| i.pointer.primary_down()) && press.is_some_and(|q| area.contains(q)) && let Some(q) = now {
            let l = (1.0 - (q.y - area.top() - 4.0) / (area.height() - 8.0)).clamp(0.05, 1.0);
            let near = self.song.patterns[self.pattern].notes.iter().filter(|n| n.channel == self.channel).map(|n| (x_of(n.start as f64) + 2.0 - q.x).abs()).fold(9.0, f32::min);
            for n in self.song.patterns[self.pattern].notes.iter_mut().filter(|n| n.channel == self.channel) { if (x_of(n.start as f64) + 2.0 - q.x).abs() <= near { n.loud = l } }
        }
        if resp.hovered() {
            let (s, m, z) = ui.input(|i| (i.smooth_scroll_delta(), i.modifiers, i.zoom_delta()));
            if z != 1.0 && let Some(q) = hover { let t = tick(q.x); self.p_zoom = (self.p_zoom * z).clamp(0.1, 8.0); self.p_left = t as f32 * self.p_zoom - (q.x - body.left()) } else if m.shift { self.p_left -= s.x + s.y } else { self.p_top += s.y / h; self.p_left -= s.x }
            self.p_left = self.p_left.max(0.0);
            self.p_top = self.p_top.clamp((body.height() / h).min(127.0), 127.0);
        }
    }

    // ---- the mixer
    fn mixer(&mut self, ui: &mut Ui) {
        let h = ui.available_height();
        egui::ScrollArea::horizontal().auto_shrink(false).show(ui, |ui| ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 5.0);
            for i in 0..self.song.strips.len() {
                let (r, resp) = ui.allocate_exact_size(vec2(70.0, h - 6.0), Sense::click());
                if resp.clicked() { self.strip = i }
                let on = self.strip == i;
                ui.painter().rect_filled(r, 6.0, if on { RAISED } else { PANEL });
                ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0, if on { ACCENT } else { LINE }), StrokeKind::Inside);
                let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(5.0)).layout(egui::Layout::top_down(egui::Align::Center)));
                let s = &mut self.song.strips[i];
                ui.add(egui::Label::new(egui::RichText::new(&s.name).size(11.5).color(if i == 0 { ACCENT } else { INK })).truncate());
                knob(&mut ui, &mut s.pan, -1.0..=1.0, 0.0, 26.0, "", side);
                ui.horizontal(|ui| { ui.add_space(8.0); letter(ui, &mut s.mute, "M", WARN, "Mute"); if i > 0 { letter(ui, &mut s.solo, "S", GOOD, "Solo") } });
                ui.label(egui::RichText::new(if s.fx.is_empty() { " ".into() } else { format!("{} FX", s.fx.len()) }).size(10.5).color(DIM));
                let (f, fr) = ui.allocate_exact_size(vec2(58.0, (ui.available_height() - 18.0).max(40.0)), Sense::click_and_drag());
                for k in 0..2 { meter(ui.painter(), Rect::from_min_max(pos2(f.left() + 4.0 + k as f32 * 9.0, f.top()), pos2(f.left() + 11.0 + k as f32 * 9.0, f.bottom())), self.meters[i][k], true) }
                // the fader: 0 dB at three quarters
                let place = |v: f32| f.bottom() - 6.0 - (v / 1.6).min(1.0).powf(0.5) * (f.height() - 12.0);
                if fr.dragged() && let Some(q) = fr.interact_pointer_pos() { s.volume = (((f.bottom() - 6.0 - q.y) / (f.height() - 12.0)).clamp(0.0, 1.0).powi(2) * 1.6 * 100.0).round() / 100.0 }
                if fr.double_clicked() { s.volume = 1.0 }
                ui.painter().vline(f.right() - 14.0, f.y_range(), Stroke::new(3.0, BACK));
                ui.painter().hline(f.right() - 24.0..=f.right() - 4.0, place(1.0), Stroke::new(1.0, DIM));
                ui.painter().rect_filled(Rect::from_center_size(pos2(f.right() - 14.0, place(s.volume)), vec2(22.0, 12.0)), 3.0, if fr.hovered() || fr.dragged() { ACCENT } else { INK });
                ui.label(egui::RichText::new(decibel(s.volume)).size(10.0).color(DIM));
            }
        }));
    }

    // ---- on the right: the sound of the channel, or the effects of the mixer track
    fn details(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if self.tab == Tab::Mixer { self.effects(ui); return }
            let names: Vec<String> = self.song.strips.iter().map(|s| s.name.clone()).collect();
            let Some(c) = self.song.channels.get_mut(self.channel) else { ui.label("Add a sound on the left."); return };
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(" ").fill(color(c.color)).min_size(vec2(22.0, 22.0))).on_hover_text("Another color").clicked() { c.color = (c.color + 1) % COLORS.len() as u8 }
                ui.add(egui::TextEdit::singleline(&mut c.name).desired_width(ui.available_width()));
            });
            ui.horizontal(|ui| {
                knob(ui, &mut c.volume, 0.0..=1.25, 0.8, 32.0, "Volume", percent);
                knob(ui, &mut c.pan, -1.0..=1.0, 0.0, 32.0, "Side", side);
                knob(ui, &mut c.pitch, -24.0..=24.0, 0.0, 32.0, "Pitch", |v| format!("{v:+.1} half tones"));
            });
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Goes to").color(DIM));
                egui::ComboBox::from_id_salt("strip").width(130.0).selected_text(&names[c.strip]).show_ui(ui, |ui| for (i, n) in names.iter().enumerate() { ui.selectable_value(&mut c.strip, i, n); });
            });
            ui.separator();
            match &mut c.sound {
                Sound::Drum(d) => { ui.label(egui::RichText::new("Drum").color(DIM)); ui.horizontal_wrapped(|ui| for (k, n) in Drum::ALL { ui.selectable_value(d, k, n); }); }
                Sound::Sample { path, whole } => {
                    ui.add(egui::Label::new(egui::RichText::new(path.as_str()).small().color(DIM)).wrap());
                    ui.checkbox(whole, "Always play to the end");
                    if !self.samples.contains_key(path) { ui.colored_label(BAD, "This file is not there."); }
                }
                Sound::Synth(s) => {
                    ui.horizontal_wrapped(|ui| { ui.label(egui::RichText::new("Start from").color(DIM)); for (n, r) in Synth::ready() { if ui.small_button(n).clicked() { *s = r } } });
                    let waves = |ui: &mut Ui, w: &mut Wave| { ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 3.0; for (k, n) in [(Wave::Saw, "Saw"), (Wave::Square, "Square"), (Wave::Triangle, "Tri"), (Wave::Sine, "Sine"), (Wave::Noise, "Noise")] { ui.selectable_value(w, k, egui::RichText::new(n).size(12.0)); } }); };
                    waves(ui, &mut s.wave);
                    ui.horizontal(|ui| { let mut v = s.voices as f32; knob(ui, &mut v, 1.0..=7.0, 1.0, 32.0, "Voices", |v| format!("{v:.0}")); s.voices = v.round() as u8; knob(ui, &mut s.detune, 0.0..=1.0, 0.15, 32.0, "Detune", percent); knob(ui, &mut s.glide, 0.0..=0.5, 0.0, 32.0, "Glide", seconds); });
                    ui.label(egui::RichText::new("Second wave").color(DIM));
                    waves(ui, &mut s.second);
                    ui.horizontal(|ui| { knob(ui, &mut s.blend, 0.0..=1.0, 0.0, 32.0, "Blend", percent); knob(ui, &mut s.apart, -24.0..=24.0, 0.0, 32.0, "Tune", |v| format!("{v:+.0} half tones")); s.apart = s.apart.round() });
                    ui.label(egui::RichText::new("Filter").color(DIM));
                    ui.horizontal(|ui| { knob(ui, &mut s.cutoff, 0.0..=1.0, 0.7, 32.0, "Cutoff", |v| format!("{:.0} Hz", crate::voice::cut(v))); knob(ui, &mut s.sharp, 0.0..=0.95, 0.15, 32.0, "Sharp", percent); knob(ui, &mut s.opens, 0.0..=1.0, 0.2, 32.0, "Opens", percent); });
                    ui.label(egui::RichText::new("Loudness over time").color(DIM));
                    ui.horizontal(|ui| { knob(ui, &mut s.attack, 0.001..=2.0, 0.004, 32.0, "Attack", seconds); knob(ui, &mut s.decay, 0.01..=3.0, 0.25, 32.0, "Decay", seconds); });
                    ui.horizontal(|ui| { knob(ui, &mut s.sustain, 0.0..=1.0, 0.6, 32.0, "Sustain", percent); knob(ui, &mut s.release, 0.01..=3.0, 0.15, 32.0, "Release", seconds); });
                }
            }
        });
    }
    fn effects(&mut self, ui: &mut Ui) {
        let s = &mut self.song.strips[self.strip];
        ui.add(egui::TextEdit::singleline(&mut s.name).desired_width(ui.available_width()));
        ui.menu_button("Add an effect", |ui| for (n, f) in Fx::all() { if ui.button(n).clicked() && s.fx.len() < 10 { s.fx.push(f) } });
        if s.fx.is_empty() { ui.label(egui::RichText::new("No effects yet.").color(DIM)); }
        let (mut gone, mut up) = (None, None);
        for (i, f) in s.fx.iter_mut().enumerate() {
            egui::Frame::new().fill(RAISED).corner_radius(6.0).inner_margin(8.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.strong(f.name());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if look::button(ui, Icon::Trash, 22.0, None, true, "Remove").clicked() { gone = Some(i) } if i > 0 && ui.small_button("Up").clicked() { up = Some(i) } });
                });
                let db = |v: f32| format!("{v:+.1} dB");
                ui.horizontal(|ui| match f {
                    Fx::Eq { low, mid, high } => for (v, n) in [(low, "Low"), (mid, "Middle"), (high, "High")] { knob(ui, v, -18.0..=18.0, 0.0, 34.0, n, db); },
                    Fx::Filter { at, sharp } => { knob(ui, at, -1.0..=1.0, 0.0, 34.0, "Filter", |v| if v < -0.01 { format!("Takes the high away, {}", percent(-v)) } else if v > 0.01 { format!("Takes the low away, {}", percent(v)) } else { "Off".into() }); knob(ui, sharp, 0.0..=1.0, 0.2, 34.0, "Sharp", percent); }
                    Fx::Drive { amount } => { knob(ui, amount, 0.0..=1.0, 0.3, 34.0, "Drive", percent); }
                    Fx::Press { from, ratio, more } => { knob(ui, from, -48.0..=0.0, -18.0, 34.0, "From", db); knob(ui, ratio, 1.0..=20.0, 4.0, 34.0, "Ratio", |v| format!("{v:.1} : 1")); knob(ui, more, 0.0..=24.0, 4.0, 34.0, "Louder", db); }
                    Fx::Pump { amount } => { knob(ui, amount, 0.0..=1.0, 0.6, 34.0, "Depth", percent); }
                    Fx::Echo { beats, again, mix } => { knob(ui, beats, 0.25..=2.0, 0.75, 34.0, "Time", |v| format!("{v} beats")); *beats = (*beats * 4.0).round() / 4.0; knob(ui, again, 0.0..=0.9, 0.4, 34.0, "Again", percent); knob(ui, mix, 0.0..=1.0, 0.3, 34.0, "Mix", percent); }
                    Fx::Room { size, mix } => { knob(ui, size, 0.0..=1.0, 0.6, 34.0, "Size", percent); knob(ui, mix, 0.0..=1.0, 0.25, 34.0, "Mix", percent); }
                });
            });
        }
        if let Some(i) = up { s.fx.swap(i, i - 1) }
        if let Some(i) = gone { s.fx.remove(i); }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.hear(&ctx);
        self.keys(&ctx);
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        for p in dropped { if p.extension().is_some_and(|e| e == "fbeat") { self.want(&ctx, Want::Open(p)) } else if files::is_sound(&p) { self.add_file(&p) } else { self.says = "Drop sound files (WAV, MP3, FLAC, OGG) or songs (.fbeat).".into() } }
        let frame = |c: Color32, m: i8| egui::Frame::new().fill(c).inner_margin(m);
        egui::Panel::top("top").exact_size(50.0).frame(frame(PANEL, 7)).show(ui, |ui| self.top(ui));
        egui::Panel::left("sounds").default_size(180.0).size_range(130.0..=340.0).frame(frame(PANEL, 8)).show(ui, |ui| self.sounds(ui));
        egui::Panel::right("details").default_size(232.0).size_range(210.0..=360.0).frame(frame(PANEL, 10)).show(ui, |ui| self.details(ui));
        let h = ui.available_height();
        egui::Panel::bottom("below").resizable(true).default_size(h * 0.55).size_range(160.0..=h - 90.0).frame(frame(PANEL, 6)).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| self.pattern_bar(ui));
            match self.tab { Tab::Rack => self.rack(ui), Tab::Piano => self.piano(ui), Tab::Mixer => self.mixer(ui) }
        });
        egui::CentralPanel::default().frame(frame(BACK, 0)).show(ui, |ui| self.playlist(ui));
        self.about(&ctx);
        self.close(&ctx);
        self.copy(&ctx);
        self.pass_on(&ctx);
        // the picture only moves while something sounds
        if self.playing || self.meters.iter().flatten().any(|m| *m > 0.001) { ctx.request_repaint_after(std::time::Duration::from_millis(16)) }
    }
    /// A copy every 10 seconds while there is something that is not saved
    fn copy(&mut self, ctx: &egui::Context) {
        let Some(k) = &mut self.keep else { return };
        let now = ctx.input(|i| i.time);
        let want = if *self.saved == self.song { None } else { Some(&self.kept) };
        match want {
            None if *self.kept_copy.0 != Song::default() => { k.write(""); self.kept_copy = (Arc::new(Song::default()), now) }
            Some(s) if !Arc::ptr_eq(s, &self.kept_copy.0) => { if now - self.kept_copy.1 >= 10.0 || now < 1.0 { k.write(&s.save()); self.kept_copy = (s.clone(), now) } else { ctx.request_repaint_after(std::time::Duration::from_secs(3)) } }
            _ => {}
        }
    }
    fn about(&mut self, ctx: &egui::Context) {
        if self.may_update.is_none() && update::own().is_some() {
            egui::Window::new("Allow automatic updates?").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                ui.label("Floppa Beats then looks for a new version at every start and installs it.");
                ui.label("You can change it later under File, About and updates.");
                ui.horizontal(|ui| for (yes, n) in [(true, "Yes"), (false, "No")] { if ui.button(n).clicked() { self.may_update = Some(yes); update::allow(yes); if yes { self.look_for_updates(ctx, false) } } });
            });
        }
        let mut open = self.about;
        egui::Window::new("Floppa Beats").open(&mut open).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
            ui.label(format!("Version {}", update::VERSION));
            ui.label("Free and open source (MIT). Your songs stay on this PC.");
            ui.hyperlink_to("floppabeats.pages.dev", "https://floppabeats.pages.dev/");
            ui.separator();
            if update::own().is_none() { ui.label("Your system keeps it up to date."); return }
            let mut on = self.may_update == Some(true);
            if ui.checkbox(&mut on, "Update automatically").changed() { self.may_update = Some(on); update::allow(on) }
            ui.horizontal(|ui| {
                if ui.button("Check for updates").clicked() { self.says = "Looking for a new version".into(); self.look_for_updates(ctx, true) }
                if let Some(i) = self.newer.clone() && look::main_button(ui, &format!("Install {}", i.version), true).clicked() { self.says = "Downloading the new version".into(); let (to, c) = (self.to.clone(), ctx.clone()); update::install(i, move |n| { let _ = to.send(Heard::Update(n)); c.request_repaint() }) }
            });
            if let Some(i) = &self.newer { ui.label(&i.notes); }
            ui.label(egui::RichText::new(&self.says).color(DIM));
        });
        self.about = open;
    }
    /// Does it, or asks first when the song has changes that are not saved
    fn want(&mut self, ctx: &egui::Context, w: Want) { if *self.saved == self.song { self.act(ctx, w) } else { self.waits = Some(w) } }
    fn act(&mut self, ctx: &egui::Context, w: Want) {
        match w {
            Want::Close => { self.leaving = true; ctx.send_viewport_cmd(egui::ViewportCommand::Close) }
            Want::New => { self.fresh(Song::default()); self.file = None; self.song_mode = false; self.mode() }
            Want::Open(p) => self.open(p),
        }
    }
    fn go_on(&mut self, ctx: &egui::Context) { if *self.saved == self.song && let Some(w) = self.after.take() { self.act(ctx, w) } }
    fn close(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && *self.saved != self.song && !self.leaving { ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose); self.waits = Some(Want::Close) }
        let Some(w) = self.waits.clone() else { return };
        egui::Window::new("Save the song?").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
            ui.label("It has changes that are not saved yet.");
            ui.horizontal(|ui| {
                if look::main_button(ui, "Save", true).clicked() { self.waits = None; self.after = Some(w.clone()); self.save_or_ask(ctx); self.go_on(ctx) }
                if ui.button("Don't save").clicked() { self.waits = None; self.after = None; self.act(ctx, w) }
                if ui.button("Cancel").clicked() { self.waits = None; self.after = None }
            });
        });
    }
}

/// A normal end needs no copy; after a crash it stays for the next start
impl Drop for App { fn drop(&mut self) { if !std::thread::panicking() && let Some(k) = self.keep.take() { k.done() } } }

fn meter(p: &egui::Painter, r: Rect, v: f32, up: bool) {
    p.rect_filled(r, 2.0, BACK);
    // from -48 dB on
    let k = ((20.0 * v.max(1e-6).log10() + 48.0) / 48.0).clamp(0.0, 1.0);
    if k <= 0.0 { return }
    let col = if v > look::TOO_LOUD { BAD } else if v > look::LOUD { WARN } else { GOOD };
    p.rect_filled(if up { Rect::from_min_max(pos2(r.left(), r.bottom() - k * r.height()), r.max) } else { Rect::from_min_size(r.min, vec2(k * r.width(), r.height())) }, 2.0, col);
}

impl eframe::App for App { fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) { self.show(ui) } }
#[cfg(target_os = "linux")]
pub struct Still(pub App);
#[cfg(target_os = "linux")]
impl floppa_window::App for Still { fn ui(&mut self, ui: &mut Ui) { self.0.show(ui) } }

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput};

    struct Desk { ctx: egui::Context, app: App, t: f64 }
    impl Desk {
        fn new() -> Desk { let ctx = egui::Context::default(); let app = App::new(&ctx, None, false); let mut d = Desk { ctx, app, t: 0.0 }; d.send(vec![]); d.send(vec![]); d }
        fn send(&mut self, events: Vec<Event>) {
            self.t += 0.05;
            let i = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 860.0))), time: Some(self.t), events, focused: true, ..Default::default() };
            let (ctx, app) = (self.ctx.clone(), &mut self.app);
            let _ = ctx.run_ui(i, |ui| app.show(ui));
        }
        fn button(&mut self, p: Pos2, b: PointerButton, pressed: bool) { self.send(vec![Event::PointerMoved(p), Event::PointerButton { pos: p, button: b, pressed, modifiers: Modifiers::NONE }]) }
        fn click(&mut self, x: f32, y: f32, b: PointerButton) { let p = pos2(x, y); self.send(vec![Event::PointerMoved(p)]); self.button(p, b, true); self.button(p, b, false); self.send(vec![]); self.t += 1.0 }
        fn drag(&mut self, a: (f32, f32), b: (f32, f32)) {
            self.send(vec![Event::PointerMoved(pos2(a.0, a.1))]);
            self.button(pos2(a.0, a.1), PointerButton::Primary, true);
            for i in 1..=5 { let k = i as f32 / 5.0; self.send(vec![Event::PointerMoved(pos2(a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k))]) }
            self.button(pos2(b.0, b.1), PointerButton::Primary, false);
            self.send(vec![]);
            self.t += 1.0;
        }
        fn key(&mut self, key: Key, modifiers: Modifiers) { for pressed in [true, false] { self.send(vec![Event::ModifiersChanged(modifiers), Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers }]) } self.send(vec![Event::ModifiersChanged(Modifiers::NONE)]) }
        fn notes(&self) -> &Vec<Note> { &self.app.song.patterns[self.app.pattern].notes }
    }
    const L: PointerButton = PointerButton::Primary;
    const R: PointerButton = PointerButton::Secondary;

    #[test]
    fn steps_go_in_and_out() {
        let mut d = Desk::new();
        d.click(437.0, 471.0, L);
        assert_eq!(d.notes().len(), 1, "a click sets a step");
        d.drag((437.0, 503.0), (557.0, 503.0));
        assert_eq!(d.notes().iter().filter(|n| n.channel == 1).count(), 6, "dragging sets a row of steps");
        // a tap: down and up in the same picture
        for (b, n) in [(R, 0), (L, 1), (R, 0)] {
            let p = pos2(437.0, 471.0);
            d.send(vec![Event::PointerMoved(p)]);
            d.send([true, false].map(|pressed| Event::PointerButton { pos: p, button: b, pressed, modifiers: Modifiers::NONE }).to_vec());
            d.send(vec![]);
            d.t += 1.0;
            assert_eq!(d.notes().iter().filter(|n| n.channel == 0).count(), n, "a tap with {b:?}");
        }
        d.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(d.notes().iter().filter(|n| n.channel == 0).count(), 1, "undo brings it back");
        d.key(Key::Y, Modifiers::COMMAND);
        assert_eq!(d.notes().iter().filter(|n| n.channel == 0).count(), 0);
    }
    #[test]
    fn the_piano_roll() {
        let mut d = Desk::new();
        d.app.channel = 4;
        d.app.tab = Tab::Piano;
        d.send(vec![]);
        d.click(400.0, 600.0, L);
        let n = d.notes()[0];
        assert_eq!((d.notes().len(), n.channel, n.len, n.start % STEP), (1, 4, STEP * 2, 0));
        d.drag((405.0, 600.0), (405.0 + 0.9 * BEAT as f32, 600.0 - 28.0));
        let m = d.notes()[0];
        assert_eq!((d.notes().len(), m.start, m.key), (1, n.start + BEAT, n.key + 2), "dragging moves it");
        d.key(Key::B, Modifiers::COMMAND);
        assert_eq!((d.notes().len(), d.notes()[1].start), (2, m.start + BEAT), "Ctrl+B doubles it");
        d.key(Key::Delete, Modifiers::NONE);
        assert_eq!(d.notes().len(), 1, "Delete takes only the chosen one");
    }
    #[test]
    fn the_playlist() {
        let mut d = Desk::new();
        d.click(300.0, 85.0, L);
        assert_eq!(d.app.song.clips.len(), 1);
        let (x, len) = (d.app.zoom * BAR as f32, d.app.song.clips[0].len);
        d.drag((300.0, 85.0), (300.0 + x * 2.0, 85.0 + 26.0));
        assert_eq!((d.app.song.clips.len(), d.app.song.clips[0].start, d.app.song.clips[0].track, d.app.song.clips[0].len), (1, BAR * 2, 1, len));
        let end = 276.0 + d.app.song.clips[0].end() as f32 * d.app.zoom - 3.0;
        d.drag((end, 111.0), (end + x, 111.0));
        assert_eq!(d.app.song.clips[0].len, len + BAR, "its right edge makes it longer");
        d.click(320.0 + x * 2.0, 111.0, R);
        assert_eq!(d.app.song.clips.len(), 0);
    }
    #[test]
    fn nothing_is_lost_without_asking() {
        let mut d = Desk::new();
        d.click(437.0, 471.0, L);
        let ctx = d.ctx.clone();
        d.app.want(&ctx, Want::New);
        d.send(vec![]);
        assert_eq!(d.notes().len(), 1, "it asks first");
        assert!(d.app.waits.is_some());
        let p = std::env::temp_dir().join(format!("beats-{}.fbeat", std::process::id()));
        d.app.after = d.app.waits.take();
        d.app.save(p.clone());
        d.app.go_on(&ctx);
        assert_eq!(d.notes().len(), 0, "saved, so the new song may come");
        d.app.want(&ctx, Want::Open(p.clone()));
        assert_eq!(d.notes().len(), 1, "and it opens again");
        std::fs::remove_file(p).unwrap();
    }
    #[test]
    fn everything_can_be_drawn() {
        let mut d = Desk::new();
        for i in 0..40 { d.app.add_channel(&format!("Sound {i}"), Sound::Synth(Synth::ready()[i % 6].1.clone())) }
        d.app.song.strips[1].fx = Fx::all().into_iter().map(|x| x.1).collect();
        for t in [Tab::Rack, Tab::Piano, Tab::Mixer] { for s in 0..3 { d.app.tab = t; d.app.strip = s; d.app.song.patterns[0].bars = 1 + s as u32 * 15; d.send(vec![]) } }
        d.app.song.remove_channel(0);
        d.app.tidy();
        d.send(vec![]);
    }
}
