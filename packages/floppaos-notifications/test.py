# SPDX-License-Identifier: GPL-3.0-or-later
"""The service for messages on a D-Bus of its own, asked the way apps do it: python3 test.py <the program "notifications"> [--measure].
Needs dbus-daemon, python-dbus, python-gobject, notify-send, gdbus. Nothing of the real desktop is touched."""
import atexit, base64, json, os, shutil, signal, socket, stat, subprocess, sys, tempfile, threading, time
from pathlib import Path
signal.signal(signal.SIGTERM, lambda *_: sys.exit(1))
import dbus, dbus.mainloop.glib, dbus.service
from gi.repository import GLib

N, NP, J, K, P = "org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.kde.JobViewServer", "org.kde.kuiserver", "org.freedesktop.impl.portal.desktop.plasmanotify"
if sys.argv[1] == "listen":      # a process of its own: prints every signal, also those for one app only, and is somebody who looks along
    dbus.mainloop.glib.DBusGMainLoop(set_as_default=True); m, w = dbus.bus.BusConnection(sys.argv[2]), dbus.bus.BusConnection(sys.argv[2]); say = lambda *a: print(json.dumps(a, default=str), flush=True)
    class Watch(dbus.service.Object):
        @dbus.service.method("org.kde.NotificationWatcher", "ususssasa{sv}i")
        def Notify(s, a, b, c, d, e, f, g, h, i): say("watch", a, e, f, h)
        @dbus.service.method("org.kde.NotificationWatcher", "u")
        def CloseNotification(s, i): say("watch", i)
    Watch(w, "/NotificationWatcher"); m.add_message_filter(lambda c, x: say(x.get_member(), x.get_interface(), x.get_args_list()) if x.get_type() == 4 else None)
    m.call_blocking("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus.Monitoring", "BecomeMonitor", "asu", (["type='signal'"], 0)); say("here")
    def order(*_): w.call_async(N, NP, "org.kde.NotificationManager", sys.stdin.readline().strip(), "", (), None, None); return True
    GLib.io_add_watch(0, GLib.IO_IN, order); GLib.MainLoop().run()
program = str(Path(sys.argv[1]).resolve()); T = Path(tempfile.mkdtemp()); run = T / "run"; run.mkdir(mode=0o700); (T / "bin").mkdir(); home = T / "home"; (home / ".config").mkdir(parents=True); rc = home / ".config/plasmanotifyrc"
apps = home / ".local/share/applications"; apps.mkdir(parents=True); rcs = home / ".local/share/knotifications6"; rcs.mkdir()
(apps / "org.test.Mail.desktop").write_text("[Desktop Entry]\nName=Test Mail\nIcon=mail-client\nExec=true\n")
(apps / "org.test.Hidden.desktop").write_text("[Desktop Entry]\nName=Hidden\nIcon=x\nNoDisplay=true\n")
(apps / "org.kde.plasmashell.desktop").write_text("[Desktop Entry]\nName=Plasma\nIcon=plasma-symbolic\nNoDisplay=true\n")
(apps / "new.name.desktop").write_text("[Desktop Entry]\nName=Renamed\nIcon=r\nX-Flatpak-RenamedFrom=old.name.desktop;\n")
(rcs / "plasma_workspace.notifyrc").write_text("[Global]\nIconName=start-here-kde-plasma\n[Event/notification]\nName=x\n")
(rcs / "kget.notifyrc").write_text("[Global]\nIconName=kget\n[Event/done]\nName=x\n")
# KDE's tools: one that writes the file, one that keeps how loud the sounds of the system are
(T / "bin/kwriteconfig6").write_text(f"""#!{sys.executable}
import sys; a = sys.argv[1:]; g = [a[i + 1] for i, x in enumerate(a) if x == "--group"]; k = a[a.index("--key") + 1]; f = {str(rc)!r}
open({str(T / 'wrote')!r}, "a").write(" ".join(a) + "\\n"); l = "[" + "][".join(g) + "]\\n" + k + "=" + ("" if "--delete" in a else a[-1]) + "\\n"; open(f, "a").write(l)
""")
(T / "bin/pw-metadata").write_text(f"""#!{sys.executable}
import sys; f = {str(T / 'loud')!r}; a = sys.argv[1:]
if len(a) > 4: open(f, "w").write(a[4])
else: print("update: id:0 key:'" + a[3] + "' value:'" + open(f).read() + "' type:'Spa:String:JSON'")
"""); (T / "loud").write_text('{"mute":false,"volumes":[0.3],"channels":["MONO"]}')
for f in (T / "bin").iterdir(): f.chmod(0o755)
env = {**os.environ, "HOME": str(home), "XDG_RUNTIME_DIR": str(run), "XDG_CONFIG_HOME": "", "XDG_STATE_HOME": "", "XDG_DATA_HOME": "", "XDG_CONFIG_DIRS": str(T / "etc"), "XDG_DATA_DIRS": str(T / "share"), "LANG": "C.UTF-8", "LANGUAGE": "", "PATH": f"{T}/bin:{os.environ['PATH']}"}
bus = subprocess.Popen(["dbus-daemon", "--session", "--nofork", "--print-address"], stdout=subprocess.PIPE, text=True, env=env); env["DBUS_SESSION_BUS_ADDRESS"] = os.environ["DBUS_SESSION_BUS_ADDRESS"] = bus.stdout.readline().strip()
all_ = [bus]
@atexit.register
def end():
    for p in all_[::-1]: p.poll() is None and p.kill()
    shutil.rmtree(T, ignore_errors=True)
