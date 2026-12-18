# Terrain: how the maps are drawn

Henry's brief and his first decisions are in [`art.md`](art.md#terrain-henry-2026-12-15). Every round, what he said of it, and Claude's measures are in [`../art-tests/terrain/PLAN.md`](../art-tests/terrain/PLAN.md). This page is the method as it stands (2026-12-17).

**Built so far:** four layouts, each in both themes (moon and prehistoric). Three are game maps: canyon, fords and causeways. The fourth, shapes, is the builder's test map of cliff, stair and water shapes. Results: [`previews/{moon,pre}_rules_*.png`](../art-tests/terrain/previews/).

**Not yet:**
- the game's other maps: back-door, demo, mesa and two-fronts;
- wiring the maps into the client.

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
| 3. Ground | `python rules/ground.py THEME MAP` | `bakes/layers/THEME_MAP_{L,H,W}.png`: low ground, plateau top and water, each quilted over the whole map with no edges (about 3 min a map). The cliff-face strip `bakes/layers/THEME_face.png` is cut from the paintings' straight faces the first time a map is built | none |
| 4. Build | `python rules/build.py THEME MAP --props=none` | `bakes/rules/THEME_MAP_bare.png`, the map without props, cut to 48 colours, and `THEME_MAP_ground.png`, where a prop may stand | none |
| 5. Props | `python rules/nbprops.py THEME MAP --win=1024` | `bakes/rules/THEME_MAP_nb_w1024.png`, the finished map | 13 to 20 calls a map |

**Cost:** steps 1 and 2 are once per theme. Step 5 is about 1,680 image tokens a call at 2K. All four layouts in both themes took 130 calls.

## The rules (`rules/build.py`)

- **Heights.**
  - Plateau tops stand FH = 36 px up. Low ground and water are at 0. A stair runs between them.
  - Wherever ground stands higher than the ground just below it on screen, its bottom pixels show as a wall as tall as the difference. That one rule gives cliff faces, a stair's side walls and each step's riser.
- **Edges.** Each plateau keeps its tiles' shape, smoothed. Every edge wobbles by a pixel or two, the same way wherever it's built.
- **Cliff faces.** The face strip is mapped along each face, its columns upright. Each column is shaded by how far it turns from the sun.
- **Rim stones** line every edge of every plateau top, except where a stair comes up. One outline runs round it all, and along the top of every wall.
- **Stairs.** They look like one kind whichever way they run. Henry: stairs that differed by direction looked "distractingly different".
  - Steps are 11 px apart, square to the way the stair runs.
  - Each stair is shaded as a slope lit by the sun: lighter going down toward it, darker going away. The top and foot steps are level ground.
  - No craters, pebbles or grass on stairs. Each step is mostly one colour of its own.
  - **Going down east or west:**
    - The back edge and the side wall come down as staircases.
    - A flat rock slab runs along each step.
    - Beyond a plateau in front, the stair is seen at its own height and reaches below its tiles. The plateau in front keeps its square corner.
  - **Going down toward the camera:** each riser is the stairs' own stone in shade, not cliff rock, with the step's edge above it lit.
  - **Going down away from the camera:** only each step's edge, lit. No dark lines: a dark line under a step reads as a riser facing the camera, so the stairs read as climbing away. That was Henry's catch.
- **Water.**
  - The water's texture is lighter in three bands toward the shore, with a broken foam line at the edge.
  - The land beside it is darker on prehistoric earth (damp) and lighter on the moon.
- **Shadows.** Rays from one sun, up and to the left of the screen: 35° below the screen's x axis, 50° up. They fall on anything lower, stairs and water included.
- **Each theme's look** (`LOOK`): ink colour, shadow tint, foam colour, the shore's shade, whether stairs need grass cleared, and which texture layers get cleaned of light blots.
- **Cleaning painted textures.**
  - `dirt`: prehistoric stairs lose their grass.
  - `unblot`: on the moon, light blots in the ice and the plateau tops (shore dust quilted in from the paintings) are covered with the same ground from 24–140 px away.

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

The outputs are kept in `raw/props/`. Running a map again reuses them, so the size cap or the ground mask can be changed with no new calls. A new prompt needs a new `ASK` name, which is part of each window's file name.

[`previews/props_nb_with_units.png`](../art-tests/terrain/previews/props_nb_with_units.png) stands the game's units among the props, for size.

## What's in git

- **Committed:** the scripts, the test maps, the old decoration sprites (`decor/`), and the previews, stored as indexed PNGs with no pixel changed.
- **Local only** (`art-tests/terrain/.gitignore`), the way the sprites keep their `raw/`:
  - `raw/`: the paintings, their read-backs and Nano Banana's prop windows;
  - `sources/`: the keys;
  - `bakes/`: the ground layers and the bakes.
- To build on another machine, copy these over from the main checkout.

## Open

- **The moon's low-ground texture** has a few pale smears with hard edges, the same kind of blot `unblot` clears from its ice.
- **Shadows on the moon's ice** come out nearly black.
- **Rim stones** barely show against the moon's dark plateau tops after the colour cut.
- **The other four game maps** need steps 3 to 5: about 152 calls for both themes.
- **The client** doesn't use these maps yet.
