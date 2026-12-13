#!/usr/bin/env python3
"""The 4x4 sauropod's walk from a rig (design/rigging.md), in the pterosaur's way (rig_pterosaur.py): every joint
pinned on each standing picture, read off it by eye, and the gait written once in 3D, turned to each facing and added
to the pins.

Henry, of PixelLab's template walk (anim_sauropod.py): "it looks like a puppy running for a treat", "north and south
are better than the rest though"; of the plods from text: "no", then "Actually, I think we should try rigging it".

    python rig_sauropod.py rest            # previews/sauropod_rig_rest.png: the pins on each standing picture
    python rig_sauropod.py gait            # previews/sauropod_rig_gait.gif: the gait over each picture, 8 facings
    python rig_sauropod.py check           # Claude's measures of the rig: hidden joints, how far each part moves
    python rig_sauropod.py animate DIR..   # PixelLab's skeleton call: 8 walk frames a facing (3 generations each)
    python rig_sauropod.py drawn           # previews/sauropod_rig_walk.gif: the drawn walk, eight facings
    python rig_sauropod.py strip [DIR ..]  # previews/sauropod_rig_walk_frames.png: the drawn frames over the rig

The standing pictures are raw/pixellab/sauropod/stance (anim_sauropod.py stance), 128 px square; the west side is the
east side mirrored.
"""
from __future__ import annotations

import json
import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = Path(__file__).resolve().parent
STANCE = HERE / "raw" / "pixellab" / "sauropod" / "stance"
OUT = HERE / "raw" / "pixellab" / "sauropod" / "rig"
CANVAS = 128
# Henry, of the walk drawn from the rig in 8 frames: "I think it would look better with slightly bigger steps and a
# 16 frame walk. might help with the illusion of big size". The 8-frame draw is kept in raw/pixellab/sauropod/rig/f8.
FRAMES = 16
DIRS5 = ["south", "south-east", "east", "north-east", "north"]
DIRS8 = ["south", "south-east", "east", "north-east", "north", "north-west", "west", "south-west"]
MIRROR = {"west": "east", "north-west": "north-east", "south-west": "south-east"}

# The skeleton, parents first. The neck and the tail have joints of their own, so PixelLab sees them as neck and tail
# and not as legs, and each pod has one, so it hangs from the harness and rides the body (rigging.md: "Give every
# part that looks like a leg its own joints"). Each leg has its hip (where it meets the body on the picture), its
# knee (where it bends) and its foot.
LEGS = ("front_left", "front_right", "hind_left", "hind_right")
JOINTS = [("body", None), ("chest", "body"), ("pelvis", "body"), ("back", "body"),
          ("neck_base", "chest"), ("neck_mid", "neck_base"), ("head", "neck_mid"),
          ("tail_base", "pelvis"), ("tail_mid", "tail_base"), ("tail_end", "tail_mid"), ("tail_tip", "tail_end"),
          ("pod_left", "chest"), ("pod_right", "chest")]
for _l in LEGS:
    JOINTS += [(f"{_l}_hip", "chest" if _l.startswith("front") else "pelvis"), (f"{_l}_knee", f"{_l}_hip"),
               (f"{_l}_foot", f"{_l}_knee")]
NAMES = [n for n, _ in JOINTS]

