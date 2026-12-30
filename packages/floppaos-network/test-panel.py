# SPDX-License-Identifier: GPL-3.0-or-later
"""Shows the network panel with a made-up core that speaks the same lines as the real one, and clicks through it:
python3 test-panel.py <folder for pictures> [folder of Breeze's icons, for nicer pictures]. Needs PyQt6 with QML."""
import copy, json, re, sys, tempfile
from pathlib import Path
from PyQt6.QtCore import QObject, QPoint, QPointF, QTimer, Qt, QUrl, pyqtProperty, pyqtSignal, pyqtSlot
from PyQt6.QtGui import QColor
from PyQt6.QtQml import QQmlComponent
from PyQt6.QtQuick import QQuickView
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication

def net(name, signal=60, known=False, secured=True, kind="wifi", key=None, **k): return {"key": key or name, "name": name, "kind": kind, "signal": signal if kind == "wifi" else None, "secured": secured, "known": known, "enterprise": False, **k}
def con(key, name, kind="wifi", state="on", device="wlan0", signal=82, **k): return {"key": key, "name": name, "kind": kind, "signal": signal if kind == "wifi" else None, "secured": kind == "wifi", "device": device, "state": state, "details": DETAILS, **k}
DETAILS = [["IPv4 address", "192.168.178.26"], ["IPv6 address", "2a02:8071:51a0:7c40:9d3f:62ff:fe1b:7a10"], ["Router", "192.168.178.1"], ["DNS server", "192.168.178.1"], ["Speed", "866 Mbit/s"], ["Frequency", "5 GHz, channel 36"], ["Security", "WPA2"], ["Hardware address", "2C:91:AB:43:A3:C1"]]
NETS = [net("Garden", 78, True), net("Aludra", 66), net("ProximaCentauri", 58), net("Rigel", 41), net("A neighbour with a really long name of his network", 30), net("Cafe", 28, secured=False), net("Campus", 22, enterprise=True), net("Sirius", 18), net("Office", kind="vpn", known=True, secured=True, key="v-1")]
HOME = {"type": "state", "ready": True, "wifi": True, "airplane": False, "hotspot": {"can": True, "on": False, "name": "", "password": None}, "online": "full", "icon": "network-wireless-connected-75", "tip": "Connected to Home", "active": [con("u-1", "Home")], "available": NETS, "busy": "", "error": "", "scanning": True}
QR = [format((r * 2654435761 ^ r << 9) % (1 << 29), "029b") for r in range(3, 32)]

class Core(QObject):
    """What network.cpp and the core are together: lines in, lines out."""
    stateChanged, watchChanged = pyqtSignal(), pyqtSignal()
    speed, share, password = pyqtSignal(str, float, float), pyqtSignal("QVariantMap"), pyqtSignal(str)
    def __init__(self, s): super().__init__(); self.s, self.w, self.told = copy.deepcopy(s), False, []
    state = pyqtProperty("QVariantMap", lambda s: s.s, notify=stateChanged)
    ready = pyqtProperty(bool, lambda s: bool(s.s.get("ready")), notify=stateChanged)
    def setw(self, v):
        if v != self.w: self.w = v; self.tell(["open" if v else "close"]); self.watchChanged.emit()
    watch = pyqtProperty(bool, lambda s: s.w, setw, notify=watchChanged)
    def say(self, **k): self.s = {**copy.deepcopy(self.s), **k}; self.stateChanged.emit(); QTest.qWait(60)
    @pyqtSlot("QVariantList")
    def tell(self, what):
        what = json.loads(json.dumps(what)); self.told.append(what)
        QTimer.singleShot(0, lambda: self.answer(*what))    # later, as a program of its own does
    def answer(self, do, *a):
        if do == "wifi": self.say(wifi=a[0], available=NETS if a[0] else [], active=[])
        if do == "airplane": self.say(airplane=a[0], wifi=not a[0], available=[], active=[])
        if do == "hotspot": self.say(hotspot={"can": True, "on": a[0], "name": "floppa-pc", "password": "quiet-otter-71"})
        if do == "share": self.share.emit({"key": a[0], "text": "WIFI:T:WPA;S:Home;P:secret;;", "qr": QR})
        if do == "forget": self.say(available=[dict(n, known=False) if n["key"] == a[0] else n for n in self.s["available"]])
        if do == "disconnect": self.say(active=[c for c in self.s["active"] if c["key"] != a[0]])
        if do == "connect":
            n = next(n for n in self.s["available"] if n["key"] == a[0])
            if len(a) > 1 and a[1] == "wrong password": self.say(busy=n["key"]); self.say(busy="", error=f"{n['name']} did not accept this password."); self.password.emit(n["key"])
            else: self.say(busy=n["key"], error="", active=[con("u-9", n["name"], n["kind"], "connecting")] + self.s["active"])
    @pyqtSlot()
    def settings(self): self.told.append("settings")
    @pyqtSlot()
    def signIn(self): self.told.append("signIn")

