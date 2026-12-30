# SPDX-License-Identifier: GPL-3.0-or-later
"""Shows the drives panel with a made-up core and clicks through it: QT_QPA_PLATFORM=offscreen python3 test-panel.py <folder for pictures>.
Needs PyQt6 with QML."""
import copy, json, sys, tempfile
from pathlib import Path
from PyQt6.QtCore import QObject, QPoint, QPointF, Qt, QUrl, pyqtProperty, pyqtSignal, pyqtSlot
from PyQt6.QtGui import QColor, QImage
from PyQt6.QtQml import QQmlComponent
from PyQt6.QtQuick import QQuickView
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication

class Core(QObject):
    """What the C++ part and the core are together: lines in, lines out"""
    stateChanged, watchChanged, said = pyqtSignal(), pyqtSignal(), pyqtSignal("QVariantMap")
    def __init__(s, st): super().__init__(); s.s, s.w, s.told = copy.deepcopy(st), False, []
    state = pyqtProperty("QVariantMap", lambda s: s.s, notify=stateChanged)
    def setw(s, v): s.w = v; s.told.append(["watch", v]); s.watchChanged.emit()
    watch = pyqtProperty(bool, lambda s: s.w, setw, notify=watchChanged)
    @pyqtSlot("QVariantList")
    def tell(s, what): s.told.append(json.loads(json.dumps(what)))
    def say(s, **k): s.s = {**copy.deepcopy(s.s), **k}; s.stateChanged.emit(); QTest.qWait(80)
app = QApplication(sys.argv[:1]); here = Path(__file__).parent / "ui"; bad = []; out = sys.argv[1]
LOOK = """import QtQuick
Look { u: 19; picture: Component { Rectangle { property string source; radius: 4; color: Qt.hsla((source.length * 37 % 100) / 100, 0.45, 0.5, 1) } } }"""
def items(i):
    for c in i.childItems(): yield c; yield from items(c)
class Show:
    def __init__(self, state, w=0, h=0):
        v = self.v = QQuickView(); v.setColor(QColor("black")); v.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView); self.core = Core(state)
        c = QQmlComponent(v.engine()); c.setData(LOOK.encode(), QUrl.fromLocalFile(str(here / "x.qml"))); look = c.create(); assert look, c.errorString(); self.keep = c, look; look.setParent(v); self.core.setParent(v)
        v.engine().warnings.connect(lambda l: bad.extend(e.toString() for e in l)); v.setInitialProperties({PROP: self.core, "look": look}); v.setSource(QUrl.fromLocalFile(str(here / PANEL))); assert not v.errors(), [e.toString() for e in v.errors()]
        self.root = v.rootObject(); v.resize(w or int(self.root.implicitWidth()), h or int(self.root.implicitHeight())); v.show(); v.requestActivate(); QTest.qWait(300)
    def buttons(self): return [i for i in items(self.root) if i.isVisible() and i.metaObject().indexOfSignal("clicked()") >= 0]
    def find(self, name, n=0):
        l = [i for i in self.buttons() if i.property("text") == name]; assert len(l) > n, (name, "is not there", [i.property("text") for i in self.buttons()]); return l[n]
    def at(self, i): p = i.mapToScene(QPointF(i.width() / 2, i.height() / 2)); return QPoint(int(p.x()), int(p.y()))
    def click(self, name, n=0): p = self.at(self.find(name, n)); QTest.mouseMove(self.v, p); QTest.mouseClick(self.v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, p); QTest.qWait(120)
    def words(self): return [str(i.property("text")) for i in items(self.root) if i.isVisible() and i.metaObject().indexOfProperty("text") >= 0 and i.property("text")]
    def type(self, t): [QTest.keyClick(self.v, c) for c in t]; QTest.qWait(80)
    def key(self, k): QTest.keyClick(self.v, k); QTest.qWait(80)
    def away(self): QTest.mouseMove(self.v, QPoint(2, 2)); QTest.qWait(120)
    def shot(self, n):
        for i in items(self.root):      # no words outside of the panel
            if i.isVisible() and i.width() > 0 and i.metaObject().indexOfProperty("text") >= 0 and i.property("text"): x = i.mapToScene(QPointF(0, 0)).x(); assert x >= -1 and x + i.width() <= self.v.width() + 1, (n, i.property("text"))
        self.v.grabWindow().save(f"{out}/{PROP}-{n}.png")

PROP, PANEL = "drives", "DrivesPanel.qml"
def drive(k, name, kind="usb", **m): return {"key": k, "name": name, "drive": "Kingston", "kind": kind, "path": "", "mounted": False, "locked": False, "size": "32 GB", "free": None, "used": None, "readonly": False, "busy": "", "error": "", "repair": False, "done": False, **m}
HOME = {"type": "state", "ready": True, "items": [drive("/a", "STICK", mounted=True, free="12 GB", used=0.61), drive("/b", "<b>Card</b> with a really long name that does not fit into this line at all, ever", "card"), drive("/c", "64 GB USB drive", locked=True)]}
p = Show(HOME); c = p.core; assert c.told == [["watch", True]]; assert "12 GB free of 32 GB" in p.words() and "32 GB, locked with a password" in p.words(); p.shot("home")
p.click("Open"); assert c.told[-1] == ["use", "/a"]; p.click("Remove safely", 1); assert c.told[-1] == ["eject", "/b"]
p.click("Unlock"); p.type("secret"); assert all(i.property("displayText") != "secret" for i in items(p.root) if i.metaObject().indexOfProperty("displayText") >= 0); p.shot("password"); p.key(Qt.Key.Key_Return); assert c.told[-1] == ["unlock", "/c", "secret"], c.told
def one(**k): c.say(items=[drive("/a", "STICK", **k)])
one(busy="eject"); assert "Still writing. Do not pull it out yet" in p.words() and not p.find("Remove safely").isEnabled() and not p.find("Open").isEnabled(); p.shot("writing")
one(gone=True, done=True); assert "You can take it out now" in p.words() and not [b for b in p.buttons() if b.property("text")]; p.shot("done")
one(error="STICK was pulled out too early the last time, or is damaged. A repair can help.", repair=True); p.shot("damaged"); p.click("Repair"); assert c.told[-1] == ["repair", "/a"]
one(mounted=True, free="200 MB", used=0.99, error="STICK is still in use by steam. Close it and try again."); p.shot("in-use")
c.say(items=[]); assert any(w.startswith("Nothing is plugged in") for w in p.words()); p.shot("nothing"); c.say(ready=False); assert "Waiting for the drive service" in p.words()
p = Show({**HOME, "items": HOME["items"] * 1 + [drive(f"/{i}", f"Drive {i}", "disk") for i in range(12)]}, 330, 400); p.shot("small")
print("\n".join(sorted(set(bad))) or "ok"); sys.exit(bool(bad))
