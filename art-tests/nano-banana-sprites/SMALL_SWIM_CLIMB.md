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

**Henry's verdict:**
- **Scout:** "walk, work, and death look good. walks look good". The melee "didn't work".
- **Scout climb:** "somewhat okay, I think I'd need to see it on some terrain to know if it works or not. the loop might not be quite good enough." And: "this game will only have 1-tall cliffs I think; we could try jumps?"
- **Swimming:** "neither of the swims even look like an attempt at an animation. i suppose we could always pull the old civilization trick and have units just turn into boats when they go on water?"
- **Dinosaur climb:** "didn't work".

The GIFs he judged:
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

## Round 2: jumps, a melee reroll and a boat (2026-12-04)

After Henry's verdict ([`run_pl.py`](run_pl.py) `small2`, all PixMiniMax, 5 directions):
- **Jumps** for the scout and the Dinosaur, made in place: crouch, spring, land. Henry suggested them since cliffs will be one tile tall. The game would move the sprite up or down the cliff during the jump.
- **The scout's melee, rerolled** as a long two-handed spear thrust.
- **A 32 px rowboat** with a small blue team sail, floating and bobbing: a first try of Henry's Civilization idea, where units turn into boats on water.
- **A mock one-tile cliff** ([`check.py`](check.py) `terrain_gif`, no generations), so climbing and jumping can be judged on terrain. Units walk to a 32 px rock face, cross it in one play of the climb or jump while the game moves them by the cliff's height, then walk on. Going up they face north; coming down, south. Walk speed (2 px a tick at 20 ticks a second) and frame rate (10 a second) are guesses, to be tuned in the game.

