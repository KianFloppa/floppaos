//! Puts the emoji where the cursor was: into the clipboard, then Shift+Insert, which means "paste" in every program, also in a
//! terminal. The key goes through KWin's own way for that, which only programs with X-KDE-Wayland-Interfaces in their entry may use.
use wayland_client::{Connection, Dispatch, QueueHandle, globals::{GlobalListContents, registry_queue_init}, protocol::wl_registry};
use wayland_protocols_plasma::fake_input::client::org_kde_kwin_fake_input::{self, OrgKdeKwinFakeInput};
use wl_clipboard_rs::copy::{ClipboardType, MimeType, Options, Source};

struct Nothing;
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Nothing {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<OrgKdeKwinFakeInput, ()> for Nothing {
    fn event(_: &mut Self, _: &OrgKdeKwinFakeInput, _: org_kde_kwin_fake_input::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

fn paste() -> Result<(), Box<dyn std::error::Error>> {
    const SHIFT: u32 = 42;
    const INSERT: u32 = 110;
    let c = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Nothing>(&c)?;
    let keys: OrgKdeKwinFakeInput = globals.bind(&queue.handle(), 4..=4, ())?;
    keys.authenticate("FloppaOS emoji".into(), "Puts the chosen emoji into the text".into());
    for (key, down) in [(SHIFT, 1), (INSERT, 1), (INSERT, 0), (SHIFT, 0)] {
        keys.keyboard_key(key, down);
        queue.roundtrip(&mut Nothing)?;
    }
    Ok(())
}

/// Called when the window is gone. Stays until something else is copied, because the clipboard belongs to the program that filled it.
pub fn insert(text: &str) {
    let mut o = Options::new();
    // Shift+Insert takes the second clipboard in some programs (Konsole)
    o.clipboard(ClipboardType::Both).foreground(true);
    let ready = o.prepare_copy(Source::Bytes(text.as_bytes().into()), MimeType::Text);
    let Ok(ready) = ready else { return eprintln!("the clipboard could not be reached") };
    std::thread::spawn(|| {
        // the window before gets the keyboard back first
        std::thread::sleep(std::time::Duration::from_millis(120));
        if let Err(e) = paste() {
            eprintln!("only copied, paste it with Ctrl+V: {e}");
        }
    });
    let _ = ready.serve();
}
