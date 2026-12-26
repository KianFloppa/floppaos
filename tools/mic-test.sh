#!/bin/bash
# The page Microphone with a pretend microphone that always hears the same quiet tone: is +20 dB really ten times the signal in every
# kind of app (PipeWire, PulseAudio, ALSA), and can't Discord and browsers turn it down? As a user with a session of its own.
# Needs pipewire, wireplumber, pipewire-pulse, pipewire-alsa, alsa-utils, libpulse. SPDX-License-Identifier: GPL-3.0-or-later
export PIPEWIRE_DEBUG=0 WIREPLUMBER_DEBUG=0; set -u; T=$(mktemp -d); bad=0
[ "${1:-}" = here ] || systemctl --user restart pipewire pipewire-pulse wireplumber; sleep 3
pactl load-module module-null-sink media.class=Audio/Source/Virtual sink_name=mic channel_map=mono >/dev/null || exit 1; sleep 1
python3 -c "
import math,struct,wave
w=wave.open('$T/t.wav','wb'); w.setnchannels(1); w.setsampwidth(2); w.setframerate(48000)
w.writeframes(b''.join(struct.pack('<h',int(655*math.sin(i*2*math.pi*440/48000))) for i in range(48000*90)))"
pactl set-default-source mic; pw-play -P '{ node.name=tone node.autoconnect=false }' "$T/t.wav" & sleep 2
# by hand: a player is never connected to a microphone by itself
for o in $(pw-link -o | grep ^tone:); do for i in $(pw-link -i | grep ^mic:); do pw-link "$o" "$i"; done; done; sleep 1
MIC=@DEFAULT_AUDIO_SOURCE@
loud() { python3 -c "import struct,sys; d=sys.stdin.buffer.read(); s=struct.unpack('<%dh'%(len(d)//2),d[:len(d)//2*2])[-8000:]; print(max(map(abs,s)) if s else 0)"; }
pw() { timeout 2 pw-record --rate=16000 --channels=1 --format=s16 --raw - | loud; }
pulse() { timeout 3 parec --latency-msec=50 --format=s16le --rate=16000 --channels=1 | loud; }
alsa() { arecord -q -D pipewire -f S16_LE -r 16000 -c 1 -d 2 -t raw | loud; }
for kind in pw pulse alsa; do
  wpctl set-volume $MIC 1.000; sleep 0.4; a=$($kind); wpctl set-volume $MIC 2.154; sleep 0.4; b=$($kind)
  if [ "$a" -gt 300 ] && [ "$b" -gt $((a * 9)) ] && [ "$b" -lt $((a * 11)) ]; then echo "ok $kind apps: $a becomes $b"; else echo "FAIL $kind apps: $a becomes $b"; bad=1; fi
done
cp "$(command -v pactl)" "$T/Discord"; cp "$(command -v pactl)" "$T/chromium"
for app in Discord chromium; do "$T/$app" set-source-volume mic 30% >/dev/null 2>&1; case "$(wpctl get-volume $MIC)" in *2.15*) echo "ok $app can't turn it down" ;; *) echo "FAIL $app turned it down: $(wpctl get-volume $MIC)"; bad=1 ;; esac; done
pactl set-source-volume mic 50%; case "$(wpctl get-volume $MIC)" in *0.50*) echo "ok the settings still can" ;; *) echo "FAIL $(wpctl get-volume $MIC)"; bad=1 ;; esac
kill %1; [ "${1:-}" = here ] || systemctl --user stop pipewire pipewire-pulse wireplumber pipewire.socket pipewire-pulse.socket; exit $bad
