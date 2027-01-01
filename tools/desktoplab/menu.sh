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
runuser -u b -- "$here/session.sh" || exit 1; sleep 14
ask 'panels().forEach(p => p.remove()); const p = new Panel; p.location = "bottom"; p.height = 54; p.lengthMode = "fill"; p.floating = false; for (const w of ["org.floppaos.startmenu", "org.floppaos.tasks", "org.floppaos.spacer", "org.kde.plasma.digitalclock"]) p.addWidget(w)' >/dev/null
for round in first again; do
  sleep 8; : > /tmp/asked; chmod 666 /tmp/asked
  hand "move 900 1053" "sleep 0.3" "right" "sleep 5" "key 103" "sleep 0.3" "key 28" "sleep 1" & sleep 3; picture "menu-empty-$round"; wait %%; sleep 2
  check "$round: Taskbar settings opens our page" "grep -qx kcm_floppaos_taskbar /tmp/asked"; cat /tmp/asked
  check "$round: no panel configuration of KDE came" '[ "$(ask "print(panels().length)" | grep -c "\"1\"")" = 1 ]'
  hand "move 1870 1053" "sleep 0.3" "right" "sleep 5" "key 1" "sleep 0.5" & sleep 3; picture "menu-clock-$round"; wait %%
  "$in" systemctl --user restart plasma-plasmashell
done
sleep 8; hand "move 25 1053" "sleep 0.3" "right" "sleep 5" "key 1" & sleep 3; picture menu-start; wait %%
# the start menu: a click, the search, the Windows key, its own menus
hand "move 25 1053" "sleep 0.3" "click" "sleep 4" & sleep 3; picture start-open; wait %%
hand "key 37" "key 17" "key 23" "key 20" "sleep 4" & sleep 3; picture start-search; wait %%   # "kwrit" without its r: k w i t
hand "key 1" "sleep 0.5" "key 1" "sleep 1"; hand "key 125" "sleep 5" & sleep 3; picture start-key; wait %%
hand "move 75 545" "sleep 0.3" "right" "sleep 5" "key 1" "sleep 0.3" "key 1" & sleep 3; picture start-right; wait %%
hand "key 125" "sleep 1" "key 37" "key 17" "key 19" "sleep 1.5" "key 28" "sleep 3"; check "the search starts an app" "pgrep -x kwrite"; picture start-started
# Win+R and Alt+Space: KDE's search bar has them, as on a PC from before; the step of first-login gives them to the start menu
"$in" kwriteconfig6 --file kglobalshortcutsrc --group services --group org.kde.krunner.desktop --key _launch $'Alt+Space\tAlt+F2\tSearch\tMeta+R'
sed -n '/^keys_done=/,/^fi/p' /repo/packages/floppaos-setup/first-login > /tmp/keys.sh; chmod 644 /tmp/keys.sh; "$in" bash /tmp/keys.sh
echo "KDE's search bar before: $(pgrep -ax krunner || echo not running)"; "$in" journalctl --user -o short-monotonic --no-pager | grep -ai krunner | head -5; pkill -x krunner; sleep 2
for keys in 125:19:Win+R 56:57:Alt+Space; do
  IFS=: read -r a b name <<<"$keys"; pkill -x kwrite; sleep 2
  hand "hold $a" "key $b" "let $a" "sleep 4" & sleep 3; picture "start-$name"; wait %%
  hand "key 37" "key 17" "key 19" "sleep 1.5" "key 28" "sleep 3"; check "$name opens the start menu, and its search starts an app" "pgrep -x kwrite"
done
check "KDE's search bar was not started for it" '! pgrep -x krunner'
check "its program runs once" '[ "$(pgrep -xc startmenu)" = 1 ]'
"$in" journalctl --user -u plasma-plasmashell -o cat --no-pager | grep -aE 'org.floppaos.*(TypeError|ReferenceError|Error:)' | sort | uniq -c | head; chmod -R a+rX /out; echo "$bad failed"; exit $bad
