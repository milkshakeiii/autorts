# Making a unit's sprite sheet: what it takes to look right

Everything the sprite tests learned about getting a unit's animations to look right, so each new sprite sheet doesn't rediscover it. Sources: [`../art-tests/nano-banana-sprites/RESULTS.md`](../art-tests/nano-banana-sprites/RESULTS.md) (Megabeast, Dinosaur, Airship) and [`../art-tests/nano-banana-sprites/SMALL_SWIM_CLIMB.md`](../art-tests/nano-banana-sprites/SMALL_SWIM_CLIMB.md) (scout, jumps, cliffs). Henry's verdicts are quoted. Claude's measures and proposals are marked as such.

**Henry's eye on the GIFs is still the gate.** "there might be some human judgement needed but we can get to animations that I'm happy with" (2026-12-05). This list gets a new sheet most of the way, and Henry's look does the rest. It's a start, and grows as new sheets need more (Henry: "we may need to add to that … looks ok for a start though").

## 1. Generating with PixelLab

**Route**
- Nano Banana makes concept art and standing masters only. Its walks shimmer, because every frame is a fresh painting; of 13, Henry found none usable.
- PixelLab makes the facings and animations, in its high top-down view.
  - **From a master:** turn it into 8 facings with `/generate-8-rotations-v3`, then import them as a character. The character tool wants a south-facing reference, so turn first.
  - **From text:** use `/create-character-v3` for small units, since Nano Banana can't draw at an exact 32 px. The 32 px scout came out fine this way.
- Character templates: `mannequin` for two-legged units, `custom` for the rest. `custom` has no skeleton, so its animations come from text.

**Facings**
- **Check that north and south face straight.** The test Dinosaur's were turned about 45 degrees, and every walk and jump made from them inherited the turn. Henry spotted it: "it faces not-south and not-north".
  - The 8-direction turn drew north turned twice, even with a straight south kept.
  - The fix: PixelLab's single-image `/rotate` from a straight south. It takes only 16, 32, 64 or 128 px canvases, so pad and crop.
- **Remaking animations from corrected facings:**
  - Most animations take the facing as a custom start frame, one direction per request.
  - The walking template won't take a start frame. Instead, import a corrected copy of the character: `/create-character-v3` with the reference plus 7 direction images, which costs 0.25 generations and draws nothing. Then run the template on the copy.
- **Make 5 directions** (south, south-east, east, north-east, north) **and mirror the west side**, as Brood War did. Henry OK'd this, but judge it per unit, because one-sided details swap sides. The Dinosaur's north-east nearly faced east, so flipped, it nearly faced west.

**Animations**
- **Walk:** PixelLab's own walking template (PixMiniMax, `template_action: walking`). Henry: "very usable".
  - **When a gait has to match across facings** (six legs, so far): draw each facing from one rig built in 3D. The route and its lessons: [`rigging.md`](rigging.md).
- **Everything else:** PixMiniMax from text, at 8 frames, 1 generation per direction.
  - v3 costs 2–3 generations, and on rerolls Henry passed only 2 of its 5 against all 5 of PixMiniMax's.
- **Texts that worked:**
  - Say it stays in place: "jumps in place: crouches, springs up, then lands … it stays on the same spot".
  - End on the start pose: "then returns to the starting pose".
  - Say where an effect comes from and keep it small: "the flash is at the shoulder cannon, nothing on the ground".
  - Rule out stray effects: "no lightning, no glow".
  - Leave projectiles out of attacks; they're separate sprites.
  - For the team band, ask for "a saturated pure blue sash … no other blue anywhere".
- **Don't ask for:**
  - **swimming:** at both sizes PixelLab drew the unit wading in and sinking, so units become boats on water;
  - **climbing:** PixelLab drew rock into the sprite, so a jump crosses cliffs instead (section 4).
- **Look for:**
  - a weapon passing through the body (the scout's spear did, even after a reroll);
  - a loop point that doesn't match (the Airship's flight);
  - a team band that turns out of view and flickers (the Dinosaur's banner);
  - frames touching the canvas edge.
- **API quirks:**
  - A request takes only as many directions as the account has free job slots; resubmit the rest.
  - Animation canvases can come out bigger than the character's (the 32 px scout's are 44 px).
  - One flight came back with its starting pose stored as frame 1 of 9; drop it.
- **Don't re-snap frames.** PixelLab keeps each animation aligned on one canvas, and snapping would erase bobs and falls.
- **Palette:** PixelLab delivered 1,200–2,000 colours per unit, mapped to the game palette afterwards. Its `target_palette` option is untested.

## 2. Where a frame stands: the ground point

- **The ground point is the feet, not the lowest pixel.** Feet: the lowest pixel on each side of the body's middle (its median column), averaged.
  - **Facing north, a long tail hangs below the feet.** On the Dinosaur it hung 17 to 21 px below them, so placing it by its lowest pixel started its jump halfway up the cliff. Trace the tail up from its tip, row by row, until it widens into the body, and leave it out.
- **Walks are placed by their feet averaged over the cycle,** between the front and back foot. A single frame's foot swings by up to 11 px, and placing by one frame made the Dinosaur "land a little high".
- **Facing east or west, a long body is placed sideways by its middle,** for the walk and the jump alike. The Dinosaur's jump drew its feet about 11 px further back than its walk, so placing by the feet slid it back and it landed short. Placed by its body, "up looks better".

## 3. Walking speed

- **A walk advances by distance moved:** one frame per stride, measured for each facing (Henry: "we need to slow down the speed of the animations themselves when people build units with different speeds"). Then any speed keeps the feet planted.
- **Strides differ by facing,** because the high top-down view foreshortens north and south. Claude's measure, of how far the planted foot moves per frame:

  | Unit | East | South |
  |---|---|---|
  | Dinosaur, 96 px | 10.5 px | 4.5 px |
  | Scout, 32 px | 2.25 px | not measured |

