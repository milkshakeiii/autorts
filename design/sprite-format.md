# Sprite format: how the game takes in a skin set's art

Henry (2026-12-08), on how the main game should take in the art: "my first thought was sprite sheets. flying and ground are 2 different units ofc, and we can come up with a comprehensive index of what types of animations are possible pretty easily (and add to it later if needed)". Of Claude's proposal (a sheet per form, a manifest, a mask, the index below): "Yes, do it".

What a skin set is and what each sprite needs: [`art.md`](art.md), "Skin sets". How the sheets' animations were made: [`sprite-sheets.md`](sprite-sheets.md) and [`rigging.md`](rigging.md).

## Where it lives

- **Each skin set has its own folder** under `art/`. The current sets are [beetles](../art/beetles/), [dinosaurs](../art/dinosaurs/) (the raptor, ostrich, pterosaur, triceratops, sauropod and Kentrosaurus), [amphibians](../art/amphibians/), [robots](../art/robots/) and [aliens](../art/aliens/).
- **Each unit form** has five files:
  - `<name>.png`, the sheet;
  - `<name>.mask.png`, its colour regions;
  - `<name>.icon.png` and `<name>.icon.mask.png`, its icon and the icon's colour regions;
  - `<name>.toml`, its manifest.
- **A unit that flies is two forms,** each with its own sheet: `beetle1` on the ground and `beetle1_air` in the air. Each names the other (`air_form`, `ground_form`).
  - **A flier that never lands** has an air form alone, with no `ground_form` or `land`. The pterosaur's ground point is 24 px below its hanging feet. The tree frog's ground point is level with its lowest reach while working, 11–18 px below its feet in flight.
- **Each projectile** has a sheet and a manifest: `stone.png` and `stone.toml`.
- **Made by** `art-tests/nano-banana-sprites/sheets.py convert`, from wherever each animation was drawn. `sheets.py check` reads the sheets back against those sources, `sheets.py preview NAME` draws a sheet on a grid with its rows named, and `sheets.py regions SET` draws a set's standing pictures and icons beside their masks ([`beetles_regions.png`](../art-tests/nano-banana-sprites/previews/beetles_regions.png), [`dinosaurs_regions.png`](../art-tests/nano-banana-sprites/previews/dinosaurs_regions.png)). `sheets.py recolour SET` draws a set's standing pictures in a few of the game's team colours and skins, shaded as the game shades them ([`dinosaurs_recolour.png`](../art-tests/nano-banana-sprites/previews/dinosaurs_recolour.png)).

- The [tetrahedron rider](../art/aliens/tetra_rider_air.toml) is a 1×1 flying alien with an 11 px radius.
  Its [flight loop](../art-tests/nano-banana-sprites/previews/rider-actions.gif) lasts 32 frames at 10 fps.
  The holographic fist connects on the fifth pose. The ranged attack releases a team-coloured
  [dart](../art/aliens/tetra_dart.toml) on the fifth pose, travelling 15 px per tick.
  The rider waves goodbye and disappears over 14 frames, with a transparent final frame.
  In `autorts --sandbox` the rider starts at tile (28, 7) east of the alien lineup.
  Press G to preview the [hammer](../art-tests/nano-banana-sprites/previews/rider-job.gif) on the spot.

  A form may put a separate tool in extra rows of its own colour and mask sheets. In `[work.tool]`,
  `row` starts the rows in the same order as the work animation. Each drawn facing supplies one
  `[source_x, source_y, grip_x, grip_y]` per work frame. The first pair is the source of the light
  trail relative to the worker's ground point. The second pair locates the grip relative to the tool's
  impact point. Offsets are screen pixels, positive right and down. Mirroring negates both x offsets.
  The tool cell's `point` lands on the job. The match renderer joins the two sprites with the team
  colour and only the worker casts a shadow.

- The [dodecahedron guard](../art/aliens/dod_guard.toml) is a 1×1 ground alien with a 15 px radius.
  Each [animation](../art-tests/nano-banana-sprites/previews/dod-guard-actions.gif) has eight frames.
  The shield bash connects on the fifth frame. The ranged attack fires one
  [pentagonal shell](../art-tests/nano-banana-sprites/previews/dod-guard-shell.gif) on the fifth frame.
  It travels 13 px per tick and breaks into five pieces on impact. The shields, special, shell and impact
  use the team colour. The other two colours control the skin and jacket.
  In `autorts --sandbox`, the guard starts south of the giraffe beetle, east of the
  [cliff](../art-tests/nano-banana-sprites/previews/dod-guard-cliffs.gif).

- The [icosahedron mage](../art/aliens/ico_mage.toml) is a 1×1 ground alien with a 15 px radius.
  Its [glide](../art-tests/nano-banana-sprites/previews/ico-mage-actions.gif) loops over 48 frames,
  combining a 16-frame bob with a 24-frame crystal turn and a blink. The other actions have eight frames.
  The staff releases a single [pulse](../art-tests/nano-banana-sprites/previews/ico-mage-pulse.gif)
  on the fifth frame. The crystal, pulse and impact use the team colour. The player can recolour the skin and robe.
  In `autorts --sandbox`, the mage starts north of the skirmisher, east of the
  [cliff](../art-tests/nano-banana-sprites/previews/ico-mage-cliffs.gif).
  Set `relative_lift = true` under `[jump]` for a ground unit that hovers. The exporter measures
  foot heights in stand, walk and jump relative to the mean foot height of that facing at rest.
  The sprite anchor and the projected shadow stay in place.

