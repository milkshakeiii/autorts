#!/usr/bin/env python3
"""The 1x1 ostrich's wing shot: the glowing pellets its two wing tips fire by turns, a burst each attack.

Henry's picks, of Claude's options (2026-12-11; design/art.md): "Glowing pellets", "Team colour", "Both wing tips,
alternating". So the pellets are set pixel by pixel here, as the 1x1 beetle's stone is (stone_beetle1.py), in the
raptor's beam's white core and team blues (beam_raptor.py), so the game recolours their blues as the team band.

    python pellet_ostrich.py mock     # previews/ostrich_pellet_options.gif: each look, the ostrich facing
                                      # south-east firing a burst at a 1x1 beetle, a tick a frame

The pellets leave its wing tips, RATE a tick while its wings jolt pointed (FIRE), the two wings by turns, and fly
straight to STRIKE_HEIGHT px above the target's spot, scattered within SPREAD px of it, where each flashes a small
spark.
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

import beam_raptor as B
import check as ck

HERE = Path(__file__).resolve().parent
WHITE, PALE, TEAM = B.WHITE, B.PALE, B.TEAM
TICKS_PER_SECOND = B.TICKS_PER_SECOND

# Claude's candidates, from the middle out a white core and the team blues: 2 px, a 3 px plus, a 3 px square
# glowing from its middle, and a 4 px round one with a 2 px core. None is see-through but the plus's and the round
# one's corners.
_ = None
LOOKS = {
    "2 px": [[WHITE, PALE], [PALE, TEAM]],
    "3 px plus": [[_, TEAM, _], [TEAM, WHITE, TEAM], [_, TEAM, _]],
    "3 px glow": [[TEAM, PALE, TEAM], [PALE, WHITE, PALE], [TEAM, PALE, TEAM]],
    "4 px round": [[_, TEAM, TEAM, _], [TEAM, WHITE, WHITE, TEAM], [TEAM, WHITE, WHITE, TEAM], [_, TEAM, TEAM, _]],
}
# Henry, of the first mock-ups (12 and 20 px a tick, a pellet a frame, all at the strike spot): "more pellets,
# slightly wider spread, faster moving". So a pellet a tick, scattered, faster.
# Henry, of the second (24 and 32 px a tick, a pellet a tick, scattered within 5 px): "24 px looks right, slightly
# more bullets and slighly wider spread please". So 24 px a tick, a pellet and a half a tick, within 7 px. Then,
# while those were drawn: "actually 32 is better than 24. Let's do 32".
# How fast they fly, in px a tick (24 a second).
SPEEDS = {"32 px a tick": 32}
# The frames its wings jolt, pointed, in every facing (*Claude's read* of the wing shot as Henry passed it): RATE
# pellets a tick through them (*Claude's number*: 18 a burst, where 12 was too few), the two wings by turns, the
# first wing first, each from its wing's tip in the frame showing then.
FIRE = (1, 2, 3, 4, 5)
RATE = 1.5
# How far from the strike spot a pellet may strike, in px (*Claude's number*, up from 5): most still strike a 1x1
# beetle's body. Here a fixed scatter (SCATTER_SEED); the game would scatter them itself.
SPREAD = 7
SCATTER_SEED = 3
# Each wing's end in the sheet's cells (art/dinosaurs/ostrich.png), by facing, *Claude's read* of the wing shot:
# a box (x0, y0, x1, y1) holding it in every frame of FIRE, and the way it points on the picture; the tip is the
# box's opaque pixel furthest that way. Facing south one wing points to the picture's right and the other is raised
# at its left side; facing north both are raised beside its neck.
WINGS = {"S": [((44, 18, 71, 31), (1, 0)), ((0, 14, 31, 29), (-1, -1))],
         "SE": [((42, 18, 71, 27), (1, 0)), ((42, 28, 71, 33), (1, 0))],
         "E": [((48, 12, 71, 21), (1, 0)), ((48, 21, 71, 29), (1, 0))],
         "NE": [((42, 13, 71, 22), (1, 0)), ((46, 22, 71, 28), (1, 0))],
         "N": [((0, 4, 30, 25), (0, -1)), ((40, 4, 71, 25), (0, -1))]}
# How far above its target's spot a pellet strikes, in px: the beam's, about a 1x1 beetle's middle.
STRIKE_HEIGHT = B.STRIKE_HEIGHT


def pellet(look: str) -> np.ndarray:
    rows = LOOKS[look]
    out = np.zeros((len(rows), len(rows[0]), 4), np.uint8)
    for y, row in enumerate(rows):
        for x, c in enumerate(row):
            if c is not None:
                out[y, x] = (*c, 255)
    return out


def tip(f: np.ndarray, box: tuple[int, int, int, int], way: tuple[int, int]) -> tuple[float, float] | None:
    """The wing's tip in a cell: the box's opaque pixel furthest along way (the middle of a tie)."""
    x0, y0, x1, y1 = box
    ys, xs = np.nonzero(f[y0:y1, x0:x1, 3] > 128)
    if not len(xs):
        return None
    xs, ys = xs + x0, ys + y0
    along = xs * way[0] + ys * way[1]
    far = along == along.max()
    return float(xs[far].mean()), float(ys[far].mean())


def launches(s: np.ndarray, m: dict, facing: str) -> list[tuple[float, int, float, float]]:
    """Each pellet of a burst: (tick, wing, x, y), its wing's tip in the cell showing at that tick; RATE a tick
    from the first tick of FIRE's first frame to the end of its last."""
    fi = B.FACINGS.index(facing)
    first = -(-FIRE[0] * TICKS_PER_SECOND // 10)
    out = []
    n = 0
    while int((t := first + n / RATE) * 10 / TICKS_PER_SECOND) <= FIRE[-1]:
        k = int(t * 10 / TICKS_PER_SECOND)
        f = B.cell(s, m, m["ranged"]["row"] + fi, k)
        w = n % 2
        p = tip(f, *WINGS[facing][w])
        if p:
            out.append((t, w, *p))
        n += 1
    return out


def scatter(n: int) -> np.ndarray:
    """n points spread evenly over a disc SPREAD px across, in a fixed shuffled order."""
    rng = np.random.default_rng(SCATTER_SEED)
    r = SPREAD * np.sqrt(rng.random(n))
    a = rng.random(n) * 2 * np.pi
    return np.stack([r * np.cos(a), r * np.sin(a)], 1)


def mock(k: int = 3) -> Path:
    """previews/ostrich_pellet_options.gif: a grid of each look at each speed, two across, each the ostrich facing
    south-east firing one burst at a 1x1 beetle and standing a moment, a tick a frame."""
    os_, om = B.sheet("ostrich", "dinosaurs")
    bs, bm = B.sheet("beetle1", "beetles")
    fi = B.FACINGS.index("SE")
    stand = B.cell(os_, om, om["stand"]["row"] + fi, 0)
    ranged = [B.cell(os_, om, om["ranged"]["row"] + fi, c) for c in range(om["ranged"]["frames"])]
    beetle = B.cell(bs, bm, bm["stand"]["row"] + B.FACINGS.index("NE"), 0)  # facing north-west, flipped
    W, H = 160, 92
    me, it = (34, 50), (128, 88)
    bys, bxs = np.nonzero(beetle[..., 3] > 128)
    bx0 = it[0] - (beetle.shape[1] - 1 - bm["point"][0])
    hit = np.array([bx0 + beetle.shape[1] - 1 - (bxs.min() + bxs.max()) / 2, it[1] - STRIKE_HEIGHT], float)
    shots = []
    burst = launches(os_, om, "SE")
    for (at, _w, x, y), off in zip(burst, scatter(len(burst))):
        shots.append((at, np.array([me[0] - om["point"][0] + x, me[1] - om["point"][1] + y], float), hit + off))
    attack_ticks = int(len(ranged) * TICKS_PER_SECOND / 10)
    ticks = attack_ticks + 12
    font = ImageFont.truetype("arial.ttf", 15)
    panels = [(lo, sp) for lo in LOOKS for sp in SPEEDS]
    cols, pad, top = 2, 6, 22
    rows = -(-len(panels) // cols)
    frames = []
    for t in range(ticks):
        out = Image.new("RGB", (pad + cols * (W * k + pad), pad + rows * (H * k + top + pad)), (30, 30, 30))
        d = ImageDraw.Draw(out)
        for n, (lo, sp) in enumerate(panels):
            x0, y0 = pad + (n % cols) * (W * k + pad), pad + (n // cols) * (H * k + top + pad)
            d.text((x0 + 2, y0 + 2), f"{lo}, {sp}, {len(shots)} pellets within {SPREAD} px", fill=(255, 240, 0),
                   font=font)
            pel = pellet(lo)
            mid = ((pel.shape[1] - 1) // 2, (pel.shape[0] - 1) // 2)
            img = np.zeros((H, W, 4), np.uint8)
            img[...] = (*ck.GROUND, 255)
            B.stamp(img, beetle, it, tuple(bm["point"]), flip=True)
            f = ranged[int(t * 10 / TICKS_PER_SECOND)] if t < attack_ticks else stand
            B.stamp(img, f, me, tuple(om["point"]))
            for at, p0, p1 in shots:
                s = t - at
                if s < 0:
                    continue
                dist = float(np.hypot(*(p1 - p0)))
                gone = s * SPEEDS[sp]
                over = s - dist / SPEEDS[sp]  # ticks since it struck
                if gone < dist:
                    p = p0 + (p1 - p0) * gone / dist
                    B.stamp(img, pel, (int(round(p[0])), int(round(p[1]))), mid)
                elif over < 2:
                    sk = B.spark([WHITE, TEAM], int(over))
                    B.stamp(img, sk, (int(round(p1[0])), int(round(p1[1]))), (2, 2))
            im = Image.fromarray(img, "RGBA").convert("RGB").resize((W * k, H * k), Image.NEAREST)
            out.paste(im, (x0, y0 + top))
        frames.append(out)
    p = HERE / "previews" / "ostrich_pellet_options.gif"
    ck.save_gif(frames, p, 1000 // TICKS_PER_SECOND)
    print(p, frames[0].size, f"{ticks} ticks, {len(shots)} pellets; tips",
          [(at, tuple(float(v) for v in np.round(p0, 1))) for at, p0, _ in shots], "hit", tuple(float(v) for v in hit))
    return p


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    {"mock": mock}.get(cmd, lambda: print(__doc__))()
