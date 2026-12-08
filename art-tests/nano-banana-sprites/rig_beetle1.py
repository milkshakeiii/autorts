#!/usr/bin/env python3
"""The 1x1 beetle's slingshot shot from a rig: rig3d.py's projection and cameras, with the
beetle's own skeleton (two legs, four arms, the slingshot and its band, the stick).

Henry, of the slingshot drawn from text: "totally wonky", then of its full-draw key pose drawn
as a still: "the slightshot animations don't look close". On his word before that ("try the key
pose approach and if it doesn't work we'll try rigging it"), the slingshot goes to a rig.

Its standing pictures don't agree with one 3D body: facing east (nb_1) the far upper hand holds
the slingshot out in front of the chest, facing south it holds it out to the side. So, as the 2x2
beetle's landing pinned both ends (design/rigging.md), every joint's rest place is read off each
picture by eye (PIN). The shot's key poses are posed once in 3D and projected through each
facing's fitted camera, and each frame blends the arms from the picture's rest pose into those
poses and back, so the aim and the draw are the same in every facing. The legs stay planted; the
body leans back a little at full draw and forward at the release; the stick stays in its hand.

    python rig_beetle1.py fit             # a camera per facing, fitted to body points on the pictures
    python rig_beetle1.py rest            # previews/beetle1_rig_rest.png: the rest pose on each picture
    python rig_beetle1.py shot            # previews/beetle1_rig_shot.png and .gif: the shot on the rig
    python rig_beetle1.py shot_fix        # previews/beetle1_rig_shot_fix.png and .gif: south, east and north on
                                          # the rig with Henry's fixes (the sway, north hidden, east's hand)
    python rig_beetle1.py shot_east       # previews/beetle1_rig_shot_east.png and .gif: east, its near lower hand
                                          # drawing the band
    python rig_beetle1.py scoop           # previews/beetle1_rig_scoop.png and .gif: the scoop (its work) on the rig
    python rig_beetle1.py scoop_fix       # previews/beetle1_rig_scoop_fix.png and .gif: east and north-east changed
    python rig_beetle1.py scoop_ne        # previews/beetle1_rig_scoop_ne.png and .gif: north-east, the far hand hidden
    python rig_beetle1.py scoop_turns     # previews/beetle1_rig_scoop_turns.png and .gif: east and north-east, in turn
    python rig_beetle1.py draw_scoop DIR..# PixelLab draws the scoop's 8 frames per facing (3 generations each)
    python rig_beetle1.py drawn_scoop     # previews/beetle1_work_rig.gif and .png, as drawn does for the shot
    python rig_beetle1.py draw_shot DIR.. # PixelLab draws the shot's 8 frames per facing (3 generations
                                          # each); Henry, of the rig: "Yes, draw it"
    python rig_beetle1.py drawn           # previews/beetle1_ranged_rig.gif: the drawn shot, all eight facings,
                                          # and previews/beetle1_ranged_rig.png: each frame beside the rig's
    python rig_beetle1.py redrawn DIR.. [vN]  # previews/beetle1_ranged_rig_redraw[_vN].gif: the draws before
                                          # (first, or vN) beside the ones in use

The standing pictures are raw/pixellab/beetle1/stance (anim_beetle1.py stance, east replaced by
nb_1), 48 px square. The west side is the east side mirrored.
"""
from __future__ import annotations

import json
import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

import rig3d as R

HERE = Path(__file__).resolve().parent
STANCE = HERE / "raw" / "pixellab" / "beetle1" / "stance"
OUT = HERE / "raw" / "pixellab" / "beetle1" / "rig"
FIT = OUT / "fit.json"
CANVAS = 48
DIRS5 = ["south", "south-east", "east", "north-east", "north"]
FRAMES = 8

# The body in 3D at rest, in px: u forward, v to its left, h up. Claude's measures, off the
# pictures facing south (its width) and east (its depth and height). Its slingshot is in its
# upper left hand and its stick in its upper right, in every picture.
SIDES = (("left", 1.0), ("right", -1.0))
BODY = {  # name: (parent, u, v, h)
    "body": (None, 0.0, 0.0, 12.0),
    "pelvis": ("body", 0.0, 0.0, 8.0),
    "chest": ("body", 0.5, 0.0, 16.0),
    "neck": ("chest", 1.0, 0.0, 19.0),
    "head": ("neck", 1.5, 0.0, 22.5),
    "shell_top": ("chest", -4.0, 0.0, 22.0),
    "rump": ("body", -7.0, 0.0, 12.0),
}
# The antennae, the stick and the slingshot get joints of their own, so PixelLab sees them as
# parts and not as more limbs (the Megabeast's tusks walked until they had theirs).
HEAD_PARTS = {"antenna_left": ("head", 2.5, 4.0, 30.0), "antenna_right": ("head", 2.5, -4.0, 30.0)}
LIMB = {  # per side: joint -> (parent, u, v out from the middle, h)
    "leg_{s}_hip": ("pelvis", 0.0, 3.5, 7.0), "leg_{s}_knee": ("leg_{s}_hip", 0.5, 3.8, 3.5),
    "leg_{s}_foot": ("leg_{s}_knee", 0.5, 4.0, 0.0),
    "upper_{s}_shoulder": ("chest", 0.5, 6.0, 16.5), "upper_{s}_elbow": ("upper_{s}_shoulder", 1.0, 9.5, 16.5),
    "upper_{s}_hand": ("upper_{s}_elbow", 1.5, 13.0, 16.5),
    "lower_{s}_shoulder": ("chest", 0.5, 6.0, 12.0), "lower_{s}_elbow": ("lower_{s}_shoulder", 1.0, 9.0, 10.5),
    "lower_{s}_hand": ("lower_{s}_elbow", 1.5, 11.5, 9.0),
}
TOOLS = {  # the slingshot's handle end, its fork and the band's pouch (between the prong tips at rest); the stick
    "sling_base": ("upper_left_hand", 1.5, 13.0, 13.0), "sling_fork": ("upper_left_hand", 1.5, 13.0, 20.0),
    "pouch": ("sling_fork", 1.5, 13.0, 22.0),
    "stick_top": ("upper_right_hand", 1.5, -13.0, 26.0), "stick_end": ("upper_right_hand", 1.5, -13.0, 12.0),
}


def skeleton() -> dict[str, tuple[str | None, float, float, float]]:
    """Every joint at rest, parents first."""
    j = dict(BODY)
    j.update(HEAD_PARTS)
    for s, sgn in SIDES:
        for name, (parent, u, v, h) in LIMB.items():
            j[name.format(s=s)] = (parent.format(s=s), u, sgn * v, h)
    j.update(TOOLS)
    return j


