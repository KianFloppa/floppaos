#!/usr/bin/env bash
# A Windows drive with a video in thousands of pieces and free space in thousands of pieces: ntfsresize's own dry run stops
# there ("Could not map attribute 0x80 ... Numerical result out of range"), More space's rehearsal and the real move must not.
# Usage (root, ntfs-3g, ntfsprogs, gcc): scattered.sh <empty folder>
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
repo="$(cd "$(dirname "$0")/../.." && pwd)"; cd "$1"; mkdir -p m
gcc -O2 -shared -fPIC -Wall -o rehearsal.so "${repo}/packages/floppaos-setup/rehearsal.c" -ldl
truncate -s 420M w.img; mkntfs -q -Q -F -L Windows w.img >/dev/null 2>&1
ntfs-3g w.img m; mountpoint -q m
python3 - <<'P'
import os
os.makedirs("m/Users/kian/Videos"); os.makedirs("m/t"); i = 0
try:
    while True:
        with open(f"m/t/{i}", "wb") as f: f.write(b"a" * 4096)
        i += 1
except OSError: pass
P
sync; umount m
python3 "${repo}/tools/space-test/where.py" w.img > at.json
ntfs-3g w.img m
python3 - <<'P'
import json, os
at = {int(k): v for k, v in json.load(open("at.json")).items()}
name = {os.stat(e.path).st_ino: e.path for e in os.scandir("m/t")}
half = max(at) // 2
for l, n in at.items():
    if l > half and l % 4 and n in name: os.remove(name.pop(n))    # back half: holes of three clusters, for the video
with open("m/Users/kian/Videos/video.mkv", "wb", 0) as f:
    for i in range(90): f.write(os.urandom(1 << 20))
for l, n in at.items():
    if n in name and (l > half or l % 2): os.remove(name.pop(n))   # front half: holes of one cluster
P
(cd m; find . -type f -print0 | sort -z | xargs -0 sha256sum) > sums; umount m
before="$(sha256sum < w.img)"; bad=0
# FloppaOS's quicker ntfsresize must do exactly what the original does
fast=/usr/lib/floppaos/ntfsresize
if [ -x "${fast}" ]; then
  for size in 270000000 280000000 300000000 350000000; do
    cp --sparse=always w.img one.img; cp --sparse=always w.img two.img
    "$(command -v ntfsresize)" --force --no-progress-bar --size $size one.img < /dev/null >/dev/null; "${fast}" --force --no-progress-bar --size $size two.img < /dev/null >/dev/null
    if cmp one.img two.img; then echo "ok    the quicker ntfsresize gives the same drive at ${size}"; else echo "FAIL  different at ${size}"; bad=1; fi
  done
  rm one.img two.img
fi
# the throwaway copy must not store the contents of moved files (here 90 MB, on a real drive maybe 90 GB)
ntfsclone --metadata --force --output meta.img w.img >/dev/null 2>&1; small=$(du -m meta.img | cut -f1)
LD_PRELOAD="$PWD/rehearsal.so" ntfsresize --force --no-progress-bar --size 280000000 meta.img < /dev/null >/dev/null 2>&1
grown=$(($(du -m meta.img | cut -f1) - small)); rm meta.img
if [ "${grown}" -lt 20 ]; then echo "ok    the copy grew by ${grown} MB only"; else echo "FAIL  the copy grew by ${grown} MB"; bad=1; fi
for size in 280000000 300000000; do
  if ntfsresize --no-action --force --no-progress-bar --size $size w.img > old.txt 2>&1; then echo "note  ntfsresize's own dry run passes at ${size}"; else grep ERROR old.txt; fi
  FLOPPAOS_REHEARSAL="$PWD/rehearsal.so" python3 - "${repo}" "$size" <<'P' || bad=1
import importlib.machinery, importlib.util, sys
load = importlib.machinery.SourceFileLoader("space", sys.argv[1] + "/packages/floppaos-setup/space")
m = importlib.util.module_from_spec(importlib.util.spec_from_loader("space", load)); load.exec_module(m)
m.rehearse("w.img", sys.argv[2]); print("ok    rehearsal passes at", sys.argv[2])
P
  if [ "$(sha256sum < w.img)" = "${before}" ]; then echo "ok    the rehearsal changed nothing on the drive"; else echo "FAIL  the drive was changed"; bad=1; fi
  cp --sparse=always w.img c.img; ntfsresize --force --no-progress-bar --size $size c.img < /dev/null > real.txt 2>&1 || { tail -3 real.txt; bad=1; }
  truncate -s $size c.img; ntfs-3g -o ro c.img m
  if (cd m; sha256sum --quiet -c ../sums); then echo "ok    after the real move all $(wc -l < sums) files are identical"; else echo "FAIL  files differ"; bad=1; fi; umount m
done
if ls /var/tmp/floppaos-rehearsal.img /dev/shm/floppaos-rehearsal.img 2>/dev/null; then echo "FAIL  the copy was left behind"; bad=1; fi
exit $bad
