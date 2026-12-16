#!/usr/bin/env python3
"""The 2x2 robot's buggy form punching with its head on a pole, from one 3D rig, so every facing punches the same way.

Henry, of the head-punch drawn from text (anim_robot2.py, clips/buggy_melee): "have it be on a pole rather than a spring
and let's have it be faster and fix the hallucinations. might need to rig." As drawn, facing south the head shot off at
45 degrees, facing north-east toward south-east, and facing north a second ball shot out the back.

So the punch is posed once in 3D (Claude's numbers): the buggy is rig_robot2.py's, its last frame, pinned to the buggy
pictures; it stays still and only its head moves, straight forward at its own height, on a pole from where it sits
(pole_1 and pole_2, two joints spread along the pole). It shoots out fast, most of the way in one frame, hits, holds,
and pulls back in two. On the picture the head moves along the buggy's own line, from the middle of its back axle to
the middle of its front one (its pins), to PAST px beyond the front axle: the rig's camera, fitted to the walking
pictures, has the diagonal facings' forward some 16 degrees off the buggy pictures' line.

    python rig_robot2_buggy_melee.py sheet   # previews/robot2_rig_buggy_melee.png: the stick figures, still
    python rig_robot2_buggy_melee.py gif     # previews/robot2_rig_buggy_melee.gif: moving, over the buggy picture
"""
from __future__ import annotations

import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

import anim_robot2 as A
import rig3d as R
import rig_robot2 as W

HERE = Path(__file__).resolve().parent
OUT = A.R.TURNS / "rig_buggy_melee"
DIRS5 = W.DIRS5
FRAMES = 8
C = W.C
POLE = ("pole_1", "pole_2")
PARENT = dict(W.PARENT)
PARENT.update({"pole_1": "neck", "pole_2": "pole_1", "head": "pole_2"})
# How far out the head is, frame by frame, of its full reach (Claude's numbers): three quarters out in one frame, all
# the way the next, where it hits, a little back as it holds, then half and an eighth, sitting for the last two.
FRAC = [0, .75, 1, .95, .5, .12, 0, 0]
PAST = 16  # px on the picture the head's middle reaches beyond the middle of the front axle
REACH = 50  # px in 3D at full reach, for the joints' depth
# Facing south the head comes down the picture toward the viewer, off the bottom of the transforms' canvas, so the
# picture and the rig are drawn LIFT px higher (as rig_robot2_work.py's).
LIFT = {"south": 14}


def group(n: str) -> str:
    return "body" if n in W.BODY_KEYS or n in POLE else W.group(n)


def side(d: str, n: str) -> str:
    return "mid" if group(n) == "body" else W.side(d, n)


def skeleton(k: int) -> dict[str, tuple[str | None, float, float, float]]:
    """The buggy in 3D at frame k: name -> (parent, u, v, h); the head REACH[k] px forward, the pole between."""
    sk = {n: (PARENT[n], *v[1:]) for n, v in W.skeleton(FRAMES - 1).items()}
    _, u, v, h = sk["head"]
    sk["head"] = (PARENT["head"], u + REACH * FRAC[k], v, h)
    _, nu, nv, nh = sk["neck"]
    for i, n in enumerate(POLE, 1):
        t = i / 3
        sk[n] = (PARENT[n], nu + (u + REACH * FRAC[k] - nu) * t, nv, nh + (h - nh) * t)
    return sk


def offsets(d: str) -> dict[str, tuple[float, float]]:
    """Each joint's offset from the rig: pinned joint minus projected joint, on the buggy picture."""
    proj = {n: (x, y) for n, (x, y, _) in R.project(d, skeleton(0), W.camera(d)).items()}
    pinned = W._pinned(proj, W.pins(d, "wh"))
    return {n: (pinned[n][0] - proj[n][0], pinned[n][1] - proj[n][1]) for n in proj}


def line(d: str) -> tuple[tuple[float, float], float]:
    """The buggy's line on its picture, back axle to front (a unit vector), and how far along it the head goes."""
    pn = W.pins(d, "wh")
    mid = lambda a, b: ((pn[a][0] + pn[b][0]) / 2, (pn[a][1] + pn[b][1]) / 2)
    back, front = mid("left_leg_wheel", "right_leg_wheel"), mid("left_arm_wheel", "right_arm_wheel")
    n = math.dist(back, front)
    u = ((front[0] - back[0]) / n, (front[1] - back[1]) / n)
    to_axle = (front[0] - pn["head"][0]) * u[0] + (front[1] - pn["head"][1]) * u[1]
    return u, to_axle + PAST


