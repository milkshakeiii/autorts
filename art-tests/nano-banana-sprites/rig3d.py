#!/usr/bin/env python3
"""The Megabeast's walk from one six-legged rig built in 3D, the second rig attempt.

Henry: "I'd be interested to see whether an actual correct six-legged rig would look
correct", then, with the new standing pictures, "those look pretty good. show me a rig attempt".

The first attempt (skel_walk.py) let PixelLab place a flat rig on each picture and moved
its joints in 2D, so its gait had no depth and its placement facing south was wrong. Here
the body is one 3D skeleton: six legs (hip, knee, foot), a spine, a head and tusks. Every
facing is that skeleton turned and projected through the game's camera, with each joint's
depth. The tripod gait is written once in 3D (front and hind legs on one side step with
the middle leg on the other), so every facing walks the same way by construction. The
body rides the gait: it sinks at each touchdown, rolls toward the side with two feet
down, and the head nods a frame behind.

    python rig3d.py fit                  # fits the body and a camera per facing to points on the pictures
    python rig3d.py rest                 # previews/megabeast_rig_rest.png: the rest pose on each picture
    python rig3d.py gait                 # previews/megabeast_rig_gait.gif: the gait as stick figures, 8 facings
    python rig3d.py animate [DIR ...]    # PixelLab draws 8 walk frames per facing (3 generations each)
    python rig3d.py walk                 # previews/megabeast_rig_walk.gif: the animated facings beside the rig
    python rig3d.py walk8                # previews/megabeast_rig_walk8.gif: the drawn walk, all eight facings
    python rig3d.py compare              # previews/megabeast_rig_east_compare.gif: east before and after the fixes
    python rig3d.py fit_north            # fits north's camera again, for the redrawn north
    python rig3d.py pinned               # previews/megabeast_rig_pinned.png/.gif: the rig pinned to the pictures
    python rig3d.py redraw               # previews/megabeast_rig_redraw.gif: the redrawn facings, before and after
    python rig3d.py walk_8dir            # previews/megabeast_rig_walk_8dir.gif: the walk laid out like the sprite test's
    python rig3d.py splice               # pastes the first north-east walk's far hind leg into the one in use
    python rig3d.py dig                  # previews/megabeast_rig_dig.gif: the dig (its work) on the rig, 8 facings
    python rig3d.py draw_dig [DIR ...]   # PixelLab draws the dig's 8 frames per facing (3 generations each)
    python rig3d.py dig_drawn            # previews/megabeast_rig_dig_drawn.gif: the drawn dig, all eight facings
    python rig3d.py east_scrape          # previews/megabeast_dig_east_scrape.gif: east's scraping digs, and the fix
    python rig3d.py gore                 # previews/megabeast_rig_gore.gif: the gore (melee attack) on the rig
    python rig3d.py draw_gore [DIR ...]  # PixelLab draws the gore's 8 frames per facing (3 generations each)
    python rig3d.py gore_drawn           # previews/megabeast_rig_gore_drawn.gif: the drawn gore, all eight facings
    python rig3d.py jump                 # previews/megabeast_rig_jump.gif and .png: the jump on the rig
    python rig3d.py draw_jump [DIR ...]  # PixelLab draws the jump's 8 frames per facing (3 generations each)
    python rig3d.py jump_drawn           # previews/megabeast_rig_jump_drawn.gif: the drawn jump, all eight facings

The standing pictures are raw/pixellab/megabeast_se/stance (side_masters.py stance),
112 px square. West-side pictures are the east side mirrored.
"""
from __future__ import annotations

import json
import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
STANCE = HERE / "raw" / "pixellab" / "megabeast_se" / "stance"
OUT = HERE / "raw" / "pixellab" / "megabeast_se" / "rig3d"
DIRS8 = ["south", "south-east", "east", "north-east", "north", "north-west", "west", "south-west"]
MIRROR = {"west": "east", "north-west": "north-east", "south-west": "south-east"}
ANGLE = {"east": 0, "north-east": 45, "north": 90, "north-west": 135, "west": 180, "south-west": -135,
         "south": -90, "south-east": -45}
CANVAS = 112

# The camera looks down at ELEV degrees. A step across the ground toward the top of the
# screen shows as sin(ELEV) of its length, and height as cos(ELEV).
ELEV = 40.0
SIN, COS = math.sin(math.radians(ELEV)), math.cos(math.radians(ELEV))

# The body, in pixels: u forward along the body, v to the beast's left, h up. Measured
# off the east picture (legs 24.5 px apart, feet on the ground, hips under the shell) and
# the south one (how far the feet spread).
LEGS = {"front": 24.5, "mid": 0.0, "hind": -24.5}
FOOT_V = {"front": 26.0, "mid": 30.0, "hind": 18.0}  # how far out each foot stands
BODY = {  # name: (parent, u, v, h)
    "body": (None, 0.0, 0.0, 36.0),
    "pelvis": ("body", -24.0, 0.0, 34.0),
    "rump": ("pelvis", -38.0, 0.0, 22.0),
    "chest": ("body", 24.0, 0.0, 34.0),
    "shell_top": ("body", 0.0, 0.0, 56.0),
    "neck": ("chest", 34.0, 0.0, 28.0),
    "head": ("neck", 42.0, 0.0, 18.0),
    "tusk": ("head", 54.0, 0.0, 8.0),
    # The tusks' tips, one each side, so PixelLab sees them as tusks and not as legs. Facing
    # south they hang down between the front feet, and the walk drawn without them moved them
    # like legs (Henry: "the tusks are 'walking' in the south-facing one").
    "tusk_left_base": ("head", 48.0, 7.0, 12.0),
    "tusk_left_tip": ("tusk_left_base", 56.0, 9.0, 3.0),
    "tusk_right_base": ("head", 48.0, -7.0, 12.0),
    "tusk_right_tip": ("tusk_right_base", 56.0, -9.0, 3.0),
}
ROOT_OF = {"front": "chest", "mid": "body", "hind": "pelvis"}

# The gait: a foot reaches REACH px forward and back of where it stands, and lifts LIFT px
# while it swings. Eight frames a cycle; the body moves REACH / 2 a frame, about the 3 px
# the template walk moved facing east.
FRAMES = 8
REACH = 6.0
LIFT = 4.0
GROUP_A = {("front", "left"), ("mid", "right"), ("hind", "left")}

# PixelLab drew each facing with its own tilt and size: facing south-east the body lies
# flatter than a 40-degree camera would show it. So each made facing gets its own camera
# (where the ground under the body's middle is, a scale, the tilt, and a small turn),
# fitted with the body's measurements to points read off the pictures by eye.
OBSERVED = {  # joint: (x, y) on the 112 px picture
    "east": {"head": (88, 55), "rump": (10, 50), "shell_top": (48, 25), "hind_right_foot": (24, 83),
             "mid_right_foot": (48, 88), "front_right_foot": (73, 86.5)},
    "south-east": {"head": (78, 68), "rump": (17, 43), "shell_top": (50, 28), "hind_right_foot": (15, 71.7),
                   "mid_right_foot": (31, 82.5), "front_right_foot": (54, 91.7)},
    "south": {"head": (56, 66.7), "shell_top": (56, 18), "front_right_foot": (27.5, 85),
              "front_left_foot": (84, 85), "mid_right_foot": (16.7, 71), "mid_left_foot": (94, 71)},
    "north-east": {"head": (90, 47), "rump": (10, 57), "shell_top": (55, 28), "hind_right_foot": (41, 89),
                   "mid_right_foot": (66, 84), "front_right_foot": (91, 78)},
    # North redrawn (side_masters.py redraw north): Henry, "the north sprite's facing is a
    # bit off in the first place". The first north's points were rump (63, 80), shell_top
    # (55, 18), hind feet (40, 90) and (82, 86), mid feet (17, 76) and (96, 69).
    "north": {"rump": (56, 79), "shell_top": (56, 22), "hind_left_foot": (32, 87), "hind_right_foot": (80, 87),
              "mid_left_foot": (20, 72), "mid_right_foot": (92, 72)},
}
MADE = list(OBSERVED)
FIT = OUT / "fit.json"


def fitted() -> dict:
    return json.loads(FIT.read_text()) if FIT.exists() else {}


def fit() -> None:
    """Least squares over every observed point: the body's measurements, shared, and a
    camera per made facing. A soft loss, so one badly read point can't drag the rest."""
    import numpy as np
    from scipy.optimize import least_squares
    global FOOT_V
    names = ["foot_front", "foot_mid", "foot_hind", "head_u", "head_h", "rump_u", "rump_h", "shell_h"]
    x0 = [FOOT_V["front"], FOOT_V["mid"], FOOT_V["hind"], BODY["head"][1], BODY["head"][3], BODY["rump"][1],
          BODY["rump"][3], BODY["shell_top"][3]]
    for d in MADE:
        x0 += [56.0, 70.0, 1.0, ELEV, 0.0]

    def unpack(p):
        body = dict(zip(names, p[:8]))
        cams = {d: dict(zip(["cx", "cy", "s", "elev", "turn"], p[8 + 5 * i: 13 + 5 * i])) for i, d in enumerate(MADE)}
        return body, cams

    def resid(p):
        body, cams = unpack(p)
        r = []
        for d in MADE:
            pts = project(d, skeleton(body=body), cams[d])
            for j, (ox, oy) in OBSERVED[d].items():
                r += [pts[j][0] - ox, pts[j][1] - oy]
            r += [0.5 * cams[d]["turn"]]  # a turn costs a little: keep facings near their names
        return np.array(r)

    lo = [10, 10, 5, 20, 0, -60, 0, 30] + [0, 0, 0.6, 5, -25] * len(MADE)
    hi = [50, 50, 40, 70, 40, -20, 40, 80] + [112, 112, 1.6, 75, 25] * len(MADE)
    sol = least_squares(resid, x0, bounds=(lo, hi), loss="soft_l1", f_scale=3.0)
    body, cams = unpack(sol.x)
    res = resid(sol.x)
    errs = {}
    k = 0
    for d in MADE:
        n = len(OBSERVED[d])
        e = res[k:k + 2 * n].reshape(-1, 2)
        errs[d] = {j: round(float(np.hypot(*v)), 1) for j, v in zip(OBSERVED[d], e)}
        k += 2 * n + 1
    FIT.parent.mkdir(parents=True, exist_ok=True)
    FIT.write_text(json.dumps({"body": {k: round(float(v), 2) for k, v in body.items()},
                               "cams": {d: {k: round(float(v), 3) for k, v in c.items()} for d, c in cams.items()},
                               "error_px": errs}, indent=1))
    print(json.dumps(json.loads(FIT.read_text()), indent=1))


