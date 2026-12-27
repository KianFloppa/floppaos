#!/usr/bin/env bash
# Does the kernel's counter (usage.rs, Frames) see the pictures on a screen? A pretend graphics card (vkms) shows as many as it can,
# "modetest" counts them too. For a GitHub runner: framelab.yml. SPDX-License-Identifier: GPL-3.0-or-later
set -uo pipefail
cd "$(dirname "$0")/../.."
bad=0; ok() { if [ "$1" = 0 ]; then echo "ok    $2"; else echo "FAIL  $2"; bad=1; fi; }
sudo modprobe vkms || { sudo apt-get install -y -qq "linux-modules-extra-$(uname -r)" >/dev/null; sudo modprobe vkms; }
command -v modetest >/dev/null || sudo apt-get install -y -qq libdrm-tests >/dev/null
rustc --edition 2024 -C opt-level=s -o /tmp/usage packages/floppaos-setup/usage.rs || exit 1
# the same rights as the service has
grep '^CapabilityBoundingSet' packages/floppaos-setup/floppaos-usage.service | cut -d= -f2 | tee /tmp/rights
sudo systemd-run -q --unit usagelab -p "CapabilityBoundingSet=$(cat /tmp/rights)" -p NoNewPrivileges=yes -p ProtectSystem=strict -p ReadWritePaths=/run -p MemoryDenyWriteExecute=yes -p RestrictAddressFamilies=AF_UNIX /tmp/usage serve
sleep 1; ls -l /run/floppaos-usage.sock
t=$(sudo /tmp/usage f); echo "nothing moves: $t"; [ "$t" = '{"fps":0}' ]; ok $? "nothing on the screen, no pictures"
read -r conn crtc < <(sudo modetest -M vkms 2>/dev/null | awk '/^Connectors:/{c=1} /^CRTCs:/{r=1;c=0} c&&$1~/^[0-9]+$/&&!a{a=$1} r&&$1~/^[0-9]+$/&&!b{b=$1} END{print a,b}'); echo "connector $conn screen $crtc"
(sleep 9 | sudo modetest -M vkms -s "$conn@$crtc:1024x768" -v > /tmp/mt.txt 2>&1) & sleep 4
sudo /tmp/usage f; sleep 2; t=$(sudo /tmp/usage f); wait; own=$(grep -o 'freq: [0-9.]*' /tmp/mt.txt | tail -1 | cut -d' ' -f2); echo "the kernel's counter: $t, modetest: $own"
python3 -c "import json,sys; f=json.loads(sys.argv[1])['fps']; o=float(sys.argv[2]); assert o>5 and abs(f-o)<=max(2,o*.05)" "$t" "${own:-0}"; ok $? "counts the same as modetest"
sudo /tmp/usage w >/dev/null; sleep 12; sudo /tmp/usage w >/dev/null; p=$(systemctl show -P MainPID usagelab); n=$(sudo ls -l "/proc/$p/fd" | grep -c bpf); [ "$p" != 0 ] && [ "$n" = 0 ]; ok $? "stops counting when nobody plays"
sudo journalctl -u usagelab --no-pager | tail -5; sudo systemctl stop usagelab
exit $bad