**Cost: 22 generations** (2 for the boat's facings, 20 for 20 animation-directions). The test has used 64 of its 100.

**Henry's verdict (2026-12-05):**
- **Crossing the cliff:** "frog jumping up is the closest. I think that one could work with just a bit of timing and positioning tweaks. Dinosaur jumps and the other frog jumps I'm not sure, there's a chance they'll work with the same tweaks." So jumps are ahead of climbs; none passes yet.
- **Water:** "For swimming I think we're going to need to do the boat approach, yes."
- **The scout's melee reroll:** "the spear looks like it's phasing through its body, but it's improved from the original".

The GIFs he judged:
- [`previews/terrain_scout.gif`](previews/terrain_scout.gif): the scout climbing up and down, and jumping up and down.
- [`previews/terrain_dinosaur.gif`](previews/terrain_dinosaur.gif): the Dinosaur jumping up and down.
- [`previews/scout_lower_right.gif`](previews/scout_lower_right.gif): every scout animation facing lower right, now with the melee reroll and the jump; `previews/scout_l1_melee_r2.gif` and `scout_l1_jump.gif` in 8 directions.
- [`previews/boat_l1_swim.gif`](previews/boat_l1_swim.gif) and [`previews/boat_facings.png`](previews/boat_facings.png): the boat.

**Claude's read, from still frames only:** the new spear thrust visibly reaches out, which the first one barely did. Both jumps crouch, rise and land; the scout's rise is small. The boat bobs a little and its sail barely moves; the sail came out a lighter cyan than the pure team blue, so the check found only 3 team colours on it.

**Where this leaves the test's questions:**
1. **Small size:** works. The scout's facings, walk, work and death passed.
2. **Swimming:** PixelLab didn't make one at either size. Units turn into boats on water instead.
3. **Climbing:** PixelLab drew the cliff into the Dinosaur's climbs, and on the mock cliff the scout's climbs came behind its jump up. Jumps, with the game moving the unit up or down, are the lead; their timing and positioning still need tuning.

## Jump timing and positioning tweaks (2026-12-05)

Henry asked for them after round 2. They need no generations: only the mock cliff in [`check.py`](check.py) changes (`_crossing`, `terrain_tweak_gifs`).

**What round 2's mock did:** it played the jump's 8 frames at 10 a second while moving the sprite evenly up or down the cliff. So the unit slid while still standing and crouching. Each animation was also placed by its own first frame, which can shift the sprite a few pixels when the walk hands over to the jump.

**The tweak:**
- **Movement only in the air.** The frames where the jump leaves the ground are found from how far its feet rise in the frame: at least a quarter of the highest rise, and 2 px.

  | Jump | Frames off the ground | Highest rise in the frame |
  |---|---|---|
  | Scout up (north) | 4 to 7 of 8 | 5 px |
  | Scout down (south) | 4 to 6 | 7 px |
  | Dinosaur up | 3 to 7 | 13 px |
  | Dinosaur down | 4 to 5 | 15 px |

- **Eased like a real jump:** going up, fast then slowing as it reaches the top; coming down, slow then falling. With the jump's own rise on top, the scout's feet clear the cliff top by about 3 px before landing.
- **Snappier timing:** the first frame, a standing pose, is skipped. The crouch plays with the unit still, the first landing frame holds for 2 ticks and any later ones for 1. The crossing takes 0.6 to 0.7 s instead of 0.8 s.
- **Walk and jump drawn at the same canvas point,** as the game would draw them, since PixelLab keeps a unit's animations aligned on one canvas.

Walk speed and frame rate are unchanged, and still guesses.

**Henry's verdict (2026-12-05):**
- **Scout:** "up: tweaked looks great. down: tweaked works too. very happy with that."
- **Dinosaur:** "dinosaur up: tweaked is still a bit off. dinosaur down: tweaked is close but it lands a little high. also the dinosaur's speed is off and it faces not-south and not-north."

The GIFs show round 2 ("before") next to the tweak, going up and coming down:
- [`previews/terrain_scout_jump_tweak.gif`](previews/terrain_scout_jump_tweak.gif);
- [`previews/terrain_dinosaur_jump_tweak.gif`](previews/terrain_dinosaur_jump_tweak.gif).

So the scout's jumps pass, with the tweak's timing and positioning.

## Round 3: the Dinosaur's facings, landing and speed (2026-12-05)

Henry's three notes on the Dinosaur each had a cause in the frames.

**"It faces not-south and not-north."** The Dinosaur's own north and south facings, from the first test, were turned about 45 degrees: north toward the upper right, south toward the lower left. Its walks and jumps start from those facings, so they inherited the turn. The fix ([`run_pl.py`](run_pl.py) `facings_ns`, `rotate_north`, `anims_ns`):
- **South:** PixelLab's 8-direction turn redrew north and south while keeping the six other facings fixed. Its south came out a straight front view.
- **North:** that turn drew north toward the upper right twice, the second time with the straight south kept too. PixelLab's single-image turn, from the straight south to north, gave a straight back view, tail toward the viewer. It only takes 16, 32, 64 or 128 px canvases, so the 96 px facing was padded to 128 and cut back.
- **Jumps** facing north and south were remade from the new facings, as custom start frames. The new jump north is a much bigger leap: 29 px in the frame, against 13 before.
- **Walks:** PixelLab's walking template won't take a custom start frame; it animates a character's own facings. So the Dinosaur was imported again as a copy with the new north and south (route `l2ns`, 0.25 generations, nothing drawn), and the template walk was run on that copy.

**"It lands a little high."** Facing south, the walk's lowest pixel is its front foot, which swings by up to 11 px over the cycle. The mock placed the walk by one frame's foot, a few pixels below where the walk sits on average, so the walk carried on lower than the landed jump. Now the walk is placed by its average foot line over the cycle (`_walk_anchor`). Then the landed jump's body sits within about a pixel of the walk's.

**"The dinosaur's speed is off."** How far the planted foot moves per walk frame (Claude's measure):
- **Scout:** about 2 px facing east, at 32 px.
- **Dinosaur:** about 10.5 px facing east, and about 4.5 px facing south, which the high top-down view foreshortens.

At the mock's 2 px a tick with a frame every 2 ticks, the Dinosaur's walk facing south roughly matches. Facing east it would need about 5 px a tick, or its feet slide. So one fixed walk frame rate can't fit every facing. A game can instead advance the walk by distance moved: one frame per stride, per facing. Then the feet stay planted at any speed, and the unit's speed becomes a free choice. The speed lineup shows that at 2, 3 and 4 px a tick, facing south and east, on pebbled ground so sliding would show.

The mock cliff keeps 2 px a tick and a frame every 2 ticks, so the facing and landing fixes can be judged on their own.

**Cost: about 9 generations:**
- the two 8-direction turns, 2 each;
- the single-image turn, 1;
- the jumps, 2;
- the import, 0.25;
- the walks, 2.

The test has used about 73 of its 100.

**Henry's verdict (2026-12-05):** "facing is fixed. dinosaut up starts way too late and down end a bit early. 4px a tick looks best. So I guess we need to slow down the speed of the animations themselves when people build units with different speeds." The last point is now decided in [`../../design/art.md`](../../design/art.md).

The GIFs he judged:
- [`previews/terrain_dinosaur_r3.gif`](previews/terrain_dinosaur_r3.gif): the tweak as Henry saw it next to the new facings, going up and coming down.
- [`previews/dinosaur_speed_south.gif`](previews/dinosaur_speed_south.gif) and [`previews/dinosaur_speed_east.gif`](previews/dinosaur_speed_east.gif): the speed lineup.

The new facings are in `raw/pixellab/dinosaur_l2/rotate_ns/` (south) and `rotate_ns3/` (north), which aren't committed.

## Round 4: the Dinosaur's jumps placed by its feet (2026-12-05)

No generations; only the mock changed ([`check.py`](check.py) `_feet`, `terrain_dino_r4_gif`).

**"Up starts way too late."** Facing north, the Dinosaur's tail hangs down toward the viewer, and its tip, not a foot, is the lowest pixel: 17 to 21 px below the feet. The mock placed sprites by their lowest pixel. So going up it stood the tail tip at the cliff base, and the feet were already halfway up the 32 px cliff face when the jump began. The tail also misled the search for airborne frames. In frames 6 and 7 the Dinosaur has landed in a crouch with its tail curled up, so the raised tail tip counted them as airborne, and the mock kept moving it up after it landed.

Now each frame's ground point is its feet: the lowest pixel on each side of the body's middle, with the tail traced up from its tip and left out facing north. The walk's ground point is averaged over the cycle, which puts it between the front and back foot. The airborne frames are found from the feet too: frames 4 and 5 going up, 4 to 6 coming down.

**"Down ends a bit early."** Facing south the lowest pixels were already the feet, so the anchor wasn't the cause. One reading (Claude's) is that a running jump should carry the unit past the base. So the GIF adds "carried" lanes, which keep half the walking speed through the air. They take off 8 px before the cliff going up and land 12 px past the base coming down.

**Speed:** 4 px a tick, Henry's pick, with the walk advancing one frame per 4.5 px moved. That's 80 px a second, or about 3.3 px a tick at the game's 24 ticks a second.

**Henry's verdict (2026-12-05):** "those look great. specifically all except "down" which still lands too high. up, up carried, and down carried all look good". The GIF he judged: [`previews/terrain_dinosaur_r4.gif`](previews/terrain_dinosaur_r4.gif) (up, up carried, down, down carried).

So the Dinosaur's jumps pass when they carry half the walking speed through the air; going down they need it. The scout's jumps passed without carrying. [`previews/terrain_scout_carried.gif`](previews/terrain_scout_carried.gif) shows the scout's approved jumps next to carried ones, to see whether one rule fits both. Henry: "yes, carried scout looks good". So every jump keeps half the unit's walking speed through the air.

## Round 5: east-west cliffs (2026-12-05)

Henry: "should we look at east-west cliffs now?" No generations: the east-facing walks and jumps already exist, and west is the east flipped ([`check.py`](check.py) `terrain_ew_gifs`).

**First try: a flat sideways jump.** A cliff is a one-tile band of cliff tiles between low and high ground, whichever way it runs (`crates/sim/src/map.rs`). The first mock moved units sideways across one such column with no north or south movement. Claude's reasoning was that the height shows only in the tile art. Its placeholder art: a hatched rock face, a dark lip on the high side, and a shadow on the low ground.

Henry: "a flat sideways jump does not read as going up or down a cliff. "drawing high ground raised" doesn't sound correct. the unit just needs to go north or south a tile, right? I'm pretty sure you know how this type of terrain works, the height is an illusion, right?" He's right. In this kind of terrain a one-tile cliff's height is drawn as one tile of screen height. Going down a cliff is moving a tile south on screen, and going up is moving a tile north. That's all the north-south crossing ever did, so it stands as approved. Claude's "raised high ground" alternative described the same illusion, and was wrong to say it would change the north-south crossing.

**Second try: sideways plus a tile south or north.** Each unit jumps down going east and up going west. While the jump is in the air it moves one tile sideways across the cliff column, plus a tile south going down or north going up. The rules that passed north to south still apply:
- the sideways part goes at an even speed;
- the south or north part is eased like the north-south jumps, slow then falling going down, fast then slowing going up, which gives the jump its arc;
- it carries half its walking speed, so it lands that far past the column or takes off that far before it;
- it keeps facing east or west, its direction on the ground, though its path on screen is diagonal;
- it's placed by its feet; facing east or west that's the feet's x, not the middle of the long body;
- its walk advances by distance moved: the scout at 2 px a tick and 2.25 px a frame, the Dinosaur at 4 px a tick and 10.5 px a frame.

**Henry's verdict (2026-12-05):** "yes, that looks about right. I think the diagonal lines on the cliff are just going the wrong direction (or the directions are backwards)". The placeholder hatching sloped up to the east, against the drop; it now slopes down to the east. So east-west crossings pass, and the jump question is settled in every direction tested. The GIFs: [`previews/terrain_ew_scout.gif`](previews/terrain_ew_scout.gif) (×3), [`previews/terrain_ew_dinosaur.gif`](previews/terrain_ew_dinosaur.gif) (×2).

**Henry, on the GIFs with the hatching fixed (2026-12-05):** "the dinosaur jumping up lands too far east (lands short) but yes, the concept is proven out. there might be some human judgement needed but we can get to animations that I'm happy with, which is actually pretty impressive in terms of how far this technology has progressed."

**Why the Dinosaur landed short going west:** facing east or west, its jump frames draw its feet about 11 px further back on its body than its walk frames do. Placing every frame by its feet's x kept the feet steady but slid the body 11 px backward when the jump began, so it landed short. Now the body's middle (the median column of its pixels) sets x for walks and jumps alike, so nothing slides. The feet set where it takes off and lands: its front foot at the cliff column's edge at takeoff, and its back foot just clear of the column at landing. The carried half speed goes before the takeoff going up and after the landing going down. The re-rendered GIFs replace the ones above. Henry: "dinosaur west: up looks better".

Not tried in this round: a cliff facing north, with high ground to the south. There the rock face can't be seen, and per the same illusion a unit dropping off northward lands where the high ground hides it, unless it jumps clear. Round 6 mocks it.

## Round 6: a cliff facing north (2026-12-05)

Henry: "I think we should probably do north-facing cliffs because we'll want to be aware of what's different there vs. the other directions." No generations: a unit faces north going down and south going up, so it uses the north and south jumps that already passed ([`check.py`](check.py) `terrain_north_gifs`). The GIFs: [`previews/terrain_north_scout.gif`](previews/terrain_north_scout.gif) (×3), [`previews/terrain_north_dinosaur.gif`](previews/terrain_north_dinosaur.gif) (×2). Each has a lane dropping off northward and a lane going up southward.

**First try: a two-tile leap.** The mock drew the plateau's edge as a rocky rim, with the tile of low ground north of it in the plateau's shadow. It treated that shadowed tile as the sim's one-tile cliff band, which walkers can't enter. So a unit dropping off northward travelled two tiles over the ground (the tile hidden behind the plateau, then the shadow) while dropping one, and landed past the far end of the shadow. Henry: "the north facing cliff is not right. Are they jumping over the end of the shadow lol?"

**Second try, which fixed the wrong thing.** Claude kept the motion and moved the plateau's edge to the shadow's north side, drawing the shadowed tile as the plateau's rim with loose rock. Henry: "whoa you removed the shadow instead of fixing their jump? come now". The shadow was right; the jump wasn't.

**Third try: drop into the shadow.** The drawing is the first try's again. The shadowed tile is low ground that units walk on, and the jump crosses only the plateau's edge. Dropping off northward, a unit travels over the hidden tile, plus the half walking speed it carries, while it drops a tile. The drop gives back that tile on screen, so it lands just past the edge, in the shadow. The ground travel goes at an even speed and the drop eases (slow, then falling), so on screen the unit hops out over the edge, then falls back down to land. Going up southward is the reverse: it walks through the shadow to the edge, rises, and comes down onto the plateau.

Henry: "still off. they walk past the edge before beginning the jump, for one thing (on the way down) and jump too early on the way up". The mock placed only the walk cycle's average foot: at the edge going down, so the front foot stepped past it, and the carried distance short of the edge going up.

**Fourth try: the feet set takeoff and landing**, as on the east-west cliffs. Going down, the front foot stops on the rim's rock, behind the dark edge line, before the jump. Going up, the unit jumps once its front foot reaches the edge, and the carried distance goes after the landing: it lands with its back foot that far onto the plateau. Going down it lands with its back foot that far past the edge. The GIFs above are this try.

What's different from the other facings (Claude's read; Henry's verdict follows):
- **The face is hidden.** The plateau is drawn a tile higher than its footprint, so its north edge covers the tile of low ground at its foot. On screen there's the plateau's edge, then low ground in its shadow.
- **There's no band to cross on screen.** A south-facing cliff's face is a tile of screen, and an east or west one is a column. Facing north, the plateau and the low ground meet at the edge, and the jump crosses only that edge. On screen it moves just the half walking speed it carries, though it travels a tile over the ground.
- **So the sim's cliff doesn't fit there.** In the sim a cliff is a one-tile band of tiles that walkers can't enter, in screen tiles. On a north-facing cliff both sides of the edge are walkable, so the cliff is a wall between two tiles instead. Henry asked for this to be recorded: "the simulation needing to change (north-facing cliffs don't have a blocked-off row)". It's a Stage 7 build item in [`../../FIRST_PLAYABLE.md`](../../FIRST_PLAYABLE.md).
- **No unit is drawn behind the plateau.** On these paths the feet never pass south of the edge after takeoff going down, or before landing going up.
- **No new art for units.** Their north and south jumps serve both kinds of cliff.

**Henry's verdict on the fourth try (2026-12-05):** "scout looks about right. dinosaur south: up looks okay. dinosaur north: down still goes slightly too far off the clifif before jumping, but we're close." So north-facing cliffs work too. The Dinosaur's drop off the edge still needs its takeoff nudged back a little; that's left for production, where each unit's jumps get Henry's eye anyway.
