# SPDX-License-Identifier: GPL-2.0-or-later
"""Shows PowerPage.qml with a made-up service and clicks through it: python3 test.py <folder for pictures>. Needs PyQt6 with QML."""
import sys
from pathlib import Path
from PyQt6.QtCore import QObject, Qt, QUrl, pyqtProperty, pyqtSignal, pyqtSlot, QPoint, QPointF
from PyQt6.QtGui import QColor
from PyQt6.QtQml import QJSValue
from PyQt6.QtQuick import QQuickView, QQuickItem
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication


class Service(QObject):
    def __init__(self, laptop):
        super().__init__()
        self.laptop, self.conf, self.st = laptop, {}, "" if laptop else "floppaos 5"

    startsChanged = pyqtSignal()
    starts = pyqtProperty(str, lambda s: s.st, notify=startsChanged)

    @pyqtSlot(str, int, result=bool)
    def setStarts(self, what, seconds):
        self.st = f"{what} {seconds}"
        self.startsChanged.emit()
        return True

    battery = pyqtProperty(bool, lambda s: s.laptop, constant=True)
    lid = pyqtProperty(bool, lambda s: s.laptop, constant=True)
    percent = pyqtProperty(int, lambda s: 81, constant=True)
    plugged = pyqtProperty(bool, lambda s: False, constant=True)

    @pyqtSlot(str, str, str, result=str)
    def read(self, power, group, key):
        return self.conf.get((power, group + "/" + key), "")

    @pyqtSlot(str, "QVariantMap", result=bool)
    def write(self, power, values):
        self.conf.update({(power, k): str(int(v) if isinstance(v, float) else v) for k, v in values.items()})
        return True


app = QApplication(sys.argv[:1])
out = Path(sys.argv[1])
for name, laptop, w, h in (("pc", False, 1700, 420), ("laptop", True, 1000, 720), ("narrow", True, 560, 1100)):
    s, v = Service(laptop), QQuickView()
    v.setColor(QColor("#0b0b0c"))
    v.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView)
    v.setInitialProperties({"service": s, "accent": QColor("#ee7a2a"), "ink": QColor("#f2f2f2"), "dim": QColor("#a0a0a8"), "good": QColor("#3ddc84"), "unit": 20})
    v.setSource(QUrl.fromLocalFile(str(Path(__file__).parent / "ui/PowerPage.qml")))
    assert not v.errors(), [e.toString() for e in v.errors()]
    v.resize(w, h)
    v.show()
    QTest.qWait(400)

    def all_items(i):
        for c in i.childItems():
            yield c
            yield from all_items(c)

    def click(text):
        i = next(i for i in all_items(v.rootObject()) if i.isVisible() and i.property("more") is not None and i.property("text") == text)
        p = i.mapToScene(QPointF(i.width() / 2, i.height() / 2))
        QTest.mouseClick(v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(int(p.x()), int(p.y())))
        QTest.qWait(100)
        return i
    assert click("Always ready").property("checked")
    assert s.conf[("AC", "SuspendAndShutdown/AutoSuspendAction")] == "0" and s.conf[("AC", "Display/TurnOffDisplayIdleTimeoutSec")] == "900"
    boxes = lambda: {i.parentItem().property("name"): i for i in all_items(v.rootObject()) if i.metaObject().className().startswith("QQuickComboBox") or i.property("currentText") is not None and i.property("displayText") is not None}   # noqa: E731
    b = boxes()
    assert b["Sleep after"].property("displayText") == "Never", b["Sleep after"].property("displayText")
    assert click("Normal").property("checked") and boxes()["Sleep after"].property("displayText") == "15 minutes"
    assert boxes()["Power button"].property("displayText") == "Ask what to do"
    if not laptop:
        assert b["Starts by itself"].property("displayText") == "FloppaOS" and b["The menu waits"].property("displayText") == "5 seconds"
        s.setStarts("windows", 7)
        b = boxes()
        assert b["Starts by itself"].property("displayText") == "Windows" and b["The menu waits"].property("displayText") == "7 seconds", b["The menu waits"].property("displayText")
        s.setStarts("floppaos", 5)
    if laptop:
        click("On battery")
        assert boxes()["Off after"].property("displayText") == "5 minutes"
        s.conf[("LowBattery", "Performance/PowerProfile")] = "strange"
        click("Battery almost empty")
        assert boxes()["Outside of games"].property("displayText") == "Set elsewhere"
        click("Plugged in")
    v.grabWindow().save(str(out / f"power-{name}.png"))
    v.close()
print("ok")
