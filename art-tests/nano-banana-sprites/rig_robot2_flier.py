#!/usr/bin/env python3
"""The 2x2 robot's walking-to-flier transform from one 3D rig, so east and north-east make south and south-east's move.

Henry, of east and north-east drawn again by text: "Nope. One is missing tires and one has the limbs go to the wrong
side. Maybe try rigging? The good ones look like a small jump/dive forward while the legs swing way up back." The good
ones are south and south-east's first draws (anim_robot2.py, clips/to_flier/<facing>).

So their move is posed once in 3D (Claude's reading of their frames): it spreads its arms out to its sides, crouches,
then springs up and dives forward, its legs swinging way up behind it and its arms reaching forward and down, until its
four limbs stand out in an X, the flier. As in rig_robot2.py (design/rigging.md, "A move between two pictures"), each end
is pinned to its picture, the walking one and the flier's, and between them each part's offset from the rig blends.
Here the robot is posed by its joints' angles, each limb a chain of fixed lengths, so its arms and legs keep their size
all through. The flier's pose is fitted to the flier pictures' pins, facing south, south-east, east and north-east.

    python rig_robot2_flier.py fit     # the flier's pose, fitted to its pictures' pins: raw/.../rig_flier/fit.json
    python rig_robot2_flier.py sheet   # previews/robot2_rig_to_flier.png: the stick figures, still
    python rig_robot2_flier.py gif     # previews/robot2_rig_to_flier.gif: south and south-east drawn, the rig beside
    python rig_robot2_flier.py draw DIR..    # PixelLab draws the 8 frames per facing from the rig (3 generations each)
    python rig_robot2_flier.py bridge DIR..  # PixMiniMax settles it onto the flier picture (1 each)
    python rig_robot2_flier.py clip DIR..    # the drawn transform as a clip, clips/to_flier_rig/<facing>
    python anim_robot2.py tgif1 to_flier use # each facing's pick, these where TUSE picks "rig"
"""
from __future__ import annotations

import json
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

import anim_robot2 as A
import rig3d as R
import rig_robot2 as W

HERE = Path(__file__).resolve().parent
OUT = A.R.TURNS / "rig_flier"
FIT = OUT / "fit.json"
DIRS4 = ("south", "south-east", "east", "north-east")
SIDES = ("left", "right")
FRAMES = 8
C = A.TCANVAS

# The flier picture's joints, read off it by eye on its 96 px canvas at 7x on a grid (Claude's reads); left and right
# are the robot's own. Its legs end in the big treaded tyres and its arms in the small smooth ones. The hips and the
# knees are hidden behind the body, so they aren't pinned.
PIN_FL = {
    "south": {"head": (47.5, 37), "chest": (47.5, 50), "pelvis": (47.5, 62),
              "right_shoulder": (29, 45), "right_elbow": (28.5, 59), "right_hand": (25, 68),
              "right_arm_wheel": (22, 76), "left_shoulder": (66, 45), "left_elbow": (66.5, 59), "left_hand": (70, 68),
              "left_arm_wheel": (74, 76), "right_foot": (28.5, 17), "right_leg_wheel": (17.5, 26),
              "left_foot": (66, 18), "left_leg_wheel": (76.5, 26)},
    "south-east": {"head": (52.5, 35.5), "chest": (55, 49), "pelvis": (48, 61),
                   "right_shoulder": (38, 50), "right_elbow": (40, 65), "right_hand": (41, 74),
                   "right_arm_wheel": (41.5, 80), "left_shoulder": (64.5, 44.5), "left_elbow": (70, 56),
                   "left_hand": (79, 61), "left_arm_wheel": (80, 65.5),
                   "right_foot": (16, 27), "right_leg_wheel": (15, 37.5), "left_foot": (51, 12),
                   "left_leg_wheel": (62, 20.5)},
    "east": {"head": (54, 33.5), "chest": (52, 45), "pelvis": (44, 54),
             "right_shoulder": (48, 47), "right_elbow": (49, 60), "right_hand": (53, 68), "right_arm_wheel": (59, 77),
             "left_shoulder": (57, 40), "left_elbow": (63, 48), "left_hand": (69, 50), "left_arm_wheel": (71, 56),
             "right_foot": (22, 34), "right_leg_wheel": (22, 44), "left_foot": (31, 14), "left_leg_wheel": (45, 17.5)},
    "north-east": {"head": (48.5, 33), "chest": (47, 45), "pelvis": (46, 57),
                   "right_shoulder": (57, 47), "right_elbow": (64, 59), "right_hand": (70, 64),
                   "right_arm_wheel": (73, 71), "left_shoulder": (38, 38), "left_elbow": (33, 44),
                   "left_hand": (31, 49), "left_arm_wheel": (28, 52.5),
                   "right_foot": (60, 44), "right_leg_wheel": (59, 40), "left_foot": (21.5, 19.5),
                   "left_leg_wheel": (19, 25.5)},
}

