#!/usr/bin/env python3
"""The 2x2 beetle's landing, from its rig: the flying picture to the standing one in 8 frames.

Henry, 2026-12-06: "create a full set of flying facings we're happy with, then do a rigged landing
(takeoff is just reverse landing)", and on the flying set, "beetle2_fly6_stance passes".

The walk's rig (rig_beetle2.py) gains the wing cases and wings as joints, base and tip, each
side: PixelLab's skeleton call takes custom joints, "wings, tails, weapons, extra legs". The
landing is posed once in 3D: it drops from the hover, its legs reach down and plant, the body
dips and settles, and the wings fold in under the wing cases as they close down over its back.
Each end is pinned to its picture, as the walk's rest pose is: the first frame to the flying
picture's joints, read off by eye (PIN_FLY), the last to the standing picture's (rig_beetle2's
PIN). Between them each part's offset from the rig blends with its own motion.

    python land_beetle2.py rig           # previews/beetle2_rig_land.png and .gif: the stick figures
    python land_beetle2.py draw DIR..    # PixelLab draws the 8 frames per facing (3 generations each)
    python land_beetle2.py bridge DIR..  # PixMiniMax closes the wing cases onto the standing picture (1 each)
    python land_beetle2.py gifs          # previews/beetle2_land_rig.png, beetle2_land_rig.gif and
                                        # beetle2_takeoff_rig.gif: the drawn landing and take-off

The flying pictures are raw/pixellab/beetle2/stance_fly6 (beetle2.py stance_fly6), 128 px square;
the standing ones raw/pixellab/beetle2/stance, 80 px. Both go on one LAND px canvas, the flier
above the spot it lands on. The west side is the east side mirrored.
"""
from __future__ import annotations

import json
import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

import rig3d as R
import rig_beetle2 as RB

HERE = Path(__file__).resolve().parent
FLY = HERE / "raw" / "pixellab" / "beetle2" / "stance_fly6"
OUT = HERE / "raw" / "pixellab" / "beetle2" / "land"
FLY_CANVAS = 128
LAND = 160  # the landing's canvas: the 128 px flier, and the standing beetle below it
FLY_AT = (16, 4)  # where the flying picture's canvas sits on it
FRAMES = 8
DIRS5 = ("south", "south-east", "east", "north-east", "north")

# How high it hovers, in the rig's px: the body's middle this far above where it stands. Its
# hanging feet then clear the ground by about the height of a standing leg (Claude's choice).
HOVER = 22.0

# The wing cases and wings, each a base and a tip, in the body's frame (u forward, v to the
# beetle's left, h up), standing and flying. Standing, the cases lie closed along the back from a
# hinge beside the neck plate, and the wings lie folded under them. Flying, held like a ladybug:
# the cases lifted high, tilted up and forward and apart; the wings spread out to the sides, each
# about as long as the body. Claude's numbers, shaped to the pictures; the pins take the rest.
WING_PARTS = ("case", "wing")
# The walk's shell_top, the closed dome's top, is left out: with the cases lifted it pointed into the
# air above the flier (Henry: "what's the red thing sticking out btw?"). The cases' joints are the shell.
CLOSED = {"case_base": (9.0, 5.0, 34.0), "case_tip": (-22.0, 6.0, 26.0),
          "wing_base": (7.0, 4.0, 30.0), "wing_tip": (-18.0, 4.0, 27.0)}
OPEN = {"case_base": (9.0, 6.0, 35.0), "case_tip": (-8.0, 18.0, 52.0),
        "wing_base": (5.0, 9.0, 32.0), "wing_tip": (-6.0, 44.0, 30.0)}

