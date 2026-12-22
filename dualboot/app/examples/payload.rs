//! Test helper (Linux): payload <iso> <folder> <live> <root> <root size> <esp> <number> <start> <sectors> <option file>
use dualboot::{efi, payload};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t = payload::Target { live: a[3].clone(), root: a[4].clone(), root_size: a[5].parse().unwrap(), esp: a[6].clone() };
    payload::write(a[1].as_ref(), a[2].as_ref(), &t, &|_| {}).unwrap();
    let hd = efi::HardDrive { number: a[7].parse().unwrap(), start_lba: a[8].parse().unwrap(), sectors: a[9].parse().unwrap(), guid: efi::guid_bytes(&t.live).unwrap() };
    std::fs::write(&a[10], efi::load_option(efi::ENTRY_NAME, &hd, r"\EFI\BOOT\BOOTX64.EFI")).unwrap();
}
