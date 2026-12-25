#!/usr/bin/env bash
# The newest stable Fedora kernel and GRUB for packages/floppaos-fortnite: writes versions and checksums into its PKGBUILD.
# Usage: tools/fortnite-kernel.sh [kernel version-release] [grub version-release]   Without: asks Fedora's update system.
# The files come from Fedora's build system, and both programs must carry Fedora's Secure Boot signature.
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
cd "$(dirname "$0")/../packages/floppaos-fortnite"
newest() {  # the newest stable build of $1 in the newest finished Fedora
  python3 - "$1" <<'P'
import json, sys, urllib.request
get = lambda u: json.load(urllib.request.urlopen("https://bodhi.fedoraproject.org/" + u, timeout=60))
rel = max((r for r in get("releases/?state=current&rows_per_page=50")["releases"] if r["id_prefix"] == "FEDORA"), key=lambda r: int(r["version"]) if r["version"].isdigit() else 0)
for u in get(f"updates/?packages={sys.argv[1]}&releases={rel['name']}&status=stable&rows_per_page=20")["updates"]:
    for b in u["builds"]:
        name, version, release = b["nvr"].rsplit("-", 2)
        if name == sys.argv[1]:
            print(f"{version}-{release}"); sys.exit()
P
}
old="$(sed -n 's/^_kernel=//p' PKGBUILD) $(sed -n 's/^_grub=//p' PKGBUILD)"
k="${1:-$(newest kernel)}"; g="${2:-$(newest grub2)}"; g="${g:-$(sed -n 's/^_grub=//p' PKGBUILD)}"
[ -n "$k" ] || { echo "Fedora gave no kernel version"; exit 1; }
if [ "$old" = "$k $g" ] && ! grep -q SKIP PKGBUILD; then echo "Already the newest: $k, GRUB $g"; exit 0; fi
t="$(mktemp -d)"; trap 'rm -rf "$t"' EXIT
b=https://kojipkgs.fedoraproject.org/packages; sums=
for u in "$b/kernel/${k%-*}/${k#*-}/x86_64/kernel-"{core,modules-core,modules,modules-extra}"-$k.x86_64.rpm" "$b/grub2/${g%-*}/${g#*-}/x86_64/grub2-efi-x64-$g.x86_64.rpm"; do
  curl -fsSL --retry 5 --retry-delay 10 -o "$t/f" "$u"; sums="$sums$(sha512sum "$t/f" | cut -d' ' -f1) "
  case "$u" in *kernel-core* | *grub2*) mkdir -p "$t/x"; bsdtar -xf "$t/f" -C "$t/x" ;; esac
done
for f in "$(find "$t/x" -name vmlinuz -type f | head -1)" "$(find "$t/x" -name grubx64.efi -type f | head -1)"; do
  sbverify --list "$f" | grep -q 'issuer.*Fedora Secure Boot CA' || { echo "Not signed by Fedora: $f"; sbverify --list "$f"; exit 1; }
done
python3 - "$k" "$g" "$old" $sums <<'P'
import re, sys
k, g, old, *sums = sys.argv[1:]
s = open("PKGBUILD").read()
rel = 1 if k != old.split()[0] else int(re.search(r"^pkgrel=(\d+)", s, re.M)[1]) + ("SKIP" not in s)
for name, value in (("_kernel", k), ("_grub", g), ("pkgver", k.split("-")[0]), ("pkgrel", rel)):
    s = re.sub(rf"^{name}=.*", f"{name}={value}", s, flags=re.M)
s = re.sub(r"^sha512sums=\([^)]*\)", "sha512sums=(" + "\n            ".join(f"'{x}'" for x in sums) + ")", s, flags=re.M)
open("PKGBUILD", "w").write(s)
P
echo "Kernel $k, GRUB $g"
