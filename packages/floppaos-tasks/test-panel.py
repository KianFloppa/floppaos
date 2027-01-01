# SPDX-License-Identifier: GPL-3.0-or-later
"""The taskbar without a screen: the real list and QML (ui/, installed or in QML_IMPORT_PATH) with a pretend core (test-core.py), and a mouse that
clicks through it: python3 test-panel.py <folder for pictures>. Moving apps: test-move.py."""
from test_base import *

p = Show(usual()); t = p.told()
ok("the first line: all pins, also of an app that is not there", t[0][0] == "set" and t[0][1]["pins"] == PINS and t[0][1]["group"] is True, t)
ok("the apps in their order, a pin without a window too", p.names() == ["Firefox", "Floppa Files", "Terminal", "Gone", "A game", "Music"], p.names())
ok("only windows of this desktop", p.tile("Music").property("open") == 1); p.fits("icons"); p.shot("icons")
p.click(p.tile("Terminal")); t = p.told(); ok("a click shows a window", t == [["toggle", "{w4}"]] and p.wait(lambda: p.tile("Terminal").property("active")), t)
p.click(p.tile("Terminal")); ok("the next click minimizes it", p.told() == [["toggle", "{w4}"]] and p.wait(lambda: p.tile("Terminal").property("minimized")))
p.js("view.againMinimizes = false"); p.click(p.tile("Terminal")); p.click(p.tile("Terminal")); ok("the setting: a click never minimizes", [t[0] for t in p.told()] == ["activate"] * 2); p.js("view.againMinimizes = true")
p.said(); p.click(p.tile("Firefox")); s = p.said(); ok("several windows: the preview, at once", ["preview", 0, True] in s and p.told() == [], s)
p.click(p.tile("Firefox"), m=CTRL); t = p.told(); ok("with Ctrl: the window that was used last", t == [["activate", "{w1}"]], t)
p.click(p.tile("Firefox"), m=CTRL); t = p.told(); ok("and then the next one", t == [["activate", "{w2}"]], t)
p.click(p.tile("Floppa Files")); ok("a pinned app starts, and says so", p.tile("Floppa Files").property("starting") and p.wait(lambda: "files" in ran()), ran())
p.click(p.tile("Terminal"), MIDDLE); ok("middle click: a new window", p.wait(lambda: "terminal" in ran()), ran())
for does, want in ((0, []), (3, [["minimize", "{w5}"]]), (1, [["close", "{w5}"]])): p.told(); p.js(f"view.middleDoes = {does}"); p.click(p.tile("A game"), MIDDLE); t = p.told(); ok(f"middle click, setting {does}", t == want, t)
QTest.qWait(200); ok("a closed app that is not pinned goes", "A game" not in p.names(), p.names()); p.fits("after closing")
p.said(); p.click(p.tile("Terminal"), Qt.MouseButton.RightButton); ok("right click: the menu", ["menu", 2, ""] in p.said())
p.js("view.wheelDoes = 3"); p.told(); p.wheel(p.tile("Music"), 120); t = p.told(); ok("wheel: louder", t == [["volume", "{w6}", 5]], t)
p.js("view.wheelDoes = 1"); p.wheel(p.tile("Music"), -120); t = p.told(); ok("wheel: next window, minimized ones left out", len(t) == 1 and t[0][0] == "activate" and t[0][1] != "{w3}", t)
p.js("view.wheelDoes = 0"); p.wheel(p.tile("Music"), -120); ok("wheel off: nothing", p.told() == [])
ear = next(i for i in items(p.tile("Music")) if i.inherits("QQuickMouseArea") and i.isVisible() and i.width() < 30); p.click(ear); t = p.told(); ok("the sign for the sound turns it off", t == [["mute", "{w6}", True]] and p.wait(lambda: p.tile("Music").property("sound") == 2), t)

