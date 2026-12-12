#!/usr/bin/env python3
"""The 1x1 ostrich's animations. Its standing pictures are Henry's five facings from PixelLab's turns of his pick
g20_5, the west side flipped (ostrich.py stance). It walks on two legs, so its walk is PixelLab's own walking
template, as the raptor's, the scout's and the 1x1 beetle's are (anim_raptor.py); design/rigging.md keeps the rig
for gaits the template gets wrong.

    python anim_ostrich.py import             # the standing pictures as a PixelLab character
    python anim_ostrich.py walk [DIR ...] [rN] [text]  # PixelLab's walking template; default the 5 facings; rN a
                                              # reroll beside the first; text PixMiniMax from MOTION
    python anim_ostrich.py walks DIR.. rN..   # walks from text (FACES, WALK_TEXT[rN]), each tag in its own thread
    python anim_ostrich.py compare [KIND] DIR rN..  # previews/ostrich_<kind>_<DIR>.gif: that facing's draws side
                                              # by side, walks by default ("first" for the first)
    python anim_ostrich.py loop DIR START [TEXT] SEED..  # /animate-pixminimax from a standing picture
                                              # (LOOP_START) back to itself, LOOP_TEXT[TEXT] in between, a seed each
    python anim_ostrich.py act KIND.. [DIR ...] [rN[sS] ..]  # an attack, work, death or jump by
                                              # /animate-pixminimax from each facing's standing picture (ACT_TEXT);
                                              # default the 5; rN the text, sS a seed (r3s1), each tag in its thread
    python anim_ostrich.py pairs KIND/DIR.. [TAG ..]  # previews/ostrich_act_redraws.gif: each one's first draw
                                              # and r2; given tags ("first" for the first), ostrich_<kind>_redraws.gif
    python anim_ostrich.py fetch              # download the character's ZIP
    python anim_ostrich.py gif KIND           # previews/ostrich_<kind>.gif, all eight facings, the west side flipped
    python anim_ostrich.py team KIND          # the team colour's pixels in each facing's frames (does it flicker?)
"""
from __future__ import annotations

import re
import sys
import threading
import time
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

import check as ck
import ostrich as O
import pl
import run_pl as P

HERE = Path(__file__).resolve().parent
UNIT, ROUTE = "ostrich", "char"
NAME = "1x1 ostrich"
REROLL = re.compile(r"r\d+$")
STANCE = O.STANCE
DIRS5 = P.DIRS5

P.DESC[UNIT] = O.BODY
P.TEMPLATE[UNIT] = "mannequin"  # two legs, as the raptor's
# run_pl.py looks up a walk text for every unit; the walking template doesn't use it, a walk from text would.
P.MOTION[UNIT] = ("walking forward on its two long legs with even strides, legs alternating, its body level, its neck "
                  "upright and its head steady, its wings folded against its sides and its tail held out behind it")
# Henry, of the template walk: "south is the only one that's okay. southeast is just walking east, not southeast,
# and east and northeast moved the wings like arms". The template's figure has arms, and its wings took their swing
# (Claude's read). So south-east, east, north-east and north are drawn again from text, 1 generation a facing, as
# the raptor's south and the 1x1 beetle's east held only from text: FACES says which way it faces and walks, then
# the walk. r2 says its wings stay folded; r3 leaves the wings out, since what the text names may appear
# (design/rigging.md). The texts are Claude's.
FACES = {"south-east": ("It faces toward the lower right, at a diagonal, and walks diagonally down and to the right "
                        "across the picture, toward the viewer, and keeps facing that way: its face, chest and right "
                        "side stay toward the viewer, and it never turns side on. "),
         "east": ("It is seen side on, facing right, and walks to the right across the picture, and keeps facing "
                  "right: it never turns toward the viewer or away. "),
         "north-east": ("It faces toward the upper right, at a diagonal, away from the viewer, and walks diagonally up "
                        "and to the right across the picture, and keeps facing that way: its back and right side stay "
                        "toward the viewer, and it never turns side on. "),
         "north": ("It is seen from behind: its back is toward the viewer and it walks away, straight up the picture, "
                   "and keeps facing away; it never turns round or to either side. ")}
WALK_TEXT = {"r2": ("It walks on its two long legs with even strides, legs alternating, its body level, its neck "
                    "upright and its head steady; its two short wings stay folded flat against its sides and never "
                    "move; its tail is held out level behind it."),
             "r3": ("It walks on its two long legs with even strides, legs alternating, its body level, its neck "
                    "upright and its head steady, its tail held out level behind it.")}
# Henry, of those: "SE r2 and r3 the facing is better and the wings are good but it has a stutter step. East r3 the
# wings still move a bit too much but it's acceptable. NE the wings still move like arms. north r2 I can pass." So
# south-east and north-east are drawn again (r4, and r5 the same text again, as draws of one text differ). The text
# asks for a steady rhythm, for the stutter, and says only its legs move and the rest stays still as one piece, for
# the wings, which it doesn't name: naming them kept them in the motion facing north-east (Claude's read).
WALK_TEXT["r4"] = WALK_TEXT["r5"] = (
    "Only its legs move. It walks on its two long legs with even strides in a smooth, steady rhythm: the left leg "
    "steps, then the right, each stride the same length and the same time, with no pause, hop or skipped step. Its "
    "body, neck, head and tail stay still, all one piece, gliding level above its legs.")
