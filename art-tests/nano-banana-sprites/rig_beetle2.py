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
    python rig_beetle2.py animate DIR..  # PixelLab draws 8 walk frames per facing (3 generations each)
    python rig_beetle2.py walk_8dir      # previews/beetle2_walk_8dir.gif: the drawn walk, eight facings
    python rig_beetle2.py jab            # previews/beetle2_rig_jab.png: the horn jab (melee) on the rig
    python rig_beetle2.py draw_jab DIR.. # PixelLab draws the jab's 8 frames per facing (3 generations each)
    python rig_beetle2.py rake           # previews/beetle2_rig_rake.png: the rake (its work) on the rig
    python rig_beetle2.py draw_rake DIR.. [sN]  # PixelLab draws the rake's 8 frames per facing (3 generations
                                        # each); with sN, again with seed N, the last draw kept as <facing>_v<N-1>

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
# pictures at 9x on a grid. These are the unicorn-horned beetle's (Henry: "I'd actually like to
# change its horn to be straight and spikey like a unicorn's horn"), turned again, so every
# joint was read again.
R.OBSERVED = OBSERVED = {
    "east": {"head": (63, 43), "rump": (11, 38), "horn_tip": (68.5, 22.5), "hind_right_foot": (16.5, 64),
             "mid_right_foot": (36.5, 65.5), "front_right_foot": (56, 63)},
    "south-east": {"head": (59.5, 50), "rump": (14.5, 31), "horn_tip": (68, 34), "hind_right_foot": (13.5, 50.5),
                   "mid_right_foot": (24, 61), "front_right_foot": (38.5, 66.5), "front_left_foot": (54.5, 58.5)},
    "south": {"head": (40, 53), "shell_top": (42, 13.5), "front_right_foot": (21, 61), "front_left_foot": (53, 65.5),
              "mid_right_foot": (17.5, 47), "mid_left_foot": (63, 53)},
    "north-east": {"head": (60, 32), "rump": (12.5, 42), "horn_tip": (60.5, 13), "hind_right_foot": (31, 67),
                   "mid_right_foot": (53, 59.5), "front_right_foot": (66.5, 51), "hind_left_foot": (13.5, 52)},
    "north": {"rump": (37, 54), "horn_tip": (42.5, 10), "hind_left_foot": (17.5, 61), "hind_right_foot": (47.5, 67),
              "mid_right_foot": (63, 52), "front_right_foot": (63.5, 39)},
}
R.MADE = MADE = list(OBSERVED)

