# SPDX-License-Identifier: GPL-3.0-or-later
"""The core of the taskbar with a pretend KWin, a D-Bus and a home of its own: python3 test.py <the program "tasks">.
Needs dbus-daemon and python-dbus. Nothing of the real desktop is touched. With a real KWin: test-kwin.py."""
import atexit, json, os, select, shutil, signal, socket, struct, subprocess, sys, tempfile, threading, time, zlib
from pathlib import Path
signal.signal(signal.SIGTERM, lambda *_: sys.exit(1))

program = str(Path(sys.argv[1]).resolve()); T = Path(tempfile.mkdtemp()); run = T / "run"; run.mkdir(mode=0o700); home = T / "home"; config = home / ".config"; data = home / ".local/share"; apps = data / "applications"
apps.mkdir(parents=True); config.mkdir()
def app(name, text): (apps / f"{name}.desktop").write_text(f"[Desktop Entry]\nType=Application\n{text}\n")
app("firefox", "Name=Firefox\nIcon=firefox\nExec=firefox %u\nActions=new-window;private;\n[Desktop Action new-window]\nName=New Window\nExec=firefox --new\n[Desktop Action private]\nName=Private\nName[de]=Privat\nIcon=x")
app("org.kde.dolphin", "Name=Dolphin\nIcon=system-file-manager\nExec=dolphin %u\nCategories=FileManager;\nMimeType=inode/directory;")
app("mail", "Name=Mail\nIcon=mail\nExec=mail")
app("Portal", "Name=Portal\nIcon=steam_icon_620\nExec=steam steam://rungameid/620")
(data / "user-places.xbel").write_text('<xbel><bookmark href="file:///home"><title>Home</title><info><metadata><bookmark:icon name="user-home"/></metadata></info></bookmark></xbel>')
def used(*l): (data / "x.tmp").write_text("<xbel>" + "".join(f'<bookmark href="file:///{n}" visited="{i}"><info><metadata><bookmark:applications><bookmark:application name="{a}" exec="\'{a} %u\'"/></bookmark:applications></metadata></info></bookmark>' for i, (n, a) in enumerate(l)) + "</xbel>"); (data / "x.tmp").rename(data / "recently-used.xbel")
used(("a.txt", "mail"), ("b.html", "firefox"))
(config / "mimeapps.list").write_text("[Default Applications]\nx-scheme-handler/http=firefox.desktop;\ninode/directory=org.kde.dolphin.desktop\n")
(config / "plasma-org.kde.plasma.desktop-appletsrc").write_text("[Containments][2]\nplugin=org.kde.panel\n[Containments][2][Applets][5]\nplugin=org.kde.plasma.icontasks\n[Containments][2][Applets][5][Configuration][General]\nlaunchers=preferred://browser,applications:gone.desktop,applications:mail.desktop\n")
lib = data / "Steam/steamapps"; lib.mkdir(parents=True); (lib / "libraryfolders.vdf").write_text(f'"libraryfolders"\n{{\n"0"\n{{\n"path"\t\t"{data}/Steam"\n}}\n}}\n'); (lib / "appmanifest_730.acf").write_text('"AppState"\n{\n\t"appid"\t"730"\n\t"name"\t\t"Counter-Strike 2"\n}\n')

env = {**{k: v for k, v in os.environ.items() if not k.startswith("XDG_")}, "HOME": str(home), "XDG_RUNTIME_DIR": str(run), "XDG_DATA_DIRS": str(T / "share"), "XDG_CONFIG_DIRS": str(T / "etc"), "XDG_CURRENT_DESKTOP": "KDE", "WAYLAND_DISPLAY": "way", "LANG": "de_DE.UTF-8", "LANGUAGE": "", "LC_ALL": ""}
bus = subprocess.Popen(["dbus-daemon", "--session", "--nofork", "--print-address"], stdout=subprocess.PIPE, text=True, env=env); env["DBUS_SESSION_BUS_ADDRESS"] = bus.stdout.readline().strip()
all_ = [bus]
@atexit.register
def end():
    for p in all_[::-1]: p.poll() is None and p.kill()
    shutil.rmtree(T, ignore_errors=True)

