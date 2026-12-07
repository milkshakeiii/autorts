#!/usr/bin/env python3
"""The 2x2 beetle's horn shot: the projectile its ranged attack fires.

Henry, asked how it should look, fly and land, picked "Glowing horn" (the horn's bone-white
spiral spike, with a short white-and-lilac glow trailing behind it) and "Straight, point-first"
(fast and level like a thrown spear, pointing where it flies, with a small shadow under it; the
game turns one drawing to each direction). Where it lands: "i suspect just a very fast 1 or 2
frames of small shards will look best (the illusion is the bulk of the horn goes out of sight
because it pierces something)".

Then, on the first draws: "that's not how I pictured the glow. maybe just remove the glow. the
projectiles are all too wide or too long. take the shortest two and try it like that but thinner.
the explosion is too slow and has too much in it. we just want one or two frames of minimal
shards. no horn in the frames, no shine". So round 2 draws thin horns with no glow, the length of
round 1's shortest two, and bursts of a few bare splinters, a tick a frame. On those: "still too
long, too fat, and too much shrapnel. and it should move a little faster too". So round 3 draws
shorter, thinner horns at smaller grid hints, and three splinters, and flies a quarter faster.
Asked whether round 3's horn 12x12_2 and burst 2 work: "Yes, use them" (CHOSEN).

    python horn_shot.py draw R N GRID     # round R's text: nb-pixel draws N horns at grid hint GRID (e.g. 16x16)
    python horn_shot.py impact R N GRID   # round R's text: nb-pixel draws N two-frame bursts (e.g. 32x18)
    python horn_shot.py regrid R          # nb-pixel extracts round R's bursts again at their measured grids
    python horn_shot.py sheet R           # previews/beetle2_horn[_thin]_candidates.png
    python horn_shot.py flight R          # previews/beetle2_horn[_thin]_flight.gif: each horn fired, facing south-east
    python horn_shot.py landing R         # previews/beetle2_horn[_thin]_impacts.gif: one horn landing in each burst
    python horn_shot.py facings ground|air  # previews/beetle2_horn_shot_<ground|air>.gif: CHOSEN fired in 8 facings

Drawn with Henry's nb-pixel generate, as the Megabeast's crystal was, through side_masters.py's
shim, which counts each call against this test's Nano Banana budget (gen.py). Not resampled:
each horn is shown at the size it came out, turned by projectile.py's RotSprite.
"""
from __future__ import annotations

import math
import os
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

from projectile import SHADOW, TICKS_PER_SECOND, rotsprite
from side_masters import NB_PIXEL, shim

HERE = Path(__file__).resolve().parent
RAW = HERE / "raw" / "beetle2" / "horn"
OUT = HERE / "work" / "beetle2" / "horn"

# The horn, as the standing pictures draw it (Claude's measure): bone-white (224, 218, 193),
# beige-grey shading (185, 178, 158), a near-white highlight (246, 245, 228), outlined in
# near-black blue; about 10 px long and 3 px thick at its base. The attack's flash is near-white
# (253, 253, 252), and its wings a pale pink-lilac (252, 214, 252). The glow is asked for in white
# and pale lilac, not violet, which the magenta backdrop's keying could eat.
HORN = ("A single glowing horn shot through the air like a spear, flying straight to the right: a long, narrow, "
        "perfectly straight spiral unicorn horn lying flat and horizontal, its sharp point at the right end and its "
        "wide base at the left, about six times as long as it is thick. Pale bone-white cream with spiral grooves in "
        "a darker beige-grey, a near-white highlight along its top edge, and a 1-pixel near-black outline. Trailing "
        "behind its base to the left, a short glow streak, shorter than the horn: bright white next to the horn, "
        "fading to pale lilac and tapering to a point. Seen from the side. Nothing else: no background, no ground, "
        "no sparkles, no shadow, nothing else in the picture.")