def fit_camera(d: str) -> None:
    """Fits one facing's camera again, the body's measurements kept, for a redrawn picture."""
    import numpy as np
    from scipy.optimize import least_squares
    f = json.loads(FIT.read_text())
    body = f["body"]
    keys = ["cx", "cy", "s", "elev", "turn"]

    def resid(p):
        cam = dict(zip(keys, p))
        pts = project(d, skeleton(body=body), cam)
        r = [v for j, (ox, oy) in OBSERVED[d].items() for v in (pts[j][0] - ox, pts[j][1] - oy)]
        return np.array(r + [0.5 * cam["turn"]])

    c0 = f["cams"][d]
    sol = least_squares(resid, [c0[k] for k in keys], bounds=([0, 0, 0.6, 5, -25], [112, 112, 1.6, 75, 25]),
                        loss="soft_l1", f_scale=3.0)
    e = resid(sol.x)[:-1].reshape(-1, 2)
    f["cams"][d] = {k: round(float(v), 3) for k, v in zip(keys, sol.x)}
    f["error_px"][d] = {j: round(float(np.hypot(*v)), 1) for j, v in zip(OBSERVED[d], e)}
    FIT.write_text(json.dumps(f, indent=1))
    print(d, f["cams"][d], f["error_px"][d])


# The fitted camera lands the points it was fitted to within 4 px, but not the joints it
# wasn't: facing north it put the front legs and the head up on the shell, where the picture
# has none; facing north-east it put the near front leg's knee out on the tusk and the far
# hind foot below the rump. PixelLab draws legs where the rig says they are, so the walks
# moved legs there (Henry: "in the north animation the legs are in the wrong place. I think
# that's because of how off the rigging was from the sprite"; north-west, mirrored from
# north-east, "the front left leg is misplaced"; north-east, "the top right leg is wrong too").
#
# So a facing's rest pose is pinned to its picture. PIN holds each visible leg's joints read
# off the picture by eye: the hip where the leg comes out from under the shell (not inside
# the body, where a near leg's bone would cross the shell), the knee where it bends, the
# foot where it stands. A leg the picture hides (HIDDEN) is its near twin moved across the
# body as the fitted camera sees it, then raised until it stays inside the picture's outline
# in every frame, so PixelLab keeps it hidden. With no twin in sight, it starts from its own
# place in 3D and slides along the line to the body's middle to the outermost spot where it
# stays hidden: hidden, but not buried. A joint left unpinned moves with the pinned
# joints of its own leg, or of the body. The gait still comes from the 3D rig: each frame is
# the pinned rest pose plus the rig's own movement in that frame.
PIN = {
    "north": {
        "shell_top": (56, 22), "rump": (56, 79), "neck": (56, 36), "head": (56, 31), "tusk": (56, 28),
        "hind_left_hip": (34, 66), "hind_left_knee": (33, 76), "hind_left_foot": (32, 87),
        "hind_right_hip": (78, 66), "hind_right_knee": (79, 76), "hind_right_foot": (80, 87),
        "mid_left_hip": (31, 56), "mid_left_knee": (25, 64), "mid_left_foot": (20, 72),
        "mid_right_hip": (81, 56), "mid_right_knee": (87, 64), "mid_right_foot": (92, 72),
        "front_left_hip": (31, 43), "front_left_knee": (26, 50), "front_left_foot": (25, 58),
        "front_right_hip": (81, 43), "front_right_knee": (86, 50), "front_right_foot": (87, 58),
    },
    "north-east": {
        "head": (90, 47), "rump": (10, 57), "shell_top": (55, 28),
        "hind_right_hip": (40, 67), "hind_right_knee": (40, 78), "hind_right_foot": (40, 89),
        "mid_right_hip": (62, 62), "mid_right_knee": (62, 74), "mid_right_foot": (65, 86),
        "front_right_hip": (79, 58), "front_right_knee": (85, 68), "front_right_foot": (90, 79),
        "tusk": (92, 52.5), "tusk_right_base": (87.5, 53.5), "tusk_right_tip": (97, 59.5),
        "tusk_left_base": (86, 49), "tusk_left_tip": (89, 51.5),
    },
    # The tusks, pinned for the dig, which moves them most. The 3D rig's tusks hang short and
    # straight down, where the pictures' curl forward and up, so facing north-east, east and
    # south-east its tusk joints sat out in empty space below the drawn tusks, where PixelLab
    # could grow something (the dig drawn from text grew a trunk facing north-east). So the
    # tusk joint sits on the chin, each tusk's base where it leaves the face, and its tip at
    # the bottom of its curl, the part that digs: a bone straight to the curled-up point would
    # cross the empty middle of the curl. Facing north-east the far tusk is hidden behind the
    # face, so its joints sit inside the face. East and south-east pin only the tusks.
    "east": {
        "tusk": (89, 65), "tusk_right_base": (83.5, 66.5), "tusk_right_tip": (93, 75.5),
        "tusk_left_base": (94, 64.5), "tusk_left_tip": (101, 63),
    },
    "south-east": {
        "tusk": (80, 74.5), "tusk_right_base": (70, 72.5), "tusk_right_tip": (76.5, 85.5),
        "tusk_left_base": (88.5, 70.5), "tusk_left_tip": (94, 77),
    },
    # Facing south the hind legs are behind the body. The fitted camera put their knees on the
    # shell's outline, and the first walk grew a pair of legs out of the shell's upper sides.
    # They're left at their place in 3D and moved just inside the outline (HIDDEN). Placed by
    # hand deep inside the shell, Henry: "The green one appears too far inside the shell and
    # the blue one doesn't meet the leg at the point the leg meets the body". So the front
    # hips sit where the front legs meet the body, at the shell's lower corners. The two
    # hanging shapes either side of the chin are the tusks (too close together for feet), so
    # the rig's tusk joint sits on the chin, and each tusk has a base where it leaves the
    # head and a tip where it hangs.
    "south": {
        "shell_top": (56, 18), "head": (56, 66), "tusk": (56, 79),
        "tusk_right_base": (46, 69), "tusk_right_tip": (44, 87), "tusk_left_base": (66, 69), "tusk_left_tip": (68, 87),
        "front_right_hip": (31, 55), "front_right_knee": (31, 69), "front_right_foot": (29, 86),
        "front_left_hip": (81, 55), "front_left_knee": (81, 69), "front_left_foot": (83, 86),
        # The hind legs aren't hidden after all. Henry marked where they are, on the rounded
        # bump at each upper side of the shell: hip (29, 44), knee (23, 48), foot (23, 58.5),
        # and the same on the right. Facing north that bump was already read as the far legs;
        # facing south it had been misread as the top of the middle leg. So the middle leg's
        # hip moves down below the bump, where the leg meets the body, as facing north.
        "hind_right_hip": (30, 44), "hind_right_knee": (24, 48), "hind_right_foot": (24, 58),
        "hind_left_hip": (82, 44), "hind_left_knee": (88, 48), "hind_left_foot": (88, 58),
        "mid_right_hip": (29, 57), "mid_right_knee": (22, 63), "mid_right_foot": (16, 72),
        "mid_left_hip": (83, 57), "mid_left_knee": (90, 63), "mid_left_foot": (96, 72),
    },
}
HIDDEN = {"north-east": {"front_left", "mid_left", "hind_left"}}
TUCK = 2  # px a hidden foot or knee stays inside the picture's outline
LEG_JOINTS = ("hip", "knee", "foot")


def _twin(leg: str) -> str:
    place, side = leg.split("_")
    return f"{place}_{'right' if side == 'left' else 'left'}"


def _swap(name: str) -> str:
    return name.replace("_left_", "_@_").replace("_right_", "_left_").replace("_@_", "_right_")


def rest2d(d: str) -> dict[str, tuple[float, float]] | None:
    """The rest pose on the picture: pinned where PIN says, otherwise projected and moved with
    its pinned neighbours. None for a facing with no pins. The west side's is its east-side
    twin's, mirrored, with left and right swapped."""
    if d in MIRROR:
        src = rest2d(MIRROR[d])
        return None if src is None else {_swap(n): (CANVAS - x, y) for n, (x, y) in src.items()}
    if d not in PIN:
        return None
    pins = PIN[d]
    proj = {n: (x, y) for n, (x, y, _) in project(d, skeleton()).items()}

    def mean_off(names):
        offs = [(pins[n][0] - proj[n][0], pins[n][1] - proj[n][1]) for n in names if n in pins]
        return (sum(o[0] for o in offs) / len(offs), sum(o[1] for o in offs) / len(offs)) if offs else (0.0, 0.0)

    body_off = mean_off([n for n in BODY if n not in ("head", "neck", *TUSKS)])
    out = {}
    for n, p in proj.items():
        if n in pins:
            out[n] = tuple(map(float, pins[n]))
            continue
        leg = n.rsplit("_", 1)[0] if n.rsplit("_", 1)[-1] in LEG_JOINTS else None
        dx, dy = mean_off([f"{leg}_{j}" for j in LEG_JOINTS]) if leg else body_off
        if leg and dx == dy == 0.0:
            dx, dy = body_off
        out[n] = (p[0] + dx, p[1] + dy)
    if d in HIDDEN:
        inside = outline(d)
        mx, my = inside.middle
        for leg in HIDDEN[d]:
            tw = _twin(leg)
            if f"{tw}_foot" in pins and tw not in HIDDEN[d]:
                # Across the body as the camera sees it: the far foot from the near one, projected,
                # then raised until hidden.
                sx = proj[f"{leg}_foot"][0] - proj[f"{tw}_foot"][0]
                sy = proj[f"{leg}_foot"][1] - proj[f"{tw}_foot"][1]
                base = {j: (out[f"{tw}_{j}"][0] + sx, out[f"{tw}_{j}"][1] + sy) for j in LEG_JOINTS}
                way, steps = (0.0, -1.0), range(0, 81)
            else:
                # Its own place in 3D, slid along the line to the body's middle to the outermost
                # spot where it stays hidden in every frame: up to 8 px out, or in as far as it
                # must. Henry, on a south rig whose hind legs sat 6 px inside the shell's edge:
                # "now the knee is back to being too far inside the body".
                base = {j: out[f"{leg}_{j}"] for j in LEG_JOINTS}
                fx, fy = base["knee"]
                n = math.hypot(mx - fx, my - fy) or 1.0
                way, steps = ((mx - fx) / n, (my - fy) / n), range(-16, 81)
            moves = [motion(d, k / FRAMES) for k in range(FRAMES)]
            for step in steps:
                ox, oy = way[0] * step / 2, way[1] * step / 2
                if all(inside(base[j][0] + ox + mv[f"{leg}_{j}"][0], base[j][1] + oy + mv[f"{leg}_{j}"][1])
                       for mv in moves for j in ("knee", "foot")):
                    break
            for j in LEG_JOINTS:
                out[f"{leg}_{j}"] = (base[j][0] + ox, base[j][1] + oy)
    return out


