# SPDX-License-Identifier: GPL-3.0-or-later
"""The core of the drives panel with a pretend UDisks2 on a D-Bus of its own: python3 test.py <the program "drives"> [--measure].
Needs dbus-daemon, python-dbus, python-gobject. No real drive is touched."""
import atexit, json, os, queue, subprocess, sys, tempfile, threading, time
from pathlib import Path
import dbus, dbus.mainloop.glib, dbus.service
from gi.repository import GLib

U, PROPS, OM, O, TEST = "org.freedesktop.UDisks2", "org.freedesktop.DBus.Properties", "org.freedesktop.DBus.ObjectManager", dbus.ObjectPath, "org.floppaos.Test"
B, D, F, C, J = (f"{U}.{n}" for n in ("Block", "Drive", "Filesystem", "Encrypted", "Job")); P = "/org/freedesktop/UDisks2"
raw = lambda t: dbus.ByteArray(t.encode() + b"\0"); points = lambda *l: dbus.Array([raw(x) for x in l], "ay")
def err(n, t=""): return dbus.DBusException(t, name=f"{U}.Error.{n}")
class Obj(dbus.service.Object):
    def __init__(s, bus, path, ifaces): super().__init__(bus, path); s.p, s.i = path, ifaces; s.bad = None; s.slow = 60
    @dbus.service.signal(PROPS, "sa{sv}as")
    def PropertiesChanged(s, i, c, n): pass
    def set(s, i, **k): s.i[i].update(k); s.PropertiesChanged(i, dbus.Dictionary(k, "sv"), [])
    def later(s, what, ok, no, *r):
        S.told.append(f"{what} {s.p.split('/')[-1]}")
        def go():
            if s.bad: b, s.bad = s.bad, None; no(err(*b))
            else: ok(*[y for y in [x() if callable(x) else x for x in r] if y is not None])
            return False
        GLib.timeout_add(s.slow, go)
class Vol(Obj):
    @dbus.service.method(F, "a{sv}", "s", async_callbacks=("ok", "no"))
    def Mount(s, o, ok, no): at = f"{S.tmp}/media/{s.i[B]['IdLabel'] or 'x'}"; s.later("mount", ok, no, lambda: (os.makedirs(at, exist_ok=True), s.set(F, MountPoints=points(at)), at)[2])
    @dbus.service.method(F, "a{sv}", async_callbacks=("ok", "no"))
    def Unmount(s, o, ok, no): s.later("unmount", ok, no, lambda: s.set(F, MountPoints=points()))
    @dbus.service.method(F, "a{sv}", "b", async_callbacks=("ok", "no"))
    def Repair(s, o, ok, no): s.later("repair", ok, no, True)
    @dbus.service.method(C, "sa{sv}", "o", async_callbacks=("ok", "no"))
    def Unlock(s, w, o, ok, no):
        if w != "right": s.bad = ("Failed", "Error unlocking /dev/sdc1: Failed to activate device: Incorrect passphrase")
        s.later("unlock", ok, no, lambda: O(S.vol("dm_2d0", s.i[B]["Drive"], "Secret", inside=s.p).p))
    @dbus.service.method(C, "a{sv}", async_callbacks=("ok", "no"))
    def Lock(s, o, ok, no): s.later("lock", ok, no, lambda: S.gone(S.o[P + "/block_devices/dm_2d0"]))
class Drive(Obj):
    def away(s): [S.gone(v) for v in list(S.o.values()) if v.i.get(B, {}).get("Drive") == s.p]; S.gone(s)
    @dbus.service.method(D, "a{sv}", async_callbacks=("ok", "no"))
    def PowerOff(s, o, ok, no): s.later("off", ok, no, s.away)
    @dbus.service.method(D, "a{sv}", async_callbacks=("ok", "no"))
    def Eject(s, o, ok, no): s.later("eject", ok, no, lambda: [S.gone(v) for v in list(S.o.values()) if v.i.get(B, {}).get("Drive") == s.p] and None)
class Top(Obj):
    @dbus.service.method(OM, "", "a{oa{sa{sv}}}")
    def GetManagedObjects(s): return dbus.Dictionary({O(p): S.props(o) for p, o in S.o.items()}, "oa{sa{sv}}")
    @dbus.service.signal(OM, "oa{sa{sv}}")
    def InterfacesAdded(s, o, i): pass
    @dbus.service.signal(OM, "oas")
    def InterfacesRemoved(s, o, i): pass
class Ctl(Obj):
    @dbus.service.method(TEST, "s", "s")
    def do(s, code): return json.dumps(eval(code, {**globals(), "S": S}), default=str)
