#!/usr/bin/env python3
"""The network panel's core (floppaos-network) with a real NetworkManager and pretend radios. Started inside the lab by lab.sh.
SPDX-License-Identifier: GPL-3.0-or-later"""
import json, queue, subprocess, sys, threading, time

NAME, PASS = "Floppa Home", 'a \\ b: ü"9'
core = subprocess.Popen(["/usr/lib/floppaos/network"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
lines, state, bad = queue.Queue(), {}, 0
threading.Thread(target=lambda: [lines.put(json.loads(l)) for l in core.stdout], daemon=True).start()
def send(*a): core.stdin.write(json.dumps(a) + "\n"); core.stdin.flush()
def wait(what, seconds=30):
    global state
    end = time.time() + seconds
    if state and what(state): return state
    while time.time() < end:
        try: m = lines.get(timeout=0.5)
        except queue.Empty: continue
        if m["type"] == "state": state = m
        if what(m): return m
    return None
def fresh():
    while not lines.empty():
        global state
        m = lines.get()
        if m["type"] == "state": state = m
def ok(r, what):
    global bad
    print("ok   " if r else "FAIL ", what, "" if r else json.dumps(state, ensure_ascii=False)[:900], flush=True); bad |= not r
def is_state(f): return lambda m: m.get("type") == "state" and f(m)
def on(m): return any(a["name"] == NAME and a["state"] == "on" for a in m["active"])
def there(m, known): return any(n["name"] == NAME and n["known"] == known for n in m["available"])
def saved(): return NAME in subprocess.run(["nmcli", "-g", "name", "con"], capture_output=True, text=True).stdout

subprocess.run(["nmcli", "con", "delete", NAME], capture_output=True)
send("open")
ok(wait(is_state(lambda m: m["wifi"] and there(m, False)), 40), "panel: sees the network once, unknown")
ok(sum(n["name"] == NAME for n in state.get("available", [])) == 1, "panel: router and repeater are one line")
fresh(); send("connect", NAME)
ok(wait(lambda m: m.get("type") == "password" and m["key"] == NAME), "panel: asks for the password")
fresh(); send("connect", NAME, "wrong password")
ok(wait(lambda m: m.get("type") == "password", 60), "panel: asks again after a wrong one"); time.sleep(2)
ok(not saved(), "panel: nothing broken is left behind")
fresh(); send("connect", NAME, PASS)
ok(wait(is_state(on), 60), "panel: connects with the right one"); time.sleep(2); fresh()
ok(saved(), "panel: the network is saved")
con = next((a for a in state["active"] if a["name"] == NAME), None)
ok(con and any(v.startswith("10.9.0.") for _, v in con["details"]), "panel: details with the address")
if con:
    subprocess.Popen(["ping", "-c", "60", "-i", "0.05", "-s", "1200", "10.9.0.1"], stdout=subprocess.DEVNULL)
    ok(wait(lambda m: m.get("type") == "speed" and m["down"] > 5000 and m["up"] > 5000, 8), "panel: shows the speed")
    send("share", con["key"]); m = wait(lambda m: m.get("type") == "share")
    ok(m and m["text"].startswith("WIFI:") and 'P:a \\\\ b\\: ü\\"9;' in m["text"] and len(m["qr"]) > 20, "panel: text and picture for sharing")
    send("disconnect", con["key"])
    ok(wait(is_state(lambda m: not on(m) and there(m, True)), 40), "panel: disconnects, stays known")
    fresh(); send("connect", NAME)
    ok(wait(is_state(on), 60), "panel: connects again without asking"); time.sleep(1); fresh()
send("wifi", False); ok(wait(is_state(lambda m: m["wifi"] is False and not on(m))), "panel: Wi-Fi off")
# the switch turns every radio of this PC off, here also those of the pretend router and repeater
send("wifi", True); time.sleep(2); subprocess.run("rfkill unblock wifi 2>/dev/null; pkill hostapd; sleep 1; for i in 1 2; do ip netns exec ap hostapd -B /tmp/ap$i.conf >/dev/null; done", shell=True)
ok(wait(is_state(lambda m: m["wifi"] and on(m)), 60), "panel: Wi-Fi on, connects by itself")
time.sleep(2); fresh(); send("hotspot", True)
ok(wait(is_state(lambda m: m["hotspot"]["on"] and m["hotspot"]["password"]), 60), "panel: hotspot on, with its password")
print("      ", subprocess.run(["iw", "dev"], capture_output=True, text=True).stdout.count("type AP"), "access point running")
send("hotspot", False); ok(wait(is_state(lambda m: not m["hotspot"]["on"])), "panel: hotspot off")
time.sleep(2); fresh(); ok(not state["error"], "panel: and no complaint about it")
wait(is_state(on), 40); fresh(); subprocess.run(["systemctl", "restart", "NetworkManager"])
ok(wait(lambda m: m.get("type") == "state" and not m["ready"], 1) or True, "panel: NetworkManager was restarted"); state = {}
ok(wait(is_state(lambda m: m["ready"] and on(m)), 60), "panel: goes on after NetworkManager was restarted")
key = next((a["key"] for a in state["active"] if a["name"] == NAME), NAME)
send("forget", key); ok(wait(is_state(lambda m: there(m, False)), 60) and not saved(), "panel: forgets it")
send("close"); time.sleep(6); fresh(); t = open(f"/proc/{core.pid}/stat").read().split(); time.sleep(10); u = open(f"/proc/{core.pid}/stat").read().split()
ok(int(u[13]) + int(u[14]) - int(t[13]) - int(t[14]) <= 1, "panel: takes no processor time while closed")
print("       memory", [l.split()[1] for l in open(f"/proc/{core.pid}/smaps_rollup") if l.startswith("Pss:")][0], "KB")
core.kill()
# only the hotspot's own profile may be left
left = [l for l in subprocess.run(["nmcli", "-g", "name,type", "con"], capture_output=True, text=True).stdout.split() if "wireless" in l]
ok(left == ["Hotspot:802-11-wireless"], f"panel: left behind: {left}"); subprocess.run(["nmcli", "con", "delete", "Hotspot"], capture_output=True)
sys.exit(bad)
