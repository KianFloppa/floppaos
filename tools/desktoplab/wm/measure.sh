#!/bin/bash
# What the window manager costs while a full screen game runs: as root in a container with --privileged (no Plasma, only KWin and the game).
#   measure.sh KWIN GAME RATE SECONDS small|full|card [RUNS]     KWIN: path of a kwin_wayland. PERF=file: writes a profile. KWINRC=file: its settings. OTHERS=n: so many windows behind the game. MOUSE=n: a mouse that says something n times per second
# One line per run: processor time of KWin's main thread and of all its threads in ms per second, and what the game says.
# SPDX-License-Identifier: GPL-3.0-or-later
k=$1; g=$2; rate=$3; secs=$4; what=$5; runs=${6:-1}
[ -e /dev/udmabuf ] || [ -e /tmp/udmabuf.so ] || gcc -shared -fPIC -O2 -o /tmp/udmabuf.so "$(dirname "$0")/../udmabuf.c" -ldl
setcap -r "$k" 2>/dev/null; export XDG_RUNTIME_DIR=/tmp/wm-run HOME=/tmp/wm-home LIBGL_ALWAYS_SOFTWARE=1 QT_LOGGING_RULES='*.debug=false'; mkdir -p $XDG_RUNTIME_DIR $HOME/.config; chmod 700 $XDG_RUNTIME_DIR
[ -z "${KWINRC:-}" ] || cp "$KWINRC" $HOME/.config/kwinrc
cat > /tmp/wm-in.sh <<'I'
s=wm-$$; env KWIN_WAYLAND_NO_PERMISSION_CHECKS=1 ${SHIM:+LD_PRELOAD=$SHIM} "$1" --virtual --width 1920 --height 1080 --no-lockscreen --no-global-shortcuts --socket $s >/tmp/wm-kwin.log 2>&1 & p=$!
for _ in $(seq 100); do [ -S $XDG_RUNTIME_DIR/$s ] && break; sleep 0.1; done; sleep 2
for _ in $(seq ${OTHERS:-0}); do WAYLAND_DISPLAY=$s "$2" 0 0 idle >/dev/null 2>&1 & done; [ -z "$OTHERS" ] || sleep 2
WAYLAND_DISPLAY=$s "$2" "$3" $(($4 + 4)) "$5" > /tmp/wm-game & g=$!; sleep 1
[ -z "$MOUSE" ] || WAYLAND_DISPLAY=$s "${2%/*}/mouse" "$MOUSE" $(($4 + 3)) & sleep 2
# nanoseconds on the processor
main() { cut -d' ' -f1 /proc/$p/task/$p/schedstat; }; all() { cat /proc/$p/task/*/schedstat | awk '{s+=$1} END {printf "%d", s}'; }; sw() { awk '/^voluntary/{print $2}' /proc/$p/task/$p/status; }
[ -z "$PERF" ] || perf record -q -F 2000 -g -t $p -o "$PERF" -- sleep "$4" >/dev/null 2>&1 &
a=$(main); b=$(all); w=$(sw); sleep "$4"; a2=$(main); b2=$(all); w2=$(sw); wait $g
awk -v a=$(((a2 - a) / 1000)) -v b=$(((b2 - b) / 1000)) -v w=$((w2 - w)) -v s="$4" -v g="$(cat /tmp/wm-game)" -v m="$(awk '/^Pss:/{print $2}' /proc/$p/smaps_rollup)" 'BEGIN {printf "main %.2f ms/s, all %.2f ms/s, wakes %.0f/s, memory %d MB, game %s\n", a / s / 1000, b / s / 1000, w / s, m / 1024, g}'
kill $(jobs -p) 2>/dev/null; wait $p 2>/dev/null
I
for _ in $(seq "$runs"); do SHIM=$([ -e /dev/udmabuf ] || echo /tmp/udmabuf.so) dbus-run-session -- bash /tmp/wm-in.sh "$k" "$g" "$rate" "$secs" "$what"; done
