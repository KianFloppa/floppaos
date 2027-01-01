#!/bin/bash
# small/panels.sh: the bar with our real parts in a KWin without a screen; clicks on every sign, takes a picture of every panel and measures what it costs. In the lab's
# container as the user b, with everything installed in /usr (README.md, "Panels"). Pictures and numbers in /out. SPDX-License-Identifier: GPL-3.0-or-later
here=$(cd "$(dirname "$0")" && pwd); out=/out; bad=0
export XDG_RUNTIME_DIR=/tmp/pr HOME=/tmp/ph LANG=C.UTF-8 XDG_CURRENT_DESKTOP=KDE KDE_FULL_SESSION=true KDE_SESSION_VERSION=6 KWIN_WAYLAND_NO_PERMISSION_CHECKS=1 KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1 LIBGL_ALWAYS_SOFTWARE=1 SHELL_NO_SCOPE=1 SHELL_DEBUG=1 QT_LOGGING_RULES="*.debug=false" QT_QPA_PLATFORM=wayland FLOPPAOS_PANELS_STAY=${STAY:-4000}
pkill -u b -x shell; pkill -u b kwin_wayland; pkill -u b pipewire; sleep 0.5; rm -rf /tmp/pr /tmp/ph; mkdir -p /tmp/pr/floppaos-notifications /tmp/ph/.config; chmod 700 /tmp/pr
cp /usr/share/color-schemes/BreezeDark.colors /tmp/ph/.config/kdeglobals; printf '\n[General]\nAccentColor=255,122,26\n\n[Icons]\nTheme=breeze-dark\n' >> /tmp/ph/.config/kdeglobals
printf '[Containments][2][Applets][9]\nplugin=org.floppaos.clock\n\n[Containments][2][Applets][9][Configuration][Appearance]\nshowWeekNumbers=true\nshowSeconds=2\n\n[Containments][2][Applets][8]\nplugin=org.floppaos.tray\n\n[Containments][2][Applets][8][General]\nshowAllItems=true\n' > /tmp/ph/.config/plasma-org.kde.plasma.desktop-appletsrc
export DBUS_SESSION_BUS_ADDRESS=$(dbus-daemon --session --fork --print-address)
# without a graphics card: as in session.sh
[ -e /dev/udmabuf ] || { gcc -shared -fPIC -O2 -o /tmp/udmabuf.so "$here/../udmabuf.c" -ldl; so=/tmp/udmabuf.so; }
QT_QPA_PLATFORM= LD_PRELOAD=$so kwin_wayland --virtual --width 1920 --height 1080 --no-lockscreen --socket way ${KW:-} >/tmp/kwin.log 2>&1 &
for i in $(seq 100); do [ -S /tmp/pr/way ] && break; sleep 0.1; done; export WAYLAND_DISPLAY=way; sleep 1
pipewire >/tmp/pw.log 2>&1 & sleep 0.5; wireplumber >/tmp/wp.log 2>&1 & pipewire-pulse >/tmp/pp.log 2>&1 & sleep 2
pactl load-module module-null-sink sink_name=head sink_properties=device.description=Headset >/dev/null; pactl set-default-sink head; until pactl set-sink-volume head 40% 2>/dev/null && pactl get-sink-volume head | grep -q ' 40%'; do sleep 0.3; done
/usr/lib/floppaos/notifications >/tmp/no.log 2>&1 & sleep 0.5
python3 "$here/song.py" >/tmp/song.log 2>&1 &
echo "something that was copied" | wl-copy; foot >/dev/null 2>&1 & sleep 1
/usr/lib/floppaos/shell >/tmp/shell.log 2>&1 & shell=$!
(exec python3 "$here/../hand.py" "move 900 300" "sleep 3000") >/dev/null 2>&1 & sleep 3
hand() { python3 "$here/../hand.py" "$@"; }
see() { python3 "$here/see.py" "$out/$1.png"; }
at() { grep '^spots' /tmp/shell.log | tail -1 | python3 -c 'import json,sys; print(next((x for x, n in json.loads(sys.stdin.read()[6:]) if sys.argv[1] in n), ""))' "$1"; }
mem() { local s=0 q; for q in "$@"; do s=$((s + $(awk '/^Pss:/{print $2}' /proc/$q/smaps_rollup 2>/dev/null || echo 0))); done; echo $((s / 1024)); }
tree() { echo "$1"; local c; for c in $(pgrep -P "$1"); do tree "$c"; done; }
no() { echo "FAIL $*"; bad=1; }
see bar; grep '^spots' /tmp/shell.log | tail -1
echo "closed, before any panel: $(mem $(tree $shell)) MB with all small programs, shell alone $(mem $shell) MB"
for n in network sound bluetooth player power clipboard drives notifications Clock; do
  x=$(at $([ $n = Clock ] && echo Clock || echo "floppaos.$n"))
  if [ -z "$x" ]; then a=$(at Arrow); [ -n "$a" ] || { echo "no sign: $n"; continue; }; echo "behind the arrow or hidden: $n"; continue; fi
  hand "move $x 1053" "sleep 0.1" "click" "sleep ${WAIT:-1.5}"; see "panel-$n"; pgrep -u b -x panels >/dev/null || no "$n: no program"
  p=$(pgrep -u b -x panels); echo "$n: panels $(mem $(tree $p)) MB"; hand "key 1" "sleep 0.4"