# Every joint's rest place on each picture, read off it by eye at 14x on a grid (Claude's reads):
# hips where the leg meets the body, knees at the bend, feet where they stand; shoulders where an
# arm leaves the body, elbows at the bend, hands where they grip. Joints the picture hides are
# placed where they would be behind the body. The pouch sits between the slingshot's prong tips.
PIN = {
    "south": {
        "body": (23.5, 30.5), "pelvis": (23.5, 34), "chest": (23.5, 27), "neck": (23.5, 24), "head": (23.5, 19),
        "shell_top": (23.5, 18), "rump": (23.5, 31), "antenna_left": (29.5, 11.5), "antenna_right": (17.5, 11.5),
        "leg_left_hip": (27, 35), "leg_left_knee": (27.5, 38), "leg_left_foot": (28, 40.5),
        "leg_right_hip": (20.5, 35), "leg_right_knee": (20.5, 38), "leg_right_foot": (19.5, 40.5),
        "upper_left_shoulder": (30.5, 25.5), "upper_left_elbow": (33.5, 25.5), "upper_left_hand": (36.5, 25.5),
        "lower_left_shoulder": (30.5, 30.5), "lower_left_elbow": (33, 32.5), "lower_left_hand": (35.5, 34),
        "upper_right_shoulder": (17, 25.5), "upper_right_elbow": (13, 25.5), "upper_right_hand": (9.5, 25.5),
        "lower_right_shoulder": (16.5, 30.5), "lower_right_elbow": (13.5, 32.5), "lower_right_hand": (10.5, 34),
        "sling_base": (36.5, 29), "sling_fork": (36.5, 22), "pouch": (37, 20),
        "stick_top": (8.5, 16), "stick_end": (9, 30),
    },
    "south-east": {
        "body": (24, 30), "pelvis": (23.5, 34), "chest": (24.5, 26.5), "neck": (24.5, 23), "head": (25, 18.5),
        "shell_top": (21, 18.5), "rump": (17.5, 30), "antenna_left": (28.5, 10.5), "antenna_right": (21, 12.5),
        "leg_left_hip": (26.5, 35), "leg_left_knee": (27, 37.5), "leg_left_foot": (27.5, 39.5),
        "leg_right_hip": (21, 35), "leg_right_knee": (20.5, 38), "leg_right_foot": (20, 40.5),
        "upper_left_shoulder": (29.5, 23.5), "upper_left_elbow": (32.5, 23.5), "upper_left_hand": (35.5, 23.5),
        "lower_left_shoulder": (29.5, 28.5), "lower_left_elbow": (31.5, 30.5), "lower_left_hand": (34, 32.5),
        "upper_right_shoulder": (19, 26), "upper_right_elbow": (17, 26.5), "upper_right_hand": (14.5, 26.5),
        "lower_right_shoulder": (19, 31), "lower_right_elbow": (17.5, 33), "lower_right_hand": (15.5, 34.5),
        "sling_base": (35.5, 26), "sling_fork": (35.5, 20.5), "pouch": (36, 18),
        "stick_top": (13.5, 17), "stick_end": (14, 31),
    },
    # nb_1: the near upper arm crosses the chest to hold the stick upright in front of the head; the
    # far upper arm holds the slingshot out in front of the chest. The far lower arm was pinned inside the
    # body, as if it didn't show; Henry circled it on the picture (2026-12-07): it hangs down in front of the
    # belly, its hand by the near thigh. Pinned there since; the shot was drawn from the old pins.
    "east": {
        "body": (24.5, 29.5), "pelvis": (25, 33.5), "chest": (26, 26), "neck": (26.5, 23.5), "head": (27.5, 19),
        "shell_top": (22, 17.5), "rump": (18.5, 28), "antenna_left": (27, 10), "antenna_right": (28.5, 9),
        "leg_left_hip": (24, 34), "leg_left_knee": (23.5, 37), "leg_left_foot": (23, 39.5),
        "leg_right_hip": (26, 34), "leg_right_knee": (26.5, 37), "leg_right_foot": (27.5, 39.5),
        "upper_left_shoulder": (28, 24.5), "upper_left_elbow": (31, 25), "upper_left_hand": (35.5, 24.5),
        "lower_left_shoulder": (24.5, 28.5), "lower_left_elbow": (23.5, 31), "lower_left_hand": (25.5, 33.5),
        "upper_right_shoulder": (25, 26), "upper_right_elbow": (26, 27), "upper_right_hand": (27.5, 26.5),
        "lower_right_shoulder": (28.5, 30), "lower_right_elbow": (31, 30.5), "lower_right_hand": (33, 31.5),
        "sling_base": (35.5, 27), "sling_fork": (35, 22), "pouch": (35, 18.5),
        "stick_top": (27.5, 16.5), "stick_end": (27.5, 30.5),
    },
    # The slingshot shows at the far side, its arms behind the shell's left edge.
    "north-east": {
        "body": (22.5, 29), "pelvis": (23.5, 34), "chest": (24, 24), "neck": (23, 19.5), "head": (25.5, 15.5),
        "shell_top": (20.5, 21.5), "rump": (19.5, 34), "antenna_left": (21.5, 10), "antenna_right": (31.5, 12.5),
        "leg_left_hip": (20, 35), "leg_left_knee": (19.5, 37.5), "leg_left_foot": (19, 39.5),
        "leg_right_hip": (27, 34.5), "leg_right_knee": (27.5, 37.5), "leg_right_foot": (29, 40),
        "upper_left_shoulder": (17.5, 22.5), "upper_left_elbow": (15.5, 22.5), "upper_left_hand": (14, 22.5),
        "lower_left_shoulder": (17, 28), "lower_left_elbow": (15.5, 30), "lower_left_hand": (14.5, 32),
        "upper_right_shoulder": (29.5, 26), "upper_right_elbow": (32, 26.5), "upper_right_hand": (35, 26.5),
        "lower_right_shoulder": (30, 30), "lower_right_elbow": (31.5, 32), "lower_right_hand": (33.5, 34),
        "sling_base": (14.5, 24), "sling_fork": (13.5, 20), "pouch": (12.5, 17),
        "stick_top": (35.5, 17), "stick_end": (35.5, 31),
    },
    "north": {
        "body": (24.5, 28.5), "pelvis": (24.5, 34.5), "chest": (24.5, 24), "neck": (24, 20), "head": (24, 16.5),
        "shell_top": (24.5, 21), "rump": (24.5, 35), "antenna_left": (19.5, 12), "antenna_right": (29, 11.5),
        "leg_left_hip": (21, 35.5), "leg_left_knee": (20.5, 38), "leg_left_foot": (20, 40.5),
        "leg_right_hip": (28, 35.5), "leg_right_knee": (28.5, 38), "leg_right_foot": (29, 40.5),
        "upper_left_shoulder": (17, 25.5), "upper_left_elbow": (14, 25.5), "upper_left_hand": (11.5, 25.5),
        "lower_left_shoulder": (17, 30.5), "lower_left_elbow": (15, 32), "lower_left_hand": (13, 33.5),
        "upper_right_shoulder": (31.5, 25.5), "upper_right_elbow": (34.5, 25.5), "upper_right_hand": (37.5, 25.5),
        "lower_right_shoulder": (31.5, 30.5), "lower_right_elbow": (33.5, 32), "lower_right_hand": (35, 33.5),
        "sling_base": (11, 29.5), "sling_fork": (11, 22), "pouch": (11, 20),
        "stick_top": (38.5, 16), "stick_end": (38.5, 30),
    },
}
# The points each camera is fitted to: the body's, which the pictures agree on, not the arms'.
FIT_ON = ("head", "neck", "chest", "leg_left_hip", "leg_right_hip", "leg_left_foot", "leg_right_foot")
# The camera's tilt, fixed (Claude's choice): an upright body's points don't settle it, and fitted
# free it went to its 10 degree floor facing south, south-east and east. The 2x2 beetle's and the
# Megabeast's fits, whose spread legs settle it, came out 19 to 40 degrees; 28 is about their mean.
ELEV = 28.0


def cams() -> dict:
    return json.loads(FIT.read_text())["cams"] if FIT.exists() else {}


def camera(d: str) -> dict:
    c = cams()
    if d in R.MIRROR:
        m = dict(c[R.MIRROR[d]])
        m["cx"], m["turn"] = CANVAS - m["cx"], -m["turn"]
        return m
    return c[d]