def text(t): b = t.encode() + b"\0"; return struct.pack("=I", len(b)) + b + b"\0" * (-len(b) % 4)
def png(w):
    part = lambda n, b: struct.pack(">I", len(b)) + n + b + struct.pack(">I", zlib.crc32(n + b))
    return b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", w, w, 8, 6, 0, 0, 0)) + part(b"IDAT", zlib.compress(b"\0" * (w * 4 + 1) * w)) + part(b"IEND", b"")

class KWin:
    """Says what it is told to say, and remembers what is asked of it"""
    def __init__(self, allow=True):
        self.allow, self.asked, self.windows, self.names, self.c, self.kind, self.icons = allow, [], {}, {}, None, {}, {}
        (run / "way").unlink(missing_ok=True); self.s = socket.socket(socket.AF_UNIX); self.s.bind(str(run / "way")); self.s.listen(); self.lock = threading.Lock(); threading.Thread(target=self.work, daemon=True).start()
    def say(self, who, code, *w):
        b = b"".join(text(x) if isinstance(x, str) else struct.pack("=i" if x < 0 else "=I", x) for x in w)
        with self.lock: self.c.sendall(struct.pack("=II", who, (len(b) + 8) << 16 | code) + b)
    def work(self):
        try: self.c, _ = self.s.accept()
        except OSError: return
        buf, files = b"", []
        while True:
            try: d, f, _, _ = socket.recv_fds(self.c, 65536, 16)
            except OSError: return
            if not d: return
            buf += d; files += f
            while len(buf) >= 8:
                who, x = struct.unpack("=II", buf[:8]); size, code = x >> 16, x & 0xffff
                if len(buf) < size: break
                b, buf = buf[8:size], buf[size:]; self.one(who, code, b, files)
    def one(self, who, code, b, files):
        u = lambda i: struct.unpack_from("=I", b, i)[0]; s = lambda i: b[i + 4:i + 3 + u(i)].decode(); k = self.kind.get(who)
        if who == 1 and code == 1:
            self.reg = u(0)
            for n, (name, v) in enumerate([("org_kde_plasma_window_management", 21)] * self.allow + [("org_kde_plasma_virtual_desktop_management", 4), ("wl_output", 4), ("wl_output", 4), ("zxdg_output_manager_v1", 3), ("org_kde_plasma_activation_feedback", 1), ("wl_seat", 9)]): self.say(self.reg, 0, n, name, v)
        elif who == 1: self.say(u(0), 0, 0); self.say(1, 1, u(0))
        elif who == self.reg:
            name = s(4); id = struct.unpack("=I", b[-4:])[0]; self.kind[id] = name
            if name == "wl_output": n = len([k for k in self.kind.values() if k == name]); self.say(id, 0, (n - 1) * 1920, 0); self.say(id, 1, 1, 1920, 1080, 60); self.say(id, 4, f"DP-{n}")
            if "feedback" in name: self.starts = id
            if "management" in name and "desktop" in name: self.desk = id; [self.say(id, 0, d, i) for i, d in enumerate(["one", "two"])]
            if "window" in name: self.man = id; [self.say(id, 4, 0, w) for w in self.windows]
        elif k == "org_kde_plasma_virtual_desktop_management" and code == 0:
            d = s(4); self.kind[u(0)] = "desk " + d; self.names[d] = u(0); self.say(u(0), 1, d.title()); d == "one" and self.say(u(0), 2)
        elif k == "org_kde_plasma_window_management" and code == 2:
            w = s(4); self.kind[u(0)] = "win " + w; self.names[w] = u(0); self.full(w)
        elif k and k.startswith("win ") and code == 8: f = files.pop(0); self.asked.append((k[4:], "icon")); os.write(f, self.icons.get(k[4:], b"")); os.close(f)
        elif k and k.startswith("win ") and code == 7: self.say(1, 1, who)
        elif k: self.asked.append((k.split(" ")[-1], code, *([u(0), u(4)] if len(b) == 8 and code == 0 else [s(0)] if len(b) > 4 else [u(0)] if b else [])))
    def full(self, w):
        x = self.windows[w]; o = self.names[w]
        self.say(o, 0, x.get("title", w)); self.say(o, 1, x["app"]); self.say(o, 2, x.get("flags", 0x700)); self.say(o, 10, x.get("pid", 0)); self.say(o, 8, x.get("x", 10), 10, 800, 600)
        for d in x.get("desktops", ["one"]): self.say(o, 11, d)
        if "parent" in x: self.say(o, 7, self.names[x["parent"]])
        if "icon" in x: self.icons[w] = x["icon"]; self.say(o, 9)
        self.say(o, 6)
    def open(self, w, **x): self.windows[w] = x; self.say(self.man, 4, 0, w)
    def shut(self, w): self.say(self.names.pop(w), 5); del self.windows[w]
    def title(self, w, t): self.say(self.names[w], 0, t)
    def flags(self, w, f): self.say(self.names[w], 2, f)
    def end(self): self.s.close(); self.c.shutdown(2); self.c.close()

