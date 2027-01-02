# SPDX-License-Identifier: GPL-3.0-or-later
"""The core of the clipboard with a real window manager of its own (KWin without a screen) and wl-clipboard as the other apps:
python3 test.py <the program "clipboard"> [--measure]. Needs kwin and wl-clipboard. In tools/desktoplab: PRELOAD=/tmp/udmabuf.so."""
import json, os, queue, struct, subprocess, sys, tempfile, threading, time, zlib
from pathlib import Path

tmp = tempfile.TemporaryDirectory(); T = Path(tmp.name); prog, bad, procs = sys.argv[1], 0, []
(T / "run").mkdir(mode=0o700); (T / "cfg").mkdir(); (T / "bin").mkdir()
# the tool that writes KDE's settings, small
(T / "bin/kwriteconfig6").write_text(f"""#!/usr/bin/env python3
import sys; from pathlib import Path; a = sys.argv; p = Path("{T}/cfg/klipperrc"); k, v = a[a.index("--key") + 1:][:2]
l = [x for x in (p.read_text().splitlines() if p.exists() else ["[General]"]) if not x.startswith(k + "=")]; p.write_text("\\n".join(l + [f"{{k}}={{v}}"]) + "\\n")
"""); (T / "bin/kwriteconfig6").chmod(0o755)
os.environ.update(XDG_RUNTIME_DIR=str(T / "run"), XDG_CONFIG_HOME=str(T / "cfg"), XDG_CONFIG_DIRS=str(T / "none"), XDG_DATA_HOME=str(T / "data"), WAYLAND_DISPLAY="wayland-t", PATH=f"{T}/bin:{os.environ['PATH']}")
kwin = subprocess.Popen(["dbus-run-session", "kwin_wayland", "--virtual", "--no-lockscreen", "--socket", "wayland-t"], env={**os.environ, "LIBGL_ALWAYS_SOFTWARE": "1", **({"LD_PRELOAD": os.environ["PRELOAD"]} if "PRELOAD" in os.environ else {})}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
for _ in range(300):
    if (T / "run/wayland-t").exists(): break
    time.sleep(0.1)
time.sleep(1)
def png(w, h, c): part = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d)); return b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + part(b"IDAT", zlib.compress((b"\0" + bytes(c) * w) * h)) + part(b"IEND", b"")
class Core:
    def __init__(s):
        s.t = time.monotonic(); s.p = subprocess.Popen([prog], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, bufsize=1); procs.append(s.p); s.q, s.state, s.other, s.lines = queue.Queue(), None, [], 0
        threading.Thread(target=lambda: [s.q.put((time.monotonic(), l)) for l in s.p.stdout], daemon=True).start()
    def read(s, wait=0.0):
        try: s.at, l = s.q.get(timeout=wait) if wait else s.q.get_nowait()
        except queue.Empty: return False
        s.lines += 1; d = json.loads(l)
        if d["type"] == "state": s.state = d
        else: s.other.append(d)
        return True
    def until(s, what, wait=5.0):
        end = time.monotonic() + wait
        while True:
            while s.read(): pass
            if s.state and what(s): return True
            if time.monotonic() > end: return False
            s.read(0.05)
    def say(s, *a): s.other.clear(); s.p.stdin.write(json.dumps(a) + "\n")
    def got(s, kind): return next((o for o in reversed(s.other) if o["type"] == kind), None)
    def end(s): s.p.stdin.close(); return s.p.wait(3)
def ok(what, good, more=""):
    global bad; print("ok" if good else "FAIL", what, "" if good else more or json.dumps(c.state, ensure_ascii=False)[:1500], flush=True); bad += not good
copiers = []
def copy(data, *kind): copiers.append(subprocess.Popen(["wl-copy", "--foreground", *(["--type", kind[0]] if kind else [])], stdin=subprocess.PIPE)); copiers[-1].stdin.write(data if isinstance(data, bytes) else data.encode()); copiers[-1].stdin.close(); procs.append(copiers[-1])
def paste(*kind):
    try: return subprocess.run(["wl-paste", "--no-newline", *(["--type", kind[0]] if kind else [])], capture_output=True, timeout=5).stdout
    except subprocess.TimeoutExpired: return b"timeout"
