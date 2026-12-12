#!/usr/bin/env python3
"""The 1x1 ostrich's wing shot: the glowing pellets its two wing tips fire by turns, a burst each attack.

Henry's picks, of Claude's options (2026-12-11; design/art.md): "Glowing pellets", "Team colour", "Both wing tips,
alternating". So the pellets are set pixel by pixel here, as the 1x1 beetle's stone is (stone_beetle1.py), in the
raptor's beam's white core and team blues (beam_raptor.py), so the game recolours their blues as the team band.

    python pellet_ostrich.py mock     # previews/ostrich_pellet_options.gif: each look, the ostrich facing
                                      # south-east firing a burst at a 1x1 beetle, a tick a frame
    python pellet_ostrich.py facings  # previews/ostrich_pellet_facings.gif: the ostrich and its pellets as
                                      # sheets.load reads them back, firing at eight 1x1 beetles round it

The pellets leave its wing tips, RATE a tick while its wings jolt pointed (FIRE), the two wings by turns, and fly
straight to STRIKE_HEIGHT px above the target's spot, scattered within SPREAD px of it, where each flashes a small
spark. The mock-ups follow each wing's tip frame by frame; the game fires from each wing's furthest reach over
FIRE (muzzles; sheets.py writes them into the ostrich's manifest as from and from_other).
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
# Henry, of the four at 32 px a tick: "top  left". So the 2 px pellet.
CHOSEN = "2 px"
# Henry, of the first mock-ups (12 and 20 px a tick, a pellet a frame, all at the strike spot): "more pellets,
# slightly wider spread, faster moving". So a pellet a tick, scattered, faster.
# Henry, of the second (24 and 32 px a tick, a pellet a tick, scattered within 5 px): "24 px looks right, slightly
# more bullets and slighly wider spread please". So 24 px a tick, a pellet and a half a tick, within 7 px. Then,
# while those were drawn: "actually 32 is better than 24. Let's do 32".
# How fast they fly, in px a tick (24 a second).
SPEEDS = {"32 px a tick": 32}
SPEED = 32
# The frames its wings jolt, pointed, in every facing (*Claude's read* of the wing shot as Henry passed it): RATE
# pellets a tick through them (*Claude's number*: 18 a burst, where 12 was too few), the two wings by turns, the
# first wing first, each from its wing's tip in the frame showing then.
FIRE = (1, 2, 3, 4, 5)
RATE = 1.5
# How far from the strike spot a pellet may strike, in px (*Claude's number*, up from 5): most still strike a 1x1
# beetle's body. Here a fixed scatter (SCATTER_SEED); the game would scatter them itself.
SPREAD = 7
SCATTER_SEED = 3
# Each wing's end, by facing, *Claude's read* of the wing shot: a box (x0, y0, x1, y1) holding it in every frame of
# FIRE, in px from the ground point, and the way it points on the picture; the tip is the box's opaque pixel
# furthest that way. Facing south one wing points to the picture's right and the other is raised at its left side;
# facing north both are raised beside its neck. (Read off the sheet's cells, whose point is (35, 49).)
WINGS = {"S": [((9, -31, 36, -18), (1, 0)), ((-35, -35, -4, -20), (-1, -1))],
         "SE": [((7, -31, 36, -22), (1, 0)), ((7, -21, 36, -16), (1, 0))],
         "E": [((13, -37, 36, -28), (1, 0)), ((13, -28, 36, -20), (1, 0))],
         "NE": [((7, -36, 36, -27), (1, 0)), ((11, -27, 36, -21), (1, 0))],
         "N": [((-35, -45, -5, -24), (0, -1)), ((5, -45, 36, -24), (0, -1))]}
# The game fires every pellet from each wing's furthest reach over FIRE (*Claude's choice*): as the wing jolts
# back, its pellets leave a little in front of it, never inside it. The tips move up to 9 px across the burst
# (facing north-east, *Claude's measure*), which the mock-ups followed frame by frame.
# Henry, of those in all eight facings: "the launch points are off in the south-facing. they should be at the front
# tip of the wing" ("front tip*"), and he circled them on frames 1 and 3: the right wing's tip, and the other wing's
# tip on its chest, below the scarf, where that wing points at the viewer (WINGS took the raised shoulder at its
# left side for it). So facing south the pellets leave from his marks, the two frames' averaged, in px from the
# ground point, the right wing first.
MARKED = {"S": [(16.5, -23.5), (4.5, -22.5)]}
# Henry, of the burst in all eight facings from those: "They pass".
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


def tip(f: np.ndarray, anchor: tuple[float, float], box: tuple[int, int, int, int],
        way: tuple[int, int]) -> tuple[float, float] | None:
    """A wing's tip in a frame whose ground point is anchor: the box's opaque pixel furthest along way (the middle
    of a tie)."""
    ax, ay = int(round(anchor[0])), int(round(anchor[1]))
    x0, y0 = max(box[0] + ax, 0), max(box[1] + ay, 0)
    x1, y1 = min(box[2] + ax, f.shape[1]), min(box[3] + ay, f.shape[0])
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
        p = tip(f, m["point"], *WINGS[facing][w])
        if p:
            out.append((t, w, *p))
        n += 1
    return out


def muzzles(act: list[np.ndarray], anchor: tuple[float, float], facing: str) -> list[tuple[float, float]]:
    """Where the game fires the pellets from: each wing's furthest reach over FIRE (in MARKED's facings, Henry's
    marks), in the wing shot's frames act, whose ground point is anchor, the first wing first; facing S, SE, E, NE
    or N."""
    if facing in MARKED:
        ax, ay = int(round(anchor[0])), int(round(anchor[1]))
        return [(ax + dx, ay + dy) for dx, dy in MARKED[facing]]
    out = []
    for box, way in WINGS[facing]:
        tips = [p for k in FIRE if (p := tip(act[k], anchor, box, way))]
        assert tips, (facing, box)
        out.append(max(tips, key=lambda p: p[0] * way[0] + p[1] * way[1]))
    return out


def shot() -> np.ndarray:
    """The pellet, one frame for every heading."""
    return pellet(CHOSEN)


def sparks() -> list[np.ndarray]:
    """Where a pellet strikes: the beam's spark, a plus then a cross, white at the middle, team blue round it."""
    return [B.spark([WHITE, TEAM], t) for t in range(2)]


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


