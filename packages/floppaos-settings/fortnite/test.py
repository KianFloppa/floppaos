# SPDX-License-Identifier: GPL-2.0-or-later
"""Shows FortnitePage.qml for PCs in every state and clicks its button: python3 test.py <folder for pictures>. Needs PyQt6 with QML."""
import sys
from pathlib import Path
from PyQt6.QtCore import QObject, QPoint, QPointF, Qt, QUrl, pyqtProperty, pyqtSignal, pyqtSlot
from PyQt6.QtGui import QColor
from PyQt6.QtQuick import QQuickView
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication

NEW = dict(uefi=True, secure_boot=False, tpm=True, iommu=True, nvidia=False, amd=True, own_key=False, other_keys=[], installed=False, on=False, error="",
           removing_key=False, can_own=True, own_set=False, own_code="", running=False, lockdown=False, kexec_off=False, bpf=False)
SET = dict(NEW, installed=True, on=True)
RUN = dict(SET, secure_boot=True, running=True, lockdown=True, kexec_off=True, bpf=True)
# name, state, headline, what the button does
CASES = [("new", NEW, "Off", "on"), ("bios", SET, "Now the PC's settings", "firmware"), ("ready", dict(SET, secure_boot=True), "Ready", "next"), ("running", RUN, "Everything Fortnite asks for is on", "epic"),
         ("open", dict(RUN, bpf=False), "Not everything is right yet", ""), ("key", dict(SET, own_key=True), "One key has to go", "forget-key"),
         ("blue", dict(SET, own_key=True, removing_key=True), "Restart once", "restart"), ("nvidia", dict(NEW, nvidia=True), "Off", "on"), ("oldcard", dict(NEW, nvidia=True, old_card=True), "Not possible with this card", ""),
         ("newkey", dict(NEW, nvidia=True, no_start=True), "Not possible on this PC yet", ""), ("nvrun", dict(RUN, nvidia=True), "Everything Fortnite asks for is on", "epic"),
         ("old", dict(NEW, uefi=False), "Not possible on this PC", ""), ("wrong", dict(SET, error="No room"), "Something went wrong", "on"), ("nothing", {}, "Looking at this PC", "")]


OWN = ("Set up", "New code")
# the upper box: state, what it says, what its button does
UPPER = [("off", NEW, "Set up", "own-key"), ("code", dict(NEW, own_set=True, own_code="12345678"), "Code: 1234 5678", "restart"), ("missed", dict(NEW, own_set=True), "Not confirmed yet", "own-code"),
         ("confirmed", dict(NEW, own_set=True, own_key=True), "FloppaOS can start with Secure Boot on. Now turn it on in the PC's settings.", "firmware"), ("both", dict(NEW, own_set=True, own_key=True, secure_boot=True), "FloppaOS and Windows both start with Secure Boot on. Nothing left to do.", "")]


class Service(QObject):
    changed = pyqtSignal()

    def __init__(self, s):
        super().__init__()
        self.s, self.did = s, []
    status = pyqtProperty("QVariantMap", lambda s: s.s, notify=changed)
    working = pyqtProperty(bool, lambda s: False, notify=changed)
    problem = pyqtProperty(str, lambda s: "", notify=changed)
    code = pyqtProperty(str, lambda s: "1234 5678" if s.s.get("removing_key") else "", notify=changed)

    @pyqtSlot(str)
    def act(self, what):
        self.did.append(what)


app = QApplication(sys.argv[:1])
for name, state, head, action in CASES:
    s, v = Service(state), QQuickView()
    v.setColor(QColor("#0b0b0c"))
    v.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView)
    v.setInitialProperties({"service": s, "ink": QColor("#f2f2f2"), "dim": QColor("#a0a0a8"), "good": QColor("#3ddc84"), "wait": QColor("#f5c542"), "bad": QColor("#ff5c5c"), "unit": 20})
    v.setSource(QUrl.fromLocalFile(str(Path(__file__).parent / "ui/FortnitePage.qml")))
    assert not v.errors(), [e.toString() for e in v.errors()]
    v.resize(1500 if name != "key" else 800, 620)
    v.show()
    QTest.qWait(150)

    def all_items(i):
        for c in i.childItems():
            yield c
            yield from all_items(c)
    texts = [i.property("text") for i in all_items(v.rootObject()) if i.isVisible() and i.property("text")]
    assert head in texts, (name, texts)
    buttons = [i for i in all_items(v.rootObject()) if i.isVisible() and i.metaObject().indexOfSignal("clicked()") >= 0]
    first = [b for b in buttons if b.property("text") in OWN]    # the upper box, tested below
    assert bool(first) == (state.get("uefi", False) and not state["on"]), name
    buttons = [b for b in buttons if b not in first]
    assert bool(action) == any(b.property("text") != "Turn off and remove" for b in buttons), name
    for b in buttons:
        p = b.mapToScene(QPointF(b.width() / 2, b.height() / 2))
        QTest.mouseClick(v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(int(p.x()), int(p.y())))
    assert s.did[:1] == ([action] if action else ["off"] if state.get("on") and not state["secure_boot"] else []), (name, s.did)
    v.grabWindow().save(f"{sys.argv[1]}/fortnite-{name}.png")
    v.close()
for name, state, says, action in UPPER:
    s, v = Service(state), QQuickView()
    v.setColor(QColor("#0b0b0c"))
    v.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView)
    v.setInitialProperties({"service": s, "ink": QColor("#f2f2f2"), "dim": QColor("#a0a0a8"), "good": QColor("#3ddc84"), "wait": QColor("#f5c542"), "bad": QColor("#ff5c5c"), "unit": 20})
    v.setSource(QUrl.fromLocalFile(str(Path(__file__).parent / "ui/FortnitePage.qml")))
    v.resize(1300, 640)
    v.show()
    QTest.qWait(150)
    shown = [i for i in all_items(v.rootObject()) if i.isVisible() and i.property("text")]
    assert says in [i.property("text") for i in shown], (name, [i.property("text") for i in shown])
    if action:
        b = [i for i in shown if i.metaObject().indexOfSignal("clicked()") >= 0][0]
        p = b.mapToScene(QPointF(b.width() / 2, b.height() / 2))
        QTest.mouseClick(v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(int(p.x()), int(p.y())))
        assert s.did == [action], (name, s.did)
    v.grabWindow().save(f"{sys.argv[1]}/secureboot-{name}.png")
    v.close()
print("ok")
