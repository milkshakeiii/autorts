#!/usr/bin/env python3
"""The Megabeast's walk from one six-legged gait, drawn by PixelLab from a custom rig.

Henry, 2026-12-05: "It's not about the speed primarily it's more just the pattern of the
leg movement keeps changing with the six legs." PixelLab's walking template wrote each
direction's walk on its own, so each facing got its own gait. Here the gait is written
once (a tripod gait: front and back legs on one side step with the middle leg on the
other) and projected into each facing, and PixelLab's animate-with-skeleton-v3 draws the
frames from those poses, so every facing walks the same way. Timeboxed: "it's fine if we
just can't use six legged units."

    python skel_walk.py estimate [DIRECTION ...]   # the standing pose's joints (1 generation each)
    python skel_walk.py show                        # draws the joints on the standing images
    python skel_walk.py animate [DIRECTION ...]     # 8 walk frames (3 generations each)
    python skel_walk.py gif                         # previews/megabeast_skel_walk.gif
    python skel_walk.py north                       # step one: a straight north (2 generations)
    python skel_walk.py turn                        # step one: the other facings, no tail (3 generations)
    python skel_walk.py stances                     # previews/megabeast_stances.png, old and new

Step one of a rigged walk is a standing picture per facing that Henry likes and that
shows one body in one stance, so one rig fits them all. Henry, on the first five: "does
this thing have a bony tail appentage or not? let's just get rid of the bony tail
appentage. the north facing one is also angled too far east".

West-side facings are their east-side twins, flipped.
"""
from __future__ import annotations

import base64
import io
import json
import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw

import pl
from run_pl import DESC

HERE = Path(__file__).resolve().parent
SRC = HERE / "raw" / "pixellab" / "megabeast_l2" / "rotate"
OUT = HERE / "raw" / "pixellab" / "megabeast_l2" / "skel_walk"
DIRS = ["south", "south-east", "east", "north-east", "north"]
# PixelLab builds the rig from the east-facing image: six legs named by place (front,
# mid, hind) and side (near is the beast's right, toward the camera facing east), each a
# hip or shoulder, a knee or elbow, and a foot. The other facings reuse it.
# The tripod gait's two groups, half a cycle apart: left front, right middle, left hind.
GROUP_A = {("front", "far"), ("mid", "near"), ("hind", "far")}
MOVES = {"knee": 0.5, "elbow": 0.5, "foot": 1.0}
FRAMES = 8
# How far a foot reaches forward and back of where it stands, in pixels of the 96 px
# image, and how high it lifts: a walk frame then moves the body about 3 px, the
# template walk's stride facing east.
REACH = 6.0
LIFT = 4.0
# A high top-down view shortens north and south.
SHORTEN = 0.75
FORWARD = {"south": (0.0, 1.0), "south-east": (0.707, 0.707), "east": (1.0, 0.0),
           "north-east": (0.707, -0.707), "north": (0.0, -1.0)}


STANCE = HERE / "raw" / "pixellab" / "megabeast_l2" / "stance"
NO_TAIL = (" It has no tail: its body ends at the back in rounded plates, and nothing sticks out behind it but "
           "its hind legs. It stands still with all six legs straight under its body, three on each side, "
           "evenly spaced.")
# The order the turnaround returns its facings, from the south (run_pl.py's DIRS8).
ALL8 = ["south", "south-east", "east", "north-east", "north", "north-west", "west", "south-west"]


def to_img(x) -> Image.Image:
    b = x["base64"] if isinstance(x, dict) else x
    return Image.open(io.BytesIO(base64.b64decode(b))).convert("RGBA")


def north() -> None:
    """A straight north: PixelLab's single-image turn from the straight south, as the
    Dinosaur's north was made. It takes a 128 px canvas, so the 96 px picture is padded."""
    pad = Image.new("RGBA", (128, 128), (0, 0, 0, 0))
    pad.paste(Image.open(SRC / "south.png").convert("RGBA"), (16, 16))
    b = io.BytesIO(); pad.save(b, "PNG")
    body = {"from_image": {"type": "base64", "base64": base64.b64encode(b.getvalue()).decode(), "format": "png"},
            "image_size": {"width": 128, "height": 128}, "from_direction": "south", "to_direction": "north",
            "from_view": "high top-down", "to_view": "high top-down"}
    r = pl.post("/rotate", body, estimate=2, tag="stance_north_megabeast")
    if r.get("background_job_id"):
        r = pl.wait(r["background_job_id"])["last_response"]
    x = r.get("image") or (r.get("images") or [None])[0]
    STANCE.mkdir(parents=True, exist_ok=True)
    to_img(x).crop((16, 16, 112, 112)).save(STANCE / "north.png")
    Image.open(SRC / "south.png").save(STANCE / "south.png")
    print("saved north; usage", r.get("usage"))