def frame2d(d: str, k: int, off: dict | None = None) -> dict[str, tuple[float, float]]:
    """Each joint on the picture at frame k; the head out along the buggy's line, the pole's joints spread evenly
    between the neck and the head."""
    off = off or offsets(d)
    pts = {n: (x + off[n][0], y + off[n][1]) for n, (x, y, _) in R.project(d, skeleton(k), W.camera(d)).items()}
    (ux, uy), full = line(d)
    hx0, hy0 = W.pins(d, "wh")["head"]
    pts["head"] = (hx0 + ux * full * FRAC[k], hy0 + uy * full * FRAC[k])
    (nx, ny), (hx, hy) = pts["neck"], pts["head"]
    for i, n in enumerate(POLE, 1):
        pts[n] = (nx + (hx - nx) * i / 3, ny + (hy - ny) * i / 3)
    lift = LIFT.get(d, 0)
    return {n: (x, y - lift) for n, (x, y) in pts.items()}


def rig(d: str) -> list[dict]:
    return [{"name": n, "parent": p, "side": side(d, n)} for n, p in PARENT.items()]


def keypoints(d: str, k: int, off: dict | None = None) -> list[dict]:
    pts = frame2d(d, k, off)
    z_of = {"near": 2, "mid": 1, "far": 0}
    a = math.radians(R.ANGLE[d] + W.camera(d)["turn"])
    fy, ly = math.sin(a), math.cos(a)
    sk = skeleton(k)
    return [{"x": round(min(max(x / C, 0), 1), 4), "y": round(min(max(y / C, 0), 1), 4), "label": n,
             "z_index": z_of[side(d, n)],
             "depth": round(min(max(128 - 2.0 * (sk[n][1] * fy + sk[n][2] * ly), 0), 255), 1)}
            for n, (x, y) in pts.items()]


def draw(im: Image.Image | None, d: str, kps: list[dict], scale: int = 3) -> Image.Image:
    """The stick figure, as rig_robot2.draw: body red with yellow joints, the pole orange; near limbs blue, far green,
    beside the body white; the back wheels' rims round their hubs, the front tyres ringed."""
    bg = Image.new("RGBA", (C * scale, C * scale), (150, 125, 90, 255))
    if im is not None:
        bg.alpha_composite(im.resize(bg.size, Image.NEAREST))
    dr = ImageDraw.Draw(bg)
    at = {q["label"]: (q["x"] * C * scale, q["y"] * C * scale, q["z_index"]) for q in kps}
    col = {"near": (30, 140, 255), "mid": (235, 235, 235), "far": (40, 200, 60)}
    for z in (0, 1, 2):
        for n, p in PARENT.items():
            if p and at[n][2] == z:
                (x0, y0, _), (x1, y1, _) = at[p], at[n]
                c = (255, 140, 0) if n in POLE or n == "head" else (230, 40, 40) if group(n) == "body" \
                    else col[side(d, n)]
                dr.line([(x0, y0), (x1, y1)], fill=c, width=3)
        for s in W.SIDES:
            hub = f"{s}_leg_wheel"
            if at[hub][2] == z:
                (tx, ty, _), (fx, fy, _), (cx, cy, _) = at[f"{hub}_top"], at[f"{hub}_front"], at[hub]
                loop = [(cx + (fx - cx) * math.cos(t) + (tx - cx) * math.sin(t),
                         cy + (fy - cy) * math.cos(t) + (ty - cy) * math.sin(t))
                        for t in (i * math.pi / 12 for i in range(24))]
                dr.line(loop + loop[:1], fill=(20, 20, 20), width=4)
                dr.line(loop + loop[:1], fill=col[side(d, hub)], width=2)
        for n, (x, y, zz) in at.items():
            if zz != z:
                continue
            if n.endswith("arm_wheel"):
                r = 3 * scale
                dr.ellipse((x - r, y - r, x + r, y + r), outline=(0, 0, 0), width=3)
                dr.ellipse((x - r + 3, y - r + 3, x + r - 3, y + r - 3), outline=col[side(d, n)], width=2)
            r = 5 if n == "head" else 3 + zz
            fill = (255, 220, 0) if group(n) == "body" else col[side(d, n)]
            dr.ellipse((x - r, y - r, x + r, y + r), fill=fill, outline=(0, 0, 0))
    return bg


