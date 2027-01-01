#!/bin/bash
# Does AMD's Vulkan driver (RADV) need less processor time when it is built for newer processors? In an archlinux container, without a card:
# Mesa's drm-shim is a pretend one, and vkoverhead counts how many orders a second the driver takes. Arch's own file against two of ours,
# by turns. The profile (PGO) is made with the same tests (round 2, without most of them: docs/graphics-driver.md). SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
out="$1"; rounds="${2:-3}"; mkdir -p "$out" /w; cd /w
for n in 1 2 3; do pacman -Syu --noconfirm --needed base-devel git meson ninja clang llvm lld compiler-rt glslang libdrm libx11 libxcb libxext libxrandr libxshmfence xcb-util-keysyms wayland \
  wayland-protocols python-mako python-packaging python-yaml libelf zstd xorgproto vulkan-radeon vulkan-icd-loader vulkan-headers vulkan-tools spirv-tools spirv-llvm-translator libclc systemd-libs expat \
  libdisplay-info cbindgen rust rust-bindgen linux-headers > pac.log 2>&1 && break; [ $n -lt 3 ] || { tail -20 pac.log; exit 1; }; sleep 10; done
echo "== processor"; grep -m1 'model name' /proc/cpuinfo
echo "== Arch's kernel"; cat /usr/lib/modules/*/build/version; grep -hE '^CONFIG_(PREEMPT|HZ|ZSWAP|INIT_ON_ALLOC|SCHED_CLASS_EXT|TRANSPARENT_HUGEPAGE|LRU_GEN|CGROUP_DMEM|SCHED_CACHE|NO_HZ|AUDIT|DEBUG_FS|CMDLINE|CC_OPT|X86_64_VERSION|NTSYNC|FUTEX)[A-Z_0-9]*=' /usr/lib/modules/*/build/.config
v="$(pacman -Q vulkan-radeon | sed 's/.*://; s/.* //; s/-[^-]*$//')"; echo "== Mesa $v"; cat /usr/share/vulkan/icd.d/radeon_icd*.json; ls -l /usr/lib/libvulkan_radeon.so
curl -fsSL --retry 5 "https://archive.mesa3d.org/mesa-$v.tar.xz" | tar xJ; git clone -q --depth 1 --recurse-submodules https://github.com/zmike/vkoverhead
(cd vkoverhead && meson setup b --buildtype=release >/dev/null && ninja -C b >/dev/null); ov=/w/vkoverhead/b/vkoverhead
build() { # name, more compiler flags
  echo "== build $1: $2"; (cd "mesa-$v" && CC="${4:-clang}" CXX="$([ "${4:-clang}" = gcc ] && echo g++ || echo clang++)" CFLAGS="$2" CXXFLAGS="$2" LDFLAGS="$3" meson setup "/w/b-$1" --buildtype=release -Db_ndebug=true \
    -Dvulkan-drivers=amd -Dgallium-drivers= -Dplatforms=x11,wayland -Dllvm=enabled -Damd-use-llvm=false -Dglx=disabled -Degl=disabled -Dgbm=disabled -Dopengl=false -Dgles1=disabled -Dgles2=disabled -Dvideo-codecs=all -Dtools=drm-shim \
    > "$out/$1.log" 2>&1 || { tail -40 "$out/$1.log"; exit 1; }; ninja -C "/w/b-$1" src/amd/vulkan/libvulkan_radeon.so src/amd/drm-shim/libamdgpu_noop_drm_shim.so >> "$out/$1.log" 2>&1 || { grep -A15 -m3 -iE 'error|FAILED' "$out/$1.log"; exit 1; })
  cp "/w/b-$1/src/amd/vulkan/libvulkan_radeon.so" "/w/$1.so"; ls -l "/w/$1.so"; }
