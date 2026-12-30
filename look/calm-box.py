#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""The box behind what is open on the taskbar: light grey with a little room around it, instead of the accent color from edge to edge.
calm-box.py <tabbar.svgz of the Plasma style>. Its "north" pictures stay as they are: those are the chosen tab in panels (the calendar)."""
import gzip, re, sys
import xml.etree.ElementTree as E

SVG = "{http://www.w3.org/2000/svg}"
LIGHT, ROUND = 0.15, 7      # how much of the text color; how round
SIDES = {"south": (1, 3), "west": (3, 1), "east": (3, 1)}   # free room: left and right, above and below

path = sys.argv[1]
E.register_namespace("", SVG[1:-1])
# the file holds the same picture twice, one behind the other: programs only see the first
root = E.fromstring(gzip.open(path).read().split(b"</svg>")[0] + b"</svg>")
parents = {c: p for p in root.iter() for c in p}
old = [e for e in root.iter() if re.match("(south|west|east)-active-tab-", e.get("id", ""))]
if len(old) != 27:
    sys.exit(f"The Plasma style changed: {len(old)} pictures instead of 27")
for e in old:
    parents[e].remove(e)

box = E.SubElement(root, SVG + "g", {"class": "ColorScheme-Text", "fill": "currentColor", "opacity": str(LIGHT)})
for n, (side, (x, y)) in enumerate(SIDES.items()):
    w, h, r = x + ROUND, y + ROUND, ROUND
    left, top = 60 + n * 60, 10
    cols = {"left": (left, w), "": (left + w + 2, 8), "right": (left + w + 12, w)}
    rows = {"top": (top, h), "": (top + h + 2, 8), "bottom": (top + h + 12, h)}
    for rn, (cy, ch) in rows.items():
        for cn, (cx, cw) in cols.items():
            g = E.SubElement(box, SVG + "g", {"id": f"{side}-active-tab-{(rn + cn) or 'center'}"})
            # not seen, but it gives the picture its size: the free room belongs to it
            E.SubElement(g, SVG + "rect", {"x": str(cx), "y": str(cy), "width": str(cw), "height": str(ch), "opacity": "0"})
            fx, fw = (cx + x, r) if cn == "left" else (cx, r) if cn else (cx, cw)
            fy, fh = (cy + y, r) if rn == "top" else (cy, r) if rn else (cy, ch)
            if rn and cn:       # a quarter of a circle
                mx, my = fx + (r if cn == "left" else 0), fy + (r if rn == "top" else 0)
                ex, ey = fx + (0 if cn == "left" else r), fy + (0 if rn == "top" else r)
                turn = int((cn == "left") == (rn == "top"))
                E.SubElement(g, SVG + "path", {"d": f"M{mx} {my}H{ex}A{r} {r} 0 0 {turn} {mx} {ey}Z"})
            else:
                E.SubElement(g, SVG + "rect", {"x": str(fx), "y": str(fy), "width": str(fw), "height": str(fh)})
root.set("width", "240"); root.set("height", "60")
with open(path, "wb") as f, gzip.GzipFile(fileobj=f, mode="wb", mtime=0, filename="") as z:
    z.write(E.tostring(root))
