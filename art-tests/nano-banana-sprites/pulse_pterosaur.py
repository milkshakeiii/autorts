#!/usr/bin/env python3
"""The 3x3 pterosaur's laser eyes: the short bolts its two eyes fire side by side, one pair on each jolt of its glare.

Henry's set pick (design/art.md): "flier: laser eyes but they're pulses isntead of a beam". His picks, of Claude's
options (2026-12-12): "Short bolts", "Team colour", "Two, one per jolt", "Both eyes, paired". So the bolts are set
here by script, in the raptor's beam's white core and team blues (beam_raptor.py), so the game recolours their blues
as the team band.

    python pulse_pterosaur.py mock    # previews/pterosaur_pulse_options.gif: each look, the pterosaur facing
                                      # south-east firing at a 1x1 beetle on the ground, a tick a frame
    python pulse_pterosaur.py eyes    # previews/pterosaur_pulse_eyes.png: where the bolts leave, circled on the
                                      # glare's frames 3 and 5, enlarged, facing each drawn way
    python pulse_pterosaur.py facings # previews/pterosaur_pulse_facings.gif: the pterosaur and its bolts as
                                      # sheets.load reads them back, firing at eight 1x1 beetles round it

A pair leaves on each of the glare's two jolts (FIRE, *Claude's read* of the rig's kicks), one bolt from each eye,
and the two fly side by side, straight to STRIKE_HEIGHT px above the target's spot, where each flashes the beam's
small spark.
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

import beam_raptor as B
import check as ck
import rig_pterosaur as R

HERE = Path(__file__).resolve().parent
WHITE, PALE, TEAM = B.WHITE, B.PALE, B.TEAM
TICKS_PER_SECOND = B.TICKS_PER_SECOND

# The glare's frames whose head jolts back as if from a recoil (the rig's "kick", rig_pterosaur.py SEQ): a pair of
# bolts leaves at the start of each.
FIRE = (3, 5)
# Claude's candidates, each a bolt along its flight, its head first: (length, half its width, px). Its core runs white
# at the head, then pale, then team blue at the tail; a wide one has pale and team-blue edges.
LOOKS = {"8 px thin": (8, 0.5), "14 px streak": (14, 0.5), "10 px bold": (10, 1.0), "8 px glow": (8, 1.5)}
# Henry, of the four (pterosaur_pulse_options.gif) and the eyes circled (pterosaur_pulse_eyes.png): "these worked
# well. I pick bottom right". So the 8 px glow, from the eyes as circled.
CHOSEN = "8 px glow"
# The bolt's flight frames: one for each of this many headings, clockwise from pointing east (sprite-format.md's
# turns = true), each on a square this many px across, the bolt's middle on its middle pixel.
HEADINGS, SHOT_PX = 16, 15
# How fast they fly, px a tick: the ostrich's pellets' (Henry: "actually 32 is better than 24. Let's do 32").
SPEED = 32
# How far above its target's spot a bolt strikes, px: the beam's, about a 1x1 beetle's middle.
STRIKE_HEIGHT = B.STRIKE_HEIGHT
# How far each eye sits from the middle of its head, px, to its side (*Claude's number*: the head is about 10 px
# across facing south and north).
SIDE = 3.0


def bolt_colour(look: str, s: float, w: float) -> tuple | None:
    """The colour of a bolt's pixel s px behind its head and w px off its middle, or None outside it."""
    length, half = LOOKS[look]
    if not (-0.5 <= s <= length - 0.5) or w > half + 1e-6:
        return None
    tail = s > length * 0.66
    if w <= 0.5:  # the core
        if half > 0.5:
            return PALE if tail else WHITE
        return TEAM if tail else WHITE if s < length * 0.34 else PALE
    if w <= 1.0 and half > 1.0:
        return TEAM if tail else PALE
    return TEAM


def draw_bolt(img: np.ndarray, head: np.ndarray, u: np.ndarray, look: str, behind: float = 1e9) -> None:
    """A bolt on img (H, W, 4), its head at head (px), flying along the unit vector u; none of it more than behind
    px back from its head, so it grows out of the eye as it leaves."""
    length, half = LOOKS[look]
    perp = np.array([-u[1], u[0]])
    ends = [head, head - u * length]
    x0 = int(np.floor(min(e[0] for e in ends) - half - 1))
    x1 = int(np.ceil(max(e[0] for e in ends) + half + 1))
    y0 = int(np.floor(min(e[1] for e in ends) - half - 1))
    y1 = int(np.ceil(max(e[1] for e in ends) + half + 1))
    for y in range(max(y0, 0), min(y1 + 1, img.shape[0])):
        for x in range(max(x0, 0), min(x1 + 1, img.shape[1])):
            q = np.array([x, y], float) - head
            s = float(-q @ u)
            c = bolt_colour(look, s, float(abs(q @ perp)))
            if c is not None and s <= behind + 0.5:
                img[y, x] = (*c, 255)


