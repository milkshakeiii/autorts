"""A map's terrain built by rule (Henry chose this on 2026-12-17 over quilting pieces of paintings: "rules look
WAY better").

What comes from NB3's paintings is only texture: plain ground, plateau top and water (rules/ground.py), and
a strip of cliff face cut from the paintings' straight faces (strips.py). Everything else is drawn the same
way everywhere, so a fix to a rule holds on every map and both themes:

- the map's edges, as the camera sees them (view.py), with a wobble of a pixel or two;
- cliff faces: the strip mapped along each face, its columns upright, shaded by how far each turns from the sun;
- ramps: stairs, one kind whichever way they run, steps 11 px apart square to the way the ramp runs. Going
  east or west, a stepped side wall under the south edge. Going down toward the camera, each step's riser in
  the stairs' own stone, shaded. Going down away from it, no dark lines, only each step's edge lit. Shaded as
  a slope by the sun, and no craters or pebbles on them;
- rim stones along every edge of every plateau top, but where a ramp comes up, and one outline round it all;
- water: lighter in bands toward the shore, a foam line at the edge, the land damp beside it;
- shadows cast from one sun (light travelling AZIMUTH degrees below the screen's x axis, ELEVATION up).

    python rules/build.py THEME MAP [TX0,TY0,TX1,TY1] [--ew=flat|steps|shade|both] [--tag=NAME] [--props=none]
        # bakes/rules/THEME_MAP[_NAME]_raw.png, then decorated (place.py) and cut to 48 colours as
        # THEME_MAP[_NAME].png. --props=none: no decorations; THEME_MAP_bare.png and where props may stand,
        # THEME_MAP_ground.png, for Nano Banana to lay the props (rules/nbprops.py), as the maps now are.
"""
import math
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import contourpy
import numpy as np
from matplotlib.path import Path as MPath
from PIL import Image
from scipy.ndimage import (binary_dilation, binary_fill_holes, binary_opening, distance_transform_cdt, distance_transform_edt,
                           gaussian_filter, label as components)

import place
import readback
import sig
import tbn
import view
from ground import layer_path
from strips import runs

FH = view.FACE_H
L_, H_, F_, E_, R_, W_ = (ord(c) for c in "LHFERW")
CROSS = np.array([[0, 1, 0], [1, 1, 1], [0, 1, 0]], bool)
AZIMUTH, ELEVATION = 35.0, 50.0       # the sun: upper left, fairly high
# per theme: the outline's ink, what a shadow multiplies by, the water's edge (foam, or frost on the moon's
# ice), the land beside water (damp and darker, or frosted and lighter), and whether a ramp's path has its
# grass cleared
LOOK = {"pre": dict(ink=(62, 34, 34), shade=(0.64, 0.66, 0.78), foam=(214, 226, 214), shore=0.86, path_clear=True,
                   unblot={}),
        "moon": dict(ink=(30, 34, 50), shade=(0.54, 0.57, 0.70), foam=(226, 236, 246), shore=1.08, path_clear=False,
                    unblot={"W": 16, "H": 14}),   # light blots no ground layer should have: how far above its median
        # Henry (2026-12-20): "a muddy, underground one, and an abstract holographic arena one (can still have
        # shadows, i'm thinking medium-to-light grey with black highlights and straight lines for texture...)".
        # Their colours here are Claude's, from their paintings.
        "cave": dict(ink=(38, 26, 18), shade=(0.58, 0.57, 0.64), foam=(124, 112, 80), shore=0.84, path_clear=False,
                    unblot={"H": (12, -18)}),   # its plateau paintings had bits of cliff face in them
        # the arena: plateaus and water cut straight, corners at 45 degrees, no wobble; a straight lip along each
        # top's edge, not stones; a crisp light line round the black pit, no shallows (rim, bands, foam_whole)
        "arena": dict(ink=(20, 20, 22), shade=(0.60, 0.60, 0.64), foam=(196, 198, 202), shore=1.0, path_clear=False,
                     unblot={}, straight=True, rim="lip", bands=(0.0, 0.0, 0.0), foam_whole=True,
                     grain=0.0, face="ruled")}   # no grain on its stairs (it read as concrete); its wall by rule
# The arena's outlines: the same smoothed outline as every theme's, cut into straight facets that stay within
# FACET_TOL px of it, so a staircase of tiles is one straight line at its own angle, a round end a few facets, and a
# feature mirrored on the map comes out mirrored. Tried first (2026-12-20): corners cut at 45 degrees (a diagonal a
# little steeper than 45 degrees, as canyon's is, jogged a whole tile every few tiles and read as teeth), and the
# tiles' own outline simplified (which corners stayed hung on where the trace began: canyon's two mirrored pits
# came out as different shapes, fords' small plateaus as winged ones).
FACET_TOL = 2.5
POLY_TOL = 28
CHAMFER = 6
WOBBLE = 0.22                          # how far edges wander: about a pixel or two
NS_STEP = 11                           # a step on a ramp running up or down the screen, px (tread and riser):
                                       # the same as across, so stairs every way look one kind
EW_STEP = 11                           # a step on a ramp running across the screen, px
EW = "both"                            # how such a ramp shows it descends: flat, steps, shade or both
                                       # (Henry, 2026-12-17: "i think both should work")


def ew_steps(length):
    """How many treads a ramp running across the screen gets over its length (px): the top one level with
    its plateau, the foot one with the ground."""
    return max(3, int(round(length / EW_STEP)) + 1)


def ns_steps(length):
    """The same for a ramp running up or down the screen."""
    return max(3, int(round(length / NS_STEP)) + 1)


def shift(m, dx, dy):
    """m moved dx right and dy down, what comes in empty."""
    out = np.zeros_like(m)
    h, w = m.shape[:2]
    ys, yd = (slice(0, h - dy), slice(dy, h)) if dy >= 0 else (slice(-dy, h), slice(0, h + dy))
    xs, xd = (slice(0, w - dx), slice(dx, w)) if dx >= 0 else (slice(-dx, w), slice(0, w + dx))
    out[yd, xd] = m[ys, xs]
    return out


