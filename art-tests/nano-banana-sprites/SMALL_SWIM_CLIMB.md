# Small size, swimming and climbing: a PixelLab test

Asked by Henry on 2026-12-04, before making a full skin set ([`../../design/art.md`](../../design/art.md), "Skin sets"). The first test ([`RESULTS.md`](RESULTS.md)) made everything at the biggest canvas, 96 px. The build plan's small units get a 32 px canvas, and no ground sprite has swum or climbed yet.

## Questions

1. **Does PixelLab make a usable unit at the small size,** 32 px, in facings and animations?
2. **Can PixelLab make swimming and climbing** that read as such in this view?
3. **Is a swim or climb failure about the size?** The Dinosaur, which already passed at 96 px, swims and climbs too, to tell the two apart.

## Units

- **Scout (new, small):** a neutral test unit, since test units don't set the art direction. It's a frog-like amphibian standing on two legs, with a spear, a satchel and a pure blue team sash. It's made by PixelLab from text at 32×32 (route B): Nano Banana can't draw at an exact 32 px.
- **Dinosaur (existing, 96 px):** its route-C character from the first test.

## What's made

All animations use PixMiniMax, which passed Henry's eye on every reroll in the first test, at 8 frames. Each is made in the 5 directions south, south-east, east, north-east and north; the previews mirror them for the west side, which Henry OK'd for the Megabeast's north-west walk.

| Unit | Animations |
|---|---|
| Scout | 8 facings; walk (PixelLab's walking template); swim; climb; melee (a spear jab); work (crouching over something on the ground); death |
| Dinosaur | swim; climb |

The texts are in [`run_pl.py`](run_pl.py) (`SWIM`, `CLIMB`, `MELEE`, `WORK`); run it with `python run_pl.py small`.

## Budget

Up to 100 generations from Henry's Tier 1 subscription, on top of the first test's 300 ([`pl.py`](pl.py)). Expected: about 2 for the scout's facings and 40 for the 40 animation-directions, leaving room for rerolls.

## Judging

Henry judges the GIFs. Swimming plays over a water colour and climbing over a rock colour; everything else plays over the usual ground colour. Previews are at ×4 for the scout and ×3 for the Dinosaur, so the scout also gets a still at the game's own scale (×2 on a 1080p screen). The numeric checks only flag. Moving in the game world, and whether walk cycles chain together, waits for the game.

## Results (2026-12-04)

Every direction came back: the scout's 8 facings, its 6 animations in 5 directions, and the Dinosaur's swim and climb in 5 directions. **Cost: 42 generations** (2 for the facings, 1 per animation-direction), so 58 of this test's 100 are left. PixelLab gave the scout's animations a 44 px canvas.

**Henry's verdict: pending.** He has the GIFs:
- [`previews/scout_lower_right.gif`](previews/scout_lower_right.gif): every scout animation facing lower right, ×4.
- `previews/scout_l1_<animation>.gif`: each scout animation in 8 directions, the west side flipped from the east.
- [`previews/scout_facings.png`](previews/scout_facings.png) and [`previews/scout_facings_game_scale.png`](previews/scout_facings_game_scale.png): the facings at ×4, and at ×2 as on a 1080p screen.
- [`previews/dinosaur_swim_climb.gif`](previews/dinosaur_swim_climb.gif): the Dinosaur's swim and climb next to its walk, facing lower right; `previews/dinosaur_l2_swim.gif` and `_climb.gif` in 8 directions.

**Claude's read, from still frames only:**
- **Small size:** the scout's facings read clearly at 32 px, though its lower-right facing looks almost like a front view. Its walk, spear jab, work and death look like what was asked.
- **Swimming fails the same way at both sizes.** PixelLab draws the unit wading in and sinking rather than a swimming loop. The Dinosaur facing right sinks out of sight; facing upper right and up, both units just stand there with ripples.
- **Climbing draws the cliff into the sprite.** The Dinosaur's climbs facing lower right, right and upper right grow their own rock wall. The scout climbs in place, reaching up without a wall, which may read better.
- So the small size looks fine, and swimming and climbing are the problems, at either size.

**Ideas for swimming and climbing**, to try if Henry agrees:
- **Swim, from a start already in the water:** PixelLab takes a custom first frame. Give it the standing sprite cut off at a water line, and ask for paddling at the same depth.
- **Swim, drawn by the game:** the walk, with everything below a water line hidden and a shared ripple effect. No art per sprite, and the same for every unit.
- **Climb, without the cliff:** ask again for the creature only, with no rock drawn.
- **Climb, drawn by the game:** the walk, played while the sprite moves up or down the cliff tile.

### Checks

The numbers flag nearly everything in the Dinosaur's swim and climb, where the unit sinks or the cliff appears. On the scout they flag ordinary walk sway (anchor, identity) and the team sash turning out of view, as they did for walks Henry approved. Full table: `work/results_table.md` (not committed); [`RESULTS.md`](RESULTS.md) has the first test's.
