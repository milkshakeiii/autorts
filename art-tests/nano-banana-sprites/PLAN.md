# Sprite generation test: Nano Banana and PixelLab

A hands-on test of whether Nano Banana, PixelLab, or the two together can make the sprites for full Brood War style units. Henry asked for it on 2026-12-04.

The units are deliberately big and complicated, not simple humanoids: "fancy-looking units like a megalisk or a dinosaur or an airship so that we see if it can do that."

The research behind it is summarized in [`../../design/art.md`](../../design/art.md). This plan is meant to be run by Claude Code on Henry's computer, where the `gemini-api` CLI is authenticated and PixelLab API access is set up.

**To run it:** open this repository in Claude Code and say "Run art-tests/nano-banana-sprites/PLAN.md".

## Changes after the soldier test (2026-12-04)

The first version of this test used one clockwork soldier and Nano Banana only. Its results are in [`soldier/`](soldier/). Henry watched all 13 of its walk cycles and none looked usable, though they passed many of the numeric checks. So, agreed with Henry, these override the steps below:

- **Nano Banana makes only the standing masters.**
  - Step 1: run P0 and P1 only. Skip P2, P2b, P3, P3c, P4 and P5.
  - Step 2: run Pro's P1 ×2 only.
  - Route A (Nano Banana alone) is dropped.
