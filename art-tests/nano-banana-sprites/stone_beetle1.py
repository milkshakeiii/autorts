#!/usr/bin/env python3
"""The 1x1 beetle's slingshot stone: the projectile its slingshot fires, from the ground and the air.

Henry, on the stone (2026-12-08): "i bet we should just use like 4 or 9 pixels and not even ask
nanobanana", then "the beetle is not carrying around stones, so I guess these should be magic
stones. purple is the color of magic for these beetles mostly, right?" So the stones are set pixel
by pixel here, in the violets of the beetle's own crystal studs, with no image model.

    python stone_beetle1.py sheet     # previews/beetle1_stone_candidates.png: each stone and its burst, 1x and 8x
    python stone_beetle1.py flight    # previews/beetle1_stone_flight.gif: each stone fired facing south-east
    python stone_beetle1.py facings ground|air  # previews/beetle1_stone_<ground|air>.gif: CHOSEN in all eight facings

It leaves the slingshot's fork in the shot's release frame, where the rig puts the fork (on the
ground rig_beetle1.py's frame2d, in the air air_beetle1.py's shot2d), its shadow on the ground
under the fork as the rig's camera projects it, and flies straight at the horn's speed to the
ground RANGE px off, as the 2x2's horn does (horn_shot.py), coming down to HIT px above the
ground, where a target's body would be, its shadow sliding along the ground.
"""
from __future__ import annotations

import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

import air_beetle1 as A
import land_beetle1 as L
import rig_beetle1 as RB
import rig3d as R
from projectile import SHADOW, TICKS_PER_SECOND

HERE = Path(__file__).resolve().parent

# The crystal studs' violets on the beetle's standing and flying pictures (Claude's measure: the
# commonest saturated violets there), its near-black outline, and its wings' pale lilac.
OUTLINE = (41, 28, 45)
DARK = (88, 41, 113)
MID = (103, 48, 135)
BRIGHT = (121, 45, 167)
BRIGHTEST = (136, 53, 176)
LILAC = (178, 138, 193)

# Claude's candidates: 4 px plain and with a glint, 9 px with a glowing core and lit from the top left.
STONES = {
    "4 px": [[BRIGHTEST, BRIGHT], [BRIGHT, DARK]],
    "4 px, glint": [[LILAC, BRIGHT], [BRIGHT, DARK]],
    "9 px, glowing core": [[DARK, MID, DARK], [MID, LILAC, MID], [DARK, MID, DARK]],
    "9 px, lit": [[BRIGHT, BRIGHTEST, MID], [BRIGHTEST, LILAC, MID], [MID, MID, DARK]],
}


# Henry, of the four: "i can't come up with an opinion, they all look fine to me" (2026-12-08). So
# Claude's pick: the 9 px glowing core. At 1x the 4 px ones are a speck; of the 9 px, its dark
# corners round it off, and its lilac core reads as the magic glow.
CHOSEN = "9 px, glowing core"


def stone(name: str) -> Image.Image:
    rows = STONES[name]
    im = Image.new("RGBA", (len(rows[0]), len(rows)), (0, 0, 0, 0))
    for y, row in enumerate(rows):
        for x, c in enumerate(row):
            im.putpixel((x, y), (*c, 255))
    return im


# Where it lands, Claude's choice, after the horn's (Henry: "a very fast 1 or 2 frames of small
# shards"): two frames, a tick each, of four single violet specks flying apart, square then diagonal.
BURST = [[((0, -2), BRIGHTEST), ((2, 0), BRIGHTEST), ((0, 2), BRIGHTEST), ((-2, 0), BRIGHTEST)],
         [((-3, -3), DARK), ((3, -3), DARK), ((3, 3), DARK), ((-3, 3), DARK)]]
BURST_TICKS = 1


def burst() -> list[Image.Image]:
    out = []
    for specks in BURST:
        im = Image.new("RGBA", (7, 7), (0, 0, 0, 0))
        for (dx, dy), c in specks:
            im.putpixel((3 + dx, 3 + dy), (*c, 255))
        out.append(im)
    return out


