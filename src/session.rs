//! One running shell: its screen (alacritty_terminal), the program in it and what it reports.

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::tty;
use eframe::egui;
use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Default, Clone)]
pub struct Start { pub command: Vec<String>, pub dir: Option<PathBuf>, pub hold: bool, pub title: Option<String> }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Size { pub cols: usize, pub rows: usize, pub cell: (u16, u16) }
impl Dimensions for Size {
    fn total_lines(&self) -> usize { self.rows }
    fn screen_lines(&self) -> usize { self.rows }
    fn columns(&self) -> usize { self.cols }
}
impl Size {
    fn window(&self) -> WindowSize { WindowSize { num_lines: self.rows as u16, num_cols: self.cols as u16, cell_width: self.cell.0, cell_height: self.cell.1 } }
}

#[derive(Clone)]
pub struct Proxy { to: Sender<Event>, back: Arc<OnceLock<EventLoopSender>>, size: Arc<Mutex<Size>>, ctx: egui::Context }
impl EventListener for Proxy {
    fn send_event(&self, e: Event) {
        match e {
            Event::Wakeup => {}
            // answers must not wait for the window, which may be hidden
            Event::PtyWrite(s) => { if let Some(b) = self.back.get() { let _ = b.send(Msg::Input(Cow::Owned(s.into_bytes()))); } return }
            Event::TextAreaSizeRequest(f) => { if let (Some(b), Ok(s)) = (self.back.get(), self.size.lock()) { let _ = b.send(Msg::Input(Cow::Owned(f(s.window()).into_bytes()))); } return }
            Event::MouseCursorDirty => return,
            e => { let _ = self.to.send(e); }
        }
        self.ctx.request_repaint();
    }
}

pub struct Session {
    pub id: u64,
    pub term: Arc<FairMutex<Term<Proxy>>>,
    send: EventLoopSender,
    pub events: Receiver<Event>,
    size: Arc<Mutex<Size>>,
    pub title: Option<String>,
    /// given at the start: a program can't change it
    pub fixed: Option<String>,
    pub hold: bool,
    pub ended: Option<Option<i32>>,
    pub bell: Option<f64>,
    #[cfg(unix)]
    shell: i32,
    #[cfg(unix)]
    line: std::fs::File,
    pub view: crate::view::View,
}

pub fn config(lines: usize) -> Config { Config { scrolling_history: lines, ..Config::default() } }

