"""Exports the test units' sprites for the game's movement demo.

Henry, 2026-12-05: "we should probably do a playable movement demo to check if thte
animations string together acceptably as well."

Reads PixelLab's frames from raw/ (not committed) and writes, for the client:
- crates/client/assets/test-sprites/atlas.png: every frame, as an indexed PNG whose
  palette entries 96 to 255 are the sprites' colours, mapped into the game's palette.
  Index 0 is transparent.
- crates/client/assets/test-sprites/sprites.txt: where each frame is in the atlas, the
  point it stands on (its feet, see design/sprite-sheets.md), where its feet are (for
  the cliff jumps' takeoff and landing), and each walk's stride.

The skin sets' units (sheets.FORMS) come from their sheets in art/
(design/sprite-format.md, sheets.load); the test units from where they were drawn (unit_art),
which is also where sheets.py convert writes the sheets from.

A flier (the 2x2 beetle, the 1x1 beetle) has its flying form too: its wing beats, its landing (the take-off is
the landing played backwards), and its attacks and death in the air, all held by the ground
point under it, where it would stand.

The palette keeps the team band (check.py's team_mask: saturated blue) on entries of its own,
a shared ramp of blues, followed by the same ramp in red, so
the game can draw a second side by swapping one for the other (as recolour.py tested).

The west side is the east side flipped, as the tests judged it. Facings, in order:
S, SE, E, NE, N, NW, W, SW.

    python export_demo.py
"""

from __future__ import annotations

import tomllib
from pathlib import Path

import numpy as np
from PIL import Image

import beam_raptor
import horn_shot
import projectile
import stone_beetle1
from check import _feet, _feet_anchor, _feet_lr, _fit, _place_anim, load_char, opaque, team_mask

HERE = Path(__file__).resolve().parent
OUT = HERE.parents[1] / "crates" / "client" / "assets" / "test-sprites"
FIRST_INDEX = 96  # palette entries below this are the game's own (the client's palette.rs)
FACINGS = ["south", "south-east", "east", "north-east", "north", "north-west", "west", "south-west"]
MADE = ["south", "south-east", "east", "north-east", "north"]
MIRROR = {"north-west": "north-east", "west": "east", "south-west": "south-east"}
# The screen direction each facing walks in, to find the planted foot's backward shift.
DIRV = {"east": (1, 0), "south": (0, 1), "north": (0, -1), "south-east": (1, 1), "north-east": (1, -1)}

# The second side uses recolour.py's red for its team band.
RED = (0xD0, 0x20, 0x20)
# Measure each set separately so the large units can't crowd out smaller ones.
# Only team shades can share entries across sets. Keep a separate pair of skin ramps
# for each set. Per side, 64 ordinary shades and six lights leave 20 unmarked colours.
# Artwork drawn directly with the shared team ramp needs no separate team quantization.
TEAM_SHADES = np.array([.488, .688, .841, .975, 1.066, 1.205, 1.320, 1.417])
SHARES = {"beetles": {1: 4, 2: 8, 3: 5}, "dinosaurs": {1: 3, 2: 6, 3: 5},
          "amphibians": {1: 3, 2: 5, 3: 5}, "robots": {1: 4, 2: 5, 3: 5},
          "aliens": {2: 7, 3: 5}}
REGION_N = {1: ("team", len(TEAM_SHADES)), 2: ("main", sum(s[2] for s in SHARES.values())),
            3: ("second", sum(s[3] for s in SHARES.values()))}
SIDES = 2

# The 1x1 beetle's walking speed: its side-on stride (measure_stride facing east, 1.71 px a frame)
# at about 12 frames a second (Claude's choice, as the 2x2's).
BEETLE1_SPEED = 20
# Each unit: speed in px a second; size (1 small to 4 huge); whether a tail hangs below
# its feet facing north; and where each animation comes from, per made facing:
# (route, animation) or a dict of facing -> (route, animation). Its acts (ACTS) come as
# (route, animation) or (character, route, animation), drawn from its standing picture by
# PixelLab and placed where that picture fits them, or as the name of a rig3d.py act, drawn
# on the standing picture's canvas.
# For the battle in the movement demo (Henry: "we should set the demo up to make every
# animation show up in a realistic way (attack something, mine something, etc)"), the
# scout's and the Dinosaur's acts from the sprite tests: the scout's work and death passed
# ("walk, work, and death look good"); its spear thrust, the melee reroll, didn't quite
# ("the spear looks like it's phasing through its body, but it's improved from the
# original"); the Dinosaur's attack and death are the PixMiniMax rerolls Henry circled, the
# attack with its bolt drawn in. Henry, asked about the two weak ones: "In as they are".
UNITS = {
    "scout": dict(speed=40, size=1, tail_north=False,
                  stand="l1", walk=("l1", "walk_pmm"), jump=("l1", "jump"),
                  melee=("l1", "melee_r2"), work=("l1", "work"), death=("l1", "death")),
    # Its north and south were remade straight (SMALL_SWIM_CLIMB.md, round 3). Size 4:
    # its body is 112 px long facing east, and at size 3 (a 16 px footprint) two
    # walking together overlapped by half.
    "dinosaur": dict(speed=80, size=4, tail_north=True,
                     stand="l2ns",
                     walk={"south": ("l2ns", "walk_pmm"), "north": ("l2ns", "walk_pmm"),
                           "south-east": ("l2", "walk_pmm"), "east": ("l2", "walk_pmm"),
                           "north-east": ("l2", "walk_pmm")},
                     jump={"south": ("l2", "jump_r2"), "north": ("l2", "jump_r2"),
                           "south-east": ("l2", "jump"), "east": ("l2", "jump"), "north-east": ("l2", "jump")},
                     attack=("l2", "attack_r2_pmm"), death=("l2", "death_r2_pmm")),
    # Six legs. PixelLab's template walk gave
    # each facing its own gait, and skel_walk.py's first try at one gait in every facing,
    # ("skel", "walk"), was "a huge disaster" (Henry). The walk drawn from one rig built
    # in 3D (rig3d.py, design/rigging.md) has one gait in every facing. Henry, on it:
    # "looks pretty good", then, after the last fixes, "Yes, tusks fixed" and "Yes, keep
    # it"; asked whether to use it here: "Yes, use it". It stands in rig3d.py's
    # standing pictures, which are drawn larger than the template walk's.
    # Its ranged attack, the crystal shot PixMiniMax drew from text (run_pl.py crystal), from
    # the copy of it PixelLab knows as megabeast_se, route rig. Henry: "overall these seem
    # totally acceptable. I need to see them in game to but sure … let's just put them in".
    # Its work, the dig PixelLab drew from rig3d.py's rig (north lunges instead). Henry:
    # "alright put a backlog item to fix those grey pixels in the east facing and put it in".
    # Its melee attack, the gore PixelLab drew from rig3d.py's rig (north lunges instead).
    # Henry: "put it in the demo and make a backlog item to make it more vicious".
    # Its special, the crest flaring, PixMiniMax drew from text like the crystal shot.
    # Henry: "Into the demo".
    # Its crystal shot's projectile and impact, from projectile.py: crystal 3, tumbling,
    # landing in impact 1 (Henry: "Impact 1").
    # Its death, drawn by PixMiniMax from text. Henry: "death gifs look good too".
    # Its jump, PixelLab drew from rig3d.py's rig in place, on the standing picture's canvas;
    # the game moves it across the cliff. Henry: "It passes". It arcs `apex` px above the
    # cliff's top, its air frames shown `air_fps` a second, so it hangs in the air for the
    # taller arc (Claude's numbers); Henry: "can you add more 'up' to the arc?"
    "megabeast": dict(speed=36, size=4, tail_north=False, stand="rig3d", walk=("rig3d", "walk"), jump=("rig3d", "jump"),
                      apex=16, air_fps=5,
                      attack=("megabeast_se", "rig", "ranged"), work="dig", melee="gore",
                      special=("megabeast_se", "rig", "special"), death=("megabeast_se", "rig", "death"), shot=True),
    # The 2x2 beetle, whose animations Henry handed to Claude: its walk from the rig
    # (rig_beetle2.py); its ranged attack, horn jab, special and death as anim_beetle2.py's USE
    # has them; its flying form, which Henry passed ("They pass"), as flier() has it; and its horn
    # shot, which flies straight and point-first (horn_shot.py; Henry: "Yes, use them", then "It
    # passes"). Henry: "yes and make it easy for me to switch between the megabeast and the
    # beetle in the demo". No work yet. Its speed walks its 2 px side-on stride at about 12
    # frames a second, as the Megabeast's does; it flies at 60 px a second (Claude's choices).
    "beetle2": dict(speed=24, size=2, tail_north=False, made="beetle2", jump=None, fly_speed=60, shot="horn"),
    # The 1x1 beetle, each animation as Henry passed it (design/sprite-sheets.md): its walk, PixelLab's
    # template (south-east r2, east r7 from text, the antennae fixed facing south and north;
    # anim_beetle1.py's USE); its slingshot and its scoop (its work) drawn from the rig
    # (rig_beetle1.py); its stick hit, special and death from text; its flying form (land_beetle1.py,
    # air_beetle1.py); and its violet stone, which flies straight (stone_beetle1.py). Henry: "Yes,
    # export it". It walks its stride at about 12 frames a second, as the 2x2 does, and flies at the
    # 2x2's 60 px a second (Claude's choices).
    "beetle1": dict(speed=BEETLE1_SPEED, size=1, tail_north=False, made="beetle1", jump=None, fly_speed=60,
                    shot="stone"),
}
# Units with sheets (sheets.FORMS) that aren't in the demo yet: their unit_art config. The dinosaur
# set's 2x2 raptor, each animation as Henry passed it (design/art.md, "A dinosaur skin set";
# anim_raptor.py's USE), its hand outlined facing south-east. Its feet are its lowest pixels standing
# in every facing, so no tail facing north.
# The 1x1 ostrich, each animation as Henry passed it (design/art.md; anim_ostrich.py's USE), and its wing shot's
# pellets (pellet_ostrich.py). Its feet are its lowest pixels standing in every facing too. Facing south-east its stride is given
# (Claude's measure): measure_stride matched its long legs onto themselves 10 to 16 px up the picture in half the
# pairs of frames, for 6.83 px a frame, where the other half moved 2 to 3.6 px; its north-east walk, measured
# alone, moves 3.16 (2.2 to 4.1 in every pair), so south-east takes that, and north-east south-east's, as ever.
SHEET_ONLY = {"raptor": dict(size=2, tail_north=False, made="raptor", shot="beam"),
              "ostrich": dict(size=1, tail_north=False, made="ostrich", shot="pellet", stride={"south-east": 3.16}),
              "pterosaur": dict(size=3, tail_north=False, made="pterosaur", shot="bolt")}
