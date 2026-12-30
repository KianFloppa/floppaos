# SPDX-License-Identifier: GPL-3.0-or-later
"""Is anything ever lost? Every kind of work on files, with the real parts (QML module, core, KIO) on folders of its own:
python3 test-work.py [folder with org/floppaos/desktop]. Needs PyQt6, a D-Bus session (dbus-run-session) and QT_QPA_PLATFORM=offscreen. FULL: a small disk that may be filled."""
import json, os, shutil, sys, tempfile, time
from pathlib import Path
H = Path(tempfile.mkdtemp()); os.environ.update(HOME=str(H), XDG_CONFIG_HOME=str(H / "c"), XDG_DATA_HOME=str(H / "share"), XDG_CACHE_HOME=str(H / "cache"))
D = Path(os.environ["DESK"]) if "DESK" in os.environ else H / "Desktop"; D.mkdir(exist_ok=True); (H / "c").mkdir(); (H / "c/user-dirs.dirs").write_text(f'XDG_DESKTOP_DIR="{D}"\n'); O = H / "elsewhere"; O.mkdir()
from PyQt6.QtCore import QEvent, QMimeData, QPointF, Qt, QUrl, QObject, QPoint, QByteArray
from PyQt6.QtGui import QDragEnterEvent, QDropEvent, QGuiApplication
from PyQt6.QtQml import QQmlComponent, QQmlExpression
from PyQt6.QtQuick import QQuickView
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QAbstractButton, QApplication, QDialog, QMenu
import ctypes; ctypes.CDLL("libKF6KIOWidgets.so.6")     # as in the taskbar, where it is there before our part: its helpers belong to the first thread
app = QApplication(["t"]); app.setQuitOnLastWindowClosed(False); v = QQuickView(); e = v.engine()
if len(sys.argv) > 1: e.addImportPath(sys.argv[1])
warn = []; e.warnings.connect(lambda l: warn.extend(x.toString() for x in l))
(H / "t.qml").write_text('''import QtQuick
import org.floppaos.desktop
Item { width: 1000; height: 800; property int wanted: -1; property alias d: i.desk; QtObject { id: any }
Icons { id: i; anchors.fill: parent; place: any; size: "1000x800"; settings: ({previews: false, sortMode: -1}); Connections { target: i.desk; function onRenameWanted(n) { wanted = n } } } }''')
v.setSource(QUrl.fromLocalFile(str(H / "t.qml"))); assert not v.errors(), [x.toString() for x in v.errors()]; v.resize(1000, 800); v.show(); R = v.rootObject()
def js(t):
    x = QQmlExpression(e.rootContext(), R, t); r, u = x.evaluate(); assert not x.hasError(), x.error().toString(); return r.toVariant() if hasattr(r, "toVariant") else r
def until(f, why, s=8):
    end = time.time() + s
    while time.time() < end:
        if f(): return
        QTest.qWait(20)
    raise SystemExit(f"FAIL {why}: {sorted(os.listdir(D))} wrong={js('d.wrong')!r} windows={[w.windowTitle() for w in dialogs()]} {warn[-3:]}")
def names(): return {js(f"d.data(d.index({n},0), 258)"): n for n in range(js("d.count"))}
def pick(*l): until(lambda: all(x in names() for x in l), f"{l} is shown"); js(f"d.select({[names()[x] for x in l]})")
def dialogs(): return [w for w in app.topLevelWidgets() if isinstance(w, QDialog) and w.isVisible()]
def press(*texts):
    until(dialogs, "it asks"); d = dialogs()[-1]; b = [x for x in d.findChildren(QAbstractButton) if x.isVisible()]
    for t in texts:
        for x in b:
            if t in x.text().replace("&", ""): x.click(); QTest.qWait(150); return
    raise SystemExit(f"FAIL no {texts} in {[x.text() for x in b]}")
def quiet(ms=500): QTest.qWait(ms); assert not dialogs(), dialogs()[0].windowTitle()
def bin(): p = H / "share/Trash/files"; return sorted(os.listdir(p)) if p.exists() else []
def ok(t): print("ok  ", t, flush=True)
def clip(files, cut=False):
    m = QMimeData(); m.setUrls([QUrl.fromLocalFile(str(f)) for f in files]); m.setData("application/x-kde-cutselection", QByteArray(b"1" if cut else b"0")); QGuiApplication.clipboard().setMimeData(m)
def drop(files, col, row, mod=Qt.KeyboardModifier.ControlModifier, own=None):
    m = QMimeData(); m.setUrls([QUrl.fromLocalFile(str(f)) for f in files]); w, h = R.property("d") and 1000 // js("d.want.cols"), 800 // js("d.want.rows"); p = QPointF(col * w + w / 2, row * h + 10)
    if own: m.setData("application/x-floppaos-desktop", QByteArray(json.dumps(own).encode()))
    a = Qt.DropAction.CopyAction | Qt.DropAction.MoveAction | Qt.DropAction.LinkAction; b = Qt.MouseButton.LeftButton
    app.sendEvent(v, QDragEnterEvent(p.toPoint(), a, m, b, mod)); x = QDropEvent(p, a, m, b, mod); app.sendEvent(v, x); QTest.qWait(50); drop.keep = m; return x
