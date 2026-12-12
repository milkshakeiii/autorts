#!/usr/bin/env python3
"""The 3x3 pterosaur's actions in the air, drawn from a rig (design/art.md, "The 3x3 pterosaur"; design/rigging.md).

Henry, of its actions drawn from text (air_pterosaur.py): "it's a job but I think we're going to need to rig all of
these to keep the bobbing and wing motion consistent across the whole spritesheet". So each action is drawn by
PixelLab's skeleton call from a rig pinned to the flying pictures, as the 1x1 beetle's work in the air was
(air_beetle1.py poke, rigging.md: "A clip in the air takes the flying loop's wings and bob"): in every frame of the
melee, ranged and special the wing tips, the body and the head move as the passed flying loop's do in the same frame
(hover_motion), and the action moves the body, neck and head on top of that, posed once in 3D and turned to each
facing. The work is its own big flap, its wings posed in 3D about the shoulders (work_wing).

    python rig_pterosaur.py motion              # Claude's measure of the flying loop, frame by frame
    python rig_pterosaur.py sheet ACT           # previews/pterosaur_rig_<act>.png: every frame, five facings
    python rig_pterosaur.py gif                 # previews/pterosaur_rig.gif: every action's rig moving
    python rig_pterosaur.py draw ACT [DIR ..]   # the skeleton call: raw/pixellab/pterosaur/rig/<act>/<facing>/
    python rig_pterosaur.py drawn ACT           # previews/pterosaur_rig_<act>_drawn.gif and _drawn.png
    python rig_pterosaur.py check ACT           # Claude's measure of the drawn frames against the rig
"""
from __future__ import annotations

import functools
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

import air_pterosaur as A
import check as ck

HERE = Path(__file__).resolve().parent
OUT = HERE / "raw" / "pixellab" / "pterosaur" / "rig"
CANVAS = A.CANVAS
FRAMES = 8
DIRS5, DIRS8, MIRROR = A.DIRS5, A.DIRS8, A.MIRROR
ACTS = ("melee", "ranged", "special", "work")

# The skeleton: each joint and its parent, parents first. The neck has a middle joint so it can bend; the head has
# its crest and its beak's tip, so the beak keeps its length and points where the head does (rigging.md: "Give every
# part that looks like a leg its own joints"). Each wing has its shoulder, its wrist (the knuckle with the claws)
# and its tip; each leg its hip and foot.
JOINTS = [("body", None), ("chest", "body"), ("pelvis", "body"),
          ("neck_base", "chest"), ("neck_mid", "neck_base"), ("head", "neck_mid"), ("crest", "head"),
          ("beak", "head")]
for _s in ("left", "right"):
    JOINTS += [(f"wing_{_s}_shoulder", "chest"), (f"wing_{_s}_wrist", f"wing_{_s}_shoulder"),
               (f"wing_{_s}_tip", f"wing_{_s}_wrist"), (f"leg_{_s}_hip", "pelvis"),
               (f"leg_{_s}_foot", f"leg_{_s}_hip")]
NAMES = [n for n, _ in JOINTS]

# The pins: each joint on the flying picture (CANVAS px), read off it by eye, enlarged on a grid (*Claude's read*).
# Left and right are the pterosaur's own: facing south its left is the picture's right. Facing north its beak points
# away and the head hides it, so its tip is pinned just inside the head's outline (rigging.md: hidden, not buried).
# Facing east its wings point toward and away from the viewer: the far (left) one shows as the dark blade above the
# shoulder, the near (right) one as the blade hanging below it.
PINS = {
    "south": {"body": (80, 92), "chest": (80, 86), "pelvis": (80, 99), "neck_base": (80, 82), "neck_mid": (79, 66),
              "head": (80, 52), "crest": (80, 47), "beak": (90, 73),
              "wing_left_shoulder": (88, 83), "wing_left_wrist": (97, 64), "wing_left_tip": (127, 57),
              "wing_right_shoulder": (72, 83), "wing_right_wrist": (63, 64), "wing_right_tip": (33, 57),
              "leg_left_hip": (85, 102), "leg_left_foot": (86, 115), "leg_right_hip": (75, 102),
              "leg_right_foot": (75, 115)},
    "south-east": {"body": (82, 92), "chest": (82, 86), "pelvis": (82, 99), "neck_base": (83, 81),
                   "neck_mid": (82, 66), "head": (83, 51), "crest": (83, 47), "beak": (98, 72),
                   "wing_left_shoulder": (89, 82), "wing_left_wrist": (103, 63), "wing_left_tip": (117, 51),
                   "wing_right_shoulder": (76, 83), "wing_right_wrist": (60, 68), "wing_right_tip": (38, 62),
                   "leg_left_hip": (86, 102), "leg_left_foot": (87, 114), "leg_right_hip": (78, 102),
                   "leg_right_foot": (76, 116)},
    "east": {"body": (83, 92), "chest": (84, 86), "pelvis": (82, 100), "neck_base": (83, 80), "neck_mid": (82, 66),
             "head": (86, 51), "crest": (85, 47), "beak": (106, 71),
             "wing_left_shoulder": (80, 78), "wing_left_wrist": (77, 68), "wing_left_tip": (75, 58),
             "wing_right_shoulder": (79, 82), "wing_right_wrist": (75, 96), "wing_right_tip": (72, 110),
             "leg_left_hip": (81, 103), "leg_left_foot": (79, 114), "leg_right_hip": (82, 104),
             "leg_right_foot": (81, 117)},
    "north-east": {"body": (79, 92), "chest": (79, 86), "pelvis": (79, 99), "neck_base": (79, 80),
                   "neck_mid": (79, 66), "head": (80, 50), "crest": (80, 46), "beak": (96, 66),
                   "wing_left_shoulder": (75, 82), "wing_left_wrist": (64, 62), "wing_left_tip": (43, 52),
                   "wing_right_shoulder": (86, 82), "wing_right_wrist": (102, 65), "wing_right_tip": (118, 64),
                   "leg_left_hip": (76, 102), "leg_left_foot": (75, 114), "leg_right_hip": (83, 102),
                   "leg_right_foot": (82, 115)},
    "north": {"body": (80, 93), "chest": (80, 87), "pelvis": (80, 99), "neck_base": (80, 82), "neck_mid": (80, 68),
              "head": (80, 52), "crest": (80, 47), "beak": (80, 50),
              "wing_left_shoulder": (73, 83), "wing_left_wrist": (63, 64), "wing_left_tip": (33, 57),
              "wing_right_shoulder": (87, 83), "wing_right_wrist": (97, 64), "wing_right_tip": (127, 57),
              "leg_left_hip": (76, 103), "leg_left_foot": (76, 115), "leg_right_hip": (84, 103),
              "leg_right_foot": (85, 115)},
}
assert all(set(p) == set(NAMES) for p in PINS.values())