# Every visible joint, read off each picture: hips where the leg comes out from under the
# shell, knees at the bend, feet where they stand (design/rigging.md, "Lessons").
R.PIN = {
    "east": {
        "head": (63, 43), "rump": (11, 38), "shell_top": (34, 21), "horn": (64.5, 37), "horn_tip": (68.5, 22.5),
        "jaw": (64.5, 48),
        "hind_right_hip": (22, 51.5), "hind_right_knee": (20.5, 57), "hind_right_foot": (16.5, 64),
        "mid_right_hip": (36.5, 51), "mid_right_knee": (36.5, 57.5), "mid_right_foot": (36.5, 65.5),
        "front_right_hip": (49.5, 51), "front_right_knee": (52.5, 56.5), "front_right_foot": (56, 63),
    },
    "south-east": {
        "head": (59.5, 50), "rump": (14.5, 31), "shell_top": (33, 15), "horn": (64.5, 41), "horn_tip": (68, 34),
        "jaw": (64, 55),
        "hind_right_hip": (19, 43.5), "hind_right_knee": (15.5, 46), "hind_right_foot": (13.5, 50.5),
        "mid_right_hip": (27, 49), "mid_right_knee": (25, 54.5), "mid_right_foot": (24, 61),
        "front_right_hip": (39, 52), "front_right_knee": (39, 59), "front_right_foot": (38.5, 66.5),
        # The far front leg shows under the pronotum, beside the head.
        "front_left_hip": (52, 47.5), "front_left_knee": (53, 53), "front_left_foot": (54.5, 58.5),
    },
    "south": {
        # The horn points at the camera: a spike up and to the left from the middle of the face.
        "head": (40, 53), "shell_top": (42, 13.5), "horn": (37, 49), "horn_tip": (34, 42.5), "jaw": (40, 59),
        "front_right_hip": (25.5, 49.5), "front_right_knee": (22.5, 54), "front_right_foot": (21, 61),
        "front_left_hip": (51, 52), "front_left_knee": (53, 57.5), "front_left_foot": (53, 65.5),
        "mid_right_hip": (23.5, 40.5), "mid_right_knee": (20, 43.5), "mid_right_foot": (17.5, 47),
        "mid_left_hip": (57, 44.5), "mid_left_knee": (59.5, 48.5), "mid_left_foot": (63, 53),
        # The far left hind leg shows as the bump at the shell's right side, above the middle leg;
        # the right one doesn't show.
        "hind_left_hip": (55.5, 37.5), "hind_left_knee": (59, 38), "hind_left_foot": (62, 40),
    },
    "north-east": {
        "head": (60, 32), "rump": (12.5, 42), "shell_top": (35, 19), "horn": (60.5, 26), "horn_tip": (60.5, 13),
        "jaw": (62, 35.5),
        "hind_right_hip": (33, 53), "hind_right_knee": (32.5, 59.5), "hind_right_foot": (31, 67),
        "mid_right_hip": (48.5, 49), "mid_right_knee": (50, 54), "mid_right_foot": (53, 59.5),
        "front_right_hip": (58, 43.5), "front_right_knee": (62, 46), "front_right_foot": (66.5, 51),
        # The far hind leg sticks out behind the rump, lower left.
        "hind_left_hip": (17, 45.5), "hind_left_knee": (14.5, 48), "hind_left_foot": (13.5, 52),
    },
    "north": {
        "rump": (37, 54), "horn_tip": (42.5, 10),
        "hind_right_hip": (45, 55.5), "hind_right_knee": (46, 61), "hind_right_foot": (47.5, 67),
        "hind_left_hip": (23, 53), "hind_left_knee": (20, 57), "hind_left_foot": (17.5, 61),
        "mid_right_hip": (57, 44.5), "mid_right_knee": (60, 47.5), "mid_right_foot": (63, 52),
        "front_right_hip": (57, 34.5), "front_right_knee": (60.5, 36), "front_right_foot": (63.5, 39),
    },
}
R.HIDDEN = HIDDEN = {"east": {"front_left", "mid_left", "hind_left"}, "south-east": {"mid_left", "hind_left"},
                     "south": {"hind_right"}, "north-east": {"front_left", "mid_left"},
                     "north": {"front_left", "mid_left"}}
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


# The far legs the pictures hide. rig3d.py tucks each one just inside the outline in every
# frame, so it never shows. Henry, on this rig: "is it possible to make them both relatively
# consistent for each direction but simultaneously get a hint of a far-side leg here and there
# to keep the illusion of 6 legs up? (sometimes when the far side 3 legs are completely obscured
# it starts looking weirdly three legged)", as on the Megabeast, where a far leg glimpsed in
# about half the frames "really helped the illusion". So one rule, in every facing: each hidden
# leg starts where it really stands (across the body from its near twin as the camera sees it,
# or its own place in 3D), then moves as little as it can until its knee stays inside the
# outline in every frame and its foot is out below the body in GLIMPSE of the FRAMES frames, as
# it steps. It moves up the screen (behind the body), or at most DROP px down: a far foot
# dropped further, to show, stood beside the near foot facing north-east, where a far foot
# can't be. Where no such move hides the knee (north's far middle leg, whose place is out past
# the turned body), it also slides toward the body's middle, as rig3d.py's hidden legs do.
GLIMPSE = 3
DROP = 3.0
_rest2d = R.rest2d


