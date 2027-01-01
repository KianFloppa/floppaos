"""Draws what a terminal would show: python3 tools/png.py "the typed line" picture.png < output. Needs Pillow. SPDX-License-Identifier: GPL-3.0-or-later"""
import re, subprocess, sys
from PIL import Image, ImageDraw, ImageFont
font = lambda q: ImageFont.truetype(subprocess.run(["fc-match", "-f", "%{file}", q], capture_output=True, text=True).stdout, 22)
F, B = font("monospace"), font("monospace:bold"); cw = F.getlength("M"); ch = int(cw * 2)
P = [(35, 35, 40), (239, 83, 80), (102, 187, 106), (230, 184, 66), (77, 140, 240), (186, 104, 200), (61, 190, 200), (205, 205, 210), (100, 100, 108), (255, 120, 115), (130, 224, 140), (255, 214, 100), (120, 170, 255), (220, 155, 235), (110, 222, 230), (255, 255, 255)]
L = [sys.argv[1]] + sys.stdin.read().rstrip("\n").split("\n"); wide = max(len(re.sub(r"\x1b\[[\d;]*m", "", l)) for l in L) + 4
im = Image.new("RGB", (int(cw * wide), ch * (len(L) + 1)), (18, 18, 22)); d = ImageDraw.Draw(im); y = ch // 2
for l in L:
    x, fg, bg, b = cw, (230, 230, 230), None, False
    for m in re.finditer(r"\x1b\[([\d;]*)m|(.)", l):
        if m[2] is None:
            a = [int(v or 0) for v in m[1].split(";")]
            while a:
                c = a.pop(0)
                if c == 0: fg, bg, b = (230, 230, 230), None, False
                elif c == 1: b = True
                elif c == 38: fg = tuple(a[1:4]); a = a[4:]
                elif c == 48: bg = tuple(a[1:4]); a = a[4:]
                elif c == 49: bg = None
                elif 30 <= c <= 37: fg = P[c - 30]
                elif 40 <= c <= 47: bg = P[c - 40]
                elif 100 <= c <= 107: bg = P[c - 92]
            continue
        X = (round(x), round(x + cw) - 1); half = ch // 2
        if bg and m[2] not in "▀▄": d.rectangle((X[0], y, X[1], y + ch - 1), fill=bg)
        if m[2] in "▀▄":
            for c, t in ((fg if m[2] == "▀" else bg, 0), (bg if m[2] == "▀" else fg, half)):
                if c: d.rectangle((X[0], y + t, X[1], y + t + half - 1 + (ch % 2 if t else 0)), fill=c)
        else: d.text((x, y + 1), m[2], font=B if b else F, fill=fg)
        x += cw
    y += ch
im.quantize(255, dither=Image.Dither.NONE).save(sys.argv[2], optimize=True)