icd() { sed "s#\"library_path\": *\"[^\"]*\"#\"library_path\": \"$2\"#" /usr/share/vulkan/icd.d/radeon_icd*.json > "/w/$1.json"; }
export AMDGPU_GPU_ID="${FAMILY:-gfx1201}" MESA_SHADER_CACHE_DISABLE=true
V3="-march=x86-64-v3 -O2"; P="-Wno-profile-instr-unprofiled -Wno-profile-instr-out-of-date"
build cgen "$V3 -fprofile-generate=/w/prof" "-fprofile-generate=/w/prof"; cp /w/b-cgen/src/amd/drm-shim/libamdgpu_noop_drm_shim.so /w/shim.so
icd arch /usr/lib/libvulkan_radeon.so; LD_PRELOAD=/w/shim.so VK_DRIVER_FILES=/w/arch.json vulkaninfo --summary 2>&1 | grep -E 'deviceName|driverInfo|ERROR' || true
$ov -help 2>&1 | head -30 || true
LD_PRELOAD=/w/shim.so VK_DRIVER_FILES=/w/arch.json timeout 120 $ov -list 2>&1 | head -200 > "$out/list" || true; wc -l "$out/list"; head -8 "$out/list"
measured="0 1 2 3 4 5 6 9 15 18 24 30 36 42 48 54 60 72 78 84 90 96 102 108 114 120 126 140 155 170"
# everything the driver can do is in the training, drawing three times as long: a part that is not in it counts as unimportant and gets slower
last="$(tail -1 "$out/list" | grep -oE '[0-9]+' | head -1)"
train() { for t in $(seq 0 "${last:-180}"); do LD_PRELOAD=/w/shim.so VK_DRIVER_FILES="/w/$1.json" timeout 60 $ov -test "$t" -duration "$([ "$t" -lt 30 ] && echo 3 || echo 1)" >/dev/null 2>&1 || true; done; }
# GCC keeps its counts next to the objects, so the same folder is built twice
G="$V3 -fprofile-update=prefer-atomic"
build gpgo "$G -fprofile-generate" "-fprofile-generate" gcc; icd gpgo /w/gpgo.so; train gpgo; find /w/b-gpgo -name '*.gcda' | wc -l
(cd /w/b-gpgo && meson configure -Dc_args="$V3 -fprofile-use -fprofile-correction -fprofile-partial-training -Wno-missing-profile -Wno-coverage-mismatch" -Dcpp_args="$V3 -fprofile-use -fprofile-correction -fprofile-partial-training -Wno-missing-profile -Wno-coverage-mismatch" -Dc_link_args= -Dcpp_link_args= >/dev/null \
  && ninja src/amd/vulkan/libvulkan_radeon.so > "$out/gpgo2.log" 2>&1) || { tail -30 "$out/gpgo2.log"; exit 1; }
cp /w/b-gpgo/src/amd/vulkan/libvulkan_radeon.so /w/gpgo.so; ls -l /w/gpgo.so
icd cgen /w/cgen.so; train cgen; llvm-profdata merge -o /w/radv.profdata /w/prof/*.profraw
build cpgo "-march=x86-64-v3 -O3 -fprofile-use=/w/radv.profdata $P" ""; icd cpgo /w/cpgo.so
icd arch2 /usr/lib/libvulkan_radeon.so; echo "== measure"; : > "$out/raw"
for r in $(seq "$rounds"); do for t in $measured; do for w in $( ((r % 2)) && echo arch gpgo cpgo arch2 || echo arch2 cpgo gpgo arch ); do
  n="$(LD_PRELOAD=/w/shim.so VK_DRIVER_FILES=/w/$w.json timeout 60 $ov -test "$t" -duration 1 -output-only 2>/dev/null | grep -oE '[0-9]+(\.[0-9]+)?' | tail -1 || true)"; echo "$t $w ${n:-0}" >> "$out/raw"; done; done; done
python - "$out/raw" <<'P'
import sys, collections, statistics as s, math
d = collections.defaultdict(lambda: collections.defaultdict(list))
for l in open(sys.argv[1]):
    t, w, n = l.split(); d[int(t)][w].append(float(n))
W = ("arch2", "gpgo", "cpgo"); all_ = collections.defaultdict(list); print("test        arch " + "".join(f"{w+' %':>9}" for w in W))
for t, x in sorted(d.items()):
    a = s.median(x["arch"] + x["arch2"])
    if a <= 0 or min(s.median(x[w]) for w in W) <= 0: print(t, "no numbers", dict(x)); continue
    g = {w: s.median(x[w]) / a for w in W}; [all_[w].append((t, g[w])) for w in W]
    print(f"{t:4} {a:12.0f} " + "".join(f"{100*g[w]-100:+9.1f}" for w in W))
m = lambda g: 100*math.exp(sum(math.log(v) for v in g)/len(g))-100
for w, g in all_.items(): print(f"mean {w}: {m([v for _, v in g]):+.1f} %, only drawing (0 to 6): {m([v for t, v in g if t < 7]):+.1f} %")
P
