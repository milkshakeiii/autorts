"""Draws a stretch of a map's tiles as a plain key picture, for an image model to paint over.

    python layout.py MAP X Y [W H]     # writes layouts/MAP_X_Y.png, one tile 32 px

Low ground mid grey, high ground light grey, cliff faces near black, ramps striped,
water blue. Resources and building spots are drawn as the ground under them.
"""
import sys
from pathlib import Path
from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
MAPS = HERE.parent.parent / "maps"
T = 32
KEY = {'.': (96, 96, 96), "'": (176, 176, 176), '#': (24, 24, 24), '/': (136, 136, 136), '~': (40, 80, 170)}


def read(name):
    p = MAPS / f"{name}.txt"
    if not p.exists():
        p = HERE / "testmaps" / f"{name}.txt"  # the builder's own test maps (shapes.py)
    rows = p.read_text().splitlines()
    return [r for r in rows if r]


def ground(rows, x, y):
    """The ground under a resource or building spot: the commonest plain ground near it."""
    from collections import Counter
    c = Counter()
    for r in range(1, 6):
        for yy in range(y - r, y + r + 1):
            for xx in range(x - r, x + r + 1):
                if 0 <= yy < len(rows) and 0 <= xx < len(rows[0]) and rows[yy][xx] in ".'/":
                    c[rows[yy][xx]] += 1
        if c:
            return c.most_common(1)[0][0]
    return '.'


def draw(name, x0, y0, w=30, h=17):
    rows = read(name)
    img = Image.new("RGB", (w * T, h * T))
    d = ImageDraw.Draw(img)
    for ty in range(h):
        for tx in range(w):
            x, y = x0 + tx, y0 + ty
            ch = rows[y][x] if 0 <= y < len(rows) and 0 <= x < len(rows[0]) else '.'
            if ch not in KEY:
                ch = ground(rows, x, y)
            d.rectangle([tx * T, ty * T, tx * T + T - 1, ty * T + T - 1], fill=KEY[ch])
            if ch == '/':
                for k in range(0, T, 8):
                    d.rectangle([tx * T, ty * T + k, tx * T + T - 1, ty * T + k + 2], fill=(150, 150, 150))
    out = HERE / "layouts" / f"{name}_{x0}_{y0}.png"
    out.parent.mkdir(exist_ok=True)
    img.save(out)
    return out


if __name__ == "__main__":
    a = sys.argv[1:]
    print(draw(a[0], *map(int, a[1:])))
