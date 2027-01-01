#!/bin/bash
# What runs in a FloppaOS after the login, what it costs, what is Python or a script: in the live desktop with the newest packages (app-test.sh).
# SPDX-License-Identifier: GPL-3.0-or-later
exec > >(sudo tee /mnt/result.txt) 2>&1
pkill calamares; sudo pacman -Sy >/dev/null 2>&1; sudo pacman -S --noconfirm --needed $(pacman -Qq | grep '^floppaos-' | grep -vE 'theme-parts|fortnite|nvidia|settings') 2>&1 | tail -2
mem() { local s=0 p m; for p in $(pgrep -u "$UID"); do m=$(sudo awk '/^Pss:/{print $2}' /proc/$p/smaps_rollup 2>/dev/null); s=$((s + ${m:-0})); done; echo "$((s / 1024)) MB"; }
<<<<<<< HEAD
echo "== login with the packages of now"; pgrep -a "kaccess|gmenudbus"; echo "everything of the user: $(mem)"
sudo pacman -U --noconfirm --overwrite '*' /mnt/*.pkg.tar.zst 2>&1 | tail -2; systemctl --user daemon-reload; ls -l /etc/systemd/user/plasma-*; systemctl --user stop plasma-kaccess plasma-gmenudbusmenuproxy; sleep 3; systemctl --user start plasma-kaccess plasma-gmenudbusmenuproxy; systemctl --user is-enabled plasma-kaccess plasma-gmenudbusmenuproxy
sleep 2; pgrep -a "kaccess|gmenudbus" && echo "FAIL still there" || echo "ok both are gone"; echo "everything of the user: $(mem)"
floppaos-pc-check --print | head -4; pacman -Qi floppaos-setup | grep -c "python " ; pacman -Q | grep -E '^floppaos-(common|look|tasks|tray|desktop) '; systemctl --user daemon-reload; systemctl --user restart plasma-plasmashell; sleep 45
echo "== every package: name, size, licence, who packed it"; for d in /var/lib/pacman/local/*/desc; do awk '/^%/{k=$0;next} NF{v[k]=v[k] (v[k]?",":"") $0} END{printf "PKG\t%s\t%s\t%s\t%s\n", v["%NAME%"], v["%SIZE%"], v["%LICENSE%"], v["%PACKAGER%"]}' "$d"; done
echo "== PC check: Python and Rust"; for i in 1 2; do /usr/bin/time -f "python %es %MkB" python3 /mnt/old.py --print > /tmp/a; /usr/bin/time -f "rust %es %MkB" /mnt/pc-check --print > /tmp/b; done 2>&1; diff /tmp/a /tmp/b | head -40; wc -l /tmp/b
( for i in 1 2; do s=$(date +%s%N); python3 /mnt/old.py --print >/dev/null; m=$(date +%s%N); /mnt/pc-check --print >/dev/null; e=$(date +%s%N); echo "python $(((m-s)/1000000)) ms, rust $(((e-m)/1000000)) ms"; done )
echo "== who needs Python"; pacman -Qi python | grep -E "Required By|Optional For|Installed Size" | cut -c1-700; pacman -Qqs '^python-' | tr '\n' ' '; echo; sudo grep -lIE '^#! ?/usr/bin/(env )?python' /usr/bin/* /usr/lib/floppaos/* /usr/lib/*/* 2>/dev/null | head -60 | tr '\n' ' '; echo
echo "== running, own memory (PSS) and processor time since the start"
for p in $(pgrep -u "$UID"; pgrep -u root); do c=$(tr '\0' ' ' < /proc/$p/cmdline 2>/dev/null | cut -c1-90); [ -n "$c" ] || continue; m=$(sudo awk '/^Pss:/{print $2}' /proc/$p/smaps_rollup 2>/dev/null); t=$(awk '{print ($14+$15)*10}' /proc/$p/stat 2>/dev/null); echo "${m:-0} kB ${t} ms $(ps -o user= -p $p) $c"; done | sort -rn | head -70
echo "== the start"; systemd-analyze; systemd-analyze --user; systemd-analyze blame | head -25; systemd-analyze --user blame | head -30
echo "== autostart"; ls /etc/xdg/autostart ~/.config/autostart 2>/dev/null; systemctl --user list-units --type=service --state=running --no-legend --plain | awk '{print $1}' | tr '\n' ' '; echo; busctl --user call org.kde.kded6 /kded org.kde.kded6 loadedModules
echo "== wake-ups in 20 s with nothing to do"; for p in $(pgrep .); do echo "$p $(awk '/ctxt/{s+=$2} END{print s}' /proc/$p/status 2>/dev/null)"; done > /tmp/w1; sleep 20; while read -r p a; do b=$(awk '/ctxt/{s+=$2} END{print s}' /proc/$p/status 2>/dev/null); [ -n "$b" ] && echo "$((b - a)) $(tr '\0' ' ' < /proc/$p/cmdline | cut -c1-80) $(cat /proc/$p/comm)"; done < /tmp/w1 | sort -rn | head -25
=======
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
>>>>>>> lighter
echo "== done"; sync
