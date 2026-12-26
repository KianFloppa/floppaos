#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""The newest Ubuntu kernel that comes with signed NVIDIA modules, for packages/floppaos-fortnite-nvidia: writes versions, addresses
and checksums into its PKGBUILD. The checksums come from Ubuntu's package lists (https). Usage: tools/fortnite-kernel-nvidia.py [release]"""
import gzip
import re
import sys
import urllib.request
from pathlib import Path

ARCHIVE = "https://archive.ubuntu.com/ubuntu"
FILE = Path(__file__).resolve().parent.parent / "packages/floppaos-fortnite-nvidia/PKGBUILD"


def packages(suite, part, arch="amd64"):
    with urllib.request.urlopen(f"{ARCHIVE}/dists/{suite}/{part}/binary-{arch}/Packages.gz", timeout=120) as r:
        text = gzip.decompress(r.read()).decode()
    return {re.match(r"Package: (\S+)", b)[1]: b for b in text.strip().split("\n\n")}


def field(block, name):
    return re.search(rf"^{name}: (.*)", block, re.M)[1]


numbers = lambda s: [int(x) for x in re.findall(r"\d+", s)]
release = sys.argv[1] if len(sys.argv) > 1 else "stonking"
main = {**packages(release, "main"), **packages(release + "-updates", "main")}
closed = {**packages(release, "restricted"), **packages(release + "-updates", "restricted")}
closed32 = {**packages(release, "restricted", "i386"), **packages(release + "-updates", "restricted", "i386")}
best = None
for name, block in closed.items():
    m = re.fullmatch(r"linux-modules-nvidia-(\d+)-open-(\d\S*-\d+-generic)", name)
    if not m or f"linux-image-{m[2]}" not in main:
        continue
    driver = re.search(r"\(= (\d+(?:\.\d+)+)-", field(block, "Built-Using"))[1]
    gl = closed.get(f"libnvidia-gl-{m[1]}")   # its parts have to be there in exactly this version
    if gl and field(gl, "Version").startswith(driver + "-"):
        best = max(filter(None, (best, (numbers(driver), numbers(m[2]), m[1], m[2], driver))))
if not best:
    sys.exit("No kernel with a fitting driver found")
_, _, series, kernel, driver = best
wanted = [main[n] for n in (f"linux-image-{kernel}", f"linux-modules-{kernel}", "shim-signed", "grub-efi-amd64-signed")]
wanted += [closed[n] for n in (f"linux-modules-nvidia-{series}-open-{kernel}", f"nvidia-firmware-{series}-{driver}")]
wanted += [closed[f"libnvidia-{x}-{series}"] for x in ("gl", "compute", "cfg1", "decode", "encode", "extra", "fbc1")] + [closed[f"nvidia-utils-{series}"]]
wanted += [closed32[f"libnvidia-{x}-{series}"] for x in ("gl", "compute")]
old = s = FILE.read_text()
s = re.sub(r"^source=\([^)]*\)", lambda _: "source=(" + "\n        ".join(f'"${{_u}}/{field(b, "Filename")}"' for b in wanted) + ")", s, flags=re.M)
s = re.sub(r"^sha512sums=\([^)]*\)", lambda _: "sha512sums=(" + "\n            ".join(f"'{field(b, 'SHA512')}'" for b in wanted) + ")", s, flags=re.M)
s = re.sub(r"^_kernel=.*", f"_kernel={kernel}", s, flags=re.M)
s = re.sub(r"^_driver=.*", f"_driver={driver}", s, flags=re.M)
if s == old:
    sys.exit(print(f"Already the newest: {kernel}, NVIDIA {driver}"))
version = f"{kernel.replace('-generic', '').replace('-', '.')}+{driver}"
rel = 1 if f"\npkgver={version}\n" not in old else int(re.search(r"^pkgrel=(\d+)", old, re.M)[1]) + 1
s = re.sub(r"^pkgver=.*", f"pkgver={version}", s, flags=re.M)
s = re.sub(r"^pkgrel=.*", f"pkgrel={rel}", s, flags=re.M)
FILE.write_text(s)
print(f"Kernel {kernel}, NVIDIA {driver}")
