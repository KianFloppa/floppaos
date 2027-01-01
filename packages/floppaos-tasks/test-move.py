# SPDX-License-Identifier: GPL-3.0-or-later
"""Moving apps on the taskbar with the mouse, without a screen: python3 test-move.py <folder for pictures>. Also with QT_SCALE_FACTOR=1.25."""
import random
from PyQt6.QtCore import QEvent
from test_base import *

def press(p, t, fx=0.5): a = p.at(t, fx); QTest.mouseMove(p.v, a); QTest.qWait(10); p.told(); p.said(); QTest.mousePress(p.v, LEFT, NONE, a); return a
def to(p, x, y=None, wait=20): QTest.mouseMove(p.v, QPoint(round(x), round(p.bar.height() / 2 if y is None else y))); QTest.qWait(wait)
def let(p, x, y=None): QTest.mouseRelease(p.v, LEFT, NONE, QPoint(round(x), round(p.bar.height() / 2 if y is None else y)))
def go(p, a, x, y=None, steps=10):
    b = p.bar.height() / 2 if y is None else y
    for k in range(1, steps + 1): to(p, a.x() + (x - a.x()) * k / steps, a.y() + (b - a.y()) * k / steps)
mid = lambda p, name, fx=0.5: p.at(p.tile(name), fx).x()
def news(s): (tmp / "state").write_text(json.dumps(s)); subprocess.run(["pkill", "-USR1", "-f", "test-core.py"]); QTest.qWait(150)
seen = lambda t: t.childItems()[0].mapToScene(QPointF(0, 0))      # where it is drawn, not where its place is
ALL = ["Firefox", "Floppa Files", "Terminal", "Gone", "A game", "Music"]; pins = lambda l: [f"applications:{i}.desktop" for i in l]

# ---- where it goes
p = Show(usual()); a = press(p, p.tile("Firefox")); x = mid(p, "Music"); to(p, a.x() + 30); to(p, x); let(p, x); QTest.qWait(300)
ok("fast past all others: it stands where it was let go", p.names() == ALL[1:] + ALL[:1], p.names()); p.fits("fast"); p.end()
p = Show(usual()); a = press(p, p.tile("Floppa Files")); x = mid(p, "Music") + 150; to(p, a.x() + 20); to(p, x); let(p, x); QTest.qWait(300)
ok("past the right end: it is the last one", p.names()[-1] == "Floppa Files", p.names())
a = press(p, p.tile("Floppa Files")); to(p, a.x() - 20); to(p, -40); let(p, -40); QTest.qWait(300); ok("past the left end: it is the first one", p.names()[0] == "Floppa Files", p.names()); p.end()
p = Show(usual()); a = press(p, p.tile("Firefox")); x = mid(p, "Terminal", 0.9); go(p, a, x, -18); let(p, x, -18); QTest.qWait(300); ok("the mouse is a little above the taskbar: it still follows", p.names()[:3] == ["Floppa Files", "Terminal", "Firefox"], p.names()); p.end()
p = Show(usual()); a = press(p, p.tile("Firefox"), 0.1); x = mid(p, "Floppa Files", 0.1) - 3; go(p, a, x); let(p, x); QTest.qWait(300); ok("taken at its edge: what counts is where the icon is, not the mouse", p.names()[:2] == ["Floppa Files", "Firefox"], p.names()); p.end()

# ---- what is seen
p = Show(usual()); t = p.tile("Firefox"); a = press(p, t); x = mid(p, "Terminal") - 12; go(p, a, x); before = seen(t); let(p, x); after = seen(t); QTest.qWait(40); later = seen(t); QTest.qWait(300); end_ = seen(t)
# a slow PC draws the first part of the way at once: no jump is what counts
ok("let go: it glides to its place from where it was", abs(after.x() - before.x()) < 0.8 * abs(end_.x() - before.x()) and abs(end_.x() - before.x()) > 5 and min(before.x(), end_.x()) - 1 <= later.x() <= max(before.x(), end_.x()) + 1, (before, after, later, end_)); p.end()
p = Show(usual()); a = press(p, p.tile("Firefox")); x0, x1 = mid(p, "Firefox"), mid(p, "Music"); t = p.tile("Firefox"); far = 0; turns = []
for k in range(60): x = x0 + (x1 - x0) * (k / 59); to(p, x, wait=4); far = max(far, abs(seen(t).x() + t.width() / 2 - x)) if t.property("dragged") else 0; n = t.property("index"); turns += [n] if not turns or turns[-1] != n else []
ok("slowly past all: it stays at the mouse, and every neighbour makes way once", far < 2.5 and turns == list(range(6)), (far, turns)); let(p, x1); p.end()

