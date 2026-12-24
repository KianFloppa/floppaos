#!/usr/bin/env bash
# Installs FloppaOS next to a stand-in Windows in a virtual PC, the way the Windows app starts it: installer
# partition on the PC's own disk, UEFI entry used once through BootNext. Clicks through the installer, then checks
# that Windows' partitions are unchanged and that both systems start. Screenshots land in <folder>/shots.
# APPS=1 also ticks two optional apps and checks, with internet, that the first start installs them (images from 0.1.6 on).
# RESTART=1 tests "Restart into Windows" and "Restart to the boot menu" (packages/floppaos-setup/restart-into).
# MEASURE=1 measures an idle desktop: startup time, memory and processes (own programs and the system's).
# SECUREBOOT=1 ticks Secure Boot, checks the files and ends before the first start.
# Usage (root, needs /dev/kvm): install-test.sh <iso> <payload helper (cargo build --example payload)> <empty folder>
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
iso="$(realpath "$1")" payload="$(realpath "$2")" here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$3/shots"; cd "$3"
LIVE=11111111-2222-4333-8444-555555555555 ROOT=aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee ESP=99999999-8888-4777-8666-555555555555
vm() { python3 "${here}/vm.py" "$@"; }
shot() { vm shot "shots/$1.png"; }
say() { echo "== $*"; }

say "Disk: EFI, reserved, Windows, installer, FloppaOS, recovery"
truncate -s 60G disk.raw
sgdisk -n1:1MiB:+100MiB -t1:ef00 -u1:$ESP -n2:0:+16MiB -t2:0c01 -n3:0:+8GiB -t3:0700 -n4:0:+3584MiB -t4:0700 -u4:$LIVE \
  -n5:0:+30GiB -t5:8300 -u5:$ROOT -n6:0:+750MiB -t6:2700 disk.raw >/dev/null
loop="$(losetup -Pf --show disk.raw)"
mkfs.fat -F32 -n SYSTEM "${loop}p1" >/dev/null; mkntfs -Q -L Windows "${loop}p3" >/dev/null
mkfs.fat -F32 -n FLOPPASETUP "${loop}p4" >/dev/null; mkntfs -Q -L Recovery "${loop}p6" >/dev/null
mkdir -p m; mount "${loop}p1" m; mkdir -p m/EFI/Microsoft/Boot m/EFI/Boot
bsdtar -xOf "${iso}" shellx64.efi > shell.efi
cp shell.efi m/EFI/Microsoft/Boot/bootmgfw.efi; cp shell.efi m/EFI/Boot/bootx64.efi; echo x > m/EFI/Microsoft/Boot/BCD; umount m
head -c 200M /dev/urandom > data.bin; ntfscp "${loop}p3" data.bin data.bin >/dev/null
sgdisk_of() { sgdisk -i "$1" disk.raw | awk "/$2 sector/{print \$3}"; }
first="$(sgdisk_of 4 First)" last="$(sgdisk_of 4 Last)"
mount "${loop}p4" m
"${payload}" "${iso}" m $LIVE $ROOT "$(blockdev --getsize64 "${loop}p5")" $ESP 4 "${first}" $((last - first + 1)) option.bin
umount m
state() { for p in 2 3 6; do sha256sum < "${loop}p$p"; done; sgdisk -p disk.raw | tail -n +6; for p in 1 2 3 4 5 6; do sgdisk -i $p disk.raw; done; }
sync; state > before.txt
losetup -d "${loop}"
python3 - <<'P'
import json
g = "8be4df61-93ca-11d2-aa0d-00e098032b8c"
option = open("option.bin", "rb").read().hex()
json.dump({"version": 2, "variables": [{"name": "Boot0009", "guid": g, "attr": 7, "data": option},
                                       {"name": "BootNext", "guid": g, "attr": 7, "data": "0900"}]}, open("vars.json", "w"))
P
virt-fw-vars -i /usr/share/OVMF/OVMF_VARS_4M.fd --set-json vars.json -o vars.fd >/dev/null

start() {
  export TZ=Europe/Berlin  # Windows PCs keep local time in the clock
  qemu-system-x86_64 -machine q35 -accel kvm -cpu host -smp 4 -m 8192 \
    -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd -drive if=pflash,format=raw,file=vars.fd \
    -drive file=disk.raw,format=raw,if=none,id=d,cache=unsafe,discard=unmap -device nvme,drive=d,serial=floppa \
    -vga std -device qemu-xhci -device usb-tablet -display none -serial "file:serial-$1.log" \
    -qmp unix:qmp.sock,server,nowait -nic "${nic:-none}" -rtc base=localtime & pid=$!
  sleep 3
}
stop() { vm cmd quit >/dev/null 2>&1 || true; wait "${pid}" || true; }

