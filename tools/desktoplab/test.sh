#!/bin/bash
# The change-over from KDE's parts of the desktop to ours, in a real Plasma (inside the container of lab.sh, as root): is everything kept, does KDE's
# part come back when ours is broken, does "back" give exactly what was there. Pictures and numbers in /out. SPDX-License-Identifier: GPL-3.0-or-later
#   test.sh PART ...     the parts that are installed, "tasks tray"; files with their packages in /out/packages
here=/repo/tools/desktoplab; in="$here/in.sh"; cfg=/home/b/.config/plasma-org.kde.plasma.desktop-appletsrc; sw=/usr/lib/floppaos/desktop-switch; bad=0
parts=("$@")
say() { echo "== $*"; }
check() { if eval "$2"; then echo "ok    $1"; else echo "FAIL  $1"; bad=$((bad + 1)); fi; }
ask() { "$in" busctl --user --timeout=20 --json=short call org.kde.plasmashell /PlasmaShell org.kde.PlasmaShell evaluateScript s "$1"; }
shell() { "$in" systemctl --user "$@" plasma-plasmashell; }
pid() { "$in" systemctl --user show plasma-plasmashell -P MainPID; }
again() { "$in" systemctl --user reset-failed plasma-plasmashell 2>/dev/null; shell restart; sleep "${1:-12}"; }
picture() { "$in" timeout 25 spectacle -b -n -f -o "/tmp/$1.png" >/dev/null 2>&1; sleep 1; cp "/tmp/$1.png" /out/ 2>/dev/null || echo "no picture $1"; }
# keyboard and power are two signs of one program
declare -A of=([keyboard]=power)
named() { grep -qE "^(plugin|extraItems)=(.*,)?org\.floppaos\.$1(,|\$)" "$cfg"; }
names() { grep -a '^plugin=' "$cfg" | sort; }
# every setting without the names of the parts and what Plasma notes for itself
kept() { sed -E '/^(plugin|screenMapping|itemsOnDisabledScreens|knownItems|extraItems|popup(Width|Height)|ItemGeometries.*|lastResolution|names)=/d; s/org\.kde\.plasma\.(battery|brightness)/org.floppaos.power/g; s/org\.kde\.plasma\.keyboardlayout/org.floppaos.keyboard/g; s/org\.kde\.plasma\.devicenotifier/org.floppaos.drives/g; s/org\.kde\.plasma\.clipboard/org.floppaos.clipboard/g' "$cfg"; }
# memory that only the taskbar has (PSS), its processor time while nothing happens, and what a start costs. Cores of ours count too
tree() { local p; for p in $1 $(pgrep -P "$1"); do echo "$p"; done; }
cost() {
  local p t0 t1 pss=0 q start; again 25; p=$(pid); start=$(awk '{print $14+$15}' "/proc/$p/stat")
  for q in $(tree "$p"); do pss=$((pss + $(awk '/^Pss:/{print $2}' "/proc/$q/smaps_rollup"))); done
  t0=$(for q in $(tree "$p"); do awk '{print $14+$15}' "/proc/$q/stat"; done | paste -sd+ | bc); sleep 30
  t1=$(for q in $(tree "$p"); do awk '{print $14+$15}' "/proc/$q/stat" 2>/dev/null; done | paste -sd+ | bc)
  echo "$1: memory $((pss / 1024)) MB, start $((start * 10)) ms of processor, idle $(((t1 - t0) * 10)) ms in 30 s, processes $(tree "$p" | wc -l)" | tee -a /out/numbers.txt
}

command -v bc >/dev/null || pacman -S --noconfirm bc >/dev/null 2>&1 || bc() { python3 -c 'print(eval(input()))'; }
: > /out/numbers.txt; rm -f /dev/udmabuf   # the stand-in, on every PC the same
say "a user with KDE's desktop"
runuser -u b -- "$here/session.sh" || exit 1; sleep 12
# (which screen an icon is on: KDE writes that anew at every start, in another order)
runuser -u b -- bash -c 'mkdir -p ~/Desktop/Clips && cd ~/Desktop && echo a > a.txt && echo b > "Shopping list.txt" && convert -size 640x360 gradient:orange-black Thumbnail.png && printf "[Desktop Entry]\nType=Application\nName=Terminal\nIcon=utilities-terminal\nExec=konsole\n" > t.desktop && chmod +x t.desktop'
ask "$(cat "$here/old-layout.js")" >/dev/null; sleep 5; again; again
picture before; shell stop; sleep 2; cp "$cfg" /out/old; kept > /tmp/kept-old; names > /tmp/names-old
if [ -z "${QUICK:-}" ]; then for i in 1 2 3; do cost "KDE's parts, $i"; done; fi

