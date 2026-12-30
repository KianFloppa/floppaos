#!/bin/sh
# build.sh OUT: the pretend game. SPDX-License-Identifier: GPL-3.0-or-later
set -e; d=$(dirname "$0"); o=$1; mkdir -p "$o"; p=/usr/share/wayland-protocols/stable
for x in xdg-shell presentation-time; do wayland-scanner client-header $p/$x/$x.xml "$o/$x.h"; wayland-scanner private-code $p/$x/$x.xml "$o/$x.c"; done
gcc -O2 -I"$o" -o "$o/game" "$d/game.c" "$o/xdg-shell.c" "$o/presentation-time.c" -lwayland-client