SPEED = 20  # px a tick, the horn's (Claude's choice)
RANGE = 150
HIT = 6
RELEASE = RB.POSE.index("release")  # the frame the band snaps forward: the stone leaves the fork
ANGLE = {d: 45 * k for k, d in enumerate(L.DIRS8)}  # on the screen, as the demo turns a heading (0 is south)


def shooter(d: str, air: bool) -> tuple[list[np.ndarray], np.ndarray, float, float, float, float]:
    """The beetle facing d shooting, from the ground or the air: its drawn frames, the picture held
    before them, the fork in the release frame, and the ground under the fork, on its canvas."""
    src = R.MIRROR.get(d, d)
    if air:
        frames = [np.asarray(Image.open(A.OUT / "shot" / src / f"{k}.png").convert("RGBA")) for k in range(RB.FRAMES)]
        held = np.asarray(L.fly_picture(src))
        fx, fy = A.shot2d(src, RELEASE)["sling_fork"]
        _p, u, v, h = A.shot3d(src, RELEASE)["sling_fork"]
        q = A._proj(src, {"fork": (None, u, v, h), "under": (None, u, v, 0.0)})
        size = A.CANVAS
    else:
        frames = [np.asarray(Image.open(RB.OUT / "shot" / src / f"{k}.png").convert("RGBA")) for k in range(RB.FRAMES)]
        held = np.asarray(Image.open(RB.STANCE / f"{src}.png").convert("RGBA"))
        fx, fy = RB.frame2d(src, RELEASE)["sling_fork"]
        _p, u, v, h = RB.pose3d("release", RB.LEAN[RELEASE], RB.SWAY[RELEASE], RB.drawer(src))["sling_fork"]
        q = RB._proj(src, {"fork": (None, u, v, h), "under": (None, u, v, 0.0)})
        size = RB.CANVAS
    gx, gy = fx + q["under"][0] - q["fork"][0], fy + q["under"][1] - q["fork"][1]
    if src != d:
        frames = [f[:, ::-1] for f in frames]
        held = held[:, ::-1]
        fx, gx = size - fx, size - gx
    return frames, held, fx, fy, gx, gy


