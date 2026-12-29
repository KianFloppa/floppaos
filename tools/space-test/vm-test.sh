#!/usr/bin/env bash
# Tests "More space for FloppaOS" (packages/floppaos-setup/space) in a virtual PC with real restarts, on a Windows drive
# that a real Windows made. Usage (root, /dev/kvm): vm-test.sh <ntfs partition image> <folder> <secureboot: yes|no>
# Leaves <folder>/windows.img (the smaller Windows drive) for a real Windows to check.
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
ntfs="$(realpath "$1")" repo="$(cd "$(dirname "$0")/../.." && pwd)" sb="$3"
mkdir -p "$2"; cd "$2"
say() { echo; echo "== $*"; }
bad=0; check() { local t="$1"; shift; if "$@"; then echo "ok    $t"; else echo "FAIL  $t"; bad=1; fi; }
winsize=$(stat -c %s "${ntfs}")
[ -f key ] || ssh-keygen -q -t ed25519 -N '' -f key

say "Disk: EFI, reserved, Windows, installer, FloppaOS, recovery"
truncate -s $((winsize + 14 * 1024 * 1024 * 1024)) disk.raw
sgdisk -n1:1MiB:+100MiB -t1:ef00 -n2:0:+16MiB -t2:0c01 -n3:0:+$((winsize / 1024))KiB -t3:0700 -n4:0:+512MiB -t4:0700 \
  -n5:0:+10GiB -t5:8300 -c5:FloppaOS -n6:0:+500MiB -t6:2700 disk.raw >/dev/null