def fit() -> None:
    """A camera per facing (centre, scale, a small turn; the tilt ELEV), least squares over FIT_ON."""
    import numpy as np
    from scipy.optimize import least_squares
    j = skeleton()
    out, err = {}, {}
    for d in DIRS5:
        def resid(p):
            cam = dict(zip(["cx", "cy", "s", "turn"], p), elev=ELEV)
            pts = R.project(d, j, cam)
            r = [v for n in FIT_ON for v in (pts[n][0] - PIN[d][n][0], pts[n][1] - PIN[d][n][1])]
            return np.array(r + [0.3 * cam["turn"]])
        sol = least_squares(resid, [24.0, 40.0, 1.2, 0.0], bounds=([0, 0, 0.6, -25], [48, 48, 2.0, 25]),
                            loss="soft_l1", f_scale=1.0)
        out[d] = {k: round(float(v), 3) for k, v in zip(["cx", "cy", "s", "turn"], sol.x)} | {"elev": ELEV}
        e = resid(sol.x)[:-1].reshape(-1, 2)
        err[d] = {n: round(float(np.hypot(*v)), 1) for n, v in zip(FIT_ON, e)}
    FIT.parent.mkdir(parents=True, exist_ok=True)
    FIT.write_text(json.dumps({"cams": out, "error_px": err}, indent=1))
    print(FIT.read_text())


# The shot, posed once in 3D (Claude's poses). AIM: the upper left arm straight out ahead at the
# height of its chin, the slingshot upright in its hand, a little left of the middle line; the
# lower left hand up at the pouch. DRAWN: the lower left hand has pulled the pouch straight back
# to beside its face, the elbow out and back. RELEASE: the pouch snaps forward through the fork,
# the empty hand still back.
AIM_HAND = (11.0, 3.0, 19.0)
AIM_ELBOW = (6.0, 6.5, 18.0)
SLING_DOWN, SLING_UP = 3.0, 3.5  # the handle below the hand, the fork above it
DRAWN_POUCH_U = 2.5  # how far forward the pouch is at full draw: beside the face
LOWER_ELBOW_AIM = (4.0, 8.5, 14.0)
LOWER_ELBOW_DRAWN = (-1.0, 8.5, 16.0)
# Which lower hand draws the band. Henry, of east drawn with the far lower hand brought in front: "east the
# other hand is still still". That far arm isn't in the picture facing east, and PixelLab drew its pull as a
# band from the chest, while the near lower arm, the one in sight, kept its pose. So facing east the near
# lower hand draws (Claude's choice), crossing in front of the chest, as a slingshot is usually drawn with
# the other hand; the far one stays hidden behind the body. Its elbow stays out on its own side.
DRAWER = {"east": "lower_right"}
ELBOWS = {"lower_left": (LOWER_ELBOW_AIM, LOWER_ELBOW_DRAWN), "lower_right": ((5.0, -4.0, 13.5), (0.0, -5.0, 15.5))}


def drawer(d: str) -> str:
    return DRAWER.get(d, "lower_left")


def lo_chain(d: str) -> tuple[str, str, str]:
    a = drawer(d)
    return f"{a}_shoulder", f"{a}_elbow", f"{a}_hand"
SNAP = 2.0  # px the pouch flies through the fork at the release

# Frame by frame: which pose, and how far each arm has gone from the picture into it.
POSE = ["rest", "aim", "aim", "drawing", "drawn", "release", "aim", "aim"]
W_UP = [0.0, 0.5, 1.0, 1.0, 1.0, 1.0, 0.55, 0.15]  # the slingshot arm, the slingshot and the pouch
W_LO = [0.0, 0.5, 1.0, 1.0, 1.0, 1.0, 0.3, 0.0]  # the drawing arm
LO_FROM = ["rest", "aim", "aim", "drawing", "drawn", "drawn", "drawn", "drawn"]  # the drawing arm's pose
LEAN = [0.0, 0.0, 0.0, -0.4, -0.7, 0.5, 0.2, 0.0]  # px the chest leans forward (+) or back (-)
# Henry, of the shot drawn facing south: "south needs a little bit of sway, it's too still". So the upper body
# sways across and rolls about the hips with the shot (Claude's numbers): toward the slingshot's side (+) as it
# raises it, back as it draws, further back at the release's recoil, then home. The head moves about 1.8 px at
# most; PixelLab draws less body motion than it is asked for (design/rigging.md). One rig for every facing:
# facing east and west the sway runs toward and away from the camera and hardly shows.
SWAY = [0.0, 0.5, 1.0, 0.6, -0.3, -1.0, -0.6, -0.2]  # px, to its left (+)
ROLL_PER_PX = math.radians(3.0)  # roll about the hips, per px of sway
ROLL_AXIS = 8.0  # the hips' height
UP_CHAIN = ("upper_left_shoulder", "upper_left_elbow", "upper_left_hand", "sling_base", "sling_fork", "pouch")
LO_CHAIN = ("lower_left_shoulder", "lower_left_elbow", "lower_left_hand")
LEANS = {"chest": 1.0, "neck": 1.0, "head": 1.0, "antenna_left": 1.0, "antenna_right": 1.0, "shell_top": 1.0,
         "body": 0.5, "rump": 0.5, "upper_right_shoulder": 1.0, "upper_right_elbow": 1.0, "upper_right_hand": 1.0,
         "stick_top": 1.0, "stick_end": 1.0, "lower_right_shoulder": 1.0, "lower_right_elbow": 1.0,
         "lower_right_hand": 1.0, "upper_left_shoulder": 1.0, "lower_left_shoulder": 1.0, "leg_left_hip": 0.2,
         "leg_right_hip": 0.2}


def sway_weight(n: str) -> float:
    """How much of the sway and roll a joint takes: the arms and tools ride the chest; the legs stay."""
    if n.startswith(("upper_", "lower_", "sling_", "pouch", "stick_")):
        return 1.0
    if n.startswith("leg_"):
        return 0.2 if n.endswith("_hip") else 0.1 if n.endswith("_knee") else 0.0
    return {"body": 0.5, "rump": 0.5, "pelvis": 0.3}.get(n, 1.0)


def pose3d(name: str, lean: float = 0.0, sway: float = 0.0, draws: str = "lower_left") -> dict:
    """The skeleton in one of the shot's poses, the chest leaning `lean` px and swaying `sway` px, the lower
    arm `draws` drawing the band."""
    out = _pose3d(name, lean, draws)
    if not sway:
        return out
    moved = {}
    for n, (p, u, v, h) in out.items():
        w = sway_weight(n)
        v, a = v + w * sway, -w * sway * ROLL_PER_PX  # rolled the same way, so the head goes furthest
        dh = h - ROLL_AXIS
        moved[n] = (p, u, v * math.cos(a) - dh * math.sin(a), ROLL_AXIS + dh * math.cos(a) + v * math.sin(a))
    return moved


