"""Decorations scattered over a built map (tbn.py), by seed.

Superseded for the maps built by rule (2026-12-17): Henry found every prop on a south-facing cliff broke
the illusion, so the props are now laid by Nano Banana (rules/nbprops.py). This stays for rules/build.py's
default, and for the quilted maps.

Units are drawn over the terrain, so a tall decoration (a palm, a big boulder, a rib cage) stands only
on a cliff tile, where no unit can be: its foot at the foot of the cliff face the camera sees there,
before the low ground a unit would stand on. Small and flat ones scatter over open ground, in clumps,
each wholly over one class as the map is drawn. None go on ramps, water, resources or building spots,
or next to them.
"""
import random
from pathlib import Path

import numpy as np
from PIL import Image

from layout import read
import sig

HERE = Path(__file__).resolve().parent
T = 32


def tinted(a):
    """Whether the background's pink shows in it (a vent's smoke drew pink); violet crystals are bluer."""
    r, g, b = (a[..., i].astype(int) for i in range(3))
    m = a[..., 3] > 0
    return ((r > 170) & (r - g > 60) & (b - g > 30) & (r >= b - 10) & m).sum() > 3


def sprites(theme):
    out = []
    for p in sorted((HERE / "decor" / theme).glob("*.png")):
        a = np.array(Image.open(p).convert("RGBA"))
        if tinted(a):
            continue
        h, w = a.shape[:2]
        kind = "flat" if h < 0.45 * w and h <= 24 else "tall" if h > 34 or w > 44 else "small"
        out.append((p.stem, a, kind))
    return out


def pick(rng, pool):
    """Smaller ones more often: weight by one over the area."""
    w = [1.0 / max(40, (s[1][..., 3] > 0).sum()) for s in pool]
    return rng.choices(pool, w)[0]


def fits(g, x, y, a, kind, cls, lab=None):
    """Whether a decoration with its foot at (x, y) lies wholly over tiles of class cls, and over
    pixels of that class as the map is drawn (lab), with a few px to spare."""
    h, w = a.shape[:2]
    top = y - h if kind != "flat" else y - h // 2
    bottom = top + h
    for ty in range(max(0, top // T), min(len(g), (bottom - 1) // T + 1)):
        for tx in range(max(0, (x - w // 2) // T), min(len(g[0]), (x + w - w // 2 - 1) // T + 1)):
            if g[ty][tx] != cls:
                return False
    if lab is not None:
        l, r = max(0, x - w // 2 - 3), min(lab.shape[1], x + w - w // 2 + 3)
        if not (lab[max(0, top - 3):min(lab.shape[0], bottom + 3), l:r] == ord(cls)).all():
            return False
    return True


def cliff_foot(lab, x, y0, y1):
    """Where the face in column x, between rows y0 and y1, meets the ground below, if it is a full
    cliff's height there; else None."""
    col = lab[y0:y1, x] == ord("F")
    if not col.any():
        return None
    bottom = y0 + int(np.flatnonzero(col)[-1]) + 1
    top = bottom
    while top > 0 and lab[top - 1, x] == ord("F"):
        top -= 1
    if bottom - top < 24 or bottom >= lab.shape[0] or lab[bottom, x] not in (ord("L"), ord("W")):
        return None
    return bottom


def keep_clear(rows, x, y, r=1):
    for yy in range(y - r, y + r + 1):
        for xx in range(x - r, x + r + 1):
            if 0 <= yy < len(rows) and 0 <= xx < len(rows[0]) and rows[yy][xx] in "/~ME12B":
                return True
    return False


def decorate(img, mapname, theme, seed=1, small_every=7.0, tall_share=0.22, free=None):
    """free, if given: the px a decoration may stand on (it is left out where any of its foot is not)."""
    rows = read(mapname)
    g = sig.classes(mapname)
    import tbn
    lab = tbn.map_labels(mapname) if tbn.KEYSET.startswith("view") else None
    th, tw = len(g), len(g[0])
    rng = random.Random(seed)
    sp = sprites(theme)
    by = {k: [s for s in sp if s[2] == k] for k in ("flat", "small", "tall")}
    # clumps: a coarse noise field, so small things gather in places and leave others bare
    noise = np.array([[rng.random() for _ in range(tw // 4 + 2)] for _ in range(th // 4 + 2)])
    from scipy.ndimage import zoom
    clump = zoom(noise, 4, order=1)[:th, :tw]
    placed = []
    for y in range(th):
        for x in range(tw):
            c = g[y][x]
            if c == "C":
                below = g[y + 1][x] if y + 1 < th else "C"
                if below == "L" and rng.random() < tall_share and by["tall"]:
                    s = pick(rng, by["tall"])
                    px = x * T + rng.randint(4, T - 4)
                    foot = y * T + T - rng.randint(0, 3)
                    if lab is not None:
                        foot = cliff_foot(lab, px, y * T, min(lab.shape[0], y * T + T + 8))
                        if foot is None:
                            continue
                        foot += rng.randint(0, 2)
                    if free is not None and not free[min(foot, free.shape[0] - 1), px]:
                        continue
                    placed.append((px, foot, s))
                continue
            if c not in "LH" or keep_clear(rows, x, y):
                continue
            if rng.random() < clump[y, x] ** 2 * 3 / small_every:
                pool = by["small"] if rng.random() < 0.85 or not by["flat"] else by["flat"]
                s = pick(rng, pool)
                px, py = x * T + rng.randint(6, T - 6), y * T + rng.randint(10, T - 2)
                if fits(g, px, py, s[1], s[2], c, lab):
                    if free is not None:
                        hw = s[1].shape[1] // 2
                        if not free[min(py, free.shape[0] - 1), max(px - hw, 0):px + hw + 1].all():
                            continue
                    placed.append((px, py, s))
    out = Image.fromarray(img).convert("RGBA")
    for x, y, (name, a, kind) in sorted(placed, key=lambda p: p[1]):
        h, w = a.shape[:2]
        top = y - h if kind != "flat" else y - h // 2
        out.alpha_composite(Image.fromarray(a), (int(x - w // 2), int(top)))
    return np.array(out.convert("RGB")), placed


def palette(img, n=48, seed=0):
    """The picture in n colours of its own (median cut, refined by k-means)."""
    im = Image.fromarray(img)
    return np.array(im.quantize(n, method=Image.Quantize.MEDIANCUT, kmeans=4, dither=Image.Dither.NONE).convert("RGB"))
