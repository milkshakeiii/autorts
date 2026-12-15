#!/usr/bin/env python3
"""The 2x2 robot's walking form at work, welding, from one 3D rig, so every facing crouches the same way.

Henry, of the welding drawn from text (anim_robot2.py, clips/walking_work): "it's just a crouch, maybe rig it?" As drawn,
facing north-east and north it turned sideways to weld, and facing south-east its body flashed cyan.

So the crouch is posed once in 3D (Claude's numbers): it bends its knees and squats, its feet planted, leaning forward;
its right hand reaches down to the ground in front of it with the torch and moves along a seam, more than 5 px a frame
on the picture (the 1x1's scoop's lesson, design/rigging.md); its left hand rests on its left knee; then it stands back
up. The robot is rig_robot2_flier.py's: posed by its joints' angles, each limb a chain of fixed lengths. Each leg's knee
is solved so its foot stays where it stands, and each arm's angles are fitted so its hand reaches its mark. Both ends
are the standing picture, so every frame's joints are offset from the rig by the standing picture's pins.

    python rig_robot2_work.py sheet   # previews/robot2_rig_work.png: the stick figures, still, five facings
    python rig_robot2_work.py gif     # previews/robot2_rig_work.gif: moving, five facings, over the standing picture
    python rig_robot2_work.py draw DIR..   # PixelLab draws the 8 frames per facing from the rig (3 generations each)
    python rig_robot2_work.py clip DIR..   # the drawn work as anim_robot2.py's clips: clips/walking_work_rig/<facing>
    python anim_robot2.py agif1 walking work   # each facing's pick, these where AUSE picks "rig"
"""
from __future__ import annotations

import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

import rig3d as R
import rig_robot2 as W
import rig_robot2_flier as F

HERE = Path(__file__).resolve().parent
OUT = F.A.R.TURNS / "rig_work"
DIRS5 = W.DIRS5
FRAMES = 8
C = F.C


def _world_dirs(pitch: float) -> tuple[np.ndarray, np.ndarray]:
    th = math.radians(pitch)
    return np.array([math.cos(th), 0, -math.sin(th)]), np.array([math.sin(th), 0, math.cos(th)])


def _root(p: dict, at: tuple[float, float, float], sg: int) -> np.ndarray:
    """A shoulder or hip in the world (u forward, v left, h up) for pose p; sg +1 left, -1 right."""
    fwd, up = _world_dirs(p["pitch"])
    return np.array([p["pu"], 0.0, p["ph"]]) + at[0] * fwd + np.array([0, sg * at[1], 0]) + at[2] * up


def _feet() -> dict[int, np.ndarray]:
    """Where the feet stand, in the world, standing."""
    sk = F.pose(F.STAND)
    return {sg: np.array(sk[f"{s}_foot"][1:]) for s, sg in (("left", 1), ("right", -1))}


def plant(p: dict) -> dict:
    """p with its legs' angles solved so both feet stay where they stand, the knees bending forward."""
    fwd, up = _world_dirs(p["pitch"])
    feet = _feet()
    v = feet[1] - _root(p, F.HIP_AT, 1)  # the left leg; the right mirrors it
    fx, fz = float(v @ fwd), float(v @ up)  # in the body: forward, up
    dist = min(math.hypot(fx, fz), F.THIGH + F.SHIN - 0.01)
    line = math.atan2(fx, -fz)  # the hip-to-foot line's swing forward from hanging
    at_hip = math.acos((F.THIGH ** 2 + dist ** 2 - F.SHIN ** 2) / (2 * F.THIGH * dist))
    sw1 = line + at_hip
    knee = np.array([math.sin(sw1), -math.cos(sw1)]) * F.THIGH
    sx, sz = fx - knee[0], fz - knee[1]
    sw2 = math.atan2(sx, -sz)
    return dict(p, leg=(math.degrees(sw1), 0.0, math.degrees(sw2), 0.0))


def reach(p: dict, side: str, mark: tuple[float, float, float], like: tuple[float, float, float, float]) -> tuple:
    """The arm's angles (upper arm and forearm: swing, out) that put that side's hand on mark (world u, v, h), the
    nearest to like, which picks where the elbow goes."""
    from scipy.optimize import least_squares
    sg = 1 if side == "left" else -1
    fwd, up = _world_dirs(p["pitch"])
    sh = _root(p, F.SHOULDER_AT, sg)

    def world(a):
        return a[0] * fwd + np.array([0, sg * a[1], 0]) + a[2] * up

    def resid(x):
        hand = sh + world(F._dir(x[0], x[1]) * F.UPPER_ARM) + world(F._dir(x[2], x[3]) * F.FOREARM)
        return np.concatenate([hand - np.array(mark), 0.005 * (np.array(x) - np.array(like))])

    sol = least_squares(resid, like, bounds=([-90, -60, -90, -60], [170, 120, 170, 120]))
    return tuple(round(float(v), 2) for v in sol.x)


