#!/usr/bin/env python3
"""The 2x2 robot's walk-to-buggy transform, from one 3D rig, so every facing moves the same way.

Dropped. Henry: "i'm thinking we'll want a procedural pixel-effect transformation from any unit into any other unit,
which will look like a special effect of course not an animation. since this animated transformation isn't working,
let's stick to ground-to-flying being our only type of special transformation (since it covers jumping too). that will
mean we don't need walk-to-buggy". Kept as a record, and as a pattern for rigging a move between two pictures.

Henry, of the first walk-to-buggy (PixMiniMax, facing south-east): "alright fine we'll call it poetic license. based
on the generation though it looks like it won't consistently choose that movement to transform, so I guess we'll have
to rig it, otherwise it will choose a different transformation for each direction."

So the first draw's moves are posed once in 3D (Claude's reading of its frames): it crouches; its legs fold back and
it sits down onto its leg tyres as they become the big back wheels; it raises both arms overhead, the forearm tyres
up high; then it swings its arms down and forward until the forearm tyres stand as the small front wheels, and its
body tips forward and settles low between the wheels, the chest the buggy's back deck and the head in front of it.
This follows design/rigging.md's "A move between two pictures": each end is pinned to its picture (the walking
picture's joints and the buggy's, read off by eye), and between them each part's offset from the rig blends with that
part's own motion. The pictures sit on anim_robot2.py's transform canvas, both ends where anim_robot2.ends puts them.

    python rig_robot2.py fit       # each facing's camera, fitted to the walking picture's pins: raw/.../rig/fit.json
    python rig_robot2.py sheet     # previews/robot2_rig_to_buggy.png: the stick figures, still, five facings
    python rig_robot2.py gif       # previews/robot2_rig_to_buggy.gif: moving, eight facings, over both pictures
    python rig_robot2.py draw DIR..   # PixelLab draws the 8 frames per facing from the rig (3 generations each)
    python rig_robot2.py bridge DIR.. # PixMiniMax settles it onto the buggy picture (1 each)
    python rig_robot2.py drawn_gif    # previews/robot2_to_buggy_rig.gif: the drawn transform, eight facings
"""
from __future__ import annotations

import json
import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

import anim_robot2 as A
import rig3d as R

HERE = Path(__file__).resolve().parent
OUT = A.R.TURNS / "rig"
FIT = OUT / "fit.json"
DIRS5 = ("south", "south-east", "east", "north-east", "north")
SIDES = ("left", "right")
FRAMES = 8
SRC = 96  # the standing pictures' canvas, where the pins are read
C = A.TCANVAS

