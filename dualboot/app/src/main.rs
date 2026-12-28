// SPDX-License-Identifier: GPL-3.0-or-later
#![windows_subsystem = "windows"]
//! The window. All work happens in a second thread; this side only shows it.
use dualboot::disk::{self, Drive, Pc};
use dualboot::steps::{self, State};
use dualboot::{check, download, mft, pagefile, progress, report, update, GIB, VERSION};
use eframe::egui::{self, vec2, Align, Color32, CornerRadius, FontId, Layout, RichText, Stroke, Ui};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

const ORANGE: Color32 = Color32::from_rgb(240, 138, 36);
const PANEL: Color32 = Color32::from_rgb(18, 18, 18);
const LINE: Color32 = Color32::from_rgb(48, 48, 48);
const TEXT: Color32 = Color32::from_rgb(235, 235, 235);
const DIM: Color32 = Color32::from_rgb(165, 165, 165);
const RED: Color32 = Color32::from_rgb(240, 90, 80);
const GREEN: Color32 = Color32::from_rgb(110, 200, 120);

enum Msg {
    Checked(Result<Pc, String>, Result<Option<State>, String>, bool),
    Say(String, f32),
    Prepared(Result<State, String>),
    Finished(Result<&'static str, String>),
    /// The app replaced itself and the new version is starting
    Updated,
    Looked(update::Look),
    Report(String),
    Sent(Result<String, String>),
}

impl Msg {
    fn installed(self) -> Msg {
        match self {
            Msg::Checked(Ok(pc), state, _) => {
                let there = steps::installed(&pc.esp);
                Msg::Checked(Ok(pc), state, there)
            }
            other => other,
        }
    }
}

enum Page {
    Checking,
    Setup,
    Confirm,
    Working,
    Manage,
    ConfirmRemove,
    ConfirmPagefile,
    ConfirmRestorePoints,
    Done(&'static str),
    Failed(String),
}

struct App {
    page: Page,
    pc: Pc,
    state: Option<State>,
    installed: bool,
    pick: usize,
    gb: u64,
    paused: Vec<String>,
    backup: bool,
    typed: String,
    action: String,
    progress: f32,
    /// When the shown step began
    since: std::time::Instant,
    notice: Option<String>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    demo: bool,
    look: update::Look,
    report: Report,
}

/// The report to us: only what the window shows, and only after a click.
#[derive(Default)]
enum Report {
    #[default]
    Closed,
    Collecting,
    Shown(String),
    Sending,
    Sent(String),
    Failed(String),
}

fn text<T>(r: anyhow::Result<T>) -> Result<T, String> {
    r.map_err(|e| format!("{e:#}"))
}

fn look_at_pc() -> Msg {
    pagefile::delete_leftover(&steps::folder(), "C");
    Msg::Checked(text(disk::probe(None)), text(steps::load(&steps::folder())), false).installed()
}

fn button(ui: &mut Ui, label: &str, main: bool, on: bool) -> bool {
    let (fill, color) = if main { (ORANGE, Color32::BLACK) } else { (Color32::from_rgb(34, 34, 34), TEXT) };
    ui.spacing_mut().button_padding.x = 16.0;
    let b = egui::Button::new(RichText::new(label).size(16.0).color(color)).fill(fill).min_size(vec2(150.0, 40.0));
    // Its own row: in a left-aligned column egui would also push the text to the left
    ui.allocate_ui_with_layout(vec2(0.0, 40.0), Layout::left_to_right(Align::Center), |ui| ui.add_enabled(on, b).clicked()).inner
}

fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let r = egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0_f32, LINE)).corner_radius(8).inner_margin(16)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
    ui.add_space(10.0);
    r.inner
}