say "Installer"
start install; N="click 1003,699"
vm sleep "${WAIT_DESKTOP:-100}"; shot 01-welcome; vm window find
vm $N sleep 4; shot 02-before
vm $N sleep 6; shot 03-location
vm $N sleep 4; shot 04-keyboard
vm $N sleep 4 click 424,153 type tester sleep 2 click 424,357 type testtest1 click 630,357 type testtest1 sleep 2; shot 05-user
vm $N sleep 4; shot 05-apps
[ -z "${APPS:-}" ] || { vm click 342,393 click 342,439 sleep 1; shot 05-apps-ticked; }  # FINALS DATA and LACT
vm $N sleep 4; shot 06-secureboot
[ -z "${SECUREBOOT:-}" ] || { vm click 341,179 sleep 1; shot 06-secureboot-ticked; }
vm $N sleep 4; shot 07-summary
vm $N sleep 3; shot 08-confirm
vm click 746,448; began=$(date +%s)
for i in $(seq 1 40); do
  sleep 15; shot "09-install-$(printf %02d "$i")"
  # The finished system has a boot menu and the installer has let go of the disk (its last step)
  a="$(stat -c %Y disk.raw)"; sleep 12; [ "$a" = "$(stat -c %Y disk.raw)" ] && [ "$i" -ge 4 ] && break
done
echo "Install took at most $(( $(date +%s) - began )) seconds"
shot 10-finished; stop
blkid -p -O "$(( $(sgdisk_of 5 First) * 512 ))" disk.raw | grep -q ext4 || { echo "The installation did not start; see the screenshots"; exit 1; }

say "Windows' partitions and the new system"
loop="$(losetup -Pf --show disk.raw)"; state > after.txt; bad=0
check() { local t="$1"; shift; if "$@"; then echo "ok    $t"; else echo "FAIL  $t"; bad=1; fi; }
check "Windows' and the recovery partition and the partition table are unchanged" diff before.txt after.txt
mkdir -p e; mount -o ro "${loop}p1" e; mount -o ro "${loop}p5" m
check "Windows' boot file is unchanged" cmp shell.efi e/EFI/Microsoft/Boot/bootmgfw.efi
check "the EFI fallback file is unchanged" cmp shell.efi e/EFI/Boot/bootx64.efi
check "FloppaOS's boot file is there" test -s e/EFI/FloppaOS/grubx64.efi
check "the clock is kept like Windows wants it" grep -qx LOCAL m/etc/adjtime
check "fstab has both partitions" bash -c "grep -q ' / *ext4' m/etc/fstab && grep -q '/boot/efi' m/etc/fstab"
check "the boot menu lists Windows" grep -q "Windows Boot Manager" m/boot/grub/grub.cfg
check "nothing from the dual-boot live system was copied" test ! -e m/etc/xdg/autostart/floppaos-dualboot.desktop
check "the user exists, the live user does not" bash -c "grep -q ^tester: m/etc/passwd && ! grep -q ^floppa: m/etc/passwd"
check "file capabilities were kept" bash -c "getcap m/usr/bin/newuidmap | grep -q setuid"
if [ -n "${APPS:-}" ]; then
  check "the ticks for apps were saved" test "$(sort m/etc/floppaos/chosen-apps 2>/dev/null | tr '\n' ' ')" = "floppaos-finals-data lact "
fi
if [ -n "${SECUREBOOT:-}" ]; then
  check "Secure Boot was set up (shim and signed start files)" bash -c "test -s e/EFI/FloppaOS/shimx64.efi && test -s e/EFI/FloppaOS/mmx64.efi && test -d m/var/lib/floppaos-secureboot"
  check "the code file is gone" test ! -e m/root/.floppaos-secureboot-code
fi
cat m/etc/fstab; du -shx m; cp m/var/log/floppaos-install.log . 2>/dev/null || true
umount e m; losetup -d "${loop}"

[ -z "${SECUREBOOT:-}" ] || exit "${bad}"  # its first start waits for the code on the blue screen

