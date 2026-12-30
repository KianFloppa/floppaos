# SPDX-License-Identifier: GPL-3.0-or-later
"""Shows the Bluetooth panel with a made-up core that speaks the same lines as the real one, and clicks through it:
python3 test-panel.py <folder for pictures> [folder of Breeze's icons, for nicer pictures]. Needs PyQt6 with QML."""
import copy, json, re, sys, tempfile
from pathlib import Path
from PyQt6.QtCore import QObject, QPoint, QPointF, QTimer, Qt, QUrl, pyqtProperty, pyqtSignal, pyqtSlot
from PyQt6.QtGui import QColor
from PyQt6.QtQml import QQmlComponent
from PyQt6.QtQuick import QQuickView
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication

SAYS = {"headset": "Headset", "headphones": "Headphones", "audio": "Audio device", "keyboard": "Keyboard", "mouse": "Mouse", "gamepad": "Controller", "phone": "Phone", "computer": "Computer", "other": "Other device"}
def dev(name, kind, state="off", battery=None, **k):
    n = sum(map(ord, name)) % 256; a = f"2C:91:AB:43:A3:{n:02X}"
    return {"key": "/org/bluez/hci0/dev_" + a.replace(":", "_"), "name": name, "kind": kind, "says": SAYS[kind], "state": state, "battery": battery, "send": kind in ("phone", "computer"), "browse": kind == "phone", "internet": "nap" if kind == "phone" else "", "online": "off",
        "sound": state == "on" and kind in ("headset", "phone"), "player": None, "details": [["Kind", SAYS[kind]], ["Address", a], ["Paired", "Yes"], ["Trusted", "Yes"], ["Adapter", "floppa-pc (hci0)"]], **k}
def new(name, kind="other", named=True): return {"key": f"/org/bluez/hci0/dev_{sum(map(ord, name)):04d}", "name": name, "kind": kind, "says": SAYS[kind], "named": named}
SONG = {"status": "playing", "title": "A song with quite a long name that does not fit into one line", "artist": "Somebody", "album": "Their first album"}
HEADSET, PAD, PHONE = dev("WH-1000XM5", "headset", "on", 70), dev("Xbox Wireless Controller", "gamepad", "on", 8), dev("Kian's phone", "phone")
DEVS = [HEADSET, PAD, dev("A speaker of a neighbour with a really long name in it", "audio"), dev("Keychron K3", "keyboard"), PHONE, dev("MX Master 3S", "mouse"), dev("Laptop", "computer")]
FOUND = [new("Buds Pro", "headphones"), new("DualSense", "gamepad"), new("Keyboard K380", "keyboard"), new("<b>TV</b> in the living room", "audio"), new("5C-1D-00-11-22-33", named=False), new("5C-1D-00-11-22-34", named=False)]
HOME = {"type": "state", "ready": True, "there": True, "on": True, "hard": False, "airplane": False, "icon": "network-bluetooth-activated", "tip": "", "devices": DEVS, "found": [], "adding": False, "searching": False, "pair": None, "error": ""}
WAYS = [["a2dp-sink", "Music (LDAC)"], ["a2dp-sink-aac", "Music (AAC)"], ["a2dp-sink-sbc", "Music (SBC)"], ["headset-head-unit", "Calls with microphone (mSBC)"]]
def pair(f, step, **k): return {"key": f["key"], "name": f["name"], "kind": f["kind"], "says": f["says"], "step": step, "code": "", "entered": 0, "wants": "", **k}

