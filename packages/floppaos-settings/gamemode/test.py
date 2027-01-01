# SPDX-License-Identifier: GPL-2.0-or-later
"""Shows GameModePage.qml for several PCs and clicks its buttons: python3 test.py <folder for pictures>. Needs PyQt6 with QML."""
import sys
import time
from pathlib import Path
from PyQt6.QtCore import QObject, QPoint, QPointF, Qt, QUrl, pyqtProperty, pyqtSignal, pyqtSlot
from PyQt6.QtGui import QColor
from PyQt6.QtQuick import QQuickView
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication

TUNE = dict(mode="power", ready=True, lact=False, watts=182, less_mv=30, step=3, levels=[[30, -200, 75], [30, 0, 90], [30, 0, 0], [40, 50, 0], [50, 100, 0]], crashed_at=0, memory=False, memory_mhz=0, fan=60, held=False, clocks=True)
CARD = dict(cap=182, most=182, normal=160, mv=-50, mhz=200, busy=98, clock=3310, watts=181, heat=62, spot=84, rpm=1900)
LAST = dict(game="THE FINALS", gpu=97, gpu_hot=64, cpu_heat=78, cpu_hot=88, minutes=20, spot_hot=86, mhz=3290, watts=180, others=[["Floppa Studio", 3.2], ["Desktop", 2.1]])
STATUS = dict(game="THE FINALS", power=True, split_lock=True, vram=True, x3d=False, first=True, calm=True, quiet=6, cpu_notices_split_locks=False, vram_bytes=17095983104, ram=[["DDR5", 6000, 6000]] * 2, last=LAST, tuning=TUNE)
PC = dict(maker="amd", name="AMD Radeon RX 9060 XT", on=True, amd=True, status=STATUS, tuning=TUNE, card=CARD, slot=dict(bar=True, lanes=16, most=16), ntsync=True, crash=None, cpu=71, fans=dict(mode="hot", hot=86, all=[[1240, 55], [890, 40]]))
UP = dict(TUNE, step=5, less_mv=50, crashed_at=4, memory=True, memory_mhz=50)
IDLE = dict(STATUS, game=None, power=False, first=False, calm=False, quiet=0, tuning=dict(TUNE, mode="off", clocks=False, watts=0))
NVIDIA = dict(PC, maker="nvidia", name="NVIDIA GeForce RTX 4060", fans=dict(mode="hot", hot=86, all=[]), amd=False, card=None, status=dict(IDLE, ram=[["DDR4", 3200, 2400]]), slot=dict(bar=False, lanes=4, most=16), crash=dict(game="Discovery", time=int(time.time()) - 60, card=True))
K = [["game", "Your game"], ["voice", "Voice chat (Discord, TeamSpeak, Mumble)"], ["stream", "Stream (Floppa Studio, OBS)"]]
NET = dict(mode="both", order=K, known=K, apps=[["firefox", "firefox"], ["spotify", "spotify"]], hold=True, online=True, wifi=False, signal=None, line=dict(down=101, up=41, when=int(time.time())), last=None,
           live=dict(game="THE FINALS", shaped=True, wifi_awake=None, card=50, held=8, up=[0.1, 0.4, 8.1, 0.2], down=[2, 3, 0, 0.3], ping=dict(now=14, usual=14, high=22, lost=0.0)))
