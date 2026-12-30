#!/bin/bash
# Starts a real Plasma without a screen, the way a login does it: KWin draws into memory, the taskbar is KDE's own service
# (plasma-plasmashell.service). As the user of the lab. SPDX-License-Identifier: GPL-3.0-or-later
export XDG_RUNTIME_DIR=/run/user/$(id -u); export DBUS_SESSION_BUS_ADDRESS=unix:path=$XDG_RUNTIME_DIR/bus
systemctl --user is-active -q lab-kwin && exit 0
systemctl --user set-environment XDG_CURRENT_DESKTOP=KDE KDE_FULL_SESSION=true KDE_SESSION_VERSION=6 XDG_SESSION_TYPE=wayland WAYLAND_DISPLAY=wayland-0 QT_QPA_PLATFORM=wayland LIBGL_ALWAYS_SOFTWARE=1 QT_FORCE_STDERR_LOGGING=1
so=; if [ ! -e /dev/udmabuf ]; then so=/tmp/udmabuf.so; [ -e $so ] || gcc -shared -fPIC -O2 -o $so "$(dirname "$0")/udmabuf.c" -ldl; sudo setcap -r "$(readlink -f "$(command -v "${KWIN:-kwin_wayland}")")" 2>/dev/null; fi
systemd-run --user -q --unit=lab-kwin --slice=session.slice -E QT_QPA_PLATFORM= ${so:+-E LD_PRELOAD=$so} -- "${KWIN:-kwin_wayland}" --virtual --width "${W:-1920}" --height "${H:-1080}" --no-lockscreen --socket wayland-0 ${KWINARGS:-}
for _ in $(seq 100); do [ -S "$XDG_RUNTIME_DIR/wayland-0" ] && break; sleep 0.1; done
[ -S "$XDG_RUNTIME_DIR/wayland-0" ] || { echo "KWin did not start"; journalctl --user -u lab-kwin -o cat --no-pager | tail; exit 1; }
[ -n "${NOSHELL:-}" ] || systemctl --user start plasma-plasmashell
