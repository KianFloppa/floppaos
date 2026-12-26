#!/bin/bash
# The quick test: FloppaOS's own system parts, installed into a small Arch system that really boots (a container with systemd).
# Two to three minutes instead of an image and a virtual installation. It has no desktop, graphics card or start menu: those
# still need install-test.yml before something big. Usage: tools/quick-test.sh (needs docker)
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
cd "$(dirname "$0")/.."; bad=0
trap 'docker rm -f quick >/dev/null 2>&1 || true' EXIT
docker run -d --name quick --privileged --cgroupns=private --tmpfs /run --tmpfs /tmp:exec -v "$PWD:/repo:ro" -e container=docker archlinux:base-devel /usr/lib/systemd/systemd >/dev/null
in_it() { docker exec -i quick bash -c "$1"; }
check() { local t="$1"; if in_it "$2" >/tmp/out 2>&1; then echo "ok    $t"; else echo "FAIL  $t"; tail -15 /tmp/out; bad=1; fi; }
in_it 'pacman -Syu --noconfirm --needed git python rust dbus python-dbus python-gobject pacman-contrib fakeroot python-pyqt6 qt6-declarative power-profiles-daemon mkinitcpio ntsync-autoload rsync >/dev/null 2>&1; useradd -m b; cp -r /repo /home/b/r; chown -R b /home/b; git config --global --add safe.directory "*"'
check "packages build" 'cd /home/b/r/packages; for p in floppaos-common floppaos-setup floppaos-files; do (cd $p && sudo -u b makepkg --nodeps --noconfirm) || exit 1; done'
check "packages install" 'pacman -Udd --noconfirm /home/b/r/packages/floppaos-{common,setup,files}/*.pkg.tar.zst'
check "Game Mode: own tests" 'cd /home/b/r/packages/floppaos-setup && sudo -u b bash test-gamemode.sh'
check "NVIDIA driver step: own tests" 'cd /home/b/r/packages/floppaos-setup && sudo -u b bash test-nvidia.sh'
check "NVIDIA: the packages exist and fit together, the open drivers stay out" 'pacman -Sp --needed nvidia-open nvidia-utils >/dev/null && modprobe -c | grep -x "blacklist nouveau" && systemctl is-enabled floppaos-nvidia'
check "Fortnite mode: own tests" 'cd /home/b/r/packages/floppaos-setup && sudo -u b bash test-fortnite.sh'
check "what starts by itself: own tests" 'cd /home/b/r/packages/floppaos-setup && sudo -u b bash test-restart-into.sh'
check "our pages in System Settings" 'cd /home/b/r/packages/floppaos-settings && for p in home power mic gamemode fortnite about tool; do sudo -u b env QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_QUICK_CONTROLS_STYLE=Fusion timeout 60 python3 $p/test.py /tmp || exit 1; done'
check "AMD page: own tests" 'cd /home/b/r/packages/floppaos-setup && sudo -u b env QT_QPA_PLATFORM=offscreen bash test-amd.sh'
check "every command in a package can be read" 'cd /home/b/r/packages; for f in floppaos-*/*; do [ -f "$f" ] || continue; case "$(head -c 40 "$f" | head -1)" in "#!"*python*) python3 -m py_compile "$f" ;; "#!"*sh) bash -n "$f" ;; esac || exit 1; done'
in_it 'systemctl daemon-reload; systemctl restart floppaos-gamemode; sleep 2; cp /usr/bin/bash /usr/local/bin/reaper'
check "the service runs, with all its limits" 'systemctl is-active floppaos-gamemode && [ "$(systemctl show floppaos-gamemode -p NRestarts --value)" = 0 ]'
check "its answer can be read" '/usr/lib/floppaos/gamemode status | python3 -c "import json,sys; d=json.load(sys.stdin); assert d[\"tuning\"][\"mode\"]==\"off\", d"'
check "what its page in the settings asks for" '/usr/lib/floppaos/gamemode page | python3 -c "import json,sys; d=json.load(sys.stdin); assert d[\"on\"] and d[\"status\"][\"ram\"] is not None, d"'
check "it sees a game start and end" '(exec -a reaper /usr/local/bin/reaper -c "sleep 9; true" SteamLaunch AppId=1 -- "/x/steamapps/common/Test Game/a") & sleep 7; /usr/lib/floppaos/gamemode status | grep "Test Game" && sleep 8 && /usr/lib/floppaos/gamemode status | grep "\"game\":null"'
check "an update in the middle of a game takes over" '(exec -a reaper /usr/local/bin/reaper -c "sleep 22; true" SteamLaunch AppId=1 -- "/x/steamapps/common/Test Game/a") & sleep 7; a=$(systemctl show floppaos-gamemode -p MainPID --value); pacman -Udd --noconfirm /home/b/r/packages/floppaos-setup/*.pkg.tar.zst; sleep 8; [ "$(systemctl show floppaos-gamemode -p MainPID --value)" != "$a" ] && /usr/lib/floppaos/gamemode status | grep "Test Game"; r=$?; sleep 9; exit $r'
check "off and on" '/usr/lib/floppaos/gamemode off && ! systemctl is-active floppaos-gamemode && /usr/lib/floppaos/gamemode on && systemctl is-active floppaos-gamemode'
check "tuning without an AMD card says no" '! /usr/lib/floppaos/gamemode tune power && test ! -e /etc/modprobe.d/floppaos-amdgpu.conf && /usr/lib/floppaos/gamemode tune off'
check "what the pages of the settings ask for" 'for c in "floppaos-numbers --text" "floppaos-apps --facts" "floppaos-update --facts" "floppaos-update --check" "floppaos-amd --facts" "floppaos-amd --quick" /usr/lib/floppaos/drive-health "floppaos-space --facts"; do $c | python3 -c "import json,sys; assert json.load(sys.stdin)" || { echo "$c"; exit 1; }; done; floppaos-update --facts | grep -q "looked.: [1-9]"'
check "Floppa Files starts and answers \"Show in folder\"" 'floppa-files --version && grep -q "^MimeType=inode/directory" /usr/share/applications/floppa-files.desktop && dbus-run-session -- gdbus call --session --dest org.freedesktop.FileManager1 --object-path /org/freedesktop/FileManager1 --method org.freedesktop.FileManager1.ShowItems "[\"file:///etc/fstab\"]" ""'
check "nothing wrong in the log" '! journalctl -u floppaos-gamemode --no-pager -p err -o cat | grep .'
exit "$bad"
