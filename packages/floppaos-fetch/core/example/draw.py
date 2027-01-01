"""Draws balloon.png, a picture to try --picture with. Needs Pillow. SPDX-License-Identifier: GPL-3.0-or-later"""
from pathlib import Path
from PIL import Image, ImageDraw
S = 4; W, H = 480, 560; im = Image.new("RGBA", (W * S, H * S)); d = ImageDraw.Draw(im); s = lambda *v: [x * S for x in v]
# the balloon: round above, narrow below, in stripes that get thinner to the sides
shape = Image.new("L", im.size); m = ImageDraw.Draw(shape); m.ellipse(s(30, 10, 450, 410), fill=255); m.polygon(s(62, 300, 418, 300, 286, 452, 194, 452), fill=255)
stripes = Image.new("RGBA", im.size, "#e8503a"); t = ImageDraw.Draw(stripes)
for r, c in ((210, "#e8503a"), (168, "#f6c445"), (118, "#2f9c95"), (62, "#fff3dc")): t.ellipse(s(240 - r, -40, 240 + r, 560), fill=c)
light = Image.new("RGBA", im.size); ImageDraw.Draw(light).ellipse(s(90, 40, 250, 200), fill=(255, 255, 255, 60)); stripes.alpha_composite(light); im.paste(stripes, (0, 0), shape)
for a, b in ((200, 206), (280, 274)): d.line(s(a, 450, b, 496), fill="#8a5a34", width=6 * S)
d.rounded_rectangle(s(194, 444, 286, 458), 5 * S, fill="#b23524"); d.rounded_rectangle(s(198, 490, 282, 550), 10 * S, fill="#9a6537"); d.rounded_rectangle(s(192, 486, 288, 502), 6 * S, fill="#c98a52")
im.resize((W, H), Image.LANCZOS).quantize(128).save(Path(__file__).with_name("balloon.png"), optimize=True)