def motion(d: str, phase: float, act: str = "walk") -> dict[str, tuple[float, float]]:
    """How far each joint moves on the picture from the rest pose at this phase: the 3D
    gait and body motion (or the dig, or the lunge), projected."""
    a = project(d, skeleton())
    b = project(d, posed(phase, act, d))
    return {n: (b[n][0] - a[n][0], b[n][1] - a[n][1]) for n in a}


def outline(d: str):
    """A test for a point lying TUCK px or more inside the standing picture's outline."""
    from PIL import ImageFilter
    a = picture(d).getchannel("A").point(lambda v: 255 if v > 0 else 0)
    a = a.filter(ImageFilter.MinFilter(2 * TUCK + 1))

    def inside(x: float, y: float) -> bool:
        return 0 <= x < CANVAS and 0 <= y < CANVAS and a.getpixel((int(x), int(y))) > 0

    box = a.getbbox()
    inside.middle = ((box[0] + box[2]) / 2, (box[1] + box[3]) / 2)
    return inside


def skeleton(phase: float | None = None, body: dict | None = None) -> dict[str, tuple[str | None, float, float, float]]:
    """Every joint in 3D: name -> (parent, u, v, h). phase None is the standing pose. body
    holds the fitted measurements (fit.json's, unless given)."""
    b = body if body is not None else fitted().get("body")
    j = dict(BODY)
    foot_v = dict(FOOT_V)
    if b:
        foot_v = {"front": b["foot_front"], "mid": b["foot_mid"], "hind": b["foot_hind"]}
        j["head"] = ("neck", b["head_u"], 0.0, b["head_h"])
        j["neck"] = ("chest", (24.0 + b["head_u"]) / 2, 0.0, (34.0 + b["head_h"]) / 2 + 4)
        j["tusk"] = ("head", b["head_u"] + 12.0, 0.0, max(b["head_h"] - 10.0, 0.0))
        for side, sgn in (("left", 1.0), ("right", -1.0)):
            j[f"tusk_{side}_base"] = ("head", b["head_u"] + 6.0, 7.0 * sgn, max(b["head_h"] - 6.0, 4.0))
            j[f"tusk_{side}_tip"] = (f"tusk_{side}_base", b["head_u"] + 14.0, 9.0 * sgn, 3.0)
        j["rump"] = ("pelvis", b["rump_u"], 0.0, b["rump_h"])
        j["shell_top"] = ("body", 0.0, 0.0, b["shell_h"])
    for place, u0 in LEGS.items():
        for side, sgn in (("left", 1.0), ("right", -1.0)):
            fv = foot_v[place] * sgn
            du, lift = 0.0, 0.0
            if phase is not None:
                p = (phase + (0.0 if (place, side) in GROUP_A else 0.5)) % 1.0
                if p < 0.5:  # down, pushing back
                    du = REACH * (1 - 4 * p)
                else:  # swinging forward, lifted
                    du = REACH * (-1 + 4 * (p - 0.5))
                    lift = LIFT * math.sin(math.pi * (p - 0.5) / 0.5)
            n = f"{place}_{side}"
            j[f"{n}_hip"] = (ROOT_OF[place], u0, fv * 0.55, 27.0)
            # The knee stands 3 px inside the foot: the legs splay down and out, as drawn (facing
            # south the middle leg's foot is 5 px outside its knee, the front leg's 2 px). It
            # first stood 3 px outside; Henry, on south's hind legs placed from 3D: "The green
            # leg's foot is inward from the joint above it, but it looks like it should be outward".
            j[f"{n}_knee"] = (f"{n}_hip", u0 + du * 0.5, fv - 3.0 * sgn, 15.0 + lift * 1.2)
            j[f"{n}_foot"] = (f"{n}_knee", u0 + du, fv, lift)
    return j if phase is None else carry(j, phase)


# The body rides the legs (Henry, on the first drawn walk: "the body is unnaturally still").
# A tripod gait has two touchdowns a cycle, at phase 0 and 0.5, when one set of three feet
# takes the weight from the other. The body sinks at each and rises between (BOB). It rolls
# toward the side with two feet down, and shifts a little that way (ROLL, SWAY): group A
# has two left feet, group B two right. The head nods a frame behind the body (NOD).
#
# Henry, on the walk in eight facings: "the south-east and south-west animations currently
# look more natural than the E, NE, NW, and W ones, because in addition to the up and down
# bobbing of the body, there's a very slight lateral sway as well". The roll and sway are
# across the body, so they show sideways on screen facing north, south and the southern
# diagonals, but facing east and west they point into the screen and don't show (Claude's
# measure of the drawn walks: the shell moved 1.4 px sideways facing south-east, 0.3 px
# facing east). A surge along the body was tried for east and west (the body dropping back
# 1.5 px at each touchdown and catching up), and taken out. Henry: "It looks like we added
# forward-backward motion to the body. That's not what we wanted. We wanted a subtle
# left-right sway like the SE and SW have. I think bob-only is better than the one with
# added forward-backward motion."
BOB = 1.5  # px up and down
ROLL = math.radians(4.0)
SWAY = 0.8  # px sideways
NOD = 1.0  # px, the head's own dip, on top of the body's
ROLL_AXIS = 27.0  # height the body rolls about: the hips'
TUSKS = ("tusk", "tusk_left_base", "tusk_left_tip", "tusk_right_base", "tusk_right_tip")
BODY_JOINTS = {"body", "pelvis", "rump", "chest", "shell_top", "neck", "head", *TUSKS}


def carry(j: dict, phase: float) -> dict:
    """Moves the body, the hips fully and the knees half, with the gait; feet stay put."""
    bob = -BOB * math.cos(4 * math.pi * phase)  # lowest at the touchdowns
    roll = -ROLL * math.sin(2 * math.pi * phase)  # left side down while group A stands
    sway = SWAY * math.sin(2 * math.pi * phase)
    nod = -NOD * math.sin(4 * math.pi * phase)  # the bob, a frame (an eighth of a cycle) later
    out = {}
    for name, (parent, u, v, h) in j.items():
        w = 1.0 if name in BODY_JOINTS or name.endswith("_hip") else 0.5 if name.endswith("_knee") else 0.0
        if w:
            v += w * sway
            a = w * roll
            dv, dh = v, h - ROLL_AXIS
            v, h = dv * math.cos(a) - dh * math.sin(a), ROLL_AXIS + dh * math.cos(a) + dv * math.sin(a)
            h += w * bob + (nod if name == "head" or name in TUSKS else 0.0)
        out[name] = (parent, u, v, h)
    return out


# The dig, its work (building, gathering, repairing). Asked how it should work, Henry: "Digs
# with its tusks". The first dig, drawn by PixMiniMax from text, made things up: "dirt and stuff
# is being hallucinated in and the north facing one hallucinates some kind of tail. NE
# hallucinates a trunk." Henry: "Use the rig". So here the legs stay planted, the front of the
# body dips, and the head lowers, reaching forward, and pitches down until the tusk tips go
# into the ground; then it rakes them back and lifts. One dig a loop of FRAMES frames, from the
# standing pose and back to it: work loops while the unit works.
DIG_DOWN = [0.0, 0.45, 0.85, 1.0, 1.0, 0.75, 0.35, 0.1]  # how far down the head is, per frame
DIG_REACH = [0.0, 0.4, 0.9, 1.0, 0.2, -0.6, -0.5, -0.15]  # forward (+) or raked back (-), per frame
DIG_HEAD = 5.0  # px the head lowers at the bottom
DIG_FWD = 2.5  # px it reaches forward, and rakes back
DIG_PITCH = math.radians(8.0)  # nose down, about the head
DIG_SINK = {"chest": 2.0, "body": 1.0, "pelvis": 0.3}  # px the body sinks, front most
SINK_OF = {"chest": "chest", "neck": "chest", "body": "body", "shell_top": "body", "pelvis": "pelvis",
           "rump": "pelvis", "front": "chest", "mid": "body", "hind": "pelvis"}
HEAD_CHAIN = ("head", *TUSKS)
# Facing east the tusks came down to 2 px above the feet's ground line, and PixelLab drew a grey
# scrape where they met it (twice: faint, then, with the text naming no ground and "no scrape
# marks", heavier). Henry: "for the east, we will need one without the scrape". So facing east
# (and west, mirrored) the head lowers and pitches less, and the tusks stop short of the ground.
DIG_DEPTH = {"east": 0.55}
# Facing north the head is hidden behind the shell. Its joints were first held still there
# while the body dipped, but PixelLab, told to dig with the tusks, drew a face with tusks at the
# rear, as the text dig had grown a tail. Henry: "maybe just a slight lunge when facing north,
# same lunge as the others, but without the head motion or digging prompt". So facing north
# the whole body lunges forward by the head's reach, in the dig's timing, the front dipping as
# in the others, the feet planted, the head carried along with the chest. It eases back rather
# than raking back past the start, which seen from behind dropped the whole body 2.6 px, more
# than the lunge itself moved it (Claude's measure).
# Its near hind legs rose 1.4 px with the body; Henry: "i think the back legs can bob a bit less
# to match the others". In the dig they hardly move. So the legs' hips (and knees, half) take
# only a share of the lunge by place, the hind ones least, while the shell takes all of it.
WORK_ACT = {"north": "lunge"}
LUNGE_REACH = [0.0, 0.4, 0.9, 1.0, 0.7, 0.35, 0.1, 0.0]  # forward, per frame: the dig's reach, eased back
LUNGE_LEGS = {"front": 1.0, "mid": 0.7, "hind": 0.4}  # the share of the lunge a leg's hip takes


