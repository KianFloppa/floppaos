// The whole program on pretend systems: folders with the files that other Linux systems and PCs have. SPDX-License-Identifier: GPL-3.0-or-later
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::{env, fs, process};

struct System { dir: PathBuf }
impl System {
    fn new(name: &str, files: &[(&str, &str)]) -> System {
        let dir = env::temp_dir().join(format!("floppafetch-{}-{name}", process::id())); let _ = fs::remove_dir_all(&dir);
        let s = System { dir }; s.put("proc/sys/kernel/hostname", b"box\n"); for (p, t) in files { s.put(p, t.as_bytes()) } s
    }
    fn put(&self, p: &str, d: &[u8]) { let p = self.dir.join(p); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, d).unwrap() }
    fn run(&self, args: &[&str], vars: &[(&str, &str)]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_floppafetch")).args(args).current_dir(Path::new(env!("CARGO_MANIFEST_DIR"))).env_clear().env("FLOPPAFETCH_ROOT", &self.dir).env("HOME", self.dir.join("home")).env("USER", "sam").envs(vars.iter().copied()).output().unwrap()
    }
    fn list(&self, vars: &[(&str, &str)]) -> Vec<String> { let o = self.run(&[], vars); assert!(o.status.success() && o.stderr.is_empty()); String::from_utf8(o.stdout).unwrap().lines().filter(|l| !l.starts_with("Disk")).map(String::from).collect() }
}
impl Drop for System { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.dir); } }
fn err(o: &Output) -> String { String::from_utf8(o.stderr.clone()).unwrap() }

const PCI: &str = "# list\n1002  Advanced Micro Devices, Inc. [AMD/ATI]\n\t15bf  Phoenix1\n10de  NVIDIA Corporation\n\t28e0  AD107M [GeForce RTX 4060 Max-Q / Mobile]\n1af4  Red Hat, Inc.\n\t1050  Virtio 1.0 GPU\n8086  Intel Corporation\n\t0000  Nothing\n\ta7a0  Raptor Lake-P [Iris Xe Graphics]\n";