app = QApplication(sys.argv[:1]); here = Path(__file__).parent / "ui"; bad = []; out = sys.argv[1]
own = Path(tempfile.mkdtemp())
if len(sys.argv) > 2:       # Breeze's icons in the color of the words, as KDE shows them
    for f in Path(sys.argv[2]).glob("*/22/*-symbolic.svg"): f.exists() and (own / f.name).write_text(re.sub(r"color: *#[0-9a-f]{6}", "color:#f2f2f2", f.read_text()))
LOOK = '''import QtQuick
Look { u: 19; picture: Component { Item { property string source
    readonly property bool there: %s.includes(source)
    Image { visible: parent.there; anchors.fill: parent; source: parent.there ? "file://%s/" + parent.source + ".svg" : ""; sourceSize: Qt.size(64, 64); mipmap: true }
    Rectangle { visible: !parent.there; anchors.fill: parent; radius: width * 0.2; color: Qt.hsla((parent.source.length * 37 %% 100) / 100, 0.45, 0.45, 1) } } } }''' % (json.dumps([f.stem for f in own.iterdir()]), own)
def items(i):
    for c in i.childItems(): yield c; yield from items(c)
class Show:
    def __init__(self, state, w=0, h=0):
        v = self.v = QQuickView(); v.setColor(QColor("#000000")); v.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView); self.core = Core(state)
        c = QQmlComponent(v.engine()); c.setData(LOOK.encode(), QUrl.fromLocalFile(str(here / "x.qml"))); look = c.create(); assert look, c.errorString(); self.keep = c, look
        look.setParent(v); self.core.setParent(v)
        v.engine().warnings.connect(lambda l: bad.extend(e.toString() for e in l))
        v.setInitialProperties({"network": self.core, "look": look}); v.setSource(QUrl.fromLocalFile(str(here / "NetworkPanel.qml"))); assert not v.errors(), [e.toString() for e in v.errors()]
        self.root = v.rootObject(); v.resize(w or int(self.root.implicitWidth()), h or int(self.root.implicitHeight())); v.show(); v.requestActivate(); QTest.qWait(300)
    def find(self, name):
        from PyQt6.QtQuick import QQuickItem
        l = [i for i in items(self.root) if i.isVisible() and i.metaObject().indexOfSignal("clicked()") >= 0 and i.property("text") == name] or \
            [b for r in items(self.root) if r.isVisible() and r.metaObject().indexOfProperty("asks") >= 0 for b in items(r) if b.isVisible() and b.metaObject().indexOfSignal("clicked()") >= 0 and f'{b.property("text")}: {(js(r, "one") or {}).get("name")}' == name]
        assert l, (name, "is not there"); return l[0]
    def at(self, i, y=None): p = i.mapToScene(QPointF(i.width() / 2, i.height() / 2)); return QPoint(int(p.x()), int(p.y()))
    def click(self, name):
        p = self.at(self.find(name)); assert 0 <= p.x() < self.v.width() and 0 <= p.y() < self.v.height(), (name, "is outside", p)
        QTest.mouseMove(self.v, p); QTest.mouseClick(self.v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, p); QTest.qWait(260)
    def title(self, name):      # the row itself: opens it
        r = self.row(name); p = r.mapToScene(QPointF(90, 15)); QTest.mouseClick(self.v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(int(p.x()), int(p.y()))); QTest.qWait(330)
    def row(self, name): return next(i for i in items(self.root) if i.isVisible() and i.metaObject().indexOfProperty("asks") >= 0 and (js(i, "one") or {}).get("name") == name)
    def names(self): return [js(i, "one").get("name") for i in items(self.root) if i.isVisible() and i.metaObject().indexOfProperty("asks") >= 0 and js(i, "one")]
    def type(self, text):
        for c in text: QTest.keyClick(self.v, c)
        QTest.qWait(80)
    def key(self, k): QTest.keyClick(self.v, k); QTest.qWait(200)
    def away(self): QTest.mouseMove(self.v, QPoint(self.v.width() // 2, 3)); QTest.qWait(80)
    def shot(self, n): self.v.grabWindow().save(f"{out}/network-{n}.png")
    def fits(self, what):       # no words outside of the panel or on top of each other's buttons
        for i in items(self.root):
            if not i.isVisible() or i.width() <= 0 or i.metaObject().indexOfProperty("text") < 0 or not i.property("text"): continue
            x = i.mapToScene(QPointF(0, 0)).x(); assert x >= -1 and x + i.width() <= self.v.width() + 1, (what, i.property("text"), x, i.width(), self.v.width())
def js(i, name): v = i.property(name); return v.toVariant() if hasattr(v, "toVariant") else v

p = Show(HOME); c = p.core
assert c.told == [["open"]], c.told
names = p.names(); assert names == ["Home"] + [n["name"] for n in NETS], names
for i in range(70):
    x = max(0, 40 - abs(i - 45)) / 40; c.speed.emit("wlan0", 9e6 * x * x + 2200, 1.4e6 * x + 7300)
QTest.qWait(100); p.fits("home"); p.shot("home")
p.title("Home"); QTest.qWait(100); p.shot("speed")
p.click("Details"); p.fits("details"); p.shot("details")
p.click("Share"); assert c.told[-1] == ["share", "u-1"], c.told; p.shot("share")
p.title("Home")
# a new network with a lock: its password right away, then the core
p.click("Connect: Aludra"); assert c.told[-1] == ["share", "u-1"], c.told
p.type("wrong password"); p.shot("password"); assert p.v.activeFocusItem().property("displayText") != "wrong password"
p.click("Show the password"); assert next(i for i in items(p.root) if i.objectName() == "password" and i.isVisible()).property("displayText") == "wrong password"; p.click("Hide the password")
# while the mouse is over the list nothing moves, whatever comes and goes
before = p.names(); c.say(available=[net("Brand new", 99), *[n for n in NETS[::-1] if n["name"] != "Rigel"]]); assert p.names() == before + ["Brand new"], p.names(); assert js(p.row("Rigel"), "one")["gone"]
c.say(available=NETS)
f = next(i for i in items(p.root) if i.objectName() == "password" and i.isVisible()); f.forceActiveFocus(); assert f.property("text") == "wrong password"; p.key(Qt.Key.Key_Return)
assert c.told[-1] == ["connect", "Aludra", "wrong password"], c.told
QTest.qWait(200); p.fits("wrong"); p.shot("wrong"); f = next(i for i in items(p.root) if i.objectName() == "password" and i.isVisible()); assert f.property("text") == ""
p.type("right password"); p.key(Qt.Key.Key_Return); assert c.told[-1] == ["connect", "Aludra", "right password"], c.told
p.away(); QTest.qWait(150); assert p.names()[:2] == ["Aludra", "Home"] and p.names().count("Aludra") == 1, p.names(); p.shot("connecting")
p.click("Cancel: Aludra"); assert c.told[-1] == ["disconnect", "u-9"]; c.say(busy="")
p.away(); QTest.qWait(100); assert p.names() == names, p.names()
p.click("Connect: Garden"); assert c.told[-1] == ["connect", "Garden"]; p.click("Cancel: Garden"); c.say(busy="")
c.password.emit("Garden"); QTest.qWait(200); p.fits("known"); p.shot("password-changed"); p.key(Qt.Key.Key_Escape); assert not [i for i in items(p.root) if i.objectName() == "password" and i.isVisible()]
p.click("Connect: Cafe"); assert c.told[-1] == ["connect", "Cafe"]; p.click("Cancel: Cafe"); c.say(busy="")
p.click("Connect: Campus"); assert c.told[-1] == ["connect", "Campus"]; p.click("Cancel: Campus"); c.say(busy="")
p.title("Garden"); p.shot("forget"); p.click("Forget"); assert c.told[-1] == ["forget", "Garden"]
p.away(); p.root.setProperty("open", False); assert c.told[-1] == ["close"]; p.root.setProperty("open", True); assert c.told[-1] == ["open"]; QTest.qWait(100)
p.type("ri"); assert p.names() == ["Home", "Rigel", "Sirius"] or set(p.names()) == {"Home", "ProximaCentauri", "Rigel", "Sirius"}, p.names(); p.shot("search")
p.type("xyz"); assert p.names() == ["Home"]; p.shot("search-nothing"); p.key(Qt.Key.Key_Escape); assert len(p.names()) == len(names)
# the same list, not a new one: what is there stays the same thing
r = p.row("Rigel"); r.setProperty("objectName", "mine"); c.say(available=[dict(n, signal=n["signal"] and n["signal"] - 5) for n in NETS]); assert p.row("Rigel").objectName() == "mine" and js(p.row("Rigel"), "one")["signal"] == 36
c.say(online="limited"); p.shot("no-internet"); c.say(online="portal"); p.shot("portal"); p.click("Open the page"); assert c.told[-1] == "signIn"; c.say(online="full")
p.click("Hotspot"); assert c.told[-1] == ["hotspot", True]; QTest.qWait(150); p.fits("hotspot"); p.shot("hotspot"); p.click("Hotspot"); assert c.told[-1] == ["hotspot", False]
p.click("Wi-Fi"); assert c.told[-1] == ["wifi", False]; QTest.qWait(150); p.shot("off"); p.click("Wi-Fi"); assert c.told[-1] == ["wifi", True]
p.click("Airplane mode"); assert c.told[-1] == ["airplane", True]; QTest.qWait(150); p.shot("airplane"); p.click("Airplane mode"); assert c.told[-1] == ["airplane", False]
p.click("Disconnect: Home") if "Home" in p.names() else None
p.click("Network settings"); assert c.told[-1] == "settings"
p.click("Disconnect: Home") if "Home" in p.names() else None

CABLE = {**HOME, "wifi": None, "hotspot": {"can": False, "on": False, "name": "", "password": None}, "active": [con("c", "Wired connection 1", "cable", device="enp5s0")], "available": [net("Office", kind="vpn", known=True, key="v-1")], "scanning": False}
p = Show(CABLE); p.fits("cable"); p.shot("cable"); p.click("Connect: Office"); assert p.core.told[-1] == ["connect", "v-1"]
p = Show({**HOME, "wifi": None, "active": [], "available": [], "scanning": False}); p.shot("nothing")
p = Show({}); p.shot("waiting")
MANY = {**HOME, "available": NETS + [net(f"Network {i}", 50 - i) for i in range(40)], "active": HOME["active"] + [con("w", "Office", "vpn", device="wg0")], "error": "Aludra did not answer. It may be too far away."}
for n, w, h in (("small", 320, 380), ("large", 900, 900)):
    p = Show(MANY, w, h); p.fits(n); p.title("Home"); p.click("Details"); p.fits(n); p.shot(n)
    p.title("Home"); p.core.say(error=""); p.click("Connect: Aludra"); p.fits(n); p.shot(n + "-password")
print("\n".join(sorted(set(bad))) or "ok"); sys.exit(bool(bad))
