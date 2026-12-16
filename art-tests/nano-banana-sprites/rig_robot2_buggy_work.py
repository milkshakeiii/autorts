#!/usr/bin/env python3
"""The 2x2 robot's buggy form welding in front of itself, from one 3D rig, so every facing reaches the same way.

Henry, of the welding drawn from text (anim_robot2.py, clips/buggy_work), where a small arm unfolds from the buggy's
side to the ground beside it: "unfortunately I think we need it to reach in front of the buggy in order to make sense".
Of a first rig, its arm folding out of the nose: "i actually liked the idea of the arm folding out of the side of the
car".

So the weld is posed once (Claude's numbers), as the head-punch was (rig_robot2_buggy_melee.py): the buggy is
rig_robot2.py's, its last frame, pinned to the buggy pictures, and stays still. A small arm of three joints (weld_root,
weld_elbow, weld_torch) lies folded along its right side, behind the front wheel; it swings out sideways, reaches
forward round the front wheel, and the torch's tip comes down onto the ground in front of the nose, holds there while
it welds, and folds back the same way. The right side is Claude's choice: the side toward the viewer facing
south-east, east and north-east (the west side mirrors them).

The arm is placed on the picture by the picture's own axes, from its pins: forward from the middle of its back axle to
the middle of its front one (54 px apart in the rig), sideways from its right front wheel to its left (32 px apart),
and up as the camera projects height. The rig's camera, fitted to the walking pictures, has the diagonal facings'
forward some 16 degrees off the buggy pictures' line, and foreshortens forward to 0.5 px a 3D px facing north and
north-east, where the pictures' axles say 0.85 (Claude's measure); a first try by it put the torch among the front
wheels.

    python rig_robot2_buggy_work.py sheet   # previews/robot2_rig_buggy_work.png: the stick figures, still
    python rig_robot2_buggy_work.py gif     # previews/robot2_rig_buggy_work.gif: moving, over the buggy picture
    python rig_robot2_buggy_work.py draw DIR..   # PixelLab draws the 8 frames per facing from the rig (3 generations each)
    python rig_robot2_buggy_work.py clip DIR..   # the drawn weld as anim_robot2.py's clips: clips/buggy_work_rig
    python anim_robot2.py agif1 buggy work        # each facing's pick, these where AUSE picks "rig"
"""
from __future__ import annotations

import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

import anim_robot2 as A
import rig3d as R
import rig_robot2 as W

HERE = Path(__file__).resolve().parent
OUT = A.R.TURNS / "rig_buggy_work"
DIRS5 = W.DIRS5
FRAMES = 8
C = W.C
ARM = ("weld_root", "weld_elbow", "weld_torch")
PARENT = dict(W.PARENT)
PARENT.update({"weld_root": "right_shoulder", "weld_elbow": "weld_root", "weld_torch": "weld_elbow"})
# The rig's buggy (rig_robot2.skeleton(7)): the front axle at u 30, h 9, its wheels at v +16 (left) and -16 (right);
# the back axle at u -24, h 15.5; its nose, where its feet lie, at u 30 to 34.
FRONT = (30.0, 9.0)
BACK = (-24.0, 15.5)
WHEEL_V = 16.0
# The arm in 3D, (u forward, v left, h up), frame by frame (Claude's numbers): folded along the right side behind the
# front wheel; swung out sideways; reaching round the wheel, the elbow up and out, the torch's tip on the ground in
# front of the nose, a little right of its middle, for four frames, jiggling as it welds; swung back out; folded.
ROOT = (16.0, -13.0, 15.0)
FOLDED = {"weld_elbow": (10.0, -13.0, 17.0), "weld_torch": (19.0, -13.0, 13.0)}
SWUNG = {"weld_elbow": (20.0, -25.0, 20.0), "weld_torch": (30.0, -28.0, 13.0)}
OUT_POSE = {"weld_elbow": (36.0, -26.0, 22.0), "weld_torch": (54.0, -8.0, 0.0)}
POSE_AT = [FOLDED, SWUNG, OUT_POSE, OUT_POSE, OUT_POSE, OUT_POSE, SWUNG, FOLDED]
JIGGLE = [0, 0, 0, 1.5, -1.0, 1.0, 0, 0]  # 3D px forward and back at the tip while it welds
# The torch reaches past the transforms' canvas facing south and south-east (off the bottom) and comes within 7 px of
# its right edge facing east, so there the picture and the rig are drawn SHIFT px (x, y) further left and up, as the
# head-punch's were raised (LIFT); the clips move them back.
SHIFT = {"south": (0, 18), "south-east": (8, 14), "east": (10, 0), "north-east": (6, 0)}


