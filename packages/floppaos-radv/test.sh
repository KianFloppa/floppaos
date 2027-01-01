#!/bin/sh
# When is our driver used? SPDX-License-Identifier: GPL-3.0-or-later
set -eu; cd "$(dirname "$0")"; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; export ROOT="$T"
d=$T/usr/lib/floppaos/radv; to=$T/usr/lib/glibc-hwcaps/x86-64-v3/libvulkan_radeon.so; mkdir -p "$d"; cp "$(readlink -f /proc/$$/exe)" "$d/libvulkan_radeon.so"; echo 1:26.3.3-1 > "$d/made-for"
printf '#!/bin/sh\necho "$1 $(cat %s/has)"\n' "$T" > "$T/q"; chmod +x "$T/q"; export QUERY="$T/q"
is() { if [ -L "$to" ]; then now=ours; else now=arch; fi; [ "$now" = "$2" ] && echo "ok $1" || { echo "FAIL $1: $now"; exit 1; }; }
echo 1:26.3.3-1 > "$T/has"; sh choose; is "the same version: ours" ours
echo 1:26.3.4-1 > "$T/has"; sh choose; is "Arch is newer: Arch's" arch
echo 1:26.3.3-1 > "$T/has"; sh choose; echo 1:26.3.3-2 > "$T/has"; sh choose; is "Arch built it again: Arch's" arch
echo 1:26.3.3-1 > "$T/has"; sh choose; sh choose off; is "uninstalled: Arch's" arch
echo "libnothere" > "$d/made-for"; sh choose; is "made for something else: Arch's" arch
