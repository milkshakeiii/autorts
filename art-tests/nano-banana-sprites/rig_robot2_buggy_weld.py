#!/usr/bin/env python3
"""The 2x2 robot's buggy form welding with its head, from one 3D rig, so every facing welds the same way.

Henry, of the welding arm drawn from rig_robot2_buggy_work.py (an arm out of the buggy's side, round its front wheel, to
the ground in front): "weird ghost pole pasted on, doesn't work. hmm.. I'm not sure, what should we do here?". Of
Claude's options he picked "Weld with its head": PixelLab drew the head on its pole well for the melee
(rig_robot2_buggy_melee.py, passed), the head being in the first picture, where the arm was not.

So the weld is the head-punch's rig with another path (Claude's numbers): the buggy stays still, and the head goes out
on its pole, slowly, dips down to the ground in front of the nose, holds there while it welds (the spark is the
action text's), and comes back. Its path is posed in 3D, (u forward, h up) on the buggy's middle line, from where the
head sits (u 6, h 28) to the ground ahead of the front axle (u 30), and put on the picture by the picture's own axes
from the front axle's middle (rig_robot2_buggy_work.axes: forward as its axles say, up as the camera projects height).
The head's pin is not quite where those axes put it at rest (Claude's measure: 2 to 5 px off, and 13 px low facing
north, which put the head among the front wheels there), so the head starts at its pin and the gap closes as it goes
out, gone by the ground. The pole's two joints are spread evenly between the neck and the head, as the punch's.

Henry, of the drawn weld: "south and north look good. the other ones have the head phasing through the body". Facing
south-east, east and north-east the head went out at the nose's height, through it. So those three have another path,
"over" (Claude's numbers): the head rises straight up, goes forward high over the nose, and comes down onto the ground
in front of it, the pole bent over the nose like a crane's arm while it welds; then back up over the nose and home.

    python rig_robot2_buggy_weld.py sheet [over]   # previews/robot2_rig_buggy_weld[_over].png: the stick figures, still
    python rig_robot2_buggy_weld.py gif [over]     # previews/robot2_rig_buggy_weld[_over].gif: moving, over the picture
    python rig_robot2_buggy_weld.py draw DIR.. [over]   # PixelLab draws the 8 frames per facing (3 generations each)
    python rig_robot2_buggy_weld.py clip DIR.. [over]   # the drawn weld as clips: clips/buggy_work_head[_over]
    python anim_robot2.py agif1 buggy work        # each facing's pick, these where AUSE picks "head"
"""
from __future__ import annotations

import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

import anim_robot2 as A
import rig3d as R
import rig_robot2 as W
import rig_robot2_buggy_melee as M
import rig_robot2_buggy_work as WK

HERE = Path(__file__).resolve().parent
OUT = A.R.TURNS / "rig_buggy_weld"
DIRS5 = W.DIRS5
FRAMES = 8
C = W.C
POLE = M.POLE
PARENT = M.PARENT
HEAD0 = (6.0, 28.0)  # where the head sits, (u, h), rig_robot2.skeleton(7)
# The head's path, frame by frame (Claude's numbers): half out at its own height; out and dipping; on the ground in
# front of the nose (its middle 5 px up, about its own radius) for three frames, nudging as it welds; half back and
# rising; home.
PATH = [HEAD0, (20.0, 28.0), (34.0, 17.0), (42.0, 5.0), (43.5, 5.0), (42.0, 5.0), (22.0, 24.0), HEAD0]
# Moves of the picture and the rig, left and up, so the head and its spark stay well inside the transforms' canvas
# (Claude's numbers, from report(): unmoved, the head comes within 7 px of the bottom facing south, 13 facing
# south-east, 19 of the right edge facing east); the clips move them back.
SHIFT = {"south": (0, 14), "south-east": (6, 10), "east": (8, 0)}
# "over": the head straight up; forward, high over the front axle; down on the ground in front of the nose for three
# frames, nudging as it welds; back up over the nose; home. The nose's top is about h 16 at the front axle, the front
# wheels reach u 37, so the head stays at h 38 or more until it's past them.
OVER_PATH = [HEAD0, (8.0, 42.0), (32.0, 40.0), (44.0, 6.0), (45.5, 5.0), (44.0, 6.0), (24.0, 42.0), HEAD0]
# While it's on the ground the pole's joints bend it over the nose (u, h): up from the neck, over the front axle, then
# down to the head; elsewhere they're spread evenly between the neck and the head.
OVER_BEND = {k: ((16.0, 40.0), (OVER_PATH[k][0] - 6.0, 34.0)) for k in (3, 4, 5)}
PATHS = {"": PATH, "over": OVER_PATH}
BENDS: dict[str, dict[int, tuple]] = {"": {}, "over": OVER_BEND}
OVER_DIRS = ("south-east", "east", "north-east")