PARENT = {"pelvis": None, "chest": "pelvis", "neck": "chest", "head": "neck"}
for s in SIDES:
    PARENT.update({f"{s}_shoulder": "chest", f"{s}_elbow": f"{s}_shoulder", f"{s}_hand": f"{s}_elbow",
                   f"{s}_arm_wheel": f"{s}_elbow", f"{s}_hip": "pelvis", f"{s}_knee": f"{s}_hip",
                   f"{s}_foot": f"{s}_knee", f"{s}_leg_wheel": f"{s}_knee"})

# The standing robot (rig_robot2.py's, measured off the south and east pictures), in px: u forward, v to its left, h
# up. The body's points are fixed in the body: (forward, out to the side, up the body) from the pelvis.
BODY_AT = {"chest": (2, 0, 22), "neck": (1, 0, 34), "head": (2, 0, 42)}
SHOULDER_AT, HIP_AT = (-3, 22, 28), (-1, 11, 0)
UPPER_ARM, FOREARM, THIGH, SHIN = 16.1, 19.7, 18.0, 20.2
# Standing, each tyre sits beside its limb's lower part: from the elbow or the knee, in px, standing.
ARM_TYRE, LEG_TYRE = (-5, 8.5, -10), (-7, 11, -11)


def _dir(sw: float, ab: float) -> np.ndarray:
    """A limb segment's direction in the body: sw swings it forward from hanging straight down (back if negative, so
    -180 is straight up the body), ab lifts it out to the side; (forward, out, up)."""
    s, a = math.radians(sw), math.radians(ab)
    return np.array([math.sin(s) * math.cos(a), math.sin(a), -math.cos(s) * math.cos(a)])


def _rot(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    """The smallest rotation taking unit vector a to unit vector b."""
    v, c = np.cross(a, b), float(np.dot(a, b))
    if c < -0.999:
        return -np.eye(3)
    k = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]])
    return np.eye(3) + k + k @ k / (1 + c)


# The standing limbs' angles, from rig_robot2.py's standing pose (Claude's measure).
STAND = {"pu": 1.0, "ph": 40.0, "pitch": 0.0, "arm": (-3.6, 5.3, 14.7, 5.8), "leg": (3.2, 0.0, 8.5, 0.0),
         "tyre": 0.0, "tip": (6.0, 7.0)}


def pose(p: dict) -> dict[str, tuple[str | None, float, float, float]]:
    """The robot in 3D from its pose: the pelvis (pu, ph), the body's forward pitch, each limb's two segments' angles
    (the left's; the right mirrors it), and how far each tyre has gone from beside its limb (0) to its end (1), tip px
    past the hand and the foot."""
    th = math.radians(p["pitch"])
    fwd, up = np.array([math.cos(th), 0, -math.sin(th)]), np.array([math.sin(th), 0, math.cos(th)])
    pel = np.array([p["pu"], 0.0, p["ph"]])
    out = {"pelvis": (None, *pel)}

    def world(a, sg):  # body (forward, out, up) to world (u, v, h), sg +1 left, -1 right
        return a[0] * fwd + np.array([0, sg * a[1], 0]) + a[2] * up

    for n, a in BODY_AT.items():
        out[n] = (PARENT[n], *(pel + world(a, 1)))
    stand_fore = _dir(*STAND["arm"][2:])
    stand_shin = _dir(*STAND["leg"][2:])
    for s, sg in (("left", 1), ("right", -1)):
        for root_at, (l1, l2), ang, names, tyre, sdir, tip in (
                (SHOULDER_AT, (UPPER_ARM, FOREARM), p["arm"], ("shoulder", "elbow", "hand", "arm_wheel"), ARM_TYRE,
                 stand_fore, p["tip"][0]),
                (HIP_AT, (THIGH, SHIN), p["leg"], ("hip", "knee", "foot", "leg_wheel"), LEG_TYRE, stand_shin,
                 p["tip"][1])):
            root = pel + world(root_at, sg)
            d1, d2 = _dir(*ang[:2]), _dir(*ang[2:])
            mid = root + world(d1 * l1, sg)
            end = mid + world(d2 * l2, sg)
            beside = mid + world(_rot(sdir, d2) @ np.array(tyre, float), sg)
            at_end = end + world(d2 * tip, sg)
            t = p["tyre"]
            wheel = beside * (1 - t) + at_end * t
            for n, x in zip(names, (root, mid, end, wheel)):
                out[f"{s}_{n}"] = (PARENT[f"{s}_{n}"], *x)
    return out