# Joints read off each picture by eye, on its 96 px canvas at 7x on a grid (Claude's reads). left and right are the
# robot's own. Henry: "towards the end, the legs should also slide forward and become the nose", so the buggy's hips,
# knees and feet are pinned along its nose, the panel ahead of the head between the front wheels.
PIN_WALK = {
    "south": {"head": (48, 17), "neck": (48, 23), "chest": (48, 31), "pelvis": (48, 49),
              "right_shoulder": (26, 26.7), "right_elbow": (24.6, 38.9), "right_hand": (22.4, 54.6),
              "right_arm_wheel": (14.6, 47.4), "left_shoulder": (70.3, 26.7), "left_elbow": (71.7, 38.9),
              "left_hand": (73.9, 54.6), "left_arm_wheel": (81, 47.4),
              "right_hip": (36.7, 49), "right_knee": (36.7, 63.1), "right_foot": (36.7, 78),
              "right_leg_wheel": (25.3, 71.7), "left_hip": (58.9, 49), "left_knee": (58.9, 63.1),
              "left_foot": (58.9, 78), "left_leg_wheel": (70.3, 71.7)},
    "south-east": {"head": (50, 17), "neck": (49.3, 23), "chest": (50, 31), "pelvis": (45.7, 47.4),
                   "right_shoulder": (28.6, 31), "right_elbow": (26, 44), "right_hand": (28, 60),
                   "right_arm_wheel": (16.5, 52.5), "left_shoulder": (65.7, 24.6), "left_elbow": (71.4, 38.9),
                   "left_hand": (75, 53), "left_arm_wheel": (74, 40),
                   "right_hip": (40, 50.3), "right_knee": (39, 63), "right_foot": (40.7, 81.7),
                   "right_leg_wheel": (27.9, 74.6), "left_hip": (55.7, 48.9), "left_knee": (57.9, 60.3),
                   "left_foot": (58.6, 76.7), "left_leg_wheel": (68.6, 67.4)},
    # Side on, the far arm and leg are hidden behind the body.
    "east": {"head": (51, 17.9), "neck": (48.9, 23.6), "chest": (53.1, 34.3), "pelvis": (48.9, 51.4),
             "right_shoulder": (42.4, 35.7), "right_elbow": (41.7, 48.9), "right_hand": (48.9, 62.9),
             "right_arm_wheel": (35.3, 58), "right_hip": (46, 53), "right_knee": (46, 68), "right_foot": (52, 83.5),
             "right_leg_wheel": (41, 78.6)},
    "north-east": {"head": (49.7, 13.1), "neck": (48.3, 18.9), "chest": (44, 30.3), "pelvis": (45.4, 47.4),
                   "right_shoulder": (64, 32.4), "right_elbow": (65.4, 44.6), "right_hand": (64.7, 54.6),
                   "right_arm_wheel": (74, 52.4), "left_shoulder": (28.3, 24.6), "left_elbow": (28.3, 36),
                   "left_hand": (29, 47.4), "left_arm_wheel": (21.9, 44.6),
                   "right_hip": (55.4, 50.3), "right_knee": (56.1, 64.6), "right_foot": (54, 80.3),
                   "right_leg_wheel": (63.3, 76.7), "left_hip": (38.3, 49.6), "left_knee": (38.3, 61.7),
                   "left_foot": (40.4, 77.4), "left_leg_wheel": (27.6, 69.6)},
    "north": {"head": (47.1, 13.1), "neck": (47.1, 19), "chest": (47.1, 31.7), "pelvis": (47.1, 50.3),
              "right_shoulder": (70.7, 26.7), "right_elbow": (70.7, 40.3), "right_hand": (72.9, 56),
              "right_arm_wheel": (78.6, 44.6), "left_shoulder": (25, 26.7), "left_elbow": (25, 40.3),
              "left_hand": (22.1, 56), "left_arm_wheel": (16.4, 44.6),
              "right_hip": (57.9, 51.7), "right_knee": (57.9, 61.7), "right_foot": (57.9, 78.1),
              "right_leg_wheel": (69.3, 71.7), "left_hip": (37.1, 51.7), "left_knee": (37.1, 61.7),
              "left_foot": (37.9, 78.1), "left_leg_wheel": (25.7, 71.7)},
}
PIN_WH = {
    "south": {"right_leg_wheel": (24, 39.1), "left_leg_wheel": (71.1, 39.1), "right_arm_wheel": (32.6, 73.4),
              "left_arm_wheel": (64, 73.4), "chest": (48.3, 34.9), "head": (48.3, 49.1), "neck": (48.3, 42),
              "pelvis": (48.3, 26.3), "right_shoulder": (32.6, 47), "left_shoulder": (64.7, 47),
              "right_elbow": (35.4, 62), "left_elbow": (61.1, 62), "right_hand": (37.6, 70.6),
              "left_hand": (59, 70.6),
             "right_hip": (42.5, 53), "right_knee": (42.5, 62), "right_foot": (42.5, 71), "left_hip": (54, 53), "left_knee": (54, 62), "left_foot": (54, 71)},
    "south-east": {"right_leg_wheel": (13.4, 53.4), "left_leg_wheel": (53.4, 27.7), "right_arm_wheel": (60.6, 74.9),
                   "left_arm_wheel": (83.4, 63.4), "chest": (42, 37.7), "head": (56.3, 47.7), "neck": (50, 43),
                   "pelvis": (30.6, 49), "right_shoulder": (33.7, 54.6), "left_shoulder": (62, 33.4),
                   "right_elbow": (47, 64), "left_elbow": (70, 50), "right_hand": (58, 71), "left_hand": (80, 61),
                  "right_hip": (59.4, 57), "right_knee": (66.4, 63), "right_foot": (73.4, 68), "left_hip": (62.6, 53), "left_knee": (69.6, 59), "left_foot": (76.6, 64)},
    "east": {"right_leg_wheel": (25.7, 62), "left_leg_wheel": (28.6, 34.9), "right_arm_wheel": (82.1, 62),
             "left_arm_wheel": (82.1, 42), "chest": (41.4, 37.7), "head": (60.7, 40.6), "neck": (52, 42),
             "pelvis": (32.9, 46.3), "right_shoulder": (45, 57.7), "right_elbow": (62, 61), "right_hand": (76, 60),
             "left_shoulder": (52.9, 33.4), "left_elbow": (65, 40), "left_hand": (78, 44),
            "right_hip": (64, 49), "right_knee": (75, 49), "right_foot": (86, 48.5), "left_hip": (64, 44.5), "left_knee": (75, 44.5), "left_foot": (85, 44)},
    "north-east": {"right_leg_wheel": (42.7, 67.7), "left_leg_wheel": (17.7, 44.9), "right_arm_wheel": (83.4, 46.3),
                   "left_arm_wheel": (63.4, 30.6), "chest": (40.6, 42), "head": (57.7, 35.6), "neck": (50, 38),
                   "pelvis": (29.1, 49.1), "right_shoulder": (53.4, 53.4), "right_elbow": (63.4, 52),
                   "right_hand": (72, 49.9), "left_shoulder": (50.6, 33.4), "left_elbow": (57.7, 32),
                   "left_hand": (64.9, 33.4),
                  "right_hip": (61.5, 41), "right_knee": (69.5, 39.5), "right_foot": (77.5, 38), "left_hip": (60.5, 37), "left_knee": (68.5, 35.5), "left_foot": (76.5, 34)},
    "north": {"right_leg_wheel": (67.4, 61.7), "left_leg_wheel": (18.9, 61.7), "right_arm_wheel": (58.9, 16),
              "left_arm_wheel": (26, 16), "chest": (43.1, 47.4), "head": (43.1, 36), "neck": (43.1, 42),
              "pelvis": (43.1, 60.3), "right_shoulder": (60.3, 38.9), "left_shoulder": (26, 38.9),
              "right_elbow": (57.1, 28.9), "left_elbow": (28.9, 28.9), "right_hand": (54.6, 20.3),
              "left_hand": (31.7, 20.3),
             "right_hip": (47, 29), "right_knee": (47, 21), "right_foot": (47, 14), "left_hip": (39, 29), "left_knee": (39, 21), "left_foot": (39, 14)},
}