# Henry, of SE r4 and NE r5: "SE still isn't looping properly and NE wings still look like arms. I think the NE
# standing pose may be part of the problem, maybe get a NE standing pose with bigger wings". Claude's measure, the
# change in its legs' outline (bottom 14 rows) from each frame to the next: south-east r4 jumps 140 from frame 8 back
# to frame 1, against 52 to 87 between the others, and r2, r3 and r5 jump the same (122 to 148); east r3, passed,
# jumps 180 there against 89 to 188. So south-east's draws end at another point of the stride than they start. r6
# and r7 ask for one full stride cycle whose last frame leads back into the first (Claude's text).
WALK_TEXT["r6"] = WALK_TEXT["r7"] = (
    "Only its legs move. It walks on its two long legs through one full stride cycle that loops: the left leg steps, "
    "then the right, each stride the same length and the same time, and the last frame leads straight back into the "
    "first, so the walk repeats with no pause, hop or skipped step. Its body, neck, head and tail stay still, all one "
    "piece, gliding level above its legs.")
# Claude's measure of r6 and r7: they jump the same at the seam, 151 and 147 from frame 8 to frame 1 against 44 to
# 116 between the others. In five of the six south-east draws frames 3 to 8 would close the loop (frame 8 to 3: 38 to
# 67), but the legs open only in frames 5 to 7 there, so that run would hold one step, the same leg leading each time.
# Every south-east draw starts on its standing picture, whose feet are planted wide (the first frame covers 0.85 of
# it), and ends elsewhere (0.60); east r3 ends on its own (1.00). So a south-east standing picture with its feet closer
# together is drawn for Henry to pick (ostrich.py se_legs), as is a north-east one with a bigger wing (ne_wings).
# Henry, of r6 and r7: "the SE looping is still messed up. what's the cause? do we have to rig it?" Claude's read of
# r4's frames, its legs close up: frame 1 is the standing picture, its feet planted wide apart. It takes one long step
# out of that (frames 2 to 4), then one short step held for three frames (5 to 7, one leg straight under it), and is
# back in the wide stance in a single frame (8 to 1). So one leg steps long and the other short, timed 2, 2, 3 and 1
# frames: a limp at the seam. r2 to r7 do the same. Nothing in the character's walk call ties its last frame to its
# first, and text hasn't. Before a rig (design/rigging.md), /animate-pixminimax, which takes a last frame as well
# (the 2x2 beetle's wing-beat loop starts and ends on its flying picture, anim_beetle2.py), draws the walk from the
# standing picture back to itself: from the picture in use, and from the feet-together try Claude picked
# (ostrich.py se_legs s2), a pose the stride passes through. 2 generations each. The subject text names no wings.
LOOPS = O.TURNS / "loops"  # <start>_s<seed>/<facing>/<k>.png, the frames after the first
LOOP_START = {"stand": (lambda d: STANCE / f"{d}.png", "standing still on its two long legs, its feet planted apart"),
              "feet": (lambda d: O.SE_LEGS_DIR / "s2.png",
                       "standing still on its two long legs, its feet close together side by side"),
              # north-east: two of the eight-way turns from Henry's east (ostrich.py ne_rotate's notes), one with a
              # broad folded wing on its flank but nearly side on, one turned further but with a small wing
              "turnb": (lambda d: O.TURNS / "rotate_from_east_b" / "north-east.png",
                        "standing still on its two long legs"),
              "turncn": (lambda d: O.TURNS / "rotate_from_east_c" / "north.png", "standing still on its two long legs")}
# Claude's measure of the south-east loops (the legs' outline, bottom 14 rows, frame to frame): stand s1 49 to 81, 77
# from frame 8 to 1; stand s2 54 to 114, 83; feet s1 41 to 106, 93; feet s2 59 to 126, 77. The 8th frame is the
# standing picture itself in all four, and their legs close every four frames (stand s1 at 2 and 6). Claude's pick:
# stand s1, on the picture Henry passed, the steadiest. North-east, from the picture in use (stand s1, s2) and from
# two eight-way turns (turnb, turncn): Claude's read, the chest strip moves less than in r5 but is still there; from
# turnb the flank wing stays put while the legs walk.
# Henry, of the north-east loops: "turnb_S1 has good wings, but the step don't complete a full cycle. the others
# don't have good wings." Claude's read of turnb s1: from its legs side by side, its far leg swings forward and back
# again, while its near leg stays planted; so it's one leg's swing, not two steps. Text "two" asks for both steps in
# turn, from one passing pose to the next, each named (Claude's text); and r4's text is drawn again with other seeds.
LOOP_TEXT = {"": WALK_TEXT["r4"],
             "two": ("Only its legs move. It walks through one full stride cycle of two steps: first its right leg "
                     "swings forward and plants, then its left leg swings forward past it and plants, then its right "
                     "leg swings forward again until both legs are side by side, as at the start. Each step is the "
                     "same length and takes the same time. Its body, neck, head and tail stay still, all one piece, "
                     "gliding level above its legs.")}
# Claude's read of those from turn 1: two s3 and s3 make both steps (far leg forward, near leg through and past it,
# then side by side); two s2 and s2 one and a half (the near leg only catches up); two s1 unclear. Claude's pick: two
# s3, the steadier (legs' outline frame to frame 51 to 112, s3 66 to 141).
LOOP_SUBJECT = ("a sandy tan feathered ostrich-like dinosaur with a long neck, a blue scarf and a dark leather "
                "harness, on two long legs")