def start(): p = subprocess.Popen([program], env=env, stderr=open(T / "err", "a")); all_.append(p); return p
def until(f, what, s=5):
    end = time.monotonic() + s
    while time.monotonic() < end:
        v = f()
        if v: return v
        time.sleep(0.01)
    raise AssertionError((what, "did not happen", {k: v for k, v in panel.last.items() if k != "history"} if "panel" in globals() else ""))

def lines(s):
    try: yield from s.makefile()
    except OSError: pass
class Panel:
    """The taskbar's end of the line"""
    def __init__(s):
        s.s = socket.socket(socket.AF_UNIX); until(lambda: not s.s.connect_ex(str(run / "floppaos-notifications/panel")), "the socket"); s.last, s.lines, s.auto, s.on, s.when = {}, 0, True, set(), 0
        threading.Thread(target=s.read, daemon=True).start()
    def read(s):
        for l in lines(s.s):
            o = json.loads(l); s.lines += 1
            if o["type"] == "note": [g["notes"].__setitem__(i, o["note"]) for g in s.last["history"]["groups"] for i, n in enumerate(g["notes"]) if n["k"] == o["note"]["k"]]
            s.last[o["type"]] = o
            if o["type"] == "popups":
                s.when = time.monotonic(); on = {n["k"] for n in o["list"]}
                if s.auto and on != s.on: s.on = on; s.tell("shown", sorted(on))     # as the real one does it
    def tell(s, *a): s.s.sendall((json.dumps(a) + "\n").encode())
    def pop(s): return s.last.get("popups", {}).get("list", [])
    def titles(s): return [n.get("title") for n in s.pop()]
    def state(s): return s.last.get("state", {})
    def history(s): return [n for g in s.last.get("history", {}).get("groups", []) for n in g["notes"]]
    def find(s, t): return next((n for n in s.pop() + s.history() if n.get("title") == t), None)

