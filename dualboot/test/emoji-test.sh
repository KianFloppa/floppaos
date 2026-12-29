#!/bin/bash
# The emoji picker in a real KWin (emoji-test.yml), every step in a session of its own. As a user, from the repo. SPDX-License-Identifier: GPL-3.0-or-later
set -uo pipefail
export XDG_RUNTIME_DIR=/tmp/run HOME=/tmp/home XDG_CURRENT_DESKTOP=KDE XDG_SESSION_TYPE=wayland QT_QPA_PLATFORM=wayland LIBGL_ALWAYS_SOFTWARE=1 LANG=C.UTF-8 e=/usr/lib/floppaos/emoji; mkdir -p "$XDG_RUNTIME_DIR" "$HOME/.config" /tmp/out; chmod 700 "$XDG_RUNTIME_DIR"
bad=0
desktop() { # name, seconds, script
  printf '%s\n' "$3" > "/tmp/in-$1.sh"; echo "=== $1"
  dbus-run-session -- timeout "$2" kwin_wayland --virtual --width 1000 --height 700 --no-lockscreen --exit-with-session "bash /tmp/in-$1.sh" > "/tmp/out/$1.txt" 2>&1
  grep -avE "^$|dbus-daemon|xdg-desktop-portal" "/tmp/out/$1.txt" | tail -40
  if grep -qa "dumped core" "/tmp/out/$1.txt"; then echo "FAIL $1: KWin crashed"; bad=1; for c in /tmp/core.*kwin*; do [ -e "$c" ] || continue; DEBUGINFOD_URLS=https://debuginfod.archlinux.org timeout 240 gdb -batch -ex "set debuginfod enabled on" -ex bt /usr/bin/kwin_wayland "$c" 2>/dev/null | grep "^#" | head -25 | cut -c1-260; rm -f "$c"; done; else echo "ok $1: KWin is fine"; fi
}
is() { if [ "$(cat "/tmp/out/$1" 2>/dev/null)" = "$2" ]; then echo "ok $3"; else echo "FAIL $3: [$(cat "/tmp/out/$1" 2>/dev/null)]"; bad=1; fi; }
kbuildsycoca6 >/dev/null 2>&1
desktop terminal 60 'konsole -e sh -c "read -r line; printf %s \"\$line\" > /tmp/out/konsole.txt; sleep 30" >/dev/null 2>&1 & sleep 6
$e --insert "🔥" & sleep 2; wl-paste -n > /tmp/out/clip.txt; wl-paste -p -n > /tmp/out/clip2.txt
$e --insert "x
" & sleep 3'
is clip.txt "🔥" "in the clipboard"; is clip2.txt "🔥" "in the second clipboard"; is konsole.txt "🔥x" "typed into the terminal"
# the same text field without us: does it crash there too?
desktop field-alone 40 ': > /tmp/out/n0.txt; kwrite /tmp/out/n0.txt >/dev/null 2>&1 & sleep 8; import=1; spectacle -b -n -f -o /tmp/out/field0.png; sleep 4'
desktop field 60 ': > /tmp/out/n1.txt; kwrite /tmp/out/n1.txt >/dev/null 2>&1 & sleep 8; for t in "👋🏿" "❤️" "🇩🇪"; do $e --insert "$t" & sleep 2; done; spectacle -b -n -f -o /tmp/out/field.png; sleep 4'
mkdir -p ~/.local/state/floppaos; printf '0\n😂\n🔥\n❤️\n💀\n👍\n' > ~/.local/state/floppaos/emoji
desktop used 40 '$e & p=$!; sleep 6; spectacle -b -n -f -o /tmp/out/used.png; sleep 4; kill $p'
rm ~/.local/state/floppaos/emoji
desktop smileys 40 '$e & p=$!; sleep 6; spectacle -b -n -f -o /tmp/out/smileys.png; sleep 4; kill $p'
desktop many 90 'konsole -e sh -c "cat > /tmp/out/many.txt" >/dev/null 2>&1 & sleep 5; for i in $(seq 40); do $e --insert "🎮" & sleep .4; done; sleep 2; $e --insert "
" & sleep 1; ls -la /tmp/out/many.txt; pgrep -c emoji'
[ "$(grep -o 🎮 /tmp/out/many.txt | wc -l)" = 40 ] && echo "ok forty in a row" || { echo "FAIL forty in a row: $(grep -o 🎮 /tmp/out/many.txt | wc -l)"; bad=1; }
desktop beside 80 'echo "workspace.windowAdded.connect(w => print(\"SEEN \" + w.resourceClass + \" \" + Date.now()));" > /tmp/seen.js
n=$(gdbus call --session --dest org.kde.KWin --object-path /Scripting --method org.kde.kwin.Scripting.loadScript /tmp/seen.js); gdbus call --session --dest org.kde.KWin --object-path /Scripting --method org.kde.kwin.Scripting.start >/dev/null; sleep 1
for i in 1 2 3; do for w in $e plasma-emojier; do
  echo "RUN $(basename "$w") $(date +%s%3N)"; $w >/dev/null 2>&1 & p=$!; sleep 6; awk "/^Pss:/{p=\$2} /^Private_(Clean|Dirty):/{o+=\$2} END{print \"MEM pss \" p \" own \" o \" KB\"}" /proc/$p/smaps_rollup; kill $p; sleep 1
done; done'
exit $bad