def shots() -> list[np.ndarray]:
    """The chosen bolt pointing each of HEADINGS ways, clockwise from east, its middle on the square's middle."""
    length, _ = LOOKS[CHOSEN]
    mid = np.array([(SHOT_PX - 1) / 2] * 2)
    out = []
    for i in range(HEADINGS):
        a = 2 * np.pi * i / HEADINGS
        u = np.array([np.cos(a), np.sin(a)])
        img = np.zeros((SHOT_PX, SHOT_PX, 4), np.uint8)
        draw_bolt(img, mid + u * (length - 1) / 2, u, CHOSEN)
        out.append(img)
    return out


def sparks() -> list[np.ndarray]:
    """Where a bolt strikes: the beam's spark, a plus then a cross, white at the middle, team blue round it."""
    return [B.spark([WHITE, TEAM], t) for t in range(2)]


def _crest(im: Image.Image) -> np.ndarray:
    f = np.asarray(im)
    m = ck.team_mask(f) & ck.opaque(f)
    return np.argwhere(m).mean(0)[::-1]


def eyes(d: str, k: int) -> tuple[np.ndarray, np.ndarray]:
    """Its left and right eye in frame k of its glare facing d (a drawn facing), px on the 160 px canvas. The rig's
    head point is where the flying picture draws the near eye facing south-east, east and north-east, and the middle
    of the head facing south and north (*Claude's read*); the eyes sit SIDE px to either side of it, turned to the
    facing, and move as the drawn crest strays from the rig's (up to 4 px)."""
    p = R.frame2d("ranged", d, k)
    head = np.array(p["head"], float)
    s = R._P(d) @ np.array([0.0, SIDE, 0.0])  # to its left
    left, right = head + s, head - s
    if d in ("south-east", "east", "north-east"):  # its right eye is the near one, on the head point
        left, right = left + s, right + s
    drift = (_crest(R.drawn("ranged", d)[k]) - _crest(R.A.fly_picture(d).convert("RGBA"))) \
        - (np.array(p["crest"]) - np.array(R.PINS[d]["crest"]))
    return left + drift, right + drift


def eyes_sheet(S: int = 10, r: int = 16) -> Path:
    """previews/pterosaur_pulse_eyes.png: the head in the glare's frames 3 and 5, facing each drawn way, enlarged,
    its left eye circled red and its right eye green."""
    font = ImageFont.truetype("arial.ttf", 13)
    top = 40
    out = Image.new("RGB", (len(FIRE) * (2 * r * S + 10), top + len(R.DIRS5) * (2 * r * S + 20)), (30, 30, 30))
    dr = ImageDraw.Draw(out)
    dr.text((4, 4), "3x3 pterosaur: where its bolts leave, on the glare's frames 3 and 5 (x10)", fill="white",
            font=font)
    dr.text((4, 21), "red: its left eye, green: its right eye", fill="white", font=font)
    for i, d in enumerate(R.DIRS5):
        fs = R.drawn("ranged", d)
        for j, k in enumerate(FIRE):
            le, ri = eyes(d, k)
            cx, cy = (le + ri) / 2
            x0, y0 = int(round(cx)) - r, int(round(cy)) - r + 4
            c = Image.new("RGBA", (R.CANVAS, R.CANVAS), R.A.GROUND)
            c.alpha_composite(fs[k])
            im = c.crop((x0, y0, x0 + 2 * r, y0 + 2 * r)).resize((2 * r * S, 2 * r * S), Image.NEAREST).convert("RGB")
            g = ImageDraw.Draw(im)
            for (ex, ey), col in ((le, (255, 70, 70)), (ri, (70, 255, 70))):
                X, Y = (ex - x0 + 0.5) * S, (ey - y0 + 0.5) * S
                g.ellipse([X - 12, Y - 12, X + 12, Y + 12], outline=col, width=3)
            X, Y = j * (2 * r * S + 10), top + i * (2 * r * S + 20)
            out.paste(im, (X, Y + 18))
            dr.text((X + 2, Y + 1), f"facing {d}, frame {k}", fill=(255, 240, 0), font=font)
    path = HERE / "previews" / "pterosaur_pulse_eyes.png"
    out.save(path)
    print(path, out.size)
    for d in R.DIRS5:
        print(" ", d, [tuple(float(v) for v in np.round(e, 1)) for k in FIRE for e in eyes(d, k)])
    return path


