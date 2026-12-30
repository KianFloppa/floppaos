# SPDX-License-Identifier: GPL-3.0-or-later
"""The core of the desktop on a folder of its own: python3 test.py <the program "desktop"> [--measure]. Nothing of the real desktop is touched."""
import json, os, queue, shutil, subprocess, sys, tempfile, threading, time
from pathlib import Path

own = Path(tempfile.mkdtemp()); D = own / "Desktop"; D.mkdir(); ENV = dict(os.environ, HOME=str(own), XDG_CONFIG_HOME=str(own / "c"), LANG="de_DE.UTF-8"); ENV.pop("LC_ALL", 0)
SET = dict(url="desktop:/", screen=0, activity="A", size="1920x1080", cols=10, rows=5, columns=False, sort=0, desc=False, dirsFirst=True, hidden=False, filter=0, pattern="", positions="", last="")
class Core:
    def __init__(s): s.p = subprocess.Popen([sys.argv[1]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=ENV); s.q, s.v, s.kept, s.other, s.n = queue.Queue(), {}, {}, [], 0; threading.Thread(target=lambda: [s.q.put(json.loads(l)) for l in s.p.stdout], daemon=True).start()
    def tell(s, *a): s.p.stdin.write(json.dumps(a).encode() + b"\n"); s.p.stdin.flush()
    def view(s, n=0, **k): s.tell("view", n, {**SET, **k})
    def look(s, wait=0.4):
        end = time.time() + wait
        while (left := end - time.time()) > 0:
            try: o = s.q.get(timeout=left)
            except queue.Empty: break
            s.n += 1
            if o["type"] == "items": s.v[o["view"]] = o
            elif o["type"] == "keep": s.kept[o["view"]] = o
            else: s.other.append(o)
        return s
    def at(s, v=0): return {i["name"]: (i["col"], i["row"]) for i in s.v[v]["items"]}
    def one(s, name, v=0): return next(i for i in s.v[v]["items"] if i["name"] == name)
    def end(s): s.p.stdin.close(); assert s.p.wait(2) == 0
def ok(t): print("ok  ", t)
kde = lambda *l, size="1920x1080": json.dumps({size: ["5", "10", *[str(x) for x in l]]})

for n in "abc": (D / f"{n}.txt").write_text(n)
(D / "z folder").mkdir(); (D / ".hidden").write_text("")
c = Core(); c.view(positions=kde("desktop:/b.txt", 2, 7, "desktop:/z folder", 4, 9)); a = c.look().at()
assert a == {"b.txt": (7, 2), "z folder": (9, 4), "a.txt": (0, 0), "c.txt": (1, 0)}, a; assert c.one("z folder")["dir"]; ok("KDE's places are taken over, the rest goes to the first free ones")
assert json.loads(c.kept[0]["positions"])["1920x1080"][:5] == ["5", "10", "desktop:/a.txt", "0", "0"], c.kept
# names that break things
odd = ["line\nbreak.txt", 'quote"\'`$(x).txt', "100%25 #1?.txt", "-rf", "umläut 耳机.txt", "back\\slash", "a,b;c"]
for n in odd: (D / n).write_text("x")
(open(os.fsencode(D) + b"/bad\xff.txt", "w")).close(); c.look(); b = c.at(); assert all(n in b for n in odd) and all(b[k] == v for k, v in a.items()), b
assert c.one("bad\ufffd.txt")["odd"]; assert not c.one("-rf")["odd"]
keys = {i["name"]: i["key"] for i in c.v[0]["items"]}; c.tell("move", 0, [[keys[n], 5, 3] for n in odd]); m = c.look().at(); assert len(set(m.values())) == len(m) and m[odd[0]] == (5, 3) and all(m[k] == v for k, v in a.items()); saved = c.kept[0]; c.end()
c = Core(); c.view(positions=saved["positions"], last=saved["last"]); assert c.look().at() == m; ok("odd names: moved, kept, and at the same place after a new start")
c.tell("rename", 0, keys["bad\ufffd.txt"], "a.txt"); c.look(); assert "already" in c.other[-1]["text"] and (D / "a.txt").read_text() == "a"; c.tell("rename", 0, keys["bad\ufffd.txt"], "../x"); c.look(); assert "no name" in c.other[-1]["text"]
c.tell("rename", 0, keys["bad\ufffd.txt"], "good.txt"); w = c.look().at(); assert w["good.txt"] == m["bad\ufffd.txt"]; ok("a name that is no text gets a new one, never over another file")
# new names, saving over a file, gone and back
os.rename(D / "b.txt", D / "B2.txt"); assert c.look().at()["B2.txt"] == (7, 2); (D / "tmp~").write_text("new"); os.rename(D / "tmp~", D / "B2.txt"); assert c.look().at()["B2.txt"] == (7, 2); os.remove(D / "B2.txt"); assert "B2.txt" not in c.look().at(); (D / "B2.txt").write_text(""); assert c.look().at()["B2.txt"] == (7, 2); ok("renamed, saved over, gone and back: the same place")
c.tell("take", 0, ["later.txt"], 8, 4); c.look(); (D / "later.txt").write_text(""); assert c.look().at()["later.txt"] == (8, 4); ok("a file that comes later goes where it was dropped")
# another size of the screen: nothing is lost
big = c.at(); c.view(size="800x600", cols=4, rows=5); s = c.look().at(); assert len(s) == len(big) and len(set(s.values())) == len(s); c.view(); assert c.look().at() == big; ok("a small screen and back")
c.view(size="800x600", cols=2, rows=2); c.look(); assert c.v[0]["rows"] > 2 and len(set(c.at().values())) == len(big); c.view(); c.look(); ok("more icons than room: none is hidden")
# sorting keeps the own places
c.view(sort=1); s = c.look().at(); assert s["z folder"] == (0, 0) and s["-rf"] == (1, 0), s; c.view(); assert c.look().at() == big; c.view(sort=1); c.look(); c.tell("move", 0, [["a.txt", 9, 0]]); n = c.look().at(); assert c.other[-1] == {"type": "sort", "view": 0, "mode": 0} and n["a.txt"] == (9, 0) and n["z folder"] == (0, 0); ok("sorted, and dragged out of the order")
c.view(filter=1, pattern="*.txt"); assert "-rf" not in c.look().at(); c.view(hidden=True); assert ".hidden" in c.look().at(); c.view(); c.look()
# two screens
c.view(1, screen=1); c.look(); assert c.at(1) == {}; c.tell("take", 1, ["a.txt"], 3, 3); c.look(); assert c.at(1) == {"a.txt": (3, 3)} and "a.txt" not in c.at(0); l = c.other[-1]; assert l["type"] == "screens" and ["desktop:/a.txt", "1", "A"] == l["list"][:3], l
c.tell("gone", 1); assert "a.txt" in c.look().at(0); c.view(1, screen=1, positions=c.kept[1]["positions"]); assert c.look().at(1) == {"a.txt": (3, 3)} and "a.txt" not in c.at(0); c.tell("gone", 1); c.end(); ok("two screens; one is unplugged and comes back")
c = Core(); c.tell("screens", ["desktop:/a.txt", "1", "A"], ["2", "A", "2", "desktop:/-rf", "desktop:/a,b;c"]); [c.view(n, screen=n) for n in range(3)]; c.look(); assert set(c.at(1)) == {"a.txt"} and set(c.at(2)) == {"-rf", "a,b;c"}; c.end(); ok("KDE's lists of screens")
# links, starters, a pipe, nonsense
c = Core(); c.view(); c.look(); os.symlink("/does/not/exist", D / "dead"); os.symlink(D / "z folder", D / "to folder"); os.symlink("loop", D / "loop"); os.mkfifo(D / "pipe.desktop"); (D / "app.desktop").write_text("[Other]\nName=No\n[Desktop Entry]\nType=Application\nName=Files\nName[de]=Dateien\nIcon=folder\n"); (D / "empty.desktop").write_bytes(b"\xff\x00[Desktop Entry")
c.look(); assert c.one("dead")["broken"] and c.one("loop")["broken"] and c.one("to folder")["dir"] and c.one("app.desktop")["title"] == "Dateien" and c.one("empty.desktop")["title"] == "" and "pipe.desktop" in c.at(); ok("dead links, starters, pipes")
for bad in ("", "x", "[]", "[1]", '["move",0,[["../a",1,1],[1],"x"]]', '["take",9,["a"],1,1]', '["rename",0]', '["view",0]', '["screens",["a"],["1","A","99999999999","x"]]', "null"): c.p.stdin.write(bad.encode() + b"\n")
c.p.stdin.flush(); c.view(); c.look(); assert c.p.poll() is None and c.at(); before = c.at()
os.rename(D, own / "away"); c.look(); assert not c.v[0]["there"] and not c.v[0]["items"]; os.rename(own / "away", D); assert c.look().at() == before; shutil.rmtree(D); c.look(); assert not c.v[0]["there"]; D.mkdir(); (D / "a.txt").write_text(""); assert c.look().at() == {"a.txt": before["a.txt"]}; ok("the whole folder goes and comes back")
n = c.n; [(D / f"m{x}").write_text("") for x in range(300)]; c.look(1.2); assert len(c.at()) == 301 and c.n - n < 20, c.n - n; ok(f"300 files at once: {c.n - n} messages"); c.view(url="ftp://x/"); c.look(); assert c.other[-1]["elsewhere"]
if "--measure" in sys.argv:
    c.view(); c.look(1); st = lambda: Path(f"/proc/{c.p.pid}/status").read_text(); w = lambda: sum(int(l.split()[1]) for l in st().splitlines() if "ctxt" in l); t = lambda: sum(map(int, Path(f"/proc/{c.p.pid}/stat").read_text().rsplit(")")[1].split()[11:13])); a, b = w(), t(); time.sleep(20)
    print(f"measured: 301 icons, 20 s with nothing new: {w() - a} wake-ups, {t() - b} ticks of the processor (1/100 s); memory of its own", sum(int(l.split()[1]) for l in Path(f"/proc/{c.p.pid}/smaps_rollup").read_text().splitlines() if l.startswith("Private")), "kB; program", os.path.getsize(sys.argv[1]) // 1024, "kB")
    l = []
    for _ in range(20): b = time.time(); x = Core(); x.view(); o = x.q.get(timeout=5); l.append((time.time() - b) * 1000); x.end()
    print(f"measured: start until 301 icons are known: {sorted(l)[10]:.1f} ms (middle of 20)")
c.end(); shutil.rmtree(own); print("all good")
