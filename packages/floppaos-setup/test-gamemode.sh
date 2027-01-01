#!/bin/bash
# Test of Game Mode with a pretend PC (a folder) and a pretend power-profiles-daemon on a bus of its own.
# Needs rustc, dbus-daemon, python3-dbus and python3-gi. SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
cd "$(dirname "$0")"; T="$(mktemp -d)"; trap 'kill $(jobs -p) 2>/dev/null || true; rm -rf "$T"' EXIT
rustc --edition 2024 --test gamemode.rs -o "$T/unit"; "$T/unit" | grep 'test result'
sed 's/^const EVERY: Duration = .*/const EVERY: Duration = Duration::from_millis(200);/' gamemode.rs > "$T/fast.rs"; rustc --edition 2024 -O "$T/fast.rs" -o "$T/gm"
R="$T/root"; export FLOPPAOS_GAMEMODE_ROOT="$R" FLOPPAOS_GAMEMODE_BUS="$T/bus"
C="$R/sys/fs/cgroup"; G=/user.slice/user-1000.slice/user@1000.service/app.slice; S="$G/app-steam@1.service"; card="drm/0000:03:00.0/vram0"
mkdir -p "$R/proc/sys/kernel" "$R/proc/10" "$C$S" "$R/sys/bus/platform/drivers/amd_x3d_vcache/AMDI0101:00" "$R/run"
echo 1 > "$R/proc/sys/kernel/split_lock_mitigate"; echo frequency > "$R/sys/bus/platform/drivers/amd_x3d_vcache/AMDI0101:00/amd_x3d_mode"
printf 'flags\t\t: fpu bus_lock_detect sse\n' > "$R/proc/cpuinfo"; echo "$card 8573157376" > "$C/dmem.capacity"
p=""; echo "cpu memory" > "$C/cgroup.subtree_control"
IFS=/; for d in ${S#/}; do p="$p/$d"; echo "cpu memory" > "$C$p/cgroup.subtree_control"; echo "$card 0" > "$C$p/dmem.low"; done; unset IFS; echo 100 > "$C$S/cpu.weight"
echo steam > "$R/proc/10/comm"
O="${S%/*}/app-browser@2.service" V="${S%/*}/app-discord@3.service" BG="${G%/*}/background.slice"; for x in "$O:21:chrome" "$V:22:Discord" "$BG:23:baloo_file"; do IFS=: read -r g p n <<< "$x"; mkdir -p "$C$g" "$R/proc/$p"; echo 100 > "$C$g/cpu.weight"; echo 0 > "$C$g/cpu.idle"; echo "$p" > "$C$g/cgroup.procs"; echo "$n" > "$R/proc/$p/comm"; done
# since app-limits, Discord and the browser have groups inside theirs: the processes are in there
mv "$C$V/cgroup.procs" "$C$V/procs"; mkdir "$C$V/main"; mv "$C$V/procs" "$C$V/main/cgroup.procs"; : > "$C$V/cgroup.procs"
mkdir "$C$O/tab-24" "$C$V/main/x"; mkdir "$R/proc/24" "$R/proc/25"; echo 24 > "$C$O/tab-24/cgroup.procs"; echo 25 > "$C$V/main/x/cgroup.procs"; echo chrome > "$R/proc/24/comm"; echo Discord > "$R/proc/25/comm"
for x in 21:0 24:300 25:300; do echo "${x#*:}" > "$R/proc/${x%:*}/oom_score_adj"; done; : > "$C$O/memory.reclaim"; : > "$C$V/memory.reclaim"
first() { echo "$(cat "$R/proc/21/oom_score_adj") $(cat "$R/proc/24/oom_score_adj") $(cat "$R/proc/25/oom_score_adj")"; }
idle() { echo "$(cat "$C$O/cpu.idle") $(cat "$C$V/cpu.idle") $(cat "$C$BG/cpu.idle")"; }; mkdir -p "$R/proc/sys/vm" "$R/sys/kernel/mm/transparent_hugepage"; echo 20 > "$R/proc/sys/vm/compaction_proactiveness"; echo 15000 > "$R/proc/sys/vm/watermark_boost_factor"; echo 1 > "$R/proc/sys/kernel/nmi_watchdog"; echo "always [madvise] never" > "$R/sys/kernel/mm/transparent_hugepage/enabled"; echo "MemTotal: 32000000 kB" > "$R/proc/meminfo"
mkdir -p "$C/system.slice"; echo 100 > "$C/system.slice/cpu.weight"
rest() { cat "$C/system.slice/cpu.weight"; }
mem() { echo "$(cat "$R/proc/sys/vm/compaction_proactiveness") $(cat "$R/proc/sys/vm/watermark_boost_factor") $(cat "$R/proc/sys/kernel/nmi_watchdog") $(cat "$R/sys/kernel/mm/transparent_hugepage/enabled")"; }
B="$R/sys/class/hwmon/hwmon4"; mkdir -p "$B"; echo nct6799 > "$B/name"; for n in 1 2 3; do echo 900 > "$B/fan${n}_input"; echo 9$n > "$B/pwm$n"; echo 5 > "$B/pwm${n}_enable"; done; echo 0 > "$B/fan3_input"
fans() { local f; for f in pwm1 pwm1_enable pwm2 pwm2_enable pwm3; do echo -n "$(cat "$B/$f") "; done; }
D="$R/sys/class/drm/card1/device"; mkdir -p "$D/hwmon/hwmon3" "$R/sys/class/hwmon/hwmon1"; echo 8573157376 > "$D/mem_info_vram_total"; echo 61 > "$D/gpu_busy_percent"
echo 68000 > "$D/hwmon/hwmon3/temp1_input"; echo k10temp > "$R/sys/class/hwmon/hwmon1/name"; echo 91125 > "$R/sys/class/hwmon/hwmon1/temp1_input"
cat > "$T/ppd.py" <<'P'
import dbus, dbus.service, dbus.mainloop.glib, sys
from gi.repository import GLib
dbus.mainloop.glib.DBusGMainLoop(set_as_default=True); bus = dbus.bus.BusConnection(sys.argv[1]); N = "org.freedesktop.UPower.PowerProfiles"
class P(dbus.service.Object):
    @dbus.service.method(N, in_signature="sss", out_signature="u", sender_keyword="who")
    def HoldProfile(self, p, r, a, who=None):
        print("hold", p, r, a, flush=True); bus.watch_name_owner(who, lambda o: o or print("released", flush=True)); return 7
n = dbus.service.BusName(N, bus); P(bus, "/org/freedesktop/UPower/PowerProfiles"); print("ready", flush=True); GLib.MainLoop().run()
P
dbus-daemon --session --nofork --address="unix:path=$T/bus" 2>/dev/null & sleep 0.5
"${PYTHON:-python3}" "$T/ppd.py" "unix:path=$T/bus" > "$T/ppd" 2>&1 & sleep 1
"$T/gm" daemon > "$T/log" 2>&1 & gm=$!; sleep 1
is() { if [ "$2" = "$3" ]; then echo "ok $1"; else echo "FAIL $1: '$2' instead of '$3'"; cat "$T/log" "$T/ppd"; exit 1; fi; }
split() { cat "$R/proc/sys/kernel/split_lock_mitigate"; }; low() { cat "$C$S/dmem.low"; }; x3d() { cat "$R/sys/bus/platform/drivers/amd_x3d_vcache/"*/amd_x3d_mode; }
is "nothing changed without a game" "$(split) $(x3d) $(grep -c hold "$T/ppd" || true)" "1 frequency 0"
is "video memory is counted from sign-in on" "$(cat "$C$G/cgroup.subtree_control")" "+dmem"
game() {
  mkdir "$R/proc/$1"; printf '%s (reaper) S 1 1 1 0 -1 0 0 0 0 0 0 0 0 0 20 0 1 0 %s 0 0\n' "$1" "$2" > "$R/proc/$1/stat"; echo "0::$S" > "$R/proc/$1/cgroup"
  printf '/s/reaper\0SteamLaunch\0AppId=2073850\0--\0/s/steamapps/common/Proton 11/proton\0waitforexitandrun\0/s/steamapps/common/THE FINALS/Discovery.exe\0' > "$R/proc/$1/cmdline"; echo reaper > "$R/proc/$1/comm"; }
game 77 5000; sleep 1.2
is "game: split lock, x3d" "$(split) $(x3d)" "0 cache"
is "game: its video memory is protected" "$(low)" "$card 7501512704"
is "game: the processor has 91 degrees, all fans that turn go up" "$(fans)" "255 1 255 1 93 "
is "game: processor time" "$(cat "$C$S/cpu.weight")" 300
is "game: browser and background step back, voice does not" "$(idle)" "1 0 1"
is "game: a tab goes before the game when the memory is full, voice does not" "$(first)" "0 900 300"
is "game: with enough memory nothing is packed away" "$(cat "$C$O/memory.reclaim")" ""
printf 'MemTotal: 32000000 kB\nMemAvailable: 900000 kB\nSwapFree: 8000000 kB\n' > "$R/proc/meminfo"; sleep 0.7
is "game: with little memory left the browser makes room, voice does not" "$(cat "$C$O/memory.reclaim") $(cat "$C$V/memory.reclaim")" "128M "
is "a weekly job waits while the game runs" "$(timeout 1 "$T/gm" wait; echo $?)" 124
mkdir "$C$O/tab-26" "$R/proc/26"; echo chrome > "$R/proc/26/comm"; echo 300 > "$R/proc/26/oom_score_adj"; echo 26 > "$C$O/tab-26/cgroup.procs"; sleep 1.2; is "game: a tab opened during it goes first as well" "$(cat "$R/proc/26/oom_score_adj")" 900
is "game: memory is left alone" "$(mem)" "0 0 0 always"
is "game: services of the system get a tenth" "$(rest)" 10
is "game: power profile held" "$(grep hold "$T/ppd")" "hold performance THE FINALS floppaos-gamemode"
python3 -c "import json,sys; d=json.loads(sys.argv[1]); assert d['game']=='THE FINALS' and d['power'] and d['split_lock'] and d['vram'] and d['x3d'],d" "$("$T/gm" status)"; echo "ok status"
sleep 6.5
python3 -c "import json,sys; d=json.loads(sys.argv[1])['last']; assert (d['gpu'],d['gpu_hot'],d['cpu_hot'])==(61,68,91),d" "$("$T/gm" status)"; echo "ok load and heat during the game"
rm -r "$R/proc/77"; sleep 1
is "game over: all back" "$(split) $(x3d) $(low) $(grep -c released "$T/ppd") $(cat "$C$S/cpu.weight")" "1 frequency $card 0 1 100"
is "game over: the tab is like any other again" "$(first)" "0 300 300"
is "a weekly job starts after the game" "$(timeout 1 "$T/gm" wait; echo $?)" 0
is "game over: services as before" "$(rest)" 100
is "game over: nobody steps back any more" "$(idle)" "0 0 0"; is "game over: memory as before" "$(mem)" "20 15000 1 madvise"; echo "always [madvise] never" > "$R/sys/kernel/mm/transparent_hugepage/enabled"
is "game over: the fans are the BIOS's again" "$(fans)" "91 5 92 5 93 "; echo 60000 > "$R/sys/class/hwmon/hwmon1/temp1_input"
"$T/gm" fans full; game 79 5900; sleep 1.2; is "always full" "$(fans)" "255 1 255 1 93 "; "$T/gm" fans bios; sleep 0.6; is "left to the BIOS" "$(fans)" "91 5 92 5 93 "; "$T/gm" fans hot; sleep 0.6
echo 88000 > "$R/sys/class/hwmon/hwmon1/temp1_input"; sleep 0.6; is "hot: up" "$(fans)" "255 1 255 1 93 "; echo 70000 > "$R/sys/class/hwmon/hwmon1/temp1_input"; sleep 0.8; is "cool for a moment: they stay" "$(fans)" "255 1 255 1 93 "; sleep 1.6; is "cool for longer: back" "$(fans)" "91 5 92 5 93 "; is "the page sees them" "$("$T/gm" page | grep -o '"fans":{[^}]*}')" '"fans":{"mode":"hot","all":[[900,35],[900,36]],"own":false,"hot":86}'; rm -r "$R/proc/79"; sleep 0.8
game 78 6000; sleep 1.2; is "second game" "$(split)" 0
# the card is full: a word about the app that holds the most of it, once
python3 - "$R/run/floppaos-usage.sock" <<'P' &
import socket, sys
s = socket.socket(socket.AF_UNIX); s.bind(sys.argv[1]); s.listen()
while True:
    c, _ = s.accept(); q = c.recv(9); assert q in (b"v", b"g"); c.sendall(b'{"vram":[["THE FINALS",7000000000],["Desktop",900000000],["Floppa Browser",1500000000]]}\n' if q == b"v" else b'{"gpu":[["THE FINALS",88.0],["Floppa Browser",6.5],["Desktop",2.5]]}\n'); c.close()
P
echo 8000000000 > "$D/mem_info_vram_used"; sleep 1.6; is "enough graphics memory: not a word" "$(grep -c 'card is full' "$T/log" || true)" 0
echo 8500000000 > "$D/mem_info_vram_used"; sleep 3; is "full: said once" "$(grep 'card is full' "$T/log")" "the card is full, Floppa Browser holds 1430 MB"
is "what the message says" "$(cat "$R/run/floppaos-gamemode/note")" "The graphics card's memory is full
Floppa Browser uses 1.4 GB of it. Close it if the game stutters."; echo 1000000000 > "$D/mem_info_vram_used"
sleep 7; is "what other programs took from the card" "$("$T/gm" status | grep -o '"others":[^}]*')" '"others":[["Floppa Browser",6.5],["Desktop",2.5]]'
# tuning
H="$D/hwmon/hwmon3"; echo 160000000 > "$H/power1_cap"; echo 182000000 > "$H/power1_cap_max"; mkdir -p "$R/sys/module/amdgpu/parameters" "$R/var/lib/floppaos-gamemode" "$R/sys/class/devcoredump"
printf 'OD_SCLK_OFFSET:\n0Mhz\nOD_VDDGFX_OFFSET:\n0mV\nOD_RANGE:\nSCLK_OFFSET: -500Mhz 1000Mhz\nVDDGFX_OFFSET: -200mv 0mv\n' > "$D/pp_od_clk_voltage"; od="$(cat "$D/pp_od_clk_voltage")"; echo 0xfff7bfff > "$R/sys/module/amdgpu/parameters/ppfeaturemask"
next() { rm -r "$R/proc/$1"; sleep 1; printf '%s\n' "$od" > "$D/pp_od_clk_voltage"; }; cap() { cat "$H/power1_cap"; }; F="$R/var/lib/floppaos-gamemode"
echo auto > "$D/power_dpm_force_performance_level"; prof() { printf ' 0 BOOTUP_DEFAULT*:\n 1 3D_FULL_SCREEN :\n' > "$D/pp_power_profile_mode"; }; prof; pl() { echo "$(cat "$D/power_dpm_force_performance_level") $(head -1 "$D/pp_power_profile_mode")"; }
X="$D/gpu_od/fan_ctrl/fan_minimum_pwm"; mkdir -p "${X%/*}"; printf 'FAN_MINIMUM_PWM:\n20\nOD_RANGE:\nMINIMUM_PWM: 20 100\n' > "$X"
next 78; game 80 8000; sleep 1.2; is "tuning is off by itself, the card's own setting for games is on" "$(cap) $(pl)" "160000000 manual 1"; next 80; is "back after the game" "$(pl)" "auto 0"; prof
"$T/gm" tune power; is "tuning needs the kernel's permission first" "$(grep -o 'ppfeaturemask=.*' "$R/etc/modprobe.d/floppaos-amdgpu.conf")" "ppfeaturemask=0xfff7ffff"
game 81 8100; sleep 1.2; is "before a restart: no power change, but game clocks at once" "$(cap) $(pl)" "160000000 manual 1"; next 81; is "and normal clocks after the game" "$(pl)" "auto 0"; prof
echo 0xfff7ffff > "$R/sys/module/amdgpu/parameters/ppfeaturemask"; game 82 8200; sleep 1.2; is "tuned while the game runs" "$(cap) $("$T/gm" status | grep -o '"less_mv":[0-9]*')" '182000000 "less_mv":30'; said() { "$T/gm" status | grep -oE "\"($1)\":[0-9a-z]*" | cut -d: -f2 | tr '\n' ' '; }
echo 88000 > "$H/temp2_input"; sleep 1; is "a hottest spot of 88 degrees is normal: all the power stays" "$(cap)" 182000000
echo 100000 > "$H/temp2_input"; sleep 4; is "too hot: back to the normal limit, never below" "$(cap)" 160000000
echo 70000 > "$H/temp2_input"; sleep 6.5; is "cool again: all of it back" "$(cap)" 182000000
rm -r "$R/proc/82"; sleep 1; is "normal again after the game" "$(cap) $(cat "$D/pp_od_clk_voltage") $(ls "$F" | grep -c running)" "160000000 c 0"; printf '%s\n' "$od" > "$D/pp_od_clk_voltage"
L="$F/stage"; W="$F/stage-crashed"; echo 7 > "$F/level"   # the steps of 0.6.25
sleep 0.5; is "the steps of an older version no longer count" "$(said 'step')" "3 "
game 83 8300; sleep 1.2; mkdir "$R/sys/class/devcoredump/devcd1"; sleep 0.6; next 83; sleep 0.5; is "the card hung: written down, still full speed" "$(cat "$W") $(said 'step|crashed_at')" "3 3 3 "; rmdir "$R/sys/class/devcoredump/devcd1"; rm "$W"
CR="$R/s/steamapps/compatdata/2073850/pfx/drive_c/users/steamuser/AppData/Local/Discovery/Saved/Crashes/UECC-1"; mkdir -p "$CR"
crash() { game $1 8700; sleep 1.2; [ -z "$2" ] || echo "$2" > "$CR/CrashContext.runtime-xml"; next $1; }; noted() { cat "$W" 2>/dev/null || echo no; }
crash 87 '<CrashType>Crash</CrashType>access violation'; is "the game's own crash" "$(noted)" no
crash 88 '<CrashType>GPUCrash</CrashType>'; is "a crash report that names the card" "$(noted)" 3; rm "$W"
sleep 1; crash 89 ''; is "an old report counts once" "$(noted)" no
echo 3 > "$W"; "$T/gm" tune level 2; is "one level down by hand" "$(cat "$L") $(noted)" "2 no"
echo 122000000 > "$H/power1_cap_min"; game 86 8600; sleep 1.2; is "efficient: 90 percent of the power" "$(cap) $(said less_mv)" "144000000 30 "; next 86; is "and all of it back" "$(cap)" 160000000
"$T/gm" tune level 1; game 79 7900; sleep 1.2; is "ultra efficient: never under what the card allows" "$(cap)" 122000000; next 79
"$T/gm" tune level 5; "$T/gm" tune memory on
od="$(printf '%s' "$od" | sed 's/^OD_VDDGFX_OFFSET:/OD_MCLK:\n0: 97Mhz\n1: 1259MHz\n&/;s/^VDDGFX_OFFSET/MCLK: 97Mhz 1500Mhz\n&/')"; printf '%s\n' "$od" > "$D/pp_od_clk_voltage"
game 85 8500; sleep 1.2; is "the highest level" "$(said 'less_mv|step|memory')" "50 5 true "; next 85
echo 0x1002 > "$D/vendor"; echo 16 > "$D/max_link_width"; echo 8 > "$D/current_link_width"; echo 8573157376 > "$D/mem_info_vis_vram_total"; echo 160000000 > "$H/power1_cap_default"
mkdir -p "$R/h/.local/share/Steam"; ln -s "$R/s/steamapps" "$R/h/.local/share/Steam/steamapps"
echo 0x7590 > "$D/device"; echo 0xc0 > "$D/revision"; mkdir -p "$R/usr/share/libdrm"; printf '1.0.0\n7590,\tC1,\tAMD Radeon Other\n7590,\tC0,\tAMD Radeon RX 9060 XT\n' > "$R/usr/share/libdrm/amdgpu.ids"
is "the card has a name" "$("$T/gm" page | grep -o '"maker":"[a-z]*","name":"[^"]*"')" '"maker":"amd","name":"AMD Radeon RX 9060 XT"'
is "what the page gets" "$(HOME=/h "$T/gm" page | python3 -c 'import json,sys; d=json.load(sys.stdin); c=d["card"]; print(d["on"], d["slot"], c["normal"], c["most"], c["heat"], c["mv"], c["mhz"], d["crash"]["game"], d["crash"]["card"], d["status"]["tuning"]["step"])')" "True {'bar': True, 'lanes': 8, 'most': 16} 160 182 68 0 0 Discovery True 5"
"$T/gm" tune level 99; is "never more than the most" "$(cat "$L")" 5
"$T/gm" tune level 3; "$T/gm" tune memory off; "$T/gm" tune level x && exit 1; is "back to the middle" "$(cat "$L") $(ls "$R/etc/floppaos" | grep -c gpu-memory || true)" "3 0"
game 84 8400; sleep 1.2; is "power cut" "$(cat "$F/stage-running")" 3; kill -9 $gm; sleep 0.3; next 84; "$T/gm" daemon > "$T/log" 2>&1 & gm=$!; sleep 2.5; is "after a hard crash: written down, still full speed" "$(cat "$L") $(noted) $(cap)" "3 3 160000000"
echo find > "$R/etc/floppaos/gpu-tuning"; sleep 0.5; is "0.5.2's search becomes Full speed" "$("$T/gm" status | grep -o '"mode":"[a-z]*"\|"step":[0-9]*' | tr '\n' ' ')" '"mode":"power" "step":3 '
"$T/gm" tune off; is "the page knows at once" "$(HOME=/h "$T/gm" page | grep -o '"tuning":{"mode":"[a-z]*"' | tail -1)" '"tuning":{"mode":"off"'; is "off: only the kernel's permission stays" "$(ls "$R/etc/floppaos" "$R/etc/modprobe.d" | grep -E 'gpu')" floppaos-amdgpu.conf; game 78 6000; sleep 1.2
kill -9 $gm; sleep 0.3; "$T/gm" restore; is "after a crash: all back" "$(split) $(x3d) $(low)" "1 frequency $card 0"
# An NVIDIA card: its numbers come from the driver's library (here a made-up one), next to the processor's own graphics
# what was measured to be better on this PC: two cores for the others, no deep sleep. On and off while the game runs, gone after it
for n in $(seq 0 11); do mkdir -p "$R/sys/devices/system/cpu/cpu$n/topology"; echo "$((n % 6)),$((n % 6 + 6))" > "$R/sys/devices/system/cpu/cpu$n/topology/thread_siblings_list"; done
mkdir -p "$R/dev" "$R/etc/floppaos"; : > "$R/dev/cpu_dma_latency"; echo > "$C$O/cpuset.cpus"; echo > "$C$V/cpuset.cpus"; echo > "$C$BG/cpuset.cpus"
cores() { echo "$(cat "$C$O/cpuset.cpus")|$(cat "$C$V/cpuset.cpus")|$(cat "$C$BG/cpuset.cpus")|$(stat -c %s "$R/dev/cpu_dma_latency")"; }
rm -rf "$R/proc/78"; "$T/gm" daemon > "$T/log" 2>&1 & gm=$!; sleep 1; echo 0 > "$C$O/cpu.idle"; echo 0 > "$C$BG/cpu.idle"; game 79 7900; sleep 1.2; is "extras: nothing measured, nothing switched on" "$(cores)" "|||0"
printf 'cores\nawake\nrubbish\n' > "$R/etc/floppaos/gamemode-extra"; sleep 0.7; is "extras: other apps on two cores, voice not, no deep sleep" "$(cores)" "4,10,5,11||4,10,5,11|4"
is "extras: the page knows them" "$("$T/gm" page | grep -o '"extra":{"on":[^]]*]')" '"extra":{"on":["cores","awake"]'
rm "$R/etc/floppaos/gamemode-extra"; sleep 0.7; is "extras: off again during the game" "$(cores)" "|||4"
echo cores > "$R/etc/floppaos/gamemode-extra"; sleep 0.7; rm -r "$R/proc/79"; sleep 1; is "extras: as before after the game" "$(cores)" "|||4"; rm "$R/etc/floppaos/gamemode-extra"; kill $gm; sleep 0.3
cat > "$T/nvml.c" <<'C'
int nvmlInit_v2(void) { return 0; } int nvmlShutdown(void) { return 0; }
int nvmlDeviceGetHandleByIndex_v2(unsigned i, void **d) { *d = (void *)0x1234567890; return i; }
static int ok(void *d) { return d != (void *)0x1234567890; }
int nvmlDeviceGetUtilizationRates(void *d, unsigned *u) { u[0] = 77; u[1] = 40; return ok(d); }
int nvmlDeviceGetTemperature(void *d, unsigned k, unsigned *t) { *t = 66; return ok(d) || k; }
int nvmlDeviceGetClockInfo(void *d, unsigned k, unsigned *c) { *c = 2500; return ok(d) || k; }
int nvmlDeviceGetPowerUsage(void *d, unsigned *p) { *p = 140500; return ok(d); }
#include <stdio.h>
#include <stdlib.h>
/* what is set goes into a file, as a card keeps it over the end of the program */
static void state(int *v, int put) { FILE *f = fopen(getenv("NV"), put ? "w" : "r"); if (!f) return; if (put) fprintf(f, "%d %d %d\n", v[0], v[1], v[2]); else if (fscanf(f, "%d %d %d", v, v + 1, v + 2) != 3) v[0] = -1; fclose(f); }
struct o { unsigned version, type, pstate; int mhz, min, max; };
int nvmlDeviceGetPowerManagementLimit(void *d, unsigned *p) { int v[3]; state(v, 0); *p = v[0]; return ok(d); }
int nvmlDeviceGetPowerManagementLimitConstraints(void *d, unsigned *a, unsigned *b) { *a = 100000; *b = 170000; return ok(d); }
int nvmlDeviceSetPowerManagementLimit(void *d, unsigned p) { int v[3]; if (p > 170000) return 2; state(v, 0); v[0] = p; state(v, 1); return ok(d); }
int nvmlDeviceGetClockOffsets(void *d, struct o *o) { int v[3]; if (o->version != 0x1000018 || o->pstate) return 25; state(v, 0); o->mhz = v[o->type ? 2 : 1]; o->min = -1000; o->max = 1000; return ok(d); }
int nvmlDeviceSetClockOffsets(void *d, struct o *o) { int v[3]; if (o->version != 0x1000018 || o->pstate || o->mhz > 1000) return 25; state(v, 0); v[o->type ? 2 : 1] = o->mhz; state(v, 1); return ok(d); }
C
gcc -shared -fPIC -o "$T/nvml.so" "$T/nvml.c"; mkdir -p "$R/sys/module/nvidia"; rm -rf "$R/proc/78"
export NV="$T/nv"; echo "115000 0 0" > "$NV"; FLOPPAOS_GAMEMODE_NVML="$T/nvml.so" "$T/gm" daemon > "$T/log" 2>&1 & gm=$!; sleep 1; game 90 9000; sleep 8
is "NVIDIA: load, heat, clock and power during the game" "$("$T/gm" status | grep -o '"last":{[^}]*}' | grep -oE '"(gpu|gpu_hot|mhz|watts)":[0-9]*' | tr '\n' ' ')" '"gpu":77 "gpu_hot":66 "mhz":2500 "watts":140 '
rm -r "$R/proc/90"; sleep 1; nv() { cat "$NV"; }; is "NVIDIA: the overclock is off by itself" "$(nv)" "115000 0 0"
"$T/gm" tune power; "$T/gm" tune level 4; is "NVIDIA: the service gets the right for it, no restart needed" "$(tail -1 "$R/etc/systemd/system/floppaos-gamemode.service.d/nvidia.conf") $("$T/gm" status | grep -c '"ready":true')" "CapabilityBoundingSet=CAP_SYS_ADMIN 1"
game 92 9200; sleep 1.2; is "NVIDIA: all the power and 100 MHz more" "$(nv) $(said 'step|normal_w|most_w|more_mhz')" "170000 100 0 4 115 170 100 "; rm -r "$R/proc/92"; sleep 1; is "NVIDIA: as before after the game" "$(nv)" "115000 0 0"
"$T/gm" tune level 2; game 94 9400; sleep 1.2; is "NVIDIA: efficient" "$(nv)" "103500 50 0"; rm -r "$R/proc/94"; sleep 1
"$T/gm" tune memory on; "$T/gm" tune level 5; game 93 9300; sleep 1.2; is "NVIDIA: the highest level, faster memory" "$(nv)" "170000 150 600"; kill -9 $gm; sleep 0.3; FLOPPAOS_GAMEMODE_NVML="$T/nvml.so" "$T/gm" restore; is "NVIDIA: the service was killed, all back" "$(nv)" "115000 0 0"; rm -r "$R/proc/93"
"$T/gm" tune memory off; "$T/gm" tune off; mkdir "$R/proc/90"; FLOPPAOS_GAMEMODE_NVML="$T/nvml.so" "$T/gm" daemon > "$T/log" 2>&1 & gm=$!; sleep 1
kill $gm; sleep 0.3; FLOPPAOS_GAMEMODE_NVML=/none "$T/gm" daemon > "$T/log" 2>&1 & gm=$!; sleep 1; rm -r "$R/proc/90"; game 91 9100; sleep 1.2; is "NVIDIA without its library: Game Mode works all the same" "$(split)" 0
kill $gm