# ---- what happens meanwhile
p = Show(usual()); t = p.tile("Terminal"); a = press(p, t); to(p, a.x() + 16); s = usual(); s["apps"].insert(3, app("gone", "Gone", "gone")); s["apps"].insert(0, app("new", "New", "new", win("New")))
s["apps"][1]["windows"][0]["title"] = "Another page"; s["apps"][6]["windows"] = s["apps"][6]["windows"][:1]; s["apps"][1]["count"] = 9; where = seen(t); news(s)
ok("a new app while one is held: nothing moves", p.names() == ALL and abs(seen(t).x() - where.x()) < 2, (p.names(), where, seen(t))); ok("... but numbers and titles are new", p.tile("Firefox").property("badge") == 9)
x = mid(p, "Firefox", 0.3); go(p, a + QPoint(16, 0), x); let(p, x); QTest.qWait(300); n = p.names(); ok("... and after the drop all is there, the moved one where it was put", n.index("Terminal") < n.index("Firefox") and "New" in n, n); p.fits("news"); p.end()
p = Show(usual()); a = press(p, p.tile("A game")); to(p, a.x() - 16); s = usual(); s["apps"] = [x for x in s["apps"] if x["name"] != "A game"]; s["apps"].insert(3, app("gone", "Gone", "gone")); news(s); to(p, a.x() - 30); let(p, a.x() - 30); QTest.qWait(200)
ok("the app that is held ends: it goes, and the taskbar works on", "A game" not in p.names() and p.js("view.dragging") is False, (p.names(), p.js("view.dragging"))); p.told(); p.click(p.tile("Terminal")); ok("... a click after it", p.told() == [["toggle", "{w4}"]]); p.end()
p = Show(usual()); a = press(p, p.tile("Firefox")); x = mid(p, "Terminal"); go(p, a, x); p.js("view.wheelDoes = 1"); p.wheel(p.tile("Firefox"), 120); p.wheel(p.tile("Firefox"), 120); let(p, x); QTest.qWait(200); t = p.told(); s = p.said()
ok("no click, no preview, no wheel while it is moved", not any(x[0] in ("toggle", "activate") for x in t) and not any(x[0] == "preview" for x in s), (t, s)); p.end()

for late in (False, True):
    p = Show(usual()); a = press(p, p.tile("Terminal")); to(p, a.x() - 20); qt.sendEvent(p.v, QEvent(QEvent.Type.WindowDeactivate)); QTest.qWait(50)
    if late: qt.sendEvent(p.v, QEvent(QEvent.Type.WindowActivate))
    held = p.js("view.dragging"); x = mid(p, "Firefox", 0.2); to(p, x + 20); to(p, x); let(p, x); QTest.qWait(300); n = p.names(); p.told(); p.click(p.tile("Terminal")); t = p.told()
    ok("a window opens and takes the keyboard" + (", and gives it back" if late else "") + ": the app stays in the hand", held is True and n[0] == "Terminal" and p.js("view.dragging") is False and t == [["toggle", "{w4}"]], (held, n, t)); p.end()

p = Show(usual()); a = press(p, p.tile("Terminal")); to(p, a.x() - 20); qt.sendEvent(p.v, QEvent(QEvent.Type.WindowDeactivate)); x = mid(p, "Firefox", 0.2); to(p, x); n = p.names(); RIGHT = Qt.MouseButton.RightButton
QTest.mousePress(p.v, RIGHT, NONE, QPoint(x, 20)); QTest.mouseRelease(p.v, RIGHT, NONE, QPoint(x, 20)); QTest.qWait(200); let(p, x); QTest.qWait(200)
ok("... and the right button still gives it back", n[0] == "Terminal" and p.names() == ALL and p.js("view.dragging") is False and p.edited() == [], (n, p.names(), p.edited())); p.end()

