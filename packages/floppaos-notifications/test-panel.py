# SPDX-License-Identifier: GPL-3.0-or-later
"""Shows the list, the popups and the sign with a made-up core that speaks the same lines as the real one, and clicks through them:
python3 test-panel.py <folder for pictures> [folder of Breeze's icons, for nicer pictures]. Needs PyQt6 with QML."""
import copy, json, re, sys, tempfile, time
from pathlib import Path
from PyQt6.QtCore import QEvent, QObject, QPoint, QPointF, QRectF, Qt, QUrl, pyqtProperty, pyqtSignal, pyqtSlot
from PyQt6.QtGui import QColor, QImage, QLinearGradient, QPainter
from PyQt6.QtQml import QQmlComponent
from PyQt6.QtQuick import QQuickItem, QQuickView
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication

app = QApplication(sys.argv[:1]); here = Path(__file__).parent / "ui"; bad = []; out = sys.argv[1]; own = Path(tempfile.mkdtemp())
if len(sys.argv) > 2:       # Breeze's icons in the color of the words, as KDE shows them
    for f in Path(sys.argv[2]).rglob("*.svg"):
        if "@" not in str(f) and "/16/" not in str(f) and "/12/" not in str(f) and f.exists() and (f.stem.endswith("-symbolic") or f.stem in ("mail-client", "internet-web-browser", "folder", "text-x-generic", "video-mp4", "system-file-manager", "preferences-desktop-notification-bell", "dialog-warning", "drive-harddisk")): (own / f.name).write_text(re.sub(r"color: *#[0-9a-f]{6}", "color:#f2f2f2", f.read_text()))
def picture(name, w, h, a, b):
    i = QImage(w, h, QImage.Format.Format_RGB32); p = QPainter(i); g = QLinearGradient(0, 0, w, h); g.setColorAt(0, QColor(a)); g.setColorAt(1, QColor(b)); p.fillRect(QRectF(0, 0, w, h), g); p.setBrush(QColor(255, 255, 255, 70)); p.drawEllipse(QRectF(w * 0.55, h * 0.2, h * 0.5, h * 0.5)); p.end(); i.save(str(own / name)); return f"file://{own / name}"
FACE, SHOT = picture("face.png", 200, 200, "#7a3cff", "#ff7a3c"), picture("shot.png", 1600, 900, "#123a5a", "#2a9d8f")
NOW = int(time.time() * 1000); MIN = 60000
def note(k, title, body="", app="Mail", icon="mail-client", t=0, **x): return {"k": k, "title": title, "body": body, "plain": re.sub("<br/>", "\n", re.sub("<(?!br)[^>]*>", "", body)), "tags": "<" in body, "app": app, "icon": icon, "entry": app.lower(), "t": NOW - t * MIN, "urgent": 1, "closes": True, "gear": True, "stays": 5000, **x}
def job(k, title, state="runs", percent=42, **x):
    j = {"state": state, "failed": False, "percent": percent, "speed": 94371840, "elapsed": 41000, "bytes": [3865470566, 9234179686], "files": [3, 12], "dirs": [0, 0], "items": [0, 0], "rows": [["Source", "/home/floppa/Videos/Clips"], ["Destination", "/run/media/floppa/Backup/Clips/The one with a really long name so that it does not fit.mkv"]], "pause": True, "cancel": True, "open": "", "one": False, **x}
    n = note(k, title, '3 of 12 files to <a href="file:///x">Backup/Clips</a>', "Floppa Files", "system-file-manager", job=j, gear=False, hides=state != "done", closes=state == "done"); n.pop("stays") if state != "done" else None; return n
