#!/usr/bin/env python3
"""Started inside the lab (make.sh): the panel's program with the real BlueZ. hci0 is this PC, hci1 plays the other device.
What comes from outside is answered by the default agent, here a stand-in for KDE's.  SPDX-License-Identifier: GPL-3.0-or-later"""
import json, os, queue, subprocess, sys, threading, time
import dbus, dbus.mainloop.glib, dbus.service
from gi.repository import GLib

bad, SLOW = 0, 1 if os.path.exists("/dev/kvm") or "hypervisor" in open("/proc/cpuinfo").read() else 4
def ok(good, what, more=""):
    global bad
    print("ok   " if good else "FAIL ", what, "" if good else more or json.dumps(state)[:1500], flush=True); bad |= not good
    if not good: [print(f"         {t - trace[-1][0]:8.2f} {w}", flush=True) for t, w in trace[-25:]]
    note("== " + what)

# ---- the other side
dbus.mainloop.glib.DBusGMainLoop(set_as_default=True); bus = dbus.SystemBus(); E = lambda n: dbus.DBusException("", name="org.bluez.Error." + n)
class Agent(dbus.service.Object):
    """Answers for the other device, and for everything from outside"""
    asked, yes, type_ = [], True, None
    def say(s, *a): note("other side: " + " ".join(str(x) for x in a)); s.asked.append([str(x) for x in a])
    @dbus.service.method("org.bluez.Agent1", "ou")
    def RequestConfirmation(s, d, n):
        s.say("confirm", d, f"{n:06d}")
        if not s.yes: raise E("Rejected")
    @dbus.service.method("org.bluez.Agent1", "o")
    def RequestAuthorization(s, d): s.say("allow", d)
    @dbus.service.method("org.bluez.Agent1", "os")
    def AuthorizeService(s, d, u): s.say("service", d, u)
    @dbus.service.method("org.bluez.Agent1", "ouq")
    def DisplayPasskey(s, d, n, e): s.say("show", d, f"{n:06d}")
    @dbus.service.method("org.bluez.Agent1", "o", "u", async_callbacks=("give", "no"))
    def RequestPasskey(s, d, give, no):
        """Types what the panel shows, as a person would"""
        s.say("type", d); end = time.time() + 20
        def look():
            p = (state or {}).get("pair") or {}
            if p.get("step") == "show": give(dbus.UInt32(int(p["code"]) if s.yes else 1)); return False
            if time.time() > end: no(E("Canceled")); return False
            return True
        GLib.timeout_add(100, look)
    @dbus.service.method("org.bluez.Agent1")
    def Cancel(s): s.say("cancel")
    @dbus.service.method("org.bluez.Agent1")
    def Release(s): pass
class Here(dbus.service.Object):
    """What a Low Energy device calls into the air"""
    @dbus.service.method("org.freedesktop.DBus.Properties", "s", "a{sv}")
    def GetAll(s, i): return {"Type": "peripheral", "LocalName": "Lab keyboard", "Appearance": dbus.UInt16(961), "Discoverable": True}
    @dbus.service.method("org.bluez.LEAdvertisement1")
    def Release(s): pass
here = Here(bus, "/here")
agent = Agent(bus, "/kde"); other = dbus.bus.BusConnection(os.environ.get("DBUS_SYSTEM_BUS_ADDRESS", "unix:path=/run/dbus/system_bus_socket"), mainloop=dbus.mainloop.NULL_MAIN_LOOP)
threading.Thread(target=GLib.MainLoop().run, daemon=True).start()
def can(what):
    me = dbus.ObjectPath("/kde")
    m = dbus.Interface(bus.get_object("org.bluez", "/org/bluez", introspect=False), "org.bluez.AgentManager1")
    try: m.UnregisterAgent(me)
    except dbus.DBusException: pass
    m.RegisterAgent(me, what); m.RequestDefaultAgent(me); agent.asked.clear(); agent.yes = True
def put(p, i, k, v): other.get_object("org.bluez", p, introspect=False).Set(i, k, dbus.Boolean(v, variant_level=1), dbus_interface="org.freedesktop.DBus.Properties")
def get(p, i, k): return other.get_object("org.bluez", p, introspect=False).Get(i, k, dbus_interface="org.freedesktop.DBus.Properties")

# ---- the panel's program
state, lines, count, others = None, queue.Queue(), 0, []
trace = []      # what was said when, shown when something fails
def note(t): trace.append((time.time(), t))
def bluez():
    p = subprocess.Popen(["/usr/lib/bluetooth/bluetoothd", "-n"], stderr=subprocess.PIPE, text=True); log = []; threading.Thread(target=lambda: log.extend(p.stderr), daemon=True).start(); p.log = log; return p
def read(wait):
    global state, count
    try: m = lines.get(timeout=wait)
    except queue.Empty: return False
    count += 1
    if m["type"] == "state":
        state = m; now = json.dumps({"pair": m["pair"], "error": m["error"], "searching": m["searching"], "found": [f["key"][-26:] for f in m["found"]], "devices": [(d["key"][-26:], d["state"]) for d in m["devices"]]})
        if not trace or trace[-1][1] != now: note(now)
    else: others.append(m)
    return True