- The [alien deaths](../art-tests/nano-banana-sprites/previews/alien-holograms.gif) work like a hologram
  losing its signal. The unit stays upright as scan lines break apart. Frames 5–8 have explicit empty
  shadow maps. The eighth frame is transparent so holding it leaves no body behind.
  Run `python -B sheets.py check cube_worker oct_skirmisher ico_mage dod_guard tetra_rider` from `art-tests/nano-banana-sprites`.

- The [octahedron skirmisher](../art/aliens/oct_skirmisher.toml) is a 1×1 ground alien with a 16 px radius.
  Its two floating octahedra and [needle](../art-tests/nano-banana-sprites/previews/oct-skirmisher-needle.gif)
  use the team colour. The other two colours control the skin and jacket.
  In `autorts --sandbox`, select the skirmisher north of the cube worker and send it across the
  [cliff](../art-tests/nano-banana-sprites/previews/oct-skirmisher-cliffs.gif) and back.
  The [action preview](../art-tests/nano-banana-sprites/previews/oct-skirmisher-actions.gif) shows
  walk, melee and ranged above special, work and death.
  Run `python -B sheets.py check oct_skirmisher` from `art-tests/nano-banana-sprites` to check the sheet.

- The [cube worker](../art/aliens/cube_worker.toml) is a 1×1 ground alien with a 12 px radius.
  The cube, its bolt and the impact use the team colour. The two skins recolour the alien and its jacket.
  The source sheets include eight projected shadow directions, even where the sprite itself is mirrored.
  Run `python -B sheets.py check cube_worker` from `art-tests/nano-banana-sprites` to check all 456 poses.
  In `autorts --sandbox`, select the worker east of the plateau, above the giraffe beetle.
  Send it onto the plateau and back to see the [jump](../art-tests/nano-banana-sprites/previews/cube-worker-cliffs.gif).
  The [action preview](../art-tests/nano-banana-sprites/previews/cube-worker-actions.gif) shows walk,
  melee (D), ranged (F), special (S), work (G) and death in reading order.

- The [giraffe beetle](../art/beetles/giraffe_beetle.toml) is a 3×3 ground unit with a 42 px radius.
  Its sheets and masks are source art. Run `python -B sheets.py check giraffe_beetle` to check them.
  The shell and dark joints use the two main colours. The team colour marks the neck, back, crossbow,
  bolt fletching and sword grips. Each facing has its own projected shadows, including the dropped crossbow.
  In `autorts --sandbox`, select it east of the plateau. Move it west across the cliff and back
  [to see the jump](../art-tests/nano-banana-sprites/previews/giraffe-beetle-cliffs.gif).
  Press D for two reverse-grip slashes,
  F for the [crossbow shot](../art-tests/nano-banana-sprites/previews/giraffe-beetle-bolt.gif),
  S for the blade salute or G for the repeating work gesture.

- The [Kentrosaurus](../art/dinosaurs/kentrosaurus.toml) is a 2×2 ground dinosaur with a 24 px radius.
  Its sheets and masks are source art. Each of the eight facings has its own projected shadow maps.
  In the interactive sandbox, select it west of the plateau. Press D for the tail sweep, F for the quill volley,
  S for the projected eye or G for the digging loop. Send it across the west cliff to test the jump.
- The dinosaurs' [triceratops](../art/dinosaurs/triceratops.toml) (3×3) and [sauropod](../art/dinosaurs/sauropod.toml) (4×4) use their sheets and masks as the source art. Both `sheets.py convert` and `sheets.py check` validate these in place. Run `export_demo.py` to repack the client atlas after edits.
- The [hammer toad](../art/amphibians/toad.toml) and [staff axolotl](../art/amphibians/axolotl.toml) are 1×1 ground forms with an 8 px radius. The [flying tree frog](../art/amphibians/treefrog_air.toml) is a 1×1 air form with a 14 px radius.
- The three 2×2 ground forms are the [axe bullfrog](../art/amphibians/bullfrog.toml) with a 16 px radius and the [fire salamander](../art/amphibians/salamander.toml) and [caecilian](../art/amphibians/caecilian.toml) with a 19 px radius each.
- The amphibian sheets and masks are source art. Run `python -B sheets.py check toad axolotl bullfrog treefrog salamander caecilian` to validate them. Each mask identifies the team band, body, and equipment or markings. The caecilian also uses the six team glow shades for its antennae.
- All six amphibians launch on frame 4, counting from zero. The toad spits, the axolotl casts an orb, and the bullfrog and flying tree frog send out distinct sonic rings. The salamander breathes a stream of fire over frames 4 and 5. The caecilian fires a [pulse](../art/robots/pulse.toml) from the flash between its antennae.

In the interactive `autorts --sandbox`, select the caecilian below the cliff, just right of the ramp.
Send it straight north onto the plateau and back down to try both jumps.

[Watch the caecilian jump up and down both sides of a ledge on Mesa](../art-tests/nano-banana-sprites/previews/caecilian-ledge.gif).

## The 2x2 robots

The [walker](../art/robots/robot2.toml) and [flier](../art/robots/robot2_air.toml) name each other as twins.
The [buggy](../art/robots/robot2_buggy.toml) is a separate ground sprite.
A change of unit kind uses the game's team-coloured whirl. The walker's own takeoff plays the landing backwards.
There are 11 landing frames facing E, NE and their mirrors, and 12 in every other direction.
The hover sits 24 px above the ground point. The buggy has no separate jump clip.

