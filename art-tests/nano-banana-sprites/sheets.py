#!/usr/bin/env python3
"""The skin sets' sprite sheets (design/sprite-format.md): each unit form's frames as one PNG of
fixed cells, its colour regions as a mask sheet of the same layout, and a TOML manifest saying
how to play them; each projectile the same way.

Henry, of how the main game takes in the art: "my first thought was sprite sheets. flying and
ground are 2 different units ofc, and we can come up with a comprehensive index of what types of
animations are possible pretty easily (and add to it later if needed)", then, of Claude's
proposal: "Yes, do it".

    python sheets.py convert [UNIT ..]  # art/<set>/: each unit's forms and projectile (default all:
                                   # the beetle set's five forms and three projectiles, the dinosaur
                                   # set's raptor and ostrich), from where they were drawn
                                   # (export_demo.unit_art)
    python sheets.py check [UNIT ..]  # the sheets read back as the demo had the frames: the same
                                   # pixels, the ground point within a pixel
    python sheets.py preview NAME  # previews/sheet_<NAME>.png: a sheet x2 on a grid, each row named
    python sheets.py regions [SET] # previews/<set>_regions.png (default beetles): every form's
                                   # standing pictures and icon, beside their masks
    python sheets.py recolour SET  # previews/<set>_recolour.png: the standing pictures in a few of
                                   # the game's team colours and skins
    python sheets.py icon NAME ..  # a source sheet's form's icon and its mask, cut again from its
                                   # sheets by its manifest (fit_icon, icon_head); convert cuts the rest

export_demo.py reads the sheets for the units in FORMS (load).
"""
from __future__ import annotations

import math
import sys
import tomllib
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy import ndimage

from check import opaque, team_mask

HERE = Path(__file__).resolve().parent
ART = HERE.parents[1] / "art"
FACINGS = ["south", "south-east", "east", "north-east", "north", "north-west", "west", "south-west"]
SHORT = dict(zip(FACINGS, ["S", "SE", "E", "NE", "N", "NW", "W", "SW"]))
LONG = {v: k for k, v in SHORT.items()}
DRAWN = FACINGS[:5]  # the sheets' rows; the west side is the east side flipped
MIRROR = {"north-west": "north-east", "west": "east", "south-west": "south-east"}

# The demo's units drawn from the beetle set's sheets: each one's ground form, its air form, and its
# projectile and its size in the set (1x1 to 4x4).
# The dinosaur set's raptor (design/art.md, "A dinosaur skin set"): one form so far, and its eye beam. Its
# 1x1 ostrich: one form, and its wing shot's pellets. Its 3x3 pterosaur: a flier with no ground form, and its
# laser bolts. The 3x3 triceratops and 4x4 sauropod share that bolt.
FORMS = {"megabeast": ("megabeast", None, "crystal"), "beetle2": ("beetle2", "beetle2_air", "horn"),
         "beetle1": ("beetle1", "beetle1_air", "stone"), "raptor": ("raptor", None, "beam"),
         "ostrich": ("ostrich", None, "pellet"), "pterosaur": (None, "pterosaur_air", "bolt"),
         "triceratops": ("triceratops", None, "bolt"), "sauropod": ("sauropod", None, "bolt"),
         "toad": ("toad", None, "spit"), "axolotl": ("axolotl", None, "orb"), "bullfrog": ("bullfrog", None, "croak"),
         "treefrog": (None, "treefrog_air", "chime"), "salamander": ("salamander", None, "flame"),
         "robot2": ("robot2", "robot2_air", "pulse"), "robot2_buggy": ("robot2_buggy", None, "pulse"),
         "robot1": ("robot1", None, "pulse"), "robot3": ("robot3", None, "pulse"),
         "caecilian": ("caecilian", None, "pulse"), "kentrosaurus": ("kentrosaurus", None, "quill"),
         "giraffe_beetle": ("giraffe_beetle", None, "crossbow_bolt"), "cube_worker": ("cube_worker", None, "cube_bolt"),
         "oct_skirmisher": ("oct_skirmisher", None, "oct_needle"), "ico_mage": ("ico_mage", None, "ico_pulse"),
         "dod_guard": ("dod_guard", None, "dod_shell"),
         "tetra_rider": (None, "tetra_rider_air", "tetra_dart")}
SIZE = {"megabeast": 3, "beetle2": 2, "beetle1": 1, "raptor": 2, "ostrich": 1, "pterosaur": 3,
        "triceratops": 3, "sauropod": 4, "toad": 1, "axolotl": 1, "bullfrog": 2, "treefrog": 1, "salamander": 2,
        "robot2": 2, "robot2_buggy": 2, "robot1": 1, "robot3": 3, "caecilian": 2, "kentrosaurus": 2,
        "giraffe_beetle": 3, "cube_worker": 1, "oct_skirmisher": 1, "ico_mage": 1, "dod_guard": 1, "tetra_rider": 1}
# These sheets and masks are themselves the source art. Never overwrite them from clips.
SOURCE_SHEETS = {"triceratops", "sauropod", "toad", "axolotl", "bullfrog", "treefrog", "salamander",
                 "robot2", "robot2_buggy", "robot1", "robot3", "caecilian", "kentrosaurus",
                 "giraffe_beetle", "cube_worker", "oct_skirmisher", "ico_mage", "dod_guard", "tetra_rider"}
# Each unit's skin set: its folder in art/.
SET_OF = {"megabeast": "beetles", "beetle2": "beetles", "beetle1": "beetles", "raptor": "dinosaurs",
          "ostrich": "dinosaurs", "pterosaur": "dinosaurs", "triceratops": "dinosaurs", "sauropod": "dinosaurs",
          "toad": "amphibians", "axolotl": "amphibians", "bullfrog": "amphibians", "treefrog": "amphibians",
          "salamander": "amphibians", "caecilian": "amphibians", "robot2": "robots", "robot2_buggy": "robots",
          "robot1": "robots", "robot3": "robots", "kentrosaurus": "dinosaurs", "giraffe_beetle": "beetles",
          "cube_worker": "aliens", "oct_skirmisher": "aliens", "ico_mage": "aliens", "dod_guard": "aliens",
          "tetra_rider": "aliens"}
TITLE = {"megabeast": "The Megabeast, the beetle set's 3x3 ground unit",
         "beetle2": "The 2x2 beetle, the beetle set's 2x2 ground unit",
         "beetle2_air": "The 2x2 beetle's flying form, the beetle set's 2x2 air unit",
         "beetle1": "The 1x1 beetle, the beetle set's 1x1 ground unit",
         "beetle1_air": "The 1x1 beetle's flying form, the beetle set's 1x1 air unit",
         "raptor": "The raptor with a katana, the dinosaur set's 2x2 ground unit",
         "ostrich": "The ostrich, the dinosaur set's 1x1 ground unit",
         "triceratops": "The triceratops, the dinosaur set's 3x3 ground unit",
         "sauropod": "The sauropod, the dinosaur set's 4x4 ground unit",
         "toad": "The hammer toad, a 1x1 amphibian",
         "axolotl": "The staff axolotl, a 1x1 amphibian",
         "bullfrog": "The axe bullfrog, a 2x2 amphibian",
         "treefrog_air": "The flying tree frog, a 1x1 amphibian",
         "salamander": "The fire salamander, a 2x2 amphibian",
         "caecilian": "The caecilian, a 2x2 amphibian",
         "kentrosaurus": "The Kentrosaurus, a 2x2 dinosaur",
         "giraffe_beetle": "The giraffe beetle, a 3x3 ground beetle",
         "cube_worker": "The cube worker, a 1x1 ground alien",
         "oct_skirmisher": "The octahedron skirmisher, a 1x1 ground alien",
         "ico_mage": "The icosahedron mage, a 1x1 ground alien",
         "dod_guard": "The dodecahedron guard, a 1x1 ground alien",
         "tetra_rider_air": "The tetrahedron rider, a 1x1 flying alien",
         "robot1": "The 1x1 two-wheeler",
         "robot3": "The 3x3 tank",
         "robot2": "The 2x2 walking robot",
         "robot2_air": "The 2x2 flying robot",
         "robot2_buggy": "The 2x2 robot buggy",
         "pterosaur_air": "The pterosaur, the dinosaur set's 3x3 air unit, with no ground form"}

# The animation index (design/sprite-format.md), in sheet order, with the demo's names for them.
SIEGE = ("dig_in", "dug_in", "limber", "siege_fire")
GROUND = [("stand", "stand"), ("walk", "walk"), ("jump", "jump"), ("melee", "melee"), ("ranged", "attack"),
          ("special", "special"), ("work", "work"), ("death", "death"), ("transform", "transform")]
AIR = [("fly", "fly"), ("land", "land"), ("melee", "air_melee"), ("ranged", "air_attack"),
       ("special", "air_special"), ("work", "air_work"), ("death", "air_death")]
# How each plays: still (one frame), by distance moved (the walk), in a loop, or once.
PLAY = {"stand": "still", "walk": "distance", "jump": "once", "melee": "once", "ranged": "once",
        "special": "once", "work": "loop", "death": "once", "fly": "loop", "land": "once", "transform": "once"}