def arm3d(k: int) -> dict[str, tuple[float, float, float]]:
    """The arm's joints at frame k, (u, v, h)."""
    out = {"weld_root": ROOT}
    for n, (u, v, h) in POSE_AT[k].items():
        out[n] = (u + (JIGGLE[k] if n == "weld_torch" else 0), v, h)
    return out


def skeleton(k: int) -> dict[str, tuple[str | None, float, float, float]]:
    """The buggy in 3D at frame k, with the arm: name -> (parent, u, v, h)."""
    sk = {n: (PARENT[n], *v[1:]) for n, v in W.skeleton(FRAMES - 1).items()}
    for n, (u, v, h) in arm3d(k).items():
        sk[n] = (PARENT[n], u, v, h)
    return {n: sk[n] for n in PARENT}


def group(n: str) -> str:
    return "body" if n in W.BODY_KEYS else W.group("right_arm") if n in ARM else W.group(n)


def side(d: str, n: str) -> str:
    """The arm's side is the right arm's: near facing south-east, east and north-east, beside the body facing north
    and south."""
    return "mid" if group(n) == "body" else W.side(d, "right_arm" if n in ARM else n)


def offsets(d: str) -> dict[str, tuple[float, float]]:
    """Each joint's offset from the rig: pinned joint minus projected joint, on the buggy picture."""
    proj = {n: (x, y) for n, (x, y, _) in R.project(d, skeleton(0), W.camera(d)).items()}
    pinned = W._pinned(proj, W.pins(d, "wh"))
    return {n: (pinned[n][0] - proj[n][0], pinned[n][1] - proj[n][1]) for n in proj}


def axes(d: str) -> tuple[tuple[float, float], tuple[float, float], tuple[float, float], float]:
    """On the picture: the front axle's middle; a 3D px forward, a 3D px to the left, both as the picture's pins say;
    and px per 3D px up, as the camera projects it."""
    pn = W.pins(d, "wh")
    mid = lambda a, b: ((pn[a][0] + pn[b][0]) / 2, (pn[a][1] + pn[b][1]) / 2)
    back, front = mid("left_leg_wheel", "right_leg_wheel"), mid("left_arm_wheel", "right_arm_wheel")
    p = R.project(d, {"o": (None, 0.0, 0.0, 0.0), "h": (None, 0.0, 0.0, 1.0)}, W.camera(d))
    per_h = p["o"][1] - p["h"][1]
    du = FRONT[0] - BACK[0]
    # back to front on the picture, less the drop from the back hubs' height to the front's
    fwd = ((front[0] - back[0]) / du, (front[1] - back[1] - (BACK[1] - FRONT[1]) * per_h) / du)
    (lx, ly), (rx, ry) = pn["left_arm_wheel"], pn["right_arm_wheel"]
    left = ((lx - rx) / (2 * WHEEL_V), (ly - ry) / (2 * WHEEL_V))
    return front, fwd, left, per_h


