#!/usr/bin/env python3
"""Started inside the lab (make.sh): a Logitech receiver with a mouse, played by this file through the kernel's uhid, and the real program.
SPDX-License-Identifier: GPL-3.0-or-later"""
import json, os, select, struct, subprocess, sys, threading, time
from pathlib import Path
bad = 0
def ok(good, what, more=""):
    global bad; print("ok   " if good else "FAIL ", what, "" if good else more, flush=True); bad |= not good
two = lambda n: struct.pack(">H", n)
# reports: 2 a mouse's movement, 0x10 short and 0x11 long HID++
DESC = bytes.fromhex("05010902a1018502 0901a100 0509190129081500250195087501 8102 05010930093115812 57f750895028106 c0c0".replace(" ", "")) + bytes.fromhex(
    "0600ff0901a1018510950675081500 26ff000901 8100 0901 9100 c0".replace(" ", "")) + bytes.fromhex("0600ff0902a1018511951375081500 26ff000902 8100 0902 9100 c0".replace(" ", ""))

class Usb:
    """receiver: the mouse is number 1 behind it, as with Lightspeed; else it hangs on a cable and is number 0xff itself"""
    def __init__(s, name, new, receiver, product):
        s.name, s.new, s.receiver, s.product = name, new, receiver, product
        s.asleep, s.noise, s.asked, s.foreign = False, False, 0, False; s.off(); s.fd = None; s.plug()
    def off(s): s.dpi, s.y, s.rate, s.profile, s.lod = 800, 800, (3 if s.new else 1), 1, 2       # what a mouse is after it was switched off
    def plug(s):
        s.fd = os.open("/dev/uhid", os.O_RDWR)
        os.write(s.fd, struct.pack("<I128s64s64sHHIIII", 11, s.name.encode(), b"lab/input0", b"", len(DESC), 3, 0x046d, s.product, 0x111, 0) + DESC.ljust(4096, b"\0"))
        s.live = True; threading.Thread(target=s.run, args=(s.fd,), daemon=True).start(); time.sleep(0.6)
    def unplug(s): s.live = False; os.write(s.fd, struct.pack("<I", 1).ljust(4380, b"\0")); time.sleep(0.2); os.close(s.fd); time.sleep(0.3)
    def send(s, b): os.write(s.fd, struct.pack("<IH", 12, len(b)) + b)
    def run(s, fd):
        while s.live:
            try:
                if s.noise: s.send(bytes([2, 0, 3, 0xfd]))
                if not select.select([fd], [], [], 0.002 if s.noise else 0.2)[0]: continue
                e = os.read(fd, 4380)
            except (OSError, ValueError): return
            kind = struct.unpack("<I", e[:4])[0]
            if kind == 9: os.write(fd, struct.pack("<IIHH", 10, struct.unpack("<I", e[4:8])[0], 5, 0))
            if kind != 6: continue
            q = e[4:4 + struct.unpack("<H", e[4100:4102])[0]]
            if len(q) > 6 and q[0] in (0x10, 0x11): s.asked += 1; a = s.answer(q); a and s.send(a)
    def answer(s, q):
        to, f, fn, d = q[1], q[2], q[3] >> 4, q[4:].ljust(16, b"\0")
        if s.receiver and to == 0xff: return bytes([0x10, 0xff, 0x8f, f, q[3], 1, 0])             # the receiver speaks the older language
        if s.receiver and to != 1: return bytes([0x10, to, 0x8f, f, q[3], 8, 0])                  # nobody has this number
        if s.asleep: return None
        r = s.feature(f, fn, d)
        if s.foreign: s.send(bytes([0x11, to, f, q[3] ^ 3]) + b"\7" * 16)                         # an answer for another program comes first
        return bytes([0x11, to, 0xff, f, q[3], 2]).ljust(20, b"\0") if r is None else (bytes([0x11, to, f, q[3]]) + r).ljust(20, b"\0")[:20]
    def feature(s, f, fn, d):
        has = {0x0005: 3, 0x8100: 11, **({0x2202: 8, 0x8061: 10} if s.new else {0x2201: 7, 0x8060: 9})}; host = s.profile == 2
        match f, fn:
            case 0, 0: return bytes([has.get(struct.unpack(">H", d[:2])[0], 0)])
            case 0, 1: return bytes([4, 2, d[2]])
            case 3, 0: return bytes([len(s.name)])
            case 3, 1: return s.name.encode()[d[0]:d[0] + 16]
            case 7, 1: return b"\0" + two(100) + two(0xe000 | 50) + two(16000) + two(0)
            case 7, 2: return b"\0" + two(s.dpi) + two(800)
            case 7, 3: s.set(host, dpi=struct.unpack(">H", d[1:3])[0]); return b""
            case 8, 1: return b"\0\0\3"
            case 8, 2: return d[:3] + (two(100) + two(0xe001) + two(200) + two(0xe002) + two(500) + two(0xe005) + b"\3" if d[2] == 0 else b"\xe8" + two(0xe000 | 50) + two(32000) + two(0))
            case 8, 5: return b"\0" + two(s.dpi) + two(800) + two(s.y) + two(800) + bytes([s.lod])
            case 8, 6: s.set(host, dpi=struct.unpack(">H", d[1:3])[0], y=struct.unpack(">H", d[3:5])[0], lod=d[5]); return b""
            case 9, 0: return b"\x8b"
            case (9, 1) | (10, 2): return bytes([s.rate])
            case (9, 2) | (10, 3): s.set(host, rate=d[0]); return b""
            case 10, 1: return two(0x7f)
            case 11, 2: return bytes([s.profile])
            case 11, 1: s.profile = d[0]; return b""
    def set(s, host, **k): host and [setattr(s, a, b) for a, b in k.items()]    # with its own profile on, a mouse ignores it
