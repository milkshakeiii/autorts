#!/usr/bin/env python3
"""The Megabeast's crystal shot: the projectile its ranged attack fires.

Henry, asked how it should look and fly, picked Claude's ideas: "Tumbling crystal" (the
violet crest crystal that pops off its back, tumbling end over end, so one drawing serves
every direction) and "Lobbed in an arc" (it rises off its back and falls on the target, with
a small shadow on the ground under it).

    python projectile.py draw N GRID   # nb-pixel draws N crystals at grid hint GRID (e.g. 12x12)
    python projectile.py sheet         # previews/megabeast_projectile_candidates.png
    python projectile.py flight        # previews/megabeast_projectile_flight.gif: each crystal fired
    python projectile.py impact N      # Nano Banana draws N impacts, crystal 3 shattering, 4 frames each
    python projectile.py regrid        # nb-pixel extracts each impact at its grid, cut into frames
    python projectile.py landing       # previews/megabeast_projectile_impacts.gif: crystal 3 lands in each
    python projectile.py impact N      # Nano Banana draws N impacts (crystal 3 shattering), 4 frames each
    python projectile.py landing       # previews/megabeast_projectile_impacts.gif: crystal 3 lands, each impact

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


def launch_point(held: np.ndarray, anim: list[np.ndarray]) -> tuple[float, float]:
    """Where the crystal shot's crystal leaves from, in the animation's canvas: the middle of
    the burst (the bright pixels its first three frames add over the standing picture, held
    where it sits in them), 6 px below the burst's top."""
    burst = []
    for f in anim[:3]:
        add = (f[..., :3].astype(int).sum(-1) > 600) & (np.abs(f[..., :3].astype(int) - held[..., :3]).sum(-1) > 120)
        ys, xs = np.nonzero(add)
        burst += list(zip(xs, ys))
    return float(np.mean([q[0] for q in burst])), float(np.min([q[1] for q in burst]) + 6)