The walker advances by the measured stride of each facing. The buggy advances one drive pose per 2.75 px.
Its 16 poses cover 44 px, half a turn of the rear tyres and a full turn of the smaller front tyres.
The walker's welding loop, buggy punch and flier swipe have seven frames each.
All three forms fire the same energy bolt on frame 3, counting from zero.
The [walker](../art-tests/nano-banana-sprites/previews/robot2-walker-ranged.gif) raises its forearm to fire.
The [buggy](../art-tests/nano-banana-sprites/previews/robot2-buggy-ranged.gif) unfolds the arm beside its front wheel.
Each form has its own launch point per facing. The bolt and impact use the team glow colours.
Both ground forms have shadow maps for every pose in all eight directions, including the
[drive loop](../art-tests/nano-banana-sprites/previews/robot2-buggy-drive.gif) and the loose wheels after death.
The flier reaches down with its front discs to work. Its death ends on a fully transparent frame.

The first skin colours the body panels and the second colours the frame, joints and hubs.
Tyres retain their dark rubber. The team colour controls the stripes, rotor rings and light.
With `fit_icon = true`, the full south-facing silhouette and its mask fit inside a 48 px square with a 1 px margin.

The sheets and masks are source art. Run `python sheets.py check robot2 robot2_buggy` to check all three forms.
After changes, run `python export_demo.py` from `art-tests/nano-banana-sprites` with the local source art available.

## The two-wheeler and tank

The [1×1 two-wheeler](../art/robots/robot1.toml) and [3×3 tank](../art/robots/robot3.toml) are ground sprites.
Their radii are 12 and 31 px. The two-wheeler fires a pulse from each hand in turn on frames 2 and 4.
The tank fires from the cannon on frame 3. Its front panel delivers the melee hit and its pincers do the work.
Both jump with four airborne frames. The suspension jump takes 0.4 s in the air and the tank's thrusters give it 0.5 s.

An optional `[transform]` row on a ground sheet names the other ground sprite in `into`.
The two-wheeler owns the 12 frames from its standing pose to the tank's. The same frames play in reverse
when the tank folds up. The client follows the simulation's transform duration and switches to the incoming
form's skin and shadow footprint halfway through. Other ground pairs still use the whirl.
Choosing either sprite leaves the unit's abilities up to the designer.
[Preview both directions and the two specials](../art-tests/nano-banana-sprites/previews/robot1-to-robot3.gif).

Run `python sheets.py check robot1 robot3` in `art-tests/nano-banana-sprites` to check both source sheets.

## Megabeast siege mode

![Digging in, holding and packing up](../art-tests/nano-banana-sprites/previews/megabeast-siege.gif)

The [Megabeast manifest](../art/beetles/megabeast.toml) has a separate `[siege]` sheet,
mask and shadow sheet. It uses the same facing order and palette as the mobile form. The
client uses the dug-in pose for a ground kind with zero base speed and siege art. A mobile
unit that comes to a stop stays upright.

When both kinds use this sprite, the simulation's transform timer plays the 15 frames of
`dig_in` or `limber`. The 16-frame `dug_in` loop holds the bank in place. A deployed unit
dissolves in place on death. All four clips have independent height maps for all eight directions.

![Two deployed Megabeasts firing at one target in the client](../art-tests/nano-banana-sprites/previews/megabeast-missile.gif)

The stationary form's ranged and special **attacks** use `siege_fire`. Melee, ability casts
and the mobile form keep their regular combat rules. Frame 4 of the 11-frame clip releases
the central crystal, kicks up soil and starts the recoil. The crystal grows back during recovery.
The [spire missile](../art/beetles/spire_missile.toml) tracks the target for 22 simulation ticks
(about 0.92 seconds). Its hit, splash and on-hit effects resolve together on arrival. Mobile
crystal shots still take 18 ticks.

The client follows the projected arc at each tick. The first six rows of the projectile
sheet each hold 48 directions, clockwise from east. Two launch rows lead into full flight
and three progressively shorter views for end-on shots. The last two rows hold seven impact
frames and three trail sparks. The mask uses the same secondary material as the ridge.
The simulation needs only the release and travel timing from the manifests.

Run `python sheets.py check megabeast` with the original clips available to compare the
mobile poses and validate the supplemental art. `python export_demo.py` includes the
siege frames and their casts in the client atlas.

## The sheet

- **An RGBA PNG.** Every pixel is opaque or transparent, with no partial alpha.
  - It is full colour. The game's 256 colours are built from the sheets (below), as [`art.md`](art.md) decided: "the palette is built from the art rather than chosen by hand".
- **Fixed cells, no gaps.** Every cell is `cell = [W, H]` px. Row r, column c starts at (c·W, r·H).
- **One ground point**, `point = [x, y]`, at the same spot in every cell. It is where the unit stands:
  - for a ground form, its feet (not its lowest pixel: a tail can hang below them);
  - for an air form, the spot on the ground under it.
  - The game needs no offset per frame.
  - The cell is as wide on each side of the point (W = 2x + 1), so a flipped cell keeps its point.
- **Rows:** each animation takes one row per drawn facing, in the order `facings` gives (S, SE, E, NE, N). Its first row is its `row`.
- **Columns:** an animation's frames, left to right. A shorter animation leaves the rest of its row empty.
- **`mirror_west = true`:** the west side (NW, W, SW) is the east side (NE, E, SE) flipped, as Brood War did ([`art.md`](art.md)), and each launch point's x flips with it. A unit whose west side is drawn would list all eight facings and say `false`.

