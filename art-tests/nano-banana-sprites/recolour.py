#!/usr/bin/env python3
"""Custom recolouring test (added at Henry's request): how well do the generated sprites
take player-chosen colours?

It works the way the game would. Each unit's sprites in sprites/ are indexed on one shared
palette (24 colours plus a 4-step blue team ramp, check.py), so recolouring is a palette
swap: the frames themselves are untouched.

  1. Team band: the 4 team entries are replaced by a ramp built from a freely chosen
     colour (7 picks, including pink, lime, black and white).
  2. A second material: one main material's palette entries (the Megabeast's bone plates,
     the Dinosaur's hide, the Airship's canvas) are replaced the same way, with a team
     colour on top. Entries are picked by hue, saturation and value rules per unit.

A ramp keeps each entry's shading: its luminance relative to the group's mean scales the
chosen colour, darker below the mean and towards white above it.

    python recolour.py      # previews/<unit>_recolour.gif, work/recolour.json
"""
from __future__ import annotations

import colorsys
import importlib.util
import json
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("soldier_check", HERE / "soldier" / "check.py")
import sys  # noqa: E402
sys.path.insert(0, str(HERE / "soldier"))
soldier = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(soldier)

N_MAIN, N_TEAM = 24, 4
TEAM_PICKS = {"as made": None, "red": "#d02020", "hot pink": "#ff4fb0", "lime": "#80e020", "gold": "#e8b020",
              "black": "#262626", "white": "#eeeeee", "teal": "#20b0b0"}
# (material name, rule on (h deg, s, v) of a main palette entry, three (label, material colour, team colour))
MATERIAL = {
    "megabeast": ("bone plates", lambda h, s, v: s < 0.3 and v >= 0.3,
                  [("obsidian", "#3a3440", "#d02020"), ("sandstone", "#c89a60", "#20b0b0"),
                   ("jade", "#4a9a70", "#eeeeee")]),
    "dinosaur": ("hide", lambda h, s, v: 50 <= h <= 75 and s >= 0.5,
                 [("crimson", "#8a2a20", "#e8b020"), ("slate", "#6a7078", "#d02020"),
                  ("purple", "#6a3a90", "#80e020")]),
    "airship": ("canvas", lambda h, s, v: 20 <= h <= 45 and s < 0.42 and v >= 0.45,
                [("grey", "#9a9aa0", "#d02020"), ("dark red", "#8a3030", "#eeeeee"),
                 ("black", "#303030", "#e8b020")]),
}
WALK = {"megabeast": "walk_pmm", "dinosaur": "walk_pmm", "airship": "walk_pmm"}


def hexrgb(h: str) -> np.ndarray:
    return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], float)


def ramp(entries: np.ndarray, target: str) -> np.ndarray:
    lum = entries @ np.array([0.299, 0.587, 0.114])
    t = lum / max(lum.mean(), 1e-6)
    c = hexrgb(target)
    out = np.where(t[:, None] <= 1, c * t[:, None],
                   c + (255 - c) * ((t[:, None] - 1) / max(t.max() - 1, 1e-6)) * 0.7)
    return np.clip(np.round(out), 0, 255).astype(np.uint8)


def load(unit: str, name: str):
    im = Image.open(HERE / "sprites" / f"{unit}_l2_{name}_SE.png")
    idx = np.asarray(im)
    pal = np.array(im.getpalette()[:3 * (1 + N_MAIN + N_TEAM)], np.uint8).reshape(-1, 3)
    return idx, pal


def frames_of(idx: np.ndarray, n: int) -> list[np.ndarray]:
    w = idx.shape[1] // n
    return [idx[:, k * w:(k + 1) * w] for k in range(n)]


def rgba(idx: np.ndarray, pal: np.ndarray) -> np.ndarray:
    out = np.zeros(idx.shape + (4,), np.uint8)
    out[..., :3] = pal[idx]
    out[..., 3] = np.where(idx > 0, 255, 0)
    return out