- **Henry judges one PixelLab walk before the rest of PixelLab runs.** First make the Dinosaur's facings (L1 and L2) and its walk (L3), and show Henry the walk as a GIF. Run the rest of step 3 only if he thinks it looks believable.
- **Henry's eye is the gate.** A route is viable only if Henry, watching its GIFs, says the motion looks believable. The numeric checks only throw out obvious failures, and Claude's read never counts as a pass.
- **Custom recolouring test (added after the gate, at Henry's request).** Before much artistic design, try player-chosen colours on the generated sprites: swap the team ramp to freely chosen colours, and recolour one main material per unit, by palette swap on the indexed sprites. Henry judges the GIFs.

## Instructions for the Claude Code session running this

**Tools**
- **Nano Banana:** use the `gemini-api` CLI. Check `gemini-api image --help` (and the model list) for the exact flags: reference images (`-i`), image size, aspect ratio and model. The research found these model IDs; confirm them:
  - `gemini-nano-banana-2.1` (the main candidate, and the CLI's default);
  - `gemini-3-pro-image` (Nano Banana Pro, the comparison).
- **PixelLab:**
  - Henry has PixelLab API access set up on this computer. Find how it's set up: an environment variable, the SDK, or the MCP server at `https://api.pixellab.ai/mcp`.
  - Read https://www.pixellab.ai/llms.txt and the API docs it links to for the exact endpoints and parameters.
  - Never print or commit the key.
- **Extraction:** use `nb-pixel extract` from Henry's repo `milkshakeiii/naibihpma-arcade`, `tools/nb-pixel/`. Clone it if it isn't on this computer. Don't push changes to that repository. If you need to change the tool, copy it into `work/` here.

**Budget**
- Nano Banana: at most 120 generation calls (a few dollars at 1K).
- PixelLab: check the account's remaining generations first. Use at most 300, and stop earlier if that would be more than half of what's left.
- Stop and report if you'd go over either budget.

**Files**
- Raw outputs go in `raw/`, and intermediate files in `work/`. Both are ignored by git.
- Commit only the scripts, the extracted sprites, the contact sheets, the animated previews and `RESULTS.md`, then push to `main`.

**Judgment calls**
- Where a check needs a human eye, give your own read but mark it "Claude's read". Henry makes the final call from the contact sheets and previews.
- If a step can't be done as written (a flag doesn't exist, an aspect ratio is rejected), do the nearest thing, and note it in `RESULTS.md`.

## The test units

Three original units, each on a 96×96 canvas at about 80 px across. Team-colour parts are pure blue, so they can be swapped for player colours later.

- **[U1] Megabeast** (Henry's "megalisk"), melee, walks. "Unit: a huge six-legged armoured beast, low and wide like a rhinoceros crossed with a beetle, with thick overlapping bone-white plates on its back, a crest of glowing violet crystal spines and two great curved tusks. Team-colour part: a stripe along its back plates, saturated pure blue; no other blue anywhere."
- **[U2] Dinosaur**, ranged, walks. "Unit: an armoured tyrant dinosaur: a huge two-legged predator with its heavy tail held level, olive-green scaly hide, riveted brass armour plates on its skull and back, and a small lightning cannon mounted on its shoulders. Team-colour part: banner cloths hanging from the armour, saturated pure blue; no other blue anywhere."
- **[U3] Airship**, ranged, flies. "Unit: a gunship airship: a cigar-shaped ribbed canvas balloon, with a wooden gondola slung beneath it, two spinning propellers at the back and a cannon at the front. Team-colour part: a broad stripe around the balloon, saturated pure blue; no other blue anywhere."

Prompt blocks appended to every Nano Banana prompt:
- **[S] Style:** "Style: pixel art sprite for a late-1990s real-time strategy game. Hard-edged square pixels on one uniform grid, 1-pixel dark outline, flat shading lit from the upper left, at most 24 colours on the unit, no anti-aliasing, no gradients, no ground shadow, no text, no grid lines. One flat solid #FF00FF magenta background outside the unit."
- **[C] Camera:** "Camera: fixed high three-quarter overhead view looking down at about 50 degrees, orthographic, identical in every image."

## Step 0: setup (no generation calls)

1. Check that `gemini-api` works and find its flags. Find the PixelLab setup and read its docs.
2. Write `make_templates.py`, which makes layout templates on a flat white background.
   - Each cell gets a small red cross where the unit touches the ground, about 80% of the way down the cell and centred. For the airship, the cross marks the point under its centre.
   - Templates:
     - `t_1x1.png`: one cell, 1:1.
     - `t_3x2.png`: 3×2 cells, 3:2.
     - `t_8x1.png`: 8 cells in a row, 8:1.
     - `t_4x1.png`: 4 cells in a row, 4:1.
     - `t_4x2.png`: 4×2 cells, 16:9.
   - Match each template's pixel size to what the CLI outputs at 1K for that aspect ratio.

## Step 1: Nano Banana 2.1, for each of the three units

*After the soldier test, only P0 and P1 are run. See the changes above.*

**P0, calibration (3 calls, the Dinosaur only, 1:1, text only).** The prompt is "[U2] standing, facing toward the lower right, on a N×N pixel canvas. [C][S]", with N = 128, 96 and 64. Extract each and record the native grid nb-pixel finds.

Then, for each unit:

| Test | Calls | Aspect | Inputs | Prompt |
|---|---|---|---|---|
| P1 master | 3 | 1:1 | `t_1x1.png` | "Image 1 is the canvas; the red cross marks where the unit touches the ground. Draw the unit standing (the airship hovering), facing toward the lower right, about 80 pixels across on a 96×96 pixel canvas, on the cross. Do not draw the cross. [U][C][S]" |
| P2 facings, one sheet | 2 | 3:2 | master ×6, `t_3x2.png` | P2 below |
| P2b one facing per call | 6 | 1:1 | master ×6, `t_1x1.png` | One call each for down, lower-right, right, upper-right, up and lower-left. Keep each as that facing's **direction sprite** |
| P3 walk or fly strip | 4 (lower-right ×2, right ×2) | 8:1 | direction sprite, `t_8x1.png` | P3 below |
| P4 attack strip | 2 (lower-right) | 4:1 | direction sprite, `t_4x1.png` | P3's wording with 4 frames of attack, below |
| P5 death | 2 | 3:2 | master, `t_3x2.png` | "Six frames, left to right, top to bottom, of the unit from image 1 being destroyed: (death frames, below). [C][S]" |

For P1, pick the best of the three and extract it as that unit's **master**. Make a ×6 nearest-neighbour upscale of it to use as the identity reference from then on.

**P2:** "Image 1 is the finished unit. Image 2 is the layout: a 3×2 grid with a red cross in each cell where the unit touches the ground. Draw the unit from image 1 once per cell, turned to face: top row toward the viewer (down), lower-right, right; bottom row upper-right, away from the viewer (up), lower-left. Same design, proportions, colours, size and pixel size as image 1 in every cell; asymmetric details stay on the same side of the body. Do not draw grid lines or crosses. [C][S]"

**P3:** "Image 1 is the unit. Image 2 is the layout: equal square cells in one row, with a red cross in each where the unit touches the ground. Draw the unit once per cell (motion, below), so the cells loop. Same design, proportions, colours, size, pixel size and facing as image 1 in every cell; on the cross; no sideways drift. Do not draw grid lines or crosses. [C][S]"

| Unit | Motion (8 frames) | Attack (4 frames) | Death (6 frames) |
|---|---|---|---|
| Megabeast | walking in place, its six legs moving in a natural alternating gait | rear back, lunge, gore with the tusks, recover | struck, legs buckle, collapse, on its side, plates crack, a heap of plates and crystal |
| Dinosaur | walking in place, legs alternating, tail swaying for balance | brace, the cannon charges with a yellow glow, a yellow-white lightning bolt fires forward, recoil | struck, roars, staggers, falls, on the ground, armour scattered |
| Airship | hovering in place, bobbing gently up and down, propellers spinning | aim, the cannon fires with a flash and smoke, recoil, settle | hit with a burst of flame, the balloon tears, tilting, falling, breaking apart, smoking wreckage on the ground |

**P3c, chained frames (8 calls, the Dinosaur only, lower-right).** Make one frame per call, with the direction sprite, the previous frame and `t_1x1.png` as inputs: "Draw frame k of 8 of the walk-in-place cycle: (pose k). Same unit, facing, size and pixel size as image 1; image 2 is the frame before. On the cross. [C][S]"

## Step 2: Nano Banana Pro, for comparison

*After the soldier test, only P1 ×2 is run.*

For the Megabeast only, repeat with `gemini-3-pro-image`:
- P1 ×2;
- P2 ×2;
- P3 lower-right ×2.

If Pro rejects 8:1, use the 4×2 grid at 16:9.

## Step 3: PixelLab

*After the soldier test: do the Dinosaur's L1, L2 and L3 first, and stop for Henry to judge the walk.*

Use the high top-down camera and a 96×96 canvas. Describe each unit with its [U] text, adapted to PixelLab's prompt fields. Leave out the magenta background, since PixelLab outputs transparency. Record the generations each call uses.

For each unit:

| Test | Runs | What |
|---|---|---|
| L1, facings from text | 1 | Create a character with 8 directions from the unit description |
| L2, facings from the Nano Banana master | 1 | Rotate the step 1 master into 8 directions (the rotate-from-one-image or concept-plus-style tool, whichever the API offers) |
| L3, walk or fly | 1 | Animate the better of L1 and L2 with the motion above, using the text or skeleton animation tool, in every direction it supports |
| L4, attack | 1 | The same, with the attack above |
| L5, death | 1 | The same, with the death above, if the API supports it |

If the budget runs short, do the Megabeast and the Airship first. They're the hardest: six legs, and a flier.

## Step 4: processing and checks

Write `check.py`. For each sheet:

1. **Prepare:**
   - Key out the magenta, or use PixelLab's transparency.
   - Recover the pixel grid on the whole sheet, so every frame shares one grid.
   - Slice by the template's known cell geometry, not by bounding boxes.
   - Note: nb-pixel crops to the bounding box and reports no offsets. If that loses the cell geometry, measure anchors on the chroma-keyed raw cells, dividing by the detected block size.
2. **Align:** snap each frame's ground contact (the lowest opaque row; for the airship, its centre) to the cell's cross. Report the drift before snapping too.
3. **Palette:** map all of a unit's frames together to one shared palette of at most 24 colours, plus the blue team ramp.

The checks start from the thresholds below; calibrate them on each unit's master.

| # | Check | Pass |
|---|---|---|
| 1 | Layout (sheets) | The right number of non-empty cells; no unit pixels within 2 px of a cell edge; no figure spanning two cells; no repeated pose (consecutive-frame silhouette IoU < 0.98) |
| 2 | Grid | Each cell's block size within ±5% of the whole sheet's |
| 3 | Scale | Unit size within ±3 px of the master (facings) or of that direction's sprite (animations) |
| 4 | Anchor | After snapping: ground contact within ±1 px, body centre x within ±1 px across a cycle. Report raw drift too |
| 5 | Palette | At most 24 non-team colours plus the team ramp across all of a unit's frames; colour-histogram overlap ≥ 0.80 against the direction sprite (≥ 0.75 against the master for facings) |
| 6 | Team colour | Blue pixel share per frame within ±20% of the direction sprite; recoloured into 8 player colours, it lands only on the team-colour parts (eye check) |
| 7 | Identity | Body silhouette IoU between consecutive motion frames ≥ 0.8; "same unit as the master?" yes for at least 7 of 8 frames (eye check) |
| 8 | Facing | Each heading within one step of what was asked; asymmetric details stay on the same side; compare lower-left with a mirrored lower-right to log left/right flips (eye check) |
| 9 | Perspective | Height-to-width ratio within ±10% of the master across facings, adjusted for the turn |
| 10 | Body | The right number of legs (6 for the Megabeast, 2 for the Dinosaur), with tusks, tail, cannon, propellers and gondola intact. Legs move in a believable gait in at least 7 of 8 frames; the airship's propellers visibly turn (eye check) |
| 11 | Loop | Difference between the last and first frame at most 1.5× the mean difference between consecutive frames |

## Step 5: results

Put these in this folder:

- `sprites/`: extracted, aligned sprites for every test, as indexed PNGs.
- `sheets/`: a contact sheet per unit and route at ×4 nearest-neighbour, with the master alongside.
- `previews/`: an animated GIF of every motion, attack and death at ×4, at about 10 frames a second, plus each unit's facings side by side.
- `RESULTS.md`:
  - a table of every unit, test and check, with its numbers and pass or fail;
  - Nano Banana calls and approximate cost, and PixelLab generations used;
  - anything that didn't work as written;
  - the verdict under the decision rule below.

**Decision rule** (from the research). Judge each route separately, for each unit. *After the soldier test, route A is dropped, and Henry's look at the GIFs is the gate: see the changes above.*
- **A.** Nano Banana alone.
- **B.** PixelLab alone (L1, L3–L5).
- **C.** Nano Banana's master turned and animated by PixelLab (L2–L5).

A route is **viable** for a unit if:
- its motion passes checks 2–7, 10 and 11 after automatic alignment in at least 2 directions;
- its facings pass check 8 for every direction it made;
- its attack and death pass checks 3–7.

For Nano Banana that means at least 1 sheet per test.

In the verdict:
- Say which routes are viable for which units, and recommend one, weighing the eye checks and the cleanup each would need.
- If Nano Banana's cycles pass but its facings fail, say whether route C fixes the facings.
- If no route is viable, say which checks failed most, so the 3D route can be weighed.

## Step 6 (only if Henry asks): mannequin references

The research's stronger version adds a grey model of each unit, rendered from the game's camera in every facing and pose, as an extra reference image. Making it needs Blender and rigged models, which is most of the 3D route already. Skip it unless Henry asks after seeing step 5.