class Service:
    def __init__(s, bus, tmp):
        s.bus, s.o, s.told, s.tmp = bus, {}, [], tmp; s.top = Top(bus, P, {}); s.ctl = Ctl(bus, "/test", {})
        s.drive("Samsung_SSD", Vendor="", Model="Samsung SSD 980", ConnectionBus="", Removable=False, MediaRemovable=False, Ejectable=False, CanPowerOff=False); s.vol("nvme0n1p2", "Samsung_SSD", "root", at="/"); s.vol("nvme0n1p3", "Samsung_SSD", "Games")
        s.stick("sda", "Kingston", "STICK")
    def props(s, o): return dbus.Dictionary({i: dbus.Dictionary(p, "sv") for i, p in o.i.items()}, "sa{sv}")
    def add(s, kind, path, i): o = s.o[path] = kind(s.bus, path, i); s.top.InterfacesAdded(O(path), s.props(o)); return o
    def gone(s, o):
        if s.o.pop(o.p, None): o.remove_from_connection(); s.top.InterfacesRemoved(O(o.p), dbus.Array(list(o.i), "s"))
    def drive(s, n, **k): return s.add(Drive, f"{P}/drives/{n}", {D: {"Vendor": "", "Model": n, "ConnectionBus": "usb", "Removable": True, "MediaRemovable": True, "Ejectable": True, "CanPowerOff": True, "Optical": False, "Media": "", "Size": dbus.UInt64(32 * 10**9), **k}})
    def vol(s, n, d, label="", at=None, inside="/", kind=F, size=31_999_000_000, **k): return s.add(Vol, f"{P}/block_devices/{n}", {B: {"Drive": O(d if d.startswith("/") else f"{P}/drives/{d}"), "IdLabel": label, "HintName": "", "Size": dbus.UInt64(size), "HintIgnore": False, "ReadOnly": False, "CryptoBackingDevice": O(inside), **k}, **({kind: {"MountPoints": points(*[at] if at else [])} if kind == F else {"x": 1}} if kind else {})})
    def stick(s, dev, model, *labels, **k): s.drive(model, Vendor="Kingston", **k); s.vol(dev, model, kind=None); [s.vol(f"{dev}{n + 1}", model, l) for n, l in enumerate(labels)]
    def v(s, n): return s.o[f"{P}/block_devices/{n}"]
if sys.argv[1:2] == ["pretend"]:
    dbus.mainloop.glib.DBusGMainLoop(set_as_default=True); bus = dbus.SystemBus(); S = Service(bus, sys.argv[2]); name = dbus.service.BusName(U, bus); print("here", flush=True); GLib.MainLoop().run(); sys.exit()