FPS = 10  # every timed animation, as the previews and the demo play them
# The frame a melee hit lands at: the demo battle's number for all three units (Claude's: the
# 1x1's by Claude's read of where its stick comes down).
STRIKE = 4
# A unit whose hit lands at a different frame facing each way: the raptor's, where each facing's
# swish shows (Claude's read); facing north its slash comes first. The ostrich's, the first frame its kicking leg
# is out straight (Claude's read); facing north the foot shows above its back a frame sooner.
# The pterosaur's beak stab, at frame 3, where the rig's stab is all the way out in every facing (rig_pterosaur.py
# SEQ; *Claude's read* of the drawn frames: its crest is furthest forward there).
STRIKE_OF = {"raptor": {"S": 4, "SE": 3, "E": 4, "NE": 3, "N": 1},
             "ostrich": {"S": 3, "SE": 3, "E": 3, "NE": 3, "N": 2}, "pterosaur_air": 3}

# Where each animation came from, for the manifests.
SOURCE = {
    ("megabeast", "stand"): "rig3d.py's standing pictures",
    ("megabeast", "walk"): "drawn from the 3D rig (rig3d.py)",
    ("megabeast", "jump"): "a jump in place, drawn from the rig (rig3d.py's jump)",
    ("megabeast", "melee"): "the tusk gore, drawn from the rig",
    ("megabeast", "ranged"): "the crystal shot, PixMiniMax from text",
    ("megabeast", "special"): "the crest flaring, PixMiniMax from text",
    ("megabeast", "work"): "the dig, drawn from the rig",
    ("megabeast", "death"): "PixMiniMax from text",
    ("beetle2", "stand"): "anim_beetle2.py's standing pictures",
    ("beetle2", "walk"): "drawn from the rig (rig_beetle2.py)",
    ("beetle2", "melee"): "the horn jab (anim_beetle2.py's USE)",
    ("beetle2", "ranged"): "the horn shot (anim_beetle2.py's USE)",
    ("beetle2", "special"): "the horn glow (anim_beetle2.py's USE)",
    ("beetle2", "work"): "the rake, drawn from the rig",
    ("beetle2", "death"): "anim_beetle2.py's USE",
    ("beetle2_air", "fly"): "two wingbeats per loop (sprites/beetle2_wingbeats.png)",
    ("beetle2_air", "land"): "land_beetle2.py's drawn frames and bridge; the take-off is the landing backwards",
    ("beetle2_air", "melee"): "the horn jab in the air (sprites/beetle2_wingbeats.png)",
    ("beetle2_air", "ranged"): "the horn shot in the air (sprites/beetle2_wingbeats.png)",
    ("beetle2_air", "special"): "the horn glow in the air (sprites/beetle2_wingbeats.png)",
    ("beetle2_air", "death"): "burning up (anim_beetle2.py's f6 clips)",
    ("beetle1", "stand"): "anim_beetle1.py's standing pictures (try c, east redrawn as nb_1)",
    ("beetle1", "walk"): "PixelLab's walking template (south-east r2, east r7 from text; the antennae fixed facing south and north)",
    ("beetle1", "melee"): "the stick hit, PixMiniMax from text (anim_beetle1.py's USE)",
    ("beetle1", "ranged"): "the slingshot, drawn from the rig (rig_beetle1.py)",
    ("beetle1", "special"): "the antennae and stick glowing, PixMiniMax from text (anim_beetle1.py's USE)",
    ("beetle1", "work"): "the scoop, drawn from the rig (rig_beetle1.py)",
    ("beetle1", "death"): "PixMiniMax from text (anim_beetle1.py's USE)",
    ("beetle1_air", "fly"): "two wingbeats per loop (sprites/beetle1_wingbeats.png)",
    ("beetle1_air", "land"): "land_beetle1.py's drawn frames and bridge; the take-off is the landing backwards",
    ("beetle1_air", "melee"): "the stick hit in the air (sprites/beetle1_wingbeats.png)",
    ("beetle1_air", "ranged"): "the slingshot in the air (sprites/beetle1_wingbeats.png)",
    ("beetle1_air", "special"): "the antennae and stick glowing in the air (sprites/beetle1_wingbeats.png)",
    ("beetle1_air", "work"): "the stick poked down twice (sprites/beetle1_wingbeats.png)",
    ("beetle1_air", "death"): "burning up, PixMiniMax from text (air_beetle1.py)",
    ("raptor", "stand"): "anim_raptor.py's standing pictures, PixelLab's turn of Henry's pick (the hand outlined facing south-east)",
    ("raptor", "walk"): "PixelLab's walking template (south r4 from text; the first south walk plays south-east)",
    ("raptor", "jump"): "a jump in place, PixMiniMax from text (south r3)",
    ("raptor", "melee"): "the katana slash, PixMiniMax from text",
    ("raptor", "ranged"): "the eyes' glare, PixMiniMax from text (r2; south r3, north-east r5); the beam leaves the eye (beam_raptor.py)",
    ("raptor", "special"): "the war cry, PixMiniMax from text (north r3)",
    ("raptor", "work"): "the katana chop, PixMiniMax from text",
    ("raptor", "death"): "PixMiniMax from text (r2)",
    ("ostrich", "stand"): "anim_ostrich.py's standing pictures, PixelLab's turns of Henry's pick g20_5 (north-east from the turn from his east)",
    ("ostrich", "walk"): "PixelLab's walking template facing south, from text facing east (r3) and north (r2), and drawn back to its standing picture facing south-east and north-east",
    ("ostrich", "jump"): "a jump in place, PixMiniMax from text (east r2)",
    ("ostrich", "melee"): "the kick, PixMiniMax from text (south r4s2, north r5s2)",
    ("ostrich", "ranged"): "the wing shot, PixMiniMax from text (north r2); its pellets leave its two wing tips by turns (pellet_ostrich.py)",
    ("ostrich", "special"): "the screech, PixMiniMax from text (north r2)",
    ("ostrich", "work"): "pecking the ground, PixMiniMax from text",
    ("ostrich", "death"): "PixMiniMax from text",
    ("pterosaur_air", "fly"): "one slow wingbeat, PixMiniMax from text (air_pterosaur.py: seed 2, north r2n seed 2)",
    ("pterosaur_air", "melee"): "the beak stab, drawn from its rig (rig_pterosaur.py)",
    ("pterosaur_air", "ranged"): "the glare, drawn from its rig (rig_pterosaur.py; north seed 4); its bolts leave both eyes at once on each jolt (pulse_pterosaur.py)",
    ("pterosaur_air", "special"): "the crest flare, drawn from its rig (rig_pterosaur.py; south-east seed 2)",
    ("pterosaur_air", "work"): "one big flap, the wings meeting below it, drawn from its rig (rig_pterosaur.py)",
    ("pterosaur_air", "death"): "burning up, PixMiniMax from text (air_pterosaur.py)",
}
PROJECTILE = {
    "crystal": ("The Megabeast's crystal shot: crystal 3 tumbling, landing in impact 1 (projectile.py)",
                dict(flight="lobbed", ticks=18, apex=44.0, ticks_per_turn=2, range=192.0)),
    "horn": ("The 2x2 beetle's horn shot: the horn turned 16 ways, and its burst (horn_shot.py)", dict(flight="straight")),
    "stone": ("The 1x1 beetle's violet stone: the 9 px glowing core, and its burst (stone_beetle1.py)",
              dict(flight="straight")),
    "beam": ("The raptor's eye beam: its cross-sections, held then fading, and its spark (beam_raptor.py)",
             dict(flight="beam")),
    "pellet": ("The ostrich's glowing pellet: one 2 px frame for every heading, and its spark (pellet_ostrich.py)",
               dict(flight="straight")),
    "bolt": ("The pterosaur's laser bolt: the 8 px glow turned 16 ways, and its spark (pulse_pterosaur.py)",
             dict(flight="straight")),
}
# Unlike ordinary regions these indices specify a brightness directly. All sets share the same light.
GLOW_FIRST = 4
GLOW = {team: np.array([list(v.to_bytes(3, "big")) for v in ramp], dtype=np.uint8)
        for team, ramp in tomllib.loads((ART / "team-glow.toml").read_text(encoding="utf-8")).items()}
assert all(len(ramp) == 6 for ramp in GLOW.values())

# The mask sheets' regions, by palette index, and the colours they're shown in.
REGIONS = {0: ("none", (0, 0, 0)), 1: ("team band", (40, 90, 255)), 2: ("main colour 1", (235, 225, 200)),
           3: ("main colour 2", (150, 70, 200))}
for step, rgb in enumerate(GLOW["blue"]):
    REGIONS[GLOW_FIRST + step] = (f"team glow {step}", tuple(map(int, rgb)))
# The 1x1's forms: their violet spots are part of the team band, with the stripe, and their tan
# belly keeps its colour. Henry, of the 1x1 showing no team colour from the front: "the spots on its
# shell and the stripe should both be the team color. if an image happens to have no or almost no
# shelltop showing, just leave it".
SPOTS = {"beetle1", "beetle1_air"}
# The dinosaur set's forms, whose masks are found by raptor_regions (the ostrich's by ostrich_regions, the
# pterosaur's by pterosaur_regions): hide and harness.
HIDE = {"raptor", "ostrich", "pterosaur_air"}
# An icon: a square cut from the form's first standing (or flying) picture facing south, at its
# size. Henry picked "A: front, 1:1" of the styles in previews/beetles_icon_options.png.
ICON = 48
# A converted form's head, for its icon (icon_head in its manifest): px right of its ground point and up
# from it, facing south. Only where the usual square misses the head (Henry, 2026-12-18: the sauropod's
# icon "only shows its legs"; "Add head points"). A source sheet's is in its manifest.
ICON_HEAD = {"pterosaur_air": (0, 85)}
# The most pixels a speck of main colour 2 has (colour_regions; Claude's number).
SPECK = 4