def skeleton(k: int, tag: str = "") -> dict[str, tuple[str | None, float, float, float]]:
    """The buggy in 3D at frame k: the head on its path, the pole's joints between the neck and it, or bent."""
    sk = {n: (PARENT[n], *v[1:]) for n, v in W.skeleton(FRAMES - 1).items()}
    u, h = PATHS[tag][k]
    sk["head"] = (PARENT["head"], u, 0.0, h)
    _, nu, nv, nh = sk["neck"]
    bend = BENDS[tag].get(k)
    for i, n in enumerate(POLE, 1):
        t = i / 3
        sk[n] = (PARENT[n], *((bend[i - 1][0], nv, bend[i - 1][1]) if bend else
                              (nu + (u - nu) * t, nv, nh + (h - nh) * t)))
    return {n: sk[n] for n in PARENT}


def offsets(d: str) -> dict[str, tuple[float, float]]:
    proj = {n: (x, y) for n, (x, y, _) in R.project(d, skeleton(0), W.camera(d)).items()}
    pinned = W._pinned(proj, W.pins(d, "wh"))
    return {n: (pinned[n][0] - proj[n][0], pinned[n][1] - proj[n][1]) for n in proj}


def frame2d(d: str, k: int, off: dict | None = None, tag: str = "") -> dict[str, tuple[float, float]]:
    """Each joint on the picture at frame k: the buggy's where it's pinned, the head from its pin by the picture's
    axes, the pole's joints spread evenly between the neck and the head, or bent by the same axes."""
    off = off or offsets(d)
    pts = {n: (x + off[n][0], y + off[n][1]) for n, (x, y, _) in R.project(d, skeleton(k, tag), W.camera(d)).items()}
    (ax, ay), (fx, fy), _, per_h = WK.axes(d)
    at = lambda u, h: (ax + fx * (u - WK.FRONT[0]), ay + fy * (u - WK.FRONT[0]) - (h - WK.FRONT[1]) * per_h)
    pin, rest = W.pins(d, "wh")["head"], at(*HEAD0)
    path = PATHS[tag]
    gap = lambda u: 1 - min(max((u - HEAD0[0]) / (path[3][0] - HEAD0[0]), 0), 1)  # the pin's, closing going out
    on = lambda u, h: (at(u, h)[0] + (pin[0] - rest[0]) * gap(u), at(u, h)[1] + (pin[1] - rest[1]) * gap(u))
    pts["head"] = on(*path[k])
    (nx, ny), (hx, hy) = pts["neck"], pts["head"]
    bend = BENDS[tag].get(k)
    for i, n in enumerate(POLE, 1):
        pts[n] = on(*bend[i - 1]) if bend else (nx + (hx - nx) * i / 3, ny + (hy - ny) * i / 3)
    sx, sy = SHIFT.get(d, (0, 0))
    return {n: (x - sx, y - sy) for n, (x, y) in pts.items()}


def rig(d: str) -> list[dict]:
    return M.rig(d)


def keypoints(d: str, k: int, off: dict | None = None, tag: str = "") -> list[dict]:
    pts = frame2d(d, k, off, tag)
    z_of = {"near": 2, "mid": 1, "far": 0}
    a = math.radians(R.ANGLE[d] + W.camera(d)["turn"])
    fy, ly = math.sin(a), math.cos(a)
    sk = skeleton(k, tag)
    return [{"x": round(min(max(x / C, 0), 1), 4), "y": round(min(max(y / C, 0), 1), 4), "label": n,
             "z_index": z_of[M.side(d, n)],
             "depth": round(min(max(128 - 2.0 * (sk[n][1] * fy + sk[n][2] * ly), 0), 255), 1)}
            for n, (x, y) in pts.items()]


def picture(d: str) -> Image.Image:
    """The buggy picture on the transforms' canvas, moved SHIFT px left and up."""
    sx, sy = SHIFT.get(d, (0, 0))
    im = Image.new("RGBA", (C, C), (0, 0, 0, 0))
    im.paste(W.picture(d, "wh"), (-sx, -sy))
    return im


def report(d: str, tag: str = "") -> str:
    off = offsets(d)
    at = [frame2d(d, k, off, tag) for k in range(FRAMES)]
    head = [tuple(round(v) for v in f["head"]) for f in at]
    return f"{d}: head {head}, picture {picture(d).getbbox()}"


def sheet(tag: str = "", scale: int = 2) -> Path:
    """The stick figures, still: frames 1 and 8 over the buggy picture, 2 to 7 over it faint."""
    font = ImageFont.truetype("arial.ttf", 20)
    dirs = OVER_DIRS if tag == "over" else DIRS5
    rows = []
    for d in dirs:
        off = offsets(d)
        faint = W.faint(picture(d), 0.35)
        rows.append([M.draw(picture(d) if k in (0, FRAMES - 1) else faint, d, keypoints(d, k, off, tag), scale)
                     for k in range(FRAMES)])
        print(report(d, tag))
    w, h = rows[0][0].size
    top = 64
    out = Image.new("RGBA", (w * FRAMES, top + h * len(rows)), (30, 30, 30, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 8), "2x2 robot, buggy form, work (it welds with its head on the ground in front of it), the rig: "
            "frames 1 and 8 over the buggy picture, 2-7 over it faint.", fill="white", font=font)
    dr.text((10, 34), M.LEGEND, fill="white", font=font)
    for i, row in enumerate(rows):
        for k, im in enumerate(row):
            out.alpha_composite(im, (k * w, top + i * h))
        dr.text((8, top + i * h + 4), dirs[i], fill="yellow", font=font)
    p = HERE / "previews" / f"robot2_rig_buggy_weld{'_' + tag if tag else ''}.png"
    out.save(p)
    print(p, out.size)
    return p


