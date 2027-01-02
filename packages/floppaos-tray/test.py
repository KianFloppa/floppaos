# SPDX-License-Identifier: GPL-3.0-or-later
"""The core of the tray with pretend apps on a D-Bus of its own: python3 test.py <the program "tray"> [--measure].
Needs dbus-daemon, python-dbus, python-gobject."""
import atexit, json, os, queue, struct, subprocess, sys, tempfile, threading, time, zlib
from pathlib import Path
import dbus, dbus.mainloop.glib, dbus.service
from gi.repository import GLib

W, I, M, PROPS, O, TEST = "org.kde.StatusNotifierWatcher", "org.kde.StatusNotifierItem", "com.canonical.dbusmenu", "org.freedesktop.DBus.Properties", dbus.ObjectPath, "org.floppaos.Test"
arr = lambda l, s: dbus.Array(l, signature=s)
dic = lambda d: dbus.Dictionary(d, signature="sv")
def pix(w, h, a, r, g, b): return dbus.Struct((dbus.Int32(w), dbus.Int32(h), dbus.ByteArray(bytes([a, r, g, b]) * w * h)), signature="iiay")

# ---- a pretend app (a process of its own, so that it can be killed)
class Icon(dbus.service.Object):
    def __init__(s, bus, path, **k):
        super().__init__(bus, path); s.told, s.n = [], 0
        s.p = {"Category": "ApplicationStatus", "Id": "app", "Title": "An app", "Status": "Active", "IconName": "", "IconPixmap": arr([], "(iiay)"), "OverlayIconName": "", "AttentionIconName": "", "IconThemePath": "", "ItemIsMenu": False, "Menu": O("/menu"), "ToolTip": dbus.Struct(("", arr([], "(iiay)"), "", ""), signature="sa(iiay)ss")}; s.p.update(k)
    @dbus.service.method(PROPS, "s", "a{sv}")
    def GetAll(s, i):
        s.n += 1
        if s.p.get("late"): s.p.pop("late"); raise dbus.DBusException("not yet", name="org.x.No")
        return dic({k: v for k, v in s.p.items() if not k.startswith("_")})
    @dbus.service.method(I, "ii")
    def Activate(s, x, y):
        s.told.append(f"activate {x} {y}")
        if s.p.get("_menuonly"): raise dbus.DBusException("no", name="org.freedesktop.DBus.Error.UnknownMethod")
    @dbus.service.method(I, "ii")
    def SecondaryActivate(s, x, y): s.told.append(f"second {x} {y}")
    @dbus.service.method(I, "ii")
    def ContextMenu(s, x, y): s.told.append(f"own menu {x} {y}")
    @dbus.service.method(I, "is")
    def Scroll(s, d, o): s.told.append(f"scroll {d} {o}")
    @dbus.service.method(I, "s")
    def ProvideXdgActivationToken(s, t): s.told.append(f"token {t}")
    @dbus.service.signal(I)
    def NewIcon(s): pass
    @dbus.service.signal(I)
    def NewTitle(s): pass
    @dbus.service.signal(I, "s")
    def NewStatus(s, st): pass
    def set(s, sig="NewIcon", **k): s.p.update(k); getattr(s, sig)()
class Menu(dbus.service.Object):
    def __init__(s, bus, path): super().__init__(bus, path); s.told, s.more = [], []
    def e(s, id, kids=(), **p): return dbus.Struct((dbus.Int32(id), dic({k.replace("_", "-"): v for k, v in p.items()}), arr(kids, "v")), signature="ia{sv}av")
    @dbus.service.method(M, "i", "b")
    def AboutToShow(s, i): s.told.append(f"about {i}"); return i == 5
    @dbus.service.method(M, "isvu")
    def Event(s, i, what, data, t): s.told.append(f"{what} {i}")
    @dbus.service.method(M, "iias", "u(ia{sv}av)")
    def GetLayout(s, parent, depth, names):
        sub = [s.e(6, label="_Deep")] + [s.e(7, label="Filled when it opens")] * ("about 5" in s.told)
        if parent == 5: return dbus.UInt32(1), s.e(5, sub, children_display="submenu")
        l = [s.e(1, type="separator"), s.e(2, label="_Open & see", icon_name="document-open", shortcut=arr([arr(["Control", "o"], "s")], "as")), s.e(3, type="separator"), s.e(4, type="separator"), s.e(5, sub, label="More", children_display="submenu"),
             s.e(8, label="Mute", toggle_type="checkmark", toggle_state=dbus.Int32(1)), s.e(9, label="Hidden", visible=False), s.e(10, label="Not now", enabled=False, icon_data=dbus.ByteArray(b"\x89PNG\r\n\x1a\nxx")), *s.more, s.e(11, type="separator")]
        return dbus.UInt32(1), s.e(0, l, children_display="submenu")
    @dbus.service.signal(M, "ui")
    def LayoutUpdated(s, r, p): pass