impl App {
    fn new(cc: &eframe::CreationContext, demo: Option<String>) -> App {
        let mut v = egui::Visuals::dark();
        v.panel_fill = Color32::BLACK;
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = ORANGE;
        v.selection.stroke = Stroke::new(1.0_f32, Color32::BLACK);
        v.widgets.inactive.bg_fill = Color32::from_rgb(45, 45, 45);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(110, 110, 110));
        v.extreme_bg_color = Color32::from_rgb(40, 40, 40);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.noninteractive] {
            w.corner_radius = CornerRadius::same(6);
        }
        cc.egui_ctx.set_visuals(v);
        cc.egui_ctx.style_mut(|s| {
            for (kind, size) in [(egui::TextStyle::Body, 15.0), (egui::TextStyle::Button, 15.0)] {
                s.text_styles.insert(kind, FontId::proportional(size));
            }
            s.spacing.item_spacing = vec2(10.0, 8.0);
            s.spacing.slider_width = 420.0;
        });
        let (tx, rx) = channel();
        let mut app = App {
            page: Page::Checking, pc: Pc::default(), state: None, installed: false, pick: 0, gb: 100, paused: vec![],
            backup: false, typed: String::new(), action: String::new(), progress: 0.0, since: std::time::Instant::now(), notice: None, tx, rx,
            demo: demo.is_some(), look: Default::default(), report: Report::Closed,
        };
        match demo {
            Some(page) => app.fill_demo(&page),
            None => app.update_then_check(&cc.egui_ctx),
        }
        app
    }

    /// Made-up PC for screenshots (--demo <page>); nothing can be started from it.
    fn fill_demo(&mut self, page: &str) {
        let drive = |letter: &str, name: &str, size: u64, free: u64| Drive {
            letter: letter.into(), name: name.into(), size: size * GIB, free: free * GIB, min: (size - free + 30) * GIB,
            healthy: true, ..Default::default()
        };
        self.pc = Pc {
            uefi: true, secure_boot: page == "secureboot", ram: 32 * GIB, gpus: vec!["AMD Radeon RX".into()], esp: "x".into(), esp_free: GIB,
            drives: vec![drive("C", "Example SSD", 930, 410), drive("D", "Example HDD", 1860, 900)], ..Default::default()
        };
        if page == "pagefile" {
            self.pc.drives = vec![Drive { min: 928 * GIB, blocked_by: r"\pagefile.sys".into(), ..drive("C", "Example SSD", 930, 150) }];
        }
        self.look = update::Look::Newest;
        if page == "mft" {
            self.pc.gpus = vec!["NVIDIA GeForce RTX 4060".into()];
            self.pc.drives = vec![Drive { min: 925 * GIB, blocked_by: r"\$Mft".into(), ..drive("C", "Example SSD", 930, 136) }];
        }
        if page == "journal" {
            self.pc.drives = vec![Drive { min: 914 * GIB, blocked_by: r"\$Extend\$UsnJrnl".into(), ..drive("C", "Example SSD", 930, 157) }];
        }
        if page == "restore" {
            self.pc.drives = vec![Drive { min: 913 * GIB, blocked_by: r"\System Volume Information\x".into(), ..drive("C", "Example SSD", 930, 156) }];
        }
        self.page = match page {
            "confirm" => Page::Confirm,
            "working" => {
                (self.action, self.progress) = ("Making room next to Windows".into(), 0.0);
                self.since = std::time::Instant::now() - Duration::from_secs(252);
                Page::Working
            }
            "manage" | "installed" => {
                self.pc.secure_boot = page == "manage";
                self.installed = page == "installed";
                self.state = Some(State { ready: true, letter: "C".into(), live: Some(Default::default()), ..Default::default() });
                Page::Manage
            }
            "check" => Page::Failed("Windows could not check drive C: while it is running (The scan failed). Nothing was changed.".into()),
            "report" => {
                self.report = Report::Shown(report::text(&self.pc, "Windows could not check drive C: while it is running (The scan failed)."));
                Page::Failed("Windows could not check drive C: while it is running (The scan failed). Nothing was changed.".into())
            }
            "remove" => Page::ConfirmRemove,
            "fix" => Page::ConfirmPagefile,
            _ => Page::Setup,
        };
    }

    fn work(&mut self, ctx: &egui::Context, job: impl FnOnce(&Sender<Msg>) -> Msg + Send + 'static) {
        if self.demo {
            return;
        }
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _awake = dualboot::awake::Awake::new();
            let msg = job(&tx);
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    /// Only at the start, before anything is looked at or changed. Any problem: go on with this version.
    fn update_then_check(&mut self, ctx: &egui::Context) {
        self.work(ctx, |tx| {
            let look = match update::run(&|a| drop(tx.send(Msg::Say(a.into(), 0.0)))) {
                Ok(true) if update::start_new().is_ok() => return Msg::Updated,
                Ok(true) => update::Look::Older,
                Ok(false) => update::Look::Newest,
                Err(_) => update::look().map_or(update::Look::NoAnswer, |m| if m.is_some() { update::Look::Older } else { update::Look::Newest }),
            };
            let _ = tx.send(Msg::Looked(look));
            let _ = tx.send(Msg::Say(String::new(), 0.0));
            look_at_pc()
        });
    }

    /// The button: only looks. A newer version is put in place when it is safe, see `receive`.
    fn look_for_update(&mut self, ctx: &egui::Context) {
        self.look = update::Look::Looking;
        self.work(ctx, |_| Msg::Looked(match update::look() {
            Ok(Some(_)) => update::Look::Older,
            Ok(None) => update::Look::Newest,
            Err(_) => update::Look::NoAnswer,
        }));
    }

    /// Version, whether it is the newest one, and the button.
    fn version(&mut self, ui: &mut Ui) {
        let free = !matches!(self.page, Page::Working | Page::Checking);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (label, note, color) = match self.look {
                update::Look::Looking => ("Check for updates", "looking for updates", DIM),
                update::Look::Newest => ("Check for updates", "newest version", GREEN),
                update::Look::Older => ("Update now", "a newer version is there", ORANGE),
                update::Look::NoAnswer => ("Check for updates", "could not check, is the internet on?", ORANGE),
            };
            if ui.add_enabled(free && self.look != update::Look::Looking, egui::Button::new(label)).clicked() {
                if self.look == update::Look::Older {
                    self.page = Page::Checking;
                    self.update_then_check(&ui.ctx().clone());
                } else {
                    self.look_for_update(&ui.ctx().clone());
                }
            }
            ui.label(RichText::new(format!("v{VERSION}, {note}")).color(color));
        });
    }

    /// Under every problem. `problem` is what the page says.
    fn report(&mut self, ui: &mut Ui, problem: &str) {
        ui.add_space(6.0);
        let ctx = ui.ctx().clone();
        match &self.report {
            Report::Closed => {
                if ui.button("Report this problem to us").clicked() {
                    self.report = Report::Collecting;
                    let (pc, problem) = (self.pc.clone(), problem.to_string());
                    self.work(&ctx, move |_| Msg::Report(report::text(&pc, &problem)));
                }
            }
            Report::Collecting | Report::Sending => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(if matches!(self.report, Report::Sending) { "Sending" } else { "One moment" });
                });
            }
            Report::Shown(t) => {
                let t = t.clone();
                card(ui, |ui| {
                    ui.label(RichText::new("Send this report?").size(18.0));
                    ui.label("This is everything that is sent. It helps us to fix the problem. No name and none of your files. It is deleted after 30 days.");
                    ui.label(RichText::new(&t).monospace().size(12.5).color(DIM));
                    ui.hyperlink_to("Privacy policy", "https://floppaos.pages.dev/datenschutz/");
                });
                ui.horizontal(|ui| {
                    if button(ui, "Do not send", false, true) {
                        self.report = Report::Closed;
                    }
                    if button(ui, "Send report", true, true) && !self.demo {
                        self.report = Report::Sending;
                        self.work(&ctx, move |_| Msg::Sent(text(report::send(&t))));
                    }
                });
            }
            Report::Sent(number) => {
                card(ui, |ui| {
                    ui.label(RichText::new(format!("Thank you. Report number: {number}")).size(18.0).color(GREEN));
                    ui.label("Tell us this number if you write to us about it.");
                });
            }
            Report::Failed(e) => {
                ui.label(RichText::new(e).color(RED));
                if ui.button("Try again").clicked() {
                    self.report = Report::Closed;
                }
            }
        }
    }

    /// Which card was found and what FloppaOS does with it. On every page, so nobody has to guess.
    fn graphics(&self, ui: &mut Ui) {
        let g = graphics_note(&self.pc.gpus);
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let (place, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                ui.painter().circle_filled(place.center() + vec2(0.0, 2.5), 7.0, g.color);
                ui.label(RichText::new(g.title).size(20.0).color(g.color).strong());
            });
            for name in g.names {
                ui.label(RichText::new(name).size(17.0));
            }
            ui.label(RichText::new(g.text).color(DIM));
        });
    }

    fn check(&mut self, ctx: &egui::Context) {
        self.report = Report::Closed;
        self.page = Page::Checking;
        self.action.clear();
        self.work(ctx, |_| look_at_pc());
    }

    fn receive(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Checked(Err(e), _, _) | Msg::Checked(_, Err(e), _) | Msg::Prepared(Err(e)) | Msg::Finished(Err(e)) => {
                    self.page = Page::Failed(e)
                }
                Msg::Checked(Ok(pc), Ok(state), installed) => {
                    self.pick = pc.drives.iter().position(|d| steps::max_root(d) > 0).unwrap_or(0);
                    self.pc = pc;
                    self.installed = installed;
                    self.page = if state.is_some() { Page::Manage } else { Page::Setup };
                    self.state = state;
                }
                Msg::Updated => std::process::exit(0),
                Msg::Looked(look) => self.look = look,
                Msg::Report(t) => self.report = Report::Shown(t),
                Msg::Sent(Ok(number)) => self.report = Report::Sent(number),
                Msg::Sent(Err(e)) => self.report = Report::Failed(e),
                Msg::Say(action, progress) => {
                    if action != self.action && (progress::step_of(&action).is_none() || progress::step_of(&action) != progress::step_of(&self.action)) {
                        self.since = std::time::Instant::now();
                    }
                    (self.action, self.progress) = (action, progress);
                }
                Msg::Prepared(Ok(s)) => {
                    self.state = Some(s);
                    self.page = Page::Manage;
                }
                Msg::Finished(Ok(done)) => {
                    self.state = None;
                    self.page = Page::Done(done);
                }
            }
        }
    }

    fn restart(&mut self, into_settings: bool) {
        if self.demo {
            return;
        }
        let r = if into_settings {
            disk::restart(true)
        } else {
            self.state.as_ref().map_or(Ok(()), steps::start_installer)
        };
        self.notice = r.err().map(|e| format!("{e:#}"));
    }

    fn setup(&mut self, ui: &mut Ui) {
        ui.label("Installs FloppaOS next to Windows. No USB stick needed. Windows and your files stay.");
        ui.add_space(6.0);
        let blockers = steps::blockers(&self.pc);
        if !blockers.is_empty() {
            let problem = blockers.join(" ");
            card(ui, |ui| {
                ui.label(RichText::new("This PC is not ready yet").size(18.0).color(RED));
                for b in blockers {
                    ui.label(b);
                }
            });
            let help = self.pc.drives.iter().any(|d| steps::max_root(d) == 0 && pagefile::can_help(&d.blocked_by, self.pc.ram));
            let journal = self.pc.drives.iter().find(|d| steps::max_root(d) == 0 && pagefile::is_journal(&d.blocked_by)).map(|d| d.letter.clone());
            let list = self.pc.drives.iter().find(|d| steps::max_root(d) == 0 && mft::is_mft(&d.blocked_by)).cloned();
            let points = self.restore_point_drive().is_some();
            ui.horizontal(|ui| {
                if points && button(ui, "Fix this for me", true, true) {
                    self.page = Page::ConfirmRestorePoints;
                }
                if let Some(drive) = list {
                    if button(ui, "Fix this for me", true, !self.demo) {
                        self.fix_file_list(&ui.ctx().clone(), drive);
                    }
                }
                if let Some(letter) = journal {
                    if button(ui, "Fix this for me", true, !self.demo) {
                        self.fix_journal(&ui.ctx().clone(), letter);
                    }
                }
                if help && !pagefile::is_off(&steps::folder()) && button(ui, "Fix this for me", true, true) {
                    self.page = Page::ConfirmPagefile;
                }
                if button(ui, "Check again", false, true) {
                    self.check(&ui.ctx().clone());
                }
            });
            self.pagefile_card(ui);
            self.report(ui, &problem);
            return;
        }

        card(ui, |ui| {
            ui.label(RichText::new("Drive").size(18.0));
            for (i, d) in self.pc.drives.iter().enumerate() {
                let room = steps::max_root(d);
                let note = if room > 0 { format!("{} GB free", d.free / GIB) } else { "cannot be used yet".into() };
                ui.add_enabled_ui(room > 0, |ui| ui.radio_value(&mut self.pick, i, format!("{}:  {}  ({note})", d.letter, d.name)));
            }
        });
        for d in self.pc.drives.iter().filter(|d| steps::max_root(d) == 0 && d.free > steps::MIN_ROOT + steps::LIVE + steps::KEEP_FREE) {
            ui.label(RichText::new(steps::no_room(d)).color(DIM));
        }
        let drive = self.pc.drives[self.pick].clone();
        let max = steps::max_root(&drive) / GIB;
        self.gb = self.gb.clamp(steps::MIN_ROOT / GIB, max);
        card(ui, |ui| {
            ui.label(RichText::new("Space for FloppaOS and its games").size(18.0));
            ui.add(egui::Slider::new(&mut self.gb, steps::MIN_ROOT / GIB..=max).suffix(" GB"));
            ui.label(RichText::new(format!("Drive {}: keeps about {} GB free. Games are big, so 100 GB or more is a good choice if you have it.",
                drive.letter, (drive.free / GIB).saturating_sub(self.gb + 4))).color(DIM));
        });

        let mut ready = true;
        if self.pc.secure_boot {
            card(ui, |ui| {
                ui.label(RichText::new("Secure Boot is on").size(18.0).color(ORANGE));
                ui.label("The FloppaOS installer cannot start with it. You can prepare everything now, but switch it off before the last restart. \
                          Afterwards you can turn it back on: set it up in FloppaOS first, System Settings, Secure Boot. Some games need it in Windows.");
                ui.label(RichText::new("The app offers to open the PC settings once everything is prepared.").color(DIM));
            });
        }
        if self.pc.drives.iter().any(|d| d.letter == "C" && d.locked) || drive.locked {
            ready = false;
            card(ui, |ui| {
                ui.label(RichText::new("BitLocker is on").size(18.0).color(ORANGE));
                ui.label("Windows encrypts this PC. Save your recovery key first (account.microsoft.com/devices/recoverykey). \
                          Then pause BitLocker. While it is paused, anyone who has the PC can read the drive.");
                ui.label(RichText::new("After it is on again, Windows may ask for the recovery key when you start it from the FloppaOS menu.").color(DIM));
                if button(ui, "I saved my key, pause it", false, true) && !self.demo {
                    // Only noted here. It is paused together with the first disk change, so closing the app now changes nothing.
                    for d in self.pc.drives.iter_mut().filter(|d| d.locked && (d.letter == "C" || d.letter == drive.letter)) {
                        d.locked = false;
                        self.paused.push(d.letter.clone());
                    }
                }
            });
        }
        if self.pc.bitlocker_unknown {
            card(ui, |ui| {
                ui.label(RichText::new("BitLocker could not be checked").size(18.0).color(ORANGE));
                ui.label("If Windows encrypts this PC, save your recovery key first (account.microsoft.com/devices/recoverykey).");
            });
        }
        if button(ui, "Next", true, ready) {
            self.page = Page::Confirm;
        }
        self.pagefile_card(ui);
    }

    fn confirm(&mut self, ui: &mut Ui) {
        let drive = self.pc.drives[self.pick].clone();
        card(ui, |ui| {
            ui.label(RichText::new("This will happen").size(18.0));
            ui.label(format!("1.  FloppaOS {} is downloaded ({:.1} GB) and checked.", download::OS_VERSION, download::SIZE as f64 / 1e9));
            ui.label(format!("2.  Drive {}: becomes {} GB smaller. The files on it stay.", drive.letter, self.gb + 4));
            ui.label("3.  The free space becomes FloppaOS's own partition.");
            ui.label("4.  You restart, and the FloppaOS installer opens once.");
        });
        card(ui, |ui| {
            ui.label(RichText::new("Before you start").size(18.0));
            ui.label("Changing partitions always carries a small risk, for example if the power goes out. FloppaOS is a free hobby \
                      project without warranty, and this is new and not yet tested on many PCs.");
            ui.checkbox(&mut self.backup, "I have a backup of my important files");
        });
        ui.horizontal(|ui| {
            if button(ui, "Back", false, true) {
                self.page = Page::Setup;
            }
            if button(ui, "Prepare FloppaOS", true, self.backup) && !self.demo {
                (self.action, self.progress, self.since) = ("Starting".into(), 0.0, std::time::Instant::now());
                self.page = Page::Working;
                let (esp, root, paused) = (self.pc.esp.clone(), self.gb * GIB, self.paused.clone());
                self.work(&ui.ctx().clone(), move |tx| {
                    let say = |a: &str, p: f32| drop(tx.send(Msg::Say(a.into(), p)));
                    Msg::Prepared(text(steps::prepare(&steps::folder(), &drive, &esp, root, paused, None, true, &say)))
                });
            }
        });
    }

    fn working(&mut self, ui: &mut Ui) {
        let now = progress::step_of(&self.action);
        let spent = progress::time(self.since.elapsed().as_secs());
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(30.0).color(ORANGE));
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    let title = match now {
                        Some(i) => format!("Step {} of {}: {}", i + 1, progress::PREPARE.len(), progress::PREPARE[i].name),
                        None => self.action.clone(),
                    };
                    ui.label(RichText::new(title).size(20.0).color(ORANGE));
                    ui.label(RichText::new(format!("Working for {spent}")).color(DIM));
                });
            });
            if let Some(step) = now.map(|i| &progress::PREPARE[i]) {
                ui.add_space(6.0);
                ui.label(step.hint);
                if step.measured {
                    ui.add(egui::ProgressBar::new(self.progress).show_percentage().fill(ORANGE));
                }
            }
        });
        if let Some(i) = now {
            ui.add_space(10.0);
            card(ui, |ui| {
                for (n, step) in progress::PREPARE.iter().enumerate() {
                    ui.horizontal(|ui| {
                        // Drawn, not written: symbols do not look the same on every PC
                        let (place, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                        match n.cmp(&i) {
                            std::cmp::Ordering::Less => drop(ui.painter().circle_filled(place.center(), 6.0, GREEN)),
                            std::cmp::Ordering::Equal => drop(ui.painter().circle_filled(place.center(), 7.0, ORANGE)),
                            std::cmp::Ordering::Greater => drop(ui.painter().circle_stroke(place.center(), 5.0, egui::Stroke::new(1.5_f32, DIM))),
                        }
                        let (color, note) = match n.cmp(&i) {
                            std::cmp::Ordering::Less => (GREEN, "  done"),
                            std::cmp::Ordering::Equal => (TEXT, "  now"),
                            std::cmp::Ordering::Greater => (DIM, ""),
                        };
                        ui.label(RichText::new(format!("{}{note}", step.name)).color(color));
                    });
                }
            });
        }
        ui.add_space(10.0);
        ui.label(RichText::new("Keep the PC on and do not restart it. The window can be closed when this is done.").color(DIM));
    }

    fn manage(&mut self, ui: &mut Ui) {
        let Some(state) = self.state.clone() else { return };
        self.pagefile_card(ui); // only when turning it on again did not work
        if self.installed {
            card(ui, |ui| {
                ui.label(RichText::new("FloppaOS is installed").size(18.0).color(GREEN));
                ui.label("The menu at every start lets you choose FloppaOS or Windows.");
            });
            if state.live.is_some() {
                card(ui, |ui| {
                    ui.label(RichText::new("Installer files").size(18.0));
                    ui.label("Not needed any more once FloppaOS has started from the menu. Deleting them gives 3.5 GB back to Windows.");
                    if button(ui, "Delete installer files", true, true) && !self.demo {
                        self.finish_job(ui, "The installer files are gone and the space belongs to Windows again.", |s, _| {
                            steps::clean_up(&steps::folder(), s, true)
                        });
                    }
                });
            }
        } else if state.ready {
            card(ui, |ui| {
                ui.label(RichText::new("Ready to install").size(18.0).color(GREEN));
                ui.label("Save your work, then restart. The FloppaOS installer opens by itself: choose your language, name and password. \
                          It can only use the new partition.");
                ui.label("If anything goes wrong, restart the PC and Windows starts as usual.");
                if self.pc.secure_boot {
                    ui.label(RichText::new("First switch off Secure Boot. It is still on.").size(16.0).color(ORANGE));
                    ui.label("1.  Press the button below. The PC restarts into its settings. A photo of these steps helps.");
                    ui.label("2.  Find Secure Boot, usually under Boot or Security, and set it to Disabled. On ASUS boards: OS Type, Other OS. \
                              If you see only a simple screen, look for Advanced Mode (often F7).");
                    ui.label("3.  Save and leave (often F10). Windows starts again.");
                    ui.label("4.  Open this app again and press Restart and install.");
                    if button(ui, "Restart into PC settings", true, true) {
                        self.restart(true);
                    }
                } else if button(ui, "Restart and install", true, true) {
                    self.restart(false);
                }
            });
        } else {
            card(ui, |ui| {
                ui.label(RichText::new("The setup was not finished").size(18.0).color(ORANGE));
                ui.label("Undo it to give the space back to Windows, then try again.");
            });
        }
        card(ui, |ui| {
            ui.label(RichText::new(if self.installed { "Remove FloppaOS" } else { "Undo" }).size(18.0));
            ui.label("Deletes the FloppaOS partition with everything on it and gives the space back to Windows.");
            if button(ui, if self.installed { "Remove FloppaOS" } else { "Undo everything" }, false, true) {
                self.typed.clear();
                self.page = Page::ConfirmRemove;
            }
        });
    }

    fn finish_job(&mut self, ui: &Ui, done: &'static str,
                  job: impl FnOnce(&mut State, &dyn Fn(&str, f32)) -> anyhow::Result<()> + Send + 'static) {
        let Some(mut state) = self.state.clone() else { return };
        (self.action, self.progress, self.since) = ("Working".into(), 0.1, std::time::Instant::now());
        self.page = Page::Working;
        self.work(&ui.ctx().clone(), move |tx| {
            let say = |a: &str, p: f32| drop(tx.send(Msg::Say(a.into(), p)));
            Msg::Finished(text(job(&mut state, &say)).map(|()| done))
        });
    }

    /// Harmless and without a restart, so one click: delete the journal, then look at the PC again.
    fn fix_journal(&mut self, ctx: &egui::Context, letter: String) {
        self.page = Page::Checking;
        self.work(ctx, move |_| match pagefile::delete_journal(&letter) {
            Ok(()) => look_at_pc(),
            Err(e) => Msg::Finished(Err(format!("{e:#}"))),
        });
    }

    /// Also without a restart: move the file list to the front, then look at the PC again.
    fn fix_file_list(&mut self, ctx: &egui::Context, drive: Drive) {
        (self.page, self.action) = (Page::Checking, "Checking the drive and moving the file list. This can take a few minutes. Keep the PC on.".into());
        self.work(ctx, move |tx| match steps::move_file_list(&drive) {
            Ok(_) => {
                let _ = tx.send(Msg::Say(String::new(), 0.0));
                look_at_pc()
            }
            Err(e) => Msg::Finished(Err(format!("{e:#}"))),
        });
    }

    fn restore_point_drive(&self) -> Option<String> {
        let d = self.pc.drives.iter().find(|d| steps::max_root(d) == 0 && pagefile::is_restore_points(&d.blocked_by));
        d.map(|d| d.letter.clone())
    }

    fn confirm_restore_points(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            ui.label(RichText::new("Delete the Windows restore points").size(18.0));
            ui.label("They block the space FloppaOS needs.");
            ui.label("Your files, programs and games stay.");
            ui.label("But you can no longer take Windows back to an earlier day with System Restore. Windows makes new restore points later, if System Restore is on.");
        });
        ui.horizontal(|ui| {
            if button(ui, "Back", false, true) {
                self.page = Page::Setup;
            }
            if button(ui, "Delete restore points", true, true) && !self.demo {
                let Some(letter) = self.restore_point_drive() else { return };
                self.page = Page::Checking;
                self.work(&ui.ctx().clone(), move |_| match pagefile::delete_restore_points(&letter) {
                    Ok(()) => look_at_pc(),
                    Err(e) => Msg::Finished(Err(format!("{e:#}"))),
                });
            }
        });
    }

    fn confirm_pagefile(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            ui.label(RichText::new("Turn off the page file for a short time").size(18.0));
            ui.label("Windows cannot move its page file (extra memory on the drive) and its hibernation file, so they block the space.");
            ui.label("1.  This turns both off and restarts the PC. Save your work first.");
            ui.label("2.  Open this app again after the restart and prepare FloppaOS. Keep games closed until then.");
            ui.label("3.  The app then turns both on again by itself, exactly as they were.");
        });
        ui.horizontal(|ui| {
            if button(ui, "Back", false, true) {
                self.page = Page::Setup;
            }
            if button(ui, "Turn off and restart now", true, true) && !self.demo {
                let letter = self.pc.drives.iter().find(|d| pagefile::can_help(&d.blocked_by, self.pc.ram)).map(|d| d.letter.clone());
                let r = letter.map_or(Ok(()), |l| pagefile::turn_off(&steps::folder(), &l)).and_then(|()| disk::restart(false));
                self.notice = r.err().map(|e| format!("{e:#}"));
            }
        });
    }

    /// Shown while the page file is off. That is a step done, not a problem, so it must not look like one.
    fn pagefile_card(&mut self, ui: &mut Ui) {
        let off = if self.demo {
            self.pc.drives.iter().any(|d| pagefile::is_restore_points(&d.blocked_by))
        } else {
            pagefile::is_off(&steps::folder())
        };
        if !off {
            return;
        }
        ui.add_space(10.0);
        card(ui, |ui| {
            ui.label(RichText::new("Done: the page file is off for now").size(18.0).color(GREEN));
            ui.label("Leave it like this. You do not need to do anything here: the app turns it on again by itself when FloppaOS is prepared.");
            ui.add_space(4.0);
            ui.label(RichText::new("Only if you do not want to install FloppaOS any more:").color(DIM));
            if ui.small_button("Cancel that step and turn the page file on").clicked() && !self.demo {
                self.notice = Some(match pagefile::restore(&steps::folder()) {
                    Ok(()) => "The page file is on again after the next restart.".into(),
                    Err(e) => format!("{e:#}"),
                });
            }
        });
    }

    fn confirm_remove(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            ui.label(RichText::new("Delete FloppaOS for good?").size(18.0).color(RED));
            ui.label("Everything saved in FloppaOS is deleted: games, saves and files. This cannot be undone. Windows and its files stay.");
            ui.label("Type DELETE to continue:");
            ui.add(egui::TextEdit::singleline(&mut self.typed).desired_width(180.0));
        });
        ui.horizontal(|ui| {
            if button(ui, "Back", false, true) {
                self.page = Page::Manage;
            }
            if button(ui, "Delete FloppaOS", true, self.typed == "DELETE") && !self.demo {
                self.finish_job(ui, "FloppaOS is removed and the space belongs to Windows again.", |s, say| {
                    steps::remove(&steps::folder(), s, true, say)
                });
            }
        });
    }
}