def colour_regions(f: np.ndarray, spots: bool = False) -> np.ndarray:
    """Each pixel's colour region (REGIONS), by its colour. Henry chose two colours a player picks
    as well as the team band: "let's try the two colors first. and don't forget the team color
    stripe of course (3rd color)".
    - 1, the team band: the saturated blue stripe (check.team_mask) and the paler blue its edges
      are softened with; with `spots` (the 1x1), its violet spots too.
    - 2, main colour 1: the bone shell, legs, horns and tusks (pale, little colour; and, but on the
      1x1, whose tan belly is close to it, warmer bone too), and the dark violet seams the
      Megabeast's plates are drawn with, as the shell's shading.
    - 3, main colour 2: the violet crystals, and the lilac wings (pale, but violet; nothing else on
      the beetles is that colour but a few studs on the 2x2's stripe).
    - The rest keeps its colour: outlines, the 1x1's tan belly and its tools, as in the options
      Henry chose from (previews/beetles_recolour_options.png).
    The shell's shading uses the crystals' colours here and there, so a speck of main colour 2 (up
    to SPECK pixels, touching corners) goes with the shell: a gold crystal mustn't leave gold dots
    on the Megabeast's legs."""
    rgb = f[..., :3].astype(float) / 255
    mx, mn = rgb.max(-1), rgb.min(-1)
    s = np.where(mx > 0, (mx - mn) / np.maximum(mx, 1e-6), 0)
    d = np.maximum(mx - mn, 1e-6)
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    h = np.where(mx == r, ((g - b) / d) % 6, np.where(mx == g, (b - r) / d + 2, (r - g) / d + 4)) * 60
    op = opaque(f)
    violet = op & (s >= 0.18) & (h >= 240) & (h < 335)
    out = np.zeros(op.shape, np.uint8)
    out[op & (s < 0.18) & (mx >= 0.25)] = 2
    if not spots:
        out[op & (h >= 20) & (h < 70) & (s < 0.35) & (mx >= 0.3)] = 2
    out[violet & (mx >= 0.22) & (mx < 0.45)] = 2
    out[violet & (mx >= 0.45)] = 3
    out[op & (s >= 0.06) & (h >= 245) & (h < 300) & (mx >= 0.6)] = 3
    lab, n = ndimage.label(out == 3, structure=np.ones((3, 3)))
    if n:
        sizes = ndimage.sum(out == 3, lab, range(1, n + 1))
        out[np.isin(lab, np.nonzero(sizes <= SPECK)[0] + 1)] = 2
    team = team_mask(f)
    if spots:
        team = team | (op & (h >= 255) & (h < 300) & (s >= 0.5) & (mx >= 0.45) & (mx <= 0.85))
    out[team] = 1
    edge = ndimage.binary_dilation(team, structure=np.ones((3, 3))) & (out == 0) & (b == mx) & (s >= 0.15) & (mx >= 0.5)
    out[edge] = 1
    return out


def raptor_regions(f: np.ndarray) -> np.ndarray:
    """The dinosaur set's colour regions (REGIONS), by colour. Henry: "1 skin, 2 gear": main colour 1
    is the hide, main colour 2 the harness and the weapons' casings, and the team colour a band, as on
    the beetles (design/art.md). On the raptor (Claude's rules):
    - 1, the team band: its headband, the saturated blue (check.team_mask) and the paler blue along
      its edges, as the beetles' stripe;
    - 2, main colour 1: the green hide, light to dark (yellow-green, not grey, not the near-black
      outline);
    - 3, main colour 2: the brown leather harness (orange-brown);
    - the rest keeps its colour: the outlines, the pale belly, the katana, the black scabbard (dark
      under any colour), the eyes and the open mouth."""
    rgb = f[..., :3].astype(float) / 255
    mx, mn = rgb.max(-1), rgb.min(-1)
    s = np.where(mx > 0, (mx - mn) / np.maximum(mx, 1e-6), 0)
    d = np.maximum(mx - mn, 1e-6)
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    h = np.where(mx == r, ((g - b) / d) % 6, np.where(mx == g, (b - r) / d + 2, (r - g) / d + 4)) * 60
    op = opaque(f)
    out = np.zeros(op.shape, np.uint8)
    out[op & (h >= 52) & (h < 100) & (s >= 0.3) & (mx >= 0.2)] = 2
    out[op & (h >= 15) & (h < 52) & (s >= 0.35) & (mx >= 0.25)] = 3
    team = team_mask(f)
    out[team] = 1
    edge = ndimage.binary_dilation(team, structure=np.ones((3, 3))) & (out == 0) & (b == mx) & (s >= 0.15) & (mx >= 0.3)
    out[edge] = 1
    return out


def ostrich_regions(f: np.ndarray) -> np.ndarray:
    """The 1x1 ostrich's colour regions (REGIONS), by colour, by the dinosaur set's "1 skin, 2 gear" as the
    raptor's (raptor_regions). Claude's rules, from its standing pictures' colours:
    - 1, the team band: its scarf, the saturated blue (check.team_mask) and the paler blue along its edges;
    - 2, main colour 1: the tan hide and its browner wings, light to dark (orange-yellow, hue 22 to 50,
      saturation 0.33 to 0.72, not dark);
    - 3, main colour 2: the dark reddish-brown bandolier strap (hue under 22, saturated, dark);
    - the rest keeps its colour: the outlines, the cream throat and belly (pale, little colour), the bandolier's
      orange cartridges (more saturated than the hide) and the eye."""
    rgb = f[..., :3].astype(float) / 255
    mx, mn = rgb.max(-1), rgb.min(-1)
    s = np.where(mx > 0, (mx - mn) / np.maximum(mx, 1e-6), 0)
    d = np.maximum(mx - mn, 1e-6)
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    h = np.where(mx == r, ((g - b) / d) % 6, np.where(mx == g, (b - r) / d + 2, (r - g) / d + 4)) * 60
    op = opaque(f)
    out = np.zeros(op.shape, np.uint8)
    out[op & (h >= 22) & (h < 50) & (s >= 0.33) & (s < 0.72) & (mx >= 0.4)] = 2
    out[op & ((h < 22) | (h >= 345)) & (s >= 0.6) & (mx >= 0.2) & (mx <= 0.6)] = 3
    team = team_mask(f)
    out[team] = 1
    edge = ndimage.binary_dilation(team, structure=np.ones((3, 3))) & (out == 0) & (b == mx) & (s >= 0.15) & (mx >= 0.3)
    out[edge] = 1
    return out


def pterosaur_regions(f: np.ndarray) -> np.ndarray:
    """The 3x3 pterosaur's colour regions (REGIONS), by colour, by the dinosaur set's "1 skin, 2 gear" as the
    raptor's (raptor_regions). Claude's rules, from its flying pictures' colours:
    - 1, the team band: its painted crest, the saturated blue (check.team_mask) and the paler blue along its edges;
    - 2, main colour 1: its skin, the warm ash-grey hide (hue about 30, saturation under 0.25) and the dark cool grey
      of its wings, light to dark (saturation under 0.3, value 0.18 and up);
    - 3, main colour 2: the dark red chest harness (hue under 15 or 340 and up, saturated, value 0.15 to 0.5, so its
      death's bright flames stay as they are);
    - the rest keeps its colour: the near-black navy outlines and the wings' darkest edges (value under 0.18), and
      its death's flames and embers."""
    rgb = f[..., :3].astype(float) / 255
    mx, mn = rgb.max(-1), rgb.min(-1)
    s = np.where(mx > 0, (mx - mn) / np.maximum(mx, 1e-6), 0)
    d = np.maximum(mx - mn, 1e-6)
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    h = np.where(mx == r, ((g - b) / d) % 6, np.where(mx == g, (b - r) / d + 2, (r - g) / d + 4)) * 60
    op = opaque(f)
    out = np.zeros(op.shape, np.uint8)
    out[op & (s < 0.3) & (mx >= 0.18)] = 2
    out[op & ((h < 15) | (h >= 340)) & (s >= 0.5) & (mx >= 0.15) & (mx <= 0.5)] = 3
    team = team_mask(f)
    out[team] = 1
    edge = ndimage.binary_dilation(team, structure=np.ones((3, 3))) & (out != 1) & (b == mx) & (s >= 0.15) & (mx >= 0.3)
    out[edge] = 1
    return out


def regions_of(f: np.ndarray, name: str) -> np.ndarray:
    """A form's colour regions, by its set's rules."""
    if name in HIDE:
        return {"ostrich": ostrich_regions, "pterosaur_air": pterosaur_regions}.get(name, raptor_regions)(f)
    return colour_regions(f, name in SPOTS)


def set_of(name: str) -> str:
    """The skin set of a form or projectile, by its name."""
    owners = {SET_OF[u] for u, names in FORMS.items() if name in names}
    if len(owners) > 1:
        # Different sets can fire the same projectile. Only one owns its manifest.
        owners = {folder for folder in owners if (ART / folder / f"{name}.toml").is_file()}
    if len(owners) != 1:
        raise ValueError(f"expected one skin set for {name}, found {sorted(owners)}")
    return owners.pop()


def cfg_of(unit: str) -> dict:
    """A unit's export_demo.unit_art config: the demo's, or for one not in the demo yet, SHEET_ONLY's."""
    import export_demo as E
    return E.UNITS.get(unit) or E.SHEET_ONLY[unit]


def head_at(m: dict, ax: float, ay: float) -> tuple[float, float] | None:
    """Where a form's head is in its picture whose ground point is (ax, ay), by its manifest's
    icon_head, or None."""
    if "icon_head" not in m:
        return None
    dx, up = m["icon_head"]
    return ax + dx, ay - up


