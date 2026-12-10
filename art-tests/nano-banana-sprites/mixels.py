#!/usr/bin/env python3
"""A pixel-art extractor that works from patches of one colour, Henry's idea (2026-12-09): "I wonder if
we can improve the pixel extraction by using a bfs that iterates over patches of one color (aka mixels)
as nodes?"

Nano Banana draws pixel art on its own grid of 1024/N raw px, which nb-pixel finds from the spacing of
edges across the whole picture. On the raptors that read was often a multiple or a fraction of the real
pixel (3.2 raw px for about 10; 32 for 16), and some drawings mix two pixel sizes (design/art.md). Here:

1. **Patches.** The sprite (nb-pixel's own backdrop keying, so both start from the same pixels) is
   smoothed by a 3x3 median against the JPEG's grain, cut to PALETTE colours, and each connected run of
   one colour is a patch: a node. Two patches touching along a side are neighbours.
2. **Noise merged.** Specks under SPECK0 raw px go into the neighbour they share the most border with.
   Then neighbours whose mean colours differ by less than SAME are one patch (joined over the graph of
   patches, as a breadth-first walk would), and specks under SPECK go too. Raw, the JPEG's grain made
   12,000 to 37,000 patches of a raptor, and its runs read as 3 to 12 px; joined, 110 to 230 patches,
   and the runs fall on whole pixels. Last, slivers thinner than SLIVER pixels (the soft edge between
   two colours) go into a neighbour.
3. **The pixel.** Along rows and columns, every run of one patch is a whole number of pixels. The pixel
   is the largest size that most runs are whole multiples of (`pixel_size`): a fraction of it fits as
   well, a multiple doesn't fit the thin runs (outlines, an eye). So a drawing that mixes pixels of 16
   and 32 is cut on 16.
4. **Grid lines** where patch edges line up, placed one by one so the spacing can drift a little
   (`grid_lines`).
5. **Each cell** takes the patch that covers most of it, with the thin parts of patches (an outline, a
   stick: where a disk THIN cells across doesn't fit) counted THIN_BONUS times, so a line drawn half a pixel off the grid keeps
   its cells rather than losing them to the fill on each side (`cells`). A cell mostly backdrop is
   empty unless thin parts take it.
6. **Colours:** a cell's colour is its patch's commonest palette colour, each palette colour the mean
   of its raw pixels. (Taking each cell's own commonest colour kept the JPEG's grain as specks, 2 to 4
   times nb-pixel's; one colour a patch leaves fewer than nb-pixel's.)

Cutting smaller than drawn (`--width`) uses the same cells on a coarser grid, so outlines and other thin
patches stay a pixel wide.

The breadth-first walk patch to patch Henry described would let the grid bend locally; the grid lines
here bend only along whole rows and columns. That is the next step if a drawing's grid drifts within a
row (Claude's note).

    python mixels.py extract RAW OUT [--pixel P] [--width W]  # one raw picture to a sprite
    python mixels.py compare                # previews/mixels_compare.png: nb-pixel and this, on the raws in
                                            # CASES, with sizes, outline breaks and error against the raw
    python mixels.py compare_cut            # previews/mixels_cut.png: the same, cut smaller than drawn (CUTS)
"""
from __future__ import annotations

import argparse
import importlib.util
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy import ndimage

from side_masters import NB_PIXEL

HERE = Path(__file__).resolve().parent
OUT = HERE / "work" / "mixels"

PALETTE = 40      # colours the sprite is cut to before it's split into patches (Claude's numbers, all)
SPECK0 = 12       # raw px: a patch smaller is noise, before neighbours are joined
SAME = 30         # sum of the three channels' differences: neighbours closer are one patch
SPECK = 30        # raw px: a patch smaller is noise, after
SLIVER = 0.4      # pixels: a patch thinner is the soft edge between two others
THIN = 1.25       # cells: a part of a patch narrower is a line (an outline, a stick)
THIN_BONUS = 1.6  # how much more a thin patch's share of a cell counts
EMPTY = 0.5       # a cell with more backdrop than this is empty, unless a thin patch takes it


def nb_module():
    spec = importlib.util.spec_from_file_location("nb_pixel", NB_PIXEL)
    nb = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(nb)
    return nb


NB = nb_module()