def rest2d(d: str) -> dict[str, tuple[float, float]] | None:
    if d in R.MIRROR:
        src = rest2d(R.MIRROR[d])
        return None if src is None else {R._swap(n): (CANVAS - x, y) for n, (x, y) in src.items()}
    saved, R.HIDDEN = R.HIDDEN, {}
    try:
        out = _rest2d(d)  # the far legs where the rig puts them, moved with the body
    finally:
        R.HIDDEN = saved
    if out is None or d not in HIDDEN:
        return out
    pins = R.PIN[d]
    proj = {n: (x, y) for n, (x, y, _) in R.project(d, skeleton()).items()}
    inside = R.outline(d)
    solid = R.picture(d).getchannel("A")

    def shown(x: float, y: float) -> bool:
        return not (0 <= x < CANVAS and 0 <= y < CANVAS and solid.getpixel((int(x), int(y))) > 0)

    moves = [R.motion(d, k / R.FRAMES) for k in range(R.FRAMES)]
    for leg in sorted(HIDDEN[d]):
        tw = R._twin(leg)
        if f"{tw}_foot" in pins and tw not in HIDDEN[d]:
            sx = proj[f"{leg}_foot"][0] - proj[f"{tw}_foot"][0]
            sy = proj[f"{leg}_foot"][1] - proj[f"{tw}_foot"][1]
            base = {j: (out[f"{tw}_{j}"][0] + sx, out[f"{tw}_{j}"][1] + sy) for j in R.LEG_JOINTS}
        else:
            base = {j: out[f"{leg}_{j}"] for j in R.LEG_JOINTS}
        mx, my = inside.middle
        kx, ky = base["knee"]
        n = math.hypot(mx - kx, my - ky) or 1.0
        way = ((mx - kx) / n, (my - ky) / n)
        best = None
        for slide in range(0, 33):  # half px toward the middle
            for step in range(-int(2 * DROP), 81):  # half px; up the screen is positive
                ox, oy = way[0] * slide / 2, way[1] * slide / 2 - step / 2

                def at(j, mv):
                    return base[j][0] + ox + mv[f"{leg}_{j}"][0], base[j][1] + oy + mv[f"{leg}_{j}"][1]

                if not all(inside(*at("knee", mv)) for mv in moves):
                    continue
                out_frames = sum(shown(*at("foot", mv)) for mv in moves)
                score = (abs(out_frames - GLIMPSE), slide, abs(step))
                if best is None or score < best[0]:
                    best = (score, ox, oy, out_frames)
            if best and best[0][0] == 0:
                break
        ox, oy = (best[1], best[2]) if best else (0.0, 0.0)
        GLIMPSED[(d, leg)] = best[3] if best else None
        for j in R.LEG_JOINTS:
            out[f"{leg}_{j}"] = (base[j][0] + ox, base[j][1] + oy)
    return out


GLIMPSED: dict = {}
R.rest2d = rest2d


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


# The text names what walks and what stays still, as the Megabeast's did after its tusks walked.
DESC = ("a stocky beetle-like beast with two smooth bone-white wing cases with a blue stripe and small violet "
        "crystals along it, a bone-white shield plate over its neck, a small head with one long straight horn like "
        "a unicorn's that stays still, and six thick stubby legs that do all the walking")


