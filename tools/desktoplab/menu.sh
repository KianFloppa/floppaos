#!/bin/bash
# The menu of the taskbar in a real Plasma: a right click on its empty part, on the clock and on the start button, and what "Taskbar settings" opens.
# None of KDE's two windows (panel configuration, widgets) may be offered. As root in the lab's container (boot.sh). SPDX-License-Identifier: GPL-3.0-or-later
here=/repo/tools/desktoplab; in="$here/in.sh"; bad=0; rm -f /dev/udmabuf
check() { if eval "$2"; then echo "ok    $1"; else echo "FAIL  $1"; bad=$((bad + 1)); fi; }
picture() { "$in" timeout 25 spectacle -b -n -f -o "/tmp/$1.png" >/dev/null 2>&1; sleep 1; cp "/tmp/$1.png" /out/ || echo "no picture $1"; }
hand() { "$in" python3 $here/hand.py "$@"; }
ask() { "$in" busctl --user --timeout=20 --json=short call org.kde.plasmashell /PlasmaShell org.kde.PlasmaShell evaluateScript s "$1"; }
cp -r /repo/packages /repo/look /home/b/; chown -R b /home/b/packages
for p in desktop-switch tasks startmenu; do ( cd /home/b/packages/floppaos-$p && runuser -u b -- env HOME=/home/b makepkg -f --nodeps --noconfirm >/tmp/a 2>&1 ) || { grep -aE "error|Error" /tmp/a | head -20; tail -20 /tmp/a; exit 1; }; pacman -Udd --noconfirm /home/b/packages/floppaos-$p/*.pkg.tar.zst >/dev/null; done
mkdir -p /usr/share/plasma/plasmoids/org.floppaos.spacer; cp -r /repo/look/spacer/* /usr/share/plasma/plasmoids/org.floppaos.spacer/
printf '#!/bin/sh\necho "$@" >> /tmp/asked\n' > /tmp/s; install -m755 /tmp/s /usr/bin/systemsettings
"$in" systemctl --user set-environment KWIN_WAYLAND_NO_PERMISSION_CHECKS=1
# Spectacle only takes the pictures here. FloppaOS does not have it, and it wants Win+R for itself
sed -i '/^X-KDE-Shortcuts=/d' /usr/share/applications/org.kde.spectacle.desktop
runuser -u b -- "$here/session.sh" || exit 1; sleep 14
ask 'panels().forEach(p => p.remove()); const p = new Panel; p.location = "bottom"; p.height = 54; p.lengthMode = "fill"; p.floating = false; for (const w of ["org.floppaos.startmenu", "org.floppaos.tasks", "org.floppaos.spacer", "org.kde.plasma.digitalclock"]) p.addWidget(w)' >/dev/null
sleep 6; "$in" systemctl --user restart plasma-plasmashell; sleep 10
# Win+R and Alt+Space: KDE's search bar has them, as on a PC from before; the step of first-login gives them to the start menu
"$in" kwriteconfig6 --file kglobalshortcutsrc --group services --group org.kde.krunner.desktop --key _launch $'Alt+Space\tAlt+F2\tSearch\tMeta+R'
sed -n '/^keys_done=/,/^fi/p' /repo/packages/floppaos-setup/first-login > /tmp/keys.sh; chmod 644 /tmp/keys.sh; "$in" bash /tmp/keys.sh

journal() { "$in" journalctl --user -o short-monotonic --no-pager --since "-8s" | grep -aiE "krunner|search|gdbus|kglobalaccel|PlasmaShell" | tail -8; }
n=0; for keys in 125:19:Win+R 125:19:Win+R 56:57:Alt+Space 125:19:Win+R 125:18:Win+E; do
  n=$((n+1)); IFS=: read -r a b name <<<"$keys"
  ( "$in" timeout 7 busctl --user monitor org.kde.plasmashell org.kde.krunner 2>/dev/null | grep -aE "Member=(activateLauncherMenu|ActivateAction|display|query)" | head -5 > /tmp/bus-$n ) &
  hand "hold $a" "key $b" "let $a"; sleep 1; picture "k$n-$name-1"; sleep 3; picture "k$n-$name-4"; echo "== $n $name krunner: $(pgrep -ax krunner)"; cat /tmp/bus-$n; journal
  hand "key 1" "sleep 0.5" "key 1" "sleep 1.5"
done
"$in" grep -A2 -E "krunner|floppaos-search" /home/b/.config/kglobalshortcutsrc; ls -la /usr/share/applications/floppaos-search.desktop
check "KDE's search bar was not started for it" '! pgrep -x krunner'
check "its program runs once" '[ "$(pgrep -xc startmenu)" = 1 ]'
"$in" journalctl --user -u plasma-plasmashell -o cat --no-pager | grep -aE 'org.floppaos.*(TypeError|ReferenceError|Error:)' | sort | uniq -c | head; chmod -R a+rX /out; echo "$bad failed"; exit $bad
