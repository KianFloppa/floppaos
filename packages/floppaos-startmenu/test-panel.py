# SPDX-License-Identifier: GPL-3.0-or-later
"""The start menu without a screen: the real core with a pretend home, the real QML, and a hand that types and clicks. QT_QPA_PLATFORM=offscreen
python3 test-panel.py <folder for pictures> [core]. Needs PyQt6 with QML; ICONS=<folder of an icon theme> shows real icons."""
import json, os, subprocess, sys, tempfile, time
from pathlib import Path
out, core = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else "/usr/lib/floppaos/startmenu"
here = Path(__file__).resolve().parent; tmp = Path(tempfile.mkdtemp()); share = tmp / "share"; home = tmp / "home"
for d in ("applications", "floppaos/pages"): (share / d).mkdir(parents=True)
APPS = [("floppa-files", "Floppa Files", "File manager", "System;", "system-file-manager", "explorer"), ("floppa-browser", "Floppa Browser", "Web browser", "Network;", "internet-web-browser", "web"), ("floppa-terminal", "Floppa Terminal", "Terminal", "System;", "utilities-terminal", "console"),
        ("floppa-calculator", "Floppa Calculator", "Calculator", "Utility;", "accessories-calculator", "math"), ("systemsettings", "System Settings", "Everything about your PC", "Settings;", "preferences-system", ""), ("floppa-task-manager", "Task Manager", "What runs", "System;", "utilities-system-monitor", "kill"),
        ("steam", "Steam", "Games", "Game;Network;", "applications-games", ""), ("org.kde.konsole", "Konsole", "Terminal", "System;", "utilities-terminal", ""), ("vim", "Vim", "Text editor", "Utility;", "accessories-text-editor", ""), ("very", "An app with quite a long name that needs two rows", "x", "Office;", "x-office-document", "")]
def write(i, n, a, c, icon, k, more=""): (share / f"applications/{i}.desktop").write_text(f"[Desktop Entry]\nType=Application\nName={n}\nGenericName={a}\nCategories={c}\nIcon={icon}\nKeywords={k}\nExec={i}\n{more}")
for a in APPS: write(*a, more="Actions=new;\n[Desktop Action new]\nName=New window\n" if a[0] == "floppa-files" else "")
(share / "floppaos/pages/kcm_floppaos_taskbar.json").write_text(json.dumps({"KPlugin": {"Name": "Taskbar", "Description": "Size, place, clock", "Icon": "configure"}, "X-KDE-Keywords": "panel,clock"}))
(home / ".config").mkdir(parents=True); (home / "Videos").mkdir(); (home / ".local/share").mkdir(parents=True)
(home / ".config/kactivitymanagerd-statsrc").write_text("[Favorites-org.kde.plasma.kicker.favorites.instance-4-global]\nordering=applications:vim.desktop\n[Favorites-org.kde.plasma.kicker.favorites.instance-12-global]\nordering=applications:org.kde.konsole.desktop,applications:gone.desktop,preferred://browser,applications:systemsettings.desktop,applications:floppa-terminal.desktop\n")
(home / ".config/mimeapps.list").write_text("[Default Applications]\nx-scheme-handler/https=floppa-browser.desktop;\n")
files = [home / "Videos" / n for n in ("Finals clip 3.mp4", "Thumbnail new.png", "ideas for the next videos.txt", "song.wav", "a.zip", "b.pdf", "c.txt", "d.txt")]
for f in files: f.write_text("x")
from urllib.parse import quote
(home / ".local/share/recently-used.xbel").write_text("<xbel>" + "".join(f'<bookmark href="file://{quote(str(f))}" visited="2026-12-{30 - i:02}T00:00:00Z"></bookmark>' for i, f in enumerate(files)) + '<bookmark href="file:///gone.txt" visited="2026-12-31T00:00:00Z"></bookmark></xbel>')
(tmp / "busctl").write_text(f"#!/bin/sh\necho \"$@\" >> {tmp}/bus\n"); (tmp / "busctl").chmod(0o755)
(tmp / "into").write_text(f"#!/bin/sh\n[ \"$1\" = list ] && {{ cat {tmp}/can 2>/dev/null; exit 0; }}\necho \"into $1\" >> {tmp}/bus; exit $(cat {tmp}/fails 2>/dev/null || echo 0)\n"); (tmp / "into").chmod(0o755)
(tmp / "pkexec").write_text("#!/bin/sh\nexec \"$@\"\n"); (tmp / "pkexec").chmod(0o755); (tmp / "notify-send").write_text(f"#!/bin/sh\necho \"said $*\" >> {tmp}/bus\n"); (tmp / "notify-send").chmod(0o755)
os.environ.update(FLOPPAOS_RESTART_INTO=str(tmp / "into"), FLOPPAOS_PKEXEC=str(tmp / "pkexec"), FLOPPAOS_RESTART_NOTE=str(tmp / "due"), PATH=f"{tmp}:{os.environ['PATH']}")
env = {**os.environ, "HOME": str(home), "XDG_CONFIG_HOME": "", "XDG_DATA_HOME": "", "XDG_DATA_DIRS": str(share), "XDG_CONFIG_DIRS": str(tmp / "etc"), "LANG": "C", "LANGUAGE": "", "XDG_CURRENT_DESKTOP": "KDE", "FLOPPAOS_BUSCTL": str(tmp / "busctl"), "USER": "root"}
os.environ.setdefault("QT_QUICK_BACKEND", "software"); os.environ.setdefault("QT_QUICK_CONTROLS_STYLE", "Basic")
from PyQt6.QtCore import QObject, QPoint, QPointF, QProcess, QProcessEnvironment, Qt, QUrl, pyqtProperty, pyqtSignal, pyqtSlot
from PyQt6.QtGui import QColor
from PyQt6.QtQml import QQmlComponent
from PyQt6.QtQuick import QQuickView
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication
bad = []
def crash(*a): import traceback; traceback.print_exception(*a); sys.stdout.flush(); os._exit(2)
sys.excepthook = crash
def ok(what, yes, more=""): print("ok   " if yes else "FAIL ", what, "" if yes else more); yes or bad.append(what)