# The joints, parents first: name -> parent.
PARENT = {"pelvis": None, "chest": "pelvis", "neck": "chest", "head": "neck"}
for s in SIDES:
    PARENT.update({f"{s}_shoulder": "chest", f"{s}_elbow": f"{s}_shoulder", f"{s}_hand": f"{s}_elbow",
                   f"{s}_arm_wheel": f"{s}_elbow", f"{s}_hip": "pelvis", f"{s}_knee": f"{s}_hip",
                   f"{s}_foot": f"{s}_knee", f"{s}_leg_wheel": f"{s}_knee"})
# The legs leave their tyres behind as they slide forward into the nose, so each back wheel hangs off the pelvis, as
# the buggy's back axle.
for s in SIDES:
    PARENT[f"{s}_leg_wheel"] = "pelvis"

# Henry, of the first rigged draw: "i liked the way in the original, the back wheels got big first and then the whole
# guy kind of balanced on top of them as they went backwards. can you put the wheels in the rig and have them grow
# first?" So each back wheel (the leg tyre) gets a rim: four joints round its hub, top, front, bottom and back, in the
# wheel's own upright plane, RIM px out, so the rig carries the wheel's size. The front wheels stay single joints.
RIM = ("top", "front", "bottom", "back")
for s in SIDES:
    PARENT.update({f"{s}_leg_wheel_{r}": f"{s}_leg_wheel" for r in RIM})