def face_strip(theme, ov=10, seed=0):
    """One long strip of cliff face, FH rows from the face's top, chained from the paintings' straight faces
    (as read back) with a cut where each meets the next, and back round to the first. Cached."""
    if LOOK.get(theme, {}).get("face") == "ruled":
        import panels
        return panels.wall(fh=FH)
    cache = HERE / "bakes" / "layers" / f"{theme}_face.png"
    if cache.exists():
        return np.array(Image.open(cache).convert("RGB")).astype(np.float32)
    stems = [p.stem for p in sorted((HERE / "raw").glob(f"viewb_{theme}_*.jpg")) if p.stem not in tbn.LEAVE_OUT]
    pieces, seen = [], set()
    for st in stems:
        for st_, cur in runs(st):
            if (st_, cur[0][0]) in seen:
                continue
            seen.add((st_, cur[0][0]))
            img = readback.painting(st_).astype(np.float32)
            cols = [img[top + np.minimum((np.arange(FH) * h / FH).astype(int), h - 1), x] for x, top, h in cur]
            pieces.append(np.stack(cols, 1))
    mean = np.concatenate([p.reshape(-1, 3) for p in pieces]).mean(0)
    pieces = [p + 0.6 * (mean - p.reshape(-1, 3).mean(0)) for p in pieces]
    rng = np.random.default_rng(seed)
    pieces = [pieces[i] for i in rng.permutation(len(pieces))]

    def join(a, b):
        err = ((a[:, -ov:] - b[:, :ov]) ** 2).sum(-1)
        cost = err.copy()
        back = np.zeros(err.shape, int)
        for y in range(1, FH):
            for c in range(ov):
                lo, hi = max(c - 1, 0), min(c + 2, ov)
                j = lo + int(np.argmin(cost[y - 1, lo:hi]))
                back[y, c] = j
                cost[y, c] += cost[y - 1, j]
        cut = np.zeros(FH, int)
        cut[-1] = int(np.argmin(cost[-1]))
        for y in range(FH - 1, 0, -1):
            cut[y - 1] = back[y, cut[y]]
        mid = np.where((np.arange(ov)[None, :] < cut[:, None])[..., None], a[:, -ov:], b[:, :ov])
        return np.concatenate([a[:, :-ov], mid, b[:, ov:]], 1)

    strip = pieces[0]
    for p in pieces[1:]:
        strip = join(strip, p)
    strip = join(strip, strip[:, :ov + 1])[:, ov + 1:]
    cache.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(np.clip(strip, 0, 255).astype(np.uint8)).save(cache)
    return strip


def run_bottoms(sid):
    """For each pixel, the row where its run down the screen of the same surface ends."""
    h = sid.shape[0]
    bot = np.empty(sid.shape, np.int32)
    bot[h - 1] = h - 1
    for y in range(h - 2, -1, -1):
        bot[y] = np.where(sid[y] == sid[y + 1], bot[y + 1], y)
    return bot


_smooth = {}


def chamfered(mask, r=CHAMFER):
    """mask (tiles, as pixels) with every corner cut at 45 degrees: opened, then closed, by a diamond of
    radius r (taxicab distances), so an outside corner loses a triangle r px a side and an inside one gains one,
    and a staircase of whole tiles becomes a straight diagonal."""
    def erode(a):
        return distance_transform_cdt(a, metric="taxicab") > r

    def dilate(a):
        return distance_transform_cdt(~a, metric="taxicab") <= r
    return erode(dilate(dilate(erode(mask))))


def simplified(line, tol):
    """A closed outline (N, 2) reduced to the fewest corners that keep every point within tol px (Ramer-Douglas-
    Peucker, from the two points farthest apart)."""
    pts = line[:-1] if len(line) > 1 and np.allclose(line[0], line[-1]) else line
    n = len(pts)
    if n < 4:
        return pts
    far = int(np.argmax(((pts - pts[0]) ** 2).sum(1)))
    keep = np.zeros(n, bool)
    keep[[0, far]] = True
    todo = [(0, far), (far, n)]
    while todo:
        i, j = todo.pop()
        idx = np.arange(i + 1, j) % n
        if not len(idx):
            continue
        a, b = pts[i % n], pts[j % n]
        d = b - a
        nd = np.hypot(*d)
        if nd < 1e-9:
            dist = np.hypot(*(pts[idx] - a).T)
        else:
            dist = np.abs(d[0] * (pts[idx, 1] - a[1]) - d[1] * (pts[idx, 0] - a[0])) / nd
        k = int(np.argmax(dist))
        if dist[k] > tol:
            mid = i + 1 + k
            keep[mid % n] = True
            todo += [(i, mid), (mid, j)]
    # the two it started from are corners only by chance: drop any corner its neighbours can do without
    ks = list(np.nonzero(keep)[0])
    changed = True
    while changed and len(ks) > 3:
        changed = False
        for q in range(len(ks)):
            i, j = ks[q - 1], ks[(q + 1) % len(ks)]
            idx = np.arange(i + 1, j + (n if j <= i else 0)) % n
            a, d = pts[i], pts[j] - pts[i]
            nd = np.hypot(*d)
            if nd < 1e-9:
                continue
            if (np.abs(d[0] * (pts[idx, 1] - a[1]) - d[1] * (pts[idx, 0] - a[0])) / nd).max(initial=0) <= tol:
                del ks[q]
                changed = True
                break
    return pts[ks]


def polygonal(mask, tol=POLY_TOL, r=CHAMFER):
    """mask (tiles, as pixels) as straight-sided polygons (simplified), corners cut at 45 degrees (chamfered)."""
    from PIL import ImageDraw
    h, w = mask.shape
    out = np.zeros((h, w), bool)
    for line in contourpy.contour_generator(z=np.pad(mask, 1).astype(np.float32)).lines(0.5):
        pts = simplified(np.asarray(line) - 1.0, tol)
        if len(pts) < 3:
            continue
        im = Image.new("1", (w, h), 0)
        ImageDraw.Draw(im).polygon([(float(x), float(y)) for x, y in pts], fill=1)
        out ^= np.array(im)   # even-odd: a hole's outline takes its hole out
    return chamfered(out, r) if r else out


