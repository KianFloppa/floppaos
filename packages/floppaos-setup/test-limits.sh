#!/bin/bash
# App limits on a system with systemd: finds apps however they were started, a limit counts at once and at the next start, and goes away
# again. As a normal user with a running "systemd --user". SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
L=${1:-/usr/lib/floppaos/app-limits}; T=$(mktemp -d); export XDG_CONFIG_HOME="$HOME/.config" FLOPPAOS_ENTRIES="$T/entries"
trap 'systemctl --user stop "app-sleepy*" "app-other*" "app-loud*" 2>/dev/null || true; rm -rf "$T"' EXIT
mkdir "$T/entries"; e() { printf '[Desktop Entry]\nName=%s\nIcon=i\nExec=%s %%U\n%s\n' "$2" "$3" "${4:-}" > "$T/entries/$1.desktop"; }
e sleepy Sleepy sleepy; e claude-desktop Claude claude-desktop; e hidden Hidden hidden NoDisplay=true
is() { if [ "$2" = "$3" ]; then echo "ok $1"; else echo "FAIL $1: '$2' instead of '$3'"; "$L" --facts; systemctl --user list-units 'app-*' --no-pager; exit 1; fi; }
get() { "$L" --facts | python3 -c 'import json,sys; a=[a for a in json.load(sys.stdin)["apps"] if a["id"]==sys.argv[1]]; print(a[0][sys.argv[2]] if a else "missing")' "$1" "$2"; }
high() { cat "/sys/fs/cgroup$(systemctl --user show -P ControlGroup "$1")/$2"; }
systemd-run --user --quiet --slice=app.slice --unit=app-sleepy@1.service sleep 300
is "an app from the start menu is found" "$(get sleepy name) $(get sleepy runs)" "Sleepy True"
"$L" --set sleepy 512 >/dev/null; "$L" --set sleepy-cpu 50 >/dev/null
is "the limit counts at once" "$(high app-sleepy@1.service memory.high)" 536870912
is "the processor too" "$(high app-sleepy@1.service cpu.max | cut -d' ' -f1)" "$(( $(nproc) * 50000 ))"
systemd-run --user --quiet --slice=app.slice --unit=app-sleepy@2.service sleep 300; systemd-run --user --quiet --scope --slice=app.slice --unit=app-sleepy-77.scope sleep 300 & sleep 1
is "and at the next start" "$(high app-sleepy@2.service memory.high) $(high app-sleepy-77.scope memory.high)" "536870912 536870912"
"$L" --set sleepy 0 >/dev/null; "$L" --set sleepy-cpu 0 >/dev/null
is "without a limit it is free again" "$(high app-sleepy@1.service memory.high) $(high app-sleepy-77.scope memory.high)" "max max"
[ ! -e "$XDG_CONFIG_HOME/systemd/user/app-sleepy@.service.d" ]; echo "ok nothing is left behind"
# Claude in a group with a name nobody expected, as on Kian's PC
mkdir -p "$T/claude-desktop"; cp "$(command -v sleep)" "$T/claude-desktop/claude-desktop"
systemd-run --user --quiet --slice=app.slice --unit=app-other-5.service "$T/claude-desktop/claude-desktop" 300
sleep 1
is "Claude is found by its program" "$(get claude runs)" True
"$L" --set claude 1024 >/dev/null; is "and limited there" "$(high app-other-5.service memory.high)" 1073741824; "$L" --set claude 0 >/dev/null
# what it says about the memory is what a program really takes
systemd-run --user --quiet --slice=app.slice --unit=app-sleepy@3.service python3 -c 'import time; x=b"x"*(300<<20); time.sleep(300)'; sleep 2
n=$(get sleepy used); is "300 MB are counted" "$([ "$n" -ge 295 ] && [ "$n" -le 330 ] && echo yes || echo "$n")" yes
"$L" run claude "$T/claude-desktop/claude-desktop" 300 & sleep 2
is "our own start still works, with its watcher" "$(systemctl --user list-units 'app-claude*' --plain --no-legend | wc -l) $(get claude runs)" "1 True"
systemctl --user stop 'app-claude*'