def _arms(p: dict, right: tuple | None, left: tuple | None) -> dict:
    """p with its arms set: the right reaching its mark, the left its own; the pose has one arm's angles for both
    sides, so each side's is kept as arm_right and arm_left."""
    out = dict(p)
    out["arm_right"] = reach(p, "right", right, (40, 10, 70, 10)) if right else STAND_ARM
    out["arm_left"] = reach(p, "left", left, (30, 15, 60, 0)) if left else STAND_ARM
    return out


STAND_ARM = F.STAND["arm"]


def pose(p: dict) -> dict:
    """F.pose, but each arm with its own angles: the left side's from arm_left, the right's from arm_right."""
    left = F.pose(dict(p, arm=p.get("arm_left", p["arm"])))
    right = F.pose(dict(p, arm=p.get("arm_right", p["arm"])))
    return {n: (right if n.startswith("right") else left)[n] for n in left}


def _knee(p: dict, side: str) -> np.ndarray:
    return np.array(F.pose(p)[f"{side}_knee"][1:])


def keys() -> list[dict]:
    """The poses, frame by frame (Claude's numbers): 0 stands; 1 bends its knees and leans, the right hand starting
    down and forward, the left toward its knee; 2 squats deep, leaning well forward, the right hand low in front of its
    right foot, at the seam's start, the left on its knee; 3 to 5 the right hand weaves along the seam, zigzagging, so
    it moves 5 px or more a frame on the picture in every facing (a seam in one straight line runs away from the
    viewer in one facing or another); 6 rises half way; 7 stands. Its arms are short for its height (the
    hand hangs at 33 px standing), so the hand stays about 13 px off the ground, the torch reaching down from it."""
    st = dict(F.STAND, arm_right=STAND_ARM, arm_left=STAND_ARM)
    half = plant(dict(F.STAND, pu=-2.0, ph=33.0, pitch=14.0))
    squat = plant(dict(F.STAND, pu=-7.0, ph=19.0, pitch=40.0))
    # The seam's marks (forward, left, up), searched for (Claude's search): within the arm's reach, strokes under 12 px,
    # the smallest move on the picture over the five drawn facings as big as could be found, 5.5 px.
    seam = [(27.0, -24.0, 13.0), (16.0, -18.0, 14.0), (23.0, -24.0, 12.0), (27.0, -15.0, 14.0)]
    on_knee = lambda q: tuple(_knee(q, "left") + np.array([2.0, 1.0, 4.0]))
    out = [st]
    out.append(_arms(half, (12.0, -18.0, 24.0), on_knee(half)))
    for m in seam:
        out.append(_arms(squat, m, on_knee(squat)))
    out.append(_arms(half, (12.0, -18.0, 24.0), on_knee(half)))
    out.append(st)
    return out


def offsets(d: str, ks: list[dict]) -> tuple[dict, dict]:
    """Each joint's offset from the rig, standing: pinned joint minus projected joint, at both ends."""
    cam = W.camera(d)
    p0 = {n: (x, y) for n, (x, y, _) in R.project(d, pose(ks[0]), cam).items()}
    a = F._pinned(p0, W.pins(d, "walk"))
    o = {n: (a[n][0] - p0[n][0], a[n][1] - p0[n][1]) for n in p0}
    return o, o


def keypoints(d: str, k: int, ks: list[dict], offs: tuple[dict, dict]) -> list[dict]:
    """As rig_robot2_flier.keypoints, for this rig's poses."""
    off = offs[0]
    z_of = {"near": 2, "mid": 1, "far": 0}
    a = math.radians(R.ANGLE[d] + W.camera(d)["turn"])
    fy, ly = math.sin(a), math.cos(a)
    sk = pose(ks[k])
    pts = R.project(d, sk, W.camera(d))
    return [{"x": round(min(max((x + off[n][0]) / C, 0), 1), 4), "y": round(min(max((y + off[n][1]) / C, 0), 1), 4),
             "label": n, "z_index": z_of[W.side(d, n)],
             "depth": round(min(max(128 - 2.0 * (sk[n][1] * fy + sk[n][2] * ly), 0), 255), 1)}
            for n, (x, y, _) in pts.items()]


