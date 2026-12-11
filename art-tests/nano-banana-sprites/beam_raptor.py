#!/usr/bin/env python3
"""The raptor's eye beam: the projectile its ranged attack fires.

Henry, of the dinosaur set's ranged attacks: "2x2 laser eyes, a bright beam" (and of the flier, by
contrast, "laser eyes but they're pulses isntead of a beam"); of its colour, "maybe taking the team
color is the best because those are brighter colors"; and the beam "should not appear in the
animation", so it is a projectile of its own (design/art.md, "A dinosaur skin set").

A beam reaches whatever distance its target is at, so it isn't one fixed picture: it is a pixel line
from the eye to the target, drawn by script here and by the game in play. Claude's mock-ups showed it
held or shot out, thin or bold; Henry picked "held, bold" (CHOSEN).

    python beam_raptor.py mock      # previews/raptor_beam_options.gif: the raptor facing south-east
                                    # firing at a 1x1 beetle, the beam held or shot out, thin or bold
    python beam_raptor.py facings   # previews/raptor_beam_facings.gif: the raptor, read back from its
                                    # sheets, firing the chosen beam at eight 1x1 beetles round it,
                                    # each shot in another of the game's team colours

What sheets.py writes (art/dinosaurs/beam.*): the beam's cross-sections, lit, flickering and fading,
each a column laid across the line at each of its pixels; and its spark, a plus and a cross by turns,
where it strikes. Its white core keeps its colour; its blues are the team band.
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
# team colour, as drawn the headband's blue; bold adds a paler blue between them, blue enough
# (check.team_mask) to be the team band too.
WHITE, PALE, TEAM = (255, 255, 255), (130, 185, 255), (60, 120, 220)
LOOKS = {"thin": [WHITE, TEAM], "bold": [WHITE, PALE, TEAM]}
# How it moves, in ticks (24 a second), *Claude's numbers*:
# - held: the whole beam at once, from the eye to the target, for HOLD ticks, its white core
#   flickering pale every other tick, then FADE ticks of a pale core;
# - shot: its front races out at SPEED px a tick, holds HOLD ticks once it arrives, then its back
#   races after it.
MOTIONS = {"held": "the whole beam at once, held, then fading",
           "shot": "shot out from the eye, held, then pulled in after it"}
HOLD, FADE, SPEED = 7, 2, 40
# Henry: "held, bold".
CHOSEN = ("held", "bold")
# How far above its target's ground point the beam strikes, in px (*Claude's number*): about the
# middle of a 1x1 beetle, higher than the horn and the stone's 6, which fly lower.
STRIKE_HEIGHT = 12
# The launch frame by facing: the first where the head holds still, thrust out (*Claude's read*).
LAUNCH = {"S": 2, "SE": 1, "E": 1, "NE": 1, "N": 1}
FACINGS = ["S", "SE", "E", "NE", "N"]
LONG = {"S": "south", "SE": "south-east", "E": "east", "NE": "north-east", "N": "north"}
# Facing north-east and north the eye is behind the head, so the beam starts at the front of the
# face under the headband (north-east) and at the top of the head (north): (y, x) in the drawn
# launch frame's pixels (anim_raptor.drawn), *Claude's read*.
HIDDEN = {"NE": (23, 48), "N": (18, 29)}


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


def start(facing: str) -> tuple[int, int, int]:
    """Facing a drawn facing (S, SE, E, NE, N): the launch frame and the pixel the beam starts at in
    it, (frame, y, x), in the frame as drawn (anim_raptor.drawn); for export_demo.unit_art."""
    import anim_raptor as A
    k = LAUNCH[facing]
    y, x = HIDDEN.get(facing) or eye(A.drawn("ranged", LONG[facing])[k])
    return k, y, x


def column(layers: list[tuple]) -> np.ndarray:
    """A cross-section of the beam: its layers from the middle out, both ways, in a column as tall as
    the bold beam's (transparent beyond a thinner one)."""
    n = len(LOOKS["bold"])
    out = np.zeros((2 * n - 1, 1, 4), np.uint8)
    for k, c in enumerate(layers):
        out[n - 1 - k, 0] = out[n - 1 + k, 0] = (*c, 255)
    return out


def flicker(layers: list[tuple], t: int) -> list[tuple]:
    """The beam's layers on tick t: its white core pale every other tick."""
    return layers if t % 2 == 0 else [PALE] + layers[1:]


def cross_sections() -> list[np.ndarray]:
    """The chosen beam's cross-sections: lit (even ticks), flickering (odd ticks), fading."""
    layers = LOOKS[CHOSEN[1]]
    return [column(flicker(layers, 0)), column(flicker(layers, 1)), column([PALE])]


