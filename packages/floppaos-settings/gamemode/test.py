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

TUNE = dict(mode="power", ready=True, lact=False, watts=182, less_mv=50, next_mv=50, next_mhz=200, step=5, full_step=5, most_step=12, crashed_at=0, memory=False, memory_mhz=0, fan=60, held=False, clocks=True)
CARD = dict(cap=182, most=182, normal=160, mv=-50, mhz=200, busy=98, clock=3310, watts=181, heat=62, spot=84, rpm=1900)
LAST = dict(game="THE FINALS", gpu=97, gpu_hot=64, cpu_heat=78, cpu_hot=88, minutes=20, spot_hot=86, mhz=3290, watts=180)
STATUS = dict(game="THE FINALS", power=True, split_lock=True, vram=True, x3d=False, first=True, cpu_notices_split_locks=False, vram_bytes=17095983104, ram=[["DDR5", 6000, 6000]] * 2, last=LAST, tuning=TUNE)
PC = dict(maker="amd", name="AMD Radeon RX 9060 XT", on=True, amd=True, status=STATUS, tuning=TUNE, card=CARD, slot=dict(bar=True, lanes=16, most=16), ntsync=True, crash=None, cpu=71, fans=dict(mode="hot", hot=86, all=[[1240, 55], [890, 40]]))
UP = dict(TUNE, step=7, next_mv=70, next_mhz=280, crashed_at=6, memory=True, memory_mhz=50)
IDLE = dict(STATUS, game=None, power=False, first=False, tuning=dict(TUNE, mode="off", clocks=False, watts=0))
NVIDIA = dict(PC, maker="nvidia", name="NVIDIA GeForce RTX 4060", fans=dict(mode="hot", hot=86, all=[]), amd=False, card=None, status=dict(IDLE, ram=[["DDR4", 3200, 2400]]), slot=dict(bar=False, lanes=4, most=16), crash=dict(game="Discovery", time=int(time.time()) - 60, card=True))
# name, facts, width, what has to be there, buttons to press and what they do
CASES = [("playing", PC, 1500, ["AMD MODE", "AMD Radeon RX 9060 XT", "On for THE FINALS", "Everything is good", "Recommended: -50 mV, +200 MHz"], {"One step more": "tune level 6", "One step less": "tune level 4", "Always full": "fans full", "BIOS": "fans bios", "Recommended": "tune level 5", "Graphics card at full power in games": "tune off"}),
         ("above", dict(PC, tuning=UP, status=dict(STATUS, tuning=UP)), 1500, ["Level 7 of 12", "Faster, less safe: -70 mV, +280 MHz", "At a lower level", "1 problem"], {"Recommended": "tune level 5", "Faster video memory (try it)": "tune memory off"}),
         ("tall", PC, 2200, ["Overclock"], {}), ("small", PC, 800, ["Overclock"], {"On with every Steam game": "off"}), ("idle", dict(PC, status=IDLE, tuning=IDLE["tuning"]), 1500, ["Waiting for a game"], {"Graphics card at full power in games": "tune power"}),
         ("nvidia", NVIDIA, 1500, ["NVIDIA MODE", "NVIDIA GeForce RTX 4060", "Slow", "Last crash", "2 problems"], {}), ("off", dict(PC, on=False), 1500, ["Off"], {"On with every Steam game": "on"}),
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
    v.setInitialProperties({"service": s, "ink": QColor("#f2f2f2"), "dim": QColor("#a0a0a8"), "good": QColor("#3ddc84"), "wait": QColor("#f5c542"), "bad": QColor("#ff5c5c"), "unit": 20, "room": 1200 if name == "tall" else 0})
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
    assert name != "tall" or h <= 1290, h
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
        assert s.did[-1:] == [what], (name, text, s.did)
    assert not warned, (name, warned)
    v.close()
# a click shows at once, before anything is done
s, v = Service(PC), QQuickView()
v.setInitialProperties({"service": s, "ink": QColor("#f2f2f2"), "unit": 20})
v.setSource(QUrl.fromLocalFile(str(Path(__file__).parent / "ui/GameModePage.qml")))
s.w = {"step": 9}
s.changed.emit()
assert "Level 9 of 12" in [i.property("text") for i in all_items(v.rootObject())]
print("ok")
