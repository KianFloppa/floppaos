#!/bin/bash
# The Bluetooth panel's program with the real BlueZ and two pretend Bluetooth chips that hear each other: searching, pairing with every kind of
# question, connecting, removing, off and on, a restart of BlueZ, a chip that is pulled out. In a small virtual PC, because the kernels of GitHub's
# runners (and most clouds) have no Bluetooth. Needs docker; /dev/kvm makes it fast, it also works without.
# SPDX-License-Identifier: GPL-3.0-or-later
set -uo pipefail; cd "$(dirname "$0")/../.."; O=${1:-/tmp/btlab-out}
if [ "${2:-}" != ready ]; then
  mkdir -p "$O"
  docker run --rm -v "$PWD:/repo:ro" -v "$O:/out" archlinux:base-devel bash -c 'sed -i "s/--retry 3 --retry-delay 3/--retry 12 --retry-delay 10 --retry-all-errors/" /etc/makepkg.conf; pacman -Syu --noconfirm >/dev/null 2>&1; bash /repo/tools/btlab/make.sh /repo /out' || exit 1
fi
kvm=(-cpu max); [ ! -w /dev/kvm ] || kvm=(-enable-kvm -cpu host)
timeout "${LIMIT:-900}" qemu-system-x86_64 "${kvm[@]}" -m 1800 -smp 2 -nographic -no-reboot -nic none -kernel "$O/vmlinuz" -initrd "$O/initrd" -append "console=ttyS0 quiet loglevel=3 panic=-1 rdinit=/init" </dev/null | tr -d '\r' | tee "$O/log"
grep -q '^LAB ENDS 0' "$O/log"
