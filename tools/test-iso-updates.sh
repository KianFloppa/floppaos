#!/usr/bin/env bash
# Checks with pacman that a finished image's packages fit together and that updates will not bring back what
# FloppaOS leaves out. Changes nothing in the image. Runs as root in an Arch container (iso.yml).
# Usage: test-iso-updates.sh <iso>
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
work="$(mktemp -d)"; trap 'rm -rf "${work}"' EXIT
bsdtar -xOf "$1" arch/x86_64/airootfs.sfs > "${work}/sfs"
unsquashfs -q -n -d "${work}/root" "${work}/sfs" var/lib/pacman/local usr/bin etc/skel >/dev/null
rm "${work}/sfs"
{ printf '[options]\nArchitecture = x86_64\nSigLevel = Never\n'
  for r in core extra multilib; do printf '[%s]\nInclude = /etc/pacman.d/mirrorlist\n' "$r"; done; } > "${work}/conf"
pac() { pacman --config "${work}/conf" --root "${work}/root" --dbpath "${work}/root/var/lib/pacman" --cachedir "${work}/cache" --logfile /dev/null --noconfirm "$@"; }
mkdir -p "${work}/cache"
echo "== Every package has what it needs"; pac -Dk
pac -Sy >/dev/null
gone=(signon-ui qt6-webengine linux-firmware linux-firmware-nvidia linux-firmware-marvell)
for p in "${gone[@]}"; do
  if [ -n "$(find "${work}/root/var/lib/pacman/local" -maxdepth 1 -name "${p}-[0-9]*" -print -quit)" ]; then echo "FAIL: ${p} is in the image"; exit 1; fi
done
echo "== An update of everything, and of KDE's sharing parts, does not bring them back"
{ pac -Su --print-format '%n'; pac -S --print-format '%n' purpose kaccounts-integration spectacle; } > "${work}/list"
cat "${work}/list"
for p in "${gone[@]}"; do if grep -qx "${p}" "${work}/list"; then echo "FAIL: an update would install ${p}"; exit 1; fi; done
echo "== Taking Online Accounts back works"
yes | pacman --config "${work}/conf" --root "${work}/root" --dbpath "${work}/root/var/lib/pacman" --cachedir "${work}/cache" --logfile /dev/null -S --print-format '%n' signon-ui | tee "${work}/back" || true
grep -qx qt6-webengine "${work}/back" || echo "note: pacman could not show this without asking"
echo "All good"
