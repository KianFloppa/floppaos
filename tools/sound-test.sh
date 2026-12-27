#!/bin/bash
# The core of the sound panel in a fresh Arch system with a real PipeWire. The panel in the real taskbar: desk-test.yml. In a container, as root: tools/sound-test.sh. SPDX-License-Identifier: GPL-3.0-or-later
cd "$(dirname "$0")/.."; bad=0
pacman -Syu --noconfirm --needed base-devel git rust cmake qt6-declarative libpulse pipewire wireplumber pipewire-pulse python >/tmp/p 2>&1 || { tail -5 /tmp/p; exit 1; }
pacman -Q pipewire wireplumber
useradd -m b; cp -r . /home/b/r; chown -R b /home/b; git config --global --add safe.directory '*'
runuser -u b -- bash -c 'cd /home/b/r/packages/floppaos-sound && makepkg --nodeps --noconfirm' >/tmp/m 2>&1 || { tail -40 /tmp/m; exit 1; }
pacman -Udd --noconfirm /home/b/r/packages/floppaos-sound/*.pkg.tar.zst 2>&1 | tail -3
runuser -u b -- timeout -k 3 100 bash /home/b/r/packages/floppaos-sound/test.sh /usr/lib/floppaos/sound here >/tmp/t 2>&1 </dev/null; grep -E '^(ok|FAIL|asleep)' /tmp/t; grep -q '^FAIL' /tmp/t && { bad=1; grep -v dbus-daemon /tmp/t | tail -20; }
pkill -u b; sleep 1
exit $bad