def icon(f: np.ndarray, *, fit: bool = False, head: tuple[float, float] | None = None) -> np.ndarray:
    """An ICON-pixel square from a picture facing south: across its middle and, if it's taller
    than the square, its bottom (the face and front legs), with 2 px under the feet. With a head
    (a point of the picture), the square is centred on it instead, but reaches no more than 2 px
    above the picture's top."""
    ys, xs = np.nonzero(opaque(f))
    y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    if fit:
        # Preserve the whole silhouette for wide mechanical units, with a 1 px margin.
        src = Image.fromarray(f[y0:y1, x0:x1])
        scale = min(1.0, (ICON - 2) / max(src.size))
        w, h = round(src.width * scale), round(src.height * scale)
        out = np.zeros((ICON, ICON, 4), np.uint8)
        x, y = (ICON - w) // 2, (ICON - h) // 2
        out[y:y + h, x:x + w] = np.asarray(src.resize((w, h), Image.Resampling.NEAREST))
        return out
    if head is not None:
        top, left = max(int(round(head[1] - ICON / 2)), y0 - 2), int(round(head[0] - ICON / 2))
    else:
        cy = y1 - ICON / 2 - 2 if y1 - y0 > ICON - 4 else (y0 + y1) / 2
        top, left = int(round(cy - ICON / 2)), int(round((x0 + x1) / 2 - ICON / 2))
    out = np.zeros((ICON, ICON, 4), np.uint8)
    sy0, sx0 = max(top, 0), max(left, 0)
    sy1, sx1 = min(top + ICON, f.shape[0]), min(left + ICON, f.shape[1])
    out[sy0 - top:sy1 - top, sx0 - left:sx1 - left] = f[sy0:sy1, sx0:sx1]
    return out


def rnd(v: float) -> int:
    return int(math.floor(v + 0.5))


def layout(items: list[tuple[np.ndarray, float, float]]) -> tuple[int, int, int, int]:
    """The cell that holds every frame with its ground point (its anchor, to the nearest pixel) on
    one point: as wide on each side of the point, so the cell flips onto itself; and that point."""
    left = right = up = down = 0
    for f, ax, ay in items:
        m = opaque(f)
        if not m.any():
            continue
        ys, xs = np.nonzero(m)
        rx, ry = rnd(ax), rnd(ay)
        left, right = max(left, rx - xs.min()), max(right, xs.max() - rx)
        up, down = max(up, ry - ys.min()), max(down, ys.max() - ry)
    px = max(left, right)
    return 2 * px + 1, up + down + 1, px, up


def paste(sheet: np.ndarray, mask: np.ndarray, r: int, c: int, cell: tuple[int, int, int, int],
          f: np.ndarray, ax: float, ay: float, name: str | None = None) -> None:
    """A frame into its cell, its anchor on the cell's point, its opaque pixels only; and a form's
    colour regions into the mask (`regions_of`), or for a projectile (no name), only its team band."""
    W, H, PX, PY = cell
    m = opaque(f)
    if not m.any():
        return
    ys, xs = np.nonzero(m)
    ty, tx = r * H + PY - rnd(ay) + ys, c * W + PX - rnd(ax) + xs
    sheet[ty, tx, :3] = f[ys, xs, :3]
    sheet[ty, tx, 3] = 255
    mask[ty, tx] = regions_of(f, name)[ys, xs] if name else np.where(team_mask(f)[ys, xs], 1, 0)


def save_mask(mask: np.ndarray, p: Path) -> None:
    im = Image.fromarray(mask.astype(np.uint8), "P")
    pal = [v for i in range(len(REGIONS)) for v in REGIONS[i][1]]
    im.putpalette(pal + [0] * (768 - len(pal)))
    im.save(p, transparency=0, optimize=True)


def fmt(v: float) -> str:
    return f"{v:.2f}".rstrip("0").rstrip(".") if v != int(v) else f"{int(v)}"


def radius_of(anims: dict) -> int:
    """A form's circle in the game: a third of its standing pictures' average width (its flying
    loop's, in the air) over all eight facings, the east side counted again for the west (Henry,
    2026-12-11: "about 2/3rds of the drawn body"). The game's client checks it against its atlas."""
    pics = anims["stand"] if "stand" in anims else anims["fly"]
    widths = []
    for d in DRAWN:
        for _, f, _, _ in pics[d]:
            xs = np.nonzero(opaque(f).any(axis=0))[0]
            w = int(xs.max() - xs.min() + 1) if len(xs) else 0
            widths += [w] * (1 if d in ("south", "north") else 2)
    return round(sum(widths) / len(widths) / 3)


def artist_sections(path: Path) -> list[str]:
    """Keep the separately drawn shadow and siege sheets when rebuilding the original poses."""
    if not path.exists():
        return []
    text = path.read_text(encoding="utf-8")
    tables = ("shadow", "siege")
    expected = {k: v for k, v in tomllib.loads(text).items() if k in tables}
    if not expected:
        return []
    lines = []
    keep = False
    for line in text.splitlines():
        header = line.strip()
        if header.startswith("["):
            keep = any(header.startswith((f"[{k}]", f"[{k}.")) for k in tables)
        if keep:
            lines.append(line)
    # Never silently discard data in an unexpected layout.
    if tomllib.loads("\n".join(lines)) != expected:
        raise ValueError(f"{path}: cannot preserve the artist's tables during conversion")
    return ["", *lines]


def write_unit(out: Path, name: str, form: str, frames: list, index: list, art: dict, other: str | None,
               shot: str, size: int) -> None:
    """One unit form's sheet, mask and manifest, from export_demo.unit_art's frames facing the
    drawn facings."""
    demo = {d: s for s, d in index}
    anims: dict[str, dict[str, list]] = {}
    for facing, anim, i, f, ax, ay, _tail in frames:
        if anim in demo and facing in DRAWN:
            anims.setdefault(demo[anim], {}).setdefault(facing, []).append((i, f, ax, ay))
    order = [s for s, _ in index if s in anims]
    for s in order:
        assert set(anims[s]) == set(DRAWN), (name, s, sorted(anims[s]))
        for d in DRAWN:
            anims[s][d].sort(key=lambda t: t[0])
    cell = layout([(f, ax, ay) for s in order for d in DRAWN for (_, f, ax, ay) in anims[s][d]])
    W, H, PX, PY = cell
    rows = len(order) * len(DRAWN)
    cols = max(len(anims[s][d]) for s in order for d in DRAWN)
    sheet = np.zeros((rows * H, cols * W, 4), np.uint8)
    mask = np.zeros((rows * H, cols * W), np.uint8)
    first = {}
    for k, s in enumerate(order):
        first[s] = k * len(DRAWN)
        for j, d in enumerate(DRAWN):
            for c, (_, f, ax, ay) in enumerate(anims[s][d]):
                paste(sheet, mask, first[s] + j, c, cell, f, ax, ay, name=name)
    Image.fromarray(sheet, "RGBA").save(out / f"{name}.png", optimize=True)
    save_mask(mask, out / f"{name}.mask.png")
    _, f0, ax0, ay0 = anims[order[0]]["south"][0]
    head = {"icon_head": list(ICON_HEAD[name])} if name in ICON_HEAD else {}
    ic = icon(f0, head=head_at(head, ax0, ay0))
    Image.fromarray(ic, "RGBA").save(out / f"{name}.icon.png", optimize=True)
    save_mask(regions_of(ic, name), out / f"{name}.icon.mask.png")

    lines = [f"# {TITLE[name]} (design/sprite-format.md).",
             "# Written by art-tests/nano-banana-sprites/sheets.py from where each animation was drawn.",
             f'name = "{name}"', f'set = "{set_of(name)}"', f'form = "{form}"', f"size = {size}",
             "# Its circle in the game, in pixels: two thirds as wide as its standing (or flying)",
             "# pictures on average (Henry, 2026-12-11, design/design.md).",
             f"radius = {radius_of(anims)}"]
    if other:
        lines.append(f'{"air_form" if form == "ground" else "ground_form"} = "{other}"')
    lines += [f'sheet = "{name}.png"', f'mask = "{name}.mask.png"', f'icon = "{name}.icon.png"',
              f'icon_mask = "{name}.icon.mask.png"']
    if head:
        lines += ["# The head, px right of the ground point and up from it facing south: its icon is centred on it.",
                  "icon_head = [" + ", ".join(str(v) for v in head["icon_head"]) + "]"]
    lines += [f"cell = [{W}, {H}]", f"point = [{PX}, {PY}]",
              "facings = [" + ", ".join(f'"{SHORT[d]}"' for d in DRAWN) + "]", "mirror_west = true"]
    for s in order:
        anchors = {d: anims[s][d][0][2:] for d in DRAWN}
        counts = {d: len(anims[s][d]) for d in DRAWN}
        # One count, or the count facing each way where they differ (the 1x1's landing).
        count = (str(counts[DRAWN[0]]) if len(set(counts.values())) == 1
                 else "{ " + ", ".join(f"{SHORT[d]} = {counts[d]}" for d in DRAWN) + " }")
        lines += ["", f"# {SOURCE[(name, s)]}", f"[{s}]", f"row = {first[s]}", f"frames = {count}",
                  f'play = "{PLAY[s]}"']
        if PLAY[s] in ("once", "loop"):
            lines.append(f"fps = {FPS}")
        if s == "walk":
            lines.append("stride = { " + ", ".join(f"{SHORT[d]} = {art['strides'][d]:.2f}" for d in DRAWN) + " }")
        if s == "jump" and art.get("apex"):
            lines.append(f"apex = {art['apex']:g}")
        if s == "jump" and art.get("air_fps"):
            lines.append(f"air_fps = {art['air_fps']:g}")
        if s == "melee":
            strike = STRIKE_OF.get(name, STRIKE)
            lines.append("strike = " + (str(strike) if isinstance(strike, int)
                                        else "{ " + ", ".join(f"{SHORT[d]} = {strike[SHORT[d]]}" for d in DRAWN) + " }"))
        if s == "ranged" and shot and art.get("volleys"):
            # Pairs leaving two places at once on several frames (the pterosaur's eyes).
            key = "attack" if form == "ground" else "air_attack"
            vol = {d: art["volleys"][(key, d)] for d in DRAWN}
            at = [k for k, _, _ in vol[DRAWN[0]]]
            assert all([k for k, _, _ in vol[d]] == at for d in DRAWN), name
            lines += [f'projectile = "{shot}"', "launch = [" + ", ".join(str(k) for k in at) + "]",
                      "# A pair leaves at each launch frame, one from `from` and one from `from_other` at once,",
                      "# the n-th of each for the n-th launch frame."]
            for field, j in (("from", 1), ("from_other", 2)):
                parts = []
                for d in DRAWN:
                    ax, ay = anchors[d]
                    one = [f"[{v[j][0] + ax - rnd(ax):.1f}, {v[j][1]:.1f}, {v[j][2] + rnd(ay) - ay:.1f}]" for v in vol[d]]
                    parts.append(f"{SHORT[d]} = [" + ", ".join(one) + "]")
                lines.append(f"{field} = {{ " + ", ".join(parts) + " }")
        elif s == "ranged" and shot:
            key = "attack" if form == "ground" else "air_attack"
            launch = {d: art["launches"][(key, d)] for d in DRAWN}
            frames_at = {v[0] for v in launch.values()}
            # One frame, or the frame facing each way where they differ (the 2x2's horn).
            at = (str(frames_at.pop()) if len(frames_at) == 1
                  else "{ " + ", ".join(f"{SHORT[d]} = {launch[d][0]}" for d in DRAWN) + " }")
            lines += [f'projectile = "{shot}"', f"launch = {at}"]
            parts = []
            for d in DRAWN:
                _, dx, dy, lift = launch[d]
                ax, ay = anchors[d]
                # From the cell's point, which is the anchor to the nearest pixel: the projectile
                # starts where it did, and its shadow moves with the ground point.
                parts.append(f"{SHORT[d]} = [{dx + ax - rnd(ax):.1f}, {dy:.1f}, {lift + rnd(ay) - ay:.1f}]")
            lines.append("from = { " + ", ".join(parts) + " }")
            if art.get("burst"):
                # A burst: projectiles leave from `from` and `from_other` by turns, `rate` a tick,
                # from the launch frame to the end of frame `until`, each striking up to `spread` px
                # from the spot (the ostrich's pellets).
                b = art["burst"]
                lines += [f"until = {b['until']}", f"rate = {b['rate']:g}", f"spread = {b['spread']:g}"]
                parts = []
                for d in DRAWN:
                    dx, dy, lift = art["others"][(key, d)]
                    ax, ay = anchors[d]
                    parts.append(f"{SHORT[d]} = [{dx + ax - rnd(ax):.1f}, {dy:.1f}, {lift + rnd(ay) - ay:.1f}]")
                lines.append("from_other = { " + ", ".join(parts) + " }")
    lines += artist_sections(out / f"{name}.toml")
    (out / f"{name}.toml").write_bytes(("\r\n".join(lines) + "\r\n").encode("utf-8"))
    print(name, f"cell {W}x{H}, point ({PX}, {PY}),", rows, "rows,", cols, "columns:", ", ".join(order))


