# Terrain art

Henry (2026-12-15): "i want to work on tileset/map art. I'd like it to look like pixel art like the sprites, but ideally a bit beautiful/artistic, not just blocky generic tileset stuff. SC: BW and Dune2000 are basically what I'm going for. we can have a scifi moonlike tileset and a prehistoric earth one for starters. there should be decorations and no obvious blocky tiling. I think we might be able to use nanobanana 3 for this."

## Round 1: Nano Banana 3 paints a screen from a layout key (2026-12-15)

- **The model:** `gemini-nano-banana-3` ("Nano Banana 3"), through `../nano-banana-sprites/gen.py`, so its calls share that call log. Asked at 4K it returns 5440×3060.
- **The key** (`layout.py`): one screen of a real map, 30×17 tiles at 32 px: low ground mid grey, the plateau light grey, cliff faces black, a ramp striped, water blue. Two stretches: the canyon's main ramp and cliff corner (`canyon 14 12`), and fords' small hill and river (`fords 44 28`).
- **The text** (`draw.py`, *Claude's*): the key's legend, then the tileset, then one of two style wordings: `pix` (a 1990s strategy game's pixel-art tileset) or `pre` (late-1990s pre-rendered strategy game terrain, a 256-colour palette). It names no game. 8 pictures, one call each.
- **As the game would show it** (`show.py`): shrunk to 960×540 by area, cut to 64 colours, with units standing on it at their real size, doubled as the window doubles it. [`moon_round1.png`](previews/moon_round1.png), [`prehistoric_round1.png`](previews/prehistoric_round1.png): 1 canyon `pix`, 2 canyon `pre`, 3 fords `pix`, 4 fords `pre`.
- **How closely each keeps to the key** (`show.overlay`, the key's edges in red over each picture, `previews/*_edges.png`; *Claude's read*):
  - Most cliffs and shores land within half a tile of the key. Prehistoric 1 moved its cliff a few tiles and turned it diagonal.
  - None drew the canyon's ramp as a ramp: a gap in the cliff, or a dirt path over it.
  - Moon 3, 4 and prehistoric 4 added a ramp to fords' hill, which has none: a way up that isn't there in the game.
  - Moon 1's plateau is the same grey as its low ground, so its height doesn't show.
- **NB3 draws on its own grid** of about 8 raw px, near 680 art pixels across a screen. The game's screen is 960, so each art pixel lands on 1 to 2 of the game's.

Henry, of round 1: "very pretty but I think we have to match the palette and resolution of the units. looks a little bit like crayon drawings ontop of monet currently".

## Rounds 2 and 3: at the units' pixel size (2026-12-15 to 16)

- **The key** (`round2.py`) now has a few of the game's units standing on it at their real size (anchor `in`), or shown beside it in a second picture at the same scale (`ref`). The text asks for pixel art in exactly the creatures' style: their pixel size, a few flat ramps of 3 to 5 shades per material, a 1-pixel dark outline round every rock, plant, bone and piece of wreckage, no blur or painterly texture, the low ground and plateau clearly different shades. Round 3 adds: water only where the key is blue.
- **NB3 draws on one of two canvases** and scales it up to 5440×3060: 640×360 (8.5 raw px a pixel) or 480×270 (11.33). `cut` finds which from where colour changes (the two score apart clearly) and takes the median of each cell's middle, so one pixel a cell.
  - Round 2's key was 704×396 game px: 5 of 8 on 640, so its pixels were 1.1 of the game's. Asking for "a 640 by 360 pixel canvas" brought that to 1 of 8; with a 640×360 key and without those words, 0 of 10. So round 3 is cut on its 480 canvas and shown a pixel to a game pixel. It then covers 15×8 of the key's tiles, not 20×11: its cliffs and rocks are three quarters of their size beside the units.
  - With the units in the key, NB3 keeps them in place (redrawn on its own canvas), with a small shadow under each. The real units go over them at their real size, where the key had them (the spot scaled with the cut), and hide them.
- **The palette:** the units' own colours (the sprite atlas's 96) can't draw the terrain: they have no neutral greys, so the moon turns beige and green, and the prehistoric ground orange. NB3's own colours already sit with the units': clean ramps, few shades. Cut to 48 colours a screen (median cut, k-means) it looks the same as full colour (mean error 1 to 3 of 255). So a tileset would have its own band of about 48 beside the units' 96, as the palette is built from the art.
- **Round 3** (`canyon3`, the canyon's main corner with its ramp): the ramps come out as ramps (a dirt or dust slope), and no water is added (puddles only). [`prehistoric_round3.png`](previews/prehistoric_round3.png), [`moon_round3.png`](previews/moon_round3.png) (*Claude's picks* of six each), up close: [`round3_closeup.png`](previews/round3_closeup.png).
- **Henry:** "yes the 2s 3s and 4s look pretty close to me". Then: "it will be a challenge to make the terrain look continuous with no hard lines between tiles, good luck".

## Next: any map from pieces (Claude's plan, put to Henry twice without objection)

A whole map painted screen by screen would drift from the map's walls (round 1: half a tile to a few tiles, and ramps that aren't there) and need a hundred or so calls a map, again for every change to it. So the pictures are the target look, and a script builds each map from pieces drawn in that look:

- **Ground** stitched from swatches by image quilting: overlapping patches cut along the seam where they differ least, so there's no square and no repeat.
- **Cliffs** drawn along each plateau's own outline, roughened, their face sampled from a cliff strip by distance from the rim, so corners and diagonals need no piece of their own.
- **Ramps, water and shores** the same way, from their own swatches.
- **Decorations** cut from sheets drawn on a flat background, scattered by seed, and over the seams.
- **Each tileset's own ~48 colours**, built from its pieces.

