#!/usr/bin/env python3
"""The Megabeast's crystal shot: the projectile its ranged attack fires.

Henry, asked how it should look and fly, picked Claude's ideas: "Tumbling crystal" (the
violet crest crystal that pops off its back, tumbling end over end, so one drawing serves
every direction) and "Lobbed in an arc" (it rises off its back and falls on the target, with
a small shadow on the ground under it).

    python projectile.py draw N GRID   # nb-pixel draws N crystals at grid hint GRID (e.g. 12x12)
    python projectile.py sheet         # previews/megabeast_projectile_candidates.png
    python projectile.py flight        # previews/megabeast_projectile_flight.gif: each crystal fired

The crystal is drawn with Henry's nb-pixel generate, as the Megabeast's masters were, through
side_masters.py's shim, which counts each call against this test's Nano Banana budget
(gen.py). It isn't resampled: each crystal is shown at the size it came out.
"""
from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

from side_masters import NB_PIXEL, shim

HERE = Path(__file__).resolve().parent
RAW = HERE / "raw" / "projectile"
OUT = HERE / "work" / "projectile"
STANCE = HERE / "raw" / "pixellab" / "megabeast_se" / "stance"

# The crest's crystals, as the standing pictures draw them (Claude's measure): a dusty lilac
# (192, 154, 186), mid violet shading (123, 82, 136), a dark purple (57, 37, 68), outlined in
# near-black blue. The text asks for those, not a bright glow, so it matches the crest.
CRYSTAL = ("A single crystal shard on its own, broken off a huge beast's crest of crystals: a long, narrow six-sided "
           "crystal spike, pointed at the top and broken and jagged at the bottom where it snapped off. Pale dusty "
           "lilac faces with a small bright near-white glint, mid violet shading on one side and dark purple in the "
           "deepest facets, with a 1-pixel dark outline. Upright, seen from the side. Nothing else: no base, no rock, "
           "no glow, no sparkles, no shadow, nothing else in the picture.")


def draw(n: int, grid: str) -> None:
    """nb-pixel draws n crystals at this grid hint: work/projectile/crystal_<grid>_<i>.png."""
    env = {**os.environ, "PATH": f"{shim()}{os.pathsep}{os.environ['PATH']}"}
    RAW.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    i = 0
    for _ in range(n):
        i += 1
        while (OUT / f"crystal_{grid}_{i}.png").exists():
            i += 1
        stem = f"crystal_{grid}_{i}"
        # As a sprite: left to itself, nb-pixel took the first four for background scenes.
        cmd = [sys.executable, str(NB_PIXEL), "generate", CRYSTAL, "--mode", "sprite", "--grid-hint", grid,
               "--keep-raw", str(RAW / f"{stem}.jpg"), "-o", str(OUT / f"{stem}.png"), "--json"]
        r = subprocess.run(cmd, env=env, capture_output=True, text=True)
        print(stem, r.returncode, (r.stdout or "")[-300:], (r.stderr or "")[-300:])


