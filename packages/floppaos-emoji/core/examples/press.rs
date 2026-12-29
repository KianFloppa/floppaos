//! For the test: presses Win and . like a keyboard. SPDX-License-Identifier: GPL-3.0-or-later
use wayland_client::{Connection, Dispatch, QueueHandle, globals::{GlobalListContents, registry_queue_init}, protocol::wl_registry};
use wayland_protocols_plasma::fake_input::client::org_kde_kwin_fake_input::{self, OrgKdeKwinFakeInput};

struct Nothing;
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Nothing {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<OrgKdeKwinFakeInput, ()> for Nothing {
    fn event(_: &mut Self, _: &OrgKdeKwinFakeInput, _: org_kde_kwin_fake_input::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

fn main() {
    let c = Connection::connect_to_env().unwrap();
    let (globals, mut queue) = registry_queue_init::<Nothing>(&c).unwrap();
    let keys: OrgKdeKwinFakeInput = globals.bind(&queue.handle(), 4..=4, ()).unwrap();
    keys.authenticate("test".into(), "test".into());
    for (key, down) in [(125, 1), (52, 1), (52, 0), (125, 0)] {
        keys.keyboard_key(key, down);
        queue.roundtrip(&mut Nothing).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
}