CHAT = note("n1", "Ada", "Are you coming tonight? We start at eight, bring your headset :)", "Signal", "internet-web-browser", image=FACE, origin="Pixel 9", reply={"words": "Reply", "hint": "Answer Ada", "button": "Send"}, actions=[["read", "Mark as read"]], default=True)
MAIL = note("n2", "3 new messages", "<b>Patch 11.4</b> is out<br/>Your order was sent, see <a href=\"https://example.org\">where it is</a>", actions=[["open", "Open"], ["del", "Delete"]], default=True)
SHOTS = note("n3", "Screenshot saved", "", "Floppa Shot", "camera-photo-symbolic", urls=[SHOT], stays=10000)
FAIL = note("n4", "A drive is failing", "Samsung SSD 870 has 14 bad blocks. Save your files to another drive soon, before it stops working completely.", "FloppaOS", "floppaos", urgent=2, image="drive-harddisk", over=True); FAIL.pop("stays")
LONG = note("n5", "A title that is much longer than one line of a popup can ever be, because some apps think that this is a good idea and nobody stops them", "word " * 160, "An app with a really long name that nobody would choose", "dialog-warning", actions=[["a", "A button with many words"], ["b", "And one more of them"], ["c", "No"]])
COPY, DONE = job("j1", "Copying"), {**job("j2", "Copying: finished", "done", 100, open="file:///home/x/a.mkv", one=True), "stays": 5000}
BAD = {**job("j3", "Copying: failed", "done", 40, failed=True), "body": "There is not enough room on Backup.", "plain": "There is not enough room on Backup.", "tags": False}
STATE = {"type": "state", "valid": True, "unread": 2, "waits": 0, "jobs": 0, "percent": 0, "job": "", "all": 5, "clear": True, "dnd": {"on": False, "until": 0, "apps": [], "mirrored": False, "fullscreen": False}, "place": 0, "line": True, "track": {"fullscreen": True, "mirrored": True}}
def group(*l): n = l[0]; return {"k": n["app"], "app": n["app"], "icon": n["icon"], "origin": n.get("origin", ""), "entry": n["entry"], "gear": n.get("gear", False), "closes": any(x["closes"] for x in l), "notes": list(l)}

class Core(QObject):
    """What notifications.cpp and the core are together"""
    stateChanged, popupsChanged, groupsChanged, noteChanged, show, menu = pyqtSignal(), pyqtSignal(), pyqtSignal(), pyqtSignal("QVariantMap"), pyqtSignal(), pyqtSignal()
    openChanged, used = pyqtSignal(), pyqtSignal(QObject, bool)
    def __init__(self, s, p=(), g=()): super().__init__(); self.s, self.p, self.g, self.told = copy.deepcopy(s), list(p), list(g), []
    state = pyqtProperty("QVariantMap", lambda s: s.s, notify=stateChanged); popups = pyqtProperty("QVariantList", lambda s: s.p, notify=popupsChanged); groups = pyqtProperty("QVariantList", lambda s: s.g, notify=groupsChanged)
    ready = pyqtProperty(bool, lambda s: bool(s.s.get("valid")), notify=stateChanged); open = pyqtProperty(bool, lambda s: False, notify=openChanged)
    def say(self, p=None, g=None, **k):
        if p is not None: self.p = p; self.popupsChanged.emit()
        if g is not None: self.g = g; self.groupsChanged.emit()
        if k: self.s = {**copy.deepcopy(self.s), **k}; self.stateChanged.emit()
        QTest.qWait(80)
    @pyqtSlot("QVariantList")
    def tell(self, what): self.told.append(json.loads(json.dumps(what)))
    @pyqtSlot("QVariant", "QVariantMap", str)
    def act(self, i, n, a): self.told.append(["action", n["k"], a])
    @pyqtSlot("QVariant", str)
    def openUrl(self, i, u): self.told.append(["url", u])
    @pyqtSlot("QVariant", "QVariantMap")
    def settings(self, i, n): self.told.append(["settings", n.get("entry", "")])
    # the menus
    @pyqtSlot("QVariant", str, bool)
    def file(self, i, u, b): self.told.append(["menu", u])
    @pyqtSlot("QVariant", str)
    def text(self, i, l): self.told.append(["copy", l])
    @pyqtSlot(str, result=str)
    def openWords(self, u): return "Open with Floppa Media"