# The poses, frame by frame, in px: u forward, v to the robot's left, h up; the left side's (the right's is its
# mirror). Claude's numbers: standing measured off the south and east pictures, the buggy shaped to its pictures,
# between them the first draw's moves. Frame 0 stands, 1 crouches, 2 swings its arms up as its legs fold, 3 sits on
# its leg tyres with its arms overhead, 4 holds them there tipping forward, 5 swings them down and forward, 6 reaches
# the front wheels, 7 is the buggy.
BODY_KEYS = ("pelvis", "chest", "neck", "head")
LIMB_KEYS = ("shoulder", "elbow", "hand", "arm_wheel", "hip", "knee", "foot", "leg_wheel")
POSES_R1 = [  # the first rig's, which Henry passed and was drawn (raw/.../rig/<facing>)
    [(1, 40), (3, 62), (2, 74), (3, 82),
     (-2, 22, 68), (-3, 23.5, 52), (2, 25.5, 33), (-8, 32, 42), (0, 11, 40), (1, 11, 22), (4, 11, 2), (-6, 22, 11)],
    [(2, 33), (7, 55), (8, 66), (10, 74),
     (4, 22, 61), (5, 24, 46), (10, 25, 30), (-1, 31, 38), (1, 11, 33), (8, 12, 19), (4, 11, 2), (-2, 22, 9)],
    [(0, 28), (5, 50), (6, 61), (7, 69),
     (2, 22, 57), (2, 30, 66), (4, 33, 78), (-2, 36, 72), (-1, 11, 28), (6, 13, 16), (0, 12, 2), (-8, 23, 12)],
    [(-8, 24), (-6, 46), (-5, 57), (-4, 65),
     (-7, 21, 53), (-6, 26, 69), (-4, 24, 84), (-8, 30, 82), (-8, 11, 24), (-12, 17, 20), (-18, 18, 14),
     (-18, 23.5, 16)],
    [(-12, 23), (-8, 42), (-5, 53), (-3, 61),
     (-8, 20, 49), (-2, 26, 63), (4, 24, 76), (0, 30, 74), (-12, 11, 23), (-15, 17, 20), (-22, 19, 14),
     (-20, 23.5, 16)],
    [(-16, 22), (-11, 38), (-5, 40), (1, 38),
     (-6, 18, 33), (8, 20, 36), (20, 18, 26), (22, 22, 22), (-17, 10, 21), (-17, 16, 22), (-24, 18, 16),
     (-22, 23.5, 16)],
    [(-19, 22), (-12, 35), (-3, 31), (5, 29),
     (-4, 16, 25), (11, 15, 18), (25, 14, 11), (29, 16, 10), (-20, 10, 20), (-18, 18, 20), (-26, 20, 14),
     (-24, 23.5, 16)],
    [(-20, 22), (-12, 34), (-2, 30), (6, 28),
     (-4, 16, 24), (12, 15, 18), (26, 14, 10), (30, 16, 9), (-20, 10, 20), (-18, 18, 20), (-26, 20, 14),
     (-24, 23.5, 16)],
]
# The second (Claude's numbers, after Henry's note): frame 0 stands; 1 crouches as the back wheels start to grow; 2 the
# wheels are full size under its hips and it rises onto them, its legs folding to their hubs, its arms going up; 3 it
# balances on top of them, arms overhead; 4 and 5 the wheels roll back under it as it tips forward, its arms swinging
# forward and down; 5 to 7 its legs slide forward under it, out of their tyres, to lie side by side as the nose; 6 its
# arms reach the front wheels; 7 is the buggy.
POSES = [
    POSES_R1[0],
    [(1, 34), (6, 56), (7, 67), (9, 75),
     (3, 22, 62), (4, 24, 47), (8, 25, 31), (-2, 31, 39), (1, 11, 34), (6, 12, 20), (3, 12, 3), (-5, 22.5, 12)],
    [(-2, 36), (1, 58), (1, 69), (2, 77),
     (-1, 22, 64), (-1, 30, 74), (1, 32, 86), (-4, 36, 80), (-2, 11, 35), (-4, 17, 24), (-4, 20, 16),
     (-3, 23.5, 15.5)],
    [(-4, 36), (-2, 58), (-2, 69), (-1, 77),
     (-4, 21, 65), (-4, 26, 81), (-2, 24, 95), (-6, 30, 93), (-4, 11, 35), (-7, 17, 24), (-9, 20, 16),
     (-9, 23.5, 15.5)],
    [(-8, 33), (-3, 53), (-1, 63), (1, 71),
     (-5, 20, 59), (0, 26, 74), (5, 24, 87), (2, 30, 85), (-9, 11, 32), (-13, 17, 24), (-16, 20, 16),
     (-16, 23.5, 15.5)],
    [(-15, 28), (-8, 42), (-3, 44), (3, 42),
     (-5, 18, 37), (9, 20, 40), (21, 18, 30), (23, 22, 26), (-8, 8, 22), (0, 10, 19), (8, 10, 15),
     (-22, 23.5, 15.5)],
    [(-19, 23), (-12, 36), (-3, 32), (5, 30),
     (-4, 16, 26), (11, 15, 19), (25, 14, 11), (29, 16, 10), (5, 6, 18), (15, 6, 16), (25, 6, 14),
     (-24, 23.5, 15.5)],
    [(-20, 22), (-12, 34), (-2, 30), (6, 28),
     (-4, 16, 24), (12, 15, 18), (26, 14, 10), (30, 16, 9), (10, 5, 16), (20, 5, 15), (30, 5, 13),
     (-24, 23.5, 15.5)],
]
# The back wheels' radius, frame by frame: the walking picture's leg tyre to the buggy's back wheel (Claude's
# numbers, sized by eye to the tyres in the east pictures).
RIM_R = [8.5, 12.0, 15.5, 15.5, 15.5, 15.5, 15.5, 15.5]
# How far each part's offset from the rig has gone from the walking picture's (0) to the buggy's (1), frame by frame:
# each part with its own motion, so it stays on its picture until it moves. The back wheels go first, the legs last.
BLEND = {"body": [0, .1, .2, .35, .5, .75, .95, 1], "arm": [0, .05, .15, .3, .45, .75, .95, 1],
         "wheel": [0, .3, .6, .75, .85, .95, 1, 1], "leg": [0, .1, .2, .3, .4, .7, .9, 1]}


def blend_key(n: str) -> str:
    g = group(n)
    return "body" if g == "body" else "wheel" if "leg_wheel" in n else g.split("_")[1]


def skeleton(k: int) -> dict[str, tuple[str | None, float, float, float]]:
    """The robot in 3D at frame k: name -> (parent, u, v, h)."""
    p = POSES[k]
    out = {}
    for n, (u, h) in zip(BODY_KEYS, p[:4]):
        out[n] = (PARENT[n], float(u), 0.0, float(h))
    for key, (u, v, h) in zip(LIMB_KEYS, p[4:]):
        for s, sg in (("left", 1.0), ("right", -1.0)):
            n = f"{s}_{key}"
            out[n] = (PARENT[n], float(u), sg * v, float(h))
            if key == "leg_wheel":
                r = RIM_R[k]
                for rim, (du, dh) in zip(RIM, ((0, r), (r, 0), (0, -r), (-r, 0))):
                    out[f"{n}_{rim}"] = (n, float(u + du), sg * v, float(h + dh))
    return out