def cell(n): i = names()[n]; return js(f"d.data(d.index({i},0), 265)"), js(f"d.data(d.index({i},0), 266)")
until(lambda: js("d.cols") > 0, "the start")
ODD = ["line\nbreak.txt", 'quote"\'`$(x).txt', "100%25 #1?.txt", "-rf", "umläut 耳机.txt", "back\\slash", " space "]

if "DESK" in os.environ:        # a full disk
    (D / "keep.txt").write_text("keep"); big = O / "big.bin"; big.write_bytes(os.urandom(5_000_000)); until(lambda: js("d.count") == 1, "start")
    clip([big], True); js("d.paste(0,0)"); until(lambda: dialogs() or js("d.wrong"), "it says that the disk is full"); [d.reject() for d in dialogs()]; QTest.qWait(500); assert big.stat().st_size == 5_000_000 and (D / "keep.txt").read_text() == "keep"; ok("cut and paste onto a full disk: the file stays where it was")
    drop([big], 2, 2, Qt.KeyboardModifier.ShiftModifier); QTest.qWait(1200); [d.reject() for d in dialogs()]; QTest.qWait(300); assert big.stat().st_size == 5_000_000; ok("moved onto a full disk: the file stays where it was")
    (D / "fill").write_bytes(b"x" * (os.statvfs(D).f_bavail * os.statvfs(D).f_frsize)); pick("keep.txt"); js("d.rename(%d, 'kept.txt')" % names()["keep.txt"]); until(lambda: (D / "kept.txt").exists(), "renamed"); assert (D / "kept.txt").read_text() == "keep"; ok("renamed on a full disk")
    pick("kept.txt"); js("d.trash()"); QTest.qWait(1500); [d.reject() for d in dialogs()]; QTest.qWait(300); assert (D / "kept.txt").exists() and (D / "kept.txt").read_text() == "keep" or any(p.read_text() == "keep" for p in list(D.parent.rglob("*kept.txt*")) + list(H.rglob("kept.txt")) if "info" not in str(p)), "lost"; ok("trash on a full disk: still there, here or in the trash"); print("all good", flush=True); os._exit(0)

