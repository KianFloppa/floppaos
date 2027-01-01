#!/usr/bin/env bash
# Installs Arch Linux with KDE Plasma in a virtual PC the way a person does it: Arch's own live stick, started, and on it
# Arch's own guided installer (archinstall) with the answers in arch.json. Result: disk.raw and vars.fd in the folder.
# Usage (root, needs /dev/kvm): arch.sh <archlinux.iso> <empty folder>
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
iso="$(realpath "$1")" here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$2/web"; cd "$2"
truncate -s 32G disk.raw; cp /usr/share/OVMF/OVMF_VARS_4M.fd vars.fd
uuid="$(bsdtar -tf "${iso}" | sed -n 's|^boot/\(.*\)\.uuid$|\1|p' | head -1)"; [ -n "${uuid}" ] || { echo "This is not Arch's stick"; exit 1; }
bsdtar -xf "${iso}" arch/boot/x86_64/vmlinuz-linux arch/boot/x86_64/initramfs-linux.img
cp "${here}/arch.json" web/config.json
# the same user and password as in install-test.sh: a test PC that is thrown away
printf '{"users": [{"username": "tester", "sudo": true, "enc_password": "%s"}]}' "$(openssl passwd -6 testtest1)" > web/users.json
# Arch's stick runs a script that its start line names (archiso, README.bootparams)
cat > web/go.sh <<'G'
#!/bin/bash
exec > /dev/ttyS0 2>&1
for f in config users; do curl -fsS "http://10.0.2.2:8123/$f.json" -o "/root/$f.json"; done
pacman -Q archinstall
TERM=dumb archinstall --config /root/config.json --creds /root/users.json --silent < /dev/null; echo "archinstall ended with $?"
tail -n 60 /var/log/archinstall/install.log; grep -h 'pacman\b.*-S\|Installing packages' /var/log/archinstall/*.log | tail -n 40
umount -R /mnt; sync; poweroff
G
python3 -m http.server 8123 --bind 127.0.0.1 --directory web > /dev/null 2>&1 & web=$!; trap 'kill ${web}' EXIT
timeout 2400 qemu-system-x86_64 -machine q35 -accel kvm -cpu host -smp 4 -m 8192 \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd -drive if=pflash,format=raw,file=vars.fd \
  -drive file=disk.raw,format=raw,if=none,id=d,cache=unsafe,discard=unmap -device nvme,drive=d,serial=floppa \
  -drive file="${iso}",format=raw,if=none,id=stick,readonly=on -device qemu-xhci -device usb-storage,drive=stick \
  -kernel arch/boot/x86_64/vmlinuz-linux -initrd arch/boot/x86_64/initramfs-linux.img \
  -append "archisobasedir=arch archisosearchuuid=${uuid} script=http://10.0.2.2:8123/go.sh" \
  -vga std -display none -serial file:install.log -nic user,model=virtio-net-pci || { tail -n 40 install.log; exit 1; }
tr -d '\r' < install.log | tail -n 45
grep -q 'archinstall ended with 0' install.log || { echo "The installation failed"; exit 1; }
