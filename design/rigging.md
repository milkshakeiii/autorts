# Animating from a 3D rig: what we learned

How to get an animation that matches across all eight facings, learned on the six-legged Megabeast (December 2026). Henry, on its rigged walk in eight facings: "this is quite interesting. we should document what we've learned here and use it throughout our game development." And once it was nearly done: "we should definitely document our learnings and use this where appropriate, I'm excited to have learned about this rigging technique." The code is [`../art-tests/nano-banana-sprites/rig3d.py`](../art-tests/nano-banana-sprites/rig3d.py). The full history is in [`sprite-sheets.md`](sprite-sheets.md), "Still open". Henry's words are quoted. Claude's reads and proposals are marked as such.

**Henry's eye on the GIFs is still the gate.** On the Megabeast's eight facings: "looks pretty good", then "there's just one problem left. the tusks are 'walking' in the south-facing one. otherwise it looks good." South, drawn again with tusk joints: "Yes, tusks fixed". So the route works, with the fixes below.

**For the next unit, start with the checklist at the end.**

## Why a rig

PixelLab's walking template writes each facing's walk on its own. For two-legged units it was "very usable". For the six-legged one it wasn't: "The movement of the mega beast is different between the different directions which isn't desirable … It's not about the speed primarily it's more just the pattern of the leg movement keeps changing with the six legs".

A rig fixes that by construction:

- The skeleton is built once, in 3D.
- The gait is written once, in 3D.
- Every facing is the same skeleton, turned and projected.
- PixelLab draws each facing's frames from those poses.

## The route

1. **Draw the master** with Henry's nb-pixel, facing south-east: it shows the most of the body. A turn made from a head-on south invented legs: "they have hallucinations everywhere. I can't even tell how many legs it has."
2. **Turn it into eight facings** with PixelLab's `/generate-8-rotations-v3` (2 generations at 112 px).
   - Keep the good facings and redraw a bad one alone: send the other seven as finished facings and keep only the one it draws (2 generations). South and north were each redrawn this way.
   - Draw five facings and mirror the west side.
   - **Check that north and south face straight.** A facing that's off in its standing picture stays off in its walk. Henry, on the first north: "the north sprite's facing is a bit off in the first place".
     - *Claude's measure:* how well the outline matches its own left-right flip. The 2x2 beetle standing scored 0.76 facing south and 0.66 north. Its flying turn's south and north, which Henry saw were off, scored 0.44-0.53; drawn again alone, 0.99-1.00.
3. **Build the skeleton once in 3D.** Each joint has a position forward along the body, to its left, and up. Each leg has a hip, a knee and a foot; the body has a spine, a head and whatever it carries (tusks).
   - Shape each leg the way the pictures draw it. The Megabeast's legs splay down and out: each foot stands outside its knee (lesson below).
4. **Write the gait once in 3D**, and have the body ride it. The Megabeast uses a tripod gait: front and hind on one side step with the middle leg on the other.
   - The body sinks at each touchdown and rises between.
   - It rolls toward the side with two feet down, and shifts a little that way.
   - The head nods a frame behind.
   - Without this, "the body is unnaturally still". With it: "body movement looks good".
   - **A subtle left-right sway** reads as natural where it shows. Don't fake it with forward-back motion where it doesn't (lesson below).
5. **Fit a camera per facing.** PixelLab draws each facing with its own tilt, size and slight turn. Its south-east lay flatter than any one camera would show, and its north-east was turned 15 degrees toward east. Each made facing gets a camera fitted by least squares to points read off its picture by eye: the feet, the head, the rump and the top of the shell.
6. **Pin the rest pose to the picture.** Read every visible joint off the picture by eye. Keep the hidden legs hidden. (Lessons below.)
7. **Show Henry the rig over the pictures, still and moving, before spending generations.** Henry: "show me the new rigging before you send it."
8. **Animate** each drawn facing with `/animate-with-skeleton-v3`. 8 frames cost 3 generations.
   - `first_frame`: the standing picture.
   - `first_frame_keypoints`: the pinned rest pose.
   - `keypoints`: one set per frame, the pinned rest pose plus the rig's movement in that frame.
   - `rig`: the joints, parents first, each with its side.
   - `template_id`: `mannequin`.
9. **Henry's eye on the GIF**, every facing at once.

## Lessons

