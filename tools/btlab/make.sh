#!/bin/bash
# Makes the small system of the Bluetooth lab, inside Arch (a container or a chroot), as root: make.sh <the repo> <folder for vmlinuz and initrd>.
# One file for the memory of a virtual PC: Arch's own kernel, BlueZ, Python, the panel's program, and BlueZ's pretend Bluetooth chips (btvirt).
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
repo=$1 out=$2 W=/tmp/btlab; mkdir -p "$out" $W; cd $W
pacman -S --noconfirm --needed rust gcc make cpio pkgconf dbus bluez glib2 readline python python-dbus python-gobject kmod util-linux pacman-contrib >/dev/null
# the kernel only as files: a container has no use for it
[ -d kern ] || { pacman -Sw --noconfirm linux >/dev/null; mkdir kern; bsdtar -xf "$(ls -t /var/cache/pacman/pkg/linux-[0-9]*.pkg.tar.zst | head -1)" -C kern; }
k=$(basename kern/usr/lib/modules/*)
# btvirt comes only with BlueZ's source
v=5.88 sum=6952c39eb5f8b0ee712cc50ab3bcff03be17c410dd97ca640f4849d9a1653ba3
[ -x btvirt ] || {
  curl -sSfL --retry 5 --retry-all-errors -o bluez.tar.xz "https://www.kernel.org/pub/linux/bluetooth/bluez-$v.tar.xz"; echo "$sum  bluez.tar.xz" | sha256sum -c --quiet
  tar -xf bluez.tar.xz; (cd bluez-$v; ./configure --enable-testing --disable-{systemd,udev,cups,client,obex,manpages,datafiles,monitor,tools} >/dev/null 2>&1; make -j"$(nproc)" emulator/btvirt >/dev/null 2>&1); cp bluez-$v/emulator/btvirt .; }
rm -rf core root; cp -r "$repo/packages/floppaos-bluetooth/core" core; (cd core; CARGO_TARGET_DIR=$W/target cargo build --release --locked 2>&1 | tail -1)
mkdir -p root/{proc,sys,dev,run,tmp,etc/bluetooth,var/lib/{bluetooth,dbus},lab}
# every package that is needed, without what nobody reads here
for p in bash coreutils kmod util-linux dbus bluez python python-dbus python-gobject; do pactree -lu "$p"; done | sort -u | sed 's/[<>=].*//' | while read -r p; do pacman -Qlq "$p" 2>/dev/null || true; done |
  grep -vE '^/(var|boot|etc)|/$|/(doc|man|info|locale|i18n|gir-1.0|include|licenses|zoneinfo|gtk-doc|terminfo|pkgconfig|cmake)/|\.a$|/test/|/idlelib/|/ensurepip/|__pycache__' | sort -u > files
cpio -pdm --quiet root < files 2>/dev/null || true
for l in bin sbin lib lib64; do [ -e root/$l ] || ln -s "$(readlink /$l)" root/$l; done
cp -r /etc/{passwd,group,nsswitch.conf,dbus-1,ld.so.conf,ld.so.conf.d} root/etc/ 2>/dev/null || true; ldconfig -r root; echo 0123456789abcdef0123456789abcdef > root/etc/machine-id; echo floppa-pc > root/etc/hostname
depmod -b kern/usr "$k"; m=root/usr/lib/modules/$k; mkdir -p "$m"; cp kern/usr/lib/modules/"$k"/modules.{order,builtin,builtin.modinfo} "$m"
for x in hci_vhci uhid hidp bnep rfcomm af_alg algif_hash algif_skcipher ecb cmac ccm aesni-intel ecdh_generic; do { modprobe -d "$W/kern/usr" -S "$k" --show-depends --ignore-install "$x" 2>/dev/null || true; } | awk '/^insmod/{print $2}'; done | sort -u | while read -r f; do install -Dm644 "$f" "$m/${f#*/modules/"$k"/}"; done
depmod -b root "$k"; cp btvirt target/release/bluetooth "$repo"/tools/btlab/lab.py root/lab/
cat > root/init <<'I'
#!/bin/bash
export PATH=/usr/bin HOME=/tmp; mount -t proc proc /proc; mount -t sysfs sys /sys; mount -t devtmpfs dev /dev; mount -t tmpfs run /run; mkdir -p /run/dbus; hostname floppa-pc 2>/dev/null; ln -sf /proc/self/fd /dev/fd
for m in af_alg algif_hash algif_skcipher ecb cmac ccm ecdh_generic rfkill bluetooth rfcomm bnep hidp uhid hci_vhci; do modprobe $m 2>/dev/null; done
dbus-daemon --system --fork; cd /lab; python3 lab.py; echo "LAB ENDS $?"; sync; echo o > /proc/sysrq-trigger; sleep 5; poweroff -f
I
chmod +x root/init; (cd root; find . | cpio -o -H newc --quiet | zstd -q -3 -T0) > "$out/initrd"; cp kern/usr/lib/modules/"$k"/vmlinuz "$out/vmlinuz"; ls -la "$out"