# The landing, frame by frame (0 is the flying picture, 7 the standing one):
ALT = [1.0, 0.82, 0.58, 0.32, 0.1, 0.0, 0.0, 0.0]  # of HOVER: how high the body is
DIP = [0.0, 0.0, 0.0, 0.0, 0.0, 1.6, 0.6, 0.0]  # px the body sinks below standing as the legs take it
REACH = [0.0, 0.2, 0.5, 0.85, 1.0, 1.0, 1.0, 1.0]  # the legs, hanging (0) to standing on the ground (1)
SPREAD = [1.0, 1.0, 1.0, 0.95, 0.8, 0.45, 0.15, 0.0]  # the wings, folded (0) to spread (1)
LIFTED = [1.0, 1.0, 1.0, 1.0, 0.9, 0.6, 0.25, 0.0]  # the wing cases, closed (0) to lifted (1)
BEAT = [0.0, 7.0, -6.0, 5.0, 0.0, 0.0, 0.0, 0.0]  # px the wing tips swing up (+) or down: a few strokes down

# Hanging, a leg's foot sits this far in under the body and back, and this far below its hip.
HANG_IN = 0.75
HANG_BACK = 3.0
HANG_DROP = 11.0

# Joints read off each flying picture by eye, on its 128 px canvas at 7x on a grid (Claude's
# reads). The near side faces the camera: the beetle's right facing east to south, both sides
# facing south and north. Far legs the picture hides are left out, and tucked inside the outline.
PIN_FLY = {
    "east": {
        "head": (92, 64), "horn": (94, 57), "horn_tip": (105, 42.5), "jaw": (94, 69.5), "chest": (82.5, 57.5),
        "case_right_base": (74, 55), "case_right_tip": (32, 66), "case_left_base": (73, 45), "case_left_tip": (38, 45.5),
        "wing_right_base": (60, 69), "wing_right_tip": (57.5, 103), "wing_left_base": (66, 41),
        "wing_left_tip": (62.5, 21.5),
        "front_right_hip": (76, 71.5), "front_right_knee": (80, 79), "front_right_foot": (86, 86),
        "mid_right_hip": (67.5, 73), "mid_right_knee": (69, 80.5), "mid_right_foot": (69, 89.5),
        "hind_right_hip": (49, 71.5), "hind_right_knee": (46, 79), "hind_right_foot": (45.5, 89.5),
    },
    "south-east": {
        "head": (81.5, 75), "horn": (88, 69.5), "horn_tip": (93.5, 61), "jaw": (82, 81), "chest": (73.5, 66.5),
        "case_right_base": (65, 61), "case_right_tip": (38, 45), "case_left_base": (72, 56.5),
        "case_left_tip": (64.5, 33.5),
        "wing_right_base": (52, 66.5), "wing_right_tip": (16, 83.5), "wing_left_base": (86.5, 52),
        "wing_left_tip": (112, 34),
        "front_right_hip": (64.5, 75), "front_right_knee": (62.5, 83.5), "front_right_foot": (64.5, 93.5),
        "mid_right_hip": (53.5, 73.5), "mid_right_knee": (50, 79.5), "mid_right_foot": (49.5, 86.5),
        "hind_right_hip": (45, 72), "hind_right_knee": (42, 75), "hind_right_foot": (40, 79.5),
    },
    "south": {
        # The horn points at the camera: its tip shows above the face, on the neck plate.
        "head": (64.5, 81), "horn": (64, 76), "horn_tip": (64, 67.5), "jaw": (64.5, 84.5), "chest": (64.5, 66.5),
        "rump": (64, 43),
        "case_right_base": (53, 59.5), "case_right_tip": (48.5, 34.5), "case_left_base": (75.5, 59.5),
        "case_left_tip": (78.5, 34.5),
        "wing_right_base": (43, 56.5), "wing_right_tip": (5, 57.5), "wing_left_base": (85.5, 56.5),
        "wing_left_tip": (123.5, 57.5),
        "front_right_hip": (54, 76.5), "front_right_knee": (50.5, 81), "front_right_foot": (49.5, 88.5),
        "front_left_hip": (74.5, 76.5), "front_left_knee": (78, 81), "front_left_foot": (78.5, 88.5),
        "mid_right_hip": (47, 71), "mid_right_knee": (42, 73.5), "mid_right_foot": (40, 78.5),
        "mid_left_hip": (81.5, 71), "mid_left_knee": (86.5, 73.5), "mid_left_foot": (88.5, 78.5),
        "hind_right_hip": (45.5, 62.5), "hind_right_knee": (41, 64), "hind_right_foot": (38.5, 66.5),
        "hind_left_hip": (83, 62.5), "hind_left_knee": (87.5, 64), "hind_left_foot": (90, 66.5),
    },
    "north-east": {
        "head": (87, 45), "horn": (85.5, 40.5), "horn_tip": (91, 24.5), "chest": (76.5, 44.5), "rump": (41.5, 81.5),
        "case_left_base": (66.5, 45), "case_left_tip": (35, 61.5), "case_right_base": (79, 53),
        "case_right_tip": (55, 73.5),
        "wing_left_base": (46.5, 43), "wing_left_tip": (17.5, 38.5), "wing_right_base": (75, 67),
        "wing_right_tip": (102.5, 90.5),
        "front_right_hip": (72, 74.5), "front_right_knee": (76.5, 78.5), "front_right_foot": (77.5, 85.5),
        "mid_right_hip": (63.5, 77), "mid_right_knee": (65, 83), "mid_right_foot": (66.5, 93.5),
        # The far hind leg sticks out behind the abdomen, upper left, as on the standing picture.
        "hind_left_hip": (42, 66), "hind_left_knee": (37.5, 69), "hind_left_foot": (35.5, 73.5),
    },
    "north": {
        # Facing away: the horn rises above the neck plate; the abdomen's point is nearest.
        "head": (64, 36), "horn": (64, 33.5), "horn_tip": (64, 18.5), "chest": (64, 40), "rump": (64, 87.5),
        "case_left_base": (55.5, 46.5), "case_left_tip": (53, 70.5), "case_right_base": (73, 46.5),
        "case_right_tip": (75.5, 70.5),
        "wing_left_base": (43, 56.5), "wing_left_tip": (6.5, 66.5), "wing_right_base": (85.5, 56.5),
        "wing_right_tip": (121.5, 66.5),
        "hind_left_hip": (48.5, 74), "hind_left_knee": (43, 79), "hind_left_foot": (40, 86.5),
        "hind_right_hip": (80, 74), "hind_right_knee": (85, 79), "hind_right_foot": (88, 86.5),
        "mid_left_hip": (45, 69), "mid_left_knee": (41.5, 71.5), "mid_left_foot": (38.5, 74),
        "mid_right_hip": (83.5, 69), "mid_right_knee": (87, 71.5), "mid_right_foot": (90, 74),
    },
}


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
                out[f"{part}_{side}_{end}"] = ("body" if end == "base" else f"{part}_{side}_base", u, v, h)
    return out


