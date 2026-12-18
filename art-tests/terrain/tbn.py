"""Texture by numbers: any map's terrain built from Nano Banana 3 paintings of other stretches of
the maps, each painted from its key at a pixel to the game's.

    python tbn.py sources THEME N      # draws N windows' paintings (raw/src_THEME_<map>_<x>_<y>.*)
    python tbn.py synth THEME MAP      # builds MAP's terrain from them (bakes/THEME_MAP.png)

A source is a 480x270 key of a map window (15x8 tiles and a bit, the size NB3 draws a pixel to the
game's, PLAN.md), with a raptor and a 1x1 beetle on it for scale, painted with no decorations.
Building walks the map tile by tile, in reading order. Each tile takes a 48x48 patch (the tile and
8 px round it) from a spot in any painting whose classes, as NB3 read the painting back (readback.py),
are shaped like what the map wants there, and whose pixels match those already laid where they
overlap; it is cut in along the seam where the two differ least, and the seams are then evened out
in the gradient domain (blend).
"""
import json
import random
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "nano-banana-sprites"))
from gen import generate  # noqa: E402
import round2  # noqa: E402
import sig  # noqa: E402

NB3 = round2.NB3
T, KW, KH = 32, 480, 270
KEY_RGB = {'L': (96, 96, 96), 'H': (176, 176, 176), 'C': (24, 24, 24), 'R': (136, 136, 136), 'W': (40, 80, 170),
           'F': (24, 24, 24), 'T': (24, 24, 24), 'E': (24, 24, 24)}
SRC = HERE / "sources"

NO_DECOR = ("No decorations: no trees, palms, ferns, bushes, logs, bones, skulls, boulders, wreckage, crystals or "
            "machinery. Only the ground's own surface: its soil or dust, short grass or moss, cracks, small pebbles. ")


CLASSES = "LHCRWFT"  # low, high, wall seen from the side, ramp, water, cliff face (plateau north of it: the
                     # camera sees its face), cliff top (plateau south of it: the face looks away, only a rim shows)
FACE_REACH = 80     # a wall pixel is face when the plateau is right above it, within this many px
SIGMA = 16  # how far the key's walls and shores are smoothed, in px: a staircase of wall tiles reads as one
            # diagonal cliff, and a lone wall tile as the rounded end of one, not as steps (Henry, 2026-12-16)
KEYSET = "viewb"  # paintings of keys as the camera sees the plateaus (view.py); "src2" were of the game's
                  # walls smoothed, "src" of the tiles as they are
if KEYSET.startswith("view"):
    CLASSES = "LHFERW"  # low, plateau top, cliff face, the plateau's back and side rim, ramp, water


def map_labels(m):
    """The classes a building matches, a pixel each over the whole map."""
    if KEYSET.startswith("view"):
        import view
        return view.view_labels(m)
    return smooth_labels(m)


def painting_labels(m, x0, y0):
    if KEYSET.startswith("view"):
        import view
        return view.window(m, x0, y0)
    return window_labels(m, x0, y0) if KEYSET == "src2" else label_image(window_classes(m, x0, y0))


def key_meta(m, x0, y0):
    name = f"vkey{KEYSET[4:]}" if KEYSET.startswith("view") else f"key{KEYSET[3:]}"
    return json.loads((SRC / f"{name}_{m}_{x0}_{y0}.json").read_text())
_smooth = {}


def smooth_labels(m):
    """The map's classes a pixel each, smoothed: each class's tiles blurred, the strongest wins."""
    if m not in _smooth:
        from scipy.ndimage import gaussian_filter
        g = np.array([[ord(c) for c in r] for r in sig.classes(m)], np.uint8)
        up = np.repeat(np.repeat(g, T, 0), T, 1)
        cls = np.frombuffer(b"LHCRW", np.uint8)
        best = np.full(up.shape, -1.0, np.float32)
        lab = np.zeros(up.shape, np.uint8)
        for c in cls:
            f = gaussian_filter((up == c).astype(np.float32), SIGMA, mode="nearest")
            lab[f > best] = c
            np.maximum(best, f, out=best)
        _smooth[m] = faces(lab)
    return _smooth[m]


CLASS_ORDER = np.sort(np.frombuffer(CLASSES.encode(), np.uint8))
CLASS_POS = np.array([CLASSES.index(chr(c)) for c in CLASS_ORDER])


def faces(lab):
    """Wall pixels the camera sees as a cliff face (F): those under the plateau, reached from it going
    straight down through wall. Wall with the plateau south of it (T) faces away: the plateau's top runs
    to a rim. The rest (C) is wall seen from the side."""
    wall = lab == ord("C")
    out = lab.copy()
    for letter, down in (("F", True), ("T", False)):
        got = np.zeros_like(wall)
        front = lab == ord("H")
        for _ in range(FACE_REACH):
            nxt = np.zeros_like(front)
            if down:
                nxt[1:] = front[:-1]
            else:
                nxt[:-1] = front[1:]
            nxt &= wall & ~got
            if not nxt.any():
                break
            got |= nxt
            front = nxt
        if letter == "T":
            got &= out != ord("F")
        out[got] = ord(letter)
    return out