def dig_skeleton(phase: float, depth: float = 1.0) -> dict[str, tuple[str | None, float, float, float]]:
    """Every joint in 3D in the dig at this phase (k / FRAMES): the standing pose, the feet
    where they stand. depth scales how far the head lowers and pitches (DIG_DEPTH)."""
    k = int(round(phase * FRAMES)) % FRAMES
    down, reach = DIG_DOWN[k], DIG_REACH[k]
    j = skeleton()
    out = {}
    for name, (parent, u, v, h) in j.items():
        part = name.split("_")[0]
        sink = DIG_SINK[SINK_OF.get(name, SINK_OF.get(part, "body"))] * down
        if name.endswith("_foot"):
            sink = 0.0
        elif name.endswith("_knee"):
            sink *= 0.5
        elif name == "neck":
            sink += 0.5 * DIG_HEAD * depth * down
            u += 0.5 * DIG_FWD * reach
        out[name] = (parent, u, v, h - sink)
    # The head and tusks: lowered and moved with the reach, then pitched about the head.
    hu, hv, hh = j["head"][1], j["head"][2], j["head"][3]
    sink = DIG_SINK["chest"] * down + DIG_HEAD * depth * down
    a = DIG_PITCH * depth * down
    for name in HEAD_CHAIN:
        parent, u, v, h = j[name]
        du, dh = u - hu, h - hh
        du, dh = du * math.cos(a) + dh * math.sin(a), dh * math.cos(a) - du * math.sin(a)
        out[name] = (parent, hu + du + DIG_FWD * reach, v, hh + dh - sink)
    return out


def lunge_skeleton(phase: float, reach: list[float] = LUNGE_REACH, down: list[float] = DIG_DOWN,
                   size: float = DIG_FWD, legs: dict[str, float] = LUNGE_LEGS
                   ) -> dict[str, tuple[str | None, float, float, float]]:
    """Every joint in 3D in north's lunge at this phase: the body moved forward by size px
    times reach, and sunk as in the dig by down (raised where it's negative), the head and
    neck with the chest, the hips by their legs' share, the knees half, the feet where they
    stand. The dig's by default; the gore's is bigger."""
    k = int(round(phase * FRAMES)) % FRAMES
    dn, rc = down[k], reach[k]
    out = {}
    for name, (parent, u, v, h) in skeleton().items():
        part = name.split("_")[0]
        key = "chest" if name in ("neck", *HEAD_CHAIN) else SINK_OF.get(name, SINK_OF.get(part, "body"))
        sink, fwd = DIG_SINK[key] * dn, size * rc
        if name.endswith(("_hip", "_knee")):
            fwd *= legs[part]
        if name.endswith("_foot"):
            sink = fwd = 0.0
        elif name.endswith("_knee"):
            sink, fwd = sink / 2, fwd / 2
        out[name] = (parent, u + fwd, v, h - sink)
    return out


# The gore, its melee attack. Henry: "Yes, gore first", to Claude's idea: it lowers its head,
# lunges half a step forward, and hooks its tusks up and through, then settles back. It's the
# dig's motion with a lunge and a hook, so it's drawn from the rig as the dig had to be: from
# text, the animation that moved the head made parts up. Facing east (and west) the head goes
# down only as far as the dig's there (DIG_DEPTH), keeping the tusks off the ground; facing
# north, where the head is hidden, the body lunges on its own, as in the dig.
# The first rig (a 3 px lunge, a 12 degree hook), Henry: "i don't think it's vicious enough".
# So it rears back, cocking its head, then drives its head down and lunges twice as far, the
# legs following; then rips the tusks up 22 degrees past level with a twist of the head, the
# front of the body rearing up with them, and holds it a frame before it settles.
GORE_DOWN = [0.0, -0.3, 1.0, 0.7, -0.8, -0.9, -0.3, -0.05]  # head (and front) lowered (+) or raised (-)
GORE_PITCH = [0.0, -0.4, 1.0, 0.6, -1.0, -0.9, -0.3, -0.05]  # nose down (+), or up (-): cocked, then the rip
GORE_LUNGE = [0.0, -0.6, 0.3, 1.0, 1.0, 0.8, 0.35, 0.05]  # the body forward (+) or reared back (-)
GORE_ROLL = [0.0, 0.0, 0.0, 0.3, 1.0, 0.7, 0.2, 0.0]  # the head's twist in the rip
GORE_HEAD = 6.0  # px the head lowers at the bottom
GORE_PITCH_MAX = math.radians(22.0)
GORE_ROLL_MAX = math.radians(15.0)
GORE_FWD = 6.0  # px the body lunges
GORE_REACH = 4.0  # px the head reaches beyond the body
GORE_LEGS = {"front": 1.0, "mid": 0.8, "hind": 0.6}  # the share of the lunge a leg's hip takes
GORE_ACT = {"north": "gore_lunge"}
# Facing east and north-east the head is at the picture's edge, and the tusks went off it, so
# the lunge there is smaller, keeping every joint 3 px inside the 112 px picture; and facing
# east the tusks go down no further than in the dig there (5.4 px), which kept them off the
# ground, and swing up less in the rip, for the room.
GORE_ROOM = {"east": 0.5, "north-east": 0.8}
GORE_DEPTH = {"east": 0.35}


def gore_skeleton(phase: float, depth: float = 1.0, room: float = 1.0
                  ) -> dict[str, tuple[str | None, float, float, float]]:
    """Every joint in 3D in the gore at this phase: the body lunged, its front sunk or reared
    with the head, the head and tusks lowered or raised, reaching, pitched and twisted about
    the head, the hips by their legs' share, the knees half, the feet where they stand. depth
    as in the dig; room scales the lunge."""
    k = int(round(phase * FRAMES)) % FRAMES
    down, pitch, lunge, roll = GORE_DOWN[k], GORE_PITCH[k], GORE_LUNGE[k], GORE_ROLL[k]
    j = skeleton()
    out = {}
    for name, (parent, u, v, h) in j.items():
        part = name.split("_")[0]
        sink, fwd = DIG_SINK[SINK_OF.get(name, SINK_OF.get(part, "body"))] * down, GORE_FWD * room * lunge
        if name.endswith(("_hip", "_knee")):
            fwd *= GORE_LEGS[part]
        if name.endswith("_foot"):
            sink = fwd = 0.0
        elif name.endswith("_knee"):
            sink, fwd = sink / 2, fwd / 2
        elif name == "neck":
            sink += 0.5 * GORE_HEAD * depth * down
            fwd += 0.5 * GORE_REACH * room * lunge
        out[name] = (parent, u + fwd, v, h - sink)
    hu, hv, hh = j["head"][1], j["head"][2], j["head"][3]
    sink = DIG_SINK["chest"] * down + GORE_HEAD * depth * down
    a, r = GORE_PITCH_MAX * depth * pitch, GORE_ROLL_MAX * roll
    for name in HEAD_CHAIN:
        parent, u, v, h = j[name]
        du, dv, dh = u - hu, v - hv, h - hh
        du, dh = du * math.cos(a) + dh * math.sin(a), dh * math.cos(a) - du * math.sin(a)
        dv, dh = dv * math.cos(r) - dh * math.sin(r), dh * math.cos(r) + dv * math.sin(r)
        out[name] = (parent, hu + du + (GORE_FWD + GORE_REACH) * room * lunge, hv + dv, hh + dh - sink)
    return out


# The jump. Henry (2026-12-09): "let's do the mega beast's jump and then we'll be 'sprite
# complete'". A jump is drawn in place and the game moves the unit across the cliff
# (design/sprite-sheets.md, section 4): the scout's and the Dinosaur's, from text, passed as a
# standing frame, crouch frames, frames in the air and landing frames, the air ones being those
# whose feet lift at least a quarter of the highest lift (and 2 px). Here, on the rig: it stands,
# crouches twice as low, springs up nose-first, its legs pushing off behind it then folding up under
# it at the top, comes down front-first with its legs reaching for the ground, lands heavily,
# sinking lower than it crouched, and rises back toward standing. The tusks hang 3 px above the
# ground standing, so as the body sinks the head lifts, keeping their tips TUSK_CLEAR px off it:
# facing east the dig's tusks that came within 2 px of the ground were drawn scraping it. In the air each foot is placed
# from its hip (JUMP_LEG below it), and on the ground where it stands; each knee is placed by its
# two-bone reach, bent out from the body as standing, so the legs keep their lengths. Claude's
# numbers.
JUMP_BODY = [0.0, -3.0, -6.0, 7.5, 10.0, 6.0, -5.0, -1.5]  # px the body rises (+) or sinks (-)
JUMP_AIR = [False, False, False, True, True, True, False, False]  # off the ground
JUMP_LEG = [27.0, 27.0, 27.0, 26.5, 23.0, 26.0, 27.0, 27.0]  # in the air, px a foot hangs below its hip
JUMP_TUCK = [0.0, 0.0, 0.0, 0.1, 1.0, 0.3, 0.0, 0.0]  # how far the feet draw in toward the body, in the air
JUMP_SWING = [0.0, 0.0, 0.0, -3.0, 0.0, 2.0, 0.0, 0.0]  # px the feet trail back (-), or reach forward (+)
JUMP_PITCH = [0.0, -1.0, -2.0, 6.0, 3.0, -4.0, -2.0, -0.5]  # degrees, nose up (+) or down (-)
# Leaving the ground, the hind feet lift least; the demo counts a frame as in the air only if its
# feet lift a quarter of their highest lift (jumps.rs), so they lift 3 px or more on the picture there.
JUMP_HEAD = [0.0, 1.0, 2.0, -1.0, 0.0, 1.0, 2.0, 0.5]  # px the head dips (+) on its own, with the body's motion
JUMP_TUCK_IN = 0.2  # the share of a foot's reach out from its hip it draws in, fully tucked
# The way a knee bends: out from the body, as standing; in the air out and down, so the folded legs
# stay under the body (bent out and up, at the top of the jump the far legs' knees came out above
# the shell's outline facing south and north).
KNEE_OUT = 0.2
KNEE_OUT_AIR = -0.5
TUSK_CLEAR = 2.0  # px the tusks' tips stay above the ground
JUMP_CENTRE = ("body", 0.0, 36.0)  # what the body pitches about: under the shell's middle (u, h)


