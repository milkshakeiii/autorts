#!/usr/bin/env python3
"""The 1x1 beetle's landing, from its rig: the flying picture to the standing one in 8 frames.

The 2x2 beetle's landing (land_beetle2.py, design/rigging.md) on the 1x1's own rig
(rig_beetle1.py): two legs, four arms, the slingshot and the stick, and now the wing cases and
wings as joints, base and tip, each side. Henry picked the flying pictures, PixelLab's turn of
his flying pair: "I'll take try b" (2026-12-08). As the 2x2's, the landing is posed once in 3D:
it sinks from the hover, its hanging legs reach down and plant, its knees give a little as it
touches down, and the wings fold in under the wing cases as they close down over its back. The
arms keep their tools. Each end is pinned to its picture: the first frame to the flying
picture's joints, read off by eye (PIN_FLY), the last to the standing picture's (rig_beetle1's
PIN). Between them each part's offset from the rig blends with its own motion.

    python land_beetle1.py rig           # previews/beetle1_rig_land.png and .gif: the stick figures
    python land_beetle1.py ends          # previews/beetle1_rig_land_ends.png: both ends, large, to check the pins
    python land_beetle1.py draw DIR..    # PixelLab draws the 8 frames per facing (3 generations each); Henry, of
                                        # the rig: "Let's try it"
    python land_beetle1.py bridge DIR..  # PixMiniMax closes the wing cases onto the standing picture (1 each)
    python land_beetle1.py bridge south SEED..  # facing south, tries by seed: OUT/south/bridge_s<seed>
    python land_beetle1.py tries [DIR]   # previews/beetle1_land_<dir>_tries.gif: a facing's bridges side by side
    python land_beetle1.py gifs [nobridge]  # previews/beetle1_land_rig.png, beetle1_land_rig.gif and
                                        # beetle1_takeoff_rig.gif: the drawn landing and take-off (nobridge:
                                        # the rig's 8 frames alone, *_nobridge)

The flying pictures are raw/pixellab/beetle1/rotate_fly_b (beetle1.py turn_fly b), 96 px square;
the standing ones raw/pixellab/beetle1/stance, 48 px. The landing is drawn on the flier's own
96 px canvas, the standing beetle placed below it. The west side is the east side mirrored, as
the shot's and the scoop's are.
"""
from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

import beetle1 as B
import rig3d as R
import rig_beetle1 as RB

HERE = Path(__file__).resolve().parent
FLY = B.pair_dir("b", fly=True)  # Henry (2026-12-08), of the flying turn's tries a, b and c: "I'll take try b"
OUT = HERE / "raw" / "pixellab" / "beetle1" / "land"
LAND = 96  # the landing's canvas: the flier's own, with room below it for the standing beetle
FRAMES = 8
DIRS5 = RB.DIRS5

# How high it hovers, in the rig's px: the body this far above where it stands, which shapes the
# frames between. Where the standing picture goes is GAP px below the flying picture's hanging
# feet, about a standing leg's height (Claude's choice, as the 2x2's), so it hovers as high in
# every facing: placed by the chest, as the 2x2's was, facing east its feet cleared the ground by
# only 3 px, its legs hanging longer than facing south.
HOVER = 10.0
GAP = 6.0

# The wing cases and wings, each a base and a tip, in the body's frame (u forward, v to its
# left, h up), standing and flying. Standing, the cases lie closed down its back from a hinge
# behind the neck, the wings folded under them. Flying, as Henry's pair has them: the cases
# lifted up and out above its shoulders, the wings spread wide to the sides, each about twice
# its height. Claude's numbers, shaped to the pictures; the pins take the rest.
WING_PARTS = ("case", "wing")
CLOSED = {"case_base": (-3.0, 2.5, 21.0), "case_tip": (-6.5, 3.0, 9.5),
          "wing_base": (-3.5, 2.0, 20.0), "wing_tip": (-5.5, 2.0, 11.0)}
OPEN = {"case_base": (-3.0, 3.0, 21.5), "case_tip": (-4.5, 12.0, 31.0),
        "wing_base": (-3.5, 4.0, 19.5), "wing_tip": (-5.0, 34.0, 22.0)}

# The landing, frame by frame (0 is the flying picture, 7 the standing one), the 2x2's timing:
ALT = [1.0, 0.8, 0.55, 0.28, 0.06, 0.0, 0.0, 0.0]  # of HOVER: how high the body is
DIP = [0.0, 0.0, 0.0, 0.0, 0.0, 1.2, 0.5, 0.0]  # px the body sinks below standing as the legs take it
KNEE_FWD = 1.5  # px the knees go forward per px of dip
REACH = [0.0, 0.2, 0.5, 0.85, 1.0, 1.0, 1.0, 1.0]  # the legs, hanging (0) to standing on the ground (1)
SPREAD = [1.0, 1.0, 1.0, 0.95, 0.8, 0.45, 0.15, 0.0]  # the wings, folded (0) to spread (1)
LIFTED = [1.0, 1.0, 1.0, 1.0, 0.9, 0.6, 0.25, 0.0]  # the wing cases, closed (0) to lifted (1)
BEAT = [0.0, 5.0, -4.0, 3.5, 0.0, 0.0, 0.0, 0.0]  # px the wing tips swing up (+) or down: a few strokes down

# Hanging, a foot is this far in under the hip and back, and this far below it: the flying
# pictures' legs hang 9 px from hip to foot, standing 6.
HANG_IN = 0.9
HANG_BACK = 1.0
HANG_DROP = 8.5