def until(what, seconds=20):
    end = time.time() + seconds * SLOW
    while True:
        while not lines.empty(): read(0)
        if state and what(state): return True
        if time.time() > end: return False
        read(0.2)
def say(*a): note("> " + json.dumps(a)); core.stdin.write(json.dumps(a) + "\n"); core.stdin.flush()
ours = lambda l: [d for d in state[l] if d["key"].startswith("/org/bluez/hci0/")]
the = lambda: next(iter(ours("devices") + ours("found")), None)
step = lambda s: lambda m: (m["pair"] or {}).get("step") == s
paired = lambda m: m["pair"] is None and any(d["details"][2 if d["details"][1][0] == "Address" else 3][1] == "Yes" for d in ours("devices"))

def clean():
    """Both sides know nothing of each other. It is done behind the back of the program, so wait until it knows too: on a fast PC the next click
    would be about the device from before"""
    say("search", False)
    for a in ("/org/bluez/hci0", "/org/bluez/hci1"):
        for p in [p for p in other.get_object("org.bluez", "/", introspect=False).GetManagedObjects(dbus_interface="org.freedesktop.DBus.ObjectManager") if p.startswith(a + "/dev_") and p.count("/") == 4]:
            try: other.get_object("org.bluez", a, introspect=False).RemoveDevice(dbus.ObjectPath(p), dbus_interface="org.bluez.Adapter1")
            except dbus.DBusException: pass
    until(lambda m: not m["pair"] and not m["adding"] and not ours("devices") and not ours("found"), 10); put("/org/bluez/hci1", "org.bluez.Adapter1", "Discoverable", True); put("/org/bluez/hci1", "org.bluez.Adapter1", "Pairable", True)
    if kind == "L":
        air_ = dbus.Interface(bus.get_object("org.bluez", "/org/bluez/hci1", introspect=False), "org.bluez.LEAdvertisingManager1"); o = dbus.ObjectPath("/here")
        try: air_.UnregisterAdvertisement(o)
        except dbus.DBusException: pass
        r = queue.Queue(); air_.RegisterAdvertisement(o, dbus.Dictionary({}, "sv"), reply_handler=lambda: r.put(""), error_handler=r.put)   # it asks back
        if e := r.get(timeout=30): print("       no advertisement:", e)
def search():
    say("search", True); r = until(lambda m: ours("found"), 30)
    if not r: print("      ", [str(x) for x in other.get_object("org.bluez", "/", introspect=False).GetManagedObjects(dbus_interface="org.freedesktop.DBus.ObjectManager")])
    return r