def pins(d: str, which: str) -> dict[str, tuple[float, float]]:
    """A picture's pins on the transform canvas: the walking picture's from rig_robot2.py; the flier's read on its 96
    px canvas and moved as anim_robot2.ends moves it, HOVER px up; the west side's mirrored."""
    if which == "walk":
        return W.pins(d, "walk")
    if d in R.MIRROR:
        return {W._swap(n): (C - x, y) for n, (x, y) in pins(R.MIRROR[d], which).items()}
    im = Image.open(A.R.STANCE_FL / f"{d}.png").convert("RGBA")
    x0, y0, x1, y1 = im.getbbox()
    dx, dy = C // 2 - (x1 - x0) // 2 - x0, A.GROUND - A.HOVER - (y1 - y0) + 1 - y0
    return {n: (x + dx, y + dy) for n, (x, y) in PIN_FL[d].items()}


FIT_KEYS = ("pu", "ph", "pitch", "a1", "a2", "a3", "a4", "l1", "l2", "l3", "l4", "ta", "tl")


def _unpack(x) -> dict:
    return {"pu": x[0], "ph": x[1], "pitch": x[2], "arm": tuple(x[3:7]), "leg": tuple(x[7:11]), "tyre": 1.0,
            "tip": (x[11], x[12])}


def fit() -> None:
    """The flier's pose, one for every facing, fitted to the flier pictures' pins with each facing's camera (fitted to
    the walking picture by rig_robot2.py): raw/.../rig_flier/fit.json."""
    from scipy.optimize import least_squares
    pn = {d: pins(d, "fl") for d in DIRS4}
    cams = {d: W.camera(d) for d in DIRS4}

    def resid(x):
        sk = pose(_unpack(x))
        r = []
        for d in DIRS4:
            pts = R.project(d, sk, cams[d])
            r += [v for n, (px, py) in pn[d].items() for v in (pts[n][0] - px, pts[n][1] - py)]
        return np.array(r)

    # A start: hovering, pitched forward, the legs up behind, the arms forward and down, out to the sides.
    x0 = [0, 70, 30, 40, 40, 40, 40, -120, 30, -150, 30, 6, 7]
    lo = [-30, 30, -30, -90, -10, -90, -10, -200, -10, -220, -10, 2, 2]
    hi = [30, 110, 80, 120, 90, 150, 90, 20, 90, 20, 90, 12, 14]
    sol = least_squares(resid, x0, bounds=(lo, hi), loss="soft_l1", f_scale=3.0)
    e = resid(sol.x).reshape(-1, 2)
    err, i = {}, 0
    for d in DIRS4:
        err[d] = {}
        for n in pn[d]:
            err[d][n] = round(float(np.hypot(*e[i])), 1)
            i += 1
        print(d, "worst", sorted(err[d].items(), key=lambda kv: -kv[1])[:4])
    out = {"pose": dict(zip(FIT_KEYS, (round(float(v), 2) for v in sol.x))), "error_px": err}
    print(out["pose"])
    OUT.mkdir(parents=True, exist_ok=True)
    FIT.write_text(json.dumps(out, indent=1))


def flier() -> dict:
    return _unpack([json.loads(FIT.read_text())["pose"][k] for k in FIT_KEYS])


def _mix(a: dict, b: dict, w: float) -> dict:
    """A pose w of the way from a to b, angle by angle."""
    out = {}
    for k in a:
        if isinstance(a[k], tuple):
            out[k] = tuple(x + (y - x) * w for x, y in zip(a[k], b[k]))
        else:
            out[k] = a[k] + (b[k] - a[k]) * w
    return out


