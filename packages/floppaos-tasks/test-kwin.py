# SPDX-License-Identifier: GPL-3.0-or-later
"""The core of the taskbar with a real KWin without a screen and real windows, and what it costs: python3 test-kwin.py <the program "tasks">.
Needs kwin, python-pyqt6, xorg-xwayland, xorg-xmessage, dbus. Run it as a user (not root), nothing of the real desktop is touched."""
import atexit, json, os, select, shutil, signal, subprocess, sys, tempfile, time
from pathlib import Path
if sys.argv[1] == "window":       # a window: what it is called, and what it is told
    from PyQt6.QtCore import QSocketNotifier, Qt, QTimer
    from PyQt6.QtGui import QColor, QGuiApplication, QIcon, QPixmap
    from PyQt6.QtWidgets import QApplication, QDialog, QWidget
    a = QApplication([sys.argv[2]]); QGuiApplication.setDesktopFileName(sys.argv[2]); w = QWidget(); w.setWindowTitle(sys.argv[3]); w.resize(400, 300); more = []
    if "icon" in sys.argv[4:]: p = QPixmap(128, 128); p.fill(QColor("red")); w.setWindowIcon(QIcon(p))
    w.show(); n = QSocketNotifier(0, QSocketNotifier.Type.Read)
    def told(*_):
        l = sys.stdin.readline().split(" ", 1)
        if not l[0]: a.quit()
        elif l[0].strip() == "title": w.setWindowTitle(l[1].strip())
        elif l[0].strip() == "dialog": d = QDialog(w); d.setWindowTitle("Dialog"); d.setModal(True); d.show(); more.append(d)
        elif l[0].strip() == "undialog": more.pop().close()
        elif l[0].strip() == "fast":     # a game that writes its frames into its title
            t = QTimer(w); i = [0]
            def step(): i[0] += 1; w.setWindowTitle(f"{i[0]} FPS"); i[0] >= 2000 and (t.stop(), w.setWindowTitle("done"))
            t.timeout.connect(step); t.start(1); more.append(t)
    n.activated.connect(told); a.exec(); sys.exit()

program = str(Path(sys.argv[1]).resolve()); T = Path(tempfile.mkdtemp()); run = T / "run"; run.mkdir(mode=0o700); home = T / "home"; apps = home / ".local/share/applications"; apps.mkdir(parents=True)
for n in ["one", "two", "three"]: (apps / f"org.test.{n}.desktop").write_text(f"[Desktop Entry]\nType=Application\nName={n.title()}\nIcon={n}\nExec={n}\n")
# KWin shows its windows only to programs whose .desktop file says so
(apps / "org.floppaos.tasks.desktop").write_text((Path(__file__).parent / "core/org.floppaos.tasks.desktop").read_text().replace("/usr/lib/floppaos/tasks", program))
env = {**os.environ, "HOME": str(home), "XDG_RUNTIME_DIR": str(run), "XDG_CONFIG_HOME": "", "XDG_DATA_HOME": "", "XDG_DATA_DIRS": "/usr/share", "LANG": "C.UTF-8", "QT_QPA_PLATFORM": "", "XDG_CURRENT_DESKTOP": "KDE", "KDE_FULL_SESSION": "true"}
for k in ["WAYLAND_DISPLAY", "DISPLAY", "KWIN_WAYLAND_NO_PERMISSION_CHECKS"]: env.pop(k, None)
all_ = []
@atexit.register
def end():
    for p in all_[::-1]:
        if p.poll() is None: p.terminate()
        try: p.wait(3)
        except subprocess.TimeoutExpired: p.kill()
    shutil.rmtree(T, ignore_errors=True)
def start(*a, **k): p = subprocess.Popen(a, env=k.pop("env", env), stderr=open(T / "err", "a"), **k); all_.append(p); return p
bus = start("dbus-daemon", "--session", "--nofork", "--print-address", stdout=subprocess.PIPE, text=True); env["DBUS_SESSION_BUS_ADDRESS"] = bus.stdout.readline().strip()
def there(f, what, s=20):
    end = time.monotonic() + s
    while time.monotonic() < end:
        v = f()
        if v: return v
        time.sleep(0.02)
    raise AssertionError((what, (T / "err").read_text()[-2000:]))
def kwin():
    k = start("kwin_wayland", "--virtual", "--no-lockscreen", "--no-global-shortcuts", "--xwayland", "--socket", "way", "--output-count", "2", stdout=subprocess.DEVNULL); there(lambda: (run / "way").exists(), "KWin"); return k
k = kwin(); env["WAYLAND_DISPLAY"] = "way"; wenv = {**env, "QT_QPA_PLATFORM": "wayland"}
def window(*a): return start(sys.executable, __file__, "window", *a, env=wenv, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, text=True)
def tell(w, t): w.stdin.write(t + "\n"); w.stdin.flush()

