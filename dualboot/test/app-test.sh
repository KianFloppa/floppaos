#!/usr/bin/env bash
# Starts a test image in a virtual PC and runs a prepared folder (run.sh) inside its live desktop, with a picture every
# second: for apps that depend on the real desktop, such as the pop-ups of FINALS DATA above a fullscreen window.
# Usage (root, needs /dev/kvm): app-test.sh <iso> <folder with run.sh> <empty folder>
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
iso="$(realpath "$1")" files="$(realpath "$2")" here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$3/shots"; cd "$3"
truncate -s 3G files.raw; mkfs.ext4 -q -L fdtest -d "${files}" files.raw
cp /usr/share/OVMF/OVMF_VARS_4M.fd vars.fd
second=(); [ -z "${SECOND:-}" ] || second=(-device virtio-gpu-pci,id=second,xres=1920,yres=1080)   # SECOND=1: two monitors
qemu-system-x86_64 -machine q35 -accel kvm -cpu host -smp 4 -m 10240 \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd -drive if=pflash,format=raw,file=vars.fd \
  -cdrom "${iso}" -drive file=files.raw,format=raw,if=virtio -device virtio-vga,xres=1920,yres=1080 "${second[@]}" -device qemu-xhci -device usb-tablet \
  -display none -serial file:serial.log -qmp unix:qmp.sock,server,nowait -nic user,model=virtio-net-pci & pid=$!
vm() { python3 "${here}/vm.py" "$@"; }
sleep 3; vm sleep "${WAIT_DESKTOP:-110}"; vm shot shots/000-desktop.png
vm key ctrl-alt-t sleep 8 type "sudo mount /dev/disk/by-label/fdtest /mnt; bash /mnt/run.sh" key ret
# CLICKS="30=1200,790 40=..": at which picture to click where (counted on a screen of 1280 x 800)
for i in $(seq 1 "${SECONDS_TO_WATCH:-110}"); do
  for c in ${CLICKS:-}; do [ "${c%%=*}" != "$i" ] || vm click "${c#*=}"; done
  # RCLICK="40=230,780": right click there; KEYS="44=up 46=ret": keys at a picture
  for c in ${RCLICK:-}; do [ "${c%%=*}" != "$i" ] || vm rclick "${c#*=}"; done
  for c in ${KEYS:-}; do [ "${c%%=*}" != "$i" ] || vm key "${c#*=}"; done
  # HOLD="120=alt-tab:2": at which picture to hold Alt and press Tab twice
  for c in ${HOLD:-}; do [ "${c%%=*}" != "$i" ] || vm hold "${c#*=}:hold-$i.png"; done
  vm shot "shots/$(printf %03d "$i").png" || break
done
vm type "" sleep 1 || true
python3 - <<'P' || true
import json, socket
s = socket.socket(socket.AF_UNIX); s.connect('qmp.sock'); f = s.makefile('rw'); f.readline()
for e in ('qmp_capabilities', 'quit'): f.write(json.dumps({"execute": e}) + "\n"); f.flush(); f.readline()
P
wait "${pid}" || true
mkdir -p m; mount files.raw m; cp m/result.txt m/both-*.png . 2>/dev/null || true; umount m
fdupes -dNq shots >/dev/null 2>&1 || true
cat result.txt
