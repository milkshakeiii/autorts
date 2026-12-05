#!/usr/bin/env python3
"""Processing and checks for the Nano Banana sprite test (PLAN.md step 5).

For each raw sheet:
  1. Prepare: paint out template marks the model copied (grid lines, white background,
     crosses), key out the magenta with nb-pixel, recover one pixel grid for the whole
     sheet (nb-pixel's period, or a run-gap estimate where nb-pixel locked onto a
     harmonic), sample every native pixel without cropping (nb-pixel's core-cell rule),
     then slice by the template's cell geometry.
  2. Align: snap each frame's lowest opaque row and torso centre to the cell's cross;
     the drift before snapping is reported.
  3. Palette: all of a unit's frames, with its reference sprite, are mapped together to
     one shared palette of at most 16 colours plus a blue team ramp.

nb-pixel is imported, not copied: set NB_PIXEL to its folder, or put it in
work/nb-pixel/ (git show origin/master:tools/nb-pixel/nb_pixel.py in
milkshakeiii/naibihpma-arcade).

Subcommands:
  python check.py extract RAW...            nb-pixel extract on single images (P0, P1)
  python check.py ref RAW NAME              make work/refs/NAME.png (x6 reference) from a raw 1:1 image
  python check.py all                       process every sheet, write sprites/ sheets/ previews/,
                                            work/metrics.json and work/results_table.md
  python check.py report                    print the results table from work/metrics.json
"""
from __future__ import annotations

import json
import os
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage

HERE = Path(__file__).resolve().parent
for cand in (os.environ.get("NB_PIXEL", ""), HERE / "work" / "nb-pixel",
             HERE.parents[2] / "naibihpma-arcade" / "tools" / "nb-pixel"):
    if cand and (Path(cand) / "nb_pixel.py").exists():
        sys.path.insert(0, str(cand))
        break
import nb_pixel as nb  # noqa: E402

from make_templates import FOOT_Y, SIZES, cell_boxes  # noqa: E402

RAW = HERE / "raw"
WORK = HERE / "work"
REFS = WORK / "refs"
MAGENTA = (255, 0, 255)


# ---------------------------------------------------------------- preparation

def find_raw(stem: str) -> Path | None:
    for p in RAW.rglob(f"{stem}.*"):
        if p.suffix.lower() in (".png", ".jpg", ".jpeg", ".webp"):
            return p
    return None


def clean_template_marks(raw: Image.Image, template: str) -> tuple[Image.Image, dict]:
    """Paint over template marks the model copied: light grey near cell edges (the
    borders) and red near each cross. Returns the cleaned image and pixel counts."""
    a = np.asarray(raw).copy()
    rgb = a[..., :3].astype(np.int32)
    mx, mn = rgb.max(-1), rgb.min(-1)
    # light grey, or light grey blended into the magenta by JPEG (r and b high, g lower)
    grey = ((mn > 150) & (mx - mn < 45)) | ((rgb[..., 0] > 170) & (rgb[..., 2] > 170) & (rgb[..., 1] > 60)
                                           & (np.abs(rgb[..., 0] - rgb[..., 2]) < 45))
    red = (rgb[..., 0] > 150) & (rgb[..., 1] < 90) & (rgb[..., 2] < 90)
    h, w = a.shape[:2]
    _, cols, rows, _ = SIZES[template]
    band = np.zeros((h, w), bool)
    near_cross = np.zeros((h, w), bool)
    for x0, y0, x1, y1 in cell_boxes(w, h, cols, rows):
        b = max(6, round(0.02 * (x1 - x0)))
        band[y0:y0 + b, x0:x1] = band[y1 - b:y1, x0:x1] = True
        band[y0:y1, x0:x0 + b] = band[y0:y1, x1 - b:x1] = True
        cx, cy = (x0 + x1) / 2, y0 + FOOT_Y * (y1 - y0)
        r = 0.08 * (x1 - x0)
        near_cross[int(cy - r):int(cy + r), int(cx - r):int(cx + r)] = True
    lines, cross = grey & band, red & near_cross
    # Patches of the template's white (or light pink) background kept by the model:
    # flat light regions larger than 2% of a cell (the dome's highlights are far smaller).
    light = (mn > 200) | ((rgb[..., 0] > 220) & (rgb[..., 2] > 220) & (rgb[..., 1] > 150))
    lab, n = ndimage.label(light)
    white = np.zeros_like(light)
    if n:
        sizes = ndimage.sum(np.ones_like(lab), lab, range(1, n + 1))
        white = np.isin(lab, 1 + np.nonzero(sizes > 0.02 * h * w / (cols * rows))[0])
    a[lines | cross | white, :3] = MAGENTA
    return Image.fromarray(a, "RGBA"), {"grid_line_px": int(lines.sum()), "cross_px": int(cross.sum()),
                                        "white_bg_px": int(white.sum())}


def key_sheet(raw: Image.Image) -> Image.Image:
    """nb-pixel's border flood-fill keying. Uses the detected backdrop colour, so a
    sheet drawn on the template's white instead of magenta is still keyed (and noted)."""
    _, bg = nb.detect_mode_and_bg(raw)
    return nb.remove_sprite_backdrop(raw, bg), bg


def _lines(sig, n, period):
    ls = nb.fit_elastic_grid_lines(sig, 0, n - 1, period, full_bleed=False)
    return sorted(set(min(max(v, 0), n) for v in ls) | {0, n})


def run_gaps(keyed: Image.Image, bbox=None) -> np.ndarray:
    """Distances between consecutive colour transitions along rows and columns of the
    opaque area. On a true pixel grid they are all whole multiples of the block size."""
    a = np.asarray(keyed).astype(np.int32)
    if bbox:
        a = a[bbox[1]:bbox[3], bbox[0]:bbox[2]]
    gaps = []
    for arr in (a, a.transpose(1, 0, 2)):
        d = np.abs(np.diff(arr, axis=1)).sum(-1)  # includes alpha, so outlines count
        for row in d[::2]:
            xs = np.nonzero(row > 60)[0]
            if len(xs) < 2:
                continue
            # merge runs of adjacent transition pixels (JPEG blur) into one centre
            br = np.nonzero(np.diff(xs) > 1)[0]
            centres = [seg.mean() for seg in np.split(xs, br + 1)]
            gaps.extend(np.diff(centres))
    g = np.array(gaps)
    return g[(g > 1.5) & (g < 100)]


