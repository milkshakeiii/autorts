"""The arena's floor and platform tops drawn by rule (2026-12-20).

Henry's arena: "medium-to-light grey with black highlights and straight lines for texture". Nano Banana painted
it as grey panels of different sizes with thin dark seams. Quilted from those paintings in 48 px patches, the
seams broke off and jogged where patches met, so here the panels are drawn by rule instead, as the paintings
draw them:
- flat grey rectangles 24 to 64 px across on an 8 px grid, some a shade lighter or darker;
- a 1 px dark seam between them;
- now and then: bolt dots in the corners, a short tab along an edge, a short slot by a side, an inset line, a
  small 45 degree cut across a corner.

The greys are the paintings' own, measured on their plain floor and platform tops (readback.labels): floor
116 to 148 round 128, darker panels near 92, seams near 63; platforms 172 to 176, lighter panels near 196.
Panels far off the base, as often as the paintings have them, speckled the whole map: these keep closer.
Henry then asked for it "less like stone/concrete and more like a holographic arena", and picked hexagons of
seven patterns shown him (2026-12-20). The wall face (wall) and the pits (pit) are drawn by rule as well: cut
from the paintings, the wall's blocks of mixed sizes and the pits' odd box shapes read as machinery and stone.

    python rules/panels.py THEME MAP        # bakes/layers/THEME_MAP_L.png, _H.png and _W.png
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import view  # noqa: E402

HERE = Path(__file__).resolve().parent.parent

# per class: the panels' base grey, how much each tone is lighter or darker and how often, the seam's grey
STYLE = {
    "L": dict(base=128, tones=((-24, 0.04), (-8, 0.22), (0, 0.48), (6, 0.19), (12, 0.07)), seam=66),
    "H": dict(base=174, tones=((-12, 0.05), (-4, 0.24), (0, 0.48), (8, 0.16), (16, 0.07)), seam=104),
}
UNIT, LO, HI = 8, 3, 8   # the grid, and a panel's least and most size in grid steps
LAYOUT = "hex"           # how the panels are laid: see rects and pattern. Henry's pick (2026-12-20) of seven
                         # shown him: "F: hexagons"
EVEN = {"L": ((-6, 0.18), (0, 0.64), (6, 0.18)), "H": ((-5, 0.18), (0, 0.64), (6, 0.18))}   # the regular layouts' tones


def rects(h, w, rng, layout=None):
    """The whole h x w split into panels.
    bsp: each piece cut on the grid, the longer way mostly, until it is at most HI steps each way; smaller
    ones cut again now and then (the paintings' way: like stone paving, Henry found).
    grid: one 32 px square to a tile. plates: 64 px squares on every other tile line, each whole, halved or
    quartered. rows: rows a tile high of plates two tiles long, each row set half a plate along."""
    layout = layout or LAYOUT
    if layout == "grid":
        return [(x, y, min(x + 32, w), min(y + 32, h)) for y in range(0, h, 32) for x in range(0, w, 32)]
    if layout == "plates":
        out = []
        for y in range(0, h, 64):
            for x in range(0, w, 64):
                x1, y1 = min(x + 64, w), min(y + 64, h)
                r = rng.random()
                if r < 0.45:
                    out.append((x, y, x1, y1))
                elif r < 0.65:
                    out += [(x, y, x1, y + 32), (x, y + 32, x1, y1)]
                elif r < 0.85:
                    out += [(x, y, x + 32, y1), (x + 32, y, x1, y1)]
                else:
                    out += [(x, y, x + 32, y + 32), (x + 32, y, x1, y + 32), (x, y + 32, x + 32, y1), (x + 32, y + 32, x1, y1)]
        return [(a, b, c, d) for a, b, c, d in out if c > a and d > b]
    if layout == "rows":
        out = []
        for i, y in enumerate(range(0, h, 32)):
            for x in range(-32 * (i % 2), w, 64):
                out.append((max(x, 0), y, min(x + 64, w), min(y + 32, h)))
        return [(a, b, c, d) for a, b, c, d in out if c > a and d > b]
    out, todo = [], [(0, 0, w, h)]
    while todo:
        x0, y0, x1, y1 = todo.pop()
        pw, ph = x1 - x0, y1 - y0
        can_x, can_y = pw >= 2 * LO * UNIT, ph >= 2 * LO * UNIT
        must = pw > HI * UNIT or ph > HI * UNIT
        if not (can_x or can_y) or not (must or rng.random() < 0.35):
            out.append((x0, y0, x1, y1))
            continue
        across = can_x and (not can_y or (pw >= ph if rng.random() < 0.8 else rng.random() < 0.5))
        size = pw if across else ph
        k = int(rng.integers(LO, size // UNIT - LO + 1)) * UNIT
        if across:
            todo += [(x0, y0, x0 + k, y1), (x0 + k, y0, x1, y1)]
        else:
            todo += [(x0, y0, x1, y0 + k), (x0, y0 + k, x1, y1)]
    return out


PATTERNS = ("graph", "holo", "hex", "octo")


def pattern(h, w, c, layout):
    """Flat grey, one tone everywhere, ruled by exact geometry on the tiles' grid (Henry, 2026-12-20: "a more
    geometric pattern ... less like stone/concrete and more like a holographic arena"):
    graph: fine lines every 8 px, bold ones on every tile line, a mark where bold lines cross;
    holo: graph, each bold line with a light line beside it, and faint scanlines;
    hex: hexagons 36 px across, every third one a shade lighter;
    octo: octagons two tiles across, a small diamond where four meet, a faint octagon inside each."""
    st = STYLE[c]
    base, seam = float(st["base"]), float(st["seam"])
    yy, xx = np.mgrid[0:h, 0:w]
    img = np.full((h, w), base, np.float32)
    if layout in ("graph", "holo"):
        fine = (xx % 8 == 0) | (yy % 8 == 0)
        bold = (xx % 32 == 0) | (yy % 32 == 0)
        img[fine] = base - 0.22 * (base - seam)
        img[bold] = seam
        cross = (np.abs((xx + 16) % 32 - 16) <= 2) & (np.abs((yy + 16) % 32 - 16) <= 2)
        img[cross] = seam
        if layout == "holo":
            glow = ((xx % 32 == 1) | (yy % 32 == 1)) & ~cross
            img[glow] = np.minimum(base + 26, 235)
            img[(yy % 3 == 2) & ~bold & ~glow & ~fine] -= 3
    elif layout == "hex":
        R = 18.0   # flat-topped: 36 px across corner to corner
        q = (2 / 3 * xx) / R
        r = (-1 / 3 * xx + np.sqrt(3) / 3 * yy) / R
        cx, cz = q, r
        cy = -cx - cz
        rx, ry, rz = np.round(cx), np.round(cy), np.round(cz)
        dx, dy, dz = np.abs(rx - cx), np.abs(ry - cy), np.abs(rz - cz)
        fix_x = (dx > dy) & (dx > dz)
        fix_y = ~fix_x & (dy > dz)
        rx = np.where(fix_x, -ry - rz, rx)
        ry = np.where(fix_y, -rx - rz, ry)
        rz = np.where(~fix_x & ~fix_y, -rx - ry, rz)
        hid = (rx.astype(np.int64) * 73856093) ^ (rz.astype(np.int64) * 19349663)
        lighter = ((rx - rz) % 3 == 0)
        img[lighter] = base + 6
        edge = np.zeros((h, w), bool)
        edge[:, 1:] |= hid[:, 1:] != hid[:, :-1]
        edge[1:, :] |= hid[1:, :] != hid[:-1, :]
        img[edge] = seam
    elif layout == "octo":
        P, k = 64, 18   # cell, and how far each corner is cut
        u, v = xx % P, yy % P
        du, dv = np.minimum(u, P - u), np.minimum(v, P - v)   # distance to the cell's nearest edge, each way
        diamond = du + dv < k
        img[diamond] = base - 0.35 * (base - seam)
        outline = ((du + dv == k) | (du + dv == k - 1)) | (((u == 0) | (v == 0)) & (du + dv >= k))
        img[outline] = seam
        inner = (np.maximum(np.abs(u - P / 2), np.abs(v - P / 2)) == P / 2 - 9) & (du + dv > k + 9)
        inner |= (du + dv == k + 13) & (du >= 9) & (dv >= 9)
        img[inner] = base - 0.25 * (base - seam)
    return np.repeat(np.clip(img, 0, 255).astype(np.uint8)[..., None], 3, 2)


def wall(n=2816, fh=36):
    """The arena's wall face by rule, as one strip fh rows high (build.face_strip's shape): flat grey, ruled
    into bands by grooves each with a lit edge under it, a seam every tile along, the foot a little darker."""
    img = np.full((fh, n), 96.0, np.float32)
    u = np.arange(n)
    for v in (fh // 3, 2 * fh // 3):
        img[v] = 58
        img[v + 1] = 118
    img[:, u % 32 == 0] = 58
    img[:, u % 32 == 1] = np.minimum(img[:, u % 32 == 1] + 18, 130)
    img[fh - 3:] -= 14
    img[:2] += 16
    return np.repeat(np.clip(img, 0, 255)[..., None], 3, 2)


def pit(h, w):
    """The arena's pits by rule: glossy near-black, the floor's tile grid faint under the surface, and a few
    long straight streaks of light across it at 45 degrees."""
    yy, xx = np.mgrid[0:h, 0:w]
    img = np.zeros((h, w, 3), np.float32) + np.array([24, 25, 29], np.float32)
    grid = (xx % 32 == 0) | (yy % 32 == 0)
    img[grid] += 9
    d = (xx + yy) % 160
    img[(d == 0) | (d == 1)] += 26
    img[(d == 5)] += 12
    return np.clip(img, 0, 255)


def draw(h, w, c, seed, layout=None):
    layout = layout or LAYOUT
    if layout in PATTERNS:
        return pattern(h, w, c, layout)
    st = STYLE[c]
    rng = np.random.default_rng(seed)
    img = np.zeros((h, w), np.float32)
    seam = float(st["seam"])
    ds, ps = zip(*(st["tones"] if layout == "bsp" else EVEN[c]))
    ps = np.array(ps) / sum(ps)
    regular = layout != "bsp"
    for x0, y0, x1, y1 in rects(h, w, rng, layout):
        g = st["base"] + ds[rng.choice(len(ds), p=ps)]
        img[y0:y1, x0:x1] = g
        img[y0, x0:x1] = seam
        img[y0:y1, x0] = seam
        pw, ph = x1 - x0, y1 - y0
        dark = 0.5 * g + 0.5 * seam
        light = min(g + 18, 235)
        if regular:
            # the same few marks, placed the same way: bolts in every whole plate's corners, an inset line on
            # one panel in eight
            if (x1 - x0) >= 32 and (y1 - y0) >= 32 and (layout != "plates" or (pw, ph) == (64, 64)):
                for bx, by in ((x0 + 3, y0 + 3), (x1 - 4, y0 + 3), (x0 + 3, y1 - 4), (x1 - 4, y1 - 4)):
                    img[by, bx] = dark
            if rng.random() < 0.125 and pw >= 32 and ph >= 32:
                k = 6
                img[y0 + k, x0 + k:x1 - k] = dark
                img[y1 - k, x0 + k:x1 - k + 1] = dark
                img[y0 + k:y1 - k, x0 + k] = dark
                img[y0 + k:y1 - k, x1 - k] = dark
            continue
        if rng.random() < 0.3:     # bolts in the corners
            for bx, by in ((x0 + 3, y0 + 3), (x1 - 3, y0 + 3), (x0 + 3, y1 - 3), (x1 - 3, y1 - 3)):
                img[by, bx] = dark
        if rng.random() < 0.25 and pw >= 20:     # a tab along the top or bottom edge
            n = int(rng.integers(6, min(14, pw - 8) + 1))
            tx = x0 + int(rng.integers(4, pw - n - 3))
            ty = y0 + 2 if rng.random() < 0.5 else y1 - 3
            img[ty, tx:tx + n] = dark
            img[ty + 1, tx:tx + n] = light
        if rng.random() < 0.12 and ph >= 20:     # a slot by a side
            n = int(rng.integers(8, min(14, ph - 8) + 1))
            ty = y0 + int(rng.integers(4, ph - n - 3))
            tx = x0 + 3 if rng.random() < 0.5 else x1 - 4
            img[ty:ty + n, tx] = dark
        if rng.random() < 0.12 and pw >= 32 and ph >= 32:   # an inset line
            k = 5
            img[y0 + k, x0 + k:x1 - k] = dark
            img[y1 - k, x0 + k:x1 - k + 1] = dark
            img[y0 + k:y1 - k, x0 + k] = dark
            img[y0 + k:y1 - k, x1 - k] = dark
        if rng.random() < 0.15:    # a small cut across a corner
            n = int(rng.integers(4, 7))
            for i in range(n):
                img[y0 + 1 + i, x0 + n - i] = seam
    return np.repeat(np.clip(img, 0, 255).astype(np.uint8)[..., None], 3, 2)


def build(theme, m, classes="LHW"):
    from ground import layer_path
    h, w = view.view_labels(m).shape
    for i, c in enumerate(classes):
        out = layer_path(theme, m, c)
        out.parent.mkdir(parents=True, exist_ok=True)
        a = pit(h, w).astype(np.uint8) if c == "W" else draw(h, w, c, seed=101 + i)
        Image.fromarray(a).save(out)
        print(theme, m, c, "by rule", flush=True)


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    build(sys.argv[1], sys.argv[2])
