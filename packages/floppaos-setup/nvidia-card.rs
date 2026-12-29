// Is there an NVIDIA graphics card? Asked at every start, by the installer and by the page Graphics card. SPDX-License-Identifier: GPL-3.0-or-later
//   nvidia-card --card     prints "new <id>", "old <id>" or "none"
//   nvidia-card --any      only the exit code: is there one at all
//   nvidia-card --second   only the exit code: is there one next to the card that starts the PC (laptops)? Then games have to be sent to it
//   FLOPPAOS_ROOT=<folder> reads /sys below this folder (test-nvidia.sh)
use std::path::PathBuf;
use std::{env, fs, process::exit};

struct Card { nvidia: bool, id: u32, boots: bool }
fn cards() -> Vec<Card> {
    let root = PathBuf::from(env::var("FLOPPAOS_ROOT").unwrap_or_default() + "/sys/bus/pci/devices");
    let mut all: Vec<PathBuf> = fs::read_dir(root).into_iter().flatten().flatten().map(|e| e.path()).collect();
    all.sort();
    all.into_iter().filter_map(|d| {
        let get = |f: &str| fs::read_to_string(d.join(f)).unwrap_or_default().trim().to_string();
        let class = get("class");
        if !class.starts_with("0x03") { return None }
        // 0x0300 and 0x0302: a card; 0x0380 is the one inside some processors
        let nvidia = get("vendor") == "0x10de" && (class.starts_with("0x0300") || class.starts_with("0x0302"));
        Some(Card { nvidia, id: u32::from_str_radix(get("device").trim_start_matches("0x"), 16).unwrap_or(0), boots: get("boot_vga") == "1" })
    }).collect()
}
/// NVIDIA's driver since 590 needs a GTX 16xx, RTX 20xx or newer: PCI device id 1e00 and up. Older cards (GTX 10xx and before) would need
/// the 580 driver, which Arch no longer has
fn name(all: &[Card]) -> String {
    let mut n = all.iter().filter(|c| c.nvidia);
    match n.clone().find(|c| c.id >= 0x1e00) { Some(c) => format!("new {:04x}", c.id), None => n.next_back().map_or("none".into(), |c| format!("old {:04x}", c.id)) }
}
fn main() {
    let (all, no) = (cards(), |yes: bool| exit(i32::from(!yes)));
    match env::args().nth(1).as_deref() {
        Some("--card") => println!("{}", name(&all)),
        Some("--any") => no(all.iter().any(|c| c.nvidia)),
        Some("--second") => no(name(&all).starts_with("new") && all.iter().find(|c| c.boots).is_some_and(|c| !c.nvidia)),
        _ => { eprintln!("nvidia-card --card | --any | --second"); exit(2) }
    }
}