def _pose3d(name: str, lean: float = 0.0, draws: str = "lower_left") -> dict:
    j = skeleton()
    out = {n: (p, u + lean * LEANS.get(n, 0.0), v, h) for n, (p, u, v, h) in j.items()}
    if name == "rest":
        return out
    hu, hv, hh = AIM_HAND
    sh = out["upper_left_shoulder"]
    du = sh[1] - j["upper_left_shoulder"][1]  # the lean, carried to the arm
    hand = (hu + du, hv, hh)
    fork = (hand[0], hv, hh + SLING_UP)
    pouch_rest = (hand[0], hv, hh + SLING_UP + 1.5)
    out["upper_left_elbow"] = ("upper_left_shoulder", AIM_ELBOW[0] + du, AIM_ELBOW[1], AIM_ELBOW[2])
    out["upper_left_hand"] = ("upper_left_elbow", *hand)
    out["sling_base"] = ("upper_left_hand", hand[0], hv, hh - SLING_DOWN)
    out["sling_fork"] = ("upper_left_hand", *fork)
    drawn = (DRAWN_POUCH_U + du, hv, fork[2] + 0.5)
    e_aim, e_drawn = ELBOWS[draws]
    side = 0.5 if draws == "lower_left" else -0.5  # the hand on the band, a little to its own side
    if name == "aim":
        pouch, lo_hand, lo_elbow = pouch_rest, (pouch_rest[0] - 0.5, hv + side, pouch_rest[2] - 1.0), e_aim
    elif name == "drawing":
        t = 0.6
        pouch = tuple(a + t * (b - a) for a, b in zip(pouch_rest, drawn))
        lo_hand = (pouch[0] - 0.5, hv + side, pouch[2] - 1.0)
        lo_elbow = tuple(a + t * (b - a) for a, b in zip(e_aim, e_drawn))
    elif name == "drawn":
        pouch, lo_hand, lo_elbow = drawn, (drawn[0] - 0.5, hv + side, drawn[2] - 1.0), e_drawn
    else:  # release: the pouch through the fork, the hand left where it let go
        pouch = (fork[0] + SNAP, hv, fork[2] + 1.0)
        lo_hand, lo_elbow = (drawn[0] - 0.5, hv + 2 * side, drawn[2] - 1.0), e_drawn
    out["pouch"] = ("sling_fork", *pouch)
    out[f"{draws}_hand"] = (f"{draws}_elbow", *lo_hand)
    out[f"{draws}_elbow"] = (f"{draws}_shoulder", lo_elbow[0] + du, lo_elbow[1], lo_elbow[2])
    return out


def _proj(d: str, j: dict) -> dict[str, tuple[float, float, float]]:
    return R.project(d, j, camera(d))


def rest2d(d: str) -> dict[str, tuple[float, float]]:
    """The pins; the west side's are the east side's, mirrored, left and right swapped."""
    if d in R.MIRROR:
        return {R._swap(n): (CANVAS - x, y) for n, (x, y) in rest2d(R.MIRROR[d]).items()}
    return {n: (float(x), float(y)) for n, (x, y) in PIN[d].items()}


def frame2d(d: str, k: int | None, act: str = "shot") -> dict[str, tuple[float, float]]:
    """Each joint on the picture in frame k (None: at rest). The body moves from its pin by the
    lean, projected. Each arm of the shot goes from its pin to its pose, projected and moved to
    the arm's pinned shoulder, by W_UP or W_LO. act "scoop" is the work (scoop2d)."""
    rest = rest2d(d)
    if k is None:
        return rest
    if act == "scoop":
        return scoop2d(d, k)
    a = _proj(d, pose3d("rest"))
    lean = _proj(d, pose3d("rest", LEAN[k], SWAY[k], drawer(d)))
    out = {n: (rest[n][0] + lean[n][0] - a[n][0], rest[n][1] + lean[n][1] - a[n][1]) for n in rest}
    inside = outline(d) if R.MIRROR.get(d, d) in HIDE else None
    for chain, w, pose in ((UP_CHAIN, W_UP[k], POSE[k]), (lo_chain(d), W_LO[k], LO_FROM[k])):
        if not w or pose == "rest":
            continue
        p = _proj(d, pose3d(pose, LEAN[k], SWAY[k], drawer(d)))
        sh, up = chain[0], UP_CHAIN[0]
        ox, oy = rest[sh][0] - a[sh][0], rest[sh][1] - a[sh][1]  # onto the pinned shoulder
        ux, uy = rest[up][0] - a[up][0], rest[up][1] - a[up][1]
        for n in chain[1:]:
            # The drawing hand goes where the band is, so it takes the slingshot arm's offset, and its
            # elbow half of it: on their own shoulder's, facing east the hand missed the band by 3 px.
            f = 1.0 if n.endswith("_hand") and chain is not UP_CHAIN else 0.5 if chain is not UP_CHAIN else 0.0
            tx, ty = p[n][0] + ox + f * (ux - ox), p[n][1] + oy + f * (uy - oy)
            if inside:
                tx, ty = tuck(inside, tx, ty, out["body"])
            out[n] = (out[n][0] + w * (tx - out[n][0]), out[n][1] + w * (ty - out[n][1]))
    return out


# Henry, of the shot drawn facing north: "north needs the shell to obscure everything". Seen from behind, the
# slingshot, its band and both arms that shoot it go behind the body: each pose's joint slides toward the
# middle of the shell until it is TUCK px inside the standing picture's outline (as rigging.md's hidden legs
# are), and the arms blend there from their places in the picture, so they swing in behind the shell and back.
HIDE = {"north"}
TUCK = 2


def outline(d: str):
    """A test for a point TUCK px or more inside the standing picture's outline."""
    from PIL import ImageFilter
    a = picture(d).getchannel("A").point(lambda v: 255 if v > 0 else 0).filter(ImageFilter.MinFilter(2 * TUCK + 1))
    return lambda x, y: 0 <= x < CANVAS and 0 <= y < CANVAS and a.getpixel((int(x), int(y))) > 0


def tuck(inside, x: float, y: float, to: tuple[float, float]) -> tuple[float, float]:
    """(x, y) slid along the line to `to` until it is inside."""
    n = max(math.hypot(to[0] - x, to[1] - y), 1e-6)
    for step in range(0, int(2 * n) + 1):
        px, py = x + (to[0] - x) * step / (2 * n), y + (to[1] - y) * step / (2 * n)
        if inside(px, py):
            return px, py
    return to


# The scoop, its work. Henry, asked how it works: "Scoops with lower hands", and "i bet you'll have to rig work
# because we want it to use the middle hands". So the rig: feet planted, it bends its knees a little and bows its
# upper body forward from the hips, and its two lower (middle) hands take turns, left then right, reaching down in
# front, digging in and scooping up to its belly. The upper hands keep the slingshot and the stick, riding the chest
# (they tip forward with the bow). One loop starts and ends standing, as the Megabeast's dig does: work loops while
# the unit works. Claude's numbers. The lower arms are short (6.3 px from shoulder to hand), so each hand is put where
# its arm reaches, the elbow bent out to the side; the first try placed the hands on the ground and stretched the
# arms to twice their length.
SCOOP_BOW = [0.0, 12.0, 20.0, 10.0, 12.0, 20.0, 10.0, 3.0]  # degrees the upper body bows forward from the hips
SCOOP_CROUCH = [0.0, 0.8, 1.5, 0.8, 0.8, 1.5, 0.8, 0.3]  # px the hips sink, the knees going forward
SCOOP_SWAY = [0.0, 0.3, 0.5, 0.2, -0.3, -0.5, -0.2, 0.0]  # toward the scooping hand's side, as in the shot
# Where the hand goes from its shoulder: forward, inward (toward the middle), up.
SCOOP_HAND = {"reach": (4.5, -1.0, -3.5), "dig": (3.3, -1.8, -4.8), "up": (2.5, -3.0, -0.5)}
SCOOP_SEQ = {"left": [None, "reach", "dig", "up", "up", None, None, None],
             "right": [None, None, None, None, "reach", "dig", "up", "up"]}