def flight(d: str = "south-east", air: bool = False, scale: int = 3) -> Path:
    """previews/beetle1_stone_flight.gif: the beetle facing d shoots, and in each lane one stone
    flies from the fork to the ground RANGE px off and bursts there, at the game's 24 ticks a second."""
    import check as ck
    frames, held, fx, fy, gx, gy = shooter(d, air)
    a = math.radians(ANGLE[d])
    ux, uy = math.sin(a), math.cos(a)
    height = gy - fy
    W, H = 250, 190
    ax, ay = 24, 20  # where the beetle's canvas sits in a lane
    g0 = (ax + gx, ay + gy)
    g1 = (g0[0] + ux * RANGE, g0[1] + uy * RANGE)
    ticks = max(1, round(RANGE / SPEED))
    hold, after = 6, 14
    launch = hold + round(RELEASE * TICKS_PER_SECOND / ck.FPS)
    land = launch + ticks
    bursts = burst()
    n = max(land + len(bursts) * BURST_TICKS, hold + round(len(frames) * TICKS_PER_SECOND / ck.FPS)) + after
    font = ImageFont.truetype("arial.ttf", 12)
    names = list(STONES)
    cols = 2
    rows = -(-len(names) // cols)
    out = []
    for t in range(n):
        k = (t - hold) * ck.FPS // TICKS_PER_SECOND
        body = frames[k] if 0 <= t - hold and k < len(frames) else held
        im = Image.new("RGBA", (cols * W, rows * H + 18), (40, 40, 46, 255))
        ImageDraw.Draw(im).text((6, 3), f"1x1 beetle, the slingshot's stone, facing {d}, {SPEED} px a tick (x{scale})",
                                fill=(240, 240, 240), font=font)
        for i, name in enumerate(names):
            lane = Image.new("RGBA", (W, H), (150, 125, 90, 255))
            ld = ImageDraw.Draw(lane)
            lane.alpha_composite(Image.fromarray(np.ascontiguousarray(body)), (ax, ay))
            u = (t - launch) / ticks
            if 0 <= u < 1:
                sx, sy = g0[0] + (g1[0] - g0[0]) * u, g0[1] + (g1[1] - g0[1]) * u
                lift = height + (HIT - height) * u
                s = stone(name)
                ld.rectangle([round(sx - s.width / 2), round(sy), round(sx - s.width / 2) + s.width - 1, round(sy)],
                             fill=SHADOW)  # a line as wide as the stone: a bigger one showed more than the stone
                lane.alpha_composite(s, (round(sx - s.width / 2), round(sy - lift - s.height / 2)))
            elif land <= t < land + len(bursts) * BURST_TICKS:
                f = bursts[(t - land) // BURST_TICKS]
                lane.alpha_composite(f, (round(g1[0] - f.width / 2), round(g1[1] - HIT - f.height / 2)))
            ld.text((4, H - 15), name, fill=(255, 255, 160), font=font)
            im.alpha_composite(lane, (W * (i % cols), 18 + H * (i // cols)))
        out.append(im.resize((im.width * scale, im.height * scale), Image.NEAREST).convert("RGB"))
    ms = [round((k + 1) * 100 / TICKS_PER_SECOND) * 10 - round(k * 100 / TICKS_PER_SECOND) * 10 for k in range(n)]
    path = HERE / "previews" / "beetle1_stone_flight.gif"
    out[0].save(path, save_all=True, append_images=out[1:], duration=ms, loop=0, disposal=1)
    print(path, out[0].size, n, "frames")
    return path


FACE_RANGE = 90  # how far it flies in the eight-facing previews, as the horn's do


def facings_gif(air: bool, scale: int = 2) -> Path:
    """previews/beetle1_stone_<ground|air>.gif: the beetle shoots CHOSEN in each of the eight facings
    at a spot FACE_RANGE px off that way, at the game's 24 ticks a second; each lane is centred on
    what it shows."""
    import check as ck
    s = stone(CHOSEN)
    bursts = burst()
    hold, after = 6, 14
    ticks = max(1, round(FACE_RANGE / SPEED))
    lanes = []
    for d in L.DIRS8:
        frames, held, fx, fy, gx, gy = shooter(d, air)
        a = math.radians(ANGLE[d])
        g0 = (gx, gy)
        g1 = (gx + math.sin(a) * FACE_RANGE, gy + math.cos(a) * FACE_RANGE)
        ys, xs = np.nonzero(np.max([f[..., 3] for f in frames + [held]], axis=0))
        box = (min(xs.min(), g1[0] - 8), min(ys.min(), g1[1] - HIT - 8), max(xs.max(), g1[0] + 8), max(ys.max(), g1[1] + 4))
        launch = hold + round(RELEASE * TICKS_PER_SECOND / ck.FPS)
        name = d + (f" ({R.MIRROR[d]} flipped)" if d in R.MIRROR else "")
        lanes.append(dict(frames=frames, held=held, fy=fy, height=gy - fy, g0=g0, g1=g1, launch=launch, box=box,
                          name=name))
    LW = int(max(l["box"][2] - l["box"][0] for l in lanes)) + 16
    LH = int(max(l["box"][3] - l["box"][1] for l in lanes)) + 30
    n = max(max(l["launch"] + ticks + len(bursts) * BURST_TICKS, hold + round(len(l["frames"]) * TICKS_PER_SECOND / ck.FPS))
            for l in lanes) + after
    font = ImageFont.truetype("arial.ttf", 12)
    cols = 4
    title = (f"1x1 beetle, the slingshot's stone ({CHOSEN}) {'from the air' if air else 'from the ground'}: "
             f"{SPEED} px a tick, to a spot {FACE_RANGE} px off (x{scale})")
    out = []
    for t in range(n):
        im = Image.new("RGBA", (cols * LW, 2 * LH + 18), (40, 40, 46, 255))
        ImageDraw.Draw(im).text((6, 3), title, fill=(240, 240, 240), font=font)
        for i, l in enumerate(lanes):
            lane = Image.new("RGBA", (LW, LH), (150, 125, 90, 255))
            ld = ImageDraw.Draw(lane)
            ox = (LW - (l["box"][2] - l["box"][0])) / 2 - l["box"][0]
            oy = (LH - 16 - (l["box"][3] - l["box"][1])) / 2 - l["box"][1]
            k = (t - hold) * ck.FPS // TICKS_PER_SECOND
            body = l["frames"][k] if 0 <= t - hold and k < len(l["frames"]) else l["held"]
            lane.alpha_composite(Image.fromarray(np.ascontiguousarray(body)), (round(ox), round(oy)))
            g0, g1 = l["g0"], l["g1"]
            u = (t - l["launch"]) / ticks
            if 0 <= u < 1:
                sx, sy = ox + g0[0] + (g1[0] - g0[0]) * u, oy + g0[1] + (g1[1] - g0[1]) * u
                lift = l["height"] + (HIT - l["height"]) * u
                x0 = round(sx - s.width / 2)
                ld.rectangle([x0, round(sy), x0 + s.width - 1, round(sy)], fill=SHADOW)
                lane.alpha_composite(s, (x0, round(sy - lift - s.height / 2)))
            elif 0 <= t - l["launch"] - ticks < len(bursts) * BURST_TICKS:
                f = bursts[(t - l["launch"] - ticks) // BURST_TICKS]
                lane.alpha_composite(f, (round(ox + g1[0] - f.width / 2), round(oy + g1[1] - HIT - f.height / 2)))
            ld.text((4, LH - 15), l["name"], fill=(255, 255, 160), font=font)
            im.alpha_composite(lane, (LW * (i % cols), 18 + LH * (i // cols)))
        out.append(im.resize((im.width * scale, im.height * scale), Image.NEAREST).convert("RGB"))
    ms = [round((k + 1) * 100 / TICKS_PER_SECOND) * 10 - round(k * 100 / TICKS_PER_SECOND) * 10 for k in range(n)]
    path = HERE / "previews" / f"beetle1_stone_{'air' if air else 'ground'}.gif"
    out[0].save(path, save_all=True, append_images=out[1:], duration=ms, loop=0, disposal=1)
    print(path, out[0].size, n, "frames")
    return path


def sheet(scale: int = 8) -> Path:
    """previews/beetle1_stone_candidates.png: each stone at 1x on the ground's colour and at `scale`,
    then the burst's two frames."""
    font = ImageFont.truetype("arial.ttf", 16)
    cells = [(name, stone(name)) for name in STONES] + [(f"burst {i + 1}", f) for i, f in enumerate(burst())]
    cw = 130
    out = Image.new("RGBA", (cw * len(cells), 150), (40, 40, 46, 255))
    dr = ImageDraw.Draw(out)
    dr.text((8, 6), f"1x1 beetle, the slingshot's stone: each at 1x and x{scale}, then its burst", fill="white", font=font)
    for i, (name, im) in enumerate(cells):
        x = i * cw + 8
        out.paste((150, 125, 90, 255), (x, 34, x + cw - 16, 140))
        out.alpha_composite(im, (x + 6, 40))
        big = im.resize((im.width * scale, im.height * scale), Image.NEAREST)
        out.alpha_composite(big, (x + (cw - 16 - big.width) // 2, 60))
        dr.text((x, 122), name, fill=(255, 255, 160), font=ImageFont.truetype("arial.ttf", 12))
    path = HERE / "previews" / "beetle1_stone_candidates.png"
    out.save(path)
    print(path, out.size)
    return path


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "sheet":
        sheet()
    elif cmd == "facings":
        facings_gif(sys.argv[2:3] == ["air"])
    elif cmd == "flight":
        flight(*(sys.argv[2:3] or ["south-east"]), air=sys.argv[3:4] == ["air"])
    else:
        print(__doc__)
