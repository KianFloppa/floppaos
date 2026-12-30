# SPDX-License-Identifier: GPL-3.0-or-later
"""The core of the power sign with pretend services (UPower, PowerDevil, KWin) on a D-Bus of its own: python3 test.py <the program "power"> [--measure].
Needs dbus-daemon, python-dbus, python-gobject. Nothing of the real PC is touched."""
import json, os, queue, subprocess, sys, tempfile, threading, time
from pathlib import Path
import dbus, dbus.mainloop.glib, dbus.service
from gi.repository import GLib

PROPS, TEST = "org.freedesktop.DBus.Properties", "org.floppaos.Test"
UP, UPD, PM = "org.freedesktop.UPower", "org.freedesktop.UPower.Device", "org.kde.Solid.PowerManagement"
SC, SCD, AG, PR, KB = "org.kde.ScreenBrightness", "org.kde.ScreenBrightness.Display", PM + ".PolicyAgent", PM + ".Actions.PowerProfile", PM + ".Actions.KeyboardBrightnessControl"
KL, NL = "org.kde.KeyboardLayouts", "org.kde.KWin.NightLight"
u, i32, O = dbus.UInt32, dbus.Int32, dbus.ObjectPath

# ---- the pretend services
class Obj(dbus.service.Object):
    def __init__(s, bus, path, i, **p): super().__init__(bus, path); s.i, s.p, s.path = i, p, path
    @dbus.service.method(PROPS, "ss", "v")
    def Get(s, i, k): return s.p[k]
    @dbus.service.method(PROPS, "s", "a{sv}")
    def GetAll(s, i): return dbus.Dictionary(s.p, "sv")
    @dbus.service.signal(PROPS, "sa{sv}as")
    def PropertiesChanged(s, i, c, n): pass
    def put(s, **k): s.p.update(k); s.PropertiesChanged(s.i, dbus.Dictionary(k, "sv"), [])
class Upower(Obj):
    @dbus.service.method(UP, "", "ao")
    def EnumerateDevices(s): return dbus.Array([O(p) for p in S.bat], "o")
    @dbus.service.signal(UP, "o")
    def DeviceAdded(s, p): pass
    @dbus.service.signal(UP, "o")
    def DeviceRemoved(s, p): pass
class Screens(Obj):
    @dbus.service.method(SC, "uu")
    def AdjustBrightnessStep(s, a, f):
        S.did.append(f"step {a} {f}")
        for n, d in S.screens.items(): d.p["Brightness"] = i32(max(0, min(100, d.p["Brightness"] + (5 if a == 0 else -5)))); s.BrightnessChanged(n, d.p["Brightness"], "", "")
    @dbus.service.signal(SC, "siss")
    def BrightnessChanged(s, n, b, a, c): pass
    @dbus.service.signal(SC, "s")
    def DisplayAdded(s, n): pass
    @dbus.service.signal(SC, "s")
    def DisplayRemoved(s, n): pass
class Screen(Obj):
    @dbus.service.method(SCD, "iu", async_callbacks=("ok", "no"))
    def SetBrightness(s, b, f, ok, no):       # slow, as a monitor on a cable
        S.did.append(f"set {s.path[-1]} {b}")
        def done(): s.p["Brightness"] = i32(b); ok(); S.main.BrightnessChanged(s.path.split("/")[-1], b, "", "")
        GLib.timeout_add(120, lambda: done() and False)
class Agent(Obj):
    @dbus.service.method(AG, "uss", "u", sender_keyword="who")
    def AddInhibition(s, t, a, w, who): S.did.append(f"stay {t} {a}"); S.n += 1; S.inh[S.n] = (a, w, who, True); s.news(); return S.n
    @dbus.service.method(AG, "u")
    def ReleaseInhibition(s, n): S.did.append(f"release {n}"); S.inh.pop(n); s.news()
    @dbus.service.method(AG, "ssb")
    def SetInhibitionAllowed(s, a, w, yes): S.inh = {n: (x[0], x[1], x[2], bool(yes) if x[:2] == (a, w) else x[3]) for n, x in S.inh.items()}; s.news()
    def news(s): s.put(RequestedInhibitions=dbus.Array([dbus.Struct(("sleep:idle", a, w, "block", u(3 if y else 0)), signature="ssssu") for a, w, _, y in S.inh.values()], "(ssssu)"))
