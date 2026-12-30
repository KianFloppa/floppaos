//! Floppa Calculator: a fast, exact calculator for Linux and Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod engine;
mod update;

pub const NAME: &str = "Floppa Calculator";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version") => return println!("{NAME} {VERSION}"),
        Some("--help" | "-h") => return println!("{NAME} {VERSION}\n\nfloppa-calculator             opens the window\nfloppa-calculator \"2+3*4\"     prints the result"),
        // in a terminal: floppa-calculator "2+3*4"
        Some(s) if !s.starts_with("--") => {
            match engine::eval(&args.join(" "), &engine::Env::default()) {
                Ok(n) => return println!("{}", engine::show(&n, 20)),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }
        _ => {}
    }
    let viewport = eframe::egui::ViewportBuilder::default().with_title(NAME).with_app_id("floppa-calculator").with_inner_size([380.0, 600.0]).with_min_inner_size([320.0, 460.0]);
    let viewport = viewport.with_icon(eframe::egui::IconData { rgba: include_bytes!("../assets/icon256.rgba").to_vec(), width: 256, height: 256 });
    let options = eframe::NativeOptions { viewport, multisampling: 0, depth_buffer: 0, stencil_buffer: 0, ..Default::default() };
    #[cfg(windows)]
    let options = eframe::NativeOptions { renderer: eframe::Renderer::Wgpu, ..options };
    if let Err(e) = floppa_window::open(NAME, options, Box::new(|cc| Ok(Box::new(app::App::new(cc))))) {
        eprintln!("{NAME} couldn't start: {e}");
        std::process::exit(1);
    }
}
