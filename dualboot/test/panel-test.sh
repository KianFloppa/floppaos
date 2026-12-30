#!/bin/bash
# The taskbar in a real Plasma, without a virtual PC: KWin draws into memory (panel-test.yml, in an Arch container). Says where every part
# of the taskbar is and takes pictures. As a user, from the repo. SPDX-License-Identifier: GPL-3.0-or-later
set -uo pipefail
export XDG_RUNTIME_DIR=/tmp/run HOME=/tmp/home XDG_CURRENT_DESKTOP=KDE XDG_SESSION_TYPE=wayland QT_LOGGING_RULES="qml.*=true;js.*=true" QT_FORCE_STDERR_LOGGING=1 QT_LOGGING_TO_CONSOLE=1 LIBGL_ALWAYS_SOFTWARE=1; mkdir -p "$XDG_RUNTIME_DIR" "$HOME" /tmp/out; chmod 700 "$XDG_RUNTIME_DIR"
cat > /tmp/in.sh <<'I'
plasmashell > /tmp/out/shell.log 2>&1 & sleep 14
ask() { gdbus call --session --timeout 20 --dest org.kde.plasmashell --object-path /PlasmaShell --method org.kde.PlasmaShell.evaluateScript "$1"; }
ask 'panels().forEach(p => p.remove()); const p = new Panel; p.location = "bottom"; p.height = 54; p.lengthMode = "fill"; p.floating = false; for (const w of ["org.kde.plasma.kickoff", "org.kde.plasma.icontasks", "org.floppaos.spacer", "org.kde.plasma.systemtray", "org.kde.plasma.digitalclock"]) p.addWidget(w)'
sleep 6
# a taskbar that was there before the login, as on a real PC
again() { kquitapp6 plasmashell; sleep 3; plasmashell >> /tmp/out/shell.log 2>&1 & sleep 13; }
again; echo "== LEFT" >> /tmp/out/shell.log; sleep 4; /tmp/taskbar-look --facts; echo "== CENTER" >> /tmp/out/shell.log; /tmp/taskbar-look --center on; sleep 6; echo "== AFTER A START" >> /tmp/out/shell.log; again; sleep 3; /tmp/taskbar-look --facts
ask 'print(knownWidgetTypes.filter(t => t.includes("spacer")).join(" ") + " | " + panels()[0].widgets().map(w => w.type + " " + JSON.stringify(w.geometry)).join(" | "))'
python3 /repo-test/taskbar-sets.py || echo "FAIL settings"
grep -c . /tmp/out/shell.log; timeout 15 spectacle -b -n -f -o /tmp/out/center.png; sleep 2
I
dbus-run-session -- timeout 400 kwin_wayland --virtual --width 1920 --height 1080 --no-lockscreen --exit-with-session "bash /tmp/in.sh" 2>&1 | grep -v "^$" | tail -90
echo "== shell"; grep -aE 'SPACER|^== |TypeError' /tmp/out/shell.log | uniq -c | cut -c1-560 | tail -30; grep -av SPACER /tmp/out/shell.log | sort | uniq -c | tail -40; ls -la /tmp/out
