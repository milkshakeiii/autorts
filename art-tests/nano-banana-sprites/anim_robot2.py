#!/usr/bin/env python3
"""The 2x2 robot's movement, in each of its three forms, from the standing pictures Henry passed (robot2.py): the
walking form's eight ("They pass"), the buggy's and the flier's ("those both look decent to me").

The walking form walks on two legs, so its walk is PixelLab's own walking template, as the raptor's, the scout's and
the 1x1 beetle's are (anim_raptor.py; design/rigging.md: the template was "very usable" for two legs). The buggy's
drive and the flier's hover have no legs to keep in step, so each is a PixMiniMax loop from text, from the standing
picture back to it, as the 2x2 beetle's wing beats were (anim_beetle2.py pmm). The texts are Claude's. The west side
is the east side mirrored, as the standing pictures are.

    python anim_robot2.py import             # the walking form's standing pictures as a PixelLab character
    python anim_robot2.py walk [DIR ...]     # PixelLab's walking template; default the 5 facings
    python anim_robot2.py fetch              # download the character's ZIP
    python anim_robot2.py clip KIND [DIR ...] [rN]  # a PixMiniMax loop (drive, hover); default the 5 facings
    python anim_robot2.py gif KIND           # previews/robot2_<kind>.gif, all eight facings
    python anim_robot2.py transform KIND [DIR ...] [rN]  # to_buggy or to_flier, from the walking form; default SE
    python anim_robot2.py tgif               # previews/robot2_transform.gif: there and back, each drawn facing
"""
from __future__ import annotations

import re
import sys
import time
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

import check as ck
import pl
import robot2 as R
import run_pl as P

HERE = Path(__file__).resolve().parent
UNIT, ROUTE = "robot2", "char"
DIRS5 = P.DIRS5
REROLL = re.compile(r"r\d+$")
CLIPS = R.TURNS / "clips"  # PixMiniMax loops: <kind>[_tag]/<facing>/<k>.png
STANCES = {"walk": R.STANCE, "drive": R.STANCE_WH, "hover": R.STANCE_FL}

P.DESC[UNIT] = R.TURN_TEXT
P.TEMPLATE[UNIT] = "mannequin"  # two legs, as the raptor's
# run_pl.py looks up a walk text for every unit; the walking template doesn't use it.
P.MOTION[UNIT] = ("walking forward on its two legs with even steps, legs alternating, its arms swinging a little, its "
                  "body level and its head steady")

# PixelLab takes at most 300 characters of subject_description.
BODY = "a chunky yellow robot: boxy yellow panels on a dark grey frame, a broad blue stripe on its chest, a small head"
SUBJECT = {"drive": BODY + ", folded into a drag-racing buggy: two big treaded tyres at the back, two small smooth "
                           "tyres at the front",
           "hover": BODY + ", flying as a quadcopter, its limbs stretched out in an X, a flat tyre at the end of each "
                           "as a rotor ringed with blue light: small smooth ones in front, big treaded ones behind"}
assert all(len(s) <= 300 for s in SUBJECT.values()), [len(s) for s in SUBJECT.values()]
POSE = {"drive": "folded into a buggy, all four wheels on the ground",
        "hover": "hovering in the air, its four limbs stretched out in an X, the four tyres lying flat"}
CLIP_TEXT = {
    # What the text names may appear, "not" or no (design/rigging.md), so it names no dust, smoke or exhaust.
    "drive": ("drives forward: its four wheels roll and turn steadily, the treads on the two big back wheels moving "
              "round; its body rocks gently on its suspension; its head and its blue stripe hold still; it stays on "
              "the same spot"),
    "hover": ("hovers in place in the air: its four flat tyres spin fast like rotors, the blue light in each rim "
              "shining steadily; its body bobs gently up and down; its arms and legs hold still, stretched out; it "
              "stays on the same spot"),
}
GIFS = {"walk": "walking form, walk: PixelLab's walking template", "drive": "buggy, drive: PixMiniMax from text",
        "hover": "flier, hover: PixMiniMax from text"}


def import_char(route: str = ROUTE) -> None:
    """The walking form's standing pictures as a PixelLab character: every direction is supplied, so the import
    draws nothing."""
    if UNIT in P.ids() and route in P.ids()[UNIT]:
        print("already imported", P.ids()[UNIT][route]["character_id"])
        return
    st = R.STANCE
    body = {"description": R.TURN_TEXT, "reference_image": pl.b64(st / "south.png"),
            "direction_images": {d: pl.b64(st / f"{d}.png") for d in P.DIRS8 if d != "south"},
            "view": "high top-down", "template_id": P.TEMPLATE[UNIT], "name": "2x2 robot, walking (standing pictures)",
            "no_background": True}
    r = pl.post("/create-character-v3", body, estimate=1, tag="robot2_import")
    j = pl.wait(r["background_job_id"])
    P.update_ids(lambda d: d.setdefault(UNIT, {}).__setitem__(route, {
        "character_id": r["character_id"], "import_usage": r.get("usage"), "import_job_usage": j.get("usage"),
        "view_px": R.CANVAS}))
    print("imported", r["character_id"], r.get("usage"), j.get("usage"))