def animate(directions: list[str]) -> None:
    """rig3d.py's animate with the beetle's text: PixelLab's skeleton animation draws FRAMES walk
    frames per facing from its standing picture, the pinned rest pose and the rig's poses."""
    import pl
    from run_pl import to_img
    for d in directions:
        src = R.MIRROR.get(d, d)
        body = {"description": DESC, "action": "walk", "direction": d, "view": "high top-down",
                "first_frame": pl.b64(R.STANCE / f"{src}.png"), "first_frame_keypoints": R.keypoints(d),
                "rig": R.rig(d), "keypoints": [R.keypoints(d, k / R.FRAMES) for k in range(R.FRAMES)],
                "template_id": "mannequin", "seed": 1, "no_background": True}
        (R.OUT / d).mkdir(parents=True, exist_ok=True)
        (R.OUT / d / "request.json").write_text(json.dumps({k: v for k, v in body.items() if k != "first_frame"}, indent=1))
        r = pl.post("/animate-with-skeleton-v3", body, estimate=3, tag=f"beetle2_walk_{d}")
        j = pl.wait(r["background_job_id"])
        for i, x in enumerate(j["last_response"]["images"]):
            to_img(x).save(R.OUT / d / f"walk_{i}.png")
        print("animated", d, len(j["last_response"]["images"]), "frames, usage", j.get("usage"))
        print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


# The horn jab, its melee attack, on the rig. PixMiniMax drew it from text well facing east and
# south-east, but facing north and north-east it lost track of which end is the head: a spike
# grew out of the rear, or it turned round to face the camera (Claude's read; anim_beetle2.py).
# The rig knows where the head is in every facing. The body draws back, then lunges JAB_FWD px,
# the hips taking their legs' share and the feet planted, while the head reaches JAB_REACH px
# further and pitches nose-down until the horn is level, as the text jabs did, then all settle.
JAB_PITCH = [0.0, -0.2, 0.5, 1.0, 1.0, 0.6, 0.25, 0.05]  # of the pitch that levels the horn; up (-)
JAB_LUNGE = [0.0, -0.6, 0.3, 1.0, 0.9, 0.5, 0.2, 0.0]  # the body forward (+) or drawn back (-)
JAB_FWD = 3.0
JAB_REACH = 3.0
JAB_LEGS = {"front": 1.0, "mid": 0.8, "hind": 0.6}
HEAD_CHAIN = ("head", "horn", "horn_tip", "jaw")


def horn_level() -> float:
    """The nose-down pitch, in radians, that brings the horn level."""
    j = skeleton()
    (_, u0, _, h0), (_, u1, _, h1) = j["horn"], j["horn_tip"]
    return math.atan2(h1 - h0, u1 - u0)


def jab_skeleton(phase: float) -> dict[str, tuple[str | None, float, float, float]]:
    k = int(round(phase * R.FRAMES)) % R.FRAMES
    j = skeleton()
    lunge = JAB_LUNGE[k]
    out = {}
    for name, (parent, u, v, h) in j.items():
        part = name.split("_")[0]
        fwd = JAB_FWD * lunge
        if name.endswith("_hip"):
            fwd *= JAB_LEGS[part]
        elif name.endswith("_knee"):
            fwd *= JAB_LEGS[part] / 2
        elif name.endswith("_foot"):
            fwd = 0.0
        elif name == "neck":
            fwd += 0.5 * JAB_REACH * lunge
        out[name] = (parent, u + fwd, v, h)
    hu, hh = j["head"][1], j["head"][3]
    for name in HEAD_CHAIN:
        parent, u, v, h = j[name]
        a = horn_level() * JAB_PITCH[k] * (0.5 if name == "jaw" else 1.0)  # the jaw swings half, staying under
        du, dh = u - hu, h - hh
        du, dh = du * math.cos(a) + dh * math.sin(a), dh * math.cos(a) - du * math.sin(a)
        out[name] = (parent, hu + du + (JAB_FWD + JAB_REACH) * lunge, v, hh + dh)
    return out