OWN = dict(NET, mode="own", order=[["spotify", "spotify"], K[0]], wifi=True, signal=-74, line=None, live=None, last=dict(game="THE FINALS", ping=dict(now=30, usual=20, high=90, lost=2.5)))
PC["net"] = NET
PC["extra"] = dict(on=[], fresh=False, test=None)
RUN = dict(on=[], fresh=True, test=dict(state="run", step=4, of=16, why="", found=[]))
DONE = dict(on=["cores"], fresh=False, test=dict(state="done", step=16, of=16, why="", found=[dict(idea="cores", fps=2.4, low=7.1, word="better", kept=True), dict(idea="awake", fps=0.2, low=-0.4, word="same", kept=False)]))
NVT = dict(TUNE, nvidia=True, step=4, levels=[[0, 50, 75], [0, 50, 90], [0, 50, 0], [0, 100, 0], [0, 150, 0]], normal_w=115, most_w=170, watts=170, more_mhz=100, clocks=False)
# name, facts, width, what has to be there, buttons to press and what they do
CASES = [("playing", PC, 1500, ["AMD MODE", "AMD Radeon RX 9060 XT", "On for THE FINALS", "Everything is good", "-30 mV, full power", "Floppa Studio 3.2 %, Desktop 2.1 %. When the card is full, your game misses this part."], {"Overclocked": "tune level 4", "Ultra efficient": "tune level 1", "Maximum": "tune level 5", "Always full": "fans full", "BIOS": "fans bios", "Recommended": "tune level 3", "Graphics card at full power in games": "tune off"}),
         ("above", dict(PC, tuning=UP, status=dict(STATUS, tuning=UP)), 1500, ["-50 mV, +100 MHz, full power", "At a lower level", "1 problem"], {"Recommended": "tune level 3", "Faster video memory (try it)": "tune memory off"}),
         ("others", dict(PC, status=dict(STATUS, last=dict(LAST, others=[["Floppa Browser", 9.4]]))), 1500, ["1 thing could be better", "Floppa Browser 9.4 %. When the card is full, your game misses this part. Closing what you don't need gives FPS."], {}),
         ("others-none", dict(PC, status=dict(STATUS, last=dict(LAST, others=[]))), 1500, ["Almost nothing. The game has the card for itself."], {}),
         ("tall", PC, 2200, ["Overclock"], {}), ("small", PC, 800, ["Overclock"], {"On with every Steam game": "off"}), ("idle", dict(PC, status=IDLE, tuning=IDLE["tuning"]), 1500, ["Waiting for a game"], {"Graphics card at full power in games": "tune power"}),
         ("nvidia", NVIDIA, 1500, ["NVIDIA MODE", "NVIDIA GeForce RTX 4060", "Slow", "Last crash", "2 problems"], {}), ("nvidia-oc", dict(NVIDIA, tuning=NVT, status=dict(STATUS, tuning=NVT)), 1500, ["NVIDIA MODE", "+100 MHz, full power", "170 W now", "+100 MHz now"], {"Maximum": "tune level 5"}),
         ("net-slow", dict(PC, net=dict(NET, live=dict(NET["live"], awake=True, fit=[62, 100]))), 1500, ["Line at 62 %"], {}),
         ("off", dict(PC, on=False), 1500, ["Off"], {"On with every Steam game": "on"}),
         ("net", PC, 1500, ["Stream 8.1 Mbit/s, everything else 0.5 Mbit/s up", "101 Mbit/s", "14 ms", "Everything else", "NETWORK OPTIMIZED", "Game and stream"], {"Game only": "net mode game", "Test again": None, "Slow down downloads while I play": "net hold off"}),
         ("net-own", dict(PC, net=OWN, status=IDLE), 1500, ["spotify goes before your game now. If it downloads or uploads a lot, your ping can go up.", "-74 dBm", "90 ms", "firefox", "NETWORK NOT READY"],
          {"Test now": "net test", "Remove": "net order game", "Down": "net order game,spotify", "firefox": "net order spotify,game,firefox", "Off": "net mode off"}),
         ("net-small", dict(PC, net=OWN), 800, ["Who goes first"], {}), ("net-tall", PC, 2200, ["Who goes first"], {}), ("net-off", dict(PC, net=dict(NET, mode="off", live=None)), 1500, ["Nothing about your internet is changed.", "NETWORK OFF"], {}),
         ("extra", PC, 1500, ["More FPS for this PC"], {"Find more FPS": "extra test"}), ("extra-run", dict(PC, extra=RUN), 1500, ["Measuring, 25 %. Stay in the game, about 6 more minutes."], {"Stop": "extra stop"}),
         ("extra-done", dict(PC, extra=DONE), 1500, ["Found more FPS. It is on in every game from now on.", "+2.4 % FPS, slowest +7.1 %", "No gain, stays off"], {"Search again": "extra test", "Forget it": "extra off"}),
         ("dead", dict(PC, status=None), 1500, ["Not running. Restart the PC once."], {}), ("nothing", {}, 1500, [], {})]


class Service(QObject):
    changed = pyqtSignal()

    def __init__(self, f):
        super().__init__()
        self.f, self.did, self.w = f, [], {}
    facts = pyqtProperty("QVariantMap", lambda s: s.f, notify=changed)
    screens = pyqtProperty("QVariantList", lambda s: [dict(name="DP-1", now=239.9, best=240.0)], notify=changed)
    working = pyqtProperty(bool, lambda s: False, notify=changed)
    wanted = pyqtProperty("QVariantMap", lambda s: s.w, notify=changed)
    note = pyqtProperty(str, lambda s: "", notify=changed)

    @pyqtSlot(str)
    def act(self, what):
        self.did.append(what)