# Which side of the body each part is drawn on, as the pictures draw it (*Claude's read*): facing south and north
# the body is drawn over both wings' roots; on the diagonals and east its right side is toward the viewer. The beak
# is in front of the head facing south and south-east, behind it facing north, where the crest is nearest.
NEAR_SIDE = {"south": {"wing_left": "far", "wing_right": "far", "leg_left": "near", "leg_right": "near",
                       "beak": "near"},
             "south-east": {"wing_left": "far", "wing_right": "near", "leg_left": "far", "leg_right": "near",
                            "beak": "near"},
             "east": {"wing_left": "far", "wing_right": "near", "leg_left": "far", "leg_right": "near"},
             "north-east": {"wing_left": "far", "wing_right": "near", "leg_left": "far", "leg_right": "near"},
             "north": {"wing_left": "far", "wing_right": "far", "leg_left": "far", "leg_right": "far",
                       "beak": "far", "crest": "near"}}


def _swap(n: str) -> str:
    return n.replace("left", "@").replace("right", "left").replace("@", "right")


def pins(d: str) -> dict[str, tuple[float, float]]:
    """The flying picture's pins facing d; the west side's are the east side's mirrored, left and right swapped."""
    if d in MIRROR:
        return {_swap(n): (CANVAS - x, y) for n, (x, y) in pins(MIRROR[d]).items()}
    return {n: (float(x), float(y)) for n, (x, y) in PINS[d].items()}


# An action's own sides facing a way. Henry, of the work facing east: "in east work the wings go behind the legs
# whereas i'd like them to go in front of the legs". So there both wings are drawn over the legs, the near one over
# the far one, and told nearer than the legs (DEPTH_BY).
SIDE_BY = {("work", "east"): {"wing_left": "mid", "wing_right": "near", "leg_left": "far", "leg_right": "far"}}
DEPTH_BY = {("work", "east"): {"wing_right": 15, "wing_left": 8, "leg_left": -8, "leg_right": -8}}


def side(d: str, n: str, act: str | None = None) -> str:
    s = dict(NEAR_SIDE[MIRROR.get(d, d)])
    s.update(SIDE_BY.get((act, MIRROR.get(d, d)), {}))
    if d in MIRROR:
        s = {_swap(k): v for k, v in s.items()}
    for part, v in s.items():
        if n == part or n.startswith(part + "_"):
            return v
    return "mid"


# A rough body in 3D (px; forward, to its left, up from the belly), for the action's moves and the depth PixelLab
# is told. The rest pose is the pins; only the moves come from 3D (rigging.md: pin the rest pose to the picture).
SK3D = {"body": (0, 0, 0), "chest": (1, 0, 6), "pelvis": (-1, 0, -7), "neck_base": (2, 0, 10), "neck_mid": (5, 0, 22),
        "head": (7, 0, 34), "crest": (4, 0, 38), "beak": (24, 0, 28)}
for _s, _v in (("left", 1), ("right", -1)):
    SK3D.update({f"wing_{_s}_shoulder": (0, 6 * _v, 9), f"wing_{_s}_wrist": (-2, 22 * _v, 18),
                 f"wing_{_s}_tip": (-4, 46 * _v, 24), f"leg_{_s}_hip": (-1, 4 * _v, -10),
                 f"leg_{_s}_foot": (0, 4 * _v, -22)})
# The camera: each facing turned to its own heading, looking down at ELEV degrees (*Claude's choice*, near the 1x1
# beetle's fixed 28 and the Megabeast's fits).
YAW = {"east": 0, "north-east": 45, "north": 90, "south-east": -45, "south": -90,
       "west": 180, "north-west": 135, "south-west": -135}
ELEV = 35.0


def project(d: str, v: tuple[float, float, float]) -> tuple[float, float, float]:
    """A 3D offset (forward, left, up) facing d as it moves on the picture (dx, dy), and how much nearer the viewer."""
    a, e = math.radians(YAW[d]), math.radians(ELEV)
    u, l, h = v
    x, y = u * math.cos(a) - l * math.sin(a), u * math.sin(a) + l * math.cos(a)
    return x, -y * math.sin(e) - h * math.cos(e), -y * math.cos(e) + h * math.sin(e)


# The flying loop in use (air_pterosaur.py PICK and PICK_BY: seed 2, north its own try), measured frame by frame.
# Facing east its wings are read by eye instead (*Claude's read*, the loop's frames enlarged on a grid): the measure
# took only the dark grey of the membrane, and facing east the loop also draws the wings' warm grey side (83, 76, 70),
# so it missed both wings rising in frames 1 to 3, sweeping back in 3 and 4, and hanging long in 5 and 6, and the rig
# made them stiff rods (Henry: "the wings in east melee got messed up"). Each tip, frame by frame, the near (right)
# wing's the dark one in front of the body in frames 1 to 3, the far (left) one's behind the neck; from frame 4 the
# far wing hides behind the near one, its tip just beside it.
EAST_TIPS = [{"wing_right_tip": (72, 110), "wing_left_tip": (75, 58)},
             {"wing_right_tip": (54, 41), "wing_left_tip": (67, 26)},
             {"wing_right_tip": (49, 47), "wing_left_tip": (62, 29)},
             {"wing_right_tip": (47, 68), "wing_left_tip": (71, 45)},
             {"wing_right_tip": (52, 101), "wing_left_tip": (55, 97)},
             {"wing_right_tip": (62, 130), "wing_left_tip": (66, 124)},
             {"wing_right_tip": (89, 128), "wing_left_tip": (86, 122)},
             {"wing_right_tip": (112, 93), "wing_left_tip": (103, 107)}]
EAST_WRIST = 0.45  # facing east a wing's wrist sits this far from its shoulder to its tip, as on the flying picture
def _wing_px(a: np.ndarray) -> np.ndarray:
    """The wings' pixels: the dark cool grey of the membrane (about 52, 53, 55), not the outline, not the warm
    grey of the body."""
    r, g, b, al = (a[..., i].astype(int) for i in range(4))
    lum = (r + g + b) / 3
    return (al > 0) & (lum > 35) & (lum < 85) & (abs(r - b) < 12)


def loop_frames(d: str) -> list[np.ndarray]:
    """The flying loop facing d (one of the five drawn): the flying picture, then its frames 1 to 7."""
    folder = A.PICK_BY.get(("hover", d), A.PICK["hover"])
    return [np.asarray(A.fly_picture(d))] + [np.asarray(f) for f in A.frames_of(folder, d)[:FRAMES - 1]]