# The walks scene plays each ground dinosaur at about 12 frames a second side on.
# The sauropod's 16 poses cover 26.4 px at 1.65 px per frame. Matches use the unit's own speed.
UNITS.update(raptor=dict(SHEET_ONLY["raptor"], speed=36), ostrich=dict(SHEET_ONLY["ostrich"], speed=49),
             pterosaur=dict(SHEET_ONLY["pterosaur"], speed=0, fly_speed=60),
             triceratops=dict(size=3, speed=36), sauropod=dict(size=4, speed=20),
             toad=dict(size=1, speed=24), axolotl=dict(size=1, speed=24), bullfrog=dict(size=2, speed=48),
             treefrog=dict(size=1, speed=0, fly_speed=60), salamander=dict(size=2, speed=48),
             robot2=dict(size=2, speed=84, fly_speed=60), robot2_buggy=dict(size=2, speed=72),
             robot1=dict(size=1, speed=84), robot3=dict(size=3, speed=48),
             caecilian=dict(size=2, speed=48), kentrosaurus=dict(size=2, speed=48),
             giraffe_beetle=dict(size=3, speed=36), cube_worker=dict(size=1, speed=24),
             oct_skirmisher=dict(size=1, speed=36), ico_mage=dict(size=1, speed=36),
             dod_guard=dict(size=1, speed=36),
             tetra_rider=dict(size=1, speed=0, fly_speed=60))
# What a unit does in place: its attacks (ranged and melee), its special, its work and its death.
ACTS = ("attack", "melee", "special", "work", "death")


def skel_walk(unit: str, facing: str) -> list[np.ndarray]:
    """A walk skel_walk.py had PixelLab draw from one gait."""
    d = HERE / "raw" / "pixellab" / f"{unit}_l2" / "skel_walk" / facing
    return [np.asarray(Image.open(d / f"walk_{i}.png").convert("RGBA")) for i in range(8)]


RIG3D = HERE / "raw" / "pixellab"


def rig3d_stand(unit: str, facing: str) -> np.ndarray:
    """A standing picture rig3d.py drew its walk from."""
    return np.asarray(Image.open(RIG3D / f"{unit}_se" / "stance" / f"{facing}.png").convert("RGBA"))


def rig3d_walk(unit: str, facing: str) -> list[np.ndarray]:
    """A walk PixelLab drew from rig3d.py's rig (north-east with the far hind leg spliced in)."""
    d = RIG3D / f"{unit}_se" / "rig3d" / facing
    return [np.asarray(Image.open(d / f"walk_{i}.png").convert("RGBA")) for i in range(8)]


def rig3d_act(unit: str, facing: str, kind: str | None) -> list[np.ndarray] | None:
    """An act PixelLab drew from rig3d.py's rig on the standing picture's canvas, the dig (its
    work), the gore (its melee attack) or the jump; None for none."""
    if kind is None:
        return None
    d = RIG3D / f"{unit}_se" / "rig3d" / kind / facing
    return [np.asarray(Image.open(d / f"{kind}_{i}.png").convert("RGBA")) for i in range(8)]


def place(stand: np.ndarray, act: list[np.ndarray], ends_standing: bool) -> tuple[int, int]:
    """Where the standing picture's canvas sits in an act's canvas (check.py's _place_anim). Where
    the standing picture's canvas is the bigger (the Dinosaur's, which stands in its jump's
    first frame), its picture alone is fitted, and the offset can be negative."""
    if stand.shape[0] <= act[0].shape[0] and stand.shape[1] <= act[0].shape[1]:
        return _place_anim(stand, act, ends_standing)
    ys, xs = np.nonzero(opaque(stand))
    y0, x0 = ys.min(), xs.min()
    ox, oy = _fit(stand[y0:ys.max() + 1, x0:xs.max() + 1], [act[0], act[-1]] if ends_standing else act[:1])
    return ox - x0, oy - y0


def act_frames(unit: str, cfg: dict, facing: str, name: str, char) -> tuple[list[np.ndarray] | None, bool]:
    """One of a unit's acts in a facing, and whether it's drawn on its standing picture's
    canvas (a rig3d.py act) rather than placed where that picture fits it."""
    spec = cfg.get(name)
    if spec is None:
        return None, False
    if isinstance(spec, str):
        return rig3d_act(unit, facing, spec), True
    who, route, anim = spec if len(spec) == 3 else (unit, *spec)
    return char(who, route)["anims"][(anim, facing)], False


_BEETLE: dict = {}


def beetle2_made(facing: str) -> tuple[np.ndarray, list[np.ndarray], None, dict]:
    """The beetle facing one of the made facings: its standing picture, its walk from the rig, no
    jump, and its acts, each as anim_beetle2.py's USE picks it and its previews showed it. The horn
    jab and the rake (its work) drawn from the rig are on the standing picture's canvas; the rest
    are placed."""
    import anim_beetle2 as ab
    import check as ck
    if "char" not in _BEETLE:
        _BEETLE["char"] = ck.load_char(ab.UNIT, ab.ROUTE)
    stand = np.asarray(Image.open(ab.STANCE / f"{facing}.png").convert("RGBA"))
    walk = [np.asarray(Image.open(ab.B2 / "rig" / facing / f"walk_{i}.png").convert("RGBA")) for i in range(8)]
    acts = {}
    for name, kind in (("work", "work"), ("attack", "ranged"), ("melee", "melee"), ("special", "special"),
                       ("death", "death")):
        src = ab.USE[kind].get(facing, ab.USE[kind]["*"])
        acts[name] = (ab.anim_frames(kind, facing, src, _BEETLE["char"]), src == "rig")
    return stand, walk, None, acts


