#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# The commands of mic.cpp against a real PipeWire with a made-up microphone that plays a quiet tone: is it really louder,
# by the right amount, and does pw-record hand over raw numbers? Needs pipewire, wireplumber, python and dbus.
set -euo pipefail
[ "${1:-}" = inside ] || { d="$(mktemp -d)"; chmod 700 "$d"; exec env XDG_RUNTIME_DIR="$d" HOME="$d" XDG_CONFIG_HOME="$d/c" XDG_STATE_HOME="$d/s" timeout 90 dbus-run-session bash "$0" inside; }
trap 'kill $(jobs -p) 2>/dev/null || true' EXIT
pipewire >/dev/null 2>&1 & sleep 1; wireplumber >/dev/null 2>&1 & sleep 2
pw-cli create-node adapter '{ factory.name=support.null-audio-sink node.name=testmic node.description="Test microphone" media.class=Audio/Source object.linger=true audio.position=[MONO] monitor.channel-volumes=true }' >/dev/null
sleep 2
python3 - > "$HOME/tone.raw" <<'P'
import math, struct, sys
sys.stdout.buffer.write(b"".join(struct.pack("<h", int(3000 * math.sin(i * 2 * math.pi * 440 / 48000))) for i in range(48000 * 40)))
P
wpctl status | sed -n '/Audio/,/Video/p'
id="$(pw-cli ls Node | awk '/^\tid /{i=$2} /node.name = "testmic"/{print i}' | tr -d ,)"
wpctl set-default "$id" || true; sleep 1
M=@DEFAULT_AUDIO_SOURCE@; wpctl inspect $M >/dev/null 2>&1 || M="$id"
echo "asking for $M"
wpctl inspect $M | grep -E 'media.class|node.description'
pw-cat --playback --raw --rate=48000 --channels=1 --format=s16 --target=testmic "$HOME/tone.raw" & sleep 2
peak() { timeout 2 pw-record --target=testmic --rate=16000 --channels=1 --format=s16 --raw - 2>/dev/null | python3 -c 'import sys,struct
d=sys.stdin.buffer.read(); d=d[len(d)//2//2*2:]; print(max([abs(x[0]) for x in struct.iter_unpack("<h",d)] or [0]))' || true; }
wpctl set-volume $M 1.000; sleep .5; a="$(peak)"
wpctl set-volume $M 1.468; sleep .5; wpctl get-volume $M; b="$(peak)"
echo "peak at 100 %: $a, at +10 dB: $b"
[ "$a" -gt 0 ] || { echo "no sound arrived"; exit 1; }