def write_projectile(out: Path, name: str, art: dict) -> None:
    """A projectile's sheet and manifest: its flight frames in row 0, each held by its middle, and
    its impact in row 1, held by the spot it strikes."""
    shot = sorted([e for e in art["effects"] if e[0] == "shot"], key=lambda e: e[1])
    hit = sorted([e for e in art["effects"] if e[0] == "hit"], key=lambda e: e[1])
    cell = layout([(f, ax, ay) for _, _, f, ax, ay in shot + hit])
    W, H, PX, PY = cell
    cols = max(len(shot), len(hit))
    sheet = np.zeros((2 * H, cols * W, 4), np.uint8)
    mask = np.zeros((2 * H, cols * W), np.uint8)
    for r, row in enumerate((shot, hit)):
        for c, (_, _, f, ax, ay) in enumerate(row):
            paste(sheet, mask, r, c, cell, f, ax, ay)
    Image.fromarray(sheet, "RGBA").save(out / f"{name}.png", optimize=True)
    title, flight = PROJECTILE[name]
    lines = [f"# {title} (design/sprite-format.md).",
             "# Written by art-tests/nano-banana-sprites/sheets.py.",
             f'name = "{name}"', f'set = "{set_of(name)}"', 'kind = "projectile"', f'sheet = "{name}.png"',
             f"cell = [{W}, {H}]", f"point = [{PX}, {PY}]", f'flight = "{flight["flight"]}"']
    if flight["flight"] == "straight":
        speed, ticks, height = art["straight"]
        lines += [f"speed = {fmt(speed)}", f"strike_height = {fmt(height)}"]
    elif flight["flight"] == "beam":
        import beam_raptor as BR
        lines += [f"hold = {BR.HOLD}", f"fade = {BR.FADE}", f"strike_height = {BR.STRIKE_HEIGHT}"]
    else:
        lines += [f"ticks = {flight['ticks']}", f"apex = {fmt(flight['apex'])}", f"range = {fmt(flight['range'])}"]
    lines += ["", "[shot]", "row = 0", f"frames = {len(shot)}"]
    if flight["flight"] == "straight":
        lines.append("turns = true")
    elif flight["flight"] == "beam":
        lines.append("turns = false")
    else:
        lines += ["turns = false", f"ticks_per_frame = {flight['ticks_per_turn']}"]
    lines += ["", "[hit]", "row = 1", f"frames = {len(hit)}"]
    lines.append(f"ticks_per_frame = {art['straight'][1]}" if flight["flight"] == "straight"
                 else "ticks_per_frame = 1" if flight["flight"] == "beam" else f"fps = {FPS}")
    (out / f"{name}.toml").write_bytes(("\r\n".join(lines) + "\r\n").encode("utf-8"))
    print(name, f"cell {W}x{H}, point ({PX}, {PY}),", len(shot), "flight frames,", len(hit), "impact frames")


def convert(units: list[str] | None = None) -> None:
    """Each unit's sheets (default all in FORMS), from where each animation was drawn, as the demo had
    them, into its set's folder."""
    import export_demo as E
    for unit in units or FORMS:
        if unit in SOURCE_SHEETS:
            check_source(unit)
            continue
        ground, air, shot = FORMS[unit]
        out = ART / SET_OF[unit]
        out.mkdir(parents=True, exist_ok=True)
        art = E.unit_art(unit, cfg_of(unit))
        if ground:
            write_unit(out, ground, "ground", art["frames"], GROUND, art, air, shot, SIZE[unit])
        if air:
            write_unit(out, air, "air", art["frames"], AIR, art, ground, shot, SIZE[unit])
        if shot:
            write_projectile(out, shot, art)


def manifest(name: str) -> dict:
    return tomllib.loads((ART / set_of(name) / f"{name}.toml").read_text(encoding="utf-8"))


def frame_count(action: dict, facing: str) -> int:
    """Counts may be uniform or specified per drawn direction."""
    counts = action["frames"]
    return counts[SHORT[facing]] if isinstance(counts, dict) else counts


def shadow_art(m: dict, folder: Path, index: list, contacts: dict, casts: dict) -> None:
    """Expand a feet-band profile or read projected heights. Only the profile mirrors with the art."""
    spec = m.get("shadow", {})
    if not spec:
        return
    name = m["name"]
    assert spec.keys() <= {"contacts", "sheet", "cell", "point", "rows"}, (name, "unknown shadow field")
    for side, points in spec.get("contacts", {}).items():
        assert m["form"] == "ground" and side in m["facings"], (name, side)
        assert len(points) >= 2 and all(len(p) == 2 for p in points), (name, side)
        assert np.isfinite(points).all() and all(y >= 0 for x, y in points), (name, side)
        assert all(a[0] < b[0] for a, b in zip(points, points[1:])), (name, side)
        contacts[LONG[side]] = ("left", points)
        if m["mirror_west"]:
            for mirror, src in MIRROR.items():
                if src == LONG[side]:
                    contacts[mirror] = ("right", points)
    if spec.keys() == {"contacts"}:
        return

    # A cast sheet uses the same frame numbers, with explicit rows even for flipped poses.
    with Image.open(folder / spec["sheet"]) as image:
        assert image.mode == "L", (name, "shadow sheet must be 8-bit grayscale")
        sheet = np.asarray(image)
    w, h = spec["cell"]
    px, py = spec["point"]
    assert all(type(t) is int for t in (w, h, px, py)) and w > 0 and h > 0, name
    assert sheet.shape[0] % h == sheet.shape[1] % w == 0 and spec["rows"], name
    actions = dict(index)
    for action, rows in spec["rows"].items():
        assert action in actions and action in m and rows, (name, action)
        for side, row in rows.items():
            facing = LONG[side]
            src = MIRROR.get(facing, facing) if m["mirror_west"] else facing
            count = frame_count(m[action], src)
            assert type(row) is int and 0 <= row < sheet.shape[0] // h and count * w <= sheet.shape[1], name
            for i in range(count):
                cell = sheet[row*h:(row+1)*h, i*w:(i+1)*w]
                casts[facing, actions[action], i] = (cell, px, py)