def turn() -> None:
    """Every facing, turned from the south alone, with no tail. (The single-image turn's
    north came out plainer than the rest, with four legs, so it isn't given as a facing.)"""
    body = {"first_frame": pl.b64(STANCE / "south.png"), "first_frame_direction": "south",
            "description": DESC["megabeast"] + NO_TAIL, "no_background": True}
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag="stance_turn_megabeast")
    j = pl.wait(r["background_job_id"])
    for d, x in zip(ALL8, j["last_response"]["images"]):
        to_img(x).save(STANCE / f"turned_{d}.png")
    print("saved", len(j["last_response"]["images"]), "facings; usage", j.get("usage"))


def stances() -> None:
    """The five made facings before, and after (turned from the south with no tail), with
    the single-image turn's north beside them, on the ground's colour."""
    sc = 3
    rows = [("BEFORE", [(d, SRC / f"{d}.png") for d in DIRS]),
            ("AFTER", [(d, STANCE / f"turned_{d}.png") for d in DIRS] + [("north, single turn", STANCE / "north.png")])]
    sheet = Image.new("RGB", (96 * sc * 6, (96 * sc + 20) * 2), (150, 125, 90))
    dr = ImageDraw.Draw(sheet)
    dr.fontmode = "1"
    for row, (label, cells) in enumerate(rows):
        y = row * (96 * sc + 20)
        for i, (d, path) in enumerate(cells):
            im = Image.open(path).convert("RGBA").resize((96 * sc, 96 * sc), Image.NEAREST)
            bg = Image.new("RGBA", im.size, (150, 125, 90, 255)); bg.alpha_composite(im)
            sheet.paste(bg.convert("RGB"), (i * 96 * sc, y + 20))
            dr.text((i * 96 * sc + 6, y + 4), f"{label}: {d.upper()}", fill=(0, 0, 0))
    out = HERE / "previews" / "megabeast_stances.png"
    sheet.save(out)
    print("wrote", out)


def rig(direction: str) -> list[dict]:
    """The rig PixelLab built facing east, with which legs are near the camera set for the
    facing: facing south the front legs, facing north the hind ones."""
    joints = json.loads((OUT / "east" / "estimate.json").read_text())["rig"]
    out = []
    for j in joints:
        j = {k: j[k] for k in ("name", "parent", "side")}
        parts = j["name"].split("_")
        if len(parts) == 3 and parts[1] in ("near", "far") and direction in ("south", "north"):
            first = "front" if direction == "south" else "hind"
            j["side"] = "near" if parts[0] == first else "mid" if parts[0] == "mid" else "far"
        out.append(j)
    return out


def estimate(directions: list[str]) -> None:
    for d in directions:
        # Facing east PixelLab builds the rig from the image; the others place that rig,
        # given the east-facing image with its joints as the reference.
        body = {"images": [pl.b64(SRC / f"{d}.png")], "direction": d, "view": "high top-down",
                "description": DESC["megabeast"], "action": "walking on its six legs"}
        if d != "east":
            body["rig"] = rig("east")
            body["reference"] = {"image": pl.b64(SRC / "east.png"), "keypoints": rest("east")}
        r = pl.post("/estimate-custom-skeleton", body, estimate=1, tag=f"skel_estimate_{d}")
        j = pl.wait(r["background_job_id"])
        (OUT / d).mkdir(parents=True, exist_ok=True)
        (OUT / d / "estimate.json").write_text(json.dumps(j["last_response"], indent=1))
        print("estimated", d, "kind", j["last_response"].get("kind"), "usage", j.get("usage"))


def rest(d: str) -> list[dict]:
    """The standing pose's joints, as the estimate gave them."""
    lr = json.loads((OUT / d / "estimate.json").read_text())
    frame = lr["frames"][0]
    return frame["keypoints"] if isinstance(frame, dict) else frame


def walk_poses(d: str) -> list[list[dict]]:
    """Eight frames of the tripod gait: each foot pushes back along the facing while down,
    then swings forward lifted; its knee goes half as far and lifts more."""
    base = {k["label"]: k for k in rest(d)}
    fx, fy = FORWARD[d]
    fy *= SHORTEN
    frames = []
    for k in range(FRAMES):
        pose = []
        for label, kp in base.items():
            x, y = kp["x"] * 96, kp["y"] * 96
            parts = label.split("_")
            if len(parts) == 3 and parts[2] in MOVES:
                p = (k / FRAMES + (0.0 if (parts[0], parts[1]) in GROUP_A else 0.5)) % 1.0
                if p < 0.5:  # down, pushing back
                    off, lift = REACH * (1 - 4 * p), 0.0
                else:  # swinging forward, lifted
                    off, lift = REACH * (-1 + 4 * (p - 0.5)), LIFT * math.sin(math.pi * (p - 0.5) / 0.5)
                if MOVES[parts[2]] < 1.0:
                    off, lift = MOVES[parts[2]] * off, 1.2 * lift
                x, y = x + off * fx, y + off * fy - lift
            q = {"x": round(x / 96, 4), "y": round(y / 96, 4), "label": label}
            for extra in ("z_index", "depth"):
                if kp.get(extra) is not None:
                    q[extra] = kp[extra]
            pose.append(q)
        frames.append(pose)
    return frames


