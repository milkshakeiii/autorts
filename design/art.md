# Art

Henry's decisions so far, then Claude's notes. Only the first section is decided.

## Decided (2026-12-04)

- Leaning towards Brood War style pixel art.
- Screen size: leaning toward 960×540, scaled by whole multiples.
- One shared 256-color palette, with a reserved band for player color customization. The palette is built from the art rather than chosen by hand.
- A unit's look is picked from a library of sprites, with color customization available.
- A player can only pick sprites that fit the unit's movement type and attack type. Size doesn't limit the choice.
- The sprite is scaled up or down to match the unit's size, as a form of customization like color.
  - *Claude's reading, to confirm:* the skin sets below change this bullet and the one above. Sprites are drawn per size, and every sprite has all three attack types, so a unit's size picks the slot and only ground or air limits the choice.
- The sprite library is 3D models, rendered down to pixel sprites at each unit's size and colors, the way Brood War's units were made. ("That sounds cool, let's do that.")
  - **Reopened** the same evening: "Maybe this is a reason to use pixel art." A subagent is researching whether Nano Banana can output sprite sheets that animate a full unit.
- The first playable gets a full attempt at art, with facings and animations, from whichever route passes the test: "it's AI generated, after all."
- **Henry is consulted on the real skins.** For the skins we add beyond the test units, ask Henry about theme, artistic direction and color palette before making them. The test units (Megabeast, Dinosaur, Airship) don't set the direction.
- **Test custom recoloring before going far into artistic design.** Player color customization should be tried on generated sprites first, since how well sprites recolor may shape the art direction and palette. The PixelLab test tried freely chosen team colors, plus one main material recolored per unit, by palette swap.
- **Attack animations don't carry their projectiles.** Henry spotted the Dinosaur's lightning bolt flying off inside its attack animation, which can't work in the game. Projectiles are separate sprites that the game moves to the target; the attack animation keeps the firing pose and a muzzle flash.
- **Flying units die in the sky.** "I think flying units will just have to burn up in the sky." Their deaths stay at flight height instead of falling to the ground.
- **A west-side facing can be its east-side twin, flipped,** as Brood War did. Henry OK'd it for the Megabeast's north-west walk. One-sided details swap sides, so it's judged per unit.
- **Walks get checked moving in the game world,** to see whether the cycles chain together.
- **Color customization covers a unit's main colors, not just the team band** (after the recoloring test): "I love being able to swap the main colors as well as the team band. Let's keep that and even lean into color customization more where we can."

## The first skin set: beetle-like aliens (Henry, 2026-12-05)

- **Theme:** "I think one set should be beetle-like aliens."
- **Body plans:** two-legged and four-legged, both to try. Six-legged too, "but I Think there might be some difficulty animation that". It was: PixelLab's template walk gave the Megabeast a different gait in each facing. One gait drawn from a rig built in 3D fixed it: Henry, on its eight facings, "looks pretty good" (one problem left, south's tusks, since fixed: "Yes, tusks fixed"). The route, for any unit whose animation must match across facings: [`rigging.md`](rigging.md). The sprite tests placed and jumped only two-legged units so far ([`sprite-sheets.md`](sprite-sheets.md), "Still open").
- **The Megabeast is the example:** "the megabeast was a good example, I like how well it took recoloring too."
- **Keep the crystals:** the Megabeast's crest of glowing violet crystal spines. Where they came from: Claude added them when writing the test's unit text ([`../art-tests/nano-banana-sprites/PLAN.md`](../art-tests/nano-banana-sprites/PLAN.md), 2026-12-04). Henry had asked only for "fancy-looking units like a megalisk or a dinosaur or an airship". "Like a rhinoceros crossed with a beetle" was Claude's too.
- **Still to ask Henry:** the colour palette, more of the look (shells, horns, mandibles, how alien), and the set's buildings.
- **The 2x2 beetle** (2026-12-06) is drawn to Claude's picks, put to Henry first: the Megabeast's palette (flat bone-white plates, violet crystals, one pure blue stripe), a horn and small mandibles instead of tusks, and stubby legs. Of its two turns, Henry picked the six-legged beetle with wing cases: "yeah a beetle with wings beneath its shell like a ladybug would be perfect" ([`sprite-sheets.md`](sprite-sheets.md), "Still open").
  - **Its ranged attack:** "it tips its whole body onto its front legs, opens its wings, and shoots a spike out of its nose."
  - **Its horn is a unicorn's:** "I'd actually like to change its horn to be straight and spikey like a unicorn's horn, so that it's more reasonable-looking to shoot it at things."
  - **It fires the horn level:** "the horn should point straight horizontal in the ranged attack."
- **Creatures that transform into flying versions of themselves** (Henry, 2026-12-06): "we need creatures that can transform into flying versions of themselves. that will cover the 2x2 flying beetle we need then too." The 2x2 beetle is the first: its wing cases lift and its wings unfold from beneath, like a ladybug's. Henry picked lilac wings, the colour of its crystals ("Lilac (3)"). It takes off from standing into its flying picture, and lands by the take-off played backwards. Henry: "the fact that you made a take-off actually solves jumping. we can use take-off then land for jumping. also a very nice touch for when the player transforms their ground beetles to flying ones." So a creature that can fly jumps by taking off and landing, and transforms with the same take-off.
- *Claude's note:* the Megabeast recoloured well partly because its materials were flat and distinct (bone-white plates, violet crystals, a pure blue stripe). Asking for that in every unit's text should keep recolouring easy.

## A dinosaur skin set, later (Henry, 2026-12-05)

- Henry: "I think I'm going to want a dinosaur skin set. Let's just start from scratch with new dinosaurs at that time, noting to ourselves that we may want to let their tails overflow the functional size."
- So the test Dinosaur's blunt tails (its walks and jumps facing east and north-east, and west and north-west mirrored) stay as they are. The set's dinosaurs will be drawn new.
- **Let the art overflow the footprint.** A dinosaur's footprint, the size the game moves and spaces it by, stays its size. Its picture's canvas should fit the whole body, tail and nose included, even where that runs well past the footprint. The test Dinosaur's 96 px canvas cut its tail and nose off, and PixelLab then drew every walk and jump from the cut pictures ([`sprite-sheets.md`](sprite-sheets.md), "Still open").
- Ask Henry about the set's theme, direction and palette first, as for any skin set.
- **It's the next set** (2026-12-09). Henry: "I'm thinking 'Dinosaurs with modern weaponry' as the next set. It will be one of the only sets with a 4x4 unit." Its five units:
  - **1x1:** "something ostrichy";
  - **2x2:** "the raptor with a katana";
  - **3x3:** "a triceratops";
  - **3x3 flier:** "a big pterodactyloid";
  - **4x4:** "the sauropod".
