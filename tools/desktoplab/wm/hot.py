#!/usr/bin/env python3
"""Where the window manager's time goes: perf script -F ip,sym,dso | c++filt | hot.py [LINES]. SPDX-License-Identifier: GPL-3.0-or-later"""
import collections
import re
import sys

inside, own, n = collections.Counter(), collections.Counter(), 0
for stack in sys.stdin.read().split("\n\n"):
    calls = [(re.sub(r"\+0x\w+$", "", m[1]), m[2].split("/")[-1]) for m in (re.match(r"\s*[0-9a-f]+ (.*) \((.*)\)$", line) for line in stack.split("\n")) if m]
    if not calls or any("destroyWorkspace" in c or "~Compositor" in c for c, _ in calls):
        continue
    n += 1
    own[calls[0][1]] += 1
    for k in {f"{c[:120]} [{d[:12]}]" for c, d in calls if "kwin" in d}:
        inside[k] += 1
print(n, "samples;", ", ".join(f"{k} {100 * v / n:.0f} %" for k, v in own.most_common(8)))
for k, v in inside.most_common(int(sys.argv[1]) if len(sys.argv) > 1 else 60):
    print(f"{100 * v / n:5.1f} {k}")