def land_skeleton(k: int | None = None) -> dict:
    """The beetle in 3D at landing frame k: None or 7 standing, 0 hovering."""
    j = dict(RB.skeleton())
    if k is None:
        k = FRAMES - 1
    lift = HOVER * ALT[k] - DIP[k]
    reach = REACH[k]
    out = {}
    for name, (parent, u, v, h) in j.items():
        tail = name.rsplit("_", 1)[-1]
        if tail in R.LEG_JOINTS:
            leg = name.rsplit("_", 1)[0]
            hip_u, hip_v, hip_h = j[f"{leg}_hip"][1:]
            if tail == "hip":
                out[name] = (parent, u, v, h + lift)
                continue
            # Hanging: in under the body, back, and HANG_DROP below the hip; standing: on the ground.
            if tail == "foot":
                hu, hv, hh = u - HANG_BACK, v * HANG_IN, hip_h + lift - HANG_DROP
            else:
                hu, hv, hh = u - HANG_BACK / 2, v * (1 + HANG_IN) / 2, hip_h + lift - HANG_DROP / 2
            # Standing: the foot on the ground, the knee halfway up to a lifted (or dipped) hip.
            su, sv, sh = u, v, (0.0 if tail == "foot" else h + 0.5 * lift)
            out[name] = (parent, hu + (su - hu) * reach, hv + (sv - hv) * reach, hh + (sh - hh) * reach)
        else:
            out[name] = (parent, u, v, h + lift)
    out.update(wings3d(LIFTED[k], SPREAD[k], BEAT[k], lift))
    out.pop("shell_top")
    return out


def all_joints() -> dict:
    """The walk's skeleton with the wings, closed: the rig's joints, parents first."""
    j = dict(RB.skeleton())
    j.update(wings3d(0.0, 0.0))
    j.pop("shell_top")
    return j