def load(unit: str) -> dict:
    """A unit from its sheets, in export_demo.unit_art's shape, all eight facings, the west side
    flipped; with masks, the colour regions of each frame by id, as its mask sheet marks them; and
    icons, each form's icon and its regions, by form."""
    ground, air, shot = FORMS[unit]
    SET = SET_OF[unit]
    frames, masks, strides, launches, effects, icons = [], {}, {}, {}, [], {}
    contacts, casts, tools = {}, {}, []
    others, burst, volleys = {}, None, {}
    apex = air_fps = 0.0
    sources = []
    for name, index in ((ground, GROUND), (air, AIR)):
        if name is None:
            continue
        m = manifest(name)
        icons[m["form"]] = (np.asarray(Image.open(ART / SET / m["icon"]).convert("RGBA")),
                            np.asarray(Image.open(ART / SET / m["icon_mask"])))
        sources.append((name, m, index))
        if "siege" in m:
            # Share the normal facing order, but use a separate canvas, anchor, mask and casts.
            extra = {key: m[key] for key in ("name", "form", "facings", "mirror_west")}
            sources.append((name, {**extra, **m["siege"]}, [(k, k) for k in SIEGE]))
            missile = m["siege"]["siege_fire"]["projectile"]
            pm = tomllib.loads((ART / SET / f"{missile}.toml").read_text(encoding="utf-8"))
            projectile_effects(pm, masks, effects, "siege_")
    for name, m, index in sources:
        shadow_art(m, ART / SET, index, contacts, casts)
        sheet = np.asarray(Image.open(ART / SET / m["sheet"]).convert("RGBA"))
        team = np.asarray(Image.open(ART / SET / m["mask"]))
        W, H = m["cell"]
        PX, PY = m["point"]
        drawn = [LONG[s] for s in m["facings"]]
        for s, demo in index:
            if s not in m:
                continue
            a = m[s]
            for facing in FACINGS:
                src = MIRROR.get(facing, facing) if m["mirror_west"] else facing
                r = a["row"] + drawn.index(src)
                count = frame_count(a, src)
                for i in range(count):
                    f = sheet[r * H:(r + 1) * H, i * W:(i + 1) * W]
                    k = team[r * H:(r + 1) * H, i * W:(i + 1) * W]
                    if facing != src:
                        f, k = f[:, ::-1], k[:, ::-1]
                    f = f.copy()
                    if demo in SIEGE:
                        assert f.shape == (H, W, 4) and opaque(f).any(), (name, demo, facing, i)
                        assert k.shape == (H, W) and k.max() < len(REGIONS) and not k[~opaque(f)].any(), name
                        assert (facing, demo, i) in casts, (name, demo, facing, i)
                    frames.append((facing, demo, i, f, float(PX), float(PY), False))
                    masks[id(f)] = k.copy()
                if "tool" in a:
                    # One extra row per drawn facing on the same sheet. The tool's origin
                    # sits on the target, independent of the worker's ground point.
                    assert s == "work", name
                    tool = a["tool"]
                    row = tool["row"] + drawn.index(src)
                    anchors = tool[SHORT[src]]
                    assert len(anchors) == count, name
                    sign = 1 if facing == src else -1
                    for i, (sx, sy, gx, gy) in enumerate(anchors):
                        rect = np.s_[row*H:(row+1)*H, i*W:(i+1)*W]
                        f = sheet[rect][:, ::sign].copy()
                        k = team[rect][:, ::sign].copy()
                        assert f.shape == (H, W, 4) and opaque(f).any(), (name, facing, i)
                        assert k.max() < len(REGIONS) and not k[~opaque(f)].any(), name
                        masks[id(f)] = k
                        tools.append((facing, demo, i, f, PX, PY, (sign*sx, sy, sign*gx, gy)))
                if "stride" in a:
                    strides[facing] = float(a["stride"][SHORT[src]])
                if s == "jump":
                    apex, air_fps = float(a.get("apex", 0.0)), float(a.get("air_fps", 0.0))
                if "from" in a and isinstance(a["launch"], list):
                    # One place per flash for the sauropod and Kentrosaurus, two for the pterosaur.
                    sign = -1 if facing != src else 1
                    origins = [a[field][SHORT[src]] for field in ("from", "from_other") if field in a]
                    vs = [(k, *((sign * points[n][0], *points[n][1:]) for points in origins))
                          for n, k in enumerate(a["launch"])]
                    volleys[(demo, facing)] = vs
                    launches[(demo, facing)] = (vs[0][0], *vs[0][1])
                    if "from_other" in a:
                        others[(demo, facing)] = vs[0][2]
                    continue
                if "from" in a:
                    dx, dy, lift = a["from"][SHORT[src]]
                    k = a["launch"][SHORT[src]] if isinstance(a["launch"], dict) else a["launch"]
                    launches[(demo, facing)] = (k, -dx if facing != src else dx, dy, lift)
                if "from_other" in a:
                    dx, dy, lift = a["from_other"][SHORT[src]]
                    others[(demo, facing)] = (-dx if facing != src else dx, dy, lift)
                    burst = dict(until=a["until"], rate=a["rate"], spread=a["spread"])
    if shot is None:
        return dict(frames=frames, masks=masks, strides=strides, launches=launches, others=others, burst=burst,
                    volleys=volleys, effects=effects, straight=None, apex=apex, air_fps=air_fps, icons=icons,
                    contacts=contacts, casts=casts, tools=tools)
    m = manifest(shot)
    projectile_effects(m, masks, effects)
    straight = (m["speed"], m["hit"]["ticks_per_frame"], m["strike_height"]) if m["flight"] == "straight" else None
    return dict(frames=frames, masks=masks, strides=strides, launches=launches, others=others, burst=burst,
                volleys=volleys, effects=effects, straight=straight, stream_frames=m["shot"].get("stream_frames", 0),
                apex=apex, air_fps=air_fps, icons=icons, contacts=contacts, casts=casts, tools=tools)


def projectile_effects(m: dict, masks: dict, effects: list, prefix: str = "") -> None:
    """Projectiles can occupy several rows of directions, starting at the given row."""
    folder = ART / m["set"]
    shot = m["name"]
    sheet = np.asarray(Image.open(folder / m["sheet"]).convert("RGBA"))
    W, H = m["cell"]
    PX, PY = m["point"]
    mask = np.asarray(Image.open(folder / m["mask"])) if "mask" in m else None
    if mask is not None:
        assert mask.shape == sheet.shape[:2] and mask.max() < len(REGIONS), shot
        assert not mask[~opaque(sheet)].any(), shot
    cols = sheet.shape[1] // W
    for anim in ("shot", "hit", "spark"):
        if anim not in m:
            assert anim == "spark", shot
            continue
        for i in range(m[anim]["frames"]):
            r, c = divmod(i, cols)
            r += m[anim]["row"]
            cell = np.s_[r * H:(r + 1) * H, c * W:(c + 1) * W]
            f = sheet[cell].copy()
            assert f.shape == (H, W, 4) and opaque(f).any(), (shot, anim, i)
            if mask is not None:
                masks[id(f)] = mask[cell].copy()
            effects.append((prefix + anim, i, f, float(PX), float(PY)))


def _box(f: np.ndarray) -> tuple[int, int, int, int] | None:
    m = opaque(f)
    if not m.any():
        return None
    ys, xs = np.nonzero(m)
    return ys.min(), ys.max() + 1, xs.min(), xs.max() + 1


def regions(SET: str = "beetles") -> Path:
    """previews/<SET>_regions.png: each of a set's forms' first standing (or flying) picture facing each
    drawn way, x3, each beside its mask in REGIONS' colours; and its icon and the icon's mask."""
    k, rows = 3, []
    for unit, (ground, air, _shot) in FORMS.items():
        if SET_OF[unit] != SET:
            continue
        for name in (ground, air):
            if name is None:
                continue
            m = manifest(name)
            sheet = np.asarray(Image.open(ART / SET / m["sheet"]).convert("RGBA"))
            mask = np.asarray(Image.open(ART / SET / m["mask"]))
            W, H = m["cell"]
            r0 = m["stand" if "stand" in m else "fly"]["row"]
            pics = []
            for j in range(len(m["facings"])):
                pics.append(sheet[(r0 + j) * H:(r0 + j + 1) * H, :W])
                pics.append(mask[(r0 + j) * H:(r0 + j + 1) * H, :W])
            pics.append(np.asarray(Image.open(ART / SET / m["icon"]).convert("RGBA")))
            pics.append(np.asarray(Image.open(ART / SET / m["icon_mask"])))
            rows.append((TITLE[name], pics))
    pal = np.array([REGIONS[i][1] for i in range(len(REGIONS))], np.uint8)
    font = ImageFont.truetype("arial.ttf", 16)
    tiles = []
    for title, pics in rows:
        ims = []
        for p in pics:
            if p.ndim == 2:
                a = np.zeros(p.shape + (4,), np.uint8)
                a[..., :3], a[..., 3] = pal[p], np.where(p > 0, 255, 0)
                p = a
            ims.append(Image.fromarray(p, "RGBA").resize((p.shape[1] * k, p.shape[0] * k), Image.NEAREST))
        tiles.append((title, ims))
    width = max(sum(i.width + 8 for i in ims) for _, ims in tiles) + 16
    height = sum(max(i.height for i in ims) + 30 for _, ims in tiles) + 40
    out = Image.new("RGBA", (width, height), (150, 125, 90, 255))
    d = ImageDraw.Draw(out)
    d.text((8, 8), "Colour regions: team band (blue), main colour 1 (bone), main colour 2 (violet); "
           "the rest keeps its colour. Each picture beside its mask; the icon last.", fill=(255, 255, 255), font=font)
    y = 40
    for title, ims in tiles:
        d.text((8, y), title, fill=(255, 255, 255), font=font)
        y += 24
        x = 8
        for i, im in enumerate(ims):
            if i % 2 == 0 and i:
                x += 10
            out.alpha_composite(im, (x, y))
            x += im.width + 4
        y += max(i.height for i in ims) + 6
    p = HERE / "previews" / f"{SET}_regions.png"
    out.save(p, optimize=True)
    print(p, out.size)
    return p