@functools.lru_cache(None)
def hover_motion(d: str) -> tuple:
    """*Claude's measure* of the flying loop facing d (one of the five drawn), in each of its FRAMES frames from the
    flying picture: {"body": (dx, dy), "head": (dx, dy), "wing_left_tip": (dx, dy), "wing_right_tip": (dx, dy)}.
    The body's shift is its harness's (the dark red straps' middle), where at least half the straps show, else
    the average of its two neighbours' (the loop's frame 8 is its frame 0): facing east the wings cover the
    straps in frame 7, and a fit of the body there slipped 5 px across and 8 up; the head's is its crest's (the team colour's middle); a wing's tip is its
    pixel farthest from its shoulder, on the tip's side. Facing east the wings are one dark mass above and below
    the shoulders: the far tip is its topmost pixel, the near tip its lowest."""
    p = PINS[d]
    fr = loop_frames(d)
    base = fr[0]

    def straps(f):
        r, g, b, al = (f[..., i].astype(int) for i in range(4))
        m = (al > 0) & (r > 40) & (r > 2 * g + 15) & (r > 2 * b + 15)
        ys2, xs2 = np.nonzero(m)
        return len(ys2), (xs2.mean() if len(xs2) else 0.0), (ys2.mean() if len(ys2) else 0.0)

    def crest(f):
        m = ck.team_mask(f) & ck.opaque(f)
        cy, cx = np.argwhere(m).mean(0)
        return cx, cy

    def tips(f, dx, dy):
        wy, wx = np.nonzero(_wing_px(f))
        if d == "east":
            top, low = np.argmin(wy), np.argmax(wy)
            return {"wing_left_tip": (wx[top], wy[top]), "wing_right_tip": (wx[low], wy[low])}
        out = {}
        for s in ("left", "right"):
            sx, sy = p[f"wing_{s}_shoulder"]
            sgn = 1 if p[f"wing_{s}_tip"][0] > sx else -1
            sel = (wx - sx - dx) * sgn > 6
            i = np.argmax((wx[sel] - sx - dx) ** 2 + (wy[sel] - sy - dy) ** 2)
            out[f"wing_{s}_tip"] = (wx[sel][i], wy[sel][i])
        return out

    c0, t0, s0 = crest(base), (EAST_TIPS[0] if d == "east" else tips(base, 0, 0)), straps(base)
    seen = [straps(f) for f in fr]
    shifts = [(s[1] - s0[1], s[2] - s0[2]) if s[0] >= s0[0] / 2 else None for s in seen]
    for k, s in enumerate(shifts):
        if s is None:
            a, b = shifts[k - 1] or (0.0, 0.0), shifts[(k + 1) % len(shifts)] or (0.0, 0.0)
            shifts[k] = ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2)
    out = []
    for k, (f, (dx, dy)) in enumerate(zip(fr, shifts)):
        c = crest(f)
        t = EAST_TIPS[k] if d == "east" else tips(f, dx, dy)
        out.append({"body": (float(dx), float(dy)), "head": (c[0] - c0[0], c[1] - c0[1]),
                    **{n: (float(t[n][0] - t0[n][0]), float(t[n][1] - t0[n][1])) for n in t}})
    return tuple(out)


def motion(d: str, k: int) -> dict[str, tuple[float, float]]:
    """The flying loop's frame k facing d (any of the eight) as each joint moves: the body's joints, the legs and
    the shoulders with the body; the head, crest and beak with the head; the neck's middle halfway between; each
    wing's tip as measured, and its wrist turned with the wing about its shoulder, reaching as the tip does."""
    m = hover_motion(MIRROR.get(d, d))[k]
    if d in MIRROR:
        m = {_swap(n): (-x, y) for n, (x, y) in m.items()}
    b, h = m["body"], m["head"]
    out = {}
    for n in NAMES:
        if n in ("head", "crest", "beak"):
            out[n] = h
        elif n == "neck_mid":
            out[n] = ((b[0] + h[0]) / 2, (b[1] + h[1]) / 2)
        elif n.endswith("_tip"):
            out[n] = m[n]
        else:
            out[n] = b
    p = pins(d)
    for s in ("left", "right"):
        sh, wr, tp = (p[f"wing_{s}_{j}"] for j in ("shoulder", "wrist", "tip"))
        sh2 = (sh[0] + b[0], sh[1] + b[1])
        t = m[f"wing_{s}_tip"]
        tp2 = (tp[0] + t[0], tp[1] + t[1])
        if MIRROR.get(d, d) == "east":
            out[f"wing_{s}_wrist"] = tuple(a + EAST_WRIST * (c - a) - w for a, c, w in zip(sh2, tp2, wr))
            continue
        a0, a1 = math.atan2(tp[1] - sh[1], tp[0] - sh[0]), math.atan2(tp2[1] - sh2[1], tp2[0] - sh2[0])
        r = min(math.dist(sh2, tp2) / max(math.dist(sh, tp), 1e-6), 1.0)
        vx, vy = (wr[0] - sh[0]) * r, (wr[1] - sh[1]) * r
        c, si = math.cos(a1 - a0), math.sin(a1 - a0)
        out[f"wing_{s}_wrist"] = (sh2[0] + c * vx - si * vy - wr[0], sh2[1] + si * vx + c * vy - wr[1])
    return out


# The actions (Claude's numbers), each 8 frames. Henry's picks: melee "Beak stab", special "Crest flare", work "Wing
# fanning"; the ranged is the glare its laser pulses fire from. Of the first rig, which moved only the head, 14 px at
# most, and the work as the loop's beat twice as fast: "i think the motion in melee, ranged, and special all need to
# be more exaggerated. for work, I think it should be one big flap with the wings staying toghether at the bottom for
# an instant".
#
# Melee, ranged and special: in frame k the wings, body and head are where the flying loop's are in its frame k, and
# on top of that the frame's pose moves them, posed once in 3D (px; forward, to its left, up) and turned to each
# facing: the body's move (the whole bird, its wings too: it lunges and rears), the head's move from the body (the
# neck's middle moves half as far), and its beak pitched up about the head (degrees).
# - melee: it cocks its head back two frames, the beak raised, then lunges, the neck flung forward and down and the
#   beak stabbing, holds it a frame, and pulls back over three.
# - ranged: it draws its head back, thrusts it forward, and each pulse kicks the head back a little: aim, kick, aim,
#   kick, and back.
# - special: it dips its head, throws it back and up, the beak to the sky and the body rearing, and the head pulses
#   with the crest's two glows before it lowers.
# Facing north a move forward points away from the viewer and hardly moves on the picture (rigging.md: "An arm that
# points at the viewer hardly moves on the picture"), so the north poses lift the head up the picture instead, and the
# beak never pitches: it stays inside the head, out of sight (the orange beak Henry asked away).
POSE = {
    "melee": {"cock": ((-12, 0, 1), 25, (-3, 0, 1)), "stab": ((23, 0, -16), -10, (5, 0, -1))},
    "ranged": {"draw": ((-7, 0, 2), 15, (-2, 0, 1)), "aim": ((15, 0, -8), -12, (3, 0, 0)),
               "kick": ((10, 0, -4), 0, (1, 0, 0))},
    "special": {"dip": ((6, 0, -6), -20, (2, 0, -1)), "flare": ((-12, 0, 3), 70, (-3, 0, 4)),
                "flare2": ((-13, 0, 4), 80, (-3, 0, 5))},
}
POSE_NORTH = {
    "melee": {"cock": ((-12, 0, 1), 0, (-3, 0, 1)), "stab": ((22, 0, 4), 0, (5, 0, -1))},
    "ranged": {"draw": ((-7, 0, 2), 0, (-2, 0, 1)), "aim": ((16, 0, 4), 0, (3, 0, 0)),
               "kick": ((11, 0, 2), 0, (1, 0, 0))},
    "special": {"dip": ((6, 0, -6), 0, (2, 0, -1)), "flare": ((-4, 0, 18), 0, (-3, 0, 4)),
                "flare2": ((-4, 0, 21), 0, (-3, 0, 5))},
}
POSE["hover"] = POSE_NORTH["hover"] = {}
SEQ = {"hover": [None] * 8,
       "melee": [None, ("cock", .6), ("cock", 1), ("stab", 1), ("stab", 1), ("stab", .55), ("stab", .2), None],
       "ranged": [None, ("draw", 1), ("aim", 1), ("kick", 1), ("aim", 1), ("kick", 1), ("aim", .4), None],
       "special": [None, ("dip", 1), ("flare", 1), ("flare2", 1), ("flare", 1), ("flare2", 1), ("flare", .45),
                   None]}