say "the packages come, next login"
shell stop; sleep 2; cp "$cfg" /out/old; kept > /tmp/kept-old; names > /tmp/names-old
pacman -Udd --noconfirm /out/packages/*.pkg.tar.zst >/dev/null 2>/tmp/pac || { cat /tmp/pac; exit 1; }
# shellcheck disable=SC2086
[ -z "${PRETEND:-}" ] || "$here/pretend.sh" $PRETEND
"$in" systemctl --user daemon-reload; again 14
"$sw" facts >/dev/null; "$in" "$sw" facts
for p in "${parts[@]}"; do check "$p is ours" "named $p"; done
kept > /tmp/kept-new; check "every setting is still there" 'missing=$(grep -vxFf /tmp/kept-new /tmp/kept-old); [ -z "$missing" ] || { echo "$missing"; false; }'
check "what was there is kept in a file" 'cmp -s /out/old /home/b/.local/state/floppaos/desktop-switch/before'
"$in" journalctl --user -u plasma-plasmashell --since -20s -o cat --no-pager | grep -aE 'floppaos|TypeError|ReferenceError|error when' | sort | uniq -c | cut -c1-300 | head -30
check "nothing of ours complains" '! "$in" journalctl --user -u plasma-plasmashell --since -40s -o cat --no-pager | grep -aE "org.floppaos.*(TypeError|ReferenceError|Error:)"'
check "one program of each part" '[ "$(tree "$(pid)" | wc -l)" = $((${#parts[@]} + 1 - $([[ " ${parts[*]} " = *" keyboard "* ]] && echo 1 || echo 0))) ]'
picture after
if [ -z "${QUICK:-}" ]; then for i in 1 2 3; do cost "ours, $i"; done; fi

say "one part after the other is broken"
returned() { for _ in $(seq 40); do ! named "$1" && [ "$(pid)" != 0 ] && return 0; sleep 1; done; return 1; }
others() { local o; for o in "${parts[@]}"; do [ "$o" = "$1" ] || [ "${of[$o]:-$o}" = "${of[$1]:-$1}" ] || named "$o" || { echo "$o went too"; return 1; }; done; }
fine() { sleep 6; kept > /tmp/kept-now; [ -z "$(grep -vxFf /tmp/kept-now /tmp/kept-old)" ] && ask 'print(panels().length)' | grep -q '"2"'; }
ours() { "$in" "$sw" on >/dev/null 2>&1; for _ in $(seq 30); do named "$1" && break; sleep 1; done; sleep 12; }
for p in "${parts[@]}"; do
  q=/usr/share/plasma/plasmoids/org.floppaos.$p/contents/ui/main.qml
  if [ -f "$q" ]; then
    cp "$q" /tmp/main.qml; echo 'this is broken {' >> "$q"; again 1
    check "$p: its QML is broken, KDE's comes back by itself" "returned $p && others $p && fine"; [ "$p" != "${parts[0]}" ] || picture "broken-$p"
    cp /tmp/main.qml "$q"; ours "$p"; check "$p: ours again after that" "named $p"
  fi
  c=/usr/lib/floppaos/${of[$p]:-$p}; mv "$c" /tmp/core; again 2
  check "$p: its program is gone, KDE's comes back" "returned $p && others $p && fine"
  mv /tmp/core "$c"; again; check "$p: ours again when it is whole" "named $p"
done
say "the taskbar crashes again and again"
for _ in 1 2; do p=$(pid); kill -SEGV "$p"; for _ in $(seq 40); do sleep 0.5; n=$(pid); [ "$n" != 0 ] && [ "$n" != "$p" ] && break; done; sleep 4; done
check "KDE's parts are back after two crashes" "returned ${parts[0]} && fine"; check "none of ours is left" "! grep -v '^knownItems=' $cfg | grep -qE 'org[.]floppaos[.](tasks|tray|power|keyboard|desktop|clipboard|drives|startmenu)'"
"$in" "$sw" facts
ours "${parts[0]}"
say "back"
"$in" "$sw" back; sleep 3; shell stop; sleep 1
check "exactly the layout from before (Plasma's own notes left out)" 'kept | diff /tmp/kept-old - && names | diff /tmp/names-old -'
again; picture back; check "it stays KDE's at the next login" "! grep -v '^knownItems=' $cfg | grep -qE 'org[.]floppaos[.](tasks|tray|power|keyboard|desktop|clipboard|drives|startmenu)'"
chmod -R a+rX /out; echo "$bad failed"; exit "$bad"