def beetle1_made(facing: str) -> tuple[np.ndarray, list[np.ndarray], None, dict]:
    """The 1x1 beetle facing one of the made facings: its standing picture, its walk, no jump, and its
    acts. Its walk, stick hit, special and death are the draws anim_beetle1.py's USE picks (the walk's
    antennae fixed where they were), placed where the standing picture fits them; its slingshot and
    scoop are rig_beetle1.py's, on the standing picture's canvas."""
    import anim_beetle1 as ab
    import rig_beetle1 as RB
    if "char1" not in _BEETLE:
        _BEETLE["char1"] = ab.load()
    c = _BEETLE["char1"]
    stand = np.asarray(Image.open(ab.STANCE / f"{facing}.png").convert("RGBA"))

    def drawn(kind: str) -> list[np.ndarray]:
        anim = c["anims"][(ab.key(kind, ab.USE[kind].get(facing, ab.USE[kind]["*"])), facing)]
        fixed = ab.FIXED / kind / facing
        if fixed.exists():
            anim = [np.asarray(Image.open(fixed / f"{kind}_{i}.png").convert("RGBA")) for i in range(len(anim))]
        return anim

    def rigged(act: str) -> list[np.ndarray]:
        return [np.asarray(Image.open(RB.OUT / act / facing / f"{k}.png").convert("RGBA")) for k in range(RB.FRAMES)]

    acts = {"attack": (rigged("shot"), True), "work": (rigged("scoop"), True), "melee": (drawn("melee"), False),
            "special": (drawn("special"), False), "death": (drawn("death"), False)}
    return stand, drawn("walk"), None, acts


def raptor_made(facing: str) -> tuple[np.ndarray, list[np.ndarray], list[np.ndarray], dict]:
    """The raptor facing one of the made facings: its standing picture, its walk, its jump and its acts,
    each the draw anim_raptor.py's USE picks (facing south-east, the walk drawn facing south), the hand
    outlined facing south-east; all drawn by PixelLab from the standing picture, and placed where that
    picture fits them."""
    import anim_raptor as ar
    acts = {name: (ar.drawn(kind, facing), False) for name, kind in
            (("attack", "ranged"), ("melee", "melee"), ("special", "special"), ("work", "work"), ("death", "death"))}
    return ar.standing(facing), ar.drawn("walk", facing), ar.drawn("jump", facing), acts


def ostrich_made(facing: str) -> tuple[np.ndarray, list[np.ndarray], list[np.ndarray], dict]:
    """The 1x1 ostrich facing one of the made facings, as raptor_made has the raptor: each animation the draw
    anim_ostrich.py's USE picks, all drawn by PixelLab from the standing picture (facing south-east and north-east
    the walk drawn back to it), and placed where that picture fits them."""
    import anim_ostrich as ao
    acts = {name: (ao.drawn(kind, facing), False) for name, kind in
            (("attack", "ranged"), ("melee", "melee"), ("special", "special"), ("work", "work"), ("death", "death"))}
    return ao.standing(facing), ao.drawn("walk", facing), ao.drawn("jump", facing), acts


# Both beetles share a four-frame wingbeat across their airborne actions.
# The 1x1 has an extra action for work.
WINGBEATS = ("fly", "air_melee", "air_attack", "air_special")


def wingbeats(unit: str, src: str, size: int, actions: tuple[str, ...]) -> dict[str, list[np.ndarray]]:
    """Each action has one row per drawn facing in MADE order on the original landing canvas."""
    with Image.open(HERE / "sprites" / f"{unit}_wingbeats.png") as sheet:
        assert sheet.size == (8 * size, len(actions) * len(MADE) * size)
        anims = {}
        for row, name in enumerate(actions):
            y = (row * len(MADE) + MADE.index(src)) * size
            strip = np.asarray(sheet.crop((0, y, sheet.width, y + size)))
            anims[name] = np.hsplit(strip, 8)
        return anims


def flier(facing: str) -> tuple[dict[str, list[np.ndarray]], tuple[float, float]]:
    """The flying form facing any facing, every frame on the landing's canvas (land_beetle2.py),
    and the ground point under it there: where its standing picture's ground point sits on that
    canvas, as the landing ends. The west side is the east side flipped."""
    import anim_beetle2 as ab
    import land_beetle2 as L
    src = MIRROR.get(facing, facing)
    anims = wingbeats("beetle2", src, L.LAND, WINGBEATS)
    anims["air_death"] = ab._frames(ab.CLIPS / f"air_death_{ab.F6}" / src)
    anims["land"] = [np.asarray(im) for im in L.drawn(src)]
    stand = np.asarray(Image.open(ab.STANCE / f"{src}.png").convert("RGBA"))
    gx, gy = L.ground_at(src)
    ground = (round(gx) + body_x(stand), round(gy) + _feet(stand, False)[1])
    if facing in MIRROR:
        anims = {name: [flip(f) for f in fr] for name, fr in anims.items()}
        ground = (L.LAND - 1 - ground[0], ground[1])
    return anims, ground


def flier1(facing: str) -> tuple[dict[str, list[np.ndarray]], tuple[float, float]]:
    """The 1x1's flying form facing any facing, as flier() has the 2x2's."""
    import air_beetle1 as A
    import anim_beetle1 as ab
    import land_beetle1 as L
    src = MIRROR.get(facing, facing)
    anims = wingbeats("beetle1", src, L.LAND, WINGBEATS + ("air_work",))
    anims["air_death"] = [np.asarray(im) for im in A.frames_of("air_death", src)]
    anims["land"] = [np.asarray(im) for im in L.drawn(src)]
    stand = np.asarray(Image.open(ab.STANCE / f"{src}.png").convert("RGBA"))
    gx, gy = L.ground_at(src)
    ground = (round(gx) + body_x(stand), round(gy) + _feet(stand, False)[1])
    if facing in MIRROR:
        anims = {name: [flip(f) for f in fr] for name, fr in anims.items()}
        ground = (L.LAND - 1 - ground[0], ground[1])
    return anims, ground


# The 3x3 pterosaur's, an air form only: its flying loop (air_pterosaur.py; Henry: "Seed 2", and facing north
# "r2n_s2 passes"), its four actions drawn from its rig (rig_pterosaur.py; Henry: "that will work for now", then of
# the east work, "It passes") and its death from text (air_pterosaur.py).
FLY_ANIMS3 = {"air_melee": "melee", "air_attack": "ranged", "air_special": "special", "air_work": "work"}
# How high it flies: the spot on the ground under it is this many px below its feet as they hang in its flying
# picture, straight under its body (*Claude's number*, as the beetle fliers' grow with their size: the 1x1's flying
# loop hangs 5 to 7 px above its spot, the 2x2's 15 to 19 as it glides). It never lands, so no landing sets it.
PTERO_CLEAR = 24


def flier3(facing: str) -> tuple[dict[str, list[np.ndarray]], tuple[float, float]]:
    """The pterosaur facing any facing, every frame on its 160 px flying canvas, and the ground point under it
    there. The west side is the east side flipped."""
    import air_pterosaur as A
    import rig_pterosaur as R
    src = MIRROR.get(facing, facing)
    anims = {"fly": [np.asarray(im) for im in R.hover(src)]}
    for name, act in FLY_ANIMS3.items():
        anims[name] = [np.asarray(im) for im in R.drawn(act, src)]
    anims["air_death"] = [np.asarray(im) for im in A.frames_of("death", src)]
    p = R.PINS[src]
    ground = (float(p["body"][0]), float(max(p["leg_left_foot"][1], p["leg_right_foot"][1]) + PTERO_CLEAR))
    if facing in MIRROR:
        anims = {name: [flip(f) for f in fr] for name, fr in anims.items()}
        ground = (A.CANVAS - 1 - ground[0], ground[1])
    return anims, ground


def pterosaur_art() -> dict:
    """The pterosaur in unit_art's shape: its air form in all eight facings, the west side flipped; its bolts, a pair
    leaving its two eyes at once on each jolt of its glare (pulse_pterosaur.py), their shadows on the ground under
    them, the first pair as the launch and the other place and every pair in volleys; the bolt turned
    pulse_pterosaur.HEADINGS ways, held by its middle, and its spark, by the spot it strikes."""
    import air_pterosaur as A
    import pulse_pterosaur as PP
    frames, launches, others, volleys, effects = [], {}, {}, {}, []
    for facing in FACINGS:
        src = MIRROR.get(facing, facing)
        anims, (gx, gy) = flier3(facing)
        for name, fr in anims.items():
            for i, f in enumerate(fr):
                frames.append((facing, name, i, f, gx, gy, False))
        pairs = []
        for k in PP.FIRE:
            eyes = [(float(x), float(y)) for x, y in PP.eyes(src, k)]
            if facing in MIRROR:
                eyes = [(A.CANVAS - 1 - x, y) for x, y in eyes]
            pairs.append((k, *((x - gx, 0.0, gy - y) for x, y in eyes)))
        volleys[("air_attack", facing)] = pairs
        launches[("air_attack", facing)] = (pairs[0][0], *pairs[0][1])
        others[("air_attack", facing)] = pairs[0][2]
    for i, a in enumerate(PP.shots()):
        effects.append(("shot", i, a, a.shape[1] / 2, a.shape[0] / 2))
    for i, a in enumerate(PP.sparks()):
        effects.append(("hit", i, a, a.shape[1] / 2, a.shape[0] / 2 + PP.STRIKE_HEIGHT))
    return dict(frames=frames, strides={}, launches=launches, others=others, volleys=volleys, burst=None,
                effects=effects, straight=(PP.SPEED, 1, PP.STRIKE_HEIGHT), apex=0.0, air_fps=0.0)