LEGEND = ("Red/yellow: the body. Orange: the pole and the head on it. Blue: the near arm and leg. Green: the far. "
          "White: beside the body. The back wheels' rims round their hubs; the front tyres are rings.")


def picture(d: str) -> Image.Image:
    """The buggy picture on the transforms' canvas, LIFT px higher facing south."""
    im = Image.new("RGBA", (C, C), (0, 0, 0, 0))
    im.paste(W.picture(d, "wh"), (0, -LIFT.get(d, 0)))
    return im


def head_moves(d: str) -> list[float]:
    """How far the head moves on the picture, frame to frame, px."""
    off = offsets(d)
    at = [frame2d(d, k, off)["head"] for k in range(FRAMES)]
    return [round(math.dist(a, b), 1) for a, b in zip(at, at[1:])]


def sheet(scale: int = 2) -> Path:
    """The stick figures, still: frames 1 and 8 over the buggy picture, 2 to 7 over it faint."""
    font = ImageFont.truetype("arial.ttf", 20)
    rows = []
    for d in DIRS5:
        off = offsets(d)
        faint = W.faint(picture(d), 0.35)
        rows.append([draw(picture(d) if k in (0, FRAMES - 1) else faint, d, keypoints(d, k, off), scale)
                     for k in range(FRAMES)])
        print(d, "head moves", head_moves(d), "head at full reach", tuple(round(v) for v in frame2d(d, 2, off)["head"]),
              "line", tuple(round(v, 2) for v in line(d)[0]), "reach", round(line(d)[1], 1))
    w, h = rows[0][0].size
    top = 64
    out = Image.new("RGBA", (w * FRAMES, top + h * len(rows)), (30, 30, 30, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 8), "2x2 robot, buggy form, melee (its head punches forward on a pole), the rig: frames 1 and 8 over the "
            "buggy picture, 2-7 over it faint.", fill="white", font=font)
    dr.text((10, 34), LEGEND, fill="white", font=font)
    for i, row in enumerate(rows):
        for k, im in enumerate(row):
            out.alpha_composite(im, (k * w, top + i * h))
        dr.text((8, top + i * h + 4), DIRS5[i], fill="yellow", font=font)
    p = HERE / "previews" / "robot2_rig_buggy_melee.png"
    out.save(p)
    print(p, out.size)
    return p


def gif(scale: int = 2, hold: int = 4) -> Path:
    """The stick figures moving in the five drawn facings over the buggy picture, faint, at 10 fps as the attacks play;
    the west side will be the east side's drawings mirrored, so it isn't shown."""
    import check as ck
    font = ImageFont.truetype("arial.ttf", 16)
    cells = {}
    for d in DIRS5:
        off = offsets(d)
        faint = W.faint(picture(d), 0.5)
        fr = [draw(faint, d, keypoints(d, k, off), scale) for k in range(FRAMES)]
        cells[d] = [fr[0]] * hold + fr[1:] + [fr[-1]] * hold
    w, h = next(iter(cells.values()))[0].size
    out = []
    for t in range(len(cells["south"])):
        im = Image.new("RGB", (len(DIRS5) * w, h + 22 + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((6, 4), "2x2 robot, buggy form, melee: its head punches forward on a pole (orange), the rig over the "
                "buggy picture, 10 fps", fill="white", font=font)
        for i, d in enumerate(DIRS5):
            x0, y0 = i * w, 26
            dr.text((x0 + 4, y0 + 2), d, fill=(200, 200, 160), font=font)
            im.paste(cells[d][t].convert("RGB"), (x0, y0 + 22))
        out.append(im)
    p = HERE / "previews" / "robot2_rig_buggy_melee.gif"
    ck.save_gif(out, p, 100)
    print(p, out[0].size, len(out), "frames")
    return p


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "sheet":
        sheet()
    elif cmd == "gif":
        gif()
    else:
        raise SystemExit(__doc__)