def _chest_at(pitch: float, u: float = 2.0) -> float:
    """The pelvis's u that keeps the chest u px forward: the body tips forward about its chest, not its feet, as in
    south and south-east's first draws, whose outlines' middles hardly move sideways (Claude's measure)."""
    t = math.radians(pitch)
    return u - (BODY_AT["chest"][0] * math.cos(t) + BODY_AT["chest"][2] * math.sin(t))


def keys() -> list[dict]:
    """The poses, frame by frame (Claude's numbers, from south and south-east's first draws, which rise steadily off
    the ground with no deep crouch, and tip forward without moving forward): 0 stands; 1 spreads its arms out to its
    sides, its knees giving a little; 2 dips, leaning forward, arms out; 3 leaves the ground, tipping forward, its legs
    trailing back and its arms sweeping forward; 4 dives forward in the air a little above the hover, its legs swinging
    up behind it, its arms forward and down; 5 its legs way up behind, the tyres turning to the limbs' ends; 6 most of
    the way to the flier; 7 the flier."""
    fl = flier()
    spread = dict(STAND, pu=0.0, ph=38.0, arm=(-5.0, 75.0, 5.0, 85.0), leg=(15.0, 0.0, -10.0, 0.0))
    dip = dict(spread, pitch=10.0, pu=_chest_at(10.0), ph=35.0, arm=(-15.0, 70.0, -5.0, 80.0),
               leg=(35.0, 0.0, -20.0, 0.0))
    lift = dict(dip, pitch=25.0, pu=_chest_at(25.0, 3.0), ph=46.0, arm=(30.0, 60.0, 45.0, 55.0),
                leg=(-20.0, 5.0, -35.0, 5.0), tyre=0.1)
    dive = dict(lift, pitch=35.0, pu=_chest_at(35.0, 3.0), ph=55.0, arm=(40.0, 40.0, 60.0, 35.0),
                leg=(-70.0, 15.0, -105.0, 15.0), tyre=0.4)
    up_back = _mix(dict(dive, tyre=0.8, leg=(-115.0, 25.0, -145.0, 25.0)), fl, 0.4)
    near = _mix(up_back, fl, 0.7)
    return [STAND, spread, dip, lift, dive, up_back, near, fl]


def skeleton(k: int, ks: list[dict] | None = None) -> dict:
    return pose((ks or keys())[k])


# How far each part's offset from the rig has gone from the walking picture's (0) to the flier's (1), frame by frame
# (Claude's numbers): late, so each part keeps to its picture until it leaves the ground.
BLEND = {"body": [0, 0, .05, .25, .5, .7, .88, 1], "arm": [0, .05, .1, .25, .5, .7, .9, 1],
         "leg": [0, 0, .05, .25, .5, .7, .88, 1]}


def blend_key(n: str) -> str:
    g = W.group(n)
    return "body" if g == "body" else g.split("_")[1]


def _pinned(proj: dict, pn: dict) -> dict[str, tuple[float, float]]:
    """A pinned joint where it's pinned; any other moved with its limb's pinned joints, or else the body's."""
    def mean_off(names):
        offs = [(pn[n][0] - proj[n][0], pn[n][1] - proj[n][1]) for n in names if n in pn]
        return (sum(o[0] for o in offs) / len(offs), sum(o[1] for o in offs) / len(offs)) if offs else None

    body = mean_off([n for n in proj if W.group(n) == "body"]) or (0.0, 0.0)
    return {n: pn[n] if n in pn else (lambda o: (p[0] + o[0], p[1] + o[1]))(
        mean_off([m for m in proj if W.group(m) == W.group(n)]) or body) for n, p in proj.items()}


def ends(d: str, ks: list[dict]) -> tuple[dict, dict]:
    """Each joint's offset from the rig, at the walking end and the flier end: pinned joint minus projected joint."""
    cam = W.camera(d)
    p0 = {n: (x, y) for n, (x, y, _) in R.project(d, pose(ks[0]), cam).items()}
    p7 = {n: (x, y) for n, (x, y, _) in R.project(d, pose(ks[-1]), cam).items()}
    a, z = _pinned(p0, pins(d, "walk")), _pinned(p7, pins(d, "fl"))
    return ({n: (a[n][0] - p0[n][0], a[n][1] - p0[n][1]) for n in p0},
            {n: (z[n][0] - p7[n][0], z[n][1] - p7[n][1]) for n in p7})