# Joints read off each flying picture by eye, on its 96 px canvas at 18x to 26x on a grid
# (Claude's reads), as rig_beetle1's PIN are off the standing ones. Facing south the stick
# stands at the picture's left edge of the body and the slingshot at its right, partly behind
# the wings; facing north and north-east the wings hide the upper arms and both tools (Henry:
# the wings go over the tools), so those joints sit where they would be behind the wings.
PIN_FLY = {
    "south": {
        "body": (48.5, 53.5), "pelvis": (48.5, 57), "chest": (48.5, 50), "neck": (48.5, 47), "head": (48.5, 42.5),
        "rump": (48.5, 54), "antenna_left": (54.5, 36), "antenna_right": (42.5, 36),
        "leg_left_hip": (52.5, 57.5), "leg_left_knee": (53, 62), "leg_left_foot": (53, 66.5),
        "leg_right_hip": (45, 57.5), "leg_right_knee": (45.5, 62), "leg_right_foot": (45.5, 66.5),
        "upper_left_shoulder": (54.5, 48.5), "upper_left_elbow": (58, 49), "upper_left_hand": (61.5, 49),
        "lower_left_shoulder": (54.5, 51), "lower_left_elbow": (57, 54), "lower_left_hand": (59.5, 56.5),
        "upper_right_shoulder": (42.5, 48), "upper_right_elbow": (38, 48), "upper_right_hand": (34, 48),
        "lower_right_shoulder": (42.5, 51), "lower_right_elbow": (39.5, 53.5), "lower_right_hand": (37, 56),
        "sling_base": (61.5, 51), "sling_fork": (61.5, 44), "pouch": (62, 42.5),
        "stick_top": (33.5, 39.5), "stick_end": (33.5, 53.5),
        "case_left_base": (53, 41), "case_left_tip": (64.5, 30.5), "case_right_base": (44, 41),
        "case_right_tip": (32.5, 30.5),
        "wing_left_base": (56, 44), "wing_left_tip": (86, 41.5), "wing_right_base": (41, 44),
        "wing_right_tip": (11, 41.5),
    },
    "south-east": {
        "body": (50, 52.5), "pelvis": (49.5, 56), "chest": (50.5, 49.5), "neck": (51, 47), "head": (51.5, 43),
        "rump": (47, 53), "antenna_left": (54, 36.5), "antenna_right": (48, 37.5),
        "leg_left_hip": (52.5, 57), "leg_left_knee": (53, 61), "leg_left_foot": (53, 65),
        "leg_right_hip": (47, 56.5), "leg_right_knee": (47, 61), "leg_right_foot": (46.5, 66),
        "upper_left_shoulder": (54.5, 47.5), "upper_left_elbow": (59, 47.5), "upper_left_hand": (63.5, 48),
        "lower_left_shoulder": (54.5, 50.5), "lower_left_elbow": (56.5, 52.5), "lower_left_hand": (58.5, 55),
        "upper_right_shoulder": (46, 50), "upper_right_elbow": (44, 50.5), "upper_right_hand": (42, 50),
        "lower_right_shoulder": (45.5, 52.5), "lower_right_elbow": (43, 55), "lower_right_hand": (41, 57.5),
        "sling_base": (63.5, 50.5), "sling_fork": (64.5, 43), "pouch": (65, 40.5),
        "stick_top": (41.5, 40.5), "stick_end": (41.5, 56),
        "case_left_base": (52, 38), "case_left_tip": (59, 27.5), "case_right_base": (43, 42),
        "case_right_tip": (33, 32),
        "wing_left_base": (57, 42), "wing_left_tip": (78, 36), "wing_right_base": (44, 46),
        "wing_right_tip": (15, 48),
    },
    # Side on: the near wing case stands up behind its back, its wing hanging down and back from
    # under it; the far ones are hidden behind them. The stick is upright in front of its face,
    # the slingshot held out ahead.
    "east": {
        "body": (50.5, 51), "pelvis": (50, 55), "chest": (51.5, 47.5), "neck": (53, 44), "head": (55, 40.5),
        "rump": (44.5, 57.5), "antenna_left": (53, 35.5), "antenna_right": (59.5, 34.5),
        "leg_left_hip": (49, 56), "leg_left_knee": (49, 61.5), "leg_left_foot": (48.5, 66.5),
        "leg_right_hip": (51, 56.5), "leg_right_knee": (51.5, 61.5), "leg_right_foot": (51, 66),
        "upper_left_shoulder": (54, 45), "upper_left_elbow": (57, 45), "upper_left_hand": (59.5, 44.5),
        "lower_left_shoulder": (51, 50), "lower_left_elbow": (52.5, 53), "lower_left_hand": (53.5, 55.5),
        "upper_right_shoulder": (52, 46), "upper_right_elbow": (53.5, 48.5), "upper_right_hand": (55, 48),
        "lower_right_shoulder": (52, 49.5), "lower_right_elbow": (54, 51), "lower_right_hand": (56, 50.5),
        "sling_base": (59.5, 46.5), "sling_fork": (60, 42), "pouch": (61, 40),
        "stick_top": (55, 40.5), "stick_end": (55, 54),
        "case_left_base": (47, 42), "case_left_tip": (46.5, 29), "case_right_base": (46, 43),
        "case_right_tip": (45.5, 27.5),
        "wing_left_base": (46.5, 45), "wing_left_tip": (42, 50), "wing_right_base": (46, 46),
        "wing_right_tip": (41.5, 52),
    },
    "north-east": {
        "body": (48, 50), "pelvis": (48, 57), "chest": (48, 44), "neck": (49, 40.5), "head": (50.5, 37.5),
        "rump": (47, 59.5), "antenna_left": (47.5, 34), "antenna_right": (53, 34.5),
        "leg_left_hip": (45, 59.5), "leg_left_knee": (45, 62.5), "leg_left_foot": (44.5, 65.5),
        "leg_right_hip": (51, 59.5), "leg_right_knee": (51.5, 63), "leg_right_foot": (51.5, 66.5),
        "upper_left_shoulder": (43, 46), "upper_left_elbow": (39.5, 46.5), "upper_left_hand": (36, 46.5),
        "lower_left_shoulder": (43, 52), "lower_left_elbow": (41.5, 54), "lower_left_hand": (40.5, 56),
        "upper_right_shoulder": (54, 47), "upper_right_elbow": (58, 47.5), "upper_right_hand": (61.5, 47.5),
        "lower_right_shoulder": (54, 52), "lower_right_elbow": (56, 54.5), "lower_right_hand": (57.5, 57),
        "sling_base": (36, 49), "sling_fork": (36, 43), "pouch": (35.5, 41),
        "stick_top": (61.5, 38.5), "stick_end": (61.5, 53),
        "case_left_base": (43.5, 40), "case_left_tip": (36.5, 28.5), "case_right_base": (53, 41),
        "case_right_tip": (64, 33.5),
        "wing_left_base": (44, 45), "wing_left_tip": (18, 41), "wing_right_base": (52, 47),
        "wing_right_tip": (79, 50),
    },
    "north": {
        "body": (48.5, 51), "pelvis": (48.5, 57.5), "chest": (48.5, 45), "neck": (48.5, 41.5), "head": (48.5, 37.5),
        "rump": (48.5, 60), "antenna_left": (44.5, 33.5), "antenna_right": (52.5, 33.5),
        "leg_left_hip": (44.5, 59.5), "leg_left_knee": (44.5, 63), "leg_left_foot": (44.5, 66.5),
        "leg_right_hip": (52, 59.5), "leg_right_knee": (52.5, 63), "leg_right_foot": (52, 66.5),
        "upper_left_shoulder": (42, 47.5), "upper_left_elbow": (39, 48), "upper_left_hand": (35.5, 48),
        "lower_left_shoulder": (42, 52), "lower_left_elbow": (39.5, 54), "lower_left_hand": (36.5, 56),
        "upper_right_shoulder": (55, 47.5), "upper_right_elbow": (58, 48), "upper_right_hand": (61.5, 48),
        "lower_right_shoulder": (55, 52), "lower_right_elbow": (57.5, 54), "lower_right_hand": (60.5, 56),
        "sling_base": (35.5, 51), "sling_fork": (35.5, 44), "pouch": (35.5, 42),
        "stick_top": (61.5, 40), "stick_end": (61.5, 54),
        "case_left_base": (45, 40), "case_left_tip": (33, 30), "case_right_base": (52, 40),
        "case_right_tip": (64, 30),
        "wing_left_base": (42, 45), "wing_left_tip": (11, 42.5), "wing_right_base": (55, 45),
        "wing_right_tip": (86, 42.5),
    },
}

