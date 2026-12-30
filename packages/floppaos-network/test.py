# SPDX-License-Identifier: GPL-3.0-or-later
"""The core of the network panel with a pretend NetworkManager on a D-Bus of its own: python3 test.py <the program "network"> [--measure].
Needs dbus-daemon, python-dbus, python-gobject. Nothing of the real network is touched."""
import atexit, json, os, queue, shutil, subprocess, sys, tempfile, threading, time
from pathlib import Path
import dbus, dbus.mainloop.glib, dbus.service
from gi.repository import GLib

NM, ROOT = "org.freedesktop.NetworkManager", "/org/freedesktop/NetworkManager"
PROPS, OM, TEST = "org.freedesktop.DBus.Properties", "org.freedesktop.DBus.ObjectManager", "org.floppaos.Test"
WIFI, LOCK = "802-11-wireless", "802-11-wireless-security"
U, B = dbus.UInt32, dbus.ByteArray
O = dbus.ObjectPath
RIGHT = "correct horse"

# ---- the pretend service (a process of its own, so that it can be killed and started again)
class Obj(dbus.service.Object):
    """Any object: its properties by interface"""
    def __init__(s, bus, path, ifaces): super().__init__(bus, path); s.p, s.i = path, ifaces
    @dbus.service.method(PROPS, "ssv")
    def Set(s, i, k, v): s.set(i, **{str(k): v}); S.hook(k, v)
    @dbus.service.signal(PROPS, "sa{sv}as")
    def PropertiesChanged(s, i, c, n): pass
    def set(s, i, **k): s.i[i].update(k); s.PropertiesChanged(i, dbus.Dictionary(k, "sv"), [])
class Dev(Obj):
    @dbus.service.signal(NM + ".Device", "uuu")
    def StateChanged(s, a, b, r): pass
    @dbus.service.method(NM + ".Device.Wireless", "a{sv}")
    def RequestScan(s, o): S.told.append("scan"); GLib.timeout_add(150, lambda: s.set(NM + ".Device.Wireless", LastScan=dbus.Int64(time.monotonic() * 1000)))
class Act(Obj):
    @dbus.service.signal(NM + ".Connection.Active", "uu")
    def StateChanged(s, a, r): pass
CON = NM + ".Settings.Connection"
class Con(Obj):
    @dbus.service.method(CON, "", "a{sa{sv}}")
    def GetSettings(s): return dbus.Dictionary({k: dbus.Dictionary({a: b for a, b in v.items() if a not in ("psk", "wep-key0")}, "sv") for k, v in s.s.items()}, "sa{sv}")
    @dbus.service.method(CON, "s", "a{sa{sv}}")
    def GetSecrets(s, n): return dbus.Dictionary({n: dbus.Dictionary({a: b for a, b in s.s.get(n, {}).items() if a == "psk"}, "sv")}, "sa{sv}")
    @dbus.service.method(CON, "a{sa{sv}}ua{sv}", "a{sv}")
    def Update2(s, n, f, o):
        if n: s.s = n
        s.disk = f == 1; s.Updated(); return dbus.Dictionary({}, "sv")
    @dbus.service.method(CON)
    def Delete(s): S.drop(s)
    @dbus.service.signal(CON)
    def Updated(s): pass
class Main(Obj):
    @dbus.service.method(NM, "", "a{ss}")
    def GetPermissions(s): return {NM + ".settings.modify.system": S.may}
    @dbus.service.method(NM, "ooo", "o")
    def ActivateConnection(s, c, d, x): return S.start(S.o[c], d).p
    @dbus.service.method(NM, "a{sa{sv}}ooa{sv}", "ooa{sv}")
    def AddAndActivateConnection2(s, n, d, x, o):
        if S.may == "refuse": raise dbus.DBusException("no", name=NM + ".PermissionDenied")
        c = S.save(n); c.disk = o["persist"] == "disk"; return c.p, S.start(c, d).p, dbus.Dictionary({}, "sv")
    @dbus.service.method(NM, "o")
    def DeactivateConnection(s, a): S.stop(S.o[a], 2)
