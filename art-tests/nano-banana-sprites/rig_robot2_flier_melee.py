#!/usr/bin/env python3
"""The 2x2 robot's flier swiping with a rotor, from one 3D rig, so every facing swipes the way east's first draw did.

Henry, of the flier's melee drawn from text (anim_robot2.py, clips/flier_melee): "we'll need to rig it. E/W looks about
right". Facing east (Claude's read of its frames), the near arm, the robot's right, draws back behind it, then sweeps
round in front of the body and across to its far side, a blue streak trailing its rotor, and comes back down to where it
hangs; the body, the legs and the other arm hold still. Seen from the high camera, that is a level sweep round the
front.

So the sweep is posed once in 3D, on the flier's pose fitted to its pictures (rig_robot2_flier.py), and only the right
arm moves (Claude's numbers): its hand's way from the shoulder, as a bearing (0 straight ahead, -90 out to its right,
+90 to its left, 180 behind) and a drop below level, the elbow dipping a little below the straight line. Each picture
pins the rest pose, as rig_robot2_flier.py pins the flier: facing south, south-east, east and north-east with its pins,
facing north with PIN_N, read here. While the arm swings, its joints keep the shoulder's offset from the rig, so the
arm keeps its length on the picture; at rest they keep their own pins.

    python rig_robot2_flier_melee.py sheet   # previews/robot2_rig_flier_melee.png: the stick figures, still
    python rig_robot2_flier_melee.py gif     # previews/robot2_rig_flier_melee.gif: moving, over the flier picture
    python rig_robot2_flier_melee.py draw DIR.. [rN]   # PixelLab draws the 8 frames per facing (3 generations each)
    python rig_robot2_flier_melee.py clip DIR.. [rN]   # the drawn swipe as clips: clips/flier_melee_rig[_rN]
    python anim_robot2.py agif1 flier melee        # each facing's pick, these where AUSE picks "rig"
"""
from __future__ import annotations

import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

import anim_robot2 as A
import rig3d as R
import rig_robot2 as W
import rig_robot2_flier as F

HERE = Path(__file__).resolve().parent
OUT = A.R.TURNS / "rig_flier_melee"
DIRS5 = W.DIRS5
FRAMES = 8
C = F.C
ARM = ("right_elbow", "right_hand", "right_arm_wheel")

# The flier picture facing north, its joints read off it by eye on its 96 px canvas at 9x on a 4 px grid (Claude's
# reads). Seen from behind, the robot's right is on the viewer's right. Its legs, up behind it, end in the big treaded
# tyres at the top corners; its arms hang from the pads at the body's sides down and out to the smaller rotors at the
# bottom corners. The hips and knees are hidden, as in the other facings.
PIN_N = {"head": (47, 34), "chest": (48, 46), "pelvis": (48, 58),
         "right_shoulder": (66, 48), "right_elbow": (65, 57), "right_hand": (74, 60), "right_arm_wheel": (78, 66),
         "left_shoulder": (30, 48), "left_elbow": (31, 57), "left_hand": (21, 60), "left_arm_wheel": (17.5, 66),
         "right_foot": (72, 28), "right_leg_wheel": (78.5, 30.5), "left_foot": (24, 28), "left_leg_wheel": (17, 31.5)}

# The right hand's way from the shoulder, frame by frame (Claude's numbers, from east's first draw): (bearing, drop),
# degrees. 0 hangs as the flier's arm does, None; 1 draws back and out to its right; 2 wound back behind it, low;
# 3 sweeping round its right side; 4 straight ahead, nearly level; 5 across to the front of its left side; 6 coming
# back down in front; 7 hangs again.
SWING = [None, (-110.0, 40.0), (-150.0, 35.0), (-80.0, 20.0), (-10.0, 10.0), (45.0, 5.0), (10.0, 35.0), None]
ELBOW_DIP = 12.0  # degrees the upper arm drops below the hand's line, so the elbow bends a little
# How far the swinging arm's joints have gone from their own pins' offsets (0) to the shoulder's (1).
TO_SHOULDER = [0, .6, 1, 1, 1, 1, .6, 0]
# Moves of the picture and the rig, left and up, so the swing stays inside the transforms' canvas; the clips move them
# back (Claude's numbers, from report(): unmoved, the rotor comes within 11 px of the left edge facing south, as it
# winds back, and of the right edge facing north).
SHIFT = {"south": (-8, 0), "north": (8, 0)}