# - work, Henry's "one big flap with the wings staying together at the bottom for an instant": its wings rise high
#   (frame 1), sweep down hard, outstretched (2), meet beneath its body, their tips together, and stay there two
#   frames (3, 4), then open and rise back up, the wrists leading and the hands trailing (5 to 7). The flap lifts the
#   body more than the loop's beat does (10 px, the loop's 7), and the head follows a frame behind; the head and neck
#   otherwise stay as they are, as the pick named only the wings.
# The wings are posed in 3D about each shoulder and turned to each facing. A wing's rest pose facing d is fitted to
# its pins there (wing_rest); each frame turns its arm (shoulder to wrist) about the body's long axis, up, and its
# hand (wrist to tip) by as much and its own turn more, and moves the wrist forward: (arm, hand, forward). "meet" puts
# the arm 60 degrees below level and the hand reaching in under the body, and both tips on their middle.
WORK_WINGS = [(0, 0, 0), (30, 0, -3), (-50, 0, 2), "meet", "meet", (-55, -70, 0), (-20, -50, 0), (-5, -20, 0)]
WORK_BOB = [(0, 0), (2, 2), (-3, 0), (-8, -5), (-10, -9), (-8, -9), (-4, -6), (-1, -2)]  # body's, head's dy (px)
# Henry, of the east work drawn again: "still goes backwards begind the legs when I want it to go forwards". The rig
# had the meeting tips 4 px behind the feet facing east (*Claude's measure*), so the stroke facing east now sweeps
# forward as it comes down: the tips move this far forward (px), the wrists half as far, and the tips meet ahead of
# the legs, under the chest. The other facings passed and stay as they were.
WORK_FWD = {"east": [0, 0, 10, 20, 20, 14, 6, 2]}
# The flying loop's frame nearest each frame in its beat, shown faint behind the rig.
BG_AT = {"work": [0, 1, 3, 4, 4, 6, 7, 0]}


def pose3d(act: str, d: str, k: int) -> tuple:
    """Frame k's pose facing d: the head's move from the body in 3D, its beak's pitch (degrees, up), the body's move."""
    s = SEQ[act][k]
    if s is None:
        return (0.0, 0.0, 0.0), 0.0, (0.0, 0.0, 0.0)
    name, f = s
    h, p, b = (POSE_NORTH if MIRROR.get(d, d) == "north" else POSE)[act][name]
    return tuple(f * x for x in h), f * p, tuple(f * x for x in b)


def _pitched(n: str, p: float) -> tuple[float, float, float]:
    """How far a joint of the head (its crest or beak) moves in 3D as the head pitches up p degrees about itself."""
    hu, _, hh = SK3D["head"]
    u, l, h = SK3D[n]
    u, h = u - hu, h - hh
    a = math.radians(p)
    return u * math.cos(a) - h * math.sin(a) - u, 0.0, u * math.sin(a) + h * math.cos(a) - h


def moves3d(act: str, d: str, k: int) -> dict[str, tuple[float, float, float]]:
    """Each joint's move in 3D from the action in frame k (the loop's motion not counted): melee, ranged, special."""
    h, p, b = pose3d(act, d, k)
    out = {n: b for n in NAMES}
    out["neck_mid"] = tuple(x + y / 2 for x, y in zip(b, h))
    for n in ("head", "crest", "beak"):
        rot = _pitched(n, p) if n != "head" else (0.0, 0.0, 0.0)
        out[n] = tuple(x + y + z for x, y, z in zip(b, h, rot))
    return out


# The pictures draw the body taller than the camera's 35 degrees would: shoulder to foot is 32 px on the south
# picture where the rough body's 31 px up and down turn to 25 (*Claude's measure*). The wings' poses draw up and down
# that much taller, so a wing swung down reaches as low as the pictures' do.
TALL = 1.25


def _P(d: str) -> np.ndarray:
    """project() as a matrix, up and down drawn TALL: a 3D offset (forward, to its left, up) to its move on the
    picture facing d."""
    a, e = math.radians(YAW[d]), math.radians(ELEV)
    return np.array([[math.cos(a), -math.sin(a), 0.0],
                     [-math.sin(a) * math.sin(e), -math.cos(a) * math.sin(e), -TALL * math.cos(e)]])


FLIP = np.diag([1.0, -1.0, 1.0])  # the left wing's pose to the right wing's


@functools.lru_cache(None)
def wing_rest(d: str) -> dict:
    """*Claude's fit*: the left wing's wrist and tip at rest facing d (a drawn facing), in 3D from its shoulder (the
    right wing is its mirror), fitted to both wings' pins there and held near the rough body's where the picture can't
    say (as facing south, how far forward); with what the fit leaves over on each wing, px, which is kept."""
    P, p = _P(d), PINS[d]
    out = {}
    for j in ("wrist", "tip"):
        v0 = np.subtract(SK3D[f"wing_left_{j}"], SK3D["wing_left_shoulder"]).astype(float)
        seen = {s: np.subtract(p[f"wing_{s}_{j}"], p[f"wing_{s}_shoulder"]).astype(float) for s in ("left", "right")}
        A = np.vstack([P, P @ FLIP, 0.15 * np.eye(3)])
        v = np.linalg.lstsq(A, np.concatenate([seen["left"], seen["right"], 0.15 * v0]), rcond=None)[0]
        out[j] = (v, {"left": seen["left"] - P @ v, "right": seen["right"] - P @ FLIP @ v})
    return out


def _turn(v: np.ndarray, a: float) -> np.ndarray:
    """v (forward, out, up) turned a degrees up about the body's long axis."""
    c, s = math.cos(math.radians(a)), math.sin(math.radians(a))
    return np.array([v[0], v[1] * c - v[2] * s, v[1] * s + v[2] * c])


