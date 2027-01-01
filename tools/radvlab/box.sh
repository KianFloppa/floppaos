#!/bin/bash
# Steam starts games in a container of its own and brings the PC's graphics driver in. Does it take the one for newer processors, which lies in
# /usr/lib/glibc-hwcaps/x86-64-v3, or always the normal one? In an archlinux container. SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail; cd /tmp
pacman -Syu --noconfirm --needed vulkan-radeon vulkan-icd-loader vulkan-tools bubblewrap python diffutils file >/dev/null 2>&1
d=/usr/lib/glibc-hwcaps/x86-64-v3; mkdir -p $d; cp /usr/lib/libvulkan_radeon.so $d/; printf OURS >> $d/libvulkan_radeon.so; ldconfig
echo "== the PC itself"; ldconfig -p | grep radeon; LD_DEBUG=libs vulkaninfo --summary 2>&1 | grep -m3 -E 'calling init:.*radeon|trying file=.*radeon' || true
useradd -m b
for r in "steamrt3 SteamLinuxRuntime_sniper" "steamrt4 SteamLinuxRuntime_4"; do set -- $r; echo "== $2"
  base="https://repo.steampowered.com/$1/images/latest-container-runtime-public-beta"; curl -fsSL "$base/" | grep -oE 'href="[^"]+"' | head -40 | tr '\n' ' ' || true; echo
  curl -fsSL --retry 3 -o rt.tar.xz "$base/$2.tar.xz" || { echo "not there"; continue; }
  rm -rf /home/b/rt; mkdir /home/b/rt; tar xJf rt.tar.xz -C /home/b/rt; chown -R b /home/b/rt; cd /home/b/rt/"$2"
  cat > /home/b/in.sh <<'I'
for f in $(find /usr/lib/pressure-vessel/overrides -name 'libvulkan_radeon*' 2>/dev/null); do echo "$f -> $(readlink -f "$f") ends with: $(tail -c4 "$(readlink -f "$f")" | tr -cd 'A-Z')"; done
cat ${VK_DRIVER_FILES//:/ } 2>/dev/null | grep library_path; echo "VK_DRIVER_FILES=$VK_DRIVER_FILES"
I
  runuser -u b -- env HOME=/home/b XDG_RUNTIME_DIR=/home/b PRESSURE_VESSEL_VERBOSE=0 ./_v2-entry-point --verb=waitforexitandrun -- sh /home/b/in.sh 2>&1 | tail -30
  echo "-- with the driver named in a file of ours"
  mkdir -p /usr/lib/floppaos/radv; cp $d/libvulkan_radeon.so /usr/lib/floppaos/radv/; sed 's#"library_path": *"[^"]*"#"library_path": "/usr/lib/floppaos/radv/libvulkan_radeon.so"#' /usr/share/vulkan/icd.d/radeon_icd*.json > /usr/lib/floppaos/radv/icd.json
  runuser -u b -- env HOME=/home/b XDG_RUNTIME_DIR=/home/b VK_DRIVER_FILES=/usr/lib/floppaos/radv/icd.json ./_v2-entry-point --verb=waitforexitandrun -- sh /home/b/in.sh 2>&1 | tail -30; cd /tmp
done
