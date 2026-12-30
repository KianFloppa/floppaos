#!/bin/bash
# The Mouse page's program (packages/floppaos-mouse/logitech.rs) with a pretend Logitech receiver and mouse that the kernel takes for real ones
# (uhid): find it, DPI, polling rate, asleep, off and on, unplugged. In a small virtual PC. Needs docker and qemu.  SPDX-License-Identifier: GPL-3.0-or-later
set -uo pipefail; cd "$(dirname "$0")/../.."; O=${1:-/tmp/mouselab-out}; mkdir -p "$O"
docker run --rm -v "$PWD:/repo:ro" -v "$O:/out" archlinux:base-devel bash -c 'pacman -Syu --noconfirm >/dev/null 2>&1; bash /repo/tools/mouselab/make.sh /repo /out' || exit 1
kvm=(-cpu max); [ ! -w /dev/kvm ] || kvm=(-enable-kvm -cpu host)
timeout 600 qemu-system-x86_64 "${kvm[@]}" -m 1200 -smp 2 -nographic -no-reboot -nic none -kernel "$O/vmlinuz" -initrd "$O/initrd" -append "console=ttyS0 quiet loglevel=3 panic=-1 rdinit=/init" </dev/null | tr -d '\r' | tee "$O/log"
grep -q '^LAB ENDS 0' "$O/log"