def walk(directions: list[str] | None = None, tag: str = "") -> None:
    """PixelLab's walking template (run_pl.py's pixminimax-walking). A tag (rN) draws a reroll beside the first."""
    import_char()
    print(P.animate(UNIT, ROUTE, "walk", "pixminimax-walking", directions or DIRS5, tag=tag))
    P.fetch(UNIT, ROUTE)


def clip(kind: str, d: str, tag: str = "") -> Path:
    """One /animate-pixminimax loop, 8 frames, from the standing picture back to it, all four caption fields sent
    so nothing is read off the picture: clips/<kind>[_tag]/<d>/<k>.png."""
    text = CLIP_TEXT.get(f"{kind}_{tag}_{d}") or CLIP_TEXT.get(f"{kind}_{tag}") or CLIP_TEXT[kind]
    first = STANCES[kind] / f"{d}.png"
    body = {"first_frame": pl.b64(first), "last_frame": pl.b64(first), "description": text, "frame_count": 8,
            "no_background": True, "direction": d, "view": "high top-down", "subject_description": SUBJECT[kind],
            "initial_pose": POSE[kind]}
    for attempt in range(60):  # wait out a full queue, as run_pl.py's animate does
        try:
            r = pl.post("/animate-pixminimax", body, estimate=2, tag=f"robot2_{kind}{tag}_{d}")
            break
        except RuntimeError as e:
            if "HTTP 429" not in str(e) or attempt == 59:
                raise
            time.sleep(30)
    j = pl.wait(r["background_job_id"])
    out = CLIPS / (kind + (f"_{tag}" if tag else "")) / d
    out.mkdir(parents=True, exist_ok=True)
    imgs = j["last_response"]["images"]
    for k, x in enumerate(imgs[1:]):  # images[0] is the first frame, unchanged
        P.to_img(x).save(out / f"{k}.png")
    print(kind, tag, d, len(imgs) - 1, "frames, usage", r.get("usage"), j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")
    return out


# Henry, of the walk, drive and hover: "All pass". The transforms are the set's own feature (Henry: "a set of three
# wheeled->walking->flying that transform into each other (which is this set's unique characteristic)"). Each is a move
# between two passed pictures, so it's drawn as the 2x2 beetle's landing was finished (design/rigging.md, "A move
# between two pictures"): /animate-pixminimax with both ends pinned, the walking picture first and the other form's
# last, 12 frames and the steps in order, as the beetle's second take-off had. Each plays backwards for the way back;
# the flier's, backwards, is its landing (design/sprite-format.md: the take-off is the landing played backwards). A
# first try facing south-east (Claude's choice), before the rig: the robot's parts change shape, not only place.
# Claude's measure, facing south-east: the flier draws its tyres at the walking form's size, but the buggy's big back
# tyres are drawn about a third bigger than the walking form's leg tyres, so they grow on the way.
# One canvas holds both ends: TCANVAS px, the ground GROUND px down; the buggy stands where the walking form stands, and
# the flier hovers HOVER px up (Claude's number, the pterosaur's 24 px from feet to ground, design/sprite-format.md),
# each by its outline's middle.
TCANVAS, GROUND, HOVER = 128, 118, 24
TRANSFORMS = {"to_buggy": "drive", "to_flier": "hover"}
TSUBJECT = BODY + ("; it transforms: folded, it is a buggy with two big back wheels and two small front ones; flying, a "
                   "quadcopter with its limbs out in an X and a flat tyre rotor at the end of each")
assert len(TSUBJECT) <= 300, len(TSUBJECT)
TEXT_T = {
    "to_buggy": ("transforms into a drag-racing buggy, one step after another: first it crouches and leans forward; "
                 "then its legs fold back and up under its body, the big tyres on its lower legs swinging round to "
                 "become the two big back wheels; its arms fold forward and down, the small tyres on its forearms "
                 "becoming the two small front wheels; its body tips forward and lowers until it lies long and low "
                 "between the wheels; last it settles onto its four wheels as a buggy; it stays on the same spot"),
    "to_flier": ("transforms into a flying quadcopter and takes off, one step after another: first, still standing, it "
                 "spreads its arms out to the sides; then it lifts off the ground and rises, its legs swinging out "
                 "and back and its arms reaching forward until its four limbs stretch out in an X; the tyres on its "
                 "forearms and lower legs turn to lie flat at the ends of its limbs and spin like rotors, a ring of "
                 "blue light shining in each rim; last it hovers in the air; it stays on the same spot"),
}
TPOSE = "standing on its two legs, its arms at its sides"


def placed(src: Path, bottom: int) -> Image.Image:
    """A standing picture on the transforms' canvas, its outline's middle in the middle, its lowest pixel at bottom."""
    im = Image.open(src).convert("RGBA")
    im = im.crop(im.getbbox())
    out = Image.new("RGBA", (TCANVAS, TCANVAS), (0, 0, 0, 0))
    out.paste(im, (TCANVAS // 2 - im.width // 2, bottom - im.height + 1))
    return out


def ends(kind: str, d: str) -> tuple[Path, Path]:
    """The walking picture and the other form's, each on the transforms' canvas: clips/ends/<kind>_<d>_{0,1}.png."""
    folder = CLIPS / "ends"
    folder.mkdir(parents=True, exist_ok=True)
    first, last = folder / f"{kind}_{d}_0.png", folder / f"{kind}_{d}_1.png"
    placed(R.STANCE / f"{d}.png", GROUND).save(first)
    placed(STANCES[TRANSFORMS[kind]] / f"{d}.png", GROUND - (HOVER if kind == "to_flier" else 0)).save(last)
    return first, last


def transform(kind: str, d: str, tag: str = "") -> Path:
    """One transform, 12 frames, both ends pinned: clips/<kind>[_tag]/<d>/<k>.png."""
    text = TEXT_T.get(f"{kind}_{tag}_{d}") or TEXT_T.get(f"{kind}_{tag}") or TEXT_T[kind]
    first, last = ends(kind, d)
    body = {"first_frame": pl.b64(first), "last_frame": pl.b64(last), "description": text, "frame_count": 12,
            "no_background": True, "direction": d, "view": "high top-down", "subject_description": TSUBJECT,
            "initial_pose": TPOSE}
    for attempt in range(60):
        try:
            r = pl.post("/animate-pixminimax", body, estimate=2, tag=f"robot2_{kind}{tag}_{d}")
            break
        except RuntimeError as e:
            if "HTTP 429" not in str(e) or attempt == 59:
                raise
            time.sleep(30)
    j = pl.wait(r["background_job_id"])
    out = CLIPS / (kind + (f"_{tag}" if tag else "")) / d
    out.mkdir(parents=True, exist_ok=True)
    imgs = j["last_response"]["images"]
    for k, x in enumerate(imgs[1:]):
        P.to_img(x).save(out / f"{k}.png")
    print(kind, tag, d, len(imgs) - 1, "frames, usage", r.get("usage"), j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")
    return out


def tgif(scale: int = 3, hold: int = 6) -> Path:
    """previews/robot2_transform.gif: each drawn transform, each facing drawn, as walking picture held, the transform,
    the other form's picture held, the transform backwards, the walking picture held. The west side mirrored."""
    cols = []
    for kind in TRANSFORMS:
        for d in ck.DIRS:
            base = ck.MIRROR_OF.get(d, d)
            tag = TUSE.get(kind, {}).get(base, TUSE.get(kind, {}).get("*", ""))
            clip_ = _frames(CLIPS / (kind + (f"_{tag}" if tag else "")) / base)
            if not clip_:
                continue
            a, z = (np.asarray(Image.open(p).convert("RGBA")) for p in ends(kind, base))
            seq = [a] * hold + clip_ + [z] * hold + clip_[::-1] + [a] * hold
            if base != d:
                seq = [f[:, ::-1] for f in seq]
            cols.append((f"{d}: {kind.replace('_', ' ')}" + (f" ({ck.SHORT[base]} flipped)" if base != d else ""), seq))
    n = min(len(s) for _, s in cols)
    per = 4
    rows = -(-len(cols) // per)
    cw, ch, TOP, PAD = TCANVAS * scale, TCANVAS * scale + 22, 22, 6
    big = ck.soldier.font(15)
    out = []
    for t in range(n):
        im = Image.new("RGB", (min(per, len(cols)) * (cw + PAD) + PAD, rows * (ch + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((PAD, 4), f"2x2 robot, transforms: PixMiniMax, both ends pinned. x{scale}, 10 fps",
                fill=(240, 240, 240), font=big)
        for i, (name, seq) in enumerate(cols):
            x0, y0 = PAD + (i % per) * (cw + PAD), 26 + PAD + (i // per) * (ch + PAD)
            dr.text((x0 + 2, y0 + 2), name, fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.GROUND)
            b_ = ck.up(seq[t], scale)
            im.paste(b_, (x0, y0 + TOP), b_)
        out.append(im)
    p = HERE / "previews" / "robot2_transform.gif"
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out), "frames")
    return p


TUSE: dict[str, dict[str, str]] = {}


def _frames(folder: Path) -> list[np.ndarray]:
    return [np.asarray(Image.open(folder / f"{k}.png").convert("RGBA")) for k in range(40)
            if (folder / f"{k}.png").exists()]


USE: dict[str, dict[str, str]] = {"walk": {"*": ""}, "drive": {"*": ""}, "hover": {"*": ""}}


def frames(kind: str) -> dict:
    """Each of the eight facings: its standing picture placed on the animation's canvas, its frames, its name; the
    west side mirrored from the east side's."""
    c = ck.load_char(UNIT, ROUTE) if kind == "walk" else None
    out = {}
    for d in ck.DIRS:
        base = ck.MIRROR_OF.get(d, d)
        tag = USE[kind].get(base, USE[kind]["*"])
        if kind == "walk":
            k = ck.canon("walk_pixminimax" + (f"_{tag}" if tag else ""))
            if not c or (k, base) not in c["anims"]:
                continue
            anim = c["anims"][(k, base)]
        else:
            anim = _frames(CLIPS / (kind + (f"_{tag}" if tag else "")) / base)
            if not anim:
                continue
        s = np.asarray(Image.open(STANCES[kind] / f"{base}.png").convert("RGBA"))
        s = s[slice(*np.nonzero(s[..., 3].any(1))[0][[0, -1]] + [0, 1]),
              slice(*np.nonzero(s[..., 3].any(0))[0][[0, -1]] + [0, 1])]
        ox, oy = ck._place_anim(s, anim)
        held = np.zeros_like(anim[0])
        held[oy:oy + s.shape[0], ox:ox + s.shape[1]] = s
        if base != d:
            anim, held = [f[:, ::-1] for f in anim], held[:, ::-1]
        out[d] = (held, anim, d + (f" ({ck.SHORT[base]} flipped)" if base != d else ""))
    return out


def gif(kind: str, scale: int = 3, hold: int = 5, reps: int = 3) -> Path | None:
    """One loop in all eight facings at 10 fps, each play starting from the standing picture held `hold` frames."""
    fr = frames(kind)
    if not fr:
        print("nothing drawn for", kind)
        return None
    seqs = {d: [held] * hold + anim * reps for d, (held, anim, _) in fr.items()}
    dirs = list(fr)
    H = max(s[0].shape[0] for s in seqs.values())
    W = max(s[0].shape[1] for s in seqs.values())
    cols, TOP, PAD = 4, 22, 6
    rows = (len(dirs) + cols - 1) // cols
    cw, ch = W * scale, H * scale + TOP
    big = ck.soldier.font(15)
    per = len(fr[dirs[0]][1])
    out = []
    for t in range(min(len(s) for s in seqs.values())):
        im = Image.new("RGB", (cols * (cw + PAD) + PAD, rows * (ch + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        k = 0 if t < hold else (t - hold) % per + 1
        dr.text((PAD, 4), f"2x2 robot, {GIFS[kind]}, frame {k}. x{scale}, 10 fps", fill=(240, 240, 240), font=big)
        for i, dd in enumerate(dirs):
            x0, y0 = PAD + (i % cols) * (cw + PAD), 26 + PAD + (i // cols) * (ch + PAD)
            dr.text((x0 + 2, y0 + 2), fr[dd][2], fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.GROUND)
            f = seqs[dd][t]
            fh, fw = f.shape[:2]
            b = ck.up(f, scale)
            im.paste(b, (x0 + (W - fw) * scale // 2, y0 + TOP + (H - fh) * scale // 2), b)
        out.append(im)
    p = HERE / "previews" / f"robot2_{kind}.gif"
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out), "frames")
    return p


if __name__ == "__main__":
    cmd, args = sys.argv[1], sys.argv[2:]
    tag = next((a for a in args if REROLL.fullmatch(a)), "")
    dirs = [a for a in args if a in P.DIRS8]
    if cmd == "import":
        import_char()
    elif cmd == "walk":
        walk(dirs or None, tag)
    elif cmd == "fetch":
        P.fetch(UNIT, ROUTE)
    elif cmd == "clip":
        for d in dirs or DIRS5:
            clip(args[0], d, tag)
    elif cmd == "gif":
        gif(args[0])
    elif cmd == "transform":
        for d in dirs or ["south-east"]:
            transform(args[0], d, tag)
    elif cmd == "tgif":
        tgif()
    else:
        raise SystemExit(__doc__)
