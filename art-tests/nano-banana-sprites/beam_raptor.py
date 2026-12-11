#!/usr/bin/env python3
"""The raptor's eye beam: the projectile its ranged attack fires.

Henry, of the dinosaur set's ranged attacks: "2x2 laser eyes, a bright beam" (and of the flier, by
contrast, "laser eyes but they're pulses isntead of a beam"); of its colour, "maybe taking the team
color is the best because those are brighter colors"; and the beam "should not appear in the
animation", so it is a projectile of its own (design/art.md, "A dinosaur skin set").

Before anything is drawn for the game, Claude's mock-ups of how it could look and move, drawn here
by script from the raptor's sheet, for Henry to pick from:

    python beam_raptor.py mock   # previews/raptor_beam_options.gif: the raptor facing south-east
                                 # firing at a 1x1 beetle, the beam held or shot out, thin or bold

The beam starts at the eye where the head holds still (EYE, *Claude's read*) and runs to the
target's middle. Its colour is the headband's blue, as the team colour; its core is white, which
recolouring keeps.
"""
from __future__ import annotations

import sys
import tomllib
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

import check as ck

HERE = Path(__file__).resolve().parent
ART = HERE.parent.parent / "art"
TICKS_PER_SECOND = 24

# The beam's layers from its middle out, by look (Claude's choices): white at the core, then the
# team colour, as drawn the headband's blue; bold adds a paler blue between them.
WHITE, PALE, TEAM = (255, 255, 255), (150, 200, 255), (60, 120, 220)
LOOKS = {"thin": [WHITE, TEAM], "bold": [WHITE, PALE, TEAM]}
# How it moves, in ticks (24 a second), *Claude's numbers*:
# - held: the whole beam at once, from the eye to the target, for HOLD ticks, its white core
#   flickering pale every other tick, then FADE ticks of a pale core;
# - shot: its front races out at SPEED px a tick, holds HOLD ticks once it arrives, then its back
#   races after it.
MOTIONS = {"held": "the whole beam at once, held, then fading",
           "shot": "shot out from the eye, held, then pulled in after it"}
HOLD, FADE, SPEED = 7, 2, 40
# The launch frame by facing: the first where the head holds still, thrust out (*Claude's read*).
LAUNCH = {"S": 2, "SE": 1, "E": 1, "NE": 1, "N": 1}
FACINGS = ["S", "SE", "E", "NE", "N"]


def sheet(name: str, set_: str) -> tuple[np.ndarray, dict]:
    m = tomllib.loads((ART / set_ / f"{name}.toml").read_text(encoding="utf-8"))
    return np.asarray(Image.open(ART / set_ / m["sheet"]).convert("RGBA")), m


def cell(s: np.ndarray, m: dict, row: int, col: int) -> np.ndarray:
    W, H = m["cell"]
    return s[row * H:(row + 1) * H, col * W:(col + 1) * W]


def eye(f: np.ndarray) -> tuple[int, int] | None:
    """The eye a side or front view shows: the near-black pixel in the head's top rows with no
    other near-black next to it (the scabbard's are in a clump), the one furthest forward."""
    op = f[..., 3] > 128
    dark = op & (f[..., :3].astype(int).max(-1) < 14)
    top = np.nonzero(op)[0].min()
    best = None
    for y, x in zip(*np.nonzero(dark)):
        if y >= top + 14:
            continue
        if dark[max(y - 2, 0):y + 3, max(x - 2, 0):x + 3].sum() > 1:
            continue
        if best is None or x > best[1]:
            best = (int(y), int(x))
    return best


def line(p0: tuple[int, int], p1: tuple[int, int]) -> list[tuple[int, int]]:
    """Bresenham's line from p0 to p1, (x, y)."""
    (x0, y0), (x1, y1) = p0, p1
    dx, dy = abs(x1 - x0), -abs(y1 - y0)
    sx, sy = (1 if x1 > x0 else -1), (1 if y1 > y0 else -1)
    err, out = dx + dy, []
    while True:
        out.append((x0, y0))
        if (x0, y0) == (x1, y1):
            return out
        e2 = 2 * err
        if e2 >= dy:
            err += dy
            x0 += sx
        if e2 <= dx:
            err += dx
            y0 += sy


def draw_beam(img: np.ndarray, core: list[tuple[int, int]], layers: list[tuple], steep: bool) -> None:
    """A beam along core's pixels, its layers set out to either side across it (in y for a shallow
    beam, in x for a steep one), outer layers first so the inner ones win."""
    for k in range(len(layers) - 1, -1, -1):
        for x, y in core:
            for o in ((-k, k) if k else (0,)):
                px, py = (x + o, y) if steep else (x, y + o)
                if 0 <= py < img.shape[0] and 0 <= px < img.shape[1]:
                    img[py, px] = (*layers[k], 255)


def flicker(layers: list[tuple], t: int) -> list[tuple]:
    """The beam's layers on tick t: its white core pale every other tick."""
    return layers if t % 2 == 0 else [PALE] + layers[1:]


