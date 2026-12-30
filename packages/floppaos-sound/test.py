# SPDX-License-Identifier: GPL-3.0-or-later
"""Shows the panel and the page with made-up devices and programs and clicks through them: python3 test.py <folder for pictures>. Needs PyQt6 with QML."""
import copy, sys
from pathlib import Path
from PyQt6.QtCore import QObject, QPoint, QPointF, Qt, QUrl, pyqtProperty, pyqtSignal, pyqtSlot
from PyQt6.QtQml import QQmlComponent, QQmlEngine
from PyQt6.QtQuick import QQuickView
from PyQt6.QtGui import QColor
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication

PORTS = [{"id": "a-line", "name": "Line Out", "there": True}, {"id": "a-head", "name": "Headphones", "there": True}]
SPEAK = [{"id": "front-left", "name": "Front Left"}, {"id": "front-right", "name": "Front Right"}]
def dev(i, name, looks, vol=60, chosen=False, **k): return {"id": i, "key": f"alsa_x.{i}", "name": name, "volume": vol, "muted": False, "chosen": chosen, "ports": [], "port": "", "card": i, "looks": looks, "virtual": False, "balance": 0, "can_balance": True, "speakers": SPEAK, "there": True, "own_name": None, **k}
def app(i, name, icon, vol=100, **k): return {"id": i, "name": name, "icon": icon, "what": "", "volume": vol, "muted": False, "playing": True, "device": 50, "can_change": True, **k}
KEYS = {"VolumeStep": 5, "RaiseMaximumVolume": False, "AudioFeedback": True, "VolumeOsd": True, "MicrophoneSensitivityOsd": True, "MuteOsd": True, "PushToTalkOsd": True, "MutedMicrophoneReminderOsd": True, "DefaultOutputDeviceOsd": True}
PROFILES = [{"id": "pro", "name": "Analog Stereo Duplex", "there": True, "outs": 1, "ins": 1}, {"id": "hdmi", "name": "Digital Stereo (HDMI) Output", "there": True, "outs": 1, "ins": 0}, {"id": "off", "name": "Off", "there": True, "outs": 0, "ins": 0}]
FULL = {"outs": [dev(50, "HyperX Cloud II Analog Stereo", "headphones", 64, True), dev(51, "Starship/Matisse HD Audio Controller Analog Stereo", "speaker", ports=PORTS, port="a-line"), dev(52, "Navi 48 HDMI/DP Audio Controller Digital Stereo (HDMI)", "hdmi")],
        "ins": [dev(60, "Blue Yeti Mono", "microphone", 100, True), dev(61, "HyperX Cloud II Mono", "microphone")],
        "apps": [app("70,71", "Discord", "discord", 200), app("72", "THE FINALS", "steam", 80), app("73", "Spotify", "spotify", 45, what="A song with a rather long name, live")], "recs": [app("80", "Discord", "discord")],
        "cards": [{"id": 51, "key": "alsa_card.x", "name": "Starship/Matisse HD Audio Controller", "profiles": PROFILES, "profile": "pro"}, {"id": 99, "key": "alsa_card.y", "name": "Old sound card", "profiles": PROFILES, "profile": "off"}],
        "event": {"volume": 70, "muted": False}, "keys": KEYS}

class Core(QObject):
    stateChanged, levelsChanged, watchChanged = pyqtSignal(), pyqtSignal(), pyqtSignal()
    def __init__(self, s): super().__init__(); self.s, self.l, self.w, self.told = copy.deepcopy(s), {}, False, []
    state = pyqtProperty("QVariantMap", lambda s: s.s, notify=stateChanged)
    levels = pyqtProperty("QVariantMap", lambda s: s.l, notify=levelsChanged)
    ready = pyqtProperty(bool, lambda s: bool(s.s), notify=stateChanged)
    def setw(self, v): self.w = v; self.watchChanged.emit()
    watch = pyqtProperty(bool, lambda s: s.w, setw, notify=watchChanged)
    @pyqtSlot(str)
    def tell(self, line):
        self.told.append(line); w = line.split(" ", 3)
        if w[0] in ("volume", "mute") and w[1] != "event":
            for x in self.s[{"out": "outs", "in": "ins", "app": "apps", "rec": "recs"}[w[1]]]:
                if str(x["id"]) == w[2]: x["volume" if w[0] == "volume" else "muted"] = float(w[3]) if w[0] == "volume" else w[3] == "1"
        if w[0] == "default":
            for x in self.s["outs" if w[1] == "out" else "ins"]: x["chosen"] = str(x["id"]) == w[2]
        if w[0] == "move":
            for x in self.s["apps"]: x["device"] = int(w[3]) if x["id"] == w[2] else x["device"]
        if w[0] == "set": self.s["keys"][w[1]] = {"true": True, "false": False}.get(w[2], w[2] if not w[2].isdigit() else int(w[2]))
        self.stateChanged.emit()
    @pyqtSlot(str)
    def key(self, n): self.told.append("key " + n)
    @pyqtSlot(str)
    def open(self, n): self.told.append("open " + n)

app_ = QApplication(sys.argv[:1]); here = Path(__file__).parent / "ui"; bad = []
def items(i):
    for c in i.childItems(): yield c; yield from items(c)
