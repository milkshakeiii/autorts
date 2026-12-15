"""The pixel-effect transformation: the three looks Henry chose from, and the one he picked as
the game draws it.

Henry, 2026-12-14: "i'm thinking we'll want a procedural pixel-effect transformation from any
unit into any other unit, which will look like a special effect of course not an animation."
Each look is made only from the two pictures' own pixels and the team colour, so it works for
any pair of units in any facing. Shown on the robot set, walking (raw/pixellab/robot2/stance)
into its buggy (stance_wh) and back, at 3x and the game's 24 ticks a second, 1.5 s each way:

    python transform_fx.py candidates [FACING]   # previews/robot2_fx_whirl.gif, _sweep.gif and
                                                 # _glow.gif, facing south-east unless given
    python transform_fx.py client [FACING]       # previews/robot2_fx_whirl_client.gif

The candidates, drawn here, the team colour the robot's own blue stripe:
- whirl: each pixel lifts off, turns once round the unit's upright axis glowing in the team
  colour, and settles into a place in the new picture (paired by rank, tops with tops);
- sweep: a glowing line moves down the unit, the new picture above it and the old below, the
  rows just behind it flickering as they cool;
- glow: the old picture goes over pixel by pixel to a shimmering team-colour shape with a
  bright edge, the shape becomes the new one's, and the new picture comes out of it.

Henry: "i'll take whirl for now, but it should use the team's color instead of always being
blue". `client` runs the client's own whirl (crates/client/src/transform.rs) through its
example `transform_demo`, player 1's robot in red and player 2's in blue, and makes the GIF of
its frames.
"""
import math
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
ROBOT = HERE / "raw" / "pixellab" / "robot2"
SCALE = 3
TICK_MS = 40  # about the game's 24 ticks a second
MORPH = 36  # ticks: 1.5 s
BG = (150, 128, 92)  # the game's low ground

# The team colour's ramp, dark to light: the robot's stripe's blues, then tints toward white.
TEAM = (43, 116, 212)


def tint(c, k):
    return tuple(int(round(v + (255 - v) * k)) for v in c)


RAMP = [(15, 41, 118), (22, 84, 170), TEAM, tint(TEAM, 0.35), tint(TEAM, 0.65), (255, 255, 255)]
BAYER = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) / 16.0


def glow(level):
    """level 0..1 -> a ramp colour."""
    return RAMP[max(0, min(len(RAMP) - 1, int(round(level * (len(RAMP) - 1)))))]


def ease(t):
    t = max(0.0, min(1.0, t))
    return t * t * (3 - 2 * t)


def hash01(x, y, salt=0):
    h = (x * 374761393 + y * 668265263 + salt * 2246822519) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
    return (h ^ (h >> 16)) / 4294967296.0


class Pictures:
    """The two pictures' opaque pixels, (x, y, colour), on their shared canvas."""

    def __init__(self, facing):
        def load(d):
            im = np.array(Image.open(ROBOT / d / f"{facing}.png").convert("RGBA"))
            ys, xs = np.nonzero(im[:, :, 3] > 127)
            return im.shape[:2], [(int(x), int(y), tuple(int(v) for v in im[y, x, :3])) for y, x in zip(ys, xs)]

        (self.h, self.w), self.a = load("stance")
        _, self.b = load("stance_wh")
        self.pairs = {id(self.a): pair(self.a, self.b), id(self.b): pair(self.b, self.a)}

    def canvas(self):
        return np.zeros((self.h, self.w, 3), np.uint8) + np.array(BG, np.uint8)

    def put(self, img, x, y, c):
        x, y = int(round(x)), int(round(y))
        if 0 <= x < self.w and 0 <= y < self.h:
            img[y, x] = c

    def still(self, P):
        img = self.canvas()
        for x, y, c in P:
            img[y, x] = c
        return img


def foot(P):
    """The ground point: the middle of the bottom rows."""
    y1 = max(p[1] for p in P)
    xs = [p[0] for p in P if p[1] >= y1 - 3]
    return (sum(xs) / len(xs), y1)


