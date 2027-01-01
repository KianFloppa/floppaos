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
  echo "--- own parts of the desktop"; U=$(id -nu 1000); H=/home/$U
  systemd-run --quiet --wait --pipe --user --machine="$U@.host" /usr/lib/floppaos/desktop-switch facts; echo
  echo "widgets: $(grep -h '^plugin=' $H/.config/plasma-org.kde.plasma.desktop-appletsrc | cut -d= -f2 | sort | uniq -c | awk '{printf "%s x%s  ", $2, $1}')"
  for x in /usr/lib/floppaos/* /usr/bin/floppa*; do for q in $(pgrep -f "^$x( |$)"); do echo "runs: $x $(awk '/^Pss:/{print $2}' /proc/$q/smaps_rollup) kB, $(ps -o user=,etimes= -p $q | tr -s ' ') s"; done; done
  echo "user services failed: $(systemctl --user --machine="$U@.host" --failed --no-legend --plain | tr '\n' ' ')"
  echo "user start: $(systemctl --user --machine="$U@.host" show plasma-plasmashell.service -p NRestarts -p ActiveEnterTimestamp | tr '\n' ' ')"
  echo "crashes: $(coredumpctl list --no-legend --no-pager 2>/dev/null)"
  journalctl -b --no-pager -o short-monotonic | grep -iE 'floppaos|plasmashell' | grep -iE 'error|fail|panic|not installed|unavailable' | tail -25
  echo "--- package sizes"; LC_ALL=C pacman -Qi | awk -F' : ' '/^Name/{n=$2} /^Installed Size/{print $2, n}' | grep MiB | sort -rn | head -25
  echo "--- disk"; df -m / | tail -1
  echo "--- Game Mode"; systemctl is-active floppaos-gamemode; systemctl show floppaos-gamemode -p MemoryCurrent -p CPUUsageNSec -p NRestarts | tr '\n' ' '; echo
  /usr/lib/floppaos/gamemode status; grep -o 'dmem' /sys/fs/cgroup/cgroup.controllers; cat /sys/fs/cgroup/dmem.capacity
  # a stand-in for Steam's helper, started like a program of the user
  u=$(id -nu 1000); cp /usr/bin/bash /usr/local/bin/reaper
  systemd-run --quiet --user --machine="$u@.host" --unit=app-game-test /usr/local/bin/reaper -c 'sleep 15; true' SteamLaunch AppId=1 -- '/x/steamapps/common/Test Game/a'
  sleep 8; /usr/lib/floppaos/gamemode status; powerprofilesctl list-holds; sleep 16; /usr/lib/floppaos/gamemode status
  /usr/lib/floppaos/gamemode off; echo "off: $(systemctl is-active floppaos-gamemode)"; /usr/lib/floppaos/gamemode on; echo "on: $(systemctl is-active floppaos-gamemode)"
  # may the service, with its limits, write what it has to? (this PC may have none of the four)
  systemd-run --quiet --wait --pipe -p CapabilityBoundingSet=CAP_DAC_OVERRIDE -p NoNewPrivileges=yes -p ProtectSystem=strict -p PrivateDevices=yes -p ProtectHome=yes \
    sh -c 'f=/proc/sys/kernel/panic; v=$(cat $f); echo "$v" >$f && echo "may write kernel settings"'
  ls -l /dev/ntsync; echo "--- numbers"; systemd-run --quiet --wait --pipe --user --machine="$u@.host" floppaos-numbers --text
  echo "--- settings pages"; find /usr/lib/qt6/plugins/plasma/kcms -name '*.so' -printf '%f ' | tr ' ' '\n' | grep -E 'touch|tablet|virtualk|activit|scripts' | tr '\n' ' '
  cat /home/$u/.config/kdeglobals | grep -A9 'Module Restrictions'; cat /home/$u/.local/state/floppaos/settings-scale /home/$u/.config/mimeapps.list
  systemd-run --quiet --wait --pipe --user --machine="$u@.host" sh -c 'command -v systemsettings; kwriteconfig6 --file /tmp/k --group a --key b false; kwriteconfig6 --file /tmp/k --group a --key b --delete; echo "delete: $? $(cat /tmp/k)"'
  echo "--- looks"; ls /usr/share/icons /usr/share/color-schemes /usr/share/plasma/desktoptheme /usr/share/plasma/look-and-feel /usr/share/sounds; grep -l '^Hidden=true' /usr/share/icons/*/index.theme /usr/share/sounds/*/index.theme; ls /var/lib/floppaos
  journalctl -u floppaos-gamemode --no-pager -o cat | tail -15; systemctl is-active ModemManager; cat /usr/share/floppaos/updated
} >/var/log/measure-$n.txt 2>&1
sync
