#!/bin/bash
# The quick test: FloppaOS's own system parts, installed into a small Arch system that really boots (a container with systemd).
# Three parts, side by side on GitHub: tools/quick-test.sh own|pages|booted (without a word: all of it).
# Two to three minutes instead of an image and a virtual installation. It has no desktop, graphics card or start menu: those
# still need install-test.yml before something big. Usage: tools/quick-test.sh (needs docker)
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
cd "$(dirname "$0")/.."; bad=0
trap 'docker rm -f quick >/dev/null 2>&1 || true' EXIT
docker run -d --name quick --privileged --cgroupns=private --tmpfs /run --tmpfs /tmp:exec -v "$PWD:/repo:ro" -e container=docker archlinux:base-devel /usr/lib/systemd/systemd >/dev/null
in_it() { docker exec -i quick bash -c "$1"; }
part="${1:-}"; now=booted   # the part the next checks belong to
mine() { [ -z "$part" ] || [ "$part" = "$now" ]; }
check() { local t="$1" s=$SECONDS; mine || return 0; if in_it "$2" >/tmp/out 2>&1; then echo "ok    $t ($((SECONDS - s)) s)"; else echo "FAIL  $t ($((SECONDS - s)) s)"; tail -15 /tmp/out; bad=1; fi; }
in_it 'pacman -Syu --noconfirm --needed git python rust dbus python-dbus python-gobject pacman-contrib fakeroot python-pyqt6 qt6-declarative power-profiles-daemon mkinitcpio ntsync-autoload rsync adwaita-fonts noto-fonts >/dev/null 2>&1; sed -i "s/--retry 3 --retry-delay 3/--retry 12 --retry-delay 10 --retry-all-errors/" /etc/makepkg.conf; useradd -m b; cp -r /repo /home/b/r; chown -R b /home/b; git config --global --add safe.directory "*"'
check "packages build" 'cd /home/b/r/packages; for p in floppaos-common floppaos-setup floppaos-files; do (cd $p && sudo -u b makepkg --nodeps --noconfirm) || exit 1; done'
check "packages install" 'pacman -Udd --noconfirm /home/b/r/packages/floppaos-{common,setup,files}/*.pkg.tar.zst'
now=own
check "Game Mode: own tests" 'cd /home/b/r/packages/floppaos-setup && sudo -u b bash test-gamemode.sh'
check "Fans: a pretend mainboard and card" 'cd /home/b/r/packages/floppaos-setup && sudo -u b bash test-fans.sh'
check "Taskbar restart: own tests" 'cd /home/b/r/packages/floppaos-setup && sudo -u b bash test-taskbar.sh'
check "counts exactly the pictures of the game" 'cd /home/b/r && (command -v Xvfb || pacman -S --noconfirm --needed xorg-server-xvfb) >/dev/null && bash tools/fpslab/lab.sh'
check "which app uses the most: own tests" 'cd /home/b/r/packages/floppaos-setup && sudo -u b sh -c "rustc --edition 2024 --test usage.rs -o /tmp/us && /tmp/us && rustc --edition 2024 --test gamenet.rs -o /tmp/gn && /tmp/gn && rustc --edition 2024 --test internet.rs -o /tmp/inet && /tmp/inet"'
check "the report about a problem: own tests" 'cd /home/b/r/packages/floppaos-setup && sudo -u b bash test-report.sh'
check "the updater: own tests" 'cd /home/b/r/packages/floppaos-setup && sudo -u b bash test-update.sh'
now=booted
check "NVIDIA driver step: own tests" 'cd /home/b/r/packages/floppaos-setup && sudo -u b bash test-nvidia.sh'
check "NVIDIA: the packages exist and fit together, the open drivers stay out" 'pacman -Sp --needed nvidia-open nvidia-utils >/dev/null && modprobe -c | grep -x "blacklist nouveau" && systemctl is-enabled floppaos-nvidia'
now=own
check "Fortnite mode: own tests" 'cd /home/b/r/packages/floppaos-setup && sudo -u b bash test-fortnite.sh'
check "what starts by itself: own tests" 'cd /home/b/r/packages/floppaos-setup && sudo -u b bash test-restart-into.sh'
check "programs in Rust: own tests" 'cd /home/b/r/packages/floppaos-setup && for f in fans lights desktop-icons living taskbar_look windows-folders mouse app-limits spare-memory numbers apps mail update report taskbar-words login amd nvidia-card; do sudo -u b rustc --edition 2024 -D warnings --test -o /tmp/own-$f $f.rs && /tmp/own-$f || exit 1; done'
now=pages
check "our pages in System Settings" 'cd /home/b/r/packages/floppaos-settings && for p in home power mic gamemode fortnite about tool; do sudo -u b env QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_QUICK_CONTROLS_STYLE=Fusion timeout 60 python3 $p/test.py /tmp || exit 1; done'
check "the sound panel" 'cd /home/b/r/packages/floppaos-sound && sudo -u b env QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_QUICK_CONTROLS_STYLE=Fusion timeout 60 python3 test.py /tmp' 
check "the network panel" 'cd /home/b/r/packages/floppaos-network && sudo -u b env QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_QUICK_CONTROLS_STYLE=Fusion timeout 100 python3 test-panel.py /tmp'
check "our pages keep their size at every size of the window" 'cd /home/b/r/packages/floppaos-settings && sudo -u b env QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_QUICK_CONTROLS_STYLE=Fusion timeout 170 python3 tool/fit.py'
check "the living desktop during a game" 'cd /home/b/r && sudo -u b env QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software timeout 90 python3 tools/living-test/test.py /tmp'
check "an update that takes long is not called broken" 'cd /home/b/r/packages/floppaos-settings/tool && g++ -std=c++20 -fPIC -DWITH_QT $(pkg-config --cflags --libs Qt6Core) test-alive.cpp -o /tmp/alive $(pkg-config --libs Qt6Core) && /tmp/alive'
check "work that a page starts goes on until its end" 'loginctl enable-linger b; sleep 3; cd /home/b/r/packages/floppaos-settings/tool && sudo -u b XDG_RUNTIME_DIR=/run/user/$(id -u b) bash test-work.sh /tmp/alive'
check "the microphone is really louder in every kind of app" 'pacman -S --noconfirm --needed pipewire wireplumber pipewire-pulse pipewire-alsa alsa-utils libpulse >/dev/null 2>&1; install -Dm644 /home/b/r/packages/floppaos-setup/60-floppaos-microphone.conf -t /usr/share/pipewire/pipewire-pulse.conf.d; loginctl enable-linger b; sleep 2; runuser -u b -- env XDG_RUNTIME_DIR=/run/user/$(id -u b) DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$(id -u b)/bus bash /home/b/r/tools/mic-test.sh'
now=booted
check "App limits: finds every app, limits it at once and at the next start" 'echo $$ > /sys/fs/cgroup/init.scope/cgroup.procs; loginctl disable-linger b; systemctl stop user@$(id -u b) user-$(id -u b).slice; echo "+cpu +memory +pids" > /sys/fs/cgroup/cgroup.subtree_control; loginctl enable-linger b; sleep 3; cat /sys/fs/cgroup/user.slice/user-$(id -u b).slice/user@$(id -u b).service/cgroup.controllers; runuser -u b -- env HOME=/home/b XDG_RUNTIME_DIR=/run/user/$(id -u b) DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$(id -u b)/bus systemd-run --user --pipe --wait --quiet -E HOME=/home/b bash /home/b/r/packages/floppaos-setup/test-limits.sh' 
check "AMD page: own tests" 'cd /home/b/r/packages/floppaos-setup && sudo -u b env QT_QPA_PLATFORM=offscreen bash test-amd.sh'
now=own
check "every command in a package can be read" 'cd /home/b/r/packages; for f in floppaos-*/*; do [ -f "$f" ] || continue; case "$(head -c 40 "$f" | head -1)" in "#!"*python*) python3 -m py_compile "$f" ;; "#!"*sh) bash -n "$f" ;; esac || exit 1; done'
now=booted
! mine || in_it 'systemctl daemon-reload; systemctl restart floppaos-gamemode floppaos-gamenet; sleep 2; cp /usr/bin/bash /usr/local/bin/reaper'
check "the service runs, with all its limits" 'systemctl is-active floppaos-gamemode && [ "$(systemctl show floppaos-gamemode -p NRestarts --value)" = 0 ]'
check "the network part runs, with all its limits" 'pacman -S --noconfirm --needed iproute2 iw ethtool curl iputils >/dev/null; systemctl is-active floppaos-gamenet && [ "$(systemctl show floppaos-gamenet -p NRestarts --value)" = 0 ] && /usr/lib/floppaos/gamemode page | python3 -c "import json,sys; n=json.load(sys.stdin)[\"net\"]; assert n[\"mode\"]==\"both\" and n[\"online\"], n" && /usr/lib/floppaos/gamemode net order game,stream && /usr/lib/floppaos/gamenet --facts | grep "\"mode\":\"own\"" && /usr/lib/floppaos/gamemode net mode both && ! /usr/lib/floppaos/gamemode net order "a;b"'
check "Game Mode may show a message, with all its limits" 'systemctl start floppaos-note.path; systemd-run --wait --quiet -p CapabilityBoundingSet="CAP_DAC_OVERRIDE CAP_SYS_NICE" -p NoNewPrivileges=yes -p ProtectSystem=strict -p ReadWritePaths=/run/floppaos-gamemode -p RestrictAddressFamilies=AF_UNIX /usr/lib/floppaos/gamemode note-test; sleep 2; grep -q "This is a test" /run/floppaos-gamemode/note; systemctl show floppaos-note -p Result -p ExecMainStartTimestampMonotonic | tee /dev/stderr | grep -q "Monotonic=[1-9]"'
check "its answer can be read" '/usr/lib/floppaos/gamemode status | python3 -c "import json,sys; d=json.load(sys.stdin); assert d[\"tuning\"][\"mode\"]==\"off\", d"'
check "what its page in the settings asks for" '/usr/lib/floppaos/gamemode page | python3 -c "import json,sys; d=json.load(sys.stdin); assert d[\"on\"] and d[\"status\"][\"ram\"] is not None, d"'
check "it sees a game start and end" '(exec -a reaper /usr/local/bin/reaper -c "sleep 9; true" SteamLaunch AppId=1 -- "/x/steamapps/common/Test Game/a") & sleep 7; /usr/lib/floppaos/gamemode status | grep "Test Game" && sleep 8 && /usr/lib/floppaos/gamemode status | grep "\"game\":null"'
check "an update in the middle of a game takes over" '(exec -a reaper /usr/local/bin/reaper -c "sleep 22; true" SteamLaunch AppId=1 -- "/x/steamapps/common/Test Game/a") & sleep 7; a=$(systemctl show floppaos-gamemode -p MainPID --value); pacman -Udd --noconfirm /home/b/r/packages/floppaos-setup/*.pkg.tar.zst; sleep 8; [ "$(systemctl show floppaos-gamemode -p MainPID --value)" != "$a" ] && /usr/lib/floppaos/gamemode status | grep "Test Game"; r=$?; sleep 9; exit $r'
check "the network part: on with a game, the ports of the game are found, all back after it" 'l=$(ip route show default | cut -d" " -f3); mkdir -p /var/lib/floppaos-gamenet; ping -c1 $l >/dev/null; echo "$(ip neigh show $l | grep -o "lladdr [^ ]*" | cut -c8-) 90000 40000 $(date +%s)" > /var/lib/floppaos-gamenet/lines; (exec -a reaper /usr/local/bin/reaper -c "exec 5<>/dev/udp/1.1.1.1/53; sleep 16; true" SteamLaunch AppId=1 -- "/x/steamapps/common/Test Game/a") & sleep 13; tc qdisc show; tc filter show dev eth0 egress; cat /run/floppaos-gamenet/status; journalctl -u floppaos-gamenet --no-pager -o cat | tail -5; r=0; tc qdisc show dev eth0 | grep cake && tc filter show dev eth0 egress | grep src_port || r=1; sleep 12; ! tc qdisc show dev eth0 | grep -E "cake|clsact" && ! ip link show floppagame0 && exit $r'
check "the report of a whole system" 'echo "Test" | runuser -u b -- /usr/lib/floppaos/report problem | python3 -c "import json,sys; t=json.load(sys.stdin)[\"report\"]; print(t); assert all(w in t for w in (\"floppaos-setup\", \"== PC\", \"== Game Mode\", \"== Updates\")) and \"Error: \" not in t" >/tmp/rep; r=$?; echo | floppaos-report </dev/null | tail -1; systemctl is-enabled floppaos-second-card && ! systemctl is-active switcheroo-control && exit $r'
! mine || in_it 'cut -c1-200 /tmp/rep' | head -120
check "off and on" '/usr/lib/floppaos/gamemode off && ! systemctl is-active floppaos-gamemode && /usr/lib/floppaos/gamemode on && systemctl is-active floppaos-gamemode'
check "tuning without an AMD card says no" '! /usr/lib/floppaos/gamemode tune power && test ! -e /etc/modprobe.d/floppaos-amdgpu.conf && /usr/lib/floppaos/gamemode tune off'
check "what the pages of the settings ask for" 'for c in "floppaos-numbers --text" "floppaos-apps --facts" "floppaos-update --facts" "floppaos-update --check" "floppaos-amd --facts" "floppaos-amd --quick" /usr/lib/floppaos/drive-health "/usr/lib/floppaos/taskbar-look --facts" "/usr/lib/floppaos/desktop-icons --facts" "/usr/lib/floppaos/fans --facts" "/usr/lib/floppaos/lights --facts" /usr/lib/floppaos/fortnite-status "floppaos-space --facts"; do $c | tail -n 1 | python3 -c "import json,sys; assert json.load(sys.stdin)" || { echo "$c"; exit 1; }; done; floppaos-update --facts | grep -q "looked.: [1-9]"'
check "Floppa Files starts and answers \"Show in folder\"" 'floppa-files --version && grep -q "^MimeType=inode/directory" /usr/share/applications/floppa-files.desktop && dbus-run-session -- gdbus call --session --dest org.freedesktop.FileManager1 --object-path /org/freedesktop/FileManager1 --method org.freedesktop.FileManager1.ShowItems "[\"file:///etc/fstab\"]" ""'
check "which app uses the most: processor, memory, disk and internet, counted by the kernel" 'bash -c ". /home/b/r/packages/floppaos-setup/floppaos-setup.install; _gamemode"; systemctl is-active floppaos-usage.socket; systemd-run -q --unit=packagekit-test --collect sh -c "while :; do curl -s -o /dev/null -m 20 \"https://speed.cloudflare.com/__down?bytes=50000000\"; sleep 0.2; done"; sleep 3; /usr/lib/floppaos/usage cgrvnd; sleep 3; a=$(runuser -u b -- /usr/lib/floppaos/usage cgrvnd); echo "$a"; systemctl stop packagekit-test; journalctl -u floppaos-usage -o cat --no-pager; echo "$a" | python3 -c "import json,sys; d=json.load(sys.stdin); assert d[\"down\"][0][0]==\"packagekit-test\" and d[\"down\"][0][1]>50000, d"'
check "it ends by itself when nobody asks" 'sleep 33; ! systemctl is-active floppaos-usage && systemctl is-active floppaos-usage.socket'
check "nothing wrong in the log" '! journalctl -u floppaos-gamemode --no-pager -p err -o cat | grep .'
exit "$bad"