# ---- not wanted after all
p = Show(usual()); a = press(p, p.tile("Firefox")); x = mid(p, "Terminal"); go(p, a, x); QTest.keyClick(p.v, Qt.Key.Key_Escape); QTest.qWait(300); n = p.names(); to(p, x + 5); to(p, x + 90); let(p, x + 90); QTest.qWait(300)
ok("Esc: everything as before, and the rest of the movement does nothing", n == ALL and p.names() == ALL and p.edited() == [] and not any(x[0] in ("toggle", "activate") for x in p.told()), (n, p.names(), p.edited())); p.end()
p = Show(usual()); a = press(p, p.tile("Firefox")); x = mid(p, "Terminal"); go(p, a, x); RIGHT = Qt.MouseButton.RightButton; QTest.mousePress(p.v, RIGHT, NONE, QPoint(x, 20)); QTest.mouseRelease(p.v, RIGHT, NONE, QPoint(x, 20)); QTest.qWait(200); let(p, x); QTest.qWait(200)
ok("the right button: the same, and no menu", p.names() == ALL and not any(s[0] == "menu" for s in p.said()), p.names()); p.end()

# ---- it is kept
p = Show(usual()); a = press(p, p.tile("Terminal")); x = mid(p, "Firefox", 0.2); go(p, a, x); let(p, x); QTest.qWait(300); n, e = p.names(), p.edited(); ok("the settings have the order", [i for i in e] == pins(["terminal", "firefox", "files", "gone"]), e); p.end()
p = Show(usual(), pins=e); ok("after a restart it is the same", p.names() == n, (p.names(), n))
p.js("list.launchers = " + json.dumps(pins(["terminal", "new", "firefox", "files", "gone"]))); ok("an app that is pinned later stands where the settings say", p.wait(lambda: p.names()[:3] == ["Terminal", "New", "Firefox"]), p.names()); p.end()
p = Show(usual()); a = press(p, p.tile("Terminal")); x = mid(p, "Firefox", 0.2); go(p, a, x); let(p, x); QTest.qWait(300); p.js("list.launchers = " + json.dumps(pins(["terminal", "new", "firefox", "files", "gone"]))); ok("... also after a move", p.wait(lambda: p.names()[:3] == ["Terminal", "New", "Firefox"]), p.names())
p.js("list.launchers = " + json.dumps(pins(["files", "gone", "firefox", "terminal"]))); ok("... and when the settings change the order", p.wait(lambda: [n for n in p.names() if n in ALL[:4]] == ["Floppa Files", "Gone", "Firefox", "Terminal"]), p.names()); p.end()
p = Show(usual()); a = press(p, p.tile("A game")); x = mid(p, "Floppa Files", 0.4); go(p, a, x); let(p, x); QTest.qWait(300); n = p.names(); ok("an app that is not pinned between two that are", n == ["Firefox", "A game", "Floppa Files", "Terminal", "Gone", "Music"] and p.edited() in ([], PINS), (n, p.edited()))
s = usual(); s["apps"].insert(3, app("gone", "Gone", "gone")); s["apps"][5]["windows"][0]["title"] = "b"; news(s); ok("... stays there with the next news", p.names() == n, p.names()); p.end()
p = Show(usual(), names=True, group=False, w=1500); k = lambda: [t.property("windows")[0]["id"] if t.property("windows") else t.property("name") for t in p.tiles()]; w = p.tiles(); a = press(p, w[0]); x = p.at(w[1], 0.9).x(); go(p, a, x); let(p, x); QTest.qWait(300); n = k()
ok("two windows of one app side by side change places", n[:3] == ["{w2}", "{w1}", "{w3}"], n); w = p.tiles(); a = press(p, w[0]); x = p.at(w[4], 0.5).x(); go(p, a, x, steps=20); let(p, x); QTest.qWait(300); n = k(); ok("... and one of them stands between other apps", n[:2] == ["{w1}", "{w3}"] and n.index("{w2}") == 4, n); p.fits("windows apart"); p.end()
p = Show(usual(), sorting=2); n = p.names(); a = press(p, p.tile("Firefox")); x = mid(p, n[-1]); go(p, a, x); let(p, x); QTest.qWait(300); ok("sorted by name: nothing can be moved, and nothing is written", p.names() == n and p.edited() == [], (p.names(), p.edited())); p.end()

