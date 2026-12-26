#!/usr/bin/env bash
# Game Mode's network part (the real program, gamenet.rs) on a simulated home line. PC - router (slow line, big buffer) - server, 20 ms ping.
# Game: 60 small UDP packets a second, echoed. Stream: 8 Mbit/s over TCP (a program called obs). Others: greedy TCP.
# Usage: sudo tools/netlab/lab.sh <gamenet>. Needs iperf3 and sch_cake.
# SPDX-License-Identifier: GPL-3.0-or-later
set -u; G="$(realpath "$1")"; cd "$(dirname "$0")"; bad=0
for n in pc home net; do ip netns del $n 2>/dev/null; ip netns add $n; ip -n $n link set lo up; done
ip link add a0 netns pc type veth peer name a1 netns home; ip link add b0 netns home type veth peer name b1 netns net
P="ip netns exec pc"; R="ip netns exec home"; N="ip netns exec net"
$P ip addr add 10.0.1.2/24 dev a0; $R ip addr add 10.0.1.1/24 dev a1; $R ip addr add 10.0.2.1/24 dev b0; $N ip addr add 10.0.2.2/24 dev b1
for x in "pc a0" "home a1" "home b0" "net b1"; do set -- $x; ip -n $1 link set $2 up; ip netns exec $1 ethtool -K $2 tso off gso off gro off >/dev/null 2>&1; done
$P ip route add default via 10.0.1.1; $N ip route add default via 10.0.2.1; $R sysctl -qw net.ipv4.ip_forward=1
for n in pc net; do ip netns exec $n sysctl -qw net.ipv4.tcp_congestion_control=cubic net.core.default_qdisc=fq_codel; done
# the way through the internet: 10 ms each direction, no limit
$N tc qdisc add dev b1 root netem delay 10ms limit 100000
$N python3 game.py server & $N python3 web.py & for p in 5201 5202 5203; do $N iperf3 -s -p $p >/dev/null 2>&1 & done; sleep 1
line() { # up down (Mbit): the router's own simple queue, about 250 ms up and 120 ms down as cheap routers have it
  $R tc qdisc replace dev b0 root handle 1: netem delay 10ms limit 100000; $R tc qdisc replace dev b0 parent 1: handle 2: tbf rate $1mbit burst 16kb limit $(( $1 * 1000000 / 8 * 25 / 100 ))
  $R tc qdisc replace dev a1 root tbf rate $2mbit burst 32kb limit $(( $2 * 1000000 / 8 * 12 / 100 )); }
B=$(mktemp -d); for x in obs steam other; do cp "$(command -v iperf3)" "$B/$x"; done; cp "$(command -v bash)" "$B/reaper"
mkdir -p /run/floppaos-gamemode; GM=/run/floppaos-gamemode/status; export FLOPPAOS_GAMENET_TEST=http://10.0.2.2:8000 FLOPPAOS_GAMENET_PING=10.0.2.2
rm -rf /var/lib/floppaos-gamenet /etc/floppaos/network; S=15
is() { if eval "$2"; then echo "RES|ok $1"; else echo "RES|FAIL $1"; bad=1; fi; }
left() { $P tc qdisc show dev a0; $P tc filter show dev a0 ingress; $P ip link show floppagame0; }
try() { # name stream(0/1) uploads downloads
  local a= b= c=
  [ "$2" = 1 ] && { $P "$B/obs" -c 10.0.2.2 -p 5201 -b 8M -t $((S+6)) -J > s.json 2>/dev/null & a=$!; }
  [ "$3" -gt 0 ] && { $P "$B/other" -c 10.0.2.2 -p 5202 -P $3 -t $((S+6)) >/dev/null 2>&1 & b=$!; }
  [ "$4" -gt 0 ] && { $P "$B/steam" -c 10.0.2.2 -p 5203 -R -P $4 -t $((S+6)) > d.txt 2>/dev/null & c=$!; }
  echo '{"game":"Lab","power":true}' > $GM
  g=$($P "$B/reaper" -c "sleep 5; python3 game.py client $S 0; true" SteamLaunch AppId=1 -- /x/game); cp /run/floppaos-gamenet/status st 2>/dev/null
  wait $a $b $c; echo '{"game":null,"power":false,"last":{"game":"THE FINALS","gpu":97}}' > $GM
  sm="-"; [ "$2" = 1 ] && sm=$(python3 -c "import json;d=json.load(open('s.json'));i=[x['sum']['bits_per_second']/1e6 for x in d['intervals'][5:-1]];print(f\"{sum(i)/len(i):.1f} worst {min(i):.1f}\")" 2>/dev/null)
  local dl="-"; [ "$4" -gt 0 ] && dl=$(grep receiver d.txt | tail -1 | awk '{for(i=1;i<=NF;i++) if($i ~ /bits/) print $(i-1),$i}')
  printf 'RES|%s|%s|%s|%s\n' "$1" "$g" "$sm" "$dl"; sleep 6; }
under() { python3 -c "import sys; a=sys.argv; sys.exit(not float(a[1].split(',')[int(a[2])]) < float(a[3]))" "$g" "$1" "$2"; }
echo '{"game":null}' > $GM
for l in "10 50" "40 100"; do set -- $l; U=$1 D=$2; line $U $D; echo "RES|## $U up / $D down|ping ms avg, p99, max, lost %|stream Mbit/s|download"
  try "stream + upload + download, without Game Mode" 1 4 8
  $P "$G" --test | sed 's/^/RES|/'; echo "RES|measured: $(cat /var/lib/floppaos-gamenet/lines)"
  is "the line is measured right" "tail -1 /var/lib/floppaos-gamenet/lines | awk '{exit !(\$2>$D*850 && \$2<$D*1080 && \$3>$U*850 && \$3<$U*1080)}'"
  $P "$G" daemon > gn.log 2>&1 & sleep 1
  try "the same, with it" 1 4 8; cat st; is "the game's ping stays" 'under 1 32'; is "the stream keeps its 8 Mbit" 'awk "{exit !(\$1>7.3)}" <<<"$sm"'; is "Steam waits" 'grep -q "\"held\":[1-9]" st'
  is "it says so: stream live, downloads wait, connection stable" 'grep -qE "\"waiting\":true,\"live\":[789]" st && grep -q "\"state\":\"stable\"" st'
  is "everything is back after the game" '! left 2>&1 | grep -E "cake|clsact|flower|UP"'
  $P "$G" --hold off; try "downloads don't wait" 1 0 8; is "the game's ping stays" 'under 1 32'
  $P "$G" --order other,game,obs; try "another program first" 0 4 0; is "even then the game is fine" 'under 1 45'
  $P "$G" --mode off; sleep 5; rm -f /etc/floppaos/network
  # killed in the middle of a game
  echo '{"game":"Lab","power":true}' > $GM; sleep 8; is "it is on" 'left 2>&1 | grep -q cake'; pkill -9 -f "^$G daemon"; $P "$G" restore; is "killed: restore puts it back" '! left 2>&1 | grep -E "cake|clsact|flower|UP"'
  echo '{"game":null}' > $GM; cat gn.log; rm -f /var/lib/floppaos-gamenet/lines; done
pkill -f game.py; pkill -f web.py; pkill iperf3; exit $bad
