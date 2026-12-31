#!/bin/bash
# Pictures for the website: the newest FloppaOS in its live desktop, opened window by window at fixed times (site-shots.yml takes a picture every second).
# SPDX-License-Identifier: GPL-3.0-or-later
if [ -z "${ALONE:-}" ]; then ALONE=1 setsid -f bash "$0" >/dev/null 2>&1; sleep 1; pkill -x floppa-terminal; pkill -x konsole; exit; fi
exec > >(sudo tee /mnt/result.txt) 2>&1
begin=$SECONDS; at() { local n=$((begin + $1 - SECONDS)); [ $n -le 0 ] || sleep $n; }
pkill calamares; cd /tmp; d=$(xdg-user-dir DESKTOP); mkdir -p /tmp/away; mv "$d"/* /tmp/away/; mkdir -p "$d/Clips" "$d/Thumbnails"; echo a > "$d/Ideas for videos.txt"
sudo pacman -Sy >/dev/null 2>&1; sudo pacman -S --noconfirm --needed wl-clipboard $(pacman -Qq | grep '^floppaos-' | grep -vE 'theme-parts|fortnite|nvidia') 2>&1 | tail -3
sudo pacman -U --noconfirm --overwrite '*' /mnt/*.pkg.tar.zst 2>&1 | tail -4; systemctl --user daemon-reload; systemctl --user restart plasma-plasmashell
echo "READY after $((SECONDS - begin)) s"; pacman -Q | grep '^floppaos-' | tr '\n' ' '
at 150; mkdir -p ~/Videos/Clips ~/Pictures/Screenshots; floppa-files >/dev/null 2>&1 & at 156; systemsettings >/dev/null 2>&1 &
at 172; systemsettings kcm_floppaos_taskbar >/dev/null 2>&1 &
at 186; systemsettings kcm_floppaos_sound >/dev/null 2>&1 &
at 200; pkill -f systemsettings; pkill -x floppa-files; wl-copy "https://floppaos.pages.dev"; wl-copy "GG, that was close"; wl-copy "Stream starts at 20:00"
at 250; floppa-task-manager >/dev/null 2>&1 & at 262; pkill -x floppa-task-manager
floppa-terminal >/dev/null 2>&1 & floppa-calculator >/dev/null 2>&1 & floppa-notepad >/dev/null 2>&1 & at 285; echo "== done"; sync