- **Check it on pebbled ground,** where sliding feet show. For the Dinosaur Henry picked 4 px a tick at the mock's 20 ticks a second (80 px a second) as looking best.
- *Claude's note:* strides were measured by hand from the frames. Production needs this measured automatically, per facing.
- **In play, the leg speed changes with facing** (Claude's measure). A frame per stride measured in each facing kept the feet planted in each GIF, but a unit that turns changes its leg speed: the Megabeast's legs go 1.5 times as fast north and south as east and west, the Dinosaur's 2.2 times. Claude first took Henry's "The movement of the mega beast is different between the different directions which isn't desirable" for this. Henry: "It's not about the speed primarily it's more just the pattern of the leg movement keeps changing with the six legs" (see "Still open"). Playing one pace in every facing keeps the legs even, and the feet slide wherever that facing's stride differs. The test sprites' strides differ by more than the view's foreshortening would explain (the scout's diagonal strides are longer than its east-west one), so the walks themselves take uneven steps. *Claude's proposal for new sheets:* walks whose steps cover the same ground in every facing, so one pace keeps every facing's feet planted. Measure each facing's stride as the sheet comes in and flag any that's far off. Henry, on the scout in the walks scene (`autorts --walks`): "The right two look good. The left one indeed has uneven stride pace." So a walk plays one pace in every facing. The demo uses the side-on stride, which keeps the feet planted side on, where sliding shows most (Claude's pick of the two).

## 4. Jumps across a one-tile cliff

A jump is made in place, and the game moves the unit. All of this passed Henry's eye on both test units.

**Timing, from the jump's own frames**
- **Air frames:** the feet are lifted at least a quarter of the highest lift, and at least 2 px.
- **Before the air:** skip frame 0, a standing pose. Play the crouch frames 2 ticks each, with the unit still.
- **In the air:** 2 ticks a frame, and the unit moves only in the air.
- **Landing:** the first landing frame holds 2 ticks, any later ones 1. The crossing takes about 0.6 to 0.7 s.

**The path**
- **Over the ground:** an even speed.
- **Up or down:** eased like a real jump. Going up is fast then slowing, `1 − (1 − u)²`; coming down is slow then falling, `u²`.
- **Carry:** every jump keeps half the unit's walking speed through the air, so it covers 0.5 × speed × ticks in the air beyond the cliff itself. The Dinosaur needed it to stop landing high; the scout looked right with or without it.

**Takeoff and landing, by the feet**
- **Taking off:** the front foot is at the edge, never past it. (The south-facing jumps passed placed by their average foot, before this rule; the east-west and north-facing ones needed it.)
- **Landing:** the back foot is clear of the edge.
- **On the low ground, nothing below the cliff's height reaches into the rock.** Henry: "there's a bug where the Dino's nose clips through the terrain sometimes" (2026-12-05). Crouching to climb an east face, the Dinosaur's head dropped to 24 px high, 20 px into the plateau. So a long head or tail moves the takeoff (going up) or the landing (going down) back from the cliff. Beside an east or west face, any part lower than the cliff stays out of the face's slope, which runs from the cliff's height on the plateau's side to nothing on the low side. In the shadow under a north edge, nothing shows below the edge. The client's `jumps::in_rock` is the rule, and a test runs the demo's script against it. The Dinosaur now climbs an east or west face from 38 px out instead of 4. Facing the south rock face, how far back a part is can't be told from how high it is, so that face has no such rule.
- **Where the carried distance goes:**
  - going down, after the landing (it lands that far past);
  - going up a south, east or west face, before the takeoff (it takes off that far short);
  - going up a north-facing edge, after the landing. Taking off short there was "too early".

## 5. Cliffs, facing by facing

**Cliff height is an illusion.** A one-tile cliff is drawn one tile tall, so going down a cliff moves a unit a tile south on screen, and going up a tile north. Henry: "the height is an illusion, right?"

| The cliff faces | On screen | Going down | Going up |
|---|---|---|---|
| South | A tile-tall rock face | Jumps a tile south, down the face, facing south | Jumps a tile north, facing north |
| East or west | A one-tile column of face | A tile sideways plus a tile south, still facing east or west | A tile sideways plus a tile north |
| North | No face: the plateau's edge, with low ground in its shadow in front of it | Hops out over the edge and falls back, landing just past it, facing north | Rises from the edge and comes down onto the plateau, facing south |

- **North-facing, the unit travels a tile over the ground** (the tile hidden behind the plateau) while dropping a tile, so on screen it moves only the carried distance.
  - Leaping two tiles, over the shadow too, looked wrong: "Are they jumping over the end of the shadow lol?"
  - The shadow is part of the look: "you removed the shadow instead of fixing their jump?"
- **The sim:** "north-facing cliffs don't have a blocked-off row". A north-facing cliff is a wall between two tiles, while the other facings are a row of cliff tiles ([`../FIRST_PLAYABLE.md`](../FIRST_PLAYABLE.md), Stage 7).
- **Placeholder art:** hatching on an east-west face slopes down toward the low side, with the drop.
- **No extra unit art:** the north and south jumps serve north-facing and south-facing cliffs alike.

## 6. Judging

- **Henry's eye decides; the numbers only flag.** The checks flagged the walk Henry called "very usable", and passed Nano Banana walks that looked bad in motion.
- **What makes a GIF worth judging:**
  - it shows units moving on terrain, at the unit's speed;
  - the ground is pebbled, so sliding shows;
  - before and after lanes sit side by side, each labelled;
  - previews are at ×2 to ×4, with a still at the game's own scale.
- **Things Henry caught that the numbers didn't:**
  - facings turned 45 degrees;
  - landing high, landing short, starting late;
  - feet stepping past the edge before a jump;
  - a spear passing through the body;
  - a projectile inside an attack;
  - jumping over the shadow.
- **Before showing a GIF,** look at its frames for framing, pops between animations, and the feet against the edge (Claude's habit). Claude's read is marked as Claude's and never counts as a pass.

## 7. What a sheet should carry into the game (Claude's proposal)

Each of these is measured in the test's [`check.py`](../art-tests/nano-banana-sprites/check.py) and could be computed when a sheet is imported, then judged in GIFs:
- per animation and facing: the ground point (`_feet`, with the tail left out facing north) and the body's middle;
- per walk and facing: the averaged ground point (`_feet_anchor`) and the stride;
- per jump and facing:
  - which frames are crouch, air and landing, and how high each lifts (`_crossing`);
  - where the front and back feet sit at takeoff and landing (`_feet_lr`).

The movement demo's export ([`export_demo.py`](../art-tests/nano-banana-sprites/export_demo.py)) already carries the ground point, the strides, and for every frame the feet: the lowest row left and right of the body's middle, and the left and right ends of the bottom rows. The client places jumps from those ([`jumps.rs`](../crates/client/src/jumps.rs)).

## Still open

- **Other body plans.** Henry: "four-legged creatures may need some attention." The placement and jump work was done only on two-legged units, the scout and the Dinosaur. Claude's notes on what may not carry over:
  - The feet measure takes the lowest pixel on each side of the body's middle. That suits two feet seen from in front or behind. A four- or six-legged unit facing east or west has its feet spread along its body, front pair and back pair, so its lowest pixel on each side may be the same pair of feet.
  - Its stride and its takeoff edge may need the front and back pairs measured apart.
  - The Megabeast, the six-legged test unit, walked well with PixelLab's template except facing north-west and south-west, which needed its north-east walk flipped. It hasn't jumped or been placed on terrain yet, so it's the unit to try this on.
  - **A six-legged gait changes with facing.** In the movement demo, Henry: "The movement of the mega beast is different between the different directions which isn't desirable … It's not about the speed primarily it's more just the pattern of the leg movement keeps changing with the six legs" (2026-12-05). Each facing looked fine in its own GIF; turning in play shows the gait change. The cause, Claude's read: PixelLab's walking template wrote each direction's walk on its own, and the Megabeast's character had no skeleton to share (template `custom`; the two-legged units used `mannequin`). So each facing got its own gait, and only mirrored pairs match (east and west, north-east and north-west).
  - **Tried, timeboxed: one gait, drawn by PixelLab in every facing** (Henry: "Let's try it but let's also timebox this because it's fine if we just can't use six legged units"). PixelLab has no six-legged skeleton; its animal ones (bear, cat, dog, horse, lion) are four-legged. But it can take a custom rig. [`skel_walk.py`](../art-tests/nano-banana-sprites/skel_walk.py):
    - Asked without a rig, PixelLab's `estimate-custom-skeleton` built one from the east-facing image on its own: six legs (front, middle, hind; near and far), three joints each, plus spine, head, tusks and crest. Given that rig and the east image as a reference, it placed the same joints on the other facings.
    - The script writes one tripod gait (left front, right middle and left hind step together, then the other three) and moves each foot and knee along the facing's direction on screen.
    - `animate-with-skeleton-v3` draws the 8 frames from those poses, one call per made facing. The west-side facings are flips.
    - It cost 20 generations: 5 to place the joints and 15 to draw the walks.
    - The new walk's strides are also closer across facings (1.7 to 2.1 px, against 2.0 to 3.1 for the template walk). The demo uses it now.
    - Henry: "The megabeast_skel_walk.gif is a huge disaster BUT, the rigging thing is interesting. I'd be interested to see whether an actual correct six-legged rig would look correct."
    - Why, Claude's read:
      - Facing south, PixelLab's placed rig was wrong: the far legs' joints bunched under the head instead of on the legs.
      - Facing east, it put the far legs' joints inside the body.
      - The gait moved joints flat on screen, with no depth and no body motion, so steps toward or away from the camera had nothing to go on.
      - Even facing east, where the rig was right, the drawn legs only loosely followed the poses.
    - One last attempt, with a rig built correctly, once Henry has seen the plan. If that doesn't hold, six-legged units are out for now.
  - **Step one of a rigged walk is the standing pictures** (Henry: "Let's slow down. What's step one of building the rigged walk? Getting individual facing frames we're happy with?"). PixelLab draws each walk frame by re-posing that facing's standing picture. So each picture must look right, and all of them must show one body in one stance, so one rig fits them all. The first try skipped that check.
    - On the Megabeast's five, Henry: "does this thing have a bony tail appentage or not? let's just get rid of the bony tail appentage. the north facing one is also angled too far east".
    - Remade, 3 generations: PixelLab's turnaround from the straight south, with text saying it has no tail and stands with all six legs under it. Also a north from PixelLab's single-image turn, plainer than the rest and showing four legs. [`previews/megabeast_stances.png`](../art-tests/nano-banana-sprites/previews/megabeast_stances.png) shows them before and after.
    - **Henry rejected the remade set:** "these don't work, they have hallucinations everywhere. I can't even tell how many legs it has."
    - **What made each set.**
      - The originals were turned from Nano Banana's picture, which faced south-east. PixelLab's eight-way turnaround drew the other seven from it.
      - The remake was turned from one of those seven, the straight south. That view is head-on and hides the legs and the body's length, so PixelLab had to invent the rest of the body. It was also a copy of a copy.
      - **Lesson:** turn from the picture that shows the most body, and from the original picture, not from one a model already turned.
    - **No picture settles the leg count, not even Nano Banana's.** Claude's read: Nano Banana's picture shows four or five legs. Every facing since was drawn by a model working from "six-legged" in the text. The bony thing behind the north-east original may be its hind legs drawn to look like a tail.
    - **What the test is for now.** Henry: "this is actually less about six-legged units for me now and more about figuring out whether rigging can help improve the animation consistency. try a new one."
    - **New masters, 6 Nano Banana calls (4 Nano Banana 2.1, 2 Pro).** Each is the Megabeast facing east, with text placing six legs as a rig needs them, each with a knee, and no tail (`run_nb.py P2`). All but one were drawn bigger than the 96 px canvas. [`previews/megabeast_side_masters.png`](../art-tests/nano-banana-sprites/previews/megabeast_side_masters.png) numbers them, as drawn and at game size, next to the old east. Its game-size row was shrunk by resampling, which nb-pixel's README warns breaks one-pixel outlines, so that row isn't a fair look. These came from the test's own recipe (the same one as the Dinosaur's and the first Megabeast's masters), not from Henry's `nb-pixel generate`.
    - **Two more ways, with the same body text** (Henry: "try nb-pixel, and try pixelLab alone"). `side_masters.py`:
      - 4 from Henry's `nb-pixel generate` with a 48×48 grid hint, 4 Nano Banana calls. They came out 82 to 96 px wide, so none needed shrinking.
      - 4 from PixelLab alone, 4 generations. Pixen, the model that drew the frog's first picture, was asked straight for an east-facing picture on a 96 px canvas.
      - [`previews/megabeast_side_masters_2.png`](../art-tests/nano-banana-sprites/previews/megabeast_side_masters_2.png) numbers all eight, each at the size it came out.
      - Claude's read: nb-pixel's look like P2's, heavy like a mammoth with thick legs that run together. Pixen's look more like beetles, with thin legs that stand apart and can be counted. But they face south-east more than east, and their colours wander from the palette.
      - **Henry: nb-pixel over PixelLab.** "the nb-pixel ones look more like what I want". The PixelLab ones "don't look recolorable" and "the style just isn't as close to what I want." Of nb-pixel's, "nb-pixel 3 looks pretty good even though it's more mammoth-like and less beetle-like. It's also facing kind of SE. We could try again with asking for SE and with asking for it to be more beetle-like."
    - **Turning doesn't have to start from east.** PixelLab's eight-way turn starts from any facing, and the first Megabeast and the Dinosaur were both turned from south-east. East was only picked to show every leg for the rig.
    - **South-east rounds, all `side_masters.py`, 17 Nano Banana calls in all.** [`previews/megabeast_se_masters.png`](../art-tests/nano-banana-sprites/previews/megabeast_se_masters.png) numbers them:
      - 1–2: nb-pixel 3's body text, now facing south-east.
      - 3–6: "more beetle-like" text. All four got thin insect legs. Henry: "I do want the thick, stubby legs, not actual beetle legs."
      - 7–10: a beetle's segmented domed shell on legs "thick, short and stubby like a tortoise's or an elephant's".
      - 11–13: PixelLab Pixen with the same stubby text and a few named flat colours, 3 generations (Henry: "we could just try prompting pixelLab differently"). The first Pixen round had asked for "thick and straight" legs; its thin legs came from "rhinoceros crossed with a beetle".
      - Henry: "honestly all of 1-10 look good." He turned down nb-pixel 3 because it faces east-south-east, and PixelLab's because they "look slightly worse art quality and they only have 4 legs."
    - **The turn.** Claude picked 8: a beetle's shell on stubby legs, squarely south-east, with its legs standing furthest apart of the ten. PixelLab's eight-way turn from it cost 2 generations, on a 112 px canvas so the tusks aren't cut. [`previews/megabeast_se_turn.png`](../art-tests/nano-banana-sprites/previews/megabeast_se_turn.png) labels each frame with the facing PixelLab returned it as.
      - Claude's read: south-east, east and north-east look right. After that the facings fall behind. The one labelled north turns toward north-east, the one labelled north-west faces straight north, and west is drawn three times (labelled west, south-west and south). So there's no true south or south-west.
      - Claude's read: the pick's one blue stripe came back as several.
    - **South redrawn alone** (Henry: "Yes, redraw south").
      - Kept from the turn: south-east, east and north-east, plus its "north-west" frame as north.
      - The west side is those three mirrored.
      - One more call sent the seven as finished facings and drew only south, for 2 generations. The seven came back unchanged.
      - [`previews/megabeast_se_stance.png`](../art-tests/nano-banana-sprites/previews/megabeast_se_stance.png) shows the eight, and [`previews/megabeast_se_stance.gif`](../art-tests/nano-banana-sprites/previews/megabeast_se_stance.gif) turns through them.
      - Henry: "those look pretty good. show me a rig attempt".
    - **Second rig attempt: one rig in 3D** (`rig3d.py`).
      - What went wrong the first time: PixelLab placed a flat rig on each picture, and the gait moved its joints in 2D.
      - The skeleton: six legs (hip, knee, foot), a spine, the head and tusks, built once in 3D. Every facing is that skeleton turned and projected, with each joint's depth, near or far side, and draw order.
      - The gait: a tripod gait (front and hind legs on one side step with the middle leg on the other), written once in 3D. So every facing walks the same way by construction.
      - **PixelLab drew each facing with its own tilt and size.** Its south-east lies flatter than any one camera would show, and its north-east is turned 15 degrees toward east. So each made facing has its own camera, fitted by least squares with the body's measurements to points read off the pictures by eye. The fit lands within 4 px of every point.
      - Only east was animated, for 3 generations. PixelLab: 386 of 400 used.
      - Previews:
        - [`previews/megabeast_rig_rest.png`](../art-tests/nano-banana-sprites/previews/megabeast_rig_rest.png): the rest pose on each picture.
        - [`previews/megabeast_rig_gait.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_gait.gif): the gait as stick figures in all eight facings.
        - [`previews/megabeast_rig_walk.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_walk.gif): east's drawn walk beside its rig.
      - **Henry on the first look.** "megabeast_rig_gait.gif looks really cool. this definitely seems to be getting the idea". His concerns:
        - "the body is unnaturally still";
        - green and blue: "sometimes there's a mix on one leg of green and blue and sometimes there are four green and two blue".
      - **The audit.** The colours were near and far from the camera, worked out joint by joint, and the joint's height counted as nearer. So a high hip could come out near while its foot came out far: east's hind right leg, south-east's front left, north-east's front right. East's drawn walk was sent to PixelLab with that hind right foot behind the body.
      - **Fixed.** Each leg now gets one side for the whole leg, from where its foot stands across the ground:
        - near: draw order 2;
        - beside the body: 1, the same as the body (the middle legs facing north or south);
        - far: 0.
      - Depth is measured across the ground too. The previews colour each leg by that side: blue near, green far, white beside the body (Henry: "no need to show me left and right, it's easy to see by eye").
      - **Body motion.** The body sinks 1.5 px at each touchdown and rises between. It rolls 4 degrees toward the side with two feet down and shifts 0.8 px that way. The head nods a little behind the body. It's written in 3D, so every facing gets the same motion.
      - Henry: "body movement looks good". On white, Claude's note: PixelLab describes a joint's `side` as "near, mid (the middle, e.g. a spine or tail) or far". Using `mid` for legs beside the body stretches that. Before the diagonals are animated, their beside legs should get near or far, keeping `mid` only for north's and south's middle pair.
      - **East redrawn** from the fixed rig with the body motion, 3 generations (Henry: "ok let's see east. no need to worry about running slightly over the generations budget"). PixelLab: 389 of 400 used. The top of the shell now moves 3 px over the cycle; in the first drawing it was still. [`previews/megabeast_rig_east_compare.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_east_compare.gif) puts the first drawing, the redrawing and the rig side by side. Waiting on Henry's eye.
      - **The other four drawn facings animated** (Henry: "Yes, animate the rest"): south-east, south, north-east and north, 3 generations each. The west side is mirrored. PixelLab: 401 of 420 used; the cap went up 20 on Henry's word above.
        - Before sending them, `mid` was kept only for the middle legs facing north or south. On the diagonals every leg is now near or far, as PixelLab's description of `side` reads.
        - [`previews/megabeast_rig_walk8.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_walk8.gif): all eight facings walking. [`previews/megabeast_rig_gait.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_gait.gif) was redrawn with the new sides.
        - Claude's read, not a pass: looking over the 32 new frames as stills, I saw no obvious breaks, such as a missing leg or a reshaped shell. Facing south and north the legs move only a little, because the steps go toward and away from the camera.
      - **Henry on the eight facings:** "this is quite interesting. we should document what we've learned here and use it throughout our game development." So the route and its lessons are now [`rigging.md`](rigging.md). His problems:
        - north: "the legs are in the wrong place. I think that's because of how off the rigging was from the sprite. And the north sprite's facing is a bit off in the first place";
        - north-west: "the front left leg is misplaced and again i think it's because the rigging is off from the sprite";
        - north-east: "the top right leg is wrong too".
      - **The cause, Claude's read:** the fitted camera lands only the points it was fitted to. Facing north, it put the front legs and the head up on the shell. Facing north-east, it put the near front leg's knee out on the tusk and the far hind foot below the rump. PixelLab drew legs where the rig said.
      - **North redrawn** alone, the other seven sent as finished facings, 2 generations (`side_masters.py redraw north`). It now faces straight away and shows all six legs. The first one is kept as `north_v1.png`.
      - **The rig pinned to the pictures** for north and north-east (north-west mirrors north-east). Each visible leg's hip, knee and foot are read off the picture by eye. North-east's hidden far legs are kept inside the outline in every frame. The gait still comes from the 3D rig.
        - [`previews/megabeast_rig_pinned.png`](../art-tests/nano-banana-sprites/previews/megabeast_rig_pinned.png) and [`.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_pinned.gif) show each rig as first sent beside the pinned one.
        - Henry: "show me the new rigging before you send it." So north and north-east aren't drawn again yet. PixelLab: 403 of 420 used; drawing both costs 6.
      - **Henry on sideways sway:** "the south-east and south-west animations currently look more natural than the E, NE, NW, and W ones, because in addition to the up and down bobbing of the body, there's a very slight lateral sway as well". The roll and sway go across the body, so facing east and west they point into the screen. Claude's measure: the drawn shell moved 1.4 px sideways facing south-east and 0.3 px facing east. The rig now also surges along the body (1.5 px, twice a cycle), so facing east it moves sideways on screen. The new east rig is in the same preview, not drawn yet ([`rigging.md`](rigging.md), "Lessons").
      - **Henry: "the ones that I want to redo are S, N, NW, and NE for the legs, and W and E for the sway".** East, north-east and north were drawn again (9 generations; PixelLab 412 of 420). West and north-west mirror two of them.
        - Claude's measure: the shell now moves sideways 3.0 px facing east (0.3 before) and 3.4 px facing north-east (0.3). Facing north it moves 1.0 px (1.5 before).
        - South's hind legs ran along the shell's upper sides in its first rig, and its walk grew legs there. Its rig is now pinned too, with the hind legs inside the shell. Not drawn yet: waiting on Henry's look.
        - [`previews/megabeast_rig_redraw.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_redraw.gif) shows the first walks beside the new ones. [`previews/megabeast_rig_walk8.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_walk8.gif) is updated. The earlier walks are kept in raw/ as `east_v2`, `north-east_v1`, `north_v1`, `south_v1` and `south-east_v1`.
      - **Henry on the redraws:** "The legs are much improved."
        - On the surge: "It looks like we added forward-backward motion to the body. That's not what we wanted. We wanted a subtle left-right sway like the SE and SW have. I think bob-only is better than the one with added forward-backward motion." So the surge is out of the rig, and east is back to its second walk (bob-only, kept as `east_v2`; the surge walk is kept as `east_v3`). Facing east and west the beast's left-right sway points into the screen, so there it can't show as left-right movement ([`rigging.md`](rigging.md), "Lessons").
        - North-east and north were drawn with the surge, so they're to draw again without it.
        - On south's pinned rig: "The green one appears too far inside the shell and the blue one doesn't meet the leg at the point the leg meets the body". Now the front hips sit where the front legs meet the shell, and the hind legs start from their place in 3D and move just inside the outline.
        - Then: "The green leg's foot is inward from the joint above it, but it looks like it should be outward". The 3D leg had each knee 3 px outside its foot, where the drawn legs splay the other way. Fixed in the skeleton: each knee now stands 3 px inside its foot.
        - Then: "now the knee is back to being too far inside the body" (6 px inside the shell's edge). Now a hidden leg slides out from its 3D place to the outermost spot where it stays hidden in every frame; south's hind knees sit about 2 px inside the edge.
        - Then Henry marked where he saw the hind legs, on the rounded bump at each upper side of the shell: "I've marked the places where it looks to me like the green joints should be. Do you agree?" Claude agreed. Facing north the same bump was already read as the far legs; facing south it had been misread as the top of the middle leg. South's hind legs are pinned to his marks, and the middle leg's hip moved below the bump.
      - **South, north-east and north drawn again** from the pinned rigs, without the surge (Henry: "Yes, draw all three"), 9 generations. PixelLab: 421 of 425; the cap went up 5 for it. The walks drawn with the surge are kept as `north-east_v2` and `north_v2`.
        - Claude's read, not a pass: no lost legs or reshaped shells. Claude's measure: south's shell now sways 1.4 px sideways, like south-east's (0.8 before). North-east has the bob only; its sway points mostly into the screen.
        - [`previews/megabeast_rig_redraw.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_redraw.gif) shows them beside their first walks; [`previews/megabeast_rig_walk8.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_walk8.gif) all eight facings.
        - Henry: "looks pretty good". The same walk in the sprite test's layout (x3, 10 fps): [`previews/megabeast_rig_walk_8dir.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_walk_8dir.gif).
        - Henry: "there's just one problem left. the tusks are 'walking' in the south-facing one. otherwise it looks good. we should definitely document our learnings and use this where appropriate, I'm excited to have learned about this rigging technique."
        - The rig had one tusk point, on the chin, and PixelLab walked the two hanging tusks like legs. Now each tusk has a base and a tip that move only with the head, and the text says the tusks stay still while the six legs walk. [`rigging.md`](rigging.md) now ends with a checklist for the next unit.
        - On Henry's "Yes, draw south", south drawn a third time from that rig (3 generations, 424 of 425 used). *Claude's measure:* the tusk tips used to rise and fall 8 to 9 px in turn; now they move together within 3 px, with the bob. Henry: "Yes, tusks fixed".
        - Henry: "in the NW/NE walk before we fixed the rig, there was a far-side leg that showed up in shadow in just maybe half of the frames. That really helped the illusion that there is a full set of three legs there on the other side. Can you put those back at all? Maybe just splice them in". The first north-east walk's far hind foot (frames 1 to 4) is now pasted behind the walk in use (`rig3d.py splice`, no generations). Henry: "Yes, keep it".
        - In the movement demo since Henry's "Yes, use it" (`autorts --sprites`; `export_demo.py` reads rig3d.py's standing pictures and walks). It's drawn larger than the template walk's Megabeast: about 86 to 95 px across against 59 to 72, near the Dinosaur's size. Its measured strides are 2.9 px a frame side on, 2.0 on the diagonals and 1.0 north and south; the demo plays every facing at the side-on stride. Two demo tests moved with it: a click picks the middle of its picture, and the rock test lets a foot touch the plateau beside the ramp by up to 3 px, as it already did beside a cliff face. Henry, on it in the demo: "I'm pretty happy with the animations".
        - **Its ranged attack: a crystal shot** (2026-12-06). Henry: "We could just have the biggest crystal shine or pop, disappear, and grow back. Combined with a projectile and maybe a little surge that should look fine I think as long as it works for every angle." Edits by hand were ruled out: "Manual edits won't work in general even if we get this one to look okay."
          - **First try, from text** (Henry: "Try it from the text and we'll see"). PixMiniMax drew 8 frames in each drawn facing, starting from its standing picture: "the tallest violet crystal on its back glows bright, bursts in a small flash and vanishes, the body surges forward slightly, then the crystal grows back", with legs planted, "only that one crystal changes" and no projectile (`run_pl.py crystal`). It needed a PixelLab character, so the rigged Megabeast was imported from its 8 standing pictures, which draws nothing (0.25 generations). The drawing cost 1 generation a facing. PixelLab: 429 of 430 used; the cap went up 5 on Henry's word above.
          - PixMiniMax drew on canvases bigger than the 112 px standing pictures, up to 180 by 132 px, so the preview places each standing picture where it best matches the first frame. [`previews/megabeast_crystal_shot.gif`](../art-tests/nano-banana-sprites/previews/megabeast_crystal_shot.gif) (`check.py crystal`) plays each shot from the standing picture, held half a second between shots.
          - Claude's read: facing south and north, one crystal pops and grows back, as asked. Facing south-east and north-east, the whole crest vanishes; north-east's grows back pinker, and south-east's grows back as one crystal. Facing east, the flash is a white ball, and the crest comes back smaller. The flashes differ in size and colour from facing to facing.
          - **Henry: "some are better than others but overall these seem totally acceptable. I need to see them in game to but sure but i'm glad it looks like this will work for ranged attacks."** The details that differ go on the backlog (in [`../FIRST_PLAYABLE.md`](../FIRST_PLAYABLE.md), Stage 7). *Claude's read:* so PixMiniMax from text is good enough for a one-off motion like this, where the legs stay still, and the rig is for gaits.
          - **In the movement demo** (Henry: "let's just put them in"). `export_demo.py` exports it as the Megabeast's `attack`, standing where its standing picture sits in the first frame. `F` makes the selected units with an attack stop and make it once in place, at 10 frames a second; a move order cuts it short. With no window (`--frames`), the script has the Megabeast fire at each stop. No projectile yet. [`previews/megabeast_crystal_shot_demo.gif`](../art-tests/nano-banana-sprites/previews/megabeast_crystal_shot_demo.gif) shows it at three stops, facing south, north and south-east. Henry: "ranged attack in game looks pretty good 👍".
        - **Its death, the next animation tried from text** (2026-12-06; Henry: "see if the next animation works equally well (work? death?)"). Claude picked the death, since it needs no choice about how the unit looks doing it, where a beetle's work does, as its ranged attack did. PixMiniMax, 8 frames a facing from its standing picture: "struck hard, its six legs buckle and it collapses onto its belly, then slumps over onto its side and lies still on the ground, back plates cracked and the violet crystals on its back broken and dark", with "no lightning, no glow, no blood" (`run_pl.py se death`). PixelLab: 434 of 435 used; the cap went up 5 on Henry's word above. [`previews/megabeast_death.gif`](../art-tests/nano-banana-sprites/previews/megabeast_death.gif) (`check.py se death`).
          - Claude's read: in every facing it sinks onto its belly with its legs splayed and its crystals going dark, and none rolls onto its side. Facing south, south-east and north-east, a red hit flash or red specks show in the first frames despite "no blood". Facing north, the body turns as it falls. East has no flash and cracks along its plates.
          - **Henry: "death gifs look good too. I'm missing the far set of legs a bit in the NE one but it's not critical."** So the text route worked a second time. Facing north-east the far legs go as it falls, as they did in the walk before the splice ([`rigging.md`](rigging.md)).
        - **Its work: digging with its tusks** (2026-12-06). Asked how it should look when it builds, gathers or repairs, Henry picked Claude's first idea: "Digs with its tusks". PixMiniMax, 8 frames a facing from its standing picture: "lowers its head and digs its tusks into the ground in front of it, scrapes and prods twice, then raises its head back to the starting pose", legs planted, crystals still, "no other effects" (`run_pl.py se work`). PixelLab: 439 of 440 used; the cap went up 5 on Henry's choice. It loops while the unit works, so [`previews/megabeast_work.gif`](../art-tests/nano-banana-sprites/previews/megabeast_work.gif) (`check.py se work`) plays it twice from each standing hold.
          - Claude's read: facing south-east, east and north-east, the head goes down and the tusks dig. Facing south and north the head is hidden or end-on, so mostly the dug earth shows. In every facing but north, the earth it digs up is still there in the last frame, so as the loop starts over it vanishes. Its colour changes by facing: grey stones south, brown south-east and east, dark violet north-east.
          - **Henry rejected it:** "problems with this one. dirt and stuff is being hallucinated in and the north facing one hallucinates some kind of tail. NE hallucinates a trunk." So the first animation where the head moves invented parts, where the crystal shot and the death, which kept the head still or let the body fall, didn't (Claude's read). The dirt counts as made up too: work also stands for building and repairing.
          - **On the rig.** Henry: "Use the rig". The 3D rig got a dig (`rig3d.py dig`): legs planted, the front of the body dips 2 px, and the head lowers, reaches forward and pitches down until the tusks reach the ground, then rakes back and lifts, once a loop. Before that, the tusk joints were pinned to the drawn tusks facing north-east, east and south-east: the rig's tusks hang short and straight down, where the pictures' curl forward and up, so its joints sat out in empty space (*Claude's read:* where the text dig grew a trunk). Facing north the head is hidden behind the shell, so it stays still there and only the body dips. *Claude's measure:* the tusk tips go down 8 to 10 px at the bottom. Shown to Henry before drawing: [`previews/megabeast_rig_dig.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_dig.gif). Drawing it costs 15 generations (5 facings, 3 each).
          - **Drawn** on Henry's "Draw it" (`rig3d.py draw_dig`; the cap went up 15; PixelLab: about 454 of 455 used). The text says the tusks move only with the head and asks for "no dirt, no dust, no other effects". [`previews/megabeast_rig_dig_drawn.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_dig_drawn.gif) (`rig3d.py dig_drawn`) plays it twice from a standing hold, all eight facings, the west side mirrored.
          - *Claude's read:* south, south-east, east and north-east lower the head and push the tusks down with nothing made up, except a faint grey scrape under east's tusks in frames 4 and 5. North failed again, as it did from text: with the head out of sight, PixelLab drew a face with tusks at the rear, a dark smudge under it, and straightened the shell's stripes.
          - **North lunges instead.** Henry: "maybe just a slight lunge when facing north, same lunge as the others, but without the head motion or digging prompt". On the rig facing north, the whole body moves forward by the head's reach (2.5 px) in the dig's timing and eases back, the front dips as in the others, the feet stay planted, and the head is carried with the chest. Its text names no head and no digging: "lunges forward slightly and settles back". Seen from behind, the forward move and the dip mostly cancel at the front, so the rear rises 1.4 px and the shell tips forward (*Claude's measure*). The first north is kept as `dig/north_v1`. Shown to Henry before drawing, in `previews/megabeast_rig_dig.gif`.
          - Henry: "i think the back legs can bob a bit less to match the others". So the legs' hips take only a share of the lunge (front all, middle 0.7, hind 0.4), and the near hind legs now rise 0.4 px, where they rose 1.4 (in the dig they move 0.3; *Claude's measure*).
          - **East's scrape.** Henry: "for the east, we will need one without the scrape". Drawn again (the cap went up 3) with text that no longer sent the tusks to the ground and asked for "no scrape marks", it scraped more: a dark smudge in frames 3 to 6 (`dig/east_v2`). *Claude's read:* facing east the ground under the tusks is the feet's ground line, and the tusks came down to 2 px above it, where facing south and south-east the ground under them is lower on the picture. So the first text is back, and facing east (and west, mirrored) the head lowers and pitches 55% as far: the tusk tips go down 5.4 px, stopping about 5 px above the feet's soles. [`previews/megabeast_dig_east_scrape.gif`](../art-tests/nano-banana-sprites/previews/megabeast_dig_east_scrape.gif) (`rig3d.py east_scrape`) shows the two drawings beside the shallower rig.
          - **North and east drawn again** on Henry's "Draw both" (the cap went up 6; PixelLab: about 460 of 464 used). [`previews/megabeast_rig_dig_drawn.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_dig_drawn.gif) now has them. *Claude's read:* north has no face at the rear and keeps its stripes; its outline doesn't move, but the plates and stripes inside it shift in frames 1 to 5. East has no scrape on the ground; in frame 4 the tusk's lower edge goes a little soft and grey.
          - **In the demo.** Henry: "alright put a backlog item to fix those grey pixels in the east facing and put it in" (the backlog item is in [`FIRST_PLAYABLE.md`](../FIRST_PLAYABLE.md), Stage 7). `export_demo.py` exports it as the Megabeast's `work` animation, standing where its standing picture does (the dig is drawn on the same canvas). Select the Megabeast and press `G`: it works in place at 10 frames a second, looping until it moves, attacks, or `G` is pressed again. Henry: "looks good".
          - **A GIF to share.** Henry: "can you make a little GIF for me to share of the megabeast walks sw->fires->walks sw->works->walks south->fires, etc?" The demo has a showcase (`autorts --showcase`): the Megabeast walks a lap south-west, south-west, south, north-east, north-east and north, firing and working at the stops in turn. [`previews/megabeast_showcase.gif`](../art-tests/nano-banana-sprites/previews/megabeast_showcase.gif) (`showcase_gif.py`) is one lap as the game draws it, 2x, 22 seconds, looping without a seam. The sim stops a unit short of its target, so the showcase walks one lap before it starts; from then on each lap ends where it began.
        - **Its melee attack: a tusk gore** (2026-12-06). Asked "on to attack animations?", Claude proposed a gore (lowers its head, lunges half a step forward, hooks its tusks up and through, settles back) on the rig, and a crest flare from text for its special. Henry: "Yes, gore first". On the rig (`rig3d.py gore`): a wind-up, then the head drops and the body lunges 3 px with it (the legs' hips taking their share, as in north's lunge), then the tusks hook up 12 degrees past level and it settles, in 8 frames. East and west go only as deep as their dig, keeping the tusks off the ground; north lunges with the body alone, as in the dig. *Claude's measure:* the tusk tips reach 6.5 to 7 px forward in the hook facing east and north-east. Shown to Henry before drawing: [`previews/megabeast_rig_gore.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_gore.gif). Drawing it costs 15 generations.
        - **Made more vicious** (2026-12-06). Henry: "i don't think it's vicious enough". Now it rears back with its head cocked, drives its head down and lunges 6 px (twice as far, the head reaching 4 px more), then rips its tusks up 22 degrees past level with a 15 degree twist of the head, the front of the body rearing with them, holds a frame and settles; the text says "a vicious gore". North's body lunge is bigger the same way. Facing east and north-east the bigger lunge put the tusks off the 112 px picture, so the lunge there is half and four-fifths, keeping every joint 3 px inside; facing east the tusks go down no further than in its dig. *Claude's measure:* the tusk tips go down 13 px and up 10 facing south, forward 14 and up 11 facing south-east, down 5 and up 9 facing east, up 20 facing north-east. Shown to Henry before drawing, same GIF.
        - **Drawn** (2026-12-06). Henry: "it still doesn't look extremely vicious but it's better, let's try it". PixelLab's skeleton animation drew it from the rig, 5 facings at 3 generations each (`rig3d.py draw_gore south south-east east north-east north`), the west side mirrored: [`previews/megabeast_rig_gore_drawn.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_gore_drawn.gif) (`rig3d.py gore_drawn`). *Claude's read:* it follows the rig; facing south the head drives down out from under the shell and the face darkens in the rip; facing south-east and north-east the tusks swing up and forward the most; facing east the rip is smaller, for the room, and the tusks stay off the ground; north's lunge is slight.
        - **In the demo** (2026-12-06). Henry: "put it in the demo and make a backlog item to make it more vicious". `export_demo.py` exports it as the Megabeast's `melee` animation, on the standing picture's canvas like the dig; in the movement demo, `D` has a selected Megabeast gore in place once, at the 10 frames a second its other acts play at. The backlog item is in `FIRST_PLAYABLE.md`.
        - **Its special: the crest flares** (2026-12-06). Claude's idea, from text, as it moves only the crystals and the body, not the head. Henry: "Crest-flare special". PixMiniMax drew it from the standing pictures, 5 facings at 1 generation each (`run_pl.py se special`), the west side mirrored: [`previews/megabeast_crest_flare.gif`](../art-tests/nano-banana-sprites/previews/megabeast_crest_flare.gif) (`check.py se special`). *Claude's read:* the crest flares and dims in every facing with the head and tusks still and no parts made up; the glow came out a hot magenta rather than the crest's pale violet; the timing differs by facing (east pulses twice, north-east flickers on and off, south-east flares late). Not in the demo yet.
        - **The stutter at the loop's end** (2026-12-06). Henry: "there's a stutter which bothers my eyes at the end of the loop for all except N/S". The previews put the standing picture where it fits PixMiniMax's first frame, but facing south-east, east and north-east that frame had already moved off the standing pose, so the standing picture sat 1 to 3 px off and the loop jumped going back to it. *Claude's measure:* there the last frame matches the standing picture to within 5 to 20 px, but only once moved 1 to 3 px. Now `check.py` places it where it fits the first and last frames together (`_place_anim`), except for the death, which doesn't end standing. The crystal shot's export uses the same fit, which moved its south facing 1 px, where it fits both ends better; the previews of both are remade.
        - **In the demo** (2026-12-06). Henry: "Into the demo". `export_demo.py` exports it as the Megabeast's `special` animation, placed like the crystal shot; in the movement demo, `S` has a selected Megabeast flare its crest in place once, at 10 frames a second. *Claude's read*, from the game's own frames: no jump going back to standing, only PixMiniMax's slightly different shading of the shell.
        - **The crystal shot's projectile** (2026-12-06). Henry: "The projectile". Asked how it should look and fly, he picked Claude's ideas, "Tumbling crystal" (the crest crystal that pops off its back, tumbling end over end, so one drawing serves every direction) and "Lobbed in an arc" (it rises off its back and falls on the target, a small shadow under it). `projectile.py` has nb-pixel draw the crystal as a sprite, asking for the crest's own colours (the first four calls, left to nb-pixel's auto mode, came out as background scenes): four candidates, 8x14 to 14x27 px, 8 Nano Banana calls in all ([`previews/megabeast_projectile_candidates.png`](../art-tests/nano-banana-sprites/previews/megabeast_projectile_candidates.png)). The tumble is the crystal turned in 8 steps of 45 degrees: the quarter turns exact, the others by RotSprite (code, not an image model; Scale2x up 8 times, turned, and each 8x8 block's middle pixel kept, so no new colours). [`previews/megabeast_projectile_flight.gif`](../art-tests/nano-banana-sprites/previews/megabeast_projectile_flight.gif) fires each from the crystal shot's burst (its frame 2) facing south-east, lobbed 44 px above the straight line over three-quarters of a second, a turn every 2 ticks. No impact effect yet.
- The Dinosaur's tail runs off its 96 px standing pictures facing south, south-east, east and north-east, and its nose facing east and north-east. Henry: "this is about the dinosaur's nose and tail getting cut off". The demo stands it in its jump's first frame there, drawn whole on a bigger canvas. But the walks and jumps were drawn from the cut pictures, and facing east and north-east PixelLab left the tail's end blunt in every frame. A unit's standing pictures need a canvas its whole body fits on, before anything is animated from them (the Megabeast's 112 px canvas was chosen "so the tusks aren't cut"). Henry won't fix this Dinosaur: "I think I'm going to want a dinosaur skin set. Let's just start from scratch with new dinosaurs at that time, noting to ourselves that we may want to let their tails overflow the functional size." ([`art.md`](art.md)).
- The Dinosaur's drop off a north-facing cliff "still goes slightly too far off the clifif before jumping, but we're close."
- Strides need an automatic measure (section 3).
- Boats: whether they come per skin set or are shared by the game, and in which sizes.
