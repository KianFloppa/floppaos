// SPDX-License-Identifier: GPL-3.0-or-later
//! FloppaOS Dual Boot: everything except the window (src/main.rs). See ../README.md.
pub mod awake;
pub mod check;
pub mod disk;
pub mod download;
pub mod efi;
pub mod iso;
pub mod mft;
pub mod pagefile;
pub mod payload;
pub mod progress;
pub mod report;
pub mod shrink;
pub mod steps;
pub mod update;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MIB: u64 = 1024 * 1024;
pub const GIB: u64 = 1024 * MIB;