def facings(k: int = 2) -> Path:
    """previews/ostrich_pellet_facings.gif: the ostrich and its pellets as sheets.load reads them back, the ostrich in
    the middle firing a burst at each of eight 1x1 beetles round it, clockwise from east, each burst in the next of
    the game's team colours (its scarf too), recoloured as the game does (sheets.shade)."""
    import sheets as sh
    lum = np.array([0.299, 0.587, 0.114])
    o, b = sh.load("ostrich"), sh.load("beetle1")
    by = {(fa, an, i): (f, ax, ay) for fa, an, i, f, ax, ay, _ in o["frames"]}
    bb = {(fa, an, i): (f, ax, ay) for fa, an, i, f, ax, ay, _ in b["frames"]}
    pel = next((f, (int(ax), int(ay))) for a, _, f, ax, ay in o["effects"] if a == "shot")
    hits = [(f, (int(ax), int(ay))) for a, _, f, ax, ay in sorted(o["effects"], key=lambda e: e[1]) if a == "hit"]
    pm, om = sh.manifest("pellet"), sh.manifest("ostrich")["ranged"]
    speed, per_frame = pm["speed"], pm["hit"]["ticks_per_frame"]
    until, rate, spread = om["until"], om["rate"], om["spread"]
    stats = {}
    for name in ("ostrich", "pellet"):
        s = np.asarray(Image.open(sh.ART / "dinosaurs" / f"{name}.png").convert("RGBA"))
        m = (np.asarray(Image.open(sh.ART / "dinosaurs" / f"{name}.mask.png")) == 1 if name == "ostrich"
             else ck.team_mask(s))
        px = s[m & ck.opaque(s)][:, :3] @ lum
        stats[name] = (float(px.mean()), float(px.max() / px.mean()))

    def tint(f: np.ndarray, band: np.ndarray, c: tuple, which: str) -> np.ndarray:
        g = f.copy()
        sel = band & ck.opaque(f)
        if sel.any():
            mean, top = stats[which]
            g[sel, :3] = sh.shade(c, (f[sel][:, :3] @ lum) / mean, top)
        return g

    W, H = 260, 210
    me = (130, 112)
    targets = [(name, (me[0] + int(round(dx * 100 / (2 ** 0.5 if dx and dy else 1))),
                       me[1] + int(round(dy * 72 / (2 ** 0.5 if dx and dy else 1))))) for name, (dx, dy) in B.ROUND]
    attack_ticks = int(8 * TICKS_PER_SECOND / 10)
    per = attack_ticks + 10
    frames = []
    font = ImageFont.truetype("arial.ttf", 13)
    for n, (facing, it) in enumerate(targets):
        team = B.TEAMS[n]
        k0, dx, dy, lift = o["launches"][("attack", facing)]
        dx2, dy2, lift2 = o["others"][("attack", facing)]
        first = -(-k0 * TICKS_PER_SECOND // 10)
        times = []
        j = 0
        while int((t0 := first + j / rate) * 10 / TICKS_PER_SECOND) <= until:
            times.append(t0)
            j += 1
        rng = np.random.default_rng(SCATTER_SEED + n)
        r_, a_ = spread * np.sqrt(rng.random(len(times))), rng.random(len(times)) * 2 * np.pi
        offs = np.stack([r_ * np.cos(a_), r_ * np.sin(a_)], 1)
        starts = [np.array([me[0] + dx, me[1] + dy - lift]), np.array([me[0] + dx2, me[1] + dy2 - lift2])]
        for t in range(per):
            img = np.zeros((H, W, 4), np.uint8)
            img[...] = (*ck.GROUND, 255)
            scene = [(at[1], "beetle", name, at) for name, at in targets] + [(me[1], "ostrich", facing, me)]
            for _, who, fa, at in sorted(scene, key=lambda s: s[0]):
                if who == "beetle":
                    f, ax, ay = bb[(B.BACK[fa], "stand", 0)]
                    B.stamp(img, f, at, (int(ax), int(ay)))
                else:
                    an, i = ("attack", int(t * 10 / TICKS_PER_SECOND)) if t < attack_ticks else ("stand", 0)
                    f, ax, ay = by[(fa, an, i)]
                    B.stamp(img, tint(f, o["masks"][id(f)] == 1, team[1], "ostrich"), at, (int(ax), int(ay)))
            for j, (t0, off) in enumerate(zip(times, offs)):
                s = t - t0
                if s < 0:
                    continue
                p0 = starts[j % 2]
                spot = np.array(it, float) + off
                p1 = spot - (0, STRIKE_HEIGHT)
                dist = float(np.hypot(*(p1 - p0)))
                over = s - dist / speed
                if s * speed < dist:
                    p = p0 + (p1 - p0) * s * speed / dist
                    f, pt = pel
                    B.stamp(img, tint(f, ck.team_mask(f), team[1], "pellet"), (int(round(p[0])), int(round(p[1]))), pt)
                elif over < len(hits) * per_frame:
                    f, pt = hits[int(over // per_frame)]
                    B.stamp(img, tint(f, ck.team_mask(f), team[1], "pellet"), (int(round(spot[0])), int(round(spot[1]))), pt)
            im = Image.fromarray(img, "RGBA").convert("RGB").resize((W * k, H * k), Image.NEAREST)
            ImageDraw.Draw(im).text((6, 4), f"facing {facing}, {team[0]}", fill=(255, 255, 255), font=font)
            frames.append(im)
    p = HERE / "previews" / "ostrich_pellet_facings.gif"
    ck.save_gif(frames, p, 1000 // TICKS_PER_SECOND)
    print(p, frames[0].size, len(frames), "ticks")
    return p


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    {"mock": mock, "facings": facings}.get(cmd, lambda: print(__doc__))()