def group(n: str) -> str:
    """body, or a limb: left_arm, right_leg."""
    if n in BODY_KEYS:
        return "body"
    s, key = n.split("_", 1)
    return f"{s}_{'arm' if key in ('shoulder', 'elbow', 'hand', 'arm_wheel') else 'leg'}"


def _swap(n: str) -> str:
    return n.replace("left", "@").replace("right", "left").replace("@", "right")


def picture(d: str, which: str) -> Image.Image:
    """The walking ("walk") or buggy ("wh") picture facing d on the transform canvas, where anim_robot2.ends puts it."""
    src = R.MIRROR.get(d, d)
    first, last = A.ends("to_buggy", src)
    im = Image.open(first if which == "walk" else last).convert("RGBA")
    return im.transpose(Image.Transpose.FLIP_LEFT_RIGHT) if d in R.MIRROR else im


def pins(d: str, which: str) -> dict[str, tuple[float, float]]:
    """A picture's pins on the transform canvas: read on the 96 px canvas, moved as anim_robot2.placed moves the
    picture; the west side's mirrored."""
    if d in R.MIRROR:
        return {_swap(n): (C - x, y) for n, (x, y) in pins(R.MIRROR[d], which).items()}
    folder = A.R.STANCE if which == "walk" else A.R.STANCE_WH
    im = Image.open(folder / f"{d}.png").convert("RGBA")
    x0, y0, x1, y1 = im.getbbox()
    bottom = A.GROUND
    dx, dy = C // 2 - (x1 - x0) // 2 - x0, bottom - (y1 - y0) + 1 - y0
    table = PIN_WALK if which == "walk" else PIN_WH
    return {n: (x + dx, y + dy) for n, (x, y) in table[d].items()}


def fit() -> None:
    """Each drawn facing's camera, fitted to the walking picture's pins with the standing pose: raw/.../rig/fit.json."""
    import numpy as np
    from scipy.optimize import least_squares
    keys = ["cx", "cy", "s", "elev", "turn"]
    out = {"cams": {}, "error_px": {}}
    for d in DIRS5:
        pn = pins(d, "walk")
        sk = skeleton(0)

        def resid(p):
            cam = dict(zip(keys, p))
            pts = R.project(d, sk, cam)
            r = [v for n, (x, y) in pn.items() for v in (pts[n][0] - x, pts[n][1] - y)]
            return np.array(r + [0.3 * cam["turn"]])

        sol = least_squares(resid, [64, 118, 0.85, 40, 0], bounds=([0, 60, 0.4, 10, -30], [C, C + 40, 1.5, 75, 30]),
                            loss="soft_l1", f_scale=3.0)
        e = resid(sol.x)[:-1].reshape(-1, 2)
        out["cams"][d] = {k: round(float(v), 3) for k, v in zip(keys, sol.x)}
        out["error_px"][d] = {n: round(float(np.hypot(*v)), 1) for n, v in zip(pn, e)}
        print(d, out["cams"][d], "worst", max(out["error_px"][d].items(), key=lambda kv: kv[1]))
    OUT.mkdir(parents=True, exist_ok=True)
    FIT.write_text(json.dumps(out, indent=1))


def camera(d: str) -> dict:
    cams = json.loads(FIT.read_text())["cams"]
    if d in R.MIRROR:
        c = dict(cams[R.MIRROR[d]])
        c["cx"], c["turn"] = C - c["cx"], -c["turn"]
        return c
    return cams[d]


def _pinned(proj: dict, pn: dict) -> dict[str, tuple[float, float]]:
    """A pinned joint where it's pinned; any other moved with its limb's pinned joints, or else the body's."""
    def mean_off(names):
        offs = [(pn[n][0] - proj[n][0], pn[n][1] - proj[n][1]) for n in names if n in pn]
        return (sum(o[0] for o in offs) / len(offs), sum(o[1] for o in offs) / len(offs)) if offs else None

    body = mean_off([n for n in proj if group(n) == "body"]) or (0.0, 0.0)
    out = {}
    for n, p in proj.items():
        if n in pn:
            out[n] = pn[n]
            continue
        hub = n.rsplit("_", 1)[0]
        if n.rsplit("_", 1)[-1] in RIM and hub in pn:  # a rim joint goes with its wheel's hub
            out[n] = (p[0] + pn[hub][0] - proj[hub][0], p[1] + pn[hub][1] - proj[hub][1])
            continue
        off = mean_off([m for m in proj if group(m) == group(n)]) or body
        out[n] = (p[0] + off[0], p[1] + off[1])
    return out


def ends(d: str) -> tuple[dict, dict]:
    """Each joint's offset from the rig, at the walking end and the buggy end: pinned joint minus projected joint."""
    cam = camera(d)
    p0 = {n: (x, y) for n, (x, y, _) in R.project(d, skeleton(0), cam).items()}
    p7 = {n: (x, y) for n, (x, y, _) in R.project(d, skeleton(FRAMES - 1), cam).items()}
    a, z = _pinned(p0, pins(d, "walk")), _pinned(p7, pins(d, "wh"))
    return ({n: (a[n][0] - p0[n][0], a[n][1] - p0[n][1]) for n in p0},
            {n: (z[n][0] - p7[n][0], z[n][1] - p7[n][1]) for n in p7})