def draw_pose(im: Image.Image, pose: list[dict], scale: int = 4) -> Image.Image:
    im = im.convert("RGBA").resize((96 * scale, 96 * scale), Image.NEAREST)
    bg = Image.new("RGBA", im.size, (150, 125, 90, 255))
    bg.alpha_composite(im)
    dr = ImageDraw.Draw(bg)
    at = {k["label"]: (k["x"] * 96 * scale, k["y"] * 96 * scale) for k in pose}
    for j in rig("east"):
        if j["parent"] and j["name"] in at and j["parent"] in at:
            dr.line([at[j["parent"]], at[j["name"]]], fill=(255, 0, 0, 255), width=2)
    for label, (x, y) in at.items():
        c = (0, 160, 255, 255) if "_near_" in label else (0, 255, 0, 255) if "_far_" in label else (255, 255, 0, 255)
        dr.ellipse((x - 4, y - 4, x + 4, y + 4), fill=c)
    return bg


def show() -> None:
    for d in DIRS:
        if (OUT / d / "estimate.json").exists():
            poses = [rest(d)] + walk_poses(d)
            ims = [draw_pose(Image.open(SRC / f"{d}.png"), p, 3) for p in poses]
            sheet = Image.new("RGBA", (ims[0].width * len(ims), ims[0].height))
            for i, im in enumerate(ims):
                sheet.paste(im, (i * im.width, 0))
            sheet.save(OUT / d / "poses.png")
            print("drew", OUT / d / "poses.png")


def animate(directions: list[str]) -> None:
    for d in directions:
        body = {"description": DESC["megabeast"], "action": "walk", "direction": d, "view": "high top-down",
                "first_frame": pl.b64(SRC / f"{d}.png"), "first_frame_keypoints": rest(d), "rig": rig(d),
                "keypoints": walk_poses(d), "template_id": "dog", "seed": 1, "no_background": True}
        r = pl.post("/animate-with-skeleton-v3", body, estimate=3, tag=f"skel_walk_{d}")
        j = pl.wait(r["background_job_id"])
        imgs = j["last_response"]["images"]
        for i, im in enumerate(imgs):
            b = im["base64"] if isinstance(im, dict) else im
            Image.open(io.BytesIO(base64.b64decode(b))).save(OUT / d / f"walk_{i}.png")
        print("animated", d, len(imgs), "frames, usage", j.get("usage"))


def frames_for(d: str) -> list[Image.Image]:
    """A facing's walk frames; west-side facings are their east-side twins flipped."""
    twin = {"west": "east", "north-west": "north-east", "south-west": "south-east"}
    src = twin.get(d, d)
    ims = [Image.open(OUT / src / f"walk_{i}.png").convert("RGBA") for i in range(FRAMES)]
    return [im.transpose(Image.FLIP_LEFT_RIGHT) for im in ims] if d in twin else ims


def gif() -> None:
    order = ["south", "south-east", "east", "north-east", "north", "north-west", "west", "south-west"]
    scale, cell = 3, 96
    frames = []
    for k in range(FRAMES):
        sheet = Image.new("RGBA", (cell * scale * 4, cell * scale * 2), (150, 125, 90, 255))
        for n, d in enumerate(order):
            im = frames_for(d)[k].resize((cell * scale, cell * scale), Image.NEAREST)
            sheet.alpha_composite(im, ((n % 4) * cell * scale, (n // 4) * cell * scale))
        dr = ImageDraw.Draw(sheet)
        dr.fontmode = "1"
        for n, d in enumerate(order):
            dr.text(((n % 4) * cell * scale + 6, (n // 4) * cell * scale + 4), d.upper(), fill=(0, 0, 0))
        frames.append(sheet.convert("RGB"))
    out = HERE / "previews" / "megabeast_skel_walk.gif"
    frames[0].save(out, save_all=True, append_images=frames[1:], duration=100, loop=0)
    print("wrote", out)


if __name__ == "__main__":
    cmd, rest_args = sys.argv[1], sys.argv[2:]
    {"estimate": lambda: estimate(rest_args or DIRS), "show": show,
     "animate": lambda: animate(rest_args or DIRS), "gif": gif,
     "north": north, "turn": turn, "stances": stances}[cmd]()
