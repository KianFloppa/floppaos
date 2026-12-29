//! For the test: presses keys like a keyboard, and (X,Y,BUTTON) mouse buttons. SPDX-License-Identifier: GPL-3.0-or-later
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
    for a in std::env::args().skip(1).filter(|a| a.contains(',')) {
        let n: Vec<u32> = a.split(',').filter_map(|n| n.parse().ok()).collect();
        keys.pointer_motion_absolute(n[0].into(), n[1].into());
        queue.roundtrip(&mut Nothing).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        for down in [1, 0] {
            keys.button(n[2], down);
            queue.roundtrip(&mut Nothing).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
        return;
    }
    // without arguments Win and . together, otherwise these keys one after the other
    let each: Vec<Vec<u32>> = std::env::args().skip(1).filter_map(|k| Some(vec![k.parse().ok()?])).collect();
    for keys_now in if each.is_empty() { vec![vec![125, 52]] } else { each } {
        for (key, down) in keys_now.iter().map(|k| (*k, 1)).chain(keys_now.iter().rev().map(|k| (*k, 0))) {
            keys.keyboard_key(key, down);
            queue.roundtrip(&mut Nothing).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
    }
}