def merge(old, new):
    """What the taskbar knows after a line: the first one is everything, the others have "part" and only what is different"""
    if "part" not in new: return new
    new = dict(new); apps = {a["key"]: a for a in old["apps"]}; order = new.pop("part"); order = [a["key"] for a in old["apps"]] if order is None else order
    for a in new.pop("apps"): x = apps[a["key"]] = {**apps.get(a["key"], {}), **a}; [x.pop(k) for k, v in a.items() if v is None]
    return {**old, **new, "apps": [apps[k] for k in order]}
class Core:
    def __init__(self, more={}): self.p = subprocess.Popen([program], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env={**env, **more}); all_.append(self.p); self.last, self.buf, self.lines, self.bytes = {}, b"", 0, 0
    def tell(self, *a): self.p.stdin.write(json.dumps(a).encode() + b"\n"); self.p.stdin.flush()
    def read(self, s):
        if not select.select([self.p.stdout], [], [], s)[0]: return False
        d = os.read(self.p.stdout.fileno(), 1 << 20); assert d, "it ended"; self.buf += d
        while b"\n" in self.buf: l, self.buf = self.buf.split(b"\n", 1); self.last = merge(self.last, json.loads(l)); self.lines += 1; self.bytes += len(l) + 1
        return True
    def until(self, f, what, s=5):
        end = time.monotonic() + s
        while time.monotonic() < end:
            try:
                v = f(self.last)
                if v: return v
            except (KeyError, IndexError, StopIteration): pass
            self.read(0.05)
        raise AssertionError((what, "did not happen", json.dumps(self.last)[:3000]))
    def quiet(self, s=0.4):
        end = time.monotonic() + s; n = self.lines
        while time.monotonic() < end: self.read(0.05)
        return self.lines - n
def a(s, id): return next(x for x in s["apps"] if x["id"] == id)
def ids(s): return [x["id"] for x in s["apps"]]
def asked(k, want, what):
    end = time.monotonic() + 3
    while time.monotonic() < end:
        if want in k.asked: return
        time.sleep(0.01)
    raise AssertionError((what, want, k.asked))
def ok(t): print("ok ", t, flush=True)

k = KWin(); k.windows["w1"] = dict(app="firefox", title="Page", flags=0x701); c = Core()
assert c.quiet(0.5) == 0; ok("says nothing before it is told what is pinned")
c.tell("set", {"pins": None}); s = c.until(lambda s: s["apps"][0]["windows"] and s, "the start")
assert ids(s) == ["firefox.desktop", "mail.desktop"] and s["pins"] == ["preferred://browser", "applications:gone.desktop", "applications:mail.desktop"] and s["wrong"] == "" and s["desktop"] == "one" and [d["name"] for d in s["desktops"]] == ["One", "Two"], s; ok("KDE's pins are taken over, one of a lost app is kept but not shown")
f = a(s, "firefox.desktop"); w = f["windows"][0]
assert f["pinned"] and not f["new"] and [x["name"] for x in f["actions"]] == ["New Window", "Privat"] and f["recent"] == [{"name": "b.html", "url": "file:///b.html"}] and w["active"] and w["canClose"] and w["screen"] == "DP-1" and w["title"] == "Page" and w["desktops"] == ["one"], f; ok("a window with its app, menu, last files, monitor")

