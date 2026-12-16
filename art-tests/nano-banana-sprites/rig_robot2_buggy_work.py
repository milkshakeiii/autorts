#!/usr/bin/env python3
"""The 2x2 robot's buggy form welding in front of itself, from one 3D rig, so every facing reaches the same way.

Henry, of the welding drawn from text (anim_robot2.py, clips/buggy_work), where a small arm unfolds from the buggy's
side to the ground beside it: "unfortunately I think we need it to reach in front of the buggy in order to make sense".

So the weld is posed once (Claude's numbers), as the head-punch was (rig_robot2_buggy_melee.py): the buggy is
rig_robot2.py's, its last frame, pinned to the buggy pictures, and stays still. A small arm of three joints (weld_root,
weld_elbow, weld_torch) folds out of its nose, between the front wheels: the elbow rises forward and the torch's tip
comes down onto the ground AHEAD px (3D) beyond the front axle, holds there while it welds, and folds back. On the
picture the arm moves along the buggy's own line, from the middle of its back axle to the middle of its front one,
since the rig's camera has the diagonal facings' forward some 16 degrees off the pictures' line, and as far along it
as the picture's own scale says (its axles' distance apart over the rig's, 54 px): the camera, fitted to the walking
pictures, foreshortens forward to 0.5 px a 3D px facing north and north-east, where the buggy picture's axles say 0.85
(Claude's measure), and so put the torch among the front wheels. Heights go straight up the picture, as the camera
projects them.

    python rig_robot2_buggy_work.py sheet   # previews/robot2_rig_buggy_work.png: the stick figures, still
    python rig_robot2_buggy_work.py gif     # previews/robot2_rig_buggy_work.gif: moving, over the buggy picture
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
OUT = A.R.TURNS / "rig_buggy_work"
DIRS5 = W.DIRS5
FRAMES = 8
C = W.C
ARM = ("weld_root", "weld_elbow", "weld_torch")
PARENT = dict(W.PARENT)
PARENT.update({"weld_root": "neck", "weld_elbow": "weld_root", "weld_torch": "weld_elbow"})
# The arm in 3D, (u forward, h up), on the buggy's middle line (Claude's numbers). The buggy's front axle is at u 30,
# h 9 (rig_robot2.skeleton(7)), its feet, lying forward, at u 30, h 13, which is its nose.
AXLE = (30.0, 9.0)
BACK_U = -24.0  # the back axle's u
AHEAD = 24.0  # how far beyond the front axle the torch's tip touches the ground
ROOT = (33.0, 13.0)
FOLDED = {"weld_elbow": (27.0, 15.0), "weld_torch": (31.0, 12.0)}  # tucked into the nose
OUT_POSE = {"weld_elbow": (44.0, 26.0), "weld_torch": (AXLE[0] + AHEAD, 0.0)}
# How far out the arm is, frame by frame (Claude's numbers): half out, on the ground for four frames, a little jiggle
# of the torch as it welds, half back, folded.
FRAC = [0, .5, 1, 1, 1, 1, .5, 0]
JIGGLE = [0, 0, 0, 1.5, -1.0, 1.0, 0, 0]  # 3D px forward and back at the tip while it welds
# The torch reaches past the transforms' canvas facing south and south-east (off the bottom) and comes within 7 px of
# its right edge facing east, so there the picture and the rig are drawn SHIFT px (x, y) further left and up, as the
# head-punch's were raised (LIFT); the clips move them back.
SHIFT = {"south": (0, 18), "south-east": (8, 14), "east": (10, 0), "north-east": (6, 0)}


def arm3d(k: int) -> dict[str, tuple[float, float]]:
    """The arm's joints at frame k, (u, h)."""
    f = FRAC[k]
    out = {"weld_root": ROOT}
    for n in ("weld_elbow", "weld_torch"):
        (u0, h0), (u1, h1) = FOLDED[n], OUT_POSE[n]
        out[n] = (u0 + (u1 - u0) * f + (JIGGLE[k] if n == "weld_torch" else 0), h0 + (h1 - h0) * f)
    return out


def skeleton(k: int) -> dict[str, tuple[str | None, float, float, float]]:
    """The buggy in 3D at frame k, with the arm: name -> (parent, u, v, h)."""
    sk = {n: (PARENT[n], *v[1:]) for n, v in W.skeleton(FRAMES - 1).items()}
    for n, (u, h) in arm3d(k).items():
        sk[n] = (PARENT[n], u, 0.0, h)
    return {n: sk[n] for n in PARENT}


def group(n: str) -> str:
    return "body" if n in W.BODY_KEYS or n in ARM else W.group(n)


def side(d: str, n: str) -> str:
    return "mid" if group(n) == "body" else W.side(d, n)


def offsets(d: str) -> dict[str, tuple[float, float]]:
    """Each joint's offset from the rig: pinned joint minus projected joint, on the buggy picture."""
    proj = {n: (x, y) for n, (x, y, _) in R.project(d, skeleton(0), W.camera(d)).items()}
    pinned = W._pinned(proj, W.pins(d, "wh"))
    return {n: (pinned[n][0] - proj[n][0], pinned[n][1] - proj[n][1]) for n in proj}