**The rig must sit on the picture.**
- PixelLab draws legs where the rig says they are. If a joint is off the picture's leg, the walk moves the leg there.
- A fitted camera lands the points it was fitted to, within 4 px. The joints it wasn't fitted to land wherever the 3D body puts them.
  - Facing north, it put the front legs and the head up on the shell, and the walk grew legs there. Henry: "in the north animation the legs are in the wrong place. I think that's because of how off the rigging was from the sprite".
  - Facing north-east, it put the near front leg's knee out on the tusk. Henry: "the top right leg is wrong too", and on north-west, its mirror, "the front left leg is misplaced".
- The fix (not yet drawn): pin the rest pose to the picture. The camera still gives each frame's movement.

**Read the joints where the picture shows them.**
- **Hip:** where the leg meets the body, not the true hip inside it, and not partway down the leg. *Claude's read:* a near leg is drawn over the body, so a bone that starts inside the shell asks PixelLab to draw a leg across the shell. Henry, on a south rig with the front hips set too low: "the blue one doesn't meet the leg at the point the leg meets the body".
- **Knee:** where the leg bends.
- **Foot:** where it stands.

**A leg the picture hides stays hidden.**
- Facing north-east, the far legs don't show at all. The fitted camera put the far hind foot below the rump. In some drawn frames something dark pokes out there (Claude's read: that foot).
- Now a hidden leg is its near twin moved across the body as the camera sees it, then raised until it stays at least 2 px inside the picture's outline in every frame.
- **Hidden, but not buried.** A hidden leg with no visible twin starts from its own place in 3D, then slides along the line to the body's middle, to the outermost spot where it stays 2 px inside the outline in every frame (at most 8 px out). Placed by hand deep inside the shell, Henry: "The green one appears too far inside the shell"; left at its 3D place, 6 px inside the edge: "now the knee is back to being too far inside the body".
- **But a far leg glimpsed now and then sells the far side.** Henry, after north-east and north-west were fixed: "in the NW/NE walk before we fixed the rig, there was a far-side leg that showed up in shadow in just maybe half of the frames. That really helped the illusion that there is a full set of three legs there on the other side."
- **So on the 2x2 beetle it's a rule** (2026-12-06; `rig_beetle2.py`). Henry, on its first rig: "is it possible to make them both relatively consistent for each direction but simultaneously get a hint of a far-side leg here and there to keep the illusion of 6 legs up? (sometimes when the far side 3 legs are completely obscured it starts looking weirdly three legged)". The rule is the same in every facing:
  - Each hidden far leg starts where it really stands: across the body from its near twin, as the camera sees it.
  - It moves as little as it can, up the screen (behind the body) or at most 3 px down, until its knee stays inside the outline in every frame and its foot is out below the body in 3 of the 8 frames as it steps.
  - Where no such move hides the knee, it also slides toward the body's middle.
  - Dropping a far foot further, to make it show, put it beside the near foot facing north-east, where a far foot can't be.
  - That first walk showed the far hind foot, dark under the rump, in frames 1 to 4. `rig3d.py splice` pastes it into the walk in use, only where that walk is empty, so it sits behind the body. Both walks hold the body in the same place, so it goes in unmoved. No generations. Henry: "Yes, keep it".
  - For the next unit, *Claude's untried idea:* let one far foot drop just below the outline while it is planted, rather than keeping every hidden leg inside the outline in every frame.

**Read opposite facings the same way.**
- Facing north, the rounded bump at each upper side of the shell was read as the far legs. Facing south, the same bump was misread as the top of the middle leg, so the hind legs were treated as hidden and placed inside the shell.
- Henry marked where he saw south's hind legs: on that bump. So they peek out there, as the far legs do facing north, and are pinned to his marks. The middle leg's hip moved down below the bump, where that leg meets the body.
- So when north and south (or any two facings) show the same shapes, read them as the same legs, and check one facing's reading against the other's.

**One side per whole leg.**
- Tell PixelLab each joint's side: `near`, `mid` or `far` from the camera. Draw order: near legs 2, the body 1, far legs 0. Depth: 128 at the body's middle, higher toward the camera.
- Decide the side by where the foot stands on the ground. Worked out joint by joint, with height counted as nearer, a high hip came out near while its foot came out far, so one leg was half in front of the body and half behind. Henry spotted it in the preview colours: "sometimes there's a mix on one leg of green and blue".
- `mid` only for what's level with the body's middle. PixelLab's text for it: "the middle, e.g. a spine or tail". For legs, that's only the middle pair facing north or south.

