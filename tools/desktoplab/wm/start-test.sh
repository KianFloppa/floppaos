#!/bin/bash
# Which window manager starts, with KDE's real wrapper under its real service: ours; KDE's when ours crashes at the start, does not even load, was
# made for another version, or somebody wants it. As root in the lab's container (boot.sh). Ours is a stand-in here: KDE's, copied.
# SPDX-License-Identifier: GPL-3.0-or-later
here=/repo/tools/desktoplab; in="$here/in.sh"; own=/usr/lib/floppaos/wm; bad=0
check() { if eval "$2"; then echo "ok    $1"; else echo "FAIL  $1"; bad=$((bad + 1)); "$in" journalctl --user -u plasma-kwin_wayland -o cat --no-pager -n 12; fi; }
[ -e /dev/udmabuf ] || gcc -shared -fPIC -O2 -o /tmp/udmabuf.so "$here/udmabuf.c" -ldl; setcap -r /usr/bin/kwin_wayland 2>/dev/null
rustc --edition 2024 -O -o /tmp/wm /repo/packages/floppaos-wm/wm.rs || exit 1
install -Dm755 /tmp/wm $own/bin/kwin_wayland; ln -sf ../lib/floppaos/wm/bin/kwin_wayland /usr/bin/floppaos-wm
install -Dm644 /repo/packages/floppaos-wm/floppaos-wm.conf /usr/lib/systemd/user/plasma-kwin_wayland.service.d/floppaos-wm.conf
sed 's/--xwayland/--virtual --no-lockscreen/' /repo/packages/floppaos-wm/floppaos-wm.conf > /usr/lib/systemd/user/plasma-kwin_wayland.service.d/zz-lab.conf
[ ! -e /tmp/udmabuf.so ] || printf '[Service]\nEnvironment=LD_PRELOAD=/tmp/udmabuf.so LIBGL_ALWAYS_SOFTWARE=1\n' > /usr/lib/systemd/user/plasma-kwin_wayland.service.d/zz-lab2.conf
whole() { rm -f $own/kwin_wayland; cp /usr/bin/kwin_wayland $own/kwin_wayland; { pacman -Q kwin; pacman -Q qt6-base | sed -E 's/ ([0-9]+\.[0-9]+\.).*/ \1/'; } > $own/built-for; }
login() { "$in" systemctl --user daemon-reload; "$in" systemctl --user stop plasma-kwin_wayland; "$in" systemctl --user reset-failed 2>/dev/null; "$in" systemctl --user start plasma-kwin_wayland; sleep "${1:-6}"; }
runs() { local p; p=$(pgrep -x kwin_wayland | head -1); [ -n "$p" ] && [ "$(readlink "/proc/$p/exe")" = "$1" ]; }
whole; login; check "ours starts" "runs $own/kwin_wayland"
check "programs do not see the changed PATH" '! tr "\0" "\n" < /proc/$(pgrep -x kwin_wayland | head -1)/environ | grep -q "^PATH=.*floppaos"'
kill -SEGV "$(pgrep -x kwin_wayland | head -1)"; sleep 6; check "it crashes right after the start: KDE's runs in the same session" "runs /usr/bin/kwin_wayland"
login; check "and at the next login" "runs /usr/bin/kwin_wayland"; "$in" floppaos-wm facts
"$in" floppaos-wm on; printf '#!/bin/sh\nexit 1\n' > $own/kwin_wayland; login 8; check "ours ends at once: KDE's" "runs /usr/bin/kwin_wayland"
"$in" floppaos-wm on; whole; echo x > $own/kwin_wayland; login 8; check "ours is no program at all: KDE's" "runs /usr/bin/kwin_wayland"
"$in" floppaos-wm on; whole; echo "kwin 6.8.3-1" > $own/built-for; login; check "made for another KWin: KDE's" "runs /usr/bin/kwin_wayland"
whole; login; check "ours again when it fits" "runs $own/kwin_wayland"
login; login; check "no desktop twice: KDE's" "runs /usr/bin/kwin_wayland"; login; check "then ours is tried again" "runs $own/kwin_wayland"
"$in" floppaos-wm off; login; check "switched off: KDE's" "runs /usr/bin/kwin_wayland"
rm -rf $own/kwin_wayland; "$in" floppaos-wm on; login; check "taken away: KDE's" "runs /usr/bin/kwin_wayland"
echo "$bad failed"; exit $bad