def _way(bearing: float, drop: float) -> np.ndarray:
    """A direction in the world (u forward, v to the robot's left, h up)."""
    b, e = math.radians(bearing), math.radians(drop)
    return np.array([math.cos(b) * math.cos(e), math.sin(b) * math.cos(e), -math.sin(e)])


def skeleton(k: int) -> dict[str, tuple[str | None, float, float, float]]:
    """The flier in 3D at frame k: rig_robot2_flier's flier pose, its right arm on SWING."""
    sk = F.pose(F.flier())
    if SWING[k] is None:
        return sk
    bearing, drop = SWING[k]
    sh = np.array(sk["right_shoulder"][1:])
    tip = F.flier()["tip"][0]
    elbow = sh + _way(bearing, drop + ELBOW_DIP) * F.UPPER_ARM
    fore = _way(bearing, drop - ELBOW_DIP * F.UPPER_ARM / F.FOREARM)
    hand = elbow + fore * F.FOREARM
    for n, x in zip(ARM, (elbow, hand, hand + fore * tip)):
        sk[n] = (F.PARENT[n], *x)
    return sk


def pins(d: str) -> dict[str, tuple[float, float]]:
    """The flier picture's pins on the transforms' canvas: rig_robot2_flier's, or PIN_N moved the same way."""
    if d != "north":
        return F.pins(d, "fl")
    im = Image.open(A.R.STANCE_FL / f"{d}.png").convert("RGBA")
    x0, y0, x1, y1 = im.getbbox()
    dx, dy = C // 2 - (x1 - x0) // 2 - x0, A.GROUND - A.HOVER - (y1 - y0) + 1 - y0
    return {n: (x + dx, y + dy) for n, (x, y) in PIN_N.items()}


def offsets(d: str) -> dict[str, tuple[float, float]]:
    proj = {n: (x, y) for n, (x, y, _) in R.project(d, skeleton(0), W.camera(d)).items()}
    pinned = F._pinned(proj, pins(d))
    return {n: (pinned[n][0] - proj[n][0], pinned[n][1] - proj[n][1]) for n in proj}


def frame2d(d: str, k: int, off: dict | None = None) -> dict[str, tuple[float, float]]:
    off = off or offsets(d)
    sx, sy = SHIFT.get(d, (0, 0))
    out = {}
    for n, (x, y, _) in R.project(d, skeleton(k), W.camera(d)).items():
        o = off[n]
        if n in ARM:
            s, w = off["right_shoulder"], TO_SHOULDER[k]
            o = (o[0] + (s[0] - o[0]) * w, o[1] + (s[1] - o[1]) * w)
        out[n] = (x + o[0] - sx, y + o[1] - sy)
    return out


def rig(d: str) -> list[dict]:
    return F.rig(d)


def keypoints(d: str, k: int, off: dict | None = None) -> list[dict]:
    pts = frame2d(d, k, off)
    z_of = {"near": 2, "mid": 1, "far": 0}
    a = math.radians(R.ANGLE[d] + W.camera(d)["turn"])
    fy, ly = math.sin(a), math.cos(a)
    sk = skeleton(k)
    return [{"x": round(min(max(x / C, 0), 1), 4), "y": round(min(max(y / C, 0), 1), 4), "label": n,
             "z_index": z_of[W.side(d, n)],
             "depth": round(min(max(128 - 2.0 * (sk[n][1] * fy + sk[n][2] * ly), 0), 255), 1)}
            for n, (x, y) in pts.items()]


