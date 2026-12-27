#!/bin/bash
# The sound panel in a fresh Arch system: the core with a real PipeWire, then the real taskbar on a pretend screen, with a click on the
# loudspeaker. Pictures come out as lines "PIC name base64". In a container, as root: tools/sound-test.sh. SPDX-License-Identifier: GPL-3.0-or-later
cd "$(dirname "$0")/.."; bad=0
pacman -Syu --noconfirm --needed base-devel git rust cmake qt6-declarative libpulse pipewire wireplumber pipewire-pulse python plasma-desktop plasma-pa kwin-x11 kwin xorg-server-xvfb xorg-xwayland xdotool imagemagick spectacle ttf-dejavu noto-fonts breeze-icons extra-cmake-modules systemsettings >/tmp/p 2>&1 || pacman -S --noconfirm --needed base-devel git rust cmake qt6-declarative libpulse pipewire wireplumber pipewire-pulse python plasma-desktop plasma-pa kwin xorg-server-xvfb xorg-xwayland xdotool imagemagick spectacle ttf-dejavu noto-fonts breeze-icons extra-cmake-modules systemsettings >/tmp/p 2>&1 || { tail -5 /tmp/p; exit 1; }
pacman -Q plasma-desktop kwin pipewire wireplumber
useradd -m b; cp -r . /home/b/r; chown -R b /home/b; git config --global --add safe.directory '*'
runuser -u b -- bash -c 'cd /home/b/r/packages/floppaos-sound && makepkg --nodeps --noconfirm' >/tmp/m 2>&1 || { tail -40 /tmp/m; exit 1; }
pacman -U --noconfirm /home/b/r/packages/floppaos-sound/*.pkg.tar.zst 2>&1 | tail -3
[ ! -e /usr/lib/qt6/plugins/plasma/applets/org.kde.plasma.volume.so ] && echo "ok only one loudspeaker" || { echo "FAIL KDE's is still there"; bad=1; }
runuser -u b -- timeout -k 3 100 bash /home/b/r/packages/floppaos-sound/test.sh /usr/lib/floppaos/sound here >/tmp/t 2>&1 </dev/null; grep -E '^(ok|FAIL|asleep)' /tmp/t; grep -q '^FAIL' /tmp/t && { bad=1; grep -v dbus-daemon /tmp/t | tail -20; }
pkill -u b; sleep 1
cat > /home/b/desk.sh <<'X'
export HOME=/home/b XDG_RUNTIME_DIR=/tmp/desk LANG=C.UTF-8 XDG_CURRENT_DESKTOP=KDE QT_LOGGING_RULES="kf.*=false" LIBGL_ALWAYS_SOFTWARE=1; mkdir -p -m 700 $XDG_RUNTIME_DIR
pipewire & sleep 0.5; wireplumber & pipewire-pulse & sleep 3
for d in "speakers=HyperX_Cloud_II" "line=Speakers"; do pactl load-module module-null-sink sink_name=${d%%=*} sink_properties=device.description=${d#*=} >/dev/null; done; pactl set-default-sink speakers; pactl set-sink-volume speakers 64%
head -c 40000000 /dev/zero > /tmp/z.raw
for a in Discord:"WEBRTC VoiceEngine" spotify:Spotify; do pacat --raw --client-name="${a#*:}" --property=application.process.binary=${a%%:*} /tmp/z.raw & done
export KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1
kwin_wayland --virtual --width 1600 --height 900 --xwayland >/tmp/kwin.log 2>&1 & sleep 6
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -m1 '^wayland-[0-9]*$') QT_QPA_PLATFORM=wayland
kded6 >/dev/null 2>&1 & plasmashell >/tmp/shell.log 2>&1 & sleep 22
shot() { timeout 12 spectacle --background --nonotify --fullscreen --output /tmp/$1.png >/tmp/spec.log 2>&1; }
shot desk1
plasmawindowed org.floppaos.sound >/tmp/win.log 2>&1 & sleep 5; shot desk2; cat /tmp/win.log
X
Xvfb :8 -screen 0 1600x900x24 >/dev/null 2>&1 & sleep 1; chmod 1777 /tmp
runuser -u b -- env DISPLAY=:8 timeout -k 3 90 dbus-run-session bash /home/b/desk.sh "${1:-1400}" "${2:-880}" >/tmp/d 2>&1 </dev/null
grep -i 'floppaos.sound\|SoundPanel\|qml' /tmp/shell.log | head -20; head -c 1500 /tmp/kwin.log; echo; tail -3 /tmp/shell.log; tail -5 /tmp/d | cut -c1-200; kwin_wayland --help | grep -i -A1 'x11\|virtual\|width'; ls /tmp/desk
for n in desk1 desk2; do [ -f /tmp/$n.png ] && magick /tmp/$n.png -quality 80 /tmp/$n.jpg && echo "PIC $n $(base64 -w0 /tmp/$n.jpg)"; done
exit $bad