def side_of(name: str, legs: dict[str, str]) -> str:
    """A wing case or wing is on its middle leg's side (mid facing north or south)."""
    parts = name.split("_")
    if parts[0] in WING_PARTS:
        return legs[f"mid_{parts[1]}"]
    return _side_of(name, legs)


_side_of = R.side_of
R.side_of = side_of


def rig(d: str) -> list[dict]:
    legs = R.leg_sides(d)
    return [{"name": n, "parent": p, "side": side_of(n, legs)} for n, (p, *_r) in all_joints().items()]


def ground_at(d: str) -> tuple[float, float]:
    """Where the 80 px standing canvas sits on the landing canvas: its neck plate straight
    under the flier's, HOVER lower."""
    rest = RB.rest2d(d)
    fly = fly2d_raw(d)
    c = R.camera(d)
    drop = c["s"] * HOVER * math.cos(math.radians(c["elev"]))
    return fly["chest"][0] - rest["chest"][0], fly["chest"][1] + drop - rest["chest"][1]


def cam_land(d: str) -> dict:
    """The facing's camera, moved onto the landing canvas with the standing picture."""
    c = dict(R.camera(d))
    gx, gy = ground_at(d)
    c["cx"] += gx
    c["cy"] += gy
    return c


def fly_pins(d: str) -> dict[str, tuple[float, float]]:
    """The flying picture's pins on its own 128 px canvas; the west side's mirrored."""
    if d in R.MIRROR:
        return {R._swap(n): (FLY_CANVAS - x, y) for n, (x, y) in fly_pins(R.MIRROR[d]).items()}
    return {n: (float(x), float(y)) for n, (x, y) in PIN_FLY[d].items()}


def fly2d_raw(d: str) -> dict[str, tuple[float, float]]:
    return {n: (x + FLY_AT[0], y + FLY_AT[1]) for n, (x, y) in fly_pins(d).items()}


def fly_picture(d: str) -> Image.Image:
    src = R.MIRROR.get(d, d)
    im = Image.open(FLY / f"{src}.png").convert("RGBA")
    if d in R.MIRROR:
        im = im.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
    out = Image.new("RGBA", (LAND, LAND), (0, 0, 0, 0))
    out.alpha_composite(im, FLY_AT)
    return out


def ground_picture(d: str) -> Image.Image:
    src = R.MIRROR.get(d, d)
    im = Image.open(R.STANCE / f"{src}.png").convert("RGBA")
    if d in R.MIRROR:
        im = im.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
    out = Image.new("RGBA", (LAND, LAND), (0, 0, 0, 0))
    gx, gy = ground_at(d)
    out.alpha_composite(im, (round(gx), round(gy)))
    return out


def _pinned(proj: dict, pins: dict) -> dict[str, tuple[float, float]]:
    """rig3d.py's rest2d rule: a pinned joint where it's pinned; any other moved with its leg's
    pinned joints, or its part's, or else the body's."""
    def mean_off(names):
        offs = [(pins[n][0] - proj[n][0], pins[n][1] - proj[n][1]) for n in names if n in pins]
        return (sum(o[0] for o in offs) / len(offs), sum(o[1] for o in offs) / len(offs)) if offs else None

    body_off = mean_off([n for n in proj if n.split("_")[0] not in (*WING_PARTS, *R.LEGS)]) or (0.0, 0.0)
    out = {}
    for n, p in proj.items():
        if n in pins:
            out[n] = pins[n]
            continue
        group = "_".join(n.split("_")[:2]) if n.split("_")[0] in (*WING_PARTS, *R.LEGS) else None
        off = (mean_off([m for m in proj if m.startswith(group + "_")]) if group else None) or body_off
        out[n] = (p[0] + off[0], p[1] + off[1])
    return out