# Where it lands, two frames side by side; the same burst serves every direction.
IMPACT_FRAMES = 2
IMPACT = ("Two frames of a tiny hit effect, side by side, left and right, the same size, with clear empty space "
          "between them: where a bone-white spike has just pierced something and gone in. Left frame: a small "
          "bright white-and-pale-lilac flash, a little star of four short points, with five or six tiny bone-white "
          "splinters flying out from it in all directions. Right frame: the flash gone, the same splinters farther "
          "out and smaller, a few of them single pixels. The splinters pale cream with a dark outline. Nothing else: "
          "no background, no ground, no smoke, no text, no frame borders, no numbers")

# Round 2. The horn as round 1's shortest two came out (grid hint 16x16, 28 and 31 px long), but
# thin, with no glow.
THIN = ("A single horn spike shot through the air like a spear, flying straight to the right: a thin, needle-like, "
        "perfectly straight spiral unicorn horn lying flat and horizontal, its sharp point at the right end and its "
        "base at the left, about ten times as long as it is thick. Pale bone-white cream with spiral grooves in a "
        "darker beige-grey and a 1-pixel near-black outline. Seen from the side. No glow, no trail, no streak, no "
        "motion lines. Nothing else: no background, no ground, no sparkles, no shadow, nothing else in the picture.")
SHARDS = ("Two frames of a tiny hit effect, side by side, left and right, the same size, with clear empty space "
          "between them: four or five tiny bone-white splinters flying apart from one point, where a spike has just "
          "gone into something. Left frame: the splinters close together around the point. Right frame: the same "
          "splinters farther out, a few of them single pixels. Each splinter a small plain pale cream sliver with a "
          "dark outline. No flash, no glow, no star, no sparkle, no shine, no horn, no spike, no dust. Nothing else: "
          "no background, no ground, no text, no frame borders, no numbers")

# Round 3. Shorter and thinner than round 2's horns (30 and 36 px), at grid hints under 16x16,
# tapering to a point with no flat end (round 2's horn 2 had a flat base like a nail's head); and
# three splinters, no specks.
TINY = ("A tiny horn spike shot through the air like a dart, flying straight to the right: a short, very thin, "
        "perfectly straight spiral unicorn horn lying flat and horizontal, tapering evenly from its narrow base at "
        "the left to a sharp point at the right, with no flat end and no head, only a few pixels thick. Pale "
        "bone-white cream with a darker beige-grey shade along its lower edge and a 1-pixel near-black outline. "
        "Seen from the side. No glow, no trail, no streak, no motion lines. Nothing else: no background, no "
        "ground, no sparkles, no shadow, nothing else in the picture.")
FEW = ("Two frames of a tiny hit effect, side by side, left and right, the same size, with clear empty space "
       "between them: just three tiny bone-white splinters flicking apart from one point, where a thin spike has "
       "just gone into something. Left frame: the three splinters right at the point, almost touching. Right "
       "frame: the same three splinters a little farther out. Each splinter only two or three pixels long, plain "
       "pale cream with a dark outline. Only three splinters in each frame and nothing else: no specks, no dots, "
       "no flash, no glow, no star, no sparkle, no shine, no horn, no spike, no dust, no background, no ground, no "
       "text, no frame borders, no numbers")

# Each round: its horns' file prefix and text, its bursts' prefix and text, its previews' name,
# how many ticks each frame of a burst shows, and how many px a tick the horn flies (Claude's
# guess of 16 at first; Henry: "it should move a little faster too", so a quarter faster).
ROUNDS = {"1": ("horn", HORN, "impact", IMPACT, "beetle2_horn", 2, 16),
          "2": ("thin", THIN, "shards", SHARDS, "beetle2_horn_thin", 1, 16),
          "3": ("tiny", TINY, "few", FEW, "beetle2_horn_tiny", 1, 20)}


def _nb(prompt: str, stem: str, grid: str, aspect: str = "") -> None:
    env = {**os.environ, "PATH": f"{shim()}{os.pathsep}{os.environ['PATH']}"}
    RAW.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    cmd = [sys.executable, str(NB_PIXEL), "generate", prompt, "--mode", "sprite", "--grid-hint", grid,
           "--keep-raw", str(RAW / f"{stem}.jpg"), "-o", str(OUT / f"{stem}.png"), "--json"]
    if aspect:
        cmd += ["--aspect-ratio", aspect]
    r = subprocess.run(cmd, env=env, capture_output=True, text=True)
    print(stem, r.returncode, (r.stdout or "")[-300:], (r.stderr or "")[-300:])


