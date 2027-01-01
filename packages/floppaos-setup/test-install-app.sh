#!/bin/bash
# "Update apps" on the page Apps: only the apps that were asked for, with pretend packages from a folder. Needs root and a pacman that
# nobody minds (a container). SPDX-License-Identifier: GPL-3.0-or-later
set -u
cd "$(dirname "$0")"; T=$(mktemp -d); chmod 755 "$T"; conf=/etc/pacman.conf; cp "$conf" "$T/conf"; lock=/var/lib/pacman/db.lck
trap 'cp "$T/conf" "$conf"; pacman -Rdd --noconfirm floppaos-beats floppaos-other >/dev/null 2>&1; rm -rf "$T" "$lock"' EXIT
ok() { if "${@:2}"; then echo "ok $1"; else echo "FAIL $1"; cat "$T/out"; exit 1; fi; }
has() { [ "$(pacman -Q "$1" 2>/dev/null)" = "$1 $2" ]; }
pack() { # name version
  rm -rf "$T/p"; mkdir -p "$T/p/usr/share/test-$1" "$T/repo"; echo "$2" >"$T/p/usr/share/test-$1/version"
  printf 'pkgname = %s\npkgbase = %s\npkgver = %s\npkgdesc = test\nurl = x\nbuilddate = 1\npackager = x\nsize = 1\narch = any\n' "$1" "$1" "$2" >"$T/p/.PKGINFO"
  tar -C "$T/p" -czf "$T/repo/$1-$2-any.pkg.tar.gz" .PKGINFO usr
}
list() { rm -f "$T"/repo/t.db* "$T"/repo/t.files*; repo-add -q "$T/repo/t.db.tar.gz" "$@" >>"$T/out" 2>&1; chmod -R a+rX "$T/repo"; }
go() { sh ./install-app --update "$@" >"$T/out" 2>&1; }
printf '[options]\nArchitecture = auto\nSigLevel = Never\n[t]\nServer = file://%s/repo\n' "$T" >"$conf"
mkdir -p /var/lib/pacman/sync
for p in floppaos-beats floppaos-other; do pack $p 1.0-1; done
pacman -Udd --noconfirm "$T"/repo/*.pkg.tar.gz >"$T/out" 2>&1; ok "both are there" has floppaos-other 1.0-1
for p in floppaos-beats floppaos-other; do pack $p 2.0-1; done; list "$T"/repo/*-2.0-1-any.pkg.tar.gz
before=$(ls -l /var/lib/pacman/sync)
ok "one app is updated" go floppaos-beats
ok "to the new version" has floppaos-beats 2.0-1
ok "the rest stays" has floppaos-other 1.0-1
ok "the system's own lists are as before" [ "$before" = "$(ls -l /var/lib/pacman/sync)" ]
ok "nothing is left behind" [ -z "$(ls -d /run/floppaos-apps.* "$lock" 2>/dev/null)" ]
no() { ! go "$@"; }
ok "a part of the system is refused" no floppaos-setup
ok "nothing chosen" no
pack floppaos-beats 3.0-1; list "$T"/repo/floppaos-beats-3.0-1-any.pkg.tar.gz; : >"$lock"
ok "while something else installs" no floppaos-beats; ok "it says so" grep -q "^error: Something else" "$T/out"
ok "the other one's lock stays" [ -e "$lock" ]; rm "$lock"
pacman -Q glibc >/dev/null 2>&1 || { pack glibc 1.0-1; pacman -Udd --noconfirm --dbonly "$T/repo/glibc-1.0-1-any.pkg.tar.gz" >/dev/null 2>&1; }
pack glibc 99.1-1; list "$T"/repo/{floppaos-beats-3.0-1,glibc-99.1-1}-any.pkg.tar.gz
ok "a much newer system library: not without the system" no floppaos-beats; ok "it says what to do" grep -q "^error: The newest versions need" "$T/out"
ok "and nothing changed" has floppaos-beats 2.0-1
