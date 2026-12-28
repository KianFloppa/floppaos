#!/bin/bash
# "Kill" on the taskbar in the live desktop of a FloppaOS image (app-test.sh): is our taskbar the one that runs, and does the entry end an
# app that hangs? KCalc is stopped (it can't answer "Close"), app-test.sh opens its menu and takes the last entry. SPDX-License-Identifier: GPL-3.0-or-later
exec > >(sudo tee /mnt/result.txt) 2>&1
pkill calamares; cd /tmp
sudo pacman -Udd --noconfirm --overwrite '*' /mnt/*.pkg.tar.zst 2>&1 | tail -4
echo "installed: $(pacman -Q plasma-desktop), built for: $(cat /usr/lib/floppaos/taskbar-kde/built-for)"
. /etc/xdg/plasma-workspace/env/floppaos-taskbar.sh; echo "QT_PLUGIN_PATH=${QT_PLUGIN_PATH:-}"
systemctl --user set-environment "QT_PLUGIN_PATH=${QT_PLUGIN_PATH:-}"
systemctl --user restart plasma-plasmashell.service; sleep 12
for p in $(pgrep -x plasmashell); do grep -o '/usr/lib.*taskmanager.so' /proc/$p/maps | sort -u; done
kcalc & sleep 6; k=$(pgrep -x kcalc | head -1); kill -STOP "$k"; echo "READY, kcalc $k stopped"
for i in $(seq 50); do sleep 1; kill -0 "$k" 2>/dev/null || { echo "ok Kill ended it after $i s"; break; }; done
kill -0 "$k" 2>/dev/null && echo "FAIL kcalc is still there"
pgrep -x plasmashell >/dev/null && echo "ok the desktop still runs" || echo "FAIL no desktop"
journalctl --user -b --no-pager -o cat | grep -iE 'taskmanager.*(error|qml)|ContextMenu|TypeError|ReferenceError' | tail -10
echo "== done"; sync