def gap_period(gaps: np.ndarray) -> tuple[float, float]:
    """Largest block size that still explains nearly every run length (a divisor of
    the true size explains them too, a multiple doesn't). Returns (period, score)."""
    if len(gaps) < 30:
        return float("nan"), 0.0

    def score(p, tol=0.15):
        r = gaps / p
        return float(np.mean((np.abs(r - np.round(r)) < tol) & (np.round(r) >= 1)))

    ps = np.arange(2.5, 40.0, 0.05)
    sc = np.array([score(p) for p in ps])
    edge = ps[sc >= 0.95 * sc.max()].max()
    fine = np.arange(edge * 0.93, edge + 0.001, 0.01)
    fs = np.array([score(p, 0.1) for p in fine])
    return float(fine[np.argmax(fs)]), float(sc.max())


def sheet_grid(keyed: Image.Image):
    """Block period and grid lines for the whole sheet. nb-pixel's period is kept when
    the run-gap estimate agrees with it (within 4%); otherwise nb-pixel locked onto a
    harmonic and the run-gap period is used. Lines are fitted with nb-pixel either way."""
    bbox = keyed.getbbox()
    gx, gy = nb.compute_edge_profiles(keyed, bbox)
    px, py, conf = nb.detect_native_period(keyed, gx, gy, bbox)
    nb_p = 0.5 * (px + py)
    gp, gscore = gap_period(run_gaps(keyed, bbox))
    replaced = not (abs(gp - nb_p) <= 0.04 * gp)
    if replaced:
        px = py = gp
    w, h = keyed.size
    xl, yl = _lines(gx, w, px), _lines(gy, h, py)
    return px, py, conf, xl, yl, {"nb_block_px": round(nb_p, 3), "gap_block_px": round(gp, 3),
                                  "gap_score": round(gscore, 3), "nb_replaced": replaced}