def frame2d(d: str, k: int, ks: list[dict], offs: tuple[dict, dict]) -> dict[str, tuple[float, float, float]]:
    off0, off7 = offs
    out = {}
    for n, (x, y, z) in R.project(d, pose(ks[k]), W.camera(d)).items():
        w = BLEND[blend_key(n)][k]
        out[n] = (x + off0[n][0] + (off7[n][0] - off0[n][0]) * w, y + off0[n][1] + (off7[n][1] - off0[n][1]) * w, z)
    return out


def rig(d: str) -> list[dict]:
    return [{"name": n, "parent": p, "side": W.side(d, n)} for n, p in PARENT.items()]


def keypoints(d: str, k: int, ks: list[dict], offs: tuple[dict, dict]) -> list[dict]:
    pts = frame2d(d, k, ks, offs)
    z_of = {"near": 2, "mid": 1, "far": 0}
    a = math.radians(R.ANGLE[d] + W.camera(d)["turn"])
    fy, ly = math.sin(a), math.cos(a)
    sk = pose(ks[k])
    return [{"x": round(min(max(x / C, 0), 1), 4), "y": round(min(max(y / C, 0), 1), 4), "label": n,
             "z_index": z_of[W.side(d, n)],
             "depth": round(min(max(128 - 2.0 * (sk[n][1] * fy + sk[n][2] * ly), 0), 255), 1)}
            for n, (x, y, _) in pts.items()]


def draw(im: Image.Image | None, d: str, kps: list[dict], scale: int = 3) -> Image.Image:
    """The stick figure: body red with yellow joints; near limbs blue, far green, beside the body white; the tyres
    ringed black."""
    bg = Image.new("RGBA", (C * scale, C * scale), (150, 125, 90, 255))
    if im is not None:
        bg.alpha_composite(im.resize(bg.size, Image.NEAREST))
    dr = ImageDraw.Draw(bg)
    at = {k["label"]: (k["x"] * C * scale, k["y"] * C * scale, k["z_index"]) for k in kps}
    col = {"near": (30, 140, 255), "mid": (235, 235, 235), "far": (40, 200, 60)}
    for z in (0, 1, 2):
        for n, p in PARENT.items():
            if p and at[n][2] == z and not n.endswith("wheel"):
                (x0, y0, _), (x1, y1, _) = at[p], at[n]
                c = (230, 40, 40) if W.group(n) == "body" else col[W.side(d, n)]
                dr.line([(x0, y0), (x1, y1)], fill=c, width=3)
        for n, (x, y, zz) in at.items():
            if zz != z:
                continue
            if n.endswith("wheel"):
                r = (3.5 if "leg" in n else 2.5) * scale
                dr.ellipse((x - r, y - r, x + r, y + r), outline=(0, 0, 0), width=4)
                dr.ellipse((x - r + 3, y - r + 3, x + r - 3, y + r - 3), outline=col[W.side(d, n)], width=2)
                continue
            r = 3 + zz
            fill = (255, 220, 0) if W.group(n) == "body" else col[W.side(d, n)]
            dr.ellipse((x - r, y - r, x + r, y + r), fill=fill, outline=(0, 0, 0))
    return bg


LEGEND = ("Red/yellow: body and head. Blue: the near arm and leg. Green: the far. White: beside the body. "
          "Rings: the tyres, big on the legs, small on the arms.")


def picture(d: str, which: str) -> Image.Image:
    """The walking ("walk") or flier ("fl") picture facing d on the transform canvas, where anim_robot2.ends puts it."""
    src = R.MIRROR.get(d, d)
    first, last = A.ends("to_flier", src)
    im = Image.open(first if which == "walk" else last).convert("RGBA")
    return im.transpose(Image.Transpose.FLIP_LEFT_RIGHT) if d in R.MIRROR else im


