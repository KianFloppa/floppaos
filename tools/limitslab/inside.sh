#!/bin/bash
# Part of lab.sh, inside the container. SPDX-License-Identifier: GPL-3.0-or-later
starts=$1; shift; declare -A good bad none; export DISPLAY=:7
Xvfb :7 -screen 0 1280x800x24 >/dev/null 2>&1 & sleep 2
mkdir -p /tmp/entries; printf '[Desktop Entry]\nName=Floppa Browser\nExec=floppa-browser %%U\n' > /tmp/entries/floppa-browser.desktop; export FLOPPAOS_ENTRIES=/tmp/entries
app=/sys/fs/cgroup$(systemctl --user show -P ControlGroup app.slice)
for i in $(seq "$starts"); do for n in "$@"; do
  p=$(mktemp -d)
  # every second start with a busy processor, as at the login
  if [ $((i % 2)) = 0 ]; then for _ in $(seq $(($(nproc) * 2))); do timeout 6 sh -c 'while :; do :; done' & done; fi
  /lab/$n run browser /opt/floppa-browser/chromium --user-data-dir="$p" --no-first-run --no-sandbox --disable-gpu --class=floppa-browser 'data:text/html,<h1>x</h1>' >/tmp/log 2>&1 &
  sleep 9
  t=$(/lab/$n --facts | python3 -c 'import json,sys; print(json.load(sys.stdin)["tabs"])'); w=$(pgrep -fc "^/lab/$n watch")
  if ! pgrep -f '^/opt/floppa-browser.*--type=renderer' >/dev/null; then echo "-- $n, start $i: the browser itself did not come up, does not count"; none[$n]=$((${none[$n]:-0} + 1)); tail -2 /tmp/log | cut -c1-200
  elif [ "$t" -ge 1 ]; then good[$n]=$((${good[$n]:-0} + 1)); else
    bad[$n]=$((${bad[$n]:-0} + 1)); echo "-- $n, start $i: no tab has a group, watchers: $w"
    if [ "${bad[$n]}" -le 3 ]; then for g in $(find "$app" -name cgroup.procs -path '*app-*'); do c=$(wc -l < "$g"); [ "$c" = 0 ] || echo "   ${g#"$app"/}: $c"; done; for q in $(cat "$app"/app-floppa*/main/cgroup.procs); do echo "   $q $(tr '\0' ' ' < /proc/$q/cmdline | grep -oE -- '--type=[a-z-]*|^/lab/[^ ]* watch|crashpad' | tail -1)"; done | sort | uniq | head -20; grep -a systemd1 /tmp/log | head -3 | cut -c1-220; fi
  fi
  pkill -f '^/opt/floppa-browser' ; sleep 1; pkill -9 -f '^/opt/floppa-browser'; sleep 0.5; rm -rf "$p"
done; done
sleep 4
for n in "$@"; do echo "RESULT $n: ${good[$n]:-0} good, ${bad[$n]:-0} without limits, ${none[$n]:-0} not counted, $(pgrep -fc "^/lab/$n watch") watchers left behind"; done