js("d.newFolder(3,2)"); until(lambda: (D / "New folder").is_dir() and js("wanted") >= 0, "a folder"); assert cell("New folder") == (3, 2), cell("New folder"); js("d.newFolder(3,3)"); until(lambda: len(os.listdir(D)) == 2, "one more"); js("d.newFile(4,2)"); until(lambda: (D / "New text file.txt").exists(), "a file"); quiet()
(D / "New text file.txt").write_text("mine"); js("d.newFile(4,3)"); until(lambda: len(os.listdir(D)) == 4, "a second file"); assert (D / "New text file.txt").read_text() == "mine"; ok("new folders and files get a free name")
os.symlink("/nowhere", D / "New folder 9"); n = names()["New text file.txt"]; js(f"d.rename({n}, 'New folder')"); assert "already" in js("d.wrong") and (D / "New text file.txt").read_text() == "mine"; js("d.wrong = ''"); until(lambda: "New folder 9" in names(), "link"); js(f"d.rename({names()['New text file.txt']}, 'New folder 9')"); assert "already" in js("d.wrong"); js("d.wrong=''")
for bad in ("", "..", "a/b"): js(f"d.rename({names()['New text file.txt']}, {bad!r})"); assert js("d.wrong"); js("d.wrong=''")
for x in ODD: js(f"d.rename({names()['New text file.txt']}, {json.dumps(x)})"); until(lambda: (D / x).exists() and x in names(), x); assert (D / x).read_text() == "mine"; js(f"d.rename({names()[x]}, 'New text file.txt')"); until(lambda: "New text file.txt" in names(), "back")
js("d.undo()"); until(lambda: (D / ODD[-1]).exists(), "undo"); quiet(); assert (D / ODD[-1]).read_text() == "mine"; ok("new names: odd ones, taken ones are refused, undone")
shutil.rmtree(D); D.mkdir(); QTest.qWait(300)
for x in ODD: (D / x).write_text(x)
pick(*ODD); js("d.copy(false)"); QTest.qWait(100); u = [x.toLocalFile() for x in QGuiApplication.clipboard().mimeData().urls()]; assert sorted(u) == sorted(str(D / x) for x in ODD), u
pick(*ODD); js("d.trash()"); until(lambda: not os.listdir(D), "all in the trash"); assert len(bin()) == len(ODD), bin(); quiet(); js("d.undo()"); until(lambda: len(os.listdir(D)) == len(ODD), "back from the trash"); assert all((D / x).read_text() == x for x in ODD); ok("odd names: copied, to the trash, and back with undo")
pick("-rf"); js("d.erase()"); press("Cancel"); quiet(); assert (D / "-rf").exists(); js("d.erase()"); press("Delete"); until(lambda: not (D / "-rf").exists(), "deleted"); assert len(os.listdir(D)) == len(ODD) - 1; ok("for good: only after a question, only that one")
T = O / "real"; T.mkdir(); (T / "in").write_text("in"); os.symlink(T, D / "link"); pick("link"); js("d.erase()"); press("Delete"); until(lambda: not os.path.lexists(D / "link"), "the link is gone"); assert (T / "in").read_text() == "in"; os.symlink(T, D / "link"); pick("link"); js("d.trash()"); until(lambda: not os.path.lexists(D / "link"), "the link in the trash"); assert (T / "in").exists(); ok("a link to a folder: the folder is not touched")
# names that are taken
(D / "a.txt").write_text("mine"); (O / "a.txt").write_text("other"); clip([O / "a.txt"]); js("d.paste(5,1)"); press("Skip", "Cancel"); quiet(); assert (D / "a.txt").read_text() == "mine"
clip([O / "a.txt"], True); js("d.paste(5,1)"); press("Cancel", "Skip"); quiet(); assert (D / "a.txt").read_text() == "mine" and (O / "a.txt").read_text() == "other"; ok("paste over a name that is taken: asks, and nothing is replaced")
(O / "b.txt").write_text("b"); clip([O / "b.txt"], True); js("d.paste(5,1)"); until(lambda: "b.txt" in names(), "moved here"); until(lambda: not (O / "b.txt").exists(), "gone there"); QTest.qWait(200); assert (D / "b.txt").read_text() == "b" and cell("b.txt") == (5, 1), cell("b.txt")
# dragging
(O / "c.txt").write_text("c"); drop([O / "c.txt"], 6, 3); until(lambda: "c.txt" in names(), "dropped"); QTest.qWait(200); assert (O / "c.txt").exists() and cell("c.txt") == (6, 3), cell("c.txt"); drop([O / "c.txt"], 6, 3); press("Skip", "Cancel"); assert (D / "c.txt").read_text() == "c"
(D / "box").mkdir(); until(lambda: "box" in names(), "box"); x, y = cell("box"); drop([D / "c.txt"], x, y, Qt.KeyboardModifier.ShiftModifier, own={"pid": os.getpid(), "view": js("0") or 1, "path": str(D), "col": 6, "row": 3, "keys": ["c.txt"]}); until(lambda: (D / "box/c.txt").exists(), "into the folder"); assert not (D / "c.txt").exists() and (D / "box/c.txt").read_text() == "c"
drop([D / "box"], x, y, Qt.KeyboardModifier.ShiftModifier); QTest.qWait(500); [d.reject() for d in dialogs()]; assert (D / "box/c.txt").read_text() == "c"; ok("dropped from elsewhere, into a folder, a folder onto itself")
before = {p.name: p.stat().st_ino for p in D.iterdir()}; a = cell("b.txt"); ev = drop([D / "b.txt"], a[0] + 1, a[1] + 1, Qt.KeyboardModifier.NoModifier, own={"pid": os.getpid(), "view": 1, "path": str(D), "col": a[0], "row": a[1], "keys": ["b.txt"]}); QTest.qWait(300); assert cell("b.txt") == (a[0] + 1, a[1] + 1), cell("b.txt"); assert ev.dropAction() == Qt.DropAction.IgnoreAction and before == {p.name: p.stat().st_ino for p in D.iterdir()}; quiet(); ok("our own icons are only put elsewhere, no file is touched")
drop([D / "b.txt"], 1, 4, Qt.KeyboardModifier.NoModifier); QTest.qWait(400); m = [w for w in app.topLevelWidgets() if isinstance(w, QMenu) and w.isVisible()]; print("     menu:", [x.text() for x in m[-1].actions()] if m else "none, same folder"); [w.close() for w in m]
open(os.fsencode(D) + b"/bad\xff", "w").write("bad"); pick("bad\ufffd"); js("d.trash()"); assert "cannot be read" in js("d.wrong"); js("d.wrong=''"); js("d.erase()"); assert js("d.wrong"); quiet(); js(f"d.rename({names()[chr(98)+'ad'+chr(0xfffd)]}, 'good')"); until(lambda: (D / "good").exists(), "good"); assert (D / "good").read_text() == "bad"; ok("a name that Qt cannot read: only renamed, never by mistake something else")
bad = [w for w in warn if "floppaos" in w or "Icons" in w or "Spot" in w]; assert not bad, bad[:5]; print("all good", flush=True); os._exit(0)