def stone_launch(facing: str, air: bool) -> tuple[float, float, float, float]:
    """Where the 1x1's stone leaves from (stone_beetle1.shooter): the fork in the release frame and
    the ground under it, on the shot's canvas. The west side is flipped as flip() flips its frames,
    pixel for pixel."""
    import air_beetle1 as A
    import rig_beetle1 as RB
    src = MIRROR.get(facing, facing)
    _, _, fx, fy, gx, gy = stone_beetle1.shooter(src, air)
    if air:
        # The new ranged loop is one pixel higher at release. The redrawn
        # northeast hand also moves the stone 11 px right and 2 px down.
        fy -= 1
        if src == "north-east":
            fx += 11
            gx += 11
            fy += 2
    if facing in MIRROR:
        w = A.CANVAS if air else RB.CANVAS
        fx, gx = w - 1 - fx, w - 1 - gx
    return fx, fy, gx, gy


def team_ramp(t: np.ndarray, colour: tuple[int, int, int]) -> np.ndarray:
    """The team ramp in the given colour, each shade scaled by t below the mean and
    toward white above it (recolour.py's ramp, the client's colors::shade)."""
    c = np.array(colour, float)
    out = np.where(t[:, None] <= 1, c * t[:, None], c + (255 - c) * ((t[:, None] - 1) / max(t.max() - 1, 1e-6)) * 0.7)
    return np.clip(np.round(out), 0, 255).astype(np.int32)


def source(spec, facing):
    if spec is None:
        return None
    return spec[facing] if isinstance(spec, dict) else spec


def measure_stride(frames: list[np.ndarray], facing: str, R: int = 16) -> float | None:
    """How far the planted foot moves per frame (design/sprite-sheets.md, section 3). Per
    pair of frames, take the feet band's pixels that don't stay put, and find the shift
    against the facing that keeps the most of them in place: the planted foot. The median
    over the cycle. It matched the hand measures (Dinosaur east 10.05 against 10.5, south
    4.55 against 4.5, scout east 2.0 against 2.25), but not facing north, where the body
    hides the feet, so north uses south's."""
    ux, uy = DIRV[facing]
    shifts = []
    n = len(frames)
    for k in range(n):
        a, b = frames[k], frames[(k + 1) % n]
        ma, mb = opaque(a), opaque(b)
        ys, _ = np.nonzero(ma)
        band = ys.max() - max(4, int(0.25 * (ys.max() - ys.min())))
        A, B = a[..., :3].astype(int), b[..., :3].astype(int)
        H, W = ma.shape
        mov = ma & ~(mb & (np.abs(A - B).sum(-1) < 30))
        mov[:band] = False
        my, mx = np.nonzero(mov)
        if len(my) < 3:
            continue
        best = (0, None)
        for dy in range(-R, R + 1):
            for dx in range(-R, R + 1):
                if dx * ux + dy * uy >= 0:
                    continue
                ty, tx = my + dy, mx + dx
                ok = (ty >= 0) & (ty < H) & (tx >= 0) & (tx < W)
                hit = mb[ty[ok], tx[ok]] & (np.abs(A[my[ok], mx[ok]] - B[ty[ok], tx[ok]]).sum(-1) < 40)
                if int(hit.sum()) > best[0]:
                    best = (int(hit.sum()), (dx, dy))
        if best[1]:
            shifts.append(float(np.hypot(*best[1])))
    return float(np.median(shifts)) if shifts else None


def cut(f: np.ndarray) -> bool:
    """Whether a picture runs off its canvas: opaque on an edge."""
    m = opaque(f)
    return bool(m[0].any() or m[-1].any() or m[:, 0].any() or m[:, -1].any())


def body_x(f: np.ndarray) -> float:
    return float(np.median(np.nonzero(opaque(f))[1]))


def flip(f: np.ndarray) -> np.ndarray:
    return f[:, ::-1].copy()


def feet_info(f: np.ndarray, tail: bool, ax: float, ay: float) -> str:
    """Where a frame's feet are, from its ground point: the lowest row left and right of
    the body's middle (_feet_lr), and the feet band's left and right ends, from its
    bottom 15% of rows (as the east-west cliff mock found the front and back foot). None for
    an empty frame or a final single-column spark, which has no left and right feet."""
    if np.count_nonzero(opaque(f).any(axis=0)) < 2:
        return "0 0 0 0"
    _, yl, yr = _feet_lr(f, tail)
    ys, xs = np.nonzero(opaque(f))
    sel = ys >= ys.max() - max(3, round(0.15 * (ys.max() - ys.min())))
    return f"{yl - ay:.1f} {yr - ay:.1f} {xs[sel].min() - ax:.1f} {xs[sel].max() - ax:.1f}"


_CHARS: dict[tuple[str, str], dict] = {}


def char(unit: str, route: str) -> dict:
    """A PixelLab character's download in raw/, loaded once."""
    if (unit, route) not in _CHARS:
        c = load_char(unit, route)
        if c is None:
            raise SystemExit(f"no PixelLab download for {unit} {route} in raw/")
        _CHARS[(unit, route)] = c
    return _CHARS[(unit, route)]


