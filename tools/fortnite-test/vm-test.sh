#!/usr/bin/env bash
# Fortnite mode in a virtual PC with a TPM, an IOMMU and real Secure Boot (Microsoft's keys): turned on, started both ways,
# turned off. Usage (root, /dev/kvm): vm-test.sh <folder> [nvidia]   nvidia: the package for NVIDIA cards (there is no real card)     SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
repo="$(cd "$(dirname "$0")/../.." && pwd)"; kind="${2:-}"; pack="floppaos-fortnite${kind:+-${kind}}"; mkdir -p "$1"; cd "$1"; echo "${pack}" > pack
say() { echo; echo "== $*"; }
bad=0; check() { local t="$1"; shift; if "$@" > out 2>&1; then echo "ok    $t"; else echo "FAIL  $t"; tail -5 out; bad=1; fi; }
[ -f key ] || ssh-keygen -q -t ed25519 -N '' -f key

say "Disk"
truncate -s 14G disk.raw
sgdisk -n1:1MiB:+100MiB -t1:ef00 -n2:0:0 -t2:8300 disk.raw >/dev/null
loop="$(losetup -Pf --show disk.raw)"; mkfs.fat -F32 "${loop}p1" >/dev/null; mkfs.ext4 -q "${loop}p2"
mkdir -p r; mount "${loop}p2" r; mkdir -p r/boot/efi; mount "${loop}p1" r/boot/efi
cat > setup.sh <<'S'
set -euo pipefail
pack=$(cat /w/pack); more=; [ $pack = floppaos-fortnite ] || more="nvidia-utils python"
pacman -Syu --noconfirm --needed arch-install-scripts base-devel git rust python >/dev/null
pacstrap -c /r base linux mkinitcpio grub efibootmgr openssh amd-ucode mokutil $more > /w/pacstrap.log 2>&1 || { tail -30 /w/pacstrap.log; exit 1; }
u() { blkid -p -o value -s UUID "$(findmnt -no SOURCE "$1")"; }
printf 'UUID=%s / ext4 rw,relatime 0 1\nUUID=%s /boot/efi vfat rw,relatime,umask=0077 0 2\n' "$(u /r)" "$(u /r/boot/efi)" > /r/etc/fstab
echo floppa > /r/etc/hostname; grep -v '^NoExtract' /etc/pacman.conf > /r/etc/pacman.conf   # the container leaves it out
printf 'GRUB_TIMEOUT=2\nGRUB_CMDLINE_LINUX_DEFAULT="console=ttyS0 iommu=pt"\nGRUB_TERMINAL="serial console"\nGRUB_SERIAL_COMMAND="serial"\nGRUB_DISTRIBUTOR=FloppaOS\nGRUB_DEFAULT=0\n' > /r/etc/default/grub
printf '[Match]\nName=en*\n[Network]\nDHCP=yes\n' > /r/etc/systemd/network/a.network
arch-chroot /r systemctl enable -q sshd systemd-networkd
install -Dm600 /w/key.pub /r/root/.ssh/authorized_keys
useradd -m b; cp -r /repo /home/b/repo; chown -R b /home/b; git config --system --add safe.directory '*'
for n in floppaos-shim floppaos-setup $pack; do
  (cd /home/b/repo/packages/$n && sudo -u b makepkg --nodeps --noconfirm > /w/$n.log 2>&1 || { tail -20 /w/$n.log; exit 1; }); ls -la /home/b/repo/packages/$n/*.pkg.tar.zst
done
pacman --root /r -Udd --noconfirm /home/b/repo/packages/{floppaos-shim,floppaos-setup,$pack}/*.pkg.tar.zst | tail -5
arch-chroot /r systemctl disable -q floppaos-chosen-apps floppaos-nvidia || true
arch-chroot /r grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=FloppaOS --no-nvram
mkdir -p /r/boot/efi/EFI/BOOT; cp /r/boot/efi/EFI/FloppaOS/grubx64.efi /r/boot/efi/EFI/BOOT/BOOTX64.EFI
arch-chroot /r grub-mkconfig -o /boot/grub/grub.cfg 2>&1 | tail -4; grep -E '^\s*(linux|initrd)' /r/boot/grub/grub.cfg | head -2
S
docker run --rm --privileged -v /dev:/dev -v "$PWD/r:/r:rshared" -v "$PWD:/w" -v "${repo}:/repo:ro" archlinux:base-devel bash /w/setup.sh
umount -R r; losetup -d "${loop}"
cp /usr/share/OVMF/OVMF_VARS_4M.fd vars.fd

up() {
  mkdir -p tpm; swtpm socket --tpm2 --tpmstate dir=tpm --ctrl type=unixio,path=tpm.sock --daemon
  qemu-system-x86_64 -machine q35,smm=on,kernel-irqchip=split -accel kvm -cpu host -smp 4 -m 4096 -device intel-iommu,intremap=on \
    -global driver=cfi.pflash01,property=secure,value=on -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.secboot.fd \
    -drive if=pflash,format=raw,file=vars.fd -drive file=disk.raw,format=raw,if=none,id=d -device nvme,drive=d,serial=floppa \
    -chardev socket,id=c,path=tpm.sock -tpmdev emulator,id=t,chardev=c -device tpm-crb,tpmdev=t \
    -display none -serial "file:serial-$1.log" -nic user,model=virtio-net-pci,hostfwd=tcp::2222-:22 & pid=$!
}
vm() { ssh -q -i key -p 2222 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=4 root@127.0.0.1 "$@"; }
ready() { for _ in $(seq 1 75); do vm true 2>/dev/null && return 0; sleep 2; done; echo "The virtual PC does not answer"; tr '\r' '\n' < "$(ls -t serial-*.log | head -1)" | tail -60; exit 1; }
off() { vm systemctl poweroff || true; wait "${pid}" || true; }
is() { vm /usr/lib/floppaos/fortnite status | python3 -c 'import json,sys; s=json.load(sys.stdin); print(s); sys.exit(not all(bool(s[a.lstrip("!")]) != a.startswith("!") for a in sys.argv[1:]))' "$@"; }

say "Normal start, then turning it on"
up 1; ready; check "a TPM, an IOMMU, no Secure Boot" is uefi tpm iommu '!secure_boot' '!on' installed
check "turning it on" vm /usr/lib/floppaos/fortnite on; vm 'cat /boot/efi/EFI/FloppaOSFortnite/grub.cfg; ls -la /boot/efi/EFI/FloppaOSFortnite /boot/floppaos-fortnite; efibootmgr; df -h /boot/efi'
check "it is on, without an error" is on '!error' '!running'
check "a second time changes nothing" vm '/usr/lib/floppaos/fortnite on && [ $(efibootmgr | grep -c "FloppaOS Fortnite") = 1 ]'
arch="$(vm uname -r)"; off

say "Secure Boot off: the normal FloppaOS through the new entry"
up 2; ready
check "started by the new entry" vm 'n=$(efibootmgr | sed -n "s/^BootCurrent: //p"); efibootmgr | grep "^Boot$n.*FloppaOS Fortnite"'
check "the normal kernel, not Fortnite mode" is '!running' '!secure_boot'; check "the same kernel as before (${arch})" [ "$(vm uname -r)" = "${arch}" ]
off

say "Secure Boot on"
virt-fw-vars --inplace vars.fd --enroll-redhat --secure-boot >/dev/null 2>&1; virt-fw-vars -i vars.fd --print 2>/dev/null | grep -E '^(SecureBootEnable|PK|db)' || true
up 3; ready
check "everything the anti-cheat wants" is running secure_boot tpm iommu lockdown kexec_off bpf '!own_key' '!other_keys' '!error'
if [ -z "${kind}" ]; then check "Fedora's kernel" vm 'uname -r | grep fc'
else
  check "Ubuntu's kernel" vm 'uname -r | grep generic'
  check "its driver parts lie over the installed ones" vm 'v=$(modinfo -F version nvidia) && readlink /usr/lib/libGLX_nvidia.so.0 | grep "$v" && ldconfig -p | head -1 && ldconfig -p | grep "libnvidia-glcore.so.$v"'
  check "the libraries can be loaded" vm 'python3 -c "import ctypes; ctypes.CDLL(\"libnvidia-ml.so.1\"); ctypes.CDLL(\"libnvidia-glcore.so.$(modinfo -F version nvidia)\")"'
  check "NVIDIA's module passes the signature check" vm 'modinfo -F signer nvidia | grep Canonical; modprobe nvidia; dmesg | grep -iE "nvidia|NVRM" | tail -5; dmesg | grep -i "No NVIDIA GPU found" && ! dmesg | grep -iE "key was rejected|unsigned module|tainting kernel.*signature"'
  check "the firmware is where this kernel looks" vm 'ls -la /usr/lib/firmware/$(uname -r)/nvidia/$(modinfo -F version nvidia)/gsp_ga10x.bin'
  check "updates wait for the normal FloppaOS" vm '! touch /usr/lib/x 2>/dev/null; /usr/lib/floppaos/update-system; tail -1 /run/floppaos-update.log | grep "normal FloppaOS"'
fi
check "the kernel says so itself" vm 'dmesg | grep -i "locked down" && ! dmesg | grep -i "loading out-of-tree" | grep -v "nvidia:"'
check "the TPM has a record of the start" vm '[ "$(wc -c < /sys/kernel/security/tpm0/binary_bios_measurements)" -gt 10000 ]'
check "the IOMMU translates" vm 'dmesg | grep -iE "iommu.*(default domain type: Translated)"'
check "modules load (controllers, Windows timing)" vm 'modprobe ntsync && modprobe xpad && modprobe hid-playstation && modprobe amdgpu && ls -la /dev/ntsync'
check "nothing failed" vm '[ -z "$(systemctl --failed --plain --no-legend | tee /dev/stderr)" ]'
check "turning it off is refused now" vm '! /usr/lib/floppaos/fortnite off'
off

say "Secure Boot off again, turning it off"
cp vars.fd on.fd; virt-fw-vars -i on.fd -o vars.fd --delete PK --delete KEK --delete db --delete SecureBootEnable >/dev/null 2>&1
up 4; ready; check "normal again" is '!running' '!secure_boot' on
[ -z "${kind}" ] || check "the installed driver parts are back" vm 'v=$(pacman -Q nvidia-utils | sed "s/.* //; s/-.*//"); echo "installed: $v"; findmnt /usr/lib; readlink /usr/lib/libGLX_nvidia.so.0; ldconfig -p | grep libnvidia-glcore; ! findmnt /usr/lib && readlink /usr/lib/libGLX_nvidia.so.0 | grep -x "libGLX_nvidia.so.$v" && ldconfig -p | grep "libnvidia-glcore.so.$v"'
check "turning it off" vm /usr/lib/floppaos/fortnite off
check "nothing is left" vm '! efibootmgr | grep Fortnite && [ ! -e /boot/floppaos-fortnite ] && [ ! -e /boot/efi/EFI/FloppaOSFortnite ] && [ ! -e /usr/lib/floppaos-fortnite ] && [ ! -e /boot/efi/EFI/ubuntu ]'
off; up 5; ready; check "the normal start still works" [ "$(vm uname -r)" = "${arch}" ]; off
exit "${bad}"