say "First starts"
# "up" stays on the first entry (FloppaOS) and stops the menu's countdown
menu() { vm sleep 3 key up key up key up key up key up key up key up key up key up key up key up key up sleep 1; }
if [ -n "${RESTART:-}" ]; then
  say "Restart into Windows and to the boot menu, once each"
  loop="$(losetup -Pf --show disk.raw)"; mount "${loop}p5" m
  repo="${here}/../.."
  install -Dm755 "${repo}/packages/floppaos-setup/restart-into" m/usr/lib/floppaos/restart-into
  install -Dm644 "${repo}/packages/floppaos-setup/org.floppaos.restartinto.policy" m/usr/share/polkit-1/actions/org.floppaos.restartinto.policy
  # a real PC has this entry from Windows' own setup
  cat > m/etc/systemd/system/winentry.service <<'U'
[Service]
Type=oneshot
ExecStart=/bin/sh -c 'efibootmgr | grep -q "Windows Boot Manager" || efibootmgr --create-only -d /dev/nvme0n1 -p 1 -L "Windows Boot Manager" -l "\\\\EFI\\\\Microsoft\\\\Boot\\\\bootmgfw.efi"'
[Install]
WantedBy=multi-user.target
U
  ln -s /etc/systemd/system/winentry.service m/etc/systemd/system/multi-user.target.wants/winentry.service
  mkdir -p m/home/tester/.config/autostart
  cat > m/home/tester/into.sh <<'L'
#!/bin/bash
sleep 20; n=$(($(cat ~/n 2>/dev/null || echo 0) + 1)); echo $n > ~/n
exec >> ~/into.log 2>&1
echo "== start $n"; efibootmgr | grep -E "BootOrder|BootNext|Windows|FloppaOS"; /usr/lib/floppaos/restart-into list
sync; case $n in 1) what=windows ;; 2) what=menu ;; *) exit ;; esac
pkexec /usr/lib/floppaos/restart-into $what; echo "$what: $?"; efibootmgr | grep BootNext; sync
gdbus call --session --dest org.kde.Shutdown --object-path /Shutdown --method org.kde.Shutdown.logoutAndReboot
L
  printf '[Desktop Entry]\nType=Application\nName=t\nExec=bash /home/tester/into.sh\n' > m/home/tester/.config/autostart/t.desktop
  chown -R 1000:1000 m/home/tester/into.sh m/home/tester/.config; umount m; losetup -d "${loop}"
  login() { vm type testtest1 key ret; }
  start into; vm sleep 75; shot 20-first-login; login; vm sleep 85; shot 21-windows-directly
  vm cmd system_reset sleep 80; shot 22-floppaos-is-default; login; vm sleep 85; shot 23-menu-waits; vm sleep 30; shot 24-menu-still-waits
  vm key ret sleep 65; shot 25-floppaos; login; vm sleep 40; vm cmd system_reset sleep 80; shot 26-no-longer-waits; stop
  loop="$(losetup -Pf --show disk.raw)"; mount "${loop}p5" m
  cat m/home/tester/into.log; cat m/boot/grub/custom.cfg; tr '#' '\n' < m/boot/grub/grubenv | grep -v '^$'
  check "both could be chosen without a password" bash -c "grep -q 'windows: 0' m/home/tester/into.log && grep -q 'menu: 0' m/home/tester/into.log"
  check "three starts of FloppaOS" grep -q "== start 3" m/home/tester/into.log
  check "the boot menu's note is gone again" bash -c "! grep -q floppaos_menu=1 m/boot/grub/grubenv"
  umount m; losetup -d "${loop}"
  exit "${bad}"
fi
if [ -n "${MEASURE:-}" ]; then
  say "Idle desktop: startup, memory, processes"
  loop="$(losetup -Pf --show disk.raw)"; mount "${loop}p5" m; mkdir -p m/home/tester/.config/autostart
  install -Dm755 "${here}/measure.sh" m/usr/local/bin/measure.sh
  printf '[Unit]\nAfter=graphical.target\n[Service]\nType=simple\nExecStart=/usr/local/bin/measure.sh\n' > m/etc/systemd/system/measure.service
  printf '[Timer]\nOnBootSec=20\n[Install]\nWantedBy=timers.target\n' > m/etc/systemd/system/measure.timer
  mkdir -p m/etc/systemd/system/timers.target.wants; ln -s /etc/systemd/system/measure.timer m/etc/systemd/system/timers.target.wants/
  # what is in the clipboard, and whether Floppa Shot itself is still open, every 5 seconds
  cat > m/home/tester/clip.sh <<'L'