class Profile(Obj):
    now = "balanced"
    @dbus.service.method(PR, "", "as")
    def profileChoices(s): return dbus.Array(["power-saver", "balanced", "performance"], "s")
    @dbus.service.method(PR, "", "s")
    def currentProfile(s): return s.now
    @dbus.service.method(PR, "", "s")
    def performanceDegradedReason(s): return ""
    @dbus.service.method(PR, "", "aa{sv}")
    def profileHolds(s): return dbus.Array([{"ApplicationId": "gamemode", "Profile": "performance", "Reason": "a game"}] if s.now == "performance" else [], "a{sv}")
    @dbus.service.method(PR, "s")
    def setProfile(s, p):
        if p == "power-saver": raise dbus.DBusException("no", name="org.kde.No")
        s.now = str(p); s.currentProfileChanged(p); s.profileHoldsChanged()
    @dbus.service.signal(PR, "s")
    def currentProfileChanged(s, p): pass
    @dbus.service.signal(PR)
    def profileHoldsChanged(s): pass
class Keys(Obj):
    @dbus.service.method(KB, "", "i")
    def keyboardBrightness(s): return 1
    @dbus.service.method(KB, "", "i")
    def keyboardBrightnessMax(s): return 3
    @dbus.service.method(KB, "i")
    def setKeyboardBrightnessSilent(s, n): S.did.append(f"keys {n}")
class Layouts(Obj):
    now, all = 0, [("us", "", "English (US)"), ("de", "", "German")]
    @dbus.service.method(KL, "", "a(sss)")
    def getLayoutsList(s): return dbus.Array([dbus.Struct(l, signature="sss") for l in s.all], "(sss)")
    @dbus.service.method(KL, "", "u")
    def getLayout(s): return s.now
    @dbus.service.method(KL, "u", "b")
    def setLayout(s, n): s.now = int(n); s.layoutChanged(n); return True
    @dbus.service.method(KL)
    def switchToNextLayout(s): s.setLayout((s.now + 1) % len(s.all))
    @dbus.service.signal(KL, "u")
    def layoutChanged(s, n): pass
    @dbus.service.signal(KL)
    def layoutListChanged(s): pass
class NightLight(Obj):
    @dbus.service.method(NL, "", "u")
    def inhibit(s): s.put(inhibited=True, running=False); return 7
    @dbus.service.method(NL, "u")
    def uninhibit(s, n): S.did.append(f"night {n}"); s.put(inhibited=False, running=True)
class S(dbus.service.Object):
    """What the test steers them with"""
    bat, screens, inh, did, n = {}, {}, {}, [], 0
    @dbus.service.method(TEST, "s", "s")
    def do(s, t): return json.dumps(eval(t, globals()) or "")
def battery(n, **k):
    p = f"/org/freedesktop/UPower/devices/{n}"; S.bat[p] = Obj(S.bus, p, UPD, **k); S.up.DeviceAdded(O(p))