def fire_gif(lanes: list[tuple[str, list[Image.Image], list[Image.Image] | None]], path: Path, title: str,
             scale: int = 2) -> Path:
    """The Megabeast facing south-east fires its crystal shot, and in each lane a crystal,
    tumbling, is lobbed from the burst to the ground and lands in its impact, if it has one, at
    the game's 24 ticks a second. A lane: its label, its tumble, its impact's frames."""
    import check
    c = check.load_char("megabeast_se", "rig")
    anim = c["anims"][("ranged", "south-east")]
    stand = np.asarray(Image.open(STANCE / "south-east.png").convert("RGBA"))
    ox, oy = check._place_anim(stand, anim)
    held = np.zeros_like(anim[0])
    held[oy:oy + stand.shape[0], ox:ox + stand.shape[1]] = stand
    by = launch_point(held, anim)[1]
    gx, gy = check._feet(held)
    W, H = 360, 190
    ax, ay = 20, 30  # where the animation's canvas sits in a lane
    target = (ax + gx + 190, ay + gy + 40)
    hold, after = 6, 16
    launch = hold + round(LAUNCH_FRAME * TICKS_PER_SECOND / check.FPS)
    land = launch + FLIGHT_TICKS
    n = land + after
    font = ImageFont.truetype("arial.ttf", 13)
    cols = 2 if len(lanes) > 1 else 1
    rows = (len(lanes) + cols - 1) // cols
    frames = []
    for t in range(n):
        k = (t - hold) * check.FPS // TICKS_PER_SECOND
        body = anim[k] if 0 <= t - hold and k < len(anim) else held
        im = Image.new("RGBA", (cols * W, rows * H + 20), (40, 40, 46, 255))
        ImageDraw.Draw(im).text((6, 3), title, fill=(240, 240, 240), font=font)
        for i, (label, spin, hit) in enumerate(lanes):
            lane = Image.new("RGBA", (W, H), (150, 125, 90, 255))
            ld = ImageDraw.Draw(lane)
            u = (t - launch) / FLIGHT_TICKS
            flying = 0 <= u < 1 if hit else 0 <= u <= 1
            if flying:
                # The shadow slides from under the beast to the target; the crystal rises from
                # the burst and falls onto it.
                sx, sy = ax + gx + (target[0] - ax - gx) * u, ay + gy + (target[1] - ay - gy) * u
                lift = (ay + gy - (ay + by)) * (1 - u) + 4 * APEX * u * (1 - u)
                ld.ellipse([sx - 5, sy - 2, sx + 5, sy + 2], fill=SHADOW)
            lane.alpha_composite(Image.fromarray(body), (ax, ay))
            if flying:
                # Turned so it comes down upright, as the impact starts.
                s = spin[-((land - t - 1) // TICKS_PER_TURN) % TURNS] if hit else \
                    spin[((t - launch) // TICKS_PER_TURN) % TURNS]
                lane.alpha_composite(s, (round(sx - s.width / 2), round(sy - lift - s.height / 2)))
            elif hit and t >= land:
                j = (t - land) * check.FPS // TICKS_PER_SECOND
                if j < len(hit):
                    f = hit[j]
                    # Each frame's middle, and the bottom of the first's crystal, on the target.
                    lane.alpha_composite(f, (round(target[0] - f.width / 2), round(target[1] - impact_foot(hit))))
            ld.text((4, H - 16), label, fill=(255, 255, 160), font=font)
            im.alpha_composite(lane, (W * (i % cols), 20 + H * (i // cols)))
        frames.append(im.resize((im.width * scale, im.height * scale), Image.NEAREST).convert("RGB"))
    ms = [round((k + 1) * 100 / TICKS_PER_SECOND) * 10 - round(k * 100 / TICKS_PER_SECOND) * 10 for k in range(n)]
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=ms, loop=0, disposal=1)
    return path


def flight() -> Path:
    """previews/megabeast_projectile_flight.gif: each crystal drawn so far, fired."""
    crystals = sorted(OUT.glob("crystal_*.png"))
    lanes = [(f"{i + 1}: {q.stem.removeprefix('crystal_')}", tumble(Image.open(q).convert("RGBA")), None)
             for i, q in enumerate(crystals)]
    return fire_gif(lanes, HERE / "previews" / "megabeast_projectile_flight.gif",
                    "The crystal shot's projectile: each crystal, tumbling, lobbed (1x; lanes as in the candidates)")


# Henry: "i think 3 will work as long as we make an impact effect". Crystal 3 is the first
# nb-pixel drew at grid hint 16x16.
CHOSEN = "crystal_16x16_1"
# The impact, drawn whole in one picture so its frames match each other and the crystal, with
# crystal 3's own picture as the reference: nb-pixel's sprite wording around it (it can't send
# a reference itself). The flash is asked for in white and lilac, not violet, which the magenta
# backdrop's keying could eat.
IMPACT_FRAMES = 4
IMPACT = (
    "Crisp 16x16 16-bit pixel art game sprite sheet: image 1 is a violet crystal shard. Draw a 4-frame animation "
    "strip of that same crystal shard, with the same colours and the same pixel style, hitting the ground and "
    "shattering, seen from a high three-quarter overhead view, in one row from left to right: frame 1, it strikes "
    "the ground point-first, cracks, and a small bright white-and-lilac flash bursts at the tip; frame 2, it bursts "
    "into seven or eight sharp crystal fragments flying outward from the flash; frame 3, the fragments spread wider "
    "and lower, tumbling outward along the ground, the flash gone; frame 4, a few small fragments lie scattered on "
    "the ground. Every frame the same size, evenly spaced, with clear empty background between frames, and nothing "
    "else, no text, no frame borders, no numbers; centered on a pure flat solid #FF00FF magenta background. Strict "
    "uniform square pixel grid, clean cel-shaded retro palette, zero anti-aliasing, zero smooth gradients, zero "
    "drop shadow, zero glow bleed.")


def impact(n: int) -> None:
    """Nano Banana draws n impacts: raw/projectile/impact_<i>.jpg. `regrid` extracts them."""
    import gen
    for _ in range(n):
        i = 1
        while list(RAW.glob(f"impact_{i}.*g")):
            i += 1
        meta = gen.generate(IMPACT, RAW / f"impact_{i}.png", aspect_ratio="21:9",
                            inputs=[RAW / f"{CHOSEN}.jpg"], tag=f"projectile_impact_{i}")
        print(f"impact_{i}", meta.get("out"), meta.get("px"))


# The grid each impact is drawn on, in raw pixels per pixel. nb-pixel's extract read about 3.3
# in every strip, a misread (confidence 0.25): it made the frames 100 px wide and the crystal in
# them three times crystal 3. Extracted a frame at a time, impact 1's clearest frames read 19.6
# (confidence 0.43 and 0.48) and impact 2's 14.5 (0.32 to 0.41); impact 3's read 3.3 again, and
# 13.1, four times that, is the one at which its crystal is crystal 3's size (Claude's pick).
IMPACT_GRID = {1: 19.6, 2: 14.5, 3: 13.1}
# Asked which impact crystal 3 should land in, Henry: "Impact 1".
HIT = 1


def regrid() -> None:
    """Each impact extracted by nb-pixel at its grid (IMPACT_GRID) and cut into its frames."""
    import importlib.util
    spec = importlib.util.spec_from_file_location("nb_pixel", NB_PIXEL)
    nb = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(nb)
    found = nb.detect_native_period
    for i, period in IMPACT_GRID.items():
        # nb-pixel's own extract, but with the grid given rather than found: it still fits the
        # grid lines to the picture's edges and samples each cell itself.
        nb.detect_native_period = lambda *a, q=period: (q, q, 1.0)
        try:
            info = nb.extract_file(next(RAW.glob(f"impact_{i}.*g")), OUT / f"impact_{i}.png", mode="sprite")
        finally:
            nb.detect_native_period = found
        print(f"impact_{i}", period, info["native_size"])
        cut(OUT / f"impact_{i}.png")


def cut(path: Path) -> list[Image.Image]:
    """An impact strip cut into its frames, at the emptiest columns nearest its quarters, each
    frame the strip's full height, so they keep their places."""
    im = Image.open(path).convert("RGBA")
    filled = (np.asarray(im)[..., 3] > 0).sum(0)
    w = im.width
    cuts = [0]
    for k in range(1, IMPACT_FRAMES):
        want = w * k / IMPACT_FRAMES
        near = range(int(want - w / 8), int(want + w / 8))
        cuts.append(min(near, key=lambda x: (filled[x], abs(x - want))))
    cuts.append(w)
    folder = path.with_suffix("")
    folder.mkdir(exist_ok=True)
    frames = []
    for k in range(IMPACT_FRAMES):
        f = im.crop((cuts[k], 0, cuts[k + 1], im.height))
        f.save(folder / f"{k}.png")
        frames.append(f)
    print(path.stem, "cut at", cuts, [f.size for f in frames])
    return frames


def impact_frames(i: int) -> list[Image.Image]:
    return [Image.open(OUT / f"impact_{i}" / f"{k}.png").convert("RGBA") for k in range(IMPACT_FRAMES)]


def impact_foot(frames: list[Image.Image]) -> int:
    """Where the ground is in an impact's frames: the bottom of its first frame's crystal."""
    a = np.asarray(frames[0])[..., 3] > 0
    return int(np.nonzero(a.any(1))[0].max())


def impact_sheet(scale: int = 4) -> Path:
    """previews/megabeast_projectile_impact_frames.png: crystal 3, then each impact's frames, at 4x."""
    font = ImageFont.truetype("arial.ttf", 14)
    rows = [("crystal 3", [Image.open(OUT / f"{CHOSEN}.png").convert("RGBA")])]
    rows += [(f"impact {i} (grid {IMPACT_GRID[i]})", impact_frames(i)) for i in IMPACT_GRID]
    cw = max(f.width for _, fs in rows for f in fs) * scale + 10
    rh = [max(f.height for f in fs) * scale + 26 for _, fs in rows]
    im = Image.new("RGBA", (cw * IMPACT_FRAMES + 10, sum(rh) + 10), (150, 125, 90, 255))
    dr = ImageDraw.Draw(im)
    y = 6
    for (label, fs), h in zip(rows, rh):
        dr.text((10, y), label, fill=(255, 255, 160), font=font)
        for k, f in enumerate(fs):
            im.alpha_composite(f.resize((f.width * scale, f.height * scale), Image.NEAREST), (10 + k * cw, y + 20))
        y += h
    path = HERE / "previews" / "megabeast_projectile_impact_frames.png"
    im.save(path)
    return path


def landing() -> Path:
    """previews/megabeast_projectile_impacts.gif: crystal 3 fired, landing in each impact."""
    print(impact_sheet())
    spin = tumble(Image.open(OUT / f"{CHOSEN}.png").convert("RGBA"))
    lanes = [(f"impact {i} (grid {IMPACT_GRID[i]})", spin, impact_frames(i)) for i in IMPACT_GRID]
    return fire_gif(lanes, HERE / "previews" / "megabeast_projectile_impacts.gif",
                    "Crystal 3 fired, tumbling, and landing in each impact (1x)")


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "draw":
        draw(int(sys.argv[2]), sys.argv[3])
    elif cmd == "sheet":
        print(sheet())
    elif cmd == "flight":
        print(flight())
    elif cmd == "impact":
        impact(int(sys.argv[2]))
    elif cmd == "regrid":
        regrid()
    elif cmd == "landing":
        print(landing())
    else:
        raise SystemExit(__doc__)