def work_wing(d: str, k: int) -> tuple[np.ndarray, np.ndarray]:
    """The left wing's wrist and tip in 3D from its shoulder in frame k of the work facing d (a drawn facing)."""
    w0, t0 = wing_rest(d)["wrist"][0], wing_rest(d)["tip"][0]
    hand = t0 - w0
    spec = WORK_WINGS[k]
    if spec == "meet":
        rw, H = math.hypot(w0[1], w0[2]), float(np.linalg.norm(hand))
        a = math.radians(-60)
        w = np.array([w0[0] + 2, rw * math.cos(a), rw * math.sin(a)])
        tu, tl = t0[0] + 2, -4.0
        dh = math.sqrt(max(H ** 2 - (tl - w[1]) ** 2 - (tu - w[0]) ** 2, 0.0))
        return w, np.array([tu, tl, w[2] - dh])
    a, ah, du = spec
    w = _turn(w0, a) + np.array([du, 0.0, 0.0])
    return w, w + _turn(hand, a + ah)


def work2d(d: str, k: int) -> dict[str, tuple[float, float]]:
    """Each joint on the picture in frame k of the work facing d (a drawn facing)."""
    p = PINS[d]
    bdy, hdy = WORK_BOB[k]
    out = {}
    for n in NAMES:
        dy = hdy if n in ("head", "crest", "beak") else (bdy + hdy) / 2 if n == "neck_mid" else bdy
        out[n] = (float(p[n][0]), float(p[n][1] + dy))
    P, rest = _P(d), wing_rest(d)
    w, t = work_wing(d, k)
    fwd = WORK_FWD.get(d, [0] * FRAMES)[k]
    w, t = w + np.array([fwd / 2, 0.0, 0.0]), t + np.array([fwd, 0.0, 0.0])
    for s, M in (("left", np.eye(3)), ("right", FLIP)):
        sx, sy = out[f"wing_{s}_shoulder"]
        for j, v in (("wrist", w), ("tip", t)):
            dx, dy = P @ M @ v + rest[j][1][s]
            out[f"wing_{s}_{j}"] = (sx + dx, sy + dy)
    if WORK_WINGS[k] == "meet":
        mid = tuple((a + b) / 2 for a, b in zip(out["wing_left_tip"], out["wing_right_tip"]))
        out["wing_left_tip"] = out["wing_right_tip"] = mid
    return out


def frame2d(act: str, d: str, k: int) -> dict[str, tuple[float, float]]:
    """Each joint on the picture in frame k of an act facing d: its pin, moved as the flying loop's frame k moves it
    and by the action's pose, turned to the facing (the work: its own flap). As the pose takes over the head, the
    head leaves the loop's sway and bobs with the body: facing east the loop sways the head 8 px forward in frames 4
    and 5, which undid the crest flare's throw back (*Claude's measure*). The west side's are the east side's
    mirrored, left and right swapped."""
    if d in MIRROR:
        return {_swap(n): (CANVAS - x, y) for n, (x, y) in frame2d(act, MIRROR[d], k).items()}
    if act == "work":
        return work2d(d, k)
    p, m, mv = pins(d), dict(motion(d, k)), moves3d(act, d, k)
    f = SEQ[act][k][1] if SEQ[act][k] else 0.0
    b = m["body"]
    for n in ("head", "crest", "beak"):
        m[n] = tuple((1 - f) * x + f * y for x, y in zip(m[n], b))
    m["neck_mid"] = tuple((x + y) / 2 for x, y in zip(m["head"], b))
    out = {}
    for n in NAMES:
        dx, dy, _ = project(d, mv[n])
        out[n] = (p[n][0] + m[n][0] + dx, p[n][1] + m[n][1] + dy)
    return out


def joints3d(act: str, d: str, k: int) -> dict[str, np.ndarray]:
    """Each joint in 3D in frame k, on the rough body, for the depth PixelLab is told."""
    if act == "work":
        out = {n: np.array(SK3D[n], float) for n in NAMES}
        w, t = work_wing(MIRROR.get(d, d), k)
        for s, M in (("left", np.eye(3)), ("right", FLIP)):
            sh = out[f"wing_{s}_shoulder"]
            out[f"wing_{s}_wrist"], out[f"wing_{s}_tip"] = sh + M @ w, sh + M @ t
        return out
    mv = moves3d(act, d, k)
    return {n: np.add(SK3D[n], mv[n]) for n in NAMES}


def rig(d: str, act: str | None = None) -> list[dict]:
    return [{"name": n, "parent": par, "side": side(d, n, act)} for n, par in JOINTS]


def keypoints(act: str, d: str, k: int) -> list[dict]:
    """The skeleton call's keypoints for frame k: draw order by side, depth from the rough 3D body."""
    pts, j3 = frame2d(act, d, k), joints3d(act, d, k)
    z = {"near": 2, "mid": 1, "far": 0}
    shift = DEPTH_BY.get((act, MIRROR.get(d, d)), {})
    out = []
    for n in NAMES:
        g = project(d, tuple(j3[n]))[2] + next((v for p, v in shift.items() if n.startswith(p)), 0)
        x, y = pts[n]
        out.append({"x": round(min(max(x / CANVAS, 0), 1), 4), "y": round(min(max(y / CANVAS, 0), 1), 4),
                    "label": n, "z_index": z[side(d, n, act)], "depth": round(min(max(128 + 3.0 * g, 0), 255), 1)})
    return out


# The previews (rigging.md: show Henry the rig over the pictures, still and moving, before spending generations).
SIDE_COLOUR = {"near": (30, 140, 255), "mid": (235, 235, 235), "far": (40, 200, 60)}
LEGEND = ("Wings and legs: blue near (in front of the body), green far (behind), white beside it. Red/yellow: body, "
          "neck and head. Orange: the beak. Cyan: the crest. Faint behind: the flying loop's frame its wings and bob "
          "follow (work: its frame nearest in the beat).")
BOX = (6, 14, 154, 140)  # the canvas px the wings and the head reach


def figure(act: str, d: str, k: int, scale: int = 2) -> Image.Image:
    """Frame k's stick figure over the flying loop's frame it follows, faint."""
    x0, y0, x1, y1 = BOX
    bg = Image.new("RGBA", ((x1 - x0) * scale, (y1 - y0) * scale), (146, 124, 88, 255))
    im = Image.fromarray(loop_frames(MIRROR.get(d, d))[BG_AT.get(act, range(FRAMES))[k]])
    if d in MIRROR:
        im = im.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
    im = im.copy()
    im.putalpha(im.getchannel("A").point(lambda v: int(v * 0.5)))
    bg.alpha_composite(im.crop(BOX).resize(bg.size, Image.NEAREST))
    dr = ImageDraw.Draw(bg)
    pts = frame2d(act, d, k)
    at = {n: ((x - x0) * scale, (y - y0) * scale) for n, (x, y) in pts.items()}
    z = {"near": 2, "mid": 1, "far": 0}

    def colour(n: str, dot: bool) -> tuple:
        if n == "beak":
            return (255, 150, 0)
        if n == "crest":
            return (60, 220, 230)
        if n.startswith(("wing_", "leg_")):
            return SIDE_COLOUR[side(d, n, act)]
        return (255, 220, 0) if dot else (230, 40, 40)

    for zz in (0, 1, 2):
        for n, par in JOINTS:
            if par and z[side(d, n, act)] == zz:
                dr.line([at[par], at[n]], fill=colour(n, False), width=max(2, scale))
        for n in NAMES:
            if z[side(d, n, act)] == zz:
                x, y = at[n]
                r = 2 + scale
                dr.ellipse((x - r, y - r, x + r, y + r), fill=colour(n, True), outline=(0, 0, 0))
    return bg