SCOOP_W = {"left": [0.0, 1.0, 1.0, 1.0, 0.3, 0.0, 0.0, 0.0], "right": [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.3]}
# Facing east only the near lower arm is in the picture, and a far hand brought out to work drew no hand (the
# shot's lesson, rigging.md). So facing east the near hand scoops in both halves of the loop; the far arm rests.
# Henry, of the first draw: "northeast: hand teleports through back of shell" (the far hand crossed 8 px behind
# the shell to reach forward). So facing north-east too the near hand did both scoops, the far arm resting. Of that
# draw: "northeast: the left hand is still. I recommend you just use the rig to make the left hand disappear when
# it moves, because it will be obscured by the shell." So facing north-east the hands take turns again, and on its
# turn the far (left) lower arm folds into its shoulder, inside the shell's outline (HIDE_HAND): it goes out of
# sight behind the shell, and comes back to rest after.
# Henry, of east's second draw: "east: one hand moves now, the other is still still", and he circled the other on
# the picture: the far lower arm, hanging in front of the belly (pinned there since). So facing east the hands take
# turns too: that one first, swinging out ahead below the near arm, down by its knees and up to its chest; then the
# near one on its bigger arc. Both are drawn in front of the body (SIDE_SCOOP), as the picture has them.
SCOOPER: dict[str, str] = {}
HIDE_HAND = {"north-east": "left"}
BIG_ARC = {"east": "right", "north-east": "right"}  # the near lower hand that sweeps SCOOP_HAND_ONE
HAND_OF = {("east", "left"): {"reach": (5.0, -0.5, -4.0), "dig": (1.5, -1.0, -6.0), "up": (1.5, -2.5, 1.0)}}
SIDE_SCOOP = {"east": {"lower_left": "near"}}
# Henry, of the first draw: "east: hands don't move". The near hand rests out in front facing east, so reaching
# and digging moved it 1 to 3 px. Where one hand scoops it sweeps a quarter circle instead: out straight ahead,
# down in front of its knees, back up to its chest, each 5 to 7 px from the last on the picture.
SCOOP_HAND_ONE = {"reach": (6.0, -0.5, -1.0), "dig": (1.5, -1.0, -6.0), "up": (1.5, -2.5, 1.0)}
HIDE_SCOOP = {"north"}  # seen from behind, the shell hides the scooping hands, as it hides the shot


def _scoop_raw(k: int) -> dict:
    """The skeleton at rest, crouched and bowed as in frame k (no sway yet)."""
    bow, crouch = math.radians(SCOOP_BOW[k]), SCOOP_CROUCH[k]
    sk = skeleton()
    pu, ph = sk["pelvis"][1], sk["pelvis"][3] - crouch
    out = {}
    for n, (p, u, v, h) in sk.items():
        if n.endswith("_foot"):
            out[n] = (p, u, v, h)
        elif n.endswith("_knee"):
            out[n] = (p, u + 0.4 * crouch, v, h - 0.5 * crouch)
        elif n.endswith("_hip") or n == "pelvis":
            out[n] = (p, u, v, h - crouch)
        else:  # the upper body, turned forward about the hips
            du, dh = u - pu, h - crouch - ph
            out[n] = (p, pu + du * math.cos(bow) + dh * math.sin(bow), v,
                      ph + dh * math.cos(bow) - du * math.sin(bow))
    return out


def ik(s: tuple, h: tuple, l1: float, l2: float, hint: tuple) -> tuple[tuple, tuple]:
    """A two-bone arm from shoulder s toward hand h, the elbow bent toward `hint`: the elbow, and the
    hand pulled in if the arm can't reach."""
    dv = [h[i] - s[i] for i in range(3)]
    dist = math.sqrt(sum(x * x for x in dv)) or 1e-6
    ax = [x / dist for x in dv]
    d = min(dist, l1 + l2 - 0.05)
    hand = tuple(s[i] + ax[i] * d for i in range(3))
    a = (l1 * l1 - l2 * l2 + d * d) / (2 * d)
    r = math.sqrt(max(l1 * l1 - a * a, 0.0))
    dot = sum(hint[i] * ax[i] for i in range(3))
    perp = [hint[i] - dot * ax[i] for i in range(3)]
    pl = math.sqrt(sum(x * x for x in perp)) or 1e-6
    elbow = tuple(s[i] + ax[i] * a + perp[i] / pl * r for i in range(3))
    return elbow, hand


def scoop_body(k: int) -> dict:
    """Frame k's skeleton, crouched, bowed and swaying, the lower arms where the picture has them."""
    return pose_sway(_scoop_raw(k), SCOOP_SWAY[k])


def pose_sway(j: dict, sway: float) -> dict:
    if not sway:
        return j
    out = {}
    for n, (p, u, v, h) in j.items():
        w = sway_weight(n)
        v, a = v + w * sway, -w * sway * ROLL_PER_PX
        dh = h - ROLL_AXIS
        out[n] = (p, u, v * math.cos(a) - dh * math.sin(a), ROLL_AXIS + dh * math.cos(a) + v * math.sin(a))
    return out


def scoop_step(k: int, side: str, d: str) -> tuple[str | None, float]:
    """What the lower hand on `side` is doing in frame k, facing d, and how far it has gone from the
    picture into it."""
    who = SCOOPER.get(R.MIRROR.get(d, d))
    if who:  # one hand does both scoops
        if side != who:
            return None, 0.0
        half = "left" if SCOOP_W["left"][k] >= SCOOP_W["right"][k] else "right"  # the half of the loop it's in
        return SCOOP_SEQ[half][k], SCOOP_W[half][k]
    return SCOOP_SEQ[side][k], SCOOP_W[side][k]


def scoop_pose(k: int, side: str, d: str) -> tuple[dict, float]:
    """Frame k's skeleton with the lower hand on `side` where its scoop puts it, and how far that hand
    has gone from the picture into it."""
    step, wt = scoop_step(k, side, d)
    if not step:
        return scoop_body(k), 0.0
    j = _scoop_raw(k)
    sk = skeleton()
    sgn = 1.0 if side == "left" else -1.0
    sh, el, ha = f"lower_{side}_shoulder", f"lower_{side}_elbow", f"lower_{side}_hand"
    l1 = math.dist(sk[sh][1:], sk[el][1:])
    l2 = math.dist(sk[el][1:], sk[ha][1:])
    s3 = j[sh][1:]
    m = R.MIRROR.get(d, d)
    if HIDE_HAND.get(m) == side:  # folded into the shoulder, out of sight behind the shell
        elbow = hand = s3
    else:
        du, dv, dh = HAND_OF.get((m, side), SCOOP_HAND_ONE if BIG_ARC.get(m) == side else SCOOP_HAND)[step]
        elbow, hand = ik(s3, (s3[0] + du, s3[1] + sgn * dv, s3[2] + dh), l1, l2, (-0.5, sgn * 1.0, 0.0))
    j[el] = (sh, *elbow)
    j[ha] = (el, *hand)
    return pose_sway(j, SCOOP_SWAY[k]), wt


def scoop2d(d: str, k: int) -> dict[str, tuple[float, float]]:
    """The scoop on the picture: the body from its pins by the crouch, lean and sway, projected; each
    lower arm blended from its pins into its scoop, projected onto its pinned shoulder."""
    rest = rest2d(d)
    a = _proj(d, pose3d("rest"))
    b = _proj(d, scoop_body(k))
    out = {n: (rest[n][0] + b[n][0] - a[n][0], rest[n][1] + b[n][1] - a[n][1]) for n in rest}
    m = R.MIRROR.get(d, d)
    for side in ("left", "right"):
        j, w = scoop_pose(k, side, d)
        if not w:
            continue
        inside = outline(d) if m in HIDE_SCOOP or HIDE_HAND.get(m) == side else None
        p = _proj(d, j)
        sh = f"lower_{side}_shoulder"
        ox, oy = rest[sh][0] - a[sh][0], rest[sh][1] - a[sh][1]
        for n in (f"lower_{side}_elbow", f"lower_{side}_hand"):
            tx, ty = p[n][0] + ox, p[n][1] + oy
            if inside:
                tx, ty = tuck(inside, tx, ty, out["body"])
            out[n] = (out[n][0] + w * (tx - out[n][0]), out[n][1] + w * (ty - out[n][1]))
    return out


