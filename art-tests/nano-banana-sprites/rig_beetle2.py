#!/usr/bin/env python3
"""The 2x2 beetle's walk from a six-legged rig built in 3D: rig3d.py's route, with the
beetle's own body.

Henry, 2026-12-06: "then I'll let you try to manage the animations yourself according to the
learnings from the 3x3 work", and on its rotations, "yeah a beetle with wings beneath its shell
like a ladybug would be perfect". It came out six-legged, three a side, like the Megabeast, so
it walks the Megabeast's tripod gait: front and hind on one side step with the middle leg on
the other, the body bobbing at each touchdown, rolling and swaying toward the side with two
feet down, the head nodding a frame behind, and no surge along the body (design/rigging.md).

rig3d.py keeps the Megabeast's body in module globals. This sets them to the beetle's and
reuses its projection, pinning, hiding and drawing, as design/rigging.md proposes for the next
unit ("move those into per-unit data and keep the fitting, pinning, checking and previews
shared"); only the skeleton and the fit, which name the Megabeast's parts, are the beetle's own.

    python rig_beetle2.py fit            # fits the body and a camera per facing to points on the pictures
    python rig_beetle2.py rest           # previews/beetle2_rig_rest.png: the rest pose on each picture
    python rig_beetle2.py gait           # previews/beetle2_rig_gait.gif: the gait over each picture

The standing pictures are raw/pixellab/beetle2/stance (beetle2.py stance), 80 px square. The
west side is the east side mirrored.
"""
from __future__ import annotations

import json
import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

import rig3d as R

HERE = Path(__file__).resolve().parent
R.STANCE = HERE / "raw" / "pixellab" / "beetle2" / "stance"
R.OUT = HERE / "raw" / "pixellab" / "beetle2" / "rig"
R.FIT = R.OUT / "fit.json"
R.CANVAS = CANVAS = 80

# The body, in px, u forward along the body, v to the beetle's left, h up, read off the east
# picture: feet 17 to 20 px apart, the rump 25 px behind the middle leg and the head 31 ahead.
R.LEGS = {"front": 19.0, "mid": 0.0, "hind": -17.0}
R.FOOT_V = {"front": 12.0, "mid": 14.0, "hind": 12.0}
R.BODY = {  # name: (parent, u, v, h)
    "body": (None, 0.0, 0.0, 20.0),
    "pelvis": ("body", -12.0, 0.0, 18.0),
    "rump": ("pelvis", -25.0, 0.0, 16.0),
    "chest": ("body", 13.0, 0.0, 18.0),
    "shell_top": ("body", -4.0, 0.0, 40.0),
    "neck": ("chest", 22.0, 0.0, 18.0),
    "head": ("neck", 31.0, 0.0, 21.0),
    # Its horn and mandibles get joints of their own, so PixelLab sees them as parts of the
    # head and not as legs (the Megabeast's tusks walked until they had theirs).
    "horn": ("head", 34.0, 0.0, 27.0),
    "horn_tip": ("horn", 37.0, 0.0, 35.0),
    "jaw": ("head", 33.0, 0.0, 13.0),
}
R.ROOT_OF = {"front": "chest", "mid": "body", "hind": "pelvis"}
HIP_H, KNEE_H = 15.0, 8.0

# The gait, scaled from the Megabeast's to the beetle's legs (17 to 19 px apart, against 24.5).
R.REACH = 4.5
R.LIFT = 3.0
R.BOB = 1.0
R.SWAY = 0.6
R.NOD = 0.7
# 3 degrees, not the Megabeast's 4: at 4 the rig swayed the shell 4.6 px facing south, more for
# the beetle's size than the Megabeast's rig (Claude's measure).
R.ROLL = math.radians(3.0)
R.ROLL_AXIS = HIP_H
R.TUSKS = HEAD_PARTS = ("horn", "horn_tip", "jaw")
R.BODY_JOINTS = {"body", "pelvis", "rump", "chest", "shell_top", "neck", "head", *HEAD_PARTS}