# The rake, its work. Henry, asked how it should look when it mines, builds or repairs: "Rakes
# with front legs" (the body still, the two front legs scraping at the ground in front in turn,
# like a dog digging). Each front foot in turn lifts and reaches forward, comes down ahead of
# where it stood, drags back along the ground past it, and steps back into place, while the
# other five feet stay planted. The chest and head dip a little as it leans in, most at each
# stroke's scrape. Claude's numbers, for the beetle's 17 to 19 px between feet.
RAKE_FWD = [3.0, 6.5, 3.0, -2.0]  # the raking foot ahead (+) of where it stands, over its four frames
RAKE_LIFT = [4.0, 2.0, 0.0, 0.5]  # and above the ground
RAKE_DIP = [0.4, 0.9, 1.2, 0.8, 0.4, 0.9, 1.2, 0.8]  # px the chest and head dip, frame by frame


def rake_skeleton(phase: float) -> dict[str, tuple[str | None, float, float, float]]:
    k = int(round(phase * R.FRAMES)) % R.FRAMES
    s = k % 4
    j = skeleton()
    out = {}
    for name, (parent, u, v, h) in j.items():
        dip = 0.0
        if name in ("chest", "neck", *HEAD_CHAIN):
            dip = RAKE_DIP[k]
        elif name in ("body", "shell_top"):
            dip = 0.5 * RAKE_DIP[k]
        elif name.startswith("front_") and name.endswith("_hip"):
            dip = 0.7 * RAKE_DIP[k]
        out[name] = (parent, u, v, h - dip)
    leg = "front_left" if k < 4 else "front_right"
    parent, u, v, h = j[f"{leg}_foot"]
    out[f"{leg}_foot"] = (parent, u + RAKE_FWD[s], v, h + RAKE_LIFT[s])
    parent, u, v, h = j[f"{leg}_knee"]
    out[f"{leg}_knee"] = (parent, u + 0.6 * RAKE_FWD[s], v, h + 1.2 * RAKE_LIFT[s] + (1.0 if RAKE_LIFT[s] > 0.5 else 0.0))
    return out


_posed = R.posed


def posed(phase: float | None, act: str = "walk", d: str | None = None):
    if act == "jab" and phase is not None:
        return jab_skeleton(phase)
    if act == "rake" and phase is not None:
        return rake_skeleton(phase)
    return _posed(phase, act, d)


R.posed = posed
ACTS = {"jab": ("stabs with its horn: draws back a little, then lunges forward, swinging its long straight horn "
                "down until it is level and thrusting it straight ahead, then pulls back to the starting pose; its "
                "six feet stay planted; its wing cases stay closed; no other effects"),
        "rake": ("digs at the ground in front of it with its two front legs like a dog digging: one front leg "
                 "reaches forward and scrapes back along the ground, then the other; its body and head stay still, "
                 "leaning in a little; its other four feet stay planted; its wing cases stay closed; no dirt, no "
                 "dust, no other effects")}


