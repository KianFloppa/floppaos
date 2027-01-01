#!/bin/bash
# What runs in a FloppaOS after the login, what it costs, what is Python or a script: in the live desktop with the newest packages (app-test.sh).
# SPDX-License-Identifier: GPL-3.0-or-later
exec > >(sudo tee /mnt/result.txt) 2>&1
pkill calamares; sudo pacman -Sy >/dev/null 2>&1; sudo pacman -S --noconfirm --needed $(pacman -Qq | grep '^floppaos-' | grep -vE 'theme-parts|fortnite|nvidia|settings') 2>&1 | tail -2
mem() { local s=0 p m; for p in $(pgrep -u "$UID"); do m=$(sudo awk '/^Pss:/{print $2}' /proc/$p/smaps_rollup 2>/dev/null); s=$((s + ${m:-0})); done; echo "$((s / 1024)) MB"; }
pss() { local s=0 p m; for p in $(pgrep -f "$1"); do [ "$p" = $$ ] && continue; m=$(sudo awk '/^Pss:/{print $2}' /proc/$p/smaps_rollup 2>/dev/null); s=$((s + ${m:-0})); done; echo "$s kB"; }
sleep 20; echo "== before: $(mem)"
set_() { sudo mkdir -p /etc/xdg-desktop-portal; { printf '[preferred]\n'; printf '%s\n' "$@"; } | sudo tee /etc/xdg-desktop-portal/kde-portals.conf >/dev/null; systemctl --user stop xdg-desktop-portal xdg-desktop-portal-gtk gvfs-daemon dconf; pkill gvfsd; sleep 1; systemctl --user start xdg-desktop-portal; sleep 5
  echo "$1 ...: gtk $(pss 'desktop-portal-gtk') gvfs $(pss 'lib/gvfsd') portal-kde $(pss 'desktop-portal-kde')"; busctl --user call org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop org.freedesktop.portal.Settings ReadOne ss org.freedesktop.appearance color-scheme; }
K='org.freedesktop.impl.portal'
set_ default=kde "$K.Settings=kde;gtk;" $K.Secret=kwallet $K.Notification=plasmanotify
set_ default=kde $K.Settings=kde $K.Secret=kwallet $K.Notification=plasmanotify $K.Lockdown=none
busctl --user introspect org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop | grep -o '^org.freedesktop.portal[^ ]*' | tr '\n' ' '; journalctl --user -b -u xdg-desktop-portal --no-pager | tail -8
echo "after: $(mem)"
echo "== the start of the system"; systemd-analyze critical-chain --no-pager | head -30; systemd-analyze blame --no-pager | head -14
echo "== done"; sync