# Points read off each picture by eye, for the cameras (rig3d.py fit). Claude's reads, on the
# pictures at 9x on a grid.
R.OBSERVED = OBSERVED = {
    "east": {"head": (66, 38), "rump": (10, 37), "horn_tip": (72, 28), "hind_right_foot": (18, 61),
             "mid_right_foot": (35, 64), "front_right_foot": (55, 60)},
    "south-east": {"head": (60, 49), "rump": (13, 31), "horn_tip": (68, 41), "hind_right_foot": (14, 48),
                   "mid_right_foot": (25, 59), "front_right_foot": (40, 66), "front_left_foot": (56, 56)},
    "south": {"head": (41, 54), "shell_top": (41, 14), "front_right_foot": (25, 62), "front_left_foot": (57, 62),
              "mid_right_foot": (15, 50), "mid_left_foot": (67, 50)},
    "north-east": {"head": (60, 30), "rump": (12, 42), "horn_tip": (58, 17), "hind_right_foot": (29, 65),
                   "mid_right_foot": (47, 64), "front_right_foot": (60, 54), "hind_left_foot": (9, 49)},
    "north": {"rump": (37, 55), "horn_tip": (40, 12), "hind_left_foot": (20, 61), "hind_right_foot": (51, 64),
              "mid_left_foot": (15, 49), "mid_right_foot": (60, 55)},
}
R.MADE = MADE = list(OBSERVED)

# Every visible joint, read off each picture: hips where the leg comes out from under the
# shell, knees at the bend, feet where they stand (design/rigging.md, "Lessons").
R.PIN = {
    "east": {
        "head": (66, 38), "rump": (10, 37), "horn": (68, 34), "horn_tip": (72, 28), "jaw": (66, 45),
        "hind_right_hip": (19, 47), "hind_right_knee": (19, 54), "hind_right_foot": (18, 61),
        "mid_right_hip": (35, 48), "mid_right_knee": (35, 56), "mid_right_foot": (35, 64),
        "front_right_hip": (48, 47), "front_right_knee": (51, 54), "front_right_foot": (55, 60),
    },
    "south-east": {
        "head": (60, 49), "rump": (13, 31), "horn": (64, 46), "horn_tip": (68, 41), "jaw": (64, 53),
        "hind_right_hip": (20, 41), "hind_right_knee": (17, 44), "hind_right_foot": (14, 48),
        "mid_right_hip": (28, 47), "mid_right_knee": (26, 53), "mid_right_foot": (25, 59),
        "front_right_hip": (40, 52), "front_right_knee": (41, 58), "front_right_foot": (40, 66),
        # The far front leg shows under the pronotum, beside the head.
        "front_left_hip": (53, 47), "front_left_knee": (55, 51), "front_left_foot": (56, 56),
    },
    "south": {
        "head": (41, 54), "horn": (41, 51), "horn_tip": (41, 47), "jaw": (41, 61),
        "front_right_hip": (30, 50), "front_right_knee": (26, 56), "front_right_foot": (25, 62),
        "front_left_hip": (52, 50), "front_left_knee": (56, 56), "front_left_foot": (57, 62),
        "mid_right_hip": (24, 42), "mid_right_knee": (19, 45), "mid_right_foot": (15, 50),
        "mid_left_hip": (58, 42), "mid_left_knee": (63, 45), "mid_left_foot": (67, 50),
        # The hind legs show as the bumps at the shell's sides, above the middle legs.
        "hind_right_hip": (24, 35), "hind_right_knee": (21, 37), "hind_right_foot": (20, 40),
        "hind_left_hip": (58, 35), "hind_left_knee": (61, 37), "hind_left_foot": (62, 40),
    },
    "north-east": {
        "head": (60, 30), "rump": (12, 42), "horn": (59, 24), "horn_tip": (58, 17), "jaw": (62, 35),
        "hind_right_hip": (29, 51), "hind_right_knee": (29, 58), "hind_right_foot": (29, 65),
        "mid_right_hip": (45, 49), "mid_right_knee": (47, 56), "mid_right_foot": (47, 64),
        "front_right_hip": (53, 45), "front_right_knee": (57, 49), "front_right_foot": (60, 54),
        # The far hind leg sticks out behind the rump, lower left.
        "hind_left_hip": (14, 46), "hind_left_knee": (11, 47), "hind_left_foot": (9, 49),
    },
    "north": {
        "rump": (37, 55), "horn_tip": (40, 12),
        "hind_right_hip": (50, 54), "hind_right_knee": (51, 59), "hind_right_foot": (51, 64),
        "hind_left_hip": (22, 52), "hind_left_knee": (20, 56), "hind_left_foot": (20, 61),
        "mid_right_hip": (55, 48), "mid_right_knee": (58, 51), "mid_right_foot": (60, 55),
        "mid_left_hip": (21, 46), "mid_left_knee": (17, 47), "mid_left_foot": (15, 49),
        "front_right_hip": (55, 40), "front_right_knee": (58, 43), "front_right_foot": (59, 46),
        "front_left_hip": (21, 40), "front_left_knee": (18, 42), "front_left_foot": (17, 43),
    },
}
R.HIDDEN = {"east": {"front_left", "mid_left", "hind_left"}, "south-east": {"mid_left", "hind_left"},
            "north-east": {"front_left", "mid_left"}}