def gone(n): p = f"/org/freedesktop/UPower/devices/{n}"; S.bat.pop(p).remove_from_connection(); S.up.DeviceRemoved(O(p))
def bat(n): return S.bat[f"/org/freedesktop/UPower/devices/{n}"]
def screen(n, label, now): S.screens[n] = Screen(S.bus, f"/org/kde/ScreenBrightness/{n}", SCD, Label=label, IsInternal=False, Brightness=i32(now), MaxBrightness=i32(100)); S.main.DisplayAdded(n)
def did(): l, S.did[:] = list(S.did), []; return l
def mouse(n, percent, state=2, serial="4a-11"): battery(n, Type=u(5), Model="G PRO X", Vendor="Logitech", Serial=serial, Percentage=float(percent), State=u(state), PowerSupply=False, IsPresent=True, Voltage=3.9)
def serve():
    dbus.mainloop.glib.DBusGMainLoop(set_as_default=True); b = S.bus = dbus.SessionBus()
    if "both" in sys.argv: sysbus = S.bus = dbus.SystemBus()     # in a lab with a real Plasma: UPower where it belongs, KWin's own parts stay KWin's
    S.up = Upower(S.bus, "/org/freedesktop/UPower", UP, OnBattery=False)
    if "both" in sys.argv: mouse("m1", 9); battery("p1", Type=u(12), Model="Xbox Wireless Controller", Serial="1", Percentage=80.0, State=u(2)); battery("h1", Type=u(17), Model="Arctis Nova 7", Serial="2", Percentage=64.0, State=u(1), TimeToFull=dbus.Int64(3900)); S.bus = b
    if "empty" not in sys.argv:
        S.main = Screens(b, "/org/kde/ScreenBrightness", SC, DisplaysDBusNames=dbus.Array(["display0", "display1"], "s")); screen("display0", "DELL G2723", 50); screen("display1", "LG <b>27</b>", 80)
        S.agent = Agent(b, "/org/kde/Solid/PowerManagement/PolicyAgent", AG, RequestedInhibitions=dbus.Array([], "(ssssu)")); Profile(b, "/org/kde/Solid/PowerManagement/Actions/PowerProfile", PR); Keys(b, "/org/kde/Solid/PowerManagement/Actions/KeyboardBrightnessControl", KB)
        if "both" not in sys.argv: S.lay = Layouts(b, "/Layouts", KL); NightLight(b, "/org/kde/KWin/NightLight", NL, available=True, enabled=True, running=True, inhibited=False)
        def left(name, old, new):       # as the real one: who is gone asks for nothing any more
            if old and not new and any(x[2] == name for x in S.inh.values()): S.inh = {n: x for n, x in S.inh.items() if x[2] != name}; S.agent.news()
        b.add_signal_receiver(left, "NameOwnerChanged", "org.freedesktop.DBus")
    names = [UP, TEST] if "empty" in sys.argv else [PM, SC, TEST] if "both" in sys.argv else [UP, PM, SC, "org.kde.keyboard", "org.kde.KWin", TEST]
    keep = [S(b, "/test")] + [dbus.service.BusName(n, b) for n in names] + ([dbus.service.BusName(UP, sysbus)] if "both" in sys.argv else [])
    print("up", flush=True); GLib.MainLoop().run()

