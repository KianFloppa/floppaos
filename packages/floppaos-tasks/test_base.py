# SPDX-License-Identifier: GPL-3.0-or-later
"""What test-panel.py and test-move.py share: the taskbar without a screen, with a pretend core (test-core.py), and a mouse. Needs PyQt6 with QML, Kirigami
and Breeze's icons. The first argument is the folder for pictures."""
import json, os, signal, subprocess, sys, tempfile
from pathlib import Path
here = Path(__file__).resolve().parent; out = sys.argv[1]; tmp = Path(tempfile.mkdtemp())
os.environ.update(FLOPPAOS_TASKS=str(here / "test-core.py"), FLOPPAOS_TASKS_NO_KEYS="1", TASKS_LOG=str(tmp / "log"), TASKS_STATE=str(tmp / "state"), HOME=str(tmp), XDG_CURRENT_DESKTOP="KDE")
for k, d in (("QT_QPA_PLATFORM", "offscreen"), ("QT_QUICK_BACKEND", "software"), ("QT_QUICK_CONTROLS_STYLE", "Fusion")): os.environ.setdefault(k, d)
from PyQt6 import sip
from PyQt6.QtCore import QMimeData, QPoint, QPointF, Qt, QUrl
from PyQt6.QtGui import QColor, QDragEnterEvent, QDropEvent, QIcon, QWheelEvent
from PyQt6.QtQml import QQmlComponent, QQmlExpression, qmlContext
from PyQt6.QtQuick import QQuickView
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication

apps_dir = tmp / ".local/share/applications"; apps_dir.mkdir(parents=True)
for a in ("firefox", "files", "terminal", "game", "music", "new"): (apps_dir / f"{a}.desktop").write_text(f"[Desktop Entry]\nType=Application\nName={a}\nExec=sh -c 'echo {a} \"$@\" >> {tmp}/ran' x %U\nIcon={a}\nActions=win;\n[Desktop Action win]\nName=New\nExec=sh -c 'echo {a}-action >> {tmp}/ran'\n")
n = 0
def win(title, **k):
    global n; n += 1
    return {"id": f"{{w{n}}}", "title": title, "pid": 1000 + n, "active": False, "minimized": False, "maximized": False, "fullscreen": False, "above": False, "below": False, "attention": False, "desktops": ["d1"], "allDesktops": False, "screen": "", "canClose": True, "canMinimize": True, "canMaximize": True, "canMove": True, "canResize": True, "sound": False, **k}
def app(id, name, icon, *windows, **k): return {"id": id + ".desktop", "launcher": f"applications:{id}.desktop", "name": name, "icon": icon, "pinned": False, "urgent": False, "actions": [], "recent": [], "windows": list(windows), **k}
def state(*apps, **k): return {"apps": list(apps), "desktops": [{"id": "d1", "name": "Desktop 1"}, {"id": "d2", "name": "Desktop 2"}], "desktop": "d1", "wrong": "", **k}
def usual():
    global n; n = 0
    return state(
        app("firefox", "Firefox", "internet-web-browser", win("FloppaOS - Firefox", active=True), win("A page with quite a long title that does not fit - Firefox"), win("Third one", minimized=True), count=3, actions=[{"id": "win", "name": "New private window"}]),
        app("files", "Floppa Files", "system-file-manager", recent=[{"name": "a & b.txt", "url": "file:///tmp/a.txt"}]),
        app("terminal", "Terminal", "utilities-terminal", win("kian@floppa: ~", minimized=True), progress=0.4),
        app("game", "A game", "applications-games", win("A game", attention=True), count=120),
        app("music", "Music", "multimedia-player", win("A song", sound=True, volume=60), win("On another desktop", desktops=["d2"])))
PINS = ["applications:firefox.desktop", "applications:files.desktop", "applications:terminal.desktop", "applications:gone.desktop"]

qt = QApplication(sys.argv[:1]); QIcon.setThemeName("breeze-dark"); QIcon.setFallbackThemeName("breeze"); bad = []
def ok(what, yes, more=""):
    print("ok   " if yes else "FAIL ", what, "" if yes else more); yes or bad.append(what)
HOST = """import QtQuick
import org.floppaos.tasks
import org.kde.kirigami as Kirigami
Rectangle { id: root; color: "#000000"; Kirigami.Theme.inherit: false; Kirigami.Theme.textColor: "#f2f2f2"; Kirigami.Theme.backgroundColor: "#000000"
    property alias tasks: list; property alias bar: view; property alias look: colors; property var pins: %s; property var said: []; property var edited: []; property var guest: null; property Tile shown: null
    Look { id: colors; u: 19; picture: Component { Kirigami.Icon { roundToIconSize: false; fallback: "application-x-executable" } } film: Component { Rectangle { property string window; property bool there: true; color: "#26425a"; Text { anchors.centerIn: parent; color: "white"; text: parent.window } } } }
    Tasks { id: list; launchers: root.pins; onLaunchersEdited: l => root.edited = l }
    Bar { id: view; anchors.fill: parent; tasks: list; look: colors; previewed: root.shown
        onPreviewWanted: (t, now) => { root.said.push(["preview", t.index, now]); if (now) root.shown = t }
        onPreviewOver: root.shown = null
        onMenuWanted: (t, w) => root.said.push(["menu", t.index, w]) }
    function menu(row, window) { return Entries.entries(list, row, list.at(row), window, { kill: true, pins: true, group: true, apart: false, player: null }, { apart: on => root.said.push(["apart", on]) }) }
    function texts(row, window) { const say = l => l.map(e => e.line ? "-" : (e.head ? "# " : "") + e.text + (e.off ? " (off)" : "") + (e.on ? " (on)" : "") + (e.sub ? " > " + JSON.stringify(say(e.sub)) : "")); return JSON.stringify(say(menu(row, window))) }
    function choose(row, path) { let l = menu(row, ""), e; for (const p of path.split("/")) { e = l.find(x => x.text === p); if (!e) return "no " + p; l = e.sub } e.act(); return "" }
    function told() { const s = JSON.stringify(said); said = []; return s }
}"""
def items(i):
    for c in i.childItems(): yield c; yield from items(c)
