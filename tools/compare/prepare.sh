#!/usr/bin/env bash
# Puts the helper (agent.sh) into an installed system that is not running; the same for both. For FloppaOS it also takes away the
# stand-in Windows of install-test.sh, so that both are the only system of their PC.
# Usage (root): prepare.sh <disk.raw> <number of the system's partition> [number of the EFI partition with Windows]
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)" m="$(mktemp -d)"
loop="$(losetup -Pf --show "$1")"; trap 'umount -q "$m" || true; losetup -d "${loop}"; rmdir "$m"' EXIT
mount "${loop}p$2" "$m"
install -Dm755 "${here}/agent.sh" "$m/usr/local/lib/compare-agent"
printf '[Unit]\nDescription=Comparison helper\n[Service]\nExecStart=/usr/local/lib/compare-agent\nRestart=always\n[Install]\nWantedBy=multi-user.target\n' > "$m/etc/systemd/system/compare-agent.service"
mkdir -p "$m/etc/systemd/system/multi-user.target.wants"
ln -sf ../compare-agent.service "$m/etc/systemd/system/multi-user.target.wants/compare-agent.service"
umount "$m"
if [ -n "${3:-}" ]; then mount "${loop}p$3" "$m"; rm -rf "$m/EFI/Microsoft" "$m/EFI/Boot"; fi