def _tuck(d: str, pts: dict, hidden: set[str], im: Image.Image) -> dict:
    """Each hidden leg's knee and foot moved toward the body's middle until just inside the
    picture's outline, so PixelLab draws no leg there."""
    a = im.getchannel("A").point(lambda v: 255 if v > 0 else 0).filter(ImageFilter.MinFilter(3))
    box = a.getbbox()
    mx, my = (box[0] + box[2]) / 2, (box[1] + box[3]) / 2

    def inside(x, y):
        return 0 <= x < LAND and 0 <= y < LAND and a.getpixel((int(x), int(y))) > 0

    for leg in hidden:
        for j in ("knee", "foot", "hip"):
            x, y = pts[f"{leg}_{j}"]
            n = math.hypot(mx - x, my - y) or 1.0
            for step in range(0, 200):
                px, py = x + (mx - x) * step / (2 * n), y + (my - y) * step / (2 * n)
                if inside(px, py):
                    break
            pts[f"{leg}_{j}"] = (px, py)
    return pts


def ends(d: str) -> tuple[dict, dict]:
    """Each joint's offset from the rig on the landing canvas, at the flying end and the standing
    end: pinned joint minus projected joint."""
    cam = cam_land(d)
    p0 = {n: (x, y) for n, (x, y, _) in R.project(d, land_skeleton(0), cam).items()}
    p7 = {n: (x, y) for n, (x, y, _) in R.project(d, land_skeleton(FRAMES - 1), cam).items()}
    fly = _pinned(p0, fly2d_raw(d))
    legs_shown = {"_".join(n.split("_")[:2]) for n in fly_pins(d) if n.split("_")[0] in R.LEGS}
    hidden = {f"{p}_{s}" for p in R.LEGS for s in ("left", "right")} - legs_shown
    fly = _tuck(d, fly, hidden, fly_picture(d))
    gx, gy = ground_at(d)
    rest = RB.rest2d(d)
    ground = _pinned(p7, {n: (x + gx, y + gy) for n, (x, y) in rest.items()})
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
    if head in R.LEGS:
        return REACH[k]
    return 1 - ALT[k]


def frame2d(d: str, k: int, offs: tuple[dict, dict] | None = None) -> dict[str, tuple[float, float, float]]:
    off0, off7 = offs or ends(d)
    pts = R.project(d, land_skeleton(k), cam_land(d))
    out = {}
    for n, (x, y, z) in pts.items():
        w = blend_of(n, k)
        ox = off0[n][0] + (off7[n][0] - off0[n][0]) * w
        oy = off0[n][1] + (off7[n][1] - off0[n][1]) * w
        out[n] = (x + ox, y + oy, z)
    return out


def keypoints(d: str, k: int, offs: tuple[dict, dict] | None = None) -> list[dict]:
    """rig3d.py's keypoints on the landing canvas: draw order by side, depth across the ground."""
    pts = frame2d(d, k, offs)
    g = R.ground_near(d, land_skeleton(k))
    legs = R.leg_sides(d)
    z_of = {"near": 2, "mid": 1, "far": 0}
    return [{"x": round(min(max(x / LAND, 0), 1), 4), "y": round(min(max(y / LAND, 0), 1), 4), "label": n,
             "z_index": z_of[side_of(n, legs)], "depth": round(min(max(128 + 2.0 * g[n], 0), 255), 1)}
            for n, (x, y, _) in pts.items()]


def draw(im: Image.Image | None, d: str, kps: list[dict], scale: int = 3) -> Image.Image:
    """rig3d.py's stick figure on the landing canvas, the wing cases orange and the wings violet."""
    bg = Image.new("RGBA", (LAND * scale, LAND * scale), (150, 125, 90, 255))
    if im is not None:
        bg.alpha_composite(im.resize(bg.size, Image.NEAREST))
    dr = ImageDraw.Draw(bg)
    at = {k["label"]: (k["x"] * LAND * scale, k["y"] * LAND * scale, k["z_index"]) for k in kps}
    legs = R.leg_sides(d)

    def colour(name: str, dot: bool) -> tuple:
        head = name.split("_")[0]
        if head == "case":
            return (255, 150, 30) if not dot else (255, 200, 120)
        if head == "wing":
            return (190, 80, 255) if not dot else (230, 180, 255)
        if head in R.LEGS:
            return {"near": (30, 140, 255), "mid": (235, 235, 235), "far": (40, 200, 60)}[side_of(name, legs)]
        return (255, 220, 0) if dot else (230, 40, 40)

    joints = rig(d)
    for z in (0, 1, 2):
        for jn in joints:
            if jn["parent"] and at[jn["name"]][2] == z:
                (x0, y0, _), (x1, y1, _) = at[jn["parent"]], at[jn["name"]]
                dr.line([(x0, y0), (x1, y1)], fill=colour(jn["name"], False), width=3)
        for name, (x, y, zz) in at.items():
            if zz == z:
                r = 3 + zz
                dr.ellipse((x - r, y - r, x + r, y + r), fill=colour(name, True), outline=(0, 0, 0))
    return bg