def say(*a): t = time.time(); r = json.loads(subprocess.run(["floppaos-mouse", *a], capture_output=True, text=True, timeout=60).stdout); r["took"] = time.time() - t; return r
def until(f, s): 
    end = time.time() + s
    while time.time() < end:
        if f(): return True
        time.sleep(0.2)
    return f()

conf = Path("/tmp/.config"); r = say("get"); ok(not r["found"] and "plugged in" in r["reason"], "nothing plugged in: it says so", r)
for new, receiver, name in ((True, True, "PRO X SUPERLIGHT 2"), (False, True, "G305 Lightspeed"), (False, False, "G502 HERO Gaming Mouse")):
    w = f"{name}, {'receiver' if receiver else 'cable'}"; m = Usb(name, new, receiver, 0xc5fe)
    r = say("get"); ok(r["found"] and r.get("name") == name and r.get("dpi") == 800 and r.get("rate") == "1ms", f"{w}: found, with its values", r); print(f"       {r['took']:.2f} s, {len(r.get('dpiList', []))} DPI values, rates {r.get('rates')}")
    r = say("dpi", "1600"); ok(m.dpi == 1600 and r.get("dpi") == 1600 and (not new or (m.y == 1600 and m.lod == 2)), f"{w}: DPI", (r.get("dpi"), m.__dict__))
    v = "500us" if new else "2ms"; r = say("rate", v); ok(m.rate == (4 if new else 2) and r.get("rate") == v, f"{w}: polling rate", (r.get("rate"), m.rate))
    r = say("dpi", "1601" if not new else "99"); ok(m.dpi == 1600, f"{w}: a DPI it does not have changes nothing", m.dpi); r = say("rate", "nonsense"); ok(m.rate == (4 if new else 2), f"{w}: nor does a wrong rate")
    m.noise = m.foreign = True; good = [say("get") for _ in range(6)]; ok(all(g.get("dpi") == 1600 and g.get("rate") == v and g.get("name") == name for g in good), f"{w}: right while it is moved and another program talks to it", good); m.noise = m.foreign = False
    m.asleep = True; r = say("get"); ok(not r["found"] and "Move it" in r["reason"], f"{w}: asleep: it says what to do", r); m.asleep = False
    # at login
    m.off(); p = subprocess.Popen(["floppaos-mouse", "stay"]); ok(until(lambda: m.dpi == 1600 and m.rate == (4 if new else 2), 8), f"{w}: the login puts both back", m.__dict__)
    m.unplug(); m.off(); m.plug(); ok(until(lambda: m.dpi == 1600, 8), f"{w}: unplugged and plugged in: back within seconds", m.dpi)
    m.off(); ok(until(lambda: m.dpi == 1600, 40), f"{w}: switched off and on without a word: back at the next look", m.dpi)
    n = m.asked; t = Path(f"/proc/{p.pid}/stat").read_text().split()[13:15]; time.sleep(31); ok(m.asked - n <= 8 and p.poll() is None, f"{w}: quiet when nothing happens", m.asked - n)
    mem = next(l for l in open(f"/proc/{p.pid}/smaps_rollup") if l.startswith("Pss:")).split()[1]; print(f"       stays with {mem} KB, {m.asked - n} questions in half a minute"); p.kill(); p.wait(); m.unplug()
kept = (conf / "floppaos/logitech").read_text(); ok(kept.count("\n") == 3 and "1600 500us PRO X SUPERLIGHT 2" in kept, "every mouse has its own values", kept)
# somebody who comes from Solaar
(conf / "floppaos/logitech").unlink(); (conf / "solaar").mkdir(parents=True, exist_ok=True); (conf / "solaar/config.yaml").write_text("- 1.1.20\n- _NAME: G305 Lightspeed\n  dpi: 1200\n  report_rate: 4\n")
m = Usb("G305 Lightspeed", False, True, 0xc5fe); p = subprocess.Popen(["floppaos-mouse", "stay"]); ok(until(lambda: (m.dpi, m.rate) == (1200, 4), 8), "what was chosen with Solaar counts on", (m.dpi, m.rate)); p.kill(); p.wait(); m.unplug()
# a Logitech keyboard is no mouse
class Keys(Usb):
    def feature(s, f, fn, d): return b"\0" if (f, fn) == (0, 0) else super().feature(f, fn, d)
k = Keys("MX Keys", True, False, 0xb35b); r = say("get"); ok(not r["found"], "a keyboard alone is not taken for a mouse", r); m = Usb("PRO X SUPERLIGHT 2", True, True, 0xc5fe); r = say("get"); ok(r.get("name") == "PRO X SUPERLIGHT 2", "keyboard and mouse: the mouse is found", r)
sys.stdout.flush(); os._exit(bad)
