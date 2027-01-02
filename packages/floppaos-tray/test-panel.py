# SPDX-License-Identifier: GPL-3.0-or-later
"""Shows the parts of the tray with made-up icons and clicks on them: QT_QPA_PLATFORM=offscreen python3 test-panel.py <folder for pictures>.
Needs PyQt6 with QML. The whole tray needs Plasma: docs/parts/tray.md says how."""
import json, sys
from pathlib import Path
from PyQt6.QtCore import QObject, QPoint, QPointF, Qt, QUrl, pyqtSlot
from PyQt6.QtGui import QColor
from PyQt6.QtQml import QQmlComponent
from PyQt6.QtQuick import QQuickItem, QQuickView
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication

class Tray(QObject):
    def __init__(s): super().__init__(); s.told = []
    @pyqtSlot(str, str, QQuickItem, bool)
    def act(s, what, key, at, inlist): s.told.append([what, key, inlist])
    @pyqtSlot(str, int, int)
    def scroll(s, key, x, y): s.told.append(["scroll", key, x, y])
    @pyqtSlot(str)
    def bring(s, i): s.told.append(["bring", i])
    @pyqtSlot("QVariantMap", result=str)
    def icon(s, i): return i.get("name") or i.get("file") or ""
def app_(key, title, name="x", **k): return {"kind": "app", "key": key, "id": key, "title": title, "icon": {"name": name, "file": ""}, "over": None, "tip": ["", ""], "alarm": False, "menu": True, **k}

app = QApplication(sys.argv[:1]); here = Path(__file__).parent / "ui"; bad = []; out = sys.argv[1]
HEAD = '''import QtQuick
Rectangle { id: r; color: "black"; property var tray; property var one; property var pick: []
 Look { id: l; u: 19; picture: Component { Rectangle { property string source; radius: 4; color: Qt.hsla((source.length * 37 % 100) / 100, 0.5, 0.5, 1) } } }
'''
def items(i):
    for c in i.childItems(): yield c; yield from items(c)
def js(v): return v.toVariant() if hasattr(v, "toVariant") else v
class Show:
    def __init__(s, body, w, h, **props):
        v = s.v = QQuickView(); v.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView); s.tray = Tray(); s.tray.setParent(v); v.engine().warnings.connect(lambda l: bad.extend(e.toString() for e in l))
        c = QQmlComponent(v.engine()); c.setData((HEAD + body + "}").encode(), QUrl.fromLocalFile(str(here / "x.qml"))); o = c.createWithInitialProperties({"tray": s.tray, **props}); assert o, c.errorString(); s.keep = c
        v.setContent(QUrl(), c, o); s.root = o; v.resize(w, h); v.show(); v.requestActivate(); QTest.qWait(200)
    def click(s, x, y, b=Qt.MouseButton.LeftButton): QTest.mouseMove(s.v, QPoint(x, y)); QTest.mouseClick(s.v, b, Qt.KeyboardModifier.NoModifier, QPoint(x, y)); QTest.qWait(60)
    def shot(s, n): s.v.grabWindow().save(f"{out}/tray-part-{n}.png")
    def texts(s): return [i.property("text") for i in items(s.root) if i.isVisible() and i.metaObject().indexOfProperty("text") >= 0 and i.property("text")]

p = Show('Cell { objectName: "cell"; width: 30; height: 54; look: l; tray: r.tray; one: r.one }', 30, 54, one=app_("a", "App")); cell = p.root.findChild(QQuickItem, "cell")
p.click(15, 27); p.click(15, 27, Qt.MouseButton.MiddleButton); p.click(2, 2, Qt.MouseButton.RightButton); assert p.tray.told == [["activate", "a", False], ["second", "a", False], ["menu", "a", False]], p.tray.told
cell.forceActiveFocus(); QTest.keyClick(p.v, Qt.Key.Key_Return); QTest.keyClick(p.v, Qt.Key.Key_Menu); assert p.tray.told[3:] == [["activate", "a", False], ["menu", "a", False]]; p.shot("keys")
p.root.setProperty("one", app_("a", "App", over={"name": "dot", "file": ""}, alarm=True)); QTest.qWait(50); p.shot("alarm"); QTest.qWait(4500); assert abs(next(i for i in items(cell) if i.metaObject().indexOfProperty("alarm") >= 0).scale() - 1) < 0.01
p.root.setProperty("one", app_("a", "Live", sign="#ff4757")); QTest.qWait(50); p.shot("live"); assert any(i.isVisible() and i.property("color") == QColor("#ff4757") for i in items(cell) if i.metaObject().indexOfProperty("color") >= 0)
p.root.setProperty("one", app_("a", "Zed", "")); QTest.qWait(50); assert "Z" in p.texts(); p.shot("no-icon")     # no icon: its letter
p.root.setProperty("one", {"kind": "background", "key": "org.x", "title": "X", "icon": {"name": "x", "file": ""}, "tip": ["X", ""]}); p.click(15, 27); assert p.tray.told[-1] == ["bring", "org.x"]

MANY = [app_(f"k{i}", n) for i, n in enumerate(["Discord", "Steam", "An app with a name that is a good deal too long for one line of this small place here", "<b>Bold</b>", "OBS"])]
p = Show('Behind { anchors.fill: parent; look: l; model: r.one; delegate: Cell { required property var modelData; width: GridView.view.cellWidth; height: GridView.view.cellHeight; look: l; tray: r.tray; one: modelData; list: true; size: 32 } }', 460, 300, one=MANY)
assert "<b>Bold</b>" in p.texts(); p.click(120, 30); assert p.tray.told == [["activate", "k0", True]], p.tray.told; p.shot("behind"); p.root.setProperty("one", []); QTest.qWait(50); assert p.texts() == ["Nothing is hidden"]

E = [{"id": "org.floppaos.network", "title": "Network", "kind": "applet", "icon": {"name": "n", "file": ""}}, {"id": "discord", "title": "Discord", "kind": "app", "icon": {"name": "ddd", "file": ""}}, {"id": "steam", "title": "", "kind": "app", "icon": {"name": "", "file": ""}}]
p = Show('TrayPage { objectName: "page"; width: parent.width; look: l; tray: r.tray; entries: r.one; on: ["org.floppaos.network"]; hidden: ["discord"]; shown: ["x"] }', 520, 200, one=E); page = p.root.findChild(QObject, "page")
boxes = [i for i in items(p.root) if i.metaObject().indexOfProperty("currentIndex") >= 0 and i.metaObject().indexOfProperty("displayText") >= 0]; assert [b.property("displayText") for b in boxes] == ["When it matters", "Always behind the arrow", "When it matters"], [b.property("displayText") for b in boxes]; p.shot("page")
code = '(() => { choose(entries[0], "off"); choose(entries[1], "shown"); choose(entries[2], "off"); return [state(entries[0]), state(entries[1]), state(entries[2])] })()'
from PyQt6.QtQml import QQmlExpression, qmlContext
e = QQmlExpression(qmlContext(page), page, code); v, _ = e.evaluate(); assert not e.hasError(), e.error().toString(); assert js(v) == ["off", "shown", "off"], js(v)
g = lambda n: js(page.property(n)); assert (g("on"), g("hidden"), g("shown"), g("off")) == ([], [], ["x", "discord"], ["steam"]), (g("on"), g("hidden"), g("shown"), g("off"))
print("\n".join(sorted(set(bad))) or "ok"); sys.exit(bool(bad))