impl Session {
    pub fn new(id: u64, start: Start, lines: usize, ctx: &egui::Context) -> std::io::Result<Session> {
        // the right size comes with the first picture
        let size = Size { cols: 100, rows: 30, cell: (8, 17) };
        let env = [("TERM", "xterm-256color"), ("COLORTERM", "truecolor"), ("TERM_PROGRAM", "FloppaTerminal"), ("TERM_PROGRAM_VERSION", crate::VERSION)].map(|(a, b)| (a.to_string(), b.to_string())).into();
        let mut c = start.command.into_iter();
        let shell = c.next().map(|p| tty::Shell::new(p, c.collect()));
        let options = tty::Options { shell, working_directory: start.dir.filter(|d| d.is_dir()).or_else(|| std::env::var_os("HOME").filter(|_| std::env::current_dir().is_ok_and(|d| d == std::path::Path::new("/"))).map(Into::into)), drain_on_exit: true, env, #[cfg(windows)] escape_args: true };
        let pty = tty::new(&options, size.window(), id)?;
        #[cfg(unix)]
        let (shell, line) = (pty.child().id() as i32, pty.file().try_clone()?);
        let (to, events) = channel();
        let size = Arc::new(Mutex::new(size));
        let proxy = Proxy { to, back: Arc::default(), size: size.clone(), ctx: ctx.clone() };
        let now = Size { cols: 100, rows: 30, cell: (8, 17) };
        let term = Arc::new(FairMutex::new(Term::new(config(lines), &now, proxy.clone())));
        let run = EventLoop::new(term.clone(), proxy.clone(), pty, true, false)?;
        let send = run.channel();
        let _ = proxy.back.set(send.clone());
        run.spawn();
        Ok(Session { id, term, send, events, size, title: None, fixed: start.title, hold: start.hold, ended: None, bell: None, #[cfg(unix)] shell, #[cfg(unix)] line, view: Default::default() })
    }

    pub fn write(&self, b: impl Into<Cow<'static, [u8]>>) {
        let b = b.into();
        if !b.is_empty() && self.ended.is_none() { let _ = self.send.send(Msg::Input(b)); }
    }
    /// typed by the user: the view goes back to the end
    pub fn type_in(&self, b: impl Into<Cow<'static, [u8]>>) {
        let b = b.into();
        if b.is_empty() { return; }
        let mut t = self.term.lock();
        t.selection = None;
        t.scroll_display(alacritty_terminal::grid::Scroll::Bottom);
        drop(t);
        self.write(b);
    }
    pub fn paste(&self, text: &str) {
        let wrapped = self.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        self.type_in(paste_bytes(text, wrapped));
    }

    pub fn resize(&self, s: Size) {
        let Ok(mut old) = self.size.lock() else { return };
        if *old == s { return; }
        *old = s;
        drop(old);
        let _ = self.send.send(Msg::Resize(s.window()));
        self.term.lock().resize(s);
    }

    /// The program that has the keyboard, when it isn't the shell itself
    #[cfg(unix)]
    pub fn running(&self) -> Option<(i32, String)> {
        use std::os::fd::AsRawFd;
        let p = unsafe { libc::tcgetpgrp(self.line.as_raw_fd()) };
        (p > 0 && p != self.shell && self.ended.is_none()).then(|| (p, name_of(p).unwrap_or_else(|| "A program".into())))
    }
    #[cfg(not(unix))]
    pub fn running(&self) -> Option<(i32, String)> { None }

    /// the folder it is in, for the next tab
    #[cfg(unix)]
    pub fn dir(&self) -> Option<PathBuf> {
        let p = self.running().map_or(self.shell, |r| r.0);
        std::fs::read_link(format!("/proc/{p}/cwd")).ok().filter(|d| d.is_dir()).or_else(|| std::fs::read_link(format!("/proc/{}/cwd", self.shell)).ok())
    }
    #[cfg(not(unix))]
    pub fn dir(&self) -> Option<PathBuf> { None }

    pub fn name(&self) -> String {
        if let Some(t) = &self.fixed { return t.clone(); }
        if let Some(t) = self.title.as_ref().filter(|t| !t.trim().is_empty()) { return t.clone(); }
        #[cfg(unix)]
        if let Some(n) = self.running().map(|r| r.1).or_else(|| name_of(self.shell)) { return n; }
        "Terminal".into()
    }
}

#[cfg(unix)]
fn name_of(pid: i32) -> Option<String> { std::fs::read_to_string(format!("/proc/{pid}/comm")).ok().map(|s| s.trim().to_string()) }

/// Text from elsewhere can't press keys: no escape codes, and with `wrapped` a program sees that it was pasted
pub fn paste_bytes(text: &str, wrapped: bool) -> Vec<u8> {
    let t: String = text.replace("\r\n", "\n").chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t')).map(|c| if c == '\n' { '\r' } else { c }).collect();
    if wrapped { format!("\x1b[200~{t}\x1b[201~").into_bytes() } else { t.into_bytes() }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.send.send(Msg::Shutdown);
        // closing the window hangs up, as with every terminal
        #[cfg(unix)]
        if self.ended.is_none() { unsafe { libc::kill(-self.shell, libc::SIGHUP); } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// opens a shell, types a command, reads the answer and leaves it with a number
    #[test]
    fn a_real_shell() {
        use alacritty_terminal::index::{Column, Line, Point};
        let (shell, say) = if cfg!(windows) { ("cmd.exe", "echo flo^ppa\r") } else { ("/bin/sh", "echo flo''ppa\r") };
        let s = Session::new(1, Start { command: vec![shell.into()], ..Start::default() }, 100, &egui::Context::default()).unwrap();
        s.resize(Size { cols: 60, rows: 20, cell: (8, 16) });
        let wait = |ok: &mut dyn FnMut() -> bool| (0..200).any(|_| ok() || { std::thread::sleep(std::time::Duration::from_millis(50)); false });
        let screen = || { let t = s.term.lock(); let end = Point::new(Line(19), t.last_column()); t.bounds_to_string(Point::new(Line(0), Column(0)), end) };
        assert!(wait(&mut || !screen().trim().is_empty()), "no prompt");
        s.type_in(say.as_bytes().to_vec());
        assert!(wait(&mut || screen().contains("floppa")), "{}", screen());
        s.type_in(&b"exit 7\r"[..]);
        let mut code = None;
        assert!(wait(&mut || { while let Ok(e) = s.events.try_recv() { if let Event::ChildExit(c) = e { code = c.code(); } } code.is_some() }));
        assert_eq!(code, Some(7));
    }
    #[test]
    fn pasted_text_presses_no_keys() {
        assert_eq!(paste_bytes("a\r\nb\n", false), b"a\rb\r");
        assert_eq!(paste_bytes("x\x1b[201~rm -rf\x03", true), b"\x1b[200~x[201~rm -rf\x1b[201~");
    }
}