def spark(layers: list[tuple], t: int) -> np.ndarray:
    """Where the beam strikes: a plus (even ticks) or a cross (odd), white at the middle, its arms as
    long as the beam's layers, the strike spot at its middle pixel."""
    n = len(layers)
    out = np.zeros((2 * n + 1, 2 * n + 1, 4), np.uint8)
    dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)] if t % 2 == 0 else [(1, 1), (-1, 1), (1, -1), (-1, -1)]
    for dx, dy in dirs:
        for r in range(1, n + 1):
            out[n + dy * r, n + dx * r] = (*layers[min(r, n - 1)], 255)
    out[n, n] = (*WHITE, 255)
    return out


def sparks() -> list[np.ndarray]:
    return [spark(LOOKS[CHOSEN[1]], t) for t in range(2)]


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


def lay(img: np.ndarray, core: list[tuple[int, int]], col: np.ndarray, steep: bool, mid: int | None = None) -> None:
    """A beam along core's pixels: at each, the cross-section col laid across the line by its middle
    (or row mid), down the column for a shallow beam, along a row for a steep one."""
    n = col.shape[0] // 2 if mid is None else mid
    for x, y in core:
        for i in range(col.shape[0]):
            if col[i, 0, 3] < 128:
                continue
            px, py = (x + i - n, y) if steep else (x, y + i - n)
            if 0 <= py < img.shape[0] and 0 <= px < img.shape[1]:
                img[py, px] = col[i, 0]