LEGEND = ("Blue: near legs. Green: far. White: beside the body. Orange: wing cases. Violet: wings. "
          "Red/yellow: body, head, horn.")


def faint(im: Image.Image, a: float = 0.45) -> Image.Image:
    im = im.copy()
    im.putalpha(im.getchannel("A").point(lambda v: int(v * a)))
    return im


def rig_sheet(scale: int = 2) -> Path:
    """The stick figures, still: the first frame over the flying picture and the last over the
    standing one, then every frame's over both, faint, for each of the five facings drawn."""
    font = ImageFont.truetype("arial.ttf", 20)
    rows = []
    for d in DIRS5:
        offs = ends(d)
        both = faint(fly_picture(d), 0.3)
        both.alpha_composite(faint(ground_picture(d), 0.4))
        row = [draw(fly_picture(d), d, keypoints(d, 0, offs), scale)]
        row += [draw(both, d, keypoints(d, k, offs), scale) for k in range(1, FRAMES - 1)]
        row += [draw(ground_picture(d), d, keypoints(d, FRAMES - 1, offs), scale)]
        rows.append(row)
    w, h = rows[0][0].size
    top = 64
    out = Image.new("RGBA", (w * FRAMES, top + h * len(rows)), (30, 30, 30, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 8), "2x2 beetle landing, the rig: frame 1 pinned to the flying picture, frame 8 to the standing "
            "one, 2-7 between (both pictures faint).", fill="white", font=font)
    dr.text((10, 34), LEGEND, fill="white", font=font)
    for i, row in enumerate(rows):
        for k, im in enumerate(row):
            out.alpha_composite(im, (k * w, top + i * h))
        dr.text((8, top + i * h + 4), DIRS5[i], fill="yellow", font=font)
    path = HERE / "previews" / "beetle2_rig_land.png"
    out.save(path)
    print(path, out.size)
    return path


def rig_gif(scale: int = 2) -> Path:
    """The stick figures moving, all five facings: over the flying picture until it touches down,
    then the standing one, both faint; each landing holds a moment at each end."""
    font = ImageFont.truetype("arial.ttf", 16)
    offs = {d: ends(d) for d in DIRS5}
    frames = []
    order = [0] * 3 + list(range(FRAMES)) + [FRAMES - 1] * 3
    for k in order:
        cells = []
        for d in DIRS5:
            im = faint(fly_picture(d) if k < 4 else ground_picture(d), 0.4)
            cells.append(draw(im, d, keypoints(d, k, offs[d]), scale))
        w, h = cells[0].size
        f = Image.new("RGBA", (w * len(cells), h + 28), (30, 30, 30, 255))
        dr = ImageDraw.Draw(f)
        dr.text((8, 6), f"2x2 beetle landing, the rig, frame {k + 1} of {FRAMES}.  " + LEGEND, fill="white", font=font)
        for i, c in enumerate(cells):
            f.alpha_composite(c, (i * w, 28))
            dr.text((i * w + 6, 32), DIRS5[i], fill="yellow", font=font)
        frames.append(f.convert("RGB"))
    path = HERE / "previews" / "beetle2_rig_land.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=160, loop=0)
    print(path, frames[0].size)
    return path


# What the text names may appear (design/rigging.md): it names only what's in the picture.
DESC = ("a stocky beetle-like beast with two smooth bone-white wing cases with a blue stripe and small violet "
        "crystals along them, pale lilac wings, a bone-white shield plate over its neck, a small head with one long "
        "straight horn like a unicorn's, and six thick stubby bone-white legs")
