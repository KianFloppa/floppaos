#!/bin/sh
# build.sh OUT: the pretend game and the pretend mouse. SPDX-License-Identifier: GPL-3.0-or-later
set -e; d=$(dirname "$0"); o=$1; mkdir -p "$o"; p=/usr/share/wayland-protocols; c=
for x in stable/xdg-shell/xdg-shell stable/presentation-time/presentation-time stable/linux-dmabuf/linux-dmabuf-v1 unstable/pointer-constraints/pointer-constraints-unstable-v1 unstable/relative-pointer/relative-pointer-unstable-v1 ../plasma-wayland-protocols/fake-input; do
  n=${x##*/}; wayland-scanner client-header $p/$x.xml "$o/$n.h"; wayland-scanner private-code $p/$x.xml "$o/$n.c"; [ $n = fake-input ] || c="$c $o/$n.c"
done
gcc -O2 -I"$o" -o "$o/game" "$d/game.c" $c -lwayland-client
gcc -O2 -I"$o" -o "$o/mouse" "$d/mouse.c" "$o/fake-input.c" -lwayland-client
