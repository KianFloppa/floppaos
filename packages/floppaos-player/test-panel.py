# SPDX-License-Identifier: GPL-3.0-or-later
"""Shows the media player with a made-up core that speaks the same lines as the real one, and clicks through it:
python3 test-panel.py <folder for pictures> [folder of Breeze's icons, for nicer pictures]. Needs PyQt6 with QML."""
import copy, json, re, sys, tempfile
from pathlib import Path
from PyQt6.QtCore import QObject, QPoint, QPointF, Qt, QUrl, pyqtProperty, pyqtSignal, pyqtSlot
from PyQt6.QtGui import QColor, QImage, QLinearGradient, QPainter
from PyQt6.QtQml import QQmlComponent
from PyQt6.QtQuick import QQuickView
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication

app = QApplication(sys.argv[:1]); here = Path(__file__).parent / "ui"; bad = []; out = sys.argv[1]; own = Path(tempfile.mkdtemp())
def cover(name, w, h, a, b):    # a picture of our own: two colors and a few circles
    i = QImage(w, h, QImage.Format.Format_RGB32); p = QPainter(i); p.setRenderHint(QPainter.RenderHint.Antialiasing); g = QLinearGradient(0, 0, w, h); g.setColorAt(0, QColor(a)); g.setColorAt(1, QColor(b)); p.fillRect(i.rect(), g)
    p.setPen(QColor(255, 255, 255, 120)); [p.drawEllipse(QPointF(w * 0.6, h * 0.45), h * r / 14, h * r / 14) for r in range(1, 7)]; p.end(); i.save(str(own / name)); return {"file": str(own / name), "width": w, "height": h}
SQUARE, VIDEO, SMALL = cover("a b#1.jpg", 512, 512, "#1d3557", "#e07a3f"), cover("video.jpg", 512, 288, "#2b1055", "#d53a9d"), cover("small.jpg", 80, 80, "#114b3c", "#c9e265")
CAN = dict(play=True, pause=True, stop=True, next=True, previous=True, seek=True, quit=True); CAN["raise"] = True
SONG = dict(name="Floppa Media", icon="media-player", status="playing", there=True, title="Night train", artist="The Example Band", album="Late lines", length=214000, position=83000, rate=1, slowest=1, fastest=1, volume=70, shuffle=False, loop="none", can=CAN, cover=SQUARE, coming=False)
def state(*others, picked=False, **k): n = {**SONG, **k}; return {"type": "state", "ready": True, "key": "a", "picked": picked, "now": n, "players": [dict(key="a", name=n["name"], icon=n["icon"], status=n["status"], there=n["there"]), *[dict(key=f"p{i}", name=o, icon="web-browser", status="paused", there=True) for i, o in enumerate(others)]]}

class Core(QObject):
    """What player.cpp and the core are together: lines in, lines out."""
    stateChanged, watchChanged = pyqtSignal(), pyqtSignal()
    def __init__(self, s): super().__init__(); self.s, self.told, self.late = copy.deepcopy(s), [], 0
    state = pyqtProperty("QVariantMap", lambda s: s.s, notify=stateChanged)
    def say(self, s): self.s = copy.deepcopy(s); self.late = 0; self.stateChanged.emit(); QTest.qWait(120)
    def now(self, **k): self.say({**self.s, "now": {**self.s["now"], **k}})
    @pyqtSlot(float, float, result=float)
    def position(self, length, rate): at = (self.s.get("now") or {}).get("position", 0) + self.late * rate; return min(at, length) if length else at
    @pyqtSlot("QVariantList")
    def tell(self, what): self.told.append(json.loads(json.dumps(what)))
if len(sys.argv) > 2:       # Breeze's icons in the color of the words, as KDE shows them
    for kind, color in (("light", "#f2f2f2"), ("dark", "#0b0b0b")):
        (own / kind).mkdir()
        for f in Path(sys.argv[2]).glob("*/22/*.svg"): f.exists() and (own / kind / f.name).write_text(re.sub(r"color: *#[0-9a-f]{6}", "color:" + color, f.read_text()))
PIC = '''Component { Item { property string source
    readonly property bool there: %s.includes(source)
    Image { visible: parent.there; anchors.fill: parent; source: parent.there ? "file://%s/" + parent.source + ".svg" : ""; sourceSize: Qt.size(64, 64); mipmap: true }
    Rectangle { visible: !parent.there; anchors.fill: parent; radius: width * 0.2; color: Qt.hsla((parent.source.length * 37 %% 100) / 100, 0.45, 0.45, 1) } } }'''
LOOK = "import QtQuick\nLook { u: 19; picture: %s\ndarkPicture: %s }" % tuple(PIC % (json.dumps([f.stem for f in (own / k).glob("*")]), own / k) for k in ("light", "dark"))
def items(i):
    for c in i.childItems(): yield c; yield from items(c)