def picture(d: str) -> Image.Image:
    return W.picture(d, "walk")


def hand_moves(d: str, ks: list[dict]) -> list[float]:
    """How far the right hand moves on the picture, frame to frame, px."""
    offs = offsets(d, ks)
    at = [{k_["label"]: (k_["x"] * C, k_["y"] * C) for k_ in keypoints(d, k, ks, offs)}["right_hand"]
          for k in range(FRAMES)]
    return [round(math.dist(a, b), 1) for a, b in zip(at, at[1:])]


def sheet(scale: int = 2) -> Path:
    """The stick figures, still: frame 1 over the standing picture, 2 to 8 over it faint."""
    font = ImageFont.truetype("arial.ttf", 20)
    ks = keys()
    rows = []
    for d in DIRS5:
        offs = offsets(d, ks)
        faint = W.faint(picture(d), 0.35)
        rows.append([F.draw(picture(d) if k in (0, FRAMES - 1) else faint, d, keypoints(d, k, ks, offs), scale)
                     for k in range(FRAMES)])
        print(d, "right hand moves", hand_moves(d, ks))
    w, h = rows[0][0].size
    top = 64
    out = Image.new("RGBA", (w * FRAMES, top + h * len(rows)), (30, 30, 30, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 8), "2x2 robot, walking form, work (welding), the rig: frames 1 and 8 over the standing picture, 2-7 "
            "over it faint. The right hand holds the torch.", fill="white", font=font)
    dr.text((10, 34), F.LEGEND, fill="white", font=font)
    for i, row in enumerate(rows):
        for k, im in enumerate(row):
            out.alpha_composite(im, (k * w, top + i * h))
        dr.text((8, top + i * h + 4), DIRS5[i], fill="yellow", font=font)
    p = HERE / "previews" / "robot2_rig_work.png"
    out.save(p)
    print(p, out.size)
    return p


