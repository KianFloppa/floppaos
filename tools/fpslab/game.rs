// A pretend game for lab.sh: a window "steam_app_1" (its pictures go into a window inside it, as with Proton) that gets RATE pictures per
// second for SECONDS, and next to it another program that is faster. SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../../packages/floppaos-setup/fps.rs"]
#[allow(dead_code)]
mod fps;
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<f64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let (rate, secs, class) = (a[0], a[1], std::env::args().nth(3).unwrap_or("steam_app_1".into()));
    let mut x = fps::X::open().expect("no X server");
    let op = x.present().expect("no Present");
    let words = |v: &[u32]| v.iter().flat_map(|v| v.to_ne_bytes()).collect::<Vec<u8>>();
    let (outer, inner, picture) = (x.id(), x.id(), x.id());
    let place = |w: u16, h: u16| [0u16, 0, w, h, 0, 1].iter().flat_map(|v| v.to_ne_bytes()).collect::<Vec<u8>>();
    x.send(1, 0, &[words(&[outer, x.root]), place(640, 480), words(&[0, 0])].concat());
    x.send(1, 0, &[words(&[inner, outer]), place(640, 480), words(&[0, 0])].concat());
    let mut name = [class.as_bytes(), b"\0", class.as_bytes(), b"\0"].concat();
    let n = name.len() as u32;
    while name.len() % 4 != 0 { name.push(0) }
    x.send(18, 0, &[words(&[outer, 67, 31, 8, n]), name].concat());
    for w in [inner, outer] { x.send(8, 0, &words(&[w])); }
    x.send(53, 24, &[words(&[picture, inner]), [640u16, 480].iter().flat_map(|v| v.to_ne_bytes()).collect()].concat());
    let start = Instant::now();
    let mut n = 0u32;
    while start.elapsed().as_secs_f64() < secs {
        n += 1;
        // window, picture, number, two regions, two offsets, screen, two fences, "at once" (async), nothing about time
        x.send(op, 1, &words(&[inner, picture, n, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0])).expect("sent");
        std::thread::sleep((start + Duration::from_secs_f64(f64::from(n) / rate)).saturating_duration_since(Instant::now()));
    }
}