def smooth_map(m, straight=False):
    """The map's plateaus and water, its tile staircases smoothed as view.py smooths them, but with a ramp
    counting as part of its plateau, so a plateau's edge runs on through where a ramp cuts it. A stair's
    landing (landing_tiles) is low ground. straight: cut into straight facets (polygonal)."""
    key = (m, LANDING["ns"], LANDING["ew"], straight)
    if key in _smooth:
        return _smooth[key]
    T = tbn.T
    g = np.array([[ord(c) for c in r] for r in sig.classes(m)], np.uint8)
    land = landing_tiles(m)
    up = np.isin(g, [ord("H"), ord("C"), ord("R")]) & ~land
    f = {}
    for name, mask in (("up", up), ("low", (g == ord("L")) | land), ("water", g == ord("W"))):
        f[name] = gaussian_filter(np.repeat(np.repeat(mask, T, 0), T, 1).astype(np.float32), view.SIGMA, mode="nearest")
    raised = (f["up"] >= f["low"]) & (f["up"] >= f["water"])
    water = (f["water"] > f["low"]) & ~raised
    if straight:
        raised = polygonal(raised, FACET_TOL, 0)
        water = polygonal(water, FACET_TOL, 0) & ~raised
    # nothing raised stands on a landing: smoothed, and still more cut into facets, a plateau's edge strays a
    # pixel or two onto it, and once the stair was cut out of the plateau that sliver stood alone, a thin wall
    # as high as the plateau whose shadow lay down the whole length of the stair's foot (Henry, 2026-12-20)
    raised &= ~np.repeat(np.repeat(land, T, 0), T, 1)
    _smooth[key] = (raised, water)
    return raised, water


def ramp_ways(m, box):
    """The map's ramps as their own tiles, each with the way it runs down, square to the map: from the side
    with plateau top beside it to the side with low ground beside it, as units walk it (the most tiles of
    the two together). A cliff tile counts as neither: nothing walks off a ramp onto one.

    Until 2026-12-17 it ran away from the side with the most raised ground, cliff tiles counted, and of two
    sides alike took the first looked at: back-door's north-west ramp, plateau to its north and west and its
    low ground to the east, was drawn running south."""
    T = tbn.T
    g = sig.classes(m)
    th, tw = len(g), len(g[0])
    tiles = np.array([[c == "R" for c in r] for r in g])
    top = np.array([[c == "H" for c in r] for r in g])
    low = np.array([[c == "L" for c in r] for r in g])
    comp, n = components(tiles)
    ways = {}
    for i in range(1, n + 1):
        ys, xs = np.nonzero(comp == i)
        ty0, ty1, tx0, tx1 = ys.min(), ys.max(), xs.min(), xs.max()

        def beside(a):   # how much of a lies along each side, by the way the ramp runs down with that side behind it
            return {(0, 1): int(a[ty0 - 1, tx0:tx1 + 1].sum()) if ty0 > 0 else 0,            # to the north: runs south
                    (0, -1): int(a[ty1 + 1, tx0:tx1 + 1].sum()) if ty1 < th - 1 else 0,
                    (1, 0): int(a[ty0:ty1 + 1, tx0 - 1].sum()) if tx0 > 0 else 0,
                    (-1, 0): int(a[ty0:ty1 + 1, tx1 + 1].sum()) if tx1 < tw - 1 else 0}
        behind, ahead = beside(top), beside(low)
        score = {d: behind[d] + ahead[(-d[0], -d[1])] for d in behind}
        ways[i] = max(score, key=score.get)
        if sorted(score.values())[-2] == score[ways[i]]:   # no picking by compass: the map has to say
            raise SystemExit(f"{m}: the ramp at tile {tx0},{ty0} could run two ways {score}")
    full = np.repeat(np.repeat(comp, T, 0), T, 1)
    y0, y1, x0, x1 = box
    return full[y0:y1, x0:x1], ways


# Henry (2026-12-20), of a stair painted running on past its plateau out over the low ground: "these stairs
# ... look like they should be flat on the bottom half. easiest fix would just to make that a flat "landing"
# area I think". So a stair comes down only where its ramp has plateau beside it, and the rest of the ramp,
# out on the low ground, is a landing: low ground, level. Which stairs get one, by the way they run.
LANDING = {"ns": True, "ew": True}


def landing_tiles(m):
    """The ramp tiles of map m that are a landing: past the last line across the ramp (square to the way it
    runs down) with plateau top or cliff beside it at either end, out on the low ground. A ramp with no
    plateau beside any of it is all stair."""
    g = sig.classes(m)
    th, tw = len(g), len(g[0])
    G = np.array([list(r) for r in g])
    comp, n = components(G == "R")
    _, ways = ramp_ways(m, (0, 1, 0, 1))
    up = np.isin(G, ["H", "C"])
    out = np.zeros((th, tw), bool)
    for i in range(1, n + 1):
        dx, dy = ways[i]
        if not LANDING["ns" if dx == 0 else "ew"]:
            continue
        ys, xs = np.nonzero(comp == i)
        ty0, ty1, tx0, tx1 = ys.min(), ys.max(), xs.min(), xs.max()

        def at(y, x):
            return 0 <= y < th and 0 <= x < tw and up[y, x]

        if dx == 0:   # lines are rows, from the top end down
            lines = range(ty0, ty1 + 1) if dy > 0 else range(ty1, ty0 - 1, -1)
            beside = [at(y, tx0 - 1) or at(y, tx1 + 1) for y in lines]
        else:
            lines = range(tx0, tx1 + 1) if dx > 0 else range(tx1, tx0 - 1, -1)
            beside = [at(ty0 - 1, x) or at(ty1 + 1, x) for x in lines]
        if not any(beside):
            continue
        last = max(k for k, b in enumerate(beside) if b)
        for k, line in enumerate(lines):
            if k > last:
                if dx == 0:
                    out[line] |= comp[line] == i
                else:
                    out[:, line] |= comp[:, line] == i
    return out


def fill(img, bad, seed=5):
    """img with its bad pixels each taking what lies somewhere near it (24 to 140 px off) that isn't bad,
    a patch at a time."""
    grass = bad
    out = img.copy()
    left = grass.copy()
    rng = np.random.default_rng(seed)
    h, w = grass.shape
    for _ in range(80):
        ys, xs = np.nonzero(left)
        if not len(ys):
            break
        a, r = rng.uniform(0, 2 * np.pi), rng.uniform(24, 140)
        sy, sx = ys + int(r * np.sin(a)), xs + int(r * np.cos(a))
        ok = (sy >= 0) & (sy < h) & (sx >= 0) & (sx < w)
        ys, xs, sy, sx = ys[ok], xs[ok], sy[ok], sx[ok]
        good = ~grass[sy, sx]
        out[ys[good], xs[good]] = img[sy[good], sx[good]]
        left[ys[good], xs[good]] = False
    return out