def _next(prefix: str) -> str:
    i = 1
    while (OUT / f"{prefix}_{i}.png").exists() or (RAW / f"{prefix}_{i}.jpg").exists():
        i += 1
    return f"{prefix}_{i}"


def draw(rnd: str, n: int, grid: str) -> None:
    """nb-pixel draws n of round rnd's horns at this grid hint: work/beetle2/horn/<prefix>_<grid>_<i>.png."""
    prefix, text = ROUNDS[rnd][:2]
    for _ in range(n):
        _nb(text, _next(f"{prefix}_{grid}"), grid)


def impact(rnd: str, n: int, grid: str) -> None:
    """nb-pixel draws n of round rnd's bursts, two frames side by side."""
    prefix, text = ROUNDS[rnd][2:4]
    for _ in range(n):
        _nb(text, _next(f"{prefix}_{grid}"), grid, "16:9")


# The grid round 2's bursts are drawn on, in raw pixels per pixel (Claude's measure, from their
# smallest specks: single pixels 23 px square in burst 2, three-pixel slivers 34 to 36 px long in
# burst 1). nb-pixel's own extract read 3.8, three and six times too fine, as it misread the
# Megabeast's impacts.
SHARDS_GRID = {"shards_32x18_1": 11.46, "shards_32x18_2": 22.9}


def _runs(a: np.ndarray) -> list[int]:
    d = np.diff(np.pad(a.astype(np.int8), ((0, 0), (1, 1))), axis=1)
    return [int(n) for row in d for n in np.nonzero(row == -1)[0] - np.nonzero(row == 1)[0]]


def measure_grid(raw: Path) -> float:
    """A drawing's grid, in raw pixels per pixel, from its 1-pixel dark outlines: the lengths of
    the dark runs along its rows and columns are whole numbers of pixels, each a little short from
    the JPEG's blur, so a line fitted to length against pixel count has the grid as its slope. On
    round 2's bursts it gives 11.37 and 22.83, where their single-pixel specks measure 11.46 and
    22.9."""
    a = np.asarray(Image.open(raw).convert("RGB")).astype(int)
    dark = a.sum(-1) < 200
    r = np.array([n for n in _runs(dark) + _runs(dark.T) if n >= 4])
    p0 = np.bincount(r).argmax()
    k = np.round(r / p0)
    ok = (k >= 1) & (np.abs(r / p0 - k) < 0.25)
    return float(np.polyfit(k[ok], r[ok], 1)[0])


def regrid(rnd: str) -> None:
    """A round's bursts extracted by nb-pixel at their grids, as projectile.py's regrid does: its
    own extract, with the grid given rather than found. Round 2's grids are SHARDS_GRID. Later
    rounds' are measured (measure_grid), and their horns' too: nb-pixel read round 3's horn 2 at
    10.22, half its 20.48, which doubled every pixel."""
    import importlib.util
    spec = importlib.util.spec_from_file_location("nb_pixel", NB_PIXEL)
    nb = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(nb)
    found = nb.detect_native_period
    grids = SHARDS_GRID if rnd == "2" else {p.stem: measure_grid(p) for k in (0, 2)
                                            for p in sorted(RAW.glob(f"{ROUNDS[rnd][k]}_*.jpg"))}
    for stem, period in grids.items():
        nb.detect_native_period = lambda *a, q=period: (q, q, 1.0)
        try:
            info = nb.extract_file(RAW / f"{stem}.jpg", OUT / f"{stem}.png", mode="sprite")
        finally:
            nb.detect_native_period = found
        print(stem, period, info["native_size"])


# Drawings left out of the previews, and why.
SKIP = {"tiny_12x12_1": "the model drew a grid over its magenta backdrop, which nb-pixel can't key out"}


def horns(rnd: str) -> list[Path]:
    return [p for p in sorted(OUT.glob(f"{ROUNDS[rnd][0]}_*.png"), key=lambda p: p.stem) if p.stem not in SKIP]