class Start(QObject):
    """What startmenu.cpp is: lines between the core and QML, and starting things"""
    stateChanged, said = pyqtSignal(), pyqtSignal("QVariantMap")
    def __init__(s):
        super().__init__(); s.s, s.did = {}, []
        s.p = QProcess(); e = QProcessEnvironment(); [e.insert(k, v) for k, v in env.items()]; s.p.setProcessEnvironment(e); s.p.setProcessChannelMode(QProcess.ProcessChannelMode.ForwardedErrorChannel); s.p.readyReadStandardOutput.connect(s.read); s.p.start(core); assert s.p.waitForStarted()
    def read(s):
        while s.p.canReadLine():
            o = json.loads(bytes(s.p.readLine()))
            if o["type"] == "state": s.s = o; s.stateChanged.emit()
            else: s.said.emit(o)
    state = pyqtProperty("QVariantMap", lambda s: s.s, notify=stateChanged)
    @pyqtSlot("QVariantList")
    def tell(s, what): s.p.write((json.dumps(what) + "\n").encode())
    @pyqtSlot("QVariantMap", str)
    def launch(s, w, a): s.did.append(("launch", w["id"] if w["kind"] in ("app", "page") else w.get("url") or w.get("text"), a)); w["kind"] == "app" and s.tell(["used", w["id"]])
    @pyqtSlot(str)
    def show(s, f): s.did.append(("show", f))
    @pyqtSlot(str)
    def settings(s, p): s.did.append(("settings", p))
    @pyqtSlot()
    def home(s): s.did.append(("home",))

app = QApplication(sys.argv[:1]); ui = here / "ui"
icons = os.environ.get("ICONS", "")
def items(i):
    for c in i.childItems(): yield c; yield from items(c)
