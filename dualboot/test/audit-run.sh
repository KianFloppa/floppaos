#!/bin/bash
# What runs in a FloppaOS after the login, what it costs, what is Python or a script: in the live desktop with the newest packages (app-test.sh).
# SPDX-License-Identifier: GPL-3.0-or-later
exec > >(sudo tee /mnt/result.txt) 2>&1
pkill calamares; sudo pacman -Sy >/dev/null 2>&1; sudo pacman -S --noconfirm --needed $(pacman -Qq | grep '^floppaos-' | grep -vE 'theme-parts|fortnite|nvidia|settings') 2>&1 | tail -2
mem() { local s=0 p m; for p in $(pgrep -u "$UID"); do m=$(sudo awk '/^Pss:/{print $2}' /proc/$p/smaps_rollup 2>/dev/null); s=$((s + ${m:-0})); done; echo "$((s / 1024)) MB"; }
pss() { local s=0 p m; for p in $(pgrep -f "$1"); do [ "$p" = $$ ] && continue; m=$(sudo awk '/^Pss:/{print $2}' /proc/$p/smaps_rollup 2>/dev/null); s=$((s + ${m:-0})); done; echo "$s kB"; }
sleep 20; echo "== before: $(mem)"; free -m | sed -n 2p
echo "== who starts them"
for u in systemd-nsresourced.service systemd-nsresourced.socket systemd-homed.service systemd-userdbd.socket systemd-mountfsd.socket systemd-coredumpd.service lvm2-monitor.service systemd-networkd.service ModemManager.service avahi-daemon.service cups.service; do
  echo "$u: $(systemctl is-enabled $u 2>&1 | head -1), $(systemctl is-active $u), wanted by $(systemctl list-dependencies --reverse --plain $u 2>/dev/null | sed -n '2,4p' | tr -s ' \n' ' ')"; done
ls -l /etc/systemd/system/*.wants/ 2>/dev/null | grep -oE '[^ ]+ -> .*' | cut -c1-120; journalctl -b -u systemd-nsresourced --no-pager | tail -5
echo "== portal of GTK"; cat /usr/share/xdg-desktop-portal/kde-portals.conf; echo "gtk $(pss 'desktop-portal-gtk'), gvfs $(pss gvfsd), dconf $(pss dconf-service)"
sudo mkdir -p /etc/xdg-desktop-portal; printf '[preferred]\ndefault=kde\norg.freedesktop.impl.portal.Settings=kde\n' | sudo tee /etc/xdg-desktop-portal/kde-portals.conf >/dev/null
systemctl --user stop xdg-desktop-portal xdg-desktop-portal-gtk gvfs-daemon dconf; pkill gvfsd; sleep 1; systemctl --user start xdg-desktop-portal; sleep 5
busctl --user call org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop org.freedesktop.portal.Settings ReadOne ss org.freedesktop.appearance color-scheme && echo "ok the portal answers" || echo "FAIL the portal"
echo "after: gtk $(pss 'desktop-portal-gtk'), gvfs $(pss gvfsd), dconf $(pss dconf-service)"; pgrep -a "gtk|gvfs|dconf"
timeout 12 zenity --info --text=hello & sleep 8; echo "with a GTK window: gtk $(pss 'desktop-portal-gtk'), gvfs $(pss gvfsd), dconf $(pss dconf-service)"; sleep 5; sudo cp /mnt/result.txt /dev/null
echo "== KDE's background program: each part"; for m in $(busctl --user call org.kde.kded6 /kded org.kde.kded6 loadedModules | grep -oE '"[^"]+"' | tr -d '"'); do a=$(pss '/kded6'); busctl --user call org.kde.kded6 /kded org.kde.kded6 unloadModule s "$m" >/dev/null; sleep 1; echo "$m: $a -> $(pss '/kded6')"; done
echo "== services off"; sudo systemctl stop systemd-homed systemd-nsresourced.socket systemd-nsresourced; sleep 2; sudo -k; sudo true && echo "ok sudo"; id; loginctl list-sessions --no-legend; echo "after: $(mem)"; free -m | sed -n 2p
echo "== done"; sync
