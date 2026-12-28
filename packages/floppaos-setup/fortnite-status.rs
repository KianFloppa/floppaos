// What Fortnite mode and Secure Boot need, what is there and what is missing, for their page in System Settings (JSON).
// The page asks every 4 seconds while it is open. The same answer as "fortnite status", which changes things and stays as it is;
// test-fortnite.sh compares the two. SPDX-License-Identifier: GPL-3.0-or-later
use std::{env, fs, path::PathBuf};

const MARK: &str = "floppaos.fortnite=1";
const KNOWN_KEYS: [&str; 3] = ["Fedora Secure Boot CA", "fedoraca", "Canonical Ltd. Master Certificate Authority"];
const OWN_KEY: &str = "FloppaOS Secure Boot key";
const COMMON_NAME: &[u8] = b"\x06\x03\x55\x04\x03";
const X509: &[u8] = b"\xa1\x59\xc0\xa5\xe4\x94\xa7\x4a\x87\xb5\xab\x15\x5c\x2b\xf0\x72";

struct Pc(PathBuf);

impl Pc {
    fn text(&self, path: &str) -> String {
        fs::read(self.0.join(path)).map(|b| String::from_utf8_lossy(&b).trim().to_string()).unwrap_or_default()
    }
    fn file(&self, path: &str) -> bool { self.0.join(path).is_file() }
    /// A variable of the PC's firmware, without its 4 bytes of attributes
    fn variable(&self, name: &str) -> Vec<u8> {
        let start = format!("{name}-");
        fs::read_dir(self.0.join("sys/firmware/efi/efivars")).into_iter().flatten().flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(&start))
            .find_map(|e| fs::read(e.path()).ok()).map(|b| b.get(4..).unwrap_or_default().to_vec()).unwrap_or_default()
    }
    /// Maker and number of every graphics card
    fn cards(&self) -> Vec<(String, u32)> {
        fs::read_dir(self.0.join("sys/bus/pci/devices")).into_iter().flatten().flatten().filter_map(|e| {
            let of = |what: &str| self.text(&format!("sys/bus/pci/devices/{}/{what}", e.file_name().to_string_lossy()));
            of("class").starts_with("0x03").then(|| (of("vendor"), u32::from_str_radix(of("device").trim_start_matches("0x"), 16).unwrap_or(0)))
        }).collect()
    }
}

fn find(all: &[u8], what: &[u8], from: usize) -> Option<usize> {
    all.get(from..)?.windows(what.len()).position(|w| w == what).map(|i| i + from)
}

/// The owner's name in a certificate: the last "common name" before the public key (first the issuer's, then the owner's)
fn certificate_name(der: &[u8]) -> String {
    let (mut name, mut at) = (String::new(), 0);
    for _ in 0..2 {
        let Some(i) = find(der, COMMON_NAME, at) else { break };
        let Some(&size) = der.get(i + 6).filter(|_| matches!(der[i + 5], 0x0c | 0x13)) else { break };
        name = String::from_utf8_lossy(&der[i + 7..der.len().min(i + 7 + size as usize)]).into();
        at = i + 7;
    }
    name
}

/// Owners of the keys shim trusts (EFI_SIGNATURE_LIST: type, list size, header size, entry size, entries)
fn keys(mut data: &[u8]) -> Vec<String> {
    let mut out = vec![];
    while data.len() >= 28 {
        let number = |i: usize| u32::from_le_bytes(data[i..i + 4].try_into().unwrap()) as usize;
        let (size, head, entry) = (number(16), number(20), number(24));
        if size < 28 || size > data.len() || entry == 0 { break }
        if &data[..16] == X509 {
            out.extend(data.get(28usize.saturating_add(head)..size).unwrap_or_default().chunks(entry).map(|e| certificate_name(e.get(16..).unwrap_or_default())));
        }
        data = &data[size..];
    }
    out
}

fn quoted(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => { o.push('\\'); o.push(c) }
            c if (c as u32) < 32 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o + "\""
}

fn main() {
    let pc = Pc(env::var_os("FLOPPAOS_ROOT").unwrap_or("/".into()).into()); // tests
    let line = pc.text("proc/cmdline");
    let running = line.split_whitespace().any(|w| w == MARK);
    let enrolled = keys(&pc.variable("MokListRT"));
    let cards = pc.cards();
    let newest = cards.iter().filter(|c| c.0 == "0x10de").map(|c| c.1).max();
    let new = newest.is_some_and(|n| n >= 0x1e00);
    let db = pc.variable("db");
    let lockdown = pc.text("sys/kernel/security/lockdown");
    let on = |name: &str| pc.variable(name).first() == Some(&1);
    // in use, or (the normal kernel leaves Intel's off) at least switched on in the PC's settings
    let iommu = fs::read_dir(pc.0.join("sys/class/iommu")).is_ok_and(|mut d| d.next().is_some())
        || !running && ["DMAR", "IVRS"].iter().any(|t| pc.0.join("sys/firmware/acpi/tables").join(t).exists());
    let foreign: Vec<String> = enrolled.iter().filter(|k| !KNOWN_KEYS.iter().any(|n| k.starts_with(n)) && !k.starts_with(OWN_KEY)).map(|k| quoted(k)).collect();
    let answer: [(&str, String); 21] = [
        ("uefi", pc.0.join("sys/firmware/efi").is_dir().to_string()),
        ("secure_boot", (on("SecureBoot") && !on("SetupMode")).to_string()),
        ("tpm", (pc.text("sys/class/tpm/tpm0/tpm_version_major") == "2").to_string()),
        ("iommu", iommu.to_string()),
        ("nvidia", newest.is_some().to_string()),
        ("old_card", (newest.is_some() && !new).to_string()),
        // Ubuntu's shim carries Microsoft's signature from 2011: this PC only knows the newer one
        ("no_start", (new && !db.is_empty() && find(&db, b"Microsoft Corporation UEFI CA 2011", 0).is_none()).to_string()),
        ("amd", cards.iter().any(|c| c.0 == "0x1002").to_string()),
        ("own_key", enrolled.iter().any(|k| k.starts_with(OWN_KEY)).to_string()),
        ("other_keys", format!("[{}]", foreign.join(", "))),
        ("installed", pc.file("usr/lib/floppaos-fortnite/vmlinuz").to_string()),
        ("on", pc.file("var/lib/floppaos-fortnite/on").to_string()),
        ("error", quoted(&pc.text("var/lib/floppaos-fortnite/error"))),
        ("own_set", pc.file("var/lib/floppaos-secureboot/MOK.crt").to_string()),
        ("own_code", quoted(&pc.text("var/lib/floppaos-secureboot/enroll-code"))),
        ("can_own", pc.file("usr/bin/floppaos-secureboot").to_string()),
        ("removing_key", pc.file("var/lib/floppaos-fortnite/code").to_string()),
        ("running", running.to_string()),
        ("lockdown", (lockdown.contains("[integrity]") || lockdown.contains("[confidentiality]")).to_string()),
        ("kexec_off", (pc.text("proc/sys/kernel/kexec_load_disabled") == "1").to_string()),
        ("bpf", pc.text("sys/kernel/security/lsm").split(',').any(|l| l == "bpf").to_string()),
    ];
    println!("{{{}}}", answer.iter().map(|(k, v)| format!("\"{k}\": {v}")).collect::<Vec<_>>().join(", "));
}