def frame2d(d: str, k: int, off: dict | None = None) -> dict[str, tuple[float, float]]:
    """Each joint on the picture at frame k: the buggy's where it's pinned, the arm by the picture's axes from the
    front axle's middle."""
    off = off or offsets(d)
    pts = {n: (x + off[n][0], y + off[n][1]) for n, (x, y, _) in R.project(d, skeleton(k), W.camera(d)).items()}
    (ax, ay), (fx, fy), (lx, ly), per_h = axes(d)
    for n, (u, v, h) in arm3d(k).items():
        du, dh = u - FRONT[0], h - FRONT[1]
        pts[n] = (ax + fx * du + lx * v, ay + fy * du + ly * v - dh * per_h)
    sx, sy = SHIFT.get(d, (0, 0))
    return {n: (x - sx, y - sy) for n, (x, y) in pts.items()}


def rig(d: str) -> list[dict]:
    return [{"name": n, "parent": p, "side": side(d, n)} for n, p in PARENT.items()]


def keypoints(d: str, k: int, off: dict | None = None) -> list[dict]:
    pts = frame2d(d, k, off)
    z_of = {"near": 2, "mid": 1, "far": 0}
    a = math.radians(R.ANGLE[d] + W.camera(d)["turn"])
    fy, ly = math.sin(a), math.cos(a)
    sk = skeleton(k)
    return [{"x": round(min(max(x / C, 0), 1), 4), "y": round(min(max(y / C, 0), 1), 4), "label": n,
             "z_index": z_of[side(d, n)],
             "depth": round(min(max(128 - 2.0 * (sk[n][1] * fy + sk[n][2] * ly), 0), 255), 1)}
            for n, (x, y) in pts.items()]


def draw(im: Image.Image | None, d: str, kps: list[dict], scale: int = 3) -> Image.Image:
    """The stick figure, as rig_robot2.draw: body red with yellow joints (the bone from the right shoulder to the arm's
    root too), the welding arm orange with the torch's tip white; near limbs blue, far green, beside the body white; the back wheels' rims round their hubs, the front tyres
    ringed."""
    bg = Image.new("RGBA", (C * scale, C * scale), (150, 125, 90, 255))
    if im is not None:
        bg.alpha_composite(im.resize(bg.size, Image.NEAREST))
    dr = ImageDraw.Draw(bg)
    at = {q["label"]: (q["x"] * C * scale, q["y"] * C * scale, q["z_index"]) for q in kps}
    col = {"near": (30, 140, 255), "mid": (235, 235, 235), "far": (40, 200, 60)}
    for z in (0, 1, 2):
        for n, p in PARENT.items():
            if p and at[n][2] == z:
                (x0, y0, _), (x1, y1, _) = at[p], at[n]
                c = (255, 140, 0) if n in ARM[1:] else (230, 40, 40) if group(n) == "body" else col[side(d, n)]
                dr.line([(x0, y0), (x1, y1)], fill=c, width=3)
        for s in W.SIDES:
            hub = f"{s}_leg_wheel"
            if at[hub][2] == z:
                (tx, ty, _), (fx, fy, _), (cx, cy, _) = at[f"{hub}_top"], at[f"{hub}_front"], at[hub]
                loop = [(cx + (fx - cx) * math.cos(t) + (tx - cx) * math.sin(t),
                         cy + (fy - cy) * math.cos(t) + (ty - cy) * math.sin(t))
                        for t in (i * math.pi / 12 for i in range(24))]
                dr.line(loop + loop[:1], fill=(20, 20, 20), width=4)
                dr.line(loop + loop[:1], fill=col[side(d, hub)], width=2)
        for n, (x, y, zz) in at.items():
            if zz != z:
                continue
            if n.endswith("arm_wheel"):
                r = 3 * scale
                dr.ellipse((x - r, y - r, x + r, y + r), outline=(0, 0, 0), width=3)
                dr.ellipse((x - r + 3, y - r + 3, x + r - 3, y + r - 3), outline=col[side(d, n)], width=2)
            r = 5 if n == "weld_torch" else 3 + zz
            fill = (255, 255, 255) if n == "weld_torch" else (255, 220, 0) if group(n) == "body" \
                else col[side(d, n)]
            dr.ellipse((x - r, y - r, x + r, y + r), fill=fill, outline=(0, 0, 0))
    return bg


