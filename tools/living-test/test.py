# SPDX-License-Identifier: GPL-3.0-or-later
"""Shows the living desktop during a game in all its looks: python3 test.py <folder for pictures>. Needs PyQt6 with QML."""
import json
import sys
import time
from pathlib import Path
from PyQt6.QtCore import QPointF, QUrl
from PyQt6.QtGui import QGuiApplication
from PyQt6.QtQml import QQmlComponent, QQmlEngine
from PyQt6.QtQuick import QQuickView
from PyQt6.QtTest import QTest

UI = Path(__file__).resolve().parents[2] / "look/living-desktop/org.floppaos.living/contents/ui"
app = QGuiApplication(sys.argv[:1])
engine = QQmlEngine()
c = QQmlComponent(engine)
c.setData(f'''import QtQml
import "{QUrl.fromLocalFile(str(UI / "Esports.js")).toString()}" as E
QtObject {{ function read(t) {{ return JSON.stringify(E.read(t)) }} function played(s, n) {{ return E.played(s, n) }} }}'''.encode(), QUrl())
js = c.create()
assert js, c.errorString()
MODE = dict(game="THE FINALS", since=int(time.time()) - 5050, power=True, tuning=dict(mode="power", step=5, clocks=True, watts=182, lact=False))
NET = dict(game="THE FINALS", mode="both", shaped=True, live=8.1, waiting=True, ping=dict(now=14, usual=14, high=22, lost=0.0, state="stable"))


def read(*d):
    return json.loads(js.read("\n".join(json.dumps(x) for x in d) + "\n"))


def words(r):
    return [s["text"] for s in r["signs"]]


full = read(MODE, NET)
assert words(full) == ["NETWORK OPTIMIZED: GAME AND STREAM", "CONNECTION STABLE", "LIVE 8.1 MBIT/S", "DOWNLOADS WAIT"] and full["overclock"] == "MAXIMUM OVERCLOCK", full
assert words(read(MODE)) == [] and js.read("") == "null" and js.read("{broken") == "null"
assert words(read(MODE, dict(NET, shaped=False, live=None, waiting=False, ping=None))) == []          # nothing known: nothing said
bad = read(dict(MODE, tuning=dict(mode="off")), dict(NET, ping=dict(NET["ping"], state="loss", now=88, lost=3.2)))
assert words(bad)[1] == "PACKET LOSS" and bad["overclock"] == ""
idle = read(dict(MODE, game=None, last=dict(game="THE FINALS")), dict(game=None, mode="game", shaped=False, measured=True))
assert words(idle) == ["NETWORK READY: GAME ONLY"] and idle["game"] == "", idle
assert words(read(dict(MODE, game=None), dict(game=None, mode="both", shaped=False, measured=False))) == ["NETWORK: LINE TEST NEEDED"]
assert words(read(dict(MODE, game=None), dict(game=None, mode="off", shaped=False, measured=True))) == []
now = time.time() * 1000
assert [js.played(int(now / 1000) - s, now) for s in (20, 300, 5050)] == ["", "5 min", "1:24 h"] and js.played(0, now) == ""

