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
TEXT_T["to_buggy_r2"] = TEXT_T["to_buggy_r3"] = (
    "transforms into a drag-racing buggy, one step after another, its arms kept low the whole time and never raised: "
    "first it crouches and leans forward; then its legs fold back under its body and the big tyres on its lower legs "
    "swing round to become the two big back wheels, growing a little bigger in each frame; its arms fold forward and "
    "down by its sides, the small tyres on its forearms becoming the two small front wheels; its body tips forward and "
    "lowers until it lies long and low between the wheels; last it settles onto its four wheels as a buggy; it stays "
    "on the same spot")
# Henry, of the first try: "the transforms look pretty good. only problem is when the walk-to-car throws its hand up,
# the wheels suddenly become huge". In its frames 4 to 8 it raises both arms, a tyre held overhead in each, drawn at the
# buggy's back-wheel size (Claude's read). So r2 and r3 (one text twice) keep its arms low and grow the back wheels a
# little each frame, since the buggy draws them about a third bigger than the walking form does.
# Henry, of walking to flier: "south-east and south look good, but east and north-east need to agree with them". In
# those two it spreads both arms out to its sides, crouches down low, then springs up and snaps all four limbs out into
# the X at once, the tyres flat as rotors, and hovers; east tumbled and north-east spread its limbs slowly (Claude's
# read). So east and north-east are drawn again, twice each (r2 and r3, one text), with those steps spelled out.
TEXT_T["to_flier_r2"] = TEXT_T["to_flier_r3"] = (
    "transforms into a flying quadcopter and takes off, one step after another, facing the same way all through: "
    "first, still standing, it spreads both arms straight out to its sides; then it crouches down low, its arms still "
    "spread; then it springs up off the ground and at once its four limbs swing out into an X, arms forward and legs "
    "back, the tyres on its forearms and lower legs turning to lie flat at the ends of its limbs as rotors with a ring "
    "of blue light in each rim; last it hovers in the air; it stays on the same spot")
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


# Claude's read of r2 and r3 facing south-east: both keep the arms low and grow the back wheels over four or five
# frames. The other facings are drawn with that text as r2.
TUSE: dict[str, dict[str, str]] = {"to_buggy": {"*": "r2"},
                                   # Claude's picks of the redraws were east r2 and north-east r2. Henry: "Nope. One
                                   # is missing tires and one has the limbs go to the wrong side. Maybe try
                                   # rigging?" So east and north-east are drawn from rig_robot2_flier.py's rig.
                                   # Henry, of those: "they were blurry but I had another session fix them. it made a
                                   # west and a east separately, it looks like. the west has a missing tire problem,
                                   # but we can just flip the east." So east and north-east use that session's
                                   # frames, clips/to_flier_fixed, and the west side flips them as every clip here does.
                                   "to_flier": {"*": "", "east": "fixed", "north-east": "fixed"}}