def sheet(scale: int = 4) -> Path:
    """Every crystal drawn so far, at 4x and beside the Megabeast at 1x for size."""
    crystals = sorted(OUT.glob("crystal_*.png"))
    mega = Image.open(STANCE / "south-east.png").convert("RGBA")
    font = ImageFont.truetype("arial.ttf", 14)
    cw = max(max(Image.open(p).width for p in crystals) * scale, 120)
    ch = max(Image.open(p).height for p in crystals) * scale
    W, H = len(crystals) * (cw + 12) + 12, ch + mega.height + 70
    im = Image.new("RGBA", (W, H), (150, 125, 90, 255))
    dr = ImageDraw.Draw(im)
    dr.text((12, 4), "The crystal shot's projectile, nb-pixel: each at 4x, then at 1x beside the Megabeast",
            fill=(255, 255, 255), font=font)
    for k, p in enumerate(crystals):
        c = Image.open(p).convert("RGBA")
        x = 12 + k * (cw + 12)
        dr.text((x, 22), f"{k + 1}: {p.stem.removeprefix('crystal_')} ({c.width}x{c.height})", fill=(255, 255, 160),
                font=font)
        im.alpha_composite(c.resize((c.width * scale, c.height * scale), Image.NEAREST), (x, 42))
        y = 50 + ch
        im.alpha_composite(mega, (x, y))
        im.alpha_composite(c, (x + mega.width - c.width // 2 - 20, y + 10))
    path = HERE / "previews" / "megabeast_projectile_candidates.png"
    im.save(path)
    return path


def scale2x(a: np.ndarray) -> np.ndarray:
    """Scale2x (EPX): each pixel into four, keeping edges sharp, as RotSprite starts with."""
    h, w = a.shape[:2]
    p = np.pad(a, ((1, 1), (1, 1), (0, 0)), mode="edge")
    c = p[1:-1, 1:-1]
    up, down, left, right = p[:-2, 1:-1], p[2:, 1:-1], p[1:-1, :-2], p[1:-1, 2:]
    eq = lambda x, y: (x == y).all(-1)
    out = np.empty((h * 2, w * 2, a.shape[2]), a.dtype)
    cond = ~eq(up, down) & ~eq(left, right)
    for (dy, dx), (m, n) in {(0, 0): (up, left), (0, 1): (up, right), (1, 0): (down, left), (1, 1): (down, right)}.items():
        pick = cond & eq(m, n)
        out[dy::2, dx::2] = np.where(pick[..., None], m, c)
    return out


def rotsprite(img: Image.Image, degrees: float) -> Image.Image:
    """A pixel-art sprite turned clockwise by any angle, RotSprite's way: scaled up 8 times
    with Scale2x, turned pixel for pixel, and scaled back down by taking each 8x8 block's
    middle pixel, so no new colours appear. Quarter turns are exact."""
    if degrees % 90 == 0:
        return img.rotate(-degrees, expand=True)
    a = np.asarray(img.convert("RGBA"))
    pad = max(a.shape[:2]) // 2
    a = np.pad(a, ((pad, pad), (pad, pad), (0, 0)))
    for _ in range(3):
        a = scale2x(a)
    big = Image.fromarray(a).rotate(-degrees, resample=Image.NEAREST, expand=False)
    small = np.asarray(big)[4::8, 4::8]
    out = Image.fromarray(np.ascontiguousarray(small))
    return out.crop(out.getbbox())


# The tumble: 8 turns of 45 degrees, clockwise, a turn every 2 ticks (12 a second), so one
# turn over in two-thirds of a second.
TURNS = 8
TICKS_PER_TURN = 2
TICKS_PER_SECOND = 24
# The flight (Claude's guesses, to be judged by eye): launched from the crystal shot's burst
# at its frame 2, lobbed to a spot on the ground FLIGHT_TICKS later, rising APEX px above the
# straight line at the top of the arc, its shadow sliding along the ground under it.
LAUNCH_FRAME = 2
FLIGHT_TICKS = 18
APEX = 44
SHADOW = (20, 16, 10, 110)


def tumble(c: Image.Image) -> list[Image.Image]:
    return [rotsprite(c, 360 * k / TURNS) for k in range(TURNS)]


def flight(scale: int = 2) -> Path:
    """previews/megabeast_projectile_flight.gif: the Megabeast facing south-east fires its
    crystal shot, and each crystal drawn so far, tumbling, is lobbed from the burst to the
    ground, one lane each, at the game's 24 ticks a second."""
    import check
    c = check.load_char("megabeast_se", "rig")
    anim = c["anims"][("ranged", "south-east")]
    stand = np.asarray(Image.open(STANCE / "south-east.png").convert("RGBA"))
    ox, oy = check._place_anim(stand, anim)
    held = np.zeros_like(anim[0])
    held[oy:oy + stand.shape[0], ox:ox + stand.shape[1]] = stand
    # The burst: the bright pixels the first frames add over the standing picture.
    burst = []
    for f in anim[:3]:
        add = (f[..., :3].astype(int).sum(-1) > 600) & (np.abs(f[..., :3].astype(int) - held[..., :3]).sum(-1) > 120)
        ys, xs = np.nonzero(add)
        burst += list(zip(xs, ys))
    bx, by = np.mean([p[0] for p in burst]), np.min([p[1] for p in burst]) + 6
    gx, gy = check._feet(held)
    crystals = sorted(OUT.glob("crystal_*.png"))
    spins = [tumble(Image.open(p).convert("RGBA")) for p in crystals]
    W, H = 360, 190
    ax, ay = 20, 30  # where the animation's canvas sits in a lane
    target = (ax + gx + 190, ay + gy + 40)
    hold, after = 6, 14
    launch = hold + round(LAUNCH_FRAME * TICKS_PER_SECOND / check.FPS)
    n = launch + FLIGHT_TICKS + after
    font = ImageFont.truetype("arial.ttf", 13)
    frames = []
    for t in range(n):
        k = (t - hold) * check.FPS // TICKS_PER_SECOND
        body = anim[k] if 0 <= t - hold and k < len(anim) else held
        im = Image.new("RGBA", (2 * W, 2 * H + 20), (40, 40, 46, 255))
        dr = ImageDraw.Draw(im)
        dr.text((6, 3), "The crystal shot's projectile: each crystal, tumbling, lobbed (1x; lanes as in the candidates)",
                fill=(240, 240, 240), font=font)
        for i, (p, spin) in enumerate(zip(crystals, spins)):
            lane = Image.new("RGBA", (W, H), (150, 125, 90, 255))
            ld = ImageDraw.Draw(lane)
            u = (t - launch) / FLIGHT_TICKS
            flying = 0 <= u <= 1
            if flying:
                # The shadow slides from under the beast to the target; the crystal rises from
                # the burst and falls onto it.
                sx, sy = ax + gx + (target[0] - ax - gx) * u, ay + gy + (target[1] - ay - gy) * u
                lift = (ay + gy - (ay + by)) * (1 - u) + 4 * APEX * u * (1 - u)
                ld.ellipse([sx - 5, sy - 2, sx + 5, sy + 2], fill=SHADOW)
            lane.alpha_composite(Image.fromarray(body), (ax, ay))
            if flying:
                s = spin[((t - launch) // TICKS_PER_TURN) % TURNS]
                lane.alpha_composite(s, (round(sx - s.width / 2), round(sy - lift - s.height / 2)))
            ld.text((4, H - 16), f"{i + 1}: {p.stem.removeprefix('crystal_')}", fill=(255, 255, 160), font=font)
            big = lane.resize((W * scale // 2, H * scale // 2), Image.NEAREST) if scale != 2 else lane
            im.alpha_composite(big, (W * (i % 2), 20 + H * (i // 2)))
        frames.append(im.resize((im.width * scale, im.height * scale), Image.NEAREST).convert("RGB"))
    ms = [round((k + 1) * 100 / TICKS_PER_SECOND) * 10 - round(k * 100 / TICKS_PER_SECOND) * 10 for k in range(n)]
    path = HERE / "previews" / "megabeast_projectile_flight.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=ms, loop=0, disposal=1)
    return path


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "draw":
        draw(int(sys.argv[2]), sys.argv[3])
    elif cmd == "sheet":
        print(sheet())
    elif cmd == "flight":
        print(flight())
    else:
        raise SystemExit(__doc__)