# A few of the game's team colours and skins (the client's colors.rs TEAM and SKINS), for recolour: each
# column's main colour 1, main colour 2 (None: as drawn) and team colour.
TEAM_RGB = {"red": (196, 40, 36), "teal": (32, 156, 156), "orange": (236, 132, 24), "white": (220, 224, 228),
            "yellow": (228, 212, 44)}
SKIN_RGB = {"natural": (204, 160, 120), "pale": (236, 220, 200), "dark": (116, 80, 56), "chitin": (112, 64, 112),
            "steel": (150, 160, 172), "gold": (216, 176, 72), "jade": (72, 168, 120), "crimson": (176, 52, 64)}
SCHEMES = [("natural", None, "red"), ("dark", None, "teal"), ("jade", "gold", "orange"),
           ("crimson", "steel", "white"), ("pale", "chitin", "yellow"), ("steel", "crimson", "red")]


def shade(c: tuple, t: np.ndarray, top: float) -> np.ndarray:
    """The client's colors::shade: a chosen colour shaded as each pixel was drawn, t its luminance
    against its region's mean, top the region's lightest."""
    c = np.array(c, float)[None, :]
    t = t[:, None]
    out = np.where(t <= 1, c * t, c + (255 - c) * np.minimum((t - 1) / max(top - 1, 1e-6), 1) * 0.7)
    return np.clip(np.round(out), 0, 255).astype(np.uint8)


