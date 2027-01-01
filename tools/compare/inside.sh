# What is read inside the system (sent by compare.py, the same text for both). One function per moment.
# SPDX-License-Identifier: GPL-3.0-or-later
U=tester; export LC_ALL=C
mem() { cat /proc/meminfo; }
# all programs' own counters, then the whole PC's last, so that reading the first is not part of the minute
counters() { grep -H '^\(Name\|PPid\|voluntary_ctxt_switches\|nonvoluntary_ctxt_switches\)' /proc/[0-9]*/task/*/status 2>/dev/null; echo "#stat"; cat /proc/[0-9]*/stat 2>/dev/null; }
whole() { echo "#whole"; grep -E '^(cpu|intr|ctxt)' /proc/stat | cut -d' ' -f1-12; }
idle() { counters; whole; sleep 60; whole; counters; }
pss() {
  local p
  for p in /proc/[0-9]*; do
    local m; m=$(awk '/^Pss:/ {print $2}' "$p/smaps_rollup" 2>/dev/null); [ -n "$m" ] || continue
    echo "${p#/proc/} $m $(tr '\0' ' ' < "$p/cmdline" | cut -c1-160)"
  done
}
count() {
  # without the kernel's own (they have no command line) and without this reading
  echo "processes $(for p in /proc/[0-9]*; do grep -qs compare-agent "$p/cgroup" || { [ -n "$(tr -d '\0' < "$p/cmdline" 2>/dev/null)" ] && echo; }; done | wc -l)"
  echo "services $(systemctl list-units --type=service --state=running --no-legend --plain | cut -d' ' -f1 | grep -v compare-agent | tr '\n' ' ')"
  echo "userservices $(systemctl --user --machine=$U@.host list-units --type=service --state=running --no-legend --plain | cut -d' ' -f1 | tr '\n' ' ')"
  echo "timers $(systemctl list-timers --no-legend --plain | grep -o '[^ ]*\.timer' | sort -u | tr '\n' ' ')"
  echo "swap $(tail -n +2 /proc/swaps | tr -s '\t ' ' ' | tr '\n' ';')"; echo "zram $(cat /sys/block/zram0/mm_stat 2>/dev/null)"
  echo "start $(systemd-analyze time | head -1)"; echo "failed $(systemctl --failed --no-legend --plain | cut -d' ' -f1 | tr '\n' ' ')"
  echo "size $(cat /sys/class/drm/*/modes 2>/dev/null | head -1)"
  echo "scale $(systemd-run --quiet --wait --pipe --user --machine=$U@.host kscreen-doctor -o 2>/dev/null | sed 's/\x1b\[[0-9;]*m//g' | grep -iE 'scale|geometry' | tr -s ' \t\n' ' ')"
}
emptied() { sync; echo 3 > /proc/sys/vm/drop_caches; sleep 2; cat /proc/meminfo; }
# the kernel lies in the EFI partition on one of them, so that one counts too. Downloads of pacman on their own: people empty that
disk() {
  echo "system $(($(du -sxk / | cut -f1) + $(for m in /boot /boot/efi; do mountpoint -q $m && du -sxk $m; done | awk '{n += $1} END {print n + 0}')))"
  echo "downloads $(du -sxk /var/cache/pacman/pkg | cut -f1)"; echo "journal $(du -sxk /var/log/journal 2>/dev/null | cut -f1)"; echo "home $(du -sxk /home | cut -f1)"
  echo "packages $(pacman -Qq | wc -l)"; echo "#sizes"
  pacman -Qi | awk -F' : ' '/^Name/ {n = $2} /^Installed Size/ {split($2, a, " "); k = a[2] == "GiB" ? 1048576 : a[2] == "MiB" ? 1024 : a[2] == "KiB" ? 1 : 1 / 1024; print int(a[1] * k), n}' | sort -rn
  echo "#versions"; pacman -Q
}
slow() { systemd-analyze blame --no-pager | head -25; systemd-analyze critical-chain --no-pager | head -25; echo; systemctl --user --machine=$U@.host list-units --type=service --no-legend --plain --all | head -60; }
# as Plasma's start menu does it: a unit of the user with the settings of the session
open() { systemd-run --quiet --user --machine=$U@.host --collect --unit="$1" sh -c "exec $2"; }
close() { systemctl --user --machine=$U@.host stop "$1" 2>/dev/null; }