def pair(P, Q):
    """Pairs each pixel of P with one of Q by rank, top to bottom and left to right, each
    picture's pixels in its own box, so tops go to tops. n pairs, n the larger count: where
    one has fewer, some of its pixels split or merge."""
    def order(S):
        xs = [p[0] for p in S]
        ys = [p[1] for p in S]
        x0, x1, y0, y1 = min(xs), max(xs), min(ys), max(ys)
        return sorted(S, key=lambda p: ((p[1] - y0) / max(1, y1 - y0) * 20 // 1, (p[0] - x0) / max(1, x1 - x0)))
    P, Q = order(P), order(Q)
    n = max(len(P), len(Q))
    return [(P[i * len(P) // n], Q[i * len(Q) // n]) for i in range(n)]


def whirl(pics, P, Q, t, tick):
    img = pics.canvas()
    fx, _ = foot(P)
    for k, (p, q) in enumerate(pics.pairs[id(P)]):
        u = max(0.0, min(1.0, (t - hash01(k, 7) * 0.3) / 0.7))
        if u <= 0:
            pics.put(img, p[0], p[1], p[2])
            continue
        if u >= 1:
            pics.put(img, q[0], q[1], q[2])
            continue
        e = ease(u)
        r0, r1 = abs(p[0] - fx), abs(q[0] - fx)
        a0 = 0.0 if p[0] >= fx else math.pi
        a1 = 0.0 if q[0] >= fx else math.pi
        ang = a0 + 2 * math.pi * (1.5 if a1 != a0 else 1) * e
        rad = r0 + (r1 - r0) * e + 5 * math.sin(math.pi * u)
        x = fx + rad * math.cos(ang)
        y = p[1] + (q[1] - p[1]) * e - rad * math.sin(ang) * 0.35 - 4 * math.sin(math.pi * u)
        w = math.sin(math.pi * (u - 0.12) / 0.76)
        c = p[2] if u < 0.12 else q[2] if u > 0.88 else glow(0.35 + 0.5 * w + (0.15 if hash01(k, int(u * 9)) < 0.15 else 0))
        pics.put(img, x, y, c)
    return img


def sweep(pics, P, Q, t, tick):
    img = pics.canvas()
    ys = [p[1] for p in P + Q]
    y0, y1 = min(ys) - 2, max(ys) + 3
    li = int(round(y0 + (y1 - y0) * ease(t)))
    tick = int(t * MORPH)
    rows = {}
    for x, y, c in P:
        if y > li + 1:
            if y <= li + 3 and hash01(x, y, tick) < 0.5:
                c = glow(0.4)
            img[y, x] = c
        rows.setdefault(y, []).append(x)
    for x, y, c in Q:
        if y < li - 1:
            gap = li - 1 - y
            if gap <= 5:
                if hash01(x, y, tick) < 1 - gap / 6:
                    c = glow(0.95 - gap * 0.12)
                jit = int(round((hash01(y, tick, 3) - 0.5) * 3)) if gap <= 2 else 0
                pics.put(img, x + jit, y, c)
            else:
                img[y, x] = c
        rows.setdefault(y, []).append(x)
    for dy, lvl in ((-1, 0.75), (0, 1.0), (1, 0.6)):
        yy = li + dy
        xs = rows.get(yy, []) + rows.get(yy - 1, []) + rows.get(yy + 1, [])
        if xs:
            for x in range(min(xs) - 2, max(xs) + 3):
                pics.put(img, x, yy, glow(lvl))
    return img


def dissolve(pics, P, Q, t, tick):
    img = pics.canvas()
    SA = {(x, y): c for x, y, c in P}
    SB = {(x, y): c for x, y, c in Q}

    def lit(x, y, here):
        if any(not here(x + dx, y + dy) for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))):
            return glow(0.85)
        s = (BAYER[(y + tick // 2) % 4, x % 4] + 0.25 * math.sin(tick * 0.8)) % 1.0
        return glow(0.45 if s < 0.6 else 0.65)

    def th(x, y):
        return BAYER[y % 4, x % 4] * 0.6 + hash01(x, y) * 0.4

    if t < 0.35:
        u = t / 0.35
        here = lambda x, y: (x, y) in SA
        for (x, y), a in SA.items():
            img[y, x] = a if th(x, y) > u else lit(x, y, here)
    elif t < 0.65:
        u = ease((t - 0.35) / 0.3)
        here = lambda x, y: ((x, y) in SA and th(x, y) > u) or ((x, y) in SB and th(x, y) <= u)
        for (x, y) in set(SA) | set(SB):
            if here(x, y):
                img[y, x] = lit(x, y, here)
    else:
        u = (t - 0.65) / 0.35
        here = lambda x, y: (x, y) in SB
        for (x, y), b in SB.items():
            img[y, x] = b if th(x, y) <= u else lit(x, y, here)
    return img


def save_gif(path, frames):
    """RGB frames (arrays or images) as a looping GIF in their own colours, a tick each."""
    frames = [f if isinstance(f, Image.Image) else Image.fromarray(f) for f in frames]
    cols = sorted({c for f in frames for c in f.getdata()})
    assert len(cols) <= 256, len(cols)
    pal = Image.new("P", (1, 1))
    flat = [v for c in cols for v in c]
    pal.putpalette(flat + [0] * (768 - len(flat)))
    ps = [f.quantize(palette=pal, dither=Image.Dither.NONE) for f in frames]
    ps[0].save(path, save_all=True, append_images=ps[1:], duration=TICK_MS, loop=0, optimize=False, disposal=1)
    print(path, len(frames), "frames")


def candidates(facing):
    pics = Pictures(facing)
    for name, look in (("whirl", whirl), ("sweep", sweep), ("glow", dissolve)):
        frames = [pics.still(pics.a)] * 15
        frames += [look(pics, pics.a, pics.b, (i + 0.5) / MORPH, i) for i in range(MORPH)]
        frames += [pics.still(pics.b)] * 20
        frames += [look(pics, pics.b, pics.a, (i + 0.5) / MORPH, i) for i in range(MORPH)]
        frames += [pics.still(pics.a)] * 5
        big = [Image.fromarray(f).resize((pics.w * SCALE, pics.h * SCALE), Image.NEAREST) for f in frames]
        save_gif(HERE / "previews" / f"robot2_fx_{name}.gif", big)


def client(facing):
    root = HERE.parent.parent
    with tempfile.TemporaryDirectory() as out:
        cmd = ["cargo", "run", "-q", "--release", "-p", "autorts-client", "--example", "transform_demo", "--",
               str(ROBOT / "stance"), str(ROBOT / "stance_wh"), out, facing]
        subprocess.run(cmd, cwd=root, check=True)
        frames = [Image.open(p).convert("RGB") for p in sorted(Path(out).glob("frame_*.png"))]
        save_gif(HERE / "previews" / "robot2_fx_whirl_client.gif", frames)


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else ""
    facing = sys.argv[2] if len(sys.argv) > 2 else "south-east"
    if what == "candidates":
        candidates(facing)
    elif what == "client":
        client(facing)
    else:
        print(__doc__)
        sys.exit(2)
