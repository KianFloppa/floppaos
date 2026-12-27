#!/bin/bash
# The new packages in the live desktop of a FloppaOS image (app-test.sh): the sound panel in the real taskbar, the page Sound. SPDX-License-Identifier: GPL-3.0-or-later
exec > >(sudo tee /mnt/result.txt) 2>&1
pkill calamares; cd /tmp
sudo pacman -Sy >/dev/null 2>&1; sudo pacman -U --noconfirm --overwrite '*' /mnt/*.pkg.tar.zst 2>&1 | tail -8
pacman -Q plasma-workspace systemsettings floppaos-sound floppaos-settings
for d in "headset=HyperX Cloud II" "line=Speakers"; do pactl load-module module-null-sink "sink_name=${d%%=*}" "sink_properties=device.description=\"${d#*=}\"" >/dev/null; done
pactl set-default-sink headset; pactl set-sink-volume headset 64%
python3 -c "
import math,struct,sys
sys.stdout.buffer.write(b''.join(struct.pack('<hh',*[int(6000*math.sin(i*0.05)*abs(math.sin(i/9000)))]*2) for i in range(44100*90)))" > /tmp/z.raw
for a in "Discord:WEBRTC VoiceEngine:Discord" "spotify:Spotify:A song"; do IFS=: read -r b n m <<<"$a"; pacat --raw --client-name="$n" --stream-name="$m" --property=application.process.binary=$b /tmp/z.raw & done
systemctl --user restart plasma-plasmashell.service || { kquitapp6 plasmashell; sleep 2; plasmashell & }
sleep 14; echo "READY"; journalctl --user -b --no-pager -o cat | grep -i 'floppaos.sound\|floppaos/sound\|SoundPanel\|plasma.volume' | tail -15
sleep 14; systemsettings kcm_pulseaudio & sleep 14
ps -eo pcpu,rss,args | grep '[/]usr/lib/floppaos/sound'
journalctl --user -b --no-pager -o cat | grep -i 'floppaos.*qml\|SoundPage\|TypeError\|ReferenceError' | tail -15
echo "== done"; sync
