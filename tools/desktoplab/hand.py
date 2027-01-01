# SPDX-License-Identifier: GPL-3.0-or-later
"""A hand for the lab: moves the mouse, clicks, turns the wheel, presses keys, over KWin's fake input. hand.py "move 100 200" "click" "right" "middle" "wheel -1" "key 1" "hold 125" "let 125" "sleep 0.5" "down" "up" """
import os, socket, struct, sys, time
s = socket.socket(socket.AF_UNIX); s.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"], os.environ.get("WAYLAND_DISPLAY", "wayland-0"))); buf = b""
def send(o, op, b=b""): s.sendall(struct.pack("=II", o, (8 + len(b)) << 16 | op) + b)
def text(t): b = t.encode() + b"\0"; return struct.pack("=I", len(b)) + b + b"\0" * (-len(b) % 4)
u = lambda *n: struct.pack("=" + "i" * len(n), *n)
send(1, 1, u(2)); send(1, 0, u(3)); fake = None
def round_(cb):
    global buf, fake
    while True:
        while len(buf) >= 8 and len(buf) >= struct.unpack_from("=I", buf, 4)[0] >> 16:
            o, x = struct.unpack_from("=II", buf); n = x >> 16; m, buf = buf[8:n], buf[n:]
            if o == 1 and x & 0xffff == 0: raise SystemExit(f"no: {m}")
            if o == 2 and x & 0xffff == 0:
                g, l = struct.unpack_from("=II", m); name = m[8:8 + l - 1].decode()
                if name == "org_kde_kwin_fake_input": v = struct.unpack_from("=I", m, 8 + (l + 3) // 4 * 4)[0]; fake = (g, name, min(v, 4))
            if o == cb: return
        buf += s.recv(65536)
round_(3); assert fake, "no fake input"; send(2, 0, u(fake[0]) + text(fake[1]) + u(fake[2], 4)); send(4, 0, text("hand") + text("test"))
cb = 5
def button(b, on): send(4, 2, u(b, on))
f = lambda v: int(float(v) * 256)
for a in sys.argv[1:]:
    w = a.split()
    if w[0] == "move": send(4, 9, u(f(w[1]), f(w[2])))
    elif w[0] in ("click", "right", "middle"): b = {"click": 272, "right": 273, "middle": 274}[w[0]]; button(b, 1); send(1, 0, u(cb)); round_(cb); time.sleep(.03); button(b, 0)
    elif w[0] in ("down", "up"): button(272, int(w[0] == "down"))
    elif w[0] == "wheel": send(4, 3, u(0, f(-15 * int(w[1]))))
    elif w[0] == "key": send(4, 10, u(int(w[1]), 1)); send(4, 10, u(int(w[1]), 0))
    elif w[0] in ("hold", "let"): send(4, 10, u(int(w[1]), int(w[0] == "hold")))
    elif w[0] == "sleep": time.sleep(float(w[1]))
    send(1, 0, u(cb)); round_(cb); time.sleep(.02)