# ---- the test
class Core:
    def __init__(s):
        s.p = subprocess.Popen([sys.argv[1]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=ENV, text=True); s.q, s.s, s.notes, s.lines = queue.Queue(), {}, [], 0
        threading.Thread(target=lambda: [s.q.put(json.loads(l)) for l in s.p.stdout], daemon=True).start()
    def look(s, wait=0.0):
        end = time.time() + wait
        while True:
            try: o = s.q.get(timeout=max(0.001, end - time.time()))
            except queue.Empty: return s.s
            s.lines += 1
            if o["type"] == "note": s.notes.append(o)
            else: s.s = o
    def until(s, what, why):
        end = time.time() + 4
        while time.time() < end:
            if s.look(0.02) and what(s.s): return s.s
        raise SystemExit(f"FAIL {why}: {json.dumps(s.s)[:1500]}")
    def tell(s, *a): s.p.stdin.write(json.dumps(a) + "\n"); s.p.stdin.flush()
    def end(s): s.p.stdin.close(); assert s.p.wait(2) == 0
    def cpu(s): t = Path(f"/proc/{s.p.pid}/stat").read_text().rsplit(")")[1].split(); return (int(t[11]) + int(t[12])) / os.sysconf("SC_CLK_TCK")
def do(t): return json.loads(BUS.get_object(TEST, "/test").do(t, dbus_interface=TEST))
def services(*a): p = subprocess.Popen([sys.executable, __file__, "serve", *a], env=ENV, stdout=subprocess.PIPE, text=True); assert p.stdout.readline().strip() == "up"; return p
def ok(w): print("ok  ", w)

if sys.argv[1] == "serve": serve(); sys.exit()
own = tempfile.mkdtemp(); d = subprocess.Popen(["dbus-daemon", "--session", "--print-address", "--nofork", f"--address=unix:path={own}/bus"], stdout=subprocess.PIPE, text=True); a = d.stdout.readline().strip()
ENV = dict(os.environ, DBUS_SESSION_BUS_ADDRESS=a, DBUS_SYSTEM_BUS_ADDRESS=a, HOME=own, XDG_STATE_HOME=own + "/state", XDG_CONFIG_HOME=own + "/config"); BUS = dbus.bus.BusConnection(a)
try:
    e = services("empty"); c = Core(); s = c.until(lambda s: s["ready"], "it starts"); assert not s["show"] and s["layouts"] == [] and s["profile"] is None, s
    do("mouse('m1', 60)"); s = c.until(lambda s: s["show"], "a mouse comes"); assert s["batteries"][0]["name"] == "G PRO X" and s["icon"] == "battery-060", s; ok("nothing to show, then a mouse")
    e.kill(); e.wait(); c.until(lambda s: not s["show"], "UPower ends"); v = services(); do("mouse('m1', 60)")
    s = c.until(lambda s: s["batteries"] and len(s["monitors"]) == 2 and s["profile"] and s["keys"] and len(s["layouts"]) == 2 and s["night"], "the services come"); ok("everything comes later than the panel")
    assert [m["name"] for m in s["monitors"]] == ["DELL G2723", "LG <b>27</b>"]; assert s["layouts"][1] == {"code": "de", "short": "DE", "name": "German"}
    # low: once
    do("bat('m1').put(Percentage=10.0)"); s = c.until(lambda s: s["low"], "low"); c.look(0.1); assert len(c.notes) == 1 and "10 %" in c.notes[0]["text"], c.notes
    for n in (11, 9, 10, 12, 8): do(f"bat('m1').put(Percentage={n}.0)")
    do("gone('m1')"); c.until(lambda s: not s["batteries"], "it is gone"); do("mouse('m9', 0, 0)"); s = c.until(lambda s: s["batteries"], "it is back"); assert s["batteries"][0]["percent"] is None and not s["low"], s
    do("bat('m9').put(Percentage=7.0, State=u(2))"); c.until(lambda s: s["low"], "low again"); c.end(); c = Core(); c.until(lambda s: s.get("low"), "a new start"); c.look(0.2); assert not c.notes, c.notes
    do("bat('m9').put(State=u(1))"); c.until(lambda s: s["batteries"][0]["charging"], "it charges"); do("bat('m9').put(State=u(2), Percentage=90.0)"); c.until(lambda s: not s["low"], "charged"); do("bat('m9').put(Percentage=9.0)"); c.until(lambda s: s["low"], "low"); c.look(0.2); assert len(c.notes) == 1, c.notes; ok("a low battery is told once, also after sleep, another number and a new start")
    n = c.lines; [do(f"bat('m9').put(Voltage={x}.0)") for x in range(20)]; c.look(0.3); assert c.lines == n; ok("voltage wakes nobody")
    # brightness: the finger is faster than the monitor
    do("did()"); [c.tell("bright", "display0", x) for x in range(50, 71)]; s = c.until(lambda s: s["monitors"][0]["now"] == 70, "brightness"); c.look(0.6); l = do("did()"); assert l[-1] == "set 0 70" and len(l) <= 3 and c.s["monitors"][0]["now"] == 70, l; ok(f"21 moves of the slider, {len(l)} orders to the monitor")
    c.tell("step", True); s = c.until(lambda s: [m["now"] for m in s["monitors"]] == [75, 85], "the wheel"); assert do("did()") == ["step 0 0"]
    do("[S.screens.pop('display1').remove_from_connection(), S.main.DisplayRemoved('display1')] and 0"); c.until(lambda s: len(s["monitors"]) == 1, "a monitor goes"); do("screen('display2', '', 30)"); s = c.until(lambda s: len(s["monitors"]) == 2, "a monitor comes"); assert s["monitors"][1]["name"] == "Screen"; ok("wheel, monitors come and go")
    c.tell("keys", 9); c.until(lambda s: s["keys"]["now"] == 3, "keys"); assert do("did()") == ["keys 3"]
    # profile
    c.tell("profile", "performance"); s = c.until(lambda s: s["profile"]["now"] == "performance" and s["profile"]["holds"], "profile"); assert s["profile"]["holds"] == ['gamemode asks for "Fast": a game'], s["profile"]
    c.tell("profile", "power-saver"); s = c.until(lambda s: s["error"], "it says no"); s = c.until(lambda s: s["profile"]["now"] == "performance", "back"); c.tell("seen"); c.until(lambda s: not s["error"], "read"); c.tell("profile", "rm -rf"); c.look(0.1); assert c.s["profile"]["now"] == "performance"; ok("profile, and one that is refused")
    # awake
    do("did()"); c.tell("awake", True); s = c.until(lambda s: s["awake"]["mine"], "awake"); c.look(0.1); assert do("did()") == ["stay 5 FloppaOS"] and c.s["awake"]["all"] == []
    do("S.inh.update({99: ('firefox', 'Playing a film', ':0', True)}) or S.agent.news()"); s = c.until(lambda s: s["awake"]["all"], "an app"); assert s["awake"]["all"] == [{"who": "firefox", "why": "Playing a film", "screen": True, "active": True, "allowed": True}]
    c.tell("allow", "firefox", "Playing a film", False); c.until(lambda s: not s["awake"]["all"][0]["allowed"], "not allowed")
    c.tell("awake", False); c.until(lambda s: not s["awake"]["mine"], "not awake"); c.look(0.1); assert do("did()") == ["release 1"]; c.tell("awake", True); c.tell("awake", False); c.look(0.2); assert do("len(S.inh)") == 1; ok("kept awake, who else does, on and off at once")
    # night light, layouts
    c.tell("night", False); c.until(lambda s: s["night"]["paused"] and s["night"]["mine"], "night light pauses"); c.tell("night", True); c.until(lambda s: s["night"]["on"] and not s["night"]["mine"], "and is back"); assert do("did()")[-1] == "night 7"
    c.tell("next"); c.until(lambda s: s["layout"] == 1, "layout"); c.tell("layout", 0); c.until(lambda s: s["layout"] == 0, "layout"); do("setattr(S.lay, 'all', [('us', 'EN', 'English')]) or S.lay.layoutListChanged()"); s = c.until(lambda s: len(s["layouts"]) == 1, "one layout"); assert s["layouts"][0]["short"] == "EN"; ok("Night Light, layouts")
    for bad in ("", "x", "[]", "[1]", '["bright"]', '["bright","../x",5]', '["awake","yes"]', '["keys","a"]', "null"): c.p.stdin.write(bad + "\n")
    c.p.stdin.flush(); c.look(0.1); assert c.p.poll() is None; ok("nonsense")
    # PowerDevil starts again: the wish stays
    c.tell("awake", True); c.until(lambda s: s["awake"]["mine"], "awake"); v.kill(); v.wait(); c.until(lambda s: not s["show"] or not s["monitors"], "all gone"); v = services(); c.until(lambda s: s["monitors"] and s["profile"], "all back"); c.look(0.2); assert "stay 5 FloppaOS" in do("did()"); ok("PowerDevil starts again")
    if "--measure" in sys.argv:
        t, n = c.cpu(), c.lines; sleeps = lambda: sum(int(l.split()[1]) for l in Path(f"/proc/{c.p.pid}/status").read_text().splitlines() if "ctxt" in l); w = sleeps(); time.sleep(20); m = Path(f"/proc/{c.p.pid}/smaps_rollup").read_text()
        print(f"measured: 20 s with nothing new: {c.cpu() - t:.2f} s processor time, {sleeps() - w} wake-ups; memory of its own", sum(int(l.split()[1]) for l in m.splitlines() if l.startswith("Private")), "kB; program", os.path.getsize(sys.argv[1]) // 1024, "kB")
        l = [];
        for _ in range(20): b = time.time(); x = Core(); x.until(lambda s: s["ready"], "start"); l.append((time.time() - b) * 1000); x.end()
        print(f"measured: start until everything is known: {sorted(l)[10]:.0f} ms (middle of 20)")
    c.end(); ok("ends with the panel")
finally: [p.kill() for p in (globals().get("e"), globals().get("v"), d) if p]
print("all good")
