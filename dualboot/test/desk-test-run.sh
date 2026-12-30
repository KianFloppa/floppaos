#!/bin/bash
# The new packages in the live desktop of a FloppaOS image (app-test.sh): the sound and network panels in the real taskbar, the page Sound. SPDX-License-Identifier: GPL-3.0-or-later
exec > >(sudo tee /mnt/result.txt) 2>&1
pkill calamares; cd /tmp
sudo pacman -Sy >/dev/null 2>&1; sudo pacman -U --noconfirm --overwrite '*' /mnt/*.pkg.tar.zst 2>&1 | tail -8
pacman -Q plasma-workspace systemsettings floppaos-sound floppaos-network floppaos-clock floppaos-settings
[ ! -e /usr/lib/qt6/plugins/plasma/applets/org.kde.plasma.networkmanagement.so ] && echo "ok only one network sign" || echo "FAIL KDE's network sign is still there"
for d in "headset=HyperX Cloud II" "line=Speakers"; do pactl load-module module-null-sink "sink_name=${d%%=*}" "sink_properties=device.description=\"${d#*=}\"" >/dev/null; done
pactl set-default-sink headset; pactl set-sink-volume headset 64%
python3 -c "
import math,struct,sys
sys.stdout.buffer.write(b''.join(struct.pack('<hh',*[int(6000*math.sin(i*0.05)*abs(math.sin(i/9000)))]*2) for i in range(44100*90)))" > /tmp/z.raw
for a in "Discord:WEBRTC VoiceEngine:Discord" "spotify:Spotify:A song"; do IFS=: read -r b n m <<<"$a"; pacat --raw --client-name="$n" --stream-name="$m" --property=application.process.binary=$b /tmp/z.raw & done
systemctl --user restart plasma-plasmashell.service || { kquitapp6 plasmashell; sleep 2; plasmashell & }
sleep 14; echo "READY"
f=$HOME/.config/plasma-org.kde.plasma.desktop-appletsrc; grep -q '^plugin=org.floppaos.clock' "$f" && ! grep -q '^plugin=org.kde.plasma.digitalclock' "$f" && echo "ok KDE's clock became ours" || echo "FAIL KDE's clock is still in the taskbar"
[ ! -e /usr/lib/qt6/plugins/plasma/applets/org.kde.plasma.digitalclock.so ] && echo "ok only one clock" || echo "FAIL KDE's clock is still there"
/usr/lib/floppaos/clock --facts | cut -c1-900
journalctl --user -b --no-pager -o cat | grep -i 'floppaos.sound\|floppaos/sound\|SoundPanel\|plasma.volume\|floppaos.network\|floppaos/clock\|floppaos.clock\|floppaos/network\|NetworkPanel\|plasma.networkmanagement' | tail -15
sleep 14; systemsettings kcm_pulseaudio & sleep 14
ps -eo pcpu,rss,args | grep '[/]usr/lib/floppaos/\(sound\|network\)'
busctl --user call org.kde.kded6 /kded org.kde.kded6 loadedModules | grep -q '"networkmanagement"' && echo "ok KDE still asks for the passwords of VPNs" || echo "FAIL KDE's part for passwords does not run"
grep -h '^\(extra\|known\)Items=' ~/.config/plasma-org.kde.plasma.desktop-appletsrc | grep -o 'org[^,]*network[^,]*' | sort | uniq -c
journalctl --user -b --no-pager -o cat | grep -i 'floppaos.*qml\|SoundPage\|TypeError\|ReferenceError' | tail -15
echo "== done"; sync