texts = lambda c: [i["text"] for i in c.state["items"]]; key = lambda t: next(i["key"] for i in c.state["items"] if i["text"] == t); top = lambda t: lambda c: texts(c)[:1] == [t] and c.state["items"][0]["now"]
D = T / "data/floppaos/clipboard"
try:
    c = Core(); ok("the first line", c.until(lambda c: c.state["ready"] and c.state["items"] == [] and c.state["max"] == 20)); first = c.at - c.t
    copy("hello  \n world"); ok("a text", c.until(top("hello world")) and c.state["items"][0]["kind"] == "text"); ok("only this user can read it", oct(D.stat().st_mode)[-3:] == "700" and oct((D / key("hello world") / "0").stat().st_mode)[-3:] == "600")
    copy("second"); c.until(top("second")); copy("   \n"); time.sleep(0.4); c.read(); ok("only spaces: not kept", texts(c) == ["second", "hello world"])
    copy("hello  \n world"); ok("the same again only goes up", c.until(lambda c: texts(c) == ["hello world", "second"]))
    P = png(640, 360, (200, 30, 30)); copy(P, "image/png"); ok("a picture", c.until(lambda c: c.state["items"][0]["kind"] == "picture") and (c.state["items"][0]["wide"], c.state["items"][0]["high"]) == (640, 360) and Path(c.state["items"][0]["file"]).read_bytes() == P); pic = c.state["items"][0]["key"]
    copy("file:///home/k/My%20clip.mp4\r\nfile:///home/k/b.txt\r\n", "text/uri-list"); ok("files", c.until(top("My clip.mp4, b.txt")) and c.state["items"][0]["kind"] == "files")
    n = len(texts(c)); copy("hunter2", "x-kde-passwordManagerHint"); time.sleep(0.5); c.read(); ok("a password is not kept", len(texts(c)) == n and not any(i["now"] for i in c.state["items"]) and not any("hunter2" in f.read_bytes().decode("latin1") for f in D.rglob("*") if f.is_file()))
    c.say("use", key("second")); ok("used again", c.until(top("second")) and paste() == b"second" and paste("text/plain") == b"second", paste()); c.say("use", pic); c.until(lambda c: c.state["items"][0]["now"] and c.state["items"][0]["kind"] == "picture"); ok("a picture again", paste("image/png") == P); ok("our own copy is no new one", len(texts(c)) == n)
    big = os.urandom(6_000_000).hex(); copy(big); ok("a long one: 12 MB", c.until(lambda c: c.state["items"][0]["more"], 10) and len(c.state["items"][0]["text"]) == 300); c.say("use", c.state["items"][0]["key"]); time.sleep(0.2); ok("all of it comes back", paste() == big.encode()); c.say("delete", c.state["items"][0]["key"]); c.until(lambda c: not c.state["items"][0]["more"])
    # the app ends
    copy("from an app that ends"); c.until(top("from an app that ends")); copiers[-1].kill(); time.sleep(0.5); c.read(); ok("the app ends: still there to paste", paste() == b"from an app that ends" and c.state["items"][0]["now"], paste())
    def drain():
        while c.read(0.05): pass
    copy("copied and closed"); time.sleep(0.03); copiers[-1].kill(); time.sleep(0.6); drain(); ok("closed right after copying: not the older one", paste() == texts(c)[0].encode() and texts(c)[0] in ("copied and closed", "from an app that ends"), (paste(), texts(c)[:2]))
    copiers[-2].kill(); [(copy(f"fast {i}"), time.sleep(0.12)) for i in range(8)]; time.sleep(0.6); drain(); ok("eight copies in one second: all there", texts(c)[:8] == [f"fast {i}" for i in range(7, -1, -1)], texts(c)[:9])
    # two are chosen one after the other while somebody still asks for the first: the questions must not get mixed up
    for i in range(12):
        c.say("use", key(f"fast {i % 2}")); procs.append(subprocess.Popen(["wl-paste", "-n"], stdout=subprocess.DEVNULL)); c.say("use", key(f"fast {2 + i % 2}")); procs.append(subprocess.Popen(["wl-paste", "-n"], stdout=subprocess.DEVNULL))
    time.sleep(0.5); c.say("use", key("fast 5")); time.sleep(0.2); got = [paste() for _ in range(4)]; drain(); ok("after quick choosing every paste is still right", got == [b"fast 5"] * 4, got)
    half = subprocess.Popen(["wl-copy", "--clear"]); half.wait(3); copy("put in after emptying"); time.sleep(0.6); drain(); ok("emptied and filled again: the new one", paste() == b"put in after emptying" and texts(c)[0] == "put in after emptying", paste())
    [c.say("delete", key(f"fast {i}")) for i in range(8)]; c.say("delete", key("put in after emptying")); c.until(lambda c: not any(t.startswith("fast") for t in texts(c)))
    # search, pin, delete, edit, clear
    copy("x " * 400 + "needle at the end"); c.until(lambda c: c.state["items"][0]["more"]); c.say("find", "NEEDLE"); ok("search in all of it", c.until(lambda c: c.got("found")) and c.got("found")["keys"] == [c.state["items"][0]["key"]], c.other); c.say("get", c.state["items"][0]["key"]); ok("all of a text", c.until(lambda c: c.got("text")) and c.got("text")["text"].endswith("needle at the end"))
    c.say("pin", key("hello world"), True); ok("pinned", c.until(lambda c: next(i for i in c.state["items"] if i["text"] == "hello world")["pin"])); c.say("edit", key("second"), "second one"); ok("changed", c.until(top("second one")) and "second" not in texts(c) and paste() == b"second one")
    c.say("step", 1); older = texts(c)[1]; ok("an older one", c.until(lambda c: c.state["items"][1]["now"])); c.say("step", -1); ok("back again", c.until(lambda c: c.state["items"][0]["now"]))
    c.say("delete", key("second one")); ok("deleted: the next one can be pasted", c.until(lambda c: "second one" not in texts(c) and c.state["items"][0]["now"]))
    c.say("set", {"max": 3}); [(copy(f"n{i}"), c.until(top(f"n{i}"))) for i in range(5)]; ok("KDE's limit", c.state["max"] == 3 and texts(c) == ["n4", "n3", "n2", "hello world"] and "MaxClipItems=3" in (T / "cfg/klipperrc").read_text())
    ok("it ends with the panel", c.end() == 0); c = Core(); ok("after a start: still there", c.until(lambda c: texts(c) == ["n4", "n3", "n2", "hello world"] and c.state["ready"]))
    [p.kill() for p in copiers]; time.sleep(0.3); c.end(); c = Core(); ok("a new session: the last one can be pasted", c.until(lambda c: c.state["ready"] and c.state["items"][0]["now"]) and paste() == b"n4", paste())
    c.say("clear"); ok("clear leaves what is pinned", c.until(lambda c: texts(c) == ["hello world"])); c.say("pin", key("hello world"), False); c.say("clear"); ok("all gone, also from the clipboard", c.until(lambda c: texts(c) == []) and paste() == b"" and [f.name for f in D.iterdir()] == ["list"], list(D.iterdir()))
    copy("not for long"); c.until(top("not for long")); c.say("set", {"keep": False}); ok("not kept after signing out", c.until(lambda c: not c.state["keep"] and texts(c) == ["not for long"]) and not D.exists() and (T / "run/floppaos-clipboard/list").exists()); c.say("use", key("not for long")); time.sleep(0.2); ok("and still works", paste() == b"not for long")
    slow = subprocess.Popen(["sh", "-c", "(printf half; sleep 30) | wl-copy --foreground"]); procs.append(slow); time.sleep(0.3); copy("quick"); ok("an app that is slow is in nobody's way", c.until(top("quick")))
    c.p.stdin.write('nonsense\n[]\n["use"]\n{"a":1}\n[5]\n["use","999"]\n["set"]\n["set",5]\n["edit","1",""]\n["step","x"]\n["delete","abc"]\n'); time.sleep(0.3); ok("nonsense does no harm", c.p.poll() is None)
    while c.read(0.4): pass
    used = lambda: (sum(map(int, open(f"/proc/{c.p.pid}/stat").read().split(")")[1].split()[11:13])), int(next(l.split()[1] for l in open(f"/proc/{c.p.pid}/status") if l.startswith("voluntary"))))
    copy(png(3000, 2000, (1, 2, 3))); [(copy(png(1920, 1080, (i, i, 0)), "image/png"), time.sleep(0.15)) for i in range(10)]; time.sleep(1.5); c.read()
    u, wait = used(), 20 if "--measure" in sys.argv else 3; time.sleep(wait); w = used(); ok("asleep", u == w, (u, w)); mem = {l.split(":")[0]: l.split()[1] for l in open(f"/proc/{c.p.pid}/smaps_rollup") if ":" in l and "kB" in l}
    print(f"first line after {first * 1000:.0f} ms, after many pictures PSS {mem['Pss']} kB, RSS {mem['Rss']} kB, own {int(mem['Private_Dirty']) + int(mem['Private_Clean'])} kB, asleep for {wait} s: {w[0] - u[0]} ticks and {w[1] - u[1]} wake-ups")
    c.p.stdin.close(); ok("silent on stderr", c.p.wait(3) == 0 and c.p.stderr.read() == "")
finally:
    [p.kill() for p in procs]; os.killpg(kwin.pid, 9)
sys.exit(bool(bad))