def jump_skeleton(phase: float) -> dict[str, tuple[str | None, float, float, float]]:
    """Every joint in 3D in frame k = phase * FRAMES of the jump."""
    import rig_beetle1 as RB
    k = int(round(phase * FRAMES)) % FRAMES
    j = skeleton()
    if k == 0:
        return j
    lift, a = JUMP_BODY[k], math.radians(JUMP_PITCH[k])
    _, cu, ch = JUMP_CENTRE

    def carried(u: float, h: float) -> tuple[float, float]:
        du, dh = u - cu, h - ch
        return cu + du * math.cos(a) - dh * math.sin(a), ch + dh * math.cos(a) + du * math.sin(a) + lift

    out = {}
    for name, (parent, u, v, h) in j.items():
        if name in BODY_JOINTS or name.endswith("_hip"):
            u, h = carried(u, h)
            if name == "head" or name in TUSKS:
                h -= JUMP_HEAD[k]
            elif name == "neck":
                h -= JUMP_HEAD[k] / 2
        out[name] = (parent, u, v, h)
    low = min(out[f"tusk_{s}_tip"][3] for s in ("left", "right"))
    if low < TUSK_CLEAR:
        for name in ("neck", *HEAD_CHAIN):
            parent, u, v, h = out[name]
            out[name] = (parent, u, v, h + (TUSK_CLEAR - low) * (0.5 if name == "neck" else 1.0))
    for place in LEGS:
        for side in ("left", "right"):
            n = f"{place}_{side}"
            hip0, knee0, foot0 = (j[f"{n}_{p}"][1:] for p in LEG_JOINTS)
            hip = out[f"{n}_hip"][1:]
            if JUMP_AIR[k]:
                reach = foot0[1] - hip0[1]
                foot = (hip[0] + JUMP_SWING[k], hip[1] + reach * (1 - JUMP_TUCK_IN * JUMP_TUCK[k]), hip[2] - JUMP_LEG[k])
            else:
                foot = foot0
            knee, foot = RB.ik(hip, foot, math.dist(hip0, knee0), math.dist(knee0, foot0),
                               (0.0, 1.0 if side == "left" else -1.0, KNEE_OUT_AIR if JUMP_AIR[k] else KNEE_OUT))
            out[f"{n}_knee"] = (f"{n}_hip", *knee)
            out[f"{n}_foot"] = (f"{n}_knee", *foot)
    return out


def posed(phase: float | None, act: str = "walk", d: str | None = None) -> dict[str, tuple[str | None, float, float, float]]:
    """The skeleton in 3D for an act (walk, dig, lunge, gore, gore_lunge or jump) at this
    phase, facing d; standing if None."""
    if phase is None or act == "walk":
        return skeleton(phase)
    if act in ("jump", "jump_north"):
        return jump_skeleton(phase)
    depth = DIG_DEPTH.get(MIRROR.get(d, d), 1.0)
    if act == "dig":
        return dig_skeleton(phase, depth)
    if act == "gore":
        side = MIRROR.get(d, d)
        return gore_skeleton(phase, GORE_DEPTH.get(side, depth), GORE_ROOM.get(side, 1.0))
    if act == "gore_lunge":
        return lunge_skeleton(phase, GORE_LUNGE, GORE_DOWN, GORE_FWD, GORE_LEGS)
    return lunge_skeleton(phase)


def camera(d: str) -> dict:
    """A facing's fitted camera; the west side's is its east-side twin's, mirrored."""
    cams = fitted().get("cams", {})
    if d in MIRROR:
        c = dict(cams[MIRROR[d]])
        c["cx"], c["turn"] = CANVAS - c["cx"], -c["turn"]
        return c
    return cams[d]


def project(d: str, j: dict, cam: dict | None = None) -> dict[str, tuple[float, float, float]]:
    """name -> (x, y, nearness) on the canvas. Nearness is toward the camera, in px."""
    c = cam if cam is not None else camera(d)
    a = math.radians(ANGLE[d] + c["turn"])
    fx, fy = math.cos(a), math.sin(a)  # forward on the ground: east is +x, north is +y
    lx, ly = -fy, fx  # the beast's left
    sn, cs = math.sin(math.radians(c["elev"])), math.cos(math.radians(c["elev"]))
    out = {}
    for name, (_, u, v, h) in j.items():
        gx, gy = u * fx + v * lx, u * fy + v * ly
        out[name] = (c["cx"] + c["s"] * gx, c["cy"] - c["s"] * (gy * sn + h * cs), c["s"] * (-gy * cs + h * sn))
    return out


def ground_near(d: str, j: dict) -> dict[str, float]:
    """How far each joint is toward the camera across the ground, from under the body's
    middle, ignoring height. (Counting height too made a high hip "near" and its foot "far"
    on one leg, Henry's "a mix on one leg of green and blue".)"""
    c = camera(d)
    a = math.radians(ANGLE[d] + c["turn"])
    fy, ly = math.sin(a), math.cos(a)
    return {name: -(u * fy + v * ly) for name, (_, u, v, h) in j.items()}


def leg_sides(d: str) -> dict[str, str]:
    """Each leg's side from the camera, one for the whole leg, from where its foot stands:
    near or far. Only the middle pair facing north or south stands level with the body, and
    gets mid. (PixelLab describes mid as "the middle, e.g. a spine or tail", so it isn't
    stretched to the diagonals' legs, which stand a little in front or behind.)"""
    g = ground_near(d, skeleton())
    out = {}
    for place in LEGS:
        for side in ("left", "right"):
            n = g[f"{place}_{side}_foot"]
            beside = place == "mid" and d in ("north", "south")
            out[f"{place}_{side}"] = "mid" if beside else "near" if n > 0 else "far"
    return out


def side_of(name: str, legs: dict[str, str]) -> str:
    if name.startswith("tusk_"):  # a tusk is on its front leg's side
        return legs[f"front_{name.split('_')[1]}"]
    return legs.get("_".join(name.split("_")[:2]), "mid")


def rig(d: str) -> list[dict]:
    """The joints, parents first, with which side of the body each is on, seen from the camera."""
    legs = leg_sides(d)
    return [{"name": name, "parent": parent, "side": side_of(name, legs)}
            for name, (parent, *_rest) in skeleton().items()]


def keypoints(d: str, phase: float | None = None, act: str = "walk") -> list[dict]:
    """Each joint on the canvas, its draw order (near legs 2, body and beside-legs 1, far
    legs 0, the same in every frame) and its depth (128 under the body's middle, higher
    toward the camera, across the ground). act is walk, dig or lunge."""
    j = posed(phase, act, d)
    pts = project(d, j)
    rest = rest2d(d)
    if rest is not None:  # pinned to the picture; the rig supplies the movement
        mv = motion(d, phase, act) if phase is not None else {n: (0.0, 0.0) for n in pts}
        pts = {n: (rest[n][0] + mv[n][0], rest[n][1] + mv[n][1], pts[n][2]) for n in pts}
    if act in ("jump", "jump_north") and phase is not None and rest is not None:
        pts = keep_hidden(d, pts, rest)
    g = ground_near(d, j)
    legs = leg_sides(d)
    z_of = {"near": 2, "mid": 1, "far": 0}
    kps = []
    for name, (x, y, _) in pts.items():
        kps.append({"x": round(min(max(x / CANVAS, 0), 1), 4), "y": round(min(max(y / CANVAS, 0), 1), 4),
                    "label": name, "z_index": z_of[side_of(name, legs)],
                    "depth": round(min(max(128 + 2.0 * g[name], 0), 255), 1)})
    return kps


def keep_hidden(d: str, pts: dict, rest: dict) -> dict:
    """The far legs' knees and feet that the standing picture hides stay hidden: each one that
    would come out of the picture's outline, carried with the body, is moved toward the body's
    middle until it's back inside. In the jump, facing south, the hind knees bent out past the
    shell's sides by up to 8 px as the body sank and rose (Claude's measure); Henry, of the 1x1
    beetle's shot facing north: "north needs the shell to obscure everything"."""
    inside = outline(d)
    legs = leg_sides(d)
    bx, by = pts["body"][0] - rest["body"][0], pts["body"][1] - rest["body"][1]
    out = dict(pts)
    for n, (x, y, near) in pts.items():
        leg = "_".join(n.split("_")[:2])
        if legs.get(leg) != "far" or not n.endswith(("_knee", "_foot")) or not inside(*rest[n]):
            continue
        tx, ty = pts["body"][0], pts["body"][1]
        steps = int(math.hypot(tx - x, ty - y) * 2) + 1
        for s in range(steps + 1):
            px, py = x + (tx - x) * s / steps, y + (ty - y) * s / steps
            if inside(px - bx, py - by):
                break
        out[n] = (px, py, near)
    return out


def picture(d: str) -> Image.Image:
    return Image.open(STANCE / f"{d}.png").convert("RGBA")