class Core(QObject):
    """What bluetooth.cpp and the core are together: lines in, lines out."""
    stateChanged, watchChanged, sound = pyqtSignal(), pyqtSignal(), pyqtSignal("QVariantMap")
    def __init__(self, s): super().__init__(); self.s, self.w, self.told = copy.deepcopy(s), False, []
    state = pyqtProperty("QVariantMap", lambda s: s.s, notify=stateChanged)
    ready = pyqtProperty(bool, lambda s: bool(s.s.get("ready")), notify=stateChanged)
    def setw(self, v):
        if v != self.w: self.w = v; self.tell(["open" if v else "close"]); self.watchChanged.emit()
    watch = pyqtProperty(bool, lambda s: s.w, setw, notify=watchChanged)
    def say(self, **k): self.s = {**copy.deepcopy(self.s), **k}; self.stateChanged.emit(); QTest.qWait(60)
    def change(self, name, **k): self.say(devices=sorted([dict(d, **k) if d["name"] == name else d for d in self.s["devices"]], key=lambda d: d["state"] != "on"))
    @pyqtSlot("QVariantList")
    def tell(self, what):
        what = json.loads(json.dumps(what)); self.told.append(what)
        QTimer.singleShot(0, lambda: self.answer(*what))    # later, as a program of its own does
    def answer(self, do, *a):
        name = next((d["name"] for d in self.s.get("devices", []) if a and d["key"] == a[0]), "")
        if do == "power": self.say(on=a[0], devices=DEVS if a[0] else [])
        if do == "search": self.say(adding=a[0], searching=a[0], found=FOUND if a[0] else [])
        if do == "connect": self.change(name, state="connecting")
        if do == "disconnect": self.change(name, state="off")
        if do == "forget": self.say(devices=[d for d in self.s["devices"] if d["name"] != name])
        if do == "sound": self.sound.emit({"key": a[0], "ways": WAYS, "now": a[1] if len(a) > 1 else "a2dp-sink"})
        if do == "cancel" or do == "answer": self.say(pair=None)
        if do == "internet": self.change(name, online="on" if a[1] else "off")
        if do == "pair": f = next(f for f in FOUND if f["key"] == a[0]); self.say(pair=pair(f, "pairing"), searching=False)
    @pyqtSlot()
    def settings(self): self.told.append("settings")
    @pyqtSlot(str)
    def send(self, k): self.told.append(["send", k])
    @pyqtSlot(str)
    def browse(self, k): self.told.append(["browse", k])

app = QApplication(sys.argv[:1]); here = Path(__file__).parent / "ui"; bad = []; out = sys.argv[1]
own = Path(tempfile.mkdtemp())
if len(sys.argv) > 2:       # the icons in the color of the words, as KDE shows them
    for f in sorted(Path(sys.argv[2]).rglob("*-symbolic.svg"), key=lambda f: "/22/" in str(f) or "/symbolic/" in str(f)): f.exists() and (own / f.name).write_text(re.sub(r"#[0-9a-fA-F]{6}\b", "#f2f2f2", f.read_text()))
LOOK = '''import QtQuick
Look { u: 19; picture: Component { Item { property string source
    readonly property bool there: %s.includes(source)
    Image { visible: parent.there; anchors.fill: parent; source: parent.there ? "file://%s/" + parent.source + ".svg" : ""; sourceSize: Qt.size(64, 64); mipmap: true }
    Rectangle { visible: !parent.there; anchors.fill: parent; radius: width * 0.2; color: Qt.hsla((parent.source.length * 37 %% 100) / 100, 0.45, 0.45, 1) } } } }''' % (json.dumps([f.stem for f in own.iterdir()]), own)
def items(i):
    for c in i.childItems(): yield c; yield from items(c)