def stamp(img: np.ndarray, f: np.ndarray, at: tuple[int, int], point: tuple[int, int], flip: bool = False) -> None:
    """A picture onto the scene, its point on at, its opaque pixels only."""
    if flip:
        f = f[:, ::-1]
        point = (f.shape[1] - 1 - point[0], point[1])
    x0, y0 = at[0] - point[0], at[1] - point[1]
    ys, xs = np.nonzero(f[..., 3] > 128)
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
    begin = (me[0] - rm["point"][0] + ex, me[1] - rm["point"][1] + ey)
    bys, bxs = np.nonzero(beetle[..., 3] > 128)
    bx0 = it[0] - (beetle.shape[1] - 1 - bm["point"][0])
    hit = (bx0 + beetle.shape[1] - 1 - int(round((bxs.min() + bxs.max()) / 2)), it[1] - bm["point"][1] + int(round((bys.min() + bys.max()) / 2)))
    path = line(begin, hit)
    steep = abs(hit[1] - begin[1]) > abs(hit[0] - begin[0])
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
                stamp(img, beetle, it, tuple(bm["point"]), flip=True)
                f = ranged[int(t * 10 / TICKS_PER_SECOND)] if t < attack_ticks else stand
                stamp(img, f, me, tuple(rm["point"]))
                layers = LOOKS[lo]
                s = t - launch
                if mo == "held":
                    if 0 <= s < HOLD:
                        lay(img, path, column(flicker(layers, s)), steep)
                        stamp(img, spark(layers, s), hit, (len(layers), len(layers)))
                    elif HOLD <= s < HOLD + FADE:
                        lay(img, path, column([PALE]), steep)
                else:
                    n = len(path)
                    front = min(n, (s + 1) * SPEED)
                    arrive = -(-n // SPEED) - 1
                    back = max(0, (s - arrive - HOLD + 1) * SPEED)
                    if s >= 0 and back < n:
                        lay(img, path[back:front], column(flicker(layers, s)), steep)
                        if s >= arrive:
                            stamp(img, spark(layers, s), hit, (len(layers), len(layers)))
                im = Image.fromarray(img, "RGBA").convert("RGB").resize((W * k, H * k), Image.NEAREST)
                out.paste(im, (side + j * (W * k + pad), head + i * (H * k + pad)))
        frames.append(out)
    p = HERE / "previews" / "raptor_beam_options.gif"
    ck.save_gif(frames, p, 40)
    print(p, frames[0].size, f"{ticks} ticks; eye {begin}, hit {hit}, {len(path)} px")
    return p


# The game's team colours (crates/client/src/colors.rs TEAM).
TEAMS = [("red", (196, 40, 36)), ("blue", (40, 80, 220)), ("teal", (32, 156, 156)), ("purple", (128, 52, 176)),
         ("orange", (236, 132, 24)), ("brown", (112, 72, 36)), ("white", (220, 224, 228)), ("yellow", (228, 212, 44))]
# Round the raptor, clockwise from east: each target's direction, and the facing that looks at it.
ROUND = [("east", (1, 0)), ("south-east", (1, 1)), ("south", (0, 1)), ("south-west", (-1, 1)),
         ("west", (-1, 0)), ("north-west", (-1, -1)), ("north", (0, -1)), ("north-east", (1, -1))]
BACK = {"east": "west", "south-east": "north-west", "south": "north", "south-west": "north-east", "west": "east",
        "north-west": "south-east", "north": "south", "north-east": "south-west"}


def facings(k: int = 2) -> Path:
    """previews/raptor_beam_facings.gif: the raptor and the beam as sheets.load reads them back, the
    raptor in the middle firing at eight 1x1 beetles round it, clockwise from east, each shot in the
    next of the game's team colours (its headband too), recoloured as the game does (sheets.shade)."""
    import sheets as sh
    lum = np.array([0.299, 0.587, 0.114])
    r, b = sh.load("raptor"), sh.load("beetle1")
    by = {(fa, an, i): (f, ax, ay) for fa, an, i, f, ax, ay, _ in r["frames"]}
    bb = {(fa, an, i): (f, ax, ay) for fa, an, i, f, ax, ay, _ in b["frames"]}
    # Each cross-section is its cell's column through the point, the point its middle.
    effects = sorted(r["effects"], key=lambda e: e[1])
    shots = [(f[:, int(ax):int(ax) + 1], int(ay)) for a, _, f, ax, ay in effects if a == "shot"]
    hits = [(f, (int(ax), int(ay))) for a, _, f, ax, ay in effects if a == "hit"]
    bm = sh.manifest("beam")
    hold, fade, height = bm["hold"], bm["fade"], bm["strike_height"]
    # The team band's shading over each whole sheet, as the game takes it.
    stats = {}
    for name in ("raptor", "beam"):
        s = np.asarray(Image.open(sh.ART / "dinosaurs" / f"{name}.png").convert("RGBA"))
        # A projectile's team band is its blue (sprite-format.md): it has no mask sheet.
        m = (np.asarray(Image.open(sh.ART / "dinosaurs" / f"{name}.mask.png")) == 1 if name == "raptor"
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
                       me[1] + int(round(dy * 72 / (2 ** 0.5 if dx and dy else 1))))) for name, (dx, dy) in ROUND]
    attack_ticks = int(8 * TICKS_PER_SECOND / 10)
    per = attack_ticks + 6
    frames = []
    font = ImageFont.truetype("arial.ttf", 13)
    for n, (facing, it) in enumerate(targets):
        team = TEAMS[n]
        k_, dx, dy, lift = r["launches"][("attack", facing)]
        launch = int(np.ceil(k_ * TICKS_PER_SECOND / 10))
        for t in range(per):
            img = np.zeros((H, W, 4), np.uint8)
            img[...] = (*ck.GROUND, 255)
            # Back to front: whatever stands higher up is drawn first.
            scene = [(at[1], "beetle", name, at) for name, at in targets] + [(me[1], "raptor", facing, me)]
            for _, who, fa, at in sorted(scene, key=lambda s: s[0]):
                if who == "beetle":
                    f, ax, ay = bb[(BACK[fa], "stand", 0)]
                    stamp(img, f, at, (int(ax), int(ay)))
                else:
                    an, i = ("attack", int(t * 10 / TICKS_PER_SECOND)) if t < attack_ticks else ("stand", 0)
                    f, ax, ay = by[(fa, an, i)]
                    stamp(img, tint(f, r["masks"][id(f)] == 1, team[1], "raptor"), at, (int(ax), int(ay)))
            begin = (int(round(me[0] + dx)), int(round(me[1] + dy - lift)))
            hit = (it[0], it[1] - height)
            s = t - launch
            path = line(begin, hit)
            steep = abs(hit[1] - begin[1]) > abs(hit[0] - begin[0])
            if 0 <= s < hold:
                col, mid = shots[s % 2]
                lay(img, path, tint(col, ck.team_mask(col), team[1], "beam"), steep, mid)
                sp, pt = hits[s % 2]
                stamp(img, tint(sp, ck.team_mask(sp), team[1], "beam"), hit, pt)
            elif hold <= s < hold + fade:
                col, mid = shots[2]
                lay(img, path, tint(col, ck.team_mask(col), team[1], "beam"), steep, mid)
            im = Image.fromarray(img, "RGBA").convert("RGB").resize((W * k, H * k), Image.NEAREST)
            ImageDraw.Draw(im).text((6, 4), f"facing {facing}, {team[0]}", fill=(255, 255, 255), font=font)
            frames.append(im)
    p = HERE / "previews" / "raptor_beam_facings.gif"
    ck.save_gif(frames, p, 40)
    print(p, frames[0].size, len(frames), "ticks")
    return p


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    {"mock": mock, "facings": facings}.get(cmd, lambda: print(__doc__))()
