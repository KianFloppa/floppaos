#!/bin/bash
# all.sh OUT: builds our window manager, compares what it needs with KDE's by turns, and tries every way back to KDE's (start-test.sh).
# SPDX-License-Identifier: GPL-3.0-or-later
set -uo pipefail; repo="$(cd "$(dirname "$0")/../../.." && pwd)"; out="$(realpath -m "$1")"; mkdir -p "$out"; bad=0
docker run --rm --privileged -v "$repo:/repo:ro" -v "$out:/out" fdlab bash -c '
  rm -f /dev/udmabuf; d=/home/b/wm; cp -r /repo/packages/floppaos-wm $d; chown -R b $d
  cd $d && runuser -u b -- env HOME=/home/b makepkg -f --nodeps --noconfirm >/tmp/log 2>&1 || { tail -60 /tmp/log; exit 1; }
  cp *.pkg.tar.zst /out/; pacman -Udd --noconfirm *.pkg.tar.zst || exit 1; ls -la /usr/lib/floppaos/wm; cat /usr/lib/floppaos/wm/built-for
  w=/repo/tools/desktoplab/wm; bash $w/build.sh /tmp/g || exit 1; pacman -Q kwin
  # name, pictures per second, kind, windows behind it, mouse
  while read -r name rate kind others mouse; do
    for n in 1 2 3 4; do for k in /usr/bin/kwin_wayland /usr/lib/floppaos/wm/kwin_wayland; do
      echo "$name | $([ $k = /usr/bin/kwin_wayland ] && echo KDE || echo ours) | $(OTHERS=$others MOUSE=${mouse#0} bash $w/measure.sh $k /tmp/g/game $rate 10 $kind </dev/null 2>&1 | tail -1)"
    done; done
  done <<L
game-240 240 card 0 0
game-240-windows 240 card 12 0
game-240-windows-mouse 240 card 12 1000
L
' | tee "$out/wm.txt" || bad=1
echo "== every way back to KDE's"
docker run -d --name wmlab --privileged --cgroupns=private --tmpfs /run --tmpfs /tmp:exec -e container=docker -v "$repo:/repo:ro" fdlab /repo/tools/desktoplab/boot.sh wmlab >/dev/null; sleep 6
docker exec wmlab bash -c 'rm -f /dev/udmabuf; loginctl enable-linger b; sleep 2; /repo/tools/desktoplab/wm/start-test.sh' || bad=1
docker rm -f wmlab >/dev/null; exit $bad
