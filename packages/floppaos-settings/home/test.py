# SPDX-License-Identifier: GPL-2.0-or-later
"""Shows HomePage.qml in three sizes and clicks through it: python3 test.py <folder for pictures>. Needs PyQt6 with QML."""
import sys
from pathlib import Path
from PyQt6.QtCore import QObject, QPoint, QPointF, Qt, QUrl, pyqtProperty, pyqtSignal, pyqtSlot
from PyQt6.QtGui import QColor
from PyQt6.QtQml import QQmlComponent
from PyQt6.QtQuick import QQuickView
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication


class Service(QObject):
    changed = pyqtSignal()

    def __init__(self):
        super().__init__()
        self.a, self.c, self.opened = 0.3, False, []

    def set(self, key, v):
        setattr(self, key, v)
        self.changed.emit()
    version = pyqtProperty(str, lambda s: "0.6.11", constant=True)
    animation = pyqtProperty(float, lambda s: s.a, lambda s, v: s.set("a", v), notify=changed)
    singleClick = pyqtProperty(bool, lambda s: s.c, lambda s, v: s.set("c", v), notify=changed)

    @pyqtSlot(str, result=str)
    def icon(self, i):
        return "" if i == "kcm_bluetooth" else i   # a PC without Bluetooth

    @pyqtSlot(str)
    def open(self, i):
        self.opened.append(i)


app = QApplication(sys.argv[:1])
for name, w, h in (("wide", 2200, 1180), ("normal", 1100, 760), ("narrow", 560, 900)):
    s, v = Service(), QQuickView()
    v.setColor(QColor("#000000"))
    icon = QQmlComponent(v.engine())
    icon.setData(b'import QtQuick\nRectangle { property string source; radius: 8; color: "#ee7a2a" }', QUrl())
    v.setInitialProperties({"service": s, "picture": icon, "accent": QColor("#ee7a2a"), "ink": QColor("#f2f2f2"), "dim": QColor("#a0a0a8"), "unit": 22, "room": h, "width": w})
    v.setSource(QUrl.fromLocalFile(str(Path(__file__).parent / "ui/HomePage.qml")))
    assert not v.errors(), [e.toString() for e in v.errors()]
    v.setResizeMode(QQuickView.ResizeMode.SizeViewToRootObject)
    v.show()
    QTest.qWait(300)

    def all_items(i):
        for c in i.childItems():
            yield c
            yield from all_items(c)

    def click(text):
        i = next(i for i in all_items(v.rootObject()) if i.metaObject().indexOfSignal("clicked()") >= 0 and i.property("text") == text)
        p = i.mapToScene(QPointF(i.width() / 2, i.height() / 2))
        QTest.mouseClick(v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(int(p.x()), int(p.y())))
        QTest.qWait(50)
        return i
    marked = [i.property("text") for i in all_items(v.rootObject()) if i.property("checked")]
    assert marked == ["Very fast", "Double-click"], marked
    assert not any(i.property("text") == "Bluetooth" for i in all_items(v.rootObject()))
    click("Microphone")
    click("Game Mode")
    assert s.opened == ["kcm_floppaos_mic", "kcm_floppaos_gamemode"], s.opened
    assert click("Off").property("checked") and s.a == 0 and click("One click").property("checked") and s.c
    size = v.rootObject().height()
    print(name, w, "x", size, "of", h)
    assert name != "wide" or h * 0.8 < size <= h + 2, size
    v.grabWindow().save(f"{sys.argv[1]}/home-{name}.png")
    v.close()
print("ok")