def dirt(img, seed=5):
    """img with its grass gone: every grassy pixel takes the dirt from somewhere near it."""
    q = img[..., 1] / (img[..., 0] + 1)
    grass = binary_dilation(gaussian_filter((q > 0.82).astype(np.float32), 1.2) > 0.2, iterations=2)
    out = fill(img, grass, seed)
    out[..., 1] = np.minimum(out[..., 1], 0.80 * out[..., 0])   # and no olive left in what's dirt
    return out


def unblot(img, lift, seed=7):
    """img without its light blots (a shore's dust quilted into the ice, say): wherever it stands, blurred,
    lift or more above its median brightness, it takes plain ground from near it. A negative lift takes out dark
    blots that far below it instead (a piece of cliff face quilted into a plateau top)."""
    lum = img @ np.array([0.3, 0.59, 0.11], np.float32)
    dev = gaussian_filter(lum, 3) - np.median(lum)
    bad = binary_dilation(dev > lift if lift > 0 else dev < lift, iterations=4)
    # filled a little beyond the blot, and joined over a few px, so no copied patch shows its edge
    filled = fill(img, binary_dilation(bad, iterations=5), seed)
    a = np.clip(gaussian_filter(bad.astype(np.float32), 2.5) * 2, 0, 1)
    a[bad] = 1
    return img * (1 - a[..., None]) + filled * a[..., None]


def shapes(m, box, ew=None, straight=False):
    """The map in box (y0, y1, x0, x1, px) as heights: plateau tops FH px up, low ground and water at 0, each
    ramp sloping from FH at its top to 0 at its foot. Edges wobble a pixel or two, ramps keep their tiles.
    Where ground stands higher than the ground just below it on screen, its bottom px show as a wall (a cliff
    face, or a ramp's side) as tall as the difference."""
    ew = ew or EW
    stepped = ew in ("steps", "both")
    y0, y1, x0, x1 = box
    full = view.view_labels(m)
    lab = full[y0:y1, x0:x1]
    h, w = lab.shape
    rc, ways = ramp_ways(m, box)
    land = np.repeat(np.repeat(landing_tiles(m), tbn.T, 0), tbn.T, 1)[y0:y1, x0:x1]
    rc = np.where(land, 0, rc)   # a stair's landing is low ground
    ramp = rc > 0
    # a ramp's foot rounded off a little at its corners
    if ramp.any() and not straight:
        soft = gaussian_filter(ramp.astype(np.float32), 3) > 0.5
        ramp &= soft | binary_dilation(~(lab == L_) & ~(lab == W_), iterations=2)
    raised, water = smooth_map(m, straight)
    raised, water = raised[y0:y1, x0:x1], water[y0:y1, x0:x1]
    nrng = np.random.default_rng(12345)
    noise = gaussian_filter(nrng.standard_normal(full.shape).astype(np.float32), 5)[y0:y1, x0:x1]
    noise /= noise.std() + 1e-6
    noise *= distance_transform_edt(~ramp) > 6   # where a ramp meets its plateau, no wobble
    if straight:
        noise[:] = 0
    was = raised
    g = gaussian_filter(raised.astype(np.float32), 2)
    band = np.exp(-((g - 0.5) / 0.3) ** 2)   # only near an edge
    raised = binary_opening(binary_fill_holes(g + WOBBLE * noise * band > 0.5), CROSS)
    raised = (raised & binary_dilation(was, iterations=3)) | (was & ramp)
    raised &= ~ramp
    # a ramp running across the screen is a band sloping down with it: its back edge drops as it goes down,
    # by as much as it has come down, and what lay behind it shows there (plateau, or ground)
    yy0, xx0 = np.mgrid[0:h, 0:w]
    for i, (dx, dy) in ways.items():
        if dx == 0:
            continue
        mm = (rc == i)
        if not (mm & ramp).any():
            continue
        c = (xx0 * dx)[mm].astype(np.float32)
        cmin, cmax = c.min(), c.max()
        cols = np.unique(xx0[mm])
        for x in cols:
            ys = np.nonzero(mm[:, x])[0]
            yt = ys.min()
            fr = (x * dx - cmin) / max(cmax - cmin, 1)
            if stepped:
                N = ew_steps(cmax - cmin)
                fr = min(int(fr * N), N - 1) / (N - 1)
            n = int(round(FH * fr))
            if n <= 0:
                continue
            behind = raised[yt - 1, x] if yt > 0 else False
            ramp[yt:yt + n, x] = False
            raised[yt:yt + n, x] = behind
    # and the whole band is seen at its own height: the further down it has come, the lower on screen. So
    # beyond the end of the plateau in front of it, it reaches below its tiles by as much as it has come
    # down, its side wall under it down to the ground. Where a plateau stands in front, the plateau hides
    # it, and keeps its tiles' square corner there rather than rounding into the ramp's way.
    T = tbn.T
    upt = np.array([[c in "HC" for c in r] for r in sig.classes(m)])
    up_px = np.repeat(np.repeat(upt, T, 0), T, 1)[y0:y1, x0:x1]
    rc = rc.copy()
    for i, (dx, dy) in ways.items():
        if dx == 0:
            continue
        mm = rc == i
        if not (mm & ramp).any():
            continue
        for x in np.unique(xx0[mm]):
            yb = np.nonzero(mm[:, x])[0].max()
            lo = yb + 1
            raised[lo:min(lo + FH + 8, h), x] &= up_px[lo:min(lo + FH + 8, h), x]
            k = lo
            while k < min(lo + FH, h) and not raised[k, x]:
                k += 1
            if k > lo:
                on = np.nonzero(ramp[:lo, x] & mm[:lo, x])[0]
                if len(on):
                    ramp[on.min():lo, x] = True   # the foot's rounded corner, now above the ground
                ramp[lo:k, x] = True
                rc[lo:k, x] = i
    gw = gaussian_filter(water.astype(np.float32), 2)
    bandw = np.exp(-((gw - 0.5) / 0.3) ** 2)
    water = (gw - WOBBLE * noise * bandw > 0.5) & ~raised & ~ramp
    low = ~raised & ~ramp
    # heights, and which surface each pixel is: 0 low ground, 1 plateau top, 1 + i ramp i
    yy, xx = np.mgrid[0:h, 0:w]
    Z = np.where(raised, float(FH), 0.0).astype(np.float32)
    sid = np.where(raised, 1, 0).astype(np.int32)
    frac = np.zeros((h, w), np.float32)
    tread = np.full((h, w), -1, np.int32)
    for i, (dx, dy) in ways.items():
        mm = (rc == i) & ramp
        if not mm.any():
            continue
        c = (xx * dx + yy * dy)[mm].astype(np.float32)
        c -= c.min()
        frac[mm] = c / max(c.max(), 1)
        sid[mm] = 1 + i
        if dx == 0:
            # a stair running up or down the screen: treads, each its own surface, so that where one stands
            # over the next one down the screen the wall rule gives it a riser (going down toward the camera),
            # and where it stands behind a higher one that one hides its foot (going down away from it)
            N = ns_steps(c.max())
            k = np.minimum(np.floor(frac[mm] * N), N - 1)
            Z[mm] = FH * (1 - k / (N - 1))
            tread[mm] = k
            sid[mm] = 1000 * (1 + i) + k
        elif stepped:
            N = ew_steps(c.max())
            k = np.minimum(np.floor(frac[mm] * N), N - 1)
            Z[mm] = FH * (1 - k / (N - 1))
            tread[mm] = k
        else:
            Z[mm] = FH * (1 - frac[mm])
    bot = run_bottoms(sid)
    below = np.minimum(bot + 1, h - 1)
    Zb = Z[bot, xx]
    Zn = np.where(bot + 1 < h, Z[below, xx], Zb)
    drop = np.maximum(Zb - Zn, 0)
    wall = (drop > 0.5) & (bot - yy < np.round(drop))
    # how high the ground a pixel shows is, a wall counting as the ground at its foot
    Zshow = np.where(wall, Zn, Z)
    return dict(top=raised & ~wall, face=raised & wall, ramp=ramp & ~wall, rface=ramp & wall, rampall=ramp,
                frac=frac, water=water, low=low, ramps=rc * ramp, way=ways, Z=Z, Zshow=Zshow, wall=wall,
                bot=bot, drop=drop, sid=sid, tread=tread)


