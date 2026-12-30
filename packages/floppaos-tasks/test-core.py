#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""A pretend core: speaks the lines of docs/floppa-desktop.md, without windows. FLOPPAOS_TASKS=test-core.py starts it instead of the real one.
What it is told goes into the file $TASKS_LOG. $TASKS_STATE is a file with a state to begin with; when it changes (SIGUSR1) it is read again."""
import json, os, signal, sys

LOG, FILE = os.environ.get("TASKS_LOG"), os.environ.get("TASKS_STATE")
FIRST = {"apps": [], "desktops": [{"id": "d1", "name": "Desktop 1"}, {"id": "d2", "name": "Desktop 2"}], "desktop": "d1", "wrong": ""}
state = json.load(open(FILE)) if FILE else FIRST

def say():
    sys.stdout.write(json.dumps(state) + "\n"); sys.stdout.flush()
def again(*_):
    global state
    state = json.load(open(FILE)); say()
def windows(): return [(a, w) for a in state["apps"] for w in a["windows"]]
def active(win):
    for _, w in windows(): w["active"] = w["id"] == win

signal.signal(signal.SIGUSR1, again)
while line := sys.stdin.readline():
    do, *a = json.loads(line)
    if LOG: open(LOG, "a").write(line)
    w = next((w for _, w in windows() if a and w["id"] == a[0]), None)
    if do == "die": sys.exit(1)
    if do == "set" and "pins" in a[0]:
        ids = [p.removeprefix("applications:") for p in a[0]["pins"] or []]
        for x in state["apps"]: x["pinned"] = x["id"] in ids
        for i in ids:
            if not any(x["id"] == i for x in state["apps"]): state["apps"].append({"id": i, "launcher": "applications:" + i, "name": i.removesuffix(".desktop").split(".")[-1].capitalize(), "icon": i.removesuffix(".desktop"), "pinned": True, "windows": []})
        state["apps"] = [x for x in state["apps"] if x["pinned"] or x["windows"]]
        state["apps"].sort(key=lambda x: ids.index(x["id"]) if x["id"] in ids else 99)
    elif w is None: continue
    elif do == "activate" or do == "toggle" and not w["active"]: active(a[0]); w["minimized"] = False
    elif do in ("minimize", "toggle"): w["active"], w["minimized"] = False, True
    elif do == "close" or do == "kill":
        for x in state["apps"]: x["windows"] = [v for v in x["windows"] if v is not w]
        state["apps"] = [x for x in state["apps"] if x["pinned"] or x["windows"]]
    elif do == "mute": w["muted"] = a[1]
    elif do == "volume": w["volume"] = max(0, min(100, w.get("volume", 100) + a[1]))
    elif do == "desktop": w["desktops"], w["allDesktops"] = [] if a[1] == "all" else [a[1]], a[1] == "all"
    elif do in ("above", "below", "fullscreen"): w[do] = not w.get(do)
    elif do == "maximize": w["maximized"] = not w["maximized"]
    else: continue
    say()
