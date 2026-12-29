#!/bin/bash
# The emoji picker in a real KWin (emoji-test.yml). As a user, from the repo. SPDX-License-Identifier: GPL-3.0-or-later
set -uo pipefail
export XDG_RUNTIME_DIR=/tmp/run HOME=/tmp/home XDG_CURRENT_DESKTOP=KDE XDG_SESSION_TYPE=wayland QT_QPA_PLATFORM=wayland LIBGL_ALWAYS_SOFTWARE=1 LANG=C.UTF-8; mkdir -p "$XDG_RUNTIME_DIR" "$HOME/.config" /tmp/out; chmod 700 "$XDG_RUNTIME_DIR"
cat > /tmp/in.sh <<'I'
kbuildsycoca6 >/dev/null 2>&1; e=/usr/lib/floppaos/emoji
# 1. a terminal: what is pasted goes into a file
konsole -e sh -c 'read -r line; printf %s "$line" > /tmp/out/konsole.txt' >/dev/null 2>&1 & sleep 6
$e --insert "🔥" > /tmp/out/a.log 2>&1 & sleep 2
wl-paste -n > /tmp/out/clip.txt; wl-paste -p -n > /tmp/out/clip2.txt
$e --insert "x
" > /tmp/out/a2.log 2>&1 & sleep 3; pkill konsole; sleep 1
# 2. a text field of Qt
: > /tmp/out/note.txt; kwrite /tmp/out/note.txt >/dev/null 2>&1 & sleep 6
$e --insert "👋🏿" > /tmp/out/b.log 2>&1 & sleep 3; spectacle -b -n -f -o /tmp/out/kwrite.png; sleep 3
# 3. the window
mkdir -p ~/.local/state/floppaos; printf '0\n😂\n🔥\n❤️\n💀\n👍\n' > ~/.local/state/floppaos/emoji
$e > /tmp/out/c.log 2>&1 & p=$!; sleep 4; spectacle -b -n -f -o /tmp/out/used.png; sleep 3; grep -E "VmRSS|RssAnon" /proc/$p/status; kill $p; sleep 1
rm ~/.local/state/floppaos/emoji; $e > /tmp/out/d.log 2>&1 & p=$!; sleep 4; spectacle -b -n -f -o /tmp/out/smileys.png; sleep 3; kill $p
# 4. next to KDE's own: how long until the window is there, and the memory
cat > /tmp/seen.js <<'J'
workspace.windowAdded.connect(w => print("SEEN " + w.resourceClass + " " + Date.now()));
J
n=$(gdbus call --session --dest org.kde.KWin --object-path /Scripting --method org.kde.kwin.Scripting.loadScript /tmp/seen.js | tr -dc 0-9); gdbus call --session --dest org.kde.KWin --object-path /Scripting --method org.kde.kwin.Scripting.start >/dev/null
for i in 1 2 3; do for w in $e "$(command -v plasma-emojier || ls /usr/lib/plasma-emojier /usr/bin/*emojier* 2>/dev/null | head -1)"; do
  echo "RUN $(basename "$w") $(date +%s%3N)"; $w >/dev/null 2>&1 & p=$!; sleep 5; awk '/^Pss:/{p=$2} /^Private_(Clean|Dirty):/{o+=$2} END{print "MEM pss " p " own " o " KB"}' /proc/$p/smaps_rollup; kill $p; sleep 1
done; done
I
dbus-run-session -- timeout 170 kwin_wayland --virtual --width 1000 --height 700 --no-lockscreen --exit-with-session "bash /tmp/in.sh" 2>&1 | grep -v "^$" | tail -60
for f in a a2 b c d; do [ ! -s /tmp/out/$f.log ] || { echo "== $f"; head -5 /tmp/out/$f.log; }; done
bad=0; is() { if [ "$(cat "/tmp/out/$1" 2>/dev/null)" = "$2" ]; then echo "ok $3"; else echo "FAIL $3: [$(cat "/tmp/out/$1" 2>/dev/null)]"; bad=1; fi; }
is clip.txt "🔥" "in the clipboard"; is clip2.txt "🔥" "in the second clipboard"; is konsole.txt "🔥x" "typed into the terminal"
exit $bad