def draw_spark(img: np.ndarray, at: tuple[int, int], layers: list[tuple], t: int) -> None:
    """A small flare where the beam strikes: a plus and a cross by turns, its arms as long as the
    beam's layers, white at the middle."""
    n = len(layers)
    dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)] if t % 2 == 0 else [(1, 1), (-1, 1), (1, -1), (-1, -1)]
    for k in range(n, 0, -1):
        for dx, dy in dirs:
            for r in range(1, k + 1):
                x, y = at[0] + dx * r, at[1] + dy * r
                if 0 <= y < img.shape[0] and 0 <= x < img.shape[1]:
                    img[y, x] = (*layers[min(r, n - 1)], 255)
    img[at[1], at[0]] = (*WHITE, 255)


def paste(img: np.ndarray, f: np.ndarray, at: tuple[int, int], point: tuple[int, int], flip: bool = False) -> None:
    """A cell onto the scene, its point on at, its opaque pixels only."""
    if flip:
        f = f[:, ::-1]
        point = (f.shape[1] - 1 - point[0], point[1])
    x0, y0 = at[0] - point[0], at[1] - point[1]
    op = f[..., 3] > 128
    ys, xs = np.nonzero(op)
    ok = (ys + y0 >= 0) & (ys + y0 < img.shape[0]) & (xs + x0 >= 0) & (xs + x0 < img.shape[1])
    img[ys[ok] + y0, xs[ok] + x0] = f[ys[ok], xs[ok]]


def mock(k: int = 3) -> Path:
    """previews/raptor_beam_options.gif: a grid, looks down and motions across, each the raptor facing
    south-east firing once at a 1x1 beetle and standing a moment, a tick a frame."""
    rs, rm = sheet("raptor", "dinosaurs")
    bs, bm = sheet("beetle1", "beetles")
    fi = FACINGS.index("SE")
    stand, ranged = cell(rs, rm, rm["stand"]["row"] + fi, 0), [cell(rs, rm, rm["ranged"]["row"] + fi, c) for c in range(8)]
    # The 1x1 beetle facing north-west, toward the raptor: its north-east picture flipped.
    beetle = cell(bs, bm, bm["stand"]["row"] + FACINGS.index("NE"), 0)
    W, H = 180, 100
    me, it = (38, 52), (132, 96)
    ey, ex = eye(ranged[LAUNCH["SE"]])
    start = (me[0] - rm["point"][0] + ex, me[1] - rm["point"][1] + ey)
    bys, bxs = np.nonzero(beetle[..., 3] > 128)
    bx0 = it[0] - (beetle.shape[1] - 1 - bm["point"][0])
    hit = (bx0 + beetle.shape[1] - 1 - int(round((bxs.min() + bxs.max()) / 2)), it[1] - bm["point"][1] + int(round((bys.min() + bys.max()) / 2)))
    path = line(start, hit)
    steep = abs(hit[1] - start[1]) > abs(hit[0] - start[0])
    launch = int(np.ceil(LAUNCH["SE"] * TICKS_PER_SECOND / 10))
    attack_ticks = int(8 * TICKS_PER_SECOND / 10)
    ticks = attack_ticks + 14
    font = ImageFont.truetype("arial.ttf", 15)
    looks, motions = list(LOOKS), list(MOTIONS)
    pad, head, side = 6, 46, 70
    frames = []
    for t in range(ticks):
        out = Image.new("RGB", (side + len(motions) * (W * k + pad), head + len(looks) * (H * k + pad)), (30, 30, 30))
        d = ImageDraw.Draw(out)
        for j, mo in enumerate(motions):
            d.text((side + j * (W * k + pad) + 4, 4), mo, fill=(255, 240, 0), font=font)
            d.text((side + j * (W * k + pad) + 4, 24), MOTIONS[mo], fill=(220, 220, 220), font=font)
        for i, lo in enumerate(looks):
            d.text((6, head + i * (H * k + pad) + H * k // 2 - 8), lo, fill=(255, 240, 0), font=font)
            for j, mo in enumerate(motions):
                img = np.zeros((H, W, 4), np.uint8)
                img[...] = (*ck.GROUND, 255)
                paste(img, beetle, it, tuple(bm["point"]), flip=True)
                f = ranged[int(t * 10 / TICKS_PER_SECOND)] if t < attack_ticks else stand
                paste(img, f, me, tuple(rm["point"]))
                layers = LOOKS[lo]
                s = t - launch
                if mo == "held":
                    if 0 <= s < HOLD:
                        draw_beam(img, path, flicker(layers, s), steep)
                        draw_spark(img, hit, layers, s)
                    elif HOLD <= s < HOLD + FADE:
                        draw_beam(img, path, [PALE], steep)
                else:
                    n = len(path)
                    front = min(n, (s + 1) * SPEED)
                    arrive = -(-n // SPEED) - 1
                    back = max(0, (s - arrive - HOLD + 1) * SPEED)
                    if s >= 0 and back < n:
                        draw_beam(img, path[back:front], flicker(layers, s), steep)
                        if s >= arrive:
                            draw_spark(img, hit, layers, s)
                im = Image.fromarray(img, "RGBA").convert("RGB").resize((W * k, H * k), Image.NEAREST)
                out.paste(im, (side + j * (W * k + pad), head + i * (H * k + pad)))
        frames.append(out)
    p = HERE / "previews" / "raptor_beam_options.gif"
    ck.save_gif(frames, p, 40)
    print(p, frames[0].size, f"{ticks} ticks; eye {start}, hit {hit}, {len(path)} px")
    return p


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    {"mock": mock}.get(cmd, lambda: print(__doc__))()
