#!/bin/bash
# The exact words tool.cpp.in starts work with, on a real system with systemd: does it live as long as the work, and is its end
# written down? $1: the program from test-alive.cpp. SPDX-License-Identifier: GPL-2.0-or-later
set -u; cd "$(dirname "$0")"; T=$(mktemp -d); L="$XDG_RUNTIME_DIR/floppaos-page-test.log"; rm -f "$L"
printf '#!/bin/sh\necho start; sleep 14; echo end; exit 3\n' > "$T/work"; chmod +x "$T/work"
mapfile -t part < <(python3 -I - "$T/work" <<'P'
import re, sys
t = open("tool.cpp.in").read()
words = [w for w in re.findall(r'QStringLiteral\("((?:[^"\\]|\\.)*)"\)', t[t.index("p.setArguments("):t.index("p.startDetached()")])]
for w in words:
    print(w.replace('\\"', '"').replace("@COMMAND@", sys.argv[1]))
P
)
"$1" >/dev/null || exit 1
setsid /bin/sh "${part[@]:0:7}" "$L" --install --more &
sleep 9; p=$(head -1 "$L")   # longer than the page waits for a sign of life
grep -aq floppaos-page "/proc/$p/cmdline" || { echo "after 9 seconds the page would not find it any more: number '$p'"; exit 1; }
grep -q 'run-.*scope' "/proc/$p/cgroup" || { echo "not in a group of its own"; exit 1; }
sleep 8; [ "$(tail -1 "$L")" = "exit 3" ] && grep -qx end "$L"