def axes(d: str) -> tuple[tuple[float, float], tuple[float, float], float, float]:
    """On the picture: the front axle's middle, the buggy's line (back axle to front, a unit vector), px per 3D px
    forward (the picture's: its axles' distance apart over the rig's), and px per 3D px up (the camera's)."""
    pn = W.pins(d, "wh")
    mid = lambda a, b: ((pn[a][0] + pn[b][0]) / 2, (pn[a][1] + pn[b][1]) / 2)
    back, front = mid("left_leg_wheel", "right_leg_wheel"), mid("left_arm_wheel", "right_arm_wheel")
    n = math.dist(back, front)
    cam = W.camera(d)
    p = R.project(d, {"o": (None, 0.0, 0.0, 0.0), "h": (None, 0.0, 0.0, 1.0)}, cam)
    per_u = n / (AXLE[0] - BACK_U)
    per_h = p["o"][1] - p["h"][1]
    return front, ((front[0] - back[0]) / n, (front[1] - back[1]) / n), per_u, per_h


def frame2d(d: str, k: int, off: dict | None = None) -> dict[str, tuple[float, float]]:
    """Each joint on the picture at frame k: the buggy's where it's pinned, the arm from the front axle's middle along
    the buggy's line and straight up the picture for height."""
    off = off or offsets(d)
    pts = {n: (x + off[n][0], y + off[n][1]) for n, (x, y, _) in R.project(d, skeleton(k), W.camera(d)).items()}
    (ax, ay), (ux, uy), per_u, per_h = axes(d)
    for n, (u, h) in arm3d(k).items():
        a, b = (u - AXLE[0]) * per_u, (h - AXLE[1]) * per_h
        pts[n] = (ax + ux * a, ay + uy * a - b)
    sx, sy = SHIFT.get(d, (0, 0))
    return {n: (x - sx, y - sy) for n, (x, y) in pts.items()}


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
    """The stick figure, as rig_robot2.draw: body red with yellow joints (the bone from the neck to the arm's root in
    the nose too), the welding arm orange with the torch's tip white; near limbs blue, far green, beside the body white; the back wheels' rims round their hubs, the front tyres
    ringed."""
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
                c = (255, 140, 0) if n in ARM[1:] else (230, 40, 40) if group(n) == "body" else col[side(d, n)]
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
            r = 5 if n == "weld_torch" else 3 + zz
            fill = (255, 255, 255) if n == "weld_torch" else (255, 220, 0) if group(n) == "body" \
                else col[side(d, n)]
            dr.ellipse((x - r, y - r, x + r, y + r), fill=fill, outline=(0, 0, 0))
    return bg


LEGEND = ("Red/yellow: the body. Orange: the welding arm, its torch's tip white. Blue: the near arm and leg. Green: the "
          "far. White: beside the body. The back wheels' rims round their hubs; the front tyres are rings.")


def picture(d: str) -> Image.Image:
    """The buggy picture on the transforms' canvas, moved SHIFT px left and up."""
    sx, sy = SHIFT.get(d, (0, 0))
    im = Image.new("RGBA", (C, C), (0, 0, 0, 0))
    im.paste(W.picture(d, "wh"), (-sx, -sy))
    return im


def report(d: str) -> str:
    off = offsets(d)
    at = [frame2d(d, k, off) for k in range(FRAMES)]
    tip = [tuple(round(v) for v in f["weld_torch"]) for f in at]
    (ax, ay), u, per_u, per_h = axes(d)
    sx, sy = SHIFT.get(d, (0, 0))
    bb = picture(d).getbbox()
    return (f"{d}: torch tip {tip}, picture {bb}, front axle middle ({ax - sx:.0f}, {ay - sy:.0f}), line "
            f"({u[0]:.2f}, {u[1]:.2f}), px per 3D px forward {per_u:.2f}, up {per_h:.2f}")


def sheet(scale: int = 2) -> Path:
    """The stick figures, still: frames 1 and 8 over the buggy picture, 2 to 7 over it faint."""
    font = ImageFont.truetype("arial.ttf", 20)
    rows = []
    for d in DIRS5:
        off = offsets(d)
        faint = W.faint(picture(d), 0.35)
        rows.append([draw(picture(d) if k in (0, FRAMES - 1) else faint, d, keypoints(d, k, off), scale)
                     for k in range(FRAMES)])
        print(report(d))
    w, h = rows[0][0].size
    top = 64
    out = Image.new("RGBA", (w * FRAMES, top + h * len(rows)), (30, 30, 30, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 8), "2x2 robot, buggy form, work (it welds on the ground in front of it), the rig: frames 1 and 8 over "
            "the buggy picture, 2-7 over it faint.", fill="white", font=font)
    dr.text((10, 34), LEGEND, fill="white", font=font)
    for i, row in enumerate(rows):
        for k, im in enumerate(row):
            out.alpha_composite(im, (k * w, top + i * h))
        dr.text((8, top + i * h + 4), DIRS5[i], fill="yellow", font=font)
    p = HERE / "previews" / "robot2_rig_buggy_work.png"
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
        dr.text((6, 4), "2x2 robot, buggy form, work: an arm (orange) folds out of its nose and welds on the ground in "
                "front of it, the rig over the buggy picture, 10 fps", fill="white", font=font)
        for i, d in enumerate(DIRS5):
            x0, y0 = i * w, 26
            dr.text((x0 + 4, y0 + 2), d, fill=(200, 200, 160), font=font)
            im.paste(cells[d][t].convert("RGB"), (x0, y0 + 22))
        out.append(im)
    p = HERE / "previews" / "robot2_rig_buggy_work.gif"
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