- **Held and mounted weapons.** Henry: "I'm hoping the main problem with held items was holding 2 items and operating them both with 4 arms? Hopefully a two-legged 'dinosaur' with a katana should be more standard for PixelLab to deal with. And most of the rest can probably be mounted on the dinosaurs rather than held." *Claude's read,* from the 1x1 beetle: its one-handed stick hit passed from text at the first try, and its two-handed slingshot took a rig and several redraws. A thin blade may lose its outline at pixel size, as the stick did until drawn as thick as the arm holding it. A mount on the back may hide in some facings.
- **Henry's picks** (2026-12-09), of options Claude put to him:
  - **The gear:** "Harness, no riders". Guns are strapped to a harness or saddle and fired by the dinosaur itself.
  - **A player's colours:** "1 skin, 2 gear": main colour 1 is the hide, main colour 2 the harness and the weapons' casings, and the team colour a band, as on the beetles.
  - **First to draw:** "2x2 raptor".
  - **Ranged attacks**, his changes to Claude's mounted guns: "1x1 what if it just points its wings and makes a sort of machine gun motion with no visible gun? 2x2 laser eyes, a bright beam. 3x3 cannon yes, 4x4 dual rocket launchers on like a big harness, flier: laser eyes but they're pulses isntead of a beam".
  - **The raptor:** "Half-upright" (torso tilted up, tail down and behind, arms free to swing the sword), "Scaly", "A headband" for the team colour, and "Light harness and scabbard". Claude's picks with them: an olive-green hide with a paler belly, a brown leather harness, a black scabbard, bright yellow eyes for the laser, and the blade drawn as thick as its forearm.
  - **Its masters:** ten drawn with nb-pixel (`raptor.py`), six facing south-east and four asked to face the viewer (they still face mostly right). They came out about 90 px across or about 45, so each is shown again 64 px across, a 2x2's footprint nose to tail (*Claude's choice*), beside the 2x2 beetle (59 px). Two headbands are too dark for the team test: [`raptor_masters.png`](../art-tests/nano-banana-sprites/previews/raptor_masters.png).
  - **Redrawn smaller and less cartoony.** Henry: "let's redraw it and ask for a more RTS unit style, less cartoony, and might have to prompt for fewer pixels, those were all too big". Eight more were asked for a 1990s strategy game's unit, realistic and serious, with small eyes and few pixels, at nb-pixel's "24x24" hint. Five came out 40 to 62 px across, two still about 87, and one 28. nb-pixel misread most of their grids, so each is cut on its own pixel, read by eye (*Claude's read*). They're shown as drawn, for Henry's pick: [`raptor_masters_rts.png`](../art-tests/nano-banana-sprites/previews/raptor_masters_rts.png).
  - **Is nb-pixel working?** Henry: "is the nb pixel pipeline working properly? something looks off." Checked 2026-12-09 (*Claude's read*):
    - The copy the scripts run is the same as naibihpma-arcade's origin/master, and it calls Nano Banana 2.1 at 1K as its README says.
    - Nano Banana no longer draws on the grid the README's table gives for a hint. Its own example at "24x24", which the table puts on pixels of about 20.5 raw px, came out on 32 twice (28 and 24 px across). The raptor at that hint came out on 10.2 to 32, three times over from call to call.
    - nb-pixel's own reading of the grid was wrong for most raptors: 3.2 raw px for a drawing on about 10 (270 px across), 32 for one on 16 (half its size). Its confidence was 0.25 to 0.65. The RTS round was cut on each drawing's pixel read by eye instead.
    - Some drawings mix two pixel sizes, outlines on one grid and fills on twice it, so no single grid cuts them cleanly.
  - **A patch extractor** ([`mixels.py`](../art-tests/nano-banana-sprites/mixels.py)), on Henry's idea: "I wonder if we can improve the pixel extraction by using a bfs that iterates over patches of one color (aka mixels) as nodes?" Henry: "Yes, prototype it". It smooths the JPEG's grain, splits the sprite into patches of one colour, and joins neighbouring patches of near colour over the graph of patches (12,000 to 37,000 patches of grain become 110 to 230). It reads the pixel from the shortest common run between patch edges. Each cell takes the patch covering most of it, with the thin parts of patches (outlines, straps, blades) counting more, and each patch keeps one colour. On 14 raw pictures (*Claude's measure*):
    - **Size:** right for all 14. It agrees with nb-pixel wherever nb-pixel read the grid, and with the beetles' own cuts: the 1x1's front at 33x31 against 33x30, and the 2x2's pick drawn 95 px across, as its masters were. nb-pixel misread 6, at 198 to 285 px across. It also showed two of Claude's reads by eye were half the pixel (rts_se_2 and rts_se_3, now corrected).
    - **At the drawn size,** with nb-pixel on the right grid, the two look alike. This one has fewer specks (pixels no neighbour shares a colour with) in 12 of 14, and a lower colour error against the raw picture in 11.
    - **Cut smaller than drawn** (to 54 to 64 px, as the 2x2 beetle and the first raptors were), it has fewer specks in all 5 (80 to 218, against nb-pixel's 111 to 382) and a lower colour error. Straps and headbands stay whole lines, and the 2x2 beetle keeps its violet crystals. Outlines still break in places, in both.
    - **Not built yet:** the walk patch to patch that would let the grid bend locally. The grid lines here bend only along whole rows and columns.
    - [`mixels_compare.png`](../art-tests/nano-banana-sprites/previews/mixels_compare.png), [`mixels_cut.png`](../art-tests/nano-banana-sprites/previews/mixels_cut.png).
  - **Redrawn in the beetles' recipe.** Henry: "well we want to match the style of the beetles. what did we use for those? those have 1-pixel dark outline, right?" They did: the beetles were drawn as the raptor's first round was, with nb-pixel's own prompt, our text ending in "1-pixel dark outline", a 32x32 hint, then cut to size. Beetles have no faces, and the first round's big eyes and grins were what read as cartoony (*Claude's read*). So eight more were drawn on that recipe, asking only for realistic proportions, small narrow eyes, a closed mouth and no expression (on Henry's "Yes, redraw it").
    - Each is cut by the patch extractor on its own pixel. Three came out about 85 px across and are cut 56 and 48 px across, since Henry found 64 too big. The other five came out 29 to 43 px across and are kept as drawn, as enlarging them would double some pixels.
    - [`raptor_masters_real.png`](../art-tests/nano-banana-sprites/previews/raptor_masters_real.png).
    - **Henry's pick:** real_se_8: "out of those I would go with #8". It was drawn 43x41 and is kept so (smaller than the 2x2 beetle's 59x54; its tail curls). Two legs, two arms, the katana in its hand and the headband clear (*Claude's count*).
    - **Same model as the beetles?** Henry asked. Yes (*Claude's check* of gen.py's call log): every beetle and raptor picture was drawn by `gemini-nano-banana-2.1` at 1K, square, through the same copy of nb-pixel (unchanged since 2026-12-04). The 2x2 beetle's pick (2026-12-06), the 1x1's (2026-12-07) and real_se_8 (2026-12-09) show the same model and settings. Only four early tests used another model (`gemini-3-pro-image`). The log keeps the model's name only, not Google's version behind it.
    - **Its turn.** Henry: "Yes, turn it". PixelLab's eight-way turn from real_se_8 as drawn, facing south-east on a 64 px canvas, cost 1 generation (`raptor.py turn`). Its text says the tail curls round, as the pick draws it (*Claude's choice*). [`raptor_turn.png`](../art-tests/nano-banana-sprites/previews/raptor_turn.png), [`raptor_turn.gif`](../art-tests/nano-banana-sprites/previews/raptor_turn.gif). *Claude's read*:
      - Every facing has two legs, the katana and the blue headband. South-east is the pick almost unchanged, as the 2x2 beetle's was.
      - South faces the viewer and north away. They score 0.59 and 0.58 straight (*Claude's measure*), between the 2x2 beetle's straight ones (0.66 to 0.76) and its flier's off ones (0.44 to 0.53); a sword on one side and the headband's trailing tails pull a straight raptor off its own flip.
      - South and north hold the katana in the left hand; south-east, east and north-east in the right. With the west side mirrored, as the beetles' is, the hand swaps there anyway.
      - North draws the tail curling out to its right rather than toward the viewer.
    - **Henry, of the eight facings: "They pass".**
    - **Its walk** (`anim_raptor.py`). It walks on two legs, so it uses PixelLab's own walking template, as the scout and the 1x1 beetle do. The rig in [`rigging.md`](rigging.md) is kept for gaits the template gets wrong (*Claude's choice*).
      - The standing pictures are the turn's five facings with the west side mirrored, so a west walk (the east one mirrored) starts from a standing picture that matches it.
      - Imported as a PixelLab character (0.25 generations), then the template walk in five facings (5 generations): [`raptor_walk.gif`](../art-tests/nano-banana-sprites/previews/raptor_walk.gif).
      - *Claude's measure:* the headband's team colour holds in every frame (51 to 76 px, against 62 to 78 standing), where the test Dinosaur's banner went dark. No frame touches the 64 px canvas's edge.
      - *Claude's read* of the frames, for Henry to judge in motion: facing south-east the katana swings down level mid-stride and the tail straightens. Facing north the walk draws the tail down behind it, not curled to its right as it stands, so it may jump as it starts walking.
      - **Henry: "south is not walking into the camera, it isn't south. other than that they pass".** *Claude's measure* agrees: how well each frame's outline matches its own flip averages 0.49 facing south, against 0.62 for its standing picture.
      - South is drawn again (1 generation a try): twice more from the template, and twice from text that says it faces and walks straight toward the viewer and never turns, as the 1x1 beetle's east held side on only from text. The text leaves the tail out, since facing south it should hide behind the body.
      - **Henry: "honestly I think that south can become southeast. the southeast one is more like east".** So the first south walk now plays facing south-east, and mirrored facing south-west (`DRAWN_AS` in `anim_raptor.py`), from south-east's standing picture. *Claude's measure:* that standing picture covers 0.44 of the walk's first and last frames, against 0.67 for the south-east walk drawn as such, so it may jump as it starts: the pick's tail curls, the walk's is held straight. [`raptor_walk_south-east.gif`](../art-tests/nano-banana-sprites/previews/raptor_walk_south-east.gif) plays both.
      - **South's four new walks** (4 generations), with the first: [`raptor_walk_south.gif`](../art-tests/nano-banana-sprites/previews/raptor_walk_south.gif). Straight on average (*Claude's measure*, standing 0.62): r2 (template) 0.65, r4 (text) 0.63, r5 (text) 0.61, r3 (template) 0.55, the first 0.49. *Claude's pick*, for Henry to judge: r4, which keeps its face, chest and katana toward the viewer in most frames (*Claude's read*); r2 turns a little in some, and r5 swings its tail and katana from side to side. [`raptor_walk.gif`](../art-tests/nano-banana-sprites/previews/raptor_walk.gif) now plays r4 facing south and the first south walk facing south-east.
      - **Henry: "They pass".** The walk is done: r4 facing south, the first south walk facing south-east.
    - **Its attacks, work and death** are drawn by PixMiniMax from text, each facing from its standing picture, 1 generation a facing, as the beetles' were (`anim_raptor.py draw`). Facing north and south the text first says which way it faces. The katana strike and the death are Claude's texts. Henry's picks:
      - **Ranged:** "Colored by the secondary color choice, but note that the beam itself should not appear in the animation", then "Actually maybe taking the team color is the best because those are brighter colors". So the beam is a projectile sprite of its own, in the team colour, as a projectile's mask marks the team band ([`sprite-format.md`](sprite-format.md)). The animation aims its head and jolts it, and its text names no beam or light, since what the text names may appear.
      - **Special:** "War cry".
      - **Work:** "Chops with the katana".
      - **Drawn,** 38 generations in all: 25 for the five actions in five facings, then 13 for redraws (*Claude's read*, Claude's picks, for Henry to judge):
        - **Melee, the katana:** the first draw. It raises the katana and slashes in every facing, with a white swish like the one the 1x1 beetle's strike kept. [`raptor_melee.gif`](../art-tests/nano-banana-sprites/previews/raptor_melee.gif)
        - **Ranged, the eyes:** r2 in four facings and r3 facing south. The first barely moved its head (2 to 6 px) and drew a flame facing south. r2 thrusts it 6 to 8 px, but turned side on facing south; south's r3 ducks its head 7 px toward the viewer and keeps facing it (*Claude's measures*). [`raptor_ranged.gif`](../art-tests/nano-banana-sprites/previews/raptor_ranged.gif)
          - Henry: "ranged NE needs a second look, he does an odd double-take. i'll pass the rest". So the strike, war cry, chop and death pass, and the eye shot in every facing but north-east (and north-west, its mirror).
          - The double-take was r2's "two quick jerks": facing north-east the head thrust out, snapped up, thrust out and snapped up again. Redrawn twice, 2 generations, with one thrust, a hold and one smooth return. *Claude's pick*, r5: it thrusts once and lifts its head back onto the standing picture. r4 hardly moved its head and ended with its tail stretched out. [`raptor_ranged_north-east.gif`](../art-tests/nano-banana-sprites/previews/raptor_ranged_north-east.gif)
          - Henry: "r5 passes". So all five actions pass.
        - **Special, the war cry:** the first draw, and r3 facing north. It throws its head back, jaws wide, the katana raised. Facing north the first and r2 turned the head round to show an eye and the mouth; r3 shows only the back of its head. [`raptor_special.gif`](../art-tests/nano-banana-sprites/previews/raptor_special.gif)
        - **Work, the chop:** the first draw, chopping in every facing. [`raptor_work.gif`](../art-tests/nano-banana-sprites/previews/raptor_work.gif)
        - **Death:** r2. The first bled facing south-east, east and north-east, though its text said "no blood"; r2 names no wound and bleeds nowhere. It falls onto its side and lies still. [`raptor_death.gif`](../art-tests/nano-banana-sprites/previews/raptor_death.gif)
        - What these taught about texts is in [`rigging.md`](rigging.md), "What the text names may appear".
      - **Its jump** crosses a one-tile cliff, made in place while the game moves it. It's drawn from text, as the two-legged test units' jumps were, and both of those passed Henry's eye (`run_pl.py` JUMP): it crouches, springs up with its legs tucked and lands. 7 generations. [`raptor_jump.gif`](../art-tests/nano-banana-sprites/previews/raptor_jump.gif)
        - *Claude's read* of the first draw: south-east, east and north-east hold. *Claude's measure* (`lift`): they rise 15, 13 and 10 px.
        - Facing south it rose 17 px, but the katana shrank to a stub in the air. It was drawn twice more with the text keeping "the whole long blade showing". Both kept it. *Claude's pick* is r3: it rises 13 px over four frames in the air, where r2 hops 12 px for three. [`raptor_jump_south.gif`](../art-tests/nano-banana-sprites/previews/raptor_jump_south.gif)
        - Facing north its lowest pixel lifts only 5 px. That's the tail, which hangs below the feet facing north, as the test Dinosaur's did. The feet clear the ground by about 8 px, a smaller jump than the other facings (*Claude's read*).
        - Henry: "it passes". He added a look note on every animation, the pixels by the katana's grip: "are they supposed to be a hand? can we give them some dark outline marks so that they look like part of the sprite? they don't read as part of the sprite to me right now, just weird pixels".
      - **The hand, outlined** (`anim_raptor.py` `outline`). The pixels are its hand on the katana's grip, facing south-east (and south-west, mirrored). That facing draws the hand, and in the chop the forearm, as light green skin with no outline where it meets the background; the other facings draw their hands outlined (*Claude's read*). Henry offered the fix himself, so it's done by script, as the 1x1 beetle's antennae were. No image model runs, and the frames as drawn are kept.
        - **The rule:** facing south-east, every skin pixel that meets the background, above the bottom 6 rows, gets a ring of the picture's own outline colour. It adds 15 to 34 px a frame, nearly all round the hand, plus a pixel or two at the tail tip and by the scabbard.
        - **Claude's tries,** by eye:
          - Outlining bare skin in every facing also thickened the toes where they meet the ground, in animations Henry had passed.
          - Only small patches of skin, or only skin near the blade, missed the hand where it reaches out from the body or away from the blade (the chop, the death after the katana falls).
        - Every preview is remade with it. Before and after, facing south-east: [`raptor_hand.gif`](../art-tests/nano-banana-sprites/previews/raptor_hand.gif).
        - **Henry: "it's too big though".** The ring takes in the corners, so it fills in round the fingers and joins them into one blob a pixel bigger all round. Two that keep the hand nearer its drawn size, for him to pick from (`anim_raptor.py` STYLES): [`raptor_hand_sizes.gif`](../art-tests/nano-banana-sprites/previews/raptor_hand_sizes.gif).
          - **Thin ring:** a ring outside without the corners. The hand stays light, a little bigger than drawn.
          - **Inside:** the hand's own edge pixels turn outline, so it keeps its drawn size. *Claude's read*: it reads as thin dark claws, with few light pixels left.
          - **Henry: "Inside".** Every preview is remade with it.
      - **Its sheet** (2026-12-10; Henry: "Yes, go on"): [`art/dinosaurs/raptor.png`](../art/dinosaurs/raptor.png) and its mask, icon and manifest, in the beetles' format ([`sprite-format.md`](sprite-format.md)). It is not in the game or the demo yet.
        - **Written by** `sheets.py convert raptor` from the draws `anim_raptor.py` USE picks, through `export_demo.unit_art` as the beetles' are, with the hand outlined facing south-east. `sheets.py check raptor` reads back all 456 frames with the same pixels and colour regions, the ground point within half a pixel. The beetles' sheets convert unchanged.
        - **Cell** 59x55, the ground point at (29, 49), the feet. Its feet are its lowest pixels standing in every facing, so no tail correction facing north.
        - **Walk strides** (*Claude's measure*, `export_demo.measure_stride`): 2.24 px a frame facing south and south-east, 3.00 facing east.
        - **Strike frame** by facing, where each facing's swish shows (*Claude's read*): frame 4 facing south and east, 3 facing south-east and north-east, 1 facing north, where the slash comes first.
        - **The ranged attack** has no projectile or launch frame yet: they come with the beam.
        - **The icon:** the south standing picture in a 48 px square, as the beetles'.
        - **Colour regions** (*Claude's rules*, from Henry's "1 skin, 2 gear"): the headband is the team band, the green hide main colour 1, the leather harness main colour 2. The belly, katana, black scabbard, eyes and mouth keep their colours. [`dinosaurs_regions.png`](../art-tests/nano-banana-sprites/previews/dinosaurs_regions.png) shows each standing picture and the icon beside its mask, and [`dinosaurs_recolour.png`](../art-tests/nano-banana-sprites/previews/dinosaurs_recolour.png) shows them in six of the game's skin and team colour pairs. The whole sheet: [`sheet_raptor.png`](../art-tests/nano-banana-sprites/previews/sheet_raptor.png). Henry, of the regions and the icon: "They pass".
      - **The beam, Claude's mock-ups** (2026-12-10; Henry: "Yes, the beam"): [`raptor_beam_options.gif`](../art-tests/nano-banana-sprites/previews/raptor_beam_options.gif), from `beam_raptor.py mock`. They show the raptor facing south-east, firing once at a 1x1 beetle.
        - **Drawn by script:** a beam reaches whatever distance the target is at, so it can't be one fixed picture. The script draws it as a pixel line, and the game would draw it the same way: a new kind of projectile, where the beetles' shots are one picture flying.
        - **Two motions:** *held* shows the whole beam at once for 7 ticks, then fades for 2. *Shot* sends its front out at 40 px a tick, holds it 4 ticks after it arrives, then pulls it in after it (*Claude's numbers*). Its white core flickers pale every other tick, and a small spark shows where it strikes.
        - **Two looks:** *thin* is 3 px, a white core with team-colour sides. *Bold* is 5 px, with a paler blue between the core and the sides. Here the team colour is the headband's blue.
        - **It starts at the eye,** on the first frame where the head holds still (*Claude's read*): frame 2 facing south, frame 1 the other ways. Facing north-east and north, the eye is hidden, so the start will be the front of the head.
      - **The beam, Henry's pick:** "held, bold". `sheets.py convert raptor` writes it as [`art/dinosaurs/beam.png`](../art/dinosaurs/beam.png) and its manifest, `flight = "beam"` ([`sprite-format.md`](sprite-format.md)). The raptor's manifest now names it, with its launch frame and start by facing.
        - **The beam:** three 5 px cross-sections (lit, flickering, fading) and a 7 px spark, a plus and a cross by turns. It is held 7 ticks, then fades for 2, and strikes 12 px above its target's spot (*Claude's number*: about a 1x1 beetle's middle).
        - **Its blues are the team band.** The paler blue was made a touch bluer than in the mock-ups, so the team band takes it (`check.team_mask`).
        - **Where it starts** (*Claude's read*): at the eye facing south, south-east and east, and their west twins. Facing north-east, it starts at the front of the face under the headband; facing north, at the top of the head. `sheets.py check raptor` reads every start back to the pixel on both sides.
        - **In the game's team colours** ([`raptor_beam_facings.gif`](../art-tests/nano-banana-sprites/previews/raptor_beam_facings.gif): the raptor firing at eight 1x1 beetles round it, a colour a shot, read back from the sheets), the game's shading lightens the paler blue most of the way to white, as it does the lightest pixels of any team band. So the beam reads white-hot with team-coloured edges, strongest in blue and purple, faintest in white and yellow (*Claude's read*). Henry: "It passes". So the raptor's sheet is whole.
        - **The game doesn't draw beams yet;** neither the raptor nor any dinosaur is in the game or the demo.
- **The 1x1 ostrich** (2026-12-10; Henry: "The 1x1 ostrich", next after the raptor). His picks, of Claude's ideas:
  - **Body:** "Feathered ornithomimid": a real ostrich-like dinosaur, with a long neck, a small beaked head, long running legs, a feathered body, short feathered wings and a long tail.
  - **Team colour:** "Neck scarf", a cloth band tied round its neck.
  - **Gear:** "Ammo bandolier", a leather harness with ammo belts crossing its chest.
  - **Hide as drawn:** "Sandy tan", a darker back and a paler belly.
  - **Claude's text with them** ([`ostrich.py`](../art-tests/nano-banana-sprites/ostrich.py)): exactly two legs and two short wings folded at its sides; a closed beak, small eyes and no expression, as the raptor's pick was asked for. The harness is dark reddish-brown leather, darker than the hide, so its colour regions part from the tan by colour. The scarf is saturated blue, the one blue on it.
  - **Its masters:** eight drawn with nb-pixel in the beetles' recipe, facing south-east (they face mostly right, as the raptor's did), cut by the patch extractor on their own pixel. Five came out 78 to 92 px across, two about 40 and one 26. Each is cut 36 and 30 px across (the 1x1 beetle stands 27 across facing south-east, 33 facing the viewer, and the raptor 43; *Claude's numbers*), or kept as drawn if smaller, beside them both: [`ostrich_masters.png`](../art-tests/nano-banana-sprites/previews/ostrich_masters.png).
  - **Claude's count and read:** every one has two legs. The scarf shows on all eight, the harness strap clearly on 1, 5 and 8. No cartridges show at this size: the bandolier reads as a plain strap. The outline stays whole on 1 and 6, breaks into specks on 3, 5 and 7, and is grey rather than dark on 2. The wings show only as a darker patch on the back.
  - **Drawn at size instead.** Henry: "please try to get me a couple more options that come to us at-size. the resizing process doesn't work". nb-pixel's hint is only words in its text, and Nano Banana draws near twice it, or not. So twelve more were asked at smaller hints, and only those that came out 28 to 44 px across are shown, as drawn (*Claude's numbers*):
    - **At 16x16:** five of six came out on a pixel of about 32 raw px, 20 to 28 across; two are 28 across. One came out about 80.
    - **At 20x20:** one of six came out 41 across, one 46, and four about 80.
    - **Shown,** with the first round's two drawn at size (se_2, 38 across, and se_6, 40), beside the 1x1 beetle and the raptor: [`ostrich_masters_native.png`](../art-tests/nano-banana-sprites/previews/ostrich_masters_native.png).
    - **Claude's count and read:** all five have two legs and the scarf. g20_5's outline is whole and its strap thin; g16_1's strap is clear; g16_5 is the only one whose strap shows cartridges.
  - **Henry's pick:** "g20_5", drawn 41x43 and kept so. Two legs, a folded wing, the scarf and a thin strap (*Claude's count*).
  - **Its turn.** Henry, as it was being turned from south-east: "that's more east than southeast though jsyk". The south-east turn had already reached PixelLab (1 generation); it's kept apart and not used. It was turned again from east (1 generation, `ostrich.py turn`, on a 64 px canvas as the raptor's).
    - **Neither eight-way turn came out as labelled** (*Claude's read*, by eye). From east: east, north-east twice, north, north-west, west and south-west twice, so no south or south-east. From south-east: each picture a step on from its label, with a straight south last.
    - **The single-image turn** (2 generations) to south drew two spikes up either side; to south-east, a narrow picture.
    - **So the drawn facings are picked from all three** (*Claude's pick*): south from the south-east turn, south-east as the east turn's south-west flipped, and east, north-east and north from the east turn. The others each facing could take are shown beneath: [`ostrich_facings.png`](../art-tests/nano-banana-sprites/previews/ostrich_facings.png), and the eight facings in turn, the west side flipped: [`ostrich_facings.gif`](../art-tests/nano-banana-sprites/previews/ostrich_facings.gif).
    - **Claude's count and read:** two legs and the scarf in every facing. Facing south, the wings stand out from its sides. Facing north, no tail shows: by its place in the turn it's the back, but it could read as the front.
    - **Henry, marking the sheet:**
      - south: "OK".
      - south-east: the south-east turn's south-west, flipped, "OK"; the others crossed out.
      - east: the pick crossed out; the east turn's north-east marked "east".
      - north: the east turn's north-west, "OK".
      - north-east: both crossed out.
    - **North-east, tried again** (3 generations): eight-way turns from his south-east and from his east, and a single-image turn from his east. Five pictures face north-east or near it, whatever their labels (*Claude's read*). Each is shown between his east and north: [`ostrich_north_east.png`](../art-tests/nano-banana-sprites/previews/ostrich_north_east.png).
      - 1 (the south-east turn's north-east) and 2 (the east turn's north) are turned away from the viewer.
      - 3 and 4 are nearly side-on, close to his east.
      - 5, the single-image turn, came out paler than the rest.
    - **Henry's pick:** "2". So its standing pictures (`ostrich.py stance`) are his five facings, the west side the east flipped: [`ostrich_facings.png`](../art-tests/nano-banana-sprites/previews/ostrich_facings.png), and in turn, [`ostrich_facings.gif`](../art-tests/nano-banana-sprites/previews/ostrich_facings.gif).
    - **Its size** (*Claude's measure*): 42 to 46 px tall and 19 to 45 across, about the raptor's 41 to 42 tall, and taller than the 1x1 beetle's 30 to 33. The neck and tail take most of it.
  - **Its walk** (`anim_ostrich.py`; Henry: "Yes, the walk"). It walks on two legs, so it uses PixelLab's own walking template, as the raptor does (*Claude's choice*).
    - Imported as a PixelLab character (0.25 generations), then the template walk in five facings (5 generations): [`ostrich_walk.gif`](../art-tests/nano-banana-sprites/previews/ostrich_walk.gif).
    - *Claude's read* of the frames, for Henry to judge in motion:
      - South and north: the legs alternate and it keeps facing the way it stands.
      - South-east: the legs alternate. Frames 4 and 8 leave a few loose dark pixels behind its back foot, like dust: 4 and 2 single pixels (*Claude's count*).
      - East: it leans forward into a run, and its near wing swings out in front of its chest like an arm with a brown hand at the end.
      - North-east: its far leg turns the harness's dark reddish-brown in frames 3 to 6, so it would take main colour 2 there.
    - **Henry: "south is the only one that's okay. southeast is just walking east, not southeast, and east and northeast moved the wings like arms".** The template's walking figure has arms, and the wings took their swing (*Claude's read*).
    - So south-east, east, north-east and north are drawn again from text (1 generation a facing), as the raptor's south and the 1x1 beetle's east held only from text. Each text first says which way it faces and walks, then the walk (`FACES`, `WALK_TEXT` in `anim_ostrich.py`). Two tries a facing (8 generations): r2 says its wings stay folded and never move; r3 leaves the wings out, since what a text names may appear.
      - Each facing's three walks side by side: [`ostrich_walk_south-east.gif`](../art-tests/nano-banana-sprites/previews/ostrich_walk_south-east.gif), [`ostrich_walk_east.gif`](../art-tests/nano-banana-sprites/previews/ostrich_walk_east.gif), [`ostrich_walk_north-east.gif`](../art-tests/nano-banana-sprites/previews/ostrich_walk_north-east.gif), [`ostrich_walk_north.gif`](../art-tests/nano-banana-sprites/previews/ostrich_walk_north.gif).
      - *Claude's read:* the wings stay folded in all eight redraws.
      - *Claude's picks*, for Henry to judge in motion; [`ostrich_walk.gif`](../art-tests/nano-banana-sprites/previews/ostrich_walk.gif) now plays them:
        - South-east r2: its stepping leg reaches down and forward, toward the viewer; r3 steps more in place.
        - East r3: it sits on the standing picture best (*Claude's measure*: 0.79 of the first and last frames, r2 0.65). Both stride with their legs alternating.
        - North-east r2: its legs alternate and stay tan, and its tail stays level. r3's tail droops and a foot kicks out in frame 8.
        - North r3: the straightest (0.76, standing 0.85) and the best on the standing picture (0.90). r2 draws a dark notch in its head in frame 1.
    - **Henry: "SE r2 and r3 the facing is better and the wings are good but it has a stutter step. East r3 the wings still move a bit too much but it's acceptable. NE the wings still move like arms. north r2 I can pass."** So east plays r3 and north r2.
    - South-east and north-east are drawn again (4 generations: r4, and r5 the same text again, as draws of one text differ). The text asks for a smooth, steady rhythm, each stride the same length and time, for the stutter. For the wings it says only the legs move, and the body, neck, head and tail stay still as one piece. It doesn't name the wings, since naming them kept them moving facing north-east (*Claude's read*).
      - The four text walks side by side, r2 to r5: [`ostrich_walk_south-east.gif`](../art-tests/nano-banana-sprites/previews/ostrich_walk_south-east.gif) (since replaced by r4, r6 and r7, below), [`ostrich_walk_north-east.gif`](../art-tests/nano-banana-sprites/previews/ostrich_walk_north-east.gif).
      - *Claude's picks*, for Henry to judge in motion, now playing in [`ostrich_walk.gif`](../art-tests/nano-banana-sprites/previews/ostrich_walk.gif):
        - South-east r4: its legs close together at frames 4 and 8, evenly spaced, and open to 17 and 15 px between (*Claude's measure*, the width of its bottom 10 rows). r2 opens to 17 and 13, r5 closes only to 11 at frame 8, and r3 closes at frames 3 and 8, unevenly spaced. Whether that's the stutter Henry saw is a guess.
        - North-east r5: close up, the front of its chest keeps a smooth outline in most frames. r2 and r4 grow a bent arm there, in frames 1 to 5 and 3 to 5 (*Claude's read*).
    - **Henry: "SE still isn't looping properly and NE wings still look like arms. I think the NE standing pose may be part of the problem, maybe get a NE standing pose with bigger wings".**
    - **South-east's loop** (*Claude's measure*, the change in its legs' outline, bottom 14 rows, from each frame to the next):
      - r4 jumps 140 from frame 8 back to frame 1, against 52 to 87 between the others. r2, r3 and r5 jump the same, 122 to 148. East r3, passed, jumps 180 there against 89 to 188 between the others.
      - So south-east was drawn twice more (r6, r7; 2 generations) asking for one full stride cycle whose last frame leads back into the first. They jump the same, 151 and 147: [`ostrich_walk_south-east.gif`](../art-tests/nano-banana-sprites/previews/ostrich_walk_south-east.gif) plays r4, r6 and r7.
      - In five of the six draws, frames 3 to 8 would close the loop (frame 8 to 3 changes 38 to 67). But the legs open only in frames 5 to 7 there, so that run would hold one step, with the same leg leading each time.
      - The cause, as Henry said of north-east: every south-east walk starts on its standing picture, whose feet are planted wide. Its first frame covers 0.85 of that picture and its last 0.60. East r3's last frame is its standing picture (1.00), and that picture's legs are close together.
    - **New standing pictures, for Henry to pick.** PixelLab's edit (`/edit-image-pixen`, 1 generation), which keeps a picture and changes only what it's asked, redraws a part in words read off the picture (`ostrich.py` `NE_WINGS`, `SE_LEGS`; Claude's texts).
      - **North-east, a bigger near wing** (16 generations): [`ostrich_north_east_wings.png`](../art-tests/nano-banana-sprites/previews/ostrich_north_east_wings.png). *Claude's read:* the near wing in the current picture is a thin strip down the front of its chest, the shape of an arm.
        - Text a ("much bigger", 3 seeds) drew both wings half spread and raised, like an eagle's.
        - Text b (a bird's folded wing, 2 seeds): one raised a wing behind its back and turned the tail into feathers. The other folded a broad wing on its side but shrank the scarf.
        - Text c (folded flat on its side, nothing raised, 3 seeds): a raised wing and a feathered tail; the thin strip kept with the scarf moved into a band round its body; both wings half spread.
        - PixelLab's Pro Flash edit (`/edit-image-pro-flash`, 6 generations) with text c: it keeps the scarf, tail and outline, and draws a folded wing on its flank from the shoulder back toward the hip. The thin strip is partly still there. *Claude's pick* (9).
        - A single-image turn from his south-east (2 generations) came back nearly side on and paler, its wing a long band along its side.
      - **South-east, its feet closer together** (3 generations): [`ostrich_south_east_legs.png`](../art-tests/nano-banana-sprites/previews/ostrich_south_east_legs.png). All three stand on two straight legs with the feet side by side and keep the rest. *Claude's pick* (2): the legs closest together, as in his east.
    - Henry, of those: "the SE looping is still messed up. what's the cause? do we have to rig it? NE retries went off the rails. we probably need to use the rotation api to do it. redrawing will really redraw something totally new".
    - **Why south-east limps** (*Claude's read* of r4's legs close up, frame by frame):
      - Frame 1 is the standing picture, its feet planted wide apart.
      - It takes one long step out of that (frames 2 to 4), then one short step held for three frames (5 to 7, one leg straight under it).
      - It is back in the wide stance in a single frame (8 to 1). So one leg steps long and the other short, timed 2, 2, 3 and 1 frames.
      - r2 to r7 do the same. Nothing in the character's walk call ties the last frame to the first, and text hasn't.
    - **A walk drawn back to its own standing picture** (`anim_ostrich.py loop`, 1 generation each): PixelLab's direct call (`/animate-pixminimax`) takes a last frame as well as a first, as the 2x2 beetle's wing-beat loop did. Given the standing picture as both, its 8th frame is the standing picture itself, so the loop closes by construction.
      - South-east, 4 draws: [`ostrich_walk_south-east_loops.gif`](../art-tests/nano-banana-sprites/previews/ostrich_walk_south-east_loops.gif), beside r4. Two start from the standing picture in use, two from the feet-together try (2).
      - *Claude's measure:* in all four the legs close every four frames, evenly. The step from frame 8 to frame 1 is no bigger than the others (stand s1: 49 to 81 between frames, 77 at the seam; r4 jumped 103 there against 34 to 59).
      - *Claude's pick* is stand s1: it keeps the standing picture he passed, so nothing need be imported again, and it has the steadiest steps.
      - North-east, 4 draws: [`ostrich_walk_north-east_loops.gif`](../art-tests/nano-banana-sprites/previews/ostrich_walk_north-east_loops.gif), beside r5. Two start from the standing picture in use. One starts from turn 1 below, and one from turn 4.
      - *Claude's read:* from the picture in use, the chest strip moves less than in r5 but is still there. From turn 1, the flank wing stays put while the legs walk.
      - A rig ([`rigging.md`](rigging.md)) stays the fallback, if the loops still limp or the wings still swing: 3 generations a facing, the rig shown first.
    - **North-east turned, not redrawn** (19 generations): [`ostrich_north_east_turns.png`](../art-tests/nano-banana-sprites/previews/ostrich_north_east_turns.png). *Claude's read:*
      - Single-image turns from his east came back nearly side on, as the first one did. From his north, the neck bent over and the scarf broke up.
      - Asked for north from his east, the turns faced straight north with both wings spread. Asked the same from his south-east, they faced straight north.
      - The eight-way turn from his north stayed facing north.
      - Two more eight-way turns from his east, the call his north-east came from: their north-east draws the near wing as a broad folded wing on its flank, but nearly side on; their north faces further round, with a small wing.
      - *Claude's measure*, width across: his east 45 px, his north-east 33, his north 19. The turns' north-east are 41 and 40 px, their north 23 and 26.
      - So none is both on the diagonal and big-winged. *Claude's pick* (1) is the eight-way turn's north-east, for its wing, though it faces nearer east.
    - Henry, of those: "turnb_S1 has good wings, but the step don't complete a full cycle. the others don't have good wings. E 8-way(b) looks ok", and "for SE stand_s1 and stand_s2 both look fine".
      - **South-east passes.** Then Henry: "actually I changed my mind stand_s2 looks slightly more SE-like, let's use that one". So it walks stand s2, read from the loop's own frames (`USE`, `"loop:stand_s2"`).
      - **North-east is now turn 1**, the eight-way turn's north-east (`FACINGS`); the standing pictures and the facings sheet are rebuilt from it.
      - *Claude's read* of turnb s1: from its legs side by side, its far leg swings forward and back again while its near leg stays planted. That's one leg's swing, not two steps.
      - So north-east is drawn again from turn 1: three draws whose text names both steps in turn (`LOOP_TEXT["two"]`, Claude's text), and two more with r4's text and other seeds.
      - [`ostrich_walk_north-east_turnb.gif`](../art-tests/nano-banana-sprites/previews/ostrich_walk_north-east_turnb.gif), beside turnb s1. *Claude's read* of the legs, frame by frame:
        - two s3 and s3 make both steps: the far leg steps forward, the near leg swings through and steps past it, then both come back side by side.
        - two s2 and s2 make one and a half: the far leg steps forward and the near leg only catches up beside it. two s1 is unclear.
      - *Claude's pick* is two s3, the steadier of the two full cycles (*Claude's measure*, the legs' outline from frame to frame: 51 to 112, against s3's 66 to 141).
    - Henry picked "turnb_s3". So north-east walks turnb s3 (`USE`, `"loop:turnb_s3"`), and north-west is it flipped.
      - All eight facings: [`ostrich_walk.gif`](../art-tests/nano-banana-sprites/previews/ostrich_walk.gif). South is the template; east and north come from text; the diagonals are drawn back to their standing pictures.
      - PixelLab's character for the ostrich still holds the old north-east picture. Animations drawn from the character facing north-east would need it imported again (*Claude's note*); the loops don't.
    - Henry, of the walk in all eight facings: "Walk passes".
  - **Its attacks, work, death and jump** (`anim_ostrich.py act`). Henry's picks, of Claude's options: melee "Kick", special "Screech", work "Pecks the ground". The ranged attack was his from the start: it points its wings and makes a machine-gun motion, with no gun showing.
    - **Its size stays.** Asked whether to keep it, 42 to 46 px tall like the raptor, before drawing on it: "i have a new solution for this. units just have radius". Each unit's circle in the game now comes from its sprite (`sheets.py` `radius_of`, a third of its standing pictures' average width). By *Claude's numbers* the ostrich's would be 12 px, the raptor's 12 and the 1x1 beetle's 9.
    - **Drawn as the walk's loops were** (*Claude's choice*): `/animate-pixminimax` from each facing's standing picture, 1 generation a facing, with no character. So north-east needs no new import.
      - An action that comes back to the starting pose is given the standing picture as its last frame too, so it ends on it. The death isn't.
      - The standing picture sits in the middle of a 96 px canvas, so a kick or a jump has room, as the 2x2 beetle's clips did.
    - **The texts are Claude's** (`ACT_TEXT`), each first saying which way it faces (`ACT_FACES`), with what the raptor's taught ([`rigging.md`](rigging.md), "What the text names may appear"):
      - the ranged attack names no gun, shot or flash: it aims its wings forward and they jerk back in small fast jolts;
      - the death names no wound;
      - facing north, the screech names only what shows from behind (the raptor's war cry turned its head round there).
    - **Drawn,** 36 generations: 30 for the six in five facings, then 6 redraws (r2) where *Claude's read* saw them miss. In every one the last frame is the standing picture itself, but the death's. *Claude's read*, and Claude's picks, for Henry to judge:
      - **Melee, the kick:** [`ostrich_melee.gif`](../art-tests/nano-banana-sprites/previews/ostrich_melee.gif). It raises its knee and kicks straight out, facing south-east, east and north-east.
        - Facing south and north it kicks out to one side. Facing south it leaves dark specks behind the foot (frame 4) and a dark blob on it (6).
        - Their redraws, the text saying where the foot goes on the picture: facing south it lifts its knee in front of its chest and stamps down with a dark brown foot; facing north its leg sticks straight up beside its body (frame 3), then kicks to the side. So the first draws stay, the clearer kicks.
      - **Ranged, the wings:** [`ostrich_ranged.gif`](../art-tests/nano-banana-sprites/previews/ostrich_ranged.gif). It points both wings forward, side by side like barrels, and holds them there; no gun shows.
        - Facing south it points them to one side, in the redraw too; the first holds steadier.
        - Facing north the first spread them wide as if to fly. The redraw (r2) raises them beside its neck, up the picture.
      - **Special, the screech:** [`ostrich_special.gif`](../art-tests/nano-banana-sprites/previews/ostrich_special.gif). It stretches its neck up with its beak open and its tail raised. Facing east and north-east a wing hangs down as a dark brown flap.
        - Facing north the first hardly moved. The redraw (r2) spreads its wings and tips its head back, only the back of its head showing.
      - **Work, pecking:** [`ostrich_work.gif`](../art-tests/nano-banana-sprites/previews/ostrich_work.gif). It bends its neck down and pecks the ground in every facing.
      - **Death:** [`ostrich_death.gif`](../art-tests/nano-banana-sprites/previews/ostrich_death.gif). It staggers, falls onto its side and lies still in every facing, with no blood. Facing north it lands turned side on, its head showing.
      - **Jump:** [`ostrich_jump.gif`](../art-tests/nano-banana-sprites/previews/ostrich_jump.gif). It crouches, springs up with its legs tucked and lands. *Claude's measure* (its lowest pixel): it rises 13 px facing south, 8 facing south-east and north-east, and 11 facing north.
        - Facing east the first turned toward the viewer in the air (rising 9). The redraw (r2) stays side on, rising 11.
      - The redraws beside the first draws: [`ostrich_act_redraws.gif`](../art-tests/nano-banana-sprites/previews/ostrich_act_redraws.gif).
    - **Henry, of the six in all eight facings:** "good news: they all pass except the north and south kick, which need to kick straight but they kick sideways".
    - **The kicks facing south and north, drawn again,** 12 generations: three more texts (r3 to r5, Claude's), each with seeds 1 and 2 (`act melee south north r3s1 ..`). The texts name no side, since r2's "not to either side" still kicked to one side facing north ([`rigging.md`](rigging.md): "A "not" doesn't help"). Each says where the foot goes on the picture: facing south at the viewer; facing north forward, hidden in front of its body (r3), snapped forward in front of its chest (r4), or kicked high so the foot shows above its back (r5). All twelve beside the first draws: [`ostrich_melee_redraws.gif`](../art-tests/nano-banana-sprites/previews/ostrich_melee_redraws.gif). *Claude's read*:
      - Facing south none kicks dead straight at the viewer. r4s2 keeps its body square, lifts its knee and thrusts the foot down and out at a slant to the picture's right. r3s1 and r3s2 grow a huge foot sole beside its body on the right. r4s1 twists its body and crosses its leg. r5s1 and r5s2 lean and kick out to the right.
      - Facing north r5s2 keeps its body square, and the foot rises above its back, just right of its neck (frames 4 and 5). r3s1 lifts the leg out of sight behind its body and stands on one leg: straight, but slight. r3s2 does the same with a dark foot. r4s1 and r4s2 twist the body. r5s1 kicks out to the left before and after its foot shows above its back.
      - Claude's picks, in [`ostrich_melee.gif`](../art-tests/nano-banana-sprites/previews/ostrich_melee.gif): r4s2 facing south, r5s2 facing north.
      - Henry, of those picks: "My picks pass". So all six actions pass.
  - **Its sheet** ([`art/dinosaurs/ostrich.png`](../art/dinosaurs/ostrich.png), with its mask, icon and manifest; `sheets.py convert ostrich`), each animation as Henry passed it, with no projectile yet: its wing shot's bullets aren't drawn. Its circle is 12 px.
    - **Its colour regions** (`sheets.ostrich_regions`, *Claude's rules*), by Henry's "1 skin, 2 gear": the scarf is the team band, the tan hide and its browner wings main colour 1, the dark reddish-brown bandolier strap main colour 2. The outlines, the cream throat and belly, the bandolier's orange cartridges and the eye keep their colours. [`dinosaurs_regions.png`](../art-tests/nano-banana-sprites/previews/dinosaurs_regions.png), and in a few of the game's colours, [`dinosaurs_recolour.png`](../art-tests/nano-banana-sprites/previews/dinosaurs_recolour.png).
    - *Claude's read*: the strap is thin, so main colour 2 shows only as a line across its chest, and facing north as two bands on its legs.
    - Henry: "Colours pass".
  - **Its wing shot's projectile.** Henry's picks, of Claude's options: "Glowing pellets" (a burst of tiny round glowing dots flying straight at the target, each with a small spark where it hits), in the "Team colour" (a white-hot core with team-coloured edges, as the raptor's beam), from "Both wing tips, alternating" (two streams taking turns, like twin guns).
    - **Claude's mock-ups:** [`ostrich_pellet_options.gif`](../art-tests/nano-banana-sprites/previews/ostrich_pellet_options.gif), from `pellet_ostrich.py mock`: the ostrich facing south-east firing one burst at a 1x1 beetle, a tick a frame.
      - **Set pixel by pixel,** as the 1x1 beetle's stone is, in the raptor's beam's white core and team blues, so the game recolours the blues as the team band. Four looks: 2 px; a 3 px plus; a 3 px square glowing from its middle; and 4 px round, with a 2 px core.
      - **Two speeds** (*Claude's numbers*): 12 px a tick, and the stone's 20 (24 ticks a second).
      - **A pellet each frame its wings jolt pointed,** frames 1 to 5 in every facing (*Claude's read*), the two wings by turns, so five a burst. Each leaves its wing's tip in that frame, found as the furthest pixel of a box round the wing's end (`WINGS`, *Claude's read*). Facing south one wing points to the picture's right and the other is raised at its left side; facing north both are raised beside its neck.
      - **Each strikes** 12 px above its target's spot, the beam's height, with the beam's small spark (a plus, then a cross).
    - **Henry, of those:** "more pellets, slightly wider spread, faster moving". So the same mock-up, redrawn:
      - **A pellet a tick** while its wings jolt pointed, 12 a burst where there were 5, the wings still by turns, each from its wing's tip in the frame showing then.
      - **Scattered** within 5 px of the strike spot (*Claude's number*: about half a 1x1 beetle's circle, so most still strike its body), where all struck the one spot. The mock-up's scatter is fixed; the game would scatter them itself.
      - **Faster:** 24 and 32 px a tick (*Claude's numbers*), against the stone's 20.
    - **Henry, of those:** "24 px looks right, slightly more bullets and slighly wider spread please". So, at 24 px a tick, a pellet and a half a tick (18 a burst), scattered within 7 px (*Claude's numbers*); the four looks two across.
      - Then, while those were drawn: "actually 32 is better than 24. Let's do 32". So they fly at 32 px a tick.
    - **Henry's pick of the looks:** "top  left", the 2 px pellet.
    - **In its sheets** (`sheets.py convert ostrich`): [`art/dinosaurs/pellet.png`](../art/dinosaurs/pellet.png) and its manifest, `flight = "straight"`, 32 px a tick, striking 12 px up, its one frame for every heading and the spark a frame a tick. The ostrich's manifest names it, with the burst ([`sprite-format.md`](sprite-format.md)): from frame 1 to the end of frame 5, 1.5 a tick, the two wings by turns (`from`, `from_other`), within 7 px.
      - **The game fires from each wing's furthest reach** over the burst (*Claude's choice*), where the mock-ups followed each tip frame by frame: as a wing jolts back, its pellets leave a little in front of it, never inside it. The tips move up to 9 px across the burst, facing north-east (*Claude's measure*).
      - `sheets.py check` reads every sheet back the same, the pellet's places to the pixel.
      - **In all eight facings,** read back from the sheets: [`ostrich_pellet_facings.gif`](../art-tests/nano-banana-sprites/previews/ostrich_pellet_facings.gif), the ostrich firing a burst at each of eight 1x1 beetles round it, each in the next of the game's team colours.
      - **Henry:** "the launch points are off in the south-facing. they should be at the front tip of the wing" ("front tip*"). He circled them on frames 1 and 3: the right wing's tip, and the other wing's tip on its chest below the scarf, where that wing points at the viewer. The wing boxes had taken the raised shoulder at its left side for that wing. So facing south the pellets leave from his marks (`pellet_ostrich.MARKED`).
      - **Henry, of those:** "They pass". So the ostrich's pellets pass in all eight facings, and the ostrich is done but for the game, which doesn't draw bursts yet.
    - **Its kick lands** at frame 3, the first its leg is out straight, and at 2 facing north (*Claude's read*).
    - **Its stride facing south-east is given** (*Claude's measure*): the measure matched its long legs onto themselves 10 to 16 px up the picture in half the pairs of frames, for 6.83 px a frame. Its north-east walk, measured alone, moves 3.16, so south-east takes that.
- **The 3x3 pterosaur** (2026-12-11; Henry: "Pterodactyloid flier", next after the ostrich). His picks, of Claude's options:
  - **Body:** "Quetzalcoatlus", the giant azhdarchid: a long stiff neck, a huge spear beak, a small crest and long narrow wings.
  - **Team colour:** "Painted crest", the head crest painted in the team colour.
  - **Gear:** "Chest harness", leather straps round its chest between the wings, with a buckle plate.
  - **Hide as drawn:** "Ash grey", a grey back, a paler belly and darker wing skin.
  - **Claude's text with them** ([`pterosaur.py`](../art-tests/nano-banana-sprites/pterosaur.py)):
    - exactly two wings, spread and gliding toward the lower right, and two thin legs trailing behind;
    - the beak closed, small eyes and no expression, as for the raptor and the ostrich; the eyes bright yellow for the laser pulses, as the raptor's;
    - the hide a warm grey, not blue-grey, so the team mask finds only the crest;
    - the harness dark reddish-brown leather with a brass buckle, so its colour regions part from the grey;
    - the crest saturated blue, the one blue on it.
  - **Drawn at size** (Henry, of the ostrich's: "the resizing process doesn't work"): only masters that came out 64 to 150 px across are shown, as drawn. The 2x2 beetle flies 75 to 112 px across and the Megabeast stands 78 to 96, and the dinosaurs are slimmer than the beetles at each size (*Claude's numbers*).
  - **Its masters:** twelve drawn with nb-pixel in the beetles' recipe, six at the 32x32 hint and six at 48x48, cut by the patch extractor on their own pixel. Nine came out 89 to 104 px across, about the Megabeast's 95, and three 43 to 59 (all at 32x32), smaller than the 2x2 beetle flying, so not shown. All glide diagonally toward the lower right, wings in an X. Shown as drawn, beside the raptor, the Megabeast and the 2x2 beetle flying: [`pterosaur_masters.png`](../art-tests/nano-banana-sprites/previews/pterosaur_masters.png).
  - **Claude's count and read:** each has two wings and two legs trailing behind, a tail stub between them. The team mask finds one patch on each, its crest (24 to 45 px). The hide came out a cool, blue-tinted grey on four (se_4, g48_2, g48_3, and partly g48_6). The harness came out dark rather than brown on two (g48_1, g48_3), so their main colour 2 would hardly part from the hide.
  - **Henry's pick:** "48_3, but we'll need to keep an eye on whether it is too top-down or not". Then, as its turn came back (4 generations, kept apart and not used): "i changed my mind let's go with 48_4". It was drawn 96x97 and is kept so.
  - **Its turn.** Its body runs from its feet to its beak 36 degrees below level, so it glides south-east in the game's view (*Claude's measure*). Its wings span 134 px tip to tip, so it turns centred on a 160 px canvas (the 2x2 beetle's flier, 99 px across, turned on 128).
    - **The first turn** (4 generations): seven of its eight facings grew blue at both ends, two to four patches each: blue feet at the legs' end, and the crest split in two (*Claude's count*, by the team mask). g48_3's turn had kept one crest in every facing. [`pterosaur_turn.png`](../art-tests/nano-banana-sprites/previews/pterosaur_turn.png).
    - **Turned again, "b"** (4 generations), its text adding that it has exactly one crest, on the back of its head, and that its legs, feet, tail and wing claws are grey. [`pterosaur_turn_b.png`](../art-tests/nano-banana-sprites/previews/pterosaur_turn_b.png), and stepping round, [`pterosaur_turn_b.gif`](../art-tests/nano-banana-sprites/previews/pterosaur_turn_b.gif).
      - **Claude's count and read:** the crest shows only on its head in every facing; facing south and north, on both sides of the head, as head-on. Each faces as labelled. Two legs trail behind with a tail stub between them, but facing north, north-west and south-west the tail is drawn like a third leg. No loose specks.
      - **How straight south and north face:** 0.54 and 0.44 (*Claude's measure*), as the 2x2 beetle's flier's first turn did (0.53 and 0.44) before south and north were drawn again (0.99 to 1.00). Facing south its body leans a little and its left wing reaches further.
      - **Top-down?** Every facing is drawn from nearly overhead, as the pick is: the wings spread flat at their full length, and the body's side doesn't show. Facing south its body stands 95 px from feet to beak, against 112 across facing east (*Claude's measure*).
    - **Henry:** "Too top-down and the rotation isn't working. Let's rethink."
      - *Claude's read* of why: the masters were asked to show "its back, the tops of both wings and the side of its head", which is the view from overhead. Seen so it is a flat X with no sides, and PixelLab couldn't tell its head end from its legs' end.
      - **Henry's picks**, of Claude's options: "Front and back first" (Nano Banana draws it flying toward the viewer and away, Henry picks a pair, and PixelLab's turn fills in only the six facings between, south and north coming back as drawn, as for the 1x1 beetle's flier), with its wings in a "Shallow V glide" (spread and tipped up a little, so the outline isn't a flat X).
      - **Its fronts** (`pterosaur.py front`, `front_of`): twelve, flying toward the viewer, seen from the front and above "as a unit in a 2D strategy game is drawn", its straps crossed and its crest blue as on g48_4. Six from text through nb-pixel at the 48x48 hint (f48), six redrawn by Nano Banana from g48_4 itself, in place and at its size (fo). All came out 96 to 98 px across. [`pterosaur_fronts.png`](../art-tests/nano-banana-sprites/previews/pterosaur_fronts.png).
      - **Claude's read and measure:** the six from text are all seen from the front, wings in a V and legs hanging; four turn the head aside. Of those redrawn from g48_4, four stay nearly overhead, as g48_4 is, and fo_5's wings came out purple and see-through. How straight each faces: f48_1 0.93, f48_5 0.91 and fo_6 1.00, the rest 0.28 to 0.74. f48_1's crest is a dull blue the team mask doesn't find. *Claude's pick:* f48_5, straight with its wings in a shallow V; fo_6 is straighter but its wings rise steeply.
      - **Henry's pick:** "f48_5". So its backs are redrawn by Nano Banana from it, in place and at its size (`pterosaur.py back_of`).
      - **Its backs:** six, all 98x72 as the front. [`pterosaur_backs.png`](../art-tests/nano-banana-sprites/previews/pterosaur_backs.png).
      - **Claude's read:** b5_1 to b5_5 keep the front's outline to the pixel, its beak still pointing down beside the neck, and only darken the chest and neck, so they read as the front. b5_6 hides the beak: the back of its head and its crest at the top, the straps crossing on its back, its legs trailing below, and it faces straight (1.00). *Claude's pick:* b5_6.
      - **Henry:** "Yes, b5_6". So PixelLab's eight-way turn is given f48_5 as south and b5_6 as north, each centred on a 128 px canvas, and draws only the six facings between (`pterosaur.py turn_pair`).
        - **Two tries, a and b** (2 generations each): south and north came back unchanged in both. [`pterosaur_pair.png`](../art-tests/nano-banana-sprites/previews/pterosaur_pair.png), and stepping round, [`pterosaur_pair_a.gif`](../art-tests/nano-banana-sprites/previews/pterosaur_pair_a.gif) and [`pterosaur_pair_b.gif`](../art-tests/nano-banana-sprites/previews/pterosaur_pair_b.gif).
        - **Claude's read:** both draw it as an upright hoverer turning in place, as the front stands: head at the top, legs hanging below. East and west are side-on, its wings edge-on behind it, so it stands 37 to 41 px wide to the front's 98 (*Claude's measure*), like a heron standing; the 1x1 beetle's flier did the same. North-east and north-west show its face, beak and the straps on its chest, as south-east does, where they should show its back. The two tries are nearly the same.
        - **Henry:** "well actually it will need to hover since all flying units do in this RTS". So turning upright as it hovers is right, east and west side-on with it.
        - **Henry:** "the attempt a is looking pretty good to me, what problems are you seeing?" *Claude's read:* only that north-east (and north-west) shows its face and the straps on its chest, as south-east does, where from behind the back hides the beak; the game draws north-east and mirrors the west side. Henry: "Keep try a". So its flying pictures are try a's, the west side the east mirrored.
  - **Its flying loop** (Henry: "Yes, the hover"; `air_pterosaur.py draw hover`), also its idle, as the beetle fliers' passed: PixMiniMax from text, from the flying picture and toward it as the last frame, 8 frames, 1 generation a facing, on a 160 px canvas so the wings have room. Claude's text: one slow, powerful wingbeat, the body rising a little on the downstroke and sinking back once (the 1x1 beetle's north bobbed twice, which Henry found too jumpy), the neck and head steady, the legs hanging still.
    - **Drawn** (5 generations): [`pterosaur_hover.gif`](../art-tests/nano-banana-sprites/previews/pterosaur_hover.gif), all eight facings at 10 fps, the west side flipped.
    - **Claude's read:** in every facing the wings sweep down from the V, through level, to hanging below it at frame 4, then back up, one beat a loop. The crest and the crossed straps hold. Facing east, side-on, the wings show as dark blades sweeping down in front of and behind the body.
    - **Claude's measure:** it rises with the downstroke, its head 5 to 8 px higher at the bottom of the beat and back by frame 8, where the 1x1 beetle's flier moves 1 to 2 px.
    - **Henry:** "i think it would be better if there was some gentle body motion rather than being perfectly stiff. also, the east movement looks circular, not like flapping wings up and down."
      - *Claude's read* of east: the wings swing up behind its head, out back, down, then forward across its chest, a circle round its shoulders. *Claude's measure:* in every facing the crest only rose and fell, 0 px to either side.
      - So a second text (`hover_r2`): its whole body moves gently with the beat, the neck bending and lifting a little, the body tipping forward and back, the legs swinging a little. Facing east, seen from the side, the wings flap straight up and down at its shoulders, rising high above its back and sweeping down until they hang below its belly. Two tries by seed, five facings each (10 generations).
      - [`pterosaur_hover_r2_s1.gif`](../art-tests/nano-banana-sprites/previews/pterosaur_hover_r2_s1.gif) and [`pterosaur_hover_r2_s2.gif`](../art-tests/nano-banana-sprites/previews/pterosaur_hover_r2_s2.gif).
      - *Claude's read and measure:* in both, the head now sways 3 to 8 px to the side with the beat, and facing east the neck bends forward and down (5 px in seed 1, 8 in seed 2). Facing east the wings rise straight up above its back, then sweep down to hang below its belly and come back up. Facing north, as the head sways, a beak pokes out at the head's left in frames 2 to 5: dark red-brown in seed 1, orange in seed 2, where its beak is grey. *Claude's pick:* seed 1.
      - **Henry's pick:** "Seed 2". So its flying loop is the second text's seed 2 in every facing (`air_pterosaur.py PICK`).
      - **Henry:** "we just need to fix the orange beak in the north". So facing north it is drawn again (`hover_r2n`), the body motion kept but its head held in line with its neck, the back of its head and its crest toward the viewer, its face out of sight beyond it, as the 1x1 beetle's north loop hid its tools. Three tries by seed (3 generations): [`pterosaur_hover_north_tries.gif`](../art-tests/nano-banana-sprites/previews/pterosaur_hover_north_tries.gif), beside seed 2's north.
      - *Claude's count and read:* no orange in any frame, and no beak shows. Each sways its crest 2 to 3 px to the side and lifts it 4 to 6 with the beat; seed 2's try moves as Henry's seed 2 did to within a pixel (*Claude's measure*). *Claude's pick:* that one, now facing north in [`pterosaur_hover.gif`](../art-tests/nano-banana-sprites/previews/pterosaur_hover.gif), seed 2 in the other facings.
      - **Henry:** "r2n_s2 passes". So the flying loop passes in every facing.
- **Its actions**, all in the air. **Henry's picks:** melee "Beak stab", special "Crest flare", work "Wing fanning". Its ranged is the set's pulsed laser eyes, the pulses drawn later by script, so the animation is the glare alone, as the raptor's was. Its death burns up in the sky, as the beetle fliers' did, the flame's colour left to PixelLab.
    - Claude's texts (`air_pterosaur.py TEXT`), each keeping the flying loop's slow wingbeat, all but the death ending back on the flying picture: the beak drawn back and darted forward; the head thrust forward and held; the head thrown back, the beak open, the crest glowing and pulsing twice; the head looking down while the wings beat hard and fast straight downward; bursting into flame and crumbling to ash and embers. PixMiniMax, 8 frames, 1 generation a facing (25 in all).
    - *Claude's read and count:* melee, ranged and death read in every facing but north. The beak stabs and the head thrusts the way it faces; it bursts into flame, blackens and crumbles to embers. Facing north the melee turned its face to the viewer, and the special and work showed the orange beak again, as the hover's seed 2 did; the ranged's north showed a dark red beak at the head's left. The work drew dust or pebbles below it facing south, south-east, east and north-east, though its text said none, and facing east its wings fold in round its body.
    - So facing north each but the death drawn again with the hover's fix, the head in line with the neck and the face out of sight (`melee_n`, `ranged_n`, `special_n`, `work_n`; 4 generations). The melee now stabs up the picture, its beak a long grey spike beyond the crest; the special lifts its head under the crest's glow, 0 to 25 orange px in four frames. The ranged still turned its head and the work still looked down, both showing the orange beak.
    - The work's north with its head held raised (`work_n2`, two seeds): no orange, the wings beating hard down; *Claude's pick:* seed 2, the bigger beat. The ranged's north in three more pairs (`ranged_n`, `ranged_n3` as the melee's wording, `ranged_n4` naming its grey beak; 6 generations): only the last points the head and a grey beak straight up the picture with no orange; *Claude's pick:* its seed 2.
    - As picked, for Henry: [`pterosaur_melee.gif`](../art-tests/nano-banana-sprites/previews/pterosaur_melee.gif), [`pterosaur_ranged.gif`](../art-tests/nano-banana-sprites/previews/pterosaur_ranged.gif), [`pterosaur_special.gif`](../art-tests/nano-banana-sprites/previews/pterosaur_special.gif), [`pterosaur_work.gif`](../art-tests/nano-banana-sprites/previews/pterosaur_work.gif), [`pterosaur_death.gif`](../art-tests/nano-banana-sprites/previews/pterosaur_death.gif) (`air_pterosaur.py PICK`, `PICK_BY`).
    - **Henry:** "it's a job but I think we're going to need to rig all of these to keep the bobbing and wing motion consistent across the whole spritesheet". So each action is drawn from a rig ([`rig_pterosaur.py`](../art-tests/nano-banana-sprites/rig_pterosaur.py)), as the 1x1 beetle's work in the air was (rigging.md: "A clip in the air takes the flying loop's wings and bob").
      - **The skeleton:** body, chest and pelvis; the neck's base and middle; the head with its crest and its beak's tip; each wing's shoulder, wrist and tip; each leg's hip and foot. Pinned to each flying picture by eye (*Claude's read*); facing north the beak's tip is pinned just inside the head, which hides it.
      - **The loop's motion** (*Claude's measure*, `hover_motion`), frame by frame from the passed loop: the body follows the harness straps (it rises 4 to 7 px at the bottom of the beat facing south, south-east, north-east and north, about 3 facing east), the head its crest, and each wing's tip its farthest wing pixel from the shoulder (the tips sweep 56 to 66 px down). The wrists turn with the wing about the shoulder.
      - **The actions on top** (*Claude's numbers*): in frame k the wings, body and head are where the loop's are in its frame k, and the head moves in 3D, turned to each facing. The melee draws the neck back two frames, darts the head 14 px forward at frame 3 and holds it, and pulls back over three. The ranged thrusts the head 8 px forward and holds it four frames for the pulses. The special throws the head back and up, the beak raised 50 degrees, and holds it four frames for the glow. The work beats the wings twice as fast, the loop's own wing positions at every other frame, the head as the loop's. Facing north the stab and the glare also lift, as forward alone moves the head 4 px on the picture.
      - The death stays as drawn from text (*Claude's read*): it bursts into flame by frame 2, so there is no beat to keep in step.
      - The rig over the loop, for Henry: [`pterosaur_rig.gif`](../art-tests/nano-banana-sprites/previews/pterosaur_rig.gif), and every frame in [`pterosaur_rig_melee.png`](../art-tests/nano-banana-sprites/previews/pterosaur_rig_melee.png), [`_ranged`](../art-tests/nano-banana-sprites/previews/pterosaur_rig_ranged.png), [`_special`](../art-tests/nano-banana-sprites/previews/pterosaur_rig_special.png) and [`_work`](../art-tests/nano-banana-sprites/previews/pterosaur_rig_work.png). Drawing them is 3 generations a facing, 60 for the four.
      - **Henry:** "i think the motion in melee, ranged, and special all need to be more exaggerated. for work, I think it should be one big flap with the wings staying toghether at the bottom for an instant". So the rig again (*Claude's numbers*, `POSE`, `SEQ`, `WORK_WINGS`):
        - **Melee, ranged and special** keep the loop's wings and bob, and each pose now moves the body too (the whole bird lunges or rears) as well as the head, further. As a pose takes over the head, the head leaves the loop's sway and bobs with the body: facing east the loop sways the head 8 px forward in frames 4 and 5, which undid the flare's throw back.
        - The melee cocks the head back two frames, the beak raised 25 degrees, lunges with the neck flung forward and down and the body 5 px after it, holds, and pulls back over three. The head travels 20 to 29 px on the picture (14 before).
        - The ranged draws the head back, thrusts it forward, and kicks it back a little with each of the two pulses: aim, kick, aim, kick, back. 13 to 19 px (8 before).
        - The special dips the head, throws it back and up, the beak 70 to 80 degrees to the sky, the body rearing 4 to 5 up, and the head pulses with the glow. 12 to 24 px.
        - Facing north the poses lift the head up the picture (19 to 23 px), and the beak never pitches, so it stays inside the head, out of sight.
        - **The work** is its own big flap: the wings rise high (frame 1), sweep down outstretched (2), meet beneath the body, their tips together, for two frames (3, 4), then open and rise, the wrists leading and the hands trailing (5 to 7). The body rises 10 px with the flap (the loop's 7), the head a frame behind. The wings are posed in 3D about each shoulder, each wing's rest fitted to its pins facing that way, and drawn a quarter taller up and down, as the pictures draw the body (shoulder to foot 32 px where the camera's 35 degrees give 25), so the tips meet 0 to 12 px below the feet.
        - The texts tell the moves as big. The rig over the loop, for Henry: the same files, redrawn. Still 60 generations to draw the four.
      - **Henry:** "Draw from this rig". So PixelLab's skeleton call drew the four from it (`rig_pterosaur.py draw`), 3 generations a facing, 60 in all (the runaway guard raised by 70). Each is shown after the flying loop, so the beat can be seen carrying through it: [`pterosaur_rig_melee_drawn.gif`](../art-tests/nano-banana-sprites/previews/pterosaur_rig_melee_drawn.gif), [`_ranged_drawn`](../art-tests/nano-banana-sprites/previews/pterosaur_rig_ranged_drawn.gif), [`_special_drawn`](../art-tests/nano-banana-sprites/previews/pterosaur_rig_special_drawn.gif), [`_work_drawn`](../art-tests/nano-banana-sprites/previews/pterosaur_rig_work_drawn.gif), and each frame over its rig in the `_drawn.png` beside each.
        - *Claude's measure* (`rig_pterosaur.py check`): in every frame of every facing, the harness and the crest land within about 3 px of the rig's (the special's crest, glowing, reads up to 6 px higher), so the body bobs as the loop's does, and the head travels as the rig says: the stab 23 to 30 px, the glare 16 to 21, the flare 15 to 25. The work's tips meet under the body for two frames in every facing but east, where the wings hang closed beside it, and its body rises 10 to 12 px. No orange in any frame.
        - *Claude's reads:* facing north, the glare shows a grey beak tip above the crest in frames 4 to 7, as the picked north ranged did. The flare facing east is muddled in frames 3 to 5: the head goes back but the beak and neck fold into a knot, not a beak to the sky. The crest's glow is blue, near the team colour.
- **What to check early** (*Claude's notes*):
  - **The 4x4's canvas.** A 4x4's footprint is 128 px, and the sauropod's neck and tail run well past it. PixelLab's single-image turn takes canvases up to 128 px, and the Megabeast's animations already came out up to 180 by 132.
  - **The sim's sizes** go 1 to 3, so a 4x4 unit needs a size 4 in the sim before a match can use it.
  - **Four legs** (the triceratops, the sauropod): PixelLab has four-legged animal skeletons, which it lacked for six. If a gait changes between facings, [`rigging.md`](rigging.md) has the route.

## Skin sets (decided 2026-12-04)

**What it takes to make a sheet look right,** from the sprite tests: [`sprite-sheets.md`](sprite-sheets.md). For a walk that has to match across facings, drawn from one 3D rig: [`rigging.md`](rigging.md). **How a set's art is laid out for the game** (a sheet, a mask and a manifest per unit form, and the index of animations): [`sprite-format.md`](sprite-format.md).

- **A skin set is a themed collection of unit sprites and buildings.** Players can mix sets.
- **Unit sprites come in three sizes, 1×1, 2×2 and 3×3, each for ground and air.** The build plan's canvases for sizes 1–3 are 32, 48 and 64 px, with 96 px for the biggest units.
  - **Changed** (2026-12-09). Henry: "I'm thinking sets should be 5 units each, and take slightly different shapes." The beetle set is three ground units and two flying forms; the dinosaur set is four ground units, up to a 4x4, and one flier (above). Still open: which unit a set without a size draws for it.
- **Every ground sprite has:**
  - 8 facings, which are also its standing pose;
  - walk, and a jump for crossing a one-tile cliff, made in place while the game moves the unit (it replaced climbing, and swimming was dropped for boats; see the test below);
  - melee, ranged and special attacks (special also covers casting);
  - work: building, gathering and repairing;
  - death.
- **Every air sprite has:**
  - 8 facings, and a flying loop that is also its idle;
  - melee, only against other fliers ("air needs melee for air vs. air at least. I don't think we'll allow air to melee attack ground."), plus ranged and special attacks;
  - work on something on the ground: "I want air workers to be possible";
  - a death that burns up in the sky.
- **Every sprite also has an icon** for the selection panel and blueprint screen, and **marked recolor regions**: the team band plus its main colors.
- **Shared across a set:** projectiles and impact effects for ranged and special attacks.
- **Buildings are part of the set.** What a building skin contains isn't settled yet.
- **Units turn into boats on water,** the Civilization way, instead of swimming (2026-12-05): "For swimming I think we're going to need to do the boat approach, yes." PixelLab made no usable swim at 32 or 96 px. Still open: whether boats come per set or are shared by the game, and in which sizes.
- **The small-size, swim and climb test** ([`../art-tests/nano-banana-sprites/SMALL_SWIM_CLIMB.md`](../art-tests/nano-banana-sprites/SMALL_SWIM_CLIMB.md)):
  - **Small size works:** the 32 px scout's facings, walk, work and death passed.
  - **Swimming failed,** hence the boats.
  - **Climbing:** on a mock one-tile cliff, "frog jumping up is the closest. I think that one could work with just a bit of timing and positioning tweaks." The other jumps might work with the same tweaks; climbs came behind.
  - **Jumps pass for both test units** (2026-12-05).
    - **How the game plays a jump:** the unit moves only while the jump is in the air, eased (fast then slowing going up, slow then falling coming down), with a quick crouch and landing, and placed by its feet.
    - **The scout:** "up: tweaked looks great. down: tweaked works too. very happy with that."
    - **The Dinosaur:** it passed once it also kept half its walking speed through the air, taking off a little before the cliff going up and landing a little past the base coming down. "up, up carried, and down carried all look good". Without that, coming down "still lands too high".
    - **Cliff height is an illusion** (2026-12-05): a one-tile cliff is drawn one tile tall, so going down a cliff moves the unit a tile south on screen and going up a tile north. "the unit just needs to go north or south a tile, right? ... the height is an illusion". Crossing a cliff that runs north to south: one tile east or west plus a tile south (down) or north (up), the unit still facing east or west.
    - **One rule for every unit:** the scout's jumps also look right carried ("yes, carried scout looks good"), so every jump keeps half the unit's walking speed through the air.
    - **The concept is proven** (Henry, 2026-12-05): "there might be some human judgement needed but we can get to animations that I'm happy with". So each unit's jumps still get Henry's eye in production. Facing east or west, a sprite is placed by its body's middle, and its feet set where it takes off and lands. The Dinosaur's jump drew its feet about 11 px further back than its walk, so placing it by its feet made it land short going west; placed by its body, "up looks better".
    - **Cliffs facing north work** (2026-12-05): "scout looks about right. dinosaur south: up looks okay. dinosaur north: down still goes slightly too far off the clifif before jumping, but we're close." The plateau hides the rock face, and the low ground at its edge lies in its shadow. Units walk in the shadow, and a jump crosses only the edge: a unit dropping off northward travels a tile over the ground while dropping a tile, so it hops out and falls back to land just past the edge. The feet set the takeoff: going down, the front foot stops on the rim before the jump ("they walk past the edge before beginning the jump"); going up, the unit jumps once its front foot reaches the edge, not the carried distance short of it ("jump too early on the way up"). Leaping two tiles, over the shadow too, didn't work: "Are they jumping over the end of the shadow lol?" The units use the same north and south jumps. In the sim a cliff is a one-tile band that walkers can't enter; facing north it's a wall between two tiles instead (Henry: "north-facing cliffs don't have a blocked-off row"; a Stage 7 build item).
  - **Facings to check in production:** the Dinosaur's north and south were turned about 45 degrees, and its walks and jumps inherited that. PixelLab's 8-direction turn kept drawing north turned; its single-image turn from a straight south fixed it.
  - **Walk animations play at the unit's speed** (2026-12-05): "So I guess we need to slow down the speed of the animations themselves when people build units with different speeds." The game advances a walk by distance moved, one frame per stride measured for each facing. A 96 px unit's stride is about 10.5 px a frame facing east but 4.5 facing south, so one fixed frame rate can't keep its feet planted in every direction. For the test Dinosaur Henry picked 4 px a tick at the mock's 20 ticks a second, 80 px a second, as looking best.
  - **A sprite's ground point is its feet.** Facing north the Dinosaur's tail hangs 17 to 21 px below its feet, so placing it by its lowest pixel started its jump up the cliff face.
- *Claude's proposal, not confirmed:* the game draws flier shadows, the cloak shimmer, the resource a worker carries, spell effects (heal, slow, poison) and a transform flash, so no set needs art for them.

## Can Nano Banana make the sprites? Research summary (2026-12-04)

A subagent researched this; the hands-on test is [`../art-tests/nano-banana-sprites/PLAN.md`](../art-tests/nano-banana-sprites/PLAN.md). Its findings, as reported:

- **Verdict:** no public example shows Nano Banana making a full Brood War style unit, meaning 8 or more facings × idle, walk, attack and death, all consistent. Google's own model cards list imperfect character consistency, left/right confusion and limited 3D reasoning.
- **Plausible:** short animation cycles in one direction, 4 to 8 frames in one sheet, after rerolls, automatic clean-up (keying, grid recovery, slicing, foot alignment, a fixed palette) and some hand clean-up. Published workflows do this at up to 4×4 grids.
- **Weakest:** facings. No Nano Banana result with 8 or more checked facings was found. Asymmetric details flip sides, and the overhead RTS camera is untested.
- **Always fixed afterwards:** grid size, scale and foot position. The model's pixel size drifts between calls.
- **Versions:** Nano Banana 2.1 (`gemini-nano-banana-2.1`, October 2026) is the main candidate, at about $0.03 an image; Nano Banana Pro (`gemini-3-pro-image`) is the comparison. Neither outputs transparency.
- **Alternatives:**
  - The 3D route, which can start from Nano Banana concept art: image-to-3D, auto-rigging, then rendering.
  - PixelLab, a dedicated sprite tool with 8 directions and top-down views.
- **nb-pixel's gaps for this:**
  - It handles one sprite per image, so frame positions are lost.
  - It makes a separate palette per image.
  - It passes no reference images.
  - Its 64-colour and 6-bit options are DOS-specific.

## Soldier test results (2026-12-04)

The first test run used one clockwork soldier: [`../art-tests/nano-banana-sprites/soldier/RESULTS.md`](../art-tests/nano-banana-sprites/soldier/RESULTS.md).

- **Henry's verdict:** he watched all 13 Nano Banana walk cycles, and none look usable. Nano Banana is for concept art and standing masters only.
- **What the checks missed:** they passed several walks that look bad in motion. Every frame is a fresh painting, so the figure shimmers; the legs don't read as passing each other; and the size wobbles.
- **The revised plan, agreed with Henry:**
  - Nano Banana makes only the standing masters.
  - PixelLab makes the Dinosaur's facings and walk first, and Henry judges the walk before the rest runs.
  - Henry's eye on the GIFs is the gate; numeric checks only throw out obvious failures.

## PixelLab passes the gate (2026-12-04)

Henry judged three PixelLab Dinosaur walks ([`../art-tests/nano-banana-sprites/RESULTS.md`](../art-tests/nano-banana-sprites/RESULTS.md)):
- **Nano Banana's master, turned by PixelLab and animated with PixelLab's own walking template:** "very usable".
- **The same master, animated from the plan's motion text:** "decent", with a small jump in the hands between loops.
- **PixelLab alone, from the unit text:** "looks quite good", with a stutter step that makes it look big and limping.

Against the Nano Banana walks, "the difference is night and day". So PixelLab is the sprite route, and the rest of the PixelLab test runs. The 3D route stays only as a fallback.

## PixelLab's full test set (2026-12-04)

PixelLab made all three test units' full sets: 8 facings plus walk, attack and death in all 8 directions, from Nano Banana's masters ([`../art-tests/nano-banana-sprites/RESULTS.md`](../art-tests/nano-banana-sprites/RESULTS.md)). It cost $1.12 in PixelLab credits, about $0.35 a unit.

- **Henry:** "a lot of these animations look pretty good."
- **To redo:** all three attacks, the Dinosaur's and the Airship's deaths, and the Megabeast's walk facing north-west and south-west.
- **The recoloring test:** Henry loved swapping the main colors as well as the team band (decided, above).
- **The rerolls:** Henry found good ones for every attack and death he circled. PixMiniMax's reroll was good for all five; v3's only for the Airship's attack and death. The Megabeast's walk facing north-west still had bad back legs after two more tries, so it uses its north-east walk flipped, as Brood War mirrored its facings; Henry: OK.
- **Henry took PixelLab's Tier 1** ($12 a month, 2,000 generations). Everything he circled was rerolled with clearer texts, in two engines; the rerolls wait for his look. PixMiniMax cost 1 generation per direction, v3 at 8 frames 2–3.

## Claude's notes on recolorable main colors

- **Freely chosen colors still fit one 256-color palette.** The reserved indices are filled with each player's chosen ramps when a match starts, so they needn't be fixed colors.
- **The reserved band grows with each recolorable material.** For example, a team color plus two materials, at 8 shades each, is 24 indices per player, or 48 in a 1v1.
- **Per-unit-type choices would multiply that by the number of unit types.** Shorter ramps (the test used 4 shades) or player-wide primary and secondary colors would keep it down.
- **Sprites need their recolorable materials marked.** The test picked them by hue, which also caught the Megabeast's tusks and legs with its bone plates. Asking PixelLab for flat, distinct material colors, or tagging palette entries per sprite, would make it reliable.

## PixelLab (Henry asked, 2026-12-04)

From PixelLab's own docs; no independent quality tests were found.

- **What it is:** a tool made for pixel-art game sprites. It runs in the browser or as an Aseprite extension, and has an API and an MCP server (`https://api.pixellab.ai/mcp`), so Claude can call it directly.
- **Facings:** it makes all 8 facings in one run (S, SE, E, NE, N, NW, W, SW), from a low top-down, high top-down or side camera, at up to 168×168 px per frame.
  - It can start from text, from 1–4 concept images (so Nano Banana concept art could feed it), or rotate a single sprite you give it.
  - Cost: 10 "generations" per run at up to 85 px.
- **Subscription tiers** (from pixellab.ai's pricing section, read 2026-12-04; some tools use more than one generation per image):
  - **Free trial:** 40 generations, then 5 slower ones a day; images up to 200×200; basic text animation; API and MCP access; no map tools.
  - **Tier 1, Pixel Apprentice:** $12 a month, falling to $9 over months, or about 25% off yearly. 2,000 generations a month; images up to 320×320; text and skeleton animation; map tools. PixMiniMax animation needs at least this tier.
  - **Tier 2, Pixel Artisan:** $24 a month. 5,000 generations; up to 10 jobs at once with priority; images up to 512×512; experimental tools.
  - **Tier 3, Pixel Architect:** $50 a month. 10,000 generations; up to 20 jobs at once; a say in what the team builds next.
  - Generated images can be used commercially at every tier, but not to train models.
- **Animation:** animating from text, skeleton-based animation, and interpolating between frames.
- **Limits:**
  - 8 directions at most. Brood War had 32; 8 is closer to Warcraft II.
  - Color reduction, but no locking to a fixed palette, so we'd map to our own palette ourselves. **Update:** the API's animation call now takes a `target_palette` that every frame must use. Untested; it could put sprites straight onto the game palette, with recolorable materials on known entries.
  - Nothing published measures how consistent its facings and animations are.
- **Terms:** generated art can be used commercially, but not to train other models.

Sources: https://www.pixellab.ai/llms.txt, https://www.pixellab.ai/docs/tools/create-8-rotations-pro, https://pixellab.ai/, https://app.cinevva.com/guides/ai-pixel-art-generators

## Claude's notes on scaling pixel art (asked by Henry)

- **Scaling a finished pixel sprite while the game runs doesn't work well:**
  - At sizes in between, some rows of pixels double and others don't, so the sprite looks lumpy and shimmers as it animates.
  - Smoothing it instead blurs it.
  - Whole-number scaling (2×) stays crisp, but its pixels are fatter than everyone else's on screen.
  - Shrinking throws pixels away.
- **It works if the scaling happens before the pixels are made.** That's how Blizzard made Brood War's units: 3D models rendered down into palette sprites. If each library entry is a 3D model, the game can render it at the unit's size and in its colors, then reduce it to the palette. Every size comes out crisp, and color is applied the same way.
- **3D sources also solve facings and animation.** A Brood War style unit needs many facings (Brood War drew 17 and mirrored them to make 32) and several animations, all consistent with each other. That's hard with separate 2D drawings and automatic with a model.
- **The Brood War look forgives this.** Its sprites already look like reduced renders, unlike hand-placed DOS-style pixels.
- **Possible simplification:** a few size steps (say five), rendered when a faction is locked in or ahead of time, instead of every possible size.