def merge(old, new):
    """What the taskbar knows after a line: the first one is everything, the others have "part" and only what is different"""
    if "part" not in new: return new
    new = dict(new); apps = {a["key"]: a for a in old["apps"]}; order = new.pop("part"); order = [a["key"] for a in old["apps"]] if order is None else order
    for a in new.pop("apps"): x = apps[a["key"]] = {**apps.get(a["key"], {}), **a}; [x.pop(k) for k, v in a.items() if v is None]
    return {**old, **new, "apps": [apps[k] for k in order]}
class Core:
    def __init__(s): s.t = time.monotonic(); s.p = start(program, stdin=subprocess.PIPE, stdout=subprocess.PIPE); s.last, s.buf, s.lines = {}, b"", 0
    def tell(s, *a): s.p.stdin.write(json.dumps(a).encode() + b"\n"); s.p.stdin.flush()
    def read(s, t):
        if not select.select([s.p.stdout], [], [], t)[0]: return
        d = os.read(s.p.stdout.fileno(), 1 << 20); assert d, "it ended"; s.buf += d
        while b"\n" in s.buf: l, s.buf = s.buf.split(b"\n", 1); s.last = merge(s.last, json.loads(l)); s.lines += 1
    def until(s, f, what, t=20):
        end = time.monotonic() + t
        while time.monotonic() < end:
            try:
                v = f(s.last)
                if v: return v
            except (KeyError, IndexError, StopIteration): pass
            s.read(0.05)
        raise AssertionError((what, "did not happen", json.dumps(s.last)[:3000], (T / "err").read_text()[-2000:]))
    def quiet(s, t):
        n, end = s.lines, time.monotonic() + t
        while time.monotonic() < end: s.read(0.1)
        return s.lines - n
def a(s, id): return next(x for x in s["apps"] if x["id"] == id)
def w(s, id, n=0): return a(s, f"org.test.{id}.desktop")["windows"][n]
def ok(t): print("ok ", t, flush=True)
def cost(p):
    m = {l.split(":")[0]: int(l.split()[1]) for l in Path(f"/proc/{p.pid}/smaps_rollup").read_text().splitlines()[1:] if "kB" in l}
    s = Path(f"/proc/{p.pid}/stat").read_text().rsplit(")")[1].split(); c = {l.split(":")[0]: int(l.split()[1]) for l in Path(f"/proc/{p.pid}/status").read_text().splitlines() if "ctxt" in l}
    return m, (int(s[11]) + int(s[12])) * 1000 // os.sysconf("SC_CLK_TCK"), sum(c.values())

# KWin needs a while itself: the first core only waits for it
one = window("org.test.one", "First"); c = Core(); c.tell("set", {"pins": []}); c.until(lambda s: s["wrong"] == "" and w(s, "one"), "KWin is up", 60); c.p.stdin.close(); c.p.wait(3); c = Core(); c.tell("set", {"pins": ["applications:org.test.two.desktop"]}); s = c.until(lambda s: s, "the first line"); first = time.monotonic() - c.t; assert s["wrong"] == "", s
s = c.until(lambda s: w(s, "one")["title"] == "First" and w(s, "one")["active"] and w(s, "one")["ready"] and s, "a window"); m = cost(c.p); print(f"MEASURED the start took {m[1]} ms of CPU"); x = w(s, "one"); assert x["pid"] == one.pid and x["canClose"] and x["screen"].startswith("Virtual") and len(s["screens"]) == 2 and s["desktop"] == s["desktops"][0]["id"], s; ok(f"a real window; the first line came {first * 1000:.0f} ms after the start")
two = window("org.test.two", "Second"); s = c.until(lambda s: w(s, "two")["active"] and not w(s, "one")["active"] and s, "the second"); assert s["apps"][0]["pinned"]
id1, id2 = w(s, "one")["id"], w(s, "two")["id"]
c.tell("toggle", id1); c.until(lambda s: w(s, "one")["active"], "activate"); c.tell("toggle", id1); c.until(lambda s: w(s, "one")["minimized"], "minimize"); c.tell("toggle", id1); c.until(lambda s: w(s, "one")["active"] and not w(s, "one")["minimized"], "back"); ok("click: to the front, away, back")
for what, key in [("maximize", "maximized"), ("fullscreen", "fullscreen"), ("above", "above"), ("below", "below"), ("border", "border"), ("capture", "hidden")]:
    was = w(c.last, "one")[key]; can = {"border": "canBorder"}.get(what)
    if can and not w(c.last, "one")[can]: print("     this window cannot:", what); continue
    c.tell(what, id1); c.until(lambda s: w(s, "one")[key] != was, what); c.tell(what, id1); c.until(lambda s: w(s, "one")[key] == was, what + " back")