First: find the key size at which Nano Banana 3 draws a pixel to the game's.

## Round 4: the 480 key, a pixel to a game pixel (2026-12-16)

- A key of exactly 480×270 game px (15×8.44 tiles), units in it at their real size: **10 of 10 on the 480 canvas**, at 4K and at 2K. So one NB3 pixel is one game pixel, and 2K is enough.

## Texture by numbers: a map built from NB3's paintings (2026-12-16)

The plan above changed in one way: rather than ground swatches and a cliff strip drawn apart, NB3 paints **whole screens of real map keys** (with no decorations), and the builder copies from those paintings by the key's own labels. Cliffs, corners, diagonals and ramps come from where NB3 painted them, so they look as NB3 draws them.

- **Sources** (`tbn.py sources THEME N`): 46 windows of 15×8 tiles cover all 454 different 3×3 tile neighbourhoods on the seven maps; 30 cover 428. 30 paintings a theme, at 2K, all on the 480 canvas. Each painting's labels are its key's tiles.
- **Building** (`tbn.synth`): a 48 px patch a tile (the tile and 8 px round it), in rows, each cut into its neighbours along the seam where they differ least ([image quilting](https://people.eecs.berkeley.edu/~efros/research/quilting.html)). Candidates: spots in the paintings with the same 3×3 neighbourhood, spots of one class all over, and carrying on from the patch to the left or above in the same painting. Cost: the key's labels under the patch, whether the pixels look like their class (a mixture of Gaussians a class over all the paintings; NB3 drifts up to a tile or more from its key, and sometimes paints a cliff top as plain ground), reuse, and how well it overlaps what's there.
- **No tile lines**: two paintings rarely share a tone, so a cut between them showed as a blotch. Each painting's broad tone is first brought toward its class's shared tone (away from edges), and the finished picture is stitched in the gradient domain: it keeps every patch's detail, while tone differences across seams spread out over a wide area. Tones wider than a few tiles are pinned to the patches' own, so nothing drifts across the map.
- **Decorations** (`decor.py`): NB3 sheets on flat magenta with a raptor and a beetle for scale, cut out one by one (59 prehistoric, 50 moon). Purple fringes on the outlines take each one's darkest colour. `place.py` scatters them by seed: tall ones only on cliff tiles in front of a face, so a unit never stands behind one; small ones in clumps on open ground, away from ramps, water and building spots, each wholly on one level.
- **The whole canyon** (128×96 tiles) takes about 5 minutes; then it's cut to its own 48 colours (`bake.py`).
- **The test**: the canyon window that one painting was made from, built without that painting: [`pre_canyon_built_vs_painted.png`](previews/pre_canyon_built_vs_painted.png). The built one keeps the key's walls exactly; NB3's own painting of that key moved the plateau a few tiles.
- **Moon**: 5 of its 30 paintings set the plateau lighter than the low ground, against the other 25, and kept the key's own greys; those are left out. Its east-facing cliffs come out as a thin line, and its ramp smears: not yet as good as the prehistoric.

### Henry on the built screen (2026-12-16)

"three and four look pretty good yes". The ground and the decorations look good. Two cliff problems:
- The lone wall tile at the top of the diagonal "kind of looks like a tiny ramp instead of a cliff".
- The diagonal cliff's steps "look like they're different heights and partially obscuring each other, rather than just looking like a continuous cliff of the same height like the painting does".

**Why** (*Claude's read*): the map's diagonal walls are a staircase of wall tiles, and NB3 paints a staircase key either way: one smooth diagonal cliff (the canyon 40,20 painting) or a row of stepped pillars (canyon 70,60). The builder had copied almost the whole diagonal from the stepped one.

**Fix**: the keys are drawn smoothed (`tbn.SIGMA` = 16 px: each class's tiles blurred, the strongest wins), so a staircase reads as one diagonal band and a lone wall tile as the rounded end of one; the builder matches against the same smoothed classes. The paintings are drawn again from those keys (`src2_*`, `key2_*`). This first needs the Gemini account's prepaid credits topped up: the first two calls came back "prepayment credits are depleted".

### The cliffs redrawn (2026-12-16)

- 30 prehistoric paintings again from smoothed keys (`src2_pre_*`), all on the 480 canvas. Every diagonal is now one continuous cliff.
- The builder's classes split the wall three ways (`tbn.faces`): **face** (plateau right above it, so the camera sees its face), **top** (plateau south of it: the face looks away, and the plateau runs to a rim), and **side** (the rest). Without the split, the look model pushed every wall pixel toward face texture, and a cliff facing away read as a raised wall. NB3 draws those away-facing edges as a darker rim band, and so does the build.
- [`pre_canyon_cliffs_before_after.png`](previews/pre_canyon_cliffs_before_after.png): the screen Henry saw and the canyon's long diagonals, before and now. The whole map is `bakes/pre_canyon.png`; the old one is kept as `bakes/pre_canyon_v1.png`.
- The moon's paintings are still from the old keys.

### Henry on the wider view (2026-12-16)

He circled four places on [`pre_canyon_centre_before_after.png`](previews/pre_canyon_centre_before_after.png): the top-left corner where the diagonal starts (a skull on a stub of wall), the top-right corner (a post), and both halves of the lower plateau's west wall (a ridge standing apart from the plateau, with its tip as a pillar). Then: "there also appears to be a shadow along the NE edge of the lower triangle that doesn't make sense".

**Why** (*Claude's read*): every game wall tile went into the keys as a black band, and NB3 paints black as rock wall. On a plateau's south side that is right: it's the face the camera sees. On its west side it stood up as a ridge with a trench behind; where a wall tile sticks out past the plateau (the corners, the lower plateau's tip) as a post; on its back (NE) side as a dark band. NB3's own painting of the lower plateau's tip (`src2_pre_canyon_34_28`) has a rock wall round the plateau like a crater's rim.

**Fix: keys drawn as the camera sees the plateau** (`view.py`):
- Walls count as the plateau they belong to (smoothed at 24 px, so the staircases' skipped steps don't wobble; a wall the smoothing would wipe out keeps a rounded blob).
- The **face** is the plateau's bottom 36 px wherever low ground or water lies straight below: one height everywhere, only on south sides.
- The plateau's back and side edges are its **rim**: 5 px, a thin black line in the key; the legend tells NB3 it's a crisp rocky lip with the low ground right behind it, no wall, ridge, trench or shadow band.
- Tried on two canyon windows with and without the rim line (`viewa_*`, `viewb_*`): without it NB3 rounded the plateaus into blobs; with it the lower plateau keeps its tip, its west side shows a cliff seen at a slant, and its back edge is a plain lip. So the line (`viewb`).
- The builder (`tbn.KEYSET = "viewb"`) matches the same classes: low, plateau top, face, rim, ramp, water.
- Decorations: a tall one stands at the foot of a face at least 24 px high (no more on corners' wall stubs); a small one only where the sprite and 3 px round it lie over one class as drawn.
- 30 prehistoric paintings from the view keys (`viewb_pre_*`), all on the 480 canvas. Every plateau shows its face only on its south side.
- Building without the posts showed one more thing: three paintings have water where their keys have none (two pools in the corners of `back-door_96_16`, one each in `demo_34_42` and `fords_74_42`), and a patch of it landed on dry ground west of the lower plateau. `Library.no_stray_water` leaves out what the look model is sure is water away from the key's water.
- Builds: `bakes/pre_canyon_v2.png` is the one Henry circled, `_v3` the first from the view keys (with the stray water), `pre_canyon.png` the latest. [`pre_canyon_centre_v3.png`](previews/pre_canyon_centre_v3.png): the same view, what he circled beside the new build.

### Henry on the view-key build (2026-12-16)

"looks a lot better. there are just a few spots where I'm not sure why the cliff has extra "ramps" or connections to the ground. also, I'd want to see some more shapes of cliffs before signing off since I don't know how the algroithm handles different shapes. and water." He circled five: the top-left where the diagonal starts, the upper plateau's north edge beside it, its NE corner, the lower plateau's tip, and a spot on the lower plateau's west ramp.

**Why** (*Claude's read*, from the spots up close): at four of them the plateau's edge has no lip for a stretch and its red runs out onto the low ground, so it reads as a slope down; at the tip a loose lump of plateau sits above it; on the ramp a piece of cliff face lies in the middle of it. All from one thing: the builder matched each painting by its *key*, and NB3 moves a plateau a tile or more from its key, grows or shrinks it, once by five tiles (`canyon_40_20` painted the plateau reaching far west of where its key had it). Plateau ground was copied onto what the key, not the painting, called low ground.

**Fix: every painting read back by NB3** (`readback.py`):
- Telling a painting's classes by colour failed: some paint the low ground the plateau's red, some put grass on the plateau. Which ground is raised is a reading of the picture.
- So NB3 is shown its own painting (the 480 cut, ×4) and asked to recolour it into a flat key of the same layout: plateau top light grey, cliff faces black, low ground mid grey, ramps yellow, water blue, the creatures magenta. Across 30 paintings its edges fall on the painting's own (the best shift to the painting's edges was 0 or 1 px). One call was refused as "prohibited content" and went through when asked again.
- The read-back key, specks and creatures filled from round them, with the rim drawn round the plateau's top as `view.py` draws it on the map, is what the builder matches (`Library.read_paintings`).
- One painting is left out (`tbn.LEAVE_OUT`): `canyon_32_54` gives its low ground the plateau's red, and read back as low ground it would lay plateau-coloured ground on low ground.
- **Matching by shape, not by key**: a tile's candidates are no longer spots whose key had the same 3×3 tiles, but the spots in any painting whose read-back classes are shaped most like the tile's (each class's share of 8 px cells, a coarse search over ~146,000 spots, then the closest nudged 2 px either way). So a shape no key had still finds the stretches of painting that look like it.
- A test build of the corner he circled: the north edge and corner have their lip all along, the tip is a clean point.

**More shapes and water**: `shapes.py` draws a test map (`testmaps/shapes.txt`, 96×64 tiles; `layout.read` looks there after `maps/`): a round mesa, an L (an inner corner), a U opening south (a bay of faces) and one opening north (a bay of rims), thin ridges both ways, a diagonal running NE to SW (the canyon's run NW to SE), a lumpy plateau with ramps north and south, a lake with an island plateau, a plateau whose face drops into a lake, a winding river with a ford and a plateau beside it. Built with it: the canyon again, fords and causeways.
- **Water by depth**: the first builds of the shapes map, fords and causeways had pale shallows in the middle of lakes and rivers: any all-water patch could land on any water tile. Each pixel now also has a depth, how far inside its own class it lies (up to 48 px, `tbn.depth`), in the paintings as read back and on the map; a tile all of one class draws from spots as deep inside it as itself, and every candidate pays for depth that differs (`depth_w`). A lake now has a shallow ring at its shore and deep water in its middle. Depth alone put the shaded ground from a cliff's foot behind the lower plateau's back (NE) edge, the band Henry had pointed at; so a pixel also carries the class it lies nearest to (a face or a rim), and that must match too. Builds without it are kept as `bakes/pre_canyon_v5*`, `pre_shapes_v1*`, `pre_fords_v1*`, `pre_causeways_v1*`.
- Builds (prehistoric, with the read-back keys, shape search and depth by nearest class): `bakes/pre_canyon.png`, `pre_shapes.png`, `pre_fords.png`, `pre_causeways.png`. [`pre_canyon_centre_v5.png`](previews/pre_canyon_centre_v5.png) is what Henry circled beside the new canyon; the other three are whole maps in `previews/`.
- *Claude's read* of them: every edge in the shapes map follows the map, including the inner corner, both bays, the thin ridges, the NE-to-SW diagonal, the lumpy plateau's points, the island and the face dropping into the lake. Water has a shallow ring at every shore and no pale blotches. Left: ramps read as a patch of sandy slope rather than a clear ramp; where water touches a plateau's side (the shapes map's river), the water's edge is cut straight; ground right behind a back edge is bare, about 2 levels darker than the open ground (was 6).

### Henry on the shapes map (2026-12-16)

"looking pretty good. just a handful of inconsistencies here and there". He circled about twenty small spots on plateau back and side edges (the round mesa, the L, both U's) and one on a fords hill's back edge.

**Why** (*Claude's read*, his screenshots found in the bakes by matching, each spot zoomed): two kinds. A stretch where the plateau's edge has no dark outline and its top fades into the ground (the round mesa's NE edge, the fords hill); and places where two copied pieces of edge meet a few px out of line, as a jog in the outline, a dark wedge or a doubled line. The paintings' own edges nearly all have their outline (18 px without, of about 4,600 px of back and side edge in the 29 paintings), so it is the joining. Back and side edges are scarce in paintings of the game's maps, whose plateau edges are mostly faces, so the same few bits were reused at different offsets.

**Fix**:
- Where what's laid meets a new patch near one of the map's edges (rim, cliff foot, shore), differences count 9 times (`edge_w`), and the closest six candidates are tried a pixel either way (the spots lie on a 2 px grid). A test build of the shapes map's top row closed most of the jogs.
- More edges to copy from: 16 new paintings of the shapes map's mirror image (`shapes2`, east for west, so the builder never sees `shapes` itself), windows chosen one by one for the most back and side edge (`view.rim_windows`; `python view.py rims pre b shapes2 16`), read back as the others. 45 paintings in all. In a few, NB3 painted a cliff face on an edge the camera wouldn't see; read back, those are faces, so they're only copied as faces.

**Result** (bakes `pre_{shapes,canyon,fords,causeways}`; the builds he circled are kept as `pre_canyon_v6`, `pre_{shapes,fords,causeways}_v2`): the circled spots now have a continuous scalloped outline (`previews/pre_shapes_top_left.png`, `_top_right.png`, `pre_fords_hill.png`, his build above, the new one below). The dark blob by the north-opening U's NE corner is gone, and the ramps came out as stepped dirt slopes. Still soft: the bottom of the north-opening U's bay, a short stretch without outline.

### Henry on the 45-painting build (2026-12-17)

He circled about a dozen more spots: bumps and gaps in the rims of the mesa, the L and both U's, and a ramp's top corners. He marked one as "intentional?": the N-S ridge's east edge simply fades into the ground (it isn't intentional). His words: "there are still a lot of issues, I'm not super confident in the current approach. will we need to go through the 1-by-1 corrections for moon too? perhaps we should build things in a more algorithmic pattern with tiles we understand ... ideally we could do shadows algorithmically based on a sun angle".

**Claude's read**: copying pieces of paintings fixes edges only where the paintings happen to hold a piece that fits. Every round turns up new spots, and the moon would need its own rounds. Shadows were never modelled: each copied piece kept whatever shadow NB3 painted.

**Test: edges by rule** (`rules/`; scratch copies, not wired into bake.py). For the shapes map's top row:
- **Ground.** Plain low ground and plateau top come from the paintings as before, each as one layer with no edges (`tbn.synth(labels=...)`, all `L` or all `H`).
- **Edges.** Every plateau edge gets a 1-2 px wobble, the same wherever it's built (seeded noise near edges only). The faces are worked out again from the wobbled outline.
- **Faces.** The paintings' 17 straight runs of face (`rules/strips.py`, as read back) are chained with cuts into one 714 px strip. It's mapped along each face, columns upright, by distance along the foot. Each column is shaded by how far it turns from the sun.
- **Rim stones.** Stones 9-17 px wide line every edge of every top, but not where a ramp comes up. Each stone is lit on the sun's side, darker on the far side, with a crack where it meets the next and a 1 px outline round the lot.
- **Ramps.** Steps square to the way the ramp runs, 7 px apart, from the top's colour down to the ground's.
- **Shadows.** Each top's footprint (the top moved down by the face's height) is swept away from the sun. The sun is in the upper left, 35° below the horizontal on screen and 50° up; a ramp casts shadow by its height. Shadows fall only on ground lower than whatever casts them.

Previews: `previews/pre_shapes_rules_{left,right,mesa}.png`, with the current build above and the test below.

### Building by rule, all four maps (2026-12-17)

Henry: "rules look WAY better. only issue is the E/W ramp but we can iterate on that. this is a relief." So the rules are now the builder: `rules/build.py THEME MAP` writes `bakes/rules/THEME_MAP.png`, decorated and cut to 48 colours as before. `rules/ground.py THEME MAP` builds its plain ground layers first (`bakes/layers/`, about 3 min a map).

What changed since the test:
- **Heights.** The map is now heights: plateau tops FH (36 px) up, low ground and water 0, a ramp sloping from FH to 0 along the way it runs (away from the side of it with the most plateau beside it). Wherever ground stands higher than the ground just below it on screen, its bottom px show as a wall as tall as the difference. That one rule gives cliff faces, a ramp's tapering side wall, and the wall where a ramp is cut into its plateau. Rims and the outline go wherever ground drops 6 px or more. Shadows are rays from the sun over the heights, so they fall on anything lower, ramps and water included.
- **Plateaus smoothed with their ramps counted in.** Their edges run on smoothly where a ramp cuts them, then the ramp is cut out on its own tiles. Before, smoothing made the east-west ramp an egg with the plateau wrapped round under it.
- **A ramp running across the screen** is a band sloping down with it: its back edge drops as it descends, and what lay behind it shows there. Ramps are a trodden dirt path all the way up, with a lighter lip where they reach the top; running toward the camera they show steps.
- **Water.** The water layer's own texture, lighter in three bands toward the shore, a broken foam line at the edge, the land damp within 3 px of it.

Previews: `previews/pre_rules_{shapes,canyon,fords,causeways}.png`; the ramp, `pre_rules_ewramp.png` (what he saw, and now) and `pre_rules_canyon_ramp.png`.

Open: an east-west ramp reads as a cut, but its surface is flat (no steps or shading to show it descending) and its top end is a straight edge.

### East-west ramp: steps or shading (2026-12-17)

Henry: "try both and show me". `rules/build.py ... --ew=steps|shade|both` (default still `flat`); tries in `bakes/rules/pre_{shapes,canyon}_{steps,shade,both}.png`, side by side in `previews/pre_rules_ewramp_tries.png`.
- **steps**: the ramp's heights come down in treads about 11 px wide, the top one level with its plateau and the foot one with the ground. So the back edge and the side wall come down as staircases by the height rule itself, with no drawing of their own. Each tread's edge is 9% lighter, and the 2 px below each riser are darker, by more on a ramp going down away from the sun. No rim stones on a stepped ramp's sides, where one sat astride a corner.
- **shade**: the slope lit as a plane FH px high over its length (Lambert from the sun, a third of the light from the sky), against flat ground lit the same way. It comes out darker going down east (away from the sun) and lighter going down west, with a crease eased over 2 px at each end.

### Stairs: Henry's pick and his south side (2026-12-17)

Henry: "i think both should work but can we keep grass off the ramp and also the way the stars cut into the cliff doesn't look good on the south side. can we have the steps start farther south and maybe add flat rocks to the cut-in part? i'm not sure exactly how to make it look better but it's something with the perspective and the overlap with the cliff". `EW = "both"` is now the default; all four maps rebaked with it.
- **Perspective.** The whole band of a ramp running across the screen is seen at its own height, not just its back edge. So beyond the plateau in front of it, it reaches below its tiles by as much as it has come down, with its side wall under it down to the ground. Where a plateau stands in front, that plateau hides it, and keeps its tiles' square corner rather than its smoothing rounding into the ramp's way (the chamfer he circled).
- **Grass off.** The path is the ground layer with every grassy pixel (green/red over 0.82) replaced by dirt copied from somewhere 24 to 140 px away, and no olive left (green at most 0.8 of red). Sunlit ramps are lit by adding grey light rather than multiplying, so they come out paler, not yellow, after the 48-colour cut. Decorations keep 3 px off ramps.
- **Flat rocks.** A flat slab, 3–4 px, along each tread at its back, and at its front where a side wall drops under it. They're drawn with the rim stones, so lit and cracked the same way. No round rim stones on a stepped ramp's sides.
- On steps, the top tread and the foot one are level ground, so they aren't slope-shaded.

### The moon by rule (2026-12-17)

Henry approved the prehistoric stairs ("yes, they look right"). The moon is built the same way:
- **Paintings.** 30 new moon paintings from the same view keys (`viewb_moon_*`), and NB3 reading each back into classes. The first try stopped when the Gemini prepay balance ran out; Henry topped it up. Four paintings drifted too far from their keys to use, leaving 26.
- **Textures.** Ground layers `bakes/layers/moon_{map}_{L,H,W}.png`. The face strip `moon_face.png` is 19 straight runs from 11 paintings, 1,087 px.
- **Look** (`LOOK["moon"]` in `rules/build.py`): blue-grey ink (30,34,50), harder bluish shadows (×0.54/0.57/0.70), a frost line (226,236,246) round the methane ice, and frosted ground beside it (×1.08 rather than the prehistoric's damp ×0.86). No grass to clear from ramps.
- **Blots.** The ice and plateau layers had light patches of shore dust quilted in from the paintings, which showed as pale islands in the ice. `unblot` finds whatever stands, blurred, 16 (ice) or 14 (plateau) above the layer's median brightness. It fills each one with the same ground copied from 24–140 px away, feathered over a few px.
- Bakes: `bakes/rules/moon_{shapes,canyon,fords,causeways}.png`. Previews: `previews/moon_rules_*.png` and `moon_rules_closeups.png`.

Worth Henry's eye: the moon's stairs are the pale regolith with lit step edges, so they stand out against the dark basalt as pale stairs. The flat rocks along them are the basalt's colour and hardly show.

### Stairs up and down the screen (2026-12-17)

Henry, on the moon's stair going down north: "I don't get a very good 'steps' illusion from this". Then: "it might be the dark lines make it look like low-south high-north instead of what it should be". He was right. A dark line under a tread reads as that tread's riser facing the camera, so as stairs climbing away. The old stairs were also only stripes painted on a slope, with craters cut in half by them.

Now (`NS_STEP=22`, `ns_steps`), a stair running up or down the screen is treads, each its own surface at its own height:
- **Going down toward the camera** (south): the wall rule gives every tread a riser of cliff rock under it, its top inked, and the tread's lip above it lit.
- **Going down away from the camera** (north): the risers face away and none of them shows. Nothing dark goes there, only each step's nose lit (+22%, then +8%) against the tread beyond.
- **Sun shading.** Both directions get the east-west stairs' sun shading, as if the stair were a slope: lighter going down toward the sun, darker going away from it. The top and foot treads are level, and the foot tread fades into the ground across its width.
- **All stairs, both directions:** no craters, pebbles or cracks. The texture is blurred, each tread is 55% its own mean colour, and each gets a random ±4% tone. This also stops the colour cut speckling the treads.
- **Lightness.** North-south stairs drop the path's ×1.06: on the pale moon it pushed the treads to the top of the palette, where the lit noses vanished into them.

Henry, on that version: "pretty much but I think they will look distractingly different from the other direction". The stairs toward the camera had dark cliff-rock risers 6 px tall, inked, 22 px apart. The east-west stairs are pale stone, 11 px apart, with thin lines. So now:
- `NS_STEP = 11`, the same spacing as `EW_STEP`.
- **Risers facing the camera** are the stair's own unlit stone ×0.76, their foot row ×0.92 more, with no ink. The tread's lip above each gets +12% grey light. Risers are 3 px.
- **The away stairs' lit edge** is one row: +14% grey light, then 35% of the way to its own grey. Greyer, it stays one palette colour along its length; before, on the prehistoric map it broke into brown and yellow-ochre dashes.
- Nano Banana wasn't needed.

### Props by Nano Banana (2026-12-17)

Henry: "basically every prop that lands on a southfacing cliff breaks the illusion, and also we shouldn't have both drawn-in craters and placed-prop craters". Then: "take off all the props and tell nanobanana to place props that fit in well with the environment".

- **Bare bake.** `build.py THEME MAP --props=none` writes `_bare.png` (the bake with no props) and `_ground.png`, where a prop may stand: 1 = low ground, 2 = plateau top. That is flat open ground only, 3 px clear of faces, stairs, water and rim stones, and a tile clear of bases and minerals (M, E, 1, 2, B).
- **The calls.** `rules/nbprops.py` sends Nano Banana 3 a window at a time at 2x and asks for props that fit: only on flat open ground, no craters on the moon, and nothing else changed. It keeps the 2x2 grid exactly and changes about 2 colour levels elsewhere. Whatever changed by more than 40 (grown over its shadow by up to 6 px) is a prop. A prop is kept only if it lies wholly on one kind of open ground, well inside its window.
- **Colours.** The terrain stays exactly the bare bake. Props get up to 16 colours of their own on top of its 48, so violet crystals and rust keep their colour.
- **Trial on the shapes map.**
  - Three 512 px windows per theme, at 1K (1,120 image tokens each): 51 moon props and 45 prehistoric, none refused.
  - One 1024 px window per theme, at 2K (1,680 tokens): just as good. 48 and 40 props; the rule refused one fern and rock at a cliff edge.
  - All eight maps would take 128 calls with 1024 px windows, or 452 with 512 px ones.
- **Size.** Henry: "if some of the props are too big, it will look weird for the units to walk ontop of them". A 1x1 unit is 25–33 px across (toad 25x22, scout 28x27, beetle 33x30). The first prompt's props ran up to 60 px (moon boulders and machines) and 90 px (palms). The prompt now says a tile is 32 art px and a unit about one tile: no prop bigger than about half a tile unless it lies flat, and no trees, palms, boulders, logs, stumps, standing barrels, antennas or machines. A try at "a quarter of a tile" gave only pebbles. The backstop refuses a prop over 30x26 px, or 44x18 if flat, not counting its shadow.
- **The full run** (`--win=1024`, 2K, `ASK="half"`): 130 calls, none failed, 1,680 image tokens each. Kept per map: shapes 332/257 (moon/prehistoric), canyon 504/377, fords 509/461, causeways 387/345.
- **Refusals:** about two-thirds for ground (near bases and minerals, which the painting can't see, or touching an edge), a third for size.
- **One owner per spot.** Each spot belongs to the window whose middle is nearest, and a prop is kept only from that window. Before this, where windows overlap there were twice as many props, in bands every 960 px.
- **Outputs.** `bakes/rules/THEME_MAP_nb_w1024.png`, copied to `previews/THEME_rules_MAP.png`. `previews/props_nb_with_units.png` stands the game's units among the props.
- **Not props:** the moon's low-ground texture has a few pale smears with hard edges (fords, about 1150–1540 x 2620–3000). They are in the bare bake too, the same kind of blot `unblot` cleared from the ice.

### The other four maps, and into the game (2026-12-17)

Henry: "we should get the full terrain art working in the gmae".

- **Demo, mesa, back-door and two-fronts**, both themes, by steps 3 to 5 as they stood: 152 calls (16 a theme for demo, 20 for each of the others), none failed. Props kept per map (moon/prehistoric): demo 361/274, mesa 626/486, back-door 530/389, two-fronts 555/391. Previews: `previews/{moon,pre}_rules_{demo,mesa,back-door,two-fronts}.png`.
- **A stair drawn the wrong way.** Back-door's north-west ramp has plateau to its north and west and its low ground to the east; `ramp_ways` counted raised tiles on each side, cliffs included, found north and west alike and took north, the first it looked at. So the stair ran south, into its own plateau: [`back-door_ramp_before_after.png`](previews/back-door_ramp_before_after.png).
  - The rule now: a stair runs down from the side with plateau top beside it to the side with low ground beside it, as units walk it. A ramp that could run two ways stops the build.
  - Of the 34 ramps on the eight layouts, two changed: that one, and the shapes map's ramp at tile 80,42 (it ran south from two cliff tiles; it runs west now, down from the plateau it joins). Both layouts were built again; their prop windows were kept, so no new calls.
- **`export.py`** writes each finished bake as the game reads it: an indexed PNG in the map's own 64 colours, the same file as its preview.
- **In the game:** [`design/terrain.md`](../../design/terrain.md#in-the-game-2026-12-17). `previews/in_game_*.png` are the game's window.
- *Claude's read* of the game's window: units stand right at cliff edges, on stairs both ways and in front of south faces; the flat water and the blocks for energy nodes and buildings are what stand out now.

## Two more tilesets: cave and arena (2026-12-20)

Henry: "i'm looking for two more tilesets: a muddy, underground one, and an abstract holographic arena one (can still have shadows, i'm thinking medium-to-light grey with black highlights and straight lines for texture. geometric shapes for decorations.)"

**Test paintings** (`view.py test THEME b WINDOW...`): four windows of each, drawn from the same view keys as the moon and prehistoric ones, so they compare side by side. The wording is in `view.MORE_THEMES`; the earlier themes' prompts are unchanged.
- **Windows:** back-door_96_16 (the most water), two-fronts_6_28 (a stair), mesa_50_62 (cliff face and a stair), demo_40_32 (face, rim and stair).
- **cave:** wet dark-brown mud with ruts, footprints and puddles; a shelf of packed grey-brown clay and stone; layered earth-and-rock cliffs with roots and mud streaks; the water a still, murky brown-green pool.
- **arena:** a medium-grey floor whose only texture is straight black lines (panels of different sizes, seams, grooves); lighter platforms with straight edges and bevelled corners; flat walls ruled with lines; straight steps; the water a sunken pit of glossy black liquid with straight streaks of light. The water in each is *Claude's*.
- Shown as the game would show them by `rules/theme_tests.py`: [`cave_tests.png`](previews/cave_tests.png), [`arena_tests.png`](previews/arena_tests.png). 8 calls.
- *Claude's read:*
  - The cave reads as mud more than as underground.
  - The arena looks best where the plateau edges are straight (two-fronts). Following the map's smoothed outline, its platforms come out as soft blobs. By rule, the arena could have straight edges with 45° corners and no wobble.
  - Its floor's panel lines won't survive quilting from 48 px patches, so they may need drawing by rule too.

### Landings (2026-12-20)

Henry approved both looks: "both look good. only potential issue I see is these stairs which look like they should be flat on the bottom half. easiest fix would just to make that a flat "landing" area I think". He circled the arena painting's stair at two-fronts 12,30, which runs on past its cliff out over the low ground.

- **The rules drew it the same way.** That ramp is five tiles long: two cut into the plateau, three out on the low ground beside it. The steps were spread over all five. Of the 34 ramps on the eight layouts, 33 run one to three tiles past their plateau.
- **The rule now** (`landing_tiles`, `LANDING`): a stair comes down only along the part of its ramp with plateau top or cliff beside it, cut into the plateau. Every tile line past that is a landing: low ground, level, drawn as the ground. A ramp with no plateau beside any of it is all stair. In smoothing, a landing counts as low ground, so the plateau's edge no longer bulges out along it.
- **Before and after:** [`landing_ns.png`](previews/landing_ns.png) (stairs up and down the screen, as he asked) and [`landing_ew.png`](previews/landing_ew.png) (across the screen, where the part out on the low ground showed a sloping side wall he had approved). Built bare, without props.
- **The game:** `shadows.rs` slopes a unit's shadow over a ramp's whole run. With landings in the maps, it would need the same rule.
- **Henry on that** (2026-12-20): "the stairs-too-long thing was only a problem in the holoographic one because of the way the shape around the edges didn't make sense perrspective-wise. that said, your shortened versions all look pretty good. I'd need clear side-by-sides of all 4 directions to give fully informed feedback". So [`landing_4ways_pre.png`](previews/landing_4ways_pre.png) and [`landing_4ways_moon.png`](previews/landing_4ways_moon.png): each direction now and with a landing, cropped alike round the stair.
- **Henry's pick** (2026-12-20): "sure, let's switch to the short stairs, i think they might look slightly better overall". Landings in every direction (`LANDING` both on), on every map and theme. The game's unit shadows (`shadows.rs`) get the same rule.

### Building the cave and the arena (2026-12-20)

- **Sources:** 30 paintings and 30 read-backs a theme, as for the moon (120 calls). Run side by side, the two themes wrote the same view-key files and 11 cave calls were refused ("Unable to process input image"); the cave was run again alone.
- **Arena floor and platform tops by rule** (`rules/panels.py`). Quilted from the paintings, the panel lines broke at every patch and the platform tops picked up pieces of stairs. Now an 8 px grid split into panels of 24 to 64 px, each a tone near its ground's grey, a dark seam on its top and left, and now and then bolts, a tab, a slot, an inset line or a cut corner. The greys are measured from the paintings. With the tones as often far off as in the paintings, the whole map looked speckled; they keep closer now.
- **Arena edges.** Three tries on canyon, whose long diagonal is a little steeper than 45°:
  - corners cut at 45°, 12 or 15 px: the diagonal jogged a whole tile every few tiles, a sawtooth;
  - the tiles' outline simplified to straight lines: the diagonal came out straight, but which corners were kept hung on where the trace began, so the two mirrored pits came out as different shapes and fords' small platforms grew wings;
  - **kept:** the smoothed outline every theme uses, cut into straight facets within 2.5 px of it (`polygonal`). Straight diagonals, round ends in a few facets, mirrored features mirrored. The pit's shore has no wobble either.
- **Cave plateau tops** had pieces of cliff face quilted in from the paintings: dark crevices that read as little cliffs. `unblot` now takes a negative lift for dark blots; the cave's plateau tops are cleaned of anything 18 levels below their median. Moon and prehistoric tops have next to nothing that dark.
- **Props** (`nbprops.WORLD`): the cave's are rocks, pale mushrooms, a few glowing blue-green fungi, roots, bones, puddles and flat slabs, nothing standing tall. The arena's are Henry's "geometric shapes": small cubes, pyramids, hexagonal blocks, rings and half-sunk balls, and flat markings on the floor. 20 calls each on canyon.
- **Canyon shown to Henry:** [`cave_canyon_half.png`](previews/cave_canyon_half.png), [`arena_canyon_half.png`](previews/arena_canyon_half.png) (half size), [`cave_arena_units.png`](previews/cave_arena_units.png) (units among the props, at game size).
- **The old maps with landings:** all eight layouts in moon and prehistoric rebuilt and their props laid again from the saved windows, no new calls. Each saved window is now read against the window as it was sent, so a landing isn't taken for a prop.
- **All eight layouts in both new themes** built with props (14 maps more, about 280 calls): [`cave_maps.png`](previews/cave_maps.png), [`arena_maps.png`](previews/arena_maps.png); each map full size in `previews/{cave,arena}_rules_*.png`.
- **In the game** (2026-12-20, Henry: "Add both"): `export.py` copies the cave's and the arena's seven game maps into `crates/client/assets/terrain/` as it does the first two; `map_art.rs` builds in all 28 pictures, adds CAVE and ARENA to the TERRAIN row and `--terrain`, and puts back-door in the cave and two-fronts in the arena by default. The program is now 108 MB (70 MB before). Each tileset's shadow tint is its `LOOK` shade.

### Henry on the arena (2026-12-20)

He circled the dark band down the foot of a stair going down west: "this shadow doesn't look right to me. also, I think the arena map would look better if the lines are a little more uniform rather than being so "natural stone tiling"".

- **The shadow.** The arena's facets may stray 2.5 px from the smoothed outline. At the stair's foot the plateau's edge reached 1 to 2 px onto the landing; once the stair was cut out of the plateau, that sliver stood alone as a thin wall at full height, and its shadow lay down the whole length of the stair's two lowest steps. Now nothing raised stands on a landing (`smooth_map`). Plateau on landings before: arena 140 to 480 px a map; moon, prehistoric and cave 20 px on shapes, 4 on mesa, 29 on back-door, so those three maps were rebuilt in all three themes. [`arena_stair_shadow_fix.png`](previews/arena_stair_shadow_fix.png).
- **Panels, more regular:** [`arena_panel_options.png`](previews/arena_panel_options.png), the same stretch of canyon four ways (`panels.LAYOUT`): now (stone paving); A, one square panel to a tile; B, 2x2-tile plates, each whole, halved or quartered; C, rows of 2-tile plates offset by half. The regular ones keep their tones closer and their marks fewer and placed alike: bolts in each whole plate's corners, an inset line on one panel in eight.
- **Henry, on those:** "can you show me examples that are a little bit bigger, and try a more geometric pattern as well, is there a way to make it look less like stone/concrete and more like a holographic arena?"
  - *Claude's read of what read as stone:* each panel its own shade; scattered bolts, tabs and slots; grain on the stairs; and the parts still cut from the paintings, the wall face (blocks of mixed sizes) and the pit (it brought in odd box shapes).
  - **Four geometric patterns** (`panels.pattern`), one flat grey with exact lines on the tiles' grid: D, a graph grid (fine lines every 8 px, bold on every tile line, a mark where bold ones cross); E, the same with a light edge beside each bold line and faint scanlines; F, hexagons 36 px across; G, octagons two tiles across with a diamond where four meet.
  - **Also by rule for these:** the wall face (`panels.wall`: flat grey, two grooves each with a lit edge, a seam every tile) and the pit (`panels.pit`: near-black, the tile grid faint under it, straight light streaks at 45°). No grain on the arena's stairs (`LOOK["arena"]["grain"]`).
  - Each option on the middle of two-fronts, 28×20 tiles at 2×, one picture each: [`arena_floor_A.png`](previews/arena_floor_A.png) to [`arena_floor_G.png`](previews/arena_floor_G.png) (A to C as before, with the new wall and pit).
- **Henry's pick** (2026-12-20): "F: hexagons". The arena's floor and platform tops are hexagons (`panels.LAYOUT = "hex"`), its wall and pits drawn by rule (`ground.RULED["arena"] = "LHW"`, `LOOK["arena"]["face"] = "ruled"`). All eight arena maps redrawn and rebuilt; their props laid again from the saved windows, no new calls.
- **The arena's props asked afresh.** Laid again from the windows Nano Banana was shown with the old panels, they brought 30 to 90 short dark strokes a map with them: bits of the panels' seams it had redrawn, scribbles on the hexagons. So the arena asks again on its hexagon floors (`WORLD["arena"]["ask"] = "hex"`, the old windows kept), its prompt now saying hexagonal tiles and asking for markings in white lines only. About 145 calls. Every call came back HTTP 402, "Your prepayment credits are depleted" (1,401 billed calls in all), so the arena's maps stand without props for now: [`arena_maps.png`](previews/arena_maps.png), [`arena_hex_two-fronts.png`](previews/arena_hex_two-fronts.png).
- **Topped up, asked again** (2026-12-20): 140 calls, 1,541 billed in all. 2,508 props kept on the eight maps. The short dark strokes fell from 34 to 94 a map to 4 to 12, bits of the props' own outlines. [`arena_maps.png`](previews/arena_maps.png), [`arena_hex_two-fronts.png`](previews/arena_hex_two-fronts.png), [`arena_units.png`](previews/arena_units.png). The arena's seven game maps now come to about 1.7 MB.