class Show:
    def __init__(self, state, w=0, h=0):
        v = self.v = QQuickView(); v.setColor(QColor("#000000")); v.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView); self.core = Core(state)
        c = QQmlComponent(v.engine()); c.setData(LOOK.encode(), QUrl.fromLocalFile(str(here / "x.qml"))); look = c.create(); assert look, c.errorString(); self.keep = c, look
        look.setParent(v); self.core.setParent(v); v.engine().warnings.connect(lambda l: bad.extend(e.toString() for e in l))
        v.setInitialProperties({"player": self.core, "look": look}); v.setSource(QUrl.fromLocalFile(str(here / "PlayerPanel.qml"))); assert not v.errors(), [e.toString() for e in v.errors()]
        self.root = v.rootObject(); v.resize(w or int(self.root.implicitWidth()), h or int(self.root.implicitHeight())); v.show(); v.requestActivate(); QTest.qWait(300)
    def find(self, name): l = [i for i in items(self.root) if i.isVisible() and i.opacity() > 0 and i.metaObject().indexOfSignal("clicked()") >= 0 and i.property("text") == name]; assert l, (name, "is not there"); return l[0]
    def has(self, name): return any(i.isVisible() and i.opacity() > 0 and i.property("text") == name and i.width() > 0 for i in items(self.root) if i.metaObject().indexOfProperty("text") >= 0)
    def at(self, i, x=0.5): p = i.mapToScene(QPointF(i.width() * x, i.height() / 2)); return QPoint(int(p.x()), int(p.y()))
    def click(self, name, *told):
        i = self.find(name); p = self.at(i); assert 0 <= p.x() < self.v.width() and 0 <= p.y() < self.v.height(), (name, "is outside", p); assert i.isEnabled(), name
        QTest.mouseMove(self.v, p); QTest.mouseClick(self.v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, p); QTest.qWait(40); told and self.told(*told)
    def told(self, *what): assert self.core.told and self.core.told[-1] == list(what), (what, self.core.told[-3:])
    def key(self, k, *told, m=Qt.KeyboardModifier.NoModifier): QTest.keyClick(self.v, k, m); QTest.qWait(130); told and self.told(*told)
    def bar(self, name): return next(i for i in items(self.root) if i.isVisible() and i.metaObject().indexOfProperty("pulled") >= 0 and i.property("name").startswith(name))
    def shot(self, n): QTest.mouseMove(self.v, QPoint(2, 2)); QTest.qWait(150); self.v.grabWindow().save(f"{out}/player-{n}.png"); self.fits(n)
    def fits(self, what):       # nothing outside of the panel, and no words on top of others
        seen = []
        for i in items(self.root):
            if not i.isVisible() or i.width() <= 0 or i.metaObject().indexOfProperty("elide") < 0 or not i.property("text"): continue
            p = i.mapToScene(QPointF(0, 0)); r = (p.x(), p.y(), p.x() + i.width(), p.y() + i.height())
            chip = r[1] < 45 and len(self.core.s.get("players", [])) > 1      # that row can be moved
            assert chip or (r[0] >= -1 and r[2] <= self.v.width() + 1 and r[1] >= -1 and r[3] <= self.v.height() + 1), (what, i.property("text"), r)
            for t, o in seen: assert not (r[0] < o[2] - 1 and o[0] < r[2] - 1 and r[1] < o[3] - 1 and o[1] < r[3] - 1), (what, i.property("text"), "is on top of", t)
            seen.append((i.property("text"), r))

