#!/bin/bash
# Wi-Fi & Internet (internet.rs) with real programs and pretend radios (the kernel's mac80211_hwsim): a router and a repeater with the
# same network, NetworkManager and wpa_supplicant in a small Arch system. Needs docker, iw and root; GitHub's runners have the radios.
# SPDX-License-Identifier: GPL-3.0-or-later
set -uo pipefail; cd "$(dirname "$0")/../.."; bad=0
ok() { if [ "$1" = 0 ]; then echo "ok    $2"; else echo "FAIL  $2 ${3:-}"; bad=1; fi; }
sudo modprobe -r mac80211_hwsim 2>/dev/null; sudo modprobe mac80211_hwsim radios=3 || exit 1
docker rm -f wifi >/dev/null 2>&1; trap 'docker rm -f wifi >/dev/null 2>&1' EXIT
docker run -d --name wifi --privileged --cgroupns=private --tmpfs /run --tmpfs /tmp:exec -v "$PWD:/repo:ro" -e container=docker archlinux:base-devel /usr/lib/systemd/systemd >/dev/null
in_it() { docker exec -i wifi bash -c "$1"; }
in_it 'pacman -Syu --noconfirm --needed rust networkmanager wpa_supplicant hostapd dnsmasq iw iproute2 iputils ethtool hwdata pacman-contrib python >/dev/null 2>&1
  rustc --edition 2024 -C opt-level=s -o /tmp/internet /repo/packages/floppaos-setup/internet.rs && install -Dm755 /tmp/internet /usr/lib/floppaos/internet
  install -Dm755 /repo/packages/floppaos-setup/90-floppaos-internet /usr/lib/NetworkManager/dispatcher.d/90-floppaos-internet
  useradd -m kian; ip netns add ap; ip netns exec ap ip link set lo up' || exit 1
pid=$(docker inspect -f '{{.State.Pid}}' wifi)
for p in $(ls /sys/class/ieee80211); do sudo iw phy "$p" set netns "$pid"; done
in_it 'set -e; cd /tmp; w=($(ls /sys/class/net | grep wlan)); phy() { cat /sys/class/net/$1/phy80211/name; }; me=${w[0]}; echo $me > me
  a=$(phy ${w[1]}); b=$(phy ${w[2]}); iw phy $a set netns name ap; iw phy $b set netns name ap
  n() { ip netns exec ap "$@"; }; n ip link add br0 type bridge; n ip addr add 10.9.0.1/24 dev br0; n ip addr add 1.1.1.1/32 dev lo; n ip link set br0 up
  i=0; for d in ${w[1]} ${w[2]}; do i=$((i+1)); n ip link set $d down; n ip link set $d address 02:91:ab:4$i:a3:c1
    printf "interface=%s\nbridge=br0\nssid=Floppa Home\nhw_mode=g\nchannel=%s\nieee80211n=1\nwpa=2\nwpa_key_mgmt=WPA-PSK\nrsn_pairwise=CCMP\nwpa_passphrase=a \\\\ b: ü\"9\n" $d $((i*5-4)) > ap$i.conf; n hostapd -B ap$i.conf >ap$i.log; done
  n ip link set br0 address 02:91:ab:41:a3:c0; n dnsmasq -i br0 --bind-interfaces -F 10.9.0.10,10.9.0.50 --port=0
  ip route del default; printf "[keyfile]\nunmanaged-devices=except:interface-name:%s\n" $me > /etc/NetworkManager/conf.d/lab.conf
  systemctl start dbus-org.freedesktop.nm-dispatcher.service 2>/dev/null || true; systemctl enable --now NetworkManager >/dev/null 2>&1; sleep 4; nmcli -t device' || exit 1
