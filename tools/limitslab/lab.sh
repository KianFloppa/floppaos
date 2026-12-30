#!/bin/bash
# Starts a real Chromium many times through app-limits and counts how often its tabs really get their groups. In a container with
# systemd, as in quick-test.sh. Usage: tools/limitslab/lab.sh STARTS NAME=app-limits.rs ...   SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
cd "$(dirname "$0")/../.."; starts=$1; shift
trap 'docker rm -f limits >/dev/null 2>&1 || true' EXIT
docker run -d --name limits --privileged --cgroupns=private --shm-size=1g --tmpfs /run --tmpfs /tmp:exec -v "$PWD:/repo:ro" -e container=docker archlinux:base-devel /usr/lib/systemd/systemd >/dev/null
in_it() { docker exec -i limits bash -c "$1"; }
in_it 'pacman -Syu --noconfirm --needed rust chromium xorg-server-xvfb python dbus >/dev/null 2>&1; useradd -m b; mkdir -p /opt /lab; cp -r /usr/lib/chromium /opt/floppa-browser; ls /opt/floppa-browser | head -40; pacman -Q chromium systemd'
names=''
for n in "$@"; do in_it "rustc --edition 2024 -O -o /lab/${n%%=*} /repo/${n#*=}"; names+=" ${n%%=*}"; done
in_it 'echo $$ > /sys/fs/cgroup/init.scope/cgroup.procs; echo "+cpu +memory +pids" > /sys/fs/cgroup/cgroup.subtree_control; loginctl enable-linger b; sleep 3; cat /sys/fs/cgroup/user.slice/user-$(id -u b).slice/user@$(id -u b).service/cgroup.controllers'
in_it "runuser -u b -- env HOME=/home/b XDG_RUNTIME_DIR=/run/user/\$(id -u b) DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/\$(id -u b)/bus systemd-run --user --pipe --wait --quiet -E HOME=/home/b bash /repo/tools/limitslab/inside.sh $starts $names"
