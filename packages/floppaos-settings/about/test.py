# SPDX-License-Identifier: GPL-2.0-or-later
"""Shows AboutPage.qml: python3 test.py <folder for pictures>. Needs PyQt6 with QML."""
import sys
from pathlib import Path
from PyQt6.QtCore import QObject, QUrl, pyqtProperty, pyqtSignal, pyqtSlot
from PyQt6.QtGui import QColor
from PyQt6.QtQml import QQmlComponent
from PyQt6.QtQuick import QQuickView
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication

PARTS = [["Processor", "AMD Ryzen 5 7500F", "6 cores, 12 threads"], ["Graphics card", "AMD Radeon RX 9060 XT", "Mesa 26.3.2"], ["Memory", "32 GB", "31.0 GB usable"],
         ["Mainboard", "ASUS PRIME B650", "BIOS 3057"], ["Drives", "Samsung SSD 990 PRO (1 TB)", "FloppaOS: 40 of 120 GB free"], ["Monitor", "XG27ACS 2560 x 1440, 180 Hz", ""]]
SOFT = [["Kernel", "7.3.11-arch1-2", ""], ["Desktop", "Plasma 6.8.4", ""], ["Qt", "6.12.1", ""], ["Display system", "Wayland", ""]]


class Service(QObject):
    changed = pyqtSignal()
    version = pyqtProperty(str, lambda s: "0.6.11", constant=True)
    updated = pyqtProperty(str, lambda s: "26 December 2026", constant=True)
    parts = pyqtProperty("QVariantList", lambda s: PARTS, notify=changed)
    drives = pyqtProperty("QVariantList", lambda s: [["Samsung SSD 990 PRO 1TB", "good", "41 °C, 5 % of its life used, 3 200 hours on"], ["Old HDD", "bad", "38 °C"]], notify=changed)
    software = pyqtProperty("QVariantList", lambda s: SOFT, notify=changed)

    @pyqtSlot()
    def copy(self):
        pass


app = QApplication(sys.argv[:1])
for name, w in (("wide", 2200), ("narrow", 700)):
    s, v = Service(), QQuickView()
    v.setColor(QColor("#000000"))
    icon = QQmlComponent(v.engine())
    icon.setData(b'import QtQuick\nRectangle { property string source; radius: 8; color: "#ee7a2a" }', QUrl())
    v.setInitialProperties({"service": s, "picture": icon, "ink": QColor("#f2f2f2"), "dim": QColor("#a0a0a8"), "good": QColor("#3ddc84"), "bad": QColor("#ff5c5c"), "unit": 22, "width": w})
    v.setSource(QUrl.fromLocalFile(str(Path(__file__).parent / "ui/AboutPage.qml")))
    assert not v.errors(), [e.toString() for e in v.errors()]
    v.setResizeMode(QQuickView.ResizeMode.SizeViewToRootObject)
    v.show()
    QTest.qWait(300)
    v.grabWindow().save(f"{sys.argv[1]}/about-{name}.png")
    v.close()
print("ok")