t = json.loads(p.js("root.texts(0, '')")); print("     ", t); want = ["New private window", "Open new window", "Minimize", "Maximize", "Unpin from taskbar", "Close all 3 windows", "Kill"]; ok("menu of an app with windows", [x for x in t if x in want] == want)
t = json.loads(p.js("root.texts(1, '')")); print("     ", t); ok("menu of a pinned app: recent files, no Close", t[:2] == ["# Recent files", "a & b.txt"] and "Open" in t and not any("Close" in x or "Kill" in x for x in t))
t = p.choose("Terminal", "More/Keep above others"); ok("menu: keep above", t == [["above", "{w4}"]], t)
t = p.choose("Terminal", "Move to desktop/Desktop 2"); ok("menu: another desktop", t == [["desktop", "{w4}", "d2"]] and p.wait(lambda: p.tile("Terminal").property("open") == 0), t)
t = p.choose("Firefox", "Close all 3 windows"); ok("menu: close all", t == [["close", f"{{w{i}}}"] for i in (1, 2, 3)], t)
p.choose("Firefox", "New private window"); ok("menu: an action of the app", True) if p.js("root.choose(0, 'New private window')") == "" and p.wait(lambda: "firefox-action" in ran()) else ok("menu: an action of the app", False, ran())
p.choose("Music", "Pin to taskbar"); e = p.edited(); ok("pin: into the settings, nothing lost", sorted(e) == sorted(PINS + ["applications:music.desktop"]), e)
p.choose("Floppa Files", "Unpin from taskbar"); e = p.edited(); ok("unpin", "applications:files.desktop" not in e and "applications:gone.desktop" in e, e)
def drop(p, tile, url):
    m = QMimeData(); m.setUrls([QUrl(url)]); at = p.at(tile); a = Qt.DropAction.CopyAction
    qt.sendEvent(p.v, QDragEnterEvent(at, a, m, LEFT, NONE)); qt.sendEvent(p.v, QDropEvent(QPointF(at), a, m, LEFT, NONE)); QTest.qWait(200)
drop(p, p.tile("Terminal"), "file:///tmp/dropped.txt"); ok("a dropped file opens with the app", p.wait(lambda: "dropped.txt" in ran()), ran())
drop(p, p.tile("Terminal"), f"file://{apps_dir}/new.desktop"); e = p.edited(); ok("a dropped app is pinned there", "applications:new.desktop" in e and e.index("applications:new.desktop") < e.index("applications:terminal.desktop"), e)
before = p.names(); p.told(); p.js("list.tell(['die'])"); QTest.qWait(150); ok("the core ends: the icons stay", p.names() == before); ok("it is started again and told the pins", p.wait(lambda: any(x[0] == "set" for x in p.told()))); p.end()

p = Show(usual()); a, b = p.at(p.tile("Terminal")), p.at(p.tile("Firefox"), fx=0.2)
QTest.mouseMove(p.v, a); QTest.mousePress(p.v, LEFT, NONE, a)
for k in range(1, 11): QTest.mouseMove(p.v, a + (b - a) * k / 10); QTest.qWait(25)
p.shot("drag"); QTest.mouseRelease(p.v, LEFT, NONE, b); QTest.qWait(300); e = p.edited(); t = p.told()
ok("drag to the front, kept in the settings", p.names()[0] == "Terminal" and e[:1] == ["applications:terminal.desktop"] and "applications:gone.desktop" in e, (p.names(), e)); ok("the core hears the order", any(x[0] == "order" and x[1][0] == "terminal.desktop" for x in t), t); ok("no click after a drag", not any(x[0] in ("toggle", "activate") for x in t), t); p.fits("after a drag"); p.end()

p = Show(usual()); x = [(t, t.x()) for t in p.tiles()]; s = usual(); s["apps"].insert(3, app("gone", "Gone", "gone"))
for a in s["apps"][:4]: a["pinned"] = True
s["apps"][5]["windows"][0]["title"] = "Another song"; (tmp / "state").write_text(json.dumps(s)); subprocess.run(["pkill", "-USR1", "-f", "test-core.py"]); QTest.qWait(300)
ok("a new title does not build the taskbar again", [t for t, _ in x] == p.tiles() and [t.x() for t in p.tiles()] == [b for _, b in x] and p.tiles()[5].property("title") == "Another song", [t.property("title") for t in p.tiles()]); p.end()

p = Show(usual(), names=True); p.fits("names"); p.shot("names"); p.end()
p = Show(usual(), names=True, group=False, w=1500); ok("every window on its own", len(p.tiles()) == 8, p.names()); p.fits("names, apart"); p.shot("names-apart"); p.js("list.group = true; list.room = 20"); QTest.qWait(200); ok("together only when full: apart", len(p.tiles()) == 8, p.names()); p.js("list.room = 7"); QTest.qWait(200); ok("... and together", len(p.tiles()) == 6, p.names()); p.end()
many = state(*[app(f"a{i}", f"App {i}", ["internet-web-browser", "system-file-manager", "utilities-terminal"][i % 3], win(f"Window {i}")) for i in range(40)])
for h, more in ((40, {}), (54, {}), (84, {}), (84, {"rows": 2}), (54, {"backwards": True}), (54, {"names": True})): p = Show(many, h=h, pins=[], **more); p.fits(f"40 apps, height {h}, {more}"); p.shot(f"many-{h}-{'-'.join(more)}"); p.end()
for h in (40, 68, 84): p = Show(usual(), h=h); p.fits(f"height {h}"); p.shot(f"height-{h}"); p.end()
for r in (0, 3): p = Show(usual(), room=r); p.fits(f"room {r}"); p.shot(f"room-{r}"); p.end()
for edge in ("left", "right"): p = Show(usual(), w=54, h=600, edge=edge); p.fits(edge); p.shot(edge); p.end()
p = Show(usual(), w=220, h=500, edge="left", names=True); p.fits("left with names"); p.shot("left-names"); p.end()
p = Show(usual(), edge="top"); p.fits("top"); p.shot("top"); p.end()

