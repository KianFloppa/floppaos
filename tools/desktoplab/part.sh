#!/bin/bash
# part.sh PART ...: builds a part, installs it and runs its own tests. As root in the lab's image, the repository at /repo, pictures in /out.
# SPDX-License-Identifier: GPL-3.0-or-later
bad=0; lab=/repo/tools/desktoplab; mkdir -p /out /run/user/1000; chmod 777 /out; chown b /run/user/1000; chmod 700 /run/user/1000
# KWin draws without a graphics card: always with the stand-in, so that every PC does the same
rm -f /dev/udmabuf; gcc -shared -fPIC -O2 -o /tmp/udmabuf.so $lab/udmabuf.c -ldl; setcap -r /usr/bin/kwin_wayland 2>/dev/null
check() { local r; echo "::group::$1"; timeout "${T:-240}" runuser -u b -- env HOME=/home/b USER=b XDG_RUNTIME_DIR=/run/user/1000 QT_QUICK_BACKEND=software LIBGL_ALWAYS_SOFTWARE=1 bash -c "$2" 2>&1 | cut -c1-6000 | tail -90; r=${PIPESTATUS[0]}; echo "::endgroup::"; if [ "$r" = 0 ]; then echo "ok    $1"; else echo "FAIL  $1 ($r)"; bad=$((bad + 1)); fi; }
off="env QT_QPA_PLATFORM=offscreen QT_QUICK_CONTROLS_STYLE=Fusion"; kwin="env LD_PRELOAD=/tmp/udmabuf.so"
for p in "$@"; do
  d=/home/b/floppaos-$p; cp -r /repo/packages/floppaos-$p $d; rm -rf $d/{pkg,src,core/target}; chown -R b $d
  T=900 check "$p: builds" "cd $d && makepkg -f --nodeps --noconfirm"
  pacman -Udd --noconfirm $d/*.pkg.tar.zst >/dev/null || { bad=$((bad + 1)); continue; }
  mkdir -p /out/packages; cp $d/*.pkg.tar.zst /out/packages/
  T=600 check "$p: tests in the core" "cd $d/core && cargo test --release --locked"
  c=/usr/lib/floppaos/$p
  case $p in
    clipboard) check "$p: core" "cd $d && PRELOAD=/tmp/udmabuf.so python3 test.py $c --measure" ;;
    desktop) check "$p: core" "cd $d && python3 test.py $c --measure"; check "$p: work on files" "cd $d && $off dbus-run-session python3 test-work.py /usr/lib/qt6/qml"
      mkdir -p /mnt/small; mount -t tmpfs -o size=4m,mode=777 none /mnt/small && check "$p: a full disk" "cd $d && DESK=/mnt/small $off dbus-run-session python3 test-work.py /usr/lib/qt6/qml" ;;
    startmenu) ;; # its core is tried together with what is seen
    *) check "$p: core" "cd $d && python3 test.py $c --measure" ;;
  esac
  [ ! -f $d/test-panel.py ] || check "$p: what is seen" "mkdir -p /out/$p && cd $d && $off dbus-run-session python3 test-panel.py /out/$p$([ $p != power ] || echo ' /usr/share/icons/breeze-dark')"
  [ ! -f $d/test-move.py ] || for s in 1 1.25; do check "$p: moving apps, $s" "mkdir -p /out/$p-$s && cd $d && $off QT_SCALE_FACTOR=$s dbus-run-session python3 test-move.py /out/$p-$s"; done
  [ $p != power ] || check "$p: says when it is broken" "bash $d/test-broken.sh"
  [ $p != tasks ] || { check "$p: a real KWin" "cd $d && $kwin python3 test-kwin.py $c"; check "$p: sound" "cd $d && python3 test-sound.py $c"; }
done
echo "$bad failed"; exit $bad