def sheet(scale: int = 2) -> Path:
    """The stick figures, still: frame 1 over the walking picture, frame 8 over the flier, 2 to 7 over both, faint."""
    font = ImageFont.truetype("arial.ttf", 20)
    ks = keys()
    rows = []
    for d in DIRS4:
        offs = ends(d, ks)
        both = W.faint(picture(d, "walk"), 0.35)
        both.alpha_composite(W.faint(picture(d, "fl"), 0.35))
        row = [draw(picture(d, "walk"), d, keypoints(d, 0, ks, offs), scale)]
        row += [draw(both, d, keypoints(d, k, ks, offs), scale) for k in range(1, FRAMES - 1)]
        row += [draw(picture(d, "fl"), d, keypoints(d, FRAMES - 1, ks, offs), scale)]
        rows.append(row)
    w, h = rows[0][0].size
    top = 64
    out = Image.new("RGBA", (w * FRAMES, top + h * len(rows)), (30, 30, 30, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 8), "2x2 robot, walking to flier, the rig: frame 1 pinned to the walking picture, frame 8 to the "
            "flier, 2-7 between (both pictures faint).", fill="white", font=font)
    dr.text((10, 34), LEGEND, fill="white", font=font)
    for i, row in enumerate(rows):
        for k, im in enumerate(row):
            out.alpha_composite(im, (k * w, top + i * h))
        dr.text((8, top + i * h + 4), DIRS4[i], fill="yellow", font=font)
    p = HERE / "previews" / "robot2_rig_to_flier.png"
    out.save(p)
    print(p, out.size)
    return p


def gif(scale: int = 3, hold: int = 6) -> Path:
    """previews/robot2_rig_to_flier.gif, at 10 fps: south and south-east's first draws (the good ones), and the rig
    facing east and north-east, over the walking picture faint, then the flier's."""
    import check as ck
    font = ImageFont.truetype("arial.ttf", 16)
    ks = keys()
    cells = []
    for d in ("south", "south-east"):
        a, z = A.ends("to_flier", d)
        clip_ = [Image.open(A.CLIPS / "to_flier" / d / f"{k}.png").convert("RGBA") for k in range(12)]
        seq = [Image.open(a).convert("RGBA")] * hold + clip_ + [Image.open(z).convert("RGBA")] * hold
        bg = []
        for f in seq:
            im = Image.new("RGBA", (C * scale, C * scale), ck.GROUND + (255,) if len(ck.GROUND) == 3 else ck.GROUND)
            im.alpha_composite(f.resize(im.size, Image.NEAREST))
            bg.append(im)
        cells.append((f"{d}: drawn (first draw)", bg))
    for d in ("east", "north-east"):
        offs = ends(d, ks)
        walk, fl = W.faint(picture(d, "walk"), 0.5), W.faint(picture(d, "fl"), 0.5)
        seq = [draw(walk, d, keypoints(d, 0, ks, offs), scale)] * hold
        for k in range(1, FRAMES):
            seq += [draw(walk if k < 4 else fl, d, keypoints(d, k, ks, offs), scale)] * 2
        seq += [seq[-1]] * hold
        cells.append((f"{d}: the rig", seq))
    n = max(len(s) for _, s in cells)
    cells = [(t, s + [s[-1]] * (n - len(s))) for t, s in cells]
    w = C * scale
    out = []
    for t in range(n):
        im = Image.new("RGB", (4 * (w + 6) + 6, w + 60), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((6, 6), "2x2 robot, walking to flier: south and south-east as drawn; east and north-east, the rig "
                "(stick figure over the walking picture, then the flier's)", fill="white", font=font)
        for i, (name, seq) in enumerate(cells):
            x0 = 6 + i * (w + 6)
            dr.text((x0 + 2, 32), name, fill=(200, 200, 160), font=font)
            im.paste(seq[t].convert("RGB"), (x0, 54))
        out.append(im)
    p = HERE / "previews" / "robot2_rig_to_flier.gif"
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out), "frames")
    return p



# Henry, of the rig: "Yes, draw it". Drawn as walking to buggy's rig was (rig_robot2.py): PixelLab's skeleton call from
# the walking picture, then a bridge, PixMiniMax from the rig's last drawn frame to the flier picture itself, since the
# skeleton call is given only the first frame and may not reach the last (design/rigging.md). The texts are Claude's;
# what a text names may appear, so the action names no glow, and only the bridge, which ends on the flier picture,
# names its blue rims.
DESC = W.DESC
ACTION = ("transforms into a flying quadcopter and takes off: it spreads its arms out to its sides, dips a little, then "
          "leaps up off the ground and dives forward into the air, its legs swinging way up behind it and its arms "
          "reaching forward and down, until its four limbs stretch out in an X with a tyre at the end of each")
BRIDGE_FROM, BRIDGE_FRAMES = 7, 4
BRIDGE_POSE = "flying in the air as a quadcopter, its four limbs stretched out in an X"
BRIDGE_TEXT = ("settles into hovering as a quadcopter: its four limbs stay stretched out in an X and the tyres at their "
               "ends lie flat as rotors with a ring of blue light in each rim; nothing else moves")