def js(i, name): v = i.property(name); return v.toVariant() if hasattr(v, "toVariant") else v
isrow = lambda i: i.isVisible() and i.metaObject().indexOfProperty("does") >= 0 and i.metaObject().indexOfProperty("opens") >= 0 and js(i, "one")
class Show:
    def __init__(self, state, w=0, h=0, **more):
        v = self.v = QQuickView(); v.setColor(QColor("#000000")); v.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView); self.core = Core(state)
        c = QQmlComponent(v.engine()); c.setData(LOOK.encode(), QUrl.fromLocalFile(str(here / "x.qml"))); look = c.create(); assert look, c.errorString(); self.keep = c, look
        look.setParent(v); self.core.setParent(v)
        v.engine().warnings.connect(lambda l: bad.extend(e.toString() for e in l))
        v.setInitialProperties({"bluetooth": self.core, "look": look, **more}); v.setSource(QUrl.fromLocalFile(str(here / "BluetoothPanel.qml"))); assert not v.errors(), [e.toString() for e in v.errors()]
        self.root = v.rootObject(); v.resize(w or int(self.root.implicitWidth()), h or int(self.root.implicitHeight())); v.show(); v.requestActivate(); QTest.qWait(300)
    def find(self, name):
        l = [i for i in items(self.root) if i.isVisible() and i.metaObject().indexOfSignal("clicked()") >= 0 and i.property("text") == name] or \
            [b for r in items(self.root) if isrow(r) for b in items(r) if b.isVisible() and b.metaObject().indexOfSignal("clicked()") >= 0 and f'{b.property("text")}: {js(r, "one").get("name")}' == name]
        assert l, (name, "is not there"); return l[0]
    def click(self, name):
        i = self.find(name); p = i.mapToScene(QPointF(i.width() / 2, i.height() / 2)); p = QPoint(int(p.x()), int(p.y())); assert 0 <= p.x() < self.v.width() and 0 <= p.y() < self.v.height(), (name, "is outside", p)
        QTest.mouseMove(self.v, p); QTest.mouseClick(self.v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, p); QTest.qWait(260)
    def title(self, name):      # the row itself: opens it
        p = self.row(name).mapToScene(QPointF(90, 15)); p = QPoint(int(p.x()), int(p.y())); QTest.mouseMove(self.v, p); QTest.mouseClick(self.v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, p); QTest.qWait(420)
    def row(self, name): return next(i for i in items(self.root) if isrow(i) and js(i, "one").get("name") == name)
    def names(self): return [js(i, "one").get("name") for i in items(self.root) if isrow(i)]
    def words(self): return " | ".join(str(i.property("text")) for i in items(self.root) if i.isVisible() and i.metaObject().indexOfProperty("text") >= 0 and i.property("text"))
    def type(self, text):
        for c in text: QTest.keyClick(self.v, c)
        QTest.qWait(80)
    def key(self, k): QTest.keyClick(self.v, k); QTest.qWait(200)
    def away(self): QTest.mouseMove(self.v, QPoint(self.v.width() // 2, 3)); QTest.qWait(150)
    def shot(self, n): self.fits(n); self.v.grabWindow().save(f"{out}/bluetooth-{n}.png")
    def fits(self, what):       # no words outside of the panel
        for i in items(self.root):
            if not i.isVisible() or i.width() <= 0 or i.metaObject().indexOfProperty("text") < 0 or not i.property("text"): continue
            x = i.mapToScene(QPointF(0, 0)).x(); assert x >= -1 and x + i.width() <= self.v.width() + 1, (what, i.property("text"), x, i.width(), self.v.width())

p = Show(HOME); c = p.core; at = lambda n: p.row(n).mapToScene(QPointF(0, 0)).y()
assert c.told == [["open"]], c.told
names = [d["name"] for d in DEVS]; assert p.names() == names, p.names(); p.shot("home")
p.title("WH-1000XM5"); assert c.told[-1] == ["sound", HEADSET["key"]], c.told; p.shot("headset")
p.click("Music (AAC)"); assert c.told[-1] == ["sound", HEADSET["key"], "a2dp-sink-aac"]; p.title("WH-1000XM5")
# connecting: the row stays under the mouse, and goes up when the mouse has left
p.click("Connect: Kian's phone"); assert c.told[-1] == ["connect", PHONE["key"]]; assert p.names() == names; y = at("Kian's phone"); p.shot("connecting")
c.change("Kian's phone", state="on", player=SONG, battery=55); assert at("Kian's phone") == y and p.names() == names, p.names(); assert p.find("Disconnect: Kian's phone")
p.away(); assert p.names()[:3] == ["WH-1000XM5", "Xbox Wireless Controller", "Kian's phone"], p.names(); p.shot("connected")
p.title("Kian's phone"); p.shot("phone"); p.click("Pause"); assert c.told[-1] == ["media", PHONE["key"], "pause"]
p.click("Send files"); assert c.told[-1] == ["send", PHONE["key"]]; p.click("Browse files"); assert c.told[-1] == ["browse", PHONE["key"]]
p.click("Use its internet"); assert c.told[-1] == ["internet", PHONE["key"], True]; p.away(); p.shot("internet"); p.click("Stop using its internet"); assert c.told[-1] == ["internet", PHONE["key"], False]
p.click("Forget"); assert c.told[-1][0] == "internet"; p.shot("forget"); p.click("Cancel"); p.click("Forget"); p.click("Yes, forget it"); assert c.told[-1] == ["forget", PHONE["key"]]; p.away(); assert "Kian's phone" not in p.names()
p.click("Disconnect: WH-1000XM5"); assert c.told[-1] == ["disconnect", HEADSET["key"]]; assert p.names()[0] == "WH-1000XM5"; p.away(); assert p.names()[0] == "Xbox Wireless Controller", p.names()
c.say(error="WH-1000XM5 does not answer. Is it switched on and near this PC?"); p.shot("error"); c.say(error="", devices=DEVS)
# the same list, not a new one
r = p.row("Laptop"); r.setProperty("objectName", "mine"); c.change("WH-1000XM5", battery=69); assert p.row("Laptop").objectName() == "mine"
next(i for i in items(p.root) if i.property("placeholderText") == "Search").forceActiveFocus(); p.type("mx"); assert p.names() == ["MX Master 3S"], p.names(); p.shot("search"); p.type("zz"); assert "No device with" in p.words(); p.key(Qt.Key.Key_Escape); assert p.names() == names

# new devices
p.click("Add a device"); assert c.told[-1] == ["search", True]; p.away(); assert p.names() == [f["name"] for f in FOUND if f["named"]], p.names(); p.shot("new")
p.click("Show 2 without a name"); assert len(p.names()) == 6; p.shot("nameless"); p.click("Hide those without a name")
QTest.mouseMove(p.v, p.row("DualSense").mapToScene(QPointF(60, 10)).toPoint()); QTest.qWait(80); before = p.names(); c.say(found=[new("Brand new"), *FOUND[2:]]); assert p.names() == before + ["Brand new"], p.names(); assert js(p.row("DualSense"), "one")["gone"]; p.away(); assert p.names()[0] == "Brand new"; c.say(found=FOUND)
KEYS = FOUND[2]; p.click("Pair: Keyboard K380"); assert c.told[-1] == ["pair", KEYS["key"]]; p.away(); assert "Keyboard K380" not in p.names() and not p.find("Pair: DualSense").isEnabled(); p.shot("pairing")
c.say(pair=pair(KEYS, "show", code="012345", entered=2)); p.shot("type-there"); c.say(pair=pair(FOUND[0], "confirm", code="004711")); p.shot("same-number")
p.click("Yes, the same"); assert c.told[-1] == ["answer", True, FOUND[0]["key"], "004711"]; c.say(pair=pair(FOUND[0], "confirm", code="004711")); p.click("No"); assert c.told[-1][:2] == ["answer", False]
c.say(pair=pair(FOUND[3], "type")); p.type("12a"); p.shot("type-here"); assert not p.find("OK").isEnabled(); p.key(Qt.Key.Key_Backspace); p.key(Qt.Key.Key_Return); assert c.told[-1][:2] == ["answer", "12"], c.told
c.say(pair=pair(FOUND[0], "pin")); p.type("0000"); p.shot("old-code"); p.click("OK"); assert c.told[-1][:2] == ["answer", "0000"]
c.say(pair=pair(FOUND[1], "allow", wants="control this PC as a keyboard, mouse or controller")); p.shot("allow"); p.click("Allow"); assert c.told[-1][:2] == ["answer", True]
c.say(pair=pair(FOUND[1], "connecting")); p.shot("paired"); p.click("Cancel"); assert c.told[-1] == ["cancel"]
c.say(searching=False); p.shot("stopped"); p.click("Search again"); assert c.told[-1] == ["search", True]; c.say(found=[]); p.shot("searching"); p.click("Done"); assert c.told[-1] == ["search", False]

p.away(); p.root.setProperty("open", False); assert c.told[-1] == ["close"]; p.root.setProperty("open", True); assert c.told[-1] == ["open"]
p.click("Bluetooth"); assert c.told[-1] == ["power", False]; p.away(); p.shot("off"); p.click("Turn Bluetooth on"); assert c.told[-1] == ["power", True]
c.say(on=False, airplane=True, devices=[]); p.shot("airplane"); c.say(airplane=False, hard=True); p.shot("switch-on-the-pc"); assert not p.find("Bluetooth").isEnabled()
p.click("Bluetooth settings"); assert c.told[-1] == "settings"

p = Show(HOME, pairs=True); QTest.qWait(80); assert p.core.told[:2] == [["open"], ["search", True]], p.core.told     # "Pair a device" in the menu of the sign
p = Show({**HOME, "devices": []}); p.shot("empty"); p.click("Add your first device"); assert p.core.told[-1] == ["search", True]
p = Show({**HOME, "there": False, "on": False, "devices": []}); p.shot("nothing")
p = Show({}); p.shot("waiting")
MANY = {**HOME, "devices": [dict(HEADSET), dict(PHONE, state="on", player=SONG, sound=True)] + DEVS[1:4] + [dev(f"Device {i}", "other") for i in range(20)], "error": "Keychron K3 does not know this PC any more. Forget it here and pair it again."}
for n, w, h in (("small", 320, 400), ("large", 900, 900)):
    p = Show(MANY, w, h); p.shot(n); p.core.say(error=""); p.title("Kian's phone"); p.shot(n + "-phone"); p.core.say(adding=True, searching=True, found=FOUND, pair=pair(FOUND[0], "confirm", code="004711")); p.shot(n + "-pairing")
print("\n".join(sorted(set(bad))) or "ok"); sys.exit(bool(bad))