def gif(tag: str = "", scale: int = 2, hold: int = 4) -> Path:
    """The stick figures moving in the drawn facings over the buggy picture, faint, at 10 fps as the attacks play;
    the west side will be the east side's drawings mirrored, so it isn't shown."""
    import check as ck
    font = ImageFont.truetype("arial.ttf", 16)
    dirs = OVER_DIRS if tag == "over" else DIRS5
    cells = {}
    for d in dirs:
        off = offsets(d)
        faint = W.faint(picture(d), 0.5)
        fr = [M.draw(faint, d, keypoints(d, k, off, tag), scale) for k in range(FRAMES)]
        cells[d] = [fr[0]] * hold + fr[1:] + [fr[-1]] * hold
    w, h = next(iter(cells.values()))[0].size
    out = []
    for t in range(len(cells[dirs[0]])):
        im = Image.new("RGB", (max(len(dirs), 4) * w, h + 22 + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((6, 4), "2x2 robot, buggy form, work: its head goes " + ("up on its pole (orange), over its nose and "
                "down" if tag == "over" else "out on its pole (orange)") + " to weld on the ground in front of it, the "
                "rig over the buggy picture, 10 fps", fill="white", font=font)
        for i, d in enumerate(dirs):
            x0, y0 = i * w, 26
            dr.text((x0 + 4, y0 + 2), d, fill=(200, 200, 160), font=font)
            im.paste(cells[d][t].convert("RGB"), (x0, y0 + 22))
        out.append(im)
    p = HERE / "previews" / f"robot2_rig_buggy_weld{'_' + tag if tag else ''}.gif"
    ck.save_gif(out, p, 100)
    print(p, out[0].size, len(out), "frames")
    return p


# Henry, of the rig: "Yes, draw it". Drawn as the head-punch was: PixelLab's skeleton call from the buggy picture on
# the transforms' canvas; it ends on the buggy, so it needs no bridge. The texts are Claude's; what a text names may
# appear, so the action names the pole, as the punch's did, and the welding spark.
DESC = A.SUBJECT["drive"]
ACTION = ("welds with its head: its small round head goes out forward, the way the buggy faces, on a thin straight "
          "metal pole, dips down to the ground in front of it and welds there, a bright white spark flickering where "
          "it touches the ground, then pulls back up into its place; the buggy itself stays still, all four wheels on "
          "the ground")
# Henry, of that: "the other ones have the head phasing through the body". The "over" text says the head goes up and
# over the nose, the pole bending over it.
ACTIONS = {"": ACTION, "over": (
    "welds with its head: its small round head rises straight up on a thin metal pole, reaches forward high over the "
    "front of the buggy and comes down onto the ground in front of it, the pole bent over the nose like a crane's "
    "arm, and welds there, a bright white spark flickering where it touches the ground, then lifts back up over the "
    "nose and settles into its place; the buggy itself stays still, all four wheels on the ground")}
CLIP = A.CLIPS / "buggy_work_head"  # anim_robot2.py's clips: <facing>/<k>.png on the attacks' canvas, start left out
SEED_TAG: dict[str, int] = {"over": 1}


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
        body = {"description": DESC, "action": ACTIONS[tag], "direction": d, "view": "high top-down",
                "first_frame": pl.b64(first), "first_frame_keypoints": keypoints(d, 0, off, tag), "rig": rig(d),
                "keypoints": [keypoints(d, k, off, tag) for k in range(FRAMES)], "template_id": "mannequin",
                "seed": SEED_TAG.get(tag, 1), "no_background": True}
        (OUT / tag / d / "request.json").write_text(json.dumps({k: v for k, v in body.items() if k != "first_frame"},
                                                         indent=1))
        for attempt in range(3):
            try:
                r = pl.post("/animate-with-skeleton-v3", body, estimate=3, tag=f"robot2_buggy_weld_rig_{d}")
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
    tags = [a for a in sys.argv[2:] if a in SEED_TAG]
    dirs_ = [a for a in sys.argv[2:] if a not in tags]
    tag_ = (tags or [""])[0]
    if cmd == "sheet":
        sheet(tag_)
    elif cmd == "gif":
        gif(tag_)
    elif cmd == "draw":
        draw_rig(dirs_ or list(OVER_DIRS if tag_ else DIRS5), tag_)
    elif cmd == "clip":
        for d_ in dirs_ or list(OVER_DIRS if tag_ else DIRS5):
            to_clip(d_, tag_)
    else:
        raise SystemExit(__doc__)