class Ctl(dbus.service.Object):
    @dbus.service.method(TEST, "s", "s")
    def do(s, code): return json.dumps(eval(code, {**globals(), "bus": s.connection, "S": S}), default=str)
class S: icons, menus = {}, {}
def new(name, path="/StatusNotifierItem", how="name", **k):
    bus = dbus.SessionBus(); i = S.icons[name] = Icon(bus, path, **k)
    if "/menu" not in S.menus: S.menus["/menu"] = Menu(bus, "/menu")
    reg(path, how)
def reg(path="/StatusNotifierItem", how="name"):
    bus = dbus.SessionBus(); bus.get_object(W, "/StatusNotifierWatcher", introspect=False).RegisterStatusNotifierItem(path if how == "path" else bus.get_unique_name() if how == "unique" else S.name, dbus_interface=W, reply_handler=lambda: None, error_handler=print)
class Background(dbus.service.Object):
    apps = [{"app_id": "org.x.Player", "instance": "11", "message": "Plays\nmusic"}, {"app_id": "org.x.Player", "instance": "12"}, {"app_id": "org.x.Other", "instance": "13"}]
    @dbus.service.method(PROPS, "ss", "v")
    def Get(s, i, p): return arr([dic(a) for a in s.apps], "a{sv}")
    @dbus.service.signal(PROPS, "sa{sv}as")
    def PropertiesChanged(s, i, c, n): pass
if sys.argv[1:2] == ["pretend"]:
    dbus.mainloop.glib.DBusGMainLoop(set_as_default=True); b = dbus.SessionBus(); S.name = sys.argv[2]; keep = dbus.service.BusName(S.name, b); Ctl(b, "/test"); print("here", flush=True); GLib.MainLoop().run(); sys.exit()