def draw(im: Image.Image | None, d: str, kps: list[dict], scale: int = 4) -> Image.Image:
    bg = Image.new("RGBA", (CANVAS * scale, CANVAS * scale), (150, 125, 90, 255))
    if im is not None:
        faint = im.resize(bg.size, Image.NEAREST)
        bg.alpha_composite(faint)
    dr = ImageDraw.Draw(bg)
    at = {k["label"]: (k["x"] * CANVAS * scale, k["y"] * CANVAS * scale, k["z_index"]) for k in kps}
    joints = rig(d)

    legs = leg_sides(d)

    def colour(name: str, dot: bool) -> tuple:
        if ("_left_" in name or "_right_" in name) and not name.startswith("tusk"):  # by nearness, as PixelLab is told it
            return {"near": (30, 140, 255), "mid": (235, 235, 235), "far": (40, 200, 60)}[side_of(name, legs)]
        return (255, 220, 0) if dot else (230, 40, 40)

    width = {0: 3, 1: 3, 2: 3}
    for z in (0, 1, 2):  # far, then the body and beside-legs, then near: back to front
        for jn in joints:
            if jn["parent"] and jn["name"] in at and at[jn["name"]][2] == z:  # older rigs lack the tusk tips
                (x0, y0, _), (x1, y1, _) = at[jn["parent"]], at[jn["name"]]
                dr.line([(x0, y0), (x1, y1)], fill=colour(jn["name"], False), width=width[z])
        for name, (x, y, zz) in at.items():
            if zz == z:
                r = 3 + zz
                dr.ellipse((x - r, y - r, x + r, y + r), fill=colour(name, True), outline=(0, 0, 0))
    return bg


# Henry: "no need to show me left and right, it's easy to see by eye". So the colours are
# each leg's side as PixelLab gets it.
LEGEND = ("Blue: legs on the near side (drawn in front of the body).  Green: far side (behind).  "
          "White: beside the body.  Red/yellow: body, head, tusks.")