R.TUCK = 1  # px a hidden foot or knee stays inside the outline: the beetle is small


def skeleton(phase: float | None = None, body: dict | None = None) -> dict[str, tuple[str | None, float, float, float]]:
    """Every joint in 3D: name -> (parent, u, v, h); phase None is the standing pose. body holds
    the fitted measurements (fit.json's, unless given). rig3d.py's, with the beetle's parts."""
    b = body if body is not None else R.fitted().get("body")
    j = dict(R.BODY)
    foot_v = dict(R.FOOT_V)
    if b:
        foot_v = {"front": b["foot_front"], "mid": b["foot_mid"], "hind": b["foot_hind"]}
        hu, hh = b["head_u"], b["head_h"]
        j["head"] = ("neck", hu, 0.0, hh)
        j["neck"] = ("chest", (13.0 + hu) / 2, 0.0, (18.0 + hh) / 2)
        j["horn"] = ("head", hu + 3.0, 0.0, hh + 6.0)
        j["horn_tip"] = ("horn", hu + 6.0, 0.0, hh + b["horn_h"])
        j["jaw"] = ("head", hu + 2.0, 0.0, max(hh - 8.0, 2.0))
        j["rump"] = ("pelvis", b["rump_u"], 0.0, b["rump_h"])
        j["shell_top"] = ("body", -4.0, 0.0, b["shell_h"])
    for place, u0 in R.LEGS.items():
        for side, sgn in (("left", 1.0), ("right", -1.0)):
            fv = foot_v[place] * sgn
            du, lift = 0.0, 0.0
            if phase is not None:
                p = (phase + (0.0 if (place, side) in R.GROUP_A else 0.5)) % 1.0
                if p < 0.5:  # down, pushing back
                    du = R.REACH * (1 - 4 * p)
                else:  # swinging forward, lifted
                    du = R.REACH * (-1 + 4 * (p - 0.5))
                    lift = R.LIFT * math.sin(math.pi * (p - 0.5) / 0.5)
            n = f"{place}_{side}"
            j[f"{n}_hip"] = (R.ROOT_OF[place], u0, fv * 0.6, HIP_H)
            j[f"{n}_knee"] = (f"{n}_hip", u0 + du * 0.5, fv - 2.0 * sgn, KNEE_H + lift * 1.2)
            j[f"{n}_foot"] = (f"{n}_knee", u0 + du, fv, lift)
    return j if phase is None else R.carry(j, phase)


R.skeleton = skeleton


