#!/bin/bash
# Test of quiet-services with a pretend system in a folder. SPDX-License-Identifier: GPL-3.0-or-later
cd "$(dirname "$0")"; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; bad=0
is() { [ "$2" = "$3" ] && echo "ok $1" || { echo "FAIL $1: '$2' instead of '$3'"; bad=1; }; }
new() { rm -rf "$T/r"; mkdir -p "$T"/r/{etc/systemd/network,var/lib/{machines,systemd/home},home/kian,usr/lib/systemd/system}; touch "$T/r/etc/machine-id" "$T"/r/etc/systemd/network/20-{ethernet,wlan}.network
  for u in NetworkManager systemd-networkd systemd-networkd-wait-online systemd-homed bluetooth hv_kvp_daemon; do printf '[Service]\nExecStart=/bin/true\n[Install]\nWantedBy=multi-user.target\n' > "$T/r/usr/lib/systemd/system/$u.service"; done
  for u in systemd-networkd systemd-nsresourced systemd-mountfsd; do printf '[Socket]\nListenStream=/run/x\n[Install]\nWantedBy=sockets.target\n' > "$T/r/usr/lib/systemd/system/$u.socket"; done
  systemctl --root="$T/r" enable $(cd "$T/r/usr/lib/systemd/system"; ls) >/dev/null 2>&1; }
left() { find "$T/r/etc/systemd/system" -type l -printf '%f\n' | sort | tr '\n' ' '; }
go() { ROOT="$T/r" sh ./quiet-services >/dev/null; }
new; go; is "only what is needed stays" "$(left)" "NetworkManager.service bluetooth.service "
systemctl --root="$T/r" enable systemd-homed.service >/dev/null 2>&1; go; is "switched on again by somebody: stays" "$(left)" "NetworkManager.service bluetooth.service systemd-homed.service "
new; touch "$T/r/etc/systemd/network/10-mine.network"; go; is "own rules for the network: it stays" "$(left | grep -o 'systemd-networkd[^ ]*' | tr '\n' ' ')" "systemd-networkd-wait-online.service systemd-networkd.service systemd-networkd.socket "
new; systemctl --root="$T/r" disable NetworkManager.service >/dev/null 2>&1; go; is "no NetworkManager: the other one stays" "$(left | grep -c networkd)" 1
new; touch "$T/r/home/kian.homedir" "$T/r/var/lib/machines/one"; go; is "own homes and containers stay" "$(left)" "NetworkManager.service bluetooth.service systemd-homed.service systemd-mountfsd.socket systemd-nsresourced.socket "
exit $bad
