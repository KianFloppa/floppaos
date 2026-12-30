#!/bin/bash
# Tests fans.rs with a pretend mainboard and AMD card. SPDX-License-Identifier: GPL-3.0-or-later
set -u; cd "$(dirname "$0")"; T=$(mktemp -d); trap 'kill $D 2>/dev/null; rm -rf "$T"' EXIT; D=; bad=0
export FLOPPAOS_FANS_ROOT="$T/r"; H="$T/r/sys/class/hwmon"; OD="$H/hwmon1/device/gpu_od/fan_ctrl"
rustc --edition 2024 -D warnings -o "$T/fans" fans.rs && rustc --edition 2024 -D warnings --test -o "$T/own" fans.rs && "$T/own" -q || exit 1
mkdir -p "$H"/hwmon{0,1,2} "$OD" "$T/r/run" "$T/r/sys/class/power_supply"
w() { echo "$2" > "$H/$1"; }; r() { cat "$H/$1"; }
w hwmon0/name nct6799; for n in 1 2 3; do w hwmon0/fan${n}_input 900; w hwmon0/pwm$n 100; w hwmon0/pwm${n}_enable 5; done; w hwmon0/fan3_input 0
w hwmon1/name amdgpu; w hwmon1/fan1_input 800; w hwmon1/pwm1 60; w hwmon1/temp1_input 50000; w hwmon1/temp2_input 62000
printf 'OD_FAN_CURVE:\n0: 0C 0%%\n1: 0C 0%%\n2: 0C 0%%\n3: 0C 0%%\n4: 0C 0%%\nOD_RANGE:\nFAN_CURVE(hotspot temp): 25C 100C\nFAN_CURVE(fan speed): 23%% 100%%\n' > "$OD/fan_curve"
printf 'FAN_ZERO_RPM_ENABLE:\n1\nOD_RANGE:\nZERO_RPM_ENABLE: 0 1\n' > "$OD/fan_zero_rpm_enable"
w hwmon2/name k10temp; w hwmon2/temp1_input 40000
is() { if [ "$2" = "$3" ]; then echo "ok    $1"; else echo "FAIL  $1: '$2' instead of '$3'"; bad=1; fi; }
q() { "$T/fans" --facts | python3 -c "import json,sys; d=json.load(sys.stdin); print($1)"; }
is "two fans turn, one place is empty" "$(q "[f['id'] for f in d['fans']]")" "['nct6799-pwm1', 'nct6799-pwm2']"
is "the card" "$(q "d['card']['rpm'], d['can'], d['zero'], d['heat'], d['cpu']")" "800 True True 62 40"
is "nothing is changed without a wish" "$("$T/fans" daemon >/dev/null; r hwmon0/pwm1_enable)" 5
"$T/fans" --set nct6799-pwm1 own cpu 40:30,55:40,70:60,80:80,90:100 | grep -q '"wrong":""' || { echo FAIL set; bad=1; }
for no in "--set nct6799-pwm1 own cpu 40:30" "--set ../x bios" "--set gpu loud" "--set nct6799-pwm1 own net 40:30,55:40,70:60,80:80,90:100" "--zero maybe"; do "$T/fans" $no | grep -q '"wrong":""' && { echo "FAIL took: $no"; bad=1; }; done
"$T/fans" --name nct6799-pwm1 'Front "top"' >/dev/null; is "a name" "$(q "d['fans'][0]['name']")" 'Front "top"'
"$T/fans" daemon > "$T/log" 2>&1 & D=$!
sleep 1; is "by hand" "$(r hwmon0/pwm1_enable)" 1; is "the other one stays with the BIOS" "$(r hwmon0/pwm2_enable) $(r hwmon0/pwm2)" "5 100"
sleep 6; is "cool: down to 30 %, slowly" "$(q "30 <= d['fans'][0]['percent'] <= 34")" True
w hwmon2/temp1_input 75000; sleep 2.5; is "75 degrees: 70 % at once" "$(r hwmon0/pwm1)" 178
w hwmon2/temp1_input 95000; sleep 2.5; is "too hot: the top" "$(r hwmon0/pwm1)" 255
w hwmon0/pwm1_enable 5; w hwmon2/temp1_input 75000; sleep 6.5; is "taken back after sleep" "$(r hwmon0/pwm1_enable)" 1
rm "$H/hwmon2/temp1_input"; sleep 2.5; is "no heat to read: the top" "$(r hwmon0/pwm1)" 255; w hwmon2/temp1_input 40000
"$T/fans" --set gpu quiet >/dev/null; sleep 2.5; is "the card takes the curve" "$(cat "$OD/fan_curve")" c
"$T/fans" --set nct6799-pwm1 bios >/dev/null; "$T/fans" --set gpu bios >/dev/null; sleep 2.5
is "back to the BIOS" "$(r hwmon0/pwm1_enable) $(r hwmon0/pwm1)" "5 100"; kill -0 $D 2>/dev/null && { echo "FAIL still runs"; bad=1; } || echo "ok    ends when there is nothing to do"
"$T/fans" --set nct6799-pwm2 full >/dev/null; "$T/fans" daemon >/dev/null 2>&1 & D=$!; sleep 1; is "full" "$(r hwmon0/pwm2)" 255; kill -9 $D; "$T/fans" restore; is "killed: goes back too" "$(r hwmon0/pwm2_enable) $(r hwmon0/pwm2)" "5 100"
exit $bad