def mock(k: int = 3) -> Path:
    """previews/pterosaur_pulse_options.gif: each look, two across, the pterosaur facing south-east flying its loop,
    then glaring at a 1x1 beetle on the ground below it and ahead, a pair of bolts on each jolt, then flying on;
    a tick a frame."""
    d = "south-east"
    loop = R.hover(d)
    act = R.drawn("ranged", d)
    bs, bm = B.sheet("beetle1", "beetles")
    beetle = B.cell(bs, bm, bm["stand"]["row"] + B.FACINGS.index("NE"), 0)  # facing north-west, flipped
    W, H = 250, 196
    me = (-14, -24)  # where its 160 px canvas sits
    it = (214, 172)  # the beetle's spot
    bys, bxs = np.nonzero(beetle[..., 3] > 128)
    bx0 = it[0] - (beetle.shape[1] - 1 - bm["point"][0])
    hit = np.array([bx0 + beetle.shape[1] - 1 - (bxs.min() + bxs.max()) / 2, it[1] - STRIKE_HEIGHT], float)
    per = TICKS_PER_SECOND / 10
    lead = int(len(loop) * per)
    shots = []  # (tick it leaves, from, to)
    for f in FIRE:
        t0 = lead + int(-(-f * TICKS_PER_SECOND // 10))
        le, ri = eyes(d, f)
        mid = (le + ri) / 2
        for e in (le, ri):
            p0 = e + me
            shots.append((t0, p0, hit + (e - mid)))
    act_ticks = int(len(act) * per)
    ticks = lead + act_ticks + lead
    font = ImageFont.truetype("arial.ttf", 15)
    cols, pad, top = 2, 6, 22
    rows = -(-len(LOOKS) // cols)
    frames = []
    for t in range(ticks):
        out = Image.new("RGB", (pad + cols * (W * k + pad), pad + rows * (H * k + top + pad)), (30, 30, 30))
        dr = ImageDraw.Draw(out)
        if t < lead:
            fr = loop[int(t / per)]
        elif t < lead + act_ticks:
            fr = act[int((t - lead) / per)]
        else:
            fr = loop[int((t - lead - act_ticks) / per) % len(loop)]
        body = np.asarray(fr)
        for n, look in enumerate(LOOKS):
            x0, y0 = pad + (n % cols) * (W * k + pad), pad + (n // cols) * (H * k + top + pad)
            dr.text((x0 + 2, y0 + 2), f"{look}, {SPEED} px a tick, a pair on each jolt", fill=(255, 240, 0),
                    font=font)
            img = np.zeros((H, W, 4), np.uint8)
            img[...] = (*ck.GROUND, 255)
            B.stamp(img, beetle, it, tuple(bm["point"]), flip=True)
            B.stamp(img, body, (me[0], me[1]), (0, 0))
            for t0, p0, p1 in shots:
                s = t - t0
                if s < 0:
                    continue
                dist = float(np.hypot(*(p1 - p0)))
                u = (p1 - p0) / dist
                gone = s * SPEED
                over = s - dist / SPEED
                if gone < dist:
                    draw_bolt(img, p0 + u * gone, u, look, gone)
                elif over < 2:
                    sk = B.spark([WHITE, TEAM], int(over))
                    B.stamp(img, sk, (int(round(p1[0])), int(round(p1[1]))), (2, 2))
            im = Image.fromarray(img, "RGBA").convert("RGB").resize((W * k, H * k), Image.NEAREST)
            out.paste(im, (x0, y0 + top))
        frames.append(out)
    path = HERE / "previews" / "pterosaur_pulse_options.gif"
    ck.save_gif(frames, path, 1000 // TICKS_PER_SECOND)
    print(path, frames[0].size, f"{ticks} ticks;", [(t0, tuple(float(v) for v in np.round(p0, 1))) for t0, p0, _ in shots])
    return path


def facings(k: int = 2) -> Path:
    """previews/pterosaur_pulse_facings.gif: the pterosaur and its bolts as sheets.load reads them back, the
    pterosaur in the middle glaring at each of eight 1x1 beetles round it on the ground, clockwise from east, a pair
    of bolts on each jolt, each in the next of the game's team colours (its crest too), recoloured as the game does
    (sheets.shade)."""
    import sheets as sh
    lum = np.array([0.299, 0.587, 0.114])
    o, b = sh.load("pterosaur"), sh.load("beetle1")
    by = {(fa, an, i): (f, ax, ay) for fa, an, i, f, ax, ay, _ in o["frames"]}
    bb = {(fa, an, i): (f, ax, ay) for fa, an, i, f, ax, ay, _ in b["frames"]}
    shot = {i: (f, (int(ax), int(ay))) for a, i, f, ax, ay in o["effects"] if a == "shot"}
    hits = [(f, (int(ax), int(ay))) for a, _, f, ax, ay in sorted(o["effects"], key=lambda e: e[1]) if a == "hit"]
    bm = sh.manifest("bolt")
    speed, per_frame, height = bm["speed"], bm["hit"]["ticks_per_frame"], bm["strike_height"]
    stats = {}
    for name in ("pterosaur_air", "bolt"):
        s = np.asarray(Image.open(sh.ART / "dinosaurs" / f"{name}.png").convert("RGBA"))
        m = (np.asarray(Image.open(sh.ART / "dinosaurs" / f"{name}.mask.png")) == 1 if name != "bolt"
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

    W, H = 380, 360
    me = (190, 224)  # its spot on the ground
    targets = [(name, (me[0] + int(round(dx * 150 / (2 ** 0.5 if dx and dy else 1))),
                       me[1] + int(round(dy * 120 / (2 ** 0.5 if dx and dy else 1))))) for name, (dx, dy) in B.ROUND]
    per = TICKS_PER_SECOND / 10
    attack_ticks = int(8 * per)
    span = attack_ticks + 10
    frames = []
    font = ImageFont.truetype("arial.ttf", 13)
    for n, (facing, it) in enumerate(targets):
        team = B.TEAMS[n]
        bolts = []  # (tick it leaves, from, to)
        for f0, one, two in o["volleys"][("air_attack", facing)]:
            t0 = -(-f0 * TICKS_PER_SECOND // 10)
            starts = [np.array([me[0] + dx, me[1] + dy - lift]) for dx, dy, lift in (one, two)]
            mid = (starts[0] + starts[1]) / 2
            for p0 in starts:
                bolts.append((t0, p0, np.array([it[0], it[1] - height], float) + (p0 - mid)))
        for t in range(span):
            img = np.zeros((H, W, 4), np.uint8)
            img[...] = (*ck.GROUND, 255)
            for name, at in sorted(targets, key=lambda s: s[1][1]):
                f, ax, ay = bb[(B.BACK[name], "stand", 0)]
                B.stamp(img, f, at, (int(ax), int(ay)))
            an, i = ("air_attack", int(t / per)) if t < attack_ticks else ("fly", int((t - attack_ticks) / per) % 8)
            f, ax, ay = by[(facing, an, i)]
            B.stamp(img, tint(f, o["masks"][id(f)] == 1, team[1], "pterosaur_air"), me, (int(ax), int(ay)))
            for t0, p0, p1 in bolts:
                s = t - t0
                if s < 0:
                    continue
                dist = float(np.hypot(*(p1 - p0)))
                over = s - dist / speed
                if s * speed < dist:
                    p = p0 + (p1 - p0) * s * speed / dist
                    a = np.degrees(np.arctan2(*(p1 - p0)[::-1])) % 360
                    g, pt = shot[int(round(a / (360 / HEADINGS))) % HEADINGS]
                    B.stamp(img, tint(g, ck.team_mask(g), team[1], "bolt"), (int(round(p[0])), int(round(p[1]))), pt)
                elif over < len(hits) * per_frame:
                    g, pt = hits[int(over // per_frame)]
                    spot = p1 + (0, height)
                    B.stamp(img, tint(g, ck.team_mask(g), team[1], "bolt"), (int(round(spot[0])), int(round(spot[1]))), pt)
            im = Image.fromarray(img, "RGBA").convert("RGB").resize((W * k, H * k), Image.NEAREST)
            ImageDraw.Draw(im).text((6, 4), f"facing {facing}, {team[0]}", fill=(255, 255, 255), font=font)
            frames.append(im)
    path = HERE / "previews" / "pterosaur_pulse_facings.gif"
    ck.save_gif(frames, path, 1000 // TICKS_PER_SECOND)
    print(path, frames[0].size, len(frames), "ticks")
    return path


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    {"mock": mock, "eyes": eyes_sheet, "facings": facings}.get(cmd, lambda: print(__doc__))()