def loop(d: str, start: str, seed: int, text: str = "") -> Path:
    """The walk from LOOP_START[start]'s picture back to it, FACES[d] then LOOP_TEXT[text], 8 frames:
    LOOPS/<start>[_<text>]_s<seed>/<d>/."""
    first, pose = LOOP_START[start]
    body = {"first_frame": pl.b64(first(d)), "last_frame": pl.b64(first(d)),
            "description": FACES.get(d, "") + LOOP_TEXT[text], "frame_count": 8, "no_background": True,
            "direction": d, "view": "high top-down", "subject_description": LOOP_SUBJECT, "initial_pose": pose,
            "seed": seed}
    name = start + (f"_{text}" if text else "") + f"_s{seed}"
    r = pl.post("/animate-pixminimax", body, estimate=2, tag=f"ostrich_loop_{name}_{d}")
    j = pl.wait(r["background_job_id"])
    out = LOOPS / name / d
    out.mkdir(parents=True, exist_ok=True)
    imgs = j["last_response"]["images"]
    for k, x in enumerate(imgs[1:]):  # images[0] is the first frame, unchanged
        P.to_img(x).save(out / f"{k}.png")
    return out


def loops(d: str, start: str, seeds: list[int], text: str = "") -> None:
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(len(seeds)) as ex:
        for out in ex.map(lambda s: loop(d, start, s, text), seeds):
            print(out, len(list(out.glob("*.png"))), "frames")
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def loop_frames(name: str, d: str) -> list[np.ndarray]:
    out = LOOPS / name / d
    return [np.asarray(Image.open(p).convert("RGBA")) for p in sorted(out.glob("*.png"), key=lambda p: int(p.stem))]


# Henry's picks for the rest, of Claude's options: melee "Kick", special "Screech", work "Pecks the ground"; the
# ranged attack was his from the start, "points its wings and makes a sort of machine gun motion with no visible
# gun". Asked whether to keep its size (42 to 46 px tall, about the raptor's): "i have a new solution for this. units
# just have radius", each unit's circle now coming from its sprite (sheets.py radius_of). So it keeps its size.
# They are drawn as the walk's loops were, by /animate-pixminimax from each facing's standing picture, with no
# character, so north-east needs no new import (Claude's choice). An action that comes back to the starting pose
# is given the standing picture as its last frame too, so it ends on it; the death isn't. The standing picture
# sits in the middle of a 96 px canvas, so a kick or a jump has room (the 2x2 beetle's start_frame). The texts are
# Claude's, with what the raptor's taught (design/rigging.md, "What the text names may appear"): the ranged attack
# names no gun, shot or flash, the death no wound, and facing north the screech names only what shows from behind.
ACTS = O.TURNS / "acts"  # <kind>[_<tag>]/<facing>/<k>.png, the frames after the first
ACT_FACES = {"south": "It faces the viewer, down the picture, and keeps facing the viewer; it never turns to either "
                      "side. It ",
             "south-east": "It faces toward the lower right, at a diagonal, toward the viewer, and keeps facing that "
                           "way: its face, chest and right side stay toward the viewer, and it never turns side on. It ",
             "east": "It is seen side on, facing right, and keeps facing right; it never turns toward the viewer or "
                     "away. It ",
             "north-east": "It faces toward the upper right, at a diagonal, away from the viewer, and keeps facing that "
                           "way: its back and right side stay toward the viewer, and it never turns side on. It ",
             "north": "It is seen from behind: its back is toward the viewer and it faces away, up the picture; it "
                      "never turns round. It "}
