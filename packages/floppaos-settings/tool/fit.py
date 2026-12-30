#!/usr/bin/env python3
# Opens the pages the way KDE does, with a scroll bar that takes some of the width, at many sizes of the window and with numbers that
# change all the time. A page has to stop changing its size. (0.6.27 did not: it went on forever at some sizes.)
import copy, os, sys, tempfile
from pathlib import Path
from PyQt6.QtCore import QUrl
from PyQt6.QtGui import QColor
from PyQt6.QtQml import QQmlComponent
from PyQt6.QtQuick import QQuickView
from PyQt6.QtWidgets import QApplication
from PyQt6.QtTest import QTest

HERE = Path(__file__).parent
app = QApplication(sys.argv[:1])


def cases_of(f):
    """the pretend PCs of another test, without running it"""
    d = {"__file__": str(f)}
    exec(compile(f.read_text().split("\napp = QApplication")[0], str(f), "exec"), d)
    return d


one, game = cases_of(HERE / "test.py"), cases_of(HERE.parent / "gamemode/test.py")
made = Path(tempfile.mkdtemp())
one["desktop_settings"](made)


def numbers(facts, n):
    """the same facts, with other numbers in them"""
    if isinstance(facts, dict):
        return {k: numbers(v, n) for k, v in facts.items()}
    return round(facts * (1 + (n % 7) / 40), 1) if isinstance(facts, float) else facts


def check(name, qml, service, facts, extra, width, high):
    v = QQuickView()
    v.engine().addImportPath(str(made / "kde"))
    icon = QQmlComponent(v.engine())
    icon.setData(b"import QtQuick\nRectangle { property string source }", QUrl())
    more = {} if "GameMode" in qml.name else {"picture": icon}
    v.setInitialProperties({"service": service, "ink": QColor("#f2f2f2"), "unit": 20, "room": high, **more, **extra, **(one["clock_parts"](v.engine()) if qml.name == "ClockPage.qml" else {})})
    v.setSource(QUrl.fromLocalFile(str(qml)))
    root = v.rootObject()
    v.resize(width, high)
    v.show()
    sizes = []
    def moved():
        sizes.append(round(root.property("u"), 3))
        if len(sizes) > 3000:   # back and forth without an end: this window would never answer again
            print("NEVER CALM", name, width, high, sizes[-4:], flush=True)
            os._exit(1)

    root.uChanged.connect(moved)

    def frame():   # what KDE's page does
        needs = root.property("tooLong")
        if needs is None:
            needs = root.property("implicitHeight") > high
        root.setWidth(width - (18 if needs else 0))
        root.setHeight(root.property("implicitHeight"))

    root.implicitHeightChanged.connect(frame)
    frame()
    for n in range(26):
        if n == 14:
            sizes.clear()   # by now it has to be calm
        service.f = numbers(copy.deepcopy(facts), n)
        service.changed.emit()
        frame()
        QTest.qWait(12)
    left = root.property("implicitHeight") - high
    bad = len(sizes) > 1 or left > 1 and root.property("tooLong") is False
    if bad:
        print("NOT CALM" if len(sizes) > 1 else "TOO HIGH", name, width, high, len(sizes), sizes[:4], round(left, 1))
    u = root.property("u")
    v.close()
    return bad, u


bad = done = 0
cases = [("gamemode " + c[0], HERE.parent / "gamemode/ui/GameModePage.qml", game["Service"], c[1], {"network": c[0].startswith("net")}) for c in game["CASES"]]
for c in one["CASES"]:
    f = made / f"{c[0].capitalize()}Page.qml"
    f.write_text((HERE / "look.qml.in").read_text().replace("@CONTENT@", (HERE.parent / c[0] / "page.qml.in").read_text()))
    cases.append((f"{c[0]} {c[1]}", f, lambda facts, m=c[3]: one["Service"](facts, m), c[2], {}))
for i, (name, qml, service, facts, extra) in enumerate(cases):
    for k, (width, high) in enumerate(((1100, 700), (1500, 905), (1500, 860), (1900, 990), (2200, 1200), (1340, 800))):
        if (i + k) % 2:   # half of them is enough, and twice as fast
            continue
        bad += check(name, qml, service({}), facts, extra, width, high)[0]
        done += 1
print(f"{done} windows, {bad} not right")
sys.exit(bad > 0)