def near(d: str, j: dict) -> dict[str, float]:
    """How far each joint is toward the camera across the ground, from under the body's middle."""
    c = camera(d)
    a = math.radians(R.ANGLE[d] + c["turn"])
    fy, ly = math.sin(a), math.cos(a)
    return {n: -(u * fy + v * ly) for n, (_, u, v, h) in j.items()}


CHAINS = {  # one side per whole limb, from where its end is when it matters
    "leg_left": ("leg_left_foot", "rest"), "leg_right": ("leg_right_foot", "rest"),
    "upper_left": ("upper_left_hand", "aim"), "lower_left": ("lower_left_hand", "drawn"),
    "upper_right": ("upper_right_hand", "rest"), "lower_right": ("lower_right_hand", "rest"),
}
# px either side of the body's middle that counts as beside it: the legs facing south and north (design/rigging.md:
# "mid only for what's level with the body's middle"); at 2.5 a diagonal's leg came out beside it.
MID = 2.0


# Where Henry's eye overrules the geometry. Facing north the arms that shoot go behind the shell (HIDE), so
# they're drawn behind it. Facing east, of the drawing hand, which the rig had behind the body as the far
# lower arm: "east needs the second hand to move". So it's drawn in front, where it reaches up to the band,
# pulls it back to the face and lets go.
SIDE_OF = {"north": {"upper_left": "far", "lower_left": "far"}}


def sides(d: str, act: str = "shot") -> dict[str, str]:
    """near, far or mid for each limb, the slingshot with its arm and the stick with its arm. In the
    scoop a lower arm is near if it is near standing or digging, far if far in both."""
    out = {}
    for limb, (end, pose) in CHAINS.items():
        g = near(d, pose3d(pose, draws=drawer(d)))[end]
        out[limb] = "mid" if abs(g) <= MID else "near" if g > 0 else "far"
    if act == "scoop":
        for side in ("left", "right"):
            hand = f"lower_{side}_hand"
            g0 = near(d, pose3d("rest"))[hand]
            g1 = max(near(d, scoop_pose(k, side, d)[0])[hand] for k in range(FRAMES))
            out[f"lower_{side}"] = "near" if max(g0, g1) > MID else "far" if max(g0, g1) < -MID else "mid"
        if R.MIRROR.get(d, d) in HIDE_SCOOP:
            out.update({"lower_left": "far", "lower_right": "far"})
        out.update(SIDE_SCOOP.get(R.MIRROR.get(d, d), {}))
        return out
    out.update(SIDE_OF.get(d, {}))
    return out


def side_of(name: str, s: dict[str, str]) -> str:
    if name.startswith(("sling_", "pouch")):
        return s["upper_left"]
    if name.startswith("stick_"):
        return s["upper_right"]
    limb = "_".join(name.split("_")[:2])
    return s.get(limb, "mid")


def rig(d: str, act: str = "shot") -> list[dict]:
    s = sides(d, act)
    return [{"name": n, "parent": p, "side": side_of(n, s)} for n, (p, *_r) in skeleton().items()]


def keypoints(d: str, k: int | None = None, act: str = "shot") -> list[dict]:
    """Each joint on the canvas, its draw order (near 2, mid 1, far 0) and its depth (128 under the
    body's middle, higher toward the camera)."""
    pts = frame2d(d, k, act)
    if k is None:
        g = near(d, pose3d("rest"))
    elif act == "scoop":
        j = scoop_body(k)
        for side in ("left", "right"):
            js, w = scoop_pose(k, side, d)
            if w:
                j.update({n: js[n] for n in (f"lower_{side}_elbow", f"lower_{side}_hand")})
        g = near(d, j)
    else:
        g = near(d, pose3d(POSE[k], LEAN[k], SWAY[k], drawer(d)))
    s = sides(d, act)
    z = {"near": 2, "mid": 1, "far": 0}
    if act == "scoop":  # an arm drawn in front though far in the body: in front in depth too
        for limb in SIDE_SCOOP.get(R.MIRROR.get(d, d), {}):
            g.update({n: abs(v) for n, v in g.items() if n.startswith(limb + "_")})
    return [{"x": round(min(max(x / CANVAS, 0), 1), 4), "y": round(min(max(y / CANVAS, 0), 1), 4), "label": n,
             "z_index": z[side_of(n, s)], "depth": round(min(max(128 + 3.0 * g[n], 0), 255), 1)}
            for n, (x, y) in pts.items()]


def picture(d: str) -> Image.Image:
    src = R.MIRROR.get(d, d)
    im = Image.open(STANCE / f"{src}.png").convert("RGBA")
    return im.transpose(Image.FLIP_LEFT_RIGHT) if d in R.MIRROR else im


COLOURS = {"near": (30, 140, 255), "mid": (235, 235, 235), "far": (40, 200, 60)}
TOOL_COLOUR = {"sling": (255, 150, 0), "stick": (150, 90, 40)}
LEGEND = ("Blue: near side (drawn in front of the body).  Green: far side (behind).  White: beside the body.  "
          "Red/yellow: body, head, antennae.  Orange: the slingshot; pink: its band.  Brown: the stick.")


def draw(d: str, k: int | None, scale: int = 8, faint: float = 0.55, act: str = "shot") -> Image.Image:
    bg = Image.new("RGBA", (CANVAS * scale, CANVAS * scale), (150, 125, 90, 255))
    im = picture(d)
    im.putalpha(im.getchannel("A").point(lambda a: int(a * faint)))
    bg.alpha_composite(im.resize(bg.size, Image.NEAREST))
    dr = ImageDraw.Draw(bg)
    kps = keypoints(d, k, act)
    at = {p["label"]: (p["x"] * CANVAS * scale, p["y"] * CANVAS * scale, p["z_index"]) for p in kps}
    s = sides(d, act)

    def colour(n: str, dot: bool) -> tuple:
        if n.startswith("sling_"):
            return TOOL_COLOUR["sling"]
        if n == "pouch":
            return (255, 90, 200)
        if n.startswith("stick_"):
            return TOOL_COLOUR["stick"]
        if n.startswith(("leg_", "upper_", "lower_")):
            return COLOURS[side_of(n, s)]
        return (255, 220, 0) if dot else (230, 40, 40)

    for z in (0, 1, 2):
        for jn in rig(d, act):
            n, p = jn["name"], jn["parent"]
            if p and at[n][2] == z:
                dr.line([at[p][:2], at[n][:2]], fill=colour(n, False), width=3)
        if z == at["pouch"][2]:  # the band, from the fork's prongs to the pouch
            fx, fy, _ = at["sling_fork"]
            px, py, _ = at["pouch"]
            for side in (-1, 1):
                dr.line([(fx + side * 1.5 * scale, fy - 1.5 * scale), (px, py)], fill=(255, 90, 200), width=2)
        for n, (x, y, zz) in at.items():
            if zz == z:
                r = 3 + zz
                dr.ellipse((x - r, y - r, x + r, y + r), fill=colour(n, True), outline=(0, 0, 0))
    return bg


def rest_sheet(scale: int = 8) -> Path:
    font = ImageFont.truetype("arial.ttf", 18)
    w = CANVAS * scale
    out = Image.new("RGBA", (w * len(DIRS5), w + 70), (60, 60, 70, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 6), "The 1x1 beetle: the rig's rest pose, pinned to each standing picture.", fill="white", font=font)
    dr.text((10, 30), LEGEND, fill="white", font=ImageFont.truetype("arial.ttf", 14))
    for i, d in enumerate(DIRS5):
        out.alpha_composite(draw(d, None, scale), (i * w, 70))
        dr.text((i * w + 8, 74), d, fill="yellow", font=font)
    p = HERE / "previews" / "beetle1_rig_rest.png"
    out.save(p)
    print(p, out.size)
    return p


