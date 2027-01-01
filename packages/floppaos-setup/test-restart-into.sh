#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# restart-into on a made-up PC in a folder, with a stand-in for the firmware's list. Usage: test-restart-into.sh
set -u; here="$(cd "$(dirname "$0")" && pwd)"; T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT; bad=0
export FLOPPAOS_ROOT="$T/r"; mkdir -p "$T/bin" "$T/r/boot/grub"
check() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: '$2' instead of '$3'"; bad=1; fi; }
echo "0003,0001,0002" >"$T/order"
cat >"$T/bin/efibootmgr" <<E2
#!/bin/sh
case "\$*" in "-q -o "*) echo "\$3" >"$T/order"; exit;; "-q -n "*) [ -e "$T/forgets" ] || echo "\$3" >"$T/next"; exit;; esac
[ ! -e "$T/next" ] || echo "BootNext: \$(cat "$T/next")"
printf 'BootCurrent: 0001\nBootOrder: %s\nBoot0001* FloppaOS\tHD(1,GPT)/x\nBoot0002* USB\tx\nBoot0003* Windows Boot Manager\tHD(1)/bootmgfw.efi\n' "\$(cat "$T/order")"
E2
chmod +x "$T/bin/efibootmgr"
cat >"$T/r/boot/grub/grub.cfg" <<'E2'
menuentry 'FloppaOS Linux' --class floppaos --class os $menuentry_id_option 'gnulinux-simple-1' {
}
menuentry 'Windows Boot Manager (on /dev/nvme0n1p1)' --class windows --class os $menuentry_id_option 'osprober-efi-8A3C-11F0' {
}
E2
sed "s#^PATH=/usr/bin#PATH=$T/bin:/usr/bin:/bin#" "$here/restart-into" >"$T/ri"; ri() { sh "$T/ri" "$@"; }; c="$T/r/boot/grub/custom.cfg"
ri windows; check "Windows once: the PC keeps it" "$? $(cat "$T/next")" "0 0003"; rm -f "$T/next"; : >"$T/forgets"; ri windows 2>/dev/null; check "a PC that forgets it: said, no restart" $? 1; rm -f "$T/forgets"
check "as installed" "$(ri starts)" "floppaos 5"
ri start windows 10; check "Windows starts" "$? $(grep '^set' "$c" | tr '\n' ';')" '0 set default="osprober-efi-8A3C-11F0";set timeout_style=menu;set timeout=10;'
check "remembered" "$(ri starts)" "windows 10"
check "FloppaOS's menu is first in the firmware's list" "$(cat "$T/order")" "0001,0003,0002"
if command -v grub-editenv >/dev/null; then ri menu; check "the menu once keeps the choice" "$? $(grep -c 'osprober\|floppaos_menu=' "$c")" "0 2"; fi
if command -v grub-script-check >/dev/null; then grub-script-check "$c"; check "GRUB understands it" $? 0; fi
ri start ask; check "asks" "$(grep '^set' "$c" | tr '\n' ';')" 'set timeout_style=menu;set timeout=-1;'
ri start floppaos 3; check "FloppaOS starts" "$(grep '^set' "$c" | tr '\n' ';')" 'set timeout_style=menu;set timeout=3;'
ri start floppaos '3;x' 2>/dev/null; check "nothing else gets in" "$? $(ri starts)" "2 floppaos 3"
sed -i /osprober/d "$T/r/boot/grub/grub.cfg"; ri start windows 2>/dev/null; check "no Windows in the menu" "$? $(ri starts)" "1 floppaos 3"
echo "set color=red" >"$c"; ri start ask 2>/dev/null; check "a file of the user's own stays" "$? $(cat "$c")" "1 set color=red"
exit $bad