def rest_sheet() -> None:
    font = ImageFont.truetype("arial.ttf", 20)
    cells = [draw(picture(d), d, keypoints(d), 4) for d in DIRS8]
    w = cells[0].width
    out = Image.new("RGBA", (w * 4, 40 + w * 2), (60, 60, 70, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 8), "The rest pose of the 3D rig on each standing picture.  " + LEGEND, fill="white", font=font)
    for k, (d, c) in enumerate(zip(DIRS8, cells)):
        out.alpha_composite(c, ((k % 4) * w, 40 + (k // 4) * w))
        dr.text(((k % 4) * w + 8, 44 + (k // 4) * w), d, fill="yellow", font=font)
    p = HERE / "previews" / "megabeast_rig_rest.png"
    out.save(p)
    print(p)


def gait_gif() -> None:
    """The gait alone, as stick figures over faint standing pictures, all eight facings."""
    font = ImageFont.truetype("arial.ttf", 18)
    frames = []
    for k in range(FRAMES):
        sheet = Image.new("RGBA", (CANVAS * 3 * 4, CANVAS * 3 * 2 + 30), (60, 60, 70, 255))
        dr = ImageDraw.Draw(sheet)
        dr.text((8, 6), "The tripod gait in 3D, with the body riding it, in every facing.  " + LEGEND,
                fill="white", font=font)
        for n, d in enumerate(DIRS8):
            im = picture(d)
            im.putalpha(im.getchannel("A").point(lambda a: a * 0.35))
            c = draw(im, d, keypoints(d, k / FRAMES), 3)
            sheet.alpha_composite(c, ((n % 4) * c.width, 30 + (n // 4) * c.height))
            dr.text(((n % 4) * c.width + 6, 34 + (n // 4) * c.height), d, fill="yellow", font=font)
        frames.append(sheet.convert("RGB"))
    p = HERE / "previews" / "megabeast_rig_gait.gif"
    frames[0].save(p, save_all=True, append_images=frames[1:], duration=125, loop=0)
    print(p)


# Per act on the rig: its title, the act it is facing each way (by default the first), and the
# preview's name.
ACTS = {"dig": ("The dig (work)", WORK_ACT, "dig", "north lunges"),
        "gore": ("The gore (melee attack)", GORE_ACT, "gore", "north lunges"),
        "jump": ("The jump", {"north": "jump_north"}, "jump", "in place, as the game moves it across the cliff")}
HOLD = {"jump": 4}  # standing frames before each play in the previews, for an act that plays once


def act_of(kind: str, d: str) -> str:
    """The act a facing does for a kind of animation (dig or gore): north lunges instead."""
    return ACTS[kind][1].get(d, ACTS[kind][2])


def act_gif(kind: str) -> None:
    """previews/megabeast_rig_<kind>.gif: the dig or the gore as stick figures over the
    standing pictures, all eight facings, at the 10 frames a second the game plays attacks
    and work at."""
    title, _, _, note = ACTS[kind]
    font = ImageFont.truetype("arial.ttf", 18)
    frames = []
    for k in [None] * HOLD.get(kind, 0) + list(range(FRAMES)):
        sheet = Image.new("RGBA", (CANVAS * 3 * 4, CANVAS * 3 * 2 + 30), (60, 60, 70, 255))
        dr = ImageDraw.Draw(sheet)
        dr.text((8, 6), f"{title}, on the 3D rig, " + ("standing" if k is None else f"frame {k}") + f"; {note}.  "
                + LEGEND, fill="white", font=font)
        for n, d in enumerate(DIRS8):
            im = picture(d)
            im.putalpha(im.getchannel("A").point(lambda a: a * 0.45))
            c = draw(im, d, keypoints(d, None if k is None else k / FRAMES, act_of(kind, d)), 3)
            sheet.alpha_composite(c, ((n % 4) * c.width, 30 + (n // 4) * c.height))
            dr.text(((n % 4) * c.width + 6, 34 + (n // 4) * c.height), d, fill="yellow", font=font)
        frames.append(sheet.convert("RGB"))
    p = HERE / "previews" / f"megabeast_rig_{kind}.gif"
    frames[0].save(p, save_all=True, append_images=frames[1:], duration=100, loop=0)
    print(p)


DESC = ("a huge armoured beast with a broad domed shell of bone-white plates, a crest of violet crystal spines, "
        "a heavy armoured head with two long curved tusks that hang from it and stay still, and six thick stubby "
        "legs that do all the walking; blue stripes on its shell")
# The tusks' part ("that hang from it and stay still", "that do all the walking") was added
# for south's second walk, whose first had the tusks stepping like legs.


def animate(directions: list[str]) -> None:
    import pl
    from run_pl import to_img
    for d in directions:
        src = MIRROR.get(d, d)
        body = {"description": DESC, "action": "walk", "direction": d, "view": "high top-down",
                "first_frame": pl.b64(STANCE / f"{src}.png"), "first_frame_keypoints": keypoints(d),
                "rig": rig(d), "keypoints": [keypoints(d, k / FRAMES) for k in range(FRAMES)],
                "template_id": "mannequin", "seed": 1, "no_background": True}
        (OUT / d).mkdir(parents=True, exist_ok=True)
        (OUT / d / "request.json").write_text(json.dumps({k: v for k, v in body.items() if k != "first_frame"}, indent=1))
        r = pl.post("/animate-with-skeleton-v3", body, estimate=3, tag=f"rig3d_walk_{d}")
        j = pl.wait(r["background_job_id"])
        for i, x in enumerate(j["last_response"]["images"]):
            to_img(x).save(OUT / d / f"walk_{i}.png")
        print("animated", d, len(j["last_response"]["images"]), "frames, usage", j.get("usage"))
        print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


# The dig, drawn: the walk's call with the dig's poses. The tusks move with the head here, so
# the description no longer says they stay still, and the action leaves out what the text dig
# made up (Henry: "dirt and stuff is being hallucinated in").
DIG_DESC = ("a huge armoured beast with a broad domed shell of bone-white plates, a crest of violet crystal spines, "
            "a heavy armoured head with two long curved tusks that curl forward from its jaw and move only with "
            "the head, and six thick stubby legs; blue stripes on its shell")
DIG_ACTION = ("digging with its tusks: lowers its head until the tusks touch the ground, rakes them back, and "
              "lifts its head again; its six legs stay planted; no dirt, no dust, no other effects")
# East was drawn again with "lowers its head and pushes its tusks down ... nothing on the ground:
# no dirt, no dust, no scrape marks, no other effects" (dig/east_v2), and scraped more. So the
# text is the first one again, and the rig keeps east's tusks off the ground (DIG_DEPTH).
DIG_OUT = OUT / "dig"
# North's lunge: no head, no digging (Henry: "without the head motion or digging prompt").
LUNGE_DESC = ("a huge armoured beast with a broad domed shell of bone-white plates, a crest of violet crystal "
              "spines, and six thick stubby legs; blue stripes on its shell")
LUNGE_ACTION = "lunges forward slightly and settles back; its six legs stay planted; no other effects"


GORE_DESC = DIG_DESC
# The jump's words (Claude's), on the texts that worked for the scout's and the Dinosaur's jumps:
# it stays on the same spot, and ends on the starting pose. They don't name the ground.
JUMP_ACTION = ("jumps in place: crouches low on its six legs, springs up into the air nose first, its legs pushing "
               "off and then folding up under its body, comes down front first with its legs reaching down, lands "
               "heavily on all six feet and settles back to the starting pose; it stays on the same spot; no other "
               "effects")
# Facing north the same jump, in the dig's lunge's words, without the head or the nose: words for
# the head facing north drew a face on its rump.
JUMP_NORTH_ACTION = ("jumps in place: crouches low on its six legs, springs up into the air, its legs pushing off and "
                     "then folding up under its body, comes down with its legs reaching down, lands heavily on all six "
                     "feet and settles back to the starting pose; it stays on the same spot; no other effects")
GORE_ACTION = ("a vicious gore: rears back, drives its head down and lunges forward, then rips its tusks savagely "
               "upward with a twist of its head, and settles back to the starting pose; its six feet stay planted; "
               "no dirt, no dust, no blood, no other effects")
GORE_LUNGE_ACTION = ("rears back, then lunges forward violently and settles back to the starting pose; its six feet "
                     "stay planted; no other effects")
# Each act's text: (description, action).
TEXTS = {"dig": (DIG_DESC, DIG_ACTION), "lunge": (LUNGE_DESC, LUNGE_ACTION),
         "gore": (GORE_DESC, GORE_ACTION), "gore_lunge": (LUNGE_DESC, GORE_LUNGE_ACTION),
         "jump": (DIG_DESC, JUMP_ACTION), "jump_north": (LUNGE_DESC, JUMP_NORTH_ACTION)}


def animate_act(kind: str, directions: list[str]) -> None:
    """Draws the dig, the gore or the jump in each facing from the rig (north's lunge facing north):
    OUT/<kind>/<facing>/<kind>_<k>.png."""
    import pl
    from run_pl import to_img
    folder = OUT / kind
    for d in directions:
        src = MIRROR.get(d, d)
        act = act_of(kind, d)
        desc, action = TEXTS[act]
        body = {"description": desc, "action": action, "direction": d, "view": "high top-down",
                "first_frame": pl.b64(STANCE / f"{src}.png"), "first_frame_keypoints": keypoints(d),
                "rig": rig(d), "keypoints": [keypoints(d, k / FRAMES, act) for k in range(FRAMES)],
                "template_id": "mannequin", "seed": 1, "no_background": True}
        (folder / d).mkdir(parents=True, exist_ok=True)
        (folder / d / "request.json").write_text(
            json.dumps({k: v for k, v in body.items() if k != "first_frame"}, indent=1))
        r = pl.post("/animate-with-skeleton-v3", body, estimate=3, tag=f"rig3d_{act}_{d}")
        j = pl.wait(r["background_job_id"])
        for i, x in enumerate(j["last_response"]["images"]):
            to_img(x).save(folder / d / f"{kind}_{i}.png")
        print("drew", kind, d, len(j["last_response"]["images"]), "frames, usage", j.get("usage"))
        print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


# Per drawn animation: its title, and how many times it plays from each standing hold.
DRAWN = {"dig": ("The dig (work)", 2), "gore": ("The gore (melee attack)", 1), "jump": ("The jump", 1)}


def act_sheet(kind: str, scale: int = 3) -> None:
    """previews/megabeast_rig_<kind>.png: every frame of an act on the rig over the faint
    standing picture, a row for each drawn facing."""
    title, _, _, note = ACTS[kind]
    font = ImageFont.truetype("arial.ttf", 20)
    made = ["south", "south-east", "east", "north-east", "north"]
    w = CANVAS * scale
    out = Image.new("RGBA", (w * FRAMES, 64 + w * len(made)), (60, 60, 70, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 8), f"{title}, on the 3D rig, frames 0 to {FRAMES - 1}; {note}.", fill="white", font=font)
    dr.text((10, 34), LEGEND, fill="white", font=ImageFont.truetype("arial.ttf", 17))
    for r, d in enumerate(made):
        im = picture(d)
        im.putalpha(im.getchannel("A").point(lambda a: a * 0.45))
        for k in range(FRAMES):
            out.alpha_composite(draw(im, d, keypoints(d, k / FRAMES, act_of(kind, d)), scale), (k * w, 64 + r * w))
        dr.text((8, 68 + r * w), d, fill="yellow", font=font)
    p = HERE / "previews" / f"megabeast_rig_{kind}.png"
    out.save(p)
    print(p, out.size)


def drawn_gif(kind: str) -> None:
    """previews/megabeast_rig_<kind>_drawn.gif: the drawn dig or gore in all eight facings (the
    west side mirrored), at the 10 frames a second attacks and work play at, from a standing
    hold: the dig twice, as it loops while the unit works, the gore once."""
    title, reps = DRAWN[kind]
    font = ImageFont.truetype("arial.ttf", 18)
    S = 3
    still = 5
    order = [None] * still + list(range(FRAMES)) * reps
    frames = []
    for k in order:
        sheet = Image.new("RGBA", (CANVAS * S * 4, CANVAS * S * 2 + 30), (60, 60, 70, 255))
        dr = ImageDraw.Draw(sheet)
        dr.text((8, 6), f"{title}, drawn by PixelLab from the 3D rig, every facing (the west side mirrored"
                + ("; north lunges" if ACTS[kind][1].get("north", "").endswith("lunge") else "") + ").  "
                + ("Standing." if k is None else f"Frame {k}."), fill="white", font=font)
        for n, d in enumerate(DIRS8):
            src = MIRROR.get(d, d)
            im = Image.open(STANCE / f"{src}.png" if k is None else OUT / kind / src / f"{kind}_{k}.png").convert("RGBA")
            if d in MIRROR:
                im = im.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
            cell = Image.new("RGBA", (CANVAS * S, CANVAS * S), (150, 125, 90, 255))
            cell.alpha_composite(im.resize(cell.size, Image.NEAREST))
            sheet.alpha_composite(cell, ((n % 4) * cell.width, 30 + (n // 4) * cell.height))
            dr.text(((n % 4) * cell.width + 6, 34 + (n // 4) * cell.height), d, fill="yellow", font=font)
        frames.append(sheet.convert("RGB"))
    p = HERE / "previews" / f"megabeast_rig_{kind}_drawn.gif"
    frames[0].save(p, save_all=True, append_images=frames[1:], duration=100, loop=0)
    print(p)


def east_scrape_gif() -> None:
    """previews/megabeast_dig_east_scrape.gif: east's two scraping digs beside the shallower
    dig on the rig, x4, 10 frames a second."""
    font = ImageFont.truetype("arial.ttf", 18)
    S = 4
    w = CANVAS * S
    frames = []
    for k in range(FRAMES):
        sheet = Image.new("RGBA", (w * 3, w + 30), (60, 60, 70, 255))
        dr = ImageDraw.Draw(sheet)
        for n, folder in enumerate(("east_v1", "east_v2")):
            cell = Image.new("RGBA", (w, w), (150, 125, 90, 255))
            cell.alpha_composite(Image.open(DIG_OUT / folder / f"dig_{k}.png").convert("RGBA").resize((w, w), Image.NEAREST))
            sheet.alpha_composite(cell, (n * w, 30))
        im = picture("east")
        im.putalpha(im.getchannel("A").point(lambda a: a * 0.45))
        sheet.alpha_composite(draw(im, "east", keypoints("east", k / FRAMES, "dig"), S), (2 * w, 30))
        for n, label in enumerate(("First drawing", "Drawn again, text changed", f"Shallower rig, frame {k}")):
            dr.text((n * w + 8, 6), label, fill="white", font=font)
        frames.append(sheet.convert("RGB"))
    p = HERE / "previews" / "megabeast_dig_east_scrape.gif"
    frames[0].save(p, save_all=True, append_images=frames[1:], duration=100, loop=0)
    print(p)


def walk_gif() -> None:
    """Each animated facing's walk beside its stick-figure gait, x4, at the demo's pace."""
    font = ImageFont.truetype("arial.ttf", 18)
    done = [d for d in DIRS8 if (OUT / MIRROR.get(d, d) / "walk_0.png").exists()]
    S = 4
    frames = []
    for k in range(FRAMES):
        sheet = Image.new("RGBA", (CANVAS * S * 2, CANVAS * S * len(done) + 30), (60, 60, 70, 255))
        dr = ImageDraw.Draw(sheet)
        dr.text((8, 6), "Left: PixelLab's drawing from the rig.  Right: the rig's pose for that frame.", fill="white",
                font=font)
        for n, d in enumerate(done):
            im = Image.open(OUT / MIRROR.get(d, d) / f"walk_{k}.png").convert("RGBA")
            if d in MIRROR:
                im = im.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
            cell = Image.new("RGBA", (CANVAS * S, CANVAS * S), (150, 125, 90, 255))
            cell.alpha_composite(im.resize(cell.size, Image.NEAREST))
            sheet.alpha_composite(cell, (0, 30 + n * cell.height))
            sheet.alpha_composite(draw(None, d, keypoints(d, k / FRAMES), S), (cell.width, 30 + n * cell.height))
            dr.text((6, 34 + n * cell.height), d, fill="yellow", font=font)
        frames.append(sheet.convert("RGB"))
    p = HERE / "previews" / "megabeast_rig_walk.gif"
    frames[0].save(p, save_all=True, append_images=frames[1:], duration=125, loop=0)
    print(p)


def walk8_gif() -> None:
    """The drawn walk in all eight facings, laid out like the gait GIF; the west side is
    the east side mirrored."""
    font = ImageFont.truetype("arial.ttf", 18)
    S = 3
    frames = []
    for k in range(FRAMES):
        sheet = Image.new("RGBA", (CANVAS * S * 4, CANVAS * S * 2 + 30), (60, 60, 70, 255))
        dr = ImageDraw.Draw(sheet)
        dr.text((8, 6), "PixelLab's drawing from the 3D rig, every facing (the west side mirrored)", fill="white",
                font=font)
        for n, d in enumerate(DIRS8):
            im = Image.open(OUT / MIRROR.get(d, d) / f"walk_{k}.png").convert("RGBA")
            if d in MIRROR:
                im = im.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
            cell = Image.new("RGBA", (CANVAS * S, CANVAS * S), (150, 125, 90, 255))
            cell.alpha_composite(im.resize(cell.size, Image.NEAREST))
            sheet.alpha_composite(cell, ((n % 4) * cell.width, 30 + (n // 4) * cell.height))
            dr.text(((n % 4) * cell.width + 6, 34 + (n // 4) * cell.height), d, fill="yellow", font=font)
        frames.append(sheet.convert("RGB"))
    p = HERE / "previews" / "megabeast_rig_walk8.gif"
    frames[0].save(p, save_all=True, append_images=frames[1:], duration=125, loop=0)
    print(p)


def compare_east() -> None:
    """East's first drawing (a still body, and one near foot sent as behind the body) beside
    the redrawing from the fixed rig with the body riding the gait, and the rig itself."""
    font = ImageFont.truetype("arial.ttf", 18)
    S = 4
    frames = []
    for k in range(FRAMES):
        sheet = Image.new("RGBA", (CANVAS * S * 3, CANVAS * S + 30), (60, 60, 70, 255))
        dr = ImageDraw.Draw(sheet)
        for n, folder in enumerate(("east_v1", "east")):
            im = Image.open(OUT / folder / f"walk_{k}.png").convert("RGBA")
            cell = Image.new("RGBA", (CANVAS * S, CANVAS * S), (150, 125, 90, 255))
            cell.alpha_composite(im.resize(cell.size, Image.NEAREST))
            sheet.alpha_composite(cell, (n * cell.width, 30))
        sheet.alpha_composite(draw(None, "east", keypoints("east", k / FRAMES), S), (CANVAS * S * 2, 30))
        for n, label in enumerate(("First drawing: still body", "Redrawn: the body rides the gait", "The rig")):
            dr.text((n * CANVAS * S + 8, 6), label, fill="white", font=font)
        frames.append(sheet.convert("RGB"))
    p = HERE / "previews" / "megabeast_rig_east_compare.gif"
    frames[0].save(p, save_all=True, append_images=frames[1:], duration=125, loop=0)
    print(p)


def _sent(d: str, k: int | None = None) -> list[dict]:
    """The keypoints a facing's walk was first sent with (request.json), the west side mirrored."""
    src = MIRROR.get(d, d)
    kept = {"east": "east_v2", "north-east": "north-east_v1", "north": "north_v1", "south": "south_v1"}
    folder = OUT / kept[src] if src in kept and (OUT / kept[src]).exists() else OUT / src
    r = json.loads((folder / "request.json").read_text())
    kps = r["first_frame_keypoints"] if k is None else r["keypoints"][k]
    if d in MIRROR:
        kps = [{**kp, "x": 1 - kp["x"], "label": _swap(kp["label"])} for kp in kps]
    return kps


def _first_picture(d: str) -> Image.Image:
    """The standing picture the first walk was drawn from (north was redrawn since)."""
    v1 = STANCE / f"{MIRROR.get(d, d)}_v1.png"
    im = Image.open(v1 if v1.exists() else STANCE / f"{MIRROR.get(d, d)}.png").convert("RGBA")
    return im.transpose(Image.Transpose.FLIP_LEFT_RIGHT) if d in MIRROR else im


PINNED = ["north-east", "north", "north-west", "south"]


def pinned_previews() -> None:
    """previews/megabeast_rig_pinned.png: each facing's rig as its first walk was sent, beside the
    new rig, pinned to the picture. previews/megabeast_rig_pinned.gif: the same, walking."""
    font = ImageFont.truetype("arial.ttf", 18)
    S = 4
    w = CANVAS * S
    lines = ["Left: the rig each first walk was sent.  Right: the new rig, pinned to the picture",
             "facing north, north-east and south (north redrawn).",
             *[t.strip() + "." for t in LEGEND.split(".  ") if t.strip()]]
    lines = [t[:-1] if t.endswith("..") else t for t in lines]
    top = 12 + 22 * len(lines)

    def sheet(k: int | None) -> Image.Image:
        out = Image.new("RGBA", (w * 2, top + w * len(PINNED)), (60, 60, 70, 255))
        dr = ImageDraw.Draw(out)
        for i, t in enumerate(lines):
            dr.text((8, 6 + 22 * i), t, fill="white", font=font)
        for row, d in enumerate(PINNED):
            old, new = _first_picture(d), picture(d)
            if k is not None:  # faint, so the rig reads over it
                for im in (old, new):
                    im.putalpha(im.getchannel("A").point(lambda a: a * 0.45))
            new_kps = keypoints(d, None if k is None else k / FRAMES)
            out.alpha_composite(draw(old, d, _sent(d, k), S), (0, top + row * w))
            out.alpha_composite(draw(new, d, new_kps, S), (w, top + row * w))
            dr.text((8, top + row * w + 4), f"{d}: as sent", fill="yellow", font=font)
            dr.text((w + 8, top + row * w + 4), f"{d}: new" + (", pinned" if rest2d(d) else ""), fill="yellow",
                    font=font)
        return out

    p = HERE / "previews" / "megabeast_rig_pinned.png"
    sheet(None).save(p)
    print(p)
    frames = [sheet(k).convert("RGB") for k in range(FRAMES)]
    g = HERE / "previews" / "megabeast_rig_pinned.gif"
    frames[0].save(g, save_all=True, append_images=frames[1:], duration=150, loop=0)
    print(g)


# The far hind leg, put back. Henry, on north-east and north-west: "in the NW/NE walk before
# we fixed the rig, there was a far-side leg that showed up in shadow in just maybe half of
# the frames. That really helped the illusion that there is a full set of three legs there
# on the other side. Can you put those back at all? Maybe just splice them in".
# The first walk (north-east_v1) shows that leg, dark under the rump, in frames 1 to 4. The
# third drawing (north-east_v3, as PixelLab drew it) has the body in the same place in every
# frame, so the leg is pasted in unmoved, only where the third drawing is empty: behind the
# body. The box keeps the leg and leaves out the near legs, which the two walks draw a
# pixel or two apart. Read by eye off the frames.
SPLICE = {"north-east": {"donor": "north-east_v1", "drawn": "north-east_v3", "frames": range(1, 5),
                         "box": (0, 64, 27, 112)}}


def splice_far_leg() -> None:
    """Writes each SPLICE facing's walk frames: the drawn walk with the donor's far leg
    pasted behind it."""
    import numpy as np
    for d, s in SPLICE.items():
        x0, y0, x1, y1 = s["box"]
        for k in range(FRAMES):
            drawn = np.array(Image.open(OUT / s["drawn"] / f"walk_{k}.png").convert("RGBA"))
            if k in s["frames"]:
                donor = np.array(Image.open(OUT / s["donor"] / f"walk_{k}.png").convert("RGBA"))
                put = (donor[:, :, 3] > 0) & (drawn[:, :, 3] == 0)
                keep = np.zeros_like(put)
                keep[y0:y1, x0:x1] = True
                put &= keep
                drawn[put] = donor[put]
                print(d, "frame", k, "pasted", int(put.sum()), "px")
            Image.fromarray(drawn).save(OUT / d / f"walk_{k}.png")


REDRAWN = ["south", "north-east", "north-west", "north"]


def redraw_compare() -> None:
    """previews/megabeast_rig_redraw.gif: each redrawn facing's first walk beside its new one
    (the west side mirrored), and the rig it was drawn from."""
    kept = {"north-east": "north-east_v1", "north": "north_v1", "south": "south_v1"}
    font = ImageFont.truetype("arial.ttf", 18)
    S = 3
    w = CANVAS * S
    frames = []
    for k in range(FRAMES):
        sheet = Image.new("RGBA", (w * 3, 52 + w * len(REDRAWN)), (60, 60, 70, 255))
        dr = ImageDraw.Draw(sheet)
        dr.text((8, 6), "Left: the first walk.  Middle: drawn again from the rig pinned to the picture.",
                fill="white", font=font)
        dr.text((8, 28), "Right: that rig.  North's standing picture was redrawn too.", fill="white", font=font)
        for row, d in enumerate(REDRAWN):
            src = MIRROR.get(d, d)
            for col, folder in enumerate((OUT / kept[src], OUT / src)):
                im = Image.open(folder / f"walk_{k}.png").convert("RGBA")
                if d in MIRROR:
                    im = im.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
                cell = Image.new("RGBA", (w, w), (150, 125, 90, 255))
                cell.alpha_composite(im.resize((w, w), Image.NEAREST))
                sheet.alpha_composite(cell, (col * w, 52 + row * w))
            sheet.alpha_composite(draw(None, d, keypoints(d, k / FRAMES), S), (2 * w, 52 + row * w))
            dr.text((6, 56 + row * w), d, fill="yellow", font=font)
        frames.append(sheet.convert("RGB"))
    p = HERE / "previews" / "megabeast_rig_redraw.gif"
    frames[0].save(p, save_all=True, append_images=frames[1:], duration=125, loop=0)
    print(p)


def walk_8dir() -> None:
    """previews/megabeast_rig_walk_8dir.gif: the drawn walk in all eight facings, in the same
    layout as the sprite test's walks (check.py's anim_gif: 4x2, x3, 10 fps), the west side
    flipped from the east side."""
    import numpy as np
    import check as ck
    scale, TOP, PAD = 3, 22, 6
    fr, names = {}, {}
    for d in ck.DIRS:
        src = MIRROR.get(d, d)
        frames = [np.array(Image.open(OUT / src / f"walk_{k}.png").convert("RGBA")) for k in range(FRAMES)]
        fr[d] = [f[:, ::-1] for f in frames] if d in MIRROR else frames
        names[d] = f"{d} ({ck.SHORT[src]} flipped)" if d in MIRROR else d
    H, W = fr["south"][0].shape[:2]
    cols, rows = 4, 2
    cw, ch = W * scale, H * scale + TOP
    big = ck.soldier.font(15)
    out = []
    for t in range(FRAMES):
        im = Image.new("RGB", (cols * (cw + PAD) + PAD, rows * (ch + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((PAD, 4), "megabeast, 3D rig: walk, drawn by PixelLab from the rig. x3, 10 fps", fill=(240, 240, 240),
                font=big)
        for i, d in enumerate(ck.DIRS):
            x0, y0 = PAD + (i % cols) * (cw + PAD), 26 + PAD + (i // cols) * (ch + PAD)
            dr.text((x0 + 2, y0 + 2), names[d], fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.backdrop("walk"))
            b = ck.up(fr[d][t], scale)
            im.paste(b, (x0, y0 + TOP), b)
        out.append(im)
    path = HERE / "previews" / "megabeast_rig_walk_8dir.gif"
    ck.save_gif(out, path, 1000 // ck.FPS)
    print(path)


if __name__ == "__main__":
    cmd, args = sys.argv[1], sys.argv[2:]
    {"fit": fit, "rest": rest_sheet, "gait": gait_gif, "animate": lambda: animate(args or ["east"]), "walk": walk_gif,
     "compare": compare_east, "walk8": walk8_gif,
     "fit_north": lambda: fit_camera("north"), "pinned": pinned_previews, "redraw": redraw_compare,
     "walk_8dir": walk_8dir, "splice": splice_far_leg, "dig": lambda: act_gif("dig"),
     "draw_dig": lambda: animate_act("dig", args or ["south"]), "dig_drawn": lambda: drawn_gif("dig"),
     "east_scrape": east_scrape_gif, "gore": lambda: act_gif("gore"),
     "draw_gore": lambda: animate_act("gore", args or ["south"]), "gore_drawn": lambda: drawn_gif("gore"),
     "jump": lambda: (act_gif("jump"), act_sheet("jump")),
     "draw_jump": lambda: animate_act("jump", args or ["south", "south-east", "east", "north-east", "north"]),
     "jump_drawn": lambda: drawn_gif("jump")}[cmd]()
