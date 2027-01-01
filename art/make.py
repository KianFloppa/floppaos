"""The picture as letters for src/main.rs: python3 art/make.py [columns]. Needs rsvg-convert and Pillow. A letter is twice as high as wide"""
import subprocess, sys
from pathlib import Path
from PIL import Image
here = Path(__file__).resolve().parent; cols = int(sys.argv[1]) if len(sys.argv) > 1 else 58
subprocess.run([sys.executable, here / "draw.py"], check=True)
rows = round(cols * 106 / 120 / 2); k = 12
subprocess.run(["rsvg-convert", "-w", str(cols * k), "-h", str(rows * 2 * k), here / "caracal.svg", "-o", "/tmp/caracal.png"], check=True)
im = Image.open("/tmp/caracal.png").convert("RGBA"); out = bytearray((cols, rows))
RAMP = "  .:+osS8&#@"
for y in range(rows):
    for x in range(cols):
        c = im.crop((x * k, y * 2 * k, (x + 1) * k, (y + 1) * 2 * k)); p = [q for q in c.getdata()]; n = len(p)
        solid = [q for q in p if q[3] > 127]
        if len(solid) < n * 0.14: out += bytes(4); continue
        r, g, b = (sum(q[i] for q in solid) // len(solid) for i in range(3)); light = (r * 3 + g * 6 + b) / 2550
        part = [len([q for q in c.crop(box).getdata() if q[3] > 127]) / (k * k) for box in ((0, 0, k, k), (0, k, k, 2 * k))]; side = [len([q for q in c.crop(box).getdata() if q[3] > 127]) / (k * k) for box in ((0, 0, k // 2, 2 * k), (k // 2, 0, k, 2 * k))]
        if len(solid) < n * 0.72:   # the edge: a thin letter that lies where the picture is
            up, left = part[0] > part[1] + 0.25, side[0] > side[1] + 0.25; down, right = part[1] > part[0] + 0.25, side[1] > side[0] + 0.25
            ch = "`" if up and left else "'" if up and right else "." if down and left else "," if down and right else '"' if up else "." if down else ":" if left or right else "+"
        else: ch = RAMP[min(len(RAMP) - 1, int(light ** 0.9 * len(RAMP)))]
        # dark fur has to be seen on black as well
        if ch == " ": out += bytes(4); continue
        up = max(1, 110 / max(r, g, b, 1)); out += bytes([ord(ch)] + [min(255, int(v * up)) for v in (r, g, b)])
(here.parent / "src/cat.bin").write_bytes(out); print(cols, rows)