ACTION = ("lands: it flies down from the air to the ground below, its six legs reaching down until all six feet "
          "stand on the ground, while its lilac wings fold away under its wing cases and the two wing cases close "
          "down over its back, and it settles standing; no dust, no other effects")


def draw_landing(directions: list[str]) -> None:
    """PixelLab's skeleton animation draws the landing's 8 frames per facing from the flying
    picture on the landing canvas: OUT/<facing>/<k>.png."""
    import pl
    from run_pl import to_img
    for d in directions:
        offs = ends(d)
        first = OUT / d / "first_frame.png"
        first.parent.mkdir(parents=True, exist_ok=True)
        fly_picture(d).save(first)
        body = {"description": DESC, "action": ACTION, "direction": d, "view": "high top-down",
                "first_frame": pl.b64(first), "first_frame_keypoints": keypoints(d, 0, offs), "rig": rig(d),
                "keypoints": [keypoints(d, k, offs) for k in range(FRAMES)], "template_id": "mannequin", "seed": 1,
                "no_background": True}
        (OUT / d / "request.json").write_text(json.dumps({k: v for k, v in body.items() if k != "first_frame"},
                                                         indent=1))
        r = pl.post("/animate-with-skeleton-v3", body, estimate=3, tag=f"beetle2_land_{d}")
        j = pl.wait(r["background_job_id"])
        for i, x in enumerate(j["last_response"]["images"]):
            to_img(x).save(OUT / d / f"{i}.png")
        print("drew landing", d, len(j["last_response"]["images"]), "frames, usage", j.get("usage"))
        print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


# The drawn landing's wing cases never quite close: S and N stay parted, the others half close,
# so the last frame jumped to the standing picture (Claude's read). The bridge: PixMiniMax draws
# from the drawn frame BRIDGE_FROM to the standing picture itself, BRIDGE_FRAMES frames, 1
# generation a facing; the landing is the drawn frames up to there, then the bridge's.
BRIDGE_FROM = 5
BRIDGE_FRAMES = 4
BRIDGE_POSE = ("standing on its six stubby legs on the ground, its two wing cases half open and parted, the last of "
               "its pale lilac wings folding away under them")
BRIDGE_TEXT = ("closes its wing cases: the two parted bone-white wing cases swing down and together until they meet "
               "in one line down the middle of its back, covering the folded lilac wings, while it stands still on "
               "its six legs; nothing else moves; no dust, no other effects")


def draw_bridge(directions: list[str]) -> None:
    """/animate-pixminimax from the drawn frame BRIDGE_FROM to the standing picture, on the landing
    canvas: OUT/<facing>/bridge/<k>.png, every image it returns (0 is the first frame)."""
    import time
    import pl
    from run_pl import to_img
    for d in directions:
        out = OUT / d / "bridge"
        out.mkdir(parents=True, exist_ok=True)
        last = out / "last_frame.png"
        ground_picture(d).save(last)
        body = {"first_frame": pl.b64(OUT / d / f"{BRIDGE_FROM}.png"), "last_frame": pl.b64(last),
                "description": BRIDGE_TEXT, "frame_count": BRIDGE_FRAMES, "no_background": True, "direction": d,
                "view": "high top-down", "subject_description": DESC, "initial_pose": BRIDGE_POSE}
        for attempt in range(60):  # wait out a full queue
            try:
                r = pl.post("/animate-pixminimax", body, estimate=1, tag=f"beetle2_land_bridge_{d}")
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


DIRS8 = ("south", "south-east", "east", "north-east", "north", "north-west", "west", "south-west")


def drawn(d: str) -> list[Image.Image]:
    """The landing's frames facing d, on the landing canvas: the rig's drawn frames, and, once
    drawn, the bridge's in place of those after BRIDGE_FROM; the west side flipped."""
    src = R.MIRROR.get(d, d)
    ims = [Image.open(OUT / src / f"{k}.png").convert("RGBA") for k in range(FRAMES)]
    bridge = sorted((OUT / src / "bridge").glob("[0-9]*.png"), key=lambda p: int(p.stem))
    if bridge:
        ims = ims[:BRIDGE_FROM + 1] + [Image.open(p).convert("RGBA") for p in bridge[1:]]
    return [im.transpose(Image.Transpose.FLIP_LEFT_RIGHT) for im in ims] if d in R.MIRROR else ims


