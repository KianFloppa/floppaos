#!/bin/bash
# What the frame of the taskbar costs: Plasma's (plasmashell), the least that a program with Qt and QML needs, and the trial without Qt (packages/floppaos-shell).
# As root in the lab's container (boot.sh). Pictures and numbers in /out. SPDX-License-Identifier: GPL-3.0-or-later
here=/repo/tools/desktoplab; in="$here/in.sh"; rm -f /dev/udmabuf; bad=0
tree() { echo "$1"; pgrep -P "$1"; }
cpu() { local s=0 q; for q in $(tree "$1"); do s=$((s + $(awk '{print $14+$15}' /proc/$q/stat 2>/dev/null || echo 0))); done; echo $((s * 10)); }
cost() { # NAME PID
  local p=$2 start pss=0 own=0 t w q; start=$(cpu "$p")
  for q in $(tree "$p"); do pss=$((pss + $(awk '/^Pss:/{print $2}' /proc/$q/smaps_rollup))); own=$((own + $(awk '/^Private_(Clean|Dirty):/{s+=$2} END{print s}' /proc/$q/smaps_rollup))); done
  t=$(cpu "$p"); w=$(awk '/ctxt/{s+=$2} END{print s}' /proc/$p/task/*/status); sleep 30
  echo "$1: memory $((pss / 1024)) MB ($((own / 1024)) MB its own alone), start $start ms of processor, 30 s of nothing $(($(cpu "$p") - t)) ms and $(($(awk '/ctxt/{s+=$2} END{print s}' /proc/$p/task/*/status) - w)) wake-ups" | tee -a /out/shell.txt
}
picture() { "$in" timeout 25 spectacle -b -n -f -o "/tmp/$1.png" >/dev/null 2>&1; sleep 1; cp "/tmp/$1.png" /out/ || echo "no picture $1"; }
cp -r /repo/packages /home/b/p; chown -R b /home/b/p
for p in shell tasks tray network sound bluetooth power drives player clipboard; do runuser -u b -- env HOME=/home/b CARGO_TARGET_DIR=/home/b/t cargo build -q --release --locked --manifest-path /home/b/p/floppaos-$p/core/Cargo.toml || exit 1; install -Dm755 /home/b/t/release/$p /usr/lib/floppaos/$p; done
install -Dm644 /repo/packages/floppaos-shell/org.floppaos.shell.desktop /repo/packages/floppaos-tasks/core/org.floppaos.tasks.desktop -t /usr/share/applications; "$in" kbuildsycoca6 >/dev/null 2>&1
# the lab's hand may move the mouse
"$in" systemctl --user set-environment KWIN_WAYLAND_NO_PERMISSION_CHECKS=1
runuser -u b -- "$here/session.sh" || exit 1; sleep 20
"$in" konsole >/dev/null 2>&1 & sleep 6
for n in 1 2 3; do "$in" systemctl --user restart plasma-plasmashell; sleep 20; cost "plasmashell $n" "$("$in" systemctl --user show plasma-plasmashell -P MainPID)"; done; picture frame-plasma
"$in" systemctl --user stop plasma-plasmashell; sleep 2
echo 'import QtQuick; Window { visible: true; width: 1920; height: 54; color: "black"; Text { color: "white"; text: "12:00" } }' > /tmp/a.qml
for n in 1 2 3; do "$in" /usr/lib/qt6/bin/qml /tmp/a.qml >/dev/null 2>&1 & sleep 12; p=$(pgrep -f 'bin/qml /tmp/a.qml' | tail -1); cost "one line of text in QML $n" "$p"; kill "$p"; sleep 1; done
pins=applications:org.kde.kwrite.desktop,applications:org.kde.konsole.desktop,applications:systemsettings.desktop
for n in 1 2 3; do FLOPPAOS_PINS=$pins "$in" /usr/lib/floppaos/shell >/tmp/shell.log 2>&1 & sleep 8; p=$(pgrep -x shell | tail -1); [ -n "$p" ] || { echo "FAIL it does not run"; cat /tmp/shell.log; bad=1; break; }; cost "ours in Rust $n" "$p"; [ $n != 3 ] && kill "$p"; sleep 1; done
picture frame-ours
"$in" python3 $here/hand.py "move 97 1055" "sleep 2" >/dev/null 2>&1 & sleep 1.6; picture frame-preview; wait %% 2>/dev/null
"$in" python3 $here/hand.py "move 167 1055" "sleep 0.2" "right" "sleep 4" >/dev/null 2>&1 & sleep 1.6; picture frame-menu; cost "ours after preview and menu" "$(pgrep -x shell | tail -1)"; cat /tmp/shell.log; chmod -R a+rX /out; exit $bad
