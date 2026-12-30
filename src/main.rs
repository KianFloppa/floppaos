#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Floppa Beats: make music. `FloppaBeats help` lists what it can do without a window.

mod app;
mod audio;
mod engine;
mod files;
mod fx;
mod keep;
mod look;
mod song;
mod update;
mod voice;

use std::path::{Path, PathBuf};
use std::sync::Arc;

const HELP: &str = "Floppa Beats, make music

FloppaBeats [song.fbeat]                 opens the window
FloppaBeats export song.fbeat out.wav    writes the song (also .mp3 and .flac when FFmpeg is installed)
FloppaBeats check song.fbeat             says what is in it, and which files are missing
FloppaBeats example out.fbeat            writes a small song to begin with
FloppaBeats --version
";

/// A short loop with everything in it
fn example() -> song::Song {
    use song::*;
    let mut s = Song { tempo: 126.0, ..Default::default() };
    let lead = s.channels.len();
    s.channels.push(Channel { name: "Pluck".into(), color: 5, sound: Sound::Synth(Synth::ready()[2].1.clone()), strip: 6, volume: 0.65, ..Default::default() });
    s.channels.push(Channel { name: "Pad".into(), color: 6, sound: Sound::Synth(Synth::ready()[4].1.clone()), strip: 7, volume: 0.4, ..Default::default() });
    s.strips[6].name = "Pluck".into();
    s.strips[7].name = "Pad".into();
    s.strips[6].fx = vec![Fx::Echo { beats: 0.75, again: 0.45, mix: 0.35 }, Fx::Room { size: 0.6, mix: 0.2 }];
    s.strips[7].fx = vec![Fx::Pump { amount: 0.75 }, Fx::Room { size: 0.8, mix: 0.3 }];
    s.strips[5].fx = vec![Fx::Pump { amount: 0.6 }];
    s.strips[0].fx = vec![Fx::Press { from: -10.0, ratio: 2.5, more: 2.0 }];
    let p = &mut s.patterns[0];
    (p.name, p.bars) = ("Drums".into(), 1);
    for n in [0, 4, 8, 12] { p.toggle(0, n) }
    for n in [4, 12] { p.toggle(1, n) }
    for n in [2, 6, 10, 14, 15] { p.toggle(2, n) }
    let chords: [[u8; 4]; 4] = [[45, 57, 60, 64], [41, 57, 60, 65], [48, 55, 60, 64], [43, 55, 59, 62]];
    let mut tune = vec![];
    for (b, c) in chords.iter().enumerate() {
        let at = b as u32 * BAR;
        for n in [2u32, 5, 8, 11, 14] { tune.push(Note { channel: 4, start: at + n * STEP, len: STEP * 2, key: c[0] - 12, loud: 0.85 }) }
        for (i, n) in [0u32, 3, 6, 8, 11, 14].iter().enumerate() { tune.push(Note { channel: lead, start: at + n * STEP, len: STEP, key: c[1 + i % 3] + 12, loud: 0.6 + (i % 3) as f32 * 0.12 }) }
        for k in &c[1..] { tune.push(Note { channel: lead + 1, start: at, len: BAR, key: *k, loud: 0.7 }) }
    }
    s.patterns.push(Pattern { name: "Melody".into(), color: 5, bars: 4, notes: tune });
    for (track, start, len, what) in [(0, 0, 8, 0), (1, 0, 4, 1), (1, 4, 4, 1)] { s.clips.push(Clip { track, start: start * BAR, len: len * BAR, what: What::Pattern(what) }) }
    s
}

fn load(p: &str) -> Result<(song::Song, engine::Samples), String> {
    let s = song::Song::load(&std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))?)?;
    let mut all = engine::Samples::new();
    for f in s.channels.iter().filter_map(|c| if let song::Sound::Sample { path, .. } = &c.sound { Some(path) } else { None }).chain(s.clips.iter().filter_map(|c| if let song::What::File { path, .. } = &c.what { Some(path) } else { None })) {
        if !all.contains_key(f) { match files::read(Path::new(f)) { Ok(x) => { all.insert(f.clone(), Arc::new(x)); } Err(e) => eprintln!("missing: {e}") } }
    }
    Ok((s, all))
}

fn command(a: &[String]) -> Result<(), String> {
    let arg = |n: usize| a.get(n).map(String::as_str).ok_or(HELP.to_string());
    match a[0].as_str() {
        "example" => std::fs::write(arg(1)?, example().save()).map_err(|e| e.to_string()),
        "check" => { let (s, f) = load(arg(1)?)?; println!("{} BPM, {:.1} seconds, {} channels, {} patterns, {} clips, {} sound files", s.tempo, s.seconds(s.end()), s.channels.len(), s.patterns.len(), s.clips.len(), f.len()); Ok(()) }
        "export" => {
            let ((s, f), out) = (load(arg(1)?)?, arg(2)?);
            let t = std::time::Instant::now();
            let d = engine::whole(&s, &Arc::new(f), if s.end() > 0 { engine::Mode::Song } else { engine::Mode::Pattern(0) }, 48000, |_| true).ok_or("stopped")?;
            files::write(Path::new(out), &d, 48000)?;
            println!("{:.1} seconds of music in {:.2} s", d.len() as f64 / 48000.0, t.elapsed().as_secs_f64());
            Ok(())
        }
        // pictures of the window without one: picture out.ppm rack|piano|mixer width height
        #[cfg(target_os = "linux")]
        "picture" => {
            let (w, h): (usize, usize) = (arg(3)?.parse().map_err(|_| HELP)?, arg(4)?.parse().map_err(|_| HELP)?);
            let px = floppa_window::picture([w, h], 1.0, |ctx| {
                let mut a2 = app::App::new(ctx, None, false);
                a2.song = example();
                (a2.tab, a2.pattern, a2.channel, a2.strip) = match arg(2) { Ok("piano") => (app::Tab::Piano, 1, 5, 6), Ok("mixer") => (app::Tab::Mixer, 1, 5, 6), _ => (app::Tab::Rack, 0, 0, 1) };
                app::Still(a2)
            }, 6);
            let mut o = format!("P6 {w} {h} 255\n").into_bytes();
            o.extend(px.iter().flat_map(|p| { let [b, g, r, _] = p.to_le_bytes(); [r, g, b] }));
            std::fs::write(arg(1)?, o).map_err(|e| e.to_string())
        }
        _ => { print!("{HELP}"); Ok(()) }
    }
}

pub const ID: &str = "floppa-beats";

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let r = match a.first().map(String::as_str) {
        Some("example" | "check" | "export" | "picture" | "help" | "--help" | "-h") => command(&a),
        Some("--version") => { println!("Floppa Beats {}", env!("CARGO_PKG_VERSION")); Ok(()) }
        _ => {
            let open = a.iter().find(|a| !a.starts_with('-')).map(PathBuf::from);
            let o = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_title("Floppa Beats").with_app_id(ID).with_inner_size([1400.0, 860.0]).with_min_inner_size([900.0, 560.0]).with_drag_and_drop(true).with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default()), ..Default::default() };
            #[cfg(windows)]
            let o = eframe::NativeOptions { renderer: eframe::Renderer::Wgpu, ..o };
            floppa_window::open("Floppa Beats", o, Box::new(move |cc| Ok(Box::new(app::App::new(&cc.egui_ctx, open, true))))).map_err(|e| format!("The window could not be opened: {e}"))
        }
    };
    if let Err(e) = r { eprintln!("{e}"); std::process::exit(1) }
}