**A subtle left-right sway looks natural. Forward-back motion doesn't.**
- Henry: "the south-east and south-west animations currently look more natural than the E, NE, NW, and W ones, because in addition to the up and down bobbing of the body, there's a very slight lateral sway as well".
- The rig's roll and sideways sway go across the body. From *Claude's measure* of the drawn walks, they show sideways on screen when the camera sees the body from the front, the back or a southern diagonal:
  - how far the top of the shell moved sideways: 1.4 px facing south-east, 1.5 north, 0.8 south, 0.3 east and 0.3 north-east;
  - the bob shows in every facing (1.2 to 1.5 px).
- Facing east and west, the beast's left and right point toward and away from the camera, so its sway can't show as left-right movement on screen.
- **Tried and taken out: a surge along the body.** The body dropped back 1.5 px at each touchdown and caught up as the feet pushed. Facing east it moved the shell 3.0 px sideways on screen. Henry: "It looks like we added forward-backward motion to the body. That's not what we wanted. We wanted a subtle left-right sway like the SE and SW have. I think bob-only is better than the one with added forward-backward motion."
- So keep the sway across the body, and accept bob-only where the view hides the sway.
- *Claude's proposal, untried:* a stronger roll, so the shell visibly rocks toward and away from the camera. That's the beast's own sway as a side view can show it.

