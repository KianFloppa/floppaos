#!/bin/bash
# System Settings in a real Plasma: which pages are there, what our icon pack, pointer and sounds are called, and the colors of the icons on a taskbar
# that is running. As root in the lab's container (boot.sh). SPDX-License-Identifier: GPL-3.0-or-later
here=/repo/tools/desktoplab; in="$here/in.sh"; bad=0; rm -f /dev/udmabuf; own=/usr/lib/floppaos/settings/systemsettings
check() { if eval "$2"; then echo "ok    $1"; else echo "FAIL  $1"; bad=$((bad + 1)); fi; }
picture() { "$in" timeout 25 spectacle -b -n -f -o "/tmp/$1.png" >/dev/null 2>&1; sleep 1; cp "/tmp/$1.png" /out/ || echo "no picture $1"; }
ask() { "$in" busctl --user --timeout=20 --json=short call org.kde.plasmashell /PlasmaShell org.kde.PlasmaShell evaluateScript s "$1"; }
color() { "$in" /usr/lib/floppaos/icon-color --set "$@"; sleep 3; }
# how many dots of the picture $1 have about the color $2, in the taskbar or in $3
dots() { magick "/tmp/$1.png" -crop "${3:-1920x54+0+1026}" +repage -fuzz 4% -fill black +opaque "#$2" -fill white -opaque "#$2" -format '%[fx:int(mean*w*h)]' info:; }
pacman -Sy --noconfirm --needed ocean-sound-theme >/dev/null 2>&1; git config --system --add safe.directory '*'
cp -r /repo/packages /repo/look /repo/tools /repo/pc-check /repo/CREDITS.md /home/b/; chown -R b /home/b
for p in tasks startmenu desktop-switch tray setup theme-parts settings; do ( cd /home/b/packages/floppaos-$p && runuser -u b -- env HOME=/home/b makepkg -f --nodeps --noconfirm >/tmp/a 2>&1 ) || { grep -aE "error|Error" /tmp/a | head -20; tail -30 /tmp/a; exit 1; }; pacman -Udd --noconfirm --overwrite '*' $(ls /home/b/packages/floppaos-$p/*.pkg.tar.zst | grep -v debug) >/dev/null || exit 1; done
sh /repo/packages/floppaos-look/left-out
echo "--- names"; grep -hE '^(Name|Comment)=' /usr/share/icons/{Fluent-dark,WinSur-dark-cursors}/index.theme /usr/share/sounds/ocean/index.theme; grep -h '"Name"' /usr/share/plasma/desktoptheme/Utterly-Round/metadata.json; grep -h '^Name=' /usr/share/aurorae/themes/Willow*/metadata.desktop
check "the packs have our name" '[ "$(grep -hE "^Name=" /usr/share/icons/{Fluent-dark,WinSur-dark-cursors}/index.theme /usr/share/sounds/ocean/index.theme | sort -u)" = "Name=Floppa" ] && ! grep -hE "^(Name|Comment).*(KDE|Plasma|Ocean|Fluent|WinSur)" /usr/share/icons/{Fluent-dark,WinSur-dark-cursors}/index.theme /usr/share/sounds/ocean/index.theme'
"$in" systemctl --user set-environment KWIN_WAYLAND_NO_PERMISSION_CHECKS=1
runuser -u b -- "$here/session.sh" || exit 1; sleep 14
"$in" $own --list > /tmp/list 2>/dev/null; echo "--- pages with a foreign name"; grep -iE 'kde|plasma|krunner|kwin|baloo|ocean|fluent' /tmp/list
check "KDE's search is gone" '! grep -qE "kcm_(plasmasearch|krunnersettings|baloofile|desktoptheme|icons) " /tmp/list'; check "Icon colors is there" 'grep -q kcm_floppaos_icons /tmp/list'
"$in" $own --author > /tmp/who 2>/dev/null; "$in" $own --license 2>/dev/null | head -4; cat /tmp/who; check "the About window lists no strangers" '! grep -qE "Cooksley|Soeken|Stephenson|Marco" /tmp/who'; check "their names are in the package" 'grep -q "Ben Cooksley" /usr/share/licenses/floppaos-settings/AUTHORS'; head -20 /usr/share/licenses/floppaos-settings/AUTHORS
# a taskbar with our icons and a folder; they change while it runs
mkdir -p /home/b/.local/share/applications
cp /home/b/packages/floppaos-task-manager/floppa-task-manager.svg /usr/share/icons/hicolor/scalable/apps/
# apps with a logo and a tile of their own
logos=/usr/share/icons/hicolor/256x256/apps; mkdir -p $logos; cp /home/b/packages/floppaos-finals-data/floppaos-finals-data-2.png $logos/; for a in cut beats streamchat launcher; do cp /home/b/packages/floppaos-$a/floppaos-$a.png $logos/floppa-$a.png; done
for i in floppaos-fans floppaos-gamemode floppa-task-manager floppaos-settings floppaos-finals-data-2 floppa-cut floppa-launcher folder; do printf '[Desktop Entry]\nType=Application\nName=%s\nIcon=%s\nExec=true\n' $i $i > /home/b/.local/share/applications/lab-$i.desktop; done; chown -R b /home/b/.local
"$in" kwriteconfig6 --file kdeglobals --group Icons --key Theme Fluent-dark; "$in" kwriteconfig6 --file kcminputrc --group Mouse --key cursorTheme WinSur-dark-cursors; "$in" kwriteconfig6 --file kdeglobals --group Sounds --key Theme ocean; "$in" systemctl --user restart plasma-plasmashell; sleep 10
ask 'panels().forEach(p => p.remove()); const p = new Panel; p.location = "bottom"; p.height = 54; p.lengthMode = "fill"; p.floating = false; const t = p.addWidget("org.floppaos.tasks"); t.currentConfigGroup = ["General"]; t.writeConfig("launchers", ["floppaos-fans", "floppaos-gamemode", "floppa-task-manager", "floppaos-settings", "floppaos-finals-data-2", "floppa-cut", "floppa-launcher", "folder"].map(a => "applications:lab-" + a + ".desktop")); t.reloadConfig(); const y = p.addWidget("org.floppaos.tray"); y.currentConfigGroup = ["General"]; y.writeConfig("showAllItems", true); y.reloadConfig()' >/dev/null; sleep 6
# our apps in the tray, which send a picture of their own (in pink here)
"$in" python3 $here/tray-apps.py >/tmp/tray.log 2>&1 & sleep 5; tray=420x54+1500+1026
# what the next sign-in does
"$in" systemctl --user daemon-reload; "$in" systemctl --user start floppaos-icons.path; "$in" /usr/lib/floppaos/icon-color --apply; sleep 3
"$in" $own kcm_floppaos_icons >/tmp/settings.log 2>&1 & sleep 9; picture colors-usual
before=$(dots colors-usual e06c4c); echo "orange: $before"; check "orange icons are there" '[ "$before" -gt 400 ]'
# a click on "Green" on the page; the window stands in the middle
preview=640x130+780+290; "$in" python3 $here/hand.py "move 989 536" "sleep 0.3" "click" "sleep 3"; picture colors-green; echo "green: $(dots colors-green 3fd98b) and $(dots colors-green 3fd98b $preview), orange: $(dots colors-green e06c4c)"; check "green at once in the taskbar" '[ "$(dots colors-green 3fd98b)" -gt $((before * 7 / 10)) ] && [ "$(dots colors-green e06c4c)" -lt 200 ]'; check "and on the page" '[ "$(dots colors-green 3fd98b $preview)" -gt 300 ]'
check "the tray shows our icon, not the picture of the app" '[ "$(dots colors-usual ff00ff)" = 0 ] && [ "$(dots colors-usual ff4757 $tray)" -gt 15 ]'
color tile 000000; picture colors-black; echo "black: $(dots colors-black 000000)"; check "full black behind all of them, also in the taskbar" '[ "$(dots colors-black 24262b 650x54+0+1026)" -lt 300 ] && [ "$(dots colors-black ffc828)" -lt 100 ]'
color tile FFFFFF; picture colors-white; color apps off; color tile 000000; picture colors-own; check "logos in their own colors" '[ "$(dots colors-own ffc828)" -gt 60 ]'; color apps on
color folders on; color tile off; picture colors-folders
"$in" kwriteconfig6 --file kdeglobals --group General --key AccentColor 255,60,200; color auto on; picture colors-system; check "the tray takes the color too" '[ "$(dots colors-system ff3cc8 $tray)" -gt 60 ]'; check "as the system" '[ "$(dots colors-system ff3cc8)" -gt 400 ]'
"$in" kwriteconfig6 --file kdeglobals --group General --key AccentColor 90,200,20; sleep 5; picture colors-follow; check "they follow the system's color" '[ "$(dots colors-follow 5ac814)" -gt 400 ]'
color auto off; color color E06C4C; color tile on; color folders off; picture colors-back; check "and back" '[ "$(dots colors-back e06c4c)" -gt $((before * 9 / 10)) ]'; check "only the logos have copies" '[ "$(find /home/b/.local/share/icons -type f | wc -l)" = 5 ]'
# an app that is installed while everything runs
cp /home/b/packages/floppaos-chat/floppaos-chat.png $logos/; sleep 6; check "a new app gets the look by itself" '[ -s /home/b/.local/share/icons/hicolor/256x256/apps/floppaos-chat.png ]'
pkill -f "$own"; sleep 1
for m in kcm_icons kcm_cursortheme kcm_soundtheme kcm_colors; do "$in" kcmshell6 $m >/dev/null 2>&1 & sleep 7; picture "page-$m"; pkill kcmshell6; sleep 1; done
for m in kcm_lookandfeel kcm_notifications; do "$in" $own $m >/dev/null 2>&1 & sleep 8; picture "settings-$m"; pkill -f "$own"; sleep 1; done
grep -aE 'floppaos.*(TypeError|ReferenceError|Error:)' /tmp/settings.log | sort | uniq -c | head; chmod -R a+rX /out; cat /tmp/tray.log; echo "$bad failed"; exit $bad
