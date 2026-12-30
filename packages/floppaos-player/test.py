#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""The core of the media player with pretend players on a D-Bus of its own: python3 test.py <the program "player">
Needs python-dbus and python-gobject; with mpv and its MPRIS script it tries a real player too."""
import http.server, json, os, shutil, struct, subprocess, sys, tempfile, threading, time, zlib
if "INSIDE" not in os.environ:
    os.environ["INSIDE"] = "1"; os.execvp("dbus-run-session", ["dbus-run-session", "--", sys.executable, *sys.argv])
import dbus, dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib
DBusGMainLoop(set_as_default=True)
ROOT, PLAYER, PROPS = "org.mpris.MediaPlayer2", "org.mpris.MediaPlayer2.Player", "org.freedesktop.DBus.Properties"
T = tempfile.mkdtemp(); run = os.environ["XDG_RUNTIME_DIR"] = T + "/run"; os.makedirs(run, 0o700); os.environ["XDG_DATA_HOME"] = T + "/data"; os.environ["XDG_CONFIG_HOME"] = T + "/config"
os.makedirs(T + "/data/applications"); os.makedirs(T + "/config"); open(T + "/data/applications/pretend.desktop", "w").write("[Desktop Entry]\nName=Pretend\nIcon=pretend-icon\n"); open(T + "/config/plasmaparc", "w").write("[General]\nVolumeStep=10\n")
loop = GLib.MainContext.default(); bad = 0

def png(w, h, color=(200, 60, 20)):
    part = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
    return b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + part(b"IDAT", zlib.compress((b"\0" + bytes(color) * w) * h)) + part(b"IEND", b"")

class Pretend(dbus.service.Object):
    def __init__(self, name, **more):
        self.bus = dbus.bus.BusConnection(dbus.bus.BUS_SESSION); self.bus.set_exit_on_disconnect(False); self.name = dbus.service.BusName(f"{ROOT}.{name}", self.bus); self.told = []; self.asked = 0; self.pos = 0
        self.p = {"Identity": name.title(), "DesktopEntry": "pretend", "CanRaise": True, "CanQuit": True, "PlaybackStatus": "Playing", "LoopStatus": "None", "Shuffle": False, "Rate": 1.0, "MinimumRate": 0.5, "MaximumRate": 2.0, "Volume": 0.5,
            "Metadata": song("First"), "CanControl": True, "CanSeek": True, "CanGoNext": True, "CanGoPrevious": True, "CanPlay": True, "CanPause": True, **more}
        super().__init__(self.bus, "/org/mpris/MediaPlayer2")
    def sig(self, d): return dbus.Dictionary(d, signature="sv")
    @dbus.service.method(PROPS, in_signature="s", out_signature="a{sv}")
    def GetAll(self, i): root = ("Identity", "DesktopEntry", "CanRaise", "CanQuit"); return self.sig({**{k: v for k, v in self.p.items() if (k in root) == (i == ROOT)}, **({} if i == ROOT else {"Position": dbus.Int64(self.pos)})})
    @dbus.service.method(PROPS, in_signature="ss", out_signature="v")
    def Get(self, i, k): self.asked += 1; return dbus.Int64(self.pos) if k == "Position" else self.p[k]
    @dbus.service.method(PROPS, in_signature="ssv")
    def Set(self, i, k, v): self.told.append((k, v)); self.change(**{k: v})
    @dbus.service.signal(PROPS, signature="sa{sv}as")
    def PropertiesChanged(self, i, d, l): pass
    @dbus.service.signal(PLAYER, signature="x")
    def Seeked(self, p): pass
    def change(self, **k): self.p.update(k); self.PropertiesChanged(PLAYER, self.sig(k), dbus.Array([], signature="s"))
    @dbus.service.method(PLAYER, in_signature="ox")
    def SetPosition(self, t, p): self.told.append(("SetPosition", str(t), int(p))); self.pos = int(p); self.Seeked(p)
    @dbus.service.method(PLAYER, in_signature="x")
    def Seek(self, p): self.told.append(("Seek", int(p)))
    def did(self, what, **k): self.told.append(what); k and self.change(**k)
    @dbus.service.method(PLAYER)
    def Play(self): self.did("Play", PlaybackStatus="Playing")
    @dbus.service.method(PLAYER)
    def Pause(self): self.did("Pause", PlaybackStatus="Paused")
    @dbus.service.method(PLAYER)
    def PlayPause(self): self.did("PlayPause")
    @dbus.service.method(PLAYER)
    def Stop(self): self.did("Stop")
    @dbus.service.method(PLAYER)
    def Next(self): self.did("Next")
    @dbus.service.method(PLAYER)
    def Previous(self): self.did("Previous")
    @dbus.service.method(ROOT)
    def Raise(self): self.did("Raise")
    @dbus.service.method(ROOT)
    def Quit(self): self.did("Quit")
    def leave(self): self.remove_from_connection(); del self.name; self.bus.close()
def song(title, track="/track/1", length=200, art="", **k):
    return dbus.Dictionary({"mpris:trackid": dbus.ObjectPath(track) if track.startswith("/") else track, "mpris:length": dbus.Int64(length * 1000000), "xesam:title": title, "xesam:artist": dbus.Array(["Someone"], signature="s"), "xesam:album": "An album", **({"mpris:artUrl": art} if art else {}), **k}, signature="sv")

class Core:
    def __init__(self):
        self.p = subprocess.Popen([sys.argv[1]], stdin=subprocess.PIPE, stdout=subprocess.PIPE); self.lines = []
        threading.Thread(target=lambda: [self.lines.append((time.time(), json.loads(l))) for l in self.p.stdout], daemon=True).start()
    def say(self, *a, wait=0.25): self.p.stdin.write(json.dumps(a).encode() + b"\n"); self.p.stdin.flush(); spin(wait)
    s = property(lambda s: s.lines[-1][1]); now = property(lambda s: s.s["now"])
def spin(t):
    end = time.time() + t
    while time.time() < end: loop.iteration(False) or time.sleep(0.004)
def is_(what, a, b):
    global bad
    if a == b: print("ok", what)
    else: bad = 1; print("FAIL", what, ":", a, "instead of", b)
def until(f, t=6):
    end = time.time() + t
    while time.time() < end:
        try:
            if f(): return True
        except (KeyError, TypeError, IndexError): pass
        spin(0.03)
    return False

began = time.time(); c = Core(); until(lambda: c.s)
print(f"   the first answer after {(c.lines[0][0] - began) * 1000:.0f} ms")
is_("nobody is there", (c.s["ready"], c.s["players"], c.now), (True, [], None))
one = Pretend("one"); spin(0.4)
is_("a player comes", (c.s["key"], c.now["name"], c.now["icon"], c.now["title"], c.now["artist"], c.now["album"], c.now["length"], c.now["volume"], c.now["loop"], c.now["shuffle"]), ("one", "One", "pretend-icon", "First", "Someone", "An album", 200000, 50, "none", False))
is_("what can be done", sorted(k for k, v in c.now["can"].items() if v), sorted(["play", "pause", "stop", "next", "previous", "seek", "raise", "quit"]))
n, asked = len(c.lines), one.asked; spin(2.5); is_("silent while it plays", (len(c.lines), one.asked), (n, asked))
for i in range(20): one.change(Position=dbus.Int64(2600000 + i * 1000))
spin(0.2); is_("a player that says every moment where it is wakes nobody", len(c.lines), n)
for w, name in (("next", "Next"), ("previous", "Previous"), ("raise", "Raise"), ("stop", "Stop"), ("pause", "Pause"), ("play", "Play"), ("toggle", "Pause"), ("toggle", "Play"), ("quit", "Quit")): c.say(w, wait=0.12); is_(w, one.told[-1], name)
c.say("seek", 42000); is_("seeks", one.told[-1], ("SetPosition", "/track/1", 42000000)); one.pos = 42000000
c.say("open"); is_("where it is when somebody looks", 41900 < c.now["position"] < 42900, True)
c.say("skip", 5000); is_("5 seconds on", one.told[-1][0] == "Seek" and abs(one.told[-1][1] - 5000000) < 200000, True)
one.Seeked(dbus.Int64(100000000)); spin(0.2); is_("the player jumps", 99900 < c.now["position"] < 100500, True)
c.say("seek", 9e12); is_("not over the end", one.told[-1][-1], 200000000)
c.say("shuffle", True); is_("shuffle", (one.told[-1], c.now["shuffle"]), (("Shuffle", True), True))
for w, k in (("playlist", "Playlist"), ("track", "Track"), ("none", "None")): c.say("loop", w); is_("repeat: " + w, (one.told[-1], c.now["loop"]), (("LoopStatus", k), w))
c.say("rate", 1.5); is_("faster", (float(one.told[-1][1]), c.now["rate"]), (1.5, 1.5)); c.say("rate", 1)

class Osd(dbus.service.Object):
    said = []
    @dbus.service.method("org.kde.osdService", in_signature="iss")
    def mediaPlayerVolumeChanged(self, percent, name, icon): self.said.append([str(percent), str(name), str(icon)])
osd = dbus.bus.BusConnection(dbus.bus.BUS_SESSION); name = dbus.service.BusName("org.kde.plasmashell", osd); Osd(osd, "/org/kde/osdService")
c.say("wheel", 1, wait=0); c.say("wheel", 1); is_("the wheel: KDE's step, and its bar on the screen", ([round(float(v[1]), 2) for v in one.told if v[0] == "Volume"][-2:], Osd.said[-1:]), ([0.6, 0.7], [["70", "One", "pretend-icon"]]))
c.say("volume", 400); is_("never over 100 %", float(one.told[-1][1]), 1.0); is_("the slider needs no bar", len(Osd.said), 2)
one.change(CanControl=False); spin(0.2); k = len(one.told); c.say("next"); c.say("volume", 10); is_("one that cannot be controlled is left alone", (len(one.told), any(v for x, v in c.now["can"].items() if x not in ("raise", "quit"))), (k, False)); one.change(CanControl=True)

# strange words and numbers
one.change(Metadata=song("Bad\n\u202eguy\x07 <img src='http://x/y'>", track="spotify:track:1", length=-5, **{"xesam:artist": "Alone"})); spin(0.3); is_("words are one plain line", (c.now["title"], c.now["artist"], c.now["length"], c.now["can"]["seek"]), ("Bad guy <img src='http://x/y'>", "Alone", 0, False))
one.change(Metadata=song("S", track="spotify:track:1")); spin(0.3); c.say("seek", 30000); is_("a song without a proper number is still found", one.told[-1][0], "Seek")
one.change(Metadata=dbus.Int32(4), Volume="loud", PlaybackStatus=dbus.Boolean(True)); spin(0.3); is_("rubbish does no harm", (c.now["title"], c.now["volume"], c.now["status"]), ("", None, "stopped"))
one.change(Volume=0.5, PlaybackStatus="Playing")

# covers
open(T + "/a b.png", "wb").write(png(900, 600)); open(T + "/tiny.png", "wb").write(png(16, 16)); open(T + "/text.png", "w").write("no picture")
class Web(http.server.BaseHTTPRequestHandler):
    seen = []
    def log_message(self, *a): pass
    def do_GET(self):
        self.seen.append((self.path, dict(self.headers)))
        if self.path == "/away": self.send_response(302); self.send_header("Location", "file:///etc/passwd"); self.end_headers(); return
        b = b"x" * (13 << 20) if self.path == "/big" else png(300, 300, (10, 90, 200)); self.send_response(200); self.end_headers()
        try: self.wfile.write(b)
        except OSError: pass
web = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Web); threading.Thread(target=web.serve_forever, daemon=True).start(); at = f"http://127.0.0.1:{web.server_port}"
os.environ["no_proxy"] = "127.0.0.1"
def cover(url, k=[0]): k[0] += 1; one.change(Metadata=song(f"Song {k[0]}", art=url)); spin(0.15); until(lambda: not c.now["coming"], 12); v = c.now["cover"]; return v and (v["width"], v["height"], os.path.dirname(v["file"]) == run + "/floppaos-player", open(v["file"], "rb").read(2) == b"\xff\xd8")
good = lambda w, h: (w, h, True, True)
is_("a cover from a file, made small", cover(f"file://{T}/a%20b.png"), good(512, 341))
is_("one that is in the words themselves", cover("data:image/png;base64," + __import__("base64").b64encode(png(120, 120)).decode()), good(120, 120))
is_("one from the internet", cover(at + "/c.png?x=1"), good(300, 300)); k = len(Web.seen); is_("only loaded once", (cover(at + "/c.png?x=1"), len(Web.seen)), (good(300, 300), k)); is_("nothing about us goes out", [h for h in Web.seen[0][1] if h not in ("Host", "User-Agent", "Accept")], [])
for w, u in (("the small sign of a page", f"file://{T}/tiny.png"), ("no picture", f"file://{T}/text.png"), ("not there", "file:///nowhere.png"), ("a device", "file:///dev/zero"), ("too big", at + "/big"), ("sent away to a file", at + "/away"), ("another protocol", "ftp://127.0.0.1/a.png"), ("an address with a trick", "-o/tmp/x"), ("none", "")): is_("no cover: " + w, cover(u), None)
for i in range(16): open(f"{T}/{i}.png", "wb").write(png(60 + i, 60)); cover(f"file://{T}/{i}.png")
is_("only a few are kept", len(os.listdir(run + "/floppaos-player")), 12)
open(T + "/same.png", "wb").write(png(100, 100)); a = cover(f"file://{T}/same.png"); time.sleep(0.02); open(T + "/same.png", "wb").write(png(140, 100)); is_("a player that always uses the same file", (a, cover(f"file://{T}/same.png")), (good(100, 100), good(140, 100)))
c.say("close"); k = len(Web.seen); one.change(Metadata=song("Unseen", art=at + "/unseen.png")); spin(0.6); is_("nobody looks: no cover is loaded", (len(Web.seen), c.now["title"]), (k, "Unseen")); c.say("open"); until(lambda: c.now["cover"] and c.now["cover"]["width"] == 300); is_("now somebody does", len(Web.seen), k + 1)

# several
two = Pretend("two", PlaybackStatus="Paused", Metadata=song("Second")); spin(0.4); is_("the one that plays stays", ([p["key"] for p in c.s["players"]], c.s["key"], c.s["picked"]), (["one", "two"], "one", False))
one.change(PlaybackStatus="Paused"); spin(0.2); is_("also when it pauses", c.s["key"], "one"); two.change(PlaybackStatus="Playing"); spin(0.2); is_("until another one plays", c.s["key"], "two")
c.say("pick", "one"); is_("chosen by hand", (c.s["key"], c.s["picked"], c.now["title"]), ("one", True, "Unseen")); c.say("toggle"); is_("and that one gets the orders", one.told[-1], "Play"); c.say("pick", ""); is_("back to automatic", (c.s["key"], c.s["picked"]), ("two", False))
two.change(Metadata=song("Video", **{"kde:pid": dbus.UInt32(os.getpid())})); spin(0.3); is_("a browser that KDE's extension speaks for is there once", [p["key"] for p in c.s["players"]], ["two"])
two.leave(); spin(0.4); is_("a player goes", (c.s["key"], [p["key"] for p in c.s["players"]]), ("one", ["one"]))
rep = Pretend("playerctld"); spin(0.3); is_("a program that only repeats others is no player", len(c.s["players"]), 1); rep.leave()
one.change(PlaybackStatus="Stopped", Metadata=dbus.Dictionary({}, signature="sv")); spin(0.2); is_("nothing plays", (c.now["there"], c.now["status"], c.now["title"]), (False, "stopped", ""))
stat = lambda: sum(map(int, open(f"/proc/{c.p.pid}/stat").read().rsplit(")", 1)[1].split()[11:13]))
wakes = lambda: sum(int(l.split()[1]) for l in open(f"/proc/{c.p.pid}/status") if "ctxt" in l)
one.change(PlaybackStatus="Playing", Metadata=song("Long", length=9000)); spin(0.5); a, b = stat(), wakes(); spin(5); mem = {l.split(":")[0]: int(l.split()[1]) for l in open(f"/proc/{c.p.pid}/smaps_rollup") if l.startswith(("Rss", "Pss:", "Private_Dirty"))}
print(f"   5 seconds of playing while somebody looks: {stat() - a} of 500 ticks, {wakes() - b} times awake; memory {mem} KB")
one.leave(); spin(0.3); is_("all gone", (c.now, c.s["players"]), (None, []))

if shutil.which("mpv") and (s := next((f for f in ("/usr/lib/mpv-mpris/mpris.so", "/usr/lib/mpv/mpris.so", "/etc/mpv/scripts/mpris.so") if os.path.exists(f)), None)):
    subprocess.run(["python3", "-c", f"import wave; w = wave.open('{T}/A real song.wav', 'wb'); w.setparams((1, 2, 8000, 0, 'NONE', '')); w.writeframes(bytes(16000 * 30))"])
    m = subprocess.Popen(["mpv", "--no-config", "--no-terminal", "--ao=null", "--vo=null", "--script=" + s, T + "/A real song.wav"], env={**os.environ, "HOME": T}); until(lambda: c.now["title"], 10); spin(0.5)
    is_("a real player: mpv", (c.now["title"], c.now["length"], c.now["status"], c.now["name"]), ("A real song.wav", 30000, "playing", "mpv")); c.say("seek", 20000); c.say("open"); is_("mpv jumps", 19900 < c.now["position"] < 21500, True); c.say("toggle"); is_("mpv pauses", c.now["status"], "paused"); c.say("quit"); until(lambda: c.now is None); is_("mpv quits", c.now, None)
    try: m.wait(3)
    except subprocess.TimeoutExpired: m.kill()
c.p.stdin.close(); is_("ends with the taskbar", c.p.wait(3), 0); shutil.rmtree(T); sys.exit(bad)