done
# ---- what has to hold
runs() { pgrep -u b -x panels >/dev/null; }
icon() { grep -c "$1" /tmp/song.log; }
notify() { busctl --user call -- org.freedesktop.Notifications /org/freedesktop/Notifications org.freedesktop.Notifications Notify 'susssasa{sv}i' Lab 0 dialog-information "$1" "A message for the lab" 0 0 "${2:--1}" >/dev/null; }
S=$(at floppaos.sound); P=$(at floppaos.player)
hand "move $P 1053" "middle" "sleep 0.5"; grep -q 'toggled Paused' /tmp/song.log || no "middle click on the player"
pactl set-sink-volume head 40%; sleep 0.4; hand "move $S 1053" "wheel 2" "sleep 0.5"; v=$(pactl get-sink-volume head | grep -o '[0-9]*%' | head -1); [ "$v" = 50% ] || no "the wheel on sound: $v"
hand "middle" "sleep 0.5"; pactl get-sink-mute head | grep -q yes || no "middle click on sound"; hand "middle" "sleep 0.3"
pactl load-module module-null-sink media.class=Audio/Source/Virtual sink_name=mic channel_map=mono >/dev/null; pactl set-default-source mic; (timeout 12 parec -d mic >/dev/null 2>&1 &); sleep 1.5; see microphone; M=$(at floppaos.microphone)
if [ -n "$M" ]; then hand "move $M 1053" "click" "sleep 0.6"; pactl get-source-mute mic | grep -q yes || no "click on the microphone"; hand "click" "sleep 0.5"; pactl get-source-mute mic | grep -q no || no "the microphone stays muted"; else no "no sign for the microphone"; fi
S=$(at floppaos.sound); hand "move $S 1053" "right" "sleep 0.6"; see menu-sound; hand "key 1" "sleep 0.3"
hand "move $S 1053" "click" "sleep 1.2" "move 500 500" "click" "sleep 0.5"; see closed
for c in network sound bluetooth power drives player clipboard; do n=$(pgrep -u b -f "^/usr/lib/floppaos/$c" | wc -l); [ "$n" = 1 ] || no "$c runs $n times"; done
hand "move $S 1053" "click" "sleep 1"; pkill -u b -9 -x panels; sleep 0.5; kill -0 $shell || no "the bar ended with the panels"
t0=$(date +%s%N); hand "move $S 1053" "click"; until [ "$(pgrep -u b -fc relay/sound)" -ge 1 ]; do sleep 0.02; [ $(($(date +%s%N) - t0)) -gt 5000000000 ] && { no "no panel after a crash"; break; }; done; echo "click to panel (from nothing): $((($(date +%s%N) - t0) / 1000000)) ms"
pkill -u b -x sound; sleep 3; see core-killed; pactl set-sink-volume head 20%; sleep 0.5; hand "key 1" "sleep 0.4"
notify "Hello"; sleep 1.5; see message; runs || no "no program for the message"
sleep $((${STAY:-4000} / 1000 + 7)); runs && no "the panels are still there"; see after
echo "closed, after all of it: $(mem $(tree $shell)) MB with all small programs, shell alone $(mem $shell) MB"
w() { awk '/ctxt/{s+=$2} END{print s}' /proc/$shell/task/*/status; }; a=$(w); sleep 10; echo "woken up $(($(w) - a)) times in 10 s"
kill -0 $shell || no "the shell ended"
echo "--- said"; grep -v '^spots' /tmp/shell.log | sort | uniq -c | head -40
exit $bad