def all_items(i):
    for c in i.childItems():
        yield c
        yield from all_items(c)


app = QApplication(sys.argv[:1])
for name, facts, width, there, press in CASES:
    s, v = Service({}), QQuickView()   # as on a real PC: first nothing, then the facts arrive
    warned = []
    v.engine().warnings.connect(lambda l: warned.extend(w.toString() for w in l))
    v.setColor(QColor("#0b0b0c"))
    v.setInitialProperties({"service": s, "ink": QColor("#f2f2f2"), "dim": QColor("#a0a0a8"), "good": QColor("#3ddc84"), "wait": QColor("#f5c542"), "bad": QColor("#ff5c5c"), "unit": 20, "room": 1200 if name.endswith("tall") else 0, "network": name.startswith("net")})
    v.setSource(QUrl.fromLocalFile(str(Path(__file__).parent / "ui/GameModePage.qml")))
    assert not v.errors(), [e.toString() for e in v.errors()]
    root = v.rootObject()
    root.setWidth(width)
    QTest.qWait(50)
    v.resize(width, int(root.property("implicitHeight")) + 10)
    root.setHeight(root.property("implicitHeight"))
    v.show()
    s.f = facts
    s.changed.emit()
    QTest.qWait(150)   # only now the layout knows how high it is at this width
    h = max(int(root.property("implicitHeight")), root.property("room") or 0)
    assert not name.endswith("tall") or h <= 1290, h
    root.setHeight(h)
    v.resize(width, int(h) + 10)
    QTest.qWait(100)
    v.grabWindow().save(f"{sys.argv[1]}/gamemode-{name}.png")
    seen = {i.property("text"): i for i in all_items(root) if i.isVisible() and i.property("text")}
    for text in there:
        assert text in seen, (name, text, list(seen))
    for text, what in press.items():
        b = [i for i in all_items(root) if i.isVisible() and i.property("text") == text and i.metaObject().indexOfSignal("clicked()") >= 0][0]
        p = b.mapToScene(QPointF(min(b.width(), 40) / 2, b.height() / 2))
        QTest.mouseClick(v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(int(p.x()), int(p.y())))
        assert what is None and not b.property("enabled") or s.did[-1:] == [what], (name, text, s.did)
    assert not warned, (name, warned)
    v.close()
# a click shows at once, before anything is done
s, v = Service(PC), QQuickView()
v.setInitialProperties({"service": s, "ink": QColor("#f2f2f2"), "unit": 20})
v.setSource(QUrl.fromLocalFile(str(Path(__file__).parent / "ui/GameModePage.qml")))
s.w = {"step": 4}
s.changed.emit()
assert "-40 mV, +50 MHz, full power" in [i.property("text") for i in all_items(v.rootObject())]
# in one screen: nothing to scroll when it is only a little too high, at every size of the window
for name, facts, network in (("this PC", PC, False), ("NVIDIA", dict(NVIDIA, tuning=NVT, status=dict(STATUS, tuning=NVT)), False), ("after a crash", dict(PC, tuning=UP, status=dict(STATUS, tuning=UP)), False), ("network", PC, True)):
    for width, room in ((1500, 960), (1500, 905), (1500, 860), (1900, 990), (2200, 1200)):
        s, v = Service(facts), QQuickView()
        v.setInitialProperties({"service": s, "ink": QColor("#f2f2f2"), "unit": 20, "room": room, "network": network})
        v.setSource(QUrl.fromLocalFile(str(Path(__file__).parent / "ui/GameModePage.qml")))
        root = v.rootObject()
        root.setWidth(width)
        v.resize(width, room)
        v.show()
        for _ in range(12):
            root.setHeight(root.property("implicitHeight"))
            QTest.qWait(25)
        assert root.property("implicitHeight") <= room + 1, (name, width, room, root.property("implicitHeight"), root.property("u"))
        if (width, room) == (1500, 905) and name == "this PC":
            v.setColor(QColor("#0b0b0c")); v.grabWindow().save(f"{sys.argv[1]}/gamemode-fits.png")
        v.close()
print("ok")
