# SPDX-License-Identifier: GPL-3.0-or-later
"""Shows the power panel and the list of keyboard layouts with a made-up core, and clicks through them: python3 test-panel.py <folder for pictures> [folder of icons]. Needs PyQt6 with QML."""
import copy, json, re, sys, tempfile
from pathlib import Path
from PyQt6.QtCore import QObject, QPoint, QPointF, Qt, QUrl, pyqtProperty, pyqtSignal, pyqtSlot
from PyQt6.QtGui import QColor
from PyQt6.QtQml import QQmlComponent
from PyQt6.QtQuick import QQuickView
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication

def bat(name, kind, percent, says="", low=False, charging=False, details=()): return {"key": "/" + name, "name": name, "kind": kind, "pc": kind == "pc", "percent": percent, "says": says, "low": low, "charging": charging, "details": [list(d) for d in details]}
DESK = {"show": True, "error": "", "batteries": [bat("G PRO X Superlight", "mouse", 9, low=True), bat("Xbox <b>Controller</b>", "gamepad", None, "Good"), bat("Arctis Nova with a really long name that does not fit in here", "headset", 64, "Charging, full in 1 h 5 min", charging=True)],
    "monitors": [{"key": "display0", "name": "DELL G2723", "inside": False, "now": 40}, {"key": "display1", "name": "LG 27GP850", "inside": False, "now": 90}], "keys": None, "night": {"on": True, "paused": False, "mine": False},
    "profile": {"now": "balanced", "slow": "", "all": [["power-saver", "Save power"], ["balanced", "Balanced"], ["performance", "Fast"]], "holds": ['gamemode asks for "Fast": a game runs']},
    "awake": {"mine": False, "all": [{"who": "Floppa Browser", "why": "Playing a film", "screen": True, "active": True, "allowed": True}]}, "layouts": [{"code": "us", "short": "US", "name": "English (US)"}, {"code": "de", "short": "DE", "name": "German"}], "layout": 1}
LAPTOP = {**DESK, "batteries": [bat("Battery", "pc", 72, "2 h 30 min left", details=[("Uses", "12.3 W"), ("Health", "93 %"), ("Holds", "51 of 55 Wh"), ("Charged", "214 times")])], "monitors": [{"key": "display0", "name": "Built-in Screen", "inside": True, "now": 55}], "keys": {"now": 1, "max": 3}, "error": "Built-in Screen did not take the brightness."}

class Core(QObject):
    stateChanged = pyqtSignal()
    def __init__(s, st): super().__init__(); s.s, s.told = copy.deepcopy(st), []
    state = pyqtProperty("QVariantMap", lambda s: s.s, notify=stateChanged)
    def say(s, **k): s.s = {**copy.deepcopy(s.s), **k}; s.stateChanged.emit(); QTest.qWait(50)
    @pyqtSlot("QVariantList")
    def tell(s, w): s.told.append(json.loads(json.dumps(w)))
    @pyqtSlot(str)
    def settings(s, p): s.told.append(p)
app = QApplication(sys.argv[:1]); here = Path(__file__).parent / "ui"; out = sys.argv[1]; bad = []; own = Path(tempfile.mkdtemp())
if len(sys.argv) > 2:
    for f in sorted(Path(sys.argv[2]).rglob("*-symbolic.svg"), key=lambda f: "/22/" in str(f)): f.exists() and (own / f.name).write_text(re.sub(r"#[0-9a-fA-F]{6}\b", "#f2f2f2", f.read_text()))
LOOK = '''import QtQuick
Look { u: 19; picture: Component { Item { property string source
    readonly property bool there: %s.includes(source)
    Image { visible: parent.there; anchors.fill: parent; source: parent.there ? "file://%s/" + parent.source + ".svg" : ""; sourceSize: Qt.size(64, 64) }
    Rectangle { visible: !parent.there; anchors.fill: parent; radius: 3; color: "#555" } } } }''' % (json.dumps([f.stem for f in own.iterdir()]), own)
def items(i):
    for c in i.childItems(): yield c; yield from items(c)
