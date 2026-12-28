#!/bin/bash
# The Taskbar page's program (packages/floppaos-setup/taskbar_look.rs) in the live desktop of a FloppaOS image with two monitors
# (app-test.sh, SECOND=1): centered, on every monitor, and all of it back again. Pictures of both monitors. SPDX-License-Identifier: GPL-3.0-or-later
exec > >(sudo tee /mnt/result.txt) 2>&1
pkill calamares; cd /tmp; sudo chmod 777 /mnt; L=/mnt/taskbar-look; n=0
sudo rm -rf /usr/share/plasma/plasmoids/org.floppaos.spacer; sudo cp -r /mnt/spacer /usr/share/plasma/plasmoids/org.floppaos.spacer; sudo chmod -R a+rX /usr/share/plasma/plasmoids/org.floppaos.spacer
sudo pacman -Udd --noconfirm --overwrite '*' /mnt/*.pkg.tar.zst 2>&1 | tail -2
. /etc/xdg/plasma-workspace/env/floppaos-taskbar.sh; systemctl --user set-environment "QT_PLUGIN_PATH=${QT_PLUGIN_PATH:-}"
again() { systemctl --user restart plasma-plasmashell.service; sleep 12; }
ask() { gdbus call --session --dest org.kde.plasmashell --object-path /PlasmaShell --method org.kde.PlasmaShell.evaluateScript "$1"; }
bars() { ask 'panels().forEach(p => print("  " + p.screen + ": " + p.widgets().slice().sort((a, b) => a.index - b.index).map(w => w.type.split(".").pop() + "/" + w.index).join(" ") + "\\n"))' | sed 's/\\n/\n/g'; }
is() { local f; f=$($L --facts); if [ "$f" = "{$2}" ]; then echo "ok $1"; else echo "FAIL $1: $f"; bars; fi; }
pic() { n=$((n+1)); sleep 8; echo "picture $n: $1"; }
again; kscreen-doctor -o 2>/dev/null | grep -aE 'Output|Geometry'; bars
is "as it comes" '"center":false,"every":false,"screens":2,"kill":false'
kcalc & kwrite & sleep 7; pic "as it comes"
$L --center on; is "centered" '"center":true,"every":false,"screens":2,"kill":false'; pic "centered"
$L --center on; [ "$(ask 'print(panels()[0].widgets("org.floppaos.spacer").length)' | tr -dc 0-9)" = 2 ] && echo "ok twice is the same" || bars
$L --every on; is "every monitor" '"center":true,"every":true,"screens":2,"kill":false'; bars; pic "centered, every monitor"
$L --kill on; is "Kill on" '"center":true,"every":true,"screens":2,"kill":true'
again; is "all still there after a restart" '"center":true,"every":true,"screens":2,"kill":true'; bars; pic "after a restart"
$L --center off; is "left again" '"center":false,"every":true,"screens":2,"kill":true'; pic "left, every monitor"
ask 'panels().filter(p => !p.widgets("org.kde.plasma.systemtray").length).forEach(p => p.remove())' >/dev/null; $L --login; is "a new monitor gets its taskbar at the login" '"center":false,"every":true,"screens":2,"kill":true'
$L --every off; $L --kill off; is "all as before" '"center":false,"every":false,"screens":2,"kill":false'; bars
$L --login; is "the login adds nothing when it is off" '"center":false,"every":false,"screens":2,"kill":false'; pic "all as before"
# the Mouse page's program with the real desktop
M=/mnt/mouse; $M --facts; id=$($M --facts | python3 -c 'import json,sys; print(json.load(sys.stdin)["mice"][0]["id"])')
has() { $M --facts | python3 -c 'import json,sys; m=json.load(sys.stdin); m.update(m["mice"][0]); sys.exit(str(m[sys.argv[1]]) != sys.argv[2])' "$2" "$3" && echo "ok mouse: $1" || { echo "FAIL mouse: $1"; $M --facts; }; }
$M --set "$id" pointerAcceleration -0.35; has "slower pointer" pointerAcceleration -0.35
$M --set "$id" scrollFactor 3; has "faster wheel" scrollFactor 3.0
$M --set "$id" naturalScroll true; has "direction" naturalScroll True
$M --middle paste; has "pastes" middle paste; [ "$(kreadconfig6 --file kwinrc --group Wayland --key EnablePrimarySelection)" = true ] && echo "ok mouse: KDE pastes" || echo "FAIL mouse: KDE pastes"
$M --middle scroll; has "scrolls" middle scroll; [ "$(kreadconfig6 --file kwinrc --group Wayland --key EnablePrimarySelection)" = false ] && echo "ok mouse: KDE does not paste" || echo "FAIL mouse: KDE does not paste"
pgrep -x plasmashell >/dev/null && echo "ok the desktop still runs" || echo "FAIL no desktop"
journalctl --user -b --no-pager -o cat | grep -iE 'org.floppaos.spacer|binding loop.*spacer|recursive rearrange' | sort | uniq -c | tail -8
echo "== done"; sync
