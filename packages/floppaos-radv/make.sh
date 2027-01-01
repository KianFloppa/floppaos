#!/bin/bash
# Builds Mesa's RADV twice: first one that counts what is asked of it while vkoverhead asks for everything, without a graphics card (Mesa's own
# pretend one, drm-shim), then the real one with these counts. At the end it is measured against Arch's own, by turns: if it doesn't draw faster or
# a test fails, there is no package, and PCs keep what they have. Called by PKGBUILD: make.sh FOLDER. SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail; cd "$1"; W="$PWD"
V3="-march=x86-64-v3 -O2"
use="$V3 -fprofile-use -fprofile-correction -fprofile-partial-training -Wno-missing-profile -Wno-coverage-mismatch"
so=src/amd/vulkan/libvulkan_radeon.so
grep -m1 'model name' /proc/cpuinfo   # the numbers at the end differ from processor to processor
icd() { printf '{"file_format_version":"1.0.1","ICD":{"api_version":"%s","library_path":"%s"}}\n' "$(grep -ho '"api_version": *"[^"]*"' /usr/share/vulkan/icd.d/radeon_icd*.json | head -1 | cut -d'"' -f4)" "$2" > "$W/$1.json"; }
meson setup vkoverhead/b vkoverhead --buildtype=release >/dev/null; ninja -C vkoverhead/b >/dev/null
export AMDGPU_GPU_ID=gfx1201 MESA_SHADER_CACHE_DISABLE=true   # RDNA 4, the newest one it can pretend to be
ask() { LD_PRELOAD="$W/shim.so" VK_DRIVER_FILES="$W/$1.json" timeout 60 "$W/vkoverhead/b/vkoverhead" -test "$2" -duration "$3" -output-only 2>/dev/null; }
last="$(vkoverhead/b/vkoverhead -list 2>/dev/null | grep -oE '^ *[0-9]+,' | tail -1 | tr -dc 0-9 || true)"

# GCC: it keeps its counts next to the objects, so the same folder is built twice. Clang's was faster with memory and slower with drawing (docs/graphics-driver.md)
c="$V3 -fprofile-update=prefer-atomic -fprofile-generate"
CC=gcc CXX=g++ CFLAGS="$c" CXXFLAGS="$c" LDFLAGS=-fprofile-generate meson setup b mesa --buildtype=release -Db_ndebug=true -Dvulkan-drivers=amd -Dgallium-drivers= -Dplatforms=x11,wayland \
  -Dllvm=enabled -Damd-use-llvm=false -Dglx=disabled -Degl=disabled -Dgbm=disabled -Dopengl=false -Dgles1=disabled -Dgles2=disabled -Dvideo-codecs=all -Dtools=drm-shim
ninja -C b $so src/amd/drm-shim/libamdgpu_noop_drm_shim.so | tail -n 3
cp b/src/amd/drm-shim/libamdgpu_noop_drm_shim.so shim.so; cp b/$so counts.so; icd counts "$W/counts.so"
# drawing is what games do most
for t in $(seq 0 "${last:-183}"); do ask counts "$t" "$([ "$t" -lt 30 ] && echo 3 || echo 1)" >/dev/null || true; done
[ "$(find b -name '*.gcda' | wc -l)" -gt 100 ]
meson configure b -Dc_args="$use" -Dcpp_args="$use" -Dc_link_args= -Dcpp_link_args=; ninja -C b $so | tail -n 3
strip --strip-unneeded -o libvulkan_radeon.so b/$so
icd ours "$W/libvulkan_radeon.so"; icd arch /usr/lib/libvulkan_radeon.so
: > raw; for r in 1 2 3; do for t in 0 1 2 3 4 5 6 18 24 48 54 60 72 90 102 120; do for w in $( ((r % 2)) && echo arch ours || echo ours arch ); do
  echo "$t $w $(ask "$w" "$t" 1 | grep -oE '[0-9]+(\.[0-9]+)?' | tail -1 || true)" >> raw; done; done; done
python - <<'P'
import collections, math, statistics as s
d = collections.defaultdict(lambda: collections.defaultdict(list))
for l in open("raw"):
    w = l.split(); d[int(w[0])][w[1]].append(float(w[2]) if len(w) > 2 else 0)
g = {}
for t, x in sorted(d.items()):
    a, o = s.median(x["arch"]), s.median(x["ours"])
    if a <= 0: print(t, "the normal driver gives no number"); continue
    assert o > 0, f"test {t} fails with ours"; g[t] = o / a; print(f"{t:4} {100*g[t]-100:+.1f} %")
m = lambda v: 100 * math.exp(sum(map(math.log, v)) / len(v)) - 100
draw, all_ = m([v for t, v in g.items() if t < 7]), m(list(g.values()))
open("measured", "w").write(f"drawing {draw:+.1f} %, all {all_:+.1f} %\n"); print(open("measured").read())
assert draw > 4 and all_ > 4 and min(g.values()) > 0.85, "not faster than Arch's: no package"
P
