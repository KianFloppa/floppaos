# SPDX-License-Identifier: GPL-3.0-or-later
"""The core of the Bluetooth panel with a pretend BlueZ on a D-Bus of its own: python3 test.py <the program "bluetooth"> [--measure].
Needs dbus-daemon, python-dbus, python-gobject. Nothing of the real Bluetooth is touched. With the real one: tools/btlab."""
import atexit, json, os, queue, subprocess, sys, tempfile, threading, time
from pathlib import Path
import dbus, dbus.mainloop.glib, dbus.service
from gi.repository import GLib

BZ, PROPS, OM, TEST = "org.bluez", "org.freedesktop.DBus.Properties", "org.freedesktop.DBus.ObjectManager", "org.floppaos.Test"
A, D, BAT, CTL, PL, NET = (f"org.bluez.{n}1" for n in ("Adapter", "Device", "Battery", "MediaControl", "MediaPlayer", "Network"))
NM, NMP, O = "org.freedesktop.NetworkManager", "/org/freedesktop/NetworkManager", dbus.ObjectPath
uuid = lambda n: f"{n:08x}-0000-1000-8000-00805f9b34fb"

# ---- the pretend services (a process of their own, so that they can be killed and started again)
def err(name, text=""): return dbus.DBusException(text, name="org.bluez.Error." + name)
class Obj(dbus.service.Object):
    """Any object: its properties by interface"""
    def __init__(s, bus, path, ifaces): super().__init__(bus, path); s.p, s.i = path, ifaces
    @dbus.service.method(PROPS, "ssv")
    def Set(s, i, k, v):
        S.told.append(f"{s.p.split('/')[-1]} {k} {bool(v)}")
        if k == "Powered" and v and S.blocked: raise err("Blocked")
        s.set(i, **{str(k): v})
        if k == "Powered" and not v: S.quiet()
    @dbus.service.signal(PROPS, "sa{sv}as")
    def PropertiesChanged(s, i, c, n): pass
    def set(s, i, **k): s.i[i].update(k); s.PropertiesChanged(i, dbus.Dictionary(k, "sv"), [])
class Adapter(Obj):
    @dbus.service.method(A)
    def StartDiscovery(s): S.told.append("search"); S.scan = GLib.timeout_add(60, S.air)
    @dbus.service.method(A)
    def StopDiscovery(s): S.told.append("stop"); GLib.source_remove(S.scan); S.scan = 0
    @dbus.service.method(A, "o")
    def RemoveDevice(s, d): S.remove(S.o[d])
class Device(Obj):
    @dbus.service.method(D, async_callbacks=("ok", "no"))
    def Connect(s, ok, no):
        def go():
            s.wait = None
            if s.fails: return no(err(*s.fails))
            s.set(D, Connected=True); ok()
        s.no = no; s.wait = GLib.timeout_add(250, lambda: go() and False)
    @dbus.service.method(D)
    def Disconnect(s):
        if s.wait: GLib.source_remove(s.wait); s.wait = None; return s.no(err("Failed", "br-connection-canceled"))
        s.set(D, Connected=False)
    @dbus.service.method(D, async_callbacks=("ok", "no"), sender_keyword="who")
    def Pair(s, ok, no, who):
        """As the real one: the agent of who started it, and only without one the default one"""
        s.no = no; who = who if who in S.agents else S.default; S.used.append("own" if who != S.default else "KDE")
        def done(*r): S.back.append([str(x) for x in r]); s.set(D, Paired=True, Connected=True); ok()
        def bad(e): S.back.append(e.get_dbus_name().split(".")[-1]); no(err("AuthenticationRejected" if "Rejected" in S.back[-1] else "AuthenticationFailed"))
        if s.asks is None: return GLib.timeout_add(150, done) and None
        if s.asks == "fail": return no(err("ConnectionAttemptFailed", "Page Timeout"))
        what, sig, *a = s.asks; me = S.bus.get_object(who, S.agents[who], introspect=False)
        def ask(*a, wait=True): me.get_dbus_method(what, "org.bluez.Agent1")(O(s.p), *a, signature="o" + sig, reply_handler=done if wait else lambda: None, error_handler=bad)
        if what == "DisplayPasskey": [GLib.timeout_add(200 * n, lambda n=n: ask(*a, dbus.UInt16(n), wait=False)) for n in range(4)]; GLib.timeout_add(900, lambda: done() and False)
        elif what == "DisplayPinCode": ask(*a, wait=False); GLib.timeout_add(500, lambda: done() and False)
        else: ask(*a)
    @dbus.service.method(D)
    def CancelPairing(s): S.told.append("cancel"); s.no(err("AuthenticationCanceled"))