def window_labels(m, x0, y0, w=None, h=None):
    """Smoothed classes for a window of the map from tile (x0, y0), w x h px, clamped at the edges."""
    w, h = w or KW, h or KH
    lab = smooth_labels(m)
    ys = np.clip(np.arange(y0 * T, y0 * T + h), 0, lab.shape[0] - 1)
    xs = np.clip(np.arange(x0 * T, x0 * T + w), 0, lab.shape[1] - 1)
    return lab[np.ix_(ys, xs)]


def window_classes(m, x0, y0):
    g = sig.classes(m)
    tw, th = KW // T + 1, KH // T + 1
    return [[sig.at(g, x0 + x, y0 + y) for x in range(tw)] for y in range(th)]


def label_image(cls):
    """Per pixel class letter codes (as uint8 of the letter) for a window's KW x KH."""
    a = np.zeros((KH, KW), np.uint8)
    for y in range(KH):
        for x in range(KW):
            a[y, x] = ord(cls[y // T][x // T])
    return a


def place_cast(cls):
    """Spots for a raptor and a 1x1 beetle: tiles of plain ground as far from any edge as can be."""
    th, tw = len(cls), len(cls[0])
    best = []
    for y in range(1, th - 2):
        for x in range(1, tw - 1):
            c = cls[y][x]
            if c not in "LH":
                continue
            d = 0
            while d < 4 and all(cls[min(max(yy, 0), th - 1)][min(max(xx, 0), tw - 1)] == c
                                for yy in range(y - d - 1, y + d + 2) for xx in range(x - d - 1, x + d + 2)):
                d += 1
            best.append((d, random.Random(x * 31 + y).random(), x, y))
    best.sort(reverse=True)
    out = []
    for d, _, x, y in best:
        if all(abs(x - ox) + abs(y - oy) > 3 for ox, oy in out):
            out.append((x, y))
        if len(out) == 2:
            break
    sheets = [("dinosaurs/raptor", 1), ("beetles/beetle1", 0)]
    return [(s, r, x * T + T // 2, y * T + T - 4) for (s, r), (x, y) in zip(sheets, out)]


def make_key(m, x0, y0):
    cls = window_classes(m, x0, y0)
    lab = window_labels(m, x0, y0)
    a = np.zeros((KH, KW, 3), np.uint8)
    for c, rgb in KEY_RGB.items():
        a[lab == ord(c)] = rgb
    stripe = (lab == ord("R")) & ((np.arange(KH) % 8) < 3)[:, None]
    a[stripe] = (150, 150, 150)
    im = Image.fromarray(a).convert("RGBA")
    cast = place_cast(cls)
    boxes = []
    for sheet, row, x, y in sorted(cast, key=lambda c: c[3]):
        f, ax, ay = round2.frame(sheet, row)
        im.alpha_composite(f, (x - ax, y - ay))
        l, t, r, b = f.getbbox()
        boxes.append((x - ax + l, y - ay + t, x - ax + r, y - ay + b))
    return im.convert("RGB"), cls, cast, boxes


def prompt(theme):
    return ("Image 1 is a layout key for one screen of a 2D real-time strategy game map, seen from above at a slight "
            "angle with south at the bottom. Two of the game's creatures stand on it, drawn at the game's real pixel "
            "size. In the key, " + round2.LEGEND + "Paint the finished game terrain as " + round2.THEMES[theme] +
            NO_DECOR + round2.STYLE + "Keep the creatures exactly as they are, where they are, unchanged. "
            "No other units, no buildings, text, labels, interface or frame.")


def draw_source(theme, w):
    m, x0, y0 = w
    stem = f"{KEYSET}_{theme}_{m}_{x0}_{y0}"
    key, cls, cast, boxes = make_key(m, x0, y0)
    SRC.mkdir(exist_ok=True)
    kp = SRC / f"key{KEYSET[3:]}_{m}_{x0}_{y0}.png"
    key.resize((KW * 4, KH * 4), Image.NEAREST).save(kp)
    (SRC / f"key{KEYSET[3:]}_{m}_{x0}_{y0}.json").write_text(json.dumps({"map": m, "x0": x0, "y0": y0, "cast": cast, "boxes": boxes}))
    if list((HERE / "raw").glob(stem + ".*[gp]")):
        return stem, "had"
    meta = generate(prompt(theme), HERE / "raw" / stem, NB3, "16:9", "2K", [kp], tag=f"terrain tbn {stem}")
    return stem, meta["px"]


def sources(theme, n, only=None):
    chosen = [c[0] for c in sig.windows(KW // T, KH // T, n)[0]]
    if only:
        chosen = [c for c in chosen if f"{c[0]}_{c[1]}_{c[2]}" in only]
    with ThreadPoolExecutor(8) as ex:
        for stem, px in ex.map(lambda c: draw_source(theme, c), chosen):
            print(stem, px, flush=True)


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "sources":
        sources(sys.argv[2], int(sys.argv[3]), sys.argv[4:] or None)


# ---- building a map ---------------------------------------------------------------------------------

M = 8            # a patch's margin round its tile
P = T + 2 * M    # a patch's side
LEAVE_OUT = {  # paintings never built from, and why
    "viewb_pre_canyon_32_54": "its low ground painted the plateau's red: read back as low ground, it would "
                              "lay plateau-coloured ground on low ground",
}
DEPTH_CAP = 48   # px: deeper inside a class than this counts as its middle
STEP = 4         # the grid spots are searched on; candidates are then nudged 2 px either way


class Library:
    """The cut paintings, their pixel classes, where patches may come from, and an index of the
    tile-aligned spots by configuration."""

    def __init__(self, theme, exclude=()):
        stems = sorted(p.stem for p in (HERE / "raw").glob(f"{KEYSET}_{theme}_*.jpg")
                       if not any(p.stem.endswith(e) for e in exclude) and p.stem not in LEAVE_OUT)
        self.tag = KEYSET + "_" + theme + ("_less_" + "_".join(exclude) if exclude else "")
        self.cls = []
        imgs, labs, valid, self.names = [], [], [], []
        for stem in stems:
            m, x0, y0 = stem.split("_")[2], *map(int, stem.split("_")[3:5])
            raw = HERE / "raw" / f"{stem}.jpg"
            if round2.canvas(raw)[0] != 480:
                print("not on the 480 canvas, left out:", stem)
                continue
            im, _, _ = round2.cut(raw, Image.open(raw).width / 480)
            cls = window_classes(m, x0, y0)
            meta = key_meta(m, x0, y0)
            ok = np.ones((KH, KW), bool)
            for l, t, r, b in meta["boxes"]:
                ok[max(0, t - 12):b + 12, max(0, l - 12):r + 12] = False
            imgs.append(np.array(im, np.float32)[:KH, :KW])
            labs.append(painting_labels(m, x0, y0))
            self.cls.append(cls)
            valid.append(ok)
            self.names.append(stem)
        for i in range(len(imgs)):
            valid[i] &= ~leaks(imgs[i], labs[i])
        # where most paintings set the plateau clearly lighter or darker than the low ground, leave out
        # those that set it the other way (on the moon, those kept the key's own greys)
        def level(im, lab, c):
            m = (lab == ord(c)) & (_dist(lab != ord(c)) >= 10)
            return np.median(im.mean(-1)[m]) if m.sum() > 200 else None
        diff = [(level(im, lab, "H"), level(im, lab, "L")) for im, lab in zip(imgs, labs)]
        diff = [None if h is None or l is None else h - l for h, l in diff]
        known = [d for d in diff if d is not None]
        if known and abs(np.median(known)) > 30:
            sign = np.sign(np.median(known))
            keep_ = [d is None or (np.sign(d) == sign and abs(d) > 15) for d in diff]
            for i in np.flatnonzero(~np.array(keep_)):
                print("plateau the other way round, left out:", self.names[i])
            imgs, labs, valid = ([v for v, k in zip(l_, keep_) if k] for l_ in (imgs, labs, valid))
            self.names = [v for v, k in zip(self.names, keep_) if k]
            self.cls = [v for v, k in zip(self.cls, keep_) if k]
        self.img, self.lab, self.ok = np.stack(imgs), np.stack(labs), np.stack(valid)
        self.key = self.lab.copy()  # what each painting's key asked for
        self.theme = theme
        if KEYSET.startswith("view"):
            self.read_paintings()
        self.even_tone()
        self.prob = self.looks_like(theme, tag="_read" if KEYSET.startswith("view") else "")
        self.no_stray_water()
        self.index()

    def read_paintings(self):
        """self.lab becomes what each painting shows, not what its key asked for (readback.py). NB3
        moves a plateau a tile or more from its key, once five tiles (canyon_40_20): matched by their
        keys, plateau ground was copied onto low ground, as soft slopes and loose lumps (Henry,
        2026-12-16)."""
        import readback
        self.lab = np.stack([readback.labels(n) for n in self.names])
        moved = (self.lab != self.key).mean((1, 2))
        for n, f in sorted(zip(self.names, moved), key=lambda t: -t[1])[:5]:
            print(f"painted away from its key: {n} {f:.0%}")

    def index(self):
        """Every spot whose whole patch may be used, on a STEP px grid, with a coarse picture of its
        classes (each class's share of 8 px cells) for finding spots shaped like what a tile wants;
        and, by class, the spots all of one class."""
        S = len(self.img)
        okc = np.pad(np.cumsum(np.cumsum(self.ok, 1), 2), ((0, 0), (1, 0), (1, 0)))
        ys, xs = np.mgrid[0:KH - P + 1:STEP, 0:KW - P + 1:STEP]
        spots, descs = [], []
        for s in range(S):
            full = okc[s, ys + P, xs + P] - okc[s, ys, xs + P] - okc[s, ys + P, xs] + okc[s, ys, xs] == P * P
            fx, fy = xs[full], ys[full]
            spots += [(s, int(x), int(y)) for x, y in zip(fx, fy)]
            descs.append(describe(self.lab[s], fx, fy))
        self.spots = np.array(spots)
        self.desc = np.concatenate(descs)
        self.desc_n2 = (self.desc ** 2).sum(1)
        dn = [depth(l) for l in self.lab]
        self.depth, self.near = np.stack([d for d, _ in dn]), np.stack([n for _, n in dn])
        self.plain, self.plain_d, self.plain_n = {}, {}, {}
        for c in [c for c in "LHCRW" if c in CLASSES]:
            spots = []
            for s in range(S):
                one = (self.lab[s] == ord(c)) & self.ok[s]
                ic = np.pad(np.cumsum(np.cumsum(one, 0), 1), ((1, 0), (1, 0)))
                ys2, xs2 = np.mgrid[0:KH - P + 1:2, 0:KW - P + 1:2]
                full = ic[ys2 + P, xs2 + P] - ic[ys2, xs2 + P] - ic[ys2 + P, xs2] + ic[ys2, xs2] == P * P
                spots += [(s, x, y) for x, y in zip(xs2[full], ys2[full])]
            self.plain[c] = spots
            self.plain_d[c] = np.array([self.depth[s, y + P // 2, x + P // 2] for s, x, y in spots], np.int32)
            self.plain_n[c] = np.array([self.near[s, y + P // 2, x + P // 2] for s, x, y in spots], np.uint8)
        print(len(self.names), "paintings;", len(self.spots), "spots;",
              {c: len(v) for c, v in self.plain.items()}, "plain spots")

    def plain_near(self, c, d, near, n, rng, tol=8):
        """n spots all of class c whose middle lies about d px inside it, by the same class (the
        nearest depths, if fewer)."""
        pool, pd, pn = self.plain.get(c) or [], self.plain_d.get(c), self.plain_n.get(c)
        if not pool:
            return []
        miss = np.abs(pd - d) + np.where(pn == near, 0, DEPTH_CAP)
        idx = np.flatnonzero(miss <= tol)
        if len(idx) < n // 2:
            idx = np.argsort(miss)[:n]
        pick = rng.sample(list(idx), min(n, len(idx)))
        return [pool[i] for i in pick]

    def shaped_like(self, want, n):
        """The n spots whose classes look most like want's (P x P class letters)."""
        q = describe(want[None], np.array([0]), np.array([0]), batch=True)[0]
        d = self.desc_n2 - 2 * self.desc @ q
        top = np.argpartition(d, min(n, len(d) - 1))[:n]
        return self.spots[top]

    def even_tone(self, sigma=32.0, amount=0.8):
        """Brings each painting's broad tone, away from its edges, toward the tone all the paintings
        share for that class: some paint the whole low ground darker, and copied in long runs that
        shows across a map. Detail, and the shading near edges, stay as painted."""
        from scipy.ndimage import gaussian_filter
        mean = {}
        for c in CLASSES:
            px = [im[(lab == ord(c)) & ok & (_dist(lab != ord(c)) >= 12)] for im, lab, ok in zip(self.img, self.lab, self.ok)]
            px = np.concatenate(px)
            if len(px):
                mean[c] = np.median(px, 0)
        if "H" in mean:
            mean["T"] = mean["E"] = mean["H"]  # a cliff top is the plateau's own ground, up to its rim
        for i, (im, lab) in enumerate(zip(self.img, self.lab)):
            want = np.zeros_like(im)
            for c, m in mean.items():
                want[lab == ord(c)] = m
            edge = np.zeros(lab.shape, bool)
            edge[:-1] |= lab[1:] != lab[:-1]
            edge[:, :-1] |= lab[:, 1:] != lab[:, :-1]
            w = np.clip((_dist(edge) - 8) / 24, 0, 1)[:, :, None]
            low = np.dstack([gaussian_filter(im[:, :, c], sigma) for c in range(3)])
            want = np.dstack([gaussian_filter(want[:, :, c], sigma) for c in range(3)])
            self.img[i] = np.clip(im + amount * w * (want - low), 0, 255)

    def looks_like(self, theme, n=4, tag=""):
        """prob[s, c]: how much each pixel of painting s looks like class c (CLASSES), by a mixture of
        Gaussians per class over features() learned from pixels deep inside each class's region in
        self.lab, across all the paintings."""
        from sklearn.mixture import GaussianMixture
        cache = HERE / "sources" / f"prob_{self.tag}{tag}.npy"
        names = HERE / "sources" / f"prob_{self.tag}{tag}.txt"
        if cache.exists() and names.exists() and names.read_text().split() == self.names:
            return np.load(cache)
        feats = [features(im) for im in self.img]
        rng = np.random.default_rng(0)
        models = []
        for c in CLASSES:
            xs = []
            for f, lab, ok in zip(feats, self.lab, self.ok):
                inside = lab == ord(c)
                deep = inside & (_dist(~inside) >= {"E": 2, "C": 6, "F": 6, "T": 6}.get(c, 10)) & ok
                xs.append(f[deep])
            x = np.concatenate(xs)
            if len(x) > 30000:
                x = x[rng.choice(len(x), 30000, replace=False)]
            models.append(GaussianMixture(n, covariance_type="full", random_state=0).fit(x) if len(x) > 200 else None)
            print(c, len(x), "pixels to learn from")
        S = len(self.img)
        ll = np.full((S, len(CLASSES), KH, KW), -1e4, np.float32)
        for s_, f in enumerate(feats):
            flat = f.reshape(-1, f.shape[-1])
            for i, m in enumerate(models):
                if m is not None:
                    ll[s_, i] = m.score_samples(flat).reshape(KH, KW)
        ll -= ll.max(1, keepdims=True)
        p = np.exp(np.maximum(ll, -30))
        prob = (p / p.sum(1, keepdims=True)).astype(np.float16)
        np.save(cache, prob)
        names.write_text("\n".join(self.names))
        return prob

    def no_stray_water(self, sure=0.8, min_px=40, margin=10):
        """Water NB3 painted where its key has none (a pool in a corner, a shore grown wide) is never
        copied: a patch of it once landed on dry ground in the canyon."""
        from scipy.ndimage import label as cc, binary_dilation
        if "W" not in CLASSES:
            return
        wi = CLASSES.index("W")
        for s in range(len(self.img)):
            dry = self.lab[s] != ord("W")
            wet = (self.prob[s, wi].astype(np.float32) > sure) & dry & (_dist(~dry) > 6) & self.ok[s]
            lb, n = cc(wet)
            if not n:
                continue
            big = (np.bincount(lb.ravel()) >= min_px)[lb] & (lb > 0)
            if big.any():
                print("stray water left out:", self.names[s], int(big.sum()), "px")
                self.ok[s] &= ~binary_dilation(big, iterations=margin)



def depth(lab):
    """How far each pixel lies inside its own class, px, up to DEPTH_CAP (uint8), and the class it
    lies nearest to (0 at DEPTH_CAP and beyond). Ground at a cliff's foot, near a face, is shaded in
    the paintings; ground behind a plateau's back edge, near its rim, is not."""
    from scipy.ndimage import distance_transform_edt
    out = np.full(lab.shape, float(DEPTH_CAP), np.float32)
    near = np.zeros(lab.shape, np.uint8)
    for c in np.unique(lab):
        m = lab == c
        if m.all():
            continue
        d, (iy, ix) = distance_transform_edt(m, return_indices=True)
        out[m] = d[m]
        near[m] = lab[iy[m], ix[m]]
    out = np.minimum(out, DEPTH_CAP)
    near[out >= DEPTH_CAP] = 0
    return out.astype(np.uint8), near


def describe(lab, xs, ys, batch=False):
    """For patches at (xs, ys) in lab (or, batch, one patch each of lab's first axis at 0, 0): each
    class's share of each 8 px cell, the cells over the tile itself counting double."""
    labs = lab if batch else lab[None]
    cls = np.frombuffer(CLASSES.encode(), np.uint8)
    n = 6  # cells across a patch: P // 8
    w = np.full(n, 1.0); w[1:n - 1] = np.sqrt(2)
    w2 = np.outer(w, w).ravel()
    out = []
    for i, l in enumerate(labs):
        onehot = (l[None] == cls[:, None, None]).astype(np.float32)
        ic = np.pad(np.cumsum(np.cumsum(onehot, 1), 2), ((0, 0), (1, 0), (1, 0)))
        x0 = (xs[:, None] + 8 * np.arange(n)[None])
        y0 = (ys[:, None] + 8 * np.arange(n)[None])
        Y0, X0 = y0[:, :, None], x0[:, None, :]
        f = (ic[:, Y0 + 8, X0 + 8] - ic[:, Y0, X0 + 8] - ic[:, Y0 + 8, X0] + ic[:, Y0, X0]) / 64.0
        f = f.reshape(len(cls), len(xs), n * n) * w2
        out.append(f.transpose(1, 0, 2).reshape(len(xs), -1))
    return np.concatenate(out).astype(np.float32)


def seam(err, axis):
    """The cheapest path across an overlap strip (err: rows x cols); along axis 0 a path down the
    rows (a column per row), along axis 1 a path across the columns (a row per column)."""
    e = err if axis == 0 else err.T
    h, w = e.shape
    c = e.copy()
    for y in range(1, h):
        left = np.r_[np.inf, c[y - 1, :-1]]
        right = np.r_[c[y - 1, 1:], np.inf]
        c[y] += np.minimum(np.minimum(left, c[y - 1]), right)
    path = np.zeros(h, int)
    path[-1] = int(np.argmin(c[-1]))
    for y in range(h - 2, -1, -1):
        x = path[y + 1]
        lo, hi = max(0, x - 1), min(w, x + 2)
        path[y] = lo + int(np.argmin(c[y, lo:hi]))
    return path


def synth(theme, mapname, k=160, seed=1, label_w=2000.0, look_w=6000.0, look_ok=0.25, reuse_w=150.0, keep=160,
          carry_bonus=60.0, region=None, lib=None, shape_n=120, depth_w=600.0, edge_w=8.0, labels=None):
    """The map's terrain, as an RGB array a pixel to the game's (region: (tx0, ty0, tx1, ty1) to build
    only that many tiles, for trying; labels: classes a pixel to use in place of the map's own, e.g. all
    low ground, for a layer of plain ground)."""
    lib = lib or Library(theme)
    rng = random.Random(seed)
    yy, xx = np.mgrid[0:P, 0:P]
    core = np.ones((P, P)); core[M:M + T, M:M + T] = 2
    core /= core.sum()
    g = sig.classes(mapname)
    smooth = labels if labels is not None else map_labels(mapname) if KEYSET != "src" else np.repeat(np.repeat(
        np.array([[ord(c) for c in r] for r in g], np.uint8), T, 0), T, 1)
    deep, deep_n = depth(smooth)
    th, tw = len(g), len(g[0])
    tx0, ty0, tx1, ty1 = region or (0, 0, tw, th)
    W, H = (tx1 - tx0) * T, (ty1 - ty0) * T
    out = np.zeros((H + 2 * M, W + 2 * M, 3), np.float32)
    filled = np.zeros((H + 2 * M, W + 2 * M), bool)
    pid = np.full((H + 2 * M, W + 2 * M), -1, np.int32)  # which patch each pixel came from
    placed = []  # (painting, its x, y less the patch's place in out)
    origin = {}  # tile -> (s, x, y) its patch came from
    used = {}
    for ty in range(ty0, ty1):
        for tx in range(tx0, tx1):
            # the target's classes over the patch, a pixel each (smoothed as the keys were)
            want = smooth[np.ix_(np.clip(np.arange(ty * T - M, ty * T - M + P), 0, smooth.shape[0] - 1),
                                 np.clip(np.arange(tx * T - M, tx * T - M + P), 0, smooth.shape[1] - 1))]
            win = np.ix_(np.clip(np.arange(ty * T - M, ty * T - M + P), 0, deep.shape[0] - 1),
                         np.clip(np.arange(tx * T - M, tx * T - M + P), 0, deep.shape[1] - 1))
            want_d, want_n = deep[win].astype(np.float32), deep_n[win]
            cands = []
            one = chr(want[0, 0]) if (want == want[0, 0]).all() else None
            pool = (lib.plain.get(one) or []) if one else []
            if len(pool) >= 20:
                # from as deep inside the class as the tile is: a lake's middle from deep water, not shallows
                cands += lib.plain_near(one, int(want_d[P // 2, P // 2]), want_n[P // 2, P // 2], k, rng)
            else:
                # spots in any painting shaped like the tile wants, whatever its key had there
                for s, x, y in lib.shaped_like(want, shape_n):
                    for jx in (-2, 0, 2):
                        for jy in (-2, 0, 2):
                            if (0 <= x + jx <= KW - P and 0 <= y + jy <= KH - P
                                    and lib.ok[s, y + jy:y + jy + P, x + jx:x + jx + P].all()):
                                cands.append((int(s), int(x + jx), int(y + jy)))
            # carrying on from the tile to the left or above, in the same painting
            carry = []
            for (nx, ny), (ox, oy) in (((tx - 1, ty), (T, 0)), ((tx, ty - 1), (0, T))):
                if (nx, ny) in origin:
                    s, x, y = origin[(nx, ny)]
                    if 0 <= x + ox <= KW - P and 0 <= y + oy <= KH - P and lib.ok[s, y + oy:y + oy + P, x + ox:x + ox + P].all():
                        carry.append((s, x + ox, y + oy))
            cands = list(dict.fromkeys(carry + cands))
            S_, X_, Y_ = (np.array(v) for v in zip(*cands))
            si, ys_, xs_ = S_[:, None, None], Y_[:, None, None] + yy, X_[:, None, None] + xx
            lab_err = ((lib.lab[si, ys_, xs_] != want) * core).sum((1, 2))
            ci = np.searchsorted(CLASS_ORDER, want.ravel())
            ci = CLASS_POS[ci].reshape(P, P)
            look_err = ((1 - lib.prob[si, ci[None], ys_, xs_].astype(np.float32)) * core).sum((1, 2))
            depth_err = ((np.abs(lib.depth[si, ys_, xs_].astype(np.float32) - want_d) / DEPTH_CAP
                          + (lib.near[si, ys_, xs_] != want_n)) * core).sum((1, 2))
            reuse = np.array([used.get((s, (x + M) // T, (y + M) // T), 0) for s, x, y in cands])
            # the look only rules out patches that plainly aren't what the map wants there
            first = (label_w * lab_err + look_w * np.maximum(look_err - look_ok, 0) + reuse_w * reuse
                     + depth_w * depth_err)
            first[:len(carry)] -= carry_bonus
            # all within reach of the best on the key and look go on to the overlap, the carried always
            near_ = np.flatnonzero(first <= first.min() + 300)
            if len(near_) > keep:
                near_ = np.r_[np.arange(len(carry)), np.random.default_rng(rng.random().__hash__() % 2**32).choice(near_, keep, replace=False)]
            best = np.unique(np.r_[near_, np.argsort(first)[:8]])
            oy_, ox_ = (ty - ty0) * T, (tx - tx0) * T
            have = filled[oy_:oy_ + P, ox_:ox_ + P]
            if have.any():
                hy, hx = np.nonzero(have)
                # near the map's edges (a plateau's rim, a cliff's foot, a shore) what's laid must
                # carry on to the pixel: two outlines a few px apart show as a jog or a doubled line
                bnd = np.zeros((P, P), bool)
                bnd[:-1] |= want[1:] != want[:-1]
                bnd[1:] |= want[1:] != want[:-1]
                bnd[:, :-1] |= want[:, 1:] != want[:, :-1]
                bnd[:, 1:] |= want[:, 1:] != want[:, :-1]
                wgt = (1 + edge_w * (_dist(bnd) <= 3))[hy, hx] if bnd.any() else np.ones(len(hy))
                wgt = wgt / wgt.sum()
                there = out[oy_ + hy, ox_ + hx]

                def overlap(S__, X__, Y__):
                    pi = lib.img[S__[:, None], Y__[:, None] + hy, X__[:, None] + hx]
                    return (((pi - there) ** 2).sum(-1) * wgt).sum(1)
                ov_err = overlap(S_[best], X_[best], Y_[best])
            else:
                ov_err = np.zeros(len(best))
            total = first[best] + ov_err
            i = int(best[np.argmin(total)])
            s, x, y = cands[i]
            if have.any() and not one:
                # the closest few, nudged a pixel each way: the spots lie on a 2 px grid
                nudges = []
                for j in best[np.argsort(total)[:6]]:
                    for dx in (-1, 0, 1):
                        for dy in (-1, 0, 1):
                            sj, xj, yj = cands[j][0], cands[j][1] + dx, cands[j][2] + dy
                            if (dx or dy) and 0 <= xj <= KW - P and 0 <= yj <= KH - P and lib.ok[sj, yj:yj + P, xj:xj + P].all():
                                nudges.append((j, sj, xj, yj))
                if nudges:
                    J, NS, NX, NY = (np.array(v) for v in zip(*nudges))
                    le = ((lib.lab[NS[:, None, None], NY[:, None, None] + yy, NX[:, None, None] + xx] != want) * core).sum((1, 2))
                    cost = first[J] + label_w * (le - lab_err[J]) + overlap(NS, NX, NY)
                    if cost.min() < total.min():
                        k_ = int(np.argmin(cost))
                        s, x, y = int(NS[k_]), int(NX[k_]), int(NY[k_])
            patch = lib.img[s, y:y + P, x:x + P]
            # cut it in along the cheapest seams through what's already there
            new = np.ones((P, P), bool)
            if have.any():
                err = ((patch - out[oy_:oy_ + P, ox_:ox_ + P]) ** 2).sum(-1)
                if have[:, :2 * M].all():
                    pv = seam(err[:, :2 * M], 0)
                    new &= ~(np.arange(P)[None, :] < pv[:, None])
                if have[:2 * M, :].all():
                    ph = seam(err[:2 * M, :], 1)
                    new &= ~(np.arange(P)[:, None] < ph[None, :])
                new |= ~have
            region_ = out[oy_:oy_ + P, ox_:ox_ + P]
            region_[new] = patch[new]
            pid[oy_:oy_ + P, ox_:ox_ + P][new] = len(placed)
            placed.append((s, x - ox_, y - oy_))
            filled[oy_:oy_ + P, ox_:ox_ + P] = True
            origin[(tx, ty)] = (s, x, y)
            used[(s, (x + M) // T, (y + M) // T)] = used.get((s, (x + M) // T, (y + M) // T), 0) + 1
    out = blend(out, pid, placed, lib, out.copy())
    return out[M:M + H, M:M + W].round().clip(0, 255).astype(np.uint8), origin, lib


def blend(out, pid, placed, lib, raw=None, anchor=48.0):
    """Gradient-domain stitching: the picture whose differences between neighbours are as painted,
    and across a seam the mean of the two paintings' own differences there, solved with a DCT
    (Neumann edges). A tone that differs between two paintings is spread over a wide area instead of
    showing as a line; detail stays."""
    from scipy.fft import dctn, idctn
    h, w, _ = out.shape
    pl = np.array(placed)  # (n, 3): painting, dx, dy
    ps, pdx, pdy = pl[pid, 0], pl[pid, 1], pl[pid, 2]
    yy, xx = np.mgrid[0:h, 0:w]

    def src(ix, ox, oy):
        """Painting pixels for patch index arrays at out offsets (ox, oy) from each pixel."""
        s_, sx, sy = ps[ix], xx[ix] + ox + pdx[ix], yy[ix] + oy + pdy[ix]
        ok = (sx >= 0) & (sx < KW) & (sy >= 0) & (sy < KH)
        v = np.zeros(sx.shape + (3,), np.float32)
        v[ok] = lib.img[s_[ok], sy[ok], sx[ok]]
        return v, ok

    g = []
    for axis in (1, 0):  # x then y differences
        a = [slice(None), slice(None)]
        b = [slice(None), slice(None)]
        a[axis], b[axis] = slice(0, -1), slice(1, None)
        d = np.zeros((h, w, 3), np.float32)
        d[tuple(a)] = out[tuple(b)] - out[tuple(a)]
        seam_ = np.zeros((h, w), bool)
        seam_[tuple(a)] = pid[tuple(a)] != pid[tuple(b)]
        idx = np.nonzero(seam_)
        if len(idx[0]):
            step = (1, 0) if axis == 1 else (0, 1)
            # the first patch's own difference there, and the second's
            here = (idx[0], idx[1])
            there = (idx[0] + step[1], idx[1] + step[0])
            p0 = np.zeros((h, w), bool); p0[here] = True
            sa, oka = src(here, 0, 0)
            sb, okb = src(here, step[0], step[1])
            ga = np.where((oka & okb)[:, None], sb - sa, d[here])
            # the second patch: its pixel there and the one before it
            ps2, pdx2, pdy2 = ps[there], pdx[there], pdy[there]
            sx2, sy2 = xx[there] + pdx2, yy[there] + pdy2
            ok2 = (sx2 - step[0] >= 0) & (sy2 - step[1] >= 0) & (sx2 < KW) & (sy2 < KH)
            gb = d[here].copy()
            gb[ok2] = lib.img[ps2[ok2], sy2[ok2], sx2[ok2]] - lib.img[ps2[ok2], sy2[ok2] - step[1], sx2[ok2] - step[0]]
            d[here] = (ga + gb) / 2
        g.append(d)
    gx, gy = g
    div = gx.copy()
    div[:, 1:] -= gx[:, :-1]
    div += gy
    div[1:] -= gy[:-1]
    ky = 2 * np.cos(np.pi * np.arange(h) / h) - 2
    kx = 2 * np.cos(np.pi * np.arange(w) / w) - 2
    den = ky[:, None] + kx[None, :]
    den[0, 0] = 1
    res = np.empty_like(out)
    for c in range(3):
        f = dctn(div[:, :, c], type=2, norm="ortho")
        u = f / den
        u[0, 0] = 0
        u = idctn(u, type=2, norm="ortho")
        res[:, :, c] = u - u.mean() + out[:, :, c].mean()
    if raw is not None:
        # the solve keeps no tone of its own over long distances: pin what's wider than a few tiles to
        # the patches' own, so the seams' fixes stay and nothing drifts across the map
        from scipy.ndimage import gaussian_filter
        for c in range(3):
            res[:, :, c] += gaussian_filter(raw[:, :, c], anchor) - gaussian_filter(res[:, :, c], anchor)
    return res


# ---- what each painting shows ------------------------------------------------------------------------

def _box(a, r):
    """Mean over a (2r+1) square, edges clamped."""
    k = 2 * r + 1
    p = np.pad(a, [(r, r), (r, r)] + [(0, 0)] * (a.ndim - 2), mode="edge")
    c = np.cumsum(np.cumsum(p, 0), 1)
    c = np.pad(c, [(1, 0), (1, 0)] + [(0, 0)] * (a.ndim - 2))
    return (c[k:, k:] - c[:-k, k:] - c[k:, :-k] + c[:-k, :-k]) / (k * k)


def _dist(mask):
    """Each pixel's distance in px to the nearest True pixel."""
    from scipy.ndimage import distance_transform_edt
    return distance_transform_edt(~mask) if mask.any() else np.full(mask.shape, 1e9)


def features(img):
    """Per pixel: its 5x5 mean colour, and how much it varies there (light, and up and down)."""
    a = img.astype(np.float32)
    lum = a @ np.array([0.3, 0.59, 0.11], np.float32)
    m = _box(a, 2)
    var = np.sqrt(np.maximum(_box(lum ** 2, 2) - _box(lum, 2) ** 2, 0))
    gy = np.abs(np.diff(lum, axis=0, append=lum[-1:]))
    gx = np.abs(np.diff(lum, axis=1, append=lum[:, -1:]))
    return np.dstack([m, var, _box(gx, 2), _box(gy, 2)])


def painted(img, lab, reach=20, k=3):
    """The class each pixel of a painting shows, from its key's: each class's look is learned from
    pixels well inside its key region, and a pixel may take a class only within `reach` px of it."""
    f = features(img)
    h, w, n = f.shape
    classes = [c for c in "LHCRW" if (lab == ord(c)).any()]
    score = np.full((len(classes), h, w), -1e9, np.float32)
    for i, c in enumerate(classes):
        inside = lab == ord(c)
        d_out = _dist(~inside)       # how far inside its region
        d_in = _dist(inside)         # how far from it
        sure = inside & (d_out >= 8)
        if sure.sum() < 50:
            sure = inside & (d_out >= 3)
        x = f[sure]
        rng = np.random.default_rng(0)
        cent = x[rng.choice(len(x), min(k, len(x)), replace=False)]
        for _ in range(8):
            a = ((x[:, None] - cent[None]) ** 2).sum(-1).argmin(1)
            cent = np.array([x[a == j].mean(0) if (a == j).any() else cent[j] for j in range(len(cent))])
        sd = x.std(0) + 4
        ll = -(((f[:, :, None] - cent[None, None]) / sd) ** 2).sum(-1).min(-1)
        prior = np.where(d_in <= 2, 0, -0.15 * (d_in - 2))
        score[i] = np.where(d_in <= reach, ll + prior, -1e9)
    score = np.stack([_box(s, 2) for s in score])
    return np.array([ord(classes[j]) for j in score.argmax(0).ravel()], np.uint8).reshape(h, w)


def leaks(img, lab=None, min_px=300):
    """Pixels where the key shows through unpainted: wide areas as flat as the key's own fill and
    within a few levels of the key's colour there (the moon's own greys are near the key's greys, but
    never that flat over that much)."""
    from scipy.ndimage import label as cc, binary_dilation
    a = img.astype(np.float32)
    flat = _box(((a - _box(a, 4)) ** 2).sum(-1), 4) < 6
    near = np.zeros(a.shape[:2], bool)
    if lab is None:
        for rgb in KEY_RGB.values():
            near |= np.abs(a - np.array(rgb)).max(-1) < 18
    else:
        for c, rgb in KEY_RGB.items():
            near |= (lab == ord(c)) & (np.abs(a - np.array(rgb)).max(-1) < 12)
    m = flat & near
    lb, n = cc(m)
    if n:
        sizes = np.bincount(lb.ravel())
        m = (sizes >= min_px)[lb] & (lb > 0)
    return binary_dilation(m, iterations=4)
