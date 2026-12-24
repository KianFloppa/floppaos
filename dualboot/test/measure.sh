#!/bin/bash
# Runs inside the test PC as root (install-test.sh, MEASURE=1): waits until someone is logged in and the desktop is
# quiet, then writes startup time, memory per program (PSS: shared memory counted once) and CPU time to a file.
# SPDX-License-Identifier: GPL-3.0-or-later
for _ in $(seq 60); do pgrep -x plasmashell >/dev/null && break; sleep 2; done
sleep 150
n=1; while [ -e /var/log/measure-$n.txt ]; do n=$((n + 1)); done
ticks() { awk '{split($0, a, ") "); split(a[2], f, " "); t += f[12] + f[13]} END {print t}' /proc/[0-9]*/stat 2>/dev/null; }
{
  systemd-analyze 2>&1; echo "--- slowest"; systemd-analyze blame --no-pager | head -25; echo "--- chain"; systemd-analyze critical-chain --no-pager | head -20
  echo "--- memory"; free -m
  echo "--- programs (MB, CPU seconds since the start, name)"
  for p in /proc/[0-9]*; do
    m=$(awk '/^Pss:/ {print int($2 / 1024)}' "$p/smaps_rollup" 2>/dev/null); [ "${m:-0}" -gt 0 ] || continue
    cpu=$(awk '{sub(/.*\) /, ""); split($0, f, " "); print (f[12] + f[13]) / 100}' "$p/stat")
    echo "$m $cpu $(tr '\0' ' ' < "$p/cmdline" | cut -c1-90)"
  done | sort -rn
  a=$(ticks); sleep 20; b=$(ticks); echo "--- idle CPU: $(((b - a) / 20)) % of one core"
  echo "--- services running"; systemctl list-units --type=service --state=running --no-legend --plain | cut -d' ' -f1 | tr '\n' ' '
  echo; echo "--- switched on"; systemctl list-unit-files --state=enabled --no-legend | cut -d' ' -f1 | tr '\n' ' '
  echo; echo "--- timers"; systemctl list-timers --all --no-legend --no-pager | awk '{print $(NF - 1)}' | tr '\n' ' '
  echo; echo "--- failed"; systemctl --failed --no-legend --plain
  echo "--- disk"; df -m / | tail -1
} >/var/log/measure-$n.txt 2>&1
sync