def unit_art(unit: str, cfg: dict) -> dict:
    """A unit's frames from where they were drawn, in all eight facings, the west side flipped:
    - frames: (facing, anim, index, rgba, anchor x, anchor y, tail), the anchor the point it
      stands on, and tail whether a tail hangs below its feet;
    - strides: facing -> px moved per walk frame;
    - launches: (anim, facing) -> the frame its projectile leaves at, the projectile's shadow
      from the ground point, and how high above it the projectile starts;
    - others: for a burst from two places by turns (the ostrich's wings), (anim, facing) -> the other
      place, (shadow dx, shadow dy, height) as the launch's;
    - burst: for a burst, dict(until=its last frame, rate=projectiles a tick, spread=px about the
      strike spot), or None;
    - effects: (anim, index, rgba, anchor x, anchor y), its projectile (shot) and impact (hit);
    - straight: (px a tick, ticks a hit frame, strike height) for a projectile that flies
      straight, or None;
    - apex: how far above a cliff's top its jumps arc, in px (0 to rise just to the top);
    - air_fps: how many of its jump's air frames show a second (0 for the usual).
    - volleys: for pairs leaving two places at once on several frames (the pterosaur's eyes), (anim, facing) ->
      [(frame, (shadow dx, shadow dy, height), (the other's)), ...], or none.
    sheets.py writes the skin sets' sheets from it; main reads those instead, where they exist."""
    if cfg.get("made") == "pterosaur":
        return pterosaur_art()
    frames = []
    strides: dict[str, float] = {}
    launches: dict[tuple[str, str], tuple[int, float, float, float]] = {}
    others: dict[tuple[str, str], tuple[float, float, float]] = {}
    burst = None
    effects = []
    straight = None
    made = {}
    on_stand: dict[str, bool] = {}  # facing -> whether its jump is drawn on the standing picture's canvas
    for facing in MADE:
        tail = cfg["tail_north"] and facing == "north"
        if cfg.get("made") in ("beetle2", "beetle1", "raptor", "ostrich"):
            stand, walk, jump, acts = {"beetle2": beetle2_made, "beetle1": beetle1_made,
                                       "raptor": raptor_made, "ostrich": ostrich_made}[cfg["made"]](facing)
            made[facing] = (stand, walk, jump, tail, acts)
            s = cfg.get("stride", {}).get(facing) or (
                measure_stride(walk, facing) if facing not in ("north", "north-east") else None)
            if s:
                strides[facing] = s
            elif facing not in ("north", "north-east"):
                strides[facing] = 4.0
            continue
        stand = rig3d_stand(unit, facing) if cfg["stand"] == "rig3d" else char(unit, cfg["stand"])["rot"][facing]
        wr, wk = source(cfg["walk"], facing)
        if wr == "skel":
            walk = skel_walk(unit, facing)
        elif wr == "rig3d":
            walk = rig3d_walk(unit, facing)
        else:
            walk = char(unit, wr)["anims"][(wk, facing)]
        js = source(cfg["jump"], facing)
        jump = (rig3d_act(unit, facing, js[1]) if js[0] == "rig3d" else char(unit, js[0])["anims"][(js[1], facing)])             if js else None
        jump_on_stand = bool(js) and js[0] == "rig3d"
        # The Dinosaur's standing pictures are on a 96 px canvas, and facing south,
        # south-east, east and north-east its tail or nose runs off it. Henry: "this
        # is about the dinosaur's nose and tail getting cut off". Its jump's first
        # frame is the same standing pose, drawn whole on a bigger canvas.
        if cut(stand) and jump is not None and not cut(jump[0]):
            print(f"{unit} {facing}: the standing picture runs off its canvas; standing in the jump's first frame")
            stand = jump[0]
        acts = {name: act_frames(unit, cfg, facing, name, char) for name in ACTS}
        made[facing] = (stand, walk, jump, tail, acts)
        on_stand[facing] = jump_on_stand
        if facing != "north" and facing != "north-east":
            s = measure_stride(walk, facing)
            strides[facing] = s if s else 4.0
    strides["north"] = strides["south"]
    strides["north-east"] = strides["south-east"]
    for facing in FACINGS:
        src = MIRROR.get(facing, facing)
        stand, walk, jump, tail, acts = made[src]
        if facing in MIRROR:
            stand, walk = flip(stand), [flip(f) for f in walk]
            jump = [flip(f) for f in jump] if jump else None
            acts = {name: ([flip(f) for f in act] if act else None, canvas) for name, (act, canvas) in acts.items()}
        strides[facing] = strides[src]
        sx, sy = body_x(stand), _feet(stand, tail)[1]
        frames.append((facing, "stand", 0, stand, sx, sy, tail))
        wy = _feet_anchor(walk, tail)[1]
        wx = float(np.mean([body_x(f) for f in walk]))
        for i, f in enumerate(walk):
            frames.append((facing, "walk", i, f, wx, wy, tail))
        if jump:
            # A jump drawn from rig3d.py's rig is on the standing picture's canvas: it stands
            # where the standing picture does, as the rig's acts do. Otherwise, where its first
            # frame's feet are.
            jx, jy = (sx, sy) if on_stand.get(src) else (body_x(jump[0]), _feet(jump[0], tail)[1])
            for i, f in enumerate(jump):
                frames.append((facing, "jump", i, f, jx, jy, tail))
        for name in ACTS:
            act, canvas = acts[name]
            if not act:
                continue
            if canvas:
                # The rig's acts are drawn on the standing picture's canvas, feet
                # planted: they stand where the standing picture does.
                tx, ty = sx, sy
            else:
                # PixelLab drew it on its own canvas, from the standing picture: it
                # stands where the standing picture sits in its first and last frames,
                # as it ends standing, or in its first, for a death.
                ox, oy = place(stand, act, ends_standing=name != "death")
                tx, ty = sx + ox, sy + oy
            for i, f in enumerate(act):
                frames.append((facing, name, i, f, tx, ty, tail))
            if name == "attack" and cfg.get("shot") == "horn":
                # The horn leaves the nose at its flash, horn_shot.NOSE px up, its shadow
                # under it (horn_shot.shooter, as its previews fired it).
                _, _, k, fx, fy, height = horn_shot.shooter(facing, air=False)
                launches[("attack", facing)] = (k, fx - tx, fy + height - ty, height)
            elif name == "attack" and cfg.get("shot") == "stone":
                # The stone leaves the slingshot's fork in the release frame, its shadow on the
                # ground under the fork (stone_beetle1.shooter, as its previews fired it).
                fx, fy, gx, gy = stone_launch(facing, air=False)
                launches[("attack", facing)] = (stone_beetle1.RELEASE, gx - tx, gy - ty, gy - fy)
            elif name == "attack" and cfg.get("shot") == "beam":
                # The beam leaves the eye (facing north-east and north, the head) in the launch
                # frame, its shadow on the ground under it (beam_raptor.start). A pixel is where
                # its index is, as the sheets flip the west side about the point's pixel.
                k, ey, ex = beam_raptor.start({v: s for s, v in beam_raptor.LONG.items()}[src])
                if facing in MIRROR:
                    ex = act[k].shape[1] - 1 - ex
                launches[("attack", facing)] = (k, ex - tx, 0.0, ty - ey)
            elif name == "attack" and cfg.get("shot") == "pellet":
                # The pellets leave its two wing tips by turns from the burst's first frame, each
                # wing's furthest reach (pellet_ostrich.muzzles), their shadows on the ground under
                # them: the first wing's is the launch, the other's goes beside it. Found on the
                # drawn side, flipped for the west side as the beam's eye is.
                import pellet_ostrich as PO
                w = act[0].shape[1]
                drawn_act = [f[:, ::-1] for f in act] if facing in MIRROR else act
                at = (w - 1 - tx, ty) if facing in MIRROR else (tx, ty)
                tips = PO.muzzles(drawn_act, at, {v: s for s, v in beam_raptor.LONG.items()}[src])
                if facing in MIRROR:
                    tips = [(w - 1 - x, y) for x, y in tips]
                (x0, y0), (x1, y1) = tips
                launches[("attack", facing)] = (PO.FIRE[0], x0 - tx, 0.0, ty - y0)
                others[("attack", facing)] = (x1 - tx, 0.0, ty - y1)
            elif name == "attack" and cfg.get("shot"):
                # Where its projectile leaves from: the burst, from the ground point, at
                # the attack's third frame.
                held = np.zeros_like(act[0])
                held[oy:oy + stand.shape[0], ox:ox + stand.shape[1]] = stand
                bx, by = projectile.launch_point(held, act)
                launches[("attack", facing)] = (2, bx - tx, 0.0, ty - by)
        if cfg.get("fly_speed"):
            anims, (gx, gy) = (flier1 if cfg.get("made") == "beetle1" else flier)(facing)
            for name, fr in anims.items():
                for i, f in enumerate(fr):
                    frames.append((facing, name, i, f, gx, gy, False))
            if cfg.get("shot") == "horn":
                # From the air: its flash, and the shadow under it, which the landing's drop
                # puts further down (horn_shot.shooter).
                _, _, k, fx, fy, height = horn_shot.shooter(facing, air=True)
                launches[("air_attack", facing)] = (k, fx - gx, fy + height - gy, height)
            elif cfg.get("shot") == "stone":
                # From the air: the fork on the flying canvas, the ground under it far below.
                fx, fy, sx_, sy_ = stone_launch(facing, air=True)
                launches[("air_attack", facing)] = (stone_beetle1.RELEASE, sx_ - gx, sy_ - gy, sy_ - fy)
    if cfg.get("shot") == "horn":
        _, _, _, _, _, ticks, speed = horn_shot.ROUNDS[horn_shot.CHOSEN_ROUND]
        straight = (speed, ticks, horn_shot.HIT)
        # The horn, turned 16 ways clockwise from pointing east, each held by its middle; its
        # burst, by the spot it strikes, horn_shot.HIT px above the ground.
        horn = Image.open(horn_shot.OUT / f"{horn_shot.CHOSEN[0]}.png").convert("RGBA")
        for i, f in enumerate(horn_shot.turns(horn)):
            a = np.asarray(f.convert("RGBA"))
            effects.append(("shot", i, a, a.shape[1] / 2, a.shape[0] / 2))
        for i, f in enumerate(horn_shot.cut(horn_shot.OUT / f"{horn_shot.CHOSEN[1]}.png")):
            a = np.asarray(f.convert("RGBA"))
            effects.append(("hit", i, a, a.shape[1] / 2, a.shape[0] / 2 + horn_shot.HIT))
    elif cfg.get("shot") == "stone":
        straight = (stone_beetle1.SPEED, stone_beetle1.BURST_TICKS, stone_beetle1.HIT)
        # The stone, one frame for every heading, held by its middle; its burst, by the spot it
        # strikes, stone_beetle1.HIT px above the ground.
        a = np.asarray(stone_beetle1.stone(stone_beetle1.CHOSEN))
        effects.append(("shot", 0, a, a.shape[1] / 2, a.shape[0] / 2))
        for i, f in enumerate(stone_beetle1.burst()):
            a = np.asarray(f)
            effects.append(("hit", i, a, a.shape[1] / 2, a.shape[0] / 2 + stone_beetle1.HIT))
    elif cfg.get("shot") == "pellet":
        # The pellet, one frame for every heading, held by its middle; its spark, by the spot it
        # strikes, pellet_ostrich.STRIKE_HEIGHT px above the ground, a frame a tick. The burst's
        # numbers go into the ostrich's manifest.
        import pellet_ostrich as PO
        straight = (PO.SPEED, 1, PO.STRIKE_HEIGHT)
        burst = dict(until=PO.FIRE[-1], rate=PO.RATE, spread=PO.SPREAD)
        a = PO.shot()
        effects.append(("shot", 0, a, a.shape[1] / 2, a.shape[0] / 2))
        for i, a in enumerate(PO.sparks()):
            effects.append(("hit", i, a, a.shape[1] / 2, a.shape[0] / 2 + PO.STRIKE_HEIGHT))
    elif cfg.get("shot") == "beam":
        # The beam's cross-sections (lit, flickering, fading), each held by its middle pixel; its
        # spark, by the spot it strikes, its middle pixel (beam_raptor.py). The game lays the beam
        # out from them.
        for i, a in enumerate(beam_raptor.cross_sections()):
            effects.append(("shot", i, a, (a.shape[1] - 1) / 2, (a.shape[0] - 1) / 2))
        for i, a in enumerate(beam_raptor.sparks()):
            effects.append(("hit", i, a, (a.shape[1] - 1) / 2, (a.shape[0] - 1) / 2))
    elif cfg.get("shot"):
        # The projectile, tumbling, held by its middle; its impact, by where it lands.
        for i, f in enumerate(projectile.tumble(Image.open(projectile.OUT / f"{projectile.CHOSEN}.png"))):
            a = np.asarray(f.convert("RGBA"))
            effects.append(("shot", i, a, a.shape[1] / 2, a.shape[0] / 2))
        hit = projectile.impact_frames(projectile.HIT)
        foot = projectile.impact_foot(hit)
        for i, f in enumerate(hit):
            a = np.asarray(f)
            effects.append(("hit", i, a, a.shape[1] / 2, foot + 0.5))
    return dict(frames=frames, strides=strides, launches=launches, others=others, burst=burst, effects=effects,
                straight=straight, apex=float(cfg.get("apex", 0.0)), air_fps=float(cfg.get("air_fps", 0.0)))


