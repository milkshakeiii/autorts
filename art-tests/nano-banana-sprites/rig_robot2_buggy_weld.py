#!/usr/bin/env python3
"""The 2x2 robot's buggy form welding with its head, from one 3D rig, so every facing welds the same way.

Henry, of the welding arm drawn from rig_robot2_buggy_work.py (an arm out of the buggy's side, round its front wheel, to
the ground in front): "weird ghost pole pasted on, doesn't work. hmm.. I'm not sure, what should we do here?". Of
Claude's options he picked "Weld with its head": PixelLab drew the head on its pole well for the melee
(rig_robot2_buggy_melee.py, passed), the head being in the first picture, where the arm was not.

So the weld is the head-punch's rig with another path (Claude's numbers): the buggy stays still, and the head goes out
on its pole, slowly, dips down to the ground in front of the nose, holds there while it welds (the spark is the
action text's), and comes back. Its path is posed in 3D, (u forward, h up) on the buggy's middle line, from where the
head sits (u 6, h 28) to the ground ahead of the front axle (u 30), and put on the picture by the picture's own axes
from the front axle's middle (rig_robot2_buggy_work.axes: forward as its axles say, up as the camera projects height).
The head's pin is not quite where those axes put it at rest (Claude's measure: 2 to 5 px off, and 13 px low facing
north, which put the head among the front wheels there), so the head starts at its pin and the gap closes as it goes
out, gone by the ground. The pole's two joints are spread evenly between the neck and the head, as the punch's.

    python rig_robot2_buggy_weld.py sheet   # previews/robot2_rig_buggy_weld.png: the stick figures, still
    python rig_robot2_buggy_weld.py gif     # previews/robot2_rig_buggy_weld.gif: moving, over the buggy picture
"""
from __future__ import annotations

import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

import anim_robot2 as A
import rig3d as R
import rig_robot2 as W
import rig_robot2_buggy_melee as M
import rig_robot2_buggy_work as WK

HERE = Path(__file__).resolve().parent
OUT = A.R.TURNS / "rig_buggy_weld"
DIRS5 = W.DIRS5
FRAMES = 8
C = W.C
POLE = M.POLE
PARENT = M.PARENT
HEAD0 = (6.0, 28.0)  # where the head sits, (u, h), rig_robot2.skeleton(7)
# The head's path, frame by frame (Claude's numbers): half out at its own height; out and dipping; on the ground in
# front of the nose (its middle 5 px up, about its own radius) for three frames, nudging as it welds; half back and
# rising; home.
PATH = [HEAD0, (20.0, 28.0), (34.0, 17.0), (42.0, 5.0), (43.5, 5.0), (42.0, 5.0), (22.0, 24.0), HEAD0]
# Moves of the picture and the rig, left and up, so the head and its spark stay well inside the transforms' canvas
# (Claude's numbers, from report(): unmoved, the head comes within 7 px of the bottom facing south, 13 facing
# south-east, 19 of the right edge facing east); the clips move them back.
SHIFT = {"south": (0, 14), "south-east": (6, 10), "east": (8, 0)}


def skeleton(k: int) -> dict[str, tuple[str | None, float, float, float]]:
    """The buggy in 3D at frame k: the head on PATH, the pole's joints between the neck and it."""
    sk = {n: (PARENT[n], *v[1:]) for n, v in W.skeleton(FRAMES - 1).items()}
    u, h = PATH[k]
    sk["head"] = (PARENT["head"], u, 0.0, h)
    _, nu, nv, nh = sk["neck"]
    for i, n in enumerate(POLE, 1):
        t = i / 3
        sk[n] = (PARENT[n], nu + (u - nu) * t, nv, nh + (h - nh) * t)
    return {n: sk[n] for n in PARENT}


def offsets(d: str) -> dict[str, tuple[float, float]]:
    proj = {n: (x, y) for n, (x, y, _) in R.project(d, skeleton(0), W.camera(d)).items()}
    pinned = W._pinned(proj, W.pins(d, "wh"))
    return {n: (pinned[n][0] - proj[n][0], pinned[n][1] - proj[n][1]) for n in proj}