def impacts(rnd: str) -> list[Path]:
    return sorted(OUT.glob(f"{ROUNDS[rnd][2]}_*.png"), key=lambda p: p.stem)


def cut(path: Path) -> list[Image.Image]:
    """A burst cut into its frames at its emptiest column near the middle, each frame cropped
    to its own pixels: a burst is anchored by its middle, so the frames needn't keep places."""
    im = Image.open(path).convert("RGBA")
    filled = (np.asarray(im)[..., 3] > 0).sum(0)
    w = im.width
    cuts = [0]
    for k in range(1, IMPACT_FRAMES):
        want = w * k / IMPACT_FRAMES
        near = range(int(want - w / 6), int(want + w / 6))
        cuts.append(min(near, key=lambda x: (filled[x], abs(x - want))))
    cuts.append(w)
    frames = []
    for k in range(IMPACT_FRAMES):
        f = im.crop((cuts[k], 0, cuts[k + 1], im.height))
        frames.append(f.crop(f.getbbox()) if f.getbbox() else f)
    return frames


# The turns the game would hold: 16, every 22.5 degrees, clockwise from pointing east (the
# drawing's own way), as the screen's y runs down.
TURNS = 16


def turns(horn: Image.Image) -> list[Image.Image]:
    return [rotsprite(horn, 360 * k / TURNS) for k in range(TURNS)]


def turn_for(spin: list[Image.Image], dx: float, dy: float) -> Image.Image:
    a = math.degrees(math.atan2(dy, dx)) % 360
    return spin[round(a / (360 / TURNS)) % TURNS]