**PixelLab often draws less body motion than the rig asks for** (*Claude's measure*). In the first five walks it drew a quarter to two fifths of the bob, and an eighth to a half of the sideways sway. Facing north-east it drew 0.3 px of the 2.6 px it was asked for, though that rig was also off the picture. But it drew 3.0 px of east's 3.3 px surge, and only 1.0 px of north's 5.7 px sway. So measure what comes back in every facing, and raise the motion where too little shows.

**Give every part that looks like a leg its own joints.**
- Facing south, the Megabeast's two tusks hang down between its front feet, as long as its legs. The rig had one tusk point, on the chin. PixelLab walked the tusks like legs. Henry: "the tusks are 'walking' in the south-facing one".
- Now each tusk has a base, where it leaves the head, and a tip. They move only with the head (the bob, the sway and the nod), never with the gait.
- The text says it too: "two long curved tusks that hang from it and stay still, and six thick stubby legs that do all the walking".
- South drawn again with both: *Claude's measure*, the tusk tips used to rise and fall 8 to 9 px in turn, like a pair of feet; now they move together within 3 px, with the bob. Henry: "Yes, tusks fixed".
- Do the same for horns, antennae, tails, hanging weapons and anything else a picture shows as a limb.

**Shape the 3D leg like the drawn legs.**
- The Megabeast's rig first had each knee 3 px outside its foot. As drawn, its legs splay the other way: facing south the middle leg's foot is 5 px outside its knee, the front leg's 2 px.
- Pinned legs hid the mistake. The hidden legs come straight from 3D, so they showed it first. Henry, on south's hind legs: "The green leg's foot is inward from the joint above it, but it looks like it should be outward".
- So before animating, compare the 3D leg's shape with the visible legs in the pictures, not just where the feet stand.
- Fixed: each knee now stands 3 px inside its foot. That moves the knees in east's and south-east's rigs, which were drawn before the fix; facing east the near knees sit about 3 px higher. Their walks stand as drawn.

**Facing north and south the legs move little,** because the steps go toward and away from the camera. That's the view, not a fault.

**Previews:**
- Colour each leg by its side: blue near, green far, white beside the body. Henry: "no need to show me left and right, it's easy to see by eye".
- Show the rig over the standing picture, large, before animating. Show the drawn walk in all eight facings in one GIF.

**Costs** (PixelLab generations):
- turning the master: 2;
- redrawing one facing: 2;
- a walk: 3 per drawn facing, so 15 for five facings with the west side mirrored.

## A move between two pictures: the 2x2 beetle's landing

Learned on the 2x2 beetle's landing, from its flying picture to its standing one, in December 2026 (`land_beetle2.py`; the history is in [`sprite-sheets.md`](sprite-sheets.md)). Henry, on the rig: "looks pretty convincing to me". On the drawn landing and its take-off: "pass. cool. one small backlog item: fix the way the horns grow or shrink a bit. i'm pretty happy with that overall though." The take-off is the landing played backwards.

**Pin both ends.** A walk starts and ends on one picture; a landing starts on one and ends on another.
- Pin the first frame to the first picture's joints and the last frame to the last picture's, each read by eye as the walk's rest pose is.
- Give each part its own blend between the two, timed with its own motion: the body with its height, the legs with their reach, the wings with their fold, the wing cases with their closing. So each part stays on its picture until it moves.

**One canvas holds both pictures.** 160 px: the 128 px flier, and the standing beetle where it lands, its neck plate straight under the flier's. The hover height is Claude's choice: its hanging feet clear the ground by about a standing leg's height.

**A part that opens and closes gets joints of its own.** The wing cases and the wings are custom joints, a base and a tip each side, posed closed and open in 3D; PixelLab's skeleton call takes custom joints. Each is drawn on its middle leg's side.

**Leave out a joint that has nowhere to be.** The walk's shell-top joint, the top of the closed dome, pointed into the air above the flier once the cases lifted. Henry: "what's the red thing sticking out btw?" The landing's rig leaves it out.

**The skeleton call may not reach the last picture.** It's given only the first frame. It drew the drop, the legs reaching down and the wings folding, but the wing cases stayed parted to the end. So the last frame jumped to the closed standing picture.
- **A bridge finishes it.** `/animate-pixminimax` takes a first and a last frame. Given the rig's frame 6 and the standing picture itself, it drew the cases closing in 4 frames, 1 generation a facing.
  - It returns 5 pictures: the first frame unchanged, then 4 new ones.
  - *Claude's measure:* its last frame sits on the standing picture with no shift, differing only in shading.
  - **Facing the viewer, say so, and say the shell closes out of sight.** The 1x1 beetle's bridge facing south, told the cases meet "down the middle of its back", drew the seam down its belly, the cases in front of the body. Henry: south "doesn't pass because the wings and shell are rendered in front of the body". Started a frame earlier, while the cases were still up behind its head, and told it faces the viewer and the cases close behind it, out of sight, naming nothing of its back, all three tries kept the belly clear.
- So use the rig for the part where limbs must move the same way in every facing, and a bridge for the last settle onto the picture.

**Measure the parts both pictures share before rigging between them.** The flying pictures draw the horn 1.2 to 1.3 times as long as the standing pictures do, and twice as long facing north (*Claude's measure*). The landing shortens it as it goes. Henry: "fix the way the horns grow or shrink a bit". A part that should keep its size (a horn, the head) needs the same size on both pictures first.

**Preview it held at both ends.** The previews hold the first picture before the move and the last one after, so a jump at either end shows.

**The pictures themselves need room.** The flying master was first drawn from a ground master that filled its picture edge to edge. Nano Banana redraws the same beetle in place and at the same size, so the flier's shell shrank and its wings stayed small to fit the standing beetle's box. Henry: "those still have shrunken shell and small wings." Given the ground master at 0.6 size in an empty picture, it kept the shell's size and spread the wings into the room.

## Status

| Facing | Drawn from the rig | Henry |
|---|---|---|
| East (west mirrored) | three times; the second, bob-only, is the one in use | the third, with the surge, taken out: "bob-only is better" |
| South-east (south-west mirrored) | once | the natural one: "a very slight lateral sway" |
| South | three times; the second from the rig pinned to the picture, hind legs on Henry's marks; the third with tusk joints | first: wanted redone "for the legs". Second: "the tusks are 'walking'". Third: "Yes, tusks fixed" |
| North | three times; the third from the redrawn picture and the pinned rig, without the surge | second: "The legs are much improved". third: "looks pretty good" (all eight together) |
| North-east (north-west mirrored) | three times; the third from the pinned rig, without the surge; the first walk's far hind leg spliced in | second: "The legs are much improved". third: "looks pretty good" (all eight together). Splice: "Yes, keep it" |

- The rigs as first sent and as drawn last are in [`previews/megabeast_rig_pinned.png`](../art-tests/nano-banana-sprites/previews/megabeast_rig_pinned.png) and [`previews/megabeast_rig_pinned.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_pinned.gif).
- South, north-east, north-west and north beside their first walks: [`previews/megabeast_rig_redraw.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_redraw.gif). All eight facings walking: [`previews/megabeast_rig_walk8.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_walk8.gif). The same in the sprite test's layout (x3, 10 fps): [`previews/megabeast_rig_walk_8dir.gif`](../art-tests/nano-banana-sprites/previews/megabeast_rig_walk_8dir.gif).
- *Claude's measure* of the walks in use, how far the top of the shell moves: sideways 1.4 px facing south-east and south, 1.0 north, 0.3 east, 0.2 north-east; up and down 1.0 to 1.5 px in every facing.
- PixelLab: 424 generations used of 425 (the cap raised 5 on Henry's "Yes, draw all three").
- In the movement demo since Henry's "Yes, use it" (`autorts --sprites`; `export_demo.py` reads rig3d.py's standing pictures and walks). It's drawn larger than the template walk's Megabeast: about 86 to 95 px across against 59 to 72, near the Dinosaur's size. Its measured strides are 2.9 px a frame side on, 2.0 on the diagonals and 1.0 north and south; the demo plays every facing at the side-on stride. Two demo tests moved with it: a click picks the middle of its picture, and the rock test lets a foot touch the plateau beside the ramp by up to 3 px, as it already did beside a cliff face. Henry, on it in the demo: "I'm pretty happy with the animations".

## Using it for other units (Claude's proposals, untried)

- **The 2x2 beetle is the second unit on this route** (2026-12-06; [`../art-tests/nano-banana-sprites/rig_beetle2.py`](../art-tests/nano-banana-sprites/rig_beetle2.py)). It sets rig3d.py's module globals to its own body, gait sizes, points and pins, and reuses the projection, pinning, hiding and drawing. Only its skeleton and fit are its own, since rig3d.py's name the Megabeast's parts.

- **The 1x1 beetle is the third** (2026-12-07; [`../art-tests/nano-banana-sprites/rig_beetle1.py`](../art-tests/nano-banana-sprites/rig_beetle1.py)), for its slingshot shot, after text and a drawn key pose both failed ([`sprite-sheets.md`](sprite-sheets.md)). It is a biped with four arms, a slingshot and a stick, so it has its own skeleton and uses only rig3d.py's projection.
  - **When the pictures disagree with one body, pin both ends.** Its standing pictures hold the slingshot in different places (out in front facing east, out to the side facing south). So, as for the landing, each frame blends each moving arm from its pinned rest place into the 3D pose, projected onto that arm's pinned shoulder, and back.
  - **An upright body doesn't settle the camera's tilt.** Fitted free to head, neck, chest, hips and feet, it went to its floor. It is fixed at 28 degrees, near the other rigs' fits.
  - **A standing attack needs a sway too.** Drawn with only a lean along the body, Henry: "south needs a little bit of sway, it's too still". The shot now sways across the body and rolls about the hips, as the walks do.
  - **What the shell would hide, keep hidden.** Facing north the first draw showed the arm across the shell's edge and the slingshot by the head. Henry: "north needs the shell to obscure everything". The arms that shoot now stay inside the outline there, as hidden legs do.
  - **A hand that does the work must show, and be one the picture has.** Facing east the drawing hand was the far lower arm, drawn behind the body, and it didn't show. Henry: "east needs the second hand to move". Brought in front, PixelLab still drew no hand: the picture has no far lower arm facing east, so it drew the pull as a band from the chest, while the near lower arm kept its pose. Henry: "east the other hand is still still". So facing east the near lower hand, the one in sight, draws. Henry, of it drawn: "Pass". The 1x1 beetle's slingshot shot from the rig passed in all five drawn facings.
  - **Keep each limb its length.** Its work, a scoop with the lower hands, was rigged next. The first try put the hands on the ground in front, which the short lower arms can't reach: on the picture they stretched to twice their length. Now the body bows from the hips and each hand goes where its arm reaches, the elbow placed between (two-bone reach, `ik` in `rig_beetle1.py`). Check a pose's limb lengths before drawing it over the pictures.
  - **A working hand must move several pixels a frame, measured on the picture.** Facing east the near hand rests out in front, where the scoop's reach and dig were, so it moved 1 to 3 px, and PixelLab drew it still. Henry: "east: hands don't move". And a far hand that reaches forward crosses behind the body: facing north-east it was drawn through the shell ("hand teleports through back of shell"). Where only one hand is in sight, it does the work, on an arc whose frames sit 5 px or more apart on that picture.
  - **A hand that would pass behind the shell can be hidden by the rig.** Facing north-east, with only the near hand working, Henry: "the left hand is still. I recommend you just use the rig to make the left hand disappear when it moves, because it will be obscured by the shell." So on its turn that arm folds into its shoulder, inside the picture's outline, and comes back after (`HIDE_HAND` in `rig_beetle1.py`).
  - **Pin every limb the picture shows, and ask when unsure.** Facing east the far lower arm was pinned inside the body as if it didn't show; it hangs in front of the belly, and stood still in two draws ("the other is still still"). Labelling the picture's hands for Henry found it. A limb the rig leaves out, PixelLab keeps still.
  - Henry, of east and north-east drawn that way: "Pass". The 1x1 beetle's scoop from the rig passed in all five drawn facings.
  - **Its work in the air, a stick poked down twice, was rigged after text failed** (2026-12-09; `air_beetle1.py poke3d`, [`sprite-sheets.md`](sprite-sheets.md)). Three lessons:
    - **A held tool keeps its length.** From text the stick grew and shrank as it went down. Henry: "these sticks are weird extendosticks, maybe we need to rig it". On the rig the stick's two ends move together, and it slides down through the hand's grip.
    - **A clip in the air takes the flying loop's wings and bob.** The rig first beat the wings 4 px, as in the air shot, and held the body still. Henry: "try to make the wings consistent with the flying animation and try to make the body bob a bit. it's unnaturally still right now." Now each frame's wing tips and body shift are measured from the flying loop's drawn frames (`hover_motion`), so the wings sweep 25 px as the loop's do, in step with it. Four facings passed on the first draw.
    - **An arm that points at the viewer hardly moves on the picture.** The stick arm sticks out to the side, so facing east it's 3 px long on the picture. The poke took the hand in toward the body and down, and there those cancel: it moved 4.5 px, and PixelLab slid the stick through a still hand. Henry: "east needs a fix because the arm holding the stick didn't move". So facing east the hand reaches forward and down in front of the chest instead (`POKE_HAND_OF`). Henry: "It passes". Measure the working hand's move on the picture in every facing, and give a facing where the arm is foreshortened its own reach.
- **Two- and four-legged units:** the same route with their own skeleton and gait. A rig pays off most where the template walk doesn't: six legs, odd body plans, a walk that must match a turn.
- **Other actions:** an attack or a death could be posed once in 3D and drawn the same way in every facing. The Megabeast's dig, gore and jump were, and the 2x2 beetle's horn jab where text lost its head (above).
  - **The Megabeast's jump passed on its first drawing** (2026-12-09; `rig3d.py jump_skeleton`, [`sprite-sheets.md`](sprite-sheets.md)). Henry: "It passes". Three lessons, from fixing the rig before it was shown:
    - **As the body sinks, lift what hangs low.** Standing, its tusks hang 3 px above the ground. Crouching 6 px drove their tips 8.5 px into it. The head now lifts as the body sinks, keeping them 2 px off; facing east the dig's tusks that came within 2 px were drawn scraping the ground.
    - **A hidden leg stays hidden as the body moves.** Bent by their two-bone reach as the body sank and rose, the far hind knees facing south came out past the shell's sides by up to 8 px. Each far joint the standing picture hides is now held inside its outline, carried with the body (`keep_hidden`).
    - **Check the frames against the game's own rules.** The demo counts a jump frame as in the air if its feet lift a quarter of their highest lift. Leaving the ground, the hind feet facing east and north first lifted 2 to 3 px, short of that, so the take-off would have played as a crouch. It now leaves the ground higher and flatter.
- **A move between two pictures:** the 2x2 beetle's landing was rigged from its flying picture to its standing one, and passed (above). A transformation, or any move from one form to another, can go the same way.
- **The code:** `rig3d.py` holds the Megabeast's skeleton, gait, observed points and pins inline. For the next unit, move those into per-unit data and keep the fitting, pinning, checking and previews shared.
- **Pinning by hand is slow:** about 20 joints per facing, read by eye. A tool that clicks joints onto the picture, or that snaps them to the leg outlines, would speed it up.

## Checklist for the next unit

**Not every animation needs a rig.** The rigged Megabeast's crystal shot and death were drawn by PixMiniMax from text, starting from its standing pictures, at 1 generation a facing, and both passed: "overall these seem totally acceptable", then "ranged attack in game looks pretty good 👍", and "death gifs look good too" ([`sprite-sheets.md`](sprite-sheets.md), the rigged Megabeast). *Claude's read:* the rig is for gaits, where legs must step the same way in every facing; try text first for a motion where they stand or simply buckle.

**But text loses the head where the picture hides it** (the 2x2 beetle, 2026-12-06; [`sprite-sheets.md`](sprite-sheets.md)). *Claude's read* of its horn jab from text:
- Facing east and south-east it was good.
- Facing north a spike grew out of its rear, and facing north-east the horn hardly moved.
- Drawn again through `/animate-pixminimax`, which is told the facing "to aim attacks that way", it turned round to face the camera facing north.

The rig places the head in every facing, so the jab was drawn from it there (`rig_beetle2.py jab`): the head pitches nose-down until the horn is level, and the body lunges. Its ranged attack facing north also fired from its rear, until the text said where the head is on the picture: "its back end is nearest the viewer, at the bottom of the picture, and its head is at the top of the picture, far from the viewer". So for a motion that moves the head, the text says where the head is on the picture facing north and south, and the rig takes the facings where that isn't enough.

**What the text names may appear.** The direct call's subject text named the beetle's lilac wings, and wings sprouted in its horn jab, though the action said the wing cases stay closed. Leave out of the text any part that should stay hidden in the motion. A "not" doesn't help either: asked for wings "not bat wings", its ranged attack drew bat wings facing north and south. Describe only what's wanted ("long rounded ovals ... like a ladybug's hind wings").
- The 2x2 raptor (2026-12-10; `anim_raptor.py`, *Claude's read*) gave three more:
  - Its death text said "no blood", and it bled facing south-east, east and north-east. Redrawn naming no wound, it bled nowhere.
  - Its ranged text ended "no projectile, no other effects", and facing south it drew a small flame.
  - Its war cry named the jaws and the roar, and facing north it turned its head round to show an eye and the mouth, twice, even with its head placed "at the top of the picture, far from the viewer". Naming only what shows from behind ("only the back of its head showing") kept it facing away.

**Legs added to a picture need words for that facing.** The 2x2 beetle's flying turn drew fewer legs than its ground pictures ([`sprite-sheets.md`](sprite-sheets.md)). Asked to "give it six legs ... three legs hang under its body on each side", `/edit-image-pixen` put five in a row on the near side facing south-east. PixelLab's Pro Flash edit, given the ground picture as its reference, took that as a style, not as legs to copy. What worked was each facing's legs in words, read off the ground picture of that facing: which pairs show, and where each hangs. Say how thick, too: without that, pixen drew thin spidery legs.

Before spending a generation on a walk (or any action) drawn from a rig:

1. **Standing pictures.** North and south face straight. Five facings drawn, the west side mirrored. Redraw a bad facing alone.
2. **The 3D skeleton.** Legs shaped as the pictures draw them (where the knee sits against the foot). Every part that looks like a limb (tusks, horns, a tail) has joints of its own.
3. **The gait and body motion, once in 3D.** A bob at each touchdown. A sway and roll across the body, toward the side with more feet down. No forward-back surge.
4. **A camera fitted per facing,** to the feet, head, rump and top of the body read off each picture.
5. **The rest pose pinned to each picture.**
   - Hips where the leg meets the body; knees at the bend; feet where they stand.
   - Read opposite facings the same way: the same shapes are the same legs.
   - Hidden legs hidden, but not buried: just inside the outline, in every frame. A far foot glimpsed in shadow in some frames helps; one can be spliced in from another walk.
6. **Sides.** One side per whole leg, from where its foot stands. `mid` only for the middle line (spine, tail) and legs level with the body.
7. **Show Henry the rig over the pictures,** still and moving, and wait for his OK.
8. **Draw each facing:** `/animate-with-skeleton-v3`, `mannequin`, 8 frames for 3 generations. The text names which parts walk and which stay still.
9. **Measure what came back:** how much the body bobs and sways in each facing. Then show Henry every facing at once, in the sprite test's layout (`rig3d.py walk_8dir`).