class Player(Obj):
    @dbus.service.method(PL)
    def Play(s): s.set(PL, Status="playing")
    @dbus.service.method(PL)
    def Pause(s): s.set(PL, Status="paused")
    @dbus.service.method(PL)
    def Stop(s): s.set(PL, Status="stopped")
    @dbus.service.method(PL)
    def Next(s): s.set(PL, Track=dbus.Dictionary({"Title": "Second song", "Artist": "B"}, "sv"))
    @dbus.service.method(PL)
    def Previous(s): s.set(PL, Track=dbus.Dictionary({"Title": "First song", "Artist": "A"}, "sv"))
class Agents(Obj):
    @dbus.service.method("org.bluez.AgentManager1", "os", sender_keyword="who")
    def RegisterAgent(s, p, cap, who): S.agents[who] = p; S.told.append("agent " + cap)
    @dbus.service.method("org.bluez.AgentManager1", "o", sender_keyword="who")
    def UnregisterAgent(s, p, who): del S.agents[who]
    @dbus.service.method("org.bluez.AgentManager1", "o", sender_keyword="who")
    def RequestDefaultAgent(s, p, who): S.default = who; S.told.append("default")
class Top(Obj):
    @dbus.service.method(OM, "", "a{oa{sa{sv}}}")
    def GetManagedObjects(s): return dbus.Dictionary({O(p): S.props(o) for p, o in S.o.items()}, "oa{sa{sv}}")
    @dbus.service.signal(OM, "oa{sa{sv}}")
    def InterfacesAdded(s, o, i): pass
    @dbus.service.signal(OM, "oas")
    def InterfacesRemoved(s, o, i): pass
class NetTop(Obj):
    @dbus.service.method(OM, "", "a{oa{sa{sv}}}")
    def GetManagedObjects(s): return dbus.Dictionary({O(NMP + "/Devices/3"): dbus.Dictionary({NM + ".Device.Bluetooth": dbus.Dictionary({"HwAddress": "00:00:00:00:00:02"}, "sv")}, "sa{sv}")}, "oa{sa{sv}}")
class NetMain(Obj):
    @dbus.service.method(NM, "ooo", "o")
    def ActivateConnection(s, c, d, x):
        if S.nets == "none": raise dbus.DBusException("no", name=NM + ".UnknownConnection")
        S.told.append(f"internet {c} {d}"); GLib.timeout_add(150, lambda: S.dev("Phone").set(NET, Connected=True)); return O("/x")
    @dbus.service.method(NM, "a{sa{sv}}oo", "oo")
    def AddAndActivateConnection(s, n, d, x): S.told.append(f"new {n['connection']['id']} {n['bluetooth']['type']} {bytes(n['bluetooth']['bdaddr']).hex()}"); S.dev("Phone").set(NET, Connected=True); return O("/x"), O("/y")
class NetDev(Obj):
    @dbus.service.method(NM + ".Device")
    def Disconnect(s): S.dev("Phone").set(NET, Connected=False)
class Ctl(Obj):
    """What the test asks for"""
    @dbus.service.method(TEST, "s", "s")
    def do(s, code): return json.dumps(eval(code, {**globals(), "S": S}), default=str)

