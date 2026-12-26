# SPDX-License-Identifier: GPL-2.0-or-later
"""Shows MicPage.qml with a made-up microphone and clicks through it: python3 test.py <folder for pictures>. Needs PyQt6 with QML."""
import sys
from pathlib import Path
from PyQt6.QtCore import QObject, QPoint, QPointF, Qt, QUrl, pyqtProperty, pyqtSignal
from PyQt6.QtGui import QColor
from PyQt6.QtQuick import QQuickView
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication


class Mic(QObject):
    changed, levelChanged, listeningChanged = pyqtSignal(), pyqtSignal(), pyqtSignal()

    def __init__(self, name="Blue Yeti Mono", more=()):
        super().__init__()
        self.a, self.c = [{"id": i + 50, "name": n} for i, n in enumerate((name, *more)) if n], 50
        self.n, self.b, self.m, self.lv, self.on = name, 0.0, True, 0.2, False

    def set(self, key, v, signal):
        setattr(self, key, v)
        signal.emit()
    name = pyqtProperty(str, lambda s: s.n, notify=changed)
    all = pyqtProperty("QVariantList", lambda s: s.a, notify=changed)
    chosen = pyqtProperty(int, lambda s: s.c, lambda s, v: s.set("c", v, s.changed), notify=changed)
    boost = pyqtProperty(float, lambda s: s.b, lambda s, v: s.set("b", v, s.changed), notify=changed)
    muted = pyqtProperty(bool, lambda s: s.m, lambda s, v: s.set("m", v, s.changed), notify=changed)
    level = pyqtProperty(float, lambda s: s.lv, notify=levelChanged)
    listening = pyqtProperty(bool, lambda s: s.on, lambda s, v: s.set("on", v, s.listeningChanged), notify=listeningChanged)


app = QApplication(sys.argv[:1])
for name, mic, w, h in (("mic", Mic(), 1300, 430), ("mic-two", Mic("fifine Microphone Mono", ["Starship/Matisse HD Audio Controller Analog Stereo", "HyperX Cloud II Mono"]), 1300, 480), ("mic-loud", Mic(), 620, 560), ("mic-none", Mic(""), 1000, 430)):
    v = QQuickView()
    v.setColor(QColor("#0b0b0c"))
    v.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView)
    v.setInitialProperties({"service": mic, "accent": QColor("#ee7a2a"), "ink": QColor("#f2f2f2"), "dim": QColor("#a0a0a8"), "good": QColor("#3ddc84"), "bad": QColor("#ff5c5c"), "unit": 20})
    v.setSource(QUrl.fromLocalFile(str(Path(__file__).parent / "ui/MicPage.qml")))
    assert not v.errors(), [e.toString() for e in v.errors()]
    v.resize(w, h)
    v.show()
    QTest.qWait(300)
    assert mic.on   # listens while the page is open

    def all_items(i):
        for c in i.childItems():
            yield c
            yield from all_items(c)

    def click(text):
        i = next(i for i in all_items(v.rootObject()) if i.isVisible() and i.metaObject().indexOfSignal("clicked()") >= 0 and i.property("text") == text)
        p = i.mapToScene(QPointF(i.width() / 2, i.height() / 2))
        QTest.mouseClick(v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(int(p.x()), int(p.y())))
        QTest.qWait(100)
        return i
    if mic.n:
        click("It is muted. Switch it on")
        assert not mic.m
        assert click("Double").property("checked") and mic.b == 10
        assert click("Maximum").property("checked") and mic.b == 20
        click("Double")
        if len(mic.a) > 1:
            assert click("HyperX Cloud II Mono").property("checked") and mic.c == 52
        if name == "mic-loud":
            mic.set("lv", 1.0, mic.levelChanged)
            QTest.qWait(200)
            assert v.rootObject().property("cut")
    v.grabWindow().save(f"{sys.argv[1]}/{name}.png")
    v.rootObject().setProperty("open", False)
    assert not mic.on
    v.close()
print("ok")