# The pins (*Claude's read*, each picture enlarged 7 times on a grid, north's tail and hind legs 11 times). Left and
# right are the sauropod's own: facing south its left is the picture's right. A joint the picture hides is pinned
# inside the outline, behind what covers it (HIDDEN; rigging.md: hidden, not buried): facing east and north-east the
# far pod, facing south-east the far hind leg, behind the near pod, facing north the front legs, behind the rump,
# facing south the root of the tail, behind the body. Facing north the front feet are tucked 1 to 2 px further in
# for the longer 16-frame steps, which took them out below the rump in a frame or two (Claude's measure).
PINS = {
    "east": {"head": (108, 12), "neck_mid": (96, 32), "neck_base": (87, 59), "chest": (84, 72), "body": (62, 72),
             "back": (64, 47), "pelvis": (43, 69),
             "tail_base": (33, 62), "tail_mid": (16, 68), "tail_end": (6, 56), "tail_tip": (11, 42),
             "pod_right": (69, 79), "pod_left": (73, 71),
             "front_right_hip": (81, 90), "front_right_knee": (81, 97), "front_right_foot": (84, 103),
             "front_left_hip": (90, 78), "front_left_knee": (88, 88), "front_left_foot": (92, 95),
             "hind_right_hip": (47, 80), "hind_right_knee": (45, 89), "hind_right_foot": (44, 103),
             "hind_left_hip": (39, 78), "hind_left_knee": (36, 85), "hind_left_foot": (37, 89)},
    "south-east": {"head": (107, 8), "neck_mid": (94, 31), "neck_base": (87, 63), "chest": (83, 76),
                   "body": (66, 63), "back": (61, 43), "pelvis": (43, 63),
                   "tail_base": (36, 57), "tail_mid": (24, 57), "tail_end": (15, 50), "tail_tip": (29, 33),
                   "pod_right": (53, 76), "pod_left": (96, 69),
                   "front_right_hip": (68, 87), "front_right_knee": (69, 96), "front_right_foot": (70, 106),
                   "front_left_hip": (84, 81), "front_left_knee": (86, 91), "front_left_foot": (91, 100),
                   "hind_right_hip": (40, 80), "hind_right_knee": (38, 87), "hind_right_foot": (41, 95),
                   "hind_left_hip": (58, 76), "hind_left_knee": (60, 82), "hind_left_foot": (61, 87)},
    "south": {"head": (64, 9), "neck_mid": (64, 33), "neck_base": (64, 63), "chest": (64, 76), "body": (64, 66),
              "back": (64, 40), "pelvis": (64, 52),
              "tail_base": (66, 50), "tail_mid": (71, 42), "tail_end": (75, 35), "tail_tip": (81, 30),
              "pod_right": (39, 71), "pod_left": (90, 71),
              "front_right_hip": (52, 80), "front_right_knee": (51, 94), "front_right_foot": (50, 107),
              "front_left_hip": (74, 80), "front_left_knee": (76, 94), "front_left_foot": (78, 107),
              "hind_right_hip": (58, 83), "hind_right_knee": (58, 88.5), "hind_right_foot": (58.5, 94.5),
              "hind_left_hip": (70, 83), "hind_left_knee": (70, 88.5), "hind_left_foot": (70, 94.5)},
    "north-east": {"head": (100, 20), "neck_mid": (90, 38), "neck_base": (83, 57), "chest": (82, 68),
                   "body": (57, 71), "back": (60, 52), "pelvis": (43, 75),
                   "tail_base": (33, 72), "tail_mid": (21, 79), "tail_end": (6, 70), "tail_tip": (9, 55),
                   "pod_right": (84, 80), "pod_left": (76, 66),
                   "front_right_hip": (87, 90), "front_right_knee": (86, 95), "front_right_foot": (89, 100),
                   "front_left_hip": (71, 88), "front_left_knee": (73, 91), "front_left_foot": (74, 93),
                   "hind_right_hip": (56, 87), "hind_right_knee": (54, 100), "hind_right_foot": (58, 110),
                   "hind_left_hip": (40, 87), "hind_left_knee": (39, 95), "hind_left_foot": (41, 101)},
    "north": {"head": (64, 17), "neck_mid": (65, 30), "neck_base": (65, 47), "chest": (65, 51), "body": (65, 68),
              "back": (65, 58), "pelvis": (62, 78),
              "tail_base": (59, 72), "tail_mid": (53, 82), "tail_end": (47, 88), "tail_tip": (43, 79),
              "pod_left": (38, 69), "pod_right": (90, 69),
              "hind_left_hip": (48, 92), "hind_left_knee": (47, 99), "hind_left_foot": (47, 107),
              "hind_right_hip": (76, 84), "hind_right_knee": (76, 97), "hind_right_foot": (77, 107),
              "front_left_hip": (57, 74), "front_left_knee": (56, 82), "front_left_foot": (56, 87),
              "front_right_hip": (67, 72), "front_right_knee": (66, 79), "front_right_foot": (65, 84)},
}
assert all(set(p) == set(NAMES) for p in PINS.values())
HIDDEN = {"east": {"pod_left"}, "south-east": {"hind_left"}, "north-east": {"pod_left"},
          "north": {"front_left", "front_right"}, "south": {"tail_base"}}