#!/bin/bash
while sleep 5; do echo "$(date +%T) open=$(pgrep -fc 'floppa-shot --capture') $(floppa-shot --save-clipboard /home/tester/clip.png)"; sync; done > ~/clip.log 2>&1
L
  printf '[Desktop Entry]\nType=Application\nName=t\nExec=bash /home/tester/clip.sh\n' > m/home/tester/.config/autostart/t.desktop
  chown -R 1000:1000 m/home/tester/clip.sh m/home/tester/.config
  umount m; losetup -d "${loop}"
  # the first login sets things up, so it does not count; the second one is measured
  for n in 1 2; do nic=user,model=virtio-net-pci start "idle$n"; vm sleep 60 type testtest1 key ret sleep "$([ $n = 1 ] && echo 60 || echo 270)"; shot "30-idle$n"; vm key print sleep 5; shot "31-print$n"; vm drag 300,200 900,600 sleep 4; shot "32-area$n"; vm sleep 25; stop; done
  loop="$(losetup -Pf --show disk.raw)"; mount "${loop}p5" m; cp m/var/log/measure-*.txt .; cat "$(ls m/var/log/measure-*.txt | tail -1)"; tail -12 m/home/tester/clip.log; cp m/home/tester/clip.png shots/ || true
  umount m; losetup -d "${loop}"; exit "${bad}"
fi
start floppaos; menu; shot 11-menu; vm key ret sleep 60; shot 12-login
vm type testtest1 key ret sleep 40; shot 13-desktop; stop
start windows; menu; vm key down key down sleep 1; shot 14-menu-windows; vm key ret sleep 8; shot 15-windows; stop
if [ -n "${APPS:-}" ]; then
  say "Start with internet: the ticked apps"
  # the living desktop on a real Plasma, and its settings
  loop="$(losetup -Pf --show disk.raw)"; mount "${loop}p5" m; mkdir -p m/home/tester/.config/autostart
  cat > m/home/tester/living.sh <<'L'
#!/bin/bash
sleep 45
gdbus call --session --dest org.kde.plasmashell --object-path /PlasmaShell --method org.kde.PlasmaShell.evaluateScript 'for (const d of desktops()) { d.wallpaperPlugin = "org.floppaos.living" }' > ~/living.log 2>&1
sleep 40; systemsettings kcm_wallpaper
L
  printf '[Desktop Entry]\nType=Application\nName=t\nExec=bash /home/tester/living.sh\n' > m/home/tester/.config/autostart/t.desktop
  chown -R 1000:1000 m/home/tester/living.sh m/home/tester/.config; umount m; losetup -d "${loop}"
  nic=user,model=virtio-net-pci start online; menu; vm key ret sleep 60 type testtest1 key ret sleep 75; shot 17-living; sleep 60; shot 18-living-settings; sleep 85; shot 16-online; stop
  loop="$(losetup -Pf --show disk.raw)"; mount "${loop}p5" m
  has() { compgen -G "m/var/lib/pacman/local/$1-[0-9]*" >/dev/null; }
  check "the ticked apps are installed" eval "has lact && has floppaos-finals-data"
  check "LACT's service is switched on" test -L m/etc/systemd/system/multi-user.target.wants/lactd.service
  check "the list of ticked apps is empty again" test ! -s m/etc/floppaos/chosen-apps
  check "an app without a tick is not installed" bash -c "! compgen -G 'm/var/lib/pacman/local/floppa-studio-[0-9]*'"
  check "Okular and Kate are not there" bash -c "! compgen -G 'm/var/lib/pacman/local/okular-[0-9]*' && ! compgen -G 'm/var/lib/pacman/local/kate-[0-9]*'"
  echo "FloppaOS version: $(cat m/usr/share/floppaos/version)"; ls m/var/lib/pacman/local | grep -E "^(floppa|lact)"
  journalctl -D m/var/log/journal --user-unit "plasma-plasmashell*" -o cat --no-pager 2>/dev/null | grep -iE "floppaos.living|Numbers.qml|Digits.qml|View.qml" | sort | uniq -c | head || true   # no hits is the good case
  cat m/home/tester/living.log 2>/dev/null || true
  journalctl -D m/var/log/journal -u floppaos-chosen-apps -o cat --no-pager 2>/dev/null | tail -12 || true
  umount m; losetup -d "${loop}"
fi
exit "${bad}"