def tgif1(kind: str, tag: str = "", scale: int = 4, hold: int = 6) -> Path:
    """previews/robot2_<kind>[_tag].gif: one transform, one draw, in each facing it's drawn in, there and back; with
    tag "use", each facing's pick in TUSE. Henry: "just one animation at a time please"."""
    cols = []
    for d in ck.DIRS:
        base = ck.MIRROR_OF.get(d, d)
        t_ = TUSE.get(kind, {}).get(base, TUSE.get(kind, {}).get("*", "")) if tag == "use" else tag
        clip_ = _frames(CLIPS / (kind + (f"_{t_}" if t_ else "")) / base)
        if not clip_:
            continue
        a, z = (np.asarray(Image.open(p_).convert("RGBA")) for p_ in ends(kind, base))
        seq = [a] * hold + clip_ + [z] * hold + clip_[::-1] + [a] * hold
        if base != d:
            seq = [f[:, ::-1] for f in seq]
        cols.append((d + (f" ({ck.SHORT[base]} flipped)" if base != d else "") + (f", {t_ or 'first'}" if tag == "use"
                                                                                     else ""), seq))
    per = min(4, len(cols))
    rows = -(-len(cols) // per)
    cw, TOP, PAD = TCANVAS * scale, 22, 6
    big = ck.soldier.font(15)
    out = []
    for t in range(min(len(s) for _, s in cols)):
        im = Image.new("RGB", (per * (cw + PAD) + PAD, rows * (cw + TOP + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        what = "each facing's pick" if tag == "use" else tag or "first draw"
        dr.text((PAD, 4), f"2x2 robot, {kind.replace('_', ' ')} ({what}) and back. x{scale}, 10 fps",
                fill=(240, 240, 240), font=big)
        for i, (name, seq) in enumerate(cols):
            x0, y0 = PAD + (i % per) * (cw + PAD), 26 + PAD + (i // per) * (cw + TOP + PAD)
            dr.text((x0 + 2, y0 + 2), name, fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + TOP + cw - 1], fill=ck.GROUND)
            b_ = ck.up(seq[t], scale)
            im.paste(b_, (x0, y0 + TOP), b_)
        out.append(im)
    p_ = HERE / "previews" / f"robot2_{kind}{f'_{tag}' if tag else ''}.gif"
    ck.save_gif(out, p_, 1000 // ck.FPS)
    print(p_, out[0].size, len(out), "frames")
    return p_

# The attacks, work and death of each form, as Henry asked for them (2026-12-13), each answer of Claude's options or
# his own words:
# - melee: "let's have the buggy punch with the head like it's one of those cartoon boxing fists on a spring. punch
#   and swipe work for the other two" (the walking form punches with a tyre fist; the flier swipes with a rotor);
# - ranged: "i think the blue lines and the tires together can all glow for a moment and then a blue bolt just first
#   from the center". The bolt is a projectile sprite of its own, so the texts name no bolt: what the text names may
#   appear (design/rigging.md);
# - special: "Siren" (a siren light pops up and flashes). Its colour is Claude's pick: amber, a work vehicle's beacon;
# - work: "Welding" (a small torch at a hand welds at the ground; the buggy and the flier reach down with an arm).
# The deaths are Claude's texts; the flier's burns up in the sky, Henry's rule for fliers (design/art.md).
# Each is a PixMiniMax clip from the standing picture on ACANVAS, its outline in the middle, so a reach has room;
# attacks and work end back on the standing picture. Facing north and south the text first says where it faces, as
# the raptor's did (anim_raptor.py ACT_FACES).
ACANVAS = 144
FORM_STANCE = {"walking": R.STANCE, "buggy": R.STANCE_WH, "flier": R.STANCE_FL}
FORM_SUBJECT = {"walking": BODY + ", standing on two legs and two arms, a small smooth tyre on each forearm and a big "
                                  "treaded tyre on each lower leg",
                "buggy": SUBJECT["drive"], "flier": SUBJECT["hover"]}
FORM_POSE = {"walking": TPOSE, "buggy": POSE["drive"], "flier": POSE["hover"]}
ACT_FACES = {"north": "It is seen from behind: its back is toward the viewer and it faces away, up the picture; it "
                      "never turns round. It ",
             "south": "It faces the viewer, down the picture, and keeps facing the viewer. It "}
# Where an action moves, its own words in place of STAY.
ASTAY: dict[tuple[str, str], str] = {("buggy", "work_r2"): "its wheels stay on the ground; it ends back where it started"}
STAY = {"walking": "its feet stay planted; it stays on the same spot",
        "buggy": "its wheels stay on the ground; it stays on the same spot",
        "flier": "it stays on the same spot in the air"}
GLOW = ("the broad blue stripe across its chest and its four tyres all light up and glow bright blue together for a "
        "moment, then the glow fades back to the starting colours as it jolts back a little")
SIREN = ("a small amber siren light pops up out of the top of its {where}, flashes and spins a few times, then sinks "
         "back down out of sight")
ATEXT = {
    ("walking", "melee"): "punches: it draws back one arm and throws a hard straight punch forward, the way it faces, "
                          "the tyre on its forearm leading like a fist, then pulls its arm back to the starting pose",
    ("buggy", "melee"): "punches with its head: its small boxy head shoots straight forward, the way it faces, on a "
                        "long coiled spring like a cartoon boxing glove, hits, then springs back into place",
    ("flier", "melee"): "swipes with a rotor: it swings one arm across in front of it in a fast sweep, the spinning "
                        "tyre at its end leading, then swings it back to the starting pose",
    ("walking", "ranged"): GLOW, ("buggy", "ranged"): GLOW, ("flier", "ranged"): GLOW,
    ("walking", "special"): SIREN.format(where="head"), ("buggy", "special"): SIREN.format(where="body"),
    ("flier", "special"): SIREN.format(where="body"),
    ("walking", "work"): "welds: it kneels and holds a small welding torch in one hand to the ground in front of it, "
                         "a bright white spark flickering at the torch's tip, then stands back up to the starting pose",
    ("buggy", "work"): "welds: a small arm unfolds from its side holding a welding torch to the ground beside it, a "
                       "bright white spark flickering at the torch's tip, then folds back away",
    ("flier", "work"): "welds: it reaches one arm down and holds a small welding torch to the ground below it, a "
                       "bright white spark flickering at the torch's tip, then lifts its arm back to the starting pose",
    ("walking", "death"): "breaks down: it shudders, smoke puffing from its joints, its arms go limp and it topples "
                          "over onto its side and lies still on the ground, broken",
    ("buggy", "death"): "breaks down: it shudders, smoke puffing from it, a front wheel comes off and its body slumps "
                        "down onto the ground, broken and still",
    ("flier", "death"): "dies in the air: struck hard, its rotors stop and their blue light goes out, it bursts into "
                        "flame, blackens and breaks apart into smoke and embers that scatter and fade, burning up in "
                        "the sky until nothing is left; it does not fall to the ground",
}
AKINDS = ("melee", "ranged", "special", "work", "death")
# Claude's read of the first round facing south-east: the buggy's head shoots out on a spring, every siren pops up and
# flashes, every form welds with sparks, and the deaths topple, shed a wheel or burn up as asked. But the walking
# form's ranged attack glows its whole body cyan, not only the stripe and the tyres. So r2 and r3 (one text twice)
# name what keeps its colour.
ATEXT[("walking", "ranged_r2")] = ATEXT[("walking", "ranged_r3")] = (
    "charges up: only the broad blue stripe across its chest and its four black tyres light up and glow bright blue "
    "together for a moment, while its yellow body panels, arms, legs and head keep their own yellow colour all the "
    "way; then the glow fades back to the starting colours as it jolts back a little")


def act_canvas(form: str, d: str) -> Path:
    """The standing picture on the attacks' canvas, its outline in the middle: clips/start/<form>_<d>.png."""
    im = Image.open(FORM_STANCE[form] / f"{d}.png").convert("RGBA")
    im = im.crop(im.getbbox())
    out = Image.new("RGBA", (ACANVAS, ACANVAS), (0, 0, 0, 0))
    out.paste(im, ((ACANVAS - im.width) // 2, (ACANVAS - im.height) // 2))
    p = CLIPS / "start" / f"{form}_{d}.png"
    p.parent.mkdir(parents=True, exist_ok=True)
    out.save(p)
    return p


def act(form: str, kind: str, d: str, tag: str = "") -> Path:
    """One attack, work or death, 8 frames, from the standing picture (and back to it, but for a death):
    clips/<form>_<kind>[_tag]/<d>/<k>.png."""
    text = ATEXT.get((form, f"{kind}_{tag}_{d}")) or ATEXT.get((form, f"{kind}_{tag}")) or ATEXT[(form, kind)]
    text = ACT_FACES.get(d, "") + text + ("" if kind == "death" else "; " + ASTAY.get((form, f"{kind}_{tag}"),
                                                                                       STAY[form]))
    first = act_canvas(form, d)
    body = {"first_frame": pl.b64(first), "description": text, "frame_count": 8, "no_background": True,
            "direction": d, "view": "high top-down",
            "subject_description": ASUBJECT.get((form, f"{kind}_{tag}_{d}")) or FORM_SUBJECT[form],
            "initial_pose": FORM_POSE[form]}
    if kind != "death":
        body["last_frame"] = pl.b64(first)
    for attempt in range(60):
        try:
            r = pl.post("/animate-pixminimax", body, estimate=2, tag=f"robot2_{form}_{kind}{tag}_{d}")
            break
        except RuntimeError as e:
            if "HTTP 429" not in str(e) or attempt == 59:
                raise
            time.sleep(30)
    j = pl.wait(r["background_job_id"])
    out = CLIPS / (f"{form}_{kind}" + (f"_{tag}" if tag else "")) / d
    out.mkdir(parents=True, exist_ok=True)
    imgs = j["last_response"]["images"]
    for k, x in enumerate(imgs[1:]):
        P.to_img(x).save(out / f"{k}.png")
    print(form, kind, tag, d, len(imgs) - 1, "frames, usage", j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")
    return out


# Claude's read of the walking form's ranged r2 and r3 facing south-east: r3 keeps the body yellow and glows the stripe
# and all four tyres; r2 glows the stripe and the forearm tyre. So r3 there, and the other facings drawn with that
# text as r2.
AUSE: dict[tuple[str, str], dict[str, str]] = {("walking", "ranged"): {"*": "r2", "south-east": "r3"}}
# Claude's read of the other facings: the ranged attack glows the whole of the walking form's back facing north (its
# stripe is out of sight there), the whole buggy facing south and the whole flier facing north. So each is drawn twice
# more naming what glows and what keeps its colour: walking north r4 and r5, buggy south and flier north r2 and r3.
_FADE = "; then the glow fades back to the starting colours as it jolts back a little"
ATEXT[("walking", "ranged_r4_north")] = ATEXT[("walking", "ranged_r5_north")] = (
    "charges up: only its four black tyres light up and glow bright blue together for a moment, while its yellow back "
    "panels, arms, legs and head keep their own yellow colour all the way" + _FADE)
ATEXT[("buggy", "ranged_r2_south")] = ATEXT[("buggy", "ranged_r3_south")] = (
    "charges up: only the blue stripe along its body and its four black tyres light up and glow bright blue together "
    "for a moment, while its yellow body panels and its head keep their own yellow colour all the way" + _FADE)
ATEXT[("flier", "ranged_r2_north")] = ATEXT[("flier", "ranged_r3_north")] = (
    "charges up: only the four flat tyre rotors at the ends of its limbs light up and glow bright blue together for a "
    "moment, while its yellow body, arms and legs keep their own yellow colour all the way" + _FADE)
# Claude's picks of those: walking north r4, which glows the tyres and keeps the back yellow (r5 drew a blue stripe on
# its back); buggy south r2, which glows the stripe and the tyres (r3 flickers off in the middle); flier north r2,
# which glows the rotors (r3 spreads big blue ripples round them).
AUSE[("walking", "ranged")]["north"] = "r4"
# Henry, of the walking form's ranged: "the back of the robot in the NE one doesn't make sense. we can just make it
# work like the N one". Facing north-east, the chest stripe showed on its back. So north-east is drawn twice more with
# north's text, which glows only the tyres and keeps the back yellow (r4 and r5).
ATEXT[("walking", "ranged_r4_north-east")] = ATEXT[("walking", "ranged_r5_north-east")] = \
    ATEXT[("walking", "ranged_r4_north")]
# Claude's pick: r5, whose tyres glow and whose body keeps its yellow, though the glow flickers off for a frame; r4
# glows brighter but flashes its tyres dark navy every few frames and rims the body in cyan.
AUSE[("walking", "ranged")]["north-east"] = "r5"
# Henry, of r5: "well now there's just no flash the momentary blink in the north one actually worked for me". Facing
# north, r4's second frame flashes the back panel: its top half turns flat cyan and a cyan rim lights round it, one
# frame. So north-east's r5 gets the same blink by script (back_flash), on the same frame: r5_flash.
FLASH_FILL, FLASH_RIM = np.array([8, 201, 253]), np.array([25, 186, 231])  # north r4's, sampled (Claude's measure)


def back_flash(src: Path, out: Path, k: int = 1) -> Path:
    """A clip with north's one-frame back-panel blink added at frame k: the biggest yellow patch, the box of the back,
    filled flat cyan over its top half, and a cyan rim drawn one pixel outside its dark outline, as north's r4 draws
    it. The other frames are copied."""
    from scipy import ndimage as nd
    out.mkdir(parents=True, exist_ok=True)
    for p_ in sorted(src.glob("*.png")):
        a = np.asarray(Image.open(p_).convert("RGBA")).copy()
        if int(p_.stem) == k:
            rgb = a[..., :3].astype(int)
            yellow = (a[..., 3] > 128) & (rgb[..., 0] >= 150) & (rgb[..., 1] >= 90) & (rgb[..., 2] < 110) & \
                (rgb[..., 0] - rgb[..., 2] >= 80)
            lab, n = nd.label(yellow)
            box = nd.binary_fill_holes(lab == 1 + int(np.argmax(nd.sum(yellow, lab, range(1, n + 1)))))
            ys = np.nonzero(box)[0]
            top = box & (np.arange(a.shape[0])[:, None] < ys.min() + (ys.max() - ys.min() + 1) * 0.5)
            rim = nd.binary_dilation(box, iterations=2) & ~nd.binary_dilation(box, iterations=1)
            a[..., :3][top] = FLASH_FILL
            a[..., :3][rim] = FLASH_RIM
            a[..., 3][rim] = 255
        Image.fromarray(a).save(out / p_.name)
    return out


AUSE[("walking", "ranged")]["north-east"] = "r5_flash"
AUSE[("buggy", "ranged")] = {"*": "", "south": "r2"}
AUSE[("flier", "ranged")] = {"*": "", "north": "r2"}
# Henry, of the flier's ranged: "SE and E agree. NE has an extra stripe appear, and N and S have a different pattern".
# Facing south-east and east the rotors and stripe glow once, steady, from the first frame, then go out; facing south
# they blinked three times; facing north they lit late, from the third frame; facing north-east a blue stripe showed on
# the body, which its standing picture has none of. So the three are drawn twice more (r4 and r5) naming one steady
# glow from the start and its end; north and north-east name only the rotors, and that no stripe appears.
_FL_END = ("hold one steady glow from the start for most of the animation, without flickering, blinking or dimming, "
           "while its yellow body, arms and legs keep their own yellow colour all the way{none}; then near the end "
           "the glow goes out, all together, and the rotors are black again as at the start, as it jolts back a little")
_FL_STEADY = {
    "south": "charges up: the broad blue stripe across its chest and the four flat tyre rotors at the ends of its "
             "limbs light up bright blue together and " + _FL_END.format(none=""),
    "north": "charges up: only the four flat tyre rotors at the ends of its limbs light up bright blue together and "
             + _FL_END.format(none=", and no stripe or other marking appears on its body")}
_FL_STEADY["north-east"] = _FL_STEADY["north"]
for _t in ("r4", "r5"):
    for _d, _x in _FL_STEADY.items():
        ATEXT[("flier", f"ranged_{_t}_{_d}")] = _x
# Claude's read: south r4 glows the stripe and rotors steadily from the second frame to the seventh and goes out in the
# last, as south-east does; r5 never goes out. All four tries facing north and north-east drew a blue stripe across
# the back: naming a stripe, even one that doesn't appear, puts one there. North r2's text, which names no stripe,
# kept the back yellow. So north and north-east are drawn twice more (r6 and r7) with its words and a steady glow from
# the start, and no stripe named.
_FL_ROTORS = ("charges up: only the four flat tyre rotors at the ends of its limbs light up bright blue together, from "
              "the very first frame, and hold one steady glow for most of the animation, without flickering, blinking "
              "or dimming, while its yellow body, arms and legs keep their own plain yellow colour all the way; then "
              "near the end the glow goes out, all four together, and they are black again as at the start, as it "
              "jolts back a little")
for _t in ("r6", "r7"):
    for _d in ("north", "north-east"):
        ATEXT[("flier", f"ranged_{_t}_{_d}")] = _FL_ROTORS
AUSE[("flier", "ranged")]["south"] = "r4"
# Claude's read of r6 and r7: facing north, r6 glows the rotors cyan, steady, from the first frame to the seventh and
# goes out in the last, its back plain yellow; r7 glows a darker blue and never quite matches. Facing north-east both
# still painted a blue band across the body; r7 also never goes out.
AUSE[("flier", "ranged")]["north"] = "r6"
# Henry, of the buggy's ranged: "hm, i think north and south need to agree with the others in terms of the flashing
# pattern". Facing south-east, east and north-east, the stripe and all four tyres glow together, steady, for five or six
# frames and then go out; facing south only the back tyres glowed, flickering, and facing north the glow flickered and
# never went out. So both are drawn twice more naming all four tyres, a steady glow and its end: south r4 and r5,
# north r2 and r3.
_STEADY = ("charges up: its blue stripe and all four of its black tyres, the two big back tyres and the two small front "
           "wheels, light up bright blue together and hold one steady glow for most of the animation, without "
           "flickering or dimming, while its yellow body panels and its head keep their own yellow colour all the way; "
           "then near the end the glow goes out, all four tyres together, and they are black again as at the start, as "
           "it jolts back a little")
for _t, _d in (("r4", "south"), ("r5", "south"), ("r2", "north"), ("r3", "north")):
    ATEXT[("buggy", f"ranged_{_t}_{_d}")] = _STEADY
# Claude's picks: south r4 and north r2, whose four tyres glow steadily from the first frame to the seventh and go out
# in the last; r5 and r3 never go out, and r3 flickers dark blue in its second frame.
AUSE[("buggy", "ranged")].update({"south": "r4", "north": "r2"})
# Henry, of those: "now north and south just need to move forward/back a bit like the others". Facing south-east, east
# and north-east the whole buggy slides forward, nose first, and back, as one piece (Claude's measure: east 0, 1, 3, 5,
# 7, 5, 3, 0 px a frame; south-east and north-east up to 6). So north's and south's frames are moved whole by script
# the same way, toward the nose (up the picture facing north, down it facing south), east's steps times 0.75, since
# the buggy drawn facing north or south is about three quarters as long on the picture as facing east (south 56 px
# and north 66 high, east 78 wide). No pixels are changed: r4_slide and r2_slide.
SLIDE = [round(0.75 * s) for s in (0, 1, 3, 5, 7, 5, 3, 0)]


def slide_ranged() -> None:
    """clips/buggy_ranged_r4_slide/south and _r2_slide/north: the picked frames moved whole toward the nose by SLIDE."""
    for d, tag, sign in (("south", "r4", 1), ("north", "r2", -1)):
        src = CLIPS / f"buggy_ranged_{tag}" / d
        out = CLIPS / f"buggy_ranged_{tag}_slide" / d
        out.mkdir(parents=True, exist_ok=True)
        for k, p_ in enumerate(sorted(src.glob("*.png"), key=lambda q: int(q.stem))):
            a = np.asarray(Image.open(p_).convert("RGBA"))
            dy = sign * SLIDE[k]
            rows = a[:-dy] if dy < 0 else a[a.shape[0] - dy:]  # the rows np.roll wraps round
            assert not (rows[..., 3] > 0).any(), (d, k, "would wrap")
            Image.fromarray(np.roll(a, dy, axis=0)).save(out / p_.name)
        print(d, tag, "moved", [sign * s for s in SLIDE])


AUSE[("buggy", "ranged")].update({"south": "r4_slide", "north": "r2_slide"})
# Henry, of the buggy's special: "fine xcept north where the position of the siren is different from the others".
# Facing south, south-east, east and north-east the dome pops up from the top of the rear box, on the blue stripe just
# behind the head; facing north it came up on the head itself. Seen from behind, that spot is below the head, on the
# stripe above the grille, nearest the viewer. So north is drawn twice more naming it: r2 and r3.
ATEXT[("buggy", "special_r2_north")] = ATEXT[("buggy", "special_r3_north")] = (
    "a small amber siren light pops up out of the top of the boxy rear of its body, on the blue stripe just behind its "
    "head, the part nearest the viewer, flashes and spins a few times, then sinks back down out of sight")
# Claude's read: both still light the head itself, with fiery glows. Claude's guess why: the text names the head. So
# three more (r4 to r6) name the spot without it, and the red dome flashing amber that the other facings drew.
ATEXT[("buggy", "special_r4_north")] = ATEXT[("buggy", "special_r5_north")] = ATEXT[("buggy", "special_r6_north")] = (
    "a small siren light, a red dome that flashes amber, pops up out of the middle of the blue stripe across its back, "
    "just above the rear grille, the part nearest the viewer, flashes and spins a few times, then sinks back down out "
    "of sight")
# Claude's read: all five still light the head itself (previews/robot2_buggy_special_north_tries.png). Asked how to fix
# it, Henry: "Paint by script". So north is its standing picture, held, with north-east's dome put on it frame by frame
# (paint_siren). A round dome looks the same from every side under this camera. Claude's choice of north-east's over
# south's: south's two flash frames wash the body yellow round the dome and its last frame leaves a red patch, while
# north-east's leaves the body as it is and is gone by the last frame. The dome is moved so its socket's bottom edge
# sits on the bottom of the blue band below the head (Claude's measure: north-east's dome x 62 to 71, socket bottom
# row 58; north's band x 58 to 84, rows 74 to 77, centred on x 71, as the head is).
SIREN_BOX = (60, 40, 76, 62)  # north-east's dome, x0, y0, x1, y1
# Henry, of it: "the south facing one shines visible light on the rest of the buggy whereas none of the others have that
# featrure. we should eitehr remove the lighting from south or add it to all the others"; asked which: "Remove from
# south". So south is painted the same way, the dome moved onto south's own dome (Claude's measure, the dome's red when
# fully up: south's x 68 to 75, rows 41 to 51; north-east's x 61 to 70, rows 45 to 56). The same measure put north's
# 1.5 px left of the head's middle, so it moves 1 px further right.
SIREN_SHIFT = {"north": (5, 19), "south": (6, -5)}


def paint_siren(d: str) -> Path:
    """clips/buggy_special_paint/<d>: d's standing picture with north-east's dome, frames 0 to 6 (it is gone in 7).
    The dome is what differs from north-east's standing picture inside SIREN_BOX, its biggest piece, holes and notches
    closed, less any of north-east's stripe blue."""
    from scipy import ndimage as nd
    ne = np.asarray(Image.open(act_canvas("buggy", "north-east")).convert("RGBA")).astype(int)
    base = np.asarray(Image.open(act_canvas("buggy", d)).convert("RGBA"))
    out = CLIPS / "buggy_special_paint" / d
    out.mkdir(parents=True, exist_ok=True)
    x0, y0, x1, y1 = SIREN_BOX
    dx, dy = SIREN_SHIFT[d]
    for k in range(8):
        a = base.copy()
        if k < 7:
            f = np.asarray(Image.open(CLIPS / "buggy_special" / "north-east" / f"{k}.png").convert("RGBA"))
            diff = (np.abs(f[..., :3].astype(int) - ne[..., :3]).sum(-1) > 60) | ((f[..., 3] > 128) != (ne[..., 3] > 128))
            box = np.zeros_like(diff)
            box[y0:y1, x0:x1] = True
            lab, n = nd.label(diff & box)
            m = lab == 1 + int(np.argmax(nd.sum(diff & box, lab, range(1, n + 1))))
            m = nd.binary_fill_holes(nd.binary_closing(m, iterations=1) | m) & box & (f[..., 3] > 128)
            fi = f[..., :3].astype(int)
            m &= ~((fi[..., 2] > fi[..., 0] + 40) & (fi.sum(-1) > 240))  # north-east's own stripe blue stays
            ys, xs = np.nonzero(m)
            a[ys + dy, xs + dx] = f[ys, xs]
            print(d, k, int(m.sum()), "px")
        Image.fromarray(a).save(out / f"{k}.png")
    return out


AUSE[("buggy", "special")] = {"*": "", "north": "paint", "south": "paint"}
# Henry, of the buggy's welding drawn from text: "unfortunately I think we need it to reach in front of the buggy in
# order to make sense", then of a rig with the arm out of its nose: "i actually liked the idea of the arm folding out
# of the side of the car". So it's rigged with the arm out of its side, reaching round the front wheel to the ground in
# front of it, and drawn by rig_robot2_buggy_work.py (Henry: "Yes, draw it"), its clips in clips/buggy_work_rig.
AUSE[("buggy", "work")] = {"*": "rig"}
# Henry, of that: "weird ghost pole pasted on, doesn't work. hmm.. I'm not sure, what should we do here?"; of Claude's
# options, "Weld with its head". So it's the head-punch's rig with the head dipping to the ground in front, drawn by
# rig_robot2_buggy_weld.py (Henry: "Yes, draw it"), its clips in clips/buggy_work_head.
AUSE[("buggy", "work")] = {"*": "head"}
# Henry, of that: "south and north look good.  the other ones have the head phasing through the body". So south-east,
# east and north-east are drawn again from the "over" rig, the head going up and over the nose, the pole bent like a
# crane's arm while it welds (Henry: "worth a shot but I'm worried it will look the same as the first one with the
# ghost pole"), their clips in clips/buggy_work_head_over.
AUSE[("buggy", "work")].update({d: "head_over" for d in ("south-east", "east", "north-east")})
# Henry, of that: "this isn't working. how about we just have the car bump forward and produce sparks." So r2 is drawn
# from text: a short bump forward and sparks. Where the sparks come from (its nose, against the ground) and their
# colours (welding's white and orange) are Claude's choice. It must move, so it isn't told it stays on the same spot.
ATEXT[("buggy", "work_r2")] = (
    "works: it bumps forward a short way, a quick little nudge the way it faces, and stops with a jolt; a shower of "
    "bright white and orange sparks bursts out from its front where its nose meets the ground and scatters, then it "
    "rolls back to where it started")
# Claude's read of r2: facing south-east, east and north-east it bumps forward 5 to 11 px and the sparks burst from
# its nose. Facing south it moves back up the picture and sideways instead; facing north the sparks burst from its back
# end and its body jerks sideways. So those two are drawn twice more, r3 and r4, naming which end is its front.
_BUMP = ("works: it bumps forward a short way, {way}, a quick little nudge, and stops with a jolt, without turning or "
         "sliding sideways; a shower of bright white and orange sparks bursts out from its front end, {front}, where "
         "its nose meets the ground, and scatters, then it rolls straight back to where it started")
for _t in ("r3", "r4"):
    ATEXT[("buggy", f"work_{_t}_south")] = _BUMP.format(
        way="toward the viewer, straight down the picture", front="the end nearest the viewer at the bottom of the "
        "picture, between its two small front wheels")
    ATEXT[("buggy", f"work_{_t}_north")] = _BUMP.format(
        way="away from the viewer, straight up the picture", front="the far end at the top of the picture, between "
        "its two small front wheels, not the big back wheels nearest the viewer")
    ASTAY[("buggy", f"work_{_t}")] = ASTAY[("buggy", "work_r2")]
# Claude's read: south r4 and north r3 burst their sparks from the nose; south r3 and north r4 tilt the buggy round as it
# goes. But none of the four goes forward: each slides sideways to the right, 10 to 16 px, and back.
AUSE[("buggy", "work")] = {"*": "r2", "south": "r4", "north": "r3"}
# Henry, of those: "Yeah, use a script. If we get that, I think this will work." Facing south-east, east and north-east
# the whole buggy bumps forward and back, its sparks flashing at the furthest point (Claude's measure, the tyres'
# shift: south-east up to 9 px at the third frame, north-east 14 at the fourth, east 6 at the second and then 4 behind
# where it started). Facing south and north the sparks flash at the fourth frame. So the script finds how far each of
# their frames slid from the standing picture (the shift that best lines up its dark pixels, the tyres and outlines,
# with the standing picture's), moves the frame back by that, and then forward by BUMP, toward the nose: down the
# picture facing south, up it facing north. BUMP is south-east's steps times 0.75, as SLIDE was east's, peaking at the
# fourth frame. No pixels are changed: r4_bump and r3_bump.
BUMP = [1, 3, 5, 7, 5, 3, 1, 0]


def _dark(a: np.ndarray) -> np.ndarray:
    return ((a[..., 3] > 0) & (a[..., :3].astype(int).sum(-1) < 200)).astype(np.float32)


def _body_shift(a: np.ndarray, st: np.ndarray, r: int = 20) -> tuple[int, int]:
    """How far frame a's buggy sits from the standing picture st's: the shift of st's dark pixels that most overlaps
    a's."""
    m, s = _dark(a), _dark(st)
    best = max(((np.roll(np.roll(s, dy, 0), dx, 1) * m).sum(), dx, dy)
               for dy in range(-r, r + 1) for dx in range(-r, r + 1))
    return best[1], best[2]


def _move(a: np.ndarray, ox: int, oy: int) -> np.ndarray:
    """Frame a moved whole by (ox, oy) on its canvas; nothing may fall off it."""
    h, w = a.shape[:2]
    out = np.zeros_like(a)
    to_ = np.s_[max(oy, 0):h + min(oy, 0), max(ox, 0):w + min(ox, 0)]
    out[to_] = a[max(-oy, 0):h + min(-oy, 0), max(-ox, 0):w + min(-ox, 0)]
    assert (out[..., 3] > 0).sum() == (a[..., 3] > 0).sum(), (ox, oy, "would cut")
    return out


def bump_work() -> None:
    """clips/buggy_work_r4_bump/south and _r3_bump/north: the picked frames' sideways slide taken out, then moved whole
    toward the nose by BUMP."""
    for d, tag, sign in (("south", "r4", 1), ("north", "r3", -1)):
        st = np.asarray(Image.open(act_canvas("buggy", d)).convert("RGBA"))
        src = CLIPS / f"buggy_work_{tag}" / d
        out = CLIPS / f"buggy_work_{tag}_bump" / d
        out.mkdir(parents=True, exist_ok=True)
        slid = []
        for k, p_ in enumerate(sorted(src.glob("*.png"), key=lambda q: int(q.stem))):
            a = np.asarray(Image.open(p_).convert("RGBA"))
            dx, dy = _body_shift(a, st)
            slid.append((dx, dy))
            Image.fromarray(_move(a, -dx, -dy + sign * BUMP[k])).save(out / p_.name)
        print(d, tag, "slid", slid, "moved forward", [sign * b for b in BUMP])


AUSE[("buggy", "work")].update({"south": "r4_bump", "north": "r3_bump"})
# Henry, of the flier's melee drawn from text: "we'll need to rig it. E/W looks about right". So it's rigged on east's
# move, the right arm sweeping its rotor round the front, and drawn by rig_robot2_flier_melee.py (Henry: "Yes, draw
# it"), its clips in clips/flier_melee_rig.
AUSE[("flier", "melee")] = {"*": "rig"}
# Henry, of that: "north and northeast can get a blue streak to match the others please". Both drawn twice more from
# the same rig, the text giving the streak more words (rig_robot2_flier_melee.py STREAK). Claude's read: r2 draws a
# bold blue arc behind the rotor in both, north-east's for two frames, north's from under the rotor round to above the
# body for four; r3's are smaller and fainter. So r2.
AUSE[("flier", "melee")].update({"north-east": "rig_r2", "north": "rig_r2"})
# Henry, of the walking form's siren: "no, I want to rethink that one, it's too boring. also blue stripes are randomly
# appearing places. let's have it point its arms outward and its head and the top tires glow together". The top tyres
# are the small ones on its forearms. The glow's bright blue is Claude's pick, the ranged attack's. The text names no
# stripe and says no new stripes appear, as the ranged's north text did: r2.
ATEXT[("walking", "special_r2")] = (
    "lights up: it lifts both arms straight out to its sides, pointing outward, and holds them there while its head "
    "and the two small tyres on its forearms light up and glow bright blue together for a moment; its yellow body "
    "panels, arms and legs keep their own yellow colour all the way and no new stripes or marks appear on it; then the "
    "glow fades back to the starting colours and it lowers its arms back to the starting pose")
# Claude's read of r2: facing south-east and east, the arms go out and the head and forearm tyres glow white-blue
# together. Facing south, the whole body washes pale cyan for two frames and the leg tyres glow too; facing north-east
# and north, a blue stripe shows across its back again. So south is drawn again naming what keeps its colour (r3), and
# north-east and north twice with a text naming only a plain yellow back, as the ranged's north text did (r3, r4).
_ARMS_OUT = ("lights up: it lifts both arms straight out to its sides, pointing outward, and holds them there while only "
             "its small head and the two small tyres on its forearms glow bright blue for a moment; ")
_ARMS_DOWN = "; then the glow fades and it lowers its arms back to the starting pose"
ATEXT[("walking", "special_r3_south")] = (
    _ARMS_OUT + "its yellow body panels, the blue stripe on its chest, its legs and the big tyres on its legs keep "
    "their own colours all the way" + _ARMS_DOWN)
ATEXT[("walking", "special_r3_north")] = ATEXT[("walking", "special_r4_north")] = \
    ATEXT[("walking", "special_r3_north-east")] = ATEXT[("walking", "special_r4_north-east")] = (
    _ARMS_OUT + "its plain yellow back panel, arms and legs keep their own yellow colour all the way" + _ARMS_DOWN)
# Claude's read of those: north-east r3 and r4 and north r4 keep the back plain yellow and glow the head and forearm
# tyres; north r3 washes the back pale cream. Facing south, r3 keeps the colours but glows only the eye slit, not the
# whole head as the other facings do. So south once more, naming the whole head (r4).
ATEXT[("walking", "special_r4_south")] = (
    "lights up: it lifts both arms straight out to its sides, pointing outward, and holds them there while its whole "
    "small head lights up all over like a lamp and the two small tyres on its forearms glow bright blue with it for a "
    "moment; its yellow body panels, the blue stripe on its chest, its legs and the big tyres on its legs keep their "
    "own colours all the way" + _ARMS_DOWN)
# Claude's read of south r4: the whole head lights, but pale yellow-white, like a lamp, not blue. So once more with the
# head glowing bright blue all over (r5).
ATEXT[("walking", "special_r5_south")] = (
    "lights up: it lifts both arms straight out to its sides, pointing outward, and holds them there while its whole "
    "small head and the two small tyres on its forearms light up and glow bright blue all over together for a moment; "
    "its yellow body panels, the blue stripe on its chest, its legs and the big tyres on its legs keep their own "
    "colours all the way" + _ARMS_DOWN)
# Claude's read of south r5: the whole head glows blue with the forearm tyres, but the big leg tyres glow too; naming
# them seems to wake them. So once more naming only what glows (r6).
ATEXT[("walking", "special_r6_south")] = (
    "lights up: it lifts both arms straight out to its sides, pointing outward, and holds them there while only two "
    "things glow bright blue together for a moment: its whole small head, and the two small tyres on its forearms. "
    "Nothing else on it changes colour" + _ARMS_DOWN)
# Claude's read of r6: the whole head and the forearm tyres glow blue for two frames and nothing else changes. Claude's
# picks: south r6; south-east and east r2; north-east r4, which glows over the same frames as south-east and north; north
# r4.
AUSE[("walking", "special")] = {"*": "r2", "south": "r6", "north-east": "r4", "north": "r4"}
# Henry: "pass except for east. in east, the legs lose a big piece of their armor (top half)". Standing, the hanging
# forearm hides the thigh; with the arm lifted, r2 draws it as a bare dark strut. So east is drawn twice more with a text
# naming the thighs' armour (r3, r4).
ATEXT[("walking", "special_r3_east")] = ATEXT[("walking", "special_r4_east")] = (
    "lights up: it lifts both arms straight out to its sides, pointing outward, and holds them there while only two "
    "things glow bright blue together for a moment: its whole small head, and the two small tyres on its forearms. "
    "Nothing else on it changes colour or shape: its legs stay as they are, each thigh covered in a thick yellow armour "
    "plate as big as the one on its shin, from its hip down to its knee" + _ARMS_DOWN)
# Claude's read: both keep the thigh armour; r3 glows only the head and forearm tyres, r4 its whole fists, and its thigh
# plates are thinner. Claude's pick: r3.
AUSE[("walking", "special")]["east"] = "r3"
# Henry, of r3: "now the gloves don't move with the arm". In r3 the big yellow glove stays hanging at the hip and only a
# thin arm with its tyre goes out; what Claude read as thigh armour was that glove. r4 moves the gloves with the arms and
# has a yellow plate on each thigh as wide as the shin, hip to knee; its fists glow blue with the tyres, as south-east's
# do. So r4.
AUSE[("walking", "special")]["east"] = "r4"
# Henry, of the walking form's welding drawn from text: "it's just a crouch, maybe rig it?" So it's rigged and drawn by
# rig_robot2_work.py (Henry: "Yes, draw it"), its clips in clips/walking_work_rig.
AUSE[("walking", "work")] = {"*": "rig"}
# Henry: "looks good except for the puddle it makes on the ground in the south facing one". South drawn twice more
# (rig_robot2_work.py r3, r4). Claude's read: r3's spark stays a small white flare at the torch's tip for two frames,
# though a 2-3 px dot is left on the ground as it stands; r4 hardly sparks. Claude's pick: r3.
AUSE[("walking", "work")]["south"] = "rig_r3"
# Henry, of the walking form's death: "it passes except for the extra blue on the bottom of the body in north". So north
# is drawn twice more with a text naming what keeps its yellow, as the ranged's north text did (r2, r3).
ATEXT[("walking", "death_r2_north")] = ATEXT[("walking", "death_r3_north")] = (
    "breaks down: it shudders, smoke puffing from its joints, its arms go limp and it topples over onto its side and "
    "lies still on the ground, broken; its yellow back panels, arms, legs and head keep their own yellow colour all "
    "the way")
# Claude's read: both still slump straight down and show blue at the bottom of the body, as if its chest stripe
# showed. So twice more falling forward, face down, away from the viewer, so only its plain back shows (r4, r5).
ATEXT[("walking", "death_r4_north")] = ATEXT[("walking", "death_r5_north")] = (
    "breaks down: it shudders, smoke puffing from its joints, its arms go limp and it falls forward onto its front, "
    "face down, away from the viewer, up the picture, and lies still on the ground, broken, only its plain yellow back "
    "showing")
# Claude's read: both slump straight down again, the blue showing where its front would be. So twice more toppling
# over sideways, as the other facings do (r6, r7).
ATEXT[("walking", "death_r6_north")] = ATEXT[("walking", "death_r7_north")] = (
    "breaks down: it shudders, smoke puffing from its joints, its arms go limp and it tips over sideways to the left of "
    "the picture, landing on its side and lying across the picture, still and broken; its yellow back keeps its own "
    "yellow colour all the way")
# Claude's read: r6 topples over sideways as the other facings do, its back yellow, the only blue on its upturned side,
# where the chest stripe wraps round (as in the east picture); r7 turns round as it falls and shows its chest. Claude's
# pick: r6.
AUSE[("walking", "death")] = {"*": "", "north": "r6"}
# Henry, of r6: "hm, it got worse, now two sides turn blue". Claude's read: as it lands its box shows blue on its left
# side and its underside. Claude's guess why: the subject text sent with every draw names "a broad blue stripe on its
# chest", and falling seen from behind shows the chest. So north is drawn with a subject that leaves the stripe out,
# the rest of it the same: twice with the first death text (r8, r9), twice with r6's sideways tip (r10, r11).
NO_STRIPE = FORM_SUBJECT["walking"].replace(", a broad blue stripe on its chest", "")
assert NO_STRIPE != FORM_SUBJECT["walking"]
ASUBJECT = {("walking", f"death_{t}_north"): NO_STRIPE for t in ("r8", "r9", "r10", "r11")}
# The flier's ranged facing north-east, after six tries that all painted a blue band across its body (see above): the
# subject text sent with every draw names the chest stripe, as the walking form's death's did. So north-east is drawn
# with the flier's subject leaving the stripe out, and r6's text (r8, r9).
FL_NO_STRIPE = FORM_SUBJECT["flier"].replace(", a broad blue stripe on its chest", "")
assert FL_NO_STRIPE != FORM_SUBJECT["flier"]
for _t in ("r8", "r9"):
    ASUBJECT[("flier", f"ranged_{_t}_north-east")] = FL_NO_STRIPE
    ATEXT[("flier", f"ranged_{_t}_north-east")] = _FL_ROTORS
# Claude's pick: r8, whose rotors glow cyan, steady, from the first frame to the seventh, its body plain yellow with no
# band, then go out in the last; r9's glow swells into big rings and shrinks back twice.
AUSE[("flier", "ranged")]["north-east"] = "r8"
# Henry, of those: "S and NE just need a tiny bit of movement and it should be good. you can probably just do that with
# a straightforward scipted edit". Claude's measure: facing south-east the whole flier rises 1, 2, 3, 3, 2, 2, 1 and 0
# px over the clip's frames and comes back down, facing north 1, 1, 2, 2, 2, 1, 1, 0, and facing east it shifts 1 px
# and moves its limbs a little; facing south and north-east it doesn't move at all. So south's and north-east's frames
# are moved whole by script, up by south-east's steps (RISE). No pixels are changed: r4_rise and r8_rise.
RISE = [1, 2, 3, 3, 2, 2, 1, 0]


def rise_ranged() -> None:
    """clips/flier_ranged_r4_rise/south and _r8_rise/north-east: the picked frames moved whole up by RISE."""
    for d, tag in (("south", "r4"), ("north-east", "r8")):
        src = CLIPS / f"flier_ranged_{tag}" / d
        out = CLIPS / f"flier_ranged_{tag}_rise" / d
        out.mkdir(parents=True, exist_ok=True)
        for k, p_ in enumerate(sorted(src.glob("*.png"), key=lambda q: int(q.stem))):
            Image.fromarray(_move(np.asarray(Image.open(p_).convert("RGBA")), 0, -RISE[k])).save(out / p_.name)
        print(d, tag, "risen", RISE)


AUSE[("flier", "ranged")].update({"south": "r4_rise", "north-east": "r8_rise"})
# Henry, of the flier's special (the siren, first drawn from text): "E and N pass. NE got a hallucinated stripe and S
# and SE got little fan blades and little sparks that we don't want". Claude's guess why: the text's "spins" draws
# the blades and "flashes" the sparks, and the subject sent with every draw names the chest stripe, as in the ranged.
# So north-east is drawn twice more with the same text and the subject leaving the stripe out, as the ranged's r8 was;
# south and south-east twice more with a text that says only that the dome blinks, a plain light, naming neither
# spinning nor flashing, nor what shouldn't appear (naming a stripe put one there). The light is on the head, where
# every facing drew it (r2, r3).
_SIREN_BLINK = ("a small amber siren light pops up out of the top of its head, a little round dome that blinks on and "
                "off a few times, glowing amber and then dark red, then sinks back down out of sight")
for _t in ("r2", "r3"):
    ASUBJECT[("flier", f"special_{_t}_north-east")] = FL_NO_STRIPE
    for _d in ("south", "south-east"):
        ATEXT[("flier", f"special_{_t}_{_d}")] = _SIREN_BLINK
AUSE[("flier", "special")] = {"*": ""}
# Claude's picks: south r3, whose dome pops up and blinks amber and dark red, then sinks, with no blades or sparks (r2's
# dome pops in and out, never lit, and the arms shift in one frame); south-east r3, the same, though its amber is
# dimmer (r2 throws yellow spark lines all round); north-east r2, no stripe, its dome blinking red and amber and gone
# by the last frame (r3's is still up in the last frame).
AUSE[("flier", "special")].update({"south": "r3", "south-east": "r3", "north-east": "r2"})
# Henry, of those: "unify the up-and-down movement and then it should be good". Claude's measure, the body's shift
# from the standing picture in each frame: facing south-east (r3) it rises 0, 1, 2, 2, 2, 1, 1 and 0 px and comes
# back down; facing north 0, 0, 1, 1, 1, 1, 0, 0; facing south, east and north-east it doesn't move. Claude's choice:
# every facing rises as south-east does, as the ranged's do (Henry asked for movement there). So each facing's frames
# are moved whole by script up by what makes its body's rise south-east's (SPECIAL_RISE): south-east isn't moved. No
# pixels are changed: <tag>_rise.
SPECIAL_RISE = [0, 1, 2, 2, 2, 1, 1, 0]
_SPECIAL_SRC = {d: AUSE[("flier", "special")].get(d, AUSE[("flier", "special")]["*"])
                for d in ("south", "south-east", "east", "north-east", "north")}


def rise_special() -> None:
    """clips/flier_special[_tag]_rise/<d>: each facing's picked frames moved whole up so that its body rises by
    SPECIAL_RISE, measured against the standing picture."""
    for d, tag in _SPECIAL_SRC.items():
        src = CLIPS / ("flier_special" + (f"_{tag}" if tag else "")) / d
        out = CLIPS / ("flier_special" + (f"_{tag}" if tag else "") + "_rise") / d
        out.mkdir(parents=True, exist_ok=True)
        st = np.asarray(Image.open(act_canvas("flier", d)).convert("RGBA"))
        moved = []
        for k, p_ in enumerate(sorted(src.glob("*.png"), key=lambda q: int(q.stem))):
            a = np.asarray(Image.open(p_).convert("RGBA"))
            oy = -SPECIAL_RISE[k] - _body_shift(a, st, 8)[1]
            moved.append(oy)
            Image.fromarray(_move(a, 0, oy)).save(out / p_.name)
        print(d, tag or "-", "moved", moved)


AUSE[("flier", "special")] = {d: (f"{t_}_rise" if t_ else "rise") for d, t_ in _SPECIAL_SRC.items()}
ATEXT[("walking", "death_r10_north")] = ATEXT[("walking", "death_r11_north")] = (
    "breaks down: it shudders, smoke puffing from its joints, its arms go limp and it tips over sideways to the left of "
    "the picture, landing on its side and lying across the picture, still and broken")
# Claude's read: all four keep the body yellow, the only bluish pixels the dark frame and the pale tyre hubs it already
# has. r8 and r9 sink straight down, arms splayed; r10 tips over sideways onto its side as the other facings do; r11
# crumples into a heap. Claude's pick: r10.
AUSE[("walking", "death")]["north"] = "r10"
# Henry, marking two spots on its last frame: "one tiny strip and one patch of blue paint missing at the marked spots",
# then "actually that strip should extend from the back to the front of the side, based on S SE and E", and, asked
# whether to paint it in by script or redraw: "Paint by script". Claude's read: facing north-east the blue square sits
# on the fallen body's darker side face, by the shoulder; the face's top edge meets the back and its bottom edge the
# chest, so the square runs from that top edge down to the bottom edge, as the stripe crosses the lying body facing
# south, south-east and east. Facing north the patch goes where he marked it, under the back's lower edge.
# paint_death() paints both, in the stripe's own two blues, light for lit yellow and dark for shaded, on the frames
# where the body lies (the clips walking_death_paint and walking_death_r10paint).
STRIPE_LIGHT, STRIPE_DARK = (43, 116, 212), (22, 84, 170)
PAINT_DEATH = {"north-east": ("", "paint", (6, 7)), "north": ("r10", "r10paint", (6, 7))}
# x0, x1, y0, y1 of Henry's patch facing north; frame 7 is frame 6 moved 4 px right, so the patch moves with it.
PAINT_NORTH = {6: (51, 55, 93, 96), 7: (55, 59, 93, 96)}


def _shade(p: np.ndarray) -> str:
    """'#' outline or grey, 'B' blue, 'L' lit yellow, 'D' shaded yellow, '.' clear."""
    r, g, b, al = (int(v) for v in p)
    lum = 0.3 * r + 0.59 * g + 0.11 * b
    if al == 0:
        return "."
    if b > r + 40 and b > g + 10 and lum > 60:
        return "B"
    if lum < 55 or (abs(r - g) < 30 and abs(g - b) < 40):
        return "#"
    if r > b + 60:
        return "L" if lum >= 150 else "D"
    return "#"


def paint_death() -> None:
    """Paints the stripe where Henry marked it missing on the walking form's death (PAINT_DEATH): facing north-east,
    each column of the blue square is run up through the shaded side face to its top edge and down to the outline
    below; facing north, PAINT_NORTH is filled. Outlines stay as they are."""
    for d, (src, dst, frames) in PAINT_DEATH.items():
        sdir = CLIPS / ("walking_death" + (f"_{src}" if src else "")) / d
        ddir = CLIPS / f"walking_death_{dst}" / d
        ddir.mkdir(parents=True, exist_ok=True)
        for k in range(8):
            a = np.array(Image.open(sdir / f"{k}.png").convert("RGBA"))
            if k in frames:
                cells = set()
                if d == "north":
                    x0, x1, y0, y1 = PAINT_NORTH[k]
                    cells = {(x, y) for x in range(x0, x1 + 1) for y in range(y0, y1 + 1)}
                else:
                    sq = [(x, y) for y in range(80, 96) for x in range(95, 108) if _shade(a[y, x]) == "B"]
                    for x in sorted({x for x, _ in sq}):
                        ys = [y for xx, y in sq if xx == x]
                        if len(ys) < 3:
                            continue
                        y = min(ys) - 1
                        while _shade(a[y, x]) == "D" and min(ys) - y <= 4:
                            cells.add((x, y))
                            y -= 1
                        y = max(ys) + 1
                        while _shade(a[y, x]) in "LD" and y - max(ys) <= 4:
                            cells.add((x, y))
                            y += 1
                n = 0
                for x, y in sorted(cells):
                    s = _shade(a[y, x])
                    if s in "LD":
                        a[y, x, :3] = STRIPE_LIGHT if s == "L" else STRIPE_DARK
                        n += 1
                print(d, k, "painted", n, "px")
            Image.fromarray(a).save(ddir / f"{k}.png")


AUSE[("walking", "death")]["north-east"] = "paint"
AUSE[("walking", "death")]["north"] = "r10paint"
# Henry, of the buggy's head-punch drawn from text: "it's have it be on a pole rather than a spring and let's have it be
# faster and fix the hallucinations. might need to rig." So it's rigged and drawn by rig_robot2_buggy_melee.py (Henry:
# "Yes, draw it"), its clips in clips/buggy_melee_rig; south-east's with a frame left out (_cut).
AUSE[("buggy", "melee")] = {"*": "rig", "south-east": "rig_cut"}


# The ranged glow is drawn cyan, which the team mask doesn't take, as the flier's rotor rings were (robot2.py
# glow_team), so it wouldn't change with the player's team. team_glow sets it, by script, to a ramp of the team blue,
# light for light and dark for dark, which the mask takes. Claude's read: so set, it reads less as light. Henry picks
# (glow_gif).
GLOW_LO, GLOW_HI = np.array([30, 95, 220]), np.array([120, 185, 255])


def team_glow(a: np.ndarray) -> np.ndarray:
    """A frame with its cyan glow set to the team blue's ramp, by lightness."""
    a = a.copy()
    rgb = a[..., :3].astype(int)
    r, g, b_ = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    glow = (a[..., 3] > 128) & (b_ >= 150) & (g >= 120) & (b_ - r >= 50) & (g - r >= 30) & ~ck.team_mask(a)
    light = ((rgb.sum(-1) / 3 - 90) / 150).clip(0, 1)[..., None]
    a[..., :3][glow] = (GLOW_LO + (GLOW_HI - GLOW_LO) * light).astype(np.uint8)[glow]
    return a


def glow_gif(d: str = "south-east", scale: int = 3, hold: int = 5) -> Path:
    """previews/robot2_ranged_glow.gif: each form's ranged attack facing d, as drawn (cyan) above and with the glow
    set to the team blue (team_glow) below."""
    cols = []
    for form in FORM_STANCE:
        tag = AUSE.get((form, "ranged"), {}).get(d, AUSE.get((form, "ranged"), {}).get("*", ""))
        fr = _frames(CLIPS / (f"{form}_ranged" + (f"_{tag}" if tag else "")) / d)
        st = np.asarray(Image.open(act_canvas(form, d)).convert("RGBA"))
        cols.append((form, [st] * hold + fr + [st] * hold))
    big = ck.soldier.font(15)
    cw, TOP, PAD = ACANVAS * scale, 22, 6
    out = []
    for t in range(len(cols[0][1])):
        im = Image.new("RGB", (3 * (cw + PAD) + PAD, 2 * (cw + TOP + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((PAD, 4), f"2x2 robot, ranged facing {d}: as drawn (top), glow set to the team blue (bottom). x{scale}",
                fill=(240, 240, 240), font=big)
        for i, (form, seq) in enumerate(cols):
            for j, f in enumerate((seq[t], team_glow(seq[t]))):
                x0, y0 = PAD + i * (cw + PAD), 26 + PAD + j * (cw + TOP + PAD)
                dr.text((x0 + 2, y0 + 2), f"{form}, {'as drawn' if j == 0 else 'team blue'}", fill=(200, 200, 160),
                        font=big)
                dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + TOP + cw - 1], fill=ck.GROUND)
                b2 = ck.up(f, scale)
                im.paste(b2, (x0, y0 + TOP), b2)
        out.append(im)
    p = HERE / "previews" / "robot2_ranged_glow.gif"
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out), "frames")
    return p


def agif(form: str, scale: int = 2, hold: int = 4) -> Path | None:
    """previews/robot2_<form>_acts.gif: in each facing drawn (the west side mirrored), the standing picture, then
    each kind in turn with the standing picture held between, the work twice, the death last and held."""
    cols = []
    for d in ck.DIRS:
        base = ck.MIRROR_OF.get(d, d)
        st = np.asarray(Image.open(act_canvas(form, base)).convert("RGBA"))
        seq, names = [st] * hold, ["standing"] * hold
        for kind in AKINDS:
            tag = AUSE.get((form, kind), {}).get(base, AUSE.get((form, kind), {}).get("*", ""))
            fr = _frames(CLIPS / (f"{form}_{kind}" + (f"_{tag}" if tag else "")) / base)
            if not fr:
                continue
            reps = 2 if kind == "work" else 1
            seq += fr * reps + ([fr[-1]] * 8 if kind == "death" else [st] * hold)
            names += [kind] * (len(fr) * reps) + (["death"] * 8 if kind == "death" else ["standing"] * hold)
        if len(seq) == hold:
            continue
        if base != d:
            seq = [f[:, ::-1] for f in seq]
        cols.append((d + (f" ({ck.SHORT[base]} flipped)" if base != d else ""), seq, names))
    if not cols:
        print("nothing drawn for", form)
        return None
    n = min(len(s) for _, s, _ in cols)
    per = 4
    rows = -(-len(cols) // per)
    cw, TOP, PAD = ACANVAS * scale, 22, 6
    ch = cw + TOP
    big = ck.soldier.font(15)
    out = []
    for t in range(n):
        im = Image.new("RGB", (min(per, len(cols)) * (cw + PAD) + PAD, rows * (ch + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((PAD, 4), f"2x2 robot, {form}: {cols[0][2][t]}. PixMiniMax from text, x{scale}, 10 fps",
                fill=(240, 240, 240), font=big)
        for i, (name, seq, _) in enumerate(cols):
            x0, y0 = PAD + (i % per) * (cw + PAD), 26 + PAD + (i // per) * (ch + PAD)
            dr.text((x0 + 2, y0 + 2), name, fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.GROUND)
            b_ = ck.up(seq[t], scale)
            im.paste(b_, (x0, y0 + TOP), b_)
        out.append(im)
    p = HERE / "previews" / f"robot2_{form}_acts.gif"
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out), "frames")
    return p


def agif1(form: str, kind: str, scale: int = 3, hold: int = 6) -> Path | None:
    """previews/robot2_<form>_<kind>.gif: one attack, work or death in each facing drawn (the west side mirrored), the
    standing picture held before and after it (a death's last frame held). Henry: "just one animation at a time
    please"."""
    cols = []
    for d in ck.DIRS:
        base = ck.MIRROR_OF.get(d, d)
        tag = AUSE.get((form, kind), {}).get(base, AUSE.get((form, kind), {}).get("*", ""))
        fr = _frames(CLIPS / (f"{form}_{kind}" + (f"_{tag}" if tag else "")) / base)
        if not fr:
            continue
        st = np.asarray(Image.open(act_canvas(form, base)).convert("RGBA"))
        seq = [st] * hold + fr + ([fr[-1]] * hold * 2 if kind == "death" else [st] * hold)
        if base != d:
            seq = [f_[:, ::-1] for f_ in seq]
        cols.append((d + (f" ({ck.SHORT[base]} flipped)" if base != d else ""), seq))
    if not cols:
        print("nothing drawn for", form, kind)
        return None
    per = min(4, len(cols))
    rows = -(-len(cols) // per)
    cw, TOP, PAD = ACANVAS * scale, 22, 6
    big = ck.soldier.font(15)
    out = []
    for t in range(min(len(s_) for _, s_ in cols)):
        im = Image.new("RGB", (per * (cw + PAD) + PAD, rows * (cw + TOP + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        how = "drawn from a 3D rig" if "rig" in AUSE.get((form, kind), {}).values() else "PixMiniMax from text"
        dr.text((PAD, 4), f"2x2 robot, {form} form, {kind}: {how}. x{scale}, 10 fps",
                fill=(240, 240, 240), font=big)
        for i, (name, seq) in enumerate(cols):
            x0, y0 = PAD + (i % per) * (cw + PAD), 26 + PAD + (i // per) * (cw + TOP + PAD)
            dr.text((x0 + 2, y0 + 2), name, fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + TOP + cw - 1], fill=ck.GROUND)
            b_ = ck.up(seq[t], scale)
            im.paste(b_, (x0, y0 + TOP), b_)
        out.append(im)
    p = HERE / "previews" / f"robot2_{form}_{kind}.gif"
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out), "frames")
    return p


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
    elif cmd == "tgif1":  # tgif1 KIND [rN | use]
        tgif1(args[0], "use" if "use" in args else tag)
    elif cmd == "act":  # act FORM KIND.. [DIR ..] [rN]
        kinds = [a for a in args[1:] if a in AKINDS] or list(AKINDS)
        for kind in kinds:
            for d in dirs or ["south-east"]:
                act(args[0], kind, d, tag)
    elif cmd == "paint_death":
        paint_death()
    elif cmd == "slide_ranged":
        slide_ranged()
    elif cmd == "bump_work":
        bump_work()
    elif cmd == "rise_ranged":
        rise_ranged()
    elif cmd == "rise_special":
        rise_special()
    elif cmd == "paint_siren":
        for d in SIREN_SHIFT:
            paint_siren(d)
    elif cmd == "glow_gif":
        glow_gif()
    elif cmd == "agif":
        for f in args or list(FORM_STANCE):
            agif(f)
    elif cmd == "agif1":  # agif1 FORM KIND
        agif1(args[0], args[1])
    else:
        raise SystemExit(__doc__)
