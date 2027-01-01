#!/bin/bash
# Moving apps on the taskbar in a real Plasma: two monitors with a taskbar each, 125 %, the apps in the middle. After menu.sh, which builds and installs the
# parts. As root in the lab's container. SPDX-License-Identifier: GPL-3.0-or-later
here=/repo/tools/desktoplab; in="$here/in.sh"; bad=0
check() { if eval "$2"; then echo "ok    $1"; else echo "FAIL  $1"; bad=$((bad + 1)); fi; }
picture() { "$in" timeout 25 spectacle -b -n -f -o "/tmp/$1.png" >/dev/null 2>&1; sleep 1; cp "/tmp/$1.png" /out/ || echo "no picture $1"; }
hand() { "$in" python3 $here/hand.py "$@"; }
ask() { "$in" busctl --user --timeout=20 --json=short call org.kde.plasmashell /PlasmaShell org.kde.PlasmaShell evaluateScript s "$1"; }
# the order in the settings of the taskbar on monitor $1, short
order() { ask 'panels().forEach(p => p.widgets().forEach(w => { if (w.type === "org.floppaos.tasks") { w.currentConfigGroup = ["General"]; print("[" + p.screen + ":" + String(w.readConfig("launchers")).replace(/applications:|org\.kde\.|\.desktop/g, "") + "]") } }))' | grep -o "\[$1:[^]]*\]" | sed 's/^\[.://; s/\]$//'; }
is() { local now; now="$(order "$2")"; if [ "$now" = "$3" ]; then echo "ok    $1"; else echo "FAIL  $1: $now, not $3"; bad=$((bad + 1)); fi; }
rm -f /dev/udmabuf; cp -r /repo/packages /home/b/; chown -R b /home/b/packages
for p in tasks; do ( cd /home/b/packages/floppaos-$p && runuser -u b -- env HOME=/home/b makepkg -f --nodeps --noconfirm >/tmp/a 2>&1 ) || { tail -40 /tmp/a; exit 1; }; pacman -Udd --noconfirm /home/b/packages/floppaos-$p/*.pkg.tar.zst >/dev/null; done
"$in" systemctl --user set-environment KWIN_WAYLAND_NO_PERMISSION_CHECKS=1
"$in" systemctl --user stop plasma-plasmashell lab-kwin; pkill -x kwrite; sleep 3; "$in" systemctl --user reset-failed
runuser -u b -- env KWINARGS="--output-count 2 --scale 1.25" "$here/session.sh" || exit 1; sleep 14
# KWin makes the monitors larger for its --scale and then shows them at 100 %: the scale has to be set once more
"$in" timeout 20 kscreen-doctor output.1.scale.1.25 output.2.scale.1.25 2>&1 | tail -3; sleep 6
ask 'panels().forEach(p => p.remove()); for (const n of [0, 1]) { const p = new Panel; p.screen = n; p.location = "bottom"; p.height = 54; p.lengthMode = "fill"; p.floating = false; p.addWidget("org.kde.plasma.panelspacer"); const t = p.addWidget("org.floppaos.tasks"); t.currentConfigGroup = ["General"]; t.writeConfig("launchers", ["org.kde.kwrite", "org.kde.konsole", "org.kde.spectacle", "systemsettings"].map(a => "applications:" + a + ".desktop")); t.writeConfig("fill", false); t.reloadConfig(); p.addWidget("org.kde.plasma.panelspacer") }' >/dev/null
sleep 8; picture move-start
# where things are: asked, not assumed. Four apps of 70 in the middle of a taskbar of 54
read -r w h r <<<"$(ask 'const g = screenGeometry(0); print("<" + g.width + " " + g.height + " " + screenGeometry(1).x + ">")' | grep -o '<[^>]*>' | tr -d '<>')"
[ -n "$r" ] || { echo "no size of the monitors"; exit 1; }; echo "each monitor: $w x $h, the second one begins at $r"
y=$((h - 27)); a=$((w / 2 - 105)); d=$((w / 2 + 105)); all=kwrite,konsole,spectacle,systemsettings
is "the start" 0 $all
hand "move $a $y" "sleep 0.3" "down" "move $((a + 20)) $y" "move $d $y" "sleep 0.05" "up" "sleep 1"; is "fast to the other end" 0 konsole,spectacle,systemsettings,kwrite; is "... the other monitor does not change" 1 $all
hand "move $((r + d)) $y" "sleep 0.3" "down" "move $((r + d - 20)) $y" "move $((r + 400)) $y" "sleep 0.05" "up" "sleep 1"; is "on the other monitor, past the end" 1 systemsettings,kwrite,konsole,spectacle; is "... the first one does not change" 0 konsole,spectacle,systemsettings,kwrite
# konsole starts while spectacle is held
hand "move $((a + 70)) $y" "sleep 0.3" "down" "move $((a + 50)) $y" "sleep 6" "move $((a + 20)) $y" "move $((a - 5)) $((y - 20))" "sleep 0.05" "up" "sleep 1" & sleep 1.5; "$in" systemd-run --user -q konsole; sleep 3; picture move-held; wait %%
is "an app starts while another one is moved" 0 spectacle,konsole,systemsettings,kwrite; check "... and it did start" "pgrep -x konsole"
hand "move $a $y" "sleep 0.3" "down" "move $((a + 20)) $y" "move $((a + 140)) $y" "right" "sleep 0.3" "up" "sleep 1"; is "the right button: back" 0 spectacle,konsole,systemsettings,kwrite
# kwrite, which stands at the end, is carried to the desktop. After that a click still starts it
hand "move $d $y" "sleep 0.3" "down" "move $((d - 20)) $y" "move $((d - 20)) $((h - 200))" "sleep 0.5" "move 500 400" "sleep 0.5" "move 400 300" "sleep 0.5" "up" "sleep 2"; is "carried away: the order stays" 0 spectacle,konsole,systemsettings,kwrite; picture move-carried
hand "key 1" "move $d $y" "sleep 0.3" "click" "sleep 4"; check "... and a click still starts an app" "pgrep -x kwrite"
"$in" systemctl --user restart plasma-plasmashell; sleep 12; picture move-again; is "after a restart" 0 spectacle,konsole,systemsettings,kwrite; is "... on both" 1 systemsettings,kwrite,konsole,spectacle
"$in" journalctl --user -u plasma-plasmashell -o cat --no-pager | grep -aE 'org.floppaos.*(TypeError|ReferenceError|Error:)' | sort | uniq -c | head; chmod -R a+rX /out; echo "$bad failed"; exit $bad