ok("maximize, full screen, above, below, frame, recordings")
tell(one, "dialog"); time.sleep(1); s = c.until(lambda s: w(s, "one")["active"] and s, "a dialog"); assert len(a(s, "org.test.one.desktop")["windows"]) == 1; c.tell("toggle", id2); c.until(lambda s: w(s, "two")["active"], "the other"); c.tell("toggle", id1); c.until(lambda s: w(s, "one")["active"], "through its dialog"); tell(one, "undialog"); ok("a dialog counts for its window")
c.tell("desktop", id1, "new"); s = c.until(lambda s: len(s["desktops"]) == 2 and s, "a new desktop"); d1, d2 = [d["id"] for d in s["desktops"]]; c.until(lambda s: w(s, "one")["desktops"] == [d2], "on it"); c.tell("show-desktop", d2); c.until(lambda s: s["desktop"] == d2, "it is shown"); c.tell("show-desktop", d1); c.until(lambda s: s["desktop"] == d1, "the first again"); c.tell("desktop+", id1, d1); c.until(lambda s: set(w(s, "one")["desktops"]) == {d1, d2}, "both"); c.tell("desktop", id1, "all"); c.until(lambda s: w(s, "one")["allDesktops"], "all"); c.tell("desktop", id1, d1); c.until(lambda s: w(s, "one")["desktops"] == [d1], "one"); ok("desktops: new, both, all, one")
other = next(m["name"] for m in s["screens"] if m["name"] != w(s, "one")["screen"]); c.tell("screen", id1, other); c.until(lambda s: w(s, "one")["screen"] == other, "the other monitor"); ok("to the other monitor")
three = window("strange.window", "Strange", "icon"); s = c.until(lambda s: a(s, "window:strange.window")["icon"] and s, "its icon"); print("     icon of a Wayland window without an app:", a(s, "window:strange.window")["icon"])
display = there(lambda: next((p.name[1:] for p in Path("/tmp/.X11-unix").glob("X*") if p.stat().st_uid == os.getuid()), None), "Xwayland"); auth = next(run.glob("xauth*"), None)
xq = start(sys.executable, __file__, "window", "xstrange", "X11", "icon", env={**env, "QT_QPA_PLATFORM": "xcb", "DISPLAY": ":" + display, "XAUTHORITY": str(auth or "")}, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, text=True)
try: s = c.until(lambda s: next(x for x in s["apps"] if any(v["title"] == "X11" for v in x["windows"]))["icon"] and s, "an X11 window", 40)
except AssertionError:
    if "Xwayland" in subprocess.run(["ps", "-eo", "comm"], capture_output=True, text=True).stdout: raise
    s = None; print("--   X11 windows: KWin does not start Xwayland in this container, so not tested here (dualboot/test/fd-test-run.sh does)")
if s:
    x = next(x for x in s["apps"] if any(v["title"] == "X11" for v in x["windows"])); print("     an X11 window:", x["id"], x["icon"], x["windows"][0]["pid"] == xq.pid); assert x["icon"].startswith("/") and Path(x["icon"]).read_bytes()[:4] == b"\x89PNG"; ok("the pictures of windows without an app")

t = []
for i in range(40):
    to, name = (id2, "two") if i % 2 == 0 else (id1, "one"); time.sleep(0.05); b = time.monotonic(); c.tell("activate", to); c.until(lambda s: w(s, name)["active"], "active"); t.append((time.monotonic() - b) * 1000)
print(f"MEASURED a click until the line that says so (KWin's part is in it): middle {sorted(t)[20]:.1f} ms, longest {max(t):.1f} ms")
m0 = cost(c.p); n = c.lines; b = time.monotonic(); tell(two, "fast"); c.until(lambda s: w(s, "two")["title"] == "done", "2000 titles", 60); m1 = cost(c.p); print(f"MEASURED 2000 new titles in {time.monotonic() - b:.1f} s: {c.lines - n} lines, {m1[1] - m0[1]} ms of CPU")
c.quiet(2); m0 = cost(c.p); assert c.quiet(20) == 0; m1 = cost(c.p); print(f"MEASURED 20 s of nothing: {m1[1] - m0[1]} ms of CPU, woken up {m1[2] - m0[2]} times; memory {m1[0]['Pss']} kB (PSS), {m1[0]['Private_Dirty'] + m1[0]['Private_Clean']} kB its own, {m1[0]['Rss']} kB (RSS)"); assert m1[2] - m0[2] <= 1
c.tell("close", id2); c.until(lambda s: not a(s, "org.test.two.desktop")["windows"], "close"); assert two.wait(5) == 0; c.tell("kill", id1); c.until(lambda s: "org.test.one.desktop" not in [x["id"] for x in s["apps"]], "kill"); assert one.wait(5) == -9; ok("close and kill")

k.kill(); k.wait(); (run / "way").unlink(missing_ok=True); (run / "way.lock").unlink(missing_ok=True); time.sleep(0.5); k = kwin(); four = window("org.test.three", "After"); b = time.monotonic(); s = c.until(lambda s: w(s, "three")["title"] == "After" and s, "after KWin's restart"); assert s["wrong"] == "" and s["apps"][0]["id"] == "org.test.two.desktop"; ok(f"KWin was killed and started again: windows are back")
c.p.stdin.close(); assert c.p.wait(5) == 0; print("everything as it should be")