# Which side of the body each wing is drawn on, near (in front of it), mid or far (behind it),
# from the flying pictures: facing south and south-east the wings spread behind the body and the
# tools; facing north and north-east the back is toward the viewer and the wings cover the upper
# arms and tools, which go behind them; facing east the near wing is beside the back.
WING_SIDE = {"south": ("far", "far"), "south-east": ("far", "far"), "east": ("far", "mid"),
             "north-east": ("near", "near"), "north": ("near", "near")}  # (left, right)
UNDER_WINGS = {"north-east", "north"}  # the upper arms and tools go behind the wings


def wings3d(open_case: float, open_wing: float, beat: float = 0.0, lift: float = 0.0) -> dict:
    """The wing cases' and wings' joints, both sides, between closed (0) and open (1)."""
    out = {}
    for side, sg in (("left", 1.0), ("right", -1.0)):
        for part, f in (("case", open_case), ("wing", open_wing)):
            for end in ("base", "tip"):
                (u0, v0, h0), (u1, v1, h1) = CLOSED[f"{part}_{end}"], OPEN[f"{part}_{end}"]
                u, v, h = u0 + (u1 - u0) * f, (v0 + (v1 - v0) * f) * sg, h0 + (h1 - h0) * f + lift
                if part == "wing" and end == "tip":
                    h += beat
                out[f"{part}_{side}_{end}"] = ("chest" if end == "base" else f"{part}_{side}_base", u, v, h)
    return out


def land_skeleton(k: int | None = None) -> dict:
    """The beetle in 3D at landing frame k: None or 7 standing, 0 hovering."""
    j = dict(RB.skeleton())
    j.pop("shell_top")  # the cases' joints are the shell now, as the 2x2's
    if k is None:
        k = FRAMES - 1
    lift = HOVER * ALT[k] - DIP[k]
    out = {}
    for name, (parent, u, v, h) in j.items():
        if name.startswith("leg_") and not name.endswith("_hip"):
            leg = name.rsplit("_", 1)[0]
            hu, hv, hh = j[f"{leg}_hip"][1:]
            hh += lift
            # Hanging: in under the hip, back, and HANG_DROP below it; the knee halfway.
            if name.endswith("_foot"):
                au, av, ah = hu - HANG_BACK, hv * HANG_IN, hh - HANG_DROP
            else:
                au, av, ah = hu - HANG_BACK / 2, hv * (1 + HANG_IN) / 2, hh - HANG_DROP / 2
            # Standing: the foot on the ground; the knee forward and down as the body dips.
            if name.endswith("_foot"):
                su, sv, sh = u, v, 0.0
            else:
                su, sv, sh = u + KNEE_FWD * DIP[k], v, h + 0.5 * min(lift, 0.0)
            r = REACH[k]
            out[name] = (parent, au + (su - au) * r, av + (sv - av) * r, ah + (sh - ah) * r)
        else:
            out[name] = (parent, u, v, h + lift)
    out.update(wings3d(LIFTED[k], SPREAD[k], BEAT[k], lift))
    return out


def all_joints() -> dict:
    return land_skeleton(FRAMES - 1)