def fit() -> None:
    """rig3d.py's fit with the beetle's measurements: least squares over every observed point,
    the body's shared and a camera per made facing, with a soft loss."""
    import numpy as np
    from scipy.optimize import least_squares
    names = ["foot_front", "foot_mid", "foot_hind", "head_u", "head_h", "horn_h", "rump_u", "rump_h", "shell_h"]
    x0 = [12.0, 14.0, 12.0, 31.0, 21.0, 14.0, -25.0, 16.0, 40.0]
    nb = len(names)
    for _ in MADE:
        x0 += [40.0, 55.0, 1.0, R.ELEV, 0.0]

    def unpack(p):
        body = dict(zip(names, p[:nb]))
        cams = {d: dict(zip(["cx", "cy", "s", "elev", "turn"], p[nb + 5 * i: nb + 5 + 5 * i])) for i, d in enumerate(MADE)}
        return body, cams

    def resid(p):
        body, cams = unpack(p)
        r = []
        for d in MADE:
            pts = R.project(d, skeleton(body=body), cams[d])
            for jn, (ox, oy) in OBSERVED[d].items():
                r += [pts[jn][0] - ox, pts[jn][1] - oy]
            r += [0.5 * cams[d]["turn"]]  # a turn costs a little: keep facings near their names
        return np.array(r)

    lo = [6, 6, 6, 20, 8, 4, -40, 4, 20] + [0, 0, 0.6, 5, -25] * len(MADE)
    hi = [24, 24, 24, 45, 36, 24, -12, 30, 60] + [CANVAS, CANVAS, 1.6, 75, 25] * len(MADE)
    sol = least_squares(resid, x0, bounds=(lo, hi), loss="soft_l1", f_scale=2.0)
    body, cams = unpack(sol.x)
    res = resid(sol.x)
    errs, k = {}, 0
    for d in MADE:
        n = len(OBSERVED[d])
        e = res[k:k + 2 * n].reshape(-1, 2)
        errs[d] = {jn: round(float(np.hypot(*v)), 1) for jn, v in zip(OBSERVED[d], e)}
        k += 2 * n + 1
    R.FIT.parent.mkdir(parents=True, exist_ok=True)
    R.FIT.write_text(json.dumps({"body": {k: round(float(v), 2) for k, v in body.items()},
                                 "cams": {d: {k: round(float(v), 3) for k, v in c.items()} for d, c in cams.items()},
                                 "error_px": errs}, indent=1))
    print(json.dumps(json.loads(R.FIT.read_text()), indent=1))


SCALE = 5


def rest_sheet() -> Path:
    font = ImageFont.truetype("arial.ttf", 20)
    cells = [R.draw(R.picture(d), d, R.keypoints(d), SCALE) for d in R.DIRS8]
    w = cells[0].width
    out = Image.new("RGBA", (w * 4, 40 + w * 2), (60, 60, 70, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 8), "The 2x2 beetle: the 3D rig's rest pose on each standing picture.  " + R.LEGEND, fill="white",
            font=font)
    for k, (d, c) in enumerate(zip(R.DIRS8, cells)):
        out.alpha_composite(c, ((k % 4) * w, 40 + (k // 4) * w))
        dr.text(((k % 4) * w + 8, 44 + (k // 4) * w), d, fill="yellow", font=font)
    p = HERE / "previews" / "beetle2_rig_rest.png"
    out.save(p)
    print(p)
    return p


def gait_gif() -> Path:
    """The gait as stick figures over faint standing pictures, all eight facings."""
    font = ImageFont.truetype("arial.ttf", 18)
    frames = []
    for k in range(R.FRAMES):
        sheet = Image.new("RGBA", (CANVAS * SCALE * 4, CANVAS * SCALE * 2 + 30), (60, 60, 70, 255))
        dr = ImageDraw.Draw(sheet)
        dr.text((8, 6), "The 2x2 beetle: the tripod gait in 3D, the body riding it, in every facing.  " + R.LEGEND,
                fill="white", font=font)
        for n, d in enumerate(R.DIRS8):
            im = R.picture(d)
            im.putalpha(im.getchannel("A").point(lambda a: a * 0.35))
            c = R.draw(im, d, R.keypoints(d, k / R.FRAMES), SCALE)
            sheet.alpha_composite(c, ((n % 4) * c.width, 30 + (n // 4) * c.height))
            dr.text(((n % 4) * c.width + 6, 34 + (n // 4) * c.height), d, fill="yellow", font=font)
        frames.append(sheet.convert("RGB"))
    p = HERE / "previews" / "beetle2_rig_gait.gif"
    frames[0].save(p, save_all=True, append_images=frames[1:], duration=125, loop=0)
    print(p)
    return p


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    {"fit": fit, "rest": rest_sheet, "gait": gait_gif}.get(cmd, lambda: print(__doc__))()