# Which side of the body each part is drawn on, as the pictures draw it (*Claude's read*): near in front of the body,
# far behind it, mid beside it. On the diagonals and east its right side is toward the viewer. Facing south the
# front legs are in front and the hind legs behind, the tail beyond; facing north the other way round.
NEAR_SIDE = {"east": {"front_right": "near", "hind_right": "near", "front_left": "far", "hind_left": "far",
                      "pod_right": "near", "pod_left": "far"},
             "south-east": {"front_right": "near", "hind_right": "near", "front_left": "far", "hind_left": "far",
                            "pod_right": "near", "pod_left": "far"},
             "north-east": {"front_right": "near", "hind_right": "near", "front_left": "far", "hind_left": "far",
                            "pod_right": "near", "pod_left": "far"},
             "south": {"front_left": "near", "front_right": "near", "hind_left": "far", "hind_right": "far",
                       "tail": "far"},
             "north": {"hind_left": "near", "hind_right": "near", "front_left": "far", "front_right": "far",
                       "tail": "near", "neck": "far", "head": "far"}}


def _swap(n: str) -> str:
    return n.replace("left", "@").replace("right", "left").replace("@", "right")


def pins(d: str) -> dict[str, tuple[float, float]]:
    """The standing picture's pins facing d; the west side's are the east side's mirrored, left and right swapped."""
    if d in MIRROR:
        return {_swap(n): (CANVAS - x, y) for n, (x, y) in pins(MIRROR[d]).items()}
    return {n: (float(x), float(y)) for n, (x, y) in PINS[d].items()}


def side(d: str, n: str) -> str:
    s = dict(NEAR_SIDE[MIRROR.get(d, d)])
    if d in MIRROR:
        s = {_swap(k): v for k, v in s.items()}
    for part, v in s.items():
        if n == part or n.startswith(part + "_"):
            return v
    return "mid"


# A rough body in 3D (px; forward, to its left, up from the ground), read off the east picture: the near feet 40 px
# apart, the hips 22 px up, the back 55. Only the moves and the depth PixelLab is told come from it; the rest pose
# is the pins (rigging.md: pin the rest pose to the picture).
SK3D = {"body": (0, 0, 40), "chest": (17, 0, 40), "pelvis": (-18, 0, 42), "back": (0, 0, 56),
        "neck_base": (24, 0, 48), "neck_mid": (33, 0, 74), "head": (44, 0, 100),
        "tail_base": (-30, 0, 44), "tail_mid": (-46, 0, 36), "tail_end": (-58, 0, 44), "tail_tip": (-54, 0, 58),
        "pod_left": (8, 14, 28), "pod_right": (8, -14, 28)}
for _l in LEGS:
    _u, _v = (19.0 if _l.startswith("front") else -20.0), (9.0 if _l.endswith("left") else -9.0)
    SK3D.update({f"{_l}_hip": (_u, _v, 24), f"{_l}_knee": (_u, _v, 12), f"{_l}_foot": (_u, _v, 0)})
# The camera: each facing turned to its own heading, looking down at ELEV degrees (rig_pterosaur.py's).
YAW = {"east": 0, "north-east": 45, "north": 90, "south-east": -45, "south": -90,
       "west": 180, "north-west": 135, "south-west": -135}
ELEV = 35.0


def project(d: str, v: tuple[float, float, float]) -> tuple[float, float, float]:
    """A 3D offset (forward, left, up) facing d as it moves on the picture (dx, dy), and how much nearer the viewer."""
    a, e = math.radians(YAW[d]), math.radians(ELEV)
    u, l, h = v
    x, y = u * math.cos(a) - l * math.sin(a), u * math.sin(a) + l * math.cos(a)
    return x, -y * math.sin(e) - h * math.cos(e), -y * math.cos(e) + h * math.sin(e)