LOOK = '''import QtQuick
Look { u: 19; preview: Component { Item { property string url; property string icon: "video-mp4"; readonly property bool shown: p.status === Image.Ready; Image { id: p; anchors.fill: parent; source: parent.url; fillMode: Image.PreserveAspectFit; sourceSize: Qt.size(512, 512) } } }
  picture: Component { Item { property string source
    readonly property bool there: %s.includes(source)
    Image { visible: parent.there; anchors.fill: parent; source: parent.there ? "file://%s/" + parent.source + ".svg" : parent.source.startsWith("floppaos") ? "file://%s" : ""; sourceSize: Qt.size(64, 64); mipmap: true }
    Image { visible: parent.source === "floppaos"; anchors.fill: parent; source: "file://%s"; sourceSize: Qt.size(64, 64) }
    Rectangle { visible: !parent.there && parent.source !== "floppaos"; anchors.fill: parent; radius: width * 0.2; color: Qt.hsla((parent.source.length * 37 %% 100) / 100, 0.45, 0.45, 1) } } } }''' % (json.dumps([f.stem for f in own.glob("*.svg")]), own, *[here.parents[2] / "look/assets/floppaos-start.svg"] * 2)
def items(i):
    for c in i.childItems(): yield c; yield from items(c)
class Show:
    def __init__(self, what, core, w=0, h=0, **props):
        v = self.v = QQuickView(); v.setColor(QColor("#000000" if what != "Popups" else "#1c3144")); v.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView); self.core = core
        c = QQmlComponent(v.engine()); c.setData(LOOK.encode(), QUrl.fromLocalFile(str(here / "x.qml"))); look = c.create(); assert look, c.errorString(); self.keep = c, look
        look.setParent(v); core.setParent(v); v.engine().warnings.connect(lambda l: bad.extend(e.toString() for e in l))
        v.setInitialProperties({"look": look, **({"core": core, "menus": core} if what != "Sign" else {}), **props}); v.setSource(QUrl.fromLocalFile(str(here / f"{what}.qml"))); assert not v.errors(), [e.toString() for e in v.errors()]
        self.root = v.rootObject(); self.what = what; self.size(w, h); v.show(); v.requestActivate(); QTest.qWait(350)
    def size(self, w=0, h=0): self.v.resize(w or int(self.root.implicitWidth()), h or max(20, int(self.root.implicitHeight()))); QTest.qWait(120)
    def find(self, name, nth=0):
        l = [i for i in items(self.root) if i.isVisible() and i.width() > 0 and i.metaObject().indexOfSignal("clicked()") >= 0 and i.property("text") == name]; assert len(l) > nth, (name, "is not there", [i.property("text") for i in items(self.root) if i.isVisible() and i.metaObject().indexOfSignal("clicked()") >= 0]); return l[nth]
    def there(self, name): return any(i.isVisible() and i.property("text") == name for i in items(self.root))
    def point(self, i, dx=None, dy=None): p = i.mapToScene(QPointF(i.width() / 2 if dx is None else dx, i.height() / 2 if dy is None else dy)); return QPoint(int(p.x()), int(p.y()))
    def click(self, name, nth=0, button=Qt.MouseButton.LeftButton):
        i = name if isinstance(name, QQuickItem) else self.find(name, nth); p = self.point(i)
        if p.y() >= self.v.height() - 30 and self.what == "NotificationPanel": l = next(i for i in items(self.root) if i.metaObject().indexOfProperty("cacheBuffer") >= 0); l.setProperty("contentY", l.property("contentY") + p.y() - self.v.height() + 60); QTest.qWait(80); p = self.point(i)
        assert 0 <= p.x() < self.v.width() and 0 <= p.y() < self.v.height(), (name, "is outside", p); QTest.mouseMove(self.v, p); QTest.qWait(20); QTest.mouseClick(self.v, button, Qt.KeyboardModifier.NoModifier, p); QTest.qWait(200)
    def cards(self): return sorted((i for i in items(self.root) if i.isVisible() and i.metaObject().indexOfProperty("listed") >= 0), key=lambda i: i.mapToScene(QPointF(0, 0)).y())
    def card(self, k): return next(c for c in self.cards() if js(c, "one")["k"] == k)
    def type(self, t): [QTest.keyClick(self.v, c) for c in t]; QTest.qWait(80)
    def key(self, k): QTest.keyClick(self.v, k); QTest.qWait(120)
    def away(self): QApplication.sendEvent(self.v, QEvent(QEvent.Type.Leave)); QTest.qWait(80)
    def focus(self): return next((js(c, "one")["k"] for c in self.cards() if c.hasActiveFocus()), None)
    def shot(self, n): QTest.qWait(60); self.v.grabWindow().save(f"{out}/notifications-{n}.png")
    def fits(self, what):       # no words outside of the window, and none on top of others
        w = []
        for i in items(self.root):
            if not i.isVisible() or i.width() <= 0 or i.metaObject().indexOfProperty("text") < 0 or not i.property("text") or i.metaObject().indexOfSignal("clicked()") >= 0: continue
            r = i.mapRectToScene(QRectF(0, 0, i.width(), i.height())); assert r.left() >= -1 and r.right() <= self.v.width() + 1, (what, i.property("text"), r, self.v.width()); a = i.parentItem()
            while a:
                if a.clip(): r = r.intersected(a.mapRectToScene(QRectF(0, 0, a.width(), a.height())))
                a = a.parentItem()
            w.append((r, i.property("text")))
        for a, (r, t) in enumerate(w):
            for q, u in w[a + 1:]: x = r.intersected(q); assert x.width() < 3 or x.height() < 3 or t == u, (what, t[:40], "on top of", u[:40], x)