TITLE = {"melee": "melee, the beak stab: rest, cocked back x2, the lunge, held, pulled back x3",
         "ranged": "ranged, the glare: rest, drawn back, aim, kick, aim, kick (the two pulses), back x2",
         "special": "special, the crest flare: rest, dip, thrown back to the sky x4 (pulsing with the glow), lowered x2",
         "work": "work, one big flap: rest, raised, the sweep, tips together x2, opening, rising x2"}


def sheet(act: str, scale: int = 2) -> Path:
    """previews/pterosaur_rig_<act>.png: every frame of an act's rig, the five drawn facings."""
    font, small = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    rows = [[figure(act, d, k, scale) for k in range(FRAMES)] for d in DIRS5]
    w, h = rows[0][0].size
    top = 62
    out = Image.new("RGBA", (w * FRAMES, top + h * len(rows)), (30, 30, 30, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 8), f"3x3 pterosaur's rig, {TITLE[act]}. Frames 0 to 7, x{scale}.", fill="white", font=font)
    dr.text((10, 36), LEGEND, fill="white", font=small)
    for i, row in enumerate(rows):
        for k, im in enumerate(row):
            out.alpha_composite(im, (k * w, top + i * h))
        dr.text((8, top + i * h + 4), DIRS5[i], fill="yellow", font=font)
    path = HERE / "previews" / f"pterosaur_rig_{act}.png"
    out.save(path)
    print(path, out.size)
    return path


def gif(scale: int = 2, plays: int = 2) -> Path:
    """previews/pterosaur_rig.gif: each action's rig (a row) in the five drawn facings, moving at 10 fps."""
    font, small = ImageFont.truetype("arial.ttf", 18), ImageFont.truetype("arial.ttf", 15)
    w, h = (BOX[2] - BOX[0]) * scale, (BOX[3] - BOX[1]) * scale
    top, lab = 56, 22
    frames = []
    for t in range(FRAMES * plays):
        k = t % FRAMES
        f = Image.new("RGBA", (w * len(DIRS5), top + (h + lab) * len(ACTS)), (30, 30, 30, 255))
        dr = ImageDraw.Draw(f)
        dr.text((8, 6), f"3x3 pterosaur's rig for its actions in the air, over the flying loop. x{scale}, 10 fps.",
                fill="white", font=font)
        dr.text((8, 32), LEGEND, fill="white", font=small)
        for i, act in enumerate(ACTS):
            y = top + i * (h + lab)
            dr.text((6, y + 2), TITLE[act], fill=(200, 200, 160), font=small)
            for j, d in enumerate(DIRS5):
                f.alpha_composite(figure(act, d, k, scale), (j * w, y + lab))
                if i == 0:
                    dr.text((j * w + w - 90, y + lab + 4), d, fill="yellow", font=small)
        frames.append(f.convert("RGB"))
    path = HERE / "previews" / "pterosaur_rig.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=100, loop=0)
    print(path, frames[0].size, len(frames), "frames")
    return path


# The words for the skeleton call (Claude's), each action's text from air_pterosaur.py made to fit the rig: the wings
# keep the loop's beat (the work: its one big flap), the moves are told as big as the rig makes them, and facing
# north the head stays in line with its neck, its face out of sight (the north texts that kept the orange beak away:
# melee_n, ranged_n4, special_n, work_n2).
HOVERING = ("its broad leathery wings keep beating slowly, sweeping down and back up, its body rising and sinking "
            "gently with the beat; its two legs hang; it stays on the same spot in the air; no other effects")
ACT_TEXT = {
    "melee": ("lunges and stabs with its beak while hovering: it cocks its long neck far back, its beak raised, then "
              "lunges, flinging its neck and head far forward and down, the way it faces, its whole body following, "
              "stabbing hard with its huge pointed beak, holds it there a moment, then pulls back to where it "
              "started; " + HOVERING),
    "ranged": ("glares at its target while hovering: it draws its head back, then thrusts it far forward, the way it "
               "faces, its neck stretched out, and its head jolts back a little twice, as if from a recoil, then it "
               "lifts its head back to where it started; no projectile; " + HOVERING),
    "special": ("calls out with its crest aglow while hovering: it dips its head, then throws it far back and up, its "
                "beak wide open and pointing at the sky, its body rearing up, and its blue crest glows bright and "
                "pulses twice with soft light; then the glow fades, it closes its beak and lowers its head back to "
                "where it started; " + HOVERING),
    "work": ("beats its wings once, hugely, while hovering: it raises its broad leathery wings high, sweeps them down "
             "hard until their tips meet beneath its body, holds them together there a moment, then opens them and "
             "lifts them back up, the wingtips trailing; its body rises with the downstroke; its head and neck stay "
             "steady; its two legs hang; it stays on the same spot in the air; no dust, no other effects"),
}
ACT_TEXT_OF = {
    ("melee", "north"): ("lunges and stabs forward, away from the viewer, while hovering: it cocks its long neck back, "
                         "then flings its head far forward, up the picture, its whole body following, holds it there "
                         f"a moment, then pulls back to where it started; {A.HIDDEN}; " + HOVERING),
    ("ranged", "north"): ("glares forward, away from the viewer, while hovering: it draws its head back, then flings "
                          "its head far forward, up the picture, its whole body following, and its head jolts back a "
                          "little twice, as if from a recoil, then it pulls back to where it started; no projectile; "
                          f"{A.HIDDEN}; " + HOVERING),
    ("work", "east"): ("beats its wings once, hugely, while hovering, seen from the side: it raises its broad leathery "
                       "wings high, then sweeps them forward and down hard, toward the way it faces, until their tips "
                       "meet below its chest, ahead of its legs, holds them together there a moment, then opens them "
                       "and lifts them back up, the wingtips trailing; the wings stay forward of its legs, never "
                       "behind them; its body rises with the downstroke; its head and neck stay steady; it stays on "
                       "the same spot in the air; no dust, no other effects"),
    ("special", "north"): ("calls out with its crest aglow while hovering: it dips its head, then lifts it high, far up "
                           "the picture, its body rearing up, and its blue crest glows bright and pulses twice with "
                           "soft light; then the glow fades and it lowers its head back to where it started; "
                           f"{A.HIDDEN}; " + HOVERING),
    ("work", "north"): ("beats its wings once, hugely, while hovering: it raises its broad leathery wings high, sweeps "
                        "them down hard until their tips meet beneath its body, holds them together there a moment, "
                        "then opens them and lifts them back up, the wingtips trailing; its body rises with the "
                        f"downstroke; its head stays raised and still; {A.HIDDEN}; its two legs hang; it stays on the "
                        "same spot in the air; no dust, no other effects"),
}


