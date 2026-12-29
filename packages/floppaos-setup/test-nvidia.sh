#!/bin/bash
# Tests nvidia-driver with made-up cards and a made-up pacman. Installs nothing.
set -u; cd "$(dirname "$0")" || exit; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; bad=0
rustc --edition 2024 -D warnings -o "$T/card" nvidia-card.rs || exit 1; export FLOPPAOS_CARD="$T/card"
is() { if [ "$2" = "$3" ]; then echo "ok    $1"; else echo "FAIL  $1: got \"$2\", wanted \"$3\""; bad=1; fi; }
new() { rm -rf "$T/r"; mkdir -p "$T/r/sys/bus/pci/devices" "$T/r/run" "$T/r/var/lib"; rm -f "$T/calls"; }
dev() { d="$T/r/sys/bus/pci/devices/$1"; mkdir -p "$d"; echo "$2" >"$d/vendor"; echo "$3" >"$d/device"; echo "$4" >"$d/class"; }
mkdir "$T/bin"
cat >"$T/bin/pacman" <<'P'
#!/bin/sh
case $1 in -Qq) shift; for p; do case " $HAVE " in *" $p "*) ;; *) exit 1 ;; esac; done; exit 0 ;; -Qqo) echo linux-cachyos; exit 0 ;; esac
echo "$*" >>"$CALLS"; exit "${FAIL:-0}"
P
printf '#!/bin/sh\nprintf "core\\nextra\\n${REPO-multilib}\\n"\n' >"$T/bin/pacman-conf"
chmod +x "$T/bin/pacman" "$T/bin/pacman-conf"; export CALLS="$T/calls" FLOPPAOS_WAIT=0
go() { env PATH="$T/bin:$PATH" FLOPPAOS_ROOT="$T/r" HAVE="$1" FAIL="${2:-0}" sh ./nvidia-driver >/dev/null 2>&1; echo $?; }
card() { FLOPPAOS_ROOT="$T/r" sh ./nvidia-driver --card; }
new; dev 0 0x1002 0x7590 0x030000;                        is "AMD card" "$(card)" none;            is "AMD: nothing happens" "$(go linux; cat "$T/calls" 2>/dev/null)" 0
new; dev 0 0x10de 0x1b80 0x030000; dev 1 0x10de 0x10f0 0x040300; is "GTX 1080 is old" "$(card)" "old 1b80"; is "GTX 1080: nothing installed" "$(go linux; cat "$T/calls" 2>/dev/null)" 0
new; dev 0 0x10de 0x1f82 0x030000;                        is "GTX 1650 is new" "$(card)" "new 1f82"
new; dev 0 0x10de 0x2184 0x030000;                        is "GTX 1660 is new" "$(card)" "new 2184"
new; dev 0 0x10de 0x2882 0x030000; dev 1 0x10de 0x22be 0x040300; is "RTX 4060 is new" "$(card)" "new 2882"
is "RTX 4060: the driver, with a full update" "$(go linux; cat "$T/calls")" "0
-Syu --needed --noconfirm --noprogressbar --color never nvidia-open nvidia-utils lib32-nvidia-utils"
is "it is noted, and that a restart is needed" "$(cat "$T/r/var/lib/floppaos/nvidia" "$T/r/run/floppaos-restart-needed")" "installed 2882
nvidia-utils"
rm "$T/calls"; is "the next start does nothing" "$(go "linux nvidia-open nvidia-utils lib32-nvidia-utils"; cat "$T/calls" 2>/dev/null)" 0
new; dev 0 0x1002 0x164e 0x030000; dev 1 0x10de 0x2820 0x030200; is "laptop with AMD and NVIDIA" "$(card)" "new 2820"
new; dev 0 0x10de 0x2882 0x030000;                        is "long-term kernel" "$(go linux-lts; grep -o 'nvidia-[a-z]*-open' "$T/calls")" "0
nvidia-lts-open"
rm "$T/calls"; is "another kernel" "$(go ""; grep -o 'nvidia-open-dkms [a-z-]*' "$T/calls")" "0
nvidia-open-dkms linux-cachyos-headers"
new; dev 0 0x10de 0x2882 0x030000; is "no internet: three tries, then again at the next start" "$(go linux 1; wc -l <"$T/calls"; ls "$T/r/var/lib/floppaos")" "1
3"
new; dev 0 0x10de 0x2882 0x030000; is "no 32-bit packages: the driver all the same" "$(REPO='' go linux; cat "$T/calls")" "0
-Syu --needed --noconfirm --noprogressbar --color never nvidia-open nvidia-utils"
from() { env PATH="$T/bin:$PATH" FLOPPAOS_ROOT="$T/r" HAVE=linux sh ./nvidia-driver --from "$T/r/f" >/dev/null 2>&1; echo $?; }
new; dev 0 0x10de 0x2882 0x030000; k="$T/r/usr/lib/modules/7.3"; mkdir -p "$T/r/f" "$k/extramodules"; touch "$T/r/f/a.pkg.tar.zst" "$k/vmlinuz" "$k/extramodules/nvidia.ko.zst"
is "from the USB stick, no restart needed" "$(from; sed "s|$T||" "$T/calls"; cat "$T/r/var/lib/floppaos/nvidia"; ls "$T/r/run")" "0
-U --needed --noconfirm --noprogressbar --color never /r/f/a.pkg.tar.zst
installed 2882"
rm "$k/extramodules/nvidia.ko.zst" "$T/r/var/lib/floppaos/nvidia"; is "a driver for another kernel is not called installed" "$(from; ls "$T/r/var/lib/floppaos")" 1
new; dev 0 0x1002 0x7590 0x030000; mkdir "$T/r/f"; touch "$T/r/f/a.pkg.tar.zst"; is "from the stick with an AMD card: nothing" "$(from; cat "$T/calls" 2>/dev/null)" 0
second() { FLOPPAOS_ROOT="$T/r" sh ./nvidia-driver --second && echo yes || echo no; }
boots() { echo "$2" >"$T/r/sys/bus/pci/devices/$1/boot_vga"; }
new; dev 0 0x1002 0x164e 0x030000; boots 0 1; dev 1 0x10de 0x2820 0x030200; is "laptop: games go to the NVIDIA card" "$(second)" yes
new; dev 0 0x10de 0x28e0 0x030000; boots 0 0; dev 1 0x1002 0x15bf 0x030000; boots 1 1; is "laptop, both can show a picture" "$(second)" yes
new; dev 0 0x10de 0x2882 0x030000; boots 0 1; dev 1 0x1002 0x164e 0x030000; boots 1 0; is "desktop PC, the monitor is on the NVIDIA card: nothing to do" "$(second)" no
new; dev 0 0x1002 0x7590 0x030000; boots 0 1; dev 1 0x1002 0x164e 0x038000; is "AMD only: nothing to do" "$(second)" no
new; dev 0 0x10de 0x2882 0x030000; boots 0 1; is "one card: nothing to do" "$(second)" no
any() { FLOPPAOS_ROOT="$T/r" "$T/card" --any && echo yes || echo no; }; is "is there one at all" "$(any)" yes
new; dev 0 0x1002 0x7590 0x030000; dev 1 0x10de 0x22be 0x040300; is "only its sound: no card" "$(any)" no
exit $bad