def js(i, name): v = i.property(name); return v.toVariant() if hasattr(v, "toVariant") else v

# ---- popups
c = Core(STATE, [CHAT]); p = Show("Popups", c); assert ["shown", ["n1"]] in c.told, c.told; p.away(); p.fits("chat"); p.shot("popup-chat")
p.click("Reply"); assert ["hold", "n1", True] in c.told and js(p.root, "typing"); p.size(); p.type("See you there"); p.fits("reply"); p.shot("popup-reply"); p.key(Qt.Key.Key_Return); assert c.told[-1] == ["reply", "n1", "See you there"] or ["reply", "n1", "See you there"] in c.told, c.told
p.away(); QTest.qWait(50); assert c.told[-1] == ["hold", "n1", False], c.told[-3:]; p.size()
b = next(i for i in items(p.card("n1")) if i.property("text") == CHAT["plain"]); p.click(b); assert ["action", "n1", "default"] in c.told; p.click("Mark as read"); assert ["action", "n1", "read"] in c.told; p.click("Settings for this app"); assert c.told[-1] == ["settings", "signal"]; p.click(p.card("n1"), button=Qt.MouseButton.MiddleButton); assert c.told[-1] == ["dismiss", "n1"]; p.click("Close"); assert c.told[-1] == ["dismiss", "n1"]
p.click("Reply"); p.type("x"); p.away(); assert c.told[-1] == ["hold", "n1", True] or ["hold", "n1", False] not in c.told[-1:]; c.say([{k: v for k, v in CHAT.items() if k != "reply"}]); assert c.told[-1] == ["hold", "n1", False], ("held for ever", c.told[-3:]); c.say([]); c.say([MAIL]); p.away(); p.size(); p.fits("mail"); p.shot("popup-mail"); c.say([SHOTS]); QTest.qWait(200); p.size(); p.fits("screenshot"); p.shot("popup-screenshot"); p.click("More"); assert c.told[-1] == ["menu", SHOT]
p.v.requestActivate(); i = next(i for i in items(p.root) if i.isVisible() and i.property("url") == SHOT); p.click(i); assert ["url", SHOT] in c.told and c.told[-1] == ["expire", "n3"], c.told[-3:]
c.say([FAIL]); p.away(); p.size(); p.fits("critical"); p.shot("popup-critical"); assert js(p.root, "over")
c.say([LONG]); p.size(); p.fits("long"); p.shot("popup-long"); p.click("Show all"); p.size(); p.fits("long, all"); p.away(); p.shot("popup-long-all"); p.click("Show less")
c.say([COPY]); p.size(); p.fits("job"); p.shot("popup-job"); k = p.card("j1")
for n in range(30): c.say([{**COPY, "job": {**COPY["job"], "percent": 42 + n, "bytes": [3865470566 + n * 9e7, 9234179686], "speed": 9e7 + 3e7 * ((n * 7) % 5 - 2)}}]) if n % 3 else None
assert p.card("j1") == k; p.click("Details"); p.size(); p.fits("job details"); p.away(); p.shot("popup-job-details"); p.click("Pause"); assert c.told[-1] == ["pause", "j1", True]; p.click("Cancel"); assert c.told[-1] == ["cancel", "j1"]; p.click("Hide, it goes on"); assert c.told[-1] == ["hide", "j1", True]
c.say([job("j1", "Copying: paused", "paused")]); p.click("Less"); p.size(); p.fits("paused"); p.shot("popup-job-paused"); p.click("Go on"); assert c.told[-1] == ["pause", "j1", False]
c.say([job("j9", "Connecting", percent=0, bytes=[0, 0], files=[0, 0], speed=0, rows=[], pause=False)]); p.size(); p.fits("unknown"); p.shot("popup-job-unknown")
c.say([DONE]); p.size(); p.fits("done"); p.shot("popup-job-done"); p.click("Open with Floppa Media"); assert ["url", "file:///home/x/a.mkv"] in c.told, c.told[-4:]; c.say([BAD]); p.size(); p.fits("failed"); p.shot("popup-job-failed")
# several: the one that matters is next to the edge, those without room wait
many = [FAIL, COPY, CHAT, MAIL, SHOTS]; c.say(many); p.away(); QTest.qWait(200); p.size(); p.fits("many"); p.shot("popups"); assert [js(x, "one")["k"] for x in p.cards()] == ["n3", "n2", "n1", "j1", "n4"], [js(x, "one")["k"] for x in p.cards()]
p.root.setProperty("room", 420); QTest.qWait(80); assert c.told[-1][0] == "shown" and c.told[-1][1] == ["n4", "j1"] or len(c.told[-1][1]) < 5, c.told[-1]; p.root.setProperty("room", 2000); p.root.setProperty("upper", True); QTest.qWait(80); p.size(); assert js(p.cards()[0], "one")["k"] == "n4"; p.shot("popups-top")
c.say([FAIL, CHAT]); c.say([FAIL, COPY, CHAT]); p.size(); p.fits("one in the middle"); c.say([COPY, MAIL, CHAT]); p.size(); p.fits("one away, one new"); c.say(many); k = p.card("n2"); c.say(many[1:]); assert p.card("n2") == k, "the same thing stays the same thing"; c.say([]); assert c.told[-1] == ["shown", []]; p.root.setProperty("upper", False)
seen = []; p.root.implicitHeightChanged.connect(lambda: seen.append(p.root.implicitHeight())); [c.say(x) for x in ([MAIL], [], [CHAT, MAIL], [])]; assert seen and min(seen) > 5, ("a window without height ends the taskbar", seen)
c.say([{**CHAT, "default": False}]); p.root.setProperty("upper", False); p.size(); told = len(c.told); p.click(next(i for i in items(p.card("n1")) if i.property("text") == CHAT["plain"])); assert not [t for t in c.told[told:] if t[0] == "action"]