class Service:
    def __init__(s, bus):
        s.bus, s.o, s.told, s.agents, s.default, s.used, s.back, s.blocked, s.scan, s.noise, s.nets = bus, {}, [], {}, None, [], [], False, 0, 0, "some"
        s.top = Top(bus, "/", {}); Ctl(bus, "/test", {}); s.add(Agents, "/org/bluez", {"org.bluez.AgentManager1": {}, "org.bluez.ProfileManager1": {}}); s.agents[":kde"] = "/kde"; s.default = ":kde"
        s.n1, s.n2, s.n3 = NetTop(bus, "/org/freedesktop", {}), NetMain(bus, NMP, {}), NetDev(bus, NMP + "/Devices/3", {})
        s.chip(0)
        s.new(1, "Headset", 0x240404, ["Paired", "Trusted"], [0x110b, 0x111e]); s.new(2, "Phone", 0x5a020c, ["Paired"], [0x1105, 0x1106, 0x1116, 0x1103]); s.new(3, "Xbox Controller", 0x2508, ["Paired", "Trusted"], [0x1124])
        s.new(4, "Bad one", 0x2540, ["Paired", "Blocked"], []); s.new(5, "Old phone", 0x5a020c, ["Paired"], [0x1103])
        s.dev("Headset").i[BAT] = {"Percentage": dbus.Byte(70)}; s.dev("Phone").i[NET] = {"Connected": False}
        s.dev("Phone").i[CTL] = {"Player": O(s.dev("Phone").p + "/player0")}; s.add(Player, s.dev("Phone").p + "/player0", {PL: {"Status": "paused", "Device": O(s.dev("Phone").p), "Track": dbus.Dictionary({"Title": "First\nsong", "Artist": "A"}, "sv")}})
    def props(s, o): return dbus.Dictionary({i: dbus.Dictionary(p, "sv") for i, p in o.i.items()}, "sa{sv}")
    def add(s, kind, path, ifaces): o = s.o[path] = kind(s.bus, path, ifaces); s.top.InterfacesAdded(O(path), s.props(o)); return o
    def remove(s, o):
        if s.o.pop(o.p, None): o.remove_from_connection(); s.top.InterfacesRemoved(O(o.p), list(o.i))
    def chip(s, n, on=True): return s.add(Adapter, f"/org/bluez/hci{n}", {A: {"Address": f"02:00:00:00:00:0{n}", "Name": "pc", "Alias": "floppa-pc", "Powered": on, "Pairable": True, "Discovering": False}})
    def new(s, n, name, cls=0, on=(), uuids=(), asks=None, rssi=None, chip=0):
        p = {"Address": f"00:00:00:00:00:{n:02X}", "Alias": name or f"00-00-00-00-00-{n:02X}", "Adapter": O(f"/org/bluez/hci{chip}"), "Class": dbus.UInt32(cls), "UUIDs": dbus.Array([uuid(u) for u in uuids], "s"), **{k: k in on for k in ("Paired", "Trusted", "Blocked", "Connected")}}
        if name: p["Name"] = name
        if rssi: p["RSSI"] = dbus.Int16(rssi)
        d = s.add(Device, f"/org/bluez/hci{chip}/dev_00_00_00_00_00_{n:02X}", {D: p}); d.asks, d.fails, d.wait = asks, None, None; return d
    def dev(s, name): return next(o for o in s.o.values() if isinstance(o, Device) and o.i[D]["Alias"] == name)
    def air(s):
        """What is nearby, and how it comes and goes"""
        s.noise += 1
        if s.noise == 1:
            for n, name, cls, asks in ((10, "Speaker", 0x240414, None), (11, "Keyboard", 0x2540, ("DisplayPasskey", "uq", dbus.UInt32(12345))), (12, "New phone", 0x5a020c, ("RequestConfirmation", "u", dbus.UInt32(4711))), (13, "Typed", 0, ("RequestPasskey", "")), (14, "Old GPS", 0, ("RequestPinCode", "")),
                (15, "Quiet", 0, ("RequestAuthorization", "")), (16, "Gone", 0, "fail"), (17, "", 0, None), (18, "<b>Tom's\u202e</b>\n mouse", 0x2580, None), (19, "Service", 0, ("AuthorizeService", "s", uuid(0x1124)))): s.new(n, name, cls, asks=asks, rssi=-50)
        else: [o.set(D, RSSI=dbus.Int16(-50 - s.noise % 5)) for o in s.o.values() if isinstance(o, Device) and "RSSI" in o.i[D]]
        return True
    def quiet(s): [o.set(D, Connected=False) for o in s.o.values() if isinstance(o, Device) and o.i[D]["Connected"]]
    def block(s, on): s.blocked = on; [a.set(A, Powered=False) for a in s.o.values() if on and isinstance(a, Adapter)]; s.quiet()