# The picture each draw starts from: the flying picture, or facing east for the melee, ranged and special the flying
# loop's frame 2, where both wings are spread wide, so the wings have their breadth to move (the flying picture's are
# folded edge-on, and from it the wings came out as stiff rods).
REF_AT = {("melee", "east"): 2, ("ranged", "east"): 2, ("special", "east"): 2}


def ref_file(d: str, k: int) -> Path:
    """The flying loop's frame k facing d (a drawn facing) as a file to start from."""
    if not k:
        return A.fly_file(d)
    p = OUT / "start" / f"{d}_loop{k}.png"
    if not p.exists():
        p.parent.mkdir(parents=True, exist_ok=True)
        hover(d)[k].save(p)
    return p


def draw(act: str, directions: list[str], seed: int = 1) -> None:
    """PixelLab's skeleton call draws an act's FRAMES frames facing each direction from the picture REF_AT names
    (and its pose), and the rig's poses: OUT/<act>/<facing>/<k>.png, or <facing>_s<seed> for a seed but 1 (a draw
    before in the same folder is kept as <folder>_v1, ...). 8 frames cost 3 generations (rigging.md)."""
    import json
    import pl
    from land_beetle1 import _post
    from run_pl import to_img
    for d in directions:
        k0 = REF_AT.get((act, d), 0)
        body = {"description": A.SUBJECT, "action": A.FACES.get(d, "") + ACT_TEXT_OF.get((act, d), ACT_TEXT[act]),
                "direction": d, "view": "high top-down", "first_frame": pl.b64(ref_file(d, k0)),
                "first_frame_keypoints": keypoints("hover", d, k0) if k0 else keypoints(act, d, 0),
                "rig": rig(d, act), "keypoints": [keypoints(act, d, k) for k in range(FRAMES)],
                "template_id": "mannequin", "seed": seed, "no_background": True}
        name = d if seed == 1 else f"{d}_s{seed}"
        out = OUT / act / name
        if (out / "0.png").exists():
            n = 1
            while (OUT / act / f"{name}_v{n}").exists():
                n += 1
            out.rename(OUT / act / f"{name}_v{n}")
        out.mkdir(parents=True, exist_ok=True)
        (out / "request.json").write_text(json.dumps({k: v for k, v in body.items() if k != "first_frame"}, indent=1))
        r = _post("/animate-with-skeleton-v3", body, 3, f"pterosaur_rig_{act}_{name}")
        j = pl.wait(r["background_job_id"])
        for i, x in enumerate(j["last_response"]["images"]):
            to_img(x).save(out / f"{i}.png")
        print("drew", act, d, len(j["last_response"]["images"]), "frames, usage", j.get("usage"), flush=True)
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


# Which draw is in use, act by act and facing by facing, where it is not OUT/<act>/<facing>. Henry, of the first
# draws: "the wings in east melee got messed up. same problem for east ranged. in north ranged the beak goes upward,
# I don't think that's wanted. same wings problem for east special. there are some stray pixels below the beak near
# the neck in SE special. in east work the wings go behind the legs whereas i'd like them to go in front of the legs.
# all others not mentioned pass". So the east melee, ranged, special and work are drawn again in their own folders
# (the first draws kept as east_v1), the special facing south-east by seed 2, which has no stray pixels, and the
# ranged facing north by a text like the passed north melee's (the head flung forward, the body following), whose
# seed 4 shows no beak above the crest; the other tries at it (north, north_s2, s3, s5) still show one (*Claude's
# read*).
RIG_PICK: dict[tuple[str, str], str] = {("special", "south-east"): "south-east_s2", ("ranged", "north"): "north_s4"}


def drawn(act: str, d: str, folder: str | None = None) -> list[Image.Image]:
    """An act's FRAMES drawn frames facing d (frame k is the rig's frame k), the west side the east mirrored: the
    folder given, else the one in use."""
    base = MIRROR.get(d, d)
    folder = folder or RIG_PICK.get((act, base), base)
    fs = [Image.open(OUT / act / folder / f"{k}.png").convert("RGBA") for k in range(FRAMES)]
    return [f.transpose(Image.Transpose.FLIP_LEFT_RIGHT) for f in fs] if d in MIRROR else fs


def hover(d: str) -> list[Image.Image]:
    """The flying loop in use facing d: the flying picture, then its frames 1 to 7."""
    folder = A.PICK_BY.get(("hover", MIRROR.get(d, d)), A.PICK["hover"])
    return [A.fly_picture(d)] + A.frames_of(folder, d)[:FRAMES - 1]