LEGEND = ("Red/yellow: the body. Orange: the welding arm, its torch's tip white. Blue: the near arm and leg. Green: the "
          "far. White: beside the body. The back wheels' rims round their hubs; the front tyres are rings.")


def picture(d: str) -> Image.Image:
    """The buggy picture on the transforms' canvas, moved SHIFT px left and up."""
    sx, sy = SHIFT.get(d, (0, 0))
    im = Image.new("RGBA", (C, C), (0, 0, 0, 0))
    im.paste(W.picture(d, "wh"), (-sx, -sy))
    return im


def report(d: str) -> str:
    off = offsets(d)
    at = [frame2d(d, k, off) for k in range(FRAMES)]
    tip = [tuple(round(v) for v in f["weld_torch"]) for f in at]
    (ax, ay), f, lft, per_h = axes(d)
    sx, sy = SHIFT.get(d, (0, 0))
    bb = picture(d).getbbox()
    xs = [x for fr in at for n, (x, y) in fr.items() if n in ARM]
    ys = [y for fr in at for n, (x, y) in fr.items() if n in ARM]
    return (f"{d}: torch tip {tip}, arm within x {min(xs):.0f}-{max(xs):.0f} y {min(ys):.0f}-{max(ys):.0f}, picture "
            f"{bb}, front axle middle ({ax - sx:.0f}, {ay - sy:.0f}), forward ({f[0]:.2f}, {f[1]:.2f}), left "
            f"({lft[0]:.2f}, {lft[1]:.2f}), up {per_h:.2f}")


def sheet(scale: int = 2) -> Path:
    """The stick figures, still: frames 1 and 8 over the buggy picture, 2 to 7 over it faint."""
    font = ImageFont.truetype("arial.ttf", 20)
    rows = []
    for d in DIRS5:
        off = offsets(d)
        faint = W.faint(picture(d), 0.35)
        rows.append([draw(picture(d) if k in (0, FRAMES - 1) else faint, d, keypoints(d, k, off), scale)
                     for k in range(FRAMES)])
        print(report(d))
    w, h = rows[0][0].size
    top = 64
    out = Image.new("RGBA", (w * FRAMES, top + h * len(rows)), (30, 30, 30, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 8), "2x2 robot, buggy form, work (it welds on the ground in front of it), the rig: frames 1 and 8 over "
            "the buggy picture, 2-7 over it faint.", fill="white", font=font)
    dr.text((10, 34), LEGEND, fill="white", font=font)
    for i, row in enumerate(rows):
        for k, im in enumerate(row):
            out.alpha_composite(im, (k * w, top + i * h))
        dr.text((8, top + i * h + 4), DIRS5[i], fill="yellow", font=font)
    p = HERE / "previews" / "robot2_rig_buggy_work.png"
    out.save(p)
    print(p, out.size)
    return p