class Agents(Obj):
    @dbus.service.method(NM + ".AgentManager", "su", sender_keyword="who")
    def RegisterWithCapabilities(s, n, c, who): S.agent = who
class Top(Obj):
    @dbus.service.method(OM, "", "a{oa{sa{sv}}}")
    def GetManagedObjects(s): return dbus.Dictionary({O(p): S.props(o) for p, o in S.o.items()}, "oa{sa{sv}}")
    @dbus.service.signal(OM, "oa{sa{sv}}")
    def InterfacesAdded(s, o, i): pass
    @dbus.service.signal(OM, "oas")
    def InterfacesRemoved(s, o, i): pass
class Ctl(Obj):
    """What the test asks for"""
    @dbus.service.method(TEST, "s", "s")
    def do(s, code): return json.dumps(eval(code, {"S": S, "NM": NM, "dbus": dbus}), default=str)

class Service:
    def __init__(s, bus):
        s.bus, s.o, s.n, s.told, s.agent, s.may, s.asked = bus, {}, 0, [], None, "yes", []
        s.kde, s.wallet = [], {}   # what KDE's agent was asked, and what it knows
        s.top = Top(bus, "/org/freedesktop", {}); Ctl(bus, "/test", {})
        s.main = s.add(Main, ROOT, {NM: {"WirelessEnabled": True, "WirelessHardwareEnabled": True, "WwanEnabled": True, "RadioFlags": U(1), "Connectivity": U(4), "State": U(20), "PrimaryConnection": O("/")}})
        s.add(Agents, ROOT + "/AgentManager", {})
        s.wlan = s.dev(2, "wlan0", ".Device.Wireless", {"AccessPoints": dbus.Array([], "o"), "ActiveAccessPoint": O("/"), "Bitrate": U(866000), "LastScan": dbus.Int64(1), "WirelessCapabilities": U(0x40), "HwAddress": "02:00:00:00:00:01"})
        s.eth = s.dev(1, "eth0", ".Device.Wired", {"Speed": U(1000), "HwAddress": "02:00:00:00:00:02"})
        s.add(Obj, ROOT + "/IP4Config/1", {NM + ".IP4Config": {"AddressData": dbus.Array([dbus.Dictionary({"address": "192.168.1.5", "prefix": U(24)}, "sv")], "a{sv}"), "Gateway": "192.168.1.1", "NameserverData": dbus.Array([dbus.Dictionary({"address": "9.9.9.9"}, "sv")], "a{sv}")}})
        s.add(Obj, ROOT + "/IP6Config/1", {NM + ".IP6Config": {"AddressData": dbus.Array([dbus.Dictionary({"address": a, "prefix": U(64)}, "sv") for a in ("2001:db8::5", "fe80::1")], "a{sv}"), "Gateway": "", "Nameservers": dbus.Array([], "ay")}})
        for a in (("Home", 40, 0x188, 2412), ("Home", 80, 0x188, 5180), ("Neighbour", 60, 0x188, 2437), ("Cafe", 90, 0, 2462), ("Office", 50, 0x288, 5240), ("New3", 30, 0x488, 5955), ("", 99, 0x188, 2412)): s.ap(*a)
        for n, k, x in (("Home", WIFI, {WIFI: {"ssid": B(b"Home")}, LOCK: {"key-mgmt": "wpa-psk", "psk": 'pa;ss"word'}}), ("Wired connection 1", "802-3-ethernet", {}), ("Work", "vpn", {})):
            s.save({"connection": {"id": n, "uuid": "uuid-" + n.split()[0].lower(), "type": k, "timestamp": dbus.UInt64(5)}, **x})
        s.con("Home").fine = True; s.wallet["Work"] = "x"
    def props(s, o): return dbus.Dictionary({i: dbus.Dictionary(p, "sv") for i, p in o.i.items()}, "sa{sv}")
    def add(s, kind, path, ifaces): o = s.o[path] = kind(s.bus, path, ifaces); s.top.InterfacesAdded(O(path), s.props(o)); return o
    def remove(s, o):
        if s.o.pop(o.p, None): o.remove_from_connection(); s.top.InterfacesRemoved(O(o.p), list(o.i))
    def next(s, what): s.n += 1; return f"{ROOT}/{what}/{s.n}"
    def dev(s, t, name, i, p): return s.add(Dev, s.next("Devices"), {NM + ".Device": {"Interface": name, "DeviceType": U(t), "State": U(30)}, NM + i: p})
    def ap(s, name, strength, rsn, mhz):
        a = s.add(Obj, s.next("AccessPoint"), {NM + ".AccessPoint": {"Ssid": B(name.encode()), "Strength": dbus.Byte(strength), "Flags": U(rsn != 0), "WpaFlags": U(0), "RsnFlags": U(rsn), "Frequency": U(mhz), "HwAddress": f"AA:BB:CC:00:00:{s.n:02X}", "LastSeen": dbus.Int32(1)}})
        s.wlan.set(NM + ".Device.Wireless", AccessPoints=dbus.Array([p for p, o in s.o.items() if NM + ".AccessPoint" in o.i], "o"))
    def aps(s, name): return [o for o in s.o.values() if NM + ".AccessPoint" in o.i and bytes(o.i[NM + ".AccessPoint"]["Ssid"]) == name.encode()]
    def loud(s, name, n): [o.set(NM + ".AccessPoint", Strength=dbus.Byte(n)) for o in s.aps(name)]
    def save(s, n):
        c = Con(s.bus, p := s.next("Settings"), {CON: {"Unsaved": False}}); c.s, c.disk, c.fine = n, True, False
        s.o[p] = c; s.top.InterfacesAdded(O(p), s.props(c)); return c
    def saved(s): return sorted(str(o.s["connection"]["id"]) for o in s.o.values() if isinstance(o, Con) and o.disk)
    def con(s, name): return next((o for o in s.o.values() if isinstance(o, Con) and o.s["connection"]["id"] == name), None)
    def drop(s, c): [s.stop(a, 11) for a in s.acts() if a.c is c]; s.remove(c)
    def acts(s): return [o for o in s.o.values() if isinstance(o, Act)]
    def start(s, c, d):
        t = str(c.s["connection"]["type"]); d = s.o.get(d) or (s.eth if t.startswith("802-3") else s.wlan)
        if t != "vpn": [s.stop(a, 2) for a in s.acts() if a.d is d and a.t != "vpn"]
        a = s.add(Act, s.next("ActiveConnection"), {NM + ".Connection.Active": {"Connection": O(c.p), "SpecificObject": O("/"), "Id": c.s["connection"]["id"], "Uuid": c.s["connection"]["uuid"], "Type": t, "Devices": dbus.Array([O(d.p)], "o"),
            "State": U(1), "StateFlags": U(0), "Ip4Config": O("/"), "Ip6Config": O("/")}}); a.c, a.d, a.t = c, d, t
        GLib.timeout_add(200, s.go, a); return a
    def agent_says(s, what, *a, sig, then):
        """Asks the program that connects first, like the real one, and KDE's agent only when that one has nothing"""
        def no(e): n = e.get_dbus_name().split(".")[-1]; s.asked.append(n); then(n)
        s.bus.get_object(s.agent, ROOT + "/SecretAgent", introspect=False).get_dbus_method(what, NM + ".SecretAgent")(*a, signature=sig, reply_handler=lambda *r: (s.asked.append("yes"), then("yes")), error_handler=no)
    def secrets(s, a, setting, flags, then):
        def answer(n):
            if n != "NoSecrets": return s.lost(a, 7)
            s.kde.append([setting, flags]); p = s.wallet.get(str(a.c.s["connection"]["id"]))
            then(p) if p else s.lost(a, 7)
        s.agent_says("GetSecrets", a.c.GetSettings(), O(a.c.p), setting, dbus.Array([], "s"), U(flags), sig="a{sa{sv}}osasu", then=answer)
    def save_secrets(s, name): s.agent_says("SaveSecrets", s.con(name).GetSettings(), O(s.con(name).p), sig="a{sa{sv}}o", then=lambda n: None)
    def go(s, a, given=None):
        k = a.c.s.get(LOCK, {})
        if a.p not in s.o: return
        other = "vpn" if a.t == "vpn" else "802-1x" if k.get("key-mgmt") == "wpa-eap" else None
        if other and not given: return s.secrets(a, other, 3, lambda p: s.go(a, p))   # even when a new one is needed
        if k.get("psk-flags") == 1 and not given: return s.secrets(a, LOCK, 5, lambda p: s.go(a, p))
        if a.t == WIFI and a.c.s[WIFI].get("mode") != "ap":
            if k and not other and not a.c.fine and (given or k.get("psk")) != RIGHT:
                if k["key-mgmt"] == "sae": return s.lost(a, 11)
                return s.secrets(a, LOCK, 3, lambda p: s.go(a, p))
            near = s.aps(bytes(a.c.s[WIFI]["ssid"]).decode())
            if not near: return s.lost(a, 53)
            s.wlan.set(NM + ".Device.Wireless", ActiveAccessPoint=O(max(near, key=lambda o: o.i[NM + ".AccessPoint"]["Strength"]).p))
        a.d.set(NM + ".Device", State=U(100)); a.set(NM + ".Connection.Active", State=U(2), Ip4Config=O(ROOT + "/IP4Config/1"), Ip6Config=O(ROOT + "/IP6Config/1")); a.StateChanged(2, 1)
        s.main.set(NM, State=U(70), PrimaryConnection=O(a.p))
    def lost(s, a, why): a.d.StateChanged(120, 60, why); s.stop(a, 3)
    def stop(s, a, why):
        if a.p not in s.o: return
        a.set(NM + ".Connection.Active", State=U(4)); a.StateChanged(4, why); s.remove(a)
        if a.t == WIFI: s.wlan.set(NM + ".Device.Wireless", ActiveAccessPoint=O("/"))
        a.d.set(NM + ".Device", State=U(30)); s.main.set(NM, State=U(20), PrimaryConnection=O("/"))
        if not a.c.disk: s.remove(a.c)
    def hook(s, k, v):
        s.told.append(f"{k} {bool(v)}")
        if k == "WirelessEnabled" and not v: [s.stop(a, 2) for a in s.acts() if a.t == WIFI]; [s.remove(o) for o in list(s.o.values()) if NM + ".AccessPoint" in o.i]

