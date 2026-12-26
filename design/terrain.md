# Terrain: how the maps are drawn

Henry's brief and his first decisions are in [`art.md`](art.md#terrain-henry-2026-12-15). Every round, what he said of it, and Claude's measures are in [`../art-tests/terrain/PLAN.md`](../art-tests/terrain/PLAN.md). This page is the method as it stands (2026-12-20).

**Built so far:** eight layouts, each in four themes: moon, prehistoric, and since 2026-12-20 cave and arena ([below](#the-cave-and-the-arena-2026-12-20)). Seven are the game's maps: back-door, canyon, causeways, demo, fords, mesa and two-fronts. The eighth, shapes, is the builder's test map of cliff, stair and water shapes. Results: [`previews/{moon,pre,cave,arena}_rules_*.png`](../art-tests/terrain/previews/). The game draws its maps in all four ([below](#in-the-game-2026-12-17)).

**Not yet:**
- water that moves.

## The idea

**Nano Banana 3 paints; rules draw.**
- From Nano Banana come the textures (plain ground, plateau top, water, a strip of cliff face) and the props.
- Everything that has to hold together is drawn by rule, the same way on every map and in both themes: where ground is raised, cliff faces, stairs, shores, rim stones, the outline and the shadows.

So a fix to a rule holds everywhere. Henry chose this on 2026-12-17, after rounds of quilting pieces of paintings kept breaking edges somewhere new: "rules look WAY better ... this is a relief".

## Steps

All in `art-tests/terrain`. The Nano Banana calls go through [`../art-tests/nano-banana-sprites/gen.py`](../art-tests/nano-banana-sprites/gen.py), which needs `GEMINI_API_KEY` and logs each call to that folder's `raw/calls.jsonl`.

| Step | Command | Makes | Nano Banana |
|---|---|---|---|
| 1. Paint | `python view.py sources THEME b N` | `raw/viewb_THEME_*`: N windows of the maps, each painted from a 480×270 key of the map as the camera sees it, with units on it for scale | N calls (30 moon, 46 prehistoric) |
| 2. Read back | `python readback.py THEME` | `raw/read_viewb_*`: each painting recoloured into a flat key, the painting's own edges | N calls |
| 3. Ground | `python rules/ground.py THEME MAP` | `bakes/layers/THEME_MAP_{L,H,W}.png`: low ground, plateau top and water, each quilted over the whole map with no edges (about 3 min a map). The arena's are all drawn by rule instead (`rules/panels.py`). The cliff-face strip `bakes/layers/THEME_face.png` is cut from the paintings' straight faces the first time a map is built (the arena's wall is drawn by rule too) | none |
| 4. Build | `python rules/build.py THEME MAP --props=none` | `bakes/rules/THEME_MAP_bare.png`, the map without props, cut to 48 colours, and `THEME_MAP_ground.png`, where a prop may stand | none |
| 5. Props | `python rules/nbprops.py THEME MAP --win=1024` | `bakes/rules/THEME_MAP_nb_w1024.png`, the finished map | 13 to 20 calls a map |

| 6. Export | `python export.py` | `crates/client/assets/terrain/MAP_THEME.png`, the finished map as the game reads it, and its preview | none |

**Cost:** steps 1 and 2 are once per theme. Step 5 is about 1,680 image tokens a call at 2K. The first four layouts in both themes took 130 calls, the game's other four maps 152 more.

## The rules (`rules/build.py`)

- **Heights.**
  - Plateau tops stand FH = 36 px up. Low ground and water are at 0. A stair runs between them.
  - Wherever ground stands higher than the ground just below it on screen, its bottom pixels show as a wall as tall as the difference. That one rule gives cliff faces, a stair's side walls and each step's riser.
- **Edges.** Each plateau keeps its tiles' shape, smoothed. Every edge wobbles by a pixel or two, the same way wherever it's built. In the arena the smoothed outline is cut into straight facets instead, none more than 2.5 px off it, with no wobble (`polygonal`).
  - Two other ways were tried for the arena first. Cutting each corner at 45°: a diagonal a little steeper than 45°, as canyon's is, jogged a whole tile every few tiles and read as teeth. Simplifying the tiles' own outline: which corners stayed hung on where the trace began, so canyon's two mirrored pits came out different.
- **Cliff faces.** The face strip is mapped along each face, its columns upright. Each column is shaded by how far it turns from the sun.
- **Rim stones** line every edge of every plateau top, except where a stair comes up. One outline runs round it all, and along the top of every wall.
- **Stairs.** They look like one kind whichever way they run. Henry: stairs that differed by direction looked "distractingly different".
  - Steps are 11 px apart, square to the way the stair runs.
  - **Short stairs with a landing** (`landing_tiles`, Henry 2026-12-20). A stair comes down only along the lines across it that have plateau top or cliff beside them, counted from its top. The lines past those are a landing: low ground, level with the foot. A stair with plateau beside none of its lines is stair all the way.
    - Henry, on the arena's first painting: the long stairs "look like they should be flat on the bottom half". Shown all four directions in moon and prehistoric, short and long, side by side: "let's switch to the short stairs, i think they might look slightly better overall".
    - 33 of the 34 stairs on the eight layouts ran 1 to 3 tiles past their plateau.
    - Nothing raised stands on a landing. Smoothed, or cut into facets, a plateau's edge strayed a pixel or two onto it, and once the stair was cut out of the plateau that sliver stood alone: a thin wall whose shadow lay down the stair's whole foot (Henry caught it on the arena).
    - Units' shadows in the game follow the same rule (`Ground::stair` in `shadows.rs`): on all seven maps they land on the same tiles.
  - **Which way a stair runs** (`ramp_ways`): down from the side with plateau top beside it to the side with low ground beside it, the way units walk it. Cliff tiles count as neither. A ramp that could run two ways stops the build: nothing is picked by compass.
    - Until 2026-12-17 it ran away from the side with the most raised ground, cliff tiles counted, and a tie went to the first side looked at. Back-door's north-west ramp has plateau to its north and west and its low ground to the east; it was drawn running south. It and one ramp of the shapes map are the only two that changed.
    - The game's unit shadows find each ramp tile's slope their own way (`shadows.rs`); on every ramp tile of the seven maps the two agree.
  - Each stair is shaded as a slope lit by the sun: lighter going down toward it, darker going away. The top and foot steps are level ground.
  - No craters, pebbles or grass on stairs. Each step is mostly one colour of its own.
  - **Going down east or west:**
    - The back edge and the side wall come down as staircases.
    - A flat rock slab runs along each step.
    - Beyond a plateau in front, the stair is seen at its own height and reaches below its tiles. The plateau in front keeps its square corner.
  - **Going down toward the camera:** each riser is the stairs' own stone in shade, not cliff rock, with the step's edge above it lit.
  - **Going down away from the camera:** only each step's edge, lit. No dark lines: a dark line under a step reads as a riser facing the camera, so the stairs read as climbing away. That was Henry's catch.
- **Water.**
  - The water's texture is lighter in three bands toward the shore, with a broken foam line at the edge. The arena's pits have no bands and an unbroken line.
  - The land beside it is darker on prehistoric earth (damp) and lighter on the moon.
- **Shadows.** Rays from one sun, up and to the left of the screen: 35° below the screen's x axis, 50° up. They fall on anything lower, stairs and water included.
- **Each theme's look** (`LOOK`): ink colour, shadow tint, foam colour, the shore's shade, whether stairs need grass cleared, and which texture layers get cleaned of blots. The arena's also sets straight edges, a smooth lip for its rim, and its water.
- **Cleaning painted textures.**
  - `dirt`: prehistoric stairs lose their grass.
  - `unblot`: on the moon, light blots in the ice and the plateau tops (shore dust quilted in from the paintings) are covered with the same ground from 24–140 px away. A negative lift does the same for dark blots: the cave's plateau tops had bits of cliff face in them.

## Props (`rules/nbprops.py`)

Henry (2026-12-17): "take off all the props and tell nanobanana to place props that fit in well with the environment". His reasons:
- every prop the rules stood at a south-facing cliff "breaks the illusion";
- the moon had craters both painted into the ground and placed as props.

**How it works:**
- **The calls.** Nano Banana is shown the bare map a 1024 px window at a time, every pixel as a 2×2 block (2048 px sent, 2K back). It is told:
  - what the place is, and the props that belong there;
  - to put them in natural clusters, only on flat open ground;
  - no craters on the moon;
  - to change nothing else.
- **Reading the props back.** It keeps the 2×2 grid exactly and changes the rest by about 2 colour levels, so whatever changed by more than 40 is a prop, grown over its shadow by up to 6 px.
- **What's kept:**
  - only a prop lying wholly on one stretch of open ground in the `_ground` mask: flat ground 3 px clear of faces, stairs, water and rim stones, and a tile clear of bases and minerals;
  - only one no bigger than 30×26 px, or 44×18 if it lies flat, not counting its shadow. Henry: "if some of the props are too big, it will look weird for the units to walk ontop of them". A 1×1 unit is 25–33 px across. The prompt asks for nothing bigger than about half a tile unless it lies flat, and for no trees, palms, boulders, logs, barrels or machines.
  - only from the window it belongs to: each spot belongs to the window whose middle is nearest, so where windows overlap the props aren't twice as thick.
- **Colours.** The terrain stays exactly the bare map's 48 colours. The props get 16 of their own, so violet crystals and rust keep their colour.

The outputs are kept in `raw/props/`. Running a map again reuses them, so the size cap or the ground mask can be changed with no new calls. A new prompt needs a new `ASK` name, which is part of each window's file name (a theme can have its own, `WORLD[theme]["ask"]`: the arena asked afresh once its floor turned to hexagons, because props laid on the old panels brought bits of their seams with them).

A saved output is read against the window as it was sent then (its `_in.png`), not the bare map as it is now. So a change to the ground since (the landings) is never taken for a prop, and the props are laid on the new ground.

[`previews/props_nb_with_units.png`](../art-tests/terrain/previews/props_nb_with_units.png) stands the game's units among the props, for size.

## In the game (2026-12-17)

Henry: "we should get the full terrain art working in the gmae". How it is wired is *Claude's*, for him to change.

- **The pictures.** `export.py` writes each finished bake as an 8-bit indexed PNG, a pixel to a world pixel, its palette the map's own 64 colours. No pixel is changed. It is the same file as the map's preview, so git keeps one copy. All 28 are built into the program (`crates/client/src/map_art.rs`): the moon's, the prehistoric and the cave's 2.6 to 6.5 MB each, the arena's 0.2 to 0.3 MB (its flat greys pack small); 90 MB together. The program grew from 14 MB to 70 MB with the first two tilesets, and to 108 MB with the cave and the arena (2026-12-20, Henry: "Add both").
- **Colours.** The shared 256 are full: the game's own 96 and the sprites' 160. So a map's 64 colours are kept beside them, not among them. A screen pixel that shows the map holds one palette entry, `GROUND`, and a second plane of the frame buffer says which of the picture's colours it is (`present.rs`, `palette.rs`).
  - **This goes past "one shared 256-color palette"** ([`design.md`](design.md)): a screen can now show the 256, the map's 64, those 64 in shade, and all of them under fog. **Henry kept it** (2026-12-17: "Keep as is"), after asking "what would it look like if we unified the colors to keep a strict 256?"
  - **What a strict 256 would look like** was mocked up for him from the game's own frames, re-coloured outside the game: [`strict_256_shadows.png`](../art-tests/terrain/previews/strict_256_shadows.png), [`strict_256_fog.png`](../art-tests/terrain/previews/strict_256_fog.png) (now; strict; strict with 16 entries set aside for shadow and fog). What it found, should the question come back:
    - The map's 64 fit without touching the units. A match on art draws with about 40 of the game's own 96 (seven frames used 20; the rest are the flat tiles' colours and the army builder's), and the sprites' 160 hold 153 different colours. So the sunlit map and the units come out pixel for pixel as now. A frame shows 120 to 140 colours at a time.
    - Shadows and fog are what change: they take the nearest of the 256. Shadows are off by ΔE 4 to 5 on average (grass in shadow turns brown on the prehistoric). Fog falls from 64 colours to about 13: the prehistoric loses its grass, the moon picks up brown specks from the units' colours.
    - With 16 entries set aside for shadow and fog, the sprites' colours merged from 153 to 136 to make room (the largest merge ΔE 4.9), both come within ΔE 0.2 to 1.6 on average.
- **Shadows.** On the pictures a stair's landing is level low ground, as drawn ([above](#the-rules-rulesbuildpy)); on the flat tiles every ramp tile still slopes. A unit's shadow on the map is the map's own colour times the tileset's shadow tint, the tint the picture's cliffs cast (`GROUND_SHADE`): moon ×(0.54, 0.57, 0.70), prehistoric ×(0.64, 0.66, 0.78), cave ×(0.58, 0.57, 0.64), arena ×(0.60, 0.60, 0.64).
  - The nearest of the map's 64 colours was measured first: on plateau tops it was off by ΔE 7 to 9, so the dimmed colour itself is shown.
  - Heights follow the tiles: a plateau top is 36 px up (`FH`), and a cliff tile counts as plateau top unless low ground lies straight south of it, which is where the picture draws a face.
  - A shadow that falls inside a cliff's painted shadow darkens it twice.
  - **A matter patch casts one too** (Henry, 2026-12-17: "resource patches could use the same shadow as the units"). It is the units' cast, made from the patch's one picture as if a unit of that outline stood on the tile (`Shadows::draw_standing`): the same sun, the same tint, the same drop over a plateau's edge. It reaches about 10 px past the picture's right side and 9 px below its foot, and stays with the ground a player remembers.
- **Which tileset.** Each map has its own (*Claude's picks*): demo, mesa, fords and canyon prehistoric; causeways moon; since 2026-12-20 back-door the cave (its way in round the side, like a tunnel's) and two-fronts the arena (the most even). `--terrain own|moon|prehistoric|cave|arena|plain` puts every map in one tileset, or back on the flat tiles; the test match's TERRAIN row does it for test matches alone.
- **Over the picture:**
  - a matter patch is the sprites' crystal outcrop (`patch`), one on each matter tile, over the shadow it casts, greyed once it has run dry;
  - an unoccupied energy node is a [glowing pad](../art-tests/nano-banana-sprites/previews/energy-harvest.gif) on the ground. Construction replaces the light. A bare, depleted node leaves a faint mark. The [sheet](../art/terrain/energy.png) has 48 frames at 12 fps followed by one dry frame, each 64×64 pixels for a 2×2 node. The client blends the translucent pixels with the map palette at load time, using the map's 64 spare entries. Plain tiles keep the original resource blocks.
  - a base spot or a start has a dotted outline in the ground's shade.
- **Fog** ([`fog.rs`](../crates/client/src/fog.rs)). Henry, 2026-12-26: "It is just square edges currently, we should make them slightly less harsh. And the darkest level is totally dark. Usually in RTSs the darkest level is not totally dark because the map layout is not secret." (Until then seen ground was half as bright, buildings on it had every other pixel blacked, and ground never seen was black, all cut along the tiles' lines.) *Claude's draft:*
  - Three levels: in sight, as it is; seen before, 55% as bright; never seen, 36%. The darker, the greyer. The same on every tileset, the flat tiles and the minimap.
  - The light runs from one level to the next over about a tile, round the corners (each spot takes the light of the nine tiles round it), and a tile brightens or dims over about a third of a second. A third plane of the frame buffer holds how lit each pixel is (`Framebuffer::light`), and the window dims the colours by it, so everything under the fog dims alike and what's drawn over it doesn't.
  - Ground, cliffs, water, patches and energy nodes show from the start. What has happened since doesn't: out of sight, the enemy's buildings are drawn as the player last saw them, or not at all, without their bars; and a patch or node is as full as it was then. A building that has gone stays until its place is seen again. The minimap shows the remembered buildings too.
  - Nor does anything else give it away: a shot, beam or breath of fire doesn't show where it comes out of the dark or goes into it, so it doesn't point at whoever fired; a building being placed is green or red by the buildings the player knows of (one they don't refuses the order when it's given); and an enemy building that goes out of sight is no longer selected.
- **The minimap** shows each tile in the picture's colour nearest the tile's mean. Matter and energy keep their bright colours.
- **How it looks** (the window at 1920×1080):
  - [`in_game_canyon.png`](../art-tests/terrain/previews/in_game_canyon.png): units at a cliff's edge, on stairs and in the air, with matter patches, one run dry;
  - [`in_game_canyon_moon.png`](../art-tests/terrain/previews/in_game_canyon_moon.png): units above and below a south face;
  - [`in_game_demo_moon.png`](../art-tests/terrain/previews/in_game_demo_moon.png), [`in_game_mesa.png`](../art-tests/terrain/previews/in_game_mesa.png): matches;
  - [`in_game_fog.png`](../art-tests/terrain/previews/in_game_fog.png): a player's fog.
- **Tests:** `map_art.rs` (every map has both pictures, each its map's size in 64 colours; the view is the picture's pixels), `a_match_is_drawn_on_its_maps_art` in `unit_art_tests.rs`, a patch's shadow in `shadows.rs`, and the test match's row in `play.rs`.

## The cave and the arena (2026-12-20)

Henry: "a muddy, underground one, and an abstract holographic arena one (can still have shadows, i'm thinking medium-to-light grey with black highlights and straight lines for texture. geometric shapes for decorations.)". The test paintings: "both look good".

- **Paintings.** Same steps as the first two themes, 30 windows each. The prompts (`MORE_THEMES` in `view.py`) say what each place is and swap the words the old prompt used for natural ground: the arena has "wall face", "straight edges".
- **Cave.** Wet dark-brown mud, pale packed-clay shelves, layered earth-and-rock cliffs, murky brown-green pools. Everything else as the first two themes. Props: rocks, pale and glowing mushrooms, roots, bones, puddles, slabs.
- **Arena.**
  - **Everything is drawn by rule** (`rules/panels.py`), with only the greys measured from the paintings (floor round 128, platform tops round 174, lines round 66 and 104). Henry asked for it "less like stone/concrete and more like a holographic arena", and picked hexagons from seven patterns shown him (2026-12-20: "F: hexagons"):
    - **floor and platform tops:** flat-topped hexagons 36 px across in one flat grey, a 1 px dark line between them, every third one a shade lighter (`LAYOUT = "hex"`);
    - **wall face:** flat grey, two grooves each with a lit edge under it, a seam every tile, the foot a little darker (`wall`);
    - **pits:** glossy near-black, the tile grid faint under the surface, straight streaks of light at 45° (`pit`);
    - **stairs:** no grain (`LOOK["arena"]["grain"]`).
  - **What was tried first** ([`../art-tests/terrain/PLAN.md`](../art-tests/terrain/PLAN.md)): quilting the paintings broke the panel lines and brought in pieces of stairs; panels of mixed sizes and shades, as painted, read as "natural stone tiling"; the other regular layouts and patterns are still in `panels.py` (`grid`, `plates`, `rows`, `graph`, `holo`, `octo`; the paintings' own way is `bsp`).
  - Straight-faceted edges, a lip for a rim, no bands in the water ([above](#the-rules-rulesbuildpy)).
  - Props: small cubes, pyramids, hexagonal blocks, rings and half-sunk balls, and flat markings drawn on the floor. Asked afresh on the hexagons (`ask="hex"`): the windows saved from the panels brought their panel lines with them.
- **In the game** since 2026-12-20 (Henry: "Add both"), as the first two are ([above](#in-the-game-2026-12-17)): back-door is in the cave and two-fronts in the arena by default.

## What's in git

- **Committed:** the scripts, the test maps, the old decoration sprites (`decor/`), and the previews, stored as indexed PNGs with no pixel changed. The game's copies in `crates/client/assets/terrain/` are the same files.
- **Local only** (`art-tests/terrain/.gitignore`), the way the sprites keep their `raw/`:
  - `raw/`: the paintings, their read-backs and Nano Banana's prop windows;
  - `sources/`: the keys;
  - `bakes/`: the ground layers and the bakes.
- To build on another machine, copy these over from the main checkout.

## Open

- **The moon's low-ground texture** has a few pale smears with hard edges, the same kind of blot `unblot` clears from its ice.
- **Shadows on the moon's ice** come out nearly black.
- **Rim stones** barely show against the moon's dark plateau tops after the colour cut.
- **In the game** ([above](#in-the-game-2026-12-17)), for Henry to say:
  - each map's own tileset;
  - the program's size: 108 MB with all 28 pictures built in. Each map in its own tileset only would be about 40 MB.
- **Units walk by tiles**, and the pictures smooth a plateau's outline and slide east-west stairs down by up to 36 px at the foot. In the pictures so far units stand right on both; a unit's shadow steps up or down at the tile's line, not at the drawn rim.
- **A run-dry matter patch** comes out near black: the sprites' colours have no mid greys for it.
