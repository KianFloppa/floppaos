#!/bin/bash
# small/start.sh: a KWin without a screen and the shell in it, on any Linux with kwin_wayland (Ubuntu's 5.27 is enough), to try things in seconds. TRAYAPP=$here/trayapp.py: three
# pretend apps in the tray; KW="--scale 1.5 --output-count 2". Then ". /tmp/lenv; python3 ../hand.py 'move 97 1055' right" and small/see.sh NAME (picture in /tmp).
# Once: apt install kwin-wayland libdbus-1-dev python3-dbus python3-gi breeze-icon-theme foot; setcap -r /usr/bin/kwin_wayland; the cores built with CARGO_TARGET_DIR=/tmp/t-tasks and /tmp/t-tray.
# SPDX-License-Identifier: GPL-3.0-or-later
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../../.." && pwd)
export XDG_RUNTIME_DIR=/tmp/lr HOME=/tmp/lh LANG=C.UTF-8 XDG_CURRENT_DESKTOP=KDE KWIN_WAYLAND_NO_PERMISSION_CHECKS=1 KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1 LIBGL_ALWAYS_SOFTWARE=1 SHELL_NO_SCOPE=1 QT_LOGGING_RULES="*.debug=false" SHELL_DEBUG=1
pkill -x kwin_wayland; pkill -x shell; pkill -x foot; sleep 0.5; rm -rf /tmp/lr /tmp/lh; mkdir -p /tmp/lr /tmp/lh/.config /tmp/lh/.local/share/applications; chmod 700 /tmp/lr
S=$repo/packages/floppaos-shell/core/target/release/shell
printf '[Desktop Entry]\nType=Application\nName=FloppaOS\nNoDisplay=true\nExec=%s\nX-KDE-Wayland-Interfaces=org_kde_plasma_window_management\nX-KDE-DBUS-Restricted-Interfaces=org.kde.KWin.ScreenShot2\n' $S > /tmp/lh/.local/share/applications/org.floppaos.shell.desktop
sed "s#^Exec=.*#Exec=/tmp/t-tasks/release/tasks#" $repo/packages/floppaos-tasks/core/org.floppaos.tasks.desktop > /tmp/lh/.local/share/applications/org.floppaos.tasks.desktop
printf '[Icons]\nTheme=breeze-dark\n' > /tmp/lh/.config/kdeglobals
for a in one:internet-web-browser two:system-file-manager three:preferences-system; do printf '[Desktop Entry]\nType=Application\nName=%s\nIcon=%s\nExec=sh -c "echo started $XDG_ACTIVATION_TOKEN %s >> /tmp/started"\n' ${a%%:*} ${a#*:} ${a%%:*} > /tmp/lh/.local/share/applications/${a%%:*}.desktop; done; rm -f /tmp/started
export DBUS_SESSION_BUS_ADDRESS=$(dbus-daemon --session --fork --print-address)
kwin_wayland --virtual --width 1920 --height 1080 --no-lockscreen --socket way ${KW:-} >/tmp/kwin.log 2>&1 &
for i in $(seq 100); do [ -S /tmp/lr/way ] && break; sleep 0.1; done; export WAYLAND_DISPLAY=way; sleep 1
foot --title "First terminal" >/dev/null 2>&1 & foot --title "Second one with a long title that goes on" >/dev/null 2>&1 & sleep 1
[ -n "$TRAYAPP" ] && /usr/bin/python3.12 $TRAYAPP >/tmp/trayapp.log 2>&1 &
FLOPPAOS_TASKS=/tmp/t-tasks/release/tasks FLOPPAOS_TRAY=/tmp/t-tray/release/tray FLOPPAOS_PINS=${PINS:-applications:org.codeberg.dnkl.foot.desktop,applications:foot.desktop,applications:footclient.desktop,applications:one.desktop,applications:two.desktop,applications:three.desktop,applications:org.x.Gone.desktop} $S >/tmp/shell.log 2>&1 &
(sleep 1; exec python3 $repo/tools/desktoplab/hand.py "move 900 300" "sleep 3000") >/dev/null 2>&1 &
sleep 2; env | grep -E "^(XDG_RUNTIME_DIR|HOME|DBUS_SESSION|WAYLAND_DISPLAY|LANG|KWIN)" | sed 's/^/export /; s/=\(.*\)/="\1"/' > /tmp/lenv
