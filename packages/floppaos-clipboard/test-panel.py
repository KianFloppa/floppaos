# SPDX-License-Identifier: GPL-3.0-or-later
"""Shows the clipboard panel with a made-up core and clicks through it: QT_QPA_PLATFORM=offscreen python3 test-panel.py <folder for pictures>.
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

PROP, PANEL = "clipboard", "ClipboardPanel.qml"
pic = Path(tempfile.mkdtemp()) / "p"; q = QImage(1600, 900, QImage.Format.Format_RGB32); q.fill(QColor("#305070")); q.save(str(pic), "PNG")
def clip(k, text, kind="text", **m): return {"key": str(k), "kind": kind, "text": text, "more": False, "pin": False, "now": False, **m}
L = [clip(9, "sudo pacman -Syu", now=True), clip(8, "", "picture", file=str(pic), wide=1600, high=900), clip(7, "A longer text that somebody copied from a page: " + "it goes on and on, " * 14, more=True), clip(6, "GTA 6 clip.mp4, notes.txt", "files"), clip(5, "<b>not bold</b>"), clip(4, "https://www.patreon.com/c/kianfloppa", pin=True)]
HOME = {"type": "state", "ready": True, "max": 20, "keep": True, "items": L}
p = Show(HOME); c = p.core; assert "<b>not bold</b>" in p.words(); p.shot("home")
p.v.requestActivate(); p.key(Qt.Key.Key_Down); p.key(Qt.Key.Key_Return); assert c.told[-1] == ["use", "4"], c.told      # the pinned one is at the top
p.key(Qt.Key.Key_Down); p.key(Qt.Key.Key_Return); assert c.told[-1] == ["use", "9"], c.told; p.key(Qt.Key.Key_Delete); assert c.told[-1] == ["delete", "9"]; p.shot("keys")
p.click("Do not keep for ever"); assert c.told[-1] == ["pin", "4", False], c.told
p.type("not"); assert c.told[-1] == ["find", "not"]; c.said.emit({"type": "found", "words": "not", "keys": ["5", "6"]}); QTest.qWait(80); assert "<b>not bold</b>" in p.words() and "sudo pacman -Syu" not in p.words(), p.words(); p.away(); p.shot("search")
c.said.emit({"type": "found", "words": "old words", "keys": []}); QTest.qWait(50); assert "<b>not bold</b>" in p.words(); c.said.emit({"type": "found", "words": "not", "keys": []}); QTest.qWait(80); assert 'Nothing with "not" in it.' in p.words(); p.key(Qt.Key.Key_Escape); assert "sudo pacman -Syu" in p.words()
p.key(Qt.Key.Key_Down); QTest.qWait(80); p.click("Change"); assert c.told[-1][0] == "get", c.told; k = c.told[-1][1]; c.said.emit({"type": "text", "key": k, "text": "all of it"}); QTest.qWait(60); p.type("X"); p.shot("change"); p.click("Save"); assert c.told[-1][:2] == ["edit", k] and "X" in c.told[-1][2] and "all of it" in c.told[-1][2], c.told
p.click("Clear"); assert c.told[-1][0] == "edit"; p.shot("sure"); p.click("Yes, clear"); assert c.told[-1] == ["clear"]
p = Show({**HOME, "items": []}); p.shot("empty"); assert not p.find("Clear").isEnabled(); p = Show({}); assert "Waiting for the clipboard" in p.words()
p = Show({**HOME, "items": L + [clip(100 + i, f"Text number {i}") for i in range(500)]}, 330, 400); p.shot("small")
print("\n".join(sorted(set(bad))) or "ok"); sys.exit(bool(bad))