# ---- the test
tmp = tempfile.TemporaryDirectory(); T = Path(tmp.name); prog, bad = sys.argv[1], 0
(T / "bus.conf").write_text(f'<busconfig><listen>unix:path={T}/bus</listen><policy context="default"><allow user="*"/><allow own="*"/><allow send_type="method_call"/><allow send_destination="*"/><allow receive_sender="*"/></policy></busconfig>')
daemon = subprocess.Popen(["dbus-daemon", "--nofork", f"--config-file={T}/bus.conf"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); atexit.register(daemon.kill)
(T / "run").mkdir(); (T / "share/applications").mkdir(parents=True); (T / "share/applications/org.x.Player.desktop").write_text("[Desktop Entry]\nName=Player\nIcon=player\n[Desktop Action x]\nName=No\n")
os.environ.update(DBUS_SESSION_BUS_ADDRESS=f"unix:path={T}/bus", XDG_RUNTIME_DIR=str(T / "run"), XDG_DATA_HOME=str(T / "share"), XDG_DATA_DIRS=str(T / "none"))
while not (T / "bus").exists(): time.sleep(0.02)
procs = []
class App:
    def __init__(s, name): s.name = name; s.p = subprocess.Popen([sys.executable, __file__, "pretend", name], stdout=subprocess.PIPE, text=True); procs.append(s.p); assert s.p.stdout.readline() == "here\n"
    def do(s, code): return json.loads(bus.get_object(s.name, "/test", introspect=False).do(code, dbus_interface=TEST))
    def end(s): s.p.kill(); s.p.wait()
class Core:
    def __init__(s):
        s.t = time.monotonic(); s.p = subprocess.Popen([prog], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, bufsize=1); procs.append(s.p); s.q, s.state, s.other, s.lines = queue.Queue(), None, [], 0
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
    def got(s, kind): return next((o for o in reversed(s.other) if o["type"] == kind), None)
    def places(s): return {i["title"]: i["place"] for i in s.state["items"]}
def ok(what, good, more=""):
    global bad; print("ok" if good else "FAIL", what, "" if good else more or json.dumps(c.state, ensure_ascii=False)); bad += not good
item = lambda t: lambda c: next((i for i in c.state["items"] if i["title"] == t), None)
def png(f):
    d = Path(f).read_bytes(); n, data, w, h = 8, b"", 0, 0
    while n < len(d):
        l = struct.unpack(">I", d[n:n + 4])[0]; k, b = d[n + 4:n + 8], d[n + 8:n + 8 + l]; assert zlib.crc32(k + b) == struct.unpack(">I", d[n + 8 + l:n + 12 + l])[0]
        if k == b"IHDR": w, h = struct.unpack(">II", b[:8])
        if k == b"IDAT": data += b
        n += 12 + l
    return w, h, tuple(zlib.decompress(data)[1:5])
def prop(name): return bus.get_object(W, "/StatusNotifierWatcher", introspect=False).Get(W, name, dbus_interface=PROPS)
owner = lambda n: bus.get_name_owner(n)

bus = dbus.bus.BusConnection(os.environ["DBUS_SESSION_BUS_ADDRESS"]); c = Core()
try:
    ok("the first line", c.until(lambda c: c.state["items"] == [])); first = c.at - c.t
    ok("it is the watcher when nobody else is", c.until(lambda c: bus.name_has_owner(W)) and prop("IsStatusNotifierHostRegistered") == True and prop("ProtocolVersion") == 0 and list(prop("RegisteredStatusNotifierItems")) == [])
    ok("it says what it can", "RegisterStatusNotifierItem" in bus.get_object(W, "/StatusNotifierWatcher", introspect=False).Introspect(dbus_interface="org.freedesktop.DBus.Introspectable"))
    a = App("org.x.A"); a.do("new('a', Id='a', Title='Zed', IconName='zed', ToolTip=dbus.Struct(('', arr([], '(iiay)'), 'Tip', '<b>two</b><br>lines &amp; more'), signature='sa(iiay)ss'))")
    ok("an icon", c.until(item("Zed")) and {k: item("Zed")(c)[k] for k in ("key", "id", "icon", "over", "tip", "alarm", "menu", "place")} == {"key": "org.x.A/StatusNotifierItem", "id": "a", "icon": {"name": "zed", "file": ""}, "over": None, "tip": ["Tip", "two\nlines & more"], "alarm": False, "menu": True, "place": "bar"})
    b = App("org.x.B"); b.do("new('b', path='/org/ayatana/b', how='path', Id='b', Title='', Category='Communications', IconPixmap=arr([pix(16, 16, 255, 1, 1, 1), pix(256, 128, 255, 200, 100, 50), pix(64, 64, 255, 10, 20, 30)], '(iiay)'), ToolTip=dbus.Struct(('', arr([], '(iiay)'), 'Only a tip', ''), signature='sa(iiay)ss'))")
    ok("one with only a path, a raw picture and no title", c.until(item("Only a tip")) and png(item("Only a tip")(c)["icon"]["file"]) == (64, 64, (10, 20, 30, 255)))
    ok("both are listed", [str(x).split("/", 1)[1] for x in prop("RegisteredStatusNotifierItems")] == ["StatusNotifierItem", "org/ayatana/b"])
    ok("only this user can see the pictures", oct((T / "run/floppaos-tray" / str(c.p.pid)).stat().st_mode)[-3:] == "700")
    old = item("Only a tip")(c)["icon"]["file"]; b.do("S.icons['b'].set(IconPixmap=arr([pix(300, 300, 255, 9, 9, 9)], '(iiay)'))"); ok("a new picture, made smaller", c.until(lambda c: item("Only a tip")(c)["icon"]["file"] != old) and png(item("Only a tip")(c)["icon"]["file"])[:2] == (128, 128))
    b.do("S.icons['b'].set(IconPixmap=arr([pix(48, 48, 255, 8, 8, 8)], '(iiay)'))"); c.until(lambda c: png(item("Only a tip")(c)["icon"]["file"])[0] == 48); b.do("S.icons['b'].set(IconPixmap=arr([pix(48, 48, 255, 7, 8, 8)], '(iiay)'))"); time.sleep(0.3); c.read(); ok("old pictures go", len(list((T / "run/floppaos-tray" / str(c.p.pid)).iterdir())) <= 2)
    theme = T / "icons/hicolor"; [(theme / s / "apps").mkdir(parents=True) for s in ("16x16", "64x64")]; [(theme / s / "apps/own.png").write_text("x") for s in ("16x16", "64x64")]
    a.do(f"S.icons['a'].set(IconName='own', IconThemePath='{T}/icons', OverlayIconName='dot', AttentionIconName='alarm')"); ok("an icon in the app's own folder, and a small one over it", c.until(lambda c: item("Zed")(c)["over"] == {"name": "dot", "file": ""}) and item("Zed")(c)["icon"]["file"] == str(theme / "64x64/apps/own.png"))
    a.do("S.icons['a'].p.update(Status='NeedsAttention') or S.icons['a'].NewStatus('NeedsAttention')"); ok("it wants to be seen", c.until(lambda c: item("Zed")(c)["alarm"]) and item("Zed")(c)["icon"]["name"] == "alarm")
    a.do("S.icons['a'].p.update(Status='Passive') or S.icons['a'].NewStatus('Passive')"); ok("quiet: behind the arrow", c.until(lambda c: item("Zed")(c)["place"] == "behind"))
    a.do("S.icons['a'].p.update(Status='Active') or S.icons['a'].NewStatus('Active')"); c.until(lambda c: item("Zed")(c)["place"] == "bar")

    # the panels, order and settings
    c.say("applets", [{"id": "org.floppaos.network", "title": "Network", "category": "Hardware", "status": "active"}, {"id": "org.floppaos.player", "title": "Player", "category": "ApplicationStatus", "status": "passive"}, {"id": "org.floppaos.sound", "title": "Audio", "category": "Hardware", "status": "active"}])
    ok("panels and apps in one order", c.until(item("Network")) and [i["title"] for i in c.state["items"]] == ["Player", "Zed", "Only a tip", "Audio", "Network"], c.places()); ok("a panel with nothing to say is behind the arrow", c.places()["Player"] == "behind")
    c.say("set", {"shown": ["org.floppaos.player"], "hidden": ["a"], "off": ["b"], "all": False}); ok("as chosen", c.until(lambda c: c.places() == {"Player": "bar", "Zed": "behind", "Only a tip": "off", "Audio": "bar", "Network": "bar"}), c.places())
    c.say("open"); c.say("set", {}); a.do("S.icons['a'].p.update(Status='Passive') or S.icons['a'].NewStatus('Passive')"); time.sleep(0.2); c.read(); ok("nothing moves while it is looked at", c.places()["Zed"] == "behind" and c.places()["Player"] == "bar"); c.say("close"); ok("and then it does", c.until(lambda c: c.places()["Player"] == "behind"))
    c.say("set", {"all": True}); ok("always show all", c.until(lambda c: set(c.places().values()) == {"bar"})); c.say("set", {}); a.do("S.icons['a'].set(Status='Active')")

    # clicks
    k = "org.x.A/StatusNotifierItem"; told = lambda: a.do("S.icons['a'].told"); mt = lambda: a.do("S.menus['/menu'].told")
    c.say("activate", k, 5, 6, "tok"); c.say("second", k, 7, 8, ""); c.say("scroll", k, -120, "vertical"); c.say("scroll", k, 0, "vertical"); time.sleep(0.2); ok("click, middle click, wheel", told() == ["token tok", "activate 5 6", "second 7 8", "scroll -120 vertical"], told())
    c.say("menu", k, 1, 2, ""); want = [{"id": 2, "text": "&Open && see", "can": True, "icon": {"name": "document-open", "file": ""}, "keys": "Ctrl+O"}, {"id": 3, "line": True}, {"id": 5, "text": "More", "can": True, "icon": {"name": "", "file": ""}, "below": [{"id": 6, "text": "&Deep", "can": True, "icon": {"name": "", "file": ""}}]}, {"id": 8, "text": "Mute", "can": True, "icon": {"name": "", "file": ""}, "mark": "checkmark", "on": True}]
    ok("a menu", c.until(lambda c: c.got("menu")) and c.got("menu")["entries"][:4] == want and len(c.got("menu")["entries"]) == 5 and c.got("menu")["entries"][4]["can"] is False and c.got("menu")["entries"][4]["icon"]["file"].endswith(".png"), c.other)
    c.say("below", k, 5); ok("a part that is filled when it opens", c.until(lambda c: c.got("below")) and [e["text"] for e in c.got("below")["entries"]] == ["&Deep", "Filled when it opens"], c.other)
    c.say("nothing"); a.do("S.menus['/menu'].more.append(S.menus['/menu'].e(20, label='New one')) or S.menus['/menu'].LayoutUpdated(2, 0)"); ok("it changes while it is open", c.until(lambda c: c.got("menu") and c.got("menu")["entries"][-1]["text"] == "New one"))
    c.say("pick", k, 8, "t2"); c.say("shut", k); time.sleep(0.2); ok("chosen and closed", mt() == ["about 0", "opened 0", "opened 5", "about 5", "clicked 8", "closed 0"] and told()[-1] == "token t2", mt())
    c.say("nothing"); a.do("S.menus['/menu'].LayoutUpdated(3, 0)"); time.sleep(0.2); c.read(); ok("closed: it does not listen to the menu any more", not c.other)
    a.do("S.icons['a'].set(ItemIsMenu=True)"); time.sleep(0.2); c.say("activate", k, 1, 1, ""); ok("one that is only a menu", c.until(lambda c: c.got("menu"))); c.say("shut", k); a.do("S.icons['a'].set(ItemIsMenu=False, _menuonly=True)"); time.sleep(0.2); c.say("activate", k, 1, 1, ""); ok("one that does not say so", c.until(lambda c: c.got("menu"))); c.say("shut", k)
    a.do("S.icons['a'].set(Menu=O('/NO_DBUSMENU'))"); time.sleep(0.2); c.say("menu", k, 3, 4, ""); time.sleep(0.2); ok("one that draws its own", told()[-1] == "own menu 3 4", told()[-2:]); a.do("S.icons['a'].set(Menu=O('/menu'))")
    n = a.do("S.icons['a'].n"); a.do("[S.icons['a'].NewIcon() for _ in range(300)] and 1"); time.sleep(0.4); ok("300 changes at once: asked a few times at most", a.do("S.icons['a'].n") - n <= 3, a.do("S.icons['a'].n") - n)

    e = App("org.x.E"); e.do("new('e', late=True, Id='chrome_status_icon_1', Title='Late')"); ok("one that is not ready when it says hello", c.until(item("Late")) and item("Late")(c)["id"].startswith("chrome_status_icon_1@python"), c.state)
    c.say("menu", "org.x.E/StatusNotifierItem", 0, 0, ""); c.until(lambda c: c.got("menu")); e.end(); ok("it ends with its menu open", c.until(lambda c: not item("Late")(c)) and c.until(lambda c: c.got("gone")))
    # our own apps: the icon from the theme, and the sign that they have in their picture
    f = App("org.x.F"); f.do("new('f', Id='floppachat', Title='Chat', IconPixmap=arr([pix(64, 64, 255, 255, 209, 102)], '(iiay)'))"); ok("our own app: the icon of the theme, its picture for the case that there is none", c.until(item("Chat")) and item("Chat")(c)["icon"]["name"] == "floppaos-chat" and item("Chat")(c)["icon"]["file"].endswith(".png") and item("Chat")(c)["sign"] is None, c.state)
    f.do("S.icons['f'].set(IconPixmap=arr([pix(64, 64, 255, 237, 66, 69)], '(iiay)'))"); ok("something unread: a dot", c.until(lambda c: item("Chat")(c)["sign"] == "#ff4757"), item("Chat")(c)); f.do("S.icons['f'].set(IconPixmap=arr([pix(64, 64, 255, 1, 1, 1)], '(iiay)'))"); ok("read: no dot", c.until(lambda c: item("Chat")(c)["sign"] is None)); f.end(); c.until(lambda c: not item("Chat")(c))
    b.end(); ok("gone", c.until(lambda c: not item("Only a tip")(c)) and len(prop("RegisteredStatusNotifierItems")) == 1)

    # apps in the background
    e = App("org.freedesktop.background.Monitor"); e.do("setattr(S, 'bg', Background(bus, '/org/freedesktop/background/monitor')) or S.bg.PropertiesChanged('org.freedesktop.background.Monitor', dic({'x': 1}), [])")
    ok("apps that run without a window", c.until(item("Player")) and c.until(item("org.x.Other")) and next(i for i in c.state["items"] if i["kind"] == "background" and i["title"] == "Player")["icon"]["name"] == "player" and len(c.state["items"]) == 6, c.places()); e.end(); ok("gone with the service", c.until(lambda c: not item("org.x.Other")(c)))

    # the service
    s = subprocess.Popen([prog, "--watcher"], stderr=subprocess.PIPE, text=True); procs.append(s); mine = owner(W); ok("the service takes over", c.until(lambda c: owner(W) != mine) and c.until(lambda c: list(prop("RegisteredStatusNotifierItems")) == [k])); time.sleep(0.2); c.read(); ok("and nothing is lost", bool(item("Zed")(c)))
    b = App("org.x.B"); b.do("new('b', how='unique', Id='b', Title='Bee')"); ok("a new one through the service", c.until(item("Bee")) and len(prop("RegisteredStatusNotifierItems")) == 2)
    s.kill(); s.wait(); s = subprocess.Popen([prog, "--watcher"], stderr=subprocess.PIPE, text=True); procs.append(s); time.sleep(0.5); ok("it ends and starts anew: still all there", len(prop("RegisteredStatusNotifierItems")) == 2 and bool(item("Bee")(c)), c.places())
    d = c; c = Core(); ok("a second taskbar, which starts later", c.until(item("Bee")) and bool(item("Zed")(c)))
    b.end(); ok("gone in both", c.until(lambda c: not item("Bee")(c)) and d.until(lambda c: not item("Bee")(c))); d.p.stdin.close(); ok("a taskbar ends", d.p.wait(3) == 0 and not (T / "run/floppaos-tray" / str(d.p.pid)).exists())

    c.p.stdin.write('nonsense\n[]\n["menu"]\n{"a":1}\n[5]\n["activate","x"]\n["applets",5]\n["set",[]]\n["pick","org.x.A/StatusNotifierItem","x"]\n'); time.sleep(0.2); ok("nonsense does no harm", c.p.poll() is None)
    w = bus.get_object(W, "/StatusNotifierWatcher", introspect=False)
    for x in ("", "/", "nobody.here", "a b'c", ":9.9", "x" * 400, "/a//b"): w.RegisterStatusNotifierItem(x, dbus_interface=W)
    time.sleep(0.3); ok("nor do strange names", [x for x in prop("RegisteredStatusNotifierItems") if "org.x" in x] == [k] and s.poll() is None)
    while c.read(0.4): pass
    def used(p): return sum(map(int, open(f"/proc/{p}/stat").read().split(")")[1].split()[11:13])), int(next(l.split()[1] for l in open(f"/proc/{p}/status") if l.startswith("voluntary")))
    wait = 20 if "--measure" in sys.argv else 3; pids = {"tray": c.p.pid, "watcher": s.pid}; u = {n: used(p) for n, p in pids.items()}; x = App("org.x.X"); x.end(); time.sleep(wait); now = {n: used(p) for n, p in pids.items()}; ok("asleep, also when other programs come and go", u == now, (u, now))
    for n, p in pids.items():
        mem = {l.split(":")[0]: l.split()[1] for l in open(f"/proc/{p}/smaps_rollup") if ":" in l and "kB" in l}; print(f"{n}: PSS {mem['Pss']} kB, RSS {mem['Rss']} kB, own {int(mem['Private_Dirty']) + int(mem['Private_Clean'])} kB, asleep for {wait} s: {now[n][0] - u[n][0]} ticks and {now[n][1] - u[n][1]} wake-ups")
    print(f"first line after {first * 1000:.0f} ms")
    c.p.stdin.close(); ok("it ends with the taskbar, silent on stderr", c.p.wait(3) == 0 and c.p.stderr.read() == "")
finally: [p.kill() for p in procs]; daemon.kill()
sys.exit(bool(bad))
