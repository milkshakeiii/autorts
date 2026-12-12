#!/usr/bin/env python3
"""The 3x3 pterosaur's animations in the air (design/art.md, "The 3x3 pterosaur").

Its flying pictures are PixelLab's turn given Henry's front and back (pterosaur.py STANCE, try a): south, south-east,
east, north-east and north, the west side the east mirrored, as the game draws it. Henry: "it will need to hover
since all flying units do in this RTS". Its flying loop, also its idle, is drawn as the beetle fliers' passed
(air_beetle1.py draw): PixMiniMax from text, from the flying picture and toward it as the last frame, 8 frames,
1 generation a facing, the text saying where it faces facing north and south.

    python air_pterosaur.py draw KIND.. [DIR ..]  # PixMiniMax from TEXT: OUT/<kind>/<facing>/<k>.png
    python air_pterosaur.py gif KIND              # previews/pterosaur_<kind>.gif: all eight facings at 10 fps
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

import pterosaur as P

HERE = Path(__file__).resolve().parent
OUT = HERE / "raw" / "pixellab" / "pterosaur" / "air"
DIRS5 = ["south", "south-east", "east", "north-east", "north"]
DIRS8 = ["south", "south-east", "east", "north-east", "north", "north-west", "west", "south-west"]
MIRROR = {"south-west": "south-east", "west": "east", "north-west": "north-east"}
# The flying pictures are 128 px, the pterosaur 98 px across and 73 tall in the middle (*Claude's measure*). Its
# wings beat up and down past that, so each is drawn on CANVAS px, the picture in the middle (*Claude's choice*).
CANVAS = 160
GROUND = (146, 124, 88, 255)
SUBJECT = ("a giant grey Quetzalcoatlus pterosaur with a long neck, a huge pointed beak, a small blue crest, broad "
           "dark grey leathery wings, two thin legs, and two brown leather straps crossing on its chest")
assert len(SUBJECT) <= 300
FLY_POSE = ("hovering upright in the air, its long neck raised, its leathery wings spread wide to either side in a "
            "shallow V, its two thin legs hanging down below it")
# Facing north and south the text says where it faces, as the beetle fliers' did (air_beetle1.py FACES).
FACES = {"north": ("It is seen from behind: its back is toward the viewer and it faces away, up the picture; it never "
                   "turns round. It "),
         "south": "It faces the viewer, down the picture, and keeps facing the viewer. It "}
# Claude's text, on the 1x1 beetle's flying loop (air_beetle1.py TEXT and STEADY): a big flier's wings beat
# slowly, once in the loop; its body rises and sinks once with the beat (Henry, of the 1x1's: north "jumps up and
# down too much", where it bobbed twice).
TEXT = {"hover": ("hovers in place in the air: its broad leathery wings make one slow, powerful beat, sweeping down "
                  "and then back up to where they started, while its body rises a little on the downstroke and "
                  "sinks back once; its long neck and head stay steady and keep facing the same way; its two legs "
                  "hang still; it stays on the same spot; no other effects")}
LOOPS = {"hover": True}  # does it end back on the flying picture?
GIFS = {"hover": ("flying loop", 3)}  # title, plays


def fly_picture(d: str) -> Image.Image:
    """The flying picture facing d, on CANVAS px, the west side the east mirrored."""
    im = Image.open(P.STANCE / f"{MIRROR.get(d, d)}.png").convert("RGBA")
    out = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    out.alpha_composite(im, ((CANVAS - im.width) // 2, (CANVAS - im.height) // 2))
    return out.transpose(Image.Transpose.FLIP_LEFT_RIGHT) if d in MIRROR else out


def fly_file(d: str) -> Path:
    p = OUT / "start" / f"{d}.png"
    if not p.exists():
        p.parent.mkdir(parents=True, exist_ok=True)
        fly_picture(d).save(p)
    return p


def _draw(kind: str, d: str, text: str, folder: str, seed: int | None = None) -> Path:
    """PixMiniMax draws kind facing d from text, from the flying picture, toward it as the last frame if the kind
    ends there: OUT/<folder>/<facing>/<k>.png, every image it returns (0 is the first frame)."""
    import pl
    from land_beetle1 import _post
    from run_pl import to_img
    body = {"first_frame": pl.b64(fly_file(d)), "description": FACES.get(d, "") + text, "frame_count": 8,
            "no_background": True, "direction": d, "view": "high top-down", "subject_description": SUBJECT,
            "initial_pose": FLY_POSE}
    if LOOPS[kind]:
        body["last_frame"] = pl.b64(fly_file(d))
    if seed is not None:
        body["seed"] = seed
    r = _post("/animate-pixminimax", body, 2, f"pterosaur_{folder}_{d}")
    j = pl.wait(r["background_job_id"])
    out = OUT / folder / d
    out.mkdir(parents=True, exist_ok=True)
    imgs = j["last_response"]["images"]
    for k, x in enumerate(imgs):
        to_img(x).save(out / f"{k}.png")
    print(folder, d, len(imgs), "images, usage", j.get("usage"), flush=True)
    return out


def draw(kinds: list[str], directions: list[str] | None = None) -> None:
    """Each kind from TEXT in each facing, at once: OUT/<kind>/<facing>/."""
    from concurrent.futures import ThreadPoolExecutor
    import pl
    jobs = [(k, d) for k in kinds for d in directions or DIRS5]
    with ThreadPoolExecutor(min(5, len(jobs))) as ex:
        list(ex.map(lambda kd: _draw(kd[0], kd[1], TEXT[kd[0]], kd[0]), jobs))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def frames_of(kind: str, d: str) -> list[Image.Image]:
    """A kind's frames facing d, the first frame left out (it is the flying picture), mirrored for the west side."""
    src = OUT / kind / MIRROR.get(d, d)
    fs = [Image.open(p).convert("RGBA") for p in sorted(src.glob("*.png"), key=lambda p: int(p.stem))][1:]
    return [f.transpose(Image.Transpose.FLIP_LEFT_RIGHT) for f in fs] if d in MIRROR else fs