tmp = tempfile.TemporaryDirectory(); T = Path(tmp.name); prog, bad = sys.argv[1], 0
(T / "bus.conf").write_text(f'<busconfig><listen>unix:path={T}/bus</listen><policy context="default"><allow user="*"/><allow own="*"/><allow send_type="method_call"/><allow send_destination="*"/><allow receive_sender="*"/></policy></busconfig>')
daemon = subprocess.Popen(["dbus-daemon", "--nofork", f"--config-file={T}/bus.conf"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); atexit.register(daemon.kill); os.environ["DBUS_SYSTEM_BUS_ADDRESS"] = f"unix:path={T}/bus"
while not (T / "bus").exists(): time.sleep(0.02)
def service(): p = subprocess.Popen([sys.executable, __file__, "pretend", str(T)], stdout=subprocess.PIPE, text=True); assert p.stdout.readline() == "here\n"; return p
class Core:
    def __init__(s):
        s.t = time.monotonic(); s.p = subprocess.Popen([prog], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, bufsize=1); s.q, s.state, s.other, s.lines = queue.Queue(), None, [], 0
        threading.Thread(target=lambda: [s.q.put((time.monotonic(), l)) for l in s.p.stdout], daemon=True).start()
    def read(s, wait=0.0):
        try: s.at, l = s.q.get(timeout=wait) if wait else s.q.get_nowait()
        except queue.Empty: return False
        s.lines += 1; d = json.loads(l)
        if d["type"] == "state": s.state = d
        else: s.other.append(d)
        return True
    def until(s, what, wait=4.0):
        end = time.monotonic() + wait
        while True:
            while s.read(): pass
            if s.state and what(s): return True
            if time.monotonic() > end: return False
            s.read(0.03)
    def say(s, *a): s.other.clear(); s.p.stdin.write(json.dumps(a) + "\n")
    def got(s, kind): return next((o for o in reversed(s.other) if o["type"] == kind), None)
def ok(what, good, more=""):
    global bad; print("ok" if good else "FAIL", what, "" if good else more or json.dumps([c.state, c.other], ensure_ascii=False)); bad += not good
def do(code): return json.loads(bus.get_object(U, "/test", introspect=False).do(code, dbus_interface=TEST))
k = lambda n: f"{P}/block_devices/{n}"; names = lambda c: [i["name"] for i in c.state["items"] if not i.get("gone")]; it = lambda c, n: next((i for i in c.state["items"] if i["name"] == n), {}); told = lambda: (do("S.told"), do("S.told.clear()"))[0]
ud = service(); bus = dbus.bus.BusConnection(os.environ["DBUS_SYSTEM_BUS_ADDRESS"]); c = Core()
try:
    ok("the first line", c.until(lambda c: c.state["ready"])); first = c.at - c.t; i = it(c, "STICK")
    ok("only what can be pulled out", names(c) == ["STICK"] and (i["drive"], i["size"], i["kind"], i["mounted"], i["path"], i["locked"], i["free"]) == ("Kingston", "32 GB", "usb", False, "", False, None)); ok("what was there before is not new", not c.got("new"))
    c.say("use", k("sda1")); ok("is being opened", c.until(lambda c: it(c, "STICK")["busy"] == "mount")); ok("opened", c.until(lambda c: c.got("open")) and c.got("open")["path"] == f"{T}/media/STICK" and c.until(lambda c: it(c, "STICK")["mounted"] and not it(c, "STICK")["busy"]) and it(c, "STICK")["free"] and 0 <= it(c, "STICK")["used"] <= 1)
    c.say("use", k("sda1")); ok("opened once more: only shows it", c.until(lambda c: c.got("open")) and told() == ["mount sda1"])
    # in use
    hold = subprocess.Popen(["sleep", "60"], cwd=T / "media/STICK"); do("setattr(S.v('sda1'), 'bad', ('DeviceBusy', 'target is busy'))"); c.say("open"); c.say("eject", k("sda1")); ok("in use: by whom", c.until(lambda c: it(c, "STICK")["error"] == "STICK is still in use by sleep. Close it and try again.")); hold.kill(); hold.wait(); told()
    do("setattr(S.v('sda1'), 'slow', 700)"); c.say("eject", k("sda1")); ok("still writing", c.until(lambda c: it(c, "STICK")["busy"] == "eject") and it(c, "STICK")["error"] == ""); ok("it can be pulled out", c.until(lambda c: it(c, "STICK").get("gone") and it(c, "STICK")["done"]) and told() == ["unmount sda1", "off Kingston"]); c.say("close"); ok("closed: forgotten", c.until(lambda c: names(c) == []))
    # plugged in
    c.say("nothing"); do("S.stick('sdb', 'Kingston', 'ONE', 'TWO') or 1"); ok("a new one with two parts", c.until(lambda c: names(c) == ["ONE", "TWO"]) and c.until(lambda c: [o["name"] for o in c.other if o["type"] == "new"] == ["ONE", "TWO"]))
    c.say("use", k("sdb1")); c.until(lambda c: it(c, "ONE").get("mounted")); c.say("use", k("sdb2")); c.until(lambda c: it(c, "TWO").get("mounted")); told(); c.say("eject", k("sdb2")); ok("both parts are closed first", c.until(lambda c: it(c, "TWO").get("gone")) and told() == ["unmount sdb1", "unmount sdb2", "off Kingston"], do("S.told")); ok("a message when the panel is closed", c.got("note") == {"type": "note", "title": "TWO", "text": "You can take it out now."}, c.other)
    do("S.stick('sdb', 'Kingston', 'ONE') or 1"); ok("plugged in again: no old words", c.until(lambda c: names(c) == ["ONE"]) and not it(c, "ONE")["done"])
    # a card, a disc
    do("S.stick('sdd', 'Reader', '', Media='flash_sd') or S.drive('DVD', Optical=True, Media='optical_dvd', CanPowerOff=False).p and S.vol('sr0', 'DVD', 'MOVIE', ReadOnly=True).p"); ok("a card without a name, and a disc", c.until(lambda c: names(c) == ["ONE", "32 GB memory card", "MOVIE"]) and it(c, "MOVIE")["kind"] == "disc" and it(c, "MOVIE")["readonly"], names(c))
    told(); c.say("eject", k("sdd1")); ok("the card reader keeps its power", c.until(lambda c: it(c, "32 GB memory card").get("gone")) and told() == ["eject Reader"]); do("setattr(S.o[P + '/drives/DVD'], 'bad', ('Failed', 'x'))"); c.say("eject", k("sr0")); ok("a disc that does not come out", c.until(lambda c: it(c, "MOVIE")["error"] == "MOVIE could not be removed safely. Try again in a moment.")); do("S.gone(S.v('sr0'))")
    # encrypted
    do("S.stick('sdc', 'Safe') or S.vol('sdc1', 'Safe', '', kind=C).p"); ok("an encrypted one", c.until(lambda c: it(c, "32 GB USB drive").get("locked"))); c.say("unlock", k("sdc1"), "wrong"); ok("wrong password", c.until(lambda c: it(c, "32 GB USB drive")["error"] == "This is not the right password."))
    c.say("unlock", k("sdc1"), "right"); ok("unlocked and opened", c.until(lambda c: c.got("open")) and c.until(lambda c: it(c, "Secret").get("mounted")) and not it(c, "32 GB USB drive") and not c.got("new")); told(); c.say("eject", k("dm_2d0")); ok("closed, locked, off", c.until(lambda c: it(c, "Secret").get("gone")) and told() == ["unmount dm_2d0", "lock sdc1", "off Safe"], [do("S.told"), c.state])
    # damaged, not known, not allowed
    for e, t, w, r in (("Failed", "Error mounting /dev/sdb1: wrong fs type, bad option, bad superblock on /dev/sdb1", "damaged", True), ("Failed", "unknown filesystem type 'xyz'", "cannot read how", False), ("NotAuthorized", "", "not allowed", False), ("NotAuthorizedDismissed", "", "", False)):
        do(f"setattr(S.v('sdb1'), 'bad', {(e, t)!r})"); c.say("open"); c.say("use", k("sdb1")); c.until(lambda c: it(c, "ONE")["busy"]); ok(f"{e}: {w or 'nothing to say'}", c.until(lambda c: not it(c, "ONE")["busy"]) and w in it(c, "ONE")["error"] and bool(it(c, "ONE")["error"]) == bool(w) and it(c, "ONE")["repair"] == r)
    c.say("repair", k("sdb1")); ok("repaired and opened", c.until(lambda c: c.got("open")) and c.until(lambda c: it(c, "ONE")["mounted"]))
    do("S.add(Obj, P + '/jobs/1', {J: {'Operation': 'filesystem-unmount', 'Objects': dbus.Array([O(P + '/block_devices/sdb1')], 'o')}}).p"); ok("another program takes it out", c.until(lambda c: it(c, "ONE")["busy"] == "eject")); do("S.gone(S.o[P + '/jobs/1'])"); ok("done", c.until(lambda c: not it(c, "ONE")["busy"]))
    do("[S.gone(o) for o in list(S.o.values()) if 'sdb' in o.p or 'Kingston' in o.p] and 1"); ok("pulled out just like that", c.until(lambda c: "ONE" not in names(c)))
    c.say("set", {"which": "all"}); ok("all drives", c.until(lambda c: names(c) == ["root", "Games"])); c.say("set", {"which": "fixed"}); ok("built-in ones", c.until(lambda c: names(c) == ["root", "Games"])); c.say("set", {"which": "removable"}); c.until(lambda c: names(c) == []); c.say("close")
    ud.kill(); ud.wait(); ok("the service is gone", c.until(lambda c: not c.state["ready"])); ud = service(); ok("and back", c.until(lambda c: c.state["ready"] and names(c) == ["STICK"])); ok("no news about it", not c.got("new"))
    c.p.stdin.write('nonsense\n[]\n["use"]\n{"a":1}\n[5]\n["use","/x"]\n["set",5]\n["eject","/org"]\n["unlock","' + k("sda1") + '","x"]\n'); time.sleep(0.2); ok("nonsense does no harm", c.p.poll() is None)
    while c.read(0.4): pass
    used = lambda: (sum(map(int, open(f"/proc/{c.p.pid}/stat").read().split(")")[1].split()[11:13])), int(next(l.split()[1] for l in open(f"/proc/{c.p.pid}/status") if l.startswith("voluntary"))))
    u, wait = used(), 20 if "--measure" in sys.argv else 3; time.sleep(wait); w = used(); ok("asleep", u == w, (u, w)); mem = {l.split(":")[0]: l.split()[1] for l in open(f"/proc/{c.p.pid}/smaps_rollup") if ":" in l and "kB" in l}
    print(f"first line after {first * 1000:.0f} ms, PSS {mem['Pss']} kB, RSS {mem['Rss']} kB, own {int(mem['Private_Dirty']) + int(mem['Private_Clean'])} kB, asleep for {wait} s: {w[0] - u[0]} ticks and {w[1] - u[1]} wake-ups")
    c.p.stdin.close(); ok("it ends with the panel, silent on stderr", c.p.wait(3) == 0 and c.p.stderr.read() == "")
finally: c.p.kill(); ud.kill(); daemon.kill()
sys.exit(bool(bad))