def gif(scale: int = 2, hold: int = 4) -> Path:
    """The stick figures moving in the five drawn facings over the standing picture, faint; played twice, as the work
    plays in anim_robot2's GIFs. The west side will be the east side's drawings mirrored, so it isn't shown."""
    import check as ck
    font = ImageFont.truetype("arial.ttf", 16)
    ks = keys()
    cells = {}
    for d in DIRS5:
        offs = offsets(d, ks)
        faint = W.faint(picture(d), 0.5)
        fr = [F.draw(faint, d, keypoints(d, k, ks, offs), scale) for k in range(FRAMES)]
        cells[d] = ([fr[0]] * hold + fr[1:] + [fr[-1]] * hold) * 2
    w, h = next(iter(cells.values()))[0].size
    out = []
    for t in range(len(cells["south"])):
        im = Image.new("RGB", (len(DIRS5) * w, h + 22 + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((6, 4), "2x2 robot, walking form, work (welding), the rig over the standing picture; the right hand "
                "holds the torch", fill="white", font=font)
        for i, d in enumerate(DIRS5):
            x0, y0 = i * w, 26
            dr.text((x0 + 4, y0 + 2), d, fill=(200, 200, 160), font=font)
            im.paste(cells[d][t].convert("RGB"), (x0, y0 + 22))
        out.append(im)
    p = HERE / "previews" / "robot2_rig_work.gif"
    ck.save_gif(out, p, 1000 // 6)
    print(p, out[0].size, len(out), "frames")
    return p


# Henry, of the rig: "Yes, draw it". Drawn as the walking-to-flier rig was: PixelLab's skeleton call from the standing
# picture on the transforms' canvas. It ends on the standing pose, so it needs no bridge. The texts are Claude's; what a
# text names may appear, so the action names the torch and its spark, which the rig has no joints for.
DESC = W.DESC
ACTION = ("welds: it squats down low, its feet planted, leaning forward, and holds a small welding torch in its right "
          "hand down to the ground in front of it, a bright white spark flickering at the torch's tip as it moves the "
          "torch along a seam, its left hand resting on its knee; then it stands back up")
CLIP = F.A.CLIPS / "walking_work_rig"  # anim_robot2.py's clips: <facing>/<k>.png on the attacks' canvas, start left out
# Claude's read of the first draw: facing south and south-east the torch hand reaches toward the viewer and off the
# bottom of the canvas (the frames touch row 127 while crouched), the torch and its spark cut off; the canvas has 10 px
# under the feet. So those two are drawn again with the picture and the rig raised LIFT px; the first draws are kept in
# OUT/r1.
LIFT = {"south": 16, "south-east": 16}
# Henry: "looks good except for the puddle it makes on the ground in the south facing one". Facing south the spark
# spreads into a wide pool of white light on the ground. So south is drawn twice more (r3 and r4, seeds 1 and 2) with a
# text keeping the spark small at the torch's tip; the draw he saw is kept as r2.
ACTION_TAG = {
    "r3": ("welds: it squats down low, its feet planted, leaning forward, and holds a small welding torch in its right "
           "hand down to the ground in front of it, one tiny bright white spark flickering only at the torch's tip, the "
           "ground around it staying dark and plain, as it moves the torch along a seam, its left hand resting on its "
           "knee; then it stands back up"),
}
ACTION_TAG["r4"] = ACTION_TAG["r3"]
SEED_TAG = {"r3": 1, "r4": 2}


def draw_rig(directions: list[str], tag: str = "") -> None:
    """PixelLab's skeleton animation draws the 8 frames per facing from the standing picture: OUT/[tag/]<facing>/<k>.png,
    then the clip."""
    import json
    import pl
    from run_pl import to_img
    ks = keys()
    for d in directions:
        offs = offsets(d, ks)
        first = OUT / tag / d / "first_frame.png"
        first.parent.mkdir(parents=True, exist_ok=True)
        lift = LIFT.get(d, 0)
        im = Image.new("RGBA", (C, C), (0, 0, 0, 0))
        im.paste(picture(d), (0, -lift))
        im.save(first)

        def kp(k):
            return [dict(q, y=round(q["y"] - lift / C, 4)) for q in keypoints(d, k, ks, offs)]

        body = {"description": DESC, "action": ACTION_TAG.get(tag, ACTION), "direction": d, "view": "high top-down",
                "first_frame": pl.b64(first), "first_frame_keypoints": kp(0), "rig": F.rig(d),
                "keypoints": [kp(k) for k in range(FRAMES)], "template_id": "mannequin",
                "seed": SEED_TAG.get(tag, 1), "no_background": True}
        (OUT / tag / d / "request.json").write_text(json.dumps({k: v for k, v in body.items() if k != "first_frame"},
                                                         indent=1))
        r = pl.post("/animate-with-skeleton-v3", body, estimate=3, tag=f"robot2_walking_work_rig_{d}")
        j = pl.wait(r["background_job_id"])
        for i, x in enumerate(j["last_response"]["images"]):
            to_img(x).save(OUT / tag / d / f"{i}.png")
        print("drew", d, len(j["last_response"]["images"]), "frames, usage", j.get("usage"))
        print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")
        to_clip(d, tag)


def to_clip(d: str, tag: str = "") -> Path:
    """The drawn frames moved from the transforms' canvas onto the attacks' canvas, where anim_robot2.act_canvas puts
    the standing picture (its outline in the middle), the start left out: CLIP/<facing>/<k>.png."""
    st = Image.open(F.A.R.STANCE / f"{d}.png").convert("RGBA")
    x0, y0, x1, y1 = st.getbbox()
    w, h = x1 - x0, y1 - y0
    A_ = F.A.ACANVAS
    dx = (A_ - w) // 2 - (C // 2 - w // 2)
    dy = (A_ - h) // 2 - (F.A.GROUND - h + 1) + LIFT.get(d, 0)
    out = F.A.CLIPS / (CLIP.name + (f"_{tag}" if tag else "")) / d
    out.mkdir(parents=True, exist_ok=True)
    for old in out.glob("*.png"):
        old.unlink()
    for k in range(1, FRAMES):
        im = Image.open(OUT / tag / d / f"{k}.png").convert("RGBA")
        cv = Image.new("RGBA", (A_, A_), (0, 0, 0, 0))
        cv.paste(im, (dx, dy), im)
        cv.save(out / f"{k - 1}.png")
    print("clip", out, FRAMES - 1, "frames, moved", dx, dy)
    return out


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "sheet":
        sheet()
    elif cmd == "gif":
        gif()
    elif cmd == "draw":
        tags = [a for a in sys.argv[2:] if a in ACTION_TAG]
        draw_rig([a for a in sys.argv[2:] if a not in tags] or list(DIRS5), *tags[:1])
    elif cmd == "clip":
        for d_ in sys.argv[2:] or list(DIRS5):
            to_clip(d_)
    elif cmd == "keys":
        for k, p_ in enumerate(keys()):
            sk = pose(p_)
            print(k, {n: tuple(round(v, 1) for v in sk[n][1:]) for n in ("pelvis", "right_hand", "left_hand",
                                                                           "right_foot", "left_foot", "left_knee")})
    else:
        raise SystemExit(__doc__)