struct Graphics {
    title: &'static str,
    /// The cards this is about, by the names Windows gives them
    names: Vec<String>,
    text: &'static str,
    color: Color32,
}

fn graphics_note(gpus: &[String]) -> Graphics {
    let nvidia: Vec<_> = gpus.iter().filter(|g| g.contains("NVIDIA") || g.contains("GeForce")).cloned().collect();
    let amd: Vec<_> = gpus.iter().filter(|g| g.contains("AMD") || g.contains("Radeon")).cloned().collect();
    if nvidia.iter().any(|g| g.contains("RTX") || g.contains("GTX 16")) {
        return Graphics { title: "NVIDIA card found: NVIDIA mode", names: nvidia, color: GREEN,
            text: "The installer adds NVIDIA's own driver by itself. You do not have to choose anything. NVIDIA support is new: we have not tested it on a real NVIDIA card yet." };
    }
    if !nvidia.is_empty() {
        return Graphics { title: "This NVIDIA card may be too old", names: nvidia, color: ORANGE,
            text: "FloppaOS supports NVIDIA from GTX 16 and RTX 20 on. With older cards the desktop works, but games will not run well." };
    }
    if !amd.is_empty() {
        return Graphics { title: "AMD card found: AMD mode", names: amd, color: GREEN,
            text: "The right driver is already in FloppaOS. You do not have to choose anything." };
    }
    Graphics { title: "No AMD or NVIDIA graphics card found", names: gpus.to_vec(), color: RED,
        text: "FloppaOS supports AMD Radeon cards, and NVIDIA from GTX 16 and RTX 20 on. Games will not run well on others." }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.receive();
        let busy = matches!(self.page, Page::Working | Page::Checking) && !self.demo;
        if busy {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if matches!(self.page, Page::Working) && !self.demo && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose); // never stop in the middle of a disk change
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::BLACK).inner_margin(24)).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("FloppaOS").size(28.0).color(ORANGE).strong());
                ui.label(RichText::new("Dual Boot").size(28.0));
                self.version(ui);
            });
            ui.add_space(8.0);
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                if let Some(n) = &self.notice {
                    ui.label(RichText::new(n).color(RED));
                }
                if !matches!(self.page, Page::Checking | Page::Working) && !(self.pc.gpus.is_empty() && self.pc.ram == 0) {
                    self.graphics(ui);
                }
                match &self.page {
                    Page::Checking => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(if self.action.is_empty() { "Checking this PC. This can take a minute." } else { &self.action });
                        });
                    }
                    Page::Setup => self.setup(ui),
                    Page::Confirm => self.confirm(ui),
                    Page::Working => self.working(ui),
                    Page::Manage => self.manage(ui),
                    Page::ConfirmRemove => self.confirm_remove(ui),
                    Page::ConfirmPagefile => self.confirm_pagefile(ui),
                    Page::ConfirmRestorePoints => self.confirm_restore_points(ui),
                    Page::Done(t) => {
                        let t = *t;
                        card(ui, |ui| {
                            ui.label(RichText::new("Done").size(18.0).color(GREEN));
                            ui.label(t);
                        });
                        if button(ui, "OK", true, true) {
                            self.check(ctx);
                        }
                    }
                    Page::Failed(e) => {
                        let e = e.clone();
                        card(ui, |ui| {
                            ui.label(RichText::new("That did not work").size(18.0).color(RED));
                            ui.label(&e);
                            ui.label("Windows still starts as usual. Go back to see what can be undone.");
                        });
                        let helps = check::helps(&e);
                        if helps.is_some() {
                            card(ui, |ui| {
                                ui.label(RichText::new("What helps: a check while the PC starts").size(18.0).color(ORANGE));
                                ui.label("1.  Save your work and click the button. The PC restarts.");
                                ui.label("2.  Before Windows starts, it checks the drive and repairs it if needed. Do not press a key and do not switch the PC off. It often takes a few minutes, on a big or slow drive longer.");
                                ui.label("3.  Open this app again and go on where you stopped.");
                            });
                        }
                        ui.horizontal(|ui| {
                            if button(ui, "Back", helps.is_none(), true) {
                                self.check(ctx);
                            }
                            if let Some(letter) = helps {
                                if button(ui, "Restart and check the drive", true, true) && !self.demo {
                                    let r = check::at_next_start(&steps::folder(), &letter).and_then(|()| disk::restart(false));
                                    self.notice = r.err().map(|e| format!("{e:#}"));
                                }
                            }
                        });
                        self.report(ui, &e);
                    }
                }
            });
        });
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let demo = args.iter().position(|a| a == "--demo").map(|i| args.get(i + 1).cloned().unwrap_or_default());
    if args.iter().any(|a| a == "--update-only") {
        // For the automatic test: no window
        std::process::exit(match update::run(&|_| {}) {
            Ok(true) => 0,
            Ok(false) => 3,
            Err(_) => 1,
        });
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../../site/favicon.png")).unwrap_or_default();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([760.0, 680.0]).with_min_inner_size([640.0, 480.0]).with_icon(icon),
        ..Default::default()
    };
    eframe::run_native("FloppaOS Dual Boot", options, Box::new(|cc| Ok(Box::new(App::new(cc, demo)))))
}

#[cfg(test)]
mod graphics_tests {
    #[test]
    fn knows_the_cards() {
        let look = |names: &[&str]| super::graphics_note(&names.iter().map(|n| n.to_string()).collect::<Vec<_>>());
        let title = |names: &[&str]| look(names).title;
        assert_eq!(title(&["AMD Radeon RX 9060 XT"]), "AMD card found: AMD mode");
        let both = look(&["AMD Radeon(TM) Graphics", "NVIDIA GeForce RTX 4060 Laptop GPU"]);
        assert_eq!((both.title, both.names.len()), ("NVIDIA card found: NVIDIA mode", 1));
        assert_eq!(title(&["NVIDIA GeForce GTX 1660 SUPER"]), "NVIDIA card found: NVIDIA mode");
        assert_eq!(title(&["NVIDIA GeForce GTX 1080 Ti"]), "This NVIDIA card may be too old");
        assert_eq!(title(&["Intel(R) UHD Graphics 770"]), "No AMD or NVIDIA graphics card found");
    }
}
