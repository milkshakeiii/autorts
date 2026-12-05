# Sprite generation test: results (Megabeast, Dinosaur, Airship)

Run by Claude Code on 2026-12-04, following [`PLAN.md`](PLAN.md) with the changes agreed after the soldier test (see the top of the plan). The soldier test's results are in [`soldier/`](soldier/). Henry's look at the GIFs is the gate; Claude's own read is marked **Claude's read** and never counts as a pass.

## Verdict so far

**PixelLab is the sprite route.** Henry judged its Dinosaur walks far better than Nano Banana's ("the difference is night and day"), and called the template walk "very usable" (the gate, below).

By route, for each unit:
- **A, Nano Banana alone:** dropped after the soldier test.
- **C, Nano Banana's master turned and animated by PixelLab:** the full set is made for all three units: 8 facings, and walk (or fly) in two styles, attack and death, each in all 8 directions. Henry has now looked at it (below): most of it looks pretty good, and he marked the attacks, two deaths and two directions of the Megabeast's walk to redo. He found good rerolls for all of them, and the Megabeast's walk facing north-west is its north-east walk flipped (below).
- **B, PixelLab alone:** its 8 facings and one lower-right walk per unit, for comparison. Claude's read on the facings: its designs drift from the unit text (below), so route C got the full set.

**Claude's read, pending Henry:** route C, using PixelLab's own walking template wherever the unit walks. For anything that loops, check the loop point: the Airship's PixMiniMax flight doesn't loop cleanly.

## What Henry should look at

- **Newest:** [`previews/mirrored_walks.gif`](previews/mirrored_walks.gif): the west-side walks as made, and mirrored from the east side.
- [`previews/rerolls_lower_right.gif`](previews/rerolls_lower_right.gif) and [`previews/megabeast_walk_rerolls.gif`](previews/megabeast_walk_rerolls.gif): what Henry circled, next to its rerolls. Each reroll in all 8 directions: `previews/<unit>_l2_<attack|death>_r2_<v3|pmm>.gif` and `previews/megabeast_l2_walk_pmm_r2.gif` and `_r3.gif`.
- [`previews/overview_lower_right.gif`](previews/overview_lower_right.gif): every route-C animation of every unit, facing lower right, on one sheet.
- `previews/<unit>_l2_<animation>.gif`: one animation in all 8 directions (`walk_v3`, `walk_pmm`, `attack`, `death`), for `megabeast`, `dinosaur` and `airship`. The Airship's walks are flights.
- `previews/<unit>_l1_walk_v3.gif`: route B's lower-right walk.
- `previews/<unit>_recolour.gif`: the custom recolouring test (below).
- `previews/<unit>_team_colours.png`: the facing sprite with its blue team band shifted into 8 fixed player colours (the plan's simpler check).
- `previews/<unit>_facings.png`: both routes' 8 facings, with the Nano Banana master under lower-right.

All previews show the frames exactly as PixelLab delivered them, at ×3 and 10 frames a second. Deaths play once and hold their last frame.

## The gate: one PixelLab walk, judged by Henry

Three Dinosaur walks facing lower right, shown exactly as PixelLab delivered them: [`previews/dinosaur_walks_gate.gif`](previews/dinosaur_walks_gate.gif). The facings they start from are in [`previews/dinosaur_facings_gate.png`](previews/dinosaur_facings_gate.png).

| # | Route | Facings | Walk | Henry's verdict |
|---|---|---|---|---|
| 1 | C | Nano Banana master (`P1_dinosaur_1`), turned by PixelLab | PixelLab v3, from the plan's motion text | Decent; a small jump in the hands between loops |
| 2 | C | the same | PixelLab's own "walking" template (PixMiniMax) | Very usable |
| 3 | B | PixelLab alone, from the unit text | PixelLab v3, from the plan's motion text | Looks quite good. It has a stutter step that makes it look big and limping, maybe by accident |

Henry: "the difference is night and day" from the Nano Banana walks, which he judged "50x" worse. **The gate passed**, so the rest of step 3 ran.

## Henry's look at the full set

Henry watched the lower-right overview and the Megabeast's template walk in all 8 directions: "a lot of these animations look pretty good". He circled the ones that need redoing:
- all three attacks (Megabeast, Dinosaur and Airship);
- the Dinosaur's and the Airship's deaths (not the Megabeast's);
- the Megabeast's template walk facing north-west and south-west.

The Airship's jump at the loop point didn't bother him much, though some directions, west for example, will probably look wrong in the game. What's wrong with the circled ones isn't recorded yet.

## Rerolls of what Henry circled

Henry didn't say what was wrong with the circled animations, so the new texts target what their still frames show (Claude's read):
- the Megabeast's attack barely moves;
- the Dinosaur's flash comes from the ground instead of its shoulder cannon;
- the Airship's attack sparkles at its tail instead of the front cannon;
- the Dinosaur's death adds cyan lightning;
- the Airship's death jumps from a white fireball straight to wreckage.

The texts are `ATTACK2` and `DEATH2` in [`run_pl.py`](run_pl.py) (`python run_pl.py reroll`). Each circled attack and death was made again at 8 frames in all 8 directions, in two engines from the same text: v3, and PixMiniMax, which made the template walk Henry liked. The Megabeast's template walk got two fresh tries facing north-west and south-west. All 84 directions came back; the first tries are kept.

**PixMiniMax is 2–3 times cheaper:** 1 generation per direction, against 2 for v3 at 8 frames (3 on the Dinosaur's larger canvas). The rerolls cost 136 generations: 92 for v3 and 44 for PixMiniMax, walks included.

The checks flag the PixMiniMax attacks more than the v3 ones (mostly team share, scale and edge touches, as the unit lunges or a flash leaves the canvas), and nothing in the Airship's rerolls. As before, Henry's eye decides: the flags have disagreed with him.

### Henry's verdict on the rerolls

Henry circled the good ones, "good in terms of the animation quality" ([`previews/rerolls_lower_right.gif`](previews/rerolls_lower_right.gif)). As Claude reads his circle:
- **Megabeast attack:** the PixMiniMax reroll.
- **Dinosaur attack:** the PixMiniMax reroll.
- **Airship attack:** both rerolls.
- **Dinosaur death:** the PixMiniMax reroll only. Henry: the v3 reroll "was much worse".
- **Airship death:** the circle takes in the whole row.

So PixMiniMax's reroll was good for all five, and v3's only for the Airship's two, at 2–3 times PixMiniMax's cost.

Two things won't work in the game as made:
- **The Dinosaur's attack carries its projectile:** the lightning bolt flies off inside the animation. In the game the projectile is its own sprite, moved to the target, so the attack should keep only the firing pose and a muzzle flash.
- **The Airship's death falls to the ground.** Henry: "I think flying units will just have to burn up in the sky."

**The Megabeast's walk:** the south-west reroll 2 looks good, though walks still need checking in the game world, to see whether the cycles chain together. The north-west rerolls "still have the messed up back legs".

### Mirroring, tried next

Brood War drew only some of its facings and mirrored the rest. [`previews/mirrored_walks.gif`](previews/mirrored_walks.gif) shows each unit's west-side template walk as PixelLab made it, next to its east-side twin flipped (`check.py`'s `mirror_gif`; no generations). **Henry: the Megabeast's north-east walk, flipped, is OK as its north-west walk.** So mirroring fixed the one direction three tries couldn't, at no cost. Claude's read: details that sit on one side flip with it, and the Dinosaur's flipped north-east faces nearly west, because its north-east facing already looks almost east.

**Still to try:** PixelLab's animation call now takes a `target_palette`, colours that every frame must use. Generating straight onto the game's palette might replace the palette mapping, and would put recolourable materials on known entries. Untested.

## Custom recolouring (added at Henry's request)

Before much artistic design, Henry asked to try player-chosen colours on the generated sprites ([`recolour.py`](recolour.py)). It works the way the game would: each unit's sprites in `sprites/` are indexed on one shared palette (24 colours plus a 4-step blue team ramp), so recolouring is a palette swap. The frames themselves don't change.

**Henry: keep it.** "I love being able to swap the main colors as well as the team band. Let's keep that and even lean into color customization more where we can."

- **Team band:** the 4 team entries are replaced by a ramp built from a freely chosen colour. The picks: red, hot pink, lime, gold, black, white and teal, next to the blue as made.
- **A second material:** one main material per unit, picked from the palette by hue, saturation and value, recoloured with three themes, each with a team colour on top:
  - the Megabeast's bone plates: obsidian, sandstone and jade;
  - the Dinosaur's hide: crimson, slate and purple;
  - the Airship's canvas: grey, dark red and black.
- Each ramp keeps the original shading: an entry's brightness relative to its group sets how dark or light the new colour is.

Claude's read, from still frames:
- **The team band swaps cleanly on all three units, black and white included.** The Megabeast's violet crystals stay violet, though the team ramp's two darkest entries are blue-violet.
- **The second material swaps cleanly too**, without touching the rest. On the Megabeast the tusks and legs change with the plates, since they're the same bone colour. The Airship's "grey" canvas comes out nearly white, because the canvas is already light and its highlights are pushed lighter.
- **To watch in motion:** in PixelLab's template walk, the Dinosaur's blue banner mostly goes dark in frames 2–4 (the team colour falls from about 4% of the unit to about 1%), so any team colour flickers with it. The Megabeast's and Airship's team share holds steady (9–10% and 15% of the unit).

Still untested: colours a player picks for parts that weren't made as one flat material, and the game's shared 256-colour palette with its reserved player band.

## Nano Banana masters

Nano Banana 2.1 made 3 standing masters per unit (P1), and 3 calibration images of the Dinosaur (P0). Pro made 2 Megabeast masters. They were extracted to native pixels with the soldier test's pipeline ([`masters.py`](masters.py), reusing `soldier/check.py`).

**Nano Banana doesn't follow the asked canvas size.** P1 asked for "about 80 pixels across on a 96×96 pixel canvas":

| Image | Measured pixel size (raw px) | Unit size (native px) | Used |
|---|---|---|---|
| `P1_megabeast_1` | 5.1 | 72×65 | **master** |
| `P1_megabeast_2` | 4.0 | 50×47 | |
| `P1_megabeast_3` | 4.0 | 248×234 | too big |
| `PRO_P1_megabeast_1` | 5.1 | 157×126 | too big |
| `PRO_P1_megabeast_2` | 5.7 | 162×145 | too big |
| `P1_dinosaur_1` | 10.2 | 97×79 | **master** (lost 1 px column) |
| `P1_dinosaur_2` | 3.3 | 139×104 | too big |
| `P1_dinosaur_3` | 7.9 | 127×111 | too big |
| `P1_airship_1` | 3.3 | 74×68 | **master** |
| `P1_airship_2` | 8.0 | 123×112 | too big |
| `P1_airship_3` | 3.8 | 103×101 | too big |

P0, text only, asked for a 128, 96 and 64 px canvas, and got units 192, 190 and 90 px across. The pixel sizes are what the run-gap estimator found; a few may be a harmonic of the true size.

Each master was quantized to 28 colours and placed on a 96×96 canvas with its feet 80% of the way down (the Airship centred): `work/masters/`. Claude's read: the larger masters (`P1_megabeast_3`, `P1_dinosaur_3`, Pro's) are more detailed, but they ignored the canvas, so the picks favour fit.

