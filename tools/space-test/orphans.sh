#!/usr/bin/env bash
# A Windows drive with clusters that are marked in use but belong to no file (report EM9JLU: 15 of them, chkdsk had not taken them
# away): our ntfsresize must go on without Windows, never write to them, and still stop at real errors.
# Usage (root, ntfs-3g, ntfsprogs): orphans.sh <empty folder> [ntfsresize]
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
cd "$1"; R="${2:-/usr/lib/floppaos/ntfsresize}"; repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." 2>/dev/null && pwd || true)"; mkdir -p m; bad=0
ok() { echo "ok    $1"; }; no() { echo "FAIL  $1"; bad=1; }
truncate -s 400M w.img; mkntfs -q -Q -F -L Windows w.img >/dev/null 2>&1
ntfs-3g w.img m; for i in $(seq 60); do head -c $((i * 40000)) /dev/urandom > "m/f$i"; done; mkdir m/d; cp m/f6* m/d; (cd m; find . -type f -print0 | sort -z | xargs -0 sha256sum) > sums; sync; umount m
# mark N free clusters from cluster FROM on (or, with "free", take a used one's mark away: a real error)
mark() { python3 - "$@" <<'P'
import re, subprocess, sys
f, start, n, how = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
t = subprocess.run(["ntfsinfo", "-f", "-v", "-i", "6", f], capture_output=True, text=True).stdout
lcn = int(re.search(r"0x0\s+0x([0-9a-f]+)\s+0x[0-9a-f]+", t.split("Dumping attribute $DATA")[1])[1], 16)
with open(f, "r+b") as h:
    h.seek(lcn * 4096); b = bytearray(h.read(400 * 32)); done = []
    c = start
    while len(done) < n:
        on = b[c // 8] >> (c % 8) & 1
        if on == (how == "free"): b[c // 8] ^= 1 << (c % 8); done.append(c)
        c += 1
    h.seek(lcn * 4096); h.write(b)
    if how == "orphan":
        for c in done: h.seek(c * 4096); h.write(b"ORPHAN" + bytes(4090))
print(*done)
P
}
cp --sparse=always w.img o.img; at="$(mark o.img 40000 15 orphan)"
if ntfsresize --info --force --no-progress-bar o.img > old.txt 2>&1; then no "the original tool was expected to refuse"; else ok "the original tool refuses: $(grep -c extra old.txt) lines \"extra cluster\""; fi
"$R" --info --force --no-progress-bar o.img > new.txt 2>&1 && ok "ours goes on: $(grep 'You might' new.txt | cut -c1-60)" || { no "ours stops"; tail -5 new.txt; }
least=$(grep -oE "resize at [0-9]+" new.txt | grep -oE "[0-9]+"); last=${at##* }
[ "$least" -gt $((last * 4096)) ] && ok "it can't get smaller than the last of them" || no "it could cut them off"
"$R" --force --force --size 250M --no-progress-bar o.img < /dev/null > real.txt 2>&1 || { no "the real move"; tail -5 real.txt; }
truncate -s 250000384 o.img
python3 - o.img $at <<'P' && ok "nobody wrote to them" || no "somebody wrote to them"
import sys
h = open(sys.argv[1], "rb")
for c in map(int, sys.argv[2:]):
    h.seek(c * 4096); assert h.read(6) == b"ORPHAN", c
P
"$R" --info --force --no-progress-bar o.img > again.txt 2>&1 && ok "the smaller drive is fine too" || { no "the smaller drive"; tail -4 again.txt; }
ntfs-3g -o ro o.img m; (cd m; sha256sum --quiet -c ../sums) && ok "all $(wc -l < sums) files are identical" || no "files differ"; umount m
cp --sparse=always w.img o.img; mark o.img 0 1 free >/dev/null
if "$R" --info --force --no-progress-bar o.img > miss.txt 2>&1; then no "a file's cluster marked as free must stop it"; else ok "a real error still stops it: $(grep -m1 missing miss.txt | cut -c1-70)"; fi
cp --sparse=always w.img o.img; mark o.img 40000 15 orphan >/dev/null; rm -f c.img
ntfsclone --metadata --force --ignore-fs-check --output c.img o.img >clone.txt 2>&1 && "$R" --force --force --size 250M --no-progress-bar c.img < /dev/null >/dev/null 2>&1 && ok "the rehearsal's copy works too" || { no "the rehearsal's copy"; tail -3 clone.txt; }
exit $bad