def drawn_gif(act: str, scale: int = 2, plays: int = 2) -> Path:
    """previews/pterosaur_rig_<act>_drawn.gif: in all eight facings, the flying loop once and then the act as drawn
    from the rig, twice over, at 10 fps, so the beat can be seen carrying on through it."""
    seqs = {d: [("hover", f) for f in hover(d)] + [(act, f) for f in drawn(act, d)] for d in DIRS8}
    boxes = [f.getbbox() for s in seqs.values() for _, f in s if f.getbbox()]
    x0, y0 = min(b[0] for b in boxes) - 4, min(b[1] for b in boxes) - 4
    x1, y1 = max(b[2] for b in boxes) + 4, max(b[3] for b in boxes) + 4
    cw, ch = (x1 - x0) * scale, (y1 - y0) * scale
    font = ImageFont.truetype("arial.ttf", 16)
    cols, top, pad = 4, 30, 6
    frames = []
    for t in range(2 * FRAMES * plays):
        f = Image.new("RGB", (cols * (cw + pad) + pad, top + 2 * (ch + 22 + pad)), (30, 30, 30))
        dr = ImageDraw.Draw(f)
        what = seqs["south"][t % (2 * FRAMES)][0]
        dr.text((pad, 6), f"3x3 pterosaur, the flying loop, then the {act} drawn from the rig. x{scale}, 10 fps; the "
                f"west side flipped from the east. Now: {'the flying loop' if what == 'hover' else 'the ' + act}.",
                fill=(240, 240, 240), font=font)
        for i, d in enumerate(DIRS8):
            cx, cy = pad + (i % cols) * (cw + pad), top + (i // cols) * (ch + 22 + pad)
            dr.text((cx + 2, cy), d, fill=(200, 200, 160), font=font)
            cell = Image.new("RGBA", (CANVAS, CANVAS), A.GROUND)
            cell.alpha_composite(seqs[d][t % (2 * FRAMES)][1])
            f.paste(cell.crop((x0, y0, x1, y1)).resize((cw, ch), Image.NEAREST).convert("RGB"), (cx, cy + 22))
        frames.append(f)
    path = HERE / "previews" / f"pterosaur_rig_{act}_drawn.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=100, loop=0)
    print(path, frames[0].size, len(frames), "frames")
    return path


def compare_gif(rows: list[tuple[str, str, str, str]], name: str, scale: int = 2, plays: int = 2) -> Path:
    """previews/<name>.gif: for each (act, facing, before, after) a row, the draw before and the draw after (the
    folders under OUT/<act>), each after the flying loop, at 10 fps."""
    seqs = [[[("hover", f) for f in hover(d)] + [(a, f) for f in drawn(a, d, fo)] for fo in (b, n)]
            for a, d, b, n in rows]
    boxes = [f.getbbox() for r in seqs for s in r for _, f in s if f.getbbox()]
    x0, y0 = min(b[0] for b in boxes) - 4, min(b[1] for b in boxes) - 4
    x1, y1 = max(b[2] for b in boxes) + 4, max(b[3] for b in boxes) + 4
    cw, ch = (x1 - x0) * scale, (y1 - y0) * scale
    font = ImageFont.truetype("arial.ttf", 16)
    top, pad, lab = 50, 6, 22
    frames = []
    for t in range(2 * FRAMES * plays):
        f = Image.new("RGB", (2 * (cw + pad) + pad, top + len(rows) * (ch + lab + pad)), (30, 30, 30))
        dr = ImageDraw.Draw(f)
        now = "the flying loop" if t % (2 * FRAMES) < FRAMES else "the action"
        dr.text((pad, 6), "3x3 pterosaur: before (left), redrawn (right)", fill=(240, 240, 240), font=font)
        dr.text((pad, 26), f"x{scale}, 10 fps. Now: {now}.", fill=(240, 240, 240), font=font)
        for i, ((a, d, b, n), pair) in enumerate(zip(rows, seqs)):
            y = top + i * (ch + lab + pad)
            for j, (fo, s) in enumerate(zip((b, n), pair)):
                x = pad + j * (cw + pad)
                dr.text((x + 2, y), f"{a} {d} ({fo})", fill=(200, 200, 160), font=font)
                cell = Image.new("RGBA", (CANVAS, CANVAS), A.GROUND)
                cell.alpha_composite(s[t % (2 * FRAMES)][1])
                f.paste(cell.crop((x0, y0, x1, y1)).resize((cw, ch), Image.NEAREST).convert("RGB"), (x, y + lab))
        frames.append(f)
    path = HERE / "previews" / f"{name}.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=100, loop=0)
    print(path, frames[0].size, len(frames), "frames")
    return path


def drawn_sheet(act: str, scale: int = 2) -> Path:
    """previews/pterosaur_rig_<act>_drawn.png: each drawn facing's frames (each upper row) over the rig's same frame
    (each lower row)."""
    font = ImageFont.truetype("arial.ttf", 20)
    x0, y0, x1, y1 = BOX
    w, h = (x1 - x0) * scale, (y1 - y0) * scale
    top = 40
    out = Image.new("RGBA", (w * FRAMES, top + 2 * h * len(DIRS5)), (30, 30, 30, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 10), f"3x3 pterosaur, {TITLE[act]}: as drawn (each upper row) over the rig's frame (each lower row), "
            f"frames 0 to 7. x{scale}.", fill="white", font=font)
    for r, d in enumerate(DIRS5):
        for k, im in enumerate(drawn(act, d)):
            cell = Image.new("RGBA", (CANVAS, CANVAS), A.GROUND)
            cell.alpha_composite(im)
            out.alpha_composite(cell.crop(BOX).resize((w, h), Image.NEAREST), (k * w, top + 2 * r * h))
            out.alpha_composite(figure(act, d, k, scale), (k * w, top + (2 * r + 1) * h))
        dr.text((8, top + 2 * r * h + 4), d, fill="yellow", font=font)
    path = HERE / "previews" / f"pterosaur_rig_{act}_drawn.png"
    out.save(path)
    print(path, out.size)
    return path


def orange(im: Image.Image) -> int:
    """How many orange px a frame has (hue 15 to 50, saturated and bright: the orange beak), as air_pterosaur.py
    north_tries counts them."""
    import colorsys
    a = np.asarray(im).reshape(-1, 4)
    a = a[a[:, 3] > 128][:, :3] / 255
    if not len(a):
        return 0
    hsv = np.array([colorsys.rgb_to_hsv(*c) for c in a])
    return int(((hsv[:, 0] * 360 > 15) & (hsv[:, 0] * 360 < 50) & (hsv[:, 1] > 0.5) & (hsv[:, 2] > 0.5)).sum())


def check(act: str) -> None:
    """*Claude's measure* of the drawn frames against the rig, facing by facing and frame by frame: how far the
    harness (the body) and the crest (the head) moved from the flying picture, drawn / rig (px, across and down);
    the wings' lowest and highest pixel; and the orange px."""
    def straps(f):
        r, g, b, al = (f[..., i].astype(int) for i in range(4))
        m = (al > 0) & (r > 40) & (r > 2 * g + 15) & (r > 2 * b + 15)
        ys, xs = np.nonzero(m)
        return (xs.mean(), ys.mean()) if len(xs) > 20 else None

    def crest(f):
        m = ck.team_mask(f) & ck.opaque(f)
        return tuple(np.argwhere(m).mean(0)[::-1]) if m.sum() > 5 else None

    for d in DIRS5:
        base = np.asarray(A.fly_picture(d))
        s0, c0 = straps(base), crest(base)
        print(d)
        for k, im in enumerate(drawn(act, d)):
            f = np.asarray(im)
            rig_ = frame2d(act, d, k)
            s, c = straps(f), crest(f)
            rb = (rig_["body"][0] - PINS[d]["body"][0], rig_["body"][1] - PINS[d]["body"][1])
            rc = (rig_["crest"][0] - PINS[d]["crest"][0], rig_["crest"][1] - PINS[d]["crest"][1])
            wy = np.nonzero(_wing_px(f))[0]
            body = f"{s[0] - s0[0]:+.0f},{s[1] - s0[1]:+.0f}" if s else "hidden"
            head = f"{c[0] - c0[0]:+.0f},{c[1] - c0[1]:+.0f}" if c else "hidden"
            print(f"  {k} body {body} / {rb[0]:+.0f},{rb[1]:+.0f}  crest {head} / {rc[0]:+.0f},{rc[1]:+.0f}  "
                  f"wings y {wy.min() if len(wy) else '-'}..{wy.max() if len(wy) else '-'}  orange {orange(im)}")


if __name__ == "__main__":
    cmd, args = (sys.argv[1], sys.argv[2:]) if len(sys.argv) > 1 else ("", [])
    if cmd == "motion":
        for d in DIRS5:
            print(d)
            for k, m in enumerate(hover_motion(d)):
                print("  ", k, " ".join(f"{n}={v[0]:+.1f},{v[1]:+.1f}" for n, v in m.items()))
    elif cmd == "sheet":
        for a in args or ACTS:
            sheet(a)
    elif cmd == "gif":
        gif()
    elif cmd == "draw":
        seeds = [int(a[5:]) for a in args[1:] if a.startswith("seed=")]
        draw(args[0], [a for a in args[1:] if a in DIRS8] or DIRS5, *seeds)
    elif cmd == "drawn":
        for a in args or ACTS:
            drawn_gif(a)
            drawn_sheet(a)
    elif cmd == "check":
        for a in args or ACTS:
            print(a)
            check(a)
    else:
        print(__doc__)