v = QQuickView(); v.setColor(QColor("black")); v.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView); start = Start()
v.engine().warnings.connect(lambda l: [(bad.append(e.toString()), print("QML ", e.toString())) for e in l])
import glob
names = {}
for f in sorted(glob.glob(f"{icons}/**/*.svg", recursive=True), key=lambda f: ("/48/" in f, "/32/" in f, "/22/" in f)) if icons else []: names[Path(f).stem] = f
v.rootContext().setContextProperty("iconFiles", names)
LOOK = """import QtQuick
Look { u: 19; picture: Component { Item { property string source; readonly property string file: source.startsWith("/") ? source : iconFiles[source] ?? ""; Rectangle { anchors.fill: parent; visible: !parent.file; radius: 4; color: Qt.hsla((source.length * 37 % 100) / 100, 0.45, 0.5, 1) } Image { anchors.fill: parent; sourceSize: Qt.size(width * 2, height * 2); source: parent.file ? "file://" + parent.file : "" } } } }"""
c = QQmlComponent(v.engine()); c.setData(LOOK.encode(), QUrl.fromLocalFile(str(ui / "x.qml"))); look = c.create(); assert look, c.errorString(); look.setParent(v)
v.setInitialProperties({"start": start, "look": look}); v.setSource(QUrl.fromLocalFile(str(ui / "StartPanel.qml"))); assert not v.errors(), [e.toString() for e in v.errors()]
root = v.rootObject(); v.resize(int(root.implicitWidth()), int(root.implicitHeight())); v.show(); v.requestActivate()
root.implicitHeightChanged.connect(lambda: v.resize(int(root.implicitWidth()), int(root.implicitHeight())))   # as the applet does it
def again(): root.setProperty("open", False); QTest.qWait(40); root.setProperty("open", True); QTest.qWait(150)
menus, left = [], []; root.menuWanted.connect(lambda i, e: menus.append([x.toVariant() if hasattr(x, "toVariant") else x for x in (e.toVariant() if hasattr(e, "toVariant") else e)])); root.used.connect(lambda: left.append(1))
def wait(f, ms=3000):
    for _ in range(ms // 20):
        if f(): return True
        QTest.qWait(20)
    return False
def shown(text, kind="clicked()"): return [i for i in items(root) if i.isVisible() and (i.property("text") == text and i.metaObject().indexOfSignal("clicked()") >= 0 or i.metaObject().indexOfSignal("opened()") >= 0 and (i.property("what") or {}) and dict(i.property("what").toVariant() if hasattr(i.property("what"), "toVariant") else i.property("what")).get("name") == text)]
def at(i): p = i.mapToScene(QPointF(i.width() / 2, i.height() / 2)); return QPoint(int(p.x()), int(p.y()))
def click(text, button=Qt.MouseButton.LeftButton): l = shown(text); assert l, (text, "is not there"); QTest.mouseMove(v, at(l[0])); QTest.mouseClick(v, button, Qt.KeyboardModifier.NoModifier, at(l[0])); QTest.qWait(120)
def key(k): QTest.keyClick(v, k); QTest.qWait(60)
def type_(t): [QTest.keyClick(v, x) for x in t]; QTest.qWait(60)
def shot(n):
    QTest.qWait(100); v.grabWindow().save(f"{out}/start-{n}.png")
    for i in items(root):
        if i.isVisible() and i.width() > 0 and i.metaObject().indexOfProperty("text") >= 0 and i.property("text"): x = i.mapToScene(QPointF(0, 0)).x(); x >= -1 and x + i.width() <= v.width() + 1 or bad.append((n, i.property("text"), "is cut off"))
pins = lambda: [p["name"] for p in start.s.get("pins", [])]
hits = lambda: [(h["kind"], h["name"]) for h in (root.property("hits").toVariant() if hasattr(root.property("hits"), "toVariant") else root.property("hits"))]
start.tell(["set", {"id": 12, "pins": ["floppa-files.desktop"]}]); start.tell(["open"])
ok("the pins from before, ours in the place of Konsole, once", wait(lambda: pins() == ["Floppa Terminal", "Floppa Browser", "System Settings"]), pins())
ok("recent files that are still there", [r["name"] for r in start.s["recent"]][:2] == ["Finals clip 3.mp4", "Thumbnail new.png"] and len(start.s["recent"]) == 8, start.s["recent"])
ok("technical tools are not in the list", "Vim" not in [a["name"] for a in start.s["apps"]] and len(start.s["apps"]) == 9)
shot("first")
click("Floppa Browser"); ok("a click starts it, the menu closes", start.did == [("launch", "floppa-browser.desktop", "")] and left == [1], (start.did, left)); start.did.clear(); left.clear()
click("Floppa Browser", Qt.MouseButton.RightButton); texts = [e.get("text", "-") for e in menus[-1]]; ok("right click", texts == ["Open", "-", "Unpin from Start", "-", "Show its file", "Hide from All apps", "Uninstall"], texts)
type_("ter"); ok("typing searches", wait(lambda: hits()[:2] == [("app", "Floppa Terminal"), ("app", "Konsole")]), hits()); shot("search"); key(Qt.Key.Key_Return)
ok("Enter starts the best one", start.did == [("launch", "floppa-terminal.desktop", "")], start.did); start.did.clear(); key(Qt.Key.Key_Escape)
QTest.mouseMove(v, QPoint(200, 190)); QTest.qWait(50); type_("ter"); wait(lambda: hits()); QTest.mouseMove(v, QPoint(200, 190)); QTest.qWait(80); key(Qt.Key.Key_Return); ok("a mouse that lies still chooses nothing", start.did == [("launch", "floppa-terminal.desktop", "")], start.did); start.did.clear(); key(Qt.Key.Key_Escape)
type_("clock"); ok("a page of the settings", wait(lambda: ("page", "Taskbar") in hits()), hits()); key(Qt.Key.Key_Escape)
type_("finals"); ok("files by their name", wait(lambda: ("file", "Finals clip 3.mp4") in hits()), hits()); shot("files"); key(Qt.Key.Key_Escape)
type_("12*(3+4)"); ok("a sum", wait(lambda: hits()[:1] == [("sum", "84")]), hits()); shot("sum"); key(Qt.Key.Key_Return); ok("Enter copies it", start.did == [("launch", "84", "")], start.did); start.did.clear(); key(Qt.Key.Key_Escape)
type_("floppaos.pages.dev"); wait(lambda: hits()); key(Qt.Key.Key_Return); ok("a web page", start.did == [("launch", "https://floppaos.pages.dev", "")], start.did); start.did.clear(); key(Qt.Key.Key_Escape)
type_("calculater"); ok("with a slip", wait(lambda: hits()[:1] == [("app", "Floppa Calculator")]), hits()); key(Qt.Key.Key_Escape); ok("Escape empties the search first", root.property("find") == "" and not left[2:4][-1:] == [None])
key(Qt.Key.Key_Down); key(Qt.Key.Key_Right); key(Qt.Key.Key_Return); ok("arrow keys on the pins", start.did == [("launch", "floppa-browser.desktop", "")], start.did); start.did.clear()
click("All apps  \u203a"); shot("all"); ok("all apps", len(shown("Steam")) == 1); click("Games"); ok("only games", shown("Steam") and not shown("Floppa Files")); click("All")
click("Steam", Qt.MouseButton.RightButton); next(e for e in menus[-1] if e.get("text") == "Pin to Start"); start.tell(["pin", "steam.desktop", True]); ok("pin", wait(lambda: pins()[-1] == "Steam"), pins())
start.tell(["hide", "very.desktop", True]); ok("hide", wait(lambda: len(start.s["apps"]) == 8 and [h["id"] for h in start.s["hidden"]] == ["very.desktop"]))
key(Qt.Key.Key_Escape); ok("Escape goes back", root.property("page") == "")
i = shown("Steam")[0]; a, b = at(i), at(shown("Floppa Terminal")[0]); QTest.mousePress(v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, a)
for n in range(1, 11): QTest.mouseMove(v, QPoint(a.x() + (b.x() - a.x()) * n // 10, a.y() + (b.y() - a.y()) * n // 10)); QTest.qWait(25)
shot("drag"); QTest.mouseRelease(v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, b); ok("dragging moves a pin", wait(lambda: pins() == ["Steam", "Floppa Terminal", "Floppa Browser", "System Settings"]), pins()); ok("and starts nothing", not start.did, start.did)
write("newgame", "New game", "", "Game;", "x", ""); ok("a new app is there by itself", wait(lambda: any(a["name"] == "New game" for a in start.s["apps"])))
click("Show more  \u203a"); ok("all recent files", len(shown("d.txt")) == 1); click("Clear the list"); ok("the list is cleared", wait(lambda: not start.s["recent"]))
for n, w in (("Lock", "ScreenSaver Lock"), ("Sleep", "Suspend b true"), ("Restart", "promptReboot"), ("Shut down", "promptShutDown")):
    click(n); ok(n, wait(lambda: (tmp / "bus").exists() and w in (tmp / "bus").read_text().splitlines()[-1]), (tmp / "bus").exists() and (tmp / "bus").read_text())
click("System Settings") if False else None
kept = json.loads((home / ".config/floppaos/start.json").read_text()); ok("it is kept", kept["pins"][0] == "steam.desktop" and kept["hidden"] == ["very.desktop"] and kept["used"]["floppa-browser.desktop"] == 2, kept)
many = [f"many{n}" for n in range(300)]; t = time.time(); [write(m, f"Many {m}", "x", "Office;", "x", "") for m in many]; ok("300 apps come at once", wait(lambda: len(start.s["apps"]) == 309), len(start.s["apps"])); t = time.time(); type_("many29"); ok("the search is quick", wait(lambda: ("app", "Many many29") in hits()) and time.time() - t < 0.8, time.time() - t); key(Qt.Key.Key_Escape)
pid = start.p.processId(); mem = next(l.split()[1] for l in open(f"/proc/{pid}/smaps_rollup") if l.startswith("Pss:")); n = lambda: next(int(l.split()[1]) for l in open(f"/proc/{pid}/status") if l.startswith("volun")); start.tell(["close"]); QTest.qWait(200); a = n(); time.sleep(3); print(f"memory {int(mem) // 1024} MB with 309 apps, {n() - a} wake-ups in 3 s")
(tmp / "can").write_text("windows\nmenu\n"); (tmp / "due").write_text("linux\n"); again(); again()
bus = lambda: (tmp / "bus").read_text().splitlines(); due = "Restart: an update is waiting for it"
ok("an update waits: Restart says so", wait(lambda: len(shown(due)) == 1)); shot("restart"); click(due); texts = [e.get("text", "-") for e in menus[-1]]; ok("Restart asks where to", texts == ["Restart", "-", "Restart into Windows", "Restart to the boot menu"], texts)
for w in ("windows", "menu"):
    n = len(bus()); start.tell(["do", w]); ok(f"{w}: first the next start, then the restart", wait(lambda: len(bus()) >= n + 2) and bus()[n] == f"into {w}" and "logoutAndReboot" in bus()[n + 1], bus()[n:])
(tmp / "fails").write_text("1"); n = len(bus()); start.tell(["do", "windows"]); wait(lambda: len(bus()) >= n + 2); QTest.qWait(200); ok("when it can't be set: no restart, a word about it", len(bus()) == n + 2 and bus()[n + 1].startswith("said") and "Windows" in bus()[n + 1], bus()[n:])
again(); click("Your files"); ok("the house opens your files", start.did[-1:] == [("home",)], start.did)
full = 34 * 19; few = v.height(); ok("a few pins: only as high as they need", few < full * 0.75, few)
[start.tell(["pin", p["id"], False]) for p in list(start.s["pins"])]; wait(lambda: not pins()); again(); none = v.height(); ok("no pins: smaller still", none < few and none < full * 0.6, (none, few)); shot("empty")
root.setProperty("recents", False); QTest.qWait(80); ok("and without recent files", v.height() < none, v.height()); shot("empty-small")
type_("calc"); ok("searching makes it tall", wait(lambda: abs(v.height() - full) < 2), v.height()); key(Qt.Key.Key_Escape); ok("it stays tall until it closes", abs(v.height() - full) < 2, v.height()); again(); ok("then it is small again", v.height() < none, v.height())
start.p.closeWriteChannel(); ok("ends with the taskbar", start.p.waitForFinished(1000))
print(len(bad), "failed", bad[:5]); sys.stdout.flush(); os._exit(bool(bad))