conn = lambda: dbus.bus.BusConnection(env["DBUS_SESSION_BUS_ADDRESS"]); me = conn(); heard, badge, asked, told, saw = [], [], [], [], []
ear = subprocess.Popen([sys.executable, __file__, "listen", env["DBUS_SESSION_BUS_ADDRESS"]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=env); all_.append(ear); ear.stdout.readline()
def hear():
    for l in ear.stdout:
        n, *r = json.loads(l)
        if n == "watch": saw.append(r); continue
        i, a = r
        if i == N: heard.append((n, *a))
        elif n == "PropertiesChanged" and a[0] == N: heard.append(("Inhibited", bool(a[1]["Inhibited"])))
        elif n == "Update": badge.append((a[0], bool(a[1]["progress-visible"]), a[1]["progress"]))
        elif i.startswith("org.kde.JobViewV"): asked.append((i[-2:], n))
        elif i == "org.freedesktop.impl.portal.Notification": told.append(a)
threading.Thread(target=hear, daemon=True).start()
def notes(b=None): return dbus.Interface((b or me).get_object(N, NP, introspect=False), N)
def send(title, body="", app="Test", icon="", actions=(), hints={}, wait=-1, replaces=0, b=None): return int(notes(b).Notify(app, dbus.UInt32(replaces), icon, title, body, dbus.Array(actions, "s"), dbus.Dictionary(hints, "sv"), wait))
def clear():
    for n in panel.pop(): panel.tell("dismiss", n["k"])
    panel.tell("open"); until(lambda: "history" in panel.last, "history")
    for n in panel.history(): panel.tell("dismiss", n["k"])
    until(lambda: not panel.history() and not panel.pop(), "empty"); panel.tell("close"); panel.last.pop("history"); time.sleep(0.06); heard.clear()
def settings(t): time.sleep(0.02); rc.write_text(t); os.utime(rc, (time.time() + settings.n, time.time() + settings.n)); settings.n += 5
settings.n = 5
def same(a, b): assert a == b, (a, b)
def refused(f, name):
    try: f()
    except dbus.DBusException as e: assert name in e.get_dbus_name(), e
    else: raise AssertionError(name)

# ---- somebody else has the name (KDE's part in a taskbar from before the update): ours waits in line, and not one message gets lost
old = subprocess.Popen([sys.executable, "-c", f"""
import dbus, dbus.service, dbus.mainloop.glib
from gi.repository import GLib
dbus.mainloop.glib.DBusGMainLoop(set_as_default=True); b = dbus.SessionBus()
for n in ("{N}", "{J}", "{K}"): b.request_name(n, dbus.bus.NAME_FLAG_REPLACE_EXISTING)
class O(dbus.service.Object):
    @dbus.service.method("{N}", "susssasa{{sv}}i", "u")
    def Notify(s, a, b, c, d, e, f, g, h): return 4000
O(b, "{NP}"); print("here", flush=True); GLib.MainLoop().run()"""], env=env, stdout=subprocess.PIPE, text=True); all_.append(old); old.stdout.readline()
core = start(); panel = Panel(); until(lambda: panel.state().get("valid") is False, "waits in line"); same(send("to the old one"), 4000)
bad = []
def pour():
    b = conn()
    for i in range(120):
        try: b.call_blocking(N, NP, N, "Notify", "susssasa{sv}i", ("Test", 0, "", f"m{i}", "", [], {}, -1))   # to the name, as apps do it
        except dbus.DBusException as e: bad.append((i, e.get_dbus_name()))
        time.sleep(0.003)
t = threading.Thread(target=pour); t.start(); time.sleep(0.12); old.kill(); t.join()
lost = [b for b in bad if "NoReply" not in b[1]]; assert not lost and len(bad) <= 1, bad     # at most the one that the old one was just working on
until(lambda: panel.state().get("valid"), "took over"); b = me.get_object("org.freedesktop.DBus", "/org/freedesktop/DBus"); [same(int(b.GetConnectionUnixProcessID(n)), core.pid) for n in (N, J, K, P)]
clear(); print("ok    takes over from KDE's part, nothing lost")

# ---- the specification
same([str(x) for x in notes().GetServerInformation()], ["Plasma", "KDE", "6.8.4", "1.2"]); same(set(map(str, notes().GetCapabilities())) >= {"body", "actions", "inline-reply", "body-markup", "persistence", "sound", "inhibitions", "x-kde-urls"}, True)
a = send("One", "Hello <b>you</b> <script>x</script>\nsecond", actions=["default", "", "yes", "Yes & no"], hints={"desktop-entry": "org.test.Mail"}); n = until(lambda: panel.find("One"), "One")
same((n["app"], n["icon"], n["body"], n["plain"], n["actions"], n["default"], n["gear"], n["stays"]), ("Test", "mail-client", "Hello <b>you</b> x<br/>second", "Hello you x\nsecond", [["yes", "Yes & no"]], True, True, 5000))
same(send("Two", app="", hints={"desktop-entry": "org.test.Mail"}, replaces=a), a); n = until(lambda: panel.find("Two"), "Two"); assert not panel.find("One") and n["app"] == "Test Mail" and "actions" not in n
notes().CloseNotification(dbus.UInt32(a)); until(lambda: not panel.pop() and ("NotificationClosed", a, 3) in heard, "closed by the app"); notes().CloseNotification(dbus.UInt32(9999)); until(lambda: ("NotificationClosed", 9999, 3) in heard, "one that is not there")
a = send("Act", actions=["default", "Open", "x", "X"]); until(lambda: panel.find("Act"), "Act"); panel.tell("action", f"n{a}", "not there", ""); panel.tell("action", f"n{a}", "x", "tok"); until(lambda: heard[-3:] == [("ActivationToken", a, "tok"), ("ActionInvoked", a, "x"), ("NotificationClosed", a, 3)], "action with its token"); until(lambda: not panel.pop(), "used up")
a = send("Stay", actions=["x", "X"], hints={"resident": True}); until(lambda: panel.find("Stay"), "Stay"); panel.tell("action", f"n{a}", "x", ""); until(lambda: heard and heard[-1] == ("ActionInvoked", a, "x"), "resident"); assert panel.find("Stay")
a = send("Chat", "Hi", actions=["inline-reply", "Reply"], hints={"x-kde-reply-placeholder-text": "Answer Ada", "x-kde-reply-submit-button-text": "Go", "x-kde-display-appname": "Signal", "x-kde-origin-name": "Pixel"})
n = until(lambda: panel.find("Chat"), "Chat")
same((n["reply"], n["app"], n["origin"]), ({"words": "Reply", "hint": "Answer Ada", "button": "Go"}, "Signal", "Pixel")); panel.tell("reply", n["k"], "Hello\nAda"); until(lambda: ("NotificationReplied", a, "Hello\nAda") in heard, "reply")
send("Same"); refused(lambda: send("Same"), "ExcessNotificationGeneration")
refused(lambda: notes().Notify("only", "two"), "InvalidArgs"); refused(lambda: notes().Nothing(), "UnknownMethod")
assert "NotificationReplied" in str(me.get_object(N, NP, introspect=False).Introspect(dbus_interface="org.freedesktop.DBus.Introspectable")); clear()
print("ok    actions, replies, replacing, closing, activation tokens")

# ---- times
send("Short", wait=700); until(lambda: panel.find("Short"), "Short"); t = time.monotonic(); until(lambda: not panel.pop(), "over"); assert 0.5 < time.monotonic() - t < 1.0; until(lambda: heard and heard[-1][0::2] == ("NotificationClosed", 1), "expired")
until(lambda: panel.state()["unread"] == 1 and panel.state()["all"] == 1, "unread")
a = send("Buttons", wait=600, actions=["x", "X"]); until(lambda: panel.find("Buttons"), "B"); until(lambda: not panel.pop(), "over"); time.sleep(0.05); assert ("NotificationClosed", a, 1) not in heard      # still to be used in the list
send("Gone", wait=600, hints={"transient": True}); until(lambda: panel.find("Gone"), "G"); until(lambda: not panel.pop(), "over"); time.sleep(0.05); same(panel.state()["all"], 2)
a = send("Held", wait=600); until(lambda: panel.find("Held"), "H"); panel.tell("hold", f"n{a}", True); time.sleep(0.9); assert panel.find("Held"); panel.tell("hold", f"n{a}", False); t = time.monotonic(); until(lambda: not panel.pop(), "let go"); assert time.monotonic() - t > 0.5
a = send("Critical", hints={"urgency": dbus.Byte(2)}, wait=600); time.sleep(0.8); n = panel.find("Critical"); assert n and "stays" not in n and n["over"]
panel.tell("open"); until(lambda: panel.history(), "history"); same([n["title"] for n in panel.history()], ["Critical", "Held", "Buttons", "Short"]); same(panel.state()["unread"], 0); b = panel.find("Buttons"); same((b["actions"], b["expired"]), ([["x", "X"]], True)); assert "actions" not in panel.find("Short")
panel.tell("action", b["k"], "x", ""); until(lambda: ("ActionInvoked", int(b["k"][1:]), "x") in heard, "later, from the list"); panel.tell("clear"); until(lambda: [n["title"] for n in panel.history()] == ["Critical"], "clear leaves what is on the screen"); clear()
print("ok    how long they stay, unread, the list")

# ---- who sent it, and what the settings allow
send("Own", app="Plasma", hints={"desktop-entry": "org.kde.plasmashell", "x-kde-appname": "plasma_workspace", "x-kde-eventId": "notification"}, icon="start-here-kde-plasma"); n = until(lambda: panel.find("Own"), "Own"); same((n["app"], n["icon"], n["image"], n["rc"]), ("FloppaOS", "floppaos", "floppaos", "plasma_workspace"))
send("Renamed", hints={"desktop-entry": "old.name"}); same(until(lambda: panel.find("Renamed"), "R")["entry"], "new.name"); send("KGet", hints={"x-kde-appname": "kget"}); same(until(lambda: panel.find("KGet"), "K")["gear"], True)
b2 = conn(); send("Nameless", app="", b=b2); assert until(lambda: panel.find("Nameless"), "N")["app"].startswith("python"); clear()
until(lambda: "Applications --group new.name --key Seen" in (T / "wrote").read_text(), "a new app gets its place in the settings"); assert "org.test.Hidden" not in (T / "wrote").read_text()
settings("[Applications][org.test.Mail]\nShowPopups=false\n[Services][kget]\nShowInHistory=false\n[Notifications]\nPopupPosition=TopLeft\nPopupTimeout=9000\nLowPriorityPopups=false\nShowPopupTimeout=false\n[Applications][@other]\nShowPopups=false")
send("Mail", hints={"desktop-entry": "org.test.Mail"}); send("Job", hints={"x-kde-appname": "kget"}); until(lambda: panel.find("Job"), "J"); send("Low", hints={"urgency": dbus.Byte(0), "x-kde-appname": "kget"}); send("Unknown"); time.sleep(0.1); same(panel.titles(), ["Job"]); same((panel.state()["place"], panel.state()["line"], panel.pop()[0]["stays"]), (1, False, 9000))
panel.tell("open"); until(lambda: len(panel.history()) == 2, "h"); same({n["title"] for n in panel.history()}, {"Mail", "Unknown"}); clear(); settings("")
r = subprocess.run(["gdbus", "emit", "--session", "--object-path", "/plasmanotifyrc", "--signal", "org.kde.kconfig.notify.ConfigChanged", "@a{saay} {}"], env=env); until(lambda: panel.state()["place"] == 0, "a change in System Settings is seen at once")
print("ok    names, icons, KDE's settings per app")

# ---- pictures
px = bytes([255, 0, 0, 128] * 300 * 200); im = dbus.Struct((dbus.Int32(300), dbus.Int32(200), dbus.Int32(1200), True, dbus.Int32(8), dbus.Int32(4), dbus.ByteArray(px)), signature="iiibiiay")
send("Pic", icon="app-icon", hints={"image-data": im}); n = until(lambda: panel.find("Pic"), "Pic"); f = Path(n["image"][7:]); same((n["image"][:7], n["icon"], f.read_bytes()[:4], int.from_bytes(f.read_bytes()[16:20], "big"), stat.S_IMODE(f.parent.stat().st_mode)), ("file://", "app-icon", b"\x89PNG", 256, 0o700))
panel.tell("dismiss", n["k"]); until(lambda: not f.exists(), "the picture goes too")
send("Broken", hints={"image-data": dbus.Struct((dbus.Int32(9000), dbus.Int32(9000), dbus.Int32(1), True, dbus.Int32(8), dbus.Int32(4), dbus.ByteArray(b"x")), signature="iiibiiay"), "image-path": "https://spy.example/x.png"}); assert "image" not in until(lambda: panel.find("Broken"), "Broken")
own = T / "chrome tmp.png"; own.write_bytes(f"x".encode() * 10); send("File", icon=f"file://{str(own).replace(' ', '%20')}"); n = until(lambda: panel.find("File"), "File"); own.unlink(); assert Path(n["image"][7:]).read_bytes() == b"x" * 10      # the app has deleted it already
send("Inside", f'<img src="{rc}"/><img src="/none"/><a href="javascript:x">a</a><a href="https://a.org">b</a>', hints={"x-kde-urls": dbus.Array(["file:///srv/a.png", "/srv/b c"], "s")}); n = until(lambda: panel.find("Inside"), "Inside"); same((n.get("pictures"), n["body"], n["urls"], n["stays"]), (None, 'a<a href="https://a.org">b</a>', ["file:///srv/a.png", "file:///srv/b%20c"], 10000)); clear()
print("ok    pictures: small, copied, never from the internet")

# ---- Do not disturb
def is_dnd(): return bool(me.get_object(N, NP, introspect=False).Get(N, "Inhibited", dbus_interface="org.freedesktop.DBus.Properties"))
panel.tell("dnd", int((time.time() + 3600) * 1000)); until(lambda: panel.state()["dnd"]["on"] and is_dnd() and ("Inhibited", True) in heard, "on"); until(lambda: "--group DoNotDisturb --key Until" in (T / "wrote").read_text(), "written for KDE")
until(lambda: '"mute":true' in (T / "loud").read_text() and "0.3" in (T / "loud").read_text(), "no sounds"); send("Missed"); send("Missed 2"); send("Fire", hints={"urgency": dbus.Byte(2)}); send("Feedback", hints={"x-kde-user-action-feedback": True}); until(lambda: len(panel.pop()) == 2, "critical ones come through"); same(panel.titles(), ["Fire", "Feedback"]); until(lambda: panel.state()["unread"] == 2, "what was seen is not missed")
until(lambda: "=20" in rc.read_text(), "file"); panel.tell("dnd", 0); until(lambda: not is_dnd() and "2 unread notifications" in panel.titles(), "off: one message about all of them"); until(lambda: '"mute":false' in (T / "loud").read_text(), "sounds again"); n = panel.find("2 unread notifications"); panel.tell("action", n["k"], "default", ""); until(lambda: "show" in panel.last, "opens the list"); clear()
b3 = conn(); i = dbus.Interface(b3.get_object(N, NP, introspect=False), N); c = i.Inhibit("org.test.Mail", "A call", dbus.Dictionary({}, "sv")); until(lambda: panel.state()["dnd"]["apps"] == [["Test Mail", "A call"]], "by an app"); i.UnInhibit(c); until(lambda: not panel.state()["dnd"]["on"], "over"); i.Inhibit("x", "", dbus.Dictionary({}, "sv")); until(is_dnd, "again"); b3.close(); until(lambda: not is_dnd(), "the app has ended")
for w in ("fullscreen", "mirrored"): panel.tell(w, True); until(lambda: panel.state()["dnd"]["on"] and panel.state()["dnd"][w], w); panel.tell(w, False); until(lambda: not panel.state()["dnd"]["on"], w)
settings("[DoNotDisturb]\nWhenFullscreen=false\n[Applications][org.test.Mail]\nShowPopupsInDndMode=true\n[Notifications]\nCriticalInDndMode=false"); send("x1"); assert until(lambda: panel.find("x1"), "x1")["over"]; panel.tell("fullscreen", True); time.sleep(0.1); assert not is_dnd(); panel.tell("fullscreen", False); clear()
panel.tell("dnd-toggle"); until(is_dnd, "the key"); time.sleep(0.2); send("Fire 2", hints={"urgency": dbus.Byte(2)}); send("Let in", hints={"desktop-entry": "org.test.Mail"}); until(lambda: panel.titles() == ["Let in"], "as set for the app"); panel.tell("dnd-toggle"); until(lambda: not is_dnd(), "the key again"); time.sleep(0.2); clear()
settings(f"[DoNotDisturb]\nUntil={time.strftime('%Y,%-m,%-d,%-H,%-M,', time.localtime(time.time() + 1.5))}{(time.time() + 1.5) % 60:.3f}"); send("x2"); until(is_dnd, "set in System Settings"); until(lambda: not is_dnd(), "ends by itself", 4); clear(); settings("")
(T / "loud").write_text('{"mute":true,"volumes":[0.3],"channels":["MONO"]}'); panel.tell("dnd-toggle"); until(is_dnd, "on"); time.sleep(0.5); panel.tell("dnd-toggle"); until(lambda: not is_dnd(), "off"); time.sleep(0.5); assert '"mute":true' in (T / "loud").read_text(), "muted by hand stays muted"; clear(); settings("")
print("ok    Do not disturb: by hand, by apps, fullscreen, mirrored, its end, sounds")

# ---- jobs
jb = conn(); S = lambda b=jb: b.get_object(J, "/JobViewServer", introspect=False); U = dbus.UInt64
def job(hints={}, can=3, entry="org.test.Mail", b=jb): return b.get_object(J, S(b).requestView(entry, dbus.Int32(can), dbus.Dictionary(hints, "sv"), dbus_interface="org.kde.JobViewServerV2"), introspect=False)
def up(j, **k): j.update(dbus.Dictionary(k, "sv"), dbus_interface="org.kde.JobViewV3")
def done(j, e=0, t=""): j.terminate(dbus.UInt32(e), t, dbus.Dictionary({}, "sv"), dbus_interface="org.kde.JobViewV3")
j = job({"immediate": True}); up(j, title="Copying", totalFiles=U(3), processedFiles=U(1), totalBytes=U(3000), processedBytes=U(1000), percent=dbus.UInt32(33), speed=U(500), destUrl=f"file://{home}/Videos", descriptionLabel1="Source", descriptionValue1="/srv/a"); n = until(lambda: panel.find("Copying"), "Copying"); same((n["plain"], n["app"], n["job"]["percent"], n["job"]["speed"], n["job"]["bytes"], n["job"]["rows"], n["job"]["pause"], n["hides"]), ("1 of 3 files to Home/Videos", "Test Mail", 33, 500, [1000, 3000], [["Source", "/srv/a"]], True, True)); assert "stays" not in n and "closes" not in n
until(lambda: panel.state()["jobs"] == 1 and panel.state()["percent"] == 33 and panel.state()["job"] == "Copying", "the sign"); until(lambda: badge and badge[-1] == ("application://org.test.Mail", True, 0.33), "the bar on the app's icon")
panel.tell("pause", n["k"], True); panel.tell("pause", n["k"], False); panel.tell("cancel", n["k"]); until(lambda: len(asked) == 6, "asked"); same({w for _, w in asked}, {"suspendRequested", "resumeRequested", "cancelRequested"}); up(j, suspended=True); until(lambda: panel.find("Copying: paused"), "paused"); up(j, suspended=False)
panel.tell("hide", n["k"], True); until(lambda: not panel.pop(), "put away"); until(lambda: not panel.state()["jobs"], "stopped for good after two seconds without an answer", 4); same(badge[-1][1], False)
j = job(); done(j); j = job(); time.sleep(0.2); assert not panel.pop(); up(j, title="Slow", totalFiles=U(1), descriptionLabel2="Destination", descriptionValue2="/srv/a.iso"); until(lambda: panel.find("Slow"), "after half a second"); done(j); n = until(lambda: panel.find("Slow: finished"), "finished"); same((n["job"]["open"], n["job"]["one"], n["stays"], n["closes"]), ("file:///srv/a.iso", True, 5000, True))
j = job(); up(j, title="Bad"); until(lambda: panel.find("Bad"), "Bad"); done(j, 5, "No room"); n = until(lambda: panel.find("Bad: failed"), "failed"); same((n["body"], "stays" in n), ("No room", False))
b4 = conn(); j = job(b=b4, entry="x"); up(j, title="Orphan"); until(lambda: panel.find("Orphan"), "Orphan"); b4.close(); same(until(lambda: panel.find("Orphan: failed"), "the app is gone")["plain"], "The app was closed or stopped working.")
j = jb.get_object(J, S().requestView("org.test.Mail", "icon", dbus.Int32(1), dbus_interface="org.kde.JobViewServer"), introspect=False); V = "org.kde.JobViewV2"; j.setInfoMessage("Old way", dbus_interface=V); j.setTotalAmount(U(9), "files", dbus_interface=V); j.setProcessedAmount(U(4), "files", dbus_interface=V); j.setPercent(dbus.UInt32(44), dbus_interface=V); j.setSpeed(U(7), dbus_interface=V); same(bool(j.setDescriptionField(dbus.UInt32(0), "Source", "/x", dbus_interface=V)), False); j.setDestUrl(dbus.String("file:///srv", variant_level=1), dbus_interface=V)
n = until(lambda: panel.find("Old way"), "Old way"); same((n["plain"], n["job"]["percent"]), ("4 of 9 files to /srv", 44)); j.terminate("", dbus_interface=V); until(lambda: panel.find("Old way: finished"), "the old way is done")
j = job({"immediate": True, "transient": True, "title": "Quick"}); until(lambda: panel.find("Quick"), "Quick"); done(j); until(lambda: not panel.find("Quick"), "a quick one leaves nothing")
q = dbus.Interface(S(), K); same((bool(q.requiresJobTracker()), list(q.registeredJobContacts())), (False, [])); refused(lambda: q.registerService("a", "b"), "NotSupported"); settings("[Jobs]\nInNotifications=false"); send("y"); same(bool(q.requiresJobTracker()), True); settings("[Jobs]\nPermanentPopups=false\n[Notifications]\nPopupTimeout=1000")
send("y2"); j = job({"immediate": True, "title": "Hides"}); until(lambda: panel.find("Hides"), "Hides"); until(lambda: not panel.find("Hides"), "away by itself, but it goes on", 3); same(panel.state()["jobs"], 1); done(j); until(lambda: panel.find("Hides: finished"), "and says when it is done"); clear(); settings("")
print("ok    jobs: progress, pause, cancel, failed, finished, old and new way")

# ---- sandboxed apps
pb = lambda: dbus.Interface(me.get_object(P, "/org/freedesktop/portal/desktop", introspect=False), "org.freedesktop.impl.portal.Notification");
def add(id, **k): pb().AddNotification("org.test.Mail", id, dbus.Dictionary({a.replace("_", "-"): b for a, b in k.items()}, "sv"))
add("1", title="Sand", body="<b>plain</b> & words", priority="high", icon=dbus.Struct(("themed", dbus.Array(["mail"], "s", variant_level=1)), signature="sv"), default_action="open", default_action_target=dbus.UInt32(7), buttons=dbus.Array([dbus.Dictionary({"label": "Go", "action": "go", "target": "there"}, "sv")], "a{sv}"))
n = until(lambda: panel.find("Sand"), "Sand"); same((n["plain"], n["app"], n["image"], n["actions"], n["default"]), ("<b>plain</b> & words", "Test Mail", "mail", [["go", "Go"]], True)); panel.tell("action", n["k"], "go", "tok"); until(lambda: told, "told"); same((*map(str, told[0][:3]), str(told[0][3][0]), str(told[0][3][1]["activation-token"])), ("org.test.Mail", "1", "go", "there", "tok")); until(lambda: not panel.pop(), "used")
add("2", title="Two", icon=dbus.Struct(("bytes", dbus.ByteArray(b"\x89PNGxx", variant_level=1)), signature="sv"), default_action="open", default_action_target=dbus.UInt32(7)); n = until(lambda: panel.find("Two"), "Two"); same(Path(n["image"][7:]).read_bytes(), b"\x89PNGxx"); add("2", title="Two again", default_action="open", default_action_target=dbus.UInt32(7)); same(until(lambda: panel.find("Two again"), "replaced")["k"], n["k"]); panel.tell("action", n["k"], "default", ""); until(lambda: len(told) == 2, "default"); same((str(told[1][2]), int(told[1][3][0])), ("open", 7))
add("3", title="Three"); until(lambda: panel.find("Three"), "Three"); pb().RemoveNotification("org.test.Mail", "3"); until(lambda: not panel.pop(), "taken back"); clear()
print("ok    sandboxed apps (portal)")

# ---- somebody who looks along (KDE Connect and the like)
def look(what): print(what, file=ear.stdin, flush=True); time.sleep(0.1)
look("RegisterWatcher"); a = send("Seen", "<b>raw", hints={"k": "v"}); until(lambda: saw, "watched"); same((*saw[0][:3], saw[0][3]["k"]), (a, "Seen", "<b>raw", "v")); notes().CloseNotification(dbus.UInt32(a)); until(lambda: len(saw) == 2, "close"); dbus.Interface(me.get_object(N, NP, introspect=False), "org.kde.NotificationManager").InvokeAction(dbus.UInt32(5), "x"); until(lambda: ("ActionInvoked", 5, "x") in heard, "invoked"); look("UnRegisterWatcher"); clear()

# ---- the panel goes, this program goes
c1 = conn(); a = send("Keep", "body", actions=["x", "X"], b=c1); send("Lost one", actions=["x", "X"], b=b2); i = dbus.Interface(c1.get_object(N, NP, introspect=False), N); i.Inhibit("org.test.Mail", "busy", dbus.Dictionary({}, "sv")); j = job({"immediate": True, "title": "Goes on"}); until(is_dnd, "silent"); time.sleep(0.1); send("At the last moment")
os.kill(core.pid, signal.SIGKILL); core.wait(); b2.close()
core = start(); panel = Panel(); until(lambda: panel.state().get("valid"), "back"); assert is_dnd(); same(panel.state()["dnd"]["apps"], [["Test Mail", "busy"]]); panel.tell("open"); until(lambda: panel.history(), "h"); same({n["title"] for n in panel.history()}, {"Keep", "Lost one", "Goes on", "At the last moment"}); assert panel.find("Keep")["actions"] and "actions" not in panel.find("Lost one")
until(lambda: jb.name_has_owner(J), "jobs"); up(jb.get_object(J, j.object_path, introspect=False), percent=dbus.UInt32(70)); until(lambda: panel.find("Goes on")["job"]["percent"] == 70, "the job goes on"); assert send("Next") > a; panel.s.shutdown(socket.SHUT_RDWR); time.sleep(0.1); send("Without a panel"); panel = Panel(); until(lambda: panel.state().get("valid"), "a new panel"); panel.tell("dnd", 0); c1.close(); done(jb.get_object(J, j.object_path, introspect=False)); clear()
print("ok    killed in the middle: list, Do not disturb, jobs and buttons are back")

# ---- much, strange, big
for i in range(700): send(f"f{i}", "x" * 200)
panel.tell("open"); until(lambda: panel.history() and panel.history()[0]["title"] == "f699", "many"); same((len(panel.history()), panel.state()["all"], len(panel.pop())), (500, 500, 12)); clear()
send("big", "<b>" * 50000 + "y" * 5_000_000); n = until(lambda: panel.find("big"), "big"); assert len(n["body"]) < 40000; send("t" * 100000); until(lambda: any(len(t) > 290 for t in panel.titles()), "long title"); assert max(map(len, panel.titles())) <= 301; clear(); core.poll() is None or sys.exit("it ended")
assert not (T / "err").read_text().strip(), (T / "err").read_text(); print("ok    floods and monsters")

# ---- the real tools
subprocess.run(["notify-send", "-a", "Tool", "-i", "dialog-information", "-u", "low", "By notify-send", "with <i>body</i>"], env=env, check=True); same(until(lambda: panel.find("By notify-send"), "notify-send")["body"], "with <i>body</i>")
p = subprocess.Popen(["notify-send", "-A", "yes=Yes", "-w", "Question"], env=env, stdout=subprocess.PIPE, text=True); n = until(lambda: panel.find("Question"), "Question"); panel.tell("action", n["k"], "yes", ""); same(p.communicate(timeout=5)[0].strip(), "yes")
o = subprocess.run(["gdbus", "call", "--session", "--dest", N, "--object-path", NP, "--method", N + ".Notify", "g", "0", "", "By gdbus", "", "[]", "{}", "1000"], env=env, capture_output=True, text=True); assert o.stdout.startswith("(uint32"), o; until(lambda: panel.find("By gdbus"), "gdbus"); clear()
print("ok    notify-send and gdbus")

if "--measure" in sys.argv:
    def cpu(): f = Path(f"/proc/{core.pid}/stat").read_text().split(); return int(f[13]) + int(f[14])
    def waits(): return int(next(l for l in Path(f"/proc/{core.pid}/status").read_text().splitlines() if l.startswith("voluntary")).split()[1])
    def mem(): s = Path(f"/proc/{core.pid}/smaps_rollup").read_text(); return {k: int(s.split(k + ":")[1].split()[0]) for k in ("Rss", "Pss", "Private_Dirty")}
    core.kill(); core.wait(); core = start(); panel = Panel(); until(lambda: panel.state().get("valid"), "fresh"); time.sleep(0.3); print("memory in KB", mem()); a = waits(); time.sleep(20); print("woken up in 20 s of nothing:", waits() - a)
    l = []
    for i in range(50): t = time.monotonic(); send(f"q{i}"); until(lambda: panel.find(f"q{i}"), "q"); l.append((panel.when - t) * 1000); panel.tell("dismiss", panel.find(f"q{i}")["k"]); time.sleep(0.1)
    print(f"from Notify to the line for the taskbar: middle {sorted(l)[25]:.2f} ms, slowest {max(l):.2f} ms"); a = cpu(); t = time.monotonic()
    for i in range(2000): send(f"w{i}")
    print(f"2000 messages: {(time.monotonic() - t) * 1000:.0f} ms, processor {(cpu() - a) * 10} ms; memory after it", mem()); clear()
    panel.tell("fullscreen", True); until(is_dnd, "game"); a, b, l = cpu(), waits(), panel.lines
    for i in range(20): send(f"g{i}"); time.sleep(0.25)
    print(f"20 messages in 5 s of a fullscreen game: processor {(cpu() - a) * 10} ms, {panel.lines - l} lines for the taskbar"); core.kill(); core.wait(); t = time.monotonic(); core = start(); until(lambda: me.name_has_owner(N), "name"); print(f"start until it can be used: {(time.monotonic() - t) * 1000:.0f} ms")
print("ok")