def frame2d(d: str, k: int, off: dict | None = None) -> dict[str, tuple[float, float]]:
    """Each joint on the picture at frame k: the buggy's where it's pinned, the head from its pin by the picture's
    axes, the pole's joints spread evenly between the neck and the head."""
    off = off or offsets(d)
    pts = {n: (x + off[n][0], y + off[n][1]) for n, (x, y, _) in R.project(d, skeleton(k), W.camera(d)).items()}
    (ax, ay), (fx, fy), _, per_h = WK.axes(d)
    at = lambda u, h: (ax + fx * (u - WK.FRONT[0]), ay + fy * (u - WK.FRONT[0]) - (h - WK.FRONT[1]) * per_h)
    pin, rest = W.pins(d, "wh")["head"], at(*HEAD0)
    u, h = PATH[k]
    w = 1 - min(max((u - HEAD0[0]) / (PATH[3][0] - HEAD0[0]), 0), 1)  # the pin's gap, closing as the head goes out
    x, y = at(u, h)
    pts["head"] = (x + (pin[0] - rest[0]) * w, y + (pin[1] - rest[1]) * w)
    (nx, ny), (hx, hy) = pts["neck"], pts["head"]
    for i, n in enumerate(POLE, 1):
        pts[n] = (nx + (hx - nx) * i / 3, ny + (hy - ny) * i / 3)
    sx, sy = SHIFT.get(d, (0, 0))
    return {n: (x - sx, y - sy) for n, (x, y) in pts.items()}


def rig(d: str) -> list[dict]:
    return M.rig(d)


def keypoints(d: str, k: int, off: dict | None = None) -> list[dict]:
    pts = frame2d(d, k, off)
    z_of = {"near": 2, "mid": 1, "far": 0}
    a = math.radians(R.ANGLE[d] + W.camera(d)["turn"])
    fy, ly = math.sin(a), math.cos(a)
    sk = skeleton(k)
    return [{"x": round(min(max(x / C, 0), 1), 4), "y": round(min(max(y / C, 0), 1), 4), "label": n,
             "z_index": z_of[M.side(d, n)],
             "depth": round(min(max(128 - 2.0 * (sk[n][1] * fy + sk[n][2] * ly), 0), 255), 1)}
            for n, (x, y) in pts.items()]


def picture(d: str) -> Image.Image:
    """The buggy picture on the transforms' canvas, moved SHIFT px left and up."""
    sx, sy = SHIFT.get(d, (0, 0))
    im = Image.new("RGBA", (C, C), (0, 0, 0, 0))
    im.paste(W.picture(d, "wh"), (-sx, -sy))
    return im


def report(d: str) -> str:
    off = offsets(d)
    at = [frame2d(d, k, off) for k in range(FRAMES)]
    head = [tuple(round(v) for v in f["head"]) for f in at]
    return f"{d}: head {head}, picture {picture(d).getbbox()}"


def sheet(scale: int = 2) -> Path:
    """The stick figures, still: frames 1 and 8 over the buggy picture, 2 to 7 over it faint."""
    font = ImageFont.truetype("arial.ttf", 20)
    rows = []
    for d in DIRS5:
        off = offsets(d)
        faint = W.faint(picture(d), 0.35)
        rows.append([M.draw(picture(d) if k in (0, FRAMES - 1) else faint, d, keypoints(d, k, off), scale)
                     for k in range(FRAMES)])
        print(report(d))
    w, h = rows[0][0].size
    top = 64
    out = Image.new("RGBA", (w * FRAMES, top + h * len(rows)), (30, 30, 30, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 8), "2x2 robot, buggy form, work (it welds with its head on the ground in front of it), the rig: "
            "frames 1 and 8 over the buggy picture, 2-7 over it faint.", fill="white", font=font)
    dr.text((10, 34), M.LEGEND, fill="white", font=font)
    for i, row in enumerate(rows):
        for k, im in enumerate(row):
            out.alpha_composite(im, (k * w, top + i * h))
        dr.text((8, top + i * h + 4), DIRS5[i], fill="yellow", font=font)
    p = HERE / "previews" / "robot2_rig_buggy_weld.png"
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
        fr = [M.draw(faint, d, keypoints(d, k, off), scale) for k in range(FRAMES)]
        cells[d] = [fr[0]] * hold + fr[1:] + [fr[-1]] * hold
    w, h = next(iter(cells.values()))[0].size
    out = []
    for t in range(len(cells["south"])):
        im = Image.new("RGB", (len(DIRS5) * w, h + 22 + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((6, 4), "2x2 robot, buggy form, work: its head goes out on its pole (orange) and welds on the ground in "
                "front of it, the rig over the buggy picture, 10 fps", fill="white", font=font)
        for i, d in enumerate(DIRS5):
            x0, y0 = i * w, 26
            dr.text((x0 + 4, y0 + 2), d, fill=(200, 200, 160), font=font)
            im.paste(cells[d][t].convert("RGB"), (x0, y0 + 22))
        out.append(im)
    p = HERE / "previews" / "robot2_rig_buggy_weld.gif"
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