if sys.argv[1:] == ["pretend"]:
    dbus.mainloop.glib.DBusGMainLoop(set_as_default=True); bus = dbus.SystemBus(); S = Service(bus); name = dbus.service.BusName(NM, bus); print("here", flush=True); GLib.MainLoop().run(); sys.exit()

# ---- the test
tmp = tempfile.TemporaryDirectory(); T = Path(tmp.name); prog, bad = sys.argv[1], 0
(T / "bus.conf").write_text(f'<busconfig><listen>unix:path={T}/bus</listen><policy context="default"><allow user="*"/><allow own="*"/><allow send_type="method_call"/><allow send_destination="*"/><allow receive_sender="*"/></policy></busconfig>')
daemon = subprocess.Popen(["dbus-daemon", "--nofork", f"--config-file={T}/bus.conf"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); atexit.register(daemon.kill)
os.environ.update(DBUS_SYSTEM_BUS_ADDRESS=f"unix:path={T}/bus", FLOPPAOS_ROOT=str(T / "root"), XDG_STATE_HOME=str(T / "state"))
net = T / "root/sys/class/net/wlan0/statistics"; net.mkdir(parents=True); (net / "rx_bytes").write_text("1000"); (net / "tx_bytes").write_text("0")
blue = T / "root/sys/class/rfkill/rfkill0"; blue.mkdir(parents=True); (blue / "type").write_text("bluetooth"); (blue / "soft").write_text("0")
(T / "root/dev").mkdir(); rf = T / "root/dev/rfkill"; rf.write_bytes(b"")
while not (T / "bus").exists(): time.sleep(0.02)
def service():
    p = subprocess.Popen([sys.executable, __file__, "pretend"], stdout=subprocess.PIPE, text=True); assert p.stdout.readline() == "here\n"; return p
class Core:
    def __init__(s):
        s.t = time.monotonic(); s.p = subprocess.Popen([prog], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, bufsize=1); s.q, s.state, s.other, s.lines, s.raw = queue.Queue(), None, [], 0, ""
        threading.Thread(target=lambda: [s.q.put((time.monotonic(), l)) for l in s.p.stdout], daemon=True).start()
    def read(s, wait=0.0):
        try: s.at, l = s.q.get(timeout=wait) if wait else s.q.get_nowait()
        except queue.Empty: return False
        s.lines += 1; s.raw += l; d = json.loads(l)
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
    global bad; print("ok" if good else "FAIL", what, "" if good else more or c.state); bad += not good
def do(code): return json.loads(bus.get_object(NM, "/test", introspect=False).do(code, dbus_interface=TEST))
rows = lambda c: [n["name"] for n in c.state["available"]]
row = lambda c, n: next((x for x in c.state["available"] if x["name"] == n), None)
act = lambda c: [(a["name"], a["state"]) for a in c.state["active"]]

nm = service(); bus = dbus.bus.BusConnection(os.environ["DBUS_SYSTEM_BUS_ADDRESS"]); c = Core()
try:
    ok("the first line", c.until(lambda c: c.state["ready"])); first = c.at - c.t
    ok("known first, then by signal, one row for each name", rows(c) == ["Home", "Wired connection 1", "Work", "Cafe", "Neighbour", "Office", "New3"], rows(c))
    ok("what is known about them", (row(c, "Home")["signal"], row(c, "Home")["known"], row(c, "Cafe")["secured"], row(c, "Office")["enterprise"], row(c, "Work")["kind"]) == (80, True, False, True, "vpn"))
    ok("nothing connected", (c.state["wifi"], c.state["airplane"], c.state["online"], c.state["active"], c.state["tip"]) == (True, False, "full", [], "Not connected"))
    ok("password, wrong or missing, is no error", c.state["error"] == "" and c.state["busy"] == "")

    c.say("connect", "Home"); ok("busy while it connects", c.until(lambda c: c.state["busy"] == "Home"))
    ok("a known Wi-Fi", c.until(lambda c: act(c) == [("Home", "on")] and not c.state["busy"]))
    a = c.state["active"][0]; d = dict(a["details"])
    ok("its details", d == {"Signal": "80 %", "Security": "WPA2", "Band and channel": "5 GHz, channel 36", "Access point": d["Access point"], "Link speed": "866 Mbit/s", "IPv4 address": "192.168.1.5", "Gateway": "192.168.1.1", "DNS": "9.9.9.9", "IPv6 address": "2001:db8::5", "Hardware address": "02:00:00:00:00:01"}, d)
    ok("not in the list any more", "Home" not in rows(c) and (a["key"], a["device"], a["signal"]) == ("uuid-home", "wlan0", 80))
    ok("tray", (c.state["icon"], c.state["tip"]) == ("network-wireless-signal-excellent", "Connected to Home"))

    c.say("share", "uuid-home"); ok("share", c.until(lambda c: c.got("share"))); s = c.got("share")
    ok("the text for phones", s["text"] == r'WIFI:T:WPA;S:Home;P:pa\;ss\"word;;' and s["key"] == "uuid-home", s)
    n = len(s["qr"]) + 8; dark = lambda x, y: 4 <= x < n - 4 and 4 <= y < n - 4 and s["qr"][y - 4][x - 4] == "1"
    (T / "qr.pgm").write_bytes(b"P5 %d %d 255\n" % (n * 8, n * 8) + bytes(0 if dark(x // 8, y // 8) else 255 for y in range(n * 8) for x in range(n * 8)))
    if shutil.which("zbarimg"): r = subprocess.run(["zbarimg", "-q", "--raw", T / "qr.pgm"], capture_output=True, text=True).stdout.strip(); ok("a scanner reads the code", r == s["text"], r)
    else: print("-- no zbarimg here, the code was not read")

    # closed and nothing happens: silence. Small changes of the signal are nothing
    while c.read(0.4): pass
    n = c.lines; do('S.loud("Home", 78)'); do('S.loud("Cafe", 88)'); do('S.aps("Cafe")[0].set(NM + ".AccessPoint", LastSeen=dbus.Int32(99))'); time.sleep(2); c.read(); ok("closed and idle: not one line", c.lines == n)
    ok("closed: no search", "scan" not in do("S.told"))

    c.say("open"); ok("open: the newest signal, and it searches", c.until(lambda c: c.state["scanning"] and c.state["active"][0]["signal"] == 78))
    ok("the search ends", c.until(lambda c: not c.state["scanning"])); (net / "rx_bytes").write_text("501000"); ok("speed", c.until(lambda c: any(o["type"] == "speed" and o["down"] > 300000 for o in c.other))); o = c.got("speed")
    ok("of the right device", o["device"] == "wlan0" and o["up"] == 0, o); c.other.clear(); c.until(lambda c: False, 3.2); n = len([o for o in c.other if o["type"] == "speed"]); ok("once a second", n in (3, 4), n)
    c.say("close"); c.say("open"); c.say("close"); time.sleep(0.3); ok("no second search within 15 seconds", do("S.told.count('scan')") == 1); c.other.clear(); c.until(lambda c: False, 1.5); ok("closed: no speed", not c.got("speed"))

    c.say("disconnect", "uuid-home"); ok("disconnect", c.until(lambda c: not c.state["active"] and "Home" in rows(c)))
    c.say("connect", "Neighbour"); ok("a new one asks for a password", c.until(lambda c: c.got("password") == {"type": "password", "key": "Neighbour"}) and c.state["error"] == "" and not c.state["busy"]); ok("and does not start", not do("len(S.acts())"))
    c.say("connect", "Neighbour", "short"); ok("too short to be one", c.until(lambda c: c.got("password")))
    c.say("connect", "Neighbour", "not the right one"); ok("a wrong password", c.until(lambda c: c.got("password") and not c.state["busy"] and not c.state["active"]) and c.state["error"] == ""); time.sleep(0.2)
    ok("KDE's window stays away", do("S.asked") == ["UserCanceled"], do("S.asked")); ok("nothing broken stays behind", do("S.con('Neighbour')") is None and not row(c, "Neighbour")["known"])
    c.say("connect", "Neighbour", RIGHT); ok("the right password", c.until(lambda c: act(c) == [("Neighbour", "on")] and not c.state["busy"])); time.sleep(0.2); ok("and it is saved", "Neighbour" in do("S.saved()"), do("S.saved()"))
    c.say("connect", "New3", "wrong for wpa3"); ok("a wrong password of WPA3", c.until(lambda c: c.got("password")) and do("S.con('New3')") is None)
    c.say("connect", "Office"); ok("a network of a company: KDE's settings", c.until(lambda c: c.got("settings")))
    c.say("connect", "Cafe"); ok("an open one", c.until(lambda c: act(c) == [("Cafe", "on")] and not c.state["busy"]))
    c.say("connect", "uuid-work"); ok("a VPN on top", c.until(lambda c: act(c) == [("Cafe", "on"), ("Work", "on")] and not c.state["busy"]) and c.state["tip"].endswith("with Work")); c.say("disconnect", "uuid-work"); ok("and off", c.until(lambda c: act(c) == [("Cafe", "on")]))
    ok("the VPN's password is KDE's business", do("S.kde") == [["vpn", 3]], do("S.kde"))
    c.say("connect", "uuid-wired"); ok("the cable", c.until(lambda c: ("Wired connection 1", "on") in act(c) and c.state["icon"] == "network-wired-activated")); c.say("disconnect", "uuid-wired"); c.until(lambda c: len(act(c)) == 1)

    # passwords that KDE keeps (psk-flags 1): the first question is no wrong password, KDE's agent answers it
    new = lambda n, k: do(f"S.save({{'connection': {{'id': '{n}', 'uuid': 'uuid-{n}', 'type': '{WIFI}'}}, '{WIFI}': {{'ssid': dbus.ByteArray(b'{n}')}}, '{LOCK}': {k}}}) and 1")
    do("S.ap('Wallet', 70, 0x188, 2412)"); new("Wallet", {"key-mgmt": "wpa-psk", "psk-flags": 1}); do(f"S.wallet.update(Wallet='{RIGHT}')"); do("S.kde.clear() or S.asked.clear()")
    c.until(lambda c: row(c, "Wallet") and row(c, "Wallet")["known"]); c.say("connect", "Wallet"); ok("KDE keeps the password: no question", c.until(lambda c: act(c) == [("Wallet", "on")] and not c.state["busy"]) and not c.got("password") and do("S.kde") == [[LOCK, 5]] and do("S.asked") == ["NoSecrets"], (do("S.kde"), do("S.asked"), c.other))
    do("S.wallet.update(Wallet='old one')"); c.say("connect", "Wallet"); ok("KDE's password is wrong: now the panel asks", c.until(lambda c: c.got("password") == {"type": "password", "key": "Wallet"} and not c.state["busy"]) and do("S.asked")[1:] == ["NoSecrets", "UserCanceled"] and "Wallet" in do("S.saved()"), do("S.asked"))
    do("S.wallet.clear()"); c.say("connect", "Wallet"); ok("KDE has none: the panel asks", c.until(lambda c: c.got("password") and not c.state["busy"]) and c.state["error"] == "")
    do("S.asked.clear() or S.save_secrets('Wallet')"); time.sleep(0.2); ok("keeping passwords stays with KDE", do("S.asked") == ["NoSecrets"], do("S.asked"))
    new("Office", {"key-mgmt": "wpa-eap"}); do("S.wallet.update(Office='x')"); do("S.kde.clear()"); c.until(lambda c: row(c, "Office")["known"]); c.say("connect", "Office"); ok("a saved network of a company: KDE's agent too", c.until(lambda c: act(c) == [("Office", "on")] and not c.state["busy"]) and do("S.kde") == [["802-1x", 3]] and not c.got("password"), do("S.kde"))
    do("S.wallet.clear()"); c.say("connect", "Office"); ok("without its password: an error, no password box", c.until(lambda c: c.state["error"]) and not c.got("password")); [c.say("forget", n) for n in ("Office", "Wallet")]; do("[S.remove(o) for o in S.aps('Wallet')]"); c.until(lambda c: not row(c, "Wallet") and not row(c, "Office")["known"])

    # a saved one whose password was changed at the router: it stays saved, with the new one
    do("setattr(S.con('Home'), 'fine', False)"); c.say("connect", "Home"); ok("the saved password is wrong now", c.until(lambda c: c.got("password") and not c.state["busy"])); ok("it stays saved", "Home" in do("S.saved()"))
    c.say("connect", "Home", RIGHT); ok("the new one", c.until(lambda c: act(c) == [("Home", "on")] and not c.state["busy"])); ok("is kept", do("S.con('Home').s['802-11-wireless-security']['psk']") == RIGHT and do("len([1 for n in S.saved() if n == 'Home'])") == 1)
    do("[S.remove(o) for o in S.aps('Cafe')]"); c.say("connect", "Cafe"); ok("out of reach", c.until(lambda c: c.state["error"] == "Cafe is out of reach.")); c.say("forget", "Cafe"); ok("forget", c.until(lambda c: "Cafe" not in do("S.saved()") and c.state["error"] == ""))
    c.say("forget", "Neighbour"); ok("forgotten, but still there", c.until(lambda c: row(c, "Neighbour") and not row(c, "Neighbour")["known"]))
    do("setattr(S, 'may', 'refuse')"); c.say("connect", "Neighbour", RIGHT); ok("not allowed", c.until(lambda c: c.state["error"] == "You are not allowed to change the network.") and not c.state["busy"]); do("setattr(S, 'may', 'auth')")
    c.say("connect", "Neighbour", RIGHT); c.until(lambda c: act(c) == [("Neighbour", "on")]); ok("may not save for everybody: only for this person", len(do("S.con('Neighbour').s['connection']['permissions']")) == 1); do("setattr(S, 'may', 'yes')")

    c.say("hotspot", True); ok("hotspot", c.until(lambda c: c.state["hotspot"]["on"] and c.state["hotspot"]["password"]) and len(c.state["hotspot"]["password"]) == 12 and c.state["hotspot"]["name"] and not c.state["active"]); h = c.state["hotspot"]
    c.say("hotspot", False); ok("hotspot off", c.until(lambda c: not c.state["hotspot"]["on"]) and c.state["hotspot"]["password"] is None and c.state["hotspot"]["can"]); c.say("hotspot", True); ok("again: the same one", c.until(lambda c: c.state["hotspot"] == h)); c.say("hotspot", False); c.until(lambda c: not c.state["hotspot"]["on"])

    c.say("airplane", True); ok("airplane mode", c.until(lambda c: c.state["airplane"] and c.state["wifi"] is False) and c.state["icon"] == "network-flightmode-on"); ok("Bluetooth goes off too", rf.read_bytes()[-8:] == bytes([0, 0, 0, 0, 2, 3, 1, 0]), rf.read_bytes()); (blue / "soft").write_text("1")
    c.p.stdin.close(); c.p.wait(3); c.p.stdout.close(); raw = c.raw; ok("it ends with the panel", c.p.returncode == 0); c = Core(); ok("airplane mode outlives it", c.until(lambda c: c.state["airplane"]))
    c.say("airplane", False); ok("and back", c.until(lambda c: not c.state["airplane"] and c.state["wifi"]) and rf.read_bytes()[-8:] == bytes([0, 0, 0, 0, 2, 3, 0, 0]) and do("S.told")[-2:] == ["WirelessEnabled True", "WwanEnabled True"])
    c.say("wifi", False); ok("Wi-Fi off", c.until(lambda c: c.state["wifi"] is False) and c.state["tip"] == "Wi-Fi is off" and not c.state["airplane"] and rows(c) == ["Home", "Neighbour", "Wired connection 1", "Work"][2:], rows(c)); c.say("wifi", True); ok("and on", c.until(lambda c: c.state["wifi"]))

    nm.kill(); nm.wait(); ok("NetworkManager is gone", c.until(lambda c: not c.state["ready"] and not c.state["available"])); nm = service(); ok("and back again", c.until(lambda c: c.state["ready"] and len(rows(c)) == 7)); c.say("connect", "Home"); ok("and it works", c.until(lambda c: act(c) == [("Home", "on")] and not c.state["busy"]))
    c.say("connect", "Neighbour", "not the right one"); ok("the password too", c.until(lambda c: c.got("password")) and do("S.asked") == ["UserCanceled"])
    c.p.stdin.write('nonsense\n[]\n["connect"]\n{"a":1}\n[5]\n["wifi","x"]\n'); time.sleep(0.2); ok("nonsense does no harm", c.p.poll() is None)
    c.p.stdin.write("".join('["open"]\n["close"]\n' for _ in range(900)) + '["connect","Home"]\n'); ok("many orders at once: all are read", c.until(lambda c: act(c) == [("Home", "on")]))
    ok("no password was ever said", RIGHT not in raw + c.raw and "not the right one" not in raw + c.raw)

    while c.read(0.4): pass
    p = f"/proc/{c.p.pid}/"; used = lambda: (sum(map(int, open(p + "stat").read().split(")")[1].split()[11:13])), int(next(l.split()[1] for l in open(p + "status") if l.startswith("voluntary"))))
    u = used(); wait = 20 if "--measure" in sys.argv else 3; time.sleep(wait); w = used(); ok("asleep", w == u, (u, w))
    mem = {l.split(":")[0]: l.split()[1] for l in open(p + "smaps_rollup") if ":" in l and "kB" in l}
    print(f"first line after {first * 1000:.0f} ms, PSS {mem['Pss']} kB, RSS {mem['Rss']} kB, own {int(mem['Private_Dirty']) + int(mem['Private_Clean'])} kB, asleep for {wait} s: {w[0] - u[0]} ticks and {w[1] - u[1]} wake-ups")
    c.p.stdin.close(); ok("silent on stderr", c.p.stderr.read() == "")
finally: c.p.kill(); nm.kill(); daemon.kill()
sys.exit(bool(bad))