I=/usr/lib/floppaos/internet
f() { in_it "$I --facts" | python3 -c "import json,sys; d=json.load(sys.stdin); print(eval(sys.argv[1]))" "$1"; }
scans() { in_it "timeout $1 iw event 2>/dev/null | grep -c 'scan started'"; }
# the network panel in the taskbar, first of all while both access points are there; it forgets the network again
in_it 'cd /repo/packages/floppaos-network/core && CARGO_TARGET_DIR=/tmp/panel cargo build --release --locked 2>&1 | tail -2 && install -Dm755 /tmp/panel/release/network /usr/lib/floppaos/network && python3 /repo/tools/wifilab/panel.py'; ok $? "the network panel" "$(in_it 'journalctl -u NetworkManager -o cat | tail -25')"
in_it "$I --near" | tee /tmp/near.json | cut -c1-400; python3 -c "
import json; n=json.load(open('/tmp/near.json'))['near']; assert n[0]['name']=='Floppa Home' and len(n[0]['points'])==2 and n[0]['safe'] and not n[0]['known'], n"; ok $? "sees the network once, with both access points"
in_it "echo 'wrong password' | $I --join 'Floppa Home'" | grep -q '"done":false'; ok $? "a wrong password says so"
[ "$(in_it 'nmcli -t -f TYPE connection show | grep -c wireless')" = 0 ]; ok $? "and leaves nothing behind"
in_it "printf '%s\n' 'a \\ b: ü\"9' | $I --join 'Floppa Home'" | grep '"done":true'; ok $? "connects, with an odd password" "$(in_it 'journalctl -u NetworkManager -o cat | tail -15')"
sleep 3; in_it "$I --facts"; [ "$(f 'd["online"], d["kind"], d["air"]["name"], d["router"], d["search"]')" = "(True, 'wifi', 'Floppa Home', '10.9.0.1', False)" ]; ok $? "knows what is connected"
in_it "$I --driver"; in_it "$I --test" | tee /dev/stderr | python3 -c "import json,sys; t=json.load(sys.stdin)[\"test\"]; assert t[\"where\"]==\"good\" and t[\"at\"].startswith(\"02:91\"), t"; ok $? "the test: all good"
in_it "$I --near" | python3 -c "import json,sys; p=json.load(sys.stdin)[\"near\"][0][\"points\"]; print(p); assert all(x[5]==4 for x in p)"; ok $? "knows which Wi-Fi they can do"
one=$(f 'd["air"]["bssid"]'); [ "$one" = 02:91:AB:41:A3:C1 ] && two=02:91:AB:42:A3:C1 || two=02:91:AB:41:A3:C1
in_it "$I stay $two"; sleep 3; [ "$(f 'd["air"]["bssid"], d["air"]["stay"]')" = "('$two', '$two')" ]; ok $? "changes over to the other access point" "$(f 'd["air"]')"
[ "$(f 'd["air"]["between"]')" = "$([ "$two" = 02:91:AB:42:A3:C1 ] && echo True || echo False)" ]; ok $? "knows router from repeater"
in_it 'nmcli device disconnect $(cat /tmp/me) >/dev/null; nmcli connection up "Floppa Home" >/dev/null'; sleep 5; [ "$(f 'd["air"]["bssid"]')" = "$two" ]; ok $? "and is there again after a new connection" "$(f 'd["air"]')"
# the search: made to come every 3 seconds, then ours has to stop it without a new connection
fast='W=fi.w1.wpa_supplicant1; i=$(busctl call $W /fi/w1/wpa_supplicant1 $W GetInterface s $(cat /tmp/me) | cut -d\" -f2); n=$(busctl get-property $W $i $W.Interface CurrentNetwork | cut -d\" -f2); busctl set-property $W $n $W.Network Properties "a{sv}" 1 bgscan s simple:3:0:3'
in_it "$fast"; a=$(scans 25); [ "$a" -ge 1 ]; ok $? "Linux searches while it is connected ($a times in 25 s)"
since=$(in_it 'journalctl -u NetworkManager -o cat | grep -c "state change: .*activated"')
in_it "$I search off"; sleep 2; b=$(scans 25); [ "$b" = 0 ]; ok $? "switched off: $b times"
in_it "$fast; $I apply \$(cat /tmp/me)"; sleep 2; b=$(scans 10); [ "$b" = 0 ]; ok $? "and off again after a new connection: $b times"
in_it "$I search on"; in_it 'W=fi.w1.wpa_supplicant1; i=$(busctl call $W /fi/w1/wpa_supplicant1 $W GetInterface s $(cat /tmp/me) | cut -d\" -f2); n=$(busctl get-property $W $i $W.Interface CurrentNetwork | cut -d\" -f2); busctl get-property $W $n $W.Network Properties' | grep -q "simple:30:-70:86400"; ok $? "switched on: as NetworkManager wants it"
[ "$(in_it 'journalctl -u NetworkManager -o cat | grep -c "state change: .*activated"')" = "$since" ]; ok $? "all that without losing the connection"
in_it "$I search off; $I stay auto; cat /etc/floppaos/wifi"; in_it "$I --near" >/dev/null; ok $? "the list can still be looked at"
# the access point goes away: it has to come back by itself on the other one, although the search is off
now=$(f 'd["air"]["bssid"]'); in_it "pkill -f ap$([ "$now" = 02:91:AB:41:A3:C1 ] && echo 1 || echo 2).conf"; for t in $(seq 40); do sleep 1; x=$(f 'd["air"] and d["air"]["bssid"]'); [ "$x" != None ] && [ "$x" != "$now" ] && break; done
[ "$x" != None ] && [ "$x" != "$now" ]; ok $? "access point gone: on the other one after $t s" "$x"
in_it "$I --forget" | grep -q '"done":true' && [ "$(in_it 'nmcli -t -f TYPE connection show | grep -c wireless')" = 0 ]; ok $? "forgets the network"
exit $bad