K = Qt.Key; p = Show(state()); c = p.core; p.shot("cover")
for name, told in (("Pause", "toggle"), ("Next", "next"), ("Previous", "previous"), ("Open Floppa Media", "raise")): p.click(name, told)
p.click("Shuffle", "shuffle", True); p.click("Repeat", "loop", "playlist"); c.now(loop="playlist", shuffle=True); p.click("Repeats everything", "loop", "track"); p.shot("repeat-all"); c.now(loop="track"); p.click("Repeats this one", "loop", "none"); c.now(loop="none", shuffle=False)
assert p.has("1:23") and p.has("-2:11"); c.late = 1000; QTest.qWait(1150); assert p.has("1:24"), "the time goes on"; c.late = 0
# pulling the line: told once, when the hand is off
b = p.bar("Position"); n = len(c.told); QTest.mousePress(p.v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, p.at(b, 0.2)); [(QTest.mouseMove(p.v, p.at(b, x / 100)), QTest.qWait(15)) for x in range(20, 51, 3)]; QTest.qWait(60); assert len(c.told) == n
p.v.grabWindow().save(f"{out}/player-pulling.png"); QTest.mouseRelease(p.v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, p.at(b, 0.5)); QTest.qWait(150); assert len(c.told) == n + 1 and c.told[-1][0] == "seek" and abs(c.told[-1][1] - 107000) < 3000, c.told[-2:]
QTest.qWait(700); b = p.bar("How loud"); QTest.mouseClick(p.v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, p.at(b, 0.4)); QTest.qWait(60); assert c.told[-1][0] == "volume" and abs(c.told[-1][1] - 40) <= 2, c.told[-1]
# the keys
p.root.forceActiveFocus(); c.now(position=83000)
for k, told in ((K.Key_Space, ["toggle"]), (K.Key_K, ["toggle"]), (K.Key_P, ["previous"]), (K.Key_N, ["next"]), (K.Key_S, ["stop"]), (K.Key_5, ["seek", 107000]), (K.Key_Home, ["seek", 0]), (K.Key_End, ["seek", 214000])): p.key(k, *told)
QTest.qWait(700); p.key(K.Key_L, "seek", 88000); QTest.qWait(700); p.key(K.Key_Left, "seek", 78000); QTest.qWait(700)
c.now(status="paused"); p.shot("paused"); p.click("Play", "toggle")
c.now(status="playing", cover=None); p.shot("no-cover"); c.now(cover=SMALL); p.shot("small-cover"); c.now(cover=VIDEO, title="A video from the browser", artist="Some channel", album="", name="Floppa Browser", icon="web-browser"); p.shot("video")
LONG = dict(title="A very long name of a song that nobody can remember, not even the people who once wrote it down (live, second evening, remastered)", artist="An artist with many friends, One friend, Another friend, The last friend of them all", album="The complete collection of everything that was ever recorded, part four")
c.now(**LONG, cover=SQUARE, name="A player with an endless name of its own that goes on"); p.shot("long")
c.now(title="<b>No</b> <img src='x'>", artist="", album=""); assert p.has("<b>No</b> <img src='x'>"); c.now(title=""); assert p.has("No title"); p.shot("no-title")
c.say(state(length=5025000, position=3725000, slowest=0.25, fastest=2, rate=1.5, title="A talk", artist="", album="", cover=VIDEO)); assert p.has("1:02:05") and p.has("-0:21:40"); p.click("1.5x"); p.shot("speed"); p.click("2x", "rate", 2); assert not p.has("0.25x")
c.say(state(length=0, position=0, title="A radio", artist="Live", album="", shuffle=None, loop=None, volume=None, can={**CAN, "seek": False, "next": False, "previous": False, "raise": False})); assert not p.has("Shuffle") and not p.find("Next").isEnabled(); p.shot("radio")
c.say(state(can={**CAN, "seek": False})); n = len(c.told); p.key(K.Key_5); QTest.mouseClick(p.v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, p.at(p.bar("Position"), 0.9)); QTest.qWait(150); assert len(c.told) == n; p.shot("no-seek")
# several
c.say(state("Floppa Browser", "Spoken words")); p.shot("three-players"); p.click("Floppa Browser", "pick", "p0"); p.click("Automatic", "pick", ""); p.root.forceActiveFocus(); p.key(K.Key_2, "pick", "a", m=Qt.KeyboardModifier.AltModifier); p.key(K.Key_Tab, "pick", "a", m=Qt.KeyboardModifier.ControlModifier)
c.say(state("Floppa Browser", "Spoken words", picked=True)); p.key(K.Key_Tab, "pick", "p0", m=Qt.KeyboardModifier.ControlModifier); p.key(K.Key_Backtab, "pick", "", m=Qt.KeyboardModifier.ControlModifier | Qt.KeyboardModifier.ShiftModifier)
c.say(state(*[f"Player number {i}" for i in range(9)])); p.fits("many")
# nothing
NONE = dict(status="stopped", there=False, title="", artist="", album="", length=0, position=0, cover=None, name="Floppa Browser", icon="web-browser")
c.say(state(**NONE)); assert p.has("Nothing is playing") and not p.has("Pause"); p.shot("nothing"); p.click("Open Floppa Browser", "raise")
c.say({"type": "state", "ready": True, "key": "", "picked": False, "now": None, "players": []}); assert p.has("Nothing is playing"); p.shot("nobody"); c.say({}); p.fits("waiting")
# the sizes KDE gives it: the tray's common window, as small as it gets, and pulled large
for name, w, h in (("tray", 455, 400), ("small", 252, 180), ("low", 420, 200), ("narrow", 252, 420), ("large", 720, 720)):
    p = Show(state(), w, h); p.shot(name)
    for n, s in (("long", state("Floppa Browser", "Spoken words", **LONG)), ("no-cover", state(cover=None)), ("video", state(cover=VIDEO, slowest=0.25, fastest=2)), ("nothing", state(**NONE)), ("two", state("Floppa Browser"))): p.core.say(s); p.shot(f"{name}-{n}")
print("\n".join(sorted(set(bad))) or "ok"); sys.exit(bool(bad))
