#!/bin/bash
# Test of live-leftovers with a pretend system in a folder and the real pacman; needs root. SPDX-License-Identifier: GPL-3.0-or-later
cd "$(dirname "$0")"; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; bad=0; r=$T/r
is() { [ "$2" = "$3" ] && echo "ok $1" || { echo "FAIL $1: '$2' instead of '$3'"; bad=1; }; }
# pkg NAME REASON(0 explicit, 1 only needed) "DEPENDS" FILE...
pkg() {
  local n=$1 why=$2 deps=$3 d=$r/var/lib/pacman/local/$1-1-1 f; shift 3; mkdir -p "$d"
  { printf '%%NAME%%\n%s\n\n%%VERSION%%\n1-1\n\n%%ARCH%%\nany\n\n%%REASON%%\n%s\n\n' "$n" "$why"; [ -z "$deps" ] || { printf '%%DEPENDS%%\n'; printf '%s\n' $deps; echo; }; } > "$d/desc"
  { echo '%FILES%'; for f; do mkdir -p "$r/$(dirname "$f")"; echo "$n" > "$r/$f"; echo "$f"; done; echo; } > "$d/files"
}
new() {
  rm -rf "$r"; mkdir -p "$r"/{etc/systemd/system/multi-user.target.wants,etc/pacman.d/hooks,usr/lib/systemd/system,var/lib/{pacman/local,floppaos},var/log,home/kian,root,usr/local/bin}; echo 9 > "$r/var/lib/pacman/local/ALPM_DB_VERSION"
  printf 'root:x:0:0::/root:/bin/bash\nkian:x:1000:1000::/home/kian:/bin/bash\n' > "$r/etc/passwd"
  echo '[2027-01-01T10:00:00+0100] [ALPM] upgraded zsh (1-1 -> 1-2)' > "$r/var/log/pacman.log"
  pkg zsh 0 "" usr/bin/zsh; pkg grml-zsh-config 0 zsh etc/skel/.zshrc; cp "$r/etc/skel/.zshrc" "$r/home/kian/.zshrc"
  pkg man-pages 0 "" usr/share/man/man7/signal.7; pkg arch-install-scripts 0 "" usr/bin/genfstab; pkg nbd 0 "" usr/bin/nbd-client
  pkg reflector 0 "" usr/bin/reflector; printf '[Timer]\nOnCalendar=weekly\n[Install]\nWantedBy=timers.target\n' > "$r/usr/lib/systemd/system/reflector.timer"
  pkg which 1 "" usr/bin/which; pkg libdnet 1 "" usr/lib/libdnet.so; pkg open-vm-tools 0 "which libdnet" usr/bin/vmtoolsd usr/lib/systemd/system/vmtoolsd.service; pkg hyperv 0 "" usr/bin/hv_kvp_daemon
  ln -s /usr/lib/systemd/system/vmtoolsd.service "$r/etc/systemd/system/multi-user.target.wants/vmtoolsd.service"
  pkg espeakup 0 "" usr/bin/espeakup; pkg brltty 0 "" usr/bin/brltty
}
left() { ls "$r/var/lib/pacman/local" | sed -n 's/-1-1$//p' | sort | tr '\n' ' '; }
go() { ROOT=$r DETECT=${DETECT:-false} sh ./live-leftovers "$@" > "$T/out" 2>&1; }   # false: not in a virtual PC
has() { left | tr ' ' '\n' | grep -cx "$1"; }
all="arch-install-scripts brltty espeakup grml-zsh-config hyperv libdnet man-pages nbd open-vm-tools reflector which zsh "

