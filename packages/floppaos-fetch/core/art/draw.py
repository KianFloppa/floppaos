"""Draws the caracal (art/caracal.svg): left half, mirrored. Our own drawing, no photo in it"""
import re
from pathlib import Path
def mir(d): return re.sub(r'(-?\d+(?:\.\d+)?) (-?\d+(?:\.\d+)?)', lambda m: f"{120-float(m[1]):g} {m[2]}", d)
L = []
def both(d, c, w=0): [L.append(f'<path d="{x}" ' + (f'fill="none" stroke="{c}" stroke-width="{w}" stroke-linecap="round"' if w else f'fill="{c}"') + '/>') for x in (d, mir(d))]
def one(d, c, w=0): L.append(f'<path d="{d}" ' + (f'fill="none" stroke="{c}" stroke-width="{w}" stroke-linecap="round"' if w else f'fill="{c}"') + '/>')
# shoulders
one("M6 112 Q12 92 30 84 Q60 74 90 84 Q108 92 114 112 Z", "#b27b49"); one("M36 86 Q60 76 84 86 Q82 104 60 110 Q38 104 36 86 Z", "#dcb78f")
# ears: wide apart, black behind, white hair inside, the tufts hang outwards
both("M29 46 Q20 34 17 16 Q9 8 2 15 Q5 5 15 7 Q21 7 26 13 Q38 22 47 33 Z", "#55504f"); both("M5 20 Q8 11 15 9", "#55504f", 2.6)
both("M29 43 Q22 30 21 16 Q31 23 40 33 Z", "#f3ebe6"); both("M29 39 Q25 29 25 22 Q31 27 35 33 Z", "#c9b3b6")
# the head, broad and heavy
one("M60 28 Q40 27 32 40 Q27 50 25 62 Q22 78 34 86 Q46 95 60 95 Q74 95 86 86 Q98 78 95 62 Q93 50 88 40 Q80 27 60 28 Z", "#d9924f")
one("M60 29 Q48 29 42 36 Q52 40 54 62 L66 62 Q68 40 78 36 Q72 29 60 29 Z", "#b8743a")
both("M27 62 Q32 74 42 78 Q36 86 33 84 Q24 77 27 62 Z", "#dba877")
# white: beside the nose up to the eyes, under the eyes, the muzzle
both("M49 41 Q54 44 55 52 L55 62 Q50 56 49 50 Z", "#fff8ef"); both("M33 53 Q40 61 48 58 Q42 65 35 60 Z", "#fff8ef")
one("M60 67 Q46 67 41 76 Q42 88 60 92 Q78 88 79 76 Q74 67 60 67 Z", "#fff8ef")
# black: over the eyes, and where the whiskers grow
both("M45 33 Q49 34 48 41 Q45 42 44 39 Z", "#2a2221"); both("M39 72 Q46 68 52 73 Q54 79 49 82 Q41 82 39 76 Z", "#2a2221")
# sleepy eyes
both("M34 51 Q41 44 50 51 Q49 57 43 57 Q37 56 34 51 Z", "#2a2221"); both("M39 50.500 L48 50.500 Q48 55.500 43.500 55.500 Q39.500 55 39 50.500 Z", "#b9e2ee"); both("M42 50.500 L46 50.500 L46 54.300 L42 54.300 Z", "#0c0a0a"); both("M50 52 L54 64", "#4a3022", 2.2)
# nose and mouth
one("M52 65 Q60 61 68 65 Q66 72 60 74 Q54 72 52 65 Z", "#b98a88"); both("M54 67 Q56 66 58 69", "#3d2625", 1.6); one("M60 74 L60 80", "#2a2221", 2.2); both("M60 80 Q55 86 49 84", "#2a2221", 2.2)
# the gold chain
for i in range(15):
    import math
    t = i / 14; x = 27 + 66 * t; y = 88 + 20 * math.sin(math.pi * t); L.append(f'<ellipse cx="{x:.1f}" cy="{y:.1f}" rx="3.4" ry="2.9" fill="none" stroke="#ffd23c" stroke-width="2.6"/>')
Path(__file__).with_name("caracal.svg").write_text('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 4 120 106">\n' + "\n".join(L) + "\n</svg>\n")