#[test]
fn ubuntu_laptop_with_two_cards() {
    let s = System::new("ubuntu", &[
        ("etc/os-release", "PRETTY_NAME=\"Ubuntu 26.04 LTS\"\nNAME=\"Ubuntu\"\n"), ("usr/share/misc/pci.ids", PCI),
        ("var/lib/dpkg/status", "Package: bash\nStatus: install ok installed\nVersion: 5.2.37-2ubuntu3\n\nPackage: gnome-shell\nStatus: hold ok installed\nVersion: 48.2-0ubuntu1~26.04\n\nPackage: mesa-vulkan-drivers\nStatus: deinstall ok config-files\nVersion: 1.0-1\n\nPackage: mesa-vulkan-drivers\nStatus: install ok installed\nVersion: 1:25.0.7+ds-0ubuntu2\n"),
        ("proc/self/stat", "900 (floppafetch) R 800 900 800 34816 900"), ("proc/800/stat", "800 (bash) S 700 800 800 34816 900"), ("proc/800/comm", "bash\n"), ("proc/700/stat", "700 (gnome-terminal-) S 1 700 700 0 -1"), ("proc/700/comm", "gnome-terminal-\n"), ("proc/650/comm", "gnome-shell\n"),
        ("sys/class/drm/card0/device/vendor", "0x8086\n"), ("sys/class/drm/card0/device/device", "0xa7a0\n"), ("sys/class/drm/card1/device/vendor", "0x10de\n"), ("sys/class/drm/card1/device/device", "0x28e0\n"), ("sys/class/drm/card0-eDP-1/enabled", "enabled\n"), ("sys/class/drm/card0-eDP-1/modes", "1920x1200\n1920x1080\n"), ("sys/class/drm/card0-HDMI-A-1/enabled", "disabled\n"), ("sys/class/drm/card0-HDMI-A-1/modes", ""),
        ("proc/cpuinfo", "processor\t: 0\nmodel name\t: 13th Gen Intel(R) Core(TM) i7-1360P\nsiblings\t: 16\ncpu cores\t: 12\n"), ("sys/devices/system/cpu/online", "0-15\n"),
        ("sys/class/power_supply/BAT0/type", "Battery\n"), ("sys/class/power_supply/BAT0/capacity", "83\n"), ("sys/class/power_supply/BAT0/status", "Charging\n"), ("sys/class/power_supply/hidpp_battery_0/type", "Battery\n"), ("sys/class/power_supply/hidpp_battery_0/scope", "Device\n"), ("sys/class/power_supply/hidpp_battery_0/capacity", "50\n"),
        ("proc/meminfo", "MemTotal: 16000000 kB\nMemAvailable: 8000000 kB\nSwapTotal: 0 kB\nSwapFree: 0 kB\n"),
    ]);
    assert_eq!(s.list(&[("XDG_CURRENT_DESKTOP", "ubuntu:GNOME"), ("XDG_SESSION_TYPE", "wayland")]), ["OS: Ubuntu 26.04 LTS", "Packages: 3", "Shell: bash 5.2.37", "Display: 1920x1200", "Desktop: GNOME 48.2 (Wayland)", "Window Manager: Mutter", "Terminal: gnome-terminal", "CPU: 13th Gen Intel Core i7-1360P (12 cores, 16 threads)", "GPU: Intel Iris Xe Graphics", "GPU: NVIDIA GeForce RTX 4060 Max-Q / Mobile", "Driver: Mesa 25.0.7", "Memory: 7.63 GiB / 15.26 GiB (50%)", "Battery: 83%, charging"]);
}
#[test]
fn fedora_and_opensuse() {
    let s = System::new("fedora", &[("usr/lib/os-release", "NAME=\"Fedora Linux\"\nPRETTY_NAME=\"Fedora Linux 43 (KDE Plasma Desktop Edition)\"\n"), ("usr/share/wayland-sessions/plasma.desktop", "[Desktop Entry]\nX-KDE-PluginInfo-Version=6.5.3\n"), ("usr/lib64/libgallium-25.2.7.so", ""), ("usr/share/hwdata/pci.ids", PCI), ("sys/class/drm/card1/device/vendor", "0x1002"), ("sys/class/drm/card1/device/device", "0x15bf"), ("sys/class/drm/card1/device/revision", "0xc7"), ("usr/share/libdrm/amdgpu.ids", "# x\n1.0.0\n15BF,\tC7,\tAMD Radeon 780M Graphics\n")]);
    let want = |n: &str| ["OS: Fedora Linux 43 (KDE Plasma Desktop Edition)".to_string(), format!("Packages: {n}"), "Desktop: KDE Plasma 6.5.3".into(), "GPU: AMD Radeon 780M Graphics".into(), "Driver: Mesa 25.2.7".into()];
    s.put("usr/lib/sysimage/rpm/rpmdb.sqlite", include_bytes!("data/rpm.sqlite")); s.put("usr/lib/sysimage/rpm/rpmdb.sqlite-wal", b"");
    assert_eq!(s.list(&[("XDG_CURRENT_DESKTOP", "KDE")]), want("1234"));
    s.put("usr/lib/sysimage/rpm/rpmdb.sqlite-wal", b"something new"); assert!(!s.list(&[]).iter().any(|l| l.starts_with("Packages")));
    fs::remove_file(s.dir.join("usr/lib/sysimage/rpm/rpmdb.sqlite")).unwrap(); s.put("usr/lib/sysimage/rpm/Packages.db", include_bytes!("data/rpm-ndb.db"));
    assert_eq!(s.list(&[("XDG_CURRENT_DESKTOP", "KDE")]), want("6"));
}
#[test]
fn damaged_databases() {
    let (good, mut x) = (include_bytes!("data/rpm.sqlite").to_vec(), 99u64);
    let s = System::new("damaged", &[]);
    for i in 0..150 {
        let mut d = good.clone();
        for _ in 0..40 { x ^= x << 13; x ^= x >> 7; x ^= x << 17; let n = d.len(); d[(x >> 8) as usize % if i % 2 == 0 { 2048 } else { n }] = x as u8 }
        d.truncate(if i % 5 == 0 { (x >> 20) as usize % d.len() } else { d.len() });
        s.put("var/lib/rpm/rpmdb.sqlite", &d); s.list(&[]);
    }
}
#[test]
fn nixos_with_hyprland() {
    let s = System::new("nixos", &[("etc/os-release", "PRETTY_NAME='NixOS 26.05 (Yarara)'\n"), ("proc/self/stat", "90 (floppafetch) R 80 90 80 7 90"), ("proc/80/stat", "80 (fish) S 70 1 1 7 1"), ("proc/80/comm", "fish\n"), ("proc/70/stat", "70 (.kitty-wrapped) S 1 1 1 0 1"), ("proc/70/comm", ".kitty-wrapped\n"), ("proc/60/comm", ".Hyprland-wrapp\n"), ("run/opengl-driver/lib/libgallium-25.1.0.so", ""), ("sys/class/drm/card0/device/vendor", "0x1002"), ("sys/class/drm/card0/device/device", "0x7590")]);
    assert_eq!(s.list(&[("XDG_CURRENT_DESKTOP", "Hyprland"), ("XDG_SESSION_TYPE", "wayland")]), ["OS: NixOS 26.05 (Yarara)", "Shell: fish", "Window Manager: Hyprland (Wayland)", "Terminal: kitty", "GPU: AMD graphics (1002:7590)", "Driver: Mesa 25.1.0"]);
}
#[test]
fn alpine_on_a_little_arm_board() {
    let arm = "processor\t: 0\nBogoMIPS\t: 108.00\nCPU implementer\t: 0x41\nCPU part\t: 0xd0b\n\n";
    let s = System::new("alpine", &[("etc/os-release", "PRETTY_NAME=\"Alpine Linux v3.23\"\n"), ("lib/apk/db/installed", "C:x\nP:musl\nV:1.2.5-r9\n\nC:y\nP:sway\nV:1.11-r2\n\nC:z\nP:mesa\nV:25.2.1-r0\n"), ("proc/device-tree/model", "Raspberry Pi 5 Model B Rev 1.0\0"), ("proc/cpuinfo", &arm.repeat(4)), ("sys/devices/system/cpu/online", "0-3"), ("proc/51/comm", "sway"), ("sys/class/drm/card0/dev", "226:0")]);
    assert_eq!(s.list(&[("XDG_CURRENT_DESKTOP", "sway"), ("XDG_SESSION_TYPE", "wayland")]), ["OS: Alpine Linux v3.23", "Computer: Raspberry Pi 5 Model B Rev 1.0", "Packages: 3", "Window Manager: Sway 1.11 (Wayland)", "CPU: Cortex-A76 (4 threads)"]);
    s.put("proc/cpuinfo", [arm.replace("d0b", "d05"), arm.into()].concat().as_bytes()); assert!(s.list(&[]).contains(&"CPU: 1 x Cortex-A55, 1 x Cortex-A76 (2 threads)".into()));
    s.put("proc/cpuinfo", arm.replace("d0b", "fff").as_bytes()); assert!(s.list(&[]).contains(&"CPU: 1 thread".into())); // not known: no name
}
#[test]
fn virtual_pc_over_ssh() {
    // four processors with one core each, a card without a driver, and no window: started over ssh
    let cpu: String = (0..4).map(|i| format!("processor\t: {i}\nmodel name\t: QEMU Virtual CPU version 2.5+\nsiblings\t: 1\ncpu cores\t: 1\n\n")).collect();
    let s = System::new("vm", &[("etc/os-release", "PRETTY_NAME=\"CachyOS\"\n"), ("var/lib/pacman/local/zsh-5.9-5/desc", ""), ("var/lib/pacman/local/mesa-2:25.3.1-1/desc", ""), ("var/lib/pacman/local/ALPM_DB_VERSION", "9"), ("proc/cpuinfo", &cpu), ("sys/devices/system/cpu/online", "0-3"), ("usr/share/hwdata/pci.ids", PCI),
        ("sys/bus/pci/devices/0000:00:02.0/class", "0x030000"), ("sys/bus/pci/devices/0000:00:02.0/vendor", "0x1af4"), ("sys/bus/pci/devices/0000:00:02.0/device", "0x1050"), ("sys/bus/pci/devices/0000:00:03.0/class", "0x020000"),
        ("proc/self/stat", "90 (floppafetch) R 80 90 80 7 90"), ("proc/80/stat", "80 (zsh) S 70 1 1 7 1"), ("proc/80/comm", "zsh"), ("proc/70/stat", "70 (sshd-session) S 60 1 1 0 1"), ("proc/70/comm", "sshd-session")]);
    assert_eq!(s.list(&[]), ["OS: CachyOS", "Packages: 2", "Shell: zsh 5.9", "CPU: QEMU Virtual CPU version 2.5+ (4 cores, 4 threads)", "GPU: Virtio 1.0 GPU", "Driver: Mesa 25.3.1"]);
}
#[test]
fn a_shell_as_another_user_is_not_the_window() {
    // zsh in Konsole, in it sudo with its own terminal line, in it bash
    let s = System::new("sudo", &[("proc/self/stat", "90 (floppafetch) R 80 90 80 8 90"), ("proc/80/stat", "80 (bash) S 75 1 1 8 1"), ("proc/80/comm", "bash"), ("proc/75/stat", "75 (sudo) S 70 1 1 7 1"), ("proc/75/comm", "sudo"), ("proc/70/stat", "70 (zsh) S 60 1 1 7 1"), ("proc/70/comm", "zsh"), ("proc/60/stat", "60 (konsole) S 1 1 1 0 1"), ("proc/60/comm", "konsole")]);
    assert_eq!(s.list(&[]), ["Shell: bash", "Terminal: konsole"]);
}
#[test]
fn desktops() {
    let s = System::new("desktops", &[]);
    for (from, to) in [("Budgie:GNOME", "Budgie"), ("X-Cinnamon", "Cinnamon"), ("pop:GNOME", "GNOME"), ("XFCE", "Xfce"), ("i3", "i3"), ("GNOME-Classic:GNOME", "GNOME"), ("KDE", "KDE Plasma")] { assert_eq!(s.list(&[("XDG_CURRENT_DESKTOP", from), ("XDG_SESSION_TYPE", "x11")]), [format!("Desktop: {to} (X11)")]) }
}
#[test]
fn nothing_but_an_empty_folder() { let s = System::new("empty", &[]); assert_eq!(s.list(&[]), Vec::<String>::new()); assert!(s.run(&["--color"], &[]).status.success()) }
#[test]
fn no_escapes_from_files() {
    let bad = "\x1b]0;x\x07\x1b[2J\u{9b}5m";
    let s = System::new("escapes", &[("etc/os-release", &format!("PRETTY_NAME=\"A{bad}B\"\n")), ("proc/sys/kernel/hostname", &format!("h{bad}")), ("proc/sys/kernel/osrelease", &format!("6{bad}")), ("proc/self/stat", "90 (floppafetch) R 80 90 80 7 90"), ("proc/80/stat", "80 (bash) S 70 1 1 7 1"), ("proc/80/comm", "bash"), ("proc/70/stat", "70 (x) S 1 1 1 0 1"), ("proc/70/comm", &format!("t{}", &bad[..8])), ("proc/mounts", &format!("/dev/a / ext4{bad} rw 0 0\n"))]);
    for a in ["--color", "--plain"] {
        let o = s.run(&[a], &[("USER", bad), ("XDG_CURRENT_DESKTOP", bad)]); let t = String::from_utf8(o.stdout).unwrap();
        // what is left after our own colours are taken out has no control characters
        let mut rest = String::new(); let mut c = t.chars().peekable();
        while let Some(x) = c.next() { if x == '\x1b' { assert_eq!(c.next(), Some('[')); let end = c.find(|x| !x.is_ascii_digit() && *x != ';'); assert_eq!(end, Some('m')); assert_eq!(a, "--color") } else { rest.push(x) } }
        assert!(rest.chars().all(|c| c == '\n' || !c.is_control()), "{rest:?}"); assert!(rest.contains("OS: A]0;x[2J5mB"), "{rest:?}");
    }
}
#[test]
fn an_own_picture_from_start_to_end() {
    let s = System::new("picture", &[]); let png = s.dir.join("a b.png"); let png = png.to_str().unwrap();
    let normal = s.run(&["--color"], &[]).stdout;
    fs::copy("example/balloon.png", png).unwrap();
    let first = s.run(&["--color", "--picture", png], &[]); assert_eq!(err(&first), ""); assert!(String::from_utf8_lossy(&first.stdout).contains('▀') && first.stdout != normal);
    fs::rename(png, s.dir.join("gone.png")).unwrap(); assert_eq!(s.run(&["--color"], &[]).stdout, first.stdout); // no PNG is needed any more
    let o = s.run(&["--width", "20"], &[]); assert_eq!(o.status.code(), Some(1)); assert!(err(&o).contains("There is no file"));
    fs::rename(s.dir.join("gone.png"), png).unwrap(); let small = s.run(&["--color", "--width=20", "--letters"], &[]).stdout; assert!(small.len() < first.stdout.len() && !String::from_utf8_lossy(&small).contains('▀')); assert_eq!(s.run(&["--color"], &[]).stdout, small);
    let kept = s.dir.join("home/.config/floppafetch/picture"); let whole = fs::read(&kept).unwrap(); // damaged: the caracal again, no crash
    for n in 0..60 { fs::write(&kept, &whole[..n]).unwrap(); assert_eq!(s.run(&["--color"], &[]).stdout, normal) }
    assert_eq!(s.run(&["--color", "--picture", "caracal"], &[]).stdout, normal); assert!(!kept.exists()); assert_eq!(s.run(&["--color", "--picture", "caracal"], &[]).stdout, normal);
    let o = s.run(&["--picture", png], &[("XDG_CONFIG_HOME", s.dir.join("other").to_str().unwrap())]); assert!(o.status.success() && s.dir.join("other/floppafetch/picture").exists() && !kept.exists());
}
#[test]
fn messages() {
    let s = System::new("messages", &[("x.jpg", "")]); s.put("x.jpg", &[0xff, 0xd8, 0xff, 0xe0]); s.put("x\x1b[2J.png", b"text");
    let f = |n: &str| s.dir.join(n).to_str().unwrap().to_string();
    let t = |a: &[&str], code, has: &str| { let o = s.run(a, &[]); assert_eq!(o.status.code(), Some(code), "{a:?}"); assert!(err(&o).contains(has) && !err(&o).contains('\x1b'), "{}", err(&o)); assert!(o.stdout.is_empty()) };
    t(&["--pictur"], 2, "unknown option --pictur"); t(&["x"], 2, "unknown option x"); t(&["--plain=1"], 2, "unknown option"); t(&["--picture"], 2, "needs a PNG"); t(&["--width", "3"], 2, "4 to 200"); t(&["--width", "50"], 2, "add --picture"); t(&["--picture", "caracal", "--letters"], 2, "own picture");
    t(&["--picture", &f("x.jpg")], 1, "is a JPEG picture"); t(&["--picture", &f("x\x1b[2J.png")], 1, "not a PNG"); t(&["--picture", &f("none")], 1, "There is no file"); t(&["--picture", "/dev/zero"], 1, "is not a file"); t(&["--picture", "tests/data/interlaced.png"], 1, "interlaced");
    assert_eq!(s.run(&["--version"], &[]).stdout, format!("floppafetch {}\n", env!("CARGO_PKG_VERSION")).as_bytes()); assert!(s.run(&["-h"], &[]).stdout.starts_with(b"Floppa Fetch"));
    s.put("home", b"a file, so nothing can be kept there"); let o = s.run(&["--picture", "example/balloon.png"], &[]); assert_eq!(o.status.code(), Some(1)); assert!(err(&o).contains("could not be remembered"));
}