# ---- the list
OLD = [note(f"o{i}", f"Build {i} is ready", "All tests are fine.", "Floppa Launcher", "floppaos", t=60 * i + 7, expired=True) for i in range(1, 30)]
GROUPS = [group(COPY), group(CHAT, note("n11", "Ada", "Hello?", "Signal", "internet-web-browser", t=3, image=FACE, origin="Pixel 9", expired=True)), group(*OLD), group({**SHOTS, "t": NOW - 90 * MIN}), group({**FAIL, "t": NOW - 60 * 26 * MIN})]
c = Core(STATE, [], GROUPS); p = Show("NotificationPanel", c, open=True); assert c.told[0] == ["open"], c.told; p.fits("list"); p.shot("list"); assert [js(x, "one")["k"] for x in p.cards()][:5] == ["j1", "n1", "n11", "o1", "o2"]
p.click("Show 20 more"); QTest.qWait(100); assert sum(js(x, "one")["k"].startswith("o") for x in p.cards()) == 22; p.fits("more"); p.shot("list-more")
k = p.card("n1"); c.say(g=[group(MAIL), *GROUPS]); assert p.card("n1") == k; c.noteChanged.emit({**COPY, "title": "Copying: finished"}); QTest.qWait(50); assert js(p.card("j1"), "one")["title"] == "Copying: finished"
c.say(g=GROUPS); p.click("Close all of this app"); assert c.told[-1] == ["dismiss-group", "Signal"], c.told[-1]; p.click("Settings for this app"); assert c.told[-1] == ["settings", "signal"]; p.click("Clear all"); assert c.told[-1] == ["clear"]; p.click("Open"); assert c.told[-1] == ["action", "n1", "default"]; p.click("Notification settings"); assert c.told[-1] == ["settings", ""]
p.v.requestActivate(); p.key(Qt.Key.Key_Home); assert p.focus() == "j1"; p.key(Qt.Key.Key_Down); p.shot("list-keys"); assert p.focus() == "n1", (p.focus(), p.v.activeFocusItem()); p.key(Qt.Key.Key_Return); assert c.told[-1] == ["action", "n1", "default"]; p.key(Qt.Key.Key_Delete); assert c.told[-1] == ["dismiss", "n1"]
p.click("Do not disturb"); p.fits("silence"); p.shot("silence-ask"); assert p.there("Until I turn it off"); p.click("1 hour"); assert c.told[-1][0] == "dnd" and abs(c.told[-1][1] - time.time() * 1000 - 3600000) < 9000
c.say(dnd={"on": True, "until": NOW + 3600000, "apps": [["OBS Studio", "Sharing the screen"]], "mirrored": True, "fullscreen": False}); p.away(); p.fits("silent"); p.shot("silence"); p.click("Do not disturb"); assert c.told[-1] == ["dnd", 0]
c.say(g=[], dnd=STATE["dnd"], clear=False); p.fits("empty"); p.shot("empty"); c.say(valid=False); p.shot("waiting"); c.told.clear(); c.say(valid=True); assert ["open"] in c.told; p.root.setProperty("open", False); assert c.told[-1] == ["close"]
for n, w, h in (("small", 290, 380), ("large", 900, 900)): p = Show("NotificationPanel", Core(STATE, [], [group(LONG), group(BAD), *GROUPS]), w, h, open=True); p.fits(n); p.shot(n)

# ---- the sign, larger than in the taskbar
for n, s in (("nothing", {"unread": 0}), ("unread", {}), ("many", {"unread": 140}), ("jobs", {"jobs": 2, "percent": 64}), ("silent", {"dnd": {"on": True}}), ("down", {"valid": False})): p = Show("Sign", Core(STATE), 96, 96, s={**STATE, **s}); QTest.qWait(300); p.shot("sign-" + n)
print("\n".join(sorted(set(bad))) or "ok"); sys.exit(bool(bad))