FOLDED = "its two short wings stay folded at its sides"
PLANTED = "its feet stay planted; it stays on the same spot"
ACT_TEXT = {
    "melee": ("kicks: it shifts its weight onto one leg, lifts the other leg with the knee bent high, then kicks it "
              "out hard and straight ahead, the way it faces, its long toes leading, then sets that foot back down "
              "and returns to the starting pose; its body leans back a little as it kicks; " + FOLDED + "; it stays "
              "on the same spot"),
    "ranged": ("aims both wings at its target: it lifts its two short wings and points them stiffly forward, the way "
               "it faces, side by side, and holds them there while they jerk back in many small, fast jolts, its "
               "whole body shuddering with each jolt and leaning back against it, then it lowers its wings, folds "
               "them back at its sides and returns to the starting pose; " + PLANTED),
    "special": ("screeches: it stretches its long neck up high, opens its beak wide and screeches, its wings lifting "
                "a little from its sides and its tail rising, holds it a moment, then closes its beak and comes back "
                "to the starting pose; " + PLANTED),
    "special_north": ("stretches its long neck straight up high, only the back of its head showing, its wings lifting "
                      "a little from its sides and its tail rising, holds it a moment, then comes back to the "
                      "starting pose; " + PLANTED),
    "work": ("pecks at the ground: it bends its long neck down and pecks the ground just in front of its feet with "
             "its beak, lifts its head a little, pecks a second time, then raises its neck back up to the starting "
             "pose; " + FOLDED + "; " + PLANTED),
    "death": ("dies: it staggers, its long legs buckle and it falls over onto its side, its neck and tail dropping "
              "to the ground, and lies still on the ground; it keeps its shape and its colours"),
    "jump": ("jumps in place: it crouches low on its two long legs, springs up high with its legs tucked under it, "
             "then lands and straightens up back to the starting pose; " + FOLDED + "; it stays on the same spot"),
}
# Claude's read of the first draws: the kick, the wing shot, the screech, the pecking, the death and the jump hold
# facing south-east, east and north-east, but for the jump facing east, which turns toward the viewer in the air.
# Facing south and north it kicks out to one side, and facing south it leaves dark specks behind the foot (frame 4)
# and a dark blob on it (6). Facing south it points its wings to one side; facing north it spreads them wide as if
# to fly. Facing north its screech hardly moves. So those are drawn again (r2), each text saying where the leg,
# the wings, the neck or the head goes on the picture, as the 2x2 beetle's horn jab needed.
ACT_TEXT.update({
    "melee_r2_south": ("kicks straight ahead toward the viewer, down the picture, not to either side: it lifts one "
                       "leg with the knee bent high in front of its chest, then kicks that foot straight out toward "
                       "the viewer and down, then sets it back down and returns to the starting pose; " + FOLDED +
                       "; it stays on the same spot"),
    "melee_r2_north": ("kicks straight ahead, away from the viewer, up the picture, not to either side: it lifts one "
                       "leg with the knee bent high under its body, then kicks that foot straight out up the picture, "
                       "past its body, then sets it back down and returns to the starting pose; " + FOLDED +
                       "; it stays on the same spot"),
    "ranged_r2_south": ("aims both wings at its target in front of it, toward the viewer: it lifts its two short "
                        "wings and points them stiffly straight ahead toward the viewer, down the picture, one on "
                        "each side of its chest, and holds them there while they jerk back in many small, fast "
                        "jolts, its whole body shuddering with each jolt, then it lowers its wings, folds them back "
                        "at its sides and returns to the starting pose; " + PLANTED),
    "ranged_r2_north": ("aims both wings at its target ahead of it, up the picture: it lifts its two short wings and "
                        "points them stiffly straight ahead, away from the viewer, up the picture, one on each side "
                        "of its neck, close to its body, not spread out to the sides, and holds them there while "
                        "they jerk back in many small, fast jolts, its whole body shuddering with each jolt, then it "
                        "lowers its wings, folds them back at its sides and returns to the starting pose; " + PLANTED),
    "special_r2_north": ("stretches its long neck straight up high and tips its head back, only the back of its head "
                         "showing, lifts both wings out from its sides and raises its tail high, holds it a moment, "
                         "then comes back to the starting pose; " + PLANTED),
    "jump_r2_east": ("jumps in place, seen side on the whole time, its head and beak pointing right: it crouches low "
                     "on its two long legs, springs up high with its legs tucked under it, then lands and straightens "
                     "up back to the starting pose; " + FOLDED + "; it stays on the same spot"),
})
# Henry, of the six in all eight facings: "good news: they all pass except the north and south kick, which need to
# kick straight but they kick sideways". So the kicks facing south and north are drawn again from three more texts
# (r3 to r5), each with seeds 1 and 2 (r3s1 is r3's text, seed 1). The texts are Claude's. They name no side, since
# r2's "not to either side" still kicked to one side facing north (design/rigging.md: "A "not" doesn't help"), and
# say where the foot goes on the picture: facing south at the viewer, its toes and sole growing as they come closer;
# facing north forward, hidden in front of its body (r3), snapped forward in front of its chest (r4), or kicked high
# so the foot shows above its back (r5).
ACT_TEXT.update({
    "melee_r3_south": ("kicks at the viewer: it lifts one leg with the knee bent high in front of its belly, in the "
                       "middle of the picture under its beak, then thrusts that foot straight out at the viewer, its "
                       "long toes and the sole of its foot pointing at the viewer and showing bigger as they come "
                       "closer, then pulls the leg back, sets the foot down where it stood and returns to the "
                       "starting pose; its body leans back a little as it kicks; " + FOLDED + "; it stays on the "
                       "same spot"),
    "melee_r4_south": ("does a front kick toward the viewer, like a karate front kick seen from in front: it raises "
                       "one knee up in front of its chest, then snaps that lower leg out toward the viewer, so its "
                       "foot is the nearest thing to the viewer, low in the middle of the picture, below its beak and "
                       "in front of its other foot; then it pulls the foot back, sets it down where it stood and "
                       "returns to the starting pose; " + FOLDED + "; it stays on the same spot"),
    "melee_r5_south": ("leans its body and its long neck back, away from the viewer, lifts one leg up high in front "
                       "of its body and kicks that foot straight out at the viewer, the foot moving down the middle "
                       "of the picture, its toes pointing at the viewer; then it lowers the leg, sets the foot down "
                       "where it stood, straightens up and returns to the starting pose; " + FOLDED + "; it stays on "
                       "the same spot"),
    "melee_r3_north": ("kicks forward, away from the viewer: it rocks its body back toward the viewer and lifts one "
                       "leg forward under its body, so that leg looks shorter on the picture and its foot goes up the "
                       "picture, hidden in front of its body, then kicks it forward and pulls it back, sets the foot "
                       "down where it stood and returns to the starting pose; the other leg stays planted; " + FOLDED +
                       "; it stays on the same spot"),
    "melee_r4_north": ("does a front kick away from the viewer, like a karate front kick seen from behind: it raises "
                       "one knee forward in front of its body, its body leaning back toward the viewer and its long "
                       "neck pulling back, then snaps that lower leg forward, away from the viewer, up the picture, "
                       "in front of its chest, then pulls it back, sets the foot down where it stood and returns to "
                       "the starting pose; " + FOLDED + "; it stays on the same spot"),
    "melee_r5_north": ("kicks high, straight ahead and up the picture: it lifts one leg forward and kicks that foot "
                       "up high in front of it, so the foot shows above its back, just below its neck, in the middle "
                       "of the picture, its body leaning back toward the viewer; then it brings the leg back down, "
                       "sets the foot down where it stood and returns to the starting pose; " + FOLDED + "; it stays "
                       "on the same spot"),
})
ACT_TAG = re.compile(r"(r\d+)(?:s(\d+))?$")  # r3s1: the text r3, seed 1
ACT_KINDS = ("melee", "ranged", "special", "work", "death", "jump")
ACT_POSE = "standing still on its two long legs, its two short wings folded at its sides"
ACT_CANVAS = 96