def frame2d(d: str, k: int, offs: tuple[dict, dict] | None = None) -> dict[str, tuple[float, float, float]]:
    off0, off7 = offs or ends(d)
    out = {}
    for n, (x, y, z) in R.project(d, skeleton(k), camera(d)).items():
        w = BLEND[blend_key(n)][k]
        out[n] = (x + off0[n][0] + (off7[n][0] - off0[n][0]) * w, y + off0[n][1] + (off7[n][1] - off0[n][1]) * w, z)
    return out


def side(d: str, n: str) -> str:
    """near, far or mid from the camera, one for a whole limb: facing north or south the limbs stand beside the body
    (mid); otherwise the side toward the camera is near."""
    if group(n) == "body":
        return "mid"
    if R.MIRROR.get(d, d) in ("north", "south"):
        return "mid"
    a = math.radians(R.ANGLE[d])
    # The robot's left, on the ground, and whether it points toward the camera (down the screen).
    left_toward = math.cos(a) < 0  # left = (-sin a, cos a) on the ground; toward the camera is south
    left = n.startswith("left")
    return "near" if left == left_toward else "far"


def rig(d: str) -> list[dict]:
    return [{"name": n, "parent": p, "side": side(d, n)} for n, p in PARENT.items()]


def keypoints(d: str, k: int, offs: tuple[dict, dict] | None = None) -> list[dict]:
    pts = frame2d(d, k, offs)
    z_of = {"near": 2, "mid": 1, "far": 0}
    a = math.radians(R.ANGLE[d] + camera(d)["turn"])
    fy, ly = math.sin(a), math.cos(a)
    sk = skeleton(k)
    return [{"x": round(min(max(x / C, 0), 1), 4), "y": round(min(max(y / C, 0), 1), 4), "label": n,
             "z_index": z_of[side(d, n)], "depth": round(min(max(128 - 2.0 * (sk[n][1] * fy + sk[n][2] * ly), 0), 255), 1)}
            for n, (x, y, _) in pts.items()]


def draw(im: Image.Image | None, d: str, kps: list[dict], scale: int = 3) -> Image.Image:
    """The stick figure: body red with yellow joints; near limbs blue, far green, beside the body white; the wheels'
    joints ringed black."""
    bg = Image.new("RGBA", (C * scale, C * scale), (150, 125, 90, 255))
    if im is not None:
        bg.alpha_composite(im.resize(bg.size, Image.NEAREST))
    dr = ImageDraw.Draw(bg)
    at = {k["label"]: (k["x"] * C * scale, k["y"] * C * scale, k["z_index"]) for k in kps}
    col = {"near": (30, 140, 255), "mid": (235, 235, 235), "far": (40, 200, 60)}
    for z in (0, 1, 2):
        for n, p in PARENT.items():
            if p and at[n][2] == z:
                (x0, y0, _), (x1, y1, _) = at[p], at[n]
                c = (230, 40, 40) if group(n) == "body" else col[side(d, n)]
                dr.line([(x0, y0), (x1, y1)], fill=c, width=3)
        for s in SIDES:
            hub = f"{s}_leg_wheel"
            if at[hub][2] == z:
                # The rim's circle as the camera sees it: through its four points round the hub.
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
            r = 3 + zz
            fill = (255, 220, 0) if group(n) == "body" else col[side(d, n)]
            dr.ellipse((x - r, y - r, x + r, y + r), fill=fill, outline=(0, 0, 0))
    return bg


LEGEND = ("Red/yellow: body and head. Blue: the near arm and leg. Green: the far. White: beside the body. "
          "The back wheels' rims are drawn round their hubs; the front tyres are rings.")


def faint(im: Image.Image, a: float) -> Image.Image:
    im = im.copy()
    im.putalpha(im.getchannel("A").point(lambda v: int(v * a)))
    return im


def sheet(scale: int = 2) -> Path:
    """The stick figures, still: frame 1 over the walking picture, frame 8 over the buggy, 2 to 7 over both, faint."""
    font = ImageFont.truetype("arial.ttf", 20)
    rows = []
    for d in DIRS5:
        offs = ends(d)
        both = faint(picture(d, "walk"), 0.35)
        both.alpha_composite(faint(picture(d, "wh"), 0.35))
        row = [draw(picture(d, "walk"), d, keypoints(d, 0, offs), scale)]
        row += [draw(both, d, keypoints(d, k, offs), scale) for k in range(1, FRAMES - 1)]
        row += [draw(picture(d, "wh"), d, keypoints(d, FRAMES - 1, offs), scale)]
        rows.append(row)
    w, h = rows[0][0].size
    top = 64
    out = Image.new("RGBA", (w * FRAMES, top + h * len(rows)), (30, 30, 30, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 8), "2x2 robot, walking to buggy, the rig: frame 1 pinned to the walking picture, frame 8 to the "
            "buggy, 2-7 between (both pictures faint).", fill="white", font=font)
    dr.text((10, 34), LEGEND, fill="white", font=font)
    for i, row in enumerate(rows):
        for k, im in enumerate(row):
            out.alpha_composite(im, (k * w, top + i * h))
        dr.text((8, top + i * h + 4), DIRS5[i], fill="yellow", font=font)
    p = HERE / "previews" / "robot2_rig_to_buggy.png"
    out.save(p)
    print(p, out.size)
    return p


