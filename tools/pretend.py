"""Makes pretend systems for the pictures in the README: python3 tools/pretend.py FOLDER. Names of people and PCs are made up. SPDX-License-Identifier: GPL-3.0-or-later"""
import sys
from pathlib import Path
def put(root, files):
    for p, t in files.items():
        f = root / p; f.parent.mkdir(parents=True, exist_ok=True); f.write_bytes(t if isinstance(t, bytes) else t.encode())
def edid(name): return bytes(72) + b"\0\0\0\xfc\0" + (name + "\n").ljust(13).encode() + bytes(38)
def line(terminal, shell): return {"proc/self/stat": "90 (floppafetch) R 80 90 80 7 90", "proc/80/stat": f"80 ({shell}) S 70 1 1 7 1", "proc/80/comm": shell, "proc/70/stat": f"70 ({terminal}) S 1 1 1 0 1", "proc/70/comm": terminal}
def cpu(name, cores, threads): return f"processor\t: 0\nmodel name\t: {name}\nsiblings\t: {threads}\ncpu cores\t: {cores}\n"
def ram(all_, left, swap, free): return f"MemTotal: {all_} kB\nMemAvailable: {left} kB\nSwapTotal: {swap} kB\nSwapFree: {free} kB\n"
out = Path(sys.argv[1])
# a PC with Arch and KDE
put(out / "arch", {"etc/os-release": 'PRETTY_NAME="Arch Linux"\n', "proc/sys/kernel/hostname": "desk", "proc/sys/kernel/osrelease": "7.3.11-arch1-2", "proc/uptime": "10200.5 1", "proc/mounts": "/dev/a / btrfs rw 0 0\n", "proc/60/comm": "kwin_wayland", **line("konsole", "bash"),
    **{f"var/lib/pacman/local/{n}/desc": "" for n in ["bash-5.3.20-1", "plasma-workspace-6.8.4-1", "vulkan-radeon-1:26.3.3-1"] + [f"p{i}-1-1" for i in range(945)]}, "proc/cpuinfo": cpu("AMD Ryzen 7 7700X 8-Core Processor", 8, 16), "sys/devices/system/cpu/online": "0-15", "proc/meminfo": ram(32505856, 25595000, 16777216, 16309000),
    "sys/class/drm/card1/device/vendor": "0x1002", "sys/class/drm/card1/device/device": "0x747e", "sys/class/drm/card1/device/revision": "0xc8", "sys/class/drm/card1/device/mem_info_vram_total": str(16 << 30), "usr/share/libdrm/amdgpu.ids": "747E,\tC8,\tAMD Radeon RX 7800 XT\n",
    "sys/class/drm/card1-DP-1/enabled": "enabled", "sys/class/drm/card1-DP-1/modes": "2560x1440\n", "sys/class/drm/card1-DP-1/edid": edid("MAIN 27Q")})
# a laptop with Fedora and GNOME
put(out / "fedora", {"etc/os-release": 'PRETTY_NAME="Fedora Linux 43 (Workstation Edition)"\n', "proc/sys/kernel/hostname": "laptop", "proc/sys/kernel/osrelease": "6.18.9-200.fc43.x86_64", "proc/uptime": "96000.5 1", "proc/mounts": "/dev/a / btrfs rw 0 0\n", "proc/60/comm": "gnome-shell", **line("ptyxis-agent", "zsh"),
    "usr/lib/sysimage/rpm/rpmdb.sqlite": (Path(__file__).resolve().parent.parent / "tests/data/rpm.sqlite").read_bytes(), "usr/lib64/libgallium-25.2.7.so": "", "proc/cpuinfo": cpu("AMD Ryzen 7 7840U w/ Radeon 780M Graphics", 8, 16), "sys/devices/system/cpu/online": "0-15", "proc/meminfo": ram(15728640, 9800000, 8388608, 8388608),
    "sys/class/drm/card1/device/vendor": "0x1002", "sys/class/drm/card1/device/device": "0x15bf", "sys/class/drm/card1/device/revision": "0xc7", "usr/share/libdrm/amdgpu.ids": "15BF,\tC7,\tAMD Radeon 780M Graphics\n", "sys/class/drm/card1-eDP-1/enabled": "enabled", "sys/class/drm/card1-eDP-1/modes": "2256x1504\n",
    "sys/class/power_supply/BAT1/type": "Battery", "sys/class/power_supply/BAT1/capacity": "83", "sys/class/power_supply/BAT1/status": "Discharging"})