## PixelLab facings

- **L1, from text:** `create-character-v3` from the unit text, 96×96, high top-down view.
- **L2, from the master:** PixelLab's v3 model wants a south-facing reference, and the masters face lower right. So `generate-8-rotations-v3` turned each master from lower right into 8 views, and `create-character-v3` imported the 8 views as a character (every direction supplied, so the import generates nothing).

Claude's read ([`previews/*_facings.png`](previews/)):

| Unit | L1, from text | L2, from the master |
|---|---|---|
| Megabeast | A spider-like beetle with about ten legs; consistent turns | Matches the master; six legs; consistent turns |
| Dinosaur | A squat upright dinosaur in a big blue cloak (the text allows blue only on the banners), tail curled over its head | Matches the master; side views touch the 96 px canvas edges; "upper right" looks almost like "right" |
| Airship | A detailed airship, but its directions are shuffled: its "south-east" faces the viewer | Matches the master; turns are consistent |

So route C got the full animation set.

## PixelLab animations

[`run_pl.py`](run_pl.py) made, for route C, in all 8 directions:

| Animation | PixelLab mode | Frames | Text |
|---|---|---|---|
| `walk_v3` | v3, from text | 8 | the plan's motion for the unit |
| `walk_pmm` | PixMiniMax: its own "walking" template (Megabeast, Dinosaur); from the plan's text (Airship) | 8 | template, or the plan's motion |
| `attack` | v3, from text | 4 | the plan's attack |
| `death` | v3, from text | 6 | the plan's death |