## The mask

- **The same layout as its sheet,** as a palette PNG. Its index is the pixel's colour region:

| Index | Region |
|---|---|
| 0 | none |
| 1 | the team band |
| 2 | main colour 1 |
| 3 | main colour 2 |
| 4–9 | team glow, from the dim edge (4) to the brightest highlight (9) |

Use 1 for a painted stripe or an unlit rotor ring. For a flash, use 4–9 on the pixels that light up.
The team choice supplies all six shades from [team-glow.toml](../art/team-glow.toml).
Blue lights up cyan. Neither skin changes the light. Mask index 0 leaves effects independent of team and skin choices.

The light has six entries for each side, whatever the creature. The mask index minus 4 selects
the shade directly, independent of the brightness of nearby pixels.

- **The regions are shown** blue, bone and violet, so the mask can be looked at.
- **A player's colours go on them** (2026-12-09). Henry: "let's try the two colors first. and don't forget the team color stripe of course (3rd color)". The team band takes the team colour, and main colours 1 and 2 take two skins the player picks for each unit. Each is shaded as it was drawn (below), and a skin not picked leaves its region as drawn. The rest keeps its colours.
- **The beetles' masks are found by colour** (`sheets.colour_regions`, *Claude's rules*), as in the options Henry chose from ([`beetles_recolour_options.png`](../art-tests/nano-banana-sprites/previews/beetles_recolour_options.png)):
  - **team band:** the saturated blue stripe (`check.py`'s team mask) and the paler blue along its edges. On the 1x1 its violet spots too. Henry, of the 1x1 showing no team colour from the front: "the spots on its shell and the stripe should both be the team color. if an image happens to have no or almost no shelltop showing, just leave it".
  - **main colour 1:** the bone shell, legs, horns and tusks, with the Megabeast's dark violet seams as their shading.
  - **main colour 2:** the violet crystals and the lilac wings. A speck of it (4 px or fewer) goes to main colour 1, since the shell's shading borrows the crystals' colours.
  - **kept:** outlines, the dark parts, the 1x1's tan belly and its tools.
- **The dinosaurs' masks are found by colour** too (`sheets.raptor_regions`, *Claude's rules*), from Henry's "1 skin, 2 gear" ([`art.md`](art.md)):
  - **team band:** the raptor's headband, the saturated blue and the paler blue along its edges, as the beetles' stripe.
  - **main colour 1:** the green hide, light to dark.
  - **main colour 2:** the brown leather harness.
  - **kept:** outlines, the pale belly, the katana, the black scabbard (dark under any colour), the eyes and the open mouth.
  - **The ostrich's** (`sheets.ostrich_regions`, *Claude's rules*): its scarf is the team band; the tan hide and its browner wings main colour 1; the dark reddish-brown bandolier strap main colour 2; kept, the outlines, the cream throat and belly, the bandolier's orange cartridges and the eye.
  - **The pterosaur's** (`sheets.pterosaur_regions`, *Claude's rules*): its painted crest is the team band; its skin, the ash-grey hide and the dark grey wings, main colour 1; the dark red chest harness main colour 2; kept, the near-black outlines and the wings' darkest edges, and its death's flames.
  - The triceratops has the team band on its frill, main colour 1 on its hide and main colour 2 on its leather harness.
  - The Kentrosaurus uses team colour for its collar and the projected eye. The two skin colours cover
    its hide and its plates. The quill projectile shares the plate colour and keeps a pale tip.
  - The sauropod has the team band around its neck, main colour 1 on its hide and main colour 2 on its harness and packs. The pale underside and flashes keep their colours.
  - A projectile can supply a `mask` for its shot and impact rows. It uses the same colour indices as a unit,
    including team glow levels 4–9. Index 0 keeps the source colour. The effects' colours are among their
    creature's own, and the exporter appends them after the other frames.

## Optional shadows

By default the client estimates a shadow from each frame. A unit can supply a ground
contact line or an exact cast in its TOML. Both use the existing terrain projection,
including ramps, cliffs and the death fade. They have no effect on the simulation.

### Ground contacts

For a vehicle with a sloping axle, a contact line can describe the ground under the
wheels in pixels, measured from the left edge of the moving feet band. This example
comes from the buggy before it switched to full shadow maps.

```toml
[shadow.contacts]
NE = [[-13, 13], [6.5, 0], [19.5, 0], [39, 13]]
```

Each pair gives the horizontal distance inward and the nonnegative setback above
the usual ground line. Supply at least two pairs in increasing horizontal order.
The client interpolates between points and extends the end values. The zero segment
keeps the near tread grounded. With `mirror_west`, the exporter measures the mirrored
view from the right edge. Detached pieces that settle have their own contact lines.

### Generated casts

For art generated from a 3D pose, a grayscale PNG can supply the level-ground shadow
for selected animations and facings. For example, a sheet covering three views could use

```toml
[shadow]
sheet = "example.shadow.png"
cell = [128, 96]
point = [64, 48]

[shadow.rows]
stand = { NE = 0, N = 1, NW = 2 }
walk  = { NE = 3, N = 4, NW = 5 }
melee = { NE = 6, N = 7, NW = 8 }
```

Use 8-bit grayscale, zero-based rows and the animation's frame order. The point
locates the unit's ground anchor in each shadow cell independently of the art crop.
Project each point at height `h` pixels by adding `(0.6873502 * h, 1.4812878 * h)`
to its screen position, matching the fixed sun in `shadows.rs`. Each covered pixel
stores the greatest casting height in half pixels, rounded and clamped to 1–255.
Zero is uncovered. Regenerate the sheet if the lighting direction changes.