def gif(kind: str, scale: int = 2) -> Path:
    """A kind in all eight facings, 4x2, at 10 fps, cut to the box every frame fits in."""
    title, plays = GIFS[kind]
    seqs = {d: frames_of(kind, d) * plays for d in DIRS8}
    boxes = [f.getbbox() for s in seqs.values() for f in s if f.getbbox()]
    x0, y0 = min(b[0] for b in boxes) - 4, min(b[1] for b in boxes) - 4
    x1, y1 = max(b[2] for b in boxes) + 4, max(b[3] for b in boxes) + 4
    cw, ch = (x1 - x0) * scale, (y1 - y0) * scale
    font = ImageFont.truetype("arial.ttf", 16)
    cols, top, pad = 4, 30, 6
    frames = []
    for t in range(max(len(s) for s in seqs.values())):
        f = Image.new("RGB", (cols * (cw + pad) + pad, top + 2 * (ch + 22 + pad)), (30, 30, 30))
        dr = ImageDraw.Draw(f)
        dr.text((pad, 6), f"3x3 pterosaur, {title}, PixMiniMax from text. x{scale}, 10 fps; the west side flipped "
                "from the east.", fill=(240, 240, 240), font=font)
        for i, d in enumerate(DIRS8):
            cx, cy = pad + (i % cols) * (cw + pad), top + (i // cols) * (ch + 22 + pad)
            dr.text((cx + 2, cy), d, fill=(200, 200, 160), font=font)
            cell = Image.new("RGBA", (CANVAS, CANVAS), GROUND)
            s = seqs[d]
            cell.alpha_composite(s[t % len(s)])
            f.paste(cell.crop((x0, y0, x1, y1)).resize((cw, ch), Image.NEAREST).convert("RGB"), (cx, cy + 22))
        frames.append(f)
    path = HERE / "previews" / f"pterosaur_{kind}.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=100, loop=0)
    print(path, frames[0].size, len(frames), "frames")
    return path


def motion(kind: str = "hover") -> None:
    """*Claude's measure* of a loop, facing by facing: how far its outline's top, bottom and middle move, frame by
    frame, from the flying picture's."""
    for d in DIRS5:
        base = np.asarray(fly_picture(d))[..., 3] > 0
        ys, xs = np.nonzero(base)
        b = (ys.min(), ys.max(), ys.mean())
        row = []
        for f in frames_of(kind, d):
            a = np.asarray(f)[..., 3] > 0
            ys, xs = np.nonzero(a)
            row.append(f"{ys.min() - b[0]:+d}/{ys.max() - b[1]:+d}/{ys.mean() - b[2]:+.1f}")
        print(d, "top/bottom/middle", " ".join(row))


if __name__ == "__main__":
    cmd, args = (sys.argv[1], sys.argv[2:]) if len(sys.argv) > 1 else ("", [])
    if cmd == "draw":
        kinds = [a for a in args if a in TEXT]
        draw(kinds, [a for a in args if a in DIRS8] or None)
    elif cmd == "gif":
        gif(args[0])
    elif cmd == "motion":
        motion(*args)
    else:
        print(__doc__)
