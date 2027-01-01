"""Makes tests/data/png.bin: PNG files of every kind with the pixels that must come out, for src/picture_tests.rs. Needs Pillow.
SPDX-License-Identifier: GPL-3.0-or-later
The files are written here by hand (Pillow cannot write every kind), and the pixels are checked with Pillow before they are kept. Also makes rpm.sqlite"""
import io, random, sqlite3, struct, zlib
from pathlib import Path
from PIL import Image, ImageFilter
data = Path(__file__).resolve().parent.parent / "tests/data"; R = random.Random(7); cases = []
def chunk(k, d): return struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
def paeth(a, b, c): p = a + b - c; x = [(abs(p - a), 0, a), (abs(p - b), 1, b), (abs(p - c), 2, c)]; return min(x)[2]
def filtered(rows, bpp, which):
    out = b""; up = bytes(len(rows[0]))
    for y, r in enumerate(rows):
        f = which if which < 5 else y % 5
        out += bytes([f]) + bytes((v - [0, l := r[i - bpp] if i >= bpp else 0, up[i], (l + up[i]) // 2, paeth(l, up[i], up[i - bpp] if i >= bpp else 0)][f]) & 255 for i, v in enumerate(r)); up = r
    return out
def packed(raw, how):
    z = zlib.compressobj(0 if how == "stored" else 9, zlib.DEFLATED, 15, 9, zlib.Z_FIXED if how == "fixed" else zlib.Z_DEFAULT_STRATEGY); return z.compress(raw) + z.flush()
def png(w, h, depth, kind, values, which, how, extra=b"", parts=1, lace=0):
    ch = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[kind]; rows = []
    for y in range(h):
        n = "".join(f"{v:0{depth}b}" for v in values[y * w * ch:(y + 1) * w * ch]); n += "0" * (-len(n) % 8); rows.append(int(n, 2).to_bytes(len(n) // 8, "big"))
    z = packed(filtered(rows, max(1, ch * depth // 8), which), how); cut = [z[i * len(z) // parts:(i + 1) * len(z) // parts] for i in range(parts)]
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, depth, kind, 0, 0, lace)) + chunk(b"tEXt", b"a\0b") + extra + b"".join(chunk(b"IDAT", c) for c in cut) + chunk(b"IEND", b"")
def keep(name, file, px, w, h, pillow=True):
    if pillow:
        im = Image.open(io.BytesIO(file)); im.load()
        if im.mode.startswith("I"): im = im.point(lambda v: v / 256).convert("L")  # Pillow keeps 16 bit grey; the upper half is what counts
        got = im.convert("RGBA").tobytes(); assert got == px, name
    cases.append((name, file, px, w, h))
small = lambda v, d: v >> 8 if d == 16 else v * 255 // (2 ** d - 1)
for kind, depths in ((0, (1, 2, 4, 8, 16)), (2, (8, 16)), (3, (1, 2, 4, 8)), (4, (8, 16)), (6, (8, 16))):
    for depth in depths:
        for which in range(6):
            w, h = R.randint(1, 19), R.randint(5, 11); ch = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[kind]; how = ("stored", "fixed", "dynamic")[which % 3]
            v = [min(2 ** depth - 1, (i // ch % w * 3 + i // ch // w * 5 + i % ch * 40) * (257 if depth == 16 else 1) % 2 ** depth + R.randint(0, 1)) for i in range(w * h * ch)]
            extra, px = b"", b""
            if kind == 3:
                # twice as many colours as transparencies: the rest is solid
                pal = [tuple(R.randint(0, 255) for _ in range(3)) for _ in range(2 ** depth)]; al = [R.choice((0, 90, 255)) for _ in range(2 ** depth // 2)]
                extra = chunk(b"PLTE", b"".join(map(bytes, pal))) + (chunk(b"tRNS", bytes(al)) if which % 2 else b""); al = al if which % 2 else []
                px = b"".join(bytes(pal[i]) + bytes([al[i] if i < len(al) else 255]) for i in v)
            else:
                key = tuple(v[:ch]) if which % 2 and kind in (0, 2) else None  # the first pixel's colour is see-through
                if key: extra = chunk(b"tRNS", b"".join(struct.pack(">H", k) for k in key))
                for i in range(0, len(v), ch):
                    c = v[i:i + ch]; s = [small(x, depth) for x in c]
                    px += bytes({0: lambda: s * 3 + [255], 2: lambda: s + [255], 4: lambda: [s[0]] * 3 + [s[1]], 6: lambda: s}[kind]()[:4 if not (key and tuple(c) == key) else 3]) + (b"\0" if key and tuple(c) == key else b"")
            # Pillow rounds the see-through colour to 8 bit and does not know it for 1, 2 and 4 bit grey: there the pixels are only checked by the formula above
            keep(f"kind {kind} depth {depth} filter {which} {how}", png(w, h, depth, kind, v, which, how, extra, 1 + which % 3), px, w, h, pillow=not (extra and kind in (0, 2) and depth != 8))
# bigger ones as Pillow writes them: long copies, several blocks
g = Image.effect_mandelbrot((150, 110), (-2, -1.2, 1, 1.2), 90); im = Image.merge("RGBA", (g, g.rotate(90).resize(g.size), Image.linear_gradient("L").resize(g.size), g.filter(ImageFilter.GaussianBlur(3)))); b = io.BytesIO(); im.save(b, "PNG", optimize=True); keep("Pillow, 150 x 110", b.getvalue(), im.tobytes(), 150, 110)
im = Image.new("RGB", (400, 300), (10, 200, 30)); b = io.BytesIO(); im.save(b, "PNG"); cases.append(("one colour, 400 x 300", b.getvalue(), bytes((10, 200, 30, 255)), 400, 300))
out = b""
for name, file, px, w, h in cases: out += struct.pack("<HHHII", len(name), w, h, len(file), len(px)) + name.encode() + file + px
(data / "png.bin").write_bytes(out)
(data / "interlaced.png").write_bytes(png(2, 2, 8, 0, [0, 50, 100, 200], 0, "fixed", lace=1))
# Fedora's database with the tables rpm 4.18 makes, 1234 packages and little pages, so that it has more than one level
p = data / "rpm.sqlite"; p.unlink(missing_ok=True); c = sqlite3.connect(p); c.execute("PRAGMA page_size=512")
c.execute("CREATE TABLE 'Packages' (hnum INTEGER PRIMARY KEY AUTOINCREMENT,blob BLOB NOT NULL)")
c.execute("CREATE TABLE IF NOT EXISTS 'Name' (key 'TEXT' NOT NULL, hnum INTEGER NOT NULL, idx INTEGER NOT NULL, FOREIGN KEY (hnum) REFERENCES 'Packages'(hnum))")
c.execute("CREATE INDEX 'Name_key_idx' ON 'Name'(key ASC)")
for i in range(1240): c.execute("INSERT INTO Name VALUES (?,?,0)", (f"package-{i}", i))
c.execute("DELETE FROM Name WHERE hnum % 200 = 7 AND hnum < 1100"); print("packages", c.execute("SELECT count(*) FROM Name").fetchone()[0]); c.commit(); c.close()
print(len(cases), "pictures,", len(out), "bytes")