def keyed(raw: Path) -> np.ndarray:
    """The raw picture with nb-pixel's own backdrop keying: RGBA, the backdrop transparent."""
    im = Image.open(raw).convert("RGBA")
    return np.array(NB.remove_sprite_backdrop(im, NB.detect_mode_and_bg(im)[1]))


def quantize(a: np.ndarray) -> np.ndarray:
    """Each opaque pixel's palette colour (0..PALETTE-1), the backdrop -1."""
    op = a[..., 3] >= 128
    q = np.full(op.shape, -1, np.int32)
    strip = Image.fromarray(a[op][:, :3].reshape(1, -1, 3))
    idx = np.array(strip.quantize(colors=PALETTE, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE))
    q[op] = idx.reshape(-1)
    return q


def label(q: np.ndarray) -> np.ndarray:
    """Patches: 4-connected runs of one palette colour, numbered from 1; the backdrop 0."""
    L = np.zeros(q.shape, np.int32)
    n = 0
    for c in np.unique(q[q >= 0]):
        lab, k = ndimage.label(q == c)
        L[lab > 0] = lab[lab > 0] + n
        n += k
    return L


def adjacency(L: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """Every pair of patches that touch along a side (both ways round), and how many sides they share."""
    a = np.concatenate([L[:, :-1].ravel(), L[:-1, :].ravel()])
    b = np.concatenate([L[:, 1:].ravel(), L[1:, :].ravel()])
    m = a != b
    pairs = np.concatenate([np.stack([a[m], b[m]], 1), np.stack([b[m], a[m]], 1)])
    keys, counts = np.unique(pairs, axis=0, return_counts=True)
    return keys, counts


def thickness(L: np.ndarray) -> np.ndarray:
    """Each patch's thickness in raw px: twice the furthest any of its pixels is from its edge."""
    edge = np.zeros(L.shape, bool)
    edge[:, 1:] |= L[:, 1:] != L[:, :-1]
    edge[:, :-1] |= L[:, 1:] != L[:, :-1]
    edge[1:, :] |= L[1:, :] != L[:-1, :]
    edge[:-1, :] |= L[1:, :] != L[:-1, :]
    d = ndimage.distance_transform_edt(~edge)
    t = np.zeros(L.max() + 1)
    ids = np.arange(1, L.max() + 1)
    t[1:] = 2 * ndimage.maximum(d, L, ids) + 1
    return t


def merge(L: np.ndarray, bad: np.ndarray) -> np.ndarray:
    """Each bad patch into the good neighbour it shares the most border with (the backdrop only if it
    has no other), repeated while any bad patch has a neighbour to go to."""
    for _ in range(8):
        keys, counts = adjacency(L)
        sel = bad[keys[:, 0]] & ~bad[keys[:, 1]] & (keys[:, 0] != 0)
        if not sel.any():
            break
        k, c = keys[sel], counts[sel]
        # the backdrop only as a last choice
        c = np.where(k[:, 1] == 0, 0, c) + 1
        order = np.lexsort((-c, k[:, 0]))
        k = k[order]
        first = np.unique(k[:, 0], return_index=True)[1]
        to = np.arange(len(bad))
        to[k[first, 0]] = k[first, 1]
        L = to[L]
        bad = bad.copy()
        bad[k[first, 0]] = False
    return L


def join(L: np.ndarray, rgb: np.ndarray, tol: float = SAME) -> np.ndarray:
    """Neighbouring patches whose mean colours differ by less than `tol` joined into one, over the
    graph of patches, repeated until none are left (the backdrop never joins)."""
    flat = rgb.reshape(-1, 3).astype(float)
    for _ in range(8):
        n = L.max() + 1
        cnt = np.maximum(np.bincount(L.ravel(), minlength=n), 1).astype(float)
        mean = np.stack([np.bincount(L.ravel(), flat[:, c], minlength=n) for c in range(3)], 1) / cnt[:, None]
        keys, _ = adjacency(L)
        keys = keys[(keys[:, 0] < keys[:, 1]) & (keys[:, 0] != 0)]
        pairs = keys[np.abs(mean[keys[:, 0]] - mean[keys[:, 1]]).sum(1) < tol]
        if not len(pairs):
            break
        parent = np.arange(n)

        def root(x: int) -> int:
            while parent[x] != x:
                parent[x] = parent[parent[x]]
                x = parent[x]
            return x

        for u, v in pairs:
            ru, rv = root(u), root(v)
            if ru != rv:
                parent[max(ru, rv)] = min(ru, rv)
        L = np.array([root(i) for i in range(n)])[L]
        L = np.unique(L, return_inverse=True)[1].reshape(L.shape)
    return L


def runs(L: np.ndarray, step: int = 2) -> np.ndarray:
    """The lengths of every run of one patch along every `step`th row and column, inside the sprite."""
    out = []
    for M in (L[::step], L.T[::step]):
        for row in M:
            ch = np.nonzero(row[1:] != row[:-1])[0] + 1
            b = np.concatenate([[0], ch, [len(row)]])
            lens, labs = np.diff(b), row[b[:-1]]
            out.append(lens[labs != 0])
    return np.concatenate(out).astype(float)


PROMINENT = 0.25  # a run length this share of the commonest one's count is a size the drawing uses


def pixel_size(r: np.ndarray, lo: float = 4.0, hi: float = 64.0) -> tuple[float, np.ndarray, np.ndarray]:
    """The drawing's pixel in raw px: the shortest run length that is common (a peak of the lightly
    smoothed count of run lengths, at least PROMINENT of the highest), taken as the mean of the runs
    within an eighth of it, then refined to the size whose multiples fit the runs best. Returns it with
    the smoothed count at every length.

    The first try, the largest size most runs are multiples of, took half the pixel whenever runs came
    out a pixel short or long of a multiple (rts_se_8 at 10 raw px for its 20.5; the 1x1 beetle's front
    at 6.5 for its 20)."""
    r = r[r >= 3]
    h = np.bincount(np.round(r).astype(int), minlength=int(hi) + 2).astype(float)
    s = np.convolve(h, [0.25, 0.5, 0.25], "same")
    ws = np.arange(len(s))
    top = s[int(lo):int(hi)].max()
    peaks = [w for w in range(int(lo), int(hi)) if s[w] >= s[w - 1] and s[w] >= s[w + 1] and s[w] >= PROMINENT * top]
    w = min(peaks) if peaks else int(lo) + int(np.argmax(s[int(lo):int(hi)]))
    near = r[(r >= 0.88 * w) & (r <= 1.12 * w)]
    p = float(near.mean()) if len(near) else float(w)
    # refined: the size whose multiples best fit the runs near them, by least squares
    k = np.round(r / p)
    fit = (k >= 1) & (np.abs(r - k * p) <= 0.15 * p)
    if fit.sum() > 20:
        p = float((k[fit] * r[fit]).sum() / (k[fit] ** 2).sum())
    return p, ws, s


def grid_lines(L: np.ndarray, axis: int, p: float, lo: int, hi: int) -> np.ndarray:
    """Grid lines across one axis, from lo to hi: where patch edges line up, a pixel apart give or take
    a fifth (placed by dynamic programming)."""
    M = L if axis == 0 else L.T
    prof = np.zeros(M.shape[1] + 1)
    prof[1:-1] = (M[:, 1:] != M[:, :-1]).sum(0)
    prof = np.convolve(prof, [0.25, 0.5, 1, 0.5, 0.25], "same")
    prof /= max(np.percentile(prof[prof > 0], 95), 1e-6) if (prof > 0).any() else 1
    lam = 1 / (0.15 * p) ** 2
    n = len(prof)
    lo, hi = max(lo, 0), min(hi, n - 1)
    dp = np.full(n, -np.inf)
    back = np.full(n, -1)
    dp[lo:min(lo + int(np.ceil(p)), hi) + 1] = prof[lo:min(lo + int(np.ceil(p)), hi) + 1]
    dmin, dmax = int(np.floor(0.8 * p)), int(np.ceil(1.2 * p))
    for x in range(lo + 1, hi + 1):
        a, b = max(lo, x - dmax), x - dmin
        if b < a:
            continue
        cand = dp[a:b + 1] - lam * (x - np.arange(a, b + 1) - p) ** 2
        j = int(np.argmax(cand))
        if np.isfinite(cand[j]) and cand[j] + prof[x] > dp[x]:
            dp[x] = cand[j] + prof[x]
            back[x] = a + j
    tail = np.arange(max(lo, hi - int(np.ceil(p))), hi + 1)
    x = int(tail[np.argmax(dp[tail])])
    lines = [x]
    while back[x] >= 0:
        x = int(back[x])
        lines.append(x)
    return np.array(lines[::-1])


def thin_parts(L: np.ndarray, size: float) -> np.ndarray:
    """Every pixel in a thin part of its patch: where a disk `size` raw px across doesn't fit inside
    the patch (what a morphological opening takes away). An outline is thin along its length even
    where it widens at a corner, which a patch's own thickness misses."""
    T = np.zeros(L.shape, bool)
    r = size / 2
    k = int(np.ceil(r))
    yy, xx = np.mgrid[-k:k + 1, -k:k + 1]
    disk = xx * xx + yy * yy <= r * r
    for i, sl in enumerate(ndimage.find_objects(L), start=1):
        if sl is None:
            continue
        m = L[sl] == i
        op = ndimage.binary_opening(np.pad(m, k + 1), structure=disk)[k + 1:-k - 1, k + 1:-k - 1]
        T[sl] |= m & ~op
    return T


def cells(L: np.ndarray, X: np.ndarray, Y: np.ndarray, T: np.ndarray) -> np.ndarray:
    """Each cell's patch (0: empty), by its share of the cell, a patch's pixels in thin parts (`T`)
    counted THIN_BONUS times. A cell mostly backdrop is empty unless thin parts win it."""
    H, W = L.shape
    cx = np.searchsorted(X, np.arange(W), "right") - 1
    cy = np.searchsorted(Y, np.arange(H), "right") - 1
    nx, ny = len(X) - 1, len(Y) - 1
    ok = (cx[None, :] >= 0) & (cx[None, :] < nx) & (cy[:, None] >= 0) & (cy[:, None] < ny)
    cid = (cy[:, None] * nx + cx[None, :])[ok]
    lab, thin = L[ok], T[ok] & (L[ok] != 0)
    n = L.max() + 1
    key = cid.astype(np.int64) * n + lab
    uk, inv = np.unique(key, return_inverse=True)
    cnt = np.bincount(inv)
    cnt_thin = np.bincount(inv, weights=thin)
    cell, patch = uk // n, uk % n
    area = np.bincount(cid, minlength=nx * ny)
    share = cnt / area[cell]
    weight = (cnt - cnt_thin + THIN_BONUS * cnt_thin) / area[cell]
    thin_won = cnt_thin >= 0.25 * area[cell]
    order = np.lexsort((-weight, cell))
    cell, patch, share, thin_won = cell[order], patch[order], share[order], thin_won[order]
    first = np.unique(cell, return_index=True)[1]
    out = np.zeros(nx * ny, np.int32)
    out[cell[first]] = patch[first]
    bg = np.zeros(nx * ny)
    bgsel = patch == 0
    bg[cell[bgsel]] = share[bgsel]
    win_thin = np.zeros(nx * ny, bool)
    win_thin[cell[first]] = thin_won[first]
    out[(bg > EMPTY) & ~win_thin] = 0
    return out.reshape(ny, nx)


def extract(raw: Path, pixel: float | None = None, width: int | None = None) -> dict:
    """One raw picture to a sprite. Returns the sprite (RGBA), the pixel found, and what's needed to
    paint it back (`painted`)."""
    a = keyed(raw)
    sm = a.copy()
    for c in range(3):
        sm[..., c] = ndimage.median_filter(a[..., c], size=3)
    q = quantize(sm)
    L = label(q)
    L = merge(L, np.bincount(L.ravel()) < SPECK0)
    L = join(L, sm[..., :3], SAME)
    L = merge(L, np.bincount(L.ravel()) < SPECK)
    L = np.unique(L, return_inverse=True)[1].reshape(L.shape)
    p_found, ps, score = pixel_size(runs(L))
    p = pixel or p_found
    t = thickness(L)
    L = merge(L, (t < SLIVER * p) & (np.arange(len(t)) != 0))
    L = np.unique(L, return_inverse=True)[1].reshape(L.shape)
    t = thickness(L)
    ys, xs = np.nonzero(L)
    if width:
        p = (xs.max() + 1 - xs.min()) / width
    X = grid_lines(L, 0, p, int(xs.min() - p), int(xs.max() + 1 + p))
    Y = grid_lines(L, 1, p, int(ys.min() - p), int(ys.max() + 1 + p))
    C = cells(L, X, Y, thin_parts(L, THIN * p))
    # colours: each patch's commonest palette colour; each palette colour the mean of its raw pixels
    n = L.max() + 1
    k, c = np.unique(L.ravel().astype(np.int64) * PALETTE + np.maximum(q.ravel(), 0), return_counts=True)
    pl, pcol = k // PALETTE, k % PALETTE
    order = np.lexsort((-c, pl))
    pl, pcol = pl[order], pcol[order]
    first = np.unique(pl, return_index=True)[1]
    pmode = np.full(n, -1)
    pmode[pl[first]] = pcol[first]
    colour = np.where(C > 0, pmode[C], -1).ravel()
    rgb, qa = a[..., :3].reshape(-1, 3).astype(float), q.ravel()
    pal = np.zeros((PALETTE, 3))
    for i in range(PALETTE):
        if (qa == i).any():
            pal[i] = rgb[qa == i].mean(0)
    colour = colour.reshape(C.shape)
    img = np.zeros(C.shape + (4,), np.uint8)
    on = (C > 0) & (colour >= 0)
    img[on, :3] = np.round(pal[colour[on]]).astype(np.uint8)
    img[on, 3] = 255
    ys, xs = np.nonzero(on)
    y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    return {"sprite": Image.fromarray(img[y0:y1, x0:x1]), "pixel": p, "pixel_found": p_found,
            "X": X[x0:x1 + 1], "Y": Y[y0:y1 + 1], "keyed": a, "scores": (ps, score),
            "patches": int(L.max())}


def painted(sprite: Image.Image, X: np.ndarray, Y: np.ndarray, shape: tuple[int, int]) -> np.ndarray:
    """A sprite painted back over the raw picture's pixels on its grid lines."""
    s = np.array(sprite.convert("RGBA"))
    out = np.zeros(shape + (4,), np.uint8)
    for j in range(len(Y) - 1):
        for i in range(len(X) - 1):
            out[Y[j]:Y[j + 1], X[i]:X[i + 1]] = s[j, i]
    return out


def nb_extract(raw: Path, pixel: float | None = None) -> dict:
    """nb-pixel's extract, on its own pixel or on `pixel`, with its grid lines kept to paint it back."""
    im = Image.open(raw).convert("RGBA")
    work = NB.remove_sprite_backdrop(im, NB.detect_mode_and_bg(im)[1])
    bbox = work.getbbox()
    gx, gy = NB.compute_edge_profiles(work, bbox)
    px, py, conf = NB.detect_native_period(work, gx, gy, bbox)
    if pixel:
        px = py = pixel
    X = NB.fit_elastic_grid_lines(gx, max(0, bbox[0] - int(px)), min(im.width - 1, bbox[2] + int(px)), px)
    Y = NB.fit_elastic_grid_lines(gy, max(0, bbox[1] - int(py)), min(im.height - 1, bbox[3] + int(py)), py)
    sprite = NB.sample_native_cells(work, X, Y, full_bleed=False, max_colors=32, pad=0)
    # where nb-pixel's crop starts: its first cells with half their core opaque
    a = np.array(work)
    opq = np.zeros((len(Y) - 1, len(X) - 1), bool)
    for j in range(len(Y) - 1):
        y0, y1 = Y[j], min(im.height, Y[j + 1])
        ty = min((y1 - y0 - 1) // 2, max(0, int((y1 - y0) * 0.22)))
        for i in range(len(X) - 1):
            x0, x1 = X[i], min(im.width, X[i + 1])
            tx = min((x1 - x0 - 1) // 2, max(0, int((x1 - x0) * 0.22)))
            core = a[y0 + ty:max(y0 + ty + 1, y1 - ty), x0 + tx:max(x0 + tx + 1, x1 - tx), 3]
            opq[j, i] = core.size > 0 and (core > 128).sum() * 2 >= core.size
    ys, xs = np.nonzero(opq)
    return {"sprite": sprite, "pixel": 0.5 * (px + py), "X": np.array(X[xs.min():xs.max() + 2]),
            "Y": np.array(Y[ys.min():ys.max() + 2]), "keyed": a, "confidence": conf}


def measures(res: dict) -> dict:
    """How it went: its size; outline breaks (dark pixels with no dark 8-neighbour, and the dark
    pieces); thick outline (2x2 squares all dark); specks (pixels no neighbour shares a colour with); the mean colour error and the share of pixels on the wrong side of the edge, painted back
    over the raw picture."""
    s = np.array(res["sprite"].convert("RGBA")).astype(int)
    op = s[..., 3] > 0
    dark = op & (s[..., :3].sum(-1) < 150)
    nb8 = ndimage.convolve(dark.astype(int), np.ones((3, 3), int), mode="constant") - dark
    lonely = int((dark & (nb8 == 0)).sum())
    pieces = ndimage.label(dark, structure=np.ones((3, 3)))[1]
    thick = int((dark[1:, 1:] & dark[:-1, 1:] & dark[1:, :-1] & dark[:-1, :-1]).sum())
    # specks: opaque pixels whose colour none of their four neighbours has
    c = s[..., 0] * 65536 + s[..., 1] * 256 + s[..., 2]
    pc = np.pad(c, 1, constant_values=-1)
    alone = op & (pc[:-2, 1:-1] != c) & (pc[2:, 1:-1] != c) & (pc[1:-1, :-2] != c) & (pc[1:-1, 2:] != c)
    specks = int(alone.sum())
    k = res["keyed"]
    back = painted(res["sprite"], res["X"], res["Y"], k.shape[:2])
    ko, bo = k[..., 3] >= 128, back[..., 3] > 0
    both = ko & bo
    err = float(np.abs(k[both][:, :3].astype(int) - back[both][:, :3].astype(int)).mean()) if both.any() else 0
    wrong = float((ko != bo).sum() / max(ko.sum(), 1))
    return {"size": f"{s.shape[1]}x{s.shape[0]}", "pixel": round(res["pixel"], 2), "lonely dark": lonely,
            "dark pieces": pieces, "thick dark": thick, "specks": specks, "colour error": round(err, 1), "edge wrong": round(wrong, 3)}


# The raws compared: the raptor's two rounds, nb-pixel's own README example, and the beetles' picks.
CASES = [*(f"raw/raptor/rts_se_{i}.jpg" for i in range(1, 9)), "raw/raptor/se_3.jpg", "raw/raptor/se_5.jpg",
         "raw/raptor/control_readme_dragon_1.jpg", "raw/raptor/control_short_raptor_1.jpg",
         "raw/beetle2/unicorn/unicorn_2.jpg", "raw/beetle1/front54u3a_1.jpg"]


def compare() -> Path:
    """previews/mixels_compare.png: each raw's nb-pixel extract (its own pixel) beside this one's, x4,
    with their measures; the measures printed too."""
    S = 4
    rows = []
    for c in CASES:
        raw = HERE / c
        if not raw.exists():
            print("missing", c)
            continue
        nb, mx = nb_extract(raw), extract(raw)
        m_nb, m_mx = measures(nb), measures(mx)
        print(Path(c).stem, "nb-pixel", m_nb, "| mixels", m_mx)
        rows.append((Path(c).stem, nb["sprite"], m_nb, mx["sprite"], m_mx))
    font = ImageFont.truetype("arial.ttf", 16)
    cap = 120
    def fit(im: Image.Image) -> Image.Image:
        s = S if max(im.size) <= cap else max(1, (cap * S) // max(im.size))
        return im.resize((im.width * s, im.height * s), Image.NEAREST)
    cols = 2
    cw = 2 * (cap * S + 20) + 20
    rh = [max(fit(a).height, fit(b).height) + 70 for _, a, _, b, _ in rows]
    H = 60 + sum(max(rh[i:i + cols]) for i in range(0, len(rows), cols))
    out = Image.new("RGBA", (cols * cw, H), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    d.text((10, 8), "Left of each pair: nb-pixel's extract on its own grid. Right: the patch extractor (mixels.py). "
           "x4 (pictures over 120 px shown smaller).", fill="white", font=ImageFont.truetype("arial.ttf", 20))
    y = 44
    for r in range(0, len(rows), cols):
        h = max(rh[r:r + cols])
        for k, (name, a, ma, b, mb) in enumerate(rows[r:r + cols]):
            x = k * cw + 10
            d.rectangle((x - 5, y, x + cw - 25, y + h - 8), fill=(146, 124, 88, 255))
            for j, (im, m) in enumerate(((a, ma), (b, mb))):
                xx = x + j * (cap * S + 20)
                d.text((xx, y + 4), f"{name}: {'nb-pixel' if j == 0 else 'patches'} {m['size']}, pixel {m['pixel']}",
                       fill="white", font=font)
                d.text((xx, y + 24), f"specks {m['specks']}, dark pieces {m['dark pieces']}, "
                       f"error {m['colour error']}, edge {m['edge wrong']}", fill=(255, 230, 0), font=font)
                f = fit(im)
                out.alpha_composite(f, (xx, y + h - 12 - f.height))
        y += h
    path = HERE / "previews" / "mixels_compare.png"
    out.save(path)
    print(path, out.size)
    return path


# Drawings cut smaller than drawn, to the width a unit is in the game (Claude's choices): the raptor's
# first round to 64 px across, as raptor.py's small cut them with nb-pixel, and the 2x2 beetle's pick to
# 60, as beetle2.py's did.
CUTS = [("raw/raptor/se_3.jpg", 64), ("raw/raptor/se_5.jpg", 64), ("raw/raptor/se_1.jpg", 64),
        ("raw/raptor/rts_se_1.jpg", 54), ("raw/beetle2/unicorn/unicorn_2.jpg", 60)]


def compare_cut() -> Path:
    """previews/mixels_cut.png: each of CUTS cut to its width by nb-pixel (its extract on the grid that
    gives that width, as the beetles' and raptor's smaller pictures were) and by this, x5, with their
    measures."""
    S = 5
    rows = []
    for c, w in CUTS:
        raw = HERE / c
        a = keyed(raw)
        xs = np.nonzero(a[..., 3] >= 128)[1]
        nb, mx = nb_extract(raw, (xs.max() + 1 - xs.min()) / w), extract(raw, width=w)
        m_nb, m_mx = measures(nb), measures(mx)
        print(Path(c).stem, w, "nb-pixel", m_nb, "| mixels", m_mx)
        rows.append((f"{Path(c).stem} to {w}", nb["sprite"], m_nb, mx["sprite"], m_mx))
    font = ImageFont.truetype("arial.ttf", 16)
    cw = max(max(max(a.width, b.width) for _, a, _, b, _ in rows) * S + 30, 470)
    rh = [max(a.height, b.height) * S + 70 for _, a, _, b, _ in rows]
    out = Image.new("RGBA", (2 * cw + 20, 50 + sum(rh)), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    d.text((10, 8), f"Cut smaller than drawn. Left: nb-pixel on the coarser grid. Right: the patch extractor. x{S}.",
           fill="white", font=ImageFont.truetype("arial.ttf", 20))
    y = 44
    for (name, a, ma, b, mb), h in zip(rows, rh):
        for j, (im, m) in enumerate(((a, ma), (b, mb))):
            x = 10 + j * (cw + 10)
            d.rectangle((x - 5, y, x + cw - 15, y + h - 8), fill=(146, 124, 88, 255))
            d.text((x, y + 4), f"{name}: {'nb-pixel' if j == 0 else 'patches'} {m['size']}", fill="white", font=font)
            d.text((x, y + 24), f"specks {m['specks']}, dark pieces {m['dark pieces']}, thick dark "
                   f"{m['thick dark']}, error {m['colour error']}", fill=(255, 230, 0), font=font)
            out.alpha_composite(im.resize((im.width * S, im.height * S), Image.NEAREST), (x, y + h - 12 - im.height * S))
        y += h
    path = HERE / "previews" / "mixels_cut.png"
    out.save(path)
    print(path, out.size)
    return path


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd")
    e = sub.add_parser("extract")
    e.add_argument("raw")
    e.add_argument("out")
    e.add_argument("--pixel", type=float)
    e.add_argument("--width", type=int)
    sub.add_parser("compare")
    sub.add_parser("compare_cut")
    a = ap.parse_args()
    if a.cmd == "extract":
        r = extract(Path(a.raw), a.pixel, a.width)
        r["sprite"].save(a.out)
        print(a.out, r["sprite"].size, f"pixel {r['pixel']:.2f} (found {r['pixel_found']:.2f})", r["patches"], "patches")
    elif a.cmd == "compare":
        compare()
    elif a.cmd == "compare_cut":
        compare_cut()
    else:
        print(__doc__)
