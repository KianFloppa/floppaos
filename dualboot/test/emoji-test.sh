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
# all of it: Win + ., an arrow, Enter, and it is in the terminal that had the keyboard before
whole() {
  export WAYLAND_DEBUG=client
  desktop whole 60 'konsole -e sh -c "read -r line; printf %s \"\$line\" > /tmp/out/arrived.txt; sleep 30" >/dev/null 2>&1 & sleep 6
/tmp/press 2>/dev/null; sleep 2; echo "PRESSING"; /tmp/press 106 28 2>/dev/null; sleep 2; /tmp/press 28 2>/dev/null; sleep 2' > /tmp/whole.log 2>&1
  unset WAYLAND_DEBUG
  grep -aE "^(ok|FAIL)" /tmp/whole.log; echo "pictures: $(grep -ac 'attach(wl_buffer' /tmp/out/whole.txt), asked for the next: $(grep -ac 'surface.*frame(new id' /tmp/out/whole.txt), answers: $(grep -ac 'callback.*done' /tmp/out/whole.txt)"
  grep -aE 'PRESSING|^\[' /tmp/out/whole.txt | grep -E 'PRESSING|frame\(new id|attach\(|set_title|callback#[0-9]+.done|keyboard.*(key|enter|leave)\(|commit' | cut -c1-110 | tail -90
  grep -aviE '^\[|dbus-daemon|portal' /tmp/out/whole.txt | tail -20
  is arrived.txt "😃" "Win + ., arrow, Enter: in the terminal"
}
# what a click on "Emoji" in the right-click menu of Floppa Browser asks app-limits, then Enter: the page writes its text into the window's title
browser() {
  echo '<!doctype html><title>empty</title><textarea id=t autofocus style=position:fixed;inset:0;width:100%;height:100%></textarea><script>t.oninput=()=>document.title="has "+encodeURIComponent(t.value)</script>' > /tmp/out/page.html
  export WAYLAND_DEBUG=client
  desktop browser 80 '/tmp/press stay 2>/dev/null & floppa-browser --no-sandbox --no-first-run --password-store=basic file:///tmp/out/page.html & sleep 14
/tmp/press 30 2>/dev/null; sleep 1; { printf "\\x10\\0\\0\\0{\"open\":\"emoji\"}"; sleep 2; } | /usr/lib/floppaos/app-limits chrome-extension://x/ | head -c 60; echo; echo "PICKER $(pgrep -ax emoji)"; /tmp/press 28 2>/dev/null; sleep 3; echo "PICKER AFTER $(pgrep -ax emoji)"' > /tmp/browser.log 2>&1
  unset WAYLAND_DEBUG
  grep -aE "^(ok|FAIL)" /tmp/browser.log; grep -aE "PICKER|MENU|set_title|"emoji":|keyboard.*(key|enter|leave)\(" /tmp/out/browser.txt | cut -c1-200; grep -aviE '^ *\[ *[0-9.]+\]|dbus-daemon|portal|\{.*queue' /tmp/out/browser.txt | tail -20 | cut -c1-200
  if grep -aqE 'set_title\("has (a)?%F0' /tmp/out/browser.txt; then echo "ok Emoji, Enter: in the browser"; else echo "FAIL Emoji, Enter: in the browser"; bad=1; fi
}
# does the desktop ask for the next picture? other programs next to ours
frames() {
  for how in "O2 1" "Q 1" "O2 0"; do set -- $how; export KWIN_COMPOSE=$1 LIBGL_ALWAYS_SOFTWARE=$2
  for w in "weston-simple-shm" "weston-simple-egl" "$e" "/tmp/notepad" "env FLOPPA_GRAPHICS_CARD=1 /tmp/notepad"; do n=$(basename "${w##* }")-$1-$2-${#w}
    desktop "$n" 20 "sleep 1; WAYLAND_DEBUG=1 $w >/dev/null 2>/tmp/out/$n.say & sleep 5; kill \$!; sleep .5" > /tmp/o.log 2>&1
    echo "$w, KWIN_COMPOSE=$1, software=$2: asked $(grep -ac 'wl_surface.*frame(new id' /tmp/out/$n.say), pictures $(grep -ac 'attach(wl_buffer' /tmp/out/$n.say), answers $(grep -aE 'wl_callback.*done' /tmp/out/$n.say | wc -l)"
  done; grep -avE 'dbus-daemon|portal|^$' "/tmp/out/$n.txt" | head -12; done
}
[ "${1:-}" != frames ] || { frames; exit 0; }
[ "${1:-}" != browser ] || { export KWIN_WAYLAND_NO_PERMISSION_CHECKS=1; browser; exit $bad; }
[ "${1:-}" != whole ] || { export KWIN_WAYLAND_NO_PERMISSION_CHECKS=1; sudo sh /tmp/left-out; kbuildsycoca6 >/dev/null 2>&1; desktop first 20 "sleep 3; bash /tmp/once.sh"; whole; exit $bad; }
kbuildsycoca6 >/dev/null 2>&1
desktop terminal 60 'konsole -e sh -c "read -r line; printf %s \"\$line\" > /tmp/out/konsole.txt; sleep 30" >/dev/null 2>&1 & sleep 6
$e --insert "🔥" & sleep 2; wl-paste -n > /tmp/out/clip.txt; wl-paste -p -n > /tmp/out/clip2.txt
$e --insert "x
" & sleep 3'
is clip.txt "🔥" "in the clipboard"; is clip2.txt "🔥" "in the second clipboard"; is konsole.txt "🔥x" "typed into the terminal"
desktop many 90 'konsole -e sh -c "cat > /tmp/out/many.txt" >/dev/null 2>&1 & sleep 5; for i in $(seq 40); do $e --insert "🎮" & sleep .4; done; sleep 2; $e --insert "
" & sleep 1; ls -la /tmp/out/many.txt; pgrep -c emoji'
[ "$(grep -ao 🎮 /tmp/out/many.txt | wc -l)" = 40 ] && echo "ok forty in a row" || { echo "FAIL forty in a row: $(grep -ao 🎮 /tmp/out/many.txt | wc -l)"; bad=1; }
desktop beside 100 'for i in 1 2 3; do for w in $e plasma-emojier; do
  s=$(date +%s%N); WAYLAND_DEBUG=1 $w >/dev/null 2>/tmp/say & p=$!
  while ! grep -qa "attach(wl_buffer" /tmp/say; do sleep .002; done; echo "START $(basename "$w") $(( ($(date +%s%N) - s) / 1000000 )) ms"; sleep 5
  a=$(cut -d" " -f14,15 /proc/$p/stat | tr " " +); awk "/^Pss:/{p=\$2} /^Private_(Clean|Dirty):/{o+=\$2} END{print \"MEM $(basename "$w") pss \" p \" own \" o \" KB\"}" /proc/$p/smaps_rollup; sleep 10
  echo "IDLE $(basename "$w") $(( $(cut -d" " -f14,15 /proc/$p/stat | tr " " +) - $a )) hundredths of a second in 10 s"; kill $p; sleep 1
done; done'
# Win + . with a new user, and with one who had KDE's window on it
export KWIN_WAYLAND_NO_PERMISSION_CHECKS=1
key() { desktop "$1" 40 "sleep 4; $3 /tmp/press; sleep 4; pgrep -a emoj | grep -v press > /tmp/out/$1.who; cat /tmp/out/$1.who; pkill emoj; sleep 1"
  if grep -q "$2" "/tmp/out/$1.who"; then echo "ok $1: $2 opens"; else echo "FAIL $1: $(cat "/tmp/out/$1.who")"; bad=1; fi; }
once='bash /tmp/once.sh;'
rm -rf "$HOME/.config" "$HOME/.local"; mkdir -p "$HOME/.config"; sudo mv /usr/share/applications/floppaos-emoji.desktop /tmp/; sudo rm -f /usr/local/share/applications/org.kde.plasma.emojier.desktop; kbuildsycoca6 >/dev/null 2>&1
key before plasma-emojier ""
sudo mv /tmp/floppaos-emoji.desktop /usr/share/applications/; sudo sh /tmp/left-out; cat /usr/local/share/applications/org.kde.plasma.emojier.desktop | head -5; kbuildsycoca6 >/dev/null 2>&1
key changed-now floppaos/emoji "$once"; grep -A3 -i emoj "$HOME/.config/kglobalshortcutsrc"
key changed-later floppaos/emoji ""
rm -rf "$HOME/.config" "$HOME/.local"; mkdir -p "$HOME/.config"; kbuildsycoca6 >/dev/null 2>&1
key new-user floppaos/emoji "$once"; grep -A3 -i emoj "$HOME/.config/kglobalshortcutsrc"
whole
browser
exit $bad
