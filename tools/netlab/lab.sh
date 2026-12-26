#!/usr/bin/env bash
# A simulated home line: what Game Mode's network ideas are worth. PC - router (slow line, big buffer) - server, 20 ms ping.
# Game: 60 small UDP packets a second, echoed. Stream: 8 Mbit/s over TCP. Others: greedy TCP. Needs root, iperf3 and sch_cake.
# SPDX-License-Identifier: GPL-3.0-or-later
set -u; cd "$(dirname "$0")"
for n in pc home net; do ip netns del $n 2>/dev/null; ip netns add $n; ip -n $n link set lo up; done
ip link add a0 netns pc type veth peer name a1 netns home; ip link add b0 netns home type veth peer name b1 netns net
P="ip netns exec pc"; R="ip netns exec home"; N="ip netns exec net"
$P ip addr add 10.0.1.2/24 dev a0; $R ip addr add 10.0.1.1/24 dev a1; $R ip addr add 10.0.2.1/24 dev b0; $N ip addr add 10.0.2.2/24 dev b1
for x in "pc a0" "home a1" "home b0" "net b1"; do set -- $x; ip -n $1 link set $2 up; ip netns exec $1 ethtool -K $2 tso off gso off gro off >/dev/null 2>&1; done
$P ip route add default via 10.0.1.1; $N ip route add default via 10.0.2.1; $R sysctl -qw net.ipv4.ip_forward=1
for n in pc net; do ip netns exec $n sysctl -qw net.ipv4.tcp_congestion_control=cubic net.core.default_qdisc=fq_codel; done
# the way through the internet: 10 ms each direction, no limit
$N tc qdisc add dev b1 root netem delay 10ms limit 100000
$P ip link add ifb0 type ifb; $P ip link set ifb0 up
$N python3 game.py server & for p in 5201 5202 5203; do $N iperf3 -s -p $p >/dev/null 2>&1 & done; sleep 1
line() { # up down (Mbit): the router's own simple queue, about 250 ms up and 120 ms down as cheap routers have it
  $R tc qdisc replace dev b0 root handle 1: netem delay 10ms limit 100000; $R tc qdisc replace dev b0 parent 1: handle 2: tbf rate $1mbit burst 16kb limit $(( $1 * 1000000 / 8 * 25 / 100 ))
  $R tc qdisc replace dev a1 root tbf rate $2mbit burst 32kb limit $(( $2 * 1000000 / 8 * 12 / 100 )); }
clean() { $P tc qdisc del dev a0 root 2>/dev/null; $P tc qdisc del dev a0 ingress 2>/dev/null; $P tc qdisc del dev ifb0 root 2>/dev/null; }
up() { $P tc qdisc replace dev a0 root cake bandwidth $1kbit $2 ether-vlan; }
down() { $P tc qdisc add dev a0 handle ffff: ingress; $P tc filter add dev a0 parent ffff: matchall action mirred egress redirect dev ifb0; $P tc qdisc replace dev ifb0 root cake bandwidth $1kbit $2 ingress; }
S=15
try() { # name stream(0/1) uploads downloads marks(0/1) congestion
  local tos_s=0 tos_o=0; [ "$5" = 1 ] && { tos_s=136; tos_o=32; }
  [ "$2" = 1 ] && $P iperf3 -c 10.0.2.2 -p 5201 -b 8M -t $((S+3)) -S $tos_s -C ${6:-cubic} -J > s.json 2>/dev/null & local a=$!
  [ "$3" -gt 0 ] && $P iperf3 -c 10.0.2.2 -p 5202 -P $3 -t $((S+3)) -S $tos_o >/dev/null 2>&1 & local b=$!
  [ "$4" -gt 0 ] && $P iperf3 -c 10.0.2.2 -p 5203 -R -P $4 -t $((S+3)) > d.txt 2>/dev/null & local c=$!
  sleep 2; local g; g=$($P python3 game.py client $S $5); wait $a $b $c
  local st="-"; [ "$2" = 1 ] && st=$(python3 -c "import json;d=json.load(open('s.json'));i=[x['sum']['bits_per_second']/1e6 for x in d['intervals'][2:-1]];print(f\"{sum(i)/len(i):.1f} worst {min(i):.1f}\")" 2>/dev/null)
  local dl="-"; [ "$4" -gt 0 ] && dl=$(grep receiver d.txt | tail -1 | awk '{for(i=1;i<=NF;i++) if($i ~ /bits/) print $(i-1),$i}')
  printf 'RES|%s|%s|%s|%s\n' "$1" "$g" "$st" "$dl"; }
for l in "10 50" "40 100"; do set -- $l; U=$1 D=$2; line $U $D; echo "RES|## $U up / $D down|ping ms avg, p99, max, lost %|stream Mbit/s|download"
  clean; try "game only" 0 0 0 0; try "game + stream" 1 0 0 0
  try "+ upload, as now" 1 4 0 0; up $((U*920)) besteffort; try "+ upload, fair queue" 1 4 0 0; up $((U*920)) diffserv4; try "+ upload, queue + order" 1 4 0 1; try "  same, stream with BBR" 1 4 0 1 bbr
  clean; try "stream + upload, BBR only" 1 4 0 0 bbr; try "stream + Steam download, as now" 1 0 8 0; up $((U*920)) diffserv4; down $((D*900)) besteffort; try "stream + Steam download, queue both ways" 1 0 8 1
  down $((D*500)) besteffort 2>/dev/null; clean; done
pkill -f game.py; pkill iperf3; true