# ---- two taskbars with the same pins: each has its own order
p = Show(usual()); p.js("root.guest = Qt.createQmlObject('import org.floppaos.tasks; Tasks { property var saved: []; onLaunchersEdited: l => saved = l }', root); root.guest.launchers = root.pins"); QTest.qWait(200)
two = lambda: list(p.js("(() => { const l = []; for (let i = 0; i < root.guest.count; i++) l.push(root.guest.at(i).name); return l })()")); mine = p.names(); ok("two taskbars", two() == mine, two())
p.js("root.guest.move(5, 0)"); p.js("root.guest.move(3, 1)"); want = two(); p.js("root.guest.moved()"); QTest.qWait(300); ok("moved on the second: it stays there", two() == want, (two(), want)); ok("... and the first one does not change", p.names() == mine, p.names())
a = press(p, p.tile("Firefox")); x = mid(p, "Floppa Files", 0.9); go(p, a, x); let(p, x); QTest.qWait(300); ok("moved on the first: the second does not change", two() == want and p.names()[:2] == ["Floppa Files", "Firefox"], (two(), p.names())); p.js("root.guest.destroy()"); QTest.qWait(50); p.end()

# ---- every kind of taskbar, by chance: what is seen at the end of a movement is what stays
random.seed(7)
for what, size, more in (("usual", (900, 54), {}), ("names", (1200, 54), {"names": True}), ("windows apart", (1500, 54), {"names": True, "group": False}), ("from the right", (900, 54), {"backwards": True}), ("two rows", (260, 84), {"rows": 2, "alwaysRows": True}), ("left side", (54, 600), {"edge": "left"}), ("narrow", (230, 54), {})):
    p = Show(usual(), w=size[0], h=size[1], **more); wrong = []; key = lambda: [t.property("key") for t in sorted(p.tiles(), key=lambda t: t.property("index"))]
    for turn in range(14):
        t = random.choice(p.tiles()); a = p.at(t); QTest.mousePress(p.v, LEFT, NONE, a); q = a
        for _ in range(random.randint(2, 6)):
            q = QPoint(random.randint(-20, size[0] + 20), random.randint(-20, size[1] + 20)); to(p, q.x(), q.y(), 6)
            if random.random() < 0.3: s = usual(); s["apps"].insert(3, app("gone", "Gone", "gone")); s["apps"][0]["count"] = random.randint(1, 50); (tmp / "state").write_text(json.dumps(s)); subprocess.run(["pkill", "-USR1", "-f", "test-core.py"])
        held = key(); let(p, q.x(), q.y()); QTest.qWait(190)
        if key() != held or p.js("view.dragging"): wrong.append((turn, held, key()))
    ok(f"by chance, {what}: what is seen at the end stays", not wrong, wrong[:2]); p.fits(f"by chance, {what}"); p.shot(f"chance-{what.replace(' ', '-')}"); p.end()

# ---- pulled up by more than the height of the taskbar, which happens easily in a hurry. The last one: a version that takes it for a file waits for ever
p = Show(usual()); a = press(p, p.tile("Firefox")); x = mid(p, "Terminal"); go(p, a, x, -70); ok("pulled up a little: it is still being moved", p.tile("Firefox").property("dragged")); let(p, x, -70); QTest.qWait(300); ok("... and stays where it was put", p.names()[:3] == ["Floppa Files", "Terminal", "Firefox"], p.names()); p.end()
end()
