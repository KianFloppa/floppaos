# Every setting of the pages Taskbar and Desktop icons in a real Plasma: set it, read it back, also after Plasma was started again.
# Run by panel-test.sh. SPDX-License-Identifier: GPL-3.0-or-later
import json
import subprocess
import sys
import time


def ask(*a):
    return json.loads(subprocess.run(a, capture_output=True, text=True, timeout=60).stdout.strip().splitlines()[-1])


BAR, ICONS = "/tmp/taskbar-look", "/tmp/desktop-icons"
SETS = [("size", "large", "size", 68), ("size", "small", "size", 40), ("size", "huge", "size", 84), ("size", "normal", "size", 54), ("edge", "top", "edge", "top"), ("edge", "bottom", "edge", "bottom"),
        ("hide", "windows", "hide", "dodgewindows"), ("hide", "always", "hide", "autohide"), ("hide", "never", "hide", "none"), ("glass", "clear", "glass", "translucent"), ("glass", "auto", "glass", "adaptive"), ("glass", "solid", "glass", "opaque"),
        ("floating", "on", "floating", True), ("floating", "off", "floating", False), ("names", "on", "names", True), ("group", "off", "group", False), ("group", "on", "group", True), ("names", "off", "names", False), ("room", "large", "room", 3), ("room", "small", "room", 0), ("room", "normal", "room", 1),
        ("previews", "off", "previews", False), ("previews", "on", "previews", True), ("here", "on", "here", True), ("here", "off", "here", False), ("desk", "off", "desk", False), ("desk", "on", "desk", True), ("sound", "off", "sound", False), ("sound", "on", "sound", True),
        ("minimize", "off", "minimize", False), ("minimize", "on", "minimize", True), ("wheel", "switch", "wheel", 1), ("wheel", "volume", "wheel", 3), ("wheel", "nothing", "wheel", 0), ("middle", "close", "middle", 1), ("middle", "nothing", "middle", 0), ("middle", "new", "middle", 2),
        ("seconds", "on", "seconds", True), ("seconds", "off", "seconds", False), ("date", "off", "date", False), ("date", "on", "date", True), ("hours", "12", "day24", 0), ("hours", "24", "day24", 2),
        ("mic", "wide", "mic", "wide"), ("mic", "off", "mic", "off"), ("mic", "small", "mic", "small")]
bad = 0


def check(what, now, want):
    global bad
    if now != want:
        bad += 1
        print("FAIL", what, now, "instead of", want, flush=True)


first = ask(BAR, "--facts")
print("taskbar", first, flush=True)
for key, value, fact, want in SETS:
    said = ask(BAR, "--set", key, value)
    check(f"{key} {value} answer", said.get("wrong"), "")
    time.sleep(0.3)
    check(f"{key} {value}", ask(BAR, "--facts").get(fact), want)
print("desktop", ask(ICONS, "--facts"), flush=True)
for key, values in {"size": range(7), "room": range(3), "lines": (1, 4, 2), "sort": (1, 4, 0), "columns": (1, 0), "right": (1, 0)}.items():
    for n in values:
        check(f"icons {key} {n} answer", ask(ICONS, "--set", key, str(n)).get("wrong"), "")
        check(f"icons {key} {n}", ask(ICONS, "--facts").get(key), n)
for key in ("locked", "previews", "tips"):
    for n in (1, 0):
        ask(ICONS, "--set", key, str(n))
        check(f"icons {key} {n}", ask(ICONS, "--facts").get(key), n == 1)
# what stays after the next login
for a in ((BAR, "--set", "size", "large"), (BAR, "--set", "names", "on"), (BAR, "--set", "seconds", "on"), (BAR, "--center", "on"), (ICONS, "--set", "size", "5")):
    ask(*a)
time.sleep(12)
subprocess.run(["kquitapp6", "plasmashell"])
time.sleep(3)
subprocess.Popen(["plasmashell"], stdout=subprocess.DEVNULL, stderr=open("/tmp/out/shell.log", "a"))
time.sleep(13)
f, i = ask(BAR, "--facts"), ask(ICONS, "--facts")
print("after a new start", f, i, flush=True)
check("stays", [f.get(k) for k in ("size", "names", "seconds", "center")] + [i.get("size")], [68, True, True, True, 5])
print("ALL SETTINGS OK" if not bad else f"{bad} settings are wrong", flush=True)
sys.exit(bad > 0)