VIEW = 'import QtQuick\nimport org.floppaos.tasks\nRectangle { color: "#101012"; property alias view: view; property int dones: 0; property alias tasks: view.tasks; property alias look: view.look; property alias tile: view.tile; Preview { id: view; anchors.fill: parent; onDone: parent.dones++ } }'
class View(Show):
    def __init__(self, base, name, **k):
        v = self.v = QQuickView(); v.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView)
        c = self.c = QQmlComponent(base.v.engine()); c.setData(VIEW.encode(), QUrl("file:///view.qml")); assert not c.errors(), c.errorString()
        self.root = c.createWithInitialProperties({"tasks": base.root.property("tasks"), "look": base.root.property("look"), "tile": base.tile(name)}); assert self.root, c.errorString()
        self.bar = self.view = self.root.property("view"); base.root.setProperty("guest", self.view); base.js("root.guest.tasks = list")
        for a, b in k.items(): self.view.setProperty(a, b)
        v.setContent(QUrl("file:///view.qml"), c, self.root); size = lambda: (int(self.view.implicitWidth()), int(self.view.implicitHeight())); self.open(v, *size()); QTest.qWait(150); self.open(v, *size())
    def cards(self): return sorted([i for i in items(self.view) if i.metaObject().indexOfSignal("unwanted()") >= 0], key=lambda c: (c.y(), c.x()))
p = Show(usual()); p.told(); two = lambda: p.js("(() => { const l = []; for (let i = 0; i < root.guest.count; i++) l.push(root.guest.at(i).name); return l })()")
p.js("root.guest = Qt.createQmlObject('import org.floppaos.tasks; Tasks { launchers: [\\'applications:new.desktop\\', \\'applications:terminal.desktop\\'] }', root)"); mine = p.names()
ok("a second taskbar has its own pins, in its own order", p.wait(lambda: list(two())[:2] == ["New", "Terminal"] and "Gone" not in two() and "Floppa Files" not in two()), list(two())); QTest.qWait(200); ok("and the first one keeps its own", p.names() == mine, p.names())
t = p.told(); ok("the core knows the pins of both", t and t[-1][0] == "set" and t[-1][1]["pins"] == PINS + ["applications:new.desktop"], t); p.js("root.guest.destroy()"); ok("the second one goes", p.wait(lambda: any(x[0] == "set" and x[1]["pins"] == PINS for x in p.told()))); p.end()
p = Show(usual()); q = View(p, "Firefox"); ok("a card for every window", len(q.cards()) == 3); q.shot("preview"); p.told()
q.click(q.cards()[1]); t = p.told(); ok("a click on a card: that window, and the preview goes", t == [["activate", "{w2}"]] and q.root.property("dones") == 1, t)
q.click(next(i for i in items(q.cards()[2]) if has(i, "sign"))); t = p.told(); ok("its X closes it", t == [["close", "{w3}"]] and q.wait(lambda: len(q.cards()) == 2), t); q.end(); p.end(); p = Show(usual())
q = View(p, "Music"); q.shot("preview-music"); p.told(); s = next(i for i in items(q.view) if i.metaObject().indexOfSignal("moved()") >= 0); q.click(s, fx=0.25); t = p.told(); ok("the slider", t and all(x[0] == "volume" for x in t) and -45 < sum(x[2] for x in t) < -25, t); q.end()
q = View(p, "Gone"); ok("no window: only the name", not [c for c in q.cards() if c.isVisible()]); q.shot("preview-name"); q.end()
q = View(p, "Firefox", upright=True); q.shot("preview-side"); q.end(); q = View(p, "Firefox", films=False); q.shot("preview-list"); q.end()
q = View(p, "Firefox", widest=500); ok("too many for the screen: only names", not q.view.property("pictures")); q.end(); p.end()
end()