k.open("w2", app="dolphin", x=2500); k.open("w3", app="steam_app_620"); k.open("w4", app="steam_app_730"); k.open("w5", app="firefox", desktops=["two"])
s = c.until(lambda s: len(a(s, "firefox.desktop")["windows"]) == 2 and a(s, "steam://rungameid/730") and s, "more windows")
assert ids(s) == ["firefox.desktop", "mail.desktop", "org.kde.dolphin.desktop", "Portal.desktop", "steam://rungameid/730"] and a(s, "steam://rungameid/730")["name"] == "Counter-Strike 2" and a(s, "org.kde.dolphin.desktop")["places"][0]["icon"] == "user-home" and a(s, "org.kde.dolphin.desktop")["windows"][0]["screen"] == "DP-2"; ok("Steam's games by their number and their name, places of the file manager, order")
k.open("w6", app="strange.exe", icon=b"xx" + png(16) + b"yy" + png(128)); s = c.until(lambda s: a(s, "window:strange.exe")["icon"] and s, "an icon"); i = a(s, "window:strange.exe")
assert i["name"] == "strange" and Path(i["icon"]).read_bytes() == png(128) and i["icon"].startswith(str(run / "floppaos-tasks")) and i["launcher"] == ""; ok("the picture of a window nobody knows")
k.open("d1", app="firefox", parent="w5", flags=0x781); s = c.until(lambda s: a(s, "firefox.desktop")["urgent"] and s, "attention"); w = {w["id"]: w for w in a(s, "firefox.desktop")["windows"]}
assert "d1" not in w and w["w5"]["attention"] and not w["w1"]["attention"]; c.tell("activate", "w5"); asked(k, ("d1", 0, 1, 1), "the dialog"); ok("a dialog belongs to its window")
k.shut("d1"); k.shut("w6"); c.until(lambda s: "window:strange.exe" not in ids(s) and not a(s, "firefox.desktop")["urgent"], "gone"); assert not Path(i["icon"]).exists(); ok("closed windows leave nothing behind")

for order, want in [(("minimize", "w1"), ("w1", 0, 2, 2)), (("toggle", "w1"), ("w1", 0, 2, 2)), (("toggle", "w2"), ("w2", 0, 1, 1)), (("maximize", "w1"), ("w1", 0, 4, 4)), (("close", "w1"), ("w1", 4)), (("above", "w1"), ("w1", 0, 16, 16)), (("below", "w1"), ("w1", 0, 32, 32)), (("fullscreen", "w1"), ("w1", 0, 8, 8)),
    (("border", "w1"), ("w1", 0, 0x80000, 0x80000)), (("move", "w1"), ("w1", 5)), (("resize", "w1"), ("w1", 6)), (("desktop", "w1", "two"), ("w1", 9, "two")), (("desktop", "w1", "two"), ("w1", 11, "one")), (("desktop", "w1", "new"), ("w1", 10)), (("desktop+", "w2", "two"), ("w2", 9, "two")), (("show-desktop", "two"), ("two", 0))]:
    k.asked.clear(); c.tell(*order); asked(k, want, order)
k.asked.clear(); c.tell("desktop", "w1", "nothing"); c.tell("activate", "nobody"); c.tell("rubbish"); c.p.stdin.write(b"{no\n[]\n[1]\n"); c.p.stdin.flush(); c.tell("desktop", "w1", "all"); asked(k, ("w1", 11, "one"), "all"); assert len(k.asked) == 1, k.asked; ok("everything that can be done with a window, and rubbish is ignored")
c.tell("set", {"minimize": False}); c.tell("toggle", "w1"); c.tell("close", "w1"); k.asked.clear(); asked(k, ("w1", 4), "close"); assert ("w1", 0, 2, 2) not in k.asked; ok("a click does not minimize when that is not wanted")

p = subprocess.Popen(["sleep", "100"]); k.open("w7", app="x", pid=p.pid); c.until(lambda s: a(s, "window:x"), "x"); c.tell("kill", "w7"); assert p.wait(3) == -9; k.shut("w7"); ok("kill")