def chips(kind, bz=True):
    """Two pretend chips; "B" classic only, "L" Low Energy only"""
    p = subprocess.Popen(["/lab/btvirt", "-l2"] + ([f"-{kind}"] if kind else []), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return p

daemon = bluez(); time.sleep(1 * SLOW); air = chips("B")
core = subprocess.Popen(["/lab/bluetooth"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
threading.Thread(target=lambda: [lines.put(json.loads(l)) for l in core.stdout], daemon=True).start()
try:
    say("open"); ok(until(lambda m: m["ready"] and m["there"], 30), "sees BlueZ and a chip")
    if not until(lambda m: m["on"], 5): say("power", True)
    ok(until(lambda m: m["on"]), "Bluetooth is on"); until(lambda m: False, 2); can("DisplayYesNo")

    for kind, name in (("B", "classic"), ("L", "Low Energy")):
        if kind == "L":
            air.kill(); air.wait(); ok(until(lambda m: not m["there"] or not m["on"]), "the chips are pulled out"); air = chips("L")
            if not until(lambda m: m["on"], 8): say("power", True)
            ok(until(lambda m: m["on"]), "and others are plugged in"); until(lambda m: False, 3); say("close"); say("open")
        can("DisplayYesNo"); clean(); ok(search(), f"{name}: finds the other one"); ok(kind == "B" or (the()["name"], the()["kind"]) == ("Lab keyboard", "keyboard"), f"{name}: knows what it is", the()); say("pair", the()["key"]); r = until(step("confirm")); n = (state["pair"] or {}).get("code"); ok(r and n and len(n) == 6, f"{name}: asks if the number is the same")
        time.sleep(1); ok(["confirm", n] in [[a[0], a[2]] for a in agent.asked if len(a) == 3], f"{name}: it is the same on the other one, which asked KDE's stand-in", agent.asked); ok(all("/hci1/" in a[1] for a in agent.asked if len(a) > 1), f"{name}: and that one was asked nothing about our side", agent.asked)
        say("answer", True); ok(until(paired, 40), f"{name}: paired"); print("       it says:", state["error"] or "nothing"); d = ours("devices")[0]["key"]
        ok(get(d, "org.bluez.Device1", "Paired") and get(d, "org.bluez.Device1", "Trusted"), f"{name}: BlueZ says so too, and trusts it"); ok(not state["adding"], f"{name}: the search is over")
        if the()["state"] == "on": say("disconnect", d); ok(until(lambda m: the() and the()["state"] == "off"), f"{name}: disconnects")
        until(lambda m: False, 1); say("connect", d); ok(until(lambda m: the() and the()["state"] in ("on", "off") and (the()["state"] == "on" or m["error"])), f"{name}: connects again, or says why not"); print("       it says:", the()["state"], state["error"])
        say("forget", d); ok(until(lambda m: not ours("devices")), f"{name}: forgets it")

        can("DisplayYesNo"); clean(); search(); say("pair", the()["key"]); until(step("confirm")); say("answer", False); ok(until(lambda m: not m["pair"]) and not paired(state) and not state["error"], f"{name}: no: not paired, no complaint")
        can("DisplayYesNo"); clean(); search(); agent.yes = False; say("pair", the()["key"]); until(step("confirm")); time.sleep(1); say("answer", True); ok(until(lambda m: not m["pair"] and m["error"]) and not paired(state) and "not there any more" not in state["error"], f"{name}: the other one says no: says so"); print("       it says:", state["error"])
        # the pretend classic chip always asks, a real one does not
        can("NoInputNoOutput"); clean(); search(); say("pair", the()["key"]); r = until(lambda m: paired(m) or kind == "B" and step("confirm")(m), 40); say("answer", True); ok(r and until(paired, 40), f"{name}: a device without buttons pairs" + (" without a question" if kind == "L" else ""), agent.asked)
        can("DisplayYesNo"); clean(); search(); say("pair", the()["key"]); until(step("confirm")); say("cancel"); ok(until(lambda m: not m["pair"]) and not paired(state) and not state["error"], f"{name}: cancel")
        can("DisplayYesNo"); clean(); search(); agent.yes = False; d = the()["key"]; say("pair", d); until(step("confirm")); until(lambda m: not m["pair"], 3); say("answer", True, d, "000000"); ok(until(lambda m: not m["pair"] and m["error"]), f"{name}: the other one says no first: says so"); print("       it says:", state["error"])
        can("DisplayYesNo"); clean(); search(); d = the()["key"]; other.get_object("org.bluez", "/org/bluez/hci0", introspect=False).RemoveDevice(dbus.ObjectPath(d), dbus_interface="org.bluez.Adapter1"); say("pair", d); ok(until(lambda m: m["error"] or m["pair"]), f"{name}: a click on what just went away does not go unanswered"); say("cancel"); until(lambda m: not m["pair"])
    # Low Energy: numbers that are typed
    can("KeyboardOnly"); clean(); search(); say("pair", the()["key"]); ok(until(step("show")) and len(state["pair"]["code"]) == 6, "a keyboard: shows the number to type there"); ok(until(paired, 40), "typed there: paired")
    can("KeyboardOnly"); clean(); search(); agent.yes = False; say("pair", the()["key"]); ok(until(lambda m: not m["pair"] and m["error"], 40), "a wrong number: says so"); print("       it says:", state["error"])
    can("DisplayOnly"); clean(); search(); say("pair", the()["key"]); ok(until(step("type")), "a display: asks for its number"); end = time.time() + 5 * SLOW
    while time.time() < end and not any(a[0] == "show" for a in agent.asked): time.sleep(0.1)
    n = next((a[2] for a in agent.asked if a[0] == "show"), "0"); say("answer", n); ok(until(paired, 40), "typed here: paired")

    # off and on, over the kernel's own switch
    say("power", False); ok(until(lambda m: not m["on"]) and not ours("devices"), "off"); time.sleep(1)
    soft = [open(f"/sys/class/rfkill/{r}/soft").read().strip() for r in os.listdir("/sys/class/rfkill")]; ok(set(soft) == {"1"}, "the kernel says so too", soft)
    say("power", True); ok(until(lambda m: m["on"] and ours("devices")), "on, and still paired")
    daemon.terminate(); daemon.wait(); ok(until(lambda m: not m["ready"]), "BlueZ ends"); daemon = bluez(); ok(until(lambda m: m["ready"] and m["there"]), "and is back")
    if not until(lambda m: m["on"], 5): say("power", True)
    ok(until(lambda m: m["on"] and ours("devices")), "it still knows the paired one"); say("close"); until(lambda m: False, 4)
    p = f"/proc/{core.pid}/"; used = lambda: (open(p + "stat").read().split()[13:15], next(l.split()[1] for l in open(p + "status") if l.startswith("voluntary"))); u = used(); n = count; until(lambda m: False, 10 / SLOW); w = used(); ok(u == w and n == count, "asleep while closed: no processor time, not once awake", (u, w))
    print("       memory", [l.split()[1] for l in open(p + "smaps_rollup") if l.startswith("Pss:")][0], "KB")
    core.stdin.close(); ok(core.wait(5) == 0, "ends with the panel")
except Exception:
    import traceback; traceback.print_exc(); bad = 1
if bad: print("".join(daemon.log[-40:]))
core.kill(); air.kill(); daemon.kill(); sys.stdout.flush(); os._exit(bad)