CLIP = A.CLIPS / "to_flier_rig"  # the drawn transform as anim_robot2.py's clips: <facing>/<k>.png, the start left out


def draw_rig(directions: list[str]) -> None:
    """PixelLab's skeleton animation draws the 8 frames per facing from the walking picture: OUT/<facing>/<k>.png."""
    import pl
    from run_pl import to_img
    ks = keys()
    for d in directions:
        offs = ends(d, ks)
        first = OUT / d / "first_frame.png"
        first.parent.mkdir(parents=True, exist_ok=True)
        picture(d, "walk").save(first)
        body = {"description": DESC, "action": ACTION, "direction": d, "view": "high top-down",
                "first_frame": pl.b64(first), "first_frame_keypoints": keypoints(d, 0, ks, offs), "rig": rig(d),
                "keypoints": [keypoints(d, k, ks, offs) for k in range(FRAMES)], "template_id": "mannequin",
                "seed": 1, "no_background": True}
        (OUT / d / "request.json").write_text(json.dumps({k: v for k, v in body.items() if k != "first_frame"},
                                                         indent=1))
        r = pl.post("/animate-with-skeleton-v3", body, estimate=3, tag=f"robot2_to_flier_rig_{d}")
        j = pl.wait(r["background_job_id"])
        for i, x in enumerate(j["last_response"]["images"]):
            to_img(x).save(OUT / d / f"{i}.png")
        print("drew", d, len(j["last_response"]["images"]), "frames, usage", j.get("usage"))
        print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def draw_bridge(directions: list[str]) -> None:
    """/animate-pixminimax from the drawn frame BRIDGE_FROM to the flier picture: OUT/<facing>/bridge/<k>.png, every
    image it returns (0 is the first frame); then the whole transform as a clip, CLIP/<facing>/<k>.png."""
    import time
    import pl
    from run_pl import to_img
    for d in directions:
        out = OUT / d / "bridge"
        out.mkdir(parents=True, exist_ok=True)
        last = out / "last_frame.png"
        picture(d, "fl").save(last)
        body = {"first_frame": pl.b64(OUT / d / f"{BRIDGE_FROM}.png"), "last_frame": pl.b64(last),
                "description": BRIDGE_TEXT, "frame_count": BRIDGE_FRAMES, "no_background": True, "direction": d,
                "view": "high top-down", "subject_description": A.TSUBJECT, "initial_pose": BRIDGE_POSE}
        for attempt in range(60):
            try:
                r = pl.post("/animate-pixminimax", body, estimate=1, tag=f"robot2_to_flier_bridge_{d}")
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
        to_clip(d)


def drawn(d: str) -> list[Image.Image]:
    """The transform's frames facing d, the walking picture's redraw first: the rig's drawn frames up to BRIDGE_FROM,
    then the bridge's."""
    ims = [Image.open(OUT / d / f"{k}.png").convert("RGBA") for k in range(FRAMES) if (OUT / d / f"{k}.png").exists()]
    bridge = sorted((OUT / d / "bridge").glob("[0-9]*.png"), key=lambda p_: int(p_.stem))
    if bridge:
        ims = ims[:BRIDGE_FROM + 1] + [Image.open(p_).convert("RGBA") for p_ in bridge[1:]]
    return ims


def to_clip(d: str) -> Path:
    """The drawn transform as anim_robot2.py's clips are kept, the start left out: CLIP/<facing>/<k>.png."""
    out = CLIP / d
    out.mkdir(parents=True, exist_ok=True)
    for old in out.glob("*.png"):
        old.unlink()
    for k, im in enumerate(drawn(d)[1:]):
        im.save(out / f"{k}.png")
    print("clip", out, len(list(out.glob("*.png"))), "frames")
    return out


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "fit":
        fit()
    elif cmd == "sheet":
        sheet()
    elif cmd == "gif":
        gif()
    elif cmd == "draw":
        draw_rig(sys.argv[2:] or ["east", "north-east"])
    elif cmd == "bridge":
        draw_bridge(sys.argv[2:] or ["east", "north-east"])
    elif cmd == "clip":
        for d_ in sys.argv[2:] or ["east", "north-east"]:
            to_clip(d_)
    else:
        raise SystemExit(__doc__)