if sys.argv[1:2] == ["pretend"]:
    dbus.mainloop.glib.DBusGMainLoop(set_as_default=True); bus = dbus.SystemBus(); S = Service(bus); names = [dbus.service.BusName(n, bus) for n in (BZ, NM)]; print("here", flush=True); GLib.MainLoop().run(); sys.exit()

# ---- the test
tmp = tempfile.TemporaryDirectory(); T = Path(tmp.name); prog, bad = sys.argv[1], 0
(T / "bus.conf").write_text(f'<busconfig><listen>unix:path={T}/bus</listen><policy context="default"><allow user="*"/><allow own="*"/><allow send_type="method_call"/><allow send_destination="*"/><allow receive_sender="*"/></policy></busconfig>')
daemon = subprocess.Popen(["dbus-daemon", "--nofork", f"--config-file={T}/bus.conf"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); atexit.register(daemon.kill)
(T / "bin").mkdir(); (T / "way").write_text("a2dp-sink"); fake = T / "bin/pactl"; fake.write_text(f"""#!/bin/sh
if [ "$1" = set-card-profile ]; then echo "$3" > {T}/way; exit; fi
echo '[{{"name":"bluez_card.00_00_00_00_00_01","active_profile":"'$(cat {T}/way)'","profiles":{{"off":{{"description":"Off","priority":0,"available":true}},"a2dp-sink":{{"description":"High Fidelity Playback (A2DP Sink, codec AAC)","priority":20,"available":true}},"headset-head-unit":{{"description":"Headset Head Unit (HSP/HFP, codec mSBC)","priority":3,"available":true}}}}}}]'
"""); fake.chmod(0o755)
os.environ.update(DBUS_SYSTEM_BUS_ADDRESS=f"unix:path={T}/bus", FLOPPAOS_ROOT=str(T / "root"), XDG_STATE_HOME=str(T / "state"), PATH=f"{T}/bin:{os.environ['PATH']}")
blue = T / "root/sys/class/rfkill/rfkill0"; blue.mkdir(parents=True); (blue / "type").write_text("bluetooth"); (blue / "soft").write_text("0"); (blue / "hard").write_text("0")
(T / "root/dev").mkdir(); rf = T / "root/dev/rfkill"; rf.write_bytes(b""); plane = T / "state/floppaos/airplane"; plane.parent.mkdir(parents=True)
while not (T / "bus").exists(): time.sleep(0.02)
def service():
    p = subprocess.Popen([sys.executable, __file__, "pretend"], stdout=subprocess.PIPE, text=True); assert p.stdout.readline() == "here\n"; return p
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
            s.read(0.05)
    def say(s, *a): s.other.clear(); s.p.stdin.write(json.dumps(a) + "\n")
    def got(s, kind): return next((o for o in s.other if o["type"] == kind), None)
def ok(what, good, more=""):
    global bad; print("ok" if good else "FAIL", what, "" if good else more or json.dumps(c.state, ensure_ascii=False)); bad += not good
def do(code): return json.loads(bus.get_object(BZ, "/test", introspect=False).do(code, dbus_interface=TEST))
names = lambda c, l="devices": [d["name"] for d in c.state[l]]
row = lambda c, n: next((d for l in ("devices", "found") for d in c.state[l] if d["name"] == n), None)
key = lambda n: f"/org/bluez/hci0/dev_00_00_00_00_00_{n:02X}"
is_ = lambda n, s: lambda c: (row(c, n) or {}).get("state") == s
step = lambda s: lambda c: (c.state["pair"] or {}).get("step") == s

bz = service(); bus = dbus.bus.BusConnection(os.environ["DBUS_SYSTEM_BUS_ADDRESS"]); c = Core()
try:
    ok("the first line", c.until(lambda c: c.state["ready"])); first = c.at - c.t
    ok("paired ones by name, no blocked one", names(c) == ["Headset", "Old phone", "Phone", "Xbox Controller"], names(c))
    ok("what is known about them", (row(c, "Headset")["battery"], row(c, "Headset")["kind"], row(c, "Xbox Controller")["kind"], row(c, "Phone")["send"], row(c, "Phone")["browse"], row(c, "Phone")["internet"], row(c, "Old phone")["internet"], row(c, "Headset")["send"]) == (70, "headset", "gamepad", True, True, "nap", "dun", False))
    ok("the sign", (c.state["on"], c.state["icon"], c.state["tip"]) == (True, "network-bluetooth", "Nothing connected")); d = dict(row(c, "Headset")["details"])
    ok("details", d == {"Kind": "Headset", "Address": "00:00:00:00:00:01", "Paired": "Yes", "Trusted": "Yes", "Adapter": "floppa-pc (hci0)"}, d)

    c.say("connect", key(1)); ok("connecting", c.until(is_("Headset", "connecting"))); ok("connected", c.until(is_("Headset", "on")) and c.state["tip"] == "Connected: Headset, battery 70 %" and c.state["icon"] == "network-bluetooth-activated")
    ok("with its battery", do("S.dev('Headset').set(BAT, Percentage=dbus.Byte(65))") is None and c.until(lambda c: row(c, "Headset")["battery"] == 65))
    c.say("connect", key(3)); ok("connected ones first", c.until(is_("Xbox Controller", "on")) and names(c)[:2] == ["Headset", "Xbox Controller"] and c.state["tip"].startswith("2 devices connected\n"))
    c.say("disconnect", key(3)); ok("disconnect", c.until(is_("Xbox Controller", "off")))
    c.say("open"); c.say("connect", key(3)); c.until(is_("Xbox Controller", "connecting")); c.say("disconnect", key(3)); ok("a connection that is ended by the person is no error", c.until(is_("Xbox Controller", "off")) and c.state["error"] == "")
    do("setattr(S.dev('Phone'), 'fails', ('Failed', 'br-connection-page-timeout'))"); c.say("connect", key(2)); ok("out of reach", c.until(lambda c: c.state["error"] == "Phone does not answer. Is it switched on and near this PC?") and is_("Phone", "off")(c))
    c.say("close"); c.say("connect", key(2)); ok("a message on the screen when the panel is closed", c.until(lambda c: c.got("note")) and c.got("note")["title"] == "Could not connect to Phone" and c.state["error"] == ""); do("setattr(S.dev('Phone'), 'fails', None)")

    # the music of a phone
    c.say("connect", key(2)); ok("a player", c.until(lambda c: (row(c, "Phone") or {}).get("player")) and row(c, "Phone")["player"] == {"status": "paused", "title": "First song", "artist": "A", "album": ""}, row(c, "Phone"))
    c.say("media", key(2), "play"); ok("play", c.until(lambda c: row(c, "Phone")["player"]["status"] == "playing")); c.say("media", key(2), "next"); ok("next", c.until(lambda c: row(c, "Phone")["player"]["title"] == "Second song"))
    c.say("media", key(2), "stop"); ok("stop", c.until(lambda c: row(c, "Phone")["player"]["status"] == "stopped"))
    # its internet
    c.say("internet", key(2), True); ok("the internet of a phone", c.until(lambda c: row(c, "Phone")["online"] == "on") and "internet / /org/freedesktop/NetworkManager/Devices/3" in do("S.told")); c.say("internet", key(2), False); ok("and off", c.until(lambda c: row(c, "Phone")["online"] == "off"))
    do("setattr(S, 'nets', 'none')"); c.say("internet", key(2), True); ok("without a connection: makes one", c.until(lambda c: row(c, "Phone")["online"] == "on") and "new Phone Network panu 000000000002" in do("S.told"), do("S.told")); c.say("internet", key(2), False)
    c.say("internet", key(5), True); ok("an old phone: KDE's window", c.until(lambda c: c.got("dun") == {"type": "dun", "address": "00:00:00:00:00:05", "name": "Old phone"}))
    # how a headset works
    c.say("sound", key(1)); ok("the ways of a headset", c.until(lambda c: c.got("sound")) and c.got("sound") == {"type": "sound", "key": key(1), "ways": [["a2dp-sink", "Music (AAC)"], ["headset-head-unit", "Calls with microphone (mSBC)"]], "now": "a2dp-sink"}, c.other)
    c.say("sound", key(1), "headset-head-unit"); ok("another one", c.until(lambda c: c.got("sound")) and c.got("sound")["now"] == "headset-head-unit")
    c.say("disconnect", key(2)); c.until(is_("Phone", "off"))

    # new devices
    c.say("search", True); time.sleep(0.2); ok("closed: no search", "search" not in do("S.told") and not c.state["adding"])
    c.say("open"); time.sleep(0.2); ok("open: still none, only when asked for", "search" not in do("S.told")); c.say("search", True); ok("new devices", c.until(lambda c: len(c.state["found"]) == 10) and c.state["searching"])
    ok("those without a name last, and no tricks in names", names(c, "found") == ["<b>Tom's</b> mouse", "Gone", "Keyboard", "New phone", "Old GPS", "Quiet", "Service", "Speaker", "Typed", "00-00-00-00-00-11"], names(c, "found")); n = c.lines
    time.sleep(1); c.read(); ok("a little nearer or further is no news", c.lines == n, c.lines - n)
    KDE = 'S.used.clear() or S.back.clear()'
    do(KDE); c.say("pair", key(10)); ok("pairing", c.until(step("pairing")) and "Speaker" not in names(c, "found")); ok("then connecting, then done", c.until(lambda c: c.state["pair"] is None and is_("Speaker", "on")(c)) and "Speaker" in names(c) and c.state["error"] == "" and not c.state["adding"])
    t = do("S.told"); ok("it stopped the search first, and trusts it now", t[-3:] == ["stop", "agent KeyboardDisplay", "dev_00_00_00_00_00_0A Trusted True"], t[-5:]); ok("KDE's agent stays the default one", "default" not in t and do("len(S.agents)") == 1 and do("S.used") == ["own"], do("S.agents"))
    c.say("search", True); c.until(lambda c: len(c.state["found"]) == 9); c.say("pair", key(12)); ok("the same number?", c.until(step("confirm")) and c.state["pair"]["code"] == "004711" and c.state["pair"]["name"] == "New phone"); c.say("answer", True); ok("yes", c.until(lambda c: c.state["pair"] is None and is_("New phone", "on")(c)))
    c.say("forget", key(12)); ok("forget", c.until(lambda c: not row(c, "New phone"))); do("S.new(12, 'New phone', asks=('RequestConfirmation', 'u', dbus.UInt32(4711)), rssi=-50) and 1")
    c.say("search", True); c.until(lambda c: row(c, "New phone")); c.say("pair", key(12)); c.until(step("confirm")); do(KDE); c.say("answer", False); ok("no: not paired, no error, and it goes on searching", c.until(lambda c: c.state["pair"] is None) and do("S.back") == ["Rejected"] and c.state["error"] == "" and c.until(lambda c: c.state["searching"] and row(c, "New phone")))
    c.say("pair", key(11)); ok("a number to type on the keyboard", c.until(lambda c: step("show")(c) and c.state["pair"]["code"] == "012345")); ok("it shows how far", c.until(lambda c: c.state["pair"] and c.state["pair"]["entered"] == 2)); ok("done", c.until(lambda c: is_("Keyboard", "on")(c) and not c.state["pair"]))
    c.say("search", True); c.until(lambda c: row(c, "Typed")); c.say("pair", key(13)); ok("a number to type here", c.until(step("type"))); do(KDE); c.say("answer", "x1"); c.say("answer", "1234567"); time.sleep(0.2); c.read(); ok("nonsense is not sent", do("S.back") == [] and step("type")(c)); c.say("answer", "042"); ok("sent", c.until(is_("Typed", "on")) and do("S.back") == [["42"]], do("S.back"))
    c.say("search", True); c.until(lambda c: row(c, "Old GPS")); c.say("pair", key(14)); ok("an old one asks for a code", c.until(step("pin"))); do(KDE); c.say("answer", "0000"); ok("sent as text", c.until(is_("Old GPS", "on")) and do("S.back") == [["0000"]])
    c.say("search", True); c.until(lambda c: row(c, "Quiet")); c.say("pair", key(15)); ok("allow it?", c.until(step("allow"))); c.say("answer", True); ok("allowed", c.until(is_("Quiet", "on")))
    c.say("search", True); c.until(lambda c: row(c, "Service")); c.say("pair", key(19)); ok("what it wants", c.until(step("allow")) and c.state["pair"]["wants"].startswith("control this PC")); c.say("cancel"); ok("cancel", c.until(lambda c: not c.state["pair"]) and "cancel" in do("S.told") and c.state["error"] == "")
    c.say("pair", key(16)); ok("it does not answer", c.until(lambda c: "Is it in pairing mode" in c.state["error"]) and not c.state["pair"])
    c.say("pair", key(19)); c.until(step("allow")); do("S.remove(S.dev('Service'))"); ok("gone in the middle of it: says so", c.until(lambda c: not c.state["pair"] and c.state["error"] == "Service is not there any more."))
    # clicks and answers that cross what happens on the other side
    c.until(lambda c: row(c, "New phone")); do("S.remove(S.dev('New phone'))"); c.say("pair", key(12)); ok("clicked just when it went away: says so", c.until(lambda c: c.state["error"].startswith("This device is not there any more.")) and not c.state["pair"])
    again = "S.new(12, 'New phone', asks=('RequestConfirmation', 'u', dbus.UInt32(4711)), rssi=-50) and 1"; do(again); c.until(lambda c: row(c, "New phone")); c.say("pair", key(12)); c.until(step("confirm")); do("S.dev('New phone').no(err('AuthenticationRejected'))"); c.say("answer", True)
    ok("it refuses before our answer: says so, and the late answer does no harm", c.until(lambda c: not c.state["pair"] and c.state["error"] == "New phone refused to pair.") and not c.until(lambda c: c.state["error"] == "", 0.5))
    c.say("pair", key(12)); c.until(step("confirm")); do(KDE); [c.say("answer", True, *w) for w in ((key(12), "009999"), (key(11), "004711"))]; time.sleep(0.2); c.read(); ok("yes to another number is no yes", step("confirm")(c) and do("S.back") == [])
    do("setattr(S, 'late', S.dev('New phone').no) or S.remove(S.dev('New phone'))"); do(again); c.until(lambda c: not c.state["pair"] and row(c, "New phone")); c.say("pair", key(12)); c.until(step("confirm")); do("S.late(err('AuthenticationFailed'))"); time.sleep(0.2); c.read(); ok("a late end of the last pairing does not end this one", step("confirm")(c)); c.say("answer", True, key(12), "004711"); ok("the right number", c.until(is_("New phone", "on"))); c.say("search", True)
    try: bus.get_object(bus.get_name_owner(BZ), "/test", introspect=False); strange = next(n for n in bus.list_names() if n.startswith(":") and n not in (bus.get_unique_name(), bus.get_name_owner(BZ))); bus.get_object(strange, "/org/floppaos/bluetooth", introspect=False).RequestConfirmation(O(key(12)), dbus.UInt32(1), dbus_interface="org.bluez.Agent1"); ok("only BlueZ may ask", False)
    except dbus.DBusException as e: ok("only BlueZ may ask", "UnknownMethod" in e.get_dbus_name(), e)
    c.say("search", True); c.until(lambda c: c.state["searching"]); c.say("close"); ok("closing ends the search", c.until(lambda c: not c.state["searching"] and not c.state["adding"]) and do("S.scan") == 0)

    # on and off
    soft = lambda on: ((blue / "soft").write_text("0" if on else "1"), do(f"S.block({not on})"))
    c.say("power", False); ok("off", c.until(lambda c: not c.state["on"]) and rf.read_bytes()[-8:] == bytes([0, 0, 0, 0, 2, 3, 1, 0]) and "hci0 Powered False" in do("S.told") and c.state["icon"] == "network-bluetooth-inactive" and names(c) == []); soft(False)
    do("S.told.clear()"); soft(True); c.say("power", True); ok("on", c.until(lambda c: c.state["on"]) and rf.read_bytes()[-8:] == bytes([0, 0, 0, 0, 2, 3, 0, 0]) and "hci0 Powered True" in do("S.told") and names(c))
    soft(False); plane.write_text("bluetooth"); c.say("open"); ok("airplane mode", c.until(lambda c: c.state["airplane"] and not c.state["on"] and "airplane" in c.state["tip"]))
    c.say("power", True); ok("does not turn on: says so", c.until(lambda c: c.state["error"] == "Bluetooth could not be switched on.", 10)); plane.unlink(); soft(True); (blue / "hard").write_text("1"); c.say("open"); c.until(lambda c: c.state["hard"]); c.say("power", True); ok("a switch on the PC", c.until(lambda c: "switch or key" in c.state["error"])); (blue / "hard").write_text("0"); c.say("open"); c.say("power", True); c.until(lambda c: c.state["on"])
    do("S.chip(1, False) and 1"); do("S.new(1, 'Headset', 0x240404, ['Paired'], chip=1) and 1"); c.say("power", True); ok("a second chip: the same device twice", c.until(lambda c: "Headset (hci0)" in names(c) and "Headset (hci1)" in names(c)), names(c))
    do("[S.remove(o) for o in list(S.o.values()) if 'hci1' in o.p] and 1"); ok("unplugged", c.until(lambda c: "Headset" in names(c)))

    bz.kill(); bz.wait(); ok("BlueZ is gone", c.until(lambda c: not c.state["ready"] and not c.state["devices"] and not c.state["on"])); bz = service(); ok("and back again", c.until(lambda c: c.state["ready"] and len(names(c)) == 4)); c.say("connect", key(1)); ok("and it works", c.until(is_("Headset", "on")))
    c.p.stdin.write('nonsense\n[]\n["connect"]\n{"a":1}\n[5]\n["power","x"]\n["pair","/nowhere"]\n["answer"]\n["cancel"]\n["sound","/x"]\n'); time.sleep(0.2); ok("nonsense does no harm", c.p.poll() is None)
    c.p.stdin.write("".join('["open"]\n["close"]\n' for _ in range(900)) + json.dumps(["disconnect", key(1)]) + "\n"); ok("many orders at once: all are read", c.until(is_("Headset", "off")))

    while c.read(0.4): pass
    n = c.lines; do("S.dev('Headset').set(D, ManufacturerData=dbus.Dictionary({'x': 1}, 'sv'))"); time.sleep(0.3); c.read(); ok("closed and idle: not one line", c.lines == n)
    p = f"/proc/{c.p.pid}/"; used = lambda: (sum(map(int, open(p + "stat").read().split(")")[1].split()[11:13])), int(next(l.split()[1] for l in open(p + "status") if l.startswith("voluntary"))))
    u = used(); wait = 20 if "--measure" in sys.argv else 3; time.sleep(wait); w = used(); ok("asleep", w == u, (u, w))
    mem = {l.split(":")[0]: l.split()[1] for l in open(p + "smaps_rollup") if ":" in l and "kB" in l}
    print(f"first line after {first * 1000:.0f} ms, PSS {mem['Pss']} kB, RSS {mem['Rss']} kB, own {int(mem['Private_Dirty']) + int(mem['Private_Clean'])} kB, asleep for {wait} s: {w[0] - u[0]} ticks and {w[1] - u[1]} wake-ups")
    c.p.stdin.close(); ok("it ends with the panel, silent on stderr", c.p.stderr.read() == "" and c.p.wait(3) == 0)
finally: c.p.kill(); bz.kill(); daemon.kill()
sys.exit(bool(bad))