def show(name, file, state, w, h):
    v = QQuickView(); v.setColor(QColor("#0b0b0c")); v.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView); core = Core(state); core.setParent(v)
    c = QQmlComponent(v.engine()); c.setData(b'''import QtQuick
Look { u: 20; picture: Component { Rectangle { property string source; radius: width * 0.2; color: Qt.hsla((source.length * 37 % 100) / 100, 0.45, 0.45, 1); Text { anchors.centerIn: parent; text: parent.source.replace("audio-", "").slice(0, 2); color: "white"; font.pixelSize: parent.width * 0.45 } } } }''', QUrl.fromLocalFile(str(here / "x.qml")))
    look = c.create(); assert look, c.errorString(); look.setParent(v); v._keep = (c, look, core)
    v.setInitialProperties({"sound": core, "look": look}); v.setSource(QUrl.fromLocalFile(str(here / file))); assert not v.errors(), [e.toString() for e in v.errors()]
    v.engine().warnings.connect(lambda l: bad.extend(e.toString() for e in l)); v.resize(w, h or int(v.rootObject().implicitHeight())); v.show(); QTest.qWait(350)
    def find(text, what="clicked()"):
        l = [i for i in items(v.rootObject()) if i.isVisible() and i.metaObject().indexOfSignal(what) >= 0 and (i.property("text") == text or i.property("name") == text)]; assert l, (name, text); return l[0]
    def click(text, at=0.5, what="clicked()"):
        i = find(text, what); p = i.mapToScene(QPointF(i.width() * at, i.height() / 2)); QTest.mouseClick(v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(int(p.x()), int(p.y()))); QTest.qWait(260)
    def shot(n): v.grabWindow().save(f"{sys.argv[1]}/{n}.png")
    return v, core, click, shot, find

v, core, click, shot, find = show("panel", "SoundPanel.qml", FULL, 400, 0)
assert core.w                                   # shows how loud it is while it is open
core.l = {"o50": 0.5, "a70": 0.4, "a71": 0.0, "a72": 0.2, "i60": 0.1}; core.levelsChanged.emit(); QTest.qWait(150); shot("sound-panel")
click("Volume of Discord", 0.5, "moved(double)"); assert core.told[-1] == "volume app 70,71 100", core.told
click("Volume of Discord", 0.999, "moved(double)"); assert core.told[-1] == "volume app 70,71 200", core.told
click("Volume of HyperX Cloud II", 0.3, "moved(double)"); assert core.told[-1] in ("volume out 50 29", "volume out 50 30"), core.told
core.s["apps"][1]["volume"] = 20; core.stateChanged.emit(); QTest.qWait(900); assert find("Volume of THE FINALS", "moved(double)").property("shown") == 20
for i in items(v.rootObject()):
    if i.metaObject().indexOfProperty("opens") >= 0 and i.property("opens") and i.property("kind") in ("app", "in", "out"): i.setProperty("open", True)
QTest.qWait(300); v.resize(400, int(v.rootObject().implicitHeight())); QTest.qWait(200); shot("sound-panel-open")
click("PC, Line Out"); assert core.told[-1] == "default out 51", core.told
click("Sound settings"); assert core.told[-1] == "open kcm_floppaos_sound"
v.rootObject().setProperty("open", False); assert not core.w
v2, core2, *_ , = show("nothing", "SoundPanel.qml", {**FULL, "outs": [], "ins": [], "apps": [], "recs": []}, 400, 0); _[1]("sound-panel-nothing")
if (here / "SoundPage.qml").exists():
    for n, w, h in (("sound-page", 1500, 0), ("sound-page-narrow", 800, 0)):
        p, core, click, shot, find = show(n, "SoundPage.qml", FULL, w, h); QTest.qWait(200); shot(n)
        if n == "sound-page":
            click("10 %"); assert core.told[-1] == "set VolumeStep 10", core.told
# the microphone in the taskbar: every state, small and wide, in all sizes, with one window for all
S = [("quiet", 0, 1, False), ("talking", 62, 2, False), ("louder", 85, 3, False), ("too loud", 100, 4, False), ("muted", 0, 0, True)]
rows = "".join(f'Row {{ spacing: 24; Repeater {{ model: {[list(x[1:3]) + [int(x[3])] for x in S]}; MicSign {{ required property var modelData; look: Look {{}} mode: "{m}"; size: {z}; width: {f"{z} * 1.2" if m != "wide" else "implicitWidth"}; height: {z} * 1.6; voice: modelData[0]; word: modelData[1]; muted: modelData[2] === 1 }} }} }}' for z in (16, 22, 32, 44) for m in ("off", "small", "wide"))
v = QQuickView(); v.setColor(QColor("#000000")); c = QQmlComponent(v.engine()); c.setData(f"import QtQuick\nColumn {{ padding: 16; spacing: 10; {rows} }}".encode(), QUrl.fromLocalFile(str(here / "y.qml"))); i = c.create(); assert i, c.errorString()
v.engine().warnings.connect(lambda l: bad.extend(e.toString() for e in l)); i.setParentItem(v.contentItem()); v.resize(int(i.width()), int(i.height())); v.show(); QTest.qWait(200); v.grabWindow().save(f"{sys.argv[1]}/mic-sign.png")
signs = [x for x in items(i) if x.metaObject().indexOfProperty("wideWidth") >= 0]; assert len(signs) == 60
for x in signs: assert x.property("wide") == (x.property("mode") == "wide") and x.property("hot") == (x.property("word") == 4 and x.property("mode") != "off")
w = next(x for x in signs if x.property("wide")); w.setWidth(w.property("size") * 1.5); assert not w.property("wide")     # no room: the small one
print("\n".join(sorted(set(bad))) or "ok"); sys.exit(bool(bad))