k.say(k.starts, 0, 0xff000001); k.say(0xff000001, 0, "mail"); c.until(lambda s: a(s, "mail.desktop").get("starting"), "it starts"); k.say(0xff000001, 1); c.until(lambda s: "starting" not in a(s, "mail.desktop"), "it has started"); ok("an app that is being started")
c.tell("pin", "org.kde.dolphin.desktop"); s = c.until(lambda s: a(s, "org.kde.dolphin.desktop")["pinned"] and s, "pin"); assert s["pins"][-1] == "applications:org.kde.dolphin.desktop"
c.tell("order", ["org.kde.dolphin.desktop", "mail.desktop", "firefox.desktop", "steam://rungameid/730", "Portal.desktop"]); s = c.until(lambda s: ids(s)[0] == "org.kde.dolphin.desktop" and s, "order")
assert ids(s) == ["org.kde.dolphin.desktop", "mail.desktop", "firefox.desktop", "steam://rungameid/730", "Portal.desktop"] and s["pins"] == ["applications:org.kde.dolphin.desktop", "applications:mail.desktop", "preferred://browser", "applications:gone.desktop"], s["pins"]
c.tell("unpin", "mail.desktop"); c.until(lambda s: "mail.desktop" not in ids(s), "unpin"); c.tell("pin", "file://" + str(apps / "mail.desktop")); s = c.until(lambda s: a(s, "mail.desktop") and s, "a dropped file"); assert s["pins"][-1] == "applications:mail.desktop"; ok("pin, unpin, order, a file that was dropped")
app("gone", "Name=Back\nExec=gone"); c.until(lambda s: a(s, "gone.desktop")["name"] == "Back", "an app that was installed"); (apps / "gone.desktop").unlink(); c.until(lambda s: "gone.desktop" not in ids(s), "an app that was removed"); ok("apps come and go")
used(("a.txt", "mail"), ("new.html", "firefox"), ("b.html", "firefox")); c.until(lambda s: [r["name"] for r in a(s, "firefox.desktop")["recent"]] == ["b.html", "new.html"], "last files"); c.tell("forget", "firefox.desktop"); c.until(lambda s: not a(s, "firefox.desktop")["recent"] and a(s, "mail.desktop")["recent"], "forget"); ok("last files")

c.tell("set", {"group": False}); s = c.until(lambda s: len(ids(s)) == 6 and s, "not grouped"); assert len({x["key"] for x in s["apps"]}) == 6 and all(len(x["windows"]) < 2 for x in s["apps"]); c.tell("set", {"group": True, "desk": True}); c.until(lambda s: [w["id"] for w in a(s, "firefox.desktop")["windows"]] == ["w1"], "this desktop"); c.tell("set", {"desk": False, "here": "DP-2"}); s = c.until(lambda s: "Portal.desktop" not in ids(s) and s, "this monitor"); assert not a(s, "firefox.desktop")["windows"] and a(s, "org.kde.dolphin.desktop")["windows"]; c.tell("set", {"here": ""}); c.until(lambda s: a(s, "Portal.desktop"), "all"); ok("grouping, only this desktop, only this monitor")

import dbus, dbus.lowlevel
def badge(b, app, **v):
    m = dbus.lowlevel.SignalMessage("/x", "com.canonical.Unity.LauncherEntry", "Update"); m.append("application://" + app, {n.replace("_", "-"): x for n, x in v.items()}, signature="sa{sv}"); b.send_message(m); b.flush()
b = dbus.bus.BusConnection(env["DBUS_SESSION_BUS_ADDRESS"]); badge(b, "mail.desktop", count=dbus.Int64(5), count_visible=True, progress=0.254, progress_visible=True, urgent=True)
s = c.until(lambda s: a(s, "mail.desktop").get("count") == 5 and s, "a number"); assert a(s, "mail.desktop")["progress"] == 0.25 and a(s, "mail.desktop")["urgent"]; badge(b, "mail.desktop", progress=0.2541); assert c.quiet() == 0
(config / "plasmanotifyrc").write_text("[Applications][mail]\nShowBadges=false\n"); c.until(lambda s: "count" not in a(s, "mail.desktop"), "no badges"); (config / "plasmanotifyrc").write_text("[Badges]\nInTaskManager=true\n"); c.until(lambda s: "count" in a(s, "mail.desktop"), "badges again")
soon = time.localtime(time.time() + 3); (config / "plasmanotifyrc").write_text(f"[DoNotDisturb]\nUntil={','.join(map(str, soon[:6]))}\n"); c.until(lambda s: "count" not in a(s, "mail.desktop"), "do not disturb"); c.until(lambda s: "count" in a(s, "mail.desktop"), "its end", 8)
badge(b, "mail.desktop", count_visible=False, progress_visible=False); s = c.until(lambda s: "count" not in a(s, "mail.desktop") and s, "switched off"); assert "progress" not in a(s, "mail.desktop"); b.close(); c.until(lambda s: not a(s, "mail.desktop")["urgent"], "the app ended"); ok("numbers, progress, do not disturb, an app that ends")