def sheet(rnd: str, scale: int = 4) -> Path:
    """Round rnd's horns, each at 4x, its 16 turns at 2x, and at 1x beside the beetle; then
    each burst's frames at 4x."""
    import anim_beetle2 as ab
    beetle = Image.open(ab.STANCE / "east.png").convert("RGBA")
    font = ImageFont.truetype("arial.ttf", 14)
    hs = [(p, Image.open(p).convert("RGBA")) for p in horns(rnd)]
    bs = [(p, cut(p)) for p in impacts(rnd)]
    rows = []
    for k, (p, h) in enumerate(hs):
        spin = turns(h)
        tw = max(t.width for t in spin) * 2 + 6
        th = max(t.height for t in spin) * 2
        rows.append(("horn", k, p, h, spin, max(h.height * scale, th, beetle.height) + 30,
                     h.width * scale + 20 + tw * TURNS + 20 + beetle.width + h.width + 20))
    for k, (p, fs) in enumerate(bs):
        rows.append(("burst", k, p, None, fs, max(f.height for f in fs) * scale + 30,
                     sum(f.width * scale + 20 for f in fs)))
    W = max(r[6] for r in rows) + 20
    H = sum(r[5] for r in rows) + 30
    im = Image.new("RGBA", (W, H), (150, 125, 90, 255))
    dr = ImageDraw.Draw(im)
    dr.text((10, 4), "The 2x2 beetle's horn shot, nb-pixel: each horn at 4x, turned 16 ways at 2x, at 1x beside "
            "the beetle; then each burst's frames at 4x", fill=(255, 255, 255), font=font)
    y = 26
    for kind, k, p, h, fs, rh, _ in rows:
        dr.text((10, y), f"{kind} {k + 1}: {p.stem.split('_', 1)[1]}", fill=(255, 255, 160), font=font)
        x = 10
        if kind == "horn":
            im.alpha_composite(h.resize((h.width * scale, h.height * scale), Image.NEAREST), (x, y + 20))
            x += h.width * scale + 20
            tw = max(t.width for t in fs) * 2 + 6
            for t in fs:
                im.alpha_composite(t.resize((t.width * 2, t.height * 2), Image.NEAREST), (x, y + 20))
                x += tw
            x += 20
            im.alpha_composite(beetle, (x, y + 20))
            im.alpha_composite(h, (x + beetle.width, y + 20 + beetle.height // 3))
        else:
            for f in fs:
                im.alpha_composite(f.resize((f.width * scale, f.height * scale), Image.NEAREST), (x, y + 20))
                x += f.width * scale + 20
        y += rh
    path = HERE / "previews" / f"{ROUNDS[rnd][4]}_candidates.png"
    im.save(path)
    return path


# The flight (Claude's guesses, to be judged by eye): launched from the attack's flash, in the
# frame where it is brightest, the horn's middle on the flash's; it flies the round's px a tick in a
# straight line to a spot RANGE px off in the facing's direction, coming down from NOSE px above
# the ground to HIT px, where a target's body would be; its shadow slides along the ground under
# it. Each frame of the burst shows for the round's ticks.
RANGE = 150
NOSE = 10
HIT = 6
# The facings' directions on the screen, as the demo turns a heading into a facing (0 is south).
ANGLE = {d: 45 * k for k, d in enumerate(["south", "south-east", "east", "north-east", "north", "north-west",
                                          "west", "south-west"])}


def flash(frames: list[np.ndarray]) -> tuple[int, float, float]:
    """The attack's firing frame and where its flash is: the frame with most near-white pixels
    (every channel 248 or more, within 8 of each other), and their middle."""
    best = None
    for k, f in enumerate(frames):
        rgb = f[..., :3].astype(int)
        white = (f[..., 3] > 0) & (rgb.min(-1) >= 248) & (rgb.max(-1) - rgb.min(-1) <= 8)
        n = int(white.sum())
        if n and (best is None or n > best[0]):
            ys, xs = np.nonzero(white)
            best = (n, k, float(xs.mean()), float(ys.mean()))
    if best is None:
        raise ValueError("no flash")
    return best[1], best[2], best[3]


def fire_gif(lanes: list[tuple[str, Image.Image, list[Image.Image] | None]], path: Path, title: str,
             burst_ticks: int, speed: int, facing: str = "south-east", scale: int = 2) -> Path:
    """The beetle facing `facing` fires its ranged attack, and in each lane a horn flies from
    its flash, point-first, to the ground RANGE px off and bursts there, if it has a burst, at
    the game's 24 ticks a second. A lane: its label, its horn, its burst's frames."""
    import anim_beetle2 as ab
    import check as ck
    src = ck.MIRROR_OF.get(facing, facing)
    anim = ab.anim_frames("ranged", src, ab.USE["ranged"].get(src, ab.USE["ranged"]["*"]))
    stand = np.asarray(Image.open(ab.STANCE / f"{src}.png").convert("RGBA"))
    ox, oy = ck._place_anim(stand, anim)
    held = np.zeros_like(anim[0])
    held[oy:oy + stand.shape[0], ox:ox + stand.shape[1]] = stand
    if src != facing:
        anim = [f[:, ::-1] for f in anim]
        held = held[:, ::-1]
    k_fire, fx, fy = flash(anim)
    a = math.radians(ANGLE[facing])
    ux, uy = math.sin(a), math.cos(a)
    W, H = 360, 230
    ax, ay = 30, 24  # where the animation's canvas sits in a lane
    # Ground under the flash, and the spot it flies to.
    g0 = (ax + fx, ay + fy + NOSE)
    g1 = (g0[0] + ux * RANGE, g0[1] + uy * RANGE)
    ticks = max(1, round(RANGE / speed))
    hold, after = 6, 14
    launch = hold + round(k_fire * TICKS_PER_SECOND / ck.FPS)
    land = launch + ticks
    n = max(land + IMPACT_FRAMES * burst_ticks + after, hold + round(len(anim) * TICKS_PER_SECOND / ck.FPS) + after)
    font = ImageFont.truetype("arial.ttf", 13)
    cols = 2 if len(lanes) > 1 else 1
    rows = (len(lanes) + cols - 1) // cols
    spins = [turns(h) for _, h, _ in lanes]
    # Its heading on the screen: from the flash to the spot it hits, HIT px above the ground.
    head = (g1[0] - (ax + fx), g1[1] - HIT - (ay + fy))
    frames = []
    for t in range(n):
        k = (t - hold) * ck.FPS // TICKS_PER_SECOND
        body = anim[k] if 0 <= t - hold and k < len(anim) else held
        im = Image.new("RGBA", (cols * W, rows * H + 20), (40, 40, 46, 255))
        ImageDraw.Draw(im).text((6, 3), title, fill=(240, 240, 240), font=font)
        for i, (label, h, burst) in enumerate(lanes):
            lane = Image.new("RGBA", (W, H), (150, 125, 90, 255))
            ld = ImageDraw.Draw(lane)
            lane.alpha_composite(Image.fromarray(np.ascontiguousarray(body)), (ax, ay))
            u = (t - launch) / ticks
            if 0 <= u < 1:
                sx, sy = g0[0] + (g1[0] - g0[0]) * u, g0[1] + (g1[1] - g0[1]) * u
                lift = NOSE + (HIT - NOSE) * u
                ld.ellipse([sx - 4, sy - 1.5, sx + 4, sy + 1.5], fill=SHADOW)
                s = turn_for(spins[i], *head)
                lane.alpha_composite(s, (round(sx - s.width / 2), round(sy - lift - s.height / 2)))
            elif burst and t >= land:
                j = (t - land) // burst_ticks
                if j < len(burst):
                    f = burst[j]
                    lane.alpha_composite(f, (round(g1[0] - f.width / 2), round(g1[1] - HIT - f.height / 2)))
            ld.text((4, H - 16), label, fill=(255, 255, 160), font=font)
            im.alpha_composite(lane, (W * (i % cols), 20 + H * (i // cols)))
        frames.append(im.resize((im.width * scale, im.height * scale), Image.NEAREST).convert("RGB"))
    ms = [round((k + 1) * 100 / TICKS_PER_SECOND) * 10 - round(k * 100 / TICKS_PER_SECOND) * 10 for k in range(n)]
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=ms, loop=0, disposal=1)
    return path


# For each round's previews, Claude's picks of its draws: a horn to land in each burst, and a
# burst for each horn to land in. Round 1: burst 2 (the tiny flash and splinters Henry described;
# burst 1 is twice its size, with a long bone piece in its frames) and horn 2 (straight, nearest
# the beetle's own horn in size; horn 1 is hooked like a tusk, horn 4 longer than the beetle).
# Round 2: horn 2 (thin, 30 px, as long as round 1's shortest two; horn 4 is thin too but 36 px,
# and horns 1 and 3 came out wide cones) and burst 2 (the fewest and smallest shards).
# Round 3: horn 12x12_2 (the one thin even taper; the 10x10 two have fat bases) and burst 2 (the
# smaller three splinters).
SHOW = {"1": ("horn_16x16_2", "impact_32x18_2"), "2": ("thin_16x16_2", "shards_32x18_2"),
        "3": ("tiny_12x12_2", "few_32x18_2")}


def _label(kind: str, paths: list[Path], p: Path) -> str:
    return f"{kind} {paths.index(p) + 1}: {p.stem.split('_', 1)[1]}"


def flight(rnd: str) -> Path:
    """previews/<round>_flight.gif: each horn fired facing south-east, bursting in the round's
    shown burst."""
    name, ticks, speed = ROUNDS[rnd][4:]
    bs, hs = impacts(rnd), horns(rnd)
    b = OUT / f"{SHOW[rnd][1]}.png"
    lanes = [(_label("horn", hs, p), Image.open(p).convert("RGBA"), cut(b)) for p in hs]
    return fire_gif(lanes, HERE / "previews" / f"{name}_flight.gif",
                    f"The 2x2 beetle's horn shot: each horn fired, landing in burst {bs.index(b) + 1} (1x)", ticks, speed)


def landing(rnd: str) -> Path:
    """previews/<round>_impacts.gif: the round's shown horn fired, landing in each burst."""
    name, ticks, speed = ROUNDS[rnd][4:]
    bs, hs = impacts(rnd), horns(rnd)
    h = OUT / f"{SHOW[rnd][0]}.png"
    lanes = [(_label("burst", bs, p), Image.open(h).convert("RGBA"), cut(p)) for p in bs]
    return fire_gif(lanes, HERE / "previews" / f"{name}_impacts.gif",
                    f"The 2x2 beetle's horn shot: horn {hs.index(h) + 1} fired, landing in each burst (1x)", ticks, speed)


# Henry: "Yes, use them": round 3's horn and burst, at its speed and a tick a burst frame.
CHOSEN = ("tiny_12x12_2", "few_32x18_2")
CHOSEN_ROUND = "3"

# Where the shot leaves from where the flash rule (`flash`) finds nothing: facing south from the
# ground the fired horn is bone-white, and in the air the streaks are bone-white and lilac, colours
# the beetle's own body and wings have. Claude's measure, read off a 5 px grid: the firing frame,
# and the middle of its streak (in the air facing north, the star over the head), in px on the
# animation's canvas. The west side is mirrored.
FLASH_BY_EYE = {("ground", "south"): (1, 40, 72), ("air", "south"): (3, 80, 110),
                ("air", "south-east"): (1, 113, 96), ("air", "east"): (2, 98, 75),
                ("air", "north-east"): (1, 113, 63), ("air", "north"): (1, 80, 37)}
FACE_RANGE = 90  # how far it flies in the eight-facing previews, to keep the lanes small


def shooter(d: str, air: bool) -> tuple[list[np.ndarray], np.ndarray, int, float, float, float]:
    """The beetle facing d firing its ranged attack, from the ground or the air: its frames, the
    picture held before them, the firing frame, the flash's middle, and how high above the ground
    the flash is, on screen. From the ground that's NOSE; in the air NOSE plus how far the landing
    drops the flier to the ground (land_beetle2.ground_at)."""
    import anim_beetle2 as ab
    import check as ck
    import land_beetle2 as L
    src = ck.MIRROR_OF.get(d, d)
    if air:
        anim = ab.anim_frames("air_ranged", src, "clip:f6")
        held = np.asarray(L.fly_picture(src))
        c = L.R.camera(src)
        height = NOSE + c["s"] * L.HOVER * math.cos(math.radians(c["elev"]))
    else:
        anim = ab.anim_frames("ranged", src, ab.USE["ranged"].get(src, ab.USE["ranged"]["*"]))
        stand = np.asarray(Image.open(ab.STANCE / f"{src}.png").convert("RGBA"))
        ox, oy = ck._place_anim(stand, anim)
        held = np.zeros_like(anim[0])
        held[oy:oy + stand.shape[0], ox:ox + stand.shape[1]] = stand
        height = NOSE
    eye = FLASH_BY_EYE.get(("air" if air else "ground", src))
    k, fx, fy = eye if eye else flash(anim)
    if src != d:
        anim = [f[:, ::-1] for f in anim]
        held = held[:, ::-1]
        fx = held.shape[1] - 1 - fx
    return anim, held, k, fx, fy, height


def facings_gif(air: bool, scale: int = 2) -> Path:
    """previews/beetle2_horn_shot_<ground|air>.gif: the beetle fires CHOSEN in each of the 8
    facings at a spot FACE_RANGE px off in that facing's direction, at the game's 24 ticks a
    second. Each lane is centred on what it shows."""
    import check as ck
    _, _, _, _, _, ticks_burst, speed = ROUNDS[CHOSEN_ROUND]
    horn = Image.open(OUT / f"{CHOSEN[0]}.png").convert("RGBA")
    burst = cut(OUT / f"{CHOSEN[1]}.png")
    spin = turns(horn)
    dirs = ["south", "south-east", "east", "north-east", "north", "north-west", "west", "south-west"]
    hold, after = 6, 14
    ticks = max(1, round(FACE_RANGE / speed))
    lanes = []
    for d in dirs:
        anim, held, k, fx, fy, height = shooter(d, air)
        a = math.radians(ANGLE[d])
        g0 = (fx, fy + height)
        g1 = (g0[0] + math.sin(a) * FACE_RANGE, g0[1] + math.cos(a) * FACE_RANGE)
        # What the lane shows: the beetle in every frame, and where the burst lands.
        ys, xs = np.nonzero(np.max([f[..., 3] for f in anim + [held]], axis=0))
        x0, x1 = min(xs.min(), g1[0] - 14), max(xs.max(), g1[0] + 14)
        y0, y1 = min(ys.min(), g1[1] - HIT - 14), max(ys.max(), g1[1] + 6)
        launch = hold + round(k * TICKS_PER_SECOND / ck.FPS)
        lanes.append(dict(d=d, anim=anim, held=held, fx=fx, fy=fy, height=height, g0=g0, g1=g1, launch=launch,
                          box=(x0, y0, x1, y1), name=d + (f" ({ck.SHORT[ck.MIRROR_OF[d]]} flipped)" if d in ck.MIRROR_OF else "")))
    LW = int(max(l["box"][2] - l["box"][0] for l in lanes)) + 16
    LH = int(max(l["box"][3] - l["box"][1] for l in lanes)) + 30
    n = max(max(l["launch"] + ticks + IMPACT_FRAMES * ticks_burst,
                hold + round(len(l["anim"]) * TICKS_PER_SECOND / ck.FPS)) for l in lanes) + after
    font = ImageFont.truetype("arial.ttf", 13)
    cols = 4
    title = f"Horn shot {'from the air' if air else 'from the ground'}: {speed} px a tick, to a spot {FACE_RANGE} px off (1x)"
    frames = []
    for t in range(n):
        im = Image.new("RGBA", (cols * LW, 2 * LH + 20), (40, 40, 46, 255))
        ImageDraw.Draw(im).text((6, 3), title, fill=(240, 240, 240), font=font)
        for i, l in enumerate(lanes):
            lane = Image.new("RGBA", (LW, LH), (150, 125, 90, 255))
            ld = ImageDraw.Draw(lane)
            # The lane's content centred in it.
            ox = (LW - (l["box"][2] - l["box"][0])) / 2 - l["box"][0]
            oy = (LH - 16 - (l["box"][3] - l["box"][1])) / 2 - l["box"][1]
            k = (t - hold) * ck.FPS // TICKS_PER_SECOND
            body = l["anim"][k] if 0 <= t - hold and k < len(l["anim"]) else l["held"]
            lane.alpha_composite(Image.fromarray(np.ascontiguousarray(body)), (round(ox), round(oy)))
            g0, g1 = l["g0"], l["g1"]
            head = (g1[0] - l["fx"], g1[1] - HIT - l["fy"])
            u = (t - l["launch"]) / ticks
            if 0 <= u < 1:
                sx, sy = g0[0] + (g1[0] - g0[0]) * u, g0[1] + (g1[1] - g0[1]) * u
                lift = l["height"] + (HIT - l["height"]) * u
                ld.ellipse([ox + sx - 4, oy + sy - 1.5, ox + sx + 4, oy + sy + 1.5], fill=SHADOW)
                s = turn_for(spin, *head)
                lane.alpha_composite(s, (round(ox + sx - s.width / 2), round(oy + sy - lift - s.height / 2)))
            elif t >= l["launch"] + ticks:
                j = (t - l["launch"] - ticks) // ticks_burst
                if j < len(burst):
                    f = burst[j]
                    lane.alpha_composite(f, (round(ox + g1[0] - f.width / 2), round(oy + g1[1] - HIT - f.height / 2)))
            ld.text((4, LH - 16), l["name"], fill=(255, 255, 160), font=font)
            im.alpha_composite(lane, (LW * (i % cols), 20 + LH * (i // cols)))
        frames.append(im.resize((im.width * scale, im.height * scale), Image.NEAREST).convert("RGB"))
    ms = [round((k + 1) * 100 / TICKS_PER_SECOND) * 10 - round(k * 100 / TICKS_PER_SECOND) * 10 for k in range(n)]
    path = HERE / "previews" / f"beetle2_horn_shot_{'air' if air else 'ground'}.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=ms, loop=0, disposal=1)
    return path


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "draw":
        draw(sys.argv[2], int(sys.argv[3]), sys.argv[4])
    elif cmd == "impact":
        impact(sys.argv[2], int(sys.argv[3]), sys.argv[4])
    elif cmd == "regrid":
        regrid(sys.argv[2])
    elif cmd == "sheet":
        print(sheet(sys.argv[2]))
    elif cmd == "flight":
        print(flight(sys.argv[2]))
    elif cmd == "landing":
        print(landing(sys.argv[2]))
    elif cmd == "facings":
        print(facings_gif(sys.argv[2] == "air"))
    else:
        raise SystemExit(__doc__)