N = [dict(label=l, text=t, part=p) for l, t, p in (("CPU", "37 %", .37), ("GPU", "88 %", .88), ("RAM", "12.7 GB", .4), ("VRAM", "5.6 GB", .35), ("CPU temp", "84 °C", .8), ("GPU temp", "55 °C", .4), ("Ping", "14 ms", .14), ("Packet loss", "0.0 %", 0), ("Down", "139 KB/s", .01), ("Up", "1.1 MB/s", .2))]
N[8]["arrow"], N[9]["arrow"] = "down", "up"
W = {"CPU": [["THE FINALS", "31 %"], ["Floppa Studio", "4 %"], ["A program with a very long name", "2 %"]], "GPU": [["THE FINALS", "88 %"], ["Desktop", "2 %"], ["", ""]], "Down": [["Steam", "3.1 MB/s"], ["", ""], ["", ""]]}
MORE = [dict(label=l, text=t, part=p) for l, t, p in (("Disk", "12.0 MB/s", .1), ("CPU clock", "5.21 GHz", .8), ("GPU clock", "3.29 GHz", .9), ("GPU power", "182 W", .5))]
EVERY = [dict(n, who=W.get(n["label"], W["CPU"])) if n["label"] in ("CPU", "GPU", "RAM", "VRAM", "Down", "Up", "Disk") else n for n in N + MORE]
ONE = [dict(n, who=W[n["label"]][:1]) if n["label"] in W else n for n in N]
from PyQt6.QtGui import QColor, QImage, QLinearGradient, QPainter
def cover(name, w, h):
    i = QImage(w, h, QImage.Format.Format_RGB32); p = QPainter(i); g = QLinearGradient(0, 0, w, h); g.setColorAt(0, QColor("#1d3557")); g.setColorAt(1, QColor("#e07a3f")); p.fillRect(i.rect(), g); p.end()
    f = f"{sys.argv[1]}/{name}.jpg"; i.save(f); return dict(file=f, width=w, height=h)
SONG = dict(title="Night train", artist="The Example Band", name="Floppa Media", length=214000, playing=True, cover=cover("cover", 512, 512))
LONG = dict(SONG, title="A very long name of a song that nobody can remember, <b>not even</b> the people who wrote it " * 2, artist="An artist with many friends, " * 5, cover=cover("wide", 512, 288))
for look in ("clock", "corner", "wander", "outline", "console"):
    for name, r, nums, song in (("good", full, N, None), ("bad", bad, N, None), ("idle", idle, N, SONG), ("app", full, ONE, dict(SONG, cover=None, length=0)), ("everything", full, EVERY, LONG), ("music", read(dict(MODE, game=None)), N[:3], SONG)):
        v, warned = QQuickView(), []
        v.engine().warnings.connect(lambda l: warned.extend(w.toString() for w in l))
        v.setInitialProperties(dict(look=look, move=False, numbers=nums, gameOn=r["game"] != "", game=r["game"], played="1:24 h" if r["game"] else "", overclock=r["overclock"], signs=r["signs"], song=song, songAt=83000))
        v.setSource(QUrl.fromLocalFile(str(UI / "View.qml")))
        v.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView)
        v.resize(1920, 1080)
        v.show()
        QTest.qWait(1600 if look == "outline" else 1050)
        v.grabWindow().save(f"{sys.argv[1]}/living-{look}-{name}.png")
        assert not v.errors() and not warned, (look, warned, [e.toString() for e in v.errors()])

        def inside(i):   # nothing sticks out of the screen
            for k in i.childItems():
                if k.isVisible() and k.property("text"):
                    p = k.mapToScene(QPointF(0, 0))
                    assert p.x() >= 0 and p.y() >= 0 and p.x() + k.width() <= 1921 and p.y() + k.height() <= 1081, (look, k.property("text"), p.x(), p.y())
                inside(k)
        inside(v.rootObject())
        v.close()
c = QQmlComponent(engine)
c.setData(f'''import QtQml
import "{QUrl.fromLocalFile(str(UI / "Who.js")).toString()}" as W
QtObject {{ function run(t, l, n) {{ return JSON.stringify(W.lines(W.read(t), l, n)) }} function ask(c) {{ return W.ask(JSON.parse(c)) }} }}'''.encode(), QUrl())
w = c.create()
assert w, c.errorString()
A = json.dumps(dict(cpu=[["THE FINALS", 31.2], ["Desktop", 2]], down=[["Steam", 3100000]]))
assert json.loads(w.run(A, "CPU", 1)) == [["THE FINALS", "31 %"]] and json.loads(w.run(A, "Down", 3)) == [["Steam", "3.1 MB/s"], ["", ""], ["", ""]]
assert w.run("{broken", "CPU", 1) == "[]" and w.run(A, "GPU", 1) == "[]" and w.run(A, "CPU temp", 1) == "[]"
assert w.ask(json.dumps(dict(ShowWho=True, ShowCpu=True, ShowNet=True))) == "cn" and w.ask(json.dumps(dict(ShowCpu=True))) == ""
print("ok")