def animate_act(kind: str, directions: list[str]) -> None:
    """PixelLab's skeleton animation draws an act (the jab, the rake) from the rig:
    OUT/<kind>/<facing>/<k>.png. A last argument sN draws again with seed N, keeping the draw
    before as <facing>_v<N-1>."""
    import pl
    from run_pl import to_img
    seed = 1
    if directions and directions[-1].startswith("s") and directions[-1][1:].isdigit():
        seed, directions = int(directions[-1][1:]), directions[:-1]
    for d in directions:
        src = R.MIRROR.get(d, d)
        body = {"description": DESC, "action": ACTS[kind], "direction": d, "view": "high top-down",
                "first_frame": pl.b64(R.STANCE / f"{src}.png"), "first_frame_keypoints": R.keypoints(d),
                "rig": R.rig(d), "keypoints": [R.keypoints(d, k / R.FRAMES, kind) for k in range(R.FRAMES)],
                "template_id": "mannequin", "seed": seed, "no_background": True}
        out = R.OUT / kind / d
        if seed > 1 and out.exists():
            out.rename(R.OUT / kind / f"{d}_v{seed - 1}")
        out.mkdir(parents=True, exist_ok=True)
        (out / "request.json").write_text(json.dumps({k: v for k, v in body.items() if k != "first_frame"}, indent=1))
        r = pl.post("/animate-with-skeleton-v3", body, estimate=3, tag=f"beetle2_{kind}_{d}")
        j = pl.wait(r["background_job_id"])
        for i, x in enumerate(j["last_response"]["images"]):
            to_img(x).save(out / f"{i}.png")
        print("drew", kind, d, len(j["last_response"]["images"]), "frames, usage", j.get("usage"))
        print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def act_sheet(kind: str = "jab", dirs: list[str] | None = None, scale: int = 4) -> Path:
    """The act's stick figure over each standing picture, frame by frame: a check before drawing."""
    dirs = dirs or ["south", "south-east", "east", "north-east", "north"]
    tiles = [[R.draw(R.picture(d), d, R.keypoints(d, k / R.FRAMES, kind), scale) for k in range(R.FRAMES)]
             for d in dirs]
    w, h = tiles[0][0].size
    out = Image.new("RGBA", (w * R.FRAMES, h * len(dirs)), (30, 30, 30, 255))
    for i, row in enumerate(tiles):
        for k, im in enumerate(row):
            out.alpha_composite(im, (k * w, i * h))
    path = HERE / "previews" / f"beetle2_rig_{kind}.png"
    out.save(path)
    print(path, out.size)
    return path


def walk_8dir(dirs: list[str] | None = None, name: str = "beetle2_walk_8dir.gif") -> Path:
    """The drawn walk in the eight facings (or those drawn so far), in the sprite test's layout
    (check.py's anim_gif: 4x2, x3, 10 fps), the west side flipped from the east side; beside each,
    the rig's stick figure for the same frame."""
    import numpy as np
    import check as ck
    scale, TOP, PAD = 3, 22, 6
    dirs = dirs or [d for d in ck.DIRS if (R.OUT / R.MIRROR.get(d, d) / "walk_0.png").exists()]
    fr, names = {}, {}
    for d in dirs:
        src = R.MIRROR.get(d, d)
        frames = [np.array(Image.open(R.OUT / src / f"walk_{k}.png").convert("RGBA")) for k in range(R.FRAMES)]
        fr[d] = [f[:, ::-1] for f in frames] if d in R.MIRROR else frames
        names[d] = f"{d} ({ck.SHORT[src]} flipped)" if d in R.MIRROR else d
    H, W = fr[dirs[0]][0].shape[:2]
    cols = 4
    rows = -(-len(dirs) // cols)
    cw, ch = W * scale, H * scale + TOP
    big = ck.soldier.font(15)
    out = []
    for t in range(R.FRAMES):
        im = Image.new("RGB", (cols * (cw + PAD) + PAD, rows * (ch + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((PAD, 4), "2x2 beetle, 3D rig: walk, drawn by PixelLab from the rig. x3, 10 fps", fill=(240, 240, 240),
                font=big)
        for i, d in enumerate(dirs):
            x0, y0 = PAD + (i % cols) * (cw + PAD), 26 + PAD + (i // cols) * (ch + PAD)
            dr.text((x0 + 2, y0 + 2), names[d], fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.backdrop("walk"))
            b = ck.up(fr[d][t], scale)
            im.paste(b, (x0, y0 + TOP), b)
        out.append(im)
    path = HERE / "previews" / name
    ck.save_gif(out, path, 1000 // ck.FPS)
    print(path)
    return path


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    {"fit": fit, "rest": rest_sheet, "gait": gait_gif, "animate": lambda: animate(sys.argv[2:] or ["east"]),
     "walk_8dir": walk_8dir, "jab": lambda: act_sheet("jab"),
     "draw_jab": lambda: animate_act("jab", sys.argv[2:] or ["north"]), "rake": lambda: act_sheet("rake"),
     "draw_rake": lambda: animate_act("rake", sys.argv[2:] or ["east"])}.get(cmd, lambda: print(__doc__))()