def gif(scale: int = 2, hold: int = 4) -> Path:
    """The stick figures moving in eight facings, over the walking picture faint at first, then the buggy's."""
    import check as ck
    font = ImageFont.truetype("arial.ttf", 16)
    cells = {}
    for d in R.DIRS8:
        offs = ends(d)
        walk, wh = faint(picture(d, "walk"), 0.5), faint(picture(d, "wh"), 0.5)
        seq = [draw(walk, d, keypoints(d, 0, offs), scale)] * hold
        seq += [draw(walk if k < 4 else wh, d, keypoints(d, k, offs), scale) for k in range(1, FRAMES)]
        seq += [seq[-1]] * hold
        cells[d] = seq
    w, h = next(iter(cells.values()))[0].size
    out = []
    for t in range(len(cells["south"])):
        im = Image.new("RGB", (4 * w, 2 * (h + 22) + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((6, 4), "2x2 robot, walking to buggy, the rig (frames 1-4 over the walking picture, 5-8 over the buggy)",
                fill="white", font=font)
        for i, d in enumerate(R.DIRS8):
            x0, y0 = (i % 4) * w, 26 + (i // 4) * (h + 22)
            dr.text((x0 + 4, y0 + 2), d, fill=(200, 200, 160), font=font)
            im.paste(cells[d][t].convert("RGB"), (x0, y0 + 22))
        out.append(im)
    p = HERE / "previews" / "robot2_rig_to_buggy.gif"
    ck.save_gif(out, p, 1000 // 6)
    print(p, out[0].size, len(out), "frames")
    return p


# Henry, of the rig: "Yes, draw it". Drawn as the beetle's landing was: PixelLab's skeleton call from the walking
# picture, then a bridge, PixMiniMax from a drawn frame to the buggy picture itself, since the skeleton call is given
# only the first frame and may not reach the last (design/rigging.md). The texts are Claude's.
DESC = ("a chunky industrial yellow robot with boxy yellow body panels on a dark grey frame, one broad blue stripe "
        "across its chest, a small boxy head with a dark visor, a small smooth black tyre on each forearm and a big "
        "treaded black tyre on each lower leg")
ACTION_R1 = ("transforms into a drag-racing buggy: it crouches, folds its legs back and sits down onto the big tyres "
             "on its lower legs as they become its two big back wheels, raises both arms high overhead, then swings "
             "them down and forward until the small tyres on its forearms stand on the ground as its two small front "
             "wheels, and its body tips forward and settles low between the wheels")
# For the second rig (Henry: "Yes, draw it"); the first draw is kept in raw/.../rig/r1.
ACTION = ("transforms into a drag-racing buggy: the big tyres on its lower legs grow bigger first, and it rises and "
          "balances on top of them with both arms raised high overhead; then the two big wheels roll back under it as "
          "its body tips forward, its arms swing down and forward until the small tyres on its forearms stand on the "
          "ground as its two small front wheels, and its legs slide forward under its body to lie side by side as "
          "the buggy's long nose")
BRIDGE_FROM, BRIDGE_FRAMES = 5, 4
# Claude's read of the first draw: in every facing the rig's frames crouch, raise the arms overhead and fold forward
# onto the forearm tyres alike. But the bridge from frame 5 dropped the rig's last two frames, and its "no dust, no
# other effects" drew flames and smoke facing south, sparks facing north and dust facing south-east and north-east:
# what the text names may appear (design/rigging.md). So the bridge is drawn again from the rig's last frame, its texts
# naming no effects (the first kept as raw/.../rig/<facing>/bridge_r1).
BRIDGE_FROM = 7
BRIDGE_POSE = ("folded into a buggy on its two big back wheels and two small front wheels, its legs lying forward "
               "under its body as the nose")
BRIDGE_TEXT = ("settles into a drag-racing buggy: its body lowers between the two big back wheels and its legs, lying "
               "forward between the two small front wheels, close up into the buggy's long nose; nothing else moves")


def draw_rig(directions: list[str]) -> None:
    """PixelLab's skeleton animation draws the 8 frames per facing from the walking picture: OUT/<facing>/<k>.png."""
    import pl
    from run_pl import to_img
    for d in directions:
        offs = ends(d)
        first = OUT / d / "first_frame.png"
        first.parent.mkdir(parents=True, exist_ok=True)
        picture(d, "walk").save(first)
        body = {"description": DESC, "action": ACTION, "direction": d, "view": "high top-down",
                "first_frame": pl.b64(first), "first_frame_keypoints": keypoints(d, 0, offs), "rig": rig(d),
                "keypoints": [keypoints(d, k, offs) for k in range(FRAMES)], "template_id": "mannequin", "seed": 1,
                "no_background": True}
        (OUT / d / "request.json").write_text(json.dumps({k: v for k, v in body.items() if k != "first_frame"},
                                                         indent=1))
        r = pl.post("/animate-with-skeleton-v3", body, estimate=3, tag=f"robot2_to_buggy_rig_{d}")
        j = pl.wait(r["background_job_id"])
        for i, x in enumerate(j["last_response"]["images"]):
            to_img(x).save(OUT / d / f"{i}.png")
        print("drew", d, len(j["last_response"]["images"]), "frames, usage", j.get("usage"))
        print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def draw_bridge(directions: list[str]) -> None:
    """/animate-pixminimax from the drawn frame BRIDGE_FROM to the buggy picture: OUT/<facing>/bridge/<k>.png,
    every image it returns (0 is the first frame)."""
    import time
    import pl
    from run_pl import to_img
    for d in directions:
        out = OUT / d / "bridge"
        out.mkdir(parents=True, exist_ok=True)
        last = out / "last_frame.png"
        picture(d, "wh").save(last)
        body = {"first_frame": pl.b64(OUT / d / f"{BRIDGE_FROM}.png"), "last_frame": pl.b64(last),
                "description": BRIDGE_TEXT, "frame_count": BRIDGE_FRAMES, "no_background": True, "direction": d,
                "view": "high top-down", "subject_description": DESC, "initial_pose": BRIDGE_POSE}
        for attempt in range(60):
            try:
                r = pl.post("/animate-pixminimax", body, estimate=1, tag=f"robot2_to_buggy_bridge_{d}")
                break
            except RuntimeError as e:
                if "HTTP 429" not in str(e) or attempt == 59:
                    raise
                time.sleep(30)
        j = pl.wait(r["background_job_id"])
        imgs = j["last_response"]["images"]
        for k, x in enumerate(imgs):
            to_img(x).save(out / f"{k}.png")
        print("bridge", d, len(imgs), "images, usage", j.get("usage"))
        print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def drawn(d: str) -> list[Image.Image]:
    """The transform's frames facing d: the rig's drawn frames up to BRIDGE_FROM, then the bridge's, once drawn; the
    west side flipped."""
    src = R.MIRROR.get(d, d)
    ims = [Image.open(OUT / src / f"{k}.png").convert("RGBA") for k in range(FRAMES) if (OUT / src / f"{k}.png").exists()]
    bridge = sorted((OUT / src / "bridge").glob("[0-9]*.png"), key=lambda p_: int(p_.stem))
    if bridge:
        ims = ims[:BRIDGE_FROM + 1] + [Image.open(p_).convert("RGBA") for p_ in bridge[1:]]
    return [im.transpose(Image.Transpose.FLIP_LEFT_RIGHT) for im in ims] if d in R.MIRROR else ims


def drawn_gif(scale: int = 3, hold: int = 6) -> Path:
    """previews/robot2_to_buggy_rig.gif: the drawn transform in eight facings, 4x2, at 10 fps: the walking picture
    held, the frames, the buggy picture held."""
    import check as ck
    font = ImageFont.truetype("arial.ttf", 16)
    cells = {}
    for d in R.DIRS8:
        fr = drawn(d)
        if not fr:
            continue
        cells[d] = [picture(d, "walk")] * hold + fr + [picture(d, "wh")] * hold
    n = min(len(s) for s in cells.values())
    w = C * scale
    out = []
    for t in range(n):
        im = Image.new("RGB", (4 * (w + 6) + 6, 2 * (w + 28) + 32), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((6, 6), f"2x2 robot, walking to buggy, drawn from the rig. x{scale}, 10 fps", fill="white", font=font)
        for i, d in enumerate(cells):
            x0, y0 = 6 + (i % 4) * (w + 6), 32 + (i // 4) * (w + 28)
            dr.text((x0 + 2, y0 + 2), d, fill=(200, 200, 160), font=font)
            dr.rectangle([x0, y0 + 22, x0 + w - 1, y0 + 22 + w - 1], fill=ck.GROUND)
            f = cells[d][t].resize((w, w), Image.NEAREST)
            im.paste(f, (x0, y0 + 22), f)
        out.append(im)
    p = HERE / "previews" / "robot2_to_buggy_rig.gif"
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out), "frames")
    return p


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "fit":
        fit()
    elif cmd == "sheet":
        sheet()
    elif cmd == "gif":
        gif()
    elif cmd == "draw":
        draw_rig(sys.argv[2:] or list(DIRS5))
    elif cmd == "bridge":
        draw_bridge(sys.argv[2:] or list(DIRS5))
    elif cmd == "drawn_gif":
        drawn_gif()
    else:
        raise SystemExit(__doc__)