class Show:
    def __init__(s, what, state):
        v = s.v = QQuickView(); v.setColor(QColor("black")); v.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView); s.core = Core(state)
        c = QQmlComponent(v.engine()); c.setData(LOOK.encode(), QUrl.fromLocalFile(str(here / "x.qml"))); look = c.create(); assert look, c.errorString(); look.setParent(v); s.core.setParent(v)
        v.engine().warnings.connect(lambda l: bad.extend(e.toString() for e in l)); v.setInitialProperties({"power": s.core, "look": look}); v.setSource(QUrl.fromLocalFile(str(here / what))); assert not v.errors(), [e.toString() for e in v.errors()]
        s.root = v.rootObject(); QTest.qWait(50); s.size(); v.show(); QTest.qWait(250)
    def size(s): s.v.resize(int(s.root.implicitWidth()), int(s.root.implicitHeight())); QTest.qWait(80)
    def find(s, t): l = [i for i in items(s.root) if i.isVisible() and i.metaObject().indexOfSignal("clicked()") >= 0 and (i.property("text") == t or t in str((i.property("one").toVariant() if hasattr(i.property("one"), "toVariant") else i.property("one") or {})))]; assert l, t; return l[0]
    def click(s, t): i = s.find(t); p = i.mapToScene(QPointF(i.width() / 2, i.height() / 2)).toPoint(); assert 0 <= p.y() < s.v.height(), (t, p); QTest.mouseClick(s.v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, p); QTest.qWait(180)
    def shot(s, n):
        for i in items(s.root):
            if i.isVisible() and i.width() > 0 and i.metaObject().indexOfProperty("text") >= 0 and i.property("text"): x = i.mapToScene(QPointF(0, 0)).x(); assert x >= -1 and x + i.width() <= s.v.width() + 1, (n, i.property("text"))
        QTest.mouseMove(s.v, QPoint(3, 3)); QTest.qWait(80); s.v.grabWindow().save(f"{out}/power-{n}.png")

p = Show("PowerPanel.qml", DESK); c = p.core; p.shot("desk")
slides = [i for i in items(p.root) if i.metaObject().indexOfSignal("moved()") >= 0 and i.isVisible()]; assert len(slides) == 2; a = slides[0]; y = a.mapToScene(QPointF(0, a.height() / 2)); at = lambda f: QPoint(int(y.x() + a.width() * f), int(y.y()))
QTest.mousePress(p.v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, at(0.4)); [QTest.mouseMove(p.v, at(0.4 + n / 50), 10) for n in range(16)]; mine = a.property("value")
c.say(monitors=[{**DESK["monitors"][0], "now": 44}, DESK["monitors"][1]]); assert a.property("value") == mine, "an old answer moves the slider under the finger"
QTest.mouseRelease(p.v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, at(0.7)); last = c.told[-1]; assert last[:2] == ["bright", "display0"] and 60 < last[2] < 78, last
c.say(monitors=[{**DESK["monitors"][0], "now": 12}, DESK["monitors"][1]]); QTest.qWait(1700); assert a.property("value") == 12, a.property("value")
p.click("Fast"); assert c.told[-1] == ["profile", "performance"]; p.click("Keep the PC awake"); assert c.told[-1] == ["awake", True]; p.click("Night Light"); assert c.told[-1] == ["night", False]
next(i for i in items(p.root) if i.metaObject().indexOfProperty('contentY') >= 0).setProperty('contentY', 90); QTest.qWait(50); p.click("Do not let it"); assert c.told[-1] == ["allow", "Floppa Browser", "Playing a film", False]; p.click("Power settings"); assert c.told[-1] == "kcm_floppaos_power"
p = Show("PowerPanel.qml", LAPTOP); p.click("12.3 W"); p.size(); p.shot("laptop")
p = Show("LayoutPanel.qml", DESK); p.shot("layouts"); p.click("English (US)"); assert p.core.told == [["layout", 0]]
p = Show("PowerPanel.qml", {}); assert not bad, bad; print("all good")
