//! Floppa Terminal: a fast terminal with tabs and splits for Linux and Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod input;
mod prefs;
mod session;
mod update;
mod view;

pub const NAME: &str = "Floppa Terminal";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const HELP: &str = "
floppa-terminal [options] [-e command arguments...]

  -e, --            run this command instead of the shell (everything after it belongs to the command)
  --workdir <dir>   start in this folder
  --hold            keep the tab open when the command has ended
  --title <text>    name of the tab
  --version, --help";

fn main() {
    let mut start = session::Start::default();
    let mut it = std::env::args().skip(1);
    // the same words as Konsole and xterm know, so scripts that start a terminal go on working
    while let Some(a) = it.next() {
        match a.as_str() {
            "--version" | "-v" => return println!("{NAME} {VERSION}"),
            "--help" | "-h" => return println!("{NAME} {VERSION}\n{HELP}"),
            "-e" | "-x" | "--" => { start.command = it.collect(); break; }
            "--hold" | "--noclose" | "-hold" => start.hold = true,
            "--workdir" | "--working-directory" => start.dir = it.next().map(Into::into),
            "--title" | "-T" => start.title = it.next(),
            "-p" => if let Some(t) = it.next().as_deref().and_then(|p| p.strip_prefix("tabtitle=")) { start.title = Some(t.into()); },
            "--profile" => { it.next(); }
            _ => if let Some(d) = a.strip_prefix("--workdir=").or_else(|| a.strip_prefix("--working-directory=")) { start.dir = Some(d.into()); }
                else if std::path::Path::new(&a).is_dir() { start.dir = Some(a.into()); },
        }
    }
    // a command in one piece, as xterm takes it: -e "htop -d 5"
    if let [one] = &start.command[..] && one.contains(' ') && !std::path::Path::new(one).exists() && cfg!(unix) {
        start.command = vec!["/bin/sh".into(), "-c".into(), one.clone()];
    }
    let viewport = eframe::egui::ViewportBuilder::default().with_title(NAME).with_app_id("floppa-terminal").with_inner_size([920.0, 560.0]).with_min_inner_size([320.0, 180.0]);
    let viewport = viewport.with_icon(eframe::egui::IconData { rgba: include_bytes!("../assets/icon256.rgba").to_vec(), width: 256, height: 256 });
    let options = eframe::NativeOptions { viewport, multisampling: 0, depth_buffer: 0, stencil_buffer: 0, ..Default::default() };
    #[cfg(windows)]
    let options = eframe::NativeOptions { renderer: eframe::Renderer::Wgpu, ..options };
    if let Err(e) = floppa_window::open(NAME, options, Box::new(|cc| Ok(Box::new(app::App::new(cc, start)?)))) {
        eprintln!("{NAME} couldn't start: {e}");
        std::process::exit(1);
    }
}