n = c.lines; start = time.monotonic()
for i in range(3000): k.title("w3", f"Portal {i} FPS"); time.sleep(0.0005)
took = time.monotonic() - start; c.until(lambda s: a(s, "Portal.desktop")["windows"][0]["title"] == "Portal 2999 FPS", "the last title"); assert c.lines - n <= took * 4 + 3, (c.lines - n, took); ok(f"3000 titles in {took:.1f} s became {c.lines - n} lines")
n = c.lines; [k.flags("w3", 0x700 | i % 2) for i in range(2000)]; k.flags("w3", 0x702); c.until(lambda s: a(s, "Portal.desktop")["windows"][0]["minimized"], "the last state"); ok(f"2000 states became {c.lines - n} lines")
t = []
for i in range(50): time.sleep(0.03); start = time.monotonic(); k.flags("w3", 0x700 | i % 2); c.until(lambda s: a(s, "Portal.desktop")["windows"][0]["active"] == bool(i % 2), "a state"); t.append((time.monotonic() - start) * 1000)
b = c.bytes; k.title("w3", "short"); c.until(lambda s: a(s, "Portal.desktop")["windows"][0]["title"] == "short", "a title"); assert c.quiet(0.3) == 0 and c.bytes - b < 900, c.bytes - b; n = c.lines; k.flags("w3", 0x700); k.say(k.names["w3"], 8, 20, 10, 800, 600); k.title("w3", "short"); c.quiet(0.4); n = c.lines; k.flags("w3", 0x700); k.say(k.names["w3"], 1, "steam_app_620"); k.say(k.names["w3"], 8, 30, 10, 800, 600); assert c.quiet() == 0; ok(f"only what is different is said: {c.bytes - b} bytes for a title; and nothing when nothing is")
print(f"     from KWin's word to our line: middle {sorted(t)[25]:.1f} ms, longest {max(t):.1f} ms")

# the taskbar does not read for a while: no hanging, and then the newest state
for i in range(300): k.flags("w3", 0x700 | i % 2); k.title("w3", "x" * 2000 + str(i)); time.sleep(0.005)
k.title("w3", "end"); c.until(lambda s: a(s, "Portal.desktop")["windows"][0]["title"] == "end", "after a pause"); ok("a taskbar that is busy")

before = c.last; k.end(); n = c.lines; assert c.quiet(1) == 0; k2 = KWin(); k2.windows = {"n1": dict(app="firefox", title="Again")}; s = c.until(lambda s: len(ids(s)) == 3 and a(s, "firefox.desktop")["windows"][0]["title"] == "Again" and s, "a new KWin"); assert s["wrong"] == "" and s["pins"] == before["pins"]; ok("KWin starts again: the taskbar stays, then the new windows")
k2.end(); (run / "way").unlink(missing_ok=True); s = c.until(lambda s: s["wrong"] and s, "no KWin", 6); assert ids(s) and not any(x["windows"] for x in s["apps"]); k3 = KWin(allow=False); s = c.until(lambda s: "does not show" in s["wrong"] and s, "not allowed", 8); assert ids(s); ok("no KWin, and one that does not trust us: the pins stay and it says why")
k3.end(); (run / "way").unlink(missing_ok=True); deaf = socket.socket(socket.AF_UNIX); deaf.bind(str(run / "way")); deaf.listen(); c.until(lambda s: "does not answer" in s["wrong"], "a KWin that hangs", 12); c.tell("pin", "org.kde.dolphin.desktop"); c.tell("unpin", "mail.desktop"); c.until(lambda s: "mail.desktop" not in ids(s), "still works"); ok("a KWin that hangs does not stop us")
c.p.stdin.close(); assert c.p.wait(3) == 0 and not list((run / "floppaos-tasks").glob("*")); ok("ends with the taskbar")
print("everything as it should be")