def main() -> None:
    import sheets
    # (unit, facing, anim, index, rgba, anchor x, anchor y, extra) per frame; an effect's
    # facing is None
    frames = []
    masked_effects = []
    strides: dict[tuple[str, str], float] = {}
    # (unit, anim, facing) -> each place its projectiles leave from, in the order they leave them: the frame it
    # leaves at, the projectile's shadow, from the ground point, and how high above it the projectile starts. One
    # place, two by turns for a burst, or one or two at each listed launch frame.
    launches: dict[tuple[str, str, str], list[tuple[int, float, float, float]]] = {}
    straights: dict[str, tuple[float, int, float]] = {}
    streams: dict[str, int] = {}
    arcs: dict[str, tuple[float, float]] = {}
    # The colour regions, as a skin set's mask sheet marks them, by frame; check.py's team_mask finds
    # a test unit's team band by its hue.
    marked: dict[int, np.ndarray] = {}
    contacts, casts = {}, {}
    for unit, cfg in UNITS.items():
        # A skin set's unit comes from its sheets (sheets.py, design/sprite-format.md); a test
        # unit from where it was drawn.
        art = sheets.load(unit) if unit in sheets.FORMS else unit_art(unit, cfg)
        contacts[unit] = art.get("contacts", {})
        for key, cast in art.get("casts", {}).items():
            casts[unit, *key] = cast
        # A hovering ground unit is already clear of its anchor at rest. Measure its
        # feet relative to the standing hem, without moving either the art or its cast.
        rest = {}
        ground = sheets.FORMS[unit][0] if unit in sheets.FORMS else None
        if ground and sheets.manifest(ground).get("jump", {}).get("relative_lift", False):
            for facing, anim, _, f, _, ay, tail in art["frames"]:
                if anim == "stand":
                    _, left, right = _feet_lr(f, tail)
                    rest[facing] = (left + right) / 2 - ay
        for facing, anim, i, f, ax, ay, tail in art["frames"]:
            baseline = ay + rest[facing] if rest and anim in ("stand", "walk", "jump") else ay
            frames.append((unit, facing, anim, i, f, ax, ay, feet_info(f, tail, ax, baseline)))
        for facing, anim, i, f, ax, ay, anchors in art.get("tools", []):
            frames.append((unit, facing, "work_tool", i, f, ax, ay, (anim, anchors)))
        for anim, i, f, ax, ay in art["effects"]:
            target = masked_effects if id(f) in art.get("masks", {}) else frames
            target.append((unit, None, anim, i, f, ax, ay, ""))
        marked.update(art.get("masks", {}))
        # Each form's icon, kept whole: a square for the selection panel and the blueprint screen.
        for form, (ic, km) in art.get("icons", {}).items():
            frames.append((unit, form, "icon", 0, ic, 0.0, 0.0, ""))
            marked[id(ic)] = km
        for facing, s in art["strides"].items():
            strides[(unit, facing)] = s
        for (anim, facing), v in art["launches"].items():
            volley = art.get("volleys", {}).get((anim, facing))
            if volley:
                launches[(unit, anim, facing)] = [(k, *p) for k, *places in volley for p in places]
            elif (anim, facing) in art.get("others", {}):
                launches[(unit, anim, facing)] = [v, (v[0], *art["others"][(anim, facing)])]
            else:
                launches[(unit, anim, facing)] = [v]
        if art["straight"]:
            straights[unit] = art["straight"]
            if art.get("stream_frames"):
                streams[unit] = art["stream_frames"]
        arcs[unit] = (art.get("apex", 0.0), art.get("air_fps", 0.0))

    # One palette for every sprite, 160 colours from the sampled opaque pixels: each colour region's
    # ramp (REGION_N), the first side's, then the same again for the second side, which a player's
    # colours shade (the client's colors::shade, from each entry's luminance against its region's
    # mean); and the rest for everything else, kept as drawn.
    n_col = 256 - FIRST_INDEX
    region_of = {id(f): marked[id(f)] if id(f) in marked else team_mask(f).astype(np.uint8)
                 for (_, _, _, _, f, _, _, _) in frames + masked_effects}
    # Only reserve light entries for an atlas that uses them. No skin set owns these shades.
    highest = max(int(mask.max()) for mask in region_of.values())
    if highest >= len(sheets.REGIONS):
        raise ValueError(f"unknown mask index {highest}")
    glow_n = len(sheets.GLOW["blue"]) if highest >= sheets.GLOW_FIRST else 0
    n_side = sum(n for _, n in REGION_N.values()) + glow_n
    n_main = n_col - SIDES * n_side
    if n_main < 1:
        raise ValueError("sprite colour regions leave no palette entries for unmarked pixels")

    def median_cut(px: np.ndarray, n: int) -> np.ndarray:
        sample = Image.fromarray(px.reshape(-1, 1, 3).astype(np.uint8), "RGB")
        # Refine the cut around actual pixels. Nearby dark entries otherwise crowd out midtones.
        q = sample.quantize(colors=n, method=Image.Quantize.MEDIANCUT, kmeans=1)
        used = len(q.getcolors(n) or [])
        p = np.array(q.getpalette()[: 3 * n], dtype=np.int32).reshape(-1, 3)[: max(used, 1)]
        return np.concatenate([p, np.repeat(p[-1:], n - len(p), 0)]) if len(p) < n else p

    def skin_set(unit: str) -> str:
        """The test units share the beetles' entries."""
        return sheets.SET_OF.get(unit, "beetles")

    # A set can supply weighted swatches instead of sampling every animation. For example,
    # more frames of an alien fading to team colour must not reweight the shared palette.
    def weighted_rgb(weights: dict[str, int]) -> np.ndarray:
        rgb = np.array([list(bytes.fromhex(c)) for c in weights], dtype=np.uint8)
        return np.repeat(rgb, list(weights.values()), axis=0)

    swatches = {}
    for name in SHARES:
        path = sheets.ART / name / "palette.toml"
        if path.exists():
            colours = tomllib.loads(path.read_text(encoding="utf-8"))
            swatches[name] = {}
            for r, part in [(0, "fixed"), (2, "main"), (3, "second")]:
                swatches[name][r] = weighted_rgb(colours[part])

    samples = [(skin_set(u), f) for u, _, _, _, f, _, _, _ in frames if skin_set(u) not in swatches]

    # Preserve the original outcrop's contribution without needing the placeholder artwork.
    terrain = sheets.ART / "terrain"
    weights = tomllib.loads((terrain / "palette.toml").read_text(encoding="utf-8"))
    patch_samples = {0: weighted_rgb(weights["fixed"]), 1: weighted_rgb(weights["team"])}

    def pixels(r: int, skins: str | None = None) -> np.ndarray:
        """A region's sample pixels, across all sets or within one skin set."""
        parts = [f[opaque(f) & (region_of[id(f)] == r)][:, :3] for name, f in samples
                 if skins is None or name == skins]
        parts.extend(s[r] for name, s in swatches.items() if r in s and (skins is None or name == skins))
        if r in patch_samples and skins in (None, "beetles"):
            parts.append(patch_samples[r])
        return np.concatenate(parts or [np.zeros((0, 3), np.uint8)])

    lum = np.array([0.299, 0.587, 0.114])
    # The permanent colours include millions of outline and tyre pixels but only brief sparks,
    # flames and sirens. Sample each RGB in proportion to the square root of its frequency.
    fixed = pixels(0).astype(np.uint32)
    rgb, counts = np.unique((fixed[:, 0] << 16) | (fixed[:, 1] << 8) | fixed[:, 2], return_counts=True)
    colours = np.stack((rgb >> 16, rgb >> 8, rgb), axis=1).astype(np.uint8)
    main = median_cut(np.repeat(colours, np.ceil(np.sqrt(counts)).astype(int), axis=0), n_main)
    del fixed
    # Each region's ramp: each skin set's share, cut from its own pixels, each entry's luminance against the set's
    # mean there (as sheets.py recolour shades it); then all of them dark to light by that. The game shades a colour
    # toward white above the mean by how far each entry is toward the region's lightest (colors::shade): each set's
    # own lightest, so a set's entries above its mean are stretched to the region's.
    ramps, first, shades, owners = {}, {}, {}, {}
    team_map = {}
    at = FIRST_INDEX + n_main
    for r, (_, n) in REGION_N.items():
        parts, ts, who = [], [], []
        cuts = {k: share[r] for k, share in SHARES.items() if r in share}
        for k, count in cuts.items():
            own = pixels(r, k)
            p = median_cut(own, count) if len(own) else np.zeros((count, 3), np.int32)
            t = (p @ lum) / max(float((own @ lum).mean()), 1e-6) if len(own) else np.ones(count)
            parts.append(p)
            ts.append(t)
            who += [k] * count
        top = max(float(tk.max()) for tk in ts)
        for tk in ts:
            if tk.max() > 1:
                tk[tk > 1] = 1 + (tk[tk > 1] - 1) * (top - 1) / (tk.max() - 1)
        if r == 1:
            # Match each set's original team pixels to its own shades first. In a match
            # the hue is chosen by the player, so only the brightness needs a slot.
            ramps[r] = team_ramp(TEAM_SHADES, (40, 80, 220))
            for k, p, tk in zip(cuts, parts, ts, strict=True):
                team_map[k] = p, np.abs(tk[:, None] - TEAM_SHADES).argmin(axis=1)
            for k in SHARES.keys() - cuts.keys():
                team_map[k] = ramps[r], np.arange(n)
            first[r], shades[r] = at, TEAM_SHADES
            at += n
            continue
        t = np.concatenate(ts)
        order = np.argsort(t, kind="stable")
        ramps[r], first[r], shades[r] = np.concatenate(parts)[order], at, t[order]
        owners[r] = np.array(who)[order]
        at += n
    side0 = np.concatenate([ramps[r] for r in REGION_N])
    # The second side as the demo first showed it: the team band in red, the rest as drawn.
    side1 = np.concatenate([team_ramp(shades[r], RED) if r == 1 else ramps[r] for r in REGION_N])
    glow_first = at
    # Keep explicit light levels out of both median cut and the ordinary team shading.
    if glow_n:
        side0 = np.concatenate([side0, sheets.GLOW["blue"]])
        side1 = np.concatenate([side1, sheets.GLOW["red"]])
    pal = np.concatenate([main, side0, side1])

    def nearest(cols: np.ndarray, p: np.ndarray, first: int) -> np.ndarray:
        uniq, inv = np.unique(cols, axis=0, return_inverse=True)
        d = ((uniq[:, None, :] - p[None, :, :]) ** 2).sum(-1)
        return (first + d.argmin(1))[inv.ravel()].astype(np.uint8)

    def to_index(f: np.ndarray, skins: str) -> np.ndarray:
        """A frame's atlas indices: a region's pixels in its skin set's entries, the rest in the kept colours."""
        m, reg = opaque(f), region_of[id(f)]
        out = np.zeros(m.shape, np.uint8)
        rest = m & (reg == 0)
        out[rest] = nearest(f[rest][:, :3].astype(np.int32), main, FIRST_INDEX)
        for r in REGION_N:
            t = m & (reg == r)
            if not t.any():
                continue
            if r == 1:
                team, levels = team_map[skins]
                out[t] = first[r] + levels[nearest(f[t][:, :3].astype(np.int32), team, 0)]
            else:
                mine = np.nonzero(owners[r] == skins)[0]
                k = nearest(f[t][:, :3].astype(np.int32), ramps[r][mine], 0)
                out[t] = (first[r] + mine[k]).astype(np.uint8)
        if glow_n:
            lit = m & (reg >= sheets.GLOW_FIRST)
            out[lit] = glow_first + (reg[lit] - sheets.GLOW_FIRST)
        return out

    # Three mineable stages and the exposed rock, each anchored to the bottom of its tile.
    # The two HUD matter colours (palette.rs) stay cyan regardless of either player's colours.
    # Other pixels reuse the kept and as-drawn skin entries, outside team and glow bands.
    patch = np.asarray(Image.open(terrain / "matter.png").convert("RGBA"))
    assert patch.shape == (32, 128, 4)
    choices = np.concatenate([np.arange(FIRST_INDEX, first[1]), np.arange(first[2], first[3] + len(ramps[3]))])
    matter = [(90, 200, 230), (40, 120, 150)]
    colours = np.vstack([pal[choices - FIRST_INDEX], matter])
    indices = np.append(choices, [24, 25]).astype(np.uint8)

    def prop_indices(f: np.ndarray) -> np.ndarray:
        out = np.zeros(f.shape[:2], np.uint8)
        m = opaque(f)
        out[m] = indices[nearest(f[m][:, :3].astype(np.int32), colours, 0)]
        return out

    for i, name in enumerate(("patch", "patch_two", "patch_one", "patch_dry")):
        f = patch[:, i * 32:(i + 1) * 32]
        frames.append((name, None, "prop", 0, f, 16, 32, ""))

    # Masked projectiles use the existing palette. Append them last to preserve earlier atlas coordinates.
    frames.extend(masked_effects)

    # Crop each frame to its pixels and pack the atlas in shelves.
    crops = []
    for (unit, facing, anim, i, f, ax, ay, extra) in frames:
        ys, xs = np.nonzero(opaque(f))
        if len(ys) == 0:  # nothing left: one empty pixel
            ys, xs = np.array([0]), np.array([0])
        y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
        if anim == "icon":  # whole
            y0, x0, y1, x1 = 0, 0, f.shape[0], f.shape[1]
        indexed = prop_indices(f) if anim == "prop" else to_index(f, skin_set(unit))
        crops.append((unit, facing, anim, i, indexed[y0:y1, x0:x1], ax - x0, ay - y0, extra))
    # Append projected heights as raw bytes, outside the palette fit and the drawable rectangles.
    # An explicitly empty cast still needs a cell to distinguish it from automatic estimation.
    cast_indices = {}
    for key, (field, px, py) in casts.items():
        ys, xs = np.nonzero(field)
        if not len(ys):
            ys, xs = np.array([0]), np.array([0])
        l, t = xs.min(), ys.min()
        tile = field[t:ys.max()+1, l:xs.max()+1]
        cast_indices[key] = len(crops)
        crops.append((*key, tile, px - l, py - t, ""))
    W = 1024
    x = y = shelf = 0
    places = []
    for c in crops:
        h, w = c[4].shape
        assert w <= W, ("oversized atlas entry", c[:4])
        if x + w > W:
            x, y, shelf = 0, y + shelf + 1, 0
        places.append((x, y))
        x += w + 1
        shelf = max(shelf, h)
    H = y + shelf
    atlas = np.zeros((H, W), np.uint8)
    for c, (x, y) in zip(crops, places):
        h, w = c[4].shape
        atlas[y:y + h, x:x + w] = c[4]

    OUT.mkdir(parents=True, exist_ok=True)
    img = Image.fromarray(atlas, "P")
    full = [0] * (3 * FIRST_INDEX) + [int(v) for v in pal.ravel()]
    img.putpalette(full + [0] * (768 - len(full)))
    img.save(OUT / "atlas.png", optimize=True)

    lines = [
        "# The test units' sprites for the movement demo, from export_demo.py in",
        "# art-tests/nano-banana-sprites. Facings: S SE E NE N NW W SW.",
        "# unit NAME SPEED_PX_PER_S SIZE",
        "# stride NAME FACING PX_PER_WALK_FRAME",
        "# transform NAME TARGET (ground clip on NAME, reversed for the return)",
        "# arc NAME APEX_PX AIR_FPS",
        "#   (its jumps arc APEX_PX above the cliff's top, their air frames shown AIR_FPS a second;",
        "#    without this line they rise just to the top, every frame at the jump's 10 a second)",
        "# ledge NAME CLEARANCE_PX (use the grounded outline at the rim and add clearance at the base)",
        "# side_clearance NAME CLEARANCE_PX (extra room on the low side of an east or west cliff)",
        "# rim_clearance NAME GAP_PX (use the visible rim and clear the full approach silhouette)",
        "# ground_fps NAME MELEE RANGED SPECIAL WORK (default 10 each)",
        "# contact NAME FACING left|right OFFSET SETBACK ... (in px from the feet band edge)",
        "# frame NAME FACING ANIM INDEX X Y W H ANCHOR_X ANCHOR_Y FOOT_L FOOT_R FEET_X0 FEET_X1",
        "#   optional suffix: cast X Y W H ANCHOR_X ANCHOR_Y (level-ground heights in half pixels)",
        "# work_tool UNIT DIR ANIM I X Y W H IMPACT_X IMPACT_Y SOURCE_X SOURCE_Y GRIP_X GRIP_Y",
        "#   (the anchor is the point the unit stands on, from the frame's top left;",
        "#    FOOT_L and FOOT_R are each foot's lowest row below the anchor, negative when",
        "#    lifted; FEET_X0 and FEET_X1 the feet band's ends, from the anchor)",
        "# effect NAME ANIM INDEX X Y W H ANCHOR_X ANCHOR_Y",
        "#   (its ranged attack's projectile, shot, tumbling, anchored at its middle, and",
        "#    its impact, hit, anchored where it lands)",
        "# launch NAME ANIM FACING FRAME DX DY LIFT",
        "#   (when and where the projectile leaves in its ranged attack, ANIM attack, or air_attack",
        "#    in the air: the attack's frame, the projectile's shadow from the ground point, and",
        "#    how high above its shadow it starts. Several lines for one facing are the places its",
        "#    projectiles leave from in turn: a burst's two, or pairs', two at each launch frame)",
        "# straight NAME PX_PER_TICK TICKS_PER_HIT_FRAME HIT_HEIGHT",
        "# stream NAME ATTACK_FRAMES_FROM_LAUNCH",
        "#   (its projectile flies straight, point-first, coming down to HIT_HEIGHT px over the",
        "#    spot: its shot frames are turns, clockwise from pointing east, and its hit plays a",
        "#    frame every TICKS_PER_HIT_FRAME ticks; without this line it's lobbed and tumbles)",
        "# flier NAME PX_PER_S",
        "#   (it flies too, this fast: its fly, land, air_attack, air_melee, air_special, air_work (if it",
        "#    works in the air) and air_death frames, held by the ground point under it; its take-off is",
        "#    its landing played backwards)",
        "# skin_weight INDEX COUNT (sample count from a set with a reference palette)",
        "# region KIND FIRST N TWIN SHADE_1 .. SHADE_N",
        "#   (a colour region's palette entries, dark to light: KIND team (the team band), main (main",
        "#    colour 1) or second (main colour 2); FIRST on are the first side's, TWIN on the second",
        "#    side's; each entry's luminance against its skin set's mean in the region, which shades a",
        "#    chosen colour. Team shades are shared. The two skin colours are separate for each set.)",
        "# icon NAME FORM X Y W H",
        "#   (its ground or air form's icon, a square cut from its first standing or flying picture",
        "#    facing south)",
        "# prop NAME X Y W H ANCHOR_X ANCHOR_Y",
        "#   (a thing on the map: the matter patch, anchored at its tile's bottom edge)",
    ]
    for r, (kind, n) in REGION_N.items():
        lines.append(f"region {kind} {first[r]} {n} {first[r] + n_side} " + " ".join(f"{t:.3f}" for t in shades[r]))
    if glow_n:
        lines.append("# glow FIRST TWIN (six light levels per side, shared by all skin sets)")
        lines.append(f"glow {glow_first} {glow_first + n_side}")
    short = dict(zip(FACINGS, ["S", "SE", "E", "NE", "N", "NW", "W", "SW"]))
    # Match colours are fitted from indexed pixels. Give them the same swatch weights.
    for name, swatch in swatches.items():
        for r in (2, 3):
            mine = np.flatnonzero(owners[r] == name)
            indices = nearest(swatch[r].astype(np.int32), ramps[r][mine], 0)
            for i, weight in zip(mine, np.bincount(indices, minlength=len(mine)), strict=True):
                lines.append(f"skin_weight {first[r] + i} {weight}")
    for unit, cfg in UNITS.items():
        lines.append(f"unit {unit} {cfg['speed']} {cfg['size']}")
        if skin_set(unit) in swatches:
            lines.append(f"reuse_palette {unit}")
        for facing, (edge, points) in contacts[unit].items():
            profile = " ".join(str(value) for point in points for value in point)
            lines.append(f"contact {unit} {short[facing]} {edge} {profile}")
        for facing in FACINGS:
            if (unit, facing) in strides:  # none for a flier that never lands
                lines.append(f"stride {unit} {short[facing]} {strides[(unit, facing)]:.2f}")
        if unit in sheets.FORMS and (ground := sheets.FORMS[unit][0]):
            manifest = sheets.manifest(ground)
            rates = [manifest.get(anim, {}).get("fps", 10) for anim in ("melee", "ranged", "special", "work")]
            if any(type(fps) is not int or fps <= 0 for fps in rates):
                raise ValueError(f"{unit}: invalid ground animation rate")
            if any(fps != 10 for fps in rates):
                lines.append(f"ground_fps {unit} " + " ".join(map(str, rates)))
            for field, keyword in (("ledge_clearance", "ledge"), ("side_clearance", "side_clearance"),
                                   ("rim_clearance", "rim_clearance")):
                clearance = manifest.get("jump", {}).get(field)
                if clearance is not None:
                    if type(clearance) is not int or not 0 <= clearance <= 255:
                        raise ValueError(f"{unit}: invalid {field}")
                    lines.append(f"{keyword} {unit} {clearance}")
            if clip := manifest.get("transform"):
                lines.append(f"transform {unit} {clip['into']}")
        if any(arcs.get(unit, (0, 0))):
            lines.append(f"arc {unit} {arcs[unit][0]:g} {arcs[unit][1]:g}")
        if cfg.get("fly_speed"):
            lines.append(f"flier {unit} {cfg['fly_speed']}")
        if unit in straights:
            speed, ticks, hit = straights[unit]
            lines.append(f"straight {unit} {speed:g} {ticks} {hit:g}")
            if unit in streams:
                lines.append(f"stream {unit} {streams[unit]}")
    for (unit, anim, facing), spots in launches.items():
        for k, dx, dy, lift in spots:
            lines.append(f"launch {unit} {anim} {short[facing]} {k} {dx:.1f} {dy:.1f} {lift:.1f}")
    for c, (x, y) in zip(crops[:len(frames)], places):
        unit, facing, anim, i, a, ax, ay, extra = c
        h, w = a.shape
        if anim == "prop":
            lines.append(f"prop {unit} {x} {y} {w} {h} {ax:.1f} {ay:.1f}")
        elif anim == "work_tool":
            owner, anchors = extra
            lines.append(f"work_tool {unit} {short[facing]} {owner} {i} {x} {y} {w} {h} {ax} {ay} "
                         + " ".join(map(str, anchors)))
        elif anim == "icon":
            lines.append(f"icon {unit} {facing} {x} {y} {w} {h}")
        elif facing is None:
            lines.append(f"effect {unit} {anim} {i} {x} {y} {w} {h} {ax:.1f} {ay:.1f}")
        else:
            key = (unit, facing, anim, i)
            if key in cast_indices:
                j = cast_indices[key]
                cx, cy = places[j]
                field, px, py = crops[j][4:7]
                extra += f" cast {cx} {cy} {field.shape[1]} {field.shape[0]} {px} {py}"
            lines.append(f"frame {unit} {short[facing]} {anim} {i} {x} {y} {w} {h} {ax:.1f} {ay:.1f} {extra}".rstrip())
    (OUT / "sprites.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{len(frames)} frames, {len(casts)} casts, atlas {W}x{H}, {len(pal)} colours -> {OUT}")
    for unit in UNITS:
        print(unit, {short[f]: round(strides[(unit, f)], 2) for f in FACINGS if (unit, f) in strides})


if __name__ == "__main__":
    main()
