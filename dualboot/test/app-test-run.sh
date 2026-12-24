#!/bin/bash
# Runs inside the live desktop (app-test.sh). SPDX-License-Identifier: GPL-3.0-or-later
exec > >(sudo tee /mnt/result.txt) 2>&1
sudo install -Dm755 /mnt/FinalsData /tmp/fd/FinalsData; sudo chown -R "$USER" /tmp/fd; cd /tmp/fd
pkill calamares
out=$(kscreen-doctor -o | sed 's/\x1b\[[0-9;]*m//g' | awk '/^Output/{print $3; exit}')
kscreen-doctor "output.$out.scale.1.25"; sleep 3
kscreen-doctor -o | sed 's/\x1b\[[0-9;]*m//g' | grep -E "Output|Geometry|Scale"
command -v xrdb xprop; xrdb -query; xprop -root RESOURCE_MANAGER 2>/dev/null
(sudo pacman -Sy --noconfirm tesseract tesseract-data-eng >/tmp/fd/pac 2>&1; tail -2 /tmp/fd/pac)
cat > names.sh <<'N'
printf '\033[2J\033[8;1H'; for n in Example#0001 KianTest#4321 SomePlayer#7788 AnotherOne#1234; do printf '          %s      1 200\n\n' "$n"; done; sleep 100
N
# an X11 window in fullscreen stands in for the game (Proton games are X11 windows too)
QT_QPA_PLATFORM=xcb konsole --fullscreen --hide-menubar --hide-tabbar -e bash /tmp/fd/names.sh & sleep 6
echo "== reader"; ./FinalsData --read-test; tail -3 ~/.local/share/finals-data/log.txt
cat ~/.local/share/applications/finals-data.desktop
echo "== pop-ups"; FD_DEMO=1 timeout 22 ./FinalsData --tray --updated & 
sleep 11; pacman -Q gst-plugins-good pipewire-audio
wait %2 2>/dev/null; sleep 12
for f in ~/.config/finals-data/sound-now; do ls -l "$f"; timeout 8 pw-play --volume=0.6 "$f"; echo "pw-play: $?"; done
echo "== done"; sync