def land_gif(takeoff: bool = False, scale: int = 2) -> Path:
    """The drawn landing in eight facings, 4x2, at 10 fps: the flying picture held, the 8 frames, then
    the standing picture held, so any jump at either end shows. takeoff: the same played backwards."""
    dirs = [d for d in DIRS8 if (OUT / R.MIRROR.get(d, d) / f"{FRAMES - 1}.png").exists()]
    font = ImageFont.truetype("arial.ttf", 16)
    seqs = {}
    for d in dirs:
        seq = [fly_picture(d)] * 5 + drawn(d) + [ground_picture(d)] * 8
        seqs[d] = seq[::-1] if takeoff else seq
    cols, top, pad = 4, 30, 6
    cw = ch = LAND * scale
    rows = -(-len(dirs) // cols)
    frames = []
    for t in range(len(seqs[dirs[0]])):
        f = Image.new("RGB", (cols * (cw + pad) + pad, top + rows * (ch + 22 + pad)), (30, 30, 30))
        dr = ImageDraw.Draw(f)
        what = "take-off: the landing played backwards" if takeoff else "landing"
        dr.text((pad, 6), f"2x2 beetle, {what}, drawn by PixelLab from the rig. x{scale}, 10 fps; the west side "
                "flipped from the east.", fill=(240, 240, 240), font=font)
        for i, d in enumerate(dirs):
            x0, y0 = pad + (i % cols) * (cw + pad), top + (i // cols) * (ch + 22 + pad)
            dr.text((x0 + 2, y0), d, fill=(200, 200, 160), font=font)
            cell = Image.new("RGBA", (LAND, LAND), (150, 125, 90, 255))
            cell.alpha_composite(seqs[d][t])
            f.paste(cell.resize((cw, ch), Image.NEAREST).convert("RGB"), (x0, y0 + 22))
        frames.append(f)
    path = HERE / "previews" / ("beetle2_takeoff_rig.gif" if takeoff else "beetle2_land_rig.gif")
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=100, loop=0)
    print(path, frames[0].size, len(frames), "frames")
    return path


def land_sheet(scale: int = 2) -> Path:
    """Each drawn facing's 8 frames in a row, then the standing picture, x2."""
    dirs = [d for d in DIRS5 if (OUT / d / f"{FRAMES - 1}.png").exists()]
    font = ImageFont.truetype("arial.ttf", 18)
    cw = LAND * scale
    n = max(len(drawn(d)) for d in dirs) + 1
    out = Image.new("RGB", (cw * n, 34 + len(dirs) * (cw + 24)), (30, 30, 30))
    dr = ImageDraw.Draw(out)
    dr.text((8, 8), f"2x2 beetle landing, drawn by PixelLab: the rig's frames 1-{BRIDGE_FROM + 1}, the bridge closing the wing cases, "
            "then the standing picture. x2.",
            fill="white", font=font)
    for r, d in enumerate(dirs):
        y = 34 + r * (cw + 24)
        dr.text((8, y), d, fill="yellow", font=font)
        for k, im in enumerate(drawn(d) + [ground_picture(d)]):
            cell = Image.new("RGBA", (LAND, LAND), (150, 125, 90, 255))
            cell.alpha_composite(im)
            out.paste(cell.resize((cw, cw), Image.NEAREST).convert("RGB"), (k * cw, y + 22))
    path = HERE / "previews" / "beetle2_land_rig.png"
    out.save(path)
    print(path, out.size)
    return path

if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "rig":
        rig_sheet()
        rig_gif()
    elif cmd == "draw":
        draw_landing(sys.argv[2:] or ["south-east"])
    elif cmd == "bridge":
        draw_bridge(sys.argv[2:] or ["south-east"])
    elif cmd == "gifs":
        land_sheet()
        land_gif()
        land_gif(takeoff=True)
    else:
        print(__doc__)