Route B got one `walk_v3` facing lower right per unit. PixelLab chose a square canvas per direction, the same for every animation: 96–108 px for the Megabeast, 124–136 px for the Dinosaur and 104–120 px for the Airship (128–132 px for route B's walks).

### Checks

[`check.py`](check.py) measures every animation and direction. The numbers only flag; they don't pass anything. What it measures:
- **1 Layout:** the unit touching the canvas edge, or a repeated pose.
- **3 Scale:** opaque area against that direction's facing sprite, 0.85–1.15 (the plan's ±3 px of height doesn't work when tails swing).
- **4 Anchor:** the median x of the body, ±1.5 px across a walk. The lowest opaque row is reported but not checked: in this view a foot stepping toward the camera is lower on screen.
- **6 Team:** the team-blue pixel count against the facing sprite, 0.8–1.2.
- **7 Identity:** silhouette overlap between consecutive frames, at least 0.8.
- **11 Loop:** the change from the last frame to the first, at most 1.5× the mean change between frames.
- Checks 8, 9 and 10 are by eye: facing, perspective, and a believable gait.

How many directions each check flags, out of 8 (route C):

| Unit | Animation | 1 | 3 | 4 | 6 | 7 | 11 |
|---|---|---|---|---|---|---|---|
| Megabeast | walk v3 | 0 | 0 | 3 | 0 | 0 | 0 |
| Megabeast | walk template | 0 | 0 | 7 | 0 | 4 | 0 |
| Megabeast | attack | 0 | 0 | | 1 | | |
| Megabeast | death | 0 | | | | | |
| Dinosaur | walk v3 | 0 | 0 | 7 | 6 | 6 | 0 |
| Dinosaur | walk template | 2 | 0 | 8 | 8 | 8 | 0 |
| Dinosaur | attack | 0 | 4 | | 1 | | |
| Dinosaur | death | 0 | | | | | |
| Airship | fly v3 | 0 | 0 | 1 | 0 | 0 | 1 |
| Airship | fly PixMiniMax | 0 | 0 | 1 | 0 | 0 | 7 |
| Airship | attack | 1 | 1 | | 0 | | |
| Airship | death | 0 | | | | | |

**The checks still can't stand in for Henry's eye.** The Dinosaur's template walk is the most flagged animation here, and it's the one Henry called "very usable". Its flags come from a big body rocking as it walks (anchor, identity) and its banner swinging out of view (team). Two flags look real:
- **The Airship's PixMiniMax flight doesn't loop:** its last frame is up to 4.5× further from the first than a normal step.
- **The Dinosaur's template walk touches the canvas edge** in 2 directions.

The full table, every animation and direction, rerolls included:

| Unit | Route | Animation | Dir | Frames | Area vs rotation (min, max) | Lowest-row drift px | Centre drift px | Team share vs rotation | Min IoU | Loop ratio | Flagged |
|---|---|---|---|---|---|---|---|---|---|---|---|
| megabeast | C | attack | E | 4 | [0.98, 1.0] | 2 | 1.0 | [0.88, 1.03] | 0.88 | 1.05 | none |
| megabeast | C | attack | N | 4 | [0.9, 1.02] | 5 | 1.0 | [0.84, 0.97] | 0.82 | 1.09 | none |
| megabeast | C | attack | NE | 4 | [1.0, 1.02] | 2 | 1.0 | [0.99, 1.05] | 0.88 | 1.08 | none |
| megabeast | C | attack | NW | 4 | [1.01, 1.03] | 2 | 2.0 | [0.99, 1.07] | 0.86 | 1.15 | none |
| megabeast | C | attack | S | 4 | [0.95, 0.99] | 4 | 0.0 | [1.01, 1.05] | 0.87 | 0.99 | none |
| megabeast | C | attack | SE | 4 | [1.0, 1.02] | 5 | 2.0 | [0.99, 1.07] | 0.87 | 1.23 | none |
| megabeast | C | attack | SW | 4 | [1.0, 1.01] | 4 | 1.0 | [1.0, 1.05] | 0.91 | 1.32 | none |
| megabeast | C | attack | W | 4 | [0.99, 1.0] | 6 | 1.0 | [0.99, 1.21] | 0.81 | 1.08 | 6 team |
| megabeast | C | attack_r2_pmm | E | 8 | [1.0, 1.17] | 4 | 18.0 | [0.9, 0.99] | 0.46 | 0.78 | 1 layout, 3 scale |
| megabeast | C | attack_r2_pmm | N | 8 | [0.92, 1.12] | 3 | 3.0 | [0.56, 0.96] | 0.81 | 1.04 | 6 team |
| megabeast | C | attack_r2_pmm | NE | 8 | [1.0, 1.04] | 0 | 8.0 | [0.78, 1.03] | 0.62 | 1.18 | 6 team |
| megabeast | C | attack_r2_pmm | NW | 8 | [0.81, 1.03] | 2 | 6.0 | [0.65, 1.01] | 0.56 | 0.93 | 3 scale, 6 team |
| megabeast | C | attack_r2_pmm | S | 8 | [0.97, 1.05] | 14 | 2.0 | [0.76, 1.16] | 0.59 | 1.14 | 6 team |
| megabeast | C | attack_r2_pmm | SE | 8 | [0.94, 1.02] | 0 | 8.0 | [0.85, 0.96] | 0.6 | 0.96 | none |
| megabeast | C | attack_r2_pmm | SW | 8 | [0.91, 1.01] | 0 | 5.0 | [0.88, 0.99] | 0.74 | 1.15 | none |
| megabeast | C | attack_r2_pmm | W | 8 | [0.88, 1.16] | 1 | 16.0 | [0.77, 0.98] | 0.41 | 1.04 | 3 scale, 6 team |
| megabeast | C | attack_r2_v3 | E | 8 | [0.98, 1.01] | 0 | 1.0 | [0.98, 1.03] | 0.84 | 0.92 | none |
| megabeast | C | attack_r2_v3 | N | 8 | [0.95, 1.0] | 5 | 4.0 | [0.96, 1.08] | 0.76 | 0.97 | none |
| megabeast | C | attack_r2_v3 | NE | 8 | [0.99, 1.05] | 9 | 1.0 | [0.94, 1.0] | 0.77 | 1.04 | none |
| megabeast | C | attack_r2_v3 | NW | 8 | [0.97, 1.08] | 5 | 2.0 | [0.92, 1.01] | 0.78 | 1.02 | none |
| megabeast | C | attack_r2_v3 | S | 8 | [0.95, 1.01] | 13 | 1.0 | [0.85, 1.29] | 0.8 | 0.81 | 6 team |
| megabeast | C | attack_r2_v3 | SE | 8 | [0.96, 1.02] | 9 | 5.0 | [0.91, 1.23] | 0.74 | 0.86 | 6 team |
| megabeast | C | attack_r2_v3 | SW | 8 | [0.94, 1.01] | 8 | 3.0 | [0.91, 1.06] | 0.78 | 0.98 | none |
| megabeast | C | attack_r2_v3 | W | 8 | [0.97, 1.01] | 6 | 3.0 | [0.95, 0.99] | 0.8 | 0.72 | none |
| megabeast | C | death | E | 6 | [0.94, 1.04] | 4 | 3.0 | [0.8, 1.1] | 0.83 | 1.27 | none |
| megabeast | C | death | N | 6 | [1.04, 1.14] | 2 | 2.0 | [0.38, 1.17] | 0.63 | 1.35 | none |
| megabeast | C | death | NE | 6 | [1.01, 1.14] | 5 | 2.0 | [0.89, 1.03] | 0.8 | 1.75 | none |
| megabeast | C | death | NW | 6 | [1.0, 1.01] | 0 | 2.0 | [0.86, 0.92] | 0.92 | 1.14 | none |
| megabeast | C | death | S | 6 | [0.92, 1.07] | 12 | 0.0 | [0.22, 1.76] | 0.64 | 1.69 | none |
| megabeast | C | death | SE | 6 | [1.0, 1.18] | 7 | 2.0 | [0.64, 1.34] | 0.74 | 1.06 | none |
| megabeast | C | death | SW | 6 | [0.95, 1.07] | 10 | 2.0 | [0.86, 1.06] | 0.74 | 1.36 | none |
| megabeast | C | death | W | 6 | [0.94, 1.04] | 0 | 2.0 | [0.58, 1.02] | 0.84 | 1.6 | none |
| megabeast | C | walk_pmm | E | 8 | [0.96, 1.0] | 4 | 4.0 | [0.98, 1.0] | 0.79 | 0.97 | 4 anchor, 7 identity |
| megabeast | C | walk_pmm | N | 8 | [0.93, 1.01] | 3 | 6.0 | [0.94, 1.0] | 0.73 | 0.92 | 4 anchor, 7 identity |
| megabeast | C | walk_pmm | NE | 8 | [0.96, 1.03] | 7 | 2.0 | [0.98, 1.0] | 0.77 | 0.98 | 4 anchor, 7 identity |
| megabeast | C | walk_pmm | NW | 8 | [0.89, 1.0] | 4 | 2.5 | [1.0, 1.0] | 0.78 | 1.19 | 4 anchor, 7 identity |
| megabeast | C | walk_pmm | S | 8 | [0.96, 1.01] | 5 | 1.0 | [0.95, 1.0] | 0.83 | 1.01 | none |
| megabeast | C | walk_pmm | SE | 8 | [0.9, 1.0] | 8 | 4.0 | [0.92, 1.0] | 0.84 | 1.21 | 4 anchor |
| megabeast | C | walk_pmm | SW | 8 | [0.94, 1.0] | 0 | 6.0 | [0.95, 1.0] | 0.86 | 0.91 | 4 anchor |
| megabeast | C | walk_pmm | W | 8 | [0.97, 1.0] | 6 | 3.0 | [0.96, 1.01] | 0.83 | 1.03 | 4 anchor |
| megabeast | C | walk_pmm_r2 | NW | 8 | [0.92, 1.0] | 4 | 3.5 | [0.98, 1.0] | 0.79 | 1.0 | 4 anchor, 7 identity |
| megabeast | C | walk_pmm_r2 | SW | 8 | [0.96, 1.0] | 6 | 2.0 | [0.99, 1.0] | 0.86 | 1.25 | 4 anchor |
| megabeast | C | walk_pmm_r3 | NW | 8 | [0.94, 1.0] | 3 | 4.5 | [0.97, 1.0] | 0.77 | 0.88 | 4 anchor, 7 identity |
| megabeast | C | walk_pmm_r3 | SW | 8 | [0.96, 1.0] | 6 | 1.0 | [0.98, 1.0] | 0.88 | 1.12 | none |
| megabeast | C | walk_v3 | E | 8 | [0.98, 1.0] | 2 | 2.0 | [0.96, 1.01] | 0.87 | 1.24 | 4 anchor |
| megabeast | C | walk_v3 | N | 8 | [0.97, 1.05] | 4 | 1.0 | [0.99, 1.01] | 0.83 | 1.23 | none |
| megabeast | C | walk_v3 | NE | 8 | [1.0, 1.04] | 5 | 1.0 | [0.98, 1.05] | 0.86 | 1.12 | none |
| megabeast | C | walk_v3 | NW | 8 | [0.97, 1.0] | 4 | 1.0 | [0.99, 0.99] | 0.85 | 1.24 | none |
| megabeast | C | walk_v3 | S | 8 | [0.92, 0.99] | 4 | 0.0 | [1.0, 1.06] | 0.84 | 0.67 | none |
| megabeast | C | walk_v3 | SE | 8 | [0.94, 1.0] | 4 | 1.0 | [0.93, 1.03] | 0.83 | 1.33 | none |
| megabeast | C | walk_v3 | SW | 8 | [0.95, 1.0] | 7 | 3.0 | [1.01, 1.05] | 0.87 | 1.01 | 4 anchor |
| megabeast | C | walk_v3 | W | 8 | [1.0, 1.03] | 4 | 2.0 | [0.97, 1.04] | 0.85 | 1.37 | 4 anchor |
| megabeast | B | walk_v3 | SE | 8 | [0.97, 1.01] | 3 | 3.0 | [0.92, 1.04] | 0.81 | 1.08 | 4 anchor |
| dinosaur | C | attack | E | 4 | [0.99, 1.13] | 0 | 4.0 | [0.85, 1.16] | 0.86 | 1.55 | none |
| dinosaur | C | attack | N | 4 | [1.01, 1.29] | 6 | 5.0 | [0.67, 1.27] | 0.79 | 1.18 | 3 scale, 6 team |
| dinosaur | C | attack | NE | 4 | [1.0, 1.1] | 1 | 3.0 | [0.98, 1.02] | 0.91 | 1.61 | none |
| dinosaur | C | attack | NW | 4 | [1.03, 1.29] | 3 | 2.0 | [1.01, 1.07] | 0.82 | 1.25 | 3 scale |
| dinosaur | C | attack | S | 4 | [1.0, 1.18] | 11 | 6.0 | [0.9, 1.13] | 0.82 | 1.09 | 3 scale |
| dinosaur | C | attack | SE | 4 | [1.01, 1.26] | 17 | 7.0 | [1.0, 1.01] | 0.84 | 1.51 | 3 scale |
| dinosaur | C | attack | SW | 4 | [0.99, 1.04] | 0 | 2.0 | [1.0, 1.02] | 0.9 | 0.47 | none |
| dinosaur | C | attack | W | 4 | [0.99, 1.05] | 0 | 2.0 | [0.98, 0.98] | 0.91 | 1.97 | none |
| dinosaur | C | attack_r2_pmm | E | 8 | [0.97, 1.13] | 0 | 6.0 | [0.59, 0.98] | 0.69 | 0.94 | 1 layout, 6 team |
| dinosaur | C | attack_r2_pmm | N | 8 | [1.0, 1.15] | 5 | 10.0 | [0.0, 1.0] | 0.67 | 1.11 | 6 team |
| dinosaur | C | attack_r2_pmm | NE | 8 | [0.96, 1.12] | 0 | 9.0 | [0.0, 1.13] | 0.54 | 1.04 | 1 layout, 6 team |
| dinosaur | C | attack_r2_pmm | NW | 8 | [0.98, 1.13] | 13 | 13.5 | [0.47, 1.18] | 0.48 | 0.95 | 6 team |
| dinosaur | C | attack_r2_pmm | S | 8 | [0.99, 1.15] | 32 | 5.0 | [0.97, 1.06] | 0.7 | 1.28 | none |
| dinosaur | C | attack_r2_pmm | SE | 8 | [0.98, 1.07] | 26 | 12.0 | [0.8, 1.04] | 0.55 | 1.08 | 1 layout |
| dinosaur | C | attack_r2_pmm | SW | 8 | [1.05, 1.1] | 0 | 9.0 | [0.73, 1.0] | 0.7 | 1.33 | 1 layout, 6 team |
| dinosaur | C | attack_r2_pmm | W | 8 | [1.09, 1.29] | 9 | 4.0 | [0.68, 1.18] | 0.5 | 1.18 | 1 layout, 3 scale, 6 team |
| dinosaur | C | attack_r2_v3 | E | 8 | [0.99, 1.04] | 0 | 3.0 | [0.92, 1.03] | 0.84 | 1.35 | none |
| dinosaur | C | attack_r2_v3 | N | 8 | [0.99, 1.1] | 8 | 2.0 | [0.94, 1.94] | 0.81 | 0.67 | 6 team |
| dinosaur | C | attack_r2_v3 | NE | 8 | [0.98, 1.02] | 0 | 2.0 | [0.51, 0.99] | 0.81 | 1.01 | 6 team |
| dinosaur | C | attack_r2_v3 | NW | 8 | [0.97, 1.08] | 2 | 3.0 | [0.69, 1.0] | 0.83 | 0.34 | 6 team |
| dinosaur | C | attack_r2_v3 | S | 8 | [0.99, 1.24] | 18 | 7.0 | [0.88, 1.25] | 0.69 | 1.14 | 3 scale, 6 team |
| dinosaur | C | attack_r2_v3 | SE | 8 | [1.02, 1.26] | 7 | 8.0 | [0.96, 1.04] | 0.73 | 1.31 | 3 scale |
| dinosaur | C | attack_r2_v3 | SW | 8 | [0.97, 1.02] | 0 | 2.0 | [0.08, 1.01] | 0.84 | 1.09 | 6 team |
| dinosaur | C | attack_r2_v3 | W | 8 | [0.99, 1.02] | 0 | 1.0 | [0.73, 0.87] | 0.86 | 0.64 | 6 team |
| dinosaur | C | death | E | 6 | [0.95, 1.06] | 5 | 6.0 | [1.05, 1.76] | 0.53 | 1.16 | none |
| dinosaur | C | death | N | 6 | [0.88, 1.01] | 4 | 6.0 | [0.73, 1.0] | 0.34 | 1.17 | none |
| dinosaur | C | death | NE | 6 | [0.87, 1.04] | 3 | 5.0 | [1.0, 1.52] | 0.4 | 1.19 | none |
| dinosaur | C | death | NW | 6 | [0.96, 1.02] | 7 | 4.0 | [0.38, 0.9] | 0.59 | 1.16 | none |
| dinosaur | C | death | S | 6 | [1.02, 1.08] | 17 | 5.0 | [0.56, 1.27] | 0.55 | 1.09 | none |
| dinosaur | C | death | SE | 6 | [0.95, 1.17] | 15 | 4.0 | [0.62, 2.16] | 0.5 | 1.11 | none |
| dinosaur | C | death | SW | 6 | [0.96, 1.08] | 4 | 6.0 | [0.99, 1.09] | 0.63 | 1.15 | none |
| dinosaur | C | death | W | 6 | [0.97, 1.01] | 2 | 3.0 | [0.95, 1.29] | 0.52 | 1.14 | none |
| dinosaur | C | death_r2_pmm | E | 8 | [1.03, 1.13] | 21 | 10.0 | [0.38, 1.57] | 0.18 | 1.28 | 1 layout |
| dinosaur | C | death_r2_pmm | N | 8 | [0.92, 1.03] | 16 | 8.0 | [0.71, 1.27] | 0.45 | 1.47 | none |
| dinosaur | C | death_r2_pmm | NE | 8 | [1.0, 1.08] | 13 | 17.0 | [0.07, 1.17] | 0.38 | 1.36 | 1 layout |
| dinosaur | C | death_r2_pmm | NW | 8 | [0.9, 1.09] | 20 | 10.0 | [0.36, 1.6] | 0.49 | 1.13 | none |
| dinosaur | C | death_r2_pmm | S | 8 | [1.02, 1.09] | 20 | 4.0 | [0.7, 0.97] | 0.18 | 1.16 | none |
| dinosaur | C | death_r2_pmm | SE | 8 | [1.01, 1.23] | 22 | 14.0 | [0.39, 1.21] | 0.33 | 1.16 | 1 layout |
| dinosaur | C | death_r2_pmm | SW | 8 | [0.99, 1.15] | 24 | 10.0 | [0.91, 1.18] | 0.21 | 1.11 | 1 layout |
| dinosaur | C | death_r2_pmm | W | 8 | [0.95, 1.1] | 9 | 10.0 | [0.52, 1.01] | 0.26 | 1.13 | 1 layout |
| dinosaur | C | death_r2_v3 | E | 8 | [0.98, 1.16] | 1 | 4.0 | [0.06, 1.74] | 0.54 | 1.25 | none |
| dinosaur | C | death_r2_v3 | N | 8 | [0.92, 1.06] | 7 | 4.0 | [0.96, 1.25] | 0.45 | 1.24 | none |
| dinosaur | C | death_r2_v3 | NE | 8 | [0.99, 1.13] | 8 | 4.0 | [0.95, 1.26] | 0.55 | 1.22 | none |
| dinosaur | C | death_r2_v3 | NW | 8 | [0.97, 1.03] | 6 | 4.0 | [1.03, 1.31] | 0.63 | 1.42 | none |
| dinosaur | C | death_r2_v3 | S | 8 | [1.01, 1.14] | 29 | 2.0 | [1.22, 2.63] | 0.49 | 1.15 | none |
| dinosaur | C | death_r2_v3 | SE | 8 | [0.99, 1.1] | 23 | 2.0 | [0.48, 1.41] | 0.63 | 1.3 | none |
| dinosaur | C | death_r2_v3 | SW | 8 | [0.94, 1.17] | 18 | 5.0 | [0.44, 1.3] | 0.58 | 1.25 | none |
| dinosaur | C | death_r2_v3 | W | 8 | [1.0, 1.08] | 6 | 2.0 | [0.99, 1.36] | 0.54 | 1.28 | none |
| dinosaur | C | walk_pmm | E | 8 | [1.06, 1.15] | 10 | 3.0 | [0.2, 1.14] | 0.69 | 1.2 | 6 team, 4 anchor, 7 identity |
| dinosaur | C | walk_pmm | N | 8 | [0.95, 1.04] | 7 | 3.0 | [0.56, 1.15] | 0.77 | 1.09 | 6 team, 4 anchor, 7 identity |
| dinosaur | C | walk_pmm | NE | 8 | [0.99, 1.04] | 5 | 3.0 | [0.3, 1.21] | 0.75 | 1.06 | 6 team, 4 anchor, 7 identity |
| dinosaur | C | walk_pmm | NW | 8 | [0.94, 0.98] | 9 | 4.0 | [0.49, 1.35] | 0.76 | 1.06 | 6 team, 4 anchor, 7 identity |
| dinosaur | C | walk_pmm | S | 8 | [0.9, 1.01] | 11 | 2.0 | [0.65, 1.15] | 0.77 | 1.0 | 6 team, 4 anchor, 7 identity |
| dinosaur | C | walk_pmm | SE | 8 | [0.87, 0.98] | 18 | 2.0 | [0.16, 0.82] | 0.73 | 1.06 | 6 team, 4 anchor, 7 identity |
| dinosaur | C | walk_pmm | SW | 8 | [0.99, 1.09] | 9 | 2.0 | [0.66, 1.06] | 0.71 | 1.2 | 1 layout, 6 team, 4 anchor, 7 identity |
| dinosaur | C | walk_pmm | W | 8 | [1.03, 1.11] | 6 | 3.0 | [0.68, 1.24] | 0.72 | 1.09 | 1 layout, 6 team, 4 anchor, 7 identity |
| dinosaur | C | walk_v3 | E | 8 | [0.96, 1.07] | 3 | 2.0 | [0.62, 1.14] | 0.74 | 1.09 | 6 team, 4 anchor, 7 identity |
| dinosaur | C | walk_v3 | N | 8 | [0.96, 1.05] | 7 | 1.0 | [0.92, 1.23] | 0.78 | 1.2 | 6 team, 7 identity |
| dinosaur | C | walk_v3 | NE | 8 | [0.97, 1.03] | 5 | 4.0 | [0.43, 1.29] | 0.77 | 1.2 | 6 team, 4 anchor, 7 identity |
| dinosaur | C | walk_v3 | NW | 8 | [1.0, 1.07] | 4 | 2.0 | [1.04, 1.33] | 0.83 | 1.1 | 6 team, 4 anchor |
| dinosaur | C | walk_v3 | S | 8 | [0.94, 1.03] | 15 | 4.0 | [0.81, 1.0] | 0.69 | 1.12 | 4 anchor, 7 identity |
| dinosaur | C | walk_v3 | SE | 8 | [0.92, 1.0] | 16 | 3.0 | [0.47, 1.03] | 0.75 | 0.9 | 6 team, 4 anchor, 7 identity |
| dinosaur | C | walk_v3 | SW | 8 | [0.95, 1.02] | 6 | 2.0 | [0.91, 1.15] | 0.79 | 1.12 | 4 anchor, 7 identity |
| dinosaur | C | walk_v3 | W | 8 | [0.97, 1.03] | 5 | 3.0 | [0.6, 1.27] | 0.81 | 1.2 | 6 team, 4 anchor |
| dinosaur | B | walk_v3 | SE | 8 | [0.96, 1.0] | 8 | 4.0 | [0.99, 1.05] | 0.77 | 1.03 | 4 anchor, 7 identity |
| airship | C | attack | E | 4 | [0.99, 1.08] | 0 | 3.0 | [1.0, 1.0] | 0.8 | 1.13 | none |
| airship | C | attack | N | 4 | [0.94, 1.04] | 11 | 1.0 | [0.91, 0.96] | 0.8 | 1.14 | none |
| airship | C | attack | NE | 4 | [1.0, 1.04] | 0 | 2.0 | [1.01, 1.03] | 0.86 | 1.05 | none |
| airship | C | attack | NW | 4 | [1.0, 1.12] | 4 | 2.0 | [1.03, 1.06] | 0.8 | 1.23 | none |
| airship | C | attack | S | 4 | [1.01, 1.22] | 7 | 0.0 | [0.96, 1.01] | 0.78 | 1.05 | 3 scale |
| airship | C | attack | SE | 4 | [0.99, 1.09] | 1 | 2.0 | [0.99, 1.03] | 0.85 | 0.8 | none |
| airship | C | attack | SW | 4 | [0.99, 1.09] | 0 | 0.0 | [0.98, 1.04] | 0.85 | 0.92 | none |
| airship | C | attack | W | 4 | [0.99, 1.09] | 0 | 2.0 | [0.96, 1.04] | 0.85 | 0.95 | 1 layout |
| airship | C | attack_r2_pmm | E | 8 | [1.0, 1.11] | 1 | 3.0 | [0.99, 1.0] | 0.82 | 0.42 | none |
| airship | C | attack_r2_pmm | N | 8 | [1.0, 1.12] | 8 | 5.0 | [1.0, 1.01] | 0.77 | 1.77 | none |
| airship | C | attack_r2_pmm | NE | 8 | [1.0, 1.08] | 2 | 4.0 | [0.87, 1.01] | 0.82 | 0.11 | none |
| airship | C | attack_r2_pmm | NW | 8 | [0.99, 1.1] | 2 | 5.0 | [0.99, 0.99] | 0.83 | 0.24 | none |
| airship | C | attack_r2_pmm | S | 8 | [0.99, 1.14] | 16 | 5.0 | [0.99, 1.01] | 0.77 | 0.24 | none |
| airship | C | attack_r2_pmm | SE | 8 | [1.0, 1.09] | 9 | 1.0 | [1.0, 1.0] | 0.82 | 0.52 | none |
| airship | C | attack_r2_pmm | SW | 8 | [0.99, 1.07] | 6 | 4.0 | [0.99, 1.0] | 0.85 | 0.27 | none |
| airship | C | attack_r2_pmm | W | 8 | [1.01, 1.11] | 2 | 3.0 | [1.0, 1.0] | 0.81 | 1.46 | none |
| airship | C | attack_r2_v3 | E | 8 | [0.99, 1.13] | 5 | 3.0 | [0.99, 0.99] | 0.75 | 0.35 | none |
| airship | C | attack_r2_v3 | N | 8 | [1.0, 1.17] | 4 | 2.0 | [0.95, 1.11] | 0.84 | 1.65 | 3 scale |
| airship | C | attack_r2_v3 | NE | 8 | [0.97, 1.15] | 3 | 3.0 | [0.97, 1.03] | 0.86 | 1.21 | none |
| airship | C | attack_r2_v3 | NW | 8 | [0.99, 1.13] | 3 | 5.0 | [1.0, 1.01] | 0.81 | 1.69 | none |
| airship | C | attack_r2_v3 | S | 8 | [0.98, 1.05] | 13 | 0.0 | [0.99, 1.08] | 0.86 | 1.22 | none |
| airship | C | attack_r2_v3 | SE | 8 | [1.0, 1.04] | 5 | 2.0 | [1.0, 1.01] | 0.87 | 1.38 | none |
| airship | C | attack_r2_v3 | SW | 8 | [0.99, 1.02] | 7 | 3.0 | [0.99, 1.04] | 0.81 | 1.22 | none |
| airship | C | attack_r2_v3 | W | 8 | [0.99, 1.11] | 7 | 4.0 | [0.96, 1.0] | 0.75 | 1.1 | none |
| airship | C | death | E | 6 | [0.52, 1.15] | 2 | 4.0 | [0.0, 0.95] | 0.32 | 1.13 | none |
| airship | C | death | N | 6 | [0.83, 1.42] | 6 | 6.0 | [0.0, 0.87] | 0.31 | 1.1 | none |
| airship | C | death | NE | 6 | [0.53, 1.17] | 3 | 4.0 | [0.0, 1.13] | 0.53 | 1.25 | none |
| airship | C | death | NW | 6 | [0.87, 1.23] | 10 | 4.0 | [0.0, 0.91] | 0.56 | 1.15 | none |
| airship | C | death | S | 6 | [0.8, 1.55] | 2 | 1.0 | [0.0, 1.22] | 0.4 | 1.06 | none |
| airship | C | death | SE | 6 | [0.84, 1.21] | 2 | 7.0 | [0.0, 0.0] | 0.67 | 1.3 | none |
| airship | C | death | SW | 6 | [0.35, 1.23] | 6 | 9.0 | [0.0, 0.52] | 0.46 | 1.23 | none |
| airship | C | death | W | 6 | [0.47, 1.17] | 0 | 5.0 | [0.0, 1.02] | 0.48 | 1.0 | none |
| airship | C | death_r2_pmm | E | 8 | [0.77, 1.08] | 10 | 11.0 | [0.17, 1.0] | 0.55 | 1.36 | none |
| airship | C | death_r2_pmm | N | 8 | [0.89, 1.34] | 12 | 5.0 | [0.48, 1.02] | 0.45 | 1.21 | none |
| airship | C | death_r2_pmm | NE | 8 | [0.29, 1.07] | 8 | 5.0 | [0.0, 0.9] | 0.29 | 1.22 | none |
| airship | C | death_r2_pmm | NW | 8 | [0.99, 1.22] | 17 | 2.0 | [0.37, 1.01] | 0.52 | 1.39 | none |
| airship | C | death_r2_pmm | S | 8 | [0.61, 1.3] | 5 | 1.0 | [0.4, 1.12] | 0.44 | 1.3 | none |
| airship | C | death_r2_pmm | SE | 8 | [0.63, 1.12] | 8 | 6.0 | [0.25, 1.0] | 0.42 | 1.41 | none |
| airship | C | death_r2_pmm | SW | 8 | [0.99, 1.13] | 12 | 2.0 | [0.28, 1.01] | 0.6 | 1.39 | none |
| airship | C | death_r2_pmm | W | 8 | [0.48, 1.05] | 8 | 2.0 | [0.07, 1.0] | 0.34 | 1.37 | none |
| airship | C | death_r2_v3 | E | 8 | [0.79, 1.1] | 13 | 2.0 | [0.0, 1.4] | 0.24 | 1.1 | none |
| airship | C | death_r2_v3 | N | 8 | [0.49, 1.34] | 15 | 2.0 | [0.0, 0.96] | 0.24 | 1.13 | none |
| airship | C | death_r2_v3 | NE | 8 | [0.81, 1.09] | 4 | 2.0 | [0.03, 0.9] | 0.39 | 1.17 | none |
| airship | C | death_r2_v3 | NW | 8 | [1.02, 1.17] | 5 | 5.0 | [0.2, 1.11] | 0.74 | 1.25 | none |
| airship | C | death_r2_v3 | S | 8 | [0.99, 1.44] | 5 | 4.0 | [0.29, 1.34] | 0.59 | 1.17 | none |
| airship | C | death_r2_v3 | SE | 8 | [0.57, 1.17] | 2 | 8.0 | [0.0, 0.73] | 0.4 | 1.28 | none |
| airship | C | death_r2_v3 | SW | 8 | [1.02, 1.3] | 5 | 3.0 | [0.0, 0.99] | 0.78 | 1.27 | none |
| airship | C | death_r2_v3 | W | 8 | [0.8, 1.25] | 7 | 6.0 | [0.0, 2.12] | 0.39 | 1.13 | none |
| airship | C | walk_pmm | E | 8 | [0.99, 1.01] | 2 | 1.0 | [1.0, 1.0] | 0.87 | 3.4 | 11 loop |
| airship | C | walk_pmm | N | 8 | [0.99, 1.0] | 2 | 2.0 | [0.99, 1.0] | 0.89 | 1.59 | 4 anchor, 11 loop |
| airship | C | walk_pmm | NE | 8 | [0.99, 1.0] | 1 | 1.0 | [1.0, 1.01] | 0.88 | 1.71 | 11 loop |
| airship | C | walk_pmm | NW | 8 | [0.99, 1.01] | 2 | 1.0 | [0.99, 1.0] | 0.88 | 2.41 | 11 loop |
| airship | C | walk_pmm | S | 8 | [1.0, 1.03] | 0 | 0.0 | [0.99, 1.0] | 0.9 | 0.17 | none |
| airship | C | walk_pmm | SE | 8 | [1.0, 1.0] | 1 | 0.0 | [1.0, 1.0] | 0.87 | 3.88 | 11 loop |
| airship | C | walk_pmm | SW | 8 | [0.99, 1.0] | 1 | 0.0 | [1.0, 1.0] | 0.9 | 4.48 | 11 loop |
| airship | C | walk_pmm | W | 8 | [1.0, 1.01] | 3 | 0.0 | [1.0, 1.0] | 0.87 | 2.76 | 11 loop |
| airship | C | walk_v3 | E | 8 | [0.97, 1.05] | 0 | 2.0 | [1.0, 1.0] | 0.83 | 0.9 | 4 anchor |
| airship | C | walk_v3 | N | 8 | [0.98, 1.01] | 0 | 0.0 | [0.87, 0.92] | 0.92 | 1.22 | none |
| airship | C | walk_v3 | NE | 8 | [1.0, 1.02] | 2 | 0.0 | [0.99, 1.02] | 0.86 | 1.87 | 11 loop |
| airship | C | walk_v3 | NW | 8 | [0.99, 1.0] | 4 | 0.0 | [1.01, 1.04] | 0.89 | 1.1 | none |
| airship | C | walk_v3 | S | 8 | [0.99, 1.01] | 1 | 0.0 | [0.91, 0.95] | 0.9 | 0.75 | none |
| airship | C | walk_v3 | SE | 8 | [1.0, 1.02] | 1 | 1.0 | [1.01, 1.06] | 0.88 | 1.44 | none |
| airship | C | walk_v3 | SW | 8 | [1.0, 1.01] | 2 | 1.0 | [0.99, 1.02] | 0.89 | 1.15 | none |
| airship | C | walk_v3 | W | 8 | [1.0, 1.02] | 5 | 0.0 | [0.96, 1.03] | 0.81 | 0.51 | none |
| airship | B | walk_v3 | SE | 8 | [0.98, 1.03] | 3 | 1.0 | [0.96, 1.07] | 0.83 | 1.29 | none |

## Spending

- **Nano Banana:** 14 calls: P0 ×3, P1 ×9 and Pro P1 ×2, about $0.63 (2.1 at about $0.03 an image, Pro at about $0.134).
- **PixelLab:** the account's subscription had expired, so the first runs were paid from its USD credits: $6.17 at the start, at about $0.008 a generation. **They used $1.12, about 139 generations.** Henry then took Tier 1 (2,000 generations a month), and the rerolls used 136 of those. **In all, about 275 of the plan's 300 generations.** $5.05 of credits and 1,864 subscription generations are left.
  - Facings: about $0.02–0.03 per unit and route.
  - Animations: about $0.009–0.012 per direction, so about $0.07–0.10 for one animation in 8 directions.
  - **One unit's full route-C set** (8 facings, two walks, attack, death, all 8 directions) cost about $0.35.
  - On the subscription: 1 generation per direction for PixMiniMax, 2–3 for v3 at 8 frames.

## What didn't work as written

1. **No `gemini-api` CLI.** As in the soldier test, [`gen.py`](gen.py) calls the Gemini REST API directly.
2. **PixelLab's subscription had expired,** so its generations came from USD credits, until Henry took Tier 1 before the rerolls. The budget guard ([`pl.py`](pl.py)) counts both: credits spent at $0.008 a generation, plus subscription generations.
3. **Nano Banana ignored the 96×96 canvas** in most masters, so masters were picked partly by fit. The Dinosaur's master lost one column of its tail tip.
4. **PixelLab's character tool wants a south-facing reference,** and the plan's masters face lower right. L2 therefore rotates first, then imports the 8 views.
5. **No skeleton animation.** The Dinosaur uses the `mannequin` (two-legged) body; the Megabeast and Airship use `custom`, which has no skeleton. All animations use v3 or PixMiniMax.
6. **PixelLab accepts only as many directions per request as the account has free job slots.** The runner resubmits until every direction is in.
7. **The Airship's PixMiniMax flight** was stored with its starting pose as frame 1 of 9. `check.py` drops it, so the loop is the 8 generated frames.
8. **No realignment** (the plan's step 4.2). PixelLab keeps each animation on one canvas, and snapping the lowest row would erase the Airship's bob and the deaths' falls. Drift is reported instead.
9. **Checks 1–2 mostly don't apply:** PixelLab delivers separate frames at native pixels, so there is no grid to recover and no sheet layout. Check 3 uses area, not height (tails swing). Check 4 uses the body's centre, not the lowest row.
10. **The palette:** PixelLab delivered 1,242–1,980 colours per unit, counting effects such as fire, smoke and sparks. `sprites/` are mapped to the plan's 24 colours plus the team ramp; `sheets/` and `previews/` show what was delivered. The mean mapping error is about 4–9 RGB levels, and up to 23 for the Airship's fiery death.
11. **Contact sheets are at ×2,** not the plan's ×4, since PixelLab's animation canvases are up to 136 px. Previews are at ×3.
12. **Route B got only one walk per unit,** not the full set. L3–L5 animate "the better of L1 and L2", and that was L2 for every unit.

## Files

- **Scripts:**
  - [`run_nb.py`](run_nb.py), [`gen.py`](gen.py), [`make_templates.py`](make_templates.py): the Nano Banana calls.
  - [`masters.py`](masters.py): extracts the masters (uses `soldier/check.py`).
  - [`pl.py`](pl.py): a small PixelLab REST client with the budget guard. It reads `PIXELLAB_API_KEY` from the environment and never prints it.
  - [`run_pl.py`](run_pl.py): PixelLab facings and animations: `master`, `l1`, `l2`, `animate`, `batch` and `reroll`.
  - [`check.py`](check.py): sprites, checks, sheets and previews, including the reroll comparisons.
  - [`recolour.py`](recolour.py): the custom recolouring test.
  - [`make_facings.py`](make_facings.py), [`make_walk_gif.py`](make_walk_gif.py): the facings sheets and the gate GIF.
- **`sprites/`:** one indexed PNG strip per facing and per animation and direction, frames left to right: `<unit>_<route>_<animation>_<dir>.png`. Index 0 is transparent, 1–24 are the unit's colours and 25–28 are the team ramp.
- **`sheets/`:** a contact sheet per unit and route at ×2: the master and the 8 facings, then every animation and direction.
- **`previews/`:** listed under "What Henry should look at".
- **Not committed:** raw outputs (`raw/`, including PixelLab's exports and character ids) and intermediate files (`work/`).

To rebuild the outputs from the raw exports, with no calls: `python check.py; python recolour.py; python make_facings.py`.