new; for p in usb_modeswitch nvme-cli hdparm gptfdisk kitty-terminfo dhcpcd terminus-font dmraid; do pkg $p 0 "" usr/bin/$p; done; pkg less 1 "" usr/bin/less; pkg man-db 0 less usr/bin/man; pkg kitty 0 kitty-terminfo usr/bin/kitty
mkdir -p "$r/etc/NetworkManager/system-connections"; cp -r "$r" "$T/tools"; go; is "tools of the terminal go; less stays, and what another program needs" "$(left)" "brltty espeakup kitty kitty-terminfo less which "
pkg man-db 0 less usr/bin/man; go; is "the manuals installed again: they stay" "$(has man-db)" 1
rm -rf "$r"; cp -r "$T/tools" "$r"; echo 'FONT=ter-132b' > "$r/etc/vconsole.conf"; echo '/dev/sda { apm = 128 }' > "$r/etc/hdparm.conf"; echo 'HOOKS=(base udev dmraid)' > "$r/etc/mkinitcpio.conf"; printf '[connection]\ntype=gsm\n' > "$r/etc/NetworkManager/system-connections/a"
ln -s /usr/lib/systemd/system/dhcpcd@.service "$r/etc/systemd/system/multi-user.target.wants/dhcpcd@eth0.service"; go; is "tools that are used stay" "$(left)" "brltty dhcpcd dmraid espeakup hdparm kitty kitty-terminfo less terminus-font usb_modeswitch which "

new; go; is "only what is needed stays" "$(left)" "brltty espeakup which "
is "nothing of it is left" "$(ls "$r/usr/bin" | tr '\n' ' ')$(ls "$r/etc/systemd/system/multi-user.target.wants")" "brltty espeakup which "
is "an account's own file is left alone" "$(ls -A "$r/home/kian")" ".zshrc"
pkg zsh 0 "" usr/bin/zsh; pkg open-vm-tools 0 "which" usr/bin/vmtoolsd; go; is "installed again afterwards: stays" "$(left)" "brltty espeakup open-vm-tools which zsh "
new; rm "$r/var/log/pacman.log"; go; is "without pacman's log: nothing goes" "$(left)" "$all"; go --new; is "the installer needs no log" "$(left)" "brltty espeakup which "
is "a fresh account without the file for zsh" "$(ls -A "$r/home/kian")" ""
new; DETECT=true go; is "inside a virtual PC its helpers stay" "$(left)" "brltty espeakup hyperv libdnet open-vm-tools which "
go; is "and go when the same drive is in a real PC later" "$(left)" "brltty espeakup which "
for l in installed reinstalled; do new; echo "[2027-01-01T10:00:00+0100] [ALPM] $l zsh (1-1)" >> "$r/var/log/pacman.log"; go; is "$l by somebody: stays" "$(has zsh)$(has grml-zsh-config)$(has man-pages)" 110; done
new; echo "[2027-01-01T10:00:00+0100] [ALPM] installed open-vm-tools (1-1)" >> "$r/var/log/pacman.log"; go; is "helpers for virtual PCs too" "$(has open-vm-tools)$(has hyperv)$(has libdnet)" 101
new; sed -i '$s,/bin/bash,/usr/bin/zsh,' "$r/etc/passwd"; go; is "zsh as somebody's login shell stays" "$(has zsh)$(has reflector)" 10
new; touch "$r/home/kian/.zsh_history"; go; is "zsh that was used stays" "$(has zsh)" 1
new; echo 'alias a=b' >> "$r/home/kian/.zshrc"; go --new; is "zsh with own settings stays, and they do too" "$(has zsh)$(grep -c alias "$r/home/kian/.zshrc")" 11
new; printf '#!/usr/bin/env zsh\n' > "$r/usr/local/bin/mine"; go; is "a script for zsh: it stays" "$(has zsh)" 1
new; pkg my-plugin 0 zsh usr/share/my-plugin; go; is "what another package needs stays" "$(has zsh)$(has grml-zsh-config)$(has man-pages)$([ -e "$r/var/lib/floppaos/live-leftovers-1" ] && echo done)" "110done"
new; systemctl --root="$r" enable reflector.timer >/dev/null 2>&1; go; is "reflector that is switched on stays" "$(has reflector)$(has nbd)" 10
new; echo 'nbd0 host export' > "$r/etc/nbdtab"; go; is "a drive over the network: nbd stays" "$(has nbd)$(has reflector)" 10
new; touch "$r/var/lib/pacman/db.lck"; go; is "pacman is busy: nothing happens, and it is tried again" "$(left)$(ls "$r/var/lib/floppaos")" "${all}console-tools-1"; rm "$r/var/lib/pacman/db.lck"; go; is "the next time it goes" "$(left)" "brltty espeakup which "
exit $bad