def compose(theme, m, region=None, azimuth=AZIMUTH, elevation=ELEVATION, layers=None, seed=1, ew=None, stash=None):
    T = tbn.T
    full = view.view_labels(m).shape
    tx0, ty0, tx1, ty1 = region or (0, 0, full[1] // T, full[0] // T)
    box = (ty0 * T, ty1 * T, tx0 * T, tx1 * T)
    ew = ew or EW
    s = shapes(m, box, ew, straight=LOOK[theme].get("straight", False))
    if stash is not None:
        stash["shapes"] = s
    top, face, ramp, rface, water, low = s["top"], s["face"], s["ramp"], s["rface"], s["water"], s["low"]
    frac, Z, Zshow, wall = s["frac"], s["Z"], s["Zshow"], s["wall"]
    look = LOOK[theme]

    def layer(c):
        if layers and c in layers:
            return layers[c]
        return np.array(Image.open(layer_path(theme, m, c)).convert("RGB")).astype(np.float32)[box[0]:box[1], box[2]:box[3]]

    def layer_(c):
        a = layer(c)
        for lift in np.atleast_1d(look["unblot"].get(c, [])):
            a = unblot(a, float(lift))
        return a

    lowimg, topimg = layer_("L"), layer_("H")
    h, w = top.shape
    yy, xx = np.mgrid[0:h, 0:w]
    img = np.where(top[..., None], topimg, lowimg)
    dl = np.array([math.cos(math.radians(azimuth)), math.sin(math.radians(azimuth))])
    reach = FH / math.tan(math.radians(elevation))

    # water: deep water's own texture, lighter in bands toward the shore, a foam line at the edge
    if water.any():
        wimg = layer_("W")
        nrng = np.random.default_rng(777)
        wob = gaussian_filter(nrng.standard_normal((h, w)).astype(np.float32), 3)
        wob /= wob.std() + 1e-6
        if look.get("straight"):
            wob[:] = 0   # the arena's pit: an even edge
        dw = distance_transform_edt(water) + 1.2 * wob
        # shallows: the water over sand, in three bands, lightest at the edge
        sand = np.median(lowimg.reshape(-1, 3), 0) * 1.25
        mix = np.select([dw < 2.2, dw < 6, dw < 12], list(look.get("bands", (0.50, 0.34, 0.16))), 0.0)[..., None]
        wat = wimg * (1 - mix) + (0.5 * wimg + 0.5 * sand) * mix * 1.15
        foam = water & (dw < 2.2) & ((wob > -0.6) | look.get("foam_whole", False))
        wat[foam] = wat[foam] * 0.3 + np.array(look["foam"], np.float32) * 0.7
        img[water] = wat[water]
        damp = low & ~water & (distance_transform_edt(~water) <= 3)
        img[damp] *= look["shore"]

    # ramps: from the top's ground down to the low ground's. One running toward or away from the camera
    # shows its steps; one running across the screen is a smooth slope with its side wall below it.
    if s["rampall"].any():
        # a trodden dirt path: the low ground's own texture, a little lighter and smoother, all the way up
        rimg = (dirt(lowimg) if look["path_clear"] else lowimg) * 1.06
        rlum = rimg @ np.array([0.3, 0.59, 0.11], np.float32)
        rimg = rimg + 0.35 * (gaussian_filter(rlum, 1.5) - rlum)[..., None]
        # a stair is worn smooth: no craters, pebbles or cracks on it, only a fine grain, and each tread
        # a shade of its own as if laid
        rimg = gaussian_filter(rimg, (2.5, 2.5, 0))
        grng = np.random.default_rng(31)
        tr = s["tread"]
        on = tr >= 0
        # each tread mostly one colour, so the colour cut makes no speckle on it; a stair up or down the
        # screen gets its lightness from the sun alone, not the path's
        key = np.where(on, s["ramps"] * 64 + tr, 0)
        ns = on & np.isin(s["ramps"], [i for i, d in s["way"].items() if d[0] == 0])
        rimg[ns] /= 1.06
        cnt = np.bincount(key[on], minlength=key.max() + 1).astype(np.float32)
        mean = np.stack([np.bincount(key[on], weights=rimg[on][:, c], minlength=key.max() + 1) for c in range(3)], 1)
        mean /= np.maximum(cnt, 1)[:, None]
        rimg[on] = 0.55 * mean[key[on]] + 0.45 * rimg[on]
        tone = np.random.default_rng(17).uniform(0.96, 1.04, 4096).astype(np.float32)
        rimg[on] *= tone[(tr[on] * 7 + s["ramps"][on] * 131) % 4096][:, None]
        rimg += gaussian_filter(grng.standard_normal((h, w)).astype(np.float32), 0.6)[..., None] * look.get("grain", 3.0)
        stair_stone = rimg.copy()                     # unlit, for the risers that face the camera
        along = np.zeros((h, w), np.float32)
        tilt = np.zeros((h, w), np.float32)
        across = np.zeros((h, w), bool)
        lit = np.ones((h, w), np.float32)
        el = math.radians(elevation)
        for i, d in s["way"].items():
            mm = s["ramps"] == i
            if not mm.any():
                continue
            c = xx * d[0] + yy * d[1]
            along[mm] = c[mm] - c[mm].min()
            tilt[mm] = -(d[0] * dl[0] + d[1] * dl[1])   # a slope running down toward the sun is lit
            across[mm] = d[0] != 0
            if d[0] == 0 or ew in ("shade", "both"):
                # the slope lit as a plane FH px high over its length, beside flat ground lit the same way;
                # a third of the light comes from the sky alike everywhere. A stair up or down the screen
                # always: it says which way the stair goes (down toward the sun, lighter)
                length = max(float(along[mm].max()), 1.0)
                g = FH / length
                ratio = (math.sin(el) - g * math.cos(el) * (d[0] * dl[0] + d[1] * dl[1])) / (math.hypot(1, g) * math.sin(el))
                a = along[mm]
                if ew == "both" or d[0] == 0:
                    # on steps, the top tread and the foot one are level ground: shaded as the ground is
                    tr = length / (ew_steps(length) if d[0] != 0 else ns_steps(length))
                    ease = np.clip(np.minimum(a - tr, length - tr - a) / 2.0 + 0.5, 0, 1)
                else:
                    ease = np.clip(np.minimum(a, length - a) / 2.0, 0, 1)   # a crease a pixel or two soft
                lit[mm] = 1 + (0.35 + 0.65 * ratio - 1) * ease
        bump = 0.08 * tilt * np.sqrt(np.clip(np.sin(np.pi * frac), 0, 1))   # none at either end, no seam
        if ew in ("shade", "both"):
            bump[across] = 0
        bump[~across & (s["tread"] >= 0)] = 0
        rimg *= (1 + bump)[..., None]
        # darker as a multiple, lighter as grey light added, so a sunlit path gets paler, not yellower
        glum = (rimg @ np.array([0.3, 0.59, 0.11], np.float32))[..., None]
        rimg = np.where(lit[..., None] < 1, rimg * lit[..., None], rimg + (lit[..., None] - 1) * glum)
        if ew in ("steps", "both"):
            # each step's edge catches the light a little
            for i, d in s["way"].items():
                mm = (s["ramps"] == i) & ramp
                if d[0] == 0 or not mm.any():
                    continue
                length = max(float(along[mm].max()), 1.0)
                N = ew_steps(length)
                k = np.floor(along / length * N)
                nxt = np.floor((along + 1) / length * N)
                prv = np.floor(np.maximum(along - 2, 0) / length * N)
                edge = mm & (nxt > k) & (k < N - 1)
                rimg[edge] += 0.09 * glum[edge]
                # and below each riser, its shadow: deep on a ramp going down away from the sun, a crease
                # where it comes down toward it
                away = max(d[0] * dl[0] + d[1] * dl[1], 0.0)
                rimg[mm & (prv < k) & ~edge] *= 0.94 - 0.16 * away
        # the foot tread is level with the ground: it fades into it across its width
        for i, d in s["way"].items():
            mm = (s["ramps"] == i) & (s["tread"] >= 0)
            if not mm.any():
                continue
            N = int(s["tread"][mm].max()) + 1
            t = np.clip(s["frac"] * N - (N - 1), 0, 1)
            foot = mm & (s["tread"] == N - 1)
            a = (1 - t[foot])[:, None] ** 1.5
            rimg[foot] = rimg[foot] * a + lowimg[foot] * (1 - a)
        img[ramp] = rimg[ramp]
        # a stair's step edges as the camera sees them. Going down toward it, each riser is a wall (drawn
        # with the walls, its top inked as every wall's is), and the tread's edge above it catches the light.
        # Going down away from it, the risers face away and none of them shows: only each step's nose, lit,
        # against the tread beyond. Nothing dark there: a dark line under a tread reads as a riser facing
        # the camera, so as stairs climbing away (Henry, 2026-12-17).
        Zr = s["Z"]
        nl = (img @ np.array([0.3, 0.59, 0.11], np.float32))[..., None]
        nose = ramp & shift(ramp, 0, 1) & (Zr - shift(Zr, 0, 1) >= 2)    # a tread's top row, higher than above it
        # lit and a little dusty: greyer than the tread, so the colour cut keeps it one colour along its length
        lifted = img[nose] + 0.14 * nl[nose]
        img[nose] = 0.65 * lifted + 0.35 * (lifted @ np.array([0.3, 0.59, 0.11], np.float32))[:, None]
        # where the path comes up onto the plateau: a worn lip, the top's ground lit along it
        lip = top & binary_dilation(ramp, CROSS, iterations=2)
        img[lip] *= 1.10

    # walls, a plateau's faces and a ramp's sides alike: the strip along each, columns upright, from the foot up
    strip = face_strip(theme)
    sl = strip.shape[1]
    rng = np.random.default_rng(seed)
    comp, n = components(wall)
    ys_all, xs_all = np.nonzero(wall)
    lab_of = comp[ys_all, xs_all]
    order = np.argsort(lab_of, kind="stable")
    ys_all, xs_all, lab_of = ys_all[order], xs_all[order], lab_of[order]
    starts = np.searchsorted(lab_of, np.arange(1, n + 2))
    for i in range(1, n + 1):
        ys, xs = ys_all[starts[i - 1]:starts[i]], xs_all[starts[i - 1]:starts[i]]
        cols, inv = np.unique(xs, return_inverse=True)
        bot = np.full(len(cols), -1)
        np.maximum.at(bot, inv, ys)
        u = np.zeros(len(cols))
        for j in range(1, len(cols)):
            dy = bot[j] - bot[j - 1] if cols[j] == cols[j - 1] + 1 else 0
            u[j] = u[j - 1] + min(math.hypot(1, dy), 2.0)
        u += rng.integers(sl)
        slope = np.gradient(gaussian_filter(bot.astype(np.float32), 3)) if len(cols) > 2 else np.zeros(len(cols))
        nx, ny = -slope, np.ones(len(cols))
        lit = np.maximum(0.0, -(nx * dl[0] + ny * dl[1]) / np.hypot(nx, ny))
        f = (0.86 + 0.32 * lit)[inv]
        v = np.clip(FH - 1 - (bot[inv] - ys), 0, FH - 1)
        img[ys, xs] = strip[v, (u[inv].astype(int)) % sl] * f[:, None]

    # a stair's risers facing the camera: the stair's own stone, in the shade (the sun is behind them), not
    # cliff rock and not inked, so they look like the steps running across the screen; each tread's edge
    # above one catches the light
    riser = np.zeros((h, w), bool)
    if s["rampall"].any():
        ns_ids = [i for i, d in s["way"].items() if d[0] == 0]
        rid = s["ramps"]
        under = rid[np.minimum(s["bot"] + 1, h - 1), xx]
        riser = rface & np.isin(rid, ns_ids) & (s["tread"] >= 0) & (under == rid)
        img[riser] = stair_stone[riser] * 0.76
        foot = riser & ~shift(riser, 0, -1)
        img[foot] *= 0.92
        lip = ramp & shift(riser, 0, -1)
        nl = (img @ np.array([0.3, 0.59, 0.11], np.float32))[..., None]
        img[lip] += 0.12 * nl[lip]

    # shadows: every surface's footprint (moved down by its height) casting along the light, on whatever
    # it passes over that lies lower than the ray
    surf = ~wall & (Z > 0)
    foot = np.zeros((h, w), np.float32)
    fy = np.clip(yy[surf] + np.round(Z[surf]).astype(int), 0, h - 1)
    np.maximum.at(foot, (fy, xx[surf]), Z[surf])
    ray = foot.copy()
    drop_per = FH / max(reach, 1)
    for t in range(1, int(reach) + 1):
        ray = np.maximum(ray, shift(foot, int(round(t * dl[0])), int(round(t * dl[1]))) - t * drop_per)
    gy_ = np.clip(yy + np.round(Zshow).astype(int), 0, h - 1)   # where each pixel's ground lies
    shadow = ~wall & (ray[gy_, xx] > Zshow + 2)
    img[shadow] *= np.array(look["shade"], np.float32)

    # rim stones along every edge of every top that drops 6 px or more
    rock = np.median(topimg[top].reshape(-1, 3), 0) if top.any() else topimg.reshape(-1, 3).mean(0)
    lum = topimg @ np.array([0.3, 0.59, 0.11], np.float32)
    detail = (lum - gaussian_filter(lum, 3)) / 255.0
    stone = np.zeros((h, w), np.int32)
    sid = 0
    lip = look.get("rim") == "lip"
    edges = [(top, line) for line in contourpy.contour_generator(z=gaussian_filter(top.astype(np.float32), 0.8)).lines(0.5)]
    if ramp.any() and ew not in ("steps", "both"):   # a smooth ramp's edges too, as far down it as they drop
                                                       # 6 px or more (on steps a stone would sit astride a corner)
        edges += [(ramp, line) for line in contourpy.contour_generator(z=gaussian_filter(ramp.astype(np.float32), 0.8)).lines(0.5)]
    for inside, line in edges:
        seg = np.diff(line, axis=0)
        d = np.concatenate([[0], np.cumsum(np.hypot(seg[:, 0], seg[:, 1]))])
        if d[-1] < 6:
            continue
        sp = np.arange(0, d[-1], 1.0)
        px, py = np.interp(sp, d, line[:, 0]), np.interp(sp, d, line[:, 1])
        tx_, ty_ = np.gradient(px), np.gradient(py)
        nn = np.hypot(tx_, ty_) + 1e-6
        nx, ny = -ty_ / nn, tx_ / nn
        probe = inside[np.clip((py + 2 * ny).round().astype(int), 0, h - 1), np.clip((px + 2 * nx).round().astype(int), 0, w - 1)]
        if probe.mean() < 0.5:
            nx, ny = -nx, -ny   # into the top (or ramp)
        ix = np.clip((px + 2 * nx).round().astype(int), 0, w - 1)
        iy = np.clip((py + 2 * ny).round().astype(int), 0, h - 1)
        ox = np.clip((px - 3 * nx).round().astype(int), 0, w - 1)
        oy = np.clip((py - 3 * ny).round().astype(int), 0, h - 1)
        onto_face = wall[oy, ox]
        keep = (Z[iy, ix] - Zshow[oy, ox] >= 6) & inside[iy, ix] & (px > 1) & (px < w - 2) & (py > 1) & (py < h - 2)
        # stones seeded by where the edge is on the map, so a region comes out as the whole map has it
        lrng = np.random.default_rng(int((px[0] + box[2]) * 7919 + (py[0] + box[0]) * 104729) % (2 ** 31))
        k = 0
        while k < len(sp):
            wd = int(lrng.integers(9, 18)) if not lip else int(lrng.integers(24, 41))
            j = np.arange(k, min(k + wd, len(sp)))
            k += wd
            if len(j) < 3 or not keep[j].all():
                continue
            on_face = onto_face[j].mean() > 0.5
            t = (j - j[0] + 0.5) / len(j)
            prof = np.sqrt(np.clip(1 - (2 * t ** lrng.uniform(0.7, 1.4) - 1) ** 2, 0, 1))
            bulge = (lrng.uniform(0.3, 1.0) if on_face else lrng.uniform(0.8, 2.2)) * prof
            depth = lrng.uniform(5.0, 8.5) * np.maximum(prof, 0.3) ** 0.6
            if lip:   # the arena's: a straight even strip
                bulge, depth = np.full(len(j), 0.5), np.full(len(j), 4.5)
            outer = np.stack([px[j] - nx[j] * bulge, py[j] - ny[j] * bulge], 1)
            inner = np.stack([px[j] + nx[j] * depth, py[j] + ny[j] * depth], 1)[::-1]
            poly = np.concatenate([outer, inner])
            ax0, ay0 = np.floor(poly.min(0)).astype(int)
            ax1, ay1 = np.ceil(poly.max(0)).astype(int) + 1
            gx, gy = np.meshgrid(np.arange(ax0, ax1), np.arange(ay0, ay1))
            inside = MPath(poly).contains_points(np.stack([gx.ravel(), gy.ravel()], 1)).reshape(gx.shape)
            yy_, xx_ = gy[inside], gx[inside]
            ok = (yy_ >= 0) & (yy_ < h) & (xx_ >= 0) & (xx_ < w)
            yy_, xx_ = yy_[ok], xx_[ok]
            sid += 1
            stone[yy_, xx_] = sid
            if lip:
                img[yy_, xx_] = np.clip(rock * 1.10, 0, 255)
            else:
                img[yy_, xx_] = np.clip(rock * lrng.uniform(0.90, 1.06) * (1 + 1.4 * detail[yy_, xx_, None]), 0, 255)
    if ew in ("steps", "both") and s["rampall"].any():
        # flat rocks lining a stair: one along each tread at its back, and at its front where a side
        # wall drops under it (where a plateau stands in front, its own rim stones do)
        for i, d in s["way"].items():
            mm = (s["ramps"] == i) & ramp
            if d[0] == 0 or not mm.any():
                continue
            length = max(float(along[mm].max()), 1.0)
            N = ew_steps(length)
            kk = np.floor(along / length * N)
            for k in range(N):
                cols = np.unique(xx[mm & (kk == k)])
                if len(cols) < 5:
                    continue
                trng = np.random.default_rng(int((cols[0] + box[2]) * 7919 + (i * 31 + k) * 104729) % (2 ** 31))
                cols = cols[1:-1]
                for side in ("back", "front"):
                    ys_ = [np.nonzero(mm[:, x])[0] for x in cols]
                    if any(len(v) == 0 for v in ys_):
                        continue
                    if side == "back":
                        edge = np.array([v.min() for v in ys_])
                    else:
                        edge = np.array([v.max() for v in ys_])
                        under = np.minimum(edge + 1, h - 1)
                        if not wall[under, cols].mean() > 0.5:
                            continue
                    th = int(trng.integers(3, 5))
                    sid += 1
                    shade_ = trng.uniform(0.92, 1.08)
                    for j, (x, e) in enumerate(zip(cols, edge)):
                        corner = j == 0 or j == len(cols) - 1
                        rows = np.arange(e, e + th) if side == "back" else np.arange(e - th + 1, e + 1)
                        if corner:
                            rows = rows[1:] if side == "back" else rows[:-1]
                        rows = rows[(rows >= 0) & (rows < h)]
                        rows = rows[mm[rows, x]]
                        stone[rows, x] = sid
                        img[rows, x] = np.clip(rock * 1.04 * shade_ * (1 + 1.4 * detail[rows, x, None]), 0, 255)
    has = stone > 0
    if stash is not None:
        stash["stone"] = has
    sx, sy = int(round(dl[0])), int(round(dl[1]))
    lit = has & (shift(stone, sx, sy) != stone)
    dark = has & (shift(stone, -sx, -sy) != stone)
    crack = np.zeros_like(has)
    for dx, dy in ((1, 0), (0, 1)):
        nb = shift(stone, dx, dy)
        crack |= has & (nb > 0) & (nb != stone)
    img[lit & ~dark] *= 1.14
    img[dark] *= 0.80
    img[crack] *= 0.70
    img[top & ~has & (shift(stone, sx, sy) > 0)] *= 0.86
    # one outline wherever ground drops 6 px or more: round every top and its stones, along a ramp's sides,
    # and along the top of every wall
    from scipy.ndimage import maximum_filter
    solid = top | has
    hi = np.where(solid, float(FH), np.where(~wall, Z, 0.0))
    near_hi = maximum_filter(np.where(solid | ramp, hi, 0.0), footprint=CROSS)
    outline = ~solid & ~ramp & (near_hi - Zshow >= 6)
    outline |= wall & ~shift(wall, 0, 1) & ~has & ~riser   # the top row of every wall, where no stone sits on it
    img[outline] = np.array(look["ink"], np.float32)
    return np.clip(img, 0, 255).astype(np.uint8)


def prop_ground(m, sh, stone, clear=3):
    """Where a prop may stand: 1 on open low ground, 2 on a plateau top, 0 nowhere. Flat ground only, a few
    px clear of every cliff face, stair, water and rim stone, and off the bases and mineral fields."""
    bad = sh["face"] | sh["rface"] | sh["rampall"] | sh["water"] | (stone > 0)
    bad = binary_dilation(bad, iterations=clear)
    g = np.where(sh["top"], 2, np.where(sh["low"] & ~sh["water"], 1, 0)).astype(np.uint8)
    g[bad] = 0
    rows = place.read(m)
    T = place.T
    for ty, row in enumerate(rows):
        for tx, c in enumerate(row):
            if c in "ME12B":   # a base, minerals, an expansion, a start: a tile's room round it
                g[max(0, ty - 1) * T:(ty + 2) * T, max(0, tx - 1) * T:(tx + 2) * T] = 0
    return g


def bake(theme, m, region=None, colours=48, seed=1, ew=None, tag="", props="rule"):
    out_dir = HERE / "bakes" / "rules"
    out_dir.mkdir(parents=True, exist_ok=True)
    kept = {}
    raw = compose(theme, m, region, ew=ew, stash=kept)
    name = f"{theme}_{m}" + (f"_{tag}" if tag else "")
    Image.fromarray(raw).save(out_dir / f"{name}_raw.png")
    if region:
        return raw
    sh = kept["shapes"]
    if props == "none":
        # bare, for props laid by Nano Banana (rules/nbprops.py), with where they may stand
        Image.fromarray(place.palette(raw, colours)).save(out_dir / f"{name}_bare.png")
        Image.fromarray(prop_ground(m, sh, kept["stone"])).save(out_dir / f"{name}_ground.png")
        print(name, "bare", flush=True)
        return raw
    free = ~binary_dilation(sh["rampall"], iterations=3)   # nothing on a ramp or its sides
    dec, placed = place.decorate(raw, m, theme, seed=seed, free=free)
    out = place.palette(dec, colours)
    Image.fromarray(out).save(out_dir / f"{name}.png")
    print(name, len(placed), "decorations", flush=True)
    return out


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    opts = dict(a[2:].split("=", 1) for a in sys.argv[1:] if a.startswith("--"))
    theme, m = args[0], args[1]
    region = tuple(int(v) for v in args[2].split(",")) if len(args) > 2 else None
    bake(theme, m, region, ew=opts.get("ew"), tag=opts.get("tag", ""), props=opts.get("props", "rule"))