def recolour(SET: str, k: int = 3) -> Path:
    """previews/<SET>_recolour.png: each of a set's forms' standing (or flying) pictures facing each drawn
    way, as drawn and in SCHEMES, each region shaded against its mean over the form's whole sheet, as the
    game does."""
    lum = np.array([0.299, 0.587, 0.114])
    rows = []
    for unit, (ground, air, _shot) in FORMS.items():
        if SET_OF[unit] != SET:
            continue
        for name in (ground, air):
            if name is None:
                continue
            m = manifest(name)
            sheet = np.asarray(Image.open(ART / SET / m["sheet"]).convert("RGBA"))
            mask = np.asarray(Image.open(ART / SET / m["mask"]))
            stats = {}
            for r in (1, 2, 3):
                px = sheet[(mask == r) & opaque(sheet)][:, :3] @ lum
                stats[r] = (float(px.mean()), float(px.max() / px.mean())) if len(px) else (1.0, 1.0)
            W, H = m["cell"]
            r0 = m["stand" if "stand" in m else "fly"]["row"]
            for j, fac in enumerate(m["facings"]):
                f = sheet[(r0 + j) * H:(r0 + j + 1) * H, :W]
                km = mask[(r0 + j) * H:(r0 + j + 1) * H, :W]
                pics = [f]
                for main1, main2, team in SCHEMES:
                    g = f.copy()
                    for r, c in ((1, TEAM_RGB[team]), (2, SKIN_RGB[main1]), (3, SKIN_RGB.get(main2))):
                        sel = (km == r) & opaque(f)
                        if c is None or not sel.any():
                            continue
                        mean, top = stats[r]
                        g[sel, :3] = shade(c, (f[sel][:, :3] @ lum) / mean, top)
                    lit = (km >= GLOW_FIRST) & opaque(f)
                    g[lit, :3] = GLOW[team][km[lit] - GLOW_FIRST]
                    pics.append(g)
                rows.append((f"{TITLE[name].split(',')[0]} {fac}", pics))
    heads = ["as drawn"] + [f"{a}{f', {b} 2nd' if b else ''} / {t}" for a, b, t in SCHEMES]
    font = ImageFont.truetype("arial.ttf", 15)
    cw = max(p.shape[1] for _, ps in rows for p in ps) * k + 12
    ch = max(p.shape[0] for _, ps in rows for p in ps) * k + 8
    LW = 170
    out = Image.new("RGBA", (LW + cw * len(heads), 60 + ch * len(rows)), (150, 125, 90, 255))
    d = ImageDraw.Draw(out)
    d.text((8, 6), "Recolouring: main colour 1 / team colour, with main colour 2 where named; the rest as drawn.",
           fill=(255, 255, 255), font=font)
    for i, h in enumerate(heads):
        d.text((LW + i * cw + 4, 34), h, fill=(255, 240, 0), font=font)
    for r, (title, pics) in enumerate(rows):
        y = 60 + r * ch
        d.text((8, y + ch // 2 - 8), title, fill=(255, 255, 255), font=font)
        for i, p in enumerate(pics):
            im = Image.fromarray(p, "RGBA").resize((p.shape[1] * k, p.shape[0] * k), Image.NEAREST)
            out.alpha_composite(im, (LW + i * cw + 4, y + 4))
    p = HERE / "previews" / f"{SET}_recolour.png"
    out.save(p, optimize=True)
    print(p, out.size)
    return p


def check_source(unit: str) -> None:
    """Check each form individually. Linked ground and air sheets can have different cells."""
    ground, air, shot = FORMS[unit]
    art = load(unit)
    if ground:
        check_form(ground, "ground", "stand", air, shot, art)
    if air:
        check_form(air, "air", "fly", ground, shot, art)
    print(unit, len(art["frames"]), "frames checked from the source sheets")


def check_form(unit: str, form: str, pose: str, twin: str | None, shot: str | None, art: dict) -> None:
    m = manifest(unit)
    assert m["form"] == form and m["name"] == unit, unit
    assert m.get("ground_form" if form == "air" else "air_form") == twin, unit
    w, h = m["cell"]
    assert w == 2 * m["point"][0] + 1 and m["size"] == SIZE[unit.removesuffix("_air")], unit
    assert m["ranged"].get("projectile") == shot, unit
    if shot:
        anim = "air_attack" if form == "air" else "attack"
        for facing in FACINGS:
            launch, _, _, lift = art["launches"][anim, facing]
            assert 0 <= launch < m["ranged"]["frames"] and lift >= 0, (unit, facing)
            assert 0 <= art["stream_frames"] <= m["ranged"]["frames"] - launch, (unit, facing)
        if art["stream_frames"]:
            strip = [f for kind, _, f, _, _ in art["effects"] if kind == "shot"]
            assert art["straight"] and len(strip) == 1, unit
            ys, xs = np.nonzero(opaque(strip[0]))
            assert len(xs) == 8 and np.ptp(xs) == 7 and np.ptp(ys) == 0, unit
    pictures = {d: [] for d in DRAWN}
    actions = {key for _, key in (AIR if form == "air" else GROUND)}
    for facing, anim, i, f, ax, ay, _ in art["frames"]:
        if anim not in actions:
            continue
        mask = art["masks"][id(f)]
        assert f.shape == (h, w, 4) and mask.shape == (h, w), (unit, facing, anim, i)
        # A death may end with a fully transparent pose, held until the body expires.
        src = MIRROR.get(facing, facing) if m["mirror_west"] else facing
        last = anim in ("death", "air_death") and i == frame_count(m["death"], src) - 1
        assert np.isin(f[:, :, 3], (0, 255)).all() and (last or opaque(f).any()), (unit, facing, anim, i)
        assert mask.max() < len(REGIONS) and not mask[~opaque(f)].any(), (unit, facing, anim, i)
        if anim == pose and facing in pictures:
            pictures[facing].append((i, f, ax, ay))
    assert radius_of({pose: pictures}) == m["radius"], unit
    _, south, ax, ay = pictures["south"][0]
    ic, km = art["icons"][form]
    fit, head = m.get("fit_icon", False), head_at(m, ax, ay)
    assert np.array_equal(ic, icon(south, fit=fit, head=head)), unit
    # Crop the mask using the same silhouette and origin as the picture.
    marked = south.copy()
    marked[:, :, 0] = art["masks"][id(south)]
    assert np.array_equal(km, icon(marked, fit=fit, head=head)[:, :, 0]), unit


def recut(names: list[str]) -> None:
    """Each named form's icon and its mask, cut again from its sheets by its manifest (fit_icon,
    icon_head), as check_form checks them: for a source sheet, which convert doesn't write."""
    for name in names:
        unit = next(u for u, forms in FORMS.items() if name in forms[:2])
        assert unit in SOURCE_SHEETS, f"{name}: convert cuts its icon"
        m, art = manifest(name), load(unit)
        pose = "fly" if m["form"] == "air" else "stand"
        f, ax, ay = next((f, ax, ay) for facing, anim, i, f, ax, ay, _ in art["frames"]
                         if (facing, anim, i) == ("south", pose, 0))
        fit, head = m.get("fit_icon", False), head_at(m, ax, ay)
        marked = f.copy()
        marked[:, :, 0] = art["masks"][id(f)]
        Image.fromarray(icon(f, fit=fit, head=head), "RGBA").save(ART / SET_OF[unit] / m["icon"], optimize=True)
        save_mask(icon(marked, fit=fit, head=head)[:, :, 0], ART / SET_OF[unit] / m["icon_mask"])
        print(name, "icon cut", "round its head" if head else "as usual")


def check(units: list[str] | None = None) -> None:
    """Each unit read back from its sheets against the frames it was written from: every frame's
    opaque pixels the same, and its colour regions; where they sit from the ground point, the most
    it moved; the strides, launches, projectile and impact frames; and each form's icon, a square
    of its first standing (or flying) picture facing south."""
    import export_demo as E
    for unit in units or FORMS:
        if unit in SOURCE_SHEETS:
            check_source(unit)
            continue
        old, new = E.unit_art(unit, cfg_of(unit)), load(unit)
        rules = FORMS[unit][0] or FORMS[unit][1]

        def by_key(art):
            # Siege poses are independent source art, validated at load time above.
            return {(fa, an, i): (f, ax, ay) for fa, an, i, f, ax, ay, _ in art["frames"] if an not in SIEGE}
        o, n = by_key(old), by_key(new)
        assert o.keys() == n.keys(), (unit, set(o) ^ set(n))
        moved = {}
        for key in o:
            (fo, axo, ayo), (fn, axn, ayn) = o[key], n[key]
            bo, bn = _box(fo), _box(fn)
            assert (bo is None) == (bn is None), key
            if bo is None:
                continue
            co, cn = fo[bo[0]:bo[1], bo[2]:bo[3]], fn[bn[0]:bn[1], bn[2]:bn[3]]
            assert co.shape == cn.shape, (key, co.shape, cn.shape)
            mo, mn = opaque(co), opaque(cn)
            assert (mo == mn).all() and (co[mo][:, :3] == cn[mn][:, :3]).all(), key
            assert (regions_of(co, rules) == new["masks"][id(fn)][bn[0]:bn[1], bn[2]:bn[3]]).all(), key
            d = max(abs((bo[2] - axo) - (bn[2] - axn)), abs((bo[0] - ayo) - (bn[0] - ayn)))
            side = "west side" if key[0] in MIRROR else "drawn side"
            moved[side] = max(moved.get(side, 0.0), d)
        stride = max((abs(old["strides"][f] - new["strides"][f]) for f in FACINGS if f in old["strides"]),
                     default=0.0)
        assert (old["apex"], old["air_fps"]) == (new["apex"], new["air_fps"]), unit
        # Where each projectile leaves from, against the attack's first frame's pixels.
        launch = {}
        for (anim, facing), (k, dx, dy, lift) in old["launches"].items():
            k2, dx2, dy2, lift2 = new["launches"][(anim, facing)]
            assert k == k2, (anim, facing)
            (fo, axo, ayo), (fn, axn, ayn) = o[(facing, anim, 0)], n[(facing, anim, 0)]
            bo, bn = _box(fo), _box(fn)
            # Where the projectile starts, against the pixels; its shadow may move with the ground point.
            d = max(abs((axo + dx - bo[2]) - (axn + dx2 - bn[2])),
                    abs((ayo + dy - lift - bo[0]) - (ayn + dy2 - lift2 - bn[0])))
            side = "west side" if facing in MIRROR else "drawn side"
            launch[side] = max(launch.get(side, 0.0), d)
        # A burst's other place, the same way, and its numbers.
        assert old.get("burst") == new["burst"], (old.get("burst"), new["burst"])
        assert set(old.get("others", {})) == set(new["others"]), unit
        for (anim, facing), (dx, dy, lift) in old.get("others", {}).items():
            dx2, dy2, lift2 = new["others"][(anim, facing)]
            (fo, axo, ayo), (fn, axn, ayn) = o[(facing, anim, 0)], n[(facing, anim, 0)]
            bo, bn = _box(fo), _box(fn)
            d = max(abs((axo + dx - bo[2]) - (axn + dx2 - bn[2])),
                    abs((ayo + dy - lift - bo[0]) - (ayn + dy2 - lift2 - bn[0])))
            side = "west side" if facing in MIRROR else "drawn side"
            launch[side] = max(launch.get(side, 0.0), d)
        # Every pair of a volley, the same way.
        assert set(old.get("volleys", {})) == set(new["volleys"]), unit
        for (anim, facing), vs in old.get("volleys", {}).items():
            ws = new["volleys"][(anim, facing)]
            assert [v[0] for v in vs] == [w[0] for w in ws], (anim, facing)
            (fo, axo, ayo), (fn, axn, ayn) = o[(facing, anim, 0)], n[(facing, anim, 0)]
            bo, bn = _box(fo), _box(fn)
            for v, w in zip(vs, ws):
                for (dx, dy, lift), (dx2, dy2, lift2) in zip(v[1:], w[1:]):
                    d = max(abs((axo + dx - bo[2]) - (axn + dx2 - bn[2])),
                            abs((ayo + dy - lift - bo[0]) - (ayn + dy2 - lift2 - bn[0])))
                    side = "west side" if facing in MIRROR else "drawn side"
                    launch[side] = max(launch.get(side, 0.0), d)
        eo = {(a, i): (f, ax, ay) for a, i, f, ax, ay in old["effects"]}
        en = {(a, i): (f, ax, ay) for a, i, f, ax, ay in new["effects"] if not a.startswith("siege_")}
        assert eo.keys() == en.keys(), unit
        emoved = 0.0
        for key in eo:
            (fo, axo, ayo), (fn, axn, ayn) = eo[key], en[key]
            bo, bn = _box(fo), _box(fn)
            co, cn = fo[bo[0]:bo[1], bo[2]:bo[3]], fn[bn[0]:bn[1], bn[2]:bn[3]]
            assert co.shape == cn.shape and (opaque(co) == opaque(cn)).all(), key
            assert (co[opaque(co)][:, :3] == cn[opaque(cn)][:, :3]).all(), key
            emoved = max(emoved, abs((bo[2] - axo) - (bn[2] - axn)), abs((bo[0] - ayo) - (bn[0] - ayn)))
        assert old["straight"] == new["straight"] or old["straight"] is None, (old["straight"], new["straight"])
        for form, (ic, km) in new["icons"].items():
            name = FORMS[unit][0 if form == "ground" else 1]
            m = manifest(name)
            assert m.get("icon_head") == (list(ICON_HEAD[name]) if name in ICON_HEAD else None), name
            f0, ax0, ay0 = o[("south", "stand" if form == "ground" else "fly", 0)]
            want = icon(f0, head=head_at(m, ax0, ay0))
            mi, mw = opaque(ic), opaque(want)
            assert (mi == mw).all() and (ic[mi][:, :3] == want[mw][:, :3]).all(), (unit, form)
            assert (km == regions_of(want, rules)).all(), (unit, form)
        print(f"{unit}: {len(o)} frames and {len(eo)} effect frames, the same pixels and colour regions, and "
              f"{len(new['icons'])} icons; the ground "
              f"point moved at most {', '.join(f'{v:.2f} px ({k})' for k, v in sorted(moved.items()))}, the effects' "
              f"{emoved:.2f}; strides within {stride:.3f}; launches within "
              f"{', '.join(f'{v:.2f} px ({k})' for k, v in sorted(launch.items()))}")


def preview(name: str, scale: int = 2) -> Path:
    """previews/sheet_<name>.png: a sheet x2 on the ground colour, its cells outlined, its point
    marked in each, each row named on the left."""
    import check as ck
    m = manifest(name)
    sheet = Image.open(ART / set_of(name) / m["sheet"]).convert("RGBA")
    W, H = m["cell"]
    PX, PY = m["point"]
    fac = m.get("facings")
    names = {}
    for key, a in m.items():
        if isinstance(a, dict) and "row" in a:
            for j, s in enumerate(fac or [""]):
                names[a["row"] + j] = f"{key} {s}".strip()
    rows, cols = sheet.height // H, sheet.width // W
    LW = 110
    font = ImageFont.truetype("arial.ttf", 14)
    big = sheet.resize((sheet.width * scale, sheet.height * scale), Image.NEAREST)
    im = Image.new("RGB", (LW + big.width + 1, 30 + big.height + 1), (30, 30, 30))
    dr = ImageDraw.Draw(im)
    dr.text((6, 6), f"{name}: cell {W}x{H}, point ({PX}, {PY}) marked, x{scale}", fill=(240, 240, 240), font=font)
    for r in range(rows):
        dr.text((6, 30 + r * H * scale + H * scale // 2 - 8), names.get(r, ""), fill=(200, 200, 160), font=font)
        for c in range(cols):
            x, y = LW + c * W * scale, 30 + r * H * scale
            dr.rectangle([x, y, x + W * scale, y + H * scale], fill=ck.GROUND, outline=(70, 70, 70))
    im.paste(big, (LW, 30), big)
    for r in range(rows):
        for c in range(cols):
            cx, cy = LW + (c * W + PX) * scale + scale // 2, 30 + (r * H + PY) * scale + scale // 2
            dr.line([cx - 3, cy, cx + 3, cy], fill=(255, 80, 80))
            dr.line([cx, cy - 3, cx, cy + 3], fill=(255, 80, 80))
    p = HERE / "previews" / f"sheet_{name}.png"
    im.save(p, optimize=True)
    print(p, im.size)
    return p


if __name__ == "__main__":
    cmd, args = (sys.argv[1] if len(sys.argv) > 1 else ""), sys.argv[2:]
    {"convert": lambda: convert(args or None), "check": lambda: check(args or None),
     "regions": lambda: regions(*args[:1]), "recolour": lambda: recolour(args[0]),
     "preview": lambda: [preview(a) for a in args], "icon": lambda: recut(args)}.get(cmd, lambda: print(__doc__))()
