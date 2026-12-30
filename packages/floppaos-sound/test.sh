#!/bin/bash
# The core of the sound panel in a real sound system without speakers: does it see programs, is 200 % really louder, does it stay?
# test.sh <the program "sound"> [here: starts a sound system of its own]. SPDX-License-Identifier: GPL-3.0-or-later
S=$1; bad=0; T=$(mktemp -d)
if [ "${2:-}" = here ]; then
  export XDG_RUNTIME_DIR=$T/run HOME=$T/home XDG_CONFIG_HOME=$T/home/.config XDG_STATE_HOME=$T/home/.local/state PIPEWIRE_DEBUG=0 WIREPLUMBER_DEBUG=0; mkdir -p -m 700 "$XDG_RUNTIME_DIR" "$HOME"
  exec dbus-run-session bash "$0" "$S" inside
fi
[ "${2:-}" != inside ] || { pipewire & sleep 0.5; wireplumber & pipewire-pulse & sleep 3; }
pactl load-module module-null-sink sink_name=speakers sink_properties=device.description=Speakers >/dev/null || exit 1
pactl load-module module-null-sink sink_name=headset sink_properties=device.description=Headset >/dev/null
pactl load-module module-null-sink media.class=Audio/Source/Virtual sink_name=mic channel_map=mono sink_properties=device.description=mic >/dev/null; pactl set-default-sink speakers; pactl set-default-source mic; sleep 1
python3 -c "
import math,struct,wave
w=wave.open('$T/t.wav','wb'); w.setnchannels(2); w.setsampwidth(2); w.setframerate(48000)
w.writeframes(b''.join(struct.pack('<hh',*[int(1300*math.sin(i*2*math.pi*440/48000))]*2) for i in range(48000*60)))"
play() { paplay --client-name="WEBRTC VoiceEngine" --property=application.process.binary=Discord "$T/t.wav" 7>&- & }
loud() { timeout 1.5 parec -d "$1.monitor" --format=s16le --channels=1 --latency-msec=50 | python3 -c "import struct,sys; d=sys.stdin.buffer.read(); s=struct.unpack('<%dh'%(len(d)//2),d[:len(d)//2*2])[-9600:]; print(max(map(abs,s)) if s else 0)"; }
pw-play -P '{ node.name=tone node.autoconnect=false stream.monitor=true }' "$T/t.wav" & tone=$!; sleep 1
for o in $(pw-link -o | grep ^tone:); do for i in $(pw-link -i | grep ^mic:); do pw-link "$o" "$i"; done; done
play; player=$!; sleep 1
mkfifo "$T/in"; "$S" <"$T/in" >"$T/out" & pid=$!; exec 7>"$T/in"
say() { echo "$*" >&7; sleep 0.5; }
get() { grep '^state' "$T/out" | tail -1 | cut -c7- | python3 -c "import json,sys; d=json.load(sys.stdin); print($1)"; }
is() { local v; v=$(get "$2"); if [ "$v" = "$3" ]; then echo "ok $1"; else echo "FAIL $1: $v instead of $3"; bad=1; fi; }
sleep 1
is "it finds the devices" '[(o["name"], o["chosen"]) for o in d["outs"]]' "[('Speakers', True), ('Headset', False)]"
is "the microphone too" '[(o["name"], o["chosen"]) for o in d["ins"]]' "[('mic', True)]"
is "Discord is called Discord" '[(a["name"], a["volume"], a["playing"]) for a in d["apps"]]' "[('Discord', 100, True)]"
a=$(get 'd["apps"][0]["id"]'); o=$(get 'd["outs"][0]["id"]'); h=$(get 'd["outs"][1]["id"]')
x=$(loud speakers); say volume app "$a" 200; y=$(loud speakers)
if [ "$x" -gt 900 ] && [ "$y" -gt $((x * 7)) ] && [ "$y" -lt $((x * 9)) ]; then echo "ok 200 %: $x becomes $y"; else echo "FAIL 200 %: $x becomes $y"; bad=1; fi
is "it shows 200" 'd["apps"][0]["volume"]' 200
say volume app "$a" 900; is "never more than 200" 'd["apps"][0]["volume"]' 200
say volume app "$a" 170; kill $player; sleep 1; is "gone when it ends" 'd["apps"]' "[]"
play; player=$!; sleep 1.5; is "the next call is as loud as the last" 'd["apps"][0]["volume"]' 170
a=$(get 'd["apps"][0]["id"]'); say mute app "$a" 1; is "muted" 'd["apps"][0]["muted"]' True; say mute app "$a" 0; is "and back" 'd["apps"][0]["muted"]' False
say move app "$a" "$h"; is "over to the headset" 'd["apps"][0]["device"] == d["outs"][1]["id"]' True
say volume out "$o" 40; is "the speakers" 'd["outs"][0]["volume"]' 40
say balance out "$o" -50; is "more to the left, just as loud" '(d["outs"][0]["balance"], d["outs"][0]["volume"])' "(-50, 40)"
say volume out "$o" 80; is "louder keeps the balance" '(d["outs"][0]["balance"], d["outs"][0]["volume"])' "(-50, 80)"
say volume out "$o" 0; say volume out "$o" 60; is "from silent back" 'd["outs"][0]["volume"]' 60
say default out "$h"; is "another output for everything" '[o["chosen"] for o in d["outs"]]' "[False, True]"
say volume event x 30; is "the system's own sounds" 'd["event"]["volume"]' 30
parec -d mic --client-name=Zoom >/dev/null 7>&- & ear=$!; sleep 1; is "who listens" '[r["name"] for r in d["recs"]]' "['Zoom']"; kill $ear
# the sign of the microphone: only while somebody else listens, and gone with them
ears() { pactl list short source-outputs | wc -l; }; mic() { grep '^mic' "$T/out" | tail -1; }; ticks() { awk '{print $14+$15}' "/proc/$pid/stat"; }
ok() { if [ "$2" "$3" "$4" ]; then echo "ok $1"; else echo "FAIL $1: $2 $3 $4"; bad=1; fi; }
say hear 1; sleep 1; ok "never opens the microphone by itself" "$(ears)$(mic)" = 0
parec -d speakers.monitor --client-name=OBS >/dev/null 7>&- & ear=$!; sleep 1; ok "what the speakers play is no microphone" "$(ears)$(mic)" = 1; kill $ear; sleep 0.5
parec -d mic --client-name=Zoom >/dev/null 7>&- & ear=$!; sleep 1.5; ok "hears how loud it is" "$(mic | cut -d' ' -f3)" = 2; ok "with one ear" "$(ears)" = 2
is "which is no program" '[r["name"] for r in d["recs"]]' "['Zoom']"
n=$(ticks); w=$(awk '/^voluntary/{print $2}' "/proc/$pid/status"); sleep 5; echo "asleep while it measures: $(( $(ticks) - n )) of 500 ticks, $(( ($(awk '/^voluntary/{print $2}' "/proc/$pid/status") - w) / 5 )) times awake in a second"
i=$(get 'd["ins"][0]["id"]'); say mute in "$i" 1; sleep 0.5; ok "a muted one is left alone" "$(ears) $(mic)" = "1 mic 0 0"; say mute in "$i" 0; sleep 1; ok "and heard again" "$(ears)" = 2
kill $ear; sleep 0.4; ok "stops with the program" "$(ears) $(mic)" = "0 mic 0 0"; say hear 0
n=$(wc -l <"$T/out"); sleep 2; [ "$(wc -l <"$T/out")" = "$n" ] && echo "ok quiet when nothing changes" || { echo "FAIL it talks without a reason"; bad=1; }
say watch 1; sleep 1; if grep '^levels' "$T/out" | grep -q "\"a$(get 'd["apps"][0]["id"]')\":0.0*[1-9]"; then echo "ok shows how loud each program is"; else echo "FAIL levels"; grep '^levels' "$T/out" | tail -2; bad=1; fi
is "its own ears are no program" '([a["name"] for a in d["apps"]], d["recs"])' "(['Discord'], [])"
say watch 0; sleep 0.5; [ "$(pactl list short source-outputs | wc -l)" = 0 ] && echo "ok and stops listening" || { echo "FAIL still listens"; pactl list source-outputs | grep -E "Source Output|application.name|media.name|Corked|process.binary"; bad=1; }
say test "$h" front-left; [ "$(pactl list sink-inputs | grep -c 'Speaker test')" -gt 0 ] && echo "ok the test sound" || { echo "FAIL test sound"; bad=1; }
t=$(awk '{print $14+$15}' "/proc/$pid/stat"); sleep 5; echo "asleep: $(( $(awk '{print $14+$15}' "/proc/$pid/stat") - t )) of 500 ticks, $(awk '/^Pss:/{print $2}' "/proc/$pid/smaps_rollup") KB"
exec 7>&-; sleep 0.5; kill -0 "$pid" 2>/dev/null && { echo "FAIL it stays when nobody listens"; bad=1; } || echo "ok it ends with the panel"
"$S" --facts | grep -q '^state {' && echo "ok one answer for reports" || { echo "FAIL --facts"; bad=1; }
kill $player $tone; [ "${2:-}" != inside ] || kill %1 %2 %3 2>/dev/null; exit $bad