def sides(d: str) -> dict[str, str]:
    """near, far or mid for each limb at rest (rig_beetle1's rule), and for each wing (WING_SIDE)."""
    g = RB.near(d, RB.pose3d("rest"))
    out = {}
    for limb, (end, _pose) in RB.CHAINS.items():
        out[limb] = "mid" if abs(g[end]) <= RB.MID else "near" if g[end] > 0 else "far"
    src = R.MIRROR.get(d, d)
    if src in UNDER_WINGS:
        out.update({"upper_left": "far", "upper_right": "far"})
    left, right = WING_SIDE[src]
    if d in R.MIRROR:
        left, right = right, left
    out.update({"case_left": left, "wing_left": left, "case_right": right, "wing_right": right})
    return out


def side_of(name: str, s: dict[str, str]) -> str:
    return RB.side_of(name, s)


def rig(d: str) -> list[dict]:
    s = sides(d)
    return [{"name": n, "parent": p, "side": side_of(n, s)} for n, (p, *_r) in all_joints().items()]


def fly_pins(d: str) -> dict[str, tuple[float, float]]:
    """The flying picture's pins; the west side's mirrored, left and right swapped."""
    if d in R.MIRROR:
        return {R._swap(n): (LAND - x, y) for n, (x, y) in fly_pins(R.MIRROR[d]).items()}
    return {n: (float(x), float(y)) for n, (x, y) in PIN_FLY[d].items()}


def ground_at(d: str) -> tuple[float, float]:
    """Where the 48 px standing canvas sits on the landing canvas: its chest straight under the
    flier's, its feet GAP px below the flier's hanging feet."""
    rest = RB.rest2d(d)
    fly = fly_pins(d)
    feet = ("leg_left_foot", "leg_right_foot")
    dy = sum(fly[f][1] for f in feet) / 2 + GAP - sum(rest[f][1] for f in feet) / 2
    return fly["chest"][0] - rest["chest"][0], dy


def cam_land(d: str) -> dict:
    """The facing's camera, moved onto the landing canvas with the standing picture."""
    c = dict(RB.camera(d))
    gx, gy = ground_at(d)
    c["cx"] += gx
    c["cy"] += gy
    return c


def fly_picture(d: str) -> Image.Image:
    src = R.MIRROR.get(d, d)
    im = Image.open(FLY / f"{src}.png").convert("RGBA")
    return im.transpose(Image.Transpose.FLIP_LEFT_RIGHT) if d in R.MIRROR else im


def ground_picture(d: str) -> Image.Image:
    out = Image.new("RGBA", (LAND, LAND), (0, 0, 0, 0))
    gx, gy = ground_at(d)
    out.alpha_composite(RB.picture(d), (round(gx), round(gy)))
    return out


def _pinned(proj: dict, pins: dict) -> dict[str, tuple[float, float]]:
    """A pinned joint where it's pinned; any other moved with its part's pinned joints, or else
    the body's (land_beetle2.py's rule)."""
    def mean_off(names):
        offs = [(pins[n][0] - proj[n][0], pins[n][1] - proj[n][1]) for n in names if n in pins]
        return (sum(o[0] for o in offs) / len(offs), sum(o[1] for o in offs) / len(offs)) if offs else None

    body_off = mean_off([n for n in proj if n.split("_")[0] not in WING_PARTS]) or (0.0, 0.0)
    out = {}
    for n, p in proj.items():
        if n in pins:
            out[n] = pins[n]
            continue
        group = "_".join(n.split("_")[:2]) if n.split("_")[0] in WING_PARTS else None
        off = (mean_off([m for m in proj if m.startswith(group + "_")]) if group else None) or body_off
        out[n] = (p[0] + off[0], p[1] + off[1])
    return out


def ends(d: str) -> tuple[dict, dict]:
    """Each joint's offset from the rig on the landing canvas, at the flying end and the standing
    end: pinned joint minus projected joint."""
    cam = cam_land(d)
    p0 = {n: (x, y) for n, (x, y, _) in R.project(d, land_skeleton(0), cam).items()}
    p7 = {n: (x, y) for n, (x, y, _) in R.project(d, land_skeleton(FRAMES - 1), cam).items()}
    fly = _pinned(p0, fly_pins(d))
    gx, gy = ground_at(d)
    ground = _pinned(p7, {n: (x + gx, y + gy) for n, (x, y) in RB.rest2d(d).items()})
    off0 = {n: (fly[n][0] - p0[n][0], fly[n][1] - p0[n][1]) for n in p0}
    off7 = {n: (ground[n][0] - p7[n][0], ground[n][1] - p7[n][1]) for n in p7}
    return off0, off7


def blend_of(name: str, k: int) -> float:
    """How far frame k is from the flying end (0) to the standing end (1), for this part."""
    head = name.split("_")[0]
    if head == "wing":
        return 1 - SPREAD[k]
    if head == "case":
        return 1 - LIFTED[k]
    if head == "leg":
        return REACH[k]
    return 1 - ALT[k]


def frame2d(d: str, k: int, offs: tuple[dict, dict] | None = None) -> dict[str, tuple[float, float]]:
    off0, off7 = offs or ends(d)
    pts = R.project(d, land_skeleton(k), cam_land(d))
    out = {}
    for n, (x, y, _) in pts.items():
        w = blend_of(n, k)
        out[n] = (x + off0[n][0] + (off7[n][0] - off0[n][0]) * w, y + off0[n][1] + (off7[n][1] - off0[n][1]) * w)
    return out


def keypoints(d: str, k: int, offs: tuple[dict, dict] | None = None) -> list[dict]:
    """rig_beetle1.py's keypoints on the landing canvas: draw order by side, depth across the ground."""
    pts = frame2d(d, k, offs)
    g = RB.near(d, land_skeleton(k))
    s = sides(d)
    z = {"near": 2, "mid": 1, "far": 0}
    return [{"x": round(min(max(x / LAND, 0), 1), 4), "y": round(min(max(y / LAND, 0), 1), 4), "label": n,
             "z_index": z[side_of(n, s)], "depth": round(min(max(128 + 3.0 * g[n], 0), 255), 1)}
            for n, (x, y) in pts.items()]