SHEET_TITLE = {"shot": ("the slingshot shot", "rest, aim, aim, drawing, drawn, release, lowering, lowering"),
               "scoop": ("the scoop, its work", "rest, left reaches, digs, scoops up, right reaches, digs, scoops up, "
                                            "rising"),
               "scoop_one": ("the scoop, its work, the near hand scooping twice",
                             "rest, reaches out, down, up, out, down, up, rising"),
               "scoop_ne": ("the scoop facing north-east, the far hand hidden behind the shell on its turn",
                            "rest, far hand in, hidden, hidden, near hand out, down, up, rising"),
               "scoop_turns": ("the scoop facing east and north-east, the middle hands taking turns",
                               "rest, far hand out (NE: hidden), down, up, near hand out, down, up, rising")}


def shot_sheet(dirs: list[str] = DIRS5, name: str = "beetle1_rig_shot", scale: int = 6,
               act: str = "shot", title: str = "") -> tuple[Path, Path]:
    """The act frame by frame over each picture (a row a facing), and the same moving, 8 fps; titled
    as SHEET_TITLE[title or act]."""
    title = title or act
    font = ImageFont.truetype("arial.ttf", 16)
    w = CANVAS * scale
    sheet = Image.new("RGBA", (w * FRAMES + 120, w * len(dirs) + 60), (40, 40, 48, 255))
    dr = ImageDraw.Draw(sheet)
    dr.text((10, 6), f"The 1x1 beetle: {SHEET_TITLE[title][0]} on the rig, frames 0 to 7 ({SHEET_TITLE[title][1]}).",
            fill="white", font=font)
    dr.text((10, 30), LEGEND, fill="white", font=ImageFont.truetype("arial.ttf", 13))
    for r, d in enumerate(dirs):
        dr.text((8, 60 + r * w + w // 2), d, fill="yellow", font=font)
        for k in range(FRAMES):
            sheet.alpha_composite(draw(d, k, scale, act=act), (120 + k * w, 60 + r * w))
    p1 = HERE / "previews" / f"{name}.png"
    sheet.save(p1)
    big = 7
    wb = CANVAS * big
    frames = []
    for t in range(FRAMES * 3):
        k = t % FRAMES
        im = Image.new("RGBA", (max(wb * len(dirs), 1060), wb + 34), (40, 40, 48, 255))
        dr = ImageDraw.Draw(im)
        dr.text((8, 6), f"1x1 beetle: {SHEET_TITLE[title][0]} on the rig, frame {k}, 8 fps.  Blue near, green far, "
                "white beside; orange the slingshot, pink its band, brown the stick.", fill="white", font=font)
        for i, d in enumerate(dirs):
            im.alpha_composite(draw(d, k, big, act=act), (i * wb, 34))
            dr.text((i * wb + 6, 38), d, fill="yellow", font=font)
        frames.append(im.convert("RGB"))
    p2 = HERE / "previews" / f"{name}.gif"
    frames[0].save(p2, save_all=True, append_images=frames[1:], duration=125, loop=0)
    print(p1, sheet.size)
    print(p2, frames[0].size)
    return p1, p2


# The text names what moves and what stays still (design/rigging.md: what the text names may appear,
# so the stone isn't named).
DESC = ("a small upright beetle soldier on two legs with four arms, two smooth bone-white wing cases with small "
        "violet crystals, a small head with two antennae, a Y-shaped wooden slingshot in its upper left hand and a "
        "short wooden stick held upright in its upper right hand")
ACT = ("shoots its slingshot: raises the slingshot in its upper hand and aims it straight ahead, its lower hand on "
       "the same side pulls the band back to its face, then lets go and the band snaps forward; then it lowers the "
       "slingshot; the stick stays upright in its other hand; its two legs stay planted; no projectile, no effects")


# Facing north the text says where it faces, as anim_beetle1.py's FACES do, and that the shell hides the shot.
FACE = {"north": ("It is seen from behind: its back is toward the viewer and it faces away, up the picture; it never "
                  "turns round, and its shell hides its arms and the slingshot as it shoots. It ")}


# Facing east the near lower hand draws (DRAWER), so the text says so.
ACT_OF = {"east": ("shoots its slingshot: holds the slingshot out ahead in its far upper hand and aims it straight "
                   "ahead; its near lower hand reaches up to the slingshot, takes the band and pulls it back to its "
                   "face, holds it a moment, then lets go and the band snaps forward; the hand drops back and it "
                   "lowers the slingshot; the stick stays upright in its other hand; its two legs stay planted; no "
                   "projectile, no effects")}


# The scoop's words, as the shot's: what it does, facing north that the shell hides it, facing east that the near
# lower hand does it (SCOOPER).
# Henry, of the first draw: "south-east: unwanted dirt" (a brown lump by its feet, from "scoops up a handful"). So
# the hands stay empty and the ground bare.
ACT_SCOOP = ("works: bends forward a little and with its two lower hands, one after the other, reaches down in "
             "front of its feet and sweeps the open hand back up to its belly, as if scooping; then it straightens "
             "up; its hands stay empty and the ground stays bare; the slingshot and the stick stay in its upper "
             "hands; its two legs stay planted; no effects")
FACE_SCOOP = {"north": ("It is seen from behind: its back is toward the viewer and it faces away, up the picture; it "
                        "never turns round, and its shell hides its arms as it works. It ")}
ACT_OF_SCOOP = {                "east": ("works: bends forward a little and its two lower hands take turns scooping: first the one "
                         "hanging in front of its belly swings out ahead, down by its knees and back up to its chest; "
                         "then the one held out in front swings out ahead, down in front of its knees and back up to "
                         "its chest; then it straightens up; its hands stay empty and the ground stays bare; the "
                         "slingshot and the stick stay in its upper hands; its two legs stay planted; no effects"),
                "north-east": ("works: bends forward a little and its two lower hands take turns scooping: first its "
                               "far lower hand reaches in front of it, hidden behind its shell, then comes back; then "
                               "its near lower hand swings out ahead, down in front of its knees and back up to its "
                               "chest, as if scooping; then it straightens up; its hands stay empty and the ground "
                               "stays bare; the slingshot and the stick stay in its upper hands; its two legs stay "
                               "planted; no effects")}
WORDS = {"shot": (FACE, ACT_OF, ACT), "scoop": (FACE_SCOOP, ACT_OF_SCOOP, ACT_SCOOP)}


def draw_shot(directions: list[str], act: str = "shot") -> None:
    """PixelLab's skeleton animation draws the act's FRAMES frames per facing from its standing
    picture, the pinned rest pose and the rig's poses: OUT/<act>/<facing>/<k>.png."""
    import pl
    from run_pl import to_img
    face, act_of, words = WORDS[act]
    for d in directions:
        body = {"description": DESC, "action": face.get(d, "") + act_of.get(d, words), "direction": d,
                "view": "high top-down",
                "first_frame": pl.b64(STANCE / f"{d}.png"), "first_frame_keypoints": keypoints(d, None, act),
                "rig": rig(d, act), "keypoints": [keypoints(d, k, act) for k in range(FRAMES)],
                "template_id": "mannequin", "seed": 1, "no_background": True}
        out = OUT / act / d
        if (out / "0.png").exists():  # the draw before is kept as <facing>_v1, _v2, ...
            n = 1
            while (OUT / act / f"{d}_v{n}").exists():
                n += 1
            out.rename(OUT / act / f"{d}_v{n}")
        out.mkdir(parents=True, exist_ok=True)
        (out / "request.json").write_text(json.dumps({k: v for k, v in body.items() if k != "first_frame"}, indent=1))
        r = pl.post("/animate-with-skeleton-v3", body, estimate=3, tag=f"beetle1_{act}_{d}")
        j = pl.wait(r["background_job_id"])
        for i, x in enumerate(j["last_response"]["images"]):
            to_img(x).save(out / f"{i}.png")
        print("drew the", act, d, len(j["last_response"]["images"]), "frames, usage", j.get("usage"))
        print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


# Each act's drawn previews: its folder under OUT, the GIF's title and the files' names.
DRAWN = {"shot": ("ranged, the slingshot", "the shot", "beetle1_ranged_rig"),
         "scoop": ("work, the scoop", "the scoop", "beetle1_work_rig")}


def drawn(scale: int = 4, hold: int = 5, reps: int = 2, act: str = "shot") -> Path:
    """The drawn shot in all eight facings (check.py's layout: 4x2, 10 fps), the west side the east
    side flipped, each play starting from the standing picture held `hold` frames; and a sheet of
    each facing's frames over the rig's for the same frame."""
    import numpy as np
    import check as ck
    font = ck.soldier.font(15)
    fr, names = {}, {}
    for d in ck.DIRS:
        src = R.MIRROR.get(d, d)
        if not (OUT / act / src / "0.png").exists():
            continue
        seq = [np.asarray(Image.open(OUT / act / src / f"{k}.png").convert("RGBA")) for k in range(FRAMES)]
        st = np.asarray(Image.open(STANCE / f"{src}.png").convert("RGBA"))
        seq = [st] * hold + seq * reps
        fr[d] = [f[:, ::-1] for f in seq] if d in R.MIRROR else seq
        names[d] = f"{d} ({ck.SHORT[src]} flipped)" if d in R.MIRROR else d
    dirs = list(fr)
    TOP, PAD, cols = 22, 6, 4
    rows = -(-len(dirs) // cols)
    cw, ch = CANVAS * scale, CANVAS * scale + TOP
    out = []
    for t in range(len(fr[dirs[0]])):
        im = Image.new("RGB", (cols * (cw + PAD) + PAD, rows * (ch + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        k = "standing" if t < hold else f"frame {(t - hold) % FRAMES}"  # numbered as in the sheet
        dr.text((PAD, 4), f"1x1 beetle: {DRAWN[act][0]}, drawn from the rig, {k}. x{scale}, 10 fps",
                fill=(240, 240, 240), font=font)
        for i, d in enumerate(dirs):
            x0, y0 = PAD + (i % cols) * (cw + PAD), 26 + PAD + (i // cols) * (ch + PAD)
            dr.text((x0 + 2, y0 + 2), names[d], fill=(200, 200, 160), font=font)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.GROUND)
            b = ck.up(fr[d][t], scale)
            im.paste(b, (x0, y0 + TOP), b)
        out.append(im)
    gif = HERE / "previews" / f"{DRAWN[act][2]}.gif"
    ck.save_gif(out, gif, 1000 // ck.FPS)
    made = [d for d in DIRS5 if (OUT / act / d / "0.png").exists()]
    sc = 5
    w = CANVAS * sc
    sheet = Image.new("RGBA", (120 + w * FRAMES, 40 + 2 * w * len(made)), (40, 40, 48, 255))
    dr = ImageDraw.Draw(sheet)
    dr.text((10, 10), f"1x1 beetle: {DRAWN[act][1]} as drawn (each upper row) over the rig's frame (each lower row), "
            "frames 0 to 7",
            fill="white", font=font)
    for r, d in enumerate(made):
        dr.text((8, 40 + 2 * r * w + w // 2), d, fill="yellow", font=font)
        for k in range(FRAMES):
            a = Image.open(OUT / act / d / f"{k}.png").convert("RGBA")
            cell = Image.new("RGBA", (w, w), (*ck.GROUND, 255))
            cell.alpha_composite(a.resize((w, w), Image.NEAREST))
            sheet.alpha_composite(cell, (120 + k * w, 40 + 2 * r * w))
            sheet.alpha_composite(draw(d, k, sc, act=act), (120 + k * w, 40 + (2 * r + 1) * w))
    png = HERE / "previews" / f"{DRAWN[act][2]}.png"
    sheet.save(png)
    print(gif, len(out), "frames;", png, sheet.size)
    return gif


def redrawn(dirs: list[str], before: str = "v1", scale: int = 5, hold: int = 5, reps: int = 3,
            act: str = "shot") -> Path:
    """previews/beetle1_ranged_rig_redraw.gif (the scoop: beetle1_work_rig_redraw.gif): each facing's draw
    before (<facing>_v1 unless `before` says) beside the one in use; for a later draw, ..._redraw_<before>.gif."""
    import numpy as np
    import check as ck
    font = ck.soldier.font(15)
    cols = []
    for d in dirs:
        st = np.asarray(Image.open(STANCE / f"{d}.png").convert("RGBA"))
        for tag, folder in ((f"before ({before})" if before != "v1" else "first", f"{d}_{before}"), ("again", d)):
            seq = [np.asarray(Image.open(OUT / act / folder / f"{k}.png").convert("RGBA")) for k in range(FRAMES)]
            cols.append((f"{d}, {tag}", [st] * hold + seq * reps))
    TOP, PAD = 22, 6
    cw, ch = CANVAS * scale, CANVAS * scale + TOP
    out = []
    for t in range(len(cols[0][1])):
        im = Image.new("RGB", (len(cols) * (cw + PAD) + PAD, ch + 2 * PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        k = "standing" if t < hold else f"frame {(t - hold) % FRAMES}"
        what = "the slingshot" if act == "shot" else "the scoop"
        dr.text((PAD, 4), f"1x1 beetle: {what}, first draw and drawn again, {k}. "
                f"x{scale}, 10 fps", fill=(240, 240, 240), font=font)
        for i, (name, seq) in enumerate(cols):
            x0, y0 = PAD + i * (cw + PAD), 26 + PAD
            dr.text((x0 + 2, y0 + 2), name, fill=(200, 200, 160), font=font)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.GROUND)
            b = ck.up(seq[t], scale)
            im.paste(b, (x0, y0 + TOP), b)
        out.append(im)
    path = HERE / "previews" / (f"{DRAWN[act][2]}_redraw" + (f"_{before}" if before != "v1" else "") + ".gif")
    ck.save_gif(out, path, 1000 // ck.FPS)
    print(path, out[0].size)
    return path


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    {"fit": fit, "rest": rest_sheet, "shot": shot_sheet, "drawn": drawn,
     "shot_fix": lambda: shot_sheet(["south", "east", "north"], "beetle1_rig_shot_fix"),
     "shot_east": lambda: shot_sheet(["east"], "beetle1_rig_shot_east"),
     "scoop": lambda: shot_sheet(DIRS5, "beetle1_rig_scoop", act="scoop"),
     "scoop_fix": lambda: shot_sheet(["east", "north-east"], "beetle1_rig_scoop_fix", act="scoop", title="scoop_one"),
     "scoop_ne": lambda: shot_sheet(["north-east"], "beetle1_rig_scoop_ne", act="scoop", title="scoop_ne"),
     "scoop_turns": lambda: shot_sheet(["east", "north-east"], "beetle1_rig_scoop_turns", act="scoop",
                                       title="scoop_turns"),
     "redrawn": lambda: redrawn([a for a in sys.argv[2:] if a in DIRS5],
                                next((a for a in sys.argv[2:] if a[:1] == "v" and a[1:].isdigit()), "v1"),
                                act="scoop" if "scoop" in sys.argv[2:] else "shot"),
     "draw_shot": lambda: draw_shot([a for a in sys.argv[2:] if a in DIRS5]),
     "draw_scoop": lambda: draw_shot([a for a in sys.argv[2:] if a in DIRS5], "scoop"),
     "drawn_scoop": lambda: drawn(act="scoop")}.get(cmd, lambda: print(__doc__))()