Specify each facing explicitly, including mirrored ones, since the sun stays put.
A supplied row overrides estimation and contacts. An empty cell in that row casts
no shadow. Omitted rows retain the usual behaviour. The exporter packs the cropped
height bytes at the end of the atlas, outside the colour ramps. The client reads
them only for shadow projection.

## The manifest

A TOML file, like the game's data in `data/`.

- **At the top:**
  - `name`, `set`;
  - `form` (`ground` or `air`);
  - `size` identifies the slot in the set, from 1 for 1×1 through 4 for 4×4.
  - `radius`, the form's circle in the game in pixels: a third of its standing pictures' average width over the eight facings, or its flying loop's for an air form (Henry, 2026-12-11: "about 2/3rds of the drawn body"). `sheets.py` writes it; the game's client checks it against the atlas. A unit picks its form by name (`sprite` in the faction), and its circle and attack timing come with it;
  - `air_form` or `ground_form`;
  - `sheet`, `mask`, `icon`, `icon_mask`, `cell`, `point`, `facings`, `mirror_west`;
  - optionally `icon_head = [dx, up]`: where its head is facing south, in px right of the ground point and up from it, for a form whose icon would miss it (below). `fit_icon = true` is the other way to cut an icon (the robots').
- **Then a table for each animation,** named from the index below. Each has:
  - `row`;
  - `frames`: a count, or a table by facing where they differ (the 1x1's landing has 9 frames facing south and 10 in the rest);
  - `play`: `still` (one frame), `distance` (the walk, a frame per stride moved), `loop` or `once`;
  - `fps` gives the authored speed for `loop` and `once` clips. The default is 10.
    The Kentrosaurus plays its melee sweep at 20 fps and its ranged, special and work clips at 12 fps.
    The exporter records these rates in `ground_fps` for the movement demo and for work in matches.
    The simulation reads attack timing from the manifest and adjusts it for cooldowns.
- **The walk** has `stride`: by facing, the px moved per frame. The game advances a walk by distance moved, so units of any speed keep their feet planted ([`art.md`](art.md)).
  - Matches use the east stride in every direction. The sauropod has 16 poses at 1.65 px each, so one cycle covers 26.4 px. The unit's speed determines how long that takes.
  - `autorts --walks` shows each ground sprite. In the middle column the sauropod walks at 20 px per second, taking 1.32 seconds per cycle. The triceratops walks at 36 px per second, taking about 0.67 seconds.
  - Facing north and north-east the body hides the feet, so those take south's and south-east's measures (`export_demo.measure_stride`).
- **The jump** may have:
  - `apex`: how far above the cliff's top its arc peaks, in px. Without it, a jump rises just to the top.
  - `air_fps`: how many of its air frames show a second, so a taller arc hangs in the air. Without it, they play at its `fps`.
  - `ledge_clearance` sets the extra space in whole pixels at the foot of a south-facing cliff in the movement demo. When present, it also keeps the lowest pixels of the walk and the planted jump poses on the plateau. The caecilian uses 12 px at the foot. Its shape sets the upper landing 25 px inside the edge going north and takeoff 16 px inside going south. Omitting this field preserves the usual ground point placement.
  - `far_feet` is for a long body. Facing north or south, its lowest pixels show only one end of it, so this says how far its other feet (the front ones facing north, the back ones facing south) are from its ground point, in px read off the picture. They keep to the wall and the rim as its near feet do, and all of it stays on the plateau. The buggy's is 44, the Megabeast's 28, the salamander's 18, and 5 to 13 for the sauropod, caecilian, Kentrosaurus, triceratops and third robot. One with no jump of its own, like the buggy, has it beside its `radius`. Without it the salamander crouched over the rock face and landed half on it (Henry, 2026-12-25: "Salamander is pretty far off"). A new sprite that shows its length facing north or south needs it.
  - `side_clearance` adds space at the low end of east and west jumps, past the demo's sloping
    side cliffs. A match's are straight walls, and every sprite's low parts keep off those without it. The Kentrosaurus starts its
    climb 12 px farther back. On descent the landing also leaves at least 3 px between the trailing
    edge of every recovery pose and the cliff. The upper endpoint and vertical arc stay the same.
  - `rim_clearance` places planted feet at the visible east or west rim and leaves this many pixels
    between the wall and the full silhouette on the approach from below. The cube worker uses 4 px
    so the cube stays clear until liftoff. On a climb up a south-facing cliff, this value also sets
    the minimum extra approach distance at the base. Descent still uses `ledge_clearance` there.
  - **The rules go by `art/jumps.toml`**: for each ground sprite, how far from a cliff it takes off and lands and how many ticks it crouches, is in the air and takes to land, on each side of a cliff. It's worked out from the frames. After a new ground sprite, or a change to one's jump, landing, walk or standing pictures, write it again with `cargo run -p autorts-client --release --example jump_table`; a test fails until it matches.
  - The Megabeast's has `apex = 16` and `air_fps = 5`. Henry: "can you add more 'up' to the arc? aka make it a taller arc?"
- **In the game an attack is timed by its east facing**, whichever way the unit faces (Henry, 2026-12-13: "It's okay to lose a little faithfulness to the animation, the shot timing shouldn't depend on facing"; east, the side-on one, is *Claude's choice*, the sim's `art::TIMED`). A `strike` or `launch` table's other facings are for the picture: the game shows each facing's own frame on the tick the attack lands, playing up to it slower or faster than drawn. The most it's off is the raptor's slash facing north, drawn landing at frame 1 and landing with the east facing's frame 4, a third of a second later.
- **Melee** has `strike`: the frame its hit lands, or a table by facing. The raptor's slash lands at frame 1 facing north and at 3 or 4 the other ways, where each facing's swish shows (*Claude's read*). The ostrich's kick lands at frame 3, the first its leg is out straight, and at 2 facing north, where its foot shows above its back (*Claude's read*).
- **Ranged** uses `launch` for the release frame, or a table by facing. A travelling shot deals damage on arrival. Attacks with a visible projectile have two more fields.
  - `projectile`, the name of the projectile in the set.
  - `from`, a table of `[dx, dy, height]` by facing. The first two values locate the projectile's shadow relative to the ground point. The last gives its starting height.
  - **A burst** (the ostrich's pellets) also has:
    - `until`: projectiles keep leaving to the end of this frame, from the start of the `launch` frame;
    - `rate`: how many leave a tick (1.5: one, then two, by turns);
    - `from_other`: a second place, as `from`, and they leave from `from` and `from_other` by turns, `from` first (its two wing tips);
    - `spread`: each strikes up to this many px from the strike spot, scattered as the game likes.
  - **A sequence** uses a list of `launch` frames. For each facing, `from` lists one `[dx, dy, height]` per frame. The sauropod shares the dinosaur bolt and sends one from each side in turn on frames 2 and 4. The two share the attack's damage.
  - The Kentrosaurus fires one [quill](../art/dinosaurs/quill.toml) on frame 5 and one on frame 6.
    Each leaves a lit tail spike. The two share the attack's damage.
  - **Pairs** also supply `from_other` with one more position per frame. The pterosaur's `launch = [3, 5]` sends a bolt from each eye at once on both frames.
  - **In the game** (since 2026-12-12, the sim's `art.rs`, *Claude's choices*): a burst or the pairs share the attack's damage evenly between their projectiles. A burst throws `rate` a tick from the start of its `launch` frame to the end of frame `until`, fewer when the attack plays faster than its animation; the pairs throw two at once at each launch frame. The attack's effects come with its first projectile only, and when the target is gone before the rest leave, the rest are called off.
- **A projectile's manifest** has `kind = "projectile"`, `sheet`, `cell` and `point`.
  - **Row 0, `shot`:** its flight frames, each held by its middle.
  - **Row 1, `hit`:** its impact, held by the spot it strikes.
  - In matches, [target pixels](../crates/client/src/unit_art/targets.rs) keep projectiles, beams and their impacts on the body. For each facing the client finds solid pixels common to a walk or wingbeat and gives more weight to the interior than to thin edges. If an attack or other pose uncovers that point, the client picks a solid pixel in the current pose. Buildings use the pixels shared by their active frames. Burst spread still applies around the chosen point. Combat range, flight time and area effects use simulation coordinates.
  - **`flight = "straight"`:**
    - `speed`, in px a tick;
    - `strike_height` gives the height at which the impact was drawn above the sheet's ground point. The renderer offsets the impact by the difference between this height and the target pixel's height.
    - `turns = true`: the shot frames are headings, clockwise from pointing east. One frame serves every heading.
    - The hit plays a frame every `ticks_per_frame` ticks.
    - For fire breath, `stream_frames` in `[shot]` counts the attack frames that feed the flame, starting at launch.
      Its single shot cell contains a horizontal strip of eight colours from the outer edge to the hot core.
      The client draws the stream from the mouth to the moving front. The tail follows after the mouth closes
      and can overlap the impact. The whole stream counts as one shot.
  - **`flight = "lobbed"`:**
    - `ticks` in flight, its `apex`, and its `range` when fired at nothing;
    - `turns = false`: the shot frames are a tumble, a turn every `ticks_per_frame` ticks;
    - the hit plays at `fps`.
  - **`flight = "beam"`** draws a line from the emitter to the target pixel. At each pixel of the line, the renderer lays the shot frame's central column across the beam. The raptor's eye beam uses this flight type.
    - `hold`: for that many ticks it shows shot frame 0 on even ticks and 1 on odd ticks (its white core flickers), and the hit, a frame a tick, by turns.
    - `fade`: then, for that many ticks, it shows shot frame 2.
    - `turns = false`; the hit plays a frame every `ticks_per_frame` ticks.
    - It casts no shadow (*Claude's choice*): its `from` puts the shadow on the ground under where it leaves, which only sets where it starts.
    - In the game it does its damage as it leaves (*Claude's choice*, 2026-12-12); the sim keeps it `hold` + `fade` ticks after, following its target, only to be drawn.

## The animation index, version 1

Henry: "we can come up with a comprehensive index of what types of animations are possible pretty easily (and add to it later if needed)". From [`art.md`](art.md)'s list of what every sprite has, and what the demo needed to play the beetles.

**Ground form**, in sheet order:

| Animation | Plays | Notes |
|---|---|---|
| `stand` | still | One frame per facing; also its idle. |
| `walk` | distance | |
| `jump` | once | Crossing a one-tile cliff, made in place while the game moves the unit. A unit with an air form jumps by taking off and landing instead (Henry: "we can use take-off then land for jumping"). |
| `melee` | once | `strike` |
| `ranged` | once | `launch`, optionally `projectile` and `from`, plus `until`, `rate`, `from_other` and `spread` for a burst |
| `special` | once | Also casting. |
| `work` | loop | Building, gathering and repairing, one animation for all three as [`art.md`](art.md) has it, until a unit needs to show them apart (Claude's choice). |
| `death` | once | In matches the last frame stays for 3 seconds, fading pixel by pixel over the final half-second. |
| `transform` | once | Optional change to the named ground sprite, reversed for the return. |

**Air form**, in sheet order:

| Animation | Plays | Notes |
|---|---|---|
| `fly` | loop | Flying and hovering; also its idle. |
| `land` | once | From flying to the ground form's standing picture. The take-off is the landing played backwards. |
| `melee` | once | Against fliers only (Henry: "I don't think we'll allow air to melee attack ground"). |
| `ranged` | once | |
| `special` | once | |
| `work` | loop | On something on the ground (Henry: "I want air workers to be possible"). |
| `death` | once | The flier disappears in the sky. The tree frog evaporates, leaving its last frame transparent. |

**Set-wide:**
- a projectile and its impact for each ranged or special attack that throws something;
- an icon for each form, by default a 48 px square cut at full size from its first standing (or flying) picture facing south, across its middle, or for one taller than the square, its face and front legs. Henry picked this, "A: front, 1:1", of three styles ([`beetles_icon_options.png`](../art-tests/nano-banana-sprites/previews/beetles_icon_options.png)). It has a mask of its own, by the same rules.
  - A form whose head is at the top, out of that square, gives its head as `icon_head`, and the square is centred on it instead, reaching no more than 2 px above the picture's top. Henry, 2026-12-18, of the unit screen's sprite picker: "can we just get each thumbnail to include some kind of "head" - the sauropod's thumbnail only shows its legs", then "Add head points". The sauropod's and the pterosaur's have one; the rest show their faces as they are. Whoever adds a sprite looks at its icon, and gives it a head point if it needs one, shown marked on its picture. `sheets.py convert` cuts a converted form's icon (its head point is in `sheets.py`'s `ICON_HEAD`), and `sheets.py icon NAME` cuts a source sheet's again (its head point is in its manifest).

**Later, if needed:** a boat form (swimmers become boats on water: [`art.md`](art.md)), and an idle fidget.

**Not in the sheets**, because the game draws them itself: flier shadows, a projectile's shadow, and, per [`art.md`](art.md)'s proposal, the cloak shimmer, a worker's load, spell effects and the transform flash.

## The beetle set, as sheets (2026-12-08, the specials, the 1x1's work in the air, the Megabeast's jump, the icons and the main colours added 2026-12-09)

| Form | Slot | Has | Missing |
|---|---|---|---|
| `giraffe_beetle` | 3×3 ground | stand, walk, jump, melee, ranged, special, work, death | |
| `megabeast` | 3×3 ground | stand, walk, jump, melee, ranged, special, work, death | |
| (none) | 3×3 air | | the whole form (skipped for now; Henry: "we can skip the 3x3 flier for now") |
| `beetle2` | 2×2 ground | stand, walk, melee, ranged, special, work, death | (jumps by taking off and landing) |
| `beetle2_air` | 2×2 air | fly, land, melee, ranged, special, death | (no work in the air for now; Henry: "we don't need the 2x2 to have flying work for now") |
| `beetle1` | 1×1 ground | stand, walk, melee, ranged, special, work, death | (jumps by taking off and landing) |
| `beetle1_air` | 1×1 air | fly, land, melee, ranged, special, work, death | |

- **Projectiles:**
  - `crossbow_bolt`, one straight bolt from the giraffe beetle on frame 5 (zero-based),
    with 16 headings and a four-frame impact.
  - `crystal`, the Megabeast's, lobbed and tumbling;
  - `horn`, the 2x2's, straight, in 16 turns;
  - `stone`, the 1x1's, straight, one frame;
  - `beam`, the raptor's, a beam: three cross-sections and a two-frame spark;
  - `pellet`, the ostrich's, straight, one 2 px frame, fired in bursts;
  - `quill`, a straight spike with 16 headings and a four-frame burst on impact.
  - `bolt`, the pterosaur's, straight, an 8 px glowing bolt in 16 turns, fired in pairs.
- [Building sprites and reference demos](../art/buildings.md) cover the 25 designs, per-building selection, masks and animation timing.
- **Cells** (*Claude's measure*), from 47×40 px (the 1x1 on the ground) to 159×155 (the 2x2 in the air, whose landing reaches from its flying height down to the ground). The eight sheets come to about 3 MB.

## Matter crystals

[The matter sheet](../art/terrain/matter.png) holds four 32×32 cells from left to right.
The first is full. The second appears when a third has been gathered and the third when
two thirds have been gathered. Only the rock remains at zero. All four stand at the
middle of the tile's bottom edge. The game uses the starting stock in the map's resource
file and compares in milli-units, including for maps whose stock is indivisible by three.

Use the HUD's matter colours `#5AC8E6` and `#287896` on the mineable facets. These stay
cyan for both players. A projected work tool aims at one of these pixels on the facing
side of the current stage. The rest of the patch has a palette of its own, as a creature
does. [Compare the four stages on each tileset](../art-tests/nano-banana-sprites/previews/matter-stages.png).

## From sheets to the game

- **The pack step** turns every set's sheets into what the game loads:
  - one indexed atlas of every frame, cropped, and every icon, whole;
  - each creature's own colours (below);
  - an index of where each frame and icon is and the point it stands on.
- **For now that's `export_demo.py`:** it reads all four skin sets from their sheets (`sheets.load`) and the test units (the scout and the Dinosaur) from where they were drawn. It writes the movement demo's `atlas.png` and `sprites.txt`, which the game's matches draw from too.
- **The demo doesn't read these from the manifests yet:**
  - `fps`: it plays everything at 10 frames a second;
  - `strike`: `battle.rs` has its own;
  - the lobbed flight's numbers: `sprite_demo.rs`'s `SHOT_*` constants.
  - The main game would read them from the manifests (*Claude's note*).
- **The round trip** (`sheets.py check`, *Claude's measure*):
  - every frame's opaque pixels and colour regions come back the same as their sources';
  - every icon is the square its picture gives;
  - the ground point, now a whole pixel, moved at most 0.56 px;
  - the projectiles' launch points match within 0.1 px.
  - Rendered in the demo, a 50-second battle with the 1x1 drew the same pictures as before, except that in 4 of 21 sampled frames one unit sat 1 px higher.

## The palette and a player's colours (2026-12-09)

- **The shared 256 colours:** the game's own below 96 (the screens, the map, the blueprint screen's colours), the sprites' 160 from 96 up. The sprites began at 56 until the blueprint screen showed icons; the screen's own colours at 60 to 91 were inside them.
- **The maps' art is outside the 256** (2026-12-17; *Claude's*, and Henry kept it: "Keep as is"): a map's picture keeps 64 colours of its own, shown through entries 6 and 7 of the game's own (the ground, and the ground in a unit's shadow) and a second plane of the frame buffer: [`terrain.md`](terrain.md#in-the-game-2026-12-17).
- **Each creature keeps its own colours** (2026-12-25; *Claude's*). Until then all of them shared one list of 160, so every new set took shades from the ones before: with the fifth set each had 5 to 8 for its body, the raptor's olive hide came out grey-brown, and the team bands came out pale. [The art, the game before and the game after](../art-tests/palette-nearest/creatures_own_colours.png).
  - An atlas index from 110 up means another colour on another creature. `sprites.txt` lists them: `palette NAME`, then a `colour PART RRGGBB SHADE WEIGHT` for each, and `wears UNIT PALETTE`. Forms joined by a `transform` clip share a palette, since the clip is in the colours of both.
  - A creature has at most 66 unmarked colours, 40 of main colour 1 and 40 of main colour 2 (`export_demo.py`'s `OWN`). Art in more is cut to that many, each colour weighing the square root of its pixels, so a small eye isn't lost to a big shell.
  - **Indices 96 to 109 are the same on every creature:** the team band's eight shades and the light's six levels. A band pixel takes the shade nearest it in the game's blue, as the buildings' do, so draw bands in shades of (40, 80, 220).
  - Adding a set needs nothing kept for the older ones: the sample counts that did that for the shared list (`art/aliens/palette.toml`, `art/terrain/palette.toml`) are gone.
- **Each ramp colour has a shade:** its brightness against its part's mean on that creature, as drawn. A colour a player picks is shaded by it (the client's `colors::shade`, recolour.py's ramp): times the shade below the mean, and toward white above it, up to 0.7 of the way at the part's lightest. A skin not picked leaves the part's colours as drawn.
- **The screen's colours are fitted to what it shows** (`unit_art/colours.rs`). Of the 160 from 96 up, 16 are the two sides' team bands and 12 their lights, exactly; 16 are the cards' skins; and 116 are fitted to the creatures, skins, buildings and effects in this match, or on this screen (`Shown`). Everything is then drawn with the entry nearest each of its colours. A fit takes about 30 ms, once for a match.
  - In a match between two drafted decks, a part of a creature or a building is off by 2.5 on average (ΔE in Lab; 2 or so can just be told apart), and the worst part by 5 to 6.5. A creature by itself, as on the unit screen, is off by less than 1.5.
  - A screen that draws a creature adds it to its `Shown` (`Shown::form`), and draws it through its table (`Colours::form`).

- **In the demo** (`autorts --sprites`, `--sandbox`), the blue side's team band is the game's blue and the red side's the game's red. C and X cycle the blue side's main colours 1 and 2 through the eight skins and back to as drawn. The selection panel shows an icon for each kind selected, with how many, and under them the blue side's colours: [`beetles_colours_demo.png`](../art-tests/nano-banana-sprites/previews/beetles_colours_demo.png).
- **On the blueprint screen,** a unit's preview is its icon in the team colour and its two skins: the icon of the sprite it picks (since 2026-12-11; before, the beetle of its size). Beside the preview are a COLOR 1 row and a COLOR 2 row of skins. Clicking the picked one again goes back to as drawn. They're saved as the unit's `skin` and `skin2`: [`blueprint_colours.png`](../art-tests/nano-banana-sprites/previews/blueprint_colours.png).
- **Every form in seven colourings,** drawn by the client: [`beetles_colours_in_game.png`](../art-tests/nano-banana-sprites/previews/beetles_colours_in_game.png).
- **Henry passed the colours and icons:** "They pass".
- **Matches draw the dinosaurs too** (2026-12-12): the army builder offers `raptor`, `ostrich` and `triceratops` on the ground and `pterosaur_air` in the air. The triceratops uses a single bolt. `autorts --dinosaurs` shows the raptor's beams, the ostrich's bursts and the pterosaur's bolt pairs.
- The army builder also offers `toad`, `axolotl`, `bullfrog`, `salamander` and `caecilian` for ground units and `treefrog_air` for flying units.