def picture(d: str) -> Image.Image:
    """The flier picture on the transforms' canvas where its pins are, moved SHIFT px left and up."""
    im = Image.open(A.R.STANCE_FL / f"{d}.png").convert("RGBA")
    x0, y0, x1, y1 = im.getbbox()
    sx, sy = SHIFT.get(d, (0, 0))
    out = Image.new("RGBA", (C, C), (0, 0, 0, 0))
    out.paste(im, (C // 2 - (x1 - x0) // 2 - x0 - sx, A.GROUND - A.HOVER - (y1 - y0) + 1 - y0 - sy))
    return out


def report(d: str) -> str:
    off = offsets(d)
    tyre = [tuple(round(v) for v in frame2d(d, k, off)["right_arm_wheel"]) for k in range(FRAMES)]
    return f"{d}: rotor {tyre}, picture {picture(d).getbbox()}"


def sheet(scale: int = 2) -> Path:
    """The stick figures, still: frames 1 and 8 over the flier picture, 2 to 7 over it faint."""
    font = ImageFont.truetype("arial.ttf", 20)
    rows = []
    for d in DIRS5:
        off = offsets(d)
        faint = W.faint(picture(d), 0.35)
        rows.append([F.draw(picture(d) if k in (0, FRAMES - 1) else faint, d, keypoints(d, k, off), scale)
                     for k in range(FRAMES)])
        print(report(d))
    w, h = rows[0][0].size
    top = 64
    out = Image.new("RGBA", (w * FRAMES, top + h * len(rows)), (30, 30, 30, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 8), "2x2 robot, flier, melee (it swipes with the rotor on its right arm), the rig: frames 1 and 8 over "
            "the flier picture, 2-7 over it faint.", fill="white", font=font)
    dr.text((10, 34), F.LEGEND, fill="white", font=font)
    for i, row in enumerate(rows):
        for k, im in enumerate(row):
            out.alpha_composite(im, (k * w, top + i * h))
        dr.text((8, top + i * h + 4), DIRS5[i], fill="yellow", font=font)
    p = HERE / "previews" / "robot2_rig_flier_melee.png"
    out.save(p)
    print(p, out.size)
    return p


def gif(scale: int = 2, hold: int = 4) -> Path:
    """The stick figures moving in the five drawn facings over the flier picture, faint, at 10 fps as the attacks play;
    the west side will be the east side's drawings mirrored, so it isn't shown."""
    import check as ck
    font = ImageFont.truetype("arial.ttf", 16)
    cells = {}
    for d in DIRS5:
        off = offsets(d)
        faint = W.faint(picture(d), 0.5)
        fr = [F.draw(faint, d, keypoints(d, k, off), scale) for k in range(FRAMES)]
        cells[d] = [fr[0]] * hold + fr[1:] + [fr[-1]] * hold
    w, h = next(iter(cells.values()))[0].size
    out = []
    for t in range(len(cells[DIRS5[0]])):
        im = Image.new("RGB", (len(DIRS5) * w, h + 22 + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((6, 4), "2x2 robot, flier, melee: its right arm draws back and sweeps its rotor round in front of it "
                "and across, the rig over the flier picture, 10 fps", fill="white", font=font)
        for i, d in enumerate(DIRS5):
            x0, y0 = i * w, 26
            dr.text((x0 + 4, y0 + 2), d, fill=(200, 200, 160), font=font)
            im.paste(cells[d][t].convert("RGB"), (x0, y0 + 22))
        out.append(im)
    p = HERE / "previews" / "robot2_rig_flier_melee.gif"
    ck.save_gif(out, p, 100)
    print(p, out[0].size, len(out), "frames")
    return p


# Henry, of the rig: "Yes, draw it". Drawn as the buggy's head-punch was: PixelLab's skeleton call from the flier
# picture on the transforms' canvas; it ends on the flier, so it needs no bridge. The texts are Claude's; what a text
# names may appear, so the action names the blue streak east's first draw had.
DESC = A.SUBJECT["hover"]
ACTION = ("swipes with a rotor: it draws its right arm back, then sweeps it round in front of it in a fast level arc "
          "and across to its other side, the spinning tyre at its end leading, a streak of blue light trailing behind "
          "it, then brings the arm back down to where it hangs; its body, its legs and its other arm stay still, "
          "hovering on the same spot in the air")
CLIP = A.CLIPS / "flier_melee_rig"  # anim_robot2.py's clips: <facing>/<k>.png on the attacks' canvas, start left out
# Henry, of the drawn swipe: "north and northeast can get a blue streak to match the others please". Facing north the
# sweep round the front went behind the body with no streak; facing north-east it crossed behind the body with none.
# So those two are drawn twice more from the same rig, r2 and r3 (other seeds), the text giving the streak more words:
# where it trails, its shape and its colour, and, seen from behind, that it shows round the body.
STREAK = ("swipes with a rotor: it draws its right arm back, then sweeps it round in front of it in a fast level arc "
          "and across to its other side, the spinning tyre at its end leading; a bright streak of blue light, the same"
          " blue as the rings in its rotors, trails behind the tyre all the way round, a curved arc of blue light that"
          " shows round the edges of its body even where the arm passes behind it; then it brings the arm back down to"
          " where it hangs; its body, its legs and its other arm stay still, hovering on the same spot in the air")
TAGS = {"": (1, ACTION), "r2": (2, STREAK), "r3": (3, STREAK)}  # seed, action


def draw_rig(directions: list[str], tag: str = "") -> None:
    """PixelLab's skeleton animation draws the 8 frames per facing from the flier picture: OUT/[tag/]<facing>/<k>.png,
    then the clip."""
    import json
    import pl
    from run_pl import to_img
    seed, action = TAGS[tag]
    for d in directions:
        off = offsets(d)
        first = OUT / tag / d / "first_frame.png"
        first.parent.mkdir(parents=True, exist_ok=True)
        picture(d).save(first)
        body = {"description": DESC, "action": action, "direction": d, "view": "high top-down",
                "first_frame": pl.b64(first), "first_frame_keypoints": keypoints(d, 0, off), "rig": rig(d),
                "keypoints": [keypoints(d, k, off) for k in range(FRAMES)], "template_id": "mannequin",
                "seed": seed, "no_background": True}
        (OUT / tag / d / "request.json").write_text(json.dumps({k: v for k, v in body.items() if k != "first_frame"},
                                                               indent=1))
        for attempt in range(3):
            try:
                r = pl.post("/animate-with-skeleton-v3", body, estimate=3, tag=f"robot2_flier_melee_rig{tag}_{d}")
                j = pl.wait(r["background_job_id"])
                break
            except RuntimeError as e:  # PixelLab's "Generation failed" 500s have passed on a retry
                if attempt == 2:
                    raise
                print("retrying", d, str(e)[:200])
        for i, x in enumerate(j["last_response"]["images"]):
            to_img(x).save(OUT / tag / d / f"{i}.png")
        print("drew", d, tag, len(j["last_response"]["images"]), "frames, usage", j.get("usage"))
        print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")
        to_clip(d, tag)


def to_clip(d: str, tag: str = "") -> Path:
    """The drawn frames moved from the transforms' canvas onto the attacks' canvas, where anim_robot2.act_canvas puts
    the flier picture (its outline in the middle), SHIFT undone, the start left out: CLIP/<facing>/<k>.png."""
    st = Image.open(A.R.STANCE_FL / f"{d}.png").convert("RGBA")
    x0, y0, x1, y1 = st.getbbox()
    w, h = x1 - x0, y1 - y0
    sx, sy = SHIFT.get(d, (0, 0))
    dx = (A.ACANVAS - w) // 2 - (C // 2 - w // 2) + sx
    dy = (A.ACANVAS - h) // 2 - (A.GROUND - A.HOVER - h + 1) + sy
    out = A.CLIPS / (CLIP.name + (f"_{tag}" if tag else "")) / d
    out.mkdir(parents=True, exist_ok=True)
    for old in out.glob("*.png"):
        old.unlink()
    for k in range(1, FRAMES):
        im = Image.open(OUT / tag / d / f"{k}.png").convert("RGBA")
        cv = Image.new("RGBA", (A.ACANVAS, A.ACANVAS), (0, 0, 0, 0))
        cv.paste(im, (dx, dy), im)
        cv.save(out / f"{k - 1}.png")
    print("clip", out, FRAMES - 1, "frames, moved", dx, dy)
    return out


if __name__ == "__main__":
    cmd = sys.argv[1]
    tag_ = next((a for a in sys.argv[2:] if a in TAGS), "")
    dirs_ = [a for a in sys.argv[2:] if a not in TAGS] or list(DIRS5)
    if cmd == "sheet":
        sheet()
    elif cmd == "gif":
        gif()
    elif cmd == "draw":
        draw_rig(dirs_, tag_)
    elif cmd == "clip":
        for d_ in dirs_:
            to_clip(d_, tag_)
    else:
        raise SystemExit(__doc__)