def sample_native(keyed: Image.Image, xl: list[int], yl: list[int]) -> np.ndarray:
    """nb-pixel's core-cell sampling (majority colour of each cell's inner ~56%,
    opaque if at least half the core is), without the crop or quantization.
    Returns an RGBA uint8 array of shape (len(yl)-1, len(xl)-1, 4)."""
    a = np.asarray(keyed)
    out = np.zeros((len(yl) - 1, len(xl) - 1, 4), np.uint8)
    for j in range(len(yl) - 1):
        y0, y1 = yl[j], yl[j + 1]
        if y1 <= y0:
            continue
        ty = min((y1 - y0 - 1) // 2, int((y1 - y0) * 0.22))
        for i in range(len(xl) - 1):
            x0, x1 = xl[i], xl[i + 1]
            if x1 <= x0:
                continue
            tx = min((x1 - x0 - 1) // 2, int((x1 - x0) * 0.22))
            core = a[y0 + ty:max(y0 + ty + 1, y1 - ty), x0 + tx:max(x0 + tx + 1, x1 - tx)].reshape(-1, 4)
            op = core[core[:, 3] > 128]
            if len(op) * 2 < len(core) or len(op) == 0:
                continue
            q = op[:, :3] >> 2
            keys = (q[:, 0].astype(np.int32) << 12) | (q[:, 1].astype(np.int32) << 6) | q[:, 2]
            vals, inv, cnt = np.unique(keys, return_inverse=True, return_counts=True)
            sel = op[inv == np.argmax(cnt), :3]
            out[j, i, :3] = sel.mean(0).astype(np.uint8)
            out[j, i, 3] = 255
    # nb-pixel's JPEG de-jitter: merge L1 <= 9 drift into the left / upper neighbour
    h, w = out.shape[:2]
    o = out.astype(np.int32)
    for y in range(h):
        for x in range(w):
            if o[y, x, 3] < 128:
                continue
            if x > 0 and o[y, x - 1, 3] > 128 and np.abs(o[y, x, :3] - o[y, x - 1, :3]).sum() <= 9:
                o[y, x, :3] = o[y, x - 1, :3]
            if y > 0 and o[y - 1, x, 3] > 128 and np.abs(o[y, x, :3] - o[y - 1, x, :3]).sum() <= 9:
                o[y, x, :3] = o[y - 1, x, :3]
    return o.astype(np.uint8)


def remove_specks(native: np.ndarray, min_px: int = 4) -> tuple[np.ndarray, int]:
    """Drop opaque components smaller than min_px native pixels (keying leftovers)."""
    lab, n = ndimage.label(native[..., 3] > 128, structure=np.ones((3, 3)))
    if n == 0:
        return native, 0
    sizes = ndimage.sum(np.ones_like(lab), lab, range(1, n + 1))
    small = np.isin(lab, 1 + np.nonzero(sizes < min_px)[0])
    out = native.copy()
    out[small] = 0
    return out, int(small.sum())


def native_index(lines: list[int], lo: float, hi: float) -> tuple[int, int]:
    """Native rows/cols whose centres fall in [lo, hi) of raw pixels."""
    c = [(lines[k] + lines[k + 1]) / 2 for k in range(len(lines) - 1)]
    idx = [k for k, v in enumerate(c) if lo <= v < hi]
    return (idx[0], idx[-1] + 1) if idx else (0, 0)


def prepare(raw_path: Path, template: str) -> dict:
    """Key, grid, sample and slice one raw sheet. Coordinates in the returned cells
    are native pixels relative to each cell's top-left."""
    raw = Image.open(raw_path).convert("RGBA")
    cleaned, marks = clean_template_marks(raw, template)
    keyed, bg = key_sheet(cleaned)
    _, cols, rows, _ = SIZES[template]
    w, h = raw.size
    # A cell whose border is still mostly opaque kept another background (the
    # template's white): key that cell on its own backdrop colour, and count it.
    rekeyed = 0
    for (x0, y0, x1, y1) in cell_boxes(w, h, cols, rows):
        al = np.asarray(keyed)[y0:y1, x0:x1, 3]
        border = np.concatenate([al[2], al[-3], al[:, 2], al[:, -3]])
        if (border > 128).mean() > 0.5:
            crop = cleaned.crop((x0, y0, x1, y1))
            _, cbg = nb.detect_mode_and_bg(crop)
            keyed.paste(nb.remove_sprite_backdrop(crop, cbg), (x0, y0))
            rekeyed += 1
    marks["rekeyed_cells"] = rekeyed
    px, py, conf, xl, yl, grid_info = sheet_grid(keyed)
    native = sample_native(keyed, xl, yl)
    native, specks = remove_specks(native)
    cells = []
    for (x0, y0, x1, y1) in cell_boxes(w, h, cols, rows):
        i0, i1 = native_index(xl, x0, x1)
        j0, j1 = native_index(yl, y0, y1)
        sub = native[j0:j1, i0:i1]
        cross = ((x0 + x1) / 2, y0 + FOOT_Y * (y1 - y0))  # raw px
        cx = native_index(xl, 0, cross[0])[1] - i0  # native column containing the cross
        cy = native_index(yl, 0, cross[1])[1] - j0
        # Block size measured on this cell alone (check 2), same run-gap method
        crop = keyed.crop((x0, y0, x1, y1))
        cell_px = None
        if crop.getbbox():
            cp, _ = gap_period(run_gaps(crop, crop.getbbox()))
            cell_px = None if np.isnan(cp) else cp
        cells.append({"img": sub, "cross": (cx, cy), "block_px": cell_px, "raw_box": (x0, y0, x1, y1),
                      "native_box": (i0, j0, i1, j1)})
    return {"raw": raw_path, "raw_size": (w, h), "bg": bg, "block_px": 0.5 * (px + py), "period": (px, py),
            "conf": conf, "grid": grid_info, "native": native, "xl": xl, "yl": yl, "cells": cells,
            "specks": specks, "marks": marks}


# ---------------------------------------------------------------- references

def to_ref(rgba: np.ndarray, scale: int = 6, pad: int = 0) -> Image.Image:
    """Native sprite on flat magenta, upscaled nearest-neighbour."""
    im = Image.fromarray(rgba, "RGBA")
    bg = Image.new("RGBA", im.size, MAGENTA + (255,))
    bg.alpha_composite(im)
    if pad:
        big = Image.new("RGBA", (im.width + 2 * pad, im.height + 2 * pad), MAGENTA + (255,))
        big.paste(bg, (pad, pad))
        bg = big
    return bg.convert("RGB").resize((bg.width * scale, bg.height * scale), Image.NEAREST)


def crop_opaque(rgba: np.ndarray) -> np.ndarray:
    ys, xs = np.nonzero(rgba[..., 3] > 128)
    return rgba[ys.min():ys.max() + 1, xs.min():xs.max() + 1] if len(xs) else rgba


def make_ref_from_raw(raw_path: Path, name: str, scale: int = 6) -> Path:
    """x6 identity reference from a raw 1:1 image: the extracted sprite cropped to
    its pixels (as nb-pixel extract outputs it), 2 px of magenta round it, x6."""
    s = prepare(Path(raw_path), "t_1x1")
    REFS.mkdir(parents=True, exist_ok=True)
    out = REFS / f"{name}.png"
    to_ref(crop_opaque(s["cells"][0]["img"]), scale, pad=2).save(out)
    return out


# ---------------------------------------------------------------- tests and picks

# Claude's picks (see RESULTS.md): the master from P1, each facing's direction sprite from P2b.
PICKS = {
    "master": "P1_2",
    "pro_master": "PRO_P1_2",
    "dir_S": "P2b_S_1",
    "dir_SE": "P2b_SE_1",
    "dir_E": "P2b_E_2",
    "dir_NE": "P2b_NE_2",
    "dir_N": "P2b_N_2",
    "dir_SW": "P2b_SW_1",
}
FACING_ORDER = ["S", "SE", "E", "NE", "N", "SW"]
EXPECTED = {"single": 1, "facing1": 1, "facings": 6, "walk": 8, "attack": 4, "death": 6}


def _t(kind, tpl, ref, stems, model="nb21", chained=False):
    return {"kind": kind, "tpl": tpl, "ref": ref, "stems": stems, "model": model, "chained": chained}


TESTS = {
    "P0": _t("single", "t_1x1", None, ["P0_n64", "P0_n48", "P0_n32"]),
    "P1": _t("single", "t_1x1", "master", [f"P1_{i}" for i in range(1, 5)]),
    "P2": _t("facings", "t_3x2", "master", [f"P2_{i}" for i in (1, 2, 3)]),
    "P2b": _t("facing1", "t_1x1", "master", [f"P2b_{f}_{i}" for f in FACING_ORDER for i in (1, 2)]),
    "P3_SE": _t("walk", "t_8x1", "dir_SE", [f"P3_SE_{i}" for i in (1, 2, 3)]),
    "P3_E": _t("walk", "t_8x1", "dir_E", [f"P3_E_{i}" for i in (1, 2, 3)]),
    "P3g_SE": _t("walk", "t_4x2", "dir_SE", [f"P3g_SE_{i}" for i in (1, 2, 3)]),
    "P3c_SE": _t("walk", "t_1x1", "dir_SE", [f"P3c_SE_f{k}" for k in range(1, 9)], chained=True),
    "P4_SE": _t("attack", "t_4x1", "dir_SE", [f"P4_SE_{i}" for i in (1, 2, 3)]),
    "P5": _t("death", "t_3x2", "master", [f"P5_{i}" for i in (1, 2, 3)]),
    "PRO_P1": _t("single", "t_1x1", "pro_master", [f"PRO_P1_{i}" for i in range(1, 5)], "pro"),
    "PRO_P2": _t("facings", "t_3x2", "pro_master", [f"PRO_P2_{i}" for i in (1, 2, 3)], "pro"),
    "PRO_P3_SE": _t("walk", "t_8x1", "pro_master", [f"PRO_P3_SE_{i}" for i in (1, 2, 3)], "pro"),
    "PRO_P3g_SE": _t("walk", "t_4x2", "pro_master", [f"PRO_P3g_SE_{i}" for i in (1, 2, 3)], "pro"),
}
REF_TEMPLATE = "t_1x1"
CACHE_VERSION = 5


def prepared(stem: str, template: str) -> dict | None:
    """prepare() with a pickle cache in work/cache."""
    import pickle
    raw = find_raw(stem)
    if raw is None:
        return None
    cache = WORK / "cache" / f"{stem}.pkl"
    key = (CACHE_VERSION, raw.stat().st_mtime, template)
    if cache.exists():
        with cache.open("rb") as f:
            k, v = pickle.load(f)
        if k == key:
            return v
    v = prepare(raw, template)
    cache.parent.mkdir(parents=True, exist_ok=True)
    with cache.open("wb") as f:
        pickle.dump((key, v), f)
    return v


# ---------------------------------------------------------------- measures

MIN_PX = 40  # a cell with fewer opaque native pixels counts as empty


def measure(img: np.ndarray, cross) -> dict | None:
    op = img[..., 3] > 128
    if op.sum() < MIN_PX:
        return None
    ys, xs = np.nonzero(op)
    x0, x1, y0, y1 = int(xs.min()), int(xs.max()) + 1, int(ys.min()), int(ys.max()) + 1
    h = y1 - y0
    band = (ys >= y0 + 0.30 * h) & (ys < y0 + 0.60 * h)
    torso_x = float(np.median(xs[band])) if band.any() else float(np.median(xs))
    return {"n": int(op.sum()), "bbox": (x0, y0, x1, y1), "h": h, "w": x1 - x0, "lowest": y1 - 1,
            "torso_x": torso_x, "edge": int(min(x0, y0, img.shape[1] - x1, img.shape[0] - y1)),
            "dx": torso_x - cross[0], "dy": (y1 - 1) - cross[1]}


def hsv(rgb: np.ndarray):
    r, g, b = [rgb[..., i].astype(np.float32) / 255 for i in range(3)]
    mx, mn = np.maximum(np.maximum(r, g), b), np.minimum(np.minimum(r, g), b)
    d = mx - mn + 1e-9
    h = np.where(mx == r, ((g - b) / d) % 6, np.where(mx == g, (b - r) / d + 2, (r - g) / d + 4)) * 60
    s = np.where(mx > 0, (mx - mn) / (mx + 1e-9), 0)
    return h, s, mx


def team_mask(rgb: np.ndarray) -> np.ndarray:
    """Saturated blue: the team-colour parts."""
    h, s, v = hsv(rgb)
    return (h >= 200) & (h <= 265) & (s >= 0.5) & (v >= 0.25)


def head_ratio(img: np.ndarray) -> float | None:
    """Glass-dome height / dome-top-to-feet height. The dome is the light, low-saturation
    blue-grey (or white highlight) region at the top of the sprite."""
    op = img[..., 3] > 128
    if op.sum() < MIN_PX:
        return None
    ys, _ = np.nonzero(op)
    top, low = ys.min(), ys.max()
    h, s, v = hsv(img[..., :3])
    glass = op & ((((h >= 150) & (h <= 300) & (s < 0.45) & (v > 0.40)) | ((s < 0.15) & (v > 0.70))))
    glass[int(top + 0.45 * (low - top + 1)):] = False
    lab, n = ndimage.label(glass, structure=np.ones((3, 3)))
    if n == 0:
        return None
    gy, _ = np.nonzero(lab > 0)
    sizes = ndimage.sum(np.ones_like(lab), lab, range(1, n + 1))
    big = 1 + int(np.argmax(sizes))
    by, _ = np.nonzero(lab == big)
    dome_top, dome_bot = by.min(), by.max()
    return float((dome_bot - dome_top + 1) / (low - dome_top + 1))


# ---------------------------------------------------------------- palette

def fit_palette(frames: list[np.ndarray], n_main: int = 16, n_team: int = 4) -> np.ndarray:
    """One shared palette for a unit: k-means on all its frames' opaque pixels,
    16 entries for everything but the team blue, plus a 4-step team ramp."""
    from sklearn.cluster import KMeans
    rng = np.random.default_rng(0)
    main, team = [], []
    for f in frames:
        px = f[f[..., 3] > 128][:, :3]
        if len(px) > 4000:
            px = px[rng.choice(len(px), 4000, replace=False)]
        t = team_mask(px)
        main.append(px[~t])
        team.append(px[t])
    main, team = np.concatenate(main).astype(np.float32), np.concatenate(team).astype(np.float32)
    pm = KMeans(n_main, n_init=4, random_state=0).fit(main).cluster_centers_
    pt = KMeans(min(n_team, len(np.unique(team, axis=0))), n_init=4, random_state=0).fit(team).cluster_centers_
    pt = pt[np.argsort(pt.sum(1))]  # dark to light
    pm = pm[np.argsort(pm.sum(1))]
    return np.clip(np.round(np.concatenate([pm, pt])), 0, 255).astype(np.uint8), n_main


def map_palette(img: np.ndarray, pal: np.ndarray, n_main: int) -> tuple[np.ndarray, float]:
    """Index image (0 = transparent, k = pal[k-1]) and the mean RGB mapping error."""
    op = img[..., 3] > 128
    idx = np.zeros(img.shape[:2], np.uint8)
    if not op.any():
        return idx, 0.0
    px = img[op][:, :3].astype(np.float32)
    t = team_mask(px)
    d = ((px[:, None, :] - pal[None].astype(np.float32)) ** 2).sum(-1)
    d[t, :n_main] = np.inf
    d[~t, n_main:] = np.inf
    k = d.argmin(1)
    idx[op] = k + 1
    return idx, float(np.sqrt(d[np.arange(len(k)), k]).mean())


def hist(idx: np.ndarray, n: int) -> np.ndarray:
    c = np.bincount(idx[idx > 0], minlength=n + 1)[1:].astype(float)
    return c / max(1, c.sum())


# ---------------------------------------------------------------- alignment

def align(items: list[tuple[np.ndarray, dict]]):
    """Snap every frame's lowest opaque row and torso centre to one shared foot point
    on one canvas big enough for all of them. Returns (canvas list, (cx, foot_y))."""
    live = [(im, m) for im, m in items if m]
    left = max(round(m["torso_x"]) - m["bbox"][0] for _, m in live)
    right = max(m["bbox"][2] - round(m["torso_x"]) for _, m in live)
    up = max(m["lowest"] - m["bbox"][1] for _, m in live)
    W, H = left + right + 2, up + 3
    C, F = left + 1, up + 1
    out = []
    for im, m in items:
        cv = np.zeros((H, W, 4), np.uint8)
        if m:
            x0, y0, x1, y1 = m["bbox"]
            ox, oy = C - (round(m["torso_x"]) - x0), F - (m["lowest"] - y0)
            cv[oy:oy + (y1 - y0), ox:ox + (x1 - x0)] = im[y0:y1, x0:x1]
        out.append(cv)
    return out, (C, F)


def iou(a: np.ndarray, b: np.ndarray) -> float:
    a, b = a[..., 3] > 128, b[..., 3] > 128
    u = (a | b).sum()
    return float((a & b).sum() / u) if u else 1.0


def frame_diff(ia: np.ndarray, ib: np.ndarray) -> float:
    """Share of the union of opaque pixels whose palette index (or presence) differs."""
    u = (ia > 0) | (ib > 0)
    return float(((ia != ib) & u).sum() / max(1, u.sum()))


# ---------------------------------------------------------------- output images

GROUND = (92, 100, 84)
PLAYER = {"red": (210, 35, 35), "blue": (40, 80, 225), "teal": (30, 170, 160), "purple": (150, 60, 200),
          "orange": (245, 140, 20), "brown": (120, 75, 35), "white": (235, 235, 235), "yellow": (230, 215, 40)}


def rgba_from_idx(idx: np.ndarray, pal: np.ndarray, n_main: int, player=None) -> np.ndarray:
    pal = pal.astype(np.float32).copy()
    if player is not None:
        team = pal[n_main:]
        lum = team.mean(1) / max(1.0, team.mean(1).max())
        pal[n_main:] = np.clip(np.array(player, np.float32)[None] * (0.35 + 0.75 * lum[:, None]), 0, 255)
    out = np.zeros(idx.shape + (4,), np.uint8)
    op = idx > 0
    out[op, :3] = pal[idx[op] - 1].astype(np.uint8)
    out[op, 3] = 255
    return out


def on_ground(rgba: np.ndarray, scale: int, bg=GROUND) -> Image.Image:
    im = Image.new("RGBA", (rgba.shape[1], rgba.shape[0]), bg + (255,))
    im.alpha_composite(Image.fromarray(rgba, "RGBA"))
    return im.convert("RGB").resize((im.width * scale, im.height * scale), Image.NEAREST)


def save_indexed(idx_frames: list[np.ndarray], pal: np.ndarray, path: Path) -> None:
    strip = np.concatenate(idx_frames, axis=1)
    im = Image.fromarray(strip, "P")
    flat = [0, 0, 0] + pal.reshape(-1).tolist()
    im.putpalette(flat + [0] * (768 - len(flat)))
    path.parent.mkdir(parents=True, exist_ok=True)
    im.save(path, transparency=0, optimize=True)


def font(size=16):
    from PIL import ImageFont
    try:
        return ImageFont.load_default(size=size)
    except TypeError:
        return ImageFont.load_default()


def contact_sheet(rows: list[tuple[str, list[Image.Image]]], path: Path, title: str) -> None:
    """rows: (label, [tile images]); tiles laid left to right, label column on the left."""
    f, pad, lw = font(16), 6, 170
    widths = [sum(t.width + pad for t in tiles) for _, tiles in rows]
    heights = [max(t.height for t in tiles) for _, tiles in rows]
    W, H = lw + max(widths) + pad, 30 + sum(h + pad for h in heights) + pad
    sheet = Image.new("RGB", (W, H), (30, 30, 30))
    d = ImageDraw.Draw(sheet)
    d.text((pad, 6), title, fill=(230, 230, 230), font=f)
    y = 30
    for (label, tiles), h in zip(rows, heights):
        d.multiline_text((pad, y + 4), label, fill=(220, 220, 220), font=font(14))
        x = lw
        for t in tiles:
            sheet.paste(t, (x, y))
            x += t.width + pad
        y += h + pad
    path.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(path)


def save_gif(frames: list[Image.Image], path: Path, ms: int = 100) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=ms, loop=0, disposal=1)


# ---------------------------------------------------------------- the run

def spanning_components(s: dict, min_px: int = 10) -> int:
    """Figures that span two cells: components of the whole native sheet touching 2+ cells."""
    native = s["native"]
    lab, n = ndimage.label(native[..., 3] > 128, structure=np.ones((3, 3)))
    owner = np.full(lab.shape, -1)
    for k, c in enumerate(s["cells"]):
        i0, j0, i1, j1 = c["native_box"]
        owner[j0:j1, i0:i1] = k
    count = 0
    for comp in range(1, n + 1):
        m = lab == comp
        if m.sum() < min_px:
            continue
        cells, cnt = np.unique(owner[m], return_counts=True)
        if (cnt >= 0.05 * m.sum()).sum() > 1:
            count += 1
    return count


def load_ref(name: str) -> dict:
    s = prepared(PICKS[name], REF_TEMPLATE)
    c = s["cells"][0]
    return {"stem": PICKS[name], "img": c["img"], "cross": c["cross"], "m": measure(c["img"], c["cross"])}


def sequences(test: str, spec: dict) -> list[dict]:
    """A sequence is one try: the frames of one sheet, or the 8 chained frames."""
    seqs = []
    if spec["chained"]:
        preps = [prepared(st, spec["tpl"]) for st in spec["stems"]]
        if all(preps):
            seqs.append({"name": test, "preps": preps,
                         "cells": [p["cells"][0] for p in preps], "sheet_block": float(np.median([p["block_px"] for p in preps]))})
        return seqs
    for st in spec["stems"]:
        p = prepared(st, spec["tpl"])
        if p:
            seqs.append({"name": st, "preps": [p], "cells": p["cells"], "sheet_block": p["block_px"]})
    return seqs


def run_all() -> dict:
    refs = {k: load_ref(k) for k in PICKS if find_raw(PICKS[k])}
    data = {t: (spec, sequences(t, spec)) for t, spec in TESTS.items()}
    data = {t: v for t, v in data.items() if v[1]}

    # one shared palette per model's unit (P0 and P1's rejected tries left out)
    palettes = {}
    for model in ("nb21", "pro"):
        frames = [r["img"] for k, r in refs.items() if (k == "pro_master") == (model == "pro")]
        for t, (spec, seqs) in data.items():
            if spec["model"] == model and t not in ("P0", "P1", "PRO_P1"):
                frames += [c["img"] for sq in seqs for c in sq["cells"]]
        if frames:
            palettes[model] = fit_palette(frames)

    metrics = {}
    for t, (spec, seqs) in data.items():
        kind, model = spec["kind"], spec["model"]
        pal, n_main = palettes.get(model, (None, 16))
        ref = refs.get(spec["ref"]) if spec["ref"] else None
        master = refs["pro_master" if model == "pro" else "master"] if "master" in refs else None
        items = [(ref["img"], ref["m"])] if ref else []
        for sq in seqs:
            sq["m"] = [measure(c["img"], c["cross"]) for c in sq["cells"]]
            items += list(zip([c["img"] for c in sq["cells"]], sq["m"]))
        canv, (C, F) = align(items)
        k0 = 0
        ref_canvas = None
        if ref:
            ref_canvas, k0 = canv[0], 1
        for sq in seqs:
            n = len(sq["cells"])
            sq["aligned"], k0 = canv[k0:k0 + n], k0 + n
        ref_idx = map_palette(ref_canvas, pal, n_main)[0] if (ref and pal is not None) else None
        ref_hist = hist(ref_idx, len(pal)) if ref_idx is not None else None
        ref_team = float((ref_idx > n_main).sum() / max(1, (ref_idx > 0).sum())) if ref_idx is not None else None
        ref_h = ref["m"]["h"] if ref else None
        master_ratio = head_ratio(master["img"]) if master else None

        tm = {"kind": kind, "model": model, "ref": ref["stem"] if ref else None, "frame_size": [canv[0].shape[1], canv[0].shape[0]],
              "foot": [C, F], "ref_h": ref_h, "ref_team_share": ref_team, "master_head_ratio": master_ratio, "seqs": {}}
        for sq in seqs:
            ms = sq["m"]
            live = [i for i, m in enumerate(ms) if m]
            idx = [map_palette(a, pal, n_main) for a in sq["aligned"]] if pal is not None else []
            r = {"raw": [str(p["raw"].relative_to(HERE)) for p in sq["preps"]],
                 "raw_size": list(sq["preps"][0]["raw_size"]),
                 "block_px": round(sq["sheet_block"], 2),
                 "grid": sq["preps"][0]["grid"] if not spec["chained"] else [p["grid"] for p in sq["preps"]],
                 "marks": [p["marks"] for p in sq["preps"]],
                 "nonempty": len(live), "expected": EXPECTED[kind],
                 "heights": [m["h"] if m else None for m in ms],
                 "widths": [m["w"] if m else None for m in ms]}
            # 1 layout
            r["min_edge"] = min((ms[i]["edge"] for i in live), default=None)
            r["spanning"] = 0 if spec["chained"] else spanning_components(sq["preps"][0])
            if kind in ("walk", "attack", "death", "facings") and len(live) > 1:
                cons = [iou(sq["aligned"][i], sq["aligned"][(i + 1) % n]) for i in range(n - 1)]
                r["max_consecutive_iou"] = round(max(cons), 3)
            # 2 grid
            if spec["chained"]:
                cbs = [p["block_px"] for p in sq["preps"]]
            else:
                cbs = [c["block_px"] for c in sq["cells"]]
            r["cell_block_dev"] = [None if (b is None or not m) else round(b / sq["sheet_block"] - 1, 3)
                                   for b, m in zip(cbs, ms)]
            # 3 scale, 4 anchor
            if ref_h:
                r["height_diff"] = [m["h"] - ref_h if m else None for m in ms]
            r["raw_drift_x"] = [round(m["dx"], 1) if m else None for m in ms]
            r["raw_drift_y"] = [m["dy"] if m else None for m in ms]
            post = [measure(a, (C, F)) for a in sq["aligned"]]
            r["post_drift_max"] = max((max(abs(p["dx"]), abs(p["dy"])) for p in post if p), default=None)
            # 5 palette, 6 team
            if idx:
                r["map_error"] = round(float(np.mean([e for (_, e), m in zip(idx, ms) if m])), 1)
                r["n_colours_raw"] = [int(len(np.unique(c["img"][c["img"][..., 3] > 128][:, :3] >> 3, axis=0)))
                                      if m else None for c, m in zip(sq["cells"], ms)]
                if ref_hist is not None:
                    r["overlap"] = [round(float(np.minimum(hist(ix, len(pal)), ref_hist).sum()), 3) if m else None
                                    for (ix, _), m in zip(idx, ms)]
                r["team_share"] = [round(float((ix > n_main).sum() / max(1, (ix > 0).sum())), 3) if m else None
                                   for (ix, _), m in zip(idx, ms)]
            # 7 identity, 11 loop
            if kind == "walk" and len(live) == n and ref_h:
                hip = int(F - 0.5 * ref_h)
                ups = []
                for i in range(n - 1):
                    a, b = sq["aligned"][i].copy(), sq["aligned"][i + 1].copy()
                    a[hip:], b[hip:] = 0, 0
                    ups.append(iou(a, b))
                r["upper_iou_min"] = round(min(ups), 3)
                # Loop: silhouette difference (1 - IoU). Palette-index difference is
                # reported too, but per-pixel shading noise swamps it.
                al = sq["aligned"]
                ds = [1 - iou(al[i], al[i + 1]) for i in range(n - 1)]
                r["loop_last_first"] = round(1 - iou(al[-1], al[0]), 3)
                r["loop_mean_consecutive"] = round(float(np.mean(ds)), 3)
                di = [frame_diff(idx[i][0], idx[i + 1][0]) for i in range(n - 1)]
                r["loop_index_last_first"] = round(frame_diff(idx[-1][0], idx[0][0]), 3)
                r["loop_index_mean_consecutive"] = round(float(np.mean(di)), 3)
            # 9 perspective
            if kind in ("facings", "facing1"):
                r["head_ratio"] = [round(head_ratio(c["img"]), 3) if m and head_ratio(c["img"]) else None
                                   for c, m in zip(sq["cells"], ms)]
            r["checks"] = judge(kind, r, tm)
            tm["seqs"][sq["name"]] = r
            sq["idx"] = idx
        metrics[t] = tm
        write_outputs(t, spec, seqs, ref_canvas, pal, n_main, tm)
    write_team_sheet(refs, palettes)
    (WORK / "metrics.json").write_text(json.dumps(metrics, indent=1, default=str))
    return metrics


def _all(vals, pred):
    vals = [v for v in vals if v is not None]
    return bool(vals) and all(pred(v) for v in vals)


def judge(kind: str, r: dict, tm: dict) -> dict:
    """Automatic pass/fail per check; None where the check doesn't apply. Eye checks
    (parts of 6, 7, 8, 10) are in RESULTS.md as Claude's read."""
    c = {}
    if kind == "single":
        return c
    c["1"] = (r["nonempty"] == r["expected"] and (r["min_edge"] or 0) >= 2 and r["spanning"] == 0
              and r.get("max_consecutive_iou", 0) < 0.98)
    c["2"] = _all(r["cell_block_dev"], lambda v: abs(v) <= 0.05)
    c["3"] = None if kind == "death" else _all(r.get("height_diff", []), lambda v: abs(v) <= 2)
    c["4"] = r["post_drift_max"] is not None and r["post_drift_max"] <= 1
    thr = 0.75 if kind in ("facings", "facing1") else 0.80
    c["5"] = _all(r.get("overlap", []), lambda v: v >= thr)
    rt = tm["ref_team_share"]
    c["6"] = None if (kind == "death" or not rt) else _all(r.get("team_share", []), lambda v: abs(v / rt - 1) <= 0.2)
    if kind == "walk":
        c["7"] = r.get("upper_iou_min") is not None and r["upper_iou_min"] >= 0.8
        c["11"] = (r.get("loop_last_first") is not None
                   and r["loop_last_first"] <= 1.5 * r["loop_mean_consecutive"])
    if kind in ("facings", "facing1") and tm["master_head_ratio"]:
        c["9"] = _all(r.get("head_ratio", []), lambda v: abs(v / tm["master_head_ratio"] - 1) <= 0.10)
    return c


def write_outputs(t, spec, seqs, ref_canvas, pal, n_main, tm) -> None:
    if pal is None:
        return
    kind, S = spec["kind"], 4
    rows = []
    ref_tile = on_ground(rgba_from_idx(map_palette(ref_canvas, pal, n_main)[0], pal, n_main), S) if ref_canvas is not None else None
    players = list(PLAYER.values())
    for sq in seqs:
        idx = [ix for ix, _ in sq["idx"]]
        save_indexed(idx, pal, HERE / "sprites" / f"{sq['name']}.png")
        frames = [on_ground(rgba_from_idx(ix, pal, n_main), S) for ix in idx]
        team = [on_ground(rgba_from_idx(ix, pal, n_main, players[i % 8]), S) for i, ix in enumerate(idx)]
        label = sq["name"] + ("\n(first tile: ref\n" + tm["ref"] + ")" if ref_tile else "")
        rows.append((label, ([ref_tile] if ref_tile else []) + frames))
        rows.append(("  team colours", ([ref_tile] if ref_tile else []) + team))
        if kind in ("walk", "attack", "death"):
            ms = 100 if kind != "death" else 140
            save_gif(frames, HERE / "previews" / f"{sq['name']}.gif", ms)
        if kind == "facings":
            facing_strip(frames, idx, pal, n_main, HERE / "previews" / f"facings_{sq['name']}.png", sq["name"])
    if kind == "facing1":  # the picked direction sprites side by side
        by = {sq["name"]: sq for sq in seqs}
        picks = [by.get(PICKS[f"dir_{f}"]) for f in FACING_ORDER]
        if all(picks):
            idx = [p["idx"][0][0] for p in picks]
            frames = [on_ground(rgba_from_idx(ix, pal, n_main), S) for ix in idx]
            facing_strip(frames, idx, pal, n_main, HERE / "previews" / "facings_P2b_picks.png",
                         "P2b picks:\n" + "\n".join(PICKS[f"dir_{f}"] for f in FACING_ORDER))
    contact_sheet(rows, HERE / "sheets" / f"{t}.png",
                  f"{t}: {kind}, x{S}, frames aligned on one canvas ({tm['frame_size'][0]}x{tm['frame_size'][1]} px)")


def facing_strip(frames, idx, pal, n_main, path, name) -> None:
    """The six facings side by side, plus lower-right mirrored next to lower-left (check 8)."""
    mirrored = on_ground(rgba_from_idx(idx[1][:, ::-1], pal, n_main), 4)
    labels = [f"{f}" for f in FACING_ORDER] + ["SE mirrored"]
    tiles = frames + [mirrored]
    contact_sheet([(name, tiles)], path, "  ".join(labels))


def write_team_sheet(refs, palettes) -> None:
    rows = []
    for k in ("master", "pro_master"):
        if k not in refs:
            continue
        pal, n_main = palettes["pro" if k == "pro_master" else "nb21"]
        img = crop_opaque(refs[k]["img"])
        ix = map_palette(img, pal, n_main)[0]
        rows.append((f"{k}\n{refs[k]['stem']}", [on_ground(rgba_from_idx(ix, pal, n_main, c), 4) for c in PLAYER.values()]))
        # the palette itself
        sw = np.repeat(np.repeat(pal[None], 1, 0), 1, 1)
        rows.append(("  palette", [Image.fromarray(np.repeat(np.repeat(sw, 24, 0), 24, 1), "RGB")]))
    contact_sheet(rows, HERE / "sheets" / "team_colours.png", "Team colour recolours: " + ", ".join(PLAYER))


# ---------------------------------------------------------------- report

def _rng(vals, fmt="{:+d}"):
    v = [x for x in vals if x is not None]
    if not v:
        return "–"
    lo, hi = min(v), max(v)
    return fmt.format(lo) if lo == hi else f"{fmt.format(lo)}…{fmt.format(hi)}"


def _mark(ok):
    return "–" if ok is None else ("✅" if ok else "❌")


def report(metrics: dict) -> str:
    """Markdown table: one row per try, one column per automatic check."""
    out = ["| Test | Try | Cells | 1 Layout | 2 Grid | 3 Scale | 4 Anchor (raw drift x / y) | 5 Palette | 6 Team | "
           "7 Identity | 9 Persp. | 11 Loop |",
           "|---|---|---|---|---|---|---|---|---|---|---|---|"]
    for t, tm in metrics.items():
        if tm["kind"] == "single":
            continue
        for name, r in tm["seqs"].items():
            c = r["checks"]
            lay = f"edge {r['min_edge']}, span {r['spanning']}"
            if "max_consecutive_iou" in r:
                lay += f", IoU≤{r['max_consecutive_iou']:.2f}"
            mk = r["marks"]
            if any(m.get("rekeyed_cells", 0) or m.get("white_bg_px", 0) for m in mk):
                lay += ", white bg"
            if any(m["grid_line_px"] > 2000 for m in mk):
                lay += ", grid lines drawn"
            if any(m["cross_px"] > 50 for m in mk):
                lay += ", cross drawn"
            dev = [abs(v) for v in r["cell_block_dev"] if v is not None]
            grid = f"{r['block_px']} px, ±{max(dev) * 100:.0f}%" if dev else f"{r['block_px']} px"
            scale = f"{_rng(r.get('height_diff', []))} vs {tm['ref_h']}" if "height_diff" in r else "–"
            anchor = f"{_rng(r['raw_drift_x'], '{:+.0f}')} / {_rng(r['raw_drift_y'])}"
            ov = [v for v in r.get("overlap", []) if v is not None]
            pal = f"min {min(ov):.2f}" if ov else "–"
            ts = [v for v in r.get("team_share", []) if v is not None]
            rt = tm["ref_team_share"]
            team = f"{min(ts) / rt - 1:+.0%}…{max(ts) / rt - 1:+.0%}" if ts and rt else "–"
            ident = f"{r['upper_iou_min']:.2f}" if "upper_iou_min" in r else "–"
            hr = [v for v in r.get("head_ratio", []) if v is not None]
            mr = tm["master_head_ratio"]
            persp = f"{min(hr) / mr - 1:+.0%}…{max(hr) / mr - 1:+.0%}" if hr and mr and "9" in c else "–"
            loop = (f"{r['loop_last_first']:.2f} vs {r['loop_mean_consecutive']:.2f}"
                    if "loop_last_first" in r else "–")
            cells = f"{r['nonempty']}/{r['expected']}"
            out.append(f"| {t} | {name} | {cells} | {_mark(c.get('1'))} {lay} | {_mark(c.get('2'))} {grid} | "
                       f"{_mark(c.get('3'))} {scale} | {_mark(c.get('4'))} {anchor} | {_mark(c.get('5'))} {pal} | "
                       f"{_mark(c.get('6'))} {team} | {_mark(c.get('7'))} {ident} | {_mark(c.get('9'))} {persp} | "
                       f"{_mark(c.get('11'))} {loop} |")
    return "\n".join(out)


# ---------------------------------------------------------------- CLI

def cmd_extract(paths: list[str]) -> None:
    out_dir = WORK / "extract"
    out_dir.mkdir(parents=True, exist_ok=True)
    for p in paths:
        info = nb.extract_file(Path(p), out_dir / (Path(p).stem + ".png"))
        print(json.dumps({k: info[k] for k in ("input", "raw_size", "detected_block_px", "dft_confidence",
                                                "native_size", "unique_colors")}))


if __name__ == "__main__":
    cmd, *args = sys.argv[1:]
    if cmd == "extract":
        cmd_extract(args)
    elif cmd == "ref":
        print(make_ref_from_raw(Path(args[0]), args[1]))
    elif cmd == "all":
        m = run_all()
        (WORK / "results_table.md").write_text(report(m), encoding="utf-8")
        for t, tm in m.items():
            for name, r in tm["seqs"].items():
                print(t, name, json.dumps(r["checks"]))
    elif cmd == "report":
        print(report(json.loads((WORK / "metrics.json").read_text())))
    else:
        raise SystemExit(__doc__)