has = lambda i, p: i.metaObject().indexOfProperty(p) >= 0
class Show:
    def open(self, v, w, h): v.resize(w, h); v.show(); QTest.qWait(100)
    def __init__(self, s, w=900, h=54, pins=PINS, **more):
        (tmp / "log").write_text(""); (tmp / "state").write_text(json.dumps(s))
        v = self.v = QQuickView(); v.setColor(QColor("#000000")); v.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView)
        v.engine().warnings.connect(lambda l: [(bad.append(e.toString()), print("QML  ", e.toString())) for e in l])
        c = self.c = QQmlComponent(v.engine()); c.setData((HOST % json.dumps(pins)).encode(), QUrl("file:///host.qml")); self.root = c.create(); assert self.root, c.errorString()
        self.bar = self.root.property("bar"); self.js("list.showIn(view)")
        for k, x in more.items(): self.js(f"{'list' if k in ('group', 'sorting', 'onlyDesktop', 'toFront') else 'view'}.{k} = {json.dumps(x)}")
        v.setContent(QUrl("file:///host.qml"), c, self.root); self.open(v, w, h); assert self.wait(lambda: self.js("list.ready")), "the core says nothing"; QTest.qWait(300)
    def js(self, what):
        e = QQmlExpression(qmlContext(self.root), self.root, what); r = e.evaluate(); assert not e.hasError(), e.error().toString()
        r = r[0] if isinstance(r, tuple) else r; return r.toVariant() if hasattr(r, "toVariant") else r
    def wait(self, f, ms=4000):
        for _ in range(ms // 20):
            if f(): return True
            QTest.qWait(20)
        return False
    def tiles(self): return sorted([i for i in items(self.bar) if has(i, "starting") and i.isVisible()], key=lambda t: t.property("index"))
    def names(self): return [t.property("name") for t in self.tiles()]
    def tile(self, name): return next(t for t in self.tiles() if t.property("name") == name)
    def at(self, i, fx=0.5, fy=0.5): p = i.mapToScene(QPointF(i.width() * fx, i.height() * fy)); return QPoint(round(p.x()), round(p.y()))
    def click(self, i, b=Qt.MouseButton.LeftButton, m=Qt.KeyboardModifier.NoModifier, **k): p = self.at(i, **k); QTest.mouseMove(self.v, p); QTest.mouseClick(self.v, b, m, p); QTest.qWait(150)
    def told(self): l = [json.loads(x) for x in (tmp / "log").read_text().splitlines()]; (tmp / "log").write_text(""); return l
    def said(self): return json.loads(self.js("root.told()"))
    def edited(self): return list(self.js("root.edited"))
    def choose(self, name, path): self.told(); r = self.js(f"root.choose({self.names().index(name)}, {json.dumps(path)})"); QTest.qWait(150); return r or self.told()
    def wheel(self, i, d): p = QPointF(self.at(i)); qt.sendEvent(self.v, QWheelEvent(p, p, QPoint(), QPoint(0, d), Qt.MouseButton.NoButton, Qt.KeyboardModifier.NoModifier, Qt.ScrollPhase.NoScrollPhase, False)); QTest.qWait(150)
    def shot(self, name): self.v.grabWindow().save(f"{out}/tasks-{name}.png")
    def fits(self, what):
        r = [(t.x(), t.y(), t.width(), t.height()) for t in self.tiles()]
        inside = all(x >= -1 and y >= -1 and x + w <= self.bar.width() + 1 and y + h <= self.bar.height() + 1 for x, y, w, h in r)
        apart = all(a[0] + a[2] <= b[0] + 0.5 or b[0] + b[2] <= a[0] + 0.5 or a[1] + a[3] <= b[1] + 0.5 or b[1] + b[3] <= a[1] + 0.5 for i, a in enumerate(r) for b in r[i + 1:])
        ok(f"{what}: nothing is cut off, nothing overlaps", r and inside and apart, r)
    def end(self): self.v.hide(); sip.delete(self.v); QTest.qWait(30)     # the last list takes the core with it

CTRL, MIDDLE, LEFT, NONE = Qt.KeyboardModifier.ControlModifier, Qt.MouseButton.MiddleButton, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier
ran = lambda: (tmp / "ran").read_text() if (tmp / "ran").exists() else ""

def end():
    if bad: print(len(bad), "wrong:", *bad, sep="\n  ")
    else: print("all good")
    sys.stdout.flush(); os.system("pkill -f test-core.py"); os._exit(bool(bad))