def gif(scale: int = 2, hold: int = 4) -> Path:
    """The stick figures moving in the five drawn facings over the buggy picture, faint, at 10 fps as the attacks play;
    the west side will be the east side's drawings mirrored, so it isn't shown."""
    import check as ck
    font = ImageFont.truetype("arial.ttf", 16)
    cells = {}
    for d in DIRS5:
        off = offsets(d)
        faint = W.faint(picture(d), 0.5)
        fr = [draw(faint, d, keypoints(d, k, off), scale) for k in range(FRAMES)]
        cells[d] = [fr[0]] * hold + fr[1:] + [fr[-1]] * hold
    w, h = next(iter(cells.values()))[0].size
    out = []
    for t in range(len(cells["south"])):
        im = Image.new("RGB", (len(DIRS5) * w, h + 22 + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((6, 4), "2x2 robot, buggy form, work: an arm (orange) folds out of its right side and welds on the "
                "ground in front of it, the rig over the buggy picture, 10 fps", fill="white", font=font)
        for i, d in enumerate(DIRS5):
            x0, y0 = i * w, 26
            dr.text((x0 + 4, y0 + 2), d, fill=(200, 200, 160), font=font)
            im.paste(cells[d][t].convert("RGB"), (x0, y0 + 22))
        out.append(im)
    p = HERE / "previews" / "robot2_rig_buggy_work.gif"
    ck.save_gif(out, p, 100)
    print(p, out[0].size, len(out), "frames")
    return p


# Henry, of the rig: "Yes, draw it". Drawn as the head-punch was: PixelLab's skeleton call from the buggy picture on
# the transforms' canvas; it ends on the buggy, so it needs no bridge. The texts are Claude's; what a text names may
# appear, so the action names the arm, the torch and its spark, which the rig shows only as three joints. It says "its
# side", not which: the rig puts it on the right.
DESC = A.SUBJECT["drive"]
ACTION = ("welds: a small jointed metal arm swings out from its side, reaches forward around its front wheel and holds "
          "a welding torch to the ground in front of it, a bright white spark flickering at the torch's tip, then "
          "folds back into its side; the buggy itself stays still, all four wheels on the ground")
CLIP = A.CLIPS / "buggy_work_rig"  # anim_robot2.py's clips: <facing>/<k>.png on the attacks' canvas, start left out
SEED_TAG: dict[str, int] = {}


def draw_rig(directions: list[str], tag: str = "") -> None:
    """PixelLab's skeleton animation draws the 8 frames per facing from the buggy picture: OUT/[tag/]<facing>/<k>.png,
    then the clip."""
    import json
    import pl
    from run_pl import to_img
    for d in directions:
        off = offsets(d)
        first = OUT / tag / d / "first_frame.png"
        first.parent.mkdir(parents=True, exist_ok=True)
        picture(d).save(first)
        body = {"description": DESC, "action": ACTION, "direction": d, "view": "high top-down",
                "first_frame": pl.b64(first), "first_frame_keypoints": keypoints(d, 0, off), "rig": rig(d),
                "keypoints": [keypoints(d, k, off) for k in range(FRAMES)], "template_id": "mannequin",
                "seed": SEED_TAG.get(tag, 1), "no_background": True}
        (OUT / tag / d / "request.json").write_text(json.dumps({k: v for k, v in body.items() if k != "first_frame"},
                                                         indent=1))
        for attempt in range(3):
            try:
                r = pl.post("/animate-with-skeleton-v3", body, estimate=3, tag=f"robot2_buggy_work_rig_{d}")
                j = pl.wait(r["background_job_id"])
                break
            except RuntimeError as e:  # PixelLab's "Generation failed" 500s have passed on a retry
                if attempt == 2:
                    raise
                print("retrying", d, str(e)[:200])
        for i, x in enumerate(j["last_response"]["images"]):
            to_img(x).save(OUT / tag / d / f"{i}.png")
        print("drew", d, len(j["last_response"]["images"]), "frames, usage", j.get("usage"))
        print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")
        to_clip(d, tag)


def to_clip(d: str, tag: str = "") -> Path:
    """The drawn frames moved from the transforms' canvas onto the attacks' canvas, where anim_robot2.act_canvas puts
    the buggy picture (its outline in the middle), SHIFT undone, the start left out: CLIP/<facing>/<k>.png."""
    st = Image.open(A.R.STANCE_WH / f"{d}.png").convert("RGBA")
    x0, y0, x1, y1 = st.getbbox()
    w, h = x1 - x0, y1 - y0
    sx, sy = SHIFT.get(d, (0, 0))
    dx = (A.ACANVAS - w) // 2 - (C // 2 - w // 2) + sx
    dy = (A.ACANVAS - h) // 2 - (A.GROUND - h + 1) + sy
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
    if cmd == "sheet":
        sheet()
    elif cmd == "gif":
        gif()
    elif cmd == "draw":
        tags = [a for a in sys.argv[2:] if a in SEED_TAG]
        draw_rig([a for a in sys.argv[2:] if a not in tags] or list(DIRS5), *tags[:1])
    elif cmd == "clip":
        for d_ in sys.argv[2:] or list(DIRS5):
            to_clip(d_)
    else:
        raise SystemExit(__doc__)