# The gait (*Claude's choice*): a slow lateral-sequence walk, as elephants walk and sauropods' trackways show: left
# hind, left front, right hind, right front, each a quarter of the cycle after the one before. Each foot is off the
# ground for a quarter of the cycle, so three stand at every moment and one steps; the frames fall in the middle of
# each eighth, so every foot shows lifted in two frames. The feet lift only LIFT px and the legs stay nearly straight
# (a pillar's step, not the template's high horse-like reach): each knee bends a little in its swing, the front one
# back and the hind one forward. The body rides the gait gently: it sinks BOB px at each pair of touchdowns, sways
# SWAY px toward the side whose feet both stand and rolls that way; the neck and head sway with it a little later and
# a little more, the tail the other way. The neck, head and tail don't roll with the body: rolled about the hips,
# the head 76 px above them swung 4 px across, and facing east that showed as a 4 px nod (Claude's measure). No surge
# along the body (rigging.md: "Forward-back motion doesn't").
ORDER = {"hind_left": 0.0, "front_left": 0.25, "hind_right": 0.5, "front_right": 0.75}
SWING = 0.25
# The steps a third longer for Henry's "slightly bigger steps" (Claude's numbers): REACH 6 to 8, so each foot swings
# 16 px, and LIFT 4 to 4.5, so the longer swing still clears the ground.
REACH = 8.0  # px a foot stands ahead of its hip as it touches down, and behind it as it lifts
LIFT = 4.5
KNEE_BEND = 2.0
BOB = 1.0
SWAY = 1.2
ROLL = math.radians(3.0)
ROLL_AXIS = 24.0  # the hips' height
NECK_SWAY = {"neck_base": 1.0, "neck_mid": 1.4, "head": 1.8}  # times the body's sway, a frame later
TAIL_SWAY = {"tail_base": 0.5, "tail_mid": -0.6, "tail_end": -1.2, "tail_tip": -1.4}


def phase(k: int) -> float:
    return (k + 0.5) / FRAMES  # mid-frame: with 16 frames each foot shows lifted in four


def foot(leg: str, ph: float) -> tuple[float, float]:
    """The foot's place along the body from under its hip, and its lift, at this phase."""
    p = (ph - ORDER[leg]) % 1.0
    if p < SWING:
        s = p / SWING
        return REACH * (-1 + 2 * s), LIFT * math.sin(math.pi * s)
    s = (p - SWING) / (1 - SWING)
    return REACH * (1 - 2 * s), 0.0


def moves3d(k: int) -> dict[str, tuple[float, float, float]]:
    """Each joint's move in 3D from the standing pose in frame k."""
    ph = phase(k)
    sway = -SWAY * math.sin(2 * math.pi * ph)  # left feet step in the first half: the body leans right
    late = -SWAY * math.sin(2 * math.pi * (ph - 1 / FRAMES))
    roll = -ROLL * math.sin(2 * math.pi * ph)
    bob = -BOB * math.cos(4 * math.pi * ph)
    out = {}
    for n in NAMES:
        u, v, h = SK3D[n]
        du, dv, dh = 0.0, 0.0, 0.0
        leg = next((l for l in LEGS if n.startswith(l)), None)
        w = 1.0 if leg is None or n.endswith("_hip") else 0.5 if n.endswith("_knee") else 0.0
        if leg:
            fu, lift = foot(leg, ph)
            if n.endswith("_foot"):
                du, dh = fu, lift
            elif n.endswith("_knee"):
                bend = KNEE_BEND * lift / LIFT * (-1 if leg.startswith("front") else 1)
                du, dh = fu / 2 + bend, lift / 2
        if n in NECK_SWAY:
            dv += NECK_SWAY[n] * late
        elif n in TAIL_SWAY:
            dv += TAIL_SWAY[n] * sway
        elif w:
            dv += w * sway
        if w and n not in NECK_SWAY and n not in TAIL_SWAY:
            vv, hh = v + dv, h - ROLL_AXIS
            a = w * roll
            dv += (vv * math.cos(a) - hh * math.sin(a)) - vv
            dh += (hh * math.cos(a) + vv * math.sin(a)) - hh + w * bob
        out[n] = (du, dv, dh)
    return out


def frame2d(d: str, k: int | None) -> dict[str, tuple[float, float]]:
    """Each joint on the picture facing d in frame k (None: standing): its pin, moved by the gait turned to the
    facing. The west side's are the east side's mirrored, left and right swapped."""
    if d in MIRROR:
        return {_swap(n): (CANVAS - x, y) for n, (x, y) in frame2d(MIRROR[d], k).items()}
    p = pins(d)
    if k is None:
        return p
    mv = moves3d(k)
    return {n: (p[n][0] + project(d, mv[n])[0], p[n][1] + project(d, mv[n])[1]) for n in NAMES}


def rig(d: str) -> list[dict]:
    return [{"name": n, "parent": par, "side": side(d, n)} for n, par in JOINTS]