def act_start(d: str) -> Path:
    """The standing picture in the middle of an ACT_CANVAS canvas."""
    out = ACTS / "start" / f"{d}.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    s = Image.open(STANCE / f"{d}.png").convert("RGBA")
    c = Image.new("RGBA", (ACT_CANVAS, ACT_CANVAS), (0, 0, 0, 0))
    c.paste(s, ((ACT_CANVAS - s.width) // 2, (ACT_CANVAS - s.height) // 2))
    c.save(out)
    return out


def act(kind: str, d: str, tag: str = "") -> Path:
    """One action facing d: ACT_FACES then ACT_TEXT (<kind>[_<tag>]_<d>, else <kind>[_<tag>]), 8 frames, ending on
    the standing picture unless it's a death. The frames go to ACTS/<kind>[_<tag>]/<d>/."""
    name = kind + (f"_{tag}" if tag else "")
    m = ACT_TAG.match(tag)
    tname = kind + (f"_{m.group(1)}" if m else "")
    text = ACT_TEXT.get(f"{tname}_{d}") or ACT_TEXT.get(tname) or ACT_TEXT[kind]
    first = act_start(d)
    body = {"first_frame": pl.b64(first), "description": ACT_FACES[d] + text, "frame_count": 8,
            "no_background": True, "direction": d, "view": "high top-down", "subject_description": LOOP_SUBJECT,
            "initial_pose": ACT_POSE}
    if kind != "death":
        body["last_frame"] = pl.b64(first)
    if m and m.group(2):
        body["seed"] = int(m.group(2))
    for attempt in range(60):  # wait out a full queue, as the 2x2 beetle's clips do
        try:
            r = pl.post("/animate-pixminimax", body, estimate=2, tag=f"ostrich_{name}_{d}")
            break
        except RuntimeError as e:
            if "HTTP 429" not in str(e) or attempt == 59:
                raise
            time.sleep(30)
    j = pl.wait(r["background_job_id"])
    out = ACTS / name / d
    out.mkdir(parents=True, exist_ok=True)
    imgs = j["last_response"]["images"]
    for k, x in enumerate(imgs[1:]):  # images[0] is the first frame, unchanged
        P.to_img(x).save(out / f"{k}.png")
    return out


def acts(kinds: list[str], directions: list[str] | None = None, tags: list[str] | None = None) -> None:
    from concurrent.futures import ThreadPoolExecutor
    jobs = [(k, d, t) for k in kinds for d in directions or DIRS5 for t in tags or [""]]
    with ThreadPoolExecutor(min(6, len(jobs))) as ex:
        for out in ex.map(lambda kdt: act(*kdt), jobs):
            print(out, len(list(out.glob("*.png"))), "frames")
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def act_frames(kind: str, tag: str, d: str) -> list[np.ndarray]:
    out = ACTS / (kind + (f"_{tag}" if tag else "")) / d
    return [np.asarray(Image.open(p).convert("RGBA")) for p in sorted(out.glob("*.png"), key=lambda p: int(p.stem))]


WALKS = {"": "template", "r2": "text, wings folded", "r3": "text", "r4": "text, only its legs move",
         "r5": "text, only its legs move", "r6": "text, one cycle that loops", "r7": "text, one cycle that loops"}
_DIR = threading.local()  # the facing being drawn
# Claude's picks of the redraws (compare DIR first r2 r3), for Henry to judge in motion. Claude's read: the wings
# stay folded in all eight. South-east r2, whose stepping leg reaches down and forward, toward the viewer; r3 steps
# more in place. East r3, which sits on the standing picture best (Claude's measure: 0.79 of the first and last
# frames, r2 0.65); both stride with legs alternating. North-east r2: its legs alternate and stay tan, and its tail
# stays level; r3's tail droops and a foot kicks out in frame 8. North r3: the straightest (0.76, standing 0.85) and
# on the standing picture (0.90); r2 draws a dark notch in its head in frame 1.
# Claude's picks of r4 and r5, for Henry to judge in motion. South-east r4: its legs close together at frames 4 and 8,
# evenly spaced, and open to 17 and 15 px between (Claude's measure, the width of its bottom 10 rows); r2 opens to
# 17 and 13, r5 closes only to 11 at frame 8, and r3 closes at frames 3 and 8, unevenly spaced. North-east r5: close
# up, the front of its chest keeps a smooth outline in most frames, where r2 and r4 grow a bent arm there in frames 1
# to 5 and 3 to 5 (Claude's read).
USE = {"walk": {"*": "", "south-east": "r4", "east": "r3", "north-east": "r5", "north": "r2"}}
# Henry, of the south-east loops: "for SE stand_s1 and stand_s2 both look fine", then "actually I changed my mind
# stand_s2 looks slightly more SE-like, let's use that one". So south-east walks stand s2, drawn back to its standing
# picture ("loop:<name>", from LOOPS).
USE["walk"]["south-east"] = "loop:stand_s2"
# Henry, of the north-east walks from turn 1: "turnb_s3". So north-east walks turnb s3, drawn back to turn 1.
USE["walk"]["north-east"] = "loop:turnb_s3"
USE.update({k: {"*": ""} for k in ACT_KINDS})
# Claude's read of the redraws (pairs, previews/ostrich_act_redraws.gif): facing north the wing shot now raises its
# wings beside its neck, up the picture, not spread wide; the screech spreads its wings and tips its head back; and
# facing east the jump stays side on, rising 11 px (Claude's measure, its lowest pixel; the first 9, turning). Facing
# south the kick now lifts its knee in front of its chest and stamps down with a dark brown foot, and facing north it
# raises its leg straight up beside its body (frame 3) before kicking to the side; facing south the wings still
# point to one side. Claude's picks: r2 for those three, the first for the kicks and the south wing shot, the
# clearer kicks and the steadier aim.
USE["ranged"]["north"] = USE["special"]["north"] = USE["jump"]["east"] = "r2"
# Claude's read of the kicks drawn again facing south and north (pairs melee/south melee/north first r3s1 ..,
# previews/ostrich_melee_redraws.gif). Facing south none kicks dead straight at the viewer: r4s2 keeps its body
# square, lifts its knee and thrusts the foot down and out at a slant to the picture's right; r3s1 and r3s2 grow a
# huge foot sole beside its body on the right; r4s1 twists its body and crosses its leg; r5s1 and r5s2 lean and kick
# out to the right. Facing north r5s2 keeps its body square and the foot rises above its back, just right of its neck
# (frames 4 and 5); r3s1 lifts the leg out of sight behind its body and stands on one leg, straight but slight; r3s2
# the same with a dark foot; r4s1 and r4s2 twist the body; r5s1 kicks out to the left before and after the foot
# shows above its back. Claude's picks, for Henry to judge in motion: r4s2 facing south, r5s2 facing north.
USE["melee"]["south"], USE["melee"]["north"] = "r4s2", "r5s2"
# Henry, of those picks: "My picks pass" (the kick in all eight facings, gif melee). So all six actions pass.
# Henry, of the walk in all eight facings (gif walk): "Walk passes".
DRAWN_AS: dict = {}
GIFS = {"walk": ("walk: south the template, east and north from text, the diagonals back to their standing pictures",
                 0, 3),
        "melee": ("melee, a kick", 0, 2), "ranged": ("ranged, the wings (the shots are drawn apart)", 0, 2),
        "special": ("special, a screech", 0, 2), "work": ("work, pecking the ground", 0, 2), "death": ("death", 10, 1),
        "jump": ("jump, in place (the game moves it)", 0, 2)}


def _body(unit: str, kind: str, mode: str, tag: str = "") -> dict:
    if unit != UNIT or mode != "pixminimax":
        return _orig(unit, kind, mode, tag)
    d = getattr(_DIR, "d", "")
    text = FACES.get(d, "") + WALK_TEXT.get(tag, P.MOTION[UNIT])
    return {"mode": "pixminimax", "action_description": text, "frame_count": 8, "keep_first_frame": False}


_orig, P.anim_body = P.anim_body, _body


def import_char(route: str = ROUTE) -> None:
    """The standing pictures as a PixelLab character: every direction is supplied, so the import draws nothing."""
    if UNIT in P.ids() and route in P.ids()[UNIT]:
        print("already imported", P.ids()[UNIT][route]["character_id"])
        return
    body = {"description": O.BODY, "reference_image": pl.b64(STANCE / "south.png"),
            "direction_images": {d: pl.b64(STANCE / f"{d}.png") for d in P.DIRS8 if d != "south"},
            "view": "high top-down", "template_id": P.TEMPLATE[UNIT], "name": f"{NAME} (standing pictures)",
            "no_background": True}
    r = pl.post("/create-character-v3", body, estimate=1, tag="ostrich_import")
    j = pl.wait(r["background_job_id"])
    P.update_ids(lambda d: d.setdefault(UNIT, {}).__setitem__(route, {
        "character_id": r["character_id"], "import_usage": r.get("usage"), "import_job_usage": j.get("usage"),
        "view_px": O.CANVAS}))
    print("imported", r["character_id"], r.get("usage"), j.get("usage"))


def walk(directions: list[str] | None = None, tag: str = "", mode: str = "pixminimax-walking") -> None:
    """PixelLab's walking template (run_pl.py's pixminimax-walking); with mode pixminimax, PixMiniMax from MOTION.
    A tag (rN) draws a reroll beside the first."""
    import_char()
    for d in directions or DIRS5:
        _DIR.d = d
        print(P.animate(UNIT, ROUTE, "walk", mode, [d], tag=tag))
    P.fetch(UNIT, ROUTE)


def walks(directions: list[str], tags: list[str]) -> None:
    """Walks from text (FACES, then WALK_TEXT[tag]) in the given facings, a thread for each tag, side by side."""
    from concurrent.futures import ThreadPoolExecutor
    import_char()
    def one(tag):
        out = []
        for d in directions:
            _DIR.d = d
            out.append(P.animate(UNIT, ROUTE, "walk", "pixminimax", [d], tag=tag))
        return out
    with ThreadPoolExecutor(len(tags)) as ex:
        for lines in ex.map(one, tags):
            print(*lines, sep="\n")
    P.fetch(UNIT, ROUTE)


def key(kind: str, tag: str) -> str:
    return ck.canon(f"{kind}_pixminimax" + (f"_{tag}" if tag else ""))


def straight(a: np.ndarray) -> float:
    """How well an outline matches its own left-right flip, at the best axis (beetle2.py's symmetry)."""
    m = a[..., 3] > 128
    xs = np.nonzero(m.any(0))[0]
    m = m[:, xs.min():xs.max() + 1]
    best = 0.0
    for s in range(-3, 4):
        f = np.roll(m[:, ::-1], s, axis=1)
        best = max(best, (m & f).sum() / max((m | f).sum(), 1))
    return float(best)


def overlap(held: np.ndarray, f: np.ndarray) -> float:
    """How much of the standing picture's outline a frame covers where it's placed (intersection over union)."""
    a, b = held[..., 3] > 128, f[..., 3] > 128
    return float((a & b).sum() / max((a | b).sum(), 1))


def compare(facing: str, tags: list[str], scale: int = 5, hold: int = 5, kind: str = "walk") -> Path:
    """One facing's walks (or another kind's draws) side by side, each from that facing's standing picture, each
    named with how straight its frames face on average and how well its first and last frames sit on the standing
    picture (Claude's measures). A tag FACING/TAG takes that facing's draw instead."""
    c = ck.load_char(UNIT, ROUTE)
    reps = 4
    cols = []
    for spec in tags:
        s = np.asarray(Image.open(STANCE / f"{facing}.png").convert("RGBA"))
        if spec.startswith("loop:"):  # a walk drawn back to its first picture (loop)
            src, t = facing, spec[5:]
            anim = loop_frames(t, facing)
            s = np.asarray(Image.open(LOOP_START[t.split("_")[0]][0](facing)).convert("RGBA"))
        else:
            src, t = spec.split("/") if "/" in spec else (facing, spec)
            t = "" if t == "first" else t
            anim = anim_of(c, kind, src, t)
        ox, oy = ck._place_anim(s, anim, ends_standing=kind != "death")
        held = np.zeros_like(anim[0])
        held[oy:oy + s.shape[0], ox:ox + s.shape[1]] = s
        st = np.mean([straight(f) for f in anim])
        fit = (overlap(held, anim[0]) + overlap(held, anim[-1])) / 2
        what = (f"{t}: back to its first picture" if spec.startswith("loop:") else
                f"{t or 'first'}: {WALKS.get(t, '')}" if kind == "walk" else t or "first") + (
            f", drawn {src}" if src != facing else "")
        print(f"{what}, straight {st:.2f} on average (standing {straight(s):.2f}), on the standing picture {fit:.2f}")
        cols.append((f"{what}, straight {st:.2f}", [held] * hold + anim * reps))
    H = max(f[0].shape[0] for _, f in cols)
    W = max(f[0].shape[1] for _, f in cols)
    TOP, PAD = 22, 6
    cw, ch = max(W * scale, 230), H * scale + TOP
    big = ck.soldier.font(15)
    out = []
    for t in range(len(cols[0][1])):
        im = Image.new("RGB", (len(cols) * (cw + PAD) + PAD, ch + 2 * PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        k = 0 if t < hold else (t - hold) % 8 + 1
        dr.text((PAD, 4), f"{NAME}: {kind} facing {facing}, frame {k}. x{scale}, 10 fps", fill=(240, 240, 240),
                font=big)
        for i, (name, seq) in enumerate(cols):
            x0, y0 = PAD + i * (cw + PAD), 26 + PAD
            dr.text((x0 + 2, y0 + 2), name, fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.GROUND)
            f = seq[t]
            b = ck.up(f, scale)
            im.paste(b, (x0 + (cw - f.shape[1] * scale) // 2, y0 + TOP + (H - f.shape[0]) * scale // 2), b)
        out.append(im)
    p = HERE / "previews" / f"ostrich_{kind}_{facing}.gif"
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out), "frames")
    return p


def standing(facing: str) -> np.ndarray:
    """A drawn facing's standing picture (S, SE, E, NE, N)."""
    return np.asarray(Image.open(STANCE / f"{facing}.png").convert("RGBA"))


def anim_of(c: dict, kind: str, src: str, tag: str) -> list[np.ndarray] | None:
    """A draw's frames: the character's, or a loop's ("loop:<name>", from LOOPS)."""
    if tag.startswith("loop:"):
        return loop_frames(tag[5:], src) or None
    if kind in ACT_KINDS:
        return act_frames(kind, tag, src) or None
    a = c["anims"].get((key(kind, tag), src))
    return None if a is None else list(a)


def drawn(kind: str, facing: str) -> list[np.ndarray]:
    """A drawn facing's frames of one kind, from the draw USE picks (or DRAWN_AS's); for export_demo.unit_art and
    sheets.py."""
    c = ck.load_char(UNIT, ROUTE)
    src, tag = DRAWN_AS.get(kind, {}).get(facing, (facing, USE[kind].get(facing, USE[kind]["*"])))
    return anim_of(c, kind, src, tag)


def frames(kind: str) -> dict:
    """Each of the eight facings' frames, from the draw USE picks; the west side flipped from the east side, as its
    standing pictures are. Each with its standing picture placed on the animation's canvas, and its name."""
    c = ck.load_char(UNIT, ROUTE)
    out = {}
    for d in ck.DIRS:
        base = ck.MIRROR_OF.get(d, d)
        src, tag = DRAWN_AS.get(kind, {}).get(base, (base, USE[kind].get(base, USE[kind]["*"])))
        anim = anim_of(c, kind, src, tag)
        if anim is None:
            continue
        s = standing(base)
        ox, oy = ck._place_anim(s, anim, ends_standing=kind != "death")
        held = np.zeros_like(anim[0])
        held[oy:oy + s.shape[0], ox:ox + s.shape[1]] = s
        if base != d:
            anim, held = [f[:, ::-1] for f in anim], held[:, ::-1]
        name = d + (f" ({ck.SHORT[base]} flipped)" if base != d else "") + (f" [{ck.SHORT[src]}'s walk]" if src != base
                                                                            else "") + (f" [{tag}]" if tag else "")
        out[d] = (held, anim, name)
    return out


def gif(kind: str, scale: int = 4, hold: int = 5) -> Path | None:
    """One animation in all eight facings at 10 fps, each play starting from the standing picture held `hold`
    frames; a death then holds its last frame."""
    fr = frames(kind)
    if not fr:
        print("nothing drawn for", kind)
        return None
    title, last, reps = GIFS[kind]
    seqs = {d: [held] * hold + anim * reps + [anim[-1]] * last for d, (held, anim, _) in fr.items()}
    dirs = list(fr)
    H = max(s[0].shape[0] for s in seqs.values())
    W = max(s[0].shape[1] for s in seqs.values())
    cols, TOP, PAD = 4, 22, 6
    rows = (len(dirs) + cols - 1) // cols
    cw, ch = W * scale, H * scale + TOP
    big = ck.soldier.font(15)
    per = len(fr[dirs[0]][1])
    out = []
    for t in range(len(seqs[dirs[0]])):
        im = Image.new("RGB", (cols * (cw + PAD) + PAD, rows * (ch + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        k = 0 if t < hold else (t - hold) % per + 1 if t < hold + per * reps else per
        dr.text((PAD, 4), f"{NAME}: {title}, frame {k}. x{scale}, 10 fps", fill=(240, 240, 240), font=big)
        for i, dd in enumerate(dirs):
            x0, y0 = PAD + (i % cols) * (cw + PAD), 26 + PAD + (i // cols) * (ch + PAD)
            dr.text((x0 + 2, y0 + 2), fr[dd][2], fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.GROUND)
            f = seqs[dd][t]
            fh, fw = f.shape[:2]
            b = ck.up(f, scale)
            im.paste(b, (x0 + (W - fw) * scale // 2, y0 + TOP + (H - fh) * scale // 2), b)
        out.append(im)
    p = HERE / "previews" / f"ostrich_{kind}.gif"
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out), "frames")
    return p


def pairs(items: list[tuple[str, str]], tags: tuple[str, ...] = ("", "r2"), scale: int = 3, hold: int = 5,
          margin: int = 0) -> Path:
    """Each (kind, facing)'s draws side by side, a row each: previews/ostrich_act_redraws.gif, or given other tags
    ostrich_<kind>_redraws.gif. margin: px cut from each side of the canvas."""
    C, TOP, PAD = (ACT_CANVAS - 2 * margin) * scale, 20, 6
    cells = []
    for k, d in items:
        for t in tags:
            anim = act_frames(k, t, d)
            held = np.asarray(Image.open(act_start(d)).convert("RGBA"))
            if margin:
                anim, held = [f[margin:-margin, margin:-margin] for f in anim], held[margin:-margin, margin:-margin]
            cells.append((f"{k} {d}: {t or 'first'}", [held] * hold + anim * 2 + [anim[-1]] * (10 if k == "death" else 0)))
    n = max(len(s) for _, s in cells)
    cols = 2 * len(tags) if len(tags) <= 2 else len(tags)
    rows = (len(cells) + cols - 1) // cols
    big = ck.soldier.font(15)
    out = []
    for t in range(n):
        im = Image.new("RGB", (cols * (C + PAD) + PAD, rows * (C + TOP + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((PAD, 4), f"{NAME}: first draws and redraws. x{scale}, 10 fps", fill=(240, 240, 240), font=big)
        for i, (name, seq) in enumerate(cells):
            x0, y0 = PAD + (i % cols) * (C + PAD), 26 + PAD + (i // cols) * (C + TOP + PAD)
            dr.text((x0 + 2, y0 + 2), name, fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + C - 1, y0 + TOP + C - 1], fill=ck.GROUND)
            b = ck.up(seq[min(t, len(seq) - 1)], scale)
            im.paste(b, (x0, y0 + TOP), b)
        out.append(im)
    p = HERE / "previews" / ("ostrich_act_redraws.gif" if tags == ("", "r2") else
                             f"ostrich_{'_'.join(sorted({k for k, _ in items}))}_redraws.gif")
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out), "frames")
    return p


def team(kind: str) -> None:
    """Claude's measure: the team colour's pixels in each drawn facing, standing then frame by frame, and whether
    any frame touches the canvas edge."""
    for d, (held, anim, name) in frames(kind).items():
        if d in ck.MIRROR_OF:
            continue
        n0 = int(ck.team_mask(held).sum())
        ns = [int(ck.team_mask(f).sum()) for f in anim]
        edge = [i + 1 for i, f in enumerate(anim) if f[..., 3].any() and (
            f[0, :, 3].any() or f[-1, :, 3].any() or f[:, 0, 3].any() or f[:, -1, 3].any())]
        print(f"{name:12s} canvas {anim[0].shape[1]}x{anim[0].shape[0]} standing {n0}, frames {ns}, "
              f"touches the edge in {edge or 'none'}; the standing picture against the first and last frames "
              f"{overlap(held, anim[0]):.2f}, {overlap(held, anim[-1]):.2f}")


if __name__ == "__main__":
    cmd, args = (sys.argv[1] if len(sys.argv) > 1 else ""), sys.argv[2:]
    {"import": import_char,
     "walk": lambda: walk([a for a in args if a in P.DIRS8] or None, next((a for a in args if REROLL.match(a)), ""),
                        "pixminimax" if "text" in args else "pixminimax-walking"),
     "compare": lambda: (compare(args[1], args[2:], kind=args[0]) if args[0] in GIFS else compare(args[0], args[1:])),
     "walks": lambda: walks([a for a in args if a in P.DIRS8], [a for a in args if REROLL.match(a)]),
     "act": lambda: acts([a for a in args if a in ACT_KINDS], [a for a in args if a in P.DIRS8] or None,
                         [a for a in args if ACT_TAG.match(a)] or None),
     "pairs": lambda: pairs([tuple(a.split("/")) for a in args if "/" in a],
                            *([tuple("" if a == "first" else a for a in args if "/" not in a)]
                              if any("/" not in a for a in args) else []),
                            **({"margin": 12} if any("/" not in a for a in args) else {})),
     "fetch": lambda: P.fetch(UNIT, ROUTE), "gif": lambda: gif(args[0]),
     "team": lambda: team(args[0]), "loop": lambda: loops(args[0], args[1], [int(a) for a in args[2:] if a.isdigit()],
                                          next((a for a in args[2:] if a in LOOP_TEXT), ""))}.get(cmd, lambda: print(__doc__))()