COLOURS = {"near": (30, 140, 255), "mid": (235, 235, 235), "far": (40, 200, 60)}
LEGEND = ("Blue: near (in front of the body). Green: far (behind). White: beside it. Red/yellow: body, head, "
          "antennae. Orange: slingshot, pink: its band. Brown: stick. Cyan: wing cases. Violet: wings.")


def draw(im: Image.Image | None, d: str, kps: list[dict], scale: int = 3, box: tuple | None = None,
         joints: list[dict] | None = None, s: dict[str, str] | None = None) -> Image.Image:
    """The stick figure over `im` on the landing canvas, cropped to `box` (canvas px) if given; another
    act's rig and sides if given (air_beetle1.py's shot)."""
    x0, y0, x1, y1 = box or (0, 0, LAND, LAND)
    bg = Image.new("RGBA", ((x1 - x0) * scale, (y1 - y0) * scale), (150, 125, 90, 255))
    if im is not None:
        bg.alpha_composite(im.crop((x0, y0, x1, y1)).resize(bg.size, Image.NEAREST))
    dr = ImageDraw.Draw(bg)
    at = {p["label"]: ((p["x"] * LAND - x0) * scale, (p["y"] * LAND - y0) * scale, p["z_index"]) for p in kps}
    s = s or sides(d)

    def colour(n: str, dot: bool) -> tuple:
        if n.startswith("sling_"):
            return (255, 150, 0)
        if n == "pouch":
            return (255, 90, 200)
        if n.startswith("stick_"):
            return (150, 90, 40)
        if n.startswith("case_"):
            return (60, 220, 230) if not dot else (180, 250, 255)
        if n.startswith("wing_"):
            return (190, 80, 255) if not dot else (230, 180, 255)
        if n.startswith(("leg_", "upper_", "lower_")):
            return COLOURS[side_of(n, s)]
        return (255, 220, 0) if dot else (230, 40, 40)

    joints = joints or rig(d)
    for zz in (0, 1, 2):
        for jn in joints:
            n, p = jn["name"], jn["parent"]
            if p and at[n][2] == zz:
                dr.line([at[p][:2], at[n][:2]], fill=colour(n, False), width=max(2, scale // 2))
        if at["pouch"][2] == zz:  # the band, from the fork's prongs to the pouch
            (fx, fy, _), (px, py, _) = at["sling_fork"], at["pouch"]
            for sd in (-1, 1):
                dr.line([(fx + sd * 1.5 * scale, fy - 1.5 * scale), (px, py)], fill=(255, 90, 200), width=2)
        for n, (x, y, z) in at.items():
            if z == zz:
                r = 2 + z + scale // 4
                dr.ellipse((x - r, y - r, x + r, y + r), fill=colour(n, True), outline=(0, 0, 0))
    return bg


def faint(im: Image.Image, a: float = 0.45) -> Image.Image:
    im = im.copy()
    im.putalpha(im.getchannel("A").point(lambda v: int(v * a)))
    return im


BOX = (4, 22, 92, 80)  # the canvas px the landing uses: the spread wings to the standing feet


def rig_sheet(scale: int = 3) -> Path:
    """The stick figures, still: the first frame over the flying picture and the last over the
    standing one, then every frame's over both, faint, for each of the five facings drawn."""
    font = ImageFont.truetype("arial.ttf", 20)
    rows = []
    for d in DIRS5:
        offs = ends(d)
        both = faint(fly_picture(d), 0.3)
        both.alpha_composite(faint(ground_picture(d), 0.4))
        row = [draw(fly_picture(d), d, keypoints(d, 0, offs), scale, BOX)]
        row += [draw(both, d, keypoints(d, k, offs), scale, BOX) for k in range(1, FRAMES - 1)]
        row += [draw(ground_picture(d), d, keypoints(d, FRAMES - 1, offs), scale, BOX)]
        rows.append(row)
    w, h = rows[0][0].size
    top = 64
    out = Image.new("RGBA", (w * FRAMES, top + h * len(rows)), (30, 30, 30, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 8), "1x1 beetle landing, the rig: frame 1 pinned to the flying picture (try b), frame 8 to the "
            "standing one, 2-7 between (both pictures faint). x3.", fill="white", font=font)
    dr.text((10, 34), LEGEND, fill="white", font=ImageFont.truetype("arial.ttf", 17))
    for i, row in enumerate(rows):
        for k, im in enumerate(row):
            out.alpha_composite(im, (k * w, top + i * h))
        dr.text((8, top + i * h + 4), DIRS5[i], fill="yellow", font=font)
    path = HERE / "previews" / "beetle1_rig_land.png"
    out.save(path)
    print(path, out.size)
    return path


def rig_gif(scale: int = 3) -> Path:
    """The stick figures moving, all five facings: over the flying picture until it touches down,
    then the standing one, both faint; each landing holds a moment at each end."""
    font = ImageFont.truetype("arial.ttf", 16)
    offs = {d: ends(d) for d in DIRS5}
    frames = []
    order = [0] * 3 + list(range(FRAMES)) + [FRAMES - 1] * 3
    for k in order:
        cells = []
        for d in DIRS5:
            im = faint(fly_picture(d) if k < 4 else ground_picture(d), 0.5)
            cells.append(draw(im, d, keypoints(d, k, offs[d]), scale, BOX))
        w, h = cells[0].size
        f = Image.new("RGBA", (w * len(cells), h + 50), (30, 30, 30, 255))
        dr = ImageDraw.Draw(f)
        dr.text((8, 6), f"1x1 beetle landing, the rig, frame {k + 1} of {FRAMES}: over the flying picture (try b) "
                "until it touches down, then the standing one. x3.", fill="white", font=font)
        dr.text((8, 28), LEGEND, fill="white", font=ImageFont.truetype("arial.ttf", 13))
        for i, c in enumerate(cells):
            f.alpha_composite(c, (i * w, 50))
            dr.text((i * w + 6, 54), DIRS5[i], fill="yellow", font=font)
        frames.append(f.convert("RGB"))
    path = HERE / "previews" / "beetle1_rig_land.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=160, loop=0)
    print(path, frames[0].size)
    return path


def ends_sheet(scale: int = 8) -> Path:
    """Both ends large, the rig on the flying picture and on the standing one, to check the pins."""
    font = ImageFont.truetype("arial.ttf", 22)
    cells = []
    for d in DIRS5:
        offs = ends(d)
        fb = (6, 24, 90, 70)
        gx, gy = ground_at(d)
        gb = (round(gx) + 4, round(gy) + 6, round(gx) + 44, round(gy) + 44)
        cells.append((draw(fly_picture(d), d, keypoints(d, 0, offs), scale, fb),
                      draw(ground_picture(d), d, keypoints(d, FRAMES - 1, offs), scale, gb)))
    w = max(a.width + b.width for a, b in cells) + 20
    hs = [max(a.height, b.height) + 34 for a, b in cells]
    out = Image.new("RGBA", (w, sum(hs) + 40), (30, 30, 30, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 8), "1x1 beetle landing, the rig's two ends: on the flying picture and on the standing one. x8.",
            fill="white", font=font)
    y = 40
    for d, (a, b), h in zip(DIRS5, cells, hs):
        dr.text((10, y), d, fill="yellow", font=font)
        out.alpha_composite(a, (0, y + 30))
        out.alpha_composite(b, (a.width + 20, y + 30))
        y += h
    path = HERE / "previews" / "beetle1_rig_land_ends.png"
    out.save(path)
    print(path, out.size)
    return path


# What the text names may appear (design/rigging.md): it names only what's in the picture.
DESC = ("a small upright beetle soldier on two legs with four arms, two domed bone-white wing cases with small violet "
        "crystal spots and a blue stripe, pale lilac wings, a dark slate banded back under the wing cases, a small "
        "head with two antennae, a Y-shaped wooden slingshot in its upper left hand and a short wooden stick held "
        "upright in its upper right hand")
ACTION = ("lands: it flies down from the air to the ground below, its two hanging legs reaching down until both feet "
          "stand on the ground, its knees bending a little as it touches down, while its lilac wings fold away under "
          "its wing cases and the two wing cases close down over its back, and it settles standing upright; the "
          "slingshot and the stick stay in its upper hands; no dust, no other effects")
# PixMiniMax takes at most 300 characters of subject (HTTP 422), so the bridge's is shorter.
SUBJECT = ("a small upright beetle soldier on two legs with four arms, domed bone-white wing cases with violet spots and "
           "a blue stripe, lilac wings, a dark banded back, a small head with two antennae, a wooden slingshot and a "
           "short wooden stick in its upper hands")
assert len(SUBJECT) <= 300
# Facing north the text says where it faces, as anim_beetle1.py's FACES do.
FACE = {"north": ("It is seen from behind: its back is toward the viewer and it faces away, up the picture; it never "
                  "turns round. It ")}


def _post(path: str, body: dict, estimate: float, tag: str) -> dict:
    """pl.post, waiting out a full queue."""
    import time
    import pl
    for attempt in range(60):
        try:
            return pl.post(path, body, estimate=estimate, tag=tag)
        except RuntimeError as e:
            if "HTTP 429" not in str(e) or attempt == 59:
                raise
            time.sleep(30)


def draw_landing(directions: list[str]) -> None:
    """PixelLab's skeleton animation draws the landing's 8 frames per facing from the flying
    picture: OUT/<facing>/<k>.png."""
    import json
    import pl
    from run_pl import to_img
    for d in directions:
        offs = ends(d)
        first = OUT / d / "first_frame.png"
        first.parent.mkdir(parents=True, exist_ok=True)
        fly_picture(d).save(first)
        body = {"description": DESC, "action": FACE.get(d, "") + ACTION, "direction": d, "view": "high top-down",
                "first_frame": pl.b64(first), "first_frame_keypoints": keypoints(d, 0, offs), "rig": rig(d),
                "keypoints": [keypoints(d, k, offs) for k in range(FRAMES)], "template_id": "mannequin", "seed": 1,
                "no_background": True}
        (OUT / d / "request.json").write_text(json.dumps({k: v for k, v in body.items() if k != "first_frame"},
                                                         indent=1))
        r = _post("/animate-with-skeleton-v3", body, 3, f"beetle1_land_{d}")
        j = pl.wait(r["background_job_id"])
        for i, x in enumerate(j["last_response"]["images"]):
            to_img(x).save(OUT / d / f"{i}.png")
        print("drew landing", d, len(j["last_response"]["images"]), "frames, usage", j.get("usage"))
        print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


# The bridge, as the 2x2's: PixMiniMax draws from the drawn frame BRIDGE_FROM to the standing
# picture itself, BRIDGE_FRAMES frames, 1 generation a facing; the landing is the drawn frames up
# to there, then the bridge's, so it ends on the standing picture. The drawn landing folds the
# wings, but its last frames never close the shell (Claude's read): facing north, north-east and
# east the dark banded back still shows where the standing picture has the white spotted shell
# with its blue stripe, and facing south and south-east the cases stay a little raised.
BRIDGE_FROM = 5
BRIDGE_FRAMES = 4
BRIDGE_POSE = ("standing upright on its two legs on the ground, its two wing cases half open and parted over its dark "
               "back, the last of its pale lilac wings folding away under them")
BRIDGE_TEXT = ("closes its wing cases: the two parted bone-white wing cases with their violet spots swing down and "
               "together until they meet in one line down the middle of its back, the blue stripe along the seam, "
               "covering the folded lilac wings and its dark back, while it stands still on its two legs; the "
               "slingshot and the stick stay in its upper hands; nothing else moves; no dust, no other effects")

# Facing south the bridge drew the wing cases in front of the body (Henry: south "doesn't pass
# because the wings and shell are rendered in front of the body"): told they meet "down the middle
# of its back", it drew the seam down its belly. The drawn frames 5 to 7 had it already, the cases
# as pads over its shoulders. So facing south the bridge starts at frame 4, the cases still up
# behind its head and the wings spread behind it, and says it faces the viewer and the shell
# closes out of sight behind it, naming nothing of its back. Frame counts are multiples of 4, so
# its landing is one frame shorter than the others'.
BRIDGE_FROM_AT = {"south": 4}
FRONT_FACE = ("It faces the viewer: we see its face and its pale belly, and its back with the wing cases is behind it, "
              "away from the viewer; it never turns round. It ")
FRONT_POSE = ("standing upright on its two legs on the ground, facing the viewer, its two wing cases raised up behind its "
              "head and its pale lilac wings spread out behind it to either side")
FRONT_TEXT = ("folds its wings and closes its wing cases behind its back: the lilac wings fold in behind its body and "
              "the two wing cases swing down behind it, out of sight, so that nothing of the wings or the wing cases "
              "is ever in front of its body, arms or legs; it stands still on its two legs, facing the viewer; the "
              "slingshot and the stick stay in its upper hands; nothing else moves; no dust, no other effects")
FRONT_SUBJECT = ("a small upright beetle soldier on two legs with four arms, a pale belly, bone-white wing cases and lilac "
                 "wings on its back, a small head with two antennae, a wooden slingshot and a short wooden stick in its "
                 "upper hands")
assert len(FRONT_SUBJECT) <= 300
# Which of a facing's bridges the landing uses: bridge/, or a try by seed. Facing south Claude
# picked try 1; Henry (2026-12-08): "They pass. Let's go with try 3".
BRIDGE_DIR = {"south": "bridge_s3"}


def bridge_from(d: str) -> int:
    return BRIDGE_FROM_AT.get(R.MIRROR.get(d, d), BRIDGE_FROM)


def draw_bridge(directions: list[str], seed: int | None = None) -> None:
    """/animate-pixminimax from the drawn frame bridge_from(d) to the standing picture, on the
    landing canvas: OUT/<facing>/bridge/<k>.png (with a seed, bridge_s<seed>/), every image it
    returns (0 is the first frame). Facing south, the FRONT_ text."""
    import pl
    from run_pl import to_img
    for d in directions:
        out = OUT / d / ("bridge" if seed is None else f"bridge_s{seed}")
        out.mkdir(parents=True, exist_ok=True)
        last = out / "last_frame.png"
        ground_picture(d).save(last)
        front = d == "south"
        body = {"first_frame": pl.b64(OUT / d / f"{bridge_from(d)}.png"), "last_frame": pl.b64(last),
                "description": (FRONT_FACE + FRONT_TEXT) if front else FACE.get(d, "") + BRIDGE_TEXT,
                "frame_count": BRIDGE_FRAMES, "no_background": True, "direction": d, "view": "high top-down",
                "subject_description": FRONT_SUBJECT if front else SUBJECT,
                "initial_pose": FRONT_POSE if front else BRIDGE_POSE}
        if seed is not None:
            body["seed"] = seed
        r = _post("/animate-pixminimax", body, 1, f"beetle1_land_bridge_{d}" + ("" if seed is None else f"_s{seed}"))
        j = pl.wait(r["background_job_id"])
        imgs = j["last_response"]["images"]
        for k, x in enumerate(imgs):
            to_img(x).save(out / f"{k}.png")
        print("bridge", d, len(imgs), "images, usage", j.get("usage"))
        print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


DIRS8 = ("south", "south-east", "east", "north-east", "north", "north-west", "west", "south-west")


def drawn(d: str, bridge: bool = True, bridge_dir: str | None = None) -> list[Image.Image]:
    """The landing's frames facing d, on the landing canvas: the rig's drawn frames, and, once
    drawn, the bridge's (BRIDGE_DIR's, or bridge_dir) in place of those after bridge_from(d); the
    west side flipped."""
    src = R.MIRROR.get(d, d)
    ims = [Image.open(OUT / src / f"{k}.png").convert("RGBA") for k in range(FRAMES)]
    where = OUT / src / (bridge_dir or BRIDGE_DIR.get(src, "bridge"))
    frames = sorted(where.glob("[0-9]*.png"), key=lambda q: int(q.stem)) if bridge else []
    if frames:
        ims = ims[:bridge_from(d) + 1] + [Image.open(q).convert("RGBA") for q in frames[1:]]
    return [im.transpose(Image.Transpose.FLIP_LEFT_RIGHT) for im in ims] if d in R.MIRROR else ims


def land_gif(takeoff: bool = False, scale: int = 3, bridge: bool = True) -> Path:
    """The drawn landing in eight facings, 4x2, at 10 fps: the flying picture held, the frames, then
    the standing picture held, so any jump at either end shows. takeoff: the same played backwards."""
    dirs = [d for d in DIRS8 if (OUT / R.MIRROR.get(d, d) / f"{FRAMES - 1}.png").exists()]
    font = ImageFont.truetype("arial.ttf", 16)
    x0, y0, x1, y1 = BOX
    seqs = {}
    for d in dirs:
        seq = [fly_picture(d)] * 5 + drawn(d, bridge) + [ground_picture(d)] * 8
        seqs[d] = seq[::-1] if takeoff else seq
    n = max(len(s) for s in seqs.values())  # a shorter landing holds its standing picture longer
    for d, s in seqs.items():
        seqs[d] = s[:1] * (n - len(s)) + s if takeoff else s + s[-1:] * (n - len(s))
    cols, top, pad = 4, 30, 6
    cw, ch = (x1 - x0) * scale, (y1 - y0) * scale
    rows = -(-len(dirs) // cols)
    frames = []
    for t in range(len(seqs[dirs[0]])):
        f = Image.new("RGB", (cols * (cw + pad) + pad, top + rows * (ch + 22 + pad)), (30, 30, 30))
        dr = ImageDraw.Draw(f)
        what = "take-off: the landing played backwards" if takeoff else "landing"
        dr.text((pad, 6), f"1x1 beetle, {what}, drawn by PixelLab from the rig. x{scale}, 10 fps; the west side "
                "flipped from the east.", fill=(240, 240, 240), font=font)
        for i, d in enumerate(dirs):
            cx, cy = pad + (i % cols) * (cw + pad), top + (i // cols) * (ch + 22 + pad)
            dr.text((cx + 2, cy), d, fill=(200, 200, 160), font=font)
            cell = Image.new("RGBA", (LAND, LAND), (150, 125, 90, 255))
            cell.alpha_composite(seqs[d][t])
            f.paste(cell.crop(BOX).resize((cw, ch), Image.NEAREST).convert("RGB"), (cx, cy + 22))
        frames.append(f)
    name = "beetle1_takeoff_rig" if takeoff else "beetle1_land_rig"
    path = HERE / "previews" / f"{name}{'' if bridge else '_nobridge'}.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=100, loop=0)
    print(path, frames[0].size, len(frames), "frames")
    return path


def tries_gif(d: str = "south", scale: int = 4) -> Path:
    """One facing's landing with each of its bridges, side by side, at 10 fps."""
    tries = sorted(q.name for q in (OUT / d).glob("bridge_s*") if q.is_dir())
    font = ImageFont.truetype("arial.ttf", 16)
    x0, y0, x1, y1 = BOX
    cw, ch = (x1 - x0) * scale, (y1 - y0) * scale
    seqs = [[fly_picture(d)] * 5 + drawn(d, True, t) + [ground_picture(d)] * 8 for t in tries]
    pad, top = 6, 30
    frames = []
    for k in range(max(len(s) for s in seqs)):
        f = Image.new("RGB", (len(tries) * (cw + pad) + pad, top + ch + 22 + pad), (30, 30, 30))
        dr = ImageDraw.Draw(f)
        dr.text((pad, 6), f"1x1 beetle landing facing {d}: the bridge's tries. x{scale}, 10 fps.", fill=(240, 240, 240),
                font=font)
        for i, (t, s) in enumerate(zip(tries, seqs)):
            cx = pad + i * (cw + pad)
            pick = " (Henry's pick)" if BRIDGE_DIR.get(d) == t else ""
            dr.text((cx + 2, top), f"try {t.rsplit('_s', 1)[-1]}{pick}", fill=(200, 200, 160), font=font)
            cell = Image.new("RGBA", (LAND, LAND), (150, 125, 90, 255))
            cell.alpha_composite(s[min(k, len(s) - 1)])
            f.paste(cell.crop(BOX).resize((cw, ch), Image.NEAREST).convert("RGB"), (cx, top + 22))
        frames.append(f)
    path = HERE / "previews" / f"beetle1_land_{d}_tries.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=100, loop=0)
    print(path, frames[0].size, len(frames), "frames")
    return path


def land_sheet(scale: int = 3, bridge: bool = True) -> Path:
    """Each drawn facing's frames in a row beside the rig's, then the standing picture."""
    dirs = [d for d in DIRS5 if (OUT / d / f"{FRAMES - 1}.png").exists()]
    font = ImageFont.truetype("arial.ttf", 18)
    x0, y0, x1, y1 = BOX
    cw, ch = (x1 - x0) * scale, (y1 - y0) * scale
    n = max(len(drawn(d, bridge)) for d in dirs) + 1
    out = Image.new("RGB", (cw * n, 34 + len(dirs) * (2 * ch + 24)), (30, 30, 30))
    dr = ImageDraw.Draw(out)
    done = (f"the rig's frames 1-{BRIDGE_FROM + 1} (facing south 1-{BRIDGE_FROM_AT['south'] + 1}), the bridge closing "
            "the wing cases, ") if bridge else "its 8 frames, "
    dr.text((8, 8), f"1x1 beetle landing, drawn by PixelLab: {done}then the standing picture; under each, the "
            "rig's frame. x3.", fill="white", font=font)
    for r, d in enumerate(dirs):
        y = 34 + r * (2 * ch + 24)
        dr.text((8, y), d, fill="yellow", font=font)
        offs = ends(d)
        for k, im in enumerate(drawn(d, bridge) + [ground_picture(d)]):
            cell = Image.new("RGBA", (LAND, LAND), (150, 125, 90, 255))
            cell.alpha_composite(im)
            out.paste(cell.crop(BOX).resize((cw, ch), Image.NEAREST).convert("RGB"), (k * cw, y + 22))
            if k <= (bridge_from(d) if bridge and len(drawn(d, bridge)) != FRAMES else FRAMES - 1):  # the rig's own
                rk = draw(faint(im, 0.5), d, keypoints(d, k, offs), scale, BOX)
                out.paste(rk.convert("RGB"), (k * cw, y + 22 + ch))
    path = HERE / "previews" / f"beetle1_land_rig{'' if bridge else '_nobridge'}.png"
    out.save(path)
    print(path, out.size)
    return path


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "rig":
        rig_sheet()
        rig_gif()
    elif cmd == "ends":
        ends_sheet()
    elif cmd == "draw":
        draw_landing(sys.argv[2:] or ["south-east"])
    elif cmd == "bridge":
        args = sys.argv[2:] or ["south-east"]
        seeds = [int(a) for a in args if a.isdigit()]
        dirs = [a for a in args if not a.isdigit()]
        for s in seeds or [None]:
            draw_bridge(dirs, s)
    elif cmd == "gifs":
        bridged = "nobridge" not in sys.argv[2:]
        land_sheet(bridge=bridged)
        land_gif(bridge=bridged)
        land_gif(takeoff=True, bridge=bridged)
    elif cmd == "tries":
        tries_gif(*(sys.argv[2:3] or ["south"]))
    else:
        print(__doc__)