def keypoints(d: str, k: int | None) -> list[dict]:
    """The skeleton call's keypoints: draw order by side, depth from the rough 3D body."""
    pts = frame2d(d, k)
    mv = moves3d(k) if k is not None else {n: (0.0, 0.0, 0.0) for n in NAMES}
    z = {"near": 2, "mid": 1, "far": 0}
    out = []
    for n in NAMES:
        g = project(d, tuple(a + b for a, b in zip(SK3D[n], mv[n])))[2]
        x, y = pts[n]
        out.append({"x": round(min(max(x / CANVAS, 0), 1), 4), "y": round(min(max(y / CANVAS, 0), 1), 4),
                    "label": n, "z_index": z[side(d, n)], "depth": round(min(max(128 + 2.0 * g, 0), 255), 1)})
    return out


def picture(d: str) -> Image.Image:
    return Image.open(STANCE / f"{d}.png").convert("RGBA")


def inside(d: str, tuck: int = 2):
    """A test for a point lying tuck px or more inside the standing picture's outline."""
    a = picture(d).getchannel("A").point(lambda v: 255 if v > 0 else 0).filter(ImageFilter.MinFilter(2 * tuck + 1))
    return lambda x, y: 0 <= x < CANVAS and 0 <= y < CANVAS and a.getpixel((int(x), int(y))) > 0


SIDE_COLOUR = {"near": (30, 140, 255), "mid": (235, 235, 235), "far": (40, 200, 60)}
LEGEND = ("Legs and pods: blue near (in front of the body), green far (behind), white beside it. Red/yellow: body, "
          "neck and head. Orange: the tail.")


def figure(d: str, k: int | None, scale: int = 3, faint: float = 1.0) -> Image.Image:
    """The rig over the standing picture facing d."""
    bg = Image.new("RGBA", (CANVAS * scale, CANVAS * scale), (150, 125, 90, 255))
    im = picture(MIRROR.get(d, d))
    if d in MIRROR:
        im = im.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
    if faint < 1:
        im.putalpha(im.getchannel("A").point(lambda a: int(a * faint)))
    bg.alpha_composite(im.resize(bg.size, Image.NEAREST))
    dr = ImageDraw.Draw(bg)
    at = {n: (x * scale, y * scale) for n, (x, y) in frame2d(d, k).items()}
    z = {"far": 0, "mid": 1, "near": 2}

    def colour(n: str, dot: bool) -> tuple:
        if any(n.startswith(l) for l in LEGS) or n.startswith("pod"):
            return SIDE_COLOUR[side(d, n)]
        if n.startswith("tail"):
            return (255, 150, 30)
        return (255, 220, 0) if dot else (230, 40, 40)

    for layer in (0, 1, 2):
        for n, par in JOINTS:
            if par and z[side(d, n)] == layer:
                dr.line([at[par], at[n]], fill=colour(n, False), width=3)
        for n in NAMES:
            if z[side(d, n)] == layer:
                x, y = at[n]
                r = 3 + layer
                dr.ellipse((x - r, y - r, x + r, y + r), fill=colour(n, True), outline=(0, 0, 0))
    return bg