def schemes(unit: str, pal: np.ndarray) -> tuple[list[tuple[str, np.ndarray]], dict]:
    team = list(range(1 + N_MAIN, 1 + N_MAIN + N_TEAM))
    mname, rule, picks = MATERIAL[unit]
    hsv = [colorsys.rgb_to_hsv(*(pal[i] / 255)) for i in range(1, 1 + N_MAIN)]
    mat = [i + 1 for i, (h, s, v) in enumerate(hsv) if rule(h * 360, s, v)]
    out = []
    for name, col in TEAM_PICKS.items():
        p = pal.copy()
        if col:
            p[team] = ramp(pal[team].astype(float), col)
        out.append((f"team: {name}", p))
    for label, mcol, tcol in picks:
        p = pal.copy()
        p[mat] = ramp(pal[mat].astype(float), mcol)
        p[team] = ramp(pal[team].astype(float), tcol)
        out.append((f"{mname}: {label}", p))
    info = {"team_entries": [pal[i].tolist() for i in team], "material": mname,
            "material_entries": [pal[i].tolist() for i in mat]}
    return out, info


def gif(unit: str, scale: int = 3) -> tuple[Path, dict]:
    idx, pal = load(unit, WALK[unit])
    n = 8
    fr = frames_of(idx, n)
    sch, info = schemes(unit, pal)
    # crop every frame to the walk's union bounding box, plus a margin
    ys, xs = np.nonzero(np.any([f > 0 for f in fr], axis=0))
    y0, y1, x0, x1 = max(0, ys.min() - 3), ys.max() + 4, max(0, xs.min() - 3), xs.max() + 4
    fr = [f[y0:y1, x0:x1] for f in fr]
    H, W = fr[0].shape[0] * scale, fr[0].shape[1] * scale
    TOP, PAD, cols = 22, 6, 4
    rows = (len(sch) + cols - 1) // cols
    big = soldier.font(15)
    out = []
    for t in range(n):  # the GIF loops by itself
        im = Image.new("RGB", (cols * (W + PAD) + PAD, 28 + rows * (H + TOP + PAD) + PAD), (30, 30, 30))
        d = ImageDraw.Draw(im)
        d.text((PAD, 5), f"{unit}: custom recolouring by palette swap, walk facing lower right, x{scale}",
               fill=(240, 240, 240), font=big)
        for i, (lab, p) in enumerate(sch):
            xx, yy = PAD + (i % cols) * (W + PAD), 28 + PAD + (i // cols) * (H + TOP + PAD)
            d.text((xx + 2, yy + 2), lab, fill=(200, 200, 160), font=big)
            d.rectangle([xx, yy + TOP, xx + W - 1, yy + TOP + H - 1], fill=soldier.GROUND)
            a = Image.fromarray(rgba(fr[t % n], p), "RGBA")
            a = a.resize((a.width * scale, a.height * scale), Image.NEAREST)
            im.paste(a, (xx, yy + TOP), a)
        out.append(im)
    sample = out[:n]
    mosaic = Image.new("RGB", (out[0].width, out[0].height * len(sample)))
    for k, f in enumerate(sample):
        mosaic.paste(f, (0, k * out[0].height))
    ref = mosaic.quantize(256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
    q = [f.quantize(palette=ref, dither=Image.Dither.NONE) for f in out]
    p = HERE / "previews" / f"{unit}_recolour.gif"
    q[0].save(p, save_all=True, append_images=q[1:], duration=100, loop=0)
    # how much of the walk the swaps touch, per frame
    team_ids = np.arange(1 + N_MAIN, 1 + N_MAIN + N_TEAM)
    mat_ids = [i + 1 for i, e in enumerate(pal[1:1 + N_MAIN]) if e.tolist() in info["material_entries"]]
    info["team_share_per_frame"] = [round(float(np.isin(f, team_ids).sum() / max((f > 0).sum(), 1)), 3) for f in fr]
    info["material_share_per_frame"] = [round(float(np.isin(f, mat_ids).sum() / max((f > 0).sum(), 1)), 3)
                                        for f in fr]
    return p, info


if __name__ == "__main__":
    allinfo = {}
    for u in ["megabeast", "dinosaur", "airship"]:
        p, info = gif(u)
        allinfo[u] = info
        print(p, info["material"], len(info["material_entries"]), "entries;",
              "team share", info["team_share_per_frame"], "material share", info["material_share_per_frame"])
    (HERE / "work" / "recolour.json").write_text(json.dumps(allinfo, indent=1))
