#!/bin/bash
# Makes the small system of the mouse lab, inside Arch, as root (as tools/btlab/make.sh).  SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
repo=$1 out=$2 W=/tmp/mouselab; mkdir -p "$out" $W; cd $W
pacman -S --noconfirm --needed rust cpio python kmod util-linux pacman-contrib >/dev/null
pacman -Sw --noconfirm linux >/dev/null; mkdir kern; bsdtar -xf "$(ls -t /var/cache/pacman/pkg/linux-[0-9]*.pkg.tar.zst | head -1)" -C kern
k=$(basename kern/usr/lib/modules/*)
mkdir -p root/{proc,sys,dev,run,tmp,etc,lab}
for p in bash coreutils kmod util-linux python; do pactree -lu "$p"; done | sort -u | sed 's/[<>=].*//' | while read -r p; do pacman -Qlq "$p" 2>/dev/null || true; done |
  grep -vE '^/(var|boot|etc)|/$|/(doc|man|info|locale|i18n|include|licenses|zoneinfo|terminfo|pkgconfig|cmake)/|\.a$|/test/|/idlelib/|/ensurepip/|__pycache__' | sort -u > files
cpio -pdm --quiet root < files 2>/dev/null || true
for l in bin sbin lib lib64; do [ -e root/$l ] || ln -s "$(readlink /$l)" root/$l; done
cp -r /etc/{passwd,group,ld.so.conf,ld.so.conf.d} root/etc/; ldconfig -r root
depmod -b kern/usr "$k"; m=root/usr/lib/modules/$k; mkdir -p "$m"; cp kern/usr/lib/modules/"$k"/modules.{order,builtin,builtin.modinfo} "$m"
for x in uhid hid-generic hid-logitech-hidpp hid-logitech-dj; do { modprobe -d "$W/kern/usr" -S "$k" --show-depends --ignore-install "$x" 2>/dev/null || true; } | awk '/^insmod/{print $2}'; done | sort -u | while read -r f; do install -Dm644 "$f" "$m/${f#*/modules/"$k"/}"; done
depmod -b root "$k"
rustc --edition 2024 -D warnings -C opt-level=s -o root/usr/bin/floppaos-mouse "$repo/packages/floppaos-mouse/logitech.rs"; cp "$repo/tools/mouselab/lab.py" root/lab/
cat > root/init <<'I'
#!/bin/bash
export PATH=/usr/bin HOME=/tmp; mount -t proc proc /proc; mount -t sysfs sys /sys; mount -t devtmpfs dev /dev
modprobe uhid; modprobe hid-generic 2>/dev/null; cd /lab; python3 lab.py; echo "LAB ENDS $?"; sync; echo o > /proc/sysrq-trigger; sleep 5
I
chmod +x root/init; (cd root; find . | cpio -o -H newc --quiet | zstd -q -3 -T0) > "$out/initrd"; cp kern/usr/lib/modules/"$k"/vmlinuz "$out/vmlinuz"; ls -la "$out"