def rest_sheet(scale: int = 4) -> Path:
    """previews/sauropod_rig_rest.png: the pins on each drawn standing picture, and the picture beside it."""
    font = ImageFont.truetype("arial.ttf", 22)
    w = CANVAS * scale
    out = Image.new("RGBA", (w * 2 * 3, 50 + w * 2), (60, 60, 70, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 12), "4x4 sauropod: the rig pinned on each standing picture, the picture beside it. " + LEGEND,
            fill="white", font=font)
    for i, d in enumerate(DIRS5):
        x, y = (i % 3) * 2 * w, 50 + (i // 3) * w
        out.alpha_composite(figure(d, None, scale), (x, y))
        plain = Image.new("RGBA", (w, w), (150, 125, 90, 255))
        plain.alpha_composite(picture(d).resize((w, w), Image.NEAREST))
        out.alpha_composite(plain, (x + w, y))
        dr.text((x + 8, y + 6), d, fill="yellow", font=font)
    p = HERE / "previews" / "sauropod_rig_rest.png"
    out.save(p)
    print(p, out.size)
    return p


def gait_gif(scale: int = 2) -> Path:
    """previews/sauropod_rig_gait.gif: the gait as stick figures over the standing pictures, all eight facings, the
    standing pose held first."""
    font = ImageFont.truetype("arial.ttf", 16)
    w = CANVAS * scale
    frames = []
    seq = [None] * 4 + list(range(FRAMES)) * 3
    for t, k in enumerate(seq):
        sheet = Image.new("RGBA", (w * 4, 30 + w * 2), (60, 60, 70, 255))
        dr = ImageDraw.Draw(sheet)
        dr.text((8, 6), f"4x4 sauropod: the rig's walk, {'standing' if k is None else f'frame {k + 1}'}. "
                        "Left hind, left front, right hind, right front.", fill="white", font=font)
        for n, d in enumerate(DIRS8):
            c = figure(d, k, scale, faint=0.45)
            sheet.alpha_composite(c, ((n % 4) * w, 30 + (n // 4) * w))
            dr.text(((n % 4) * w + 6, 34 + (n // 4) * w), d + (" (flipped)" if d in MIRROR else ""), fill="yellow",
                    font=font)
        frames.append(sheet.convert("RGB"))
    p = HERE / "previews" / "sauropod_rig_gait.gif"
    frames[0].save(p, save_all=True, append_images=frames[1:], duration=125, loop=0)
    print(p, frames[0].size, len(frames))
    return p


def check() -> None:
    """Claude's measures: each hidden joint's frames outside the outline; how far the feet, hips, back and head move
    on each picture."""
    for d in DIRS5:
        ok = inside(d)
        for leg in HIDDEN.get(d, ()):
            names = [n for n in NAMES if n == leg or n.startswith(leg + "_")]
            out = {n: sum(not ok(*frame2d(d, k)[n]) for k in range(FRAMES)) for n in names}
            rest = {n: not ok(*pins(d)[n]) for n in names}
            print(d, "hidden", leg, "frames outside:", out, "outside standing:", [n for n, v in rest.items() if v])
        fr = [frame2d(d, k) for k in range(FRAMES)]

        def span(n):
            xs, ys = [f[n][0] for f in fr], [f[n][1] for f in fr]
            return round(max(xs) - min(xs), 1), round(max(ys) - min(ys), 1)
        print(d, "moves (x, y px):", {n: span(n) for n in ("front_right_foot", "hind_right_foot", "back", "head",
                                                            "tail_tip")})


DESC = ("a giant sage-green Brachiosaurus with a long neck held high, a small head, a blue band round the base of its "
        "neck, a dark reddish-brown leather harness holding a big box-shaped rocket pod on each side of its body that "
        "hangs still, a curling tail, and four thick pillar legs that do all the walking")


# PixelLab's skeleton call takes at most 15 poses after the first frame's (its answer to 16: "16 frames is out of
# range. Send 1 to 15 skeletons"). So the 16 frames are drawn in two calls of 8: the first from the standing picture,
# the second from the first call's last drawn frame and its pose, as the 2x2 beetle's landing was bridged from a drawn
# frame. The rig's cycle closes the loop, frame 16 stepping on into frame 1.
CHUNK = 8


def animate(directions: list[str], seed: int = 1) -> None:
    """PixelLab's skeleton call draws FRAMES walk frames per facing, CHUNK at a time, from its standing picture (then
    from the last frame drawn), the pins and the rig's poses: raw/pixellab/sauropod/rig/<facing>/walk_<k>.png."""
    import pl
    from run_pl import to_img
    for d in directions:
        (OUT / d).mkdir(parents=True, exist_ok=True)
        for start in range(0, FRAMES, CHUNK):
            ks = list(range(start, min(start + CHUNK, FRAMES)))
            if all((OUT / d / f"walk_{k}.png").exists() for k in ks):
                continue
            first = STANCE / f"{d}.png" if start == 0 else OUT / d / f"walk_{start - 1}.png"
            body = {"description": DESC, "action": "walk slowly and heavily", "direction": d, "view": "high top-down",
                    "first_frame": pl.b64(first), "first_frame_keypoints": keypoints(d, None if start == 0 else start - 1),
                    "rig": rig(d), "keypoints": [keypoints(d, k) for k in ks],
                    "template_id": "mannequin", "seed": seed, "no_background": True}
            (OUT / d / f"request_{start}.json").write_text(json.dumps({k: v for k, v in body.items()
                                                                      if k != "first_frame"}, indent=1))
            r = pl.post("/animate-with-skeleton-v3", body, estimate=3 * len(ks) // 8, tag=f"sauropod_walk_{d}_{start}")
            j = pl.wait(r["background_job_id"])
            imgs = j["last_response"]["images"]
            for k, x in zip(ks, imgs):
                to_img(x).save(OUT / d / f"walk_{k}.png")
            print("animated", d, f"frames {ks[0] + 1} to {ks[-1] + 1}:", len(imgs), "back, usage", j.get("usage"))
        print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")

def drawn(d: str, folder: str = "") -> list[Image.Image]:
    """The walk's frames as drawn facing d (the west side flipped from the east side's); folder f8 the 8-frame draw."""
    src = MIRROR.get(d, d)
    base = OUT / folder / src if folder else OUT / src
    fr = [Image.open(p).convert("RGBA") for p in sorted(base.glob("walk_*.png"), key=lambda p: int(p.stem[5:]))]
    return [f.transpose(Image.Transpose.FLIP_LEFT_RIGHT) for f in fr] if d in MIRROR else fr


def drawn_gif(scale: int = 2, hold: int = 5, plays: int = 3) -> Path:
    """previews/sauropod_rig_walk.gif: the walk drawn from the rig in all eight facings, each from its standing
    picture held `hold` frames, then `plays` loops; beside it, smaller, the rig's figure for the same frame."""
    import check as ck
    font = ImageFont.truetype("arial.ttf", 15)
    dirs = [d for d in DIRS8 if (OUT / MIRROR.get(d, d) / "walk_0.png").exists()]
    w = CANVAS * scale
    seq = [None] * hold + list(range(FRAMES)) * plays
    out = []
    for k in seq:
        sheet = Image.new("RGB", (4 * (w + 6) + 6, 2 * (w + 26) + 34), (30, 30, 30))
        dr = ImageDraw.Draw(sheet)
        dr.text((6, 6), f"4x4 sauropod: the walk drawn from the rig, {'standing' if k is None else f'frame {k + 1}'}"
                        f". x{scale}, 10 fps", fill=(240, 240, 240), font=font)
        for i, d in enumerate(dirs):
            x0, y0 = 6 + (i % 4) * (w + 6), 34 + (i // 4) * (w + 26)
            dr.text((x0 + 2, y0 + 2), d + (" (flipped)" if d in MIRROR else ""), fill=(200, 200, 160), font=font)
            cell = Image.new("RGBA", (CANVAS, CANVAS), ck.GROUND)
            if k is None:
                im = picture(MIRROR.get(d, d))
                im = im.transpose(Image.Transpose.FLIP_LEFT_RIGHT) if d in MIRROR else im
            else:
                im = drawn(d)[k]
            cell.alpha_composite(im)
            sheet.paste(cell.resize((w, w), Image.NEAREST).convert("RGB"), (x0, y0 + 20))
        out.append(sheet)
    p = HERE / "previews" / "sauropod_rig_walk.gif"
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out))
    return p


def strip(dirs: list[str] | None = None, scale: int = 2) -> Path:
    """previews/sauropod_rig_walk_frames.png: each drawn facing's standing picture and its frames in a row, the
    rig's figure under each (Claude's check of the drawn frames against the rig)."""
    dirs = dirs or [d for d in DIRS5 if (OUT / d / "walk_0.png").exists()]
    w = CANVAS * scale
    out = Image.new("RGBA", ((FRAMES + 1) * w, 2 * w * len(dirs)), (30, 30, 30, 255))
    for r, d in enumerate(dirs):
        fr = [picture(d)] + drawn(d)
        for i, f in enumerate(fr):
            cell = Image.new("RGBA", (CANVAS, CANVAS), (150, 125, 90, 255))
            cell.alpha_composite(f)
            out.alpha_composite(cell.resize((w, w), Image.NEAREST), (i * w, 2 * r * w))
            out.alpha_composite(figure(d, None if i == 0 else i - 1, scale, faint=0.4), (i * w, (2 * r + 1) * w))
    p = HERE / "previews" / "sauropod_rig_walk_frames.png"
    out.save(p)
    print(p, out.size)
    return p


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    {"rest": rest_sheet, "gait": gait_gif, "check": check,
     "animate": lambda: animate(sys.argv[2:] or DIRS5), "drawn": drawn_gif, "strip": lambda: strip(sys.argv[2:] or None)}.get(cmd, lambda: print(__doc__))()
