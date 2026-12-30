#!/bin/bash
# Floppa Desktop comes as an update into the live desktop of a real FloppaOS image (app-test.sh): before, after, and a hand that clicks on it from
# outside at fixed times. Pictures both-*.png. SPDX-License-Identifier: GPL-3.0-or-later
exec > >(sudo tee /mnt/result.txt) 2>&1
begin=$SECONDS; at() { local n=$((begin + $1 - SECONDS)); [ $n -le 0 ] || sleep $n; }
pic() { timeout 25 spectacle -b -n -f -o "/tmp/both-$1.png" >/dev/null 2>&1; sleep 1; sudo cp "/tmp/both-$1.png" /mnt/ || echo "no picture $1"; }
pkill calamares; cd /tmp; f=$HOME/.config/plasma-org.kde.plasma.desktop-appletsrc; d=$(xdg-user-dir DESKTOP)
mkdir -p "$d/Clips"; echo a > "$d/Ideas for videos.txt"; echo b > "$d/a.txt"
for p in $(pgrep -x konsole); do qdbus6 org.kde.KWin /KWin org.kde.KWin.showDesktop true >/dev/null 2>&1; break; done; sleep 3
# the newest FloppaOS first: this image is older
sudo pacman -Sy >/dev/null 2>&1; sudo pacman -S --noconfirm --needed $(pacman -Qq | grep '^floppaos-' | grep -vE 'theme-parts|fortnite|nvidia|settings') 2>&1 | tail -3
systemctl --user daemon-reload; systemctl --user restart plasma-plasmashell; sleep 14; pic 1-before
grep -E '^(plugin|extraItems)=' "$f" | sort > /tmp/then
sudo pacman -U --noconfirm --overwrite '*' /mnt/*.pkg.tar.zst 2>&1 | tail -6
pacman -Q plasma-workspace plasma-desktop kwin qt6-base $(pacman -Qq | grep '^floppaos-'); systemctl --user daemon-reload; systemctl --user restart plasma-plasmashell; sleep 16
/usr/lib/floppaos/desktop-switch facts; pic 2-after
for p in tasks tray power clipboard drives desktop; do grep -qE "^(plugin|extraItems)=(.*,)?org\.floppaos\.$p(,|\$)" "$f" && echo "ok $p is ours" || echo "FAIL $p is not there"; done
grep -E '^(plugin|extraItems)=' "$f" | sort | diff /tmp/then - | cut -c1-600
journalctl --user -b --since -40s --no-pager -o cat | grep -aE 'floppaos.*(TypeError|ReferenceError|Error:|not installed)|part-broken|error when loading' | sort | uniq -c | cut -c1-300 | grep . && echo "FAIL something complains" || echo "ok nothing complains"
for x in none; do /usr/lib/floppaos/taskbar-look --facts | cut -c1-600; done
echo "READY after $((SECONDS - begin)) s"
floppa-files >/dev/null 2>&1 & systemsettings >/dev/null 2>&1 &
sleep 12; pic 3-windows
ps -eo pcpu,rss,args | grep '[/]usr/lib/floppaos/\(tasks\|tray\|power\|clipboard\|drives\|desktop\)$'
wl-copy "https://www.youtube.com/@KianFloppa" 2>/dev/null; wl-copy "sudo pacman -Syu" 2>/dev/null
echo "CLICKS after $((SECONDS - begin)) s"; at 330
journalctl --user -b --since -120s --no-pager -o cat | grep -aE 'floppaos.*(TypeError|ReferenceError|Error:)|part-broken' | sort | uniq -c | cut -c1-300
/usr/lib/floppaos/desktop-switch back; sleep 16; pic 9-back; grep -E '^(plugin|extraItems)=' "$f" | sort | diff /tmp/then - && echo "ok back gives exactly what was there"
echo "== done"; sync