loop="$(losetup -Pf --show disk.raw)"
mkfs.fat -F32 "${loop}p1" >/dev/null; mkfs.fat -F32 -n FLOPPASETUP "${loop}p4" >/dev/null; mkntfs -q -Q -L Recovery "${loop}p6"
dd if="${ntfs}" of="${loop}p3" bs=4M conv=sparse status=none
mkfs.ext4 -q -L FloppaOS "${loop}p5"
sha256sum < "${loop}p6" > recovery.sum
mkdir -p r; mount "${loop}p5" r; mkdir -p r/boot/efi; mount "${loop}p1" r/boot/efi
cat > setup.sh <<'S'
set -euo pipefail
sb="$1"
pacman -Syu --noconfirm --needed arch-install-scripts base-devel >/dev/null
extra=(); [ "$sb" = no ] || extra=(sbsigntools mokutil openssl)
pacstrap -c /r base linux mkinitcpio grub efibootmgr os-prober openssh rsync ntfsprogs python udisks2 sudo "${extra[@]}" > /w/pacstrap.log 2>&1 || { tail -30 /w/pacstrap.log; exit 1; }
printf 'UUID=%s / ext4 rw,relatime 0 1\nUUID=%s /boot/efi vfat rw,relatime,umask=0077 0 2\n' "$(blkid -p -o value -s UUID "$(findmnt -no SOURCE /r)")" "$(blkid -p -o value -s UUID "$(findmnt -no SOURCE /r/boot/efi)")" > /r/etc/fstab; cat /r/etc/fstab
echo floppa > /r/etc/hostname; echo 'NAME="FloppaOS"
PRETTY_NAME="FloppaOS"
ID=floppaos
ID_LIKE=arch' > /r/etc/os-release
printf 'GRUB_DISABLE_OS_PROBER=false\nGRUB_TIMEOUT=3\nGRUB_CMDLINE_LINUX_DEFAULT="console=ttyS0"\nGRUB_TERMINAL="serial console"\nGRUB_SERIAL_COMMAND="serial"\nGRUB_DISTRIBUTOR=FloppaOS\nGRUB_DEFAULT=0\n' > /r/etc/default/grub
printf '[Match]\nName=en*\n[Network]\nDHCP=yes\n' > /r/etc/systemd/network/a.network
arch-chroot /r systemctl enable -q sshd systemd-networkd
install -Dm600 /w/key.pub /r/root/.ssh/authorized_keys
p=/repo/packages/floppaos-setup
install -Dm755 -t /r/usr/lib/floppaos /repo/bin/space /repo/bin/windows-folders
[ ! -e /repo/bin/old ] || cp -r /repo/bin/old /r/old
gcc -O2 -shared -fPIC -o /r/usr/lib/floppaos/rehearsal.so $p/rehearsal.c -ldl
install -Dm644 $p/floppaos-space.service /r/usr/lib/systemd/system/floppaos-space.service
mkdir -p /r/usr/lib/systemd/system/system-update.target.wants
ln -s ../floppaos-space.service /r/usr/lib/systemd/system/system-update.target.wants/
# things a plain copy could get wrong
mkdir -p /r/home/kian; cd /r/home/kian
head -c 1200M /dev/urandom > big.bin; ln big.bin hard.bin; ln -s big.bin soft; truncate -s 3G sparse.img
echo hi > acl; setfacl -m u:33:r acl; setfattr -n user.note -v floppa acl; chown 1000:1000 acl
useradd -m b; cp -r /repo /home/b/repo; chown -R b /home/b
pacman -S --noconfirm --needed libgcrypt util-linux >/dev/null
(cd /home/b/repo/packages/floppa-ntfsresize && sudo -u b makepkg --nodeps --noconfirm >/dev/null 2>&1; pacman --root /r -Udd --noconfirm ./*.pkg.tar.zst)
ls -la /r/usr/lib/floppaos/ntfsresize
if [ "$sb" = yes ]; then
  for n in floppaos-shim floppaos-secureboot; do (cd /home/b/repo/packages/$n && sudo -u b makepkg --nodeps --noconfirm >/dev/null 2>&1; cp ./*.pkg.tar.zst /r/root/); done
  pacman --root /r -Udd --noconfirm /r/root/*.pkg.tar.zst
fi
arch-chroot /r grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=FloppaOS --no-nvram --force
mkdir -p /r/boot/efi/EFI/BOOT; cp /r/boot/efi/EFI/FloppaOS/grubx64.efi /r/boot/efi/EFI/BOOT/BOOTX64.EFI
arch-chroot /r grub-mkconfig -o /boot/grub/grub.cfg 2>&1 | tail -4
[ "$sb" = no ] || arch-chroot /r bash -c 'echo 12345678 > /c; floppaos-secureboot setup --code-file /c || true; ls -la /var/lib/floppaos-secureboot /boot/efi/EFI/*'
S
docker run --rm --privileged -v /dev:/dev -v "$PWD/r:/r:rshared" -v "$PWD:/w" -v "${repo}:/repo:ro" archlinux:base-devel bash /w/setup.sh "${sb}"
if [ "${sb}" = yes ]; then cp r/boot/efi/EFI/FloppaOS/shimx64.efi r/boot/efi/EFI/BOOT/BOOTX64.EFI 2>/dev/null || true; cp r/boot/efi/EFI/FloppaOS/grubx64.efi r/boot/efi/EFI/BOOT/ || true; fi
(cd r/home/kian; sha256sum big.bin hard.bin soft sparse.img) > files.sum
umount -R r; losetup -d "${loop}"
cp /usr/share/OVMF/OVMF_VARS_4M.fd vars.fd; cp --sparse=always disk.raw first.raw

up() {
  qemu-system-x86_64 -machine q35 -accel kvm -cpu host -smp 4 -m 4096 -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
    -drive if=pflash,format=raw,file=vars.fd -drive file=disk.raw,format=raw,if=none,id=d,discard=unmap -device nvme,drive=d,serial=floppa \
    -display none -serial "file:serial-$1.log" -monitor unix:mon.sock,server,nowait -nic user,model=virtio-net-pci,hostfwd=tcp::2222-:22 & pid=$!
}
vm() { ssh -q -i key -p 2222 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=4 root@127.0.0.1 "$@"; }
ready() { for _ in $(seq 1 90); do vm true 2>/dev/null && return 0; sleep 2; done; echo "The virtual PC does not answer"; tr '\r' '\n' < "$(ls -t serial-*.log | head -1)" | grep -av 'start job is running' | tail -40; return 1; }
off() { vm systemctl poweroff || true; wait "${pid}" || true; }
cut_at() {  # <log> <text>: pull the plug the moment the text appears
  for _ in $(seq 1 2400); do grep -aqE "$2" "serial-$1.log" && break; sleep 0.05; done; kill_power
}
kill_power() { kill -9 "${pid}"; wait "${pid}" 2>/dev/null || true; }
stage() { vm /usr/lib/floppaos/space status | python3 -c 'import json,sys; d=json.load(sys.stdin); print(d.get("stage"), d.get("error",""), d.get("problem",""))'; }
root() { vm findmnt -nvo SOURCE /; }
reboot_vm() { vm 'sync; systemctl reboot' || true; sleep 8; ready; }
same() { vm 'cd /home/kian && sha256sum -c -' < files.sum >/dev/null; }

say "1. Sizes"
up one; ready; vm /usr/lib/floppaos/space status
if [ -e "${repo}/bin/old" ]; then   # another version next to it: the same answers?
  for what in status clean-list; do check "${what}: the same answer from both" vm "python3 -c 'import json,subprocess as s; a,b=[json.loads(s.run([p,\"${what}\"],capture_output=True,text=True).stdout) for p in (\"/old/space\",\"/usr/lib/floppaos/space\")]; print(a); a==b or print(b); assert a==b'"; done
fi
vm lsblk -o NAME,SIZE,FSTYPE,LABEL,PARTUUID
gb="$(vm /usr/lib/floppaos/space status | python3 -c 'import json,sys; d=json.load(sys.stdin); g=1<<30; print(-(-d["min"]//g)+1)')"
check "too much is refused" bash -c "! ssh -q -i key -p 2222 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null root@127.0.0.1 /usr/lib/floppaos/space start 9999"
check "Windows drive in use is refused" vm 'mkdir -p /w; mount -t ntfs3 /dev/nvme0n1p3 /w; cd /w; ! /usr/lib/floppaos/space start 5; cd /; umount /w 2>/dev/null; true'

say "1b. Personal folders on the Windows drive"
vm 'mkdir -p /run/media/kian/W; mount -t ntfs3 -o uid=1000,gid=1000 /dev/nvme0n1p3 /run/media/kian/W; chown 1000 /run/media/kian'
as_user() { vm "setpriv --reuid 1000 --regid 1000 --clear-groups env USER=kian HOME=/tmp $1"; }
check "Downloads is locked at first (what the user saw)" bash -c '! ssh -q -i key -p 2222 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null root@127.0.0.1 "setpriv --reuid 1000 --regid 1000 --clear-groups rm /run/media/kian/W/Users/kian/Downloads/one.txt 2>/dev/null"'
as_user /usr/lib/floppaos/windows-folders
check "a file in Downloads can be deleted" as_user "rm /run/media/kian/W/Users/kian/Downloads/one.txt"
check "a file in Downloads can go to the trash folder" as_user "mv /run/media/kian/W/Users/kian/Downloads/two.txt /run/media/kian/W/"
check "Program Files is left alone" vm '[ $(($(getfattr --only-values -n system.dos_attrib "/run/media/kian/W/Program Files" | od -An -tu1) & 1)) = 1 ]'
vm umount /run/media/kian/W

if [ -n "${QUICK:-}" ]; then off; mv first.raw disk.raw; cp --sparse=always disk.raw first.raw; else   # QUICK: only the whole way (4)
say "2. Make room (${gb} GB), then undo"
cat > opener.sh <<'O'
# tries to open the Windows drive all the time while it is made smaller
mkdir -p /t; L=/run/floppaos-space.log
until grep -q "^STEP Making Windows smaller" $L 2>/dev/null; do sleep 0.05; done
while ! grep -q "^STEP Making the new space" $L && ! grep -q "^ERROR" $L; do
  echo try >> /root/tries
  if mount -t ntfs3 /dev/nvme0n1p3 /t 2>/dev/null; then echo OPENED > /root/opened; umount /t; fi
done
O
scp -q -i key -P 2222 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null opener.sh root@127.0.0.1:/root/
vm 'rm -f /run/floppaos-space.log; systemd-run -q --unit=opener bash /root/opener.sh'
vm /usr/lib/floppaos/space start "${gb}" || { vm cat /run/floppaos-space.log; exit 1; }
check "nobody can open the Windows drive meanwhile" vm 'test ! -e /root/opened && test -s /root/tries && wc -l < /root/tries'
vm 'grep -E "^(STEP|ERROR)" /run/floppaos-space.log'; check "waits for the restart" test "$(stage)" = "copied  "
vm /usr/lib/floppaos/space undo || { vm cat /run/floppaos-space.log; exit 1; }
check "undo leaves no trace" vm 'test ! -e /system-update -a ! -e /var/lib/floppaos/space.json'
check "undo: Windows has all space up to FloppaOS" vm 'sfdisk -J /dev/nvme0n1 | python3 -c "import json,sys; p={int(x[\"node\"][-1]):x for x in json.load(sys.stdin)[\"partitiontable\"][\"partitions\"]}; assert p[3][\"start\"]+p[3][\"size\"]==p[5][\"start\"]"'
check "undo: starts" reboot_vm
vm ntfsresize --info --force --no-progress-bar /dev/nvme0n1p3 | tail -3
check "a second change right after that, without starting Windows" vm "/usr/lib/floppaos/space start ${gb} && /usr/lib/floppaos/space undo"
vm 'grep -E "^(STEP|ERROR)" /run/floppaos-space.log'
off; mv first.raw disk.raw; cp --sparse=always disk.raw first.raw

say "3. Power cut while moving"
up two; ready; vm /usr/lib/floppaos/space start "${gb}" || { vm cat /run/floppaos-space.log; exit 1; }
vm 'echo changed after the first copy > /home/kian/late; rm /home/kian/acl; dd if=/dev/urandom of=/home/kian/big.bin bs=1M count=1 seek=500 conv=notrunc status=none; cd /home/kian; sha256sum big.bin hard.bin soft sparse.img' > files.sum
cp files.sum files-late.sum; vm 'sync; systemctl reboot' || true
cut_at two "rsync -aHAXS.*--checksum"
check "the power was cut in the middle" bash -c '! grep -aq " moved" serial-two.log'
up three; ready
check "still runs from the old place" test "$(root)" = /dev/nvme0n1p5; echo "$(stage)"
check "files are complete" same
vm /usr/lib/floppaos/space undo || { vm cat /run/floppaos-space.log; exit 1; }

say "3b. Power cut while the start menu is switched"
off; mv first.raw disk.raw; cp --sparse=always disk.raw first.raw
up threea; ready
vm /usr/lib/floppaos/space start "${gb}" || { vm cat /run/floppaos-space.log; exit 1; }
vm 'cd /home/kian; sha256sum big.bin hard.bin soft sparse.img' > files.sum
vm 'sync; systemctl reboot' || true; cut_at threea "grub-install|floppaos-secureboot update"
up threeb; ready; where="$(root)"; echo "starts from ${where}, $(stage)"
check "files are complete" same
if [ "${where}" = /dev/nvme0n1p5 ]; then vm /usr/lib/floppaos/space undo; else vm /usr/lib/floppaos/space finish; fi || { vm cat /run/floppaos-space.log; exit 1; }
check "goes on from there, starts again" reboot_vm; check "files are complete" same
off; mv first.raw disk.raw; cp --sparse=always disk.raw first.raw
(loop="$(losetup -Pf --show disk.raw)"; mount "${loop}p5" r; cd r/home/kian; sha256sum big.bin hard.bin soft sparse.img > ../../../files.sum; cd ../../..; umount r; losetup -d "${loop}")

say "3c. Windows made itself smaller: only the free space is used"
up free; ready
vm 'umount /dev/nvme0n1p3 2>/dev/null; echo y | ntfsresize --force --size 20G /dev/nvme0n1p3 >/dev/null; S=$(sfdisk -J /dev/nvme0n1 | python3 -c "import json,sys; print([p[\"start\"] for p in json.load(sys.stdin)[\"partitiontable\"][\"partitions\"] if p[\"node\"][-2:]==\"p3\"][0])"); echo "start=$S, size=41953281" | sfdisk -q --no-reread --force -N 3 /dev/nvme0n1; partx -u --nr 3 /dev/nvme0n1; sync'   # an odd size on purpose
sum3() { vm 'blockdev --flushbufs /dev/nvme0n1p3; sha256sum < /dev/nvme0n1p3; blockdev --getsize64 /dev/nvme0n1p3'; }
win3="$(sum3)"
vm /usr/lib/floppaos/space start 0 || { vm cat /run/floppaos-space.log; exit 1; }
check "Windows is not touched" test "$(sum3)" = "${win3}"
vm /usr/lib/floppaos/space undo || { vm cat /run/floppaos-space.log; exit 1; }
check "undo leaves Windows alone too" test "$(sum3)" = "${win3}"
vm /usr/lib/floppaos/space start 0 || { vm cat /run/floppaos-space.log; exit 1; }
vm 'cd /home/kian; sha256sum big.bin hard.bin soft sparse.img' > files.sum
vm 'sync; systemctl reboot' || true; sleep 25; ready
check "runs from the new place" bash -c "[ '$(root)' != /dev/nvme0n1p5 ]"
vm /usr/lib/floppaos/space finish || { vm cat /run/floppaos-space.log; exit 1; }
check "FloppaOS has the free space" vm "[ \$(df --output=size -BG / | tail -1 | tr -dc 0-9) -ge 20 ]"
check "files are complete" same; check "Windows is still the same" test "$(sum3)" = "${win3}"
check "starts again" reboot_vm
off; mv first.raw disk.raw; cp --sparse=always disk.raw first.raw
(loop="$(losetup -Pf --show disk.raw)"; mount "${loop}p5" r; cd r/home/kian; sha256sum big.bin hard.bin soft sparse.img > ../../../files.sum; cd ../../..; umount r; losetup -d "${loop}")

fi

say "4. The whole way"
up four; ready; before="$(vm sfdisk -J /dev/nvme0n1)"
vm 'mkdir -p /s; mount /dev/nvme0n1p4 /s'   # the file manager opens the leftover installer drive by itself
check "installer drive in use is refused before any change" vm 'cd /s; ! /usr/lib/floppaos/space start 6 && grep -q FLOPPASETUP /run/floppaos-space.log && ! grep -q "Making Windows smaller" /run/floppaos-space.log'
# there, back and there again without Windows in between; a real Windows checks this drive at the end (space-test.yml)
vm "/usr/lib/floppaos/space start ${gb} && /usr/lib/floppaos/space undo" || { vm cat /run/floppaos-space.log; exit 1; }
before="$(vm sfdisk -J /dev/nvme0n1)"
vm /usr/lib/floppaos/space start "${gb}" || { vm cat /run/floppaos-space.log; exit 1; }
vm 'echo changed after the first copy > /home/kian/late; dd if=/dev/urandom of=/home/kian/big.bin bs=1M count=1 seek=500 conv=notrunc status=none; cd /home/kian; sha256sum big.bin hard.bin soft sparse.img' > files.sum
# a service changes files while FloppaOS moves. "always": the copy can never be the same. "once": a private temporary folder
# and a file disappear right after they were copied (what stopped a real PC on 2026-12-25)
cat > disturb.sh <<'D'
mode=$(cat /etc/disturb); new=/run/floppaos-space/new
[ "$mode" != always ] || while :; do date +%N >> /var/cache/always; sleep 0.02; done
mkdir -p /var/tmp/systemd-private-x-test.service-y/tmp; echo x > /var/cache/once; echo x > /var/tmp/systemd-private-x-test.service-y/tmp/f
until [ -e "$new/var/cache/once" ] && [ -e "$new/var/tmp/systemd-private-x-test.service-y/tmp/f" ]; do sleep 0.02; done
rm -r /var/cache/once /var/tmp/systemd-private-x-test.service-y; echo "disturbed: $new" > /dev/ttyS0
D
scp -q -i key -P 2222 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null disturb.sh root@127.0.0.1:/root/
vm 'printf "[Unit]\nDefaultDependencies=no\nAfter=sysinit.target\nBefore=floppaos-space.service\n[Service]\nExecStart=/usr/bin/bash /root/disturb.sh\n" > /etc/systemd/system/disturb.service
  mkdir -p /etc/systemd/system/system-update.target.wants; ln -s ../disturb.service /etc/systemd/system/system-update.target.wants/; echo always > /etc/disturb'
vm 'sync; systemctl reboot' || true; sleep 25; ready
echo "$(stage)"; check "a copy that is never the same is refused, the old place still runs" bash -c "[ '$(root)' = /dev/nvme0n1p5 ] && [[ '$(stage)' == failed*always* ]]"
vm 'echo once > /etc/disturb; echo changed again > /home/kian/later'
check "try again uses the copy that is there" vm /usr/lib/floppaos/space again; check "waits for the restart" test "$(stage)" = "copied  "
vm 'sync; systemctl reboot' || true; sleep 25; ready
check "files disappeared while it moved" grep -aq "^disturbed: /" serial-four.log
check "changes made between the two tries are there" vm 'grep -q again /home/kian/later && ! test -e /var/cache/once'
tail -c 2500 serial-four.log
check "runs from the new place" test "$(root)" = /dev/nvme0n1p4; echo "$(stage)"
check "files are complete" same
check "changes made after the first copy are there" vm 'grep -q changed /home/kian/late'
check "hard links" vm 'cd /home/kian; [ $(stat -c %i big.bin) = $(stat -c %i hard.bin) ]'
check "sparse files" vm '[ $(stat -c %b /home/kian/sparse.img) -lt 100 ]'
check "ACLs" vm 'getfacl -np /home/kian/acl | grep -q "user:33:r"'
check "attributes" vm 'getfattr -n user.note /home/kian/acl | grep -q floppa'
check "owners" vm '[ $(stat -c %u /home/kian/acl) = 1000 ]'
check "capabilities" vm 'getcap /usr/bin/newuidmap | grep -q setuid'
check "the menu still offers the old copy" vm 'grep -q "on /dev/nvme0n1p5" /boot/grub/grub.cfg'
vm /usr/lib/floppaos/space finish || { vm cat /run/floppaos-space.log; exit 1; }
after="$(vm sfdisk -J /dev/nvme0n1)"; vm lsblk -o NAME,SIZE,FSTYPE,LABEL,PARTUUID; vm df -h /
check "partitions as planned" python3 - "${before}" "${after}" "${gb}" <<'P'
import json, sys
b, a = ({int(p["node"].rsplit("p", 1)[1]): p for p in json.loads(x)["partitiontable"]["partitions"]} for x in sys.argv[1:3])
end = lambda p: p["start"] + p["size"]
assert sorted(a) == [1, 2, 3, 4, 6], sorted(a)
assert all(a[n] == b[n] for n in (1, 2, 6)), "another partition changed"
assert a[3]["start"] == b[3]["start"] and end(a[3]) == a[4]["start"] and end(a[4]) == end(b[5])
assert abs(b[3]["size"] - a[3]["size"] - int(sys.argv[3]) * 2097152) <= 2048
assert a[4]["uuid"] == b[5]["uuid"], "the Windows app would not find FloppaOS"
assert a[3]["uuid"] == b[3]["uuid"]
P
check "FloppaOS has the space" vm "[ \$(df --output=size -BG / | tail -1 | tr -dc 0-9) -ge $((9 + gb)) ]"
check "starts again" reboot_vm; check "from the new place" test "$(root)" = /dev/nvme0n1p4
check "files are complete" same; vm journalctl -b -p err --no-pager | tail -5; echo "$(stage)"
off
loop="$(losetup -Pf --show disk.raw)"
check "FloppaOS's file system has no errors" e2fsck -fn "${loop}p4"
check "the recovery partition is unchanged" bash -c "[ \"\$(sha256sum < ${loop}p6)\" = \"\$(cat recovery.sum)\" ]"
dd if="${loop}p3" of=windows.img bs=4M conv=sparse status=none; losetup -d "${loop}"
exit "${bad}"
