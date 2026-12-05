# Sprite generation test: Nano Banana and PixelLab

A hands-on test of whether Nano Banana, PixelLab, or the two together can make the sprites for one full Brood War style unit. Henry asked for it on 2026-12-04.

The research behind it is summarized in [`../../design/art.md`](../../design/art.md). This plan is meant to be run by Claude Code on Henry's computer, where the `gemini-api` CLI is already authenticated.

**To run it:** open this repository in Claude Code and say "Run art-tests/nano-banana-sprites/PLAN.md".

## Instructions for the Claude Code session running this

- **Tools:** use the `gemini-api` CLI. Check `gemini-api image --help` (and the model list) for the exact flags: reference images (`-i`), image size, aspect ratio and model. The research found these model IDs; confirm them:
  - `gemini-nano-banana-2.1` (the main candidate, and the CLI's default);
  - `gemini-3-pro-image` (Nano Banana Pro, the comparison).
- **Extraction:** use `nb-pixel extract` from Henry's repo `milkshakeiii/naibihpma-arcade`, `tools/nb-pixel/`. Clone it if it isn't on this computer. Don't push changes to that repository. If you need to change the tool, copy it into `work/` here.
- **PixelLab:** Henry has PixelLab API access set up on this computer. Find how it's set up (an environment variable, the SDK, or the MCP server at `https://api.pixellab.ai/mcp`). Read https://www.pixellab.ai/llms.txt and the API docs it links to for the exact endpoints and parameters. Never print or commit the key.
- **Budget:**
  - Nano Banana: at most 120 generation calls (about $10–15).
  - PixelLab: check the account's remaining generations first, use at most 200, and stop earlier if that would be more than half of what's left.
  - Stop and report if you'd go over either budget.
- **Files:**
  - Raw model outputs go in `raw/`, and intermediate files in `work/`. Both are ignored by git.
  - Commit only the scripts, the extracted sprites, the contact sheets, the animated previews and `RESULTS.md`, then push to `main`.
- **Your judgment:** where a check needs a human eye, give your own read but mark it "Claude's read". Henry makes the final call from the contact sheets and previews.
- **If something fails:** if a step can't be done as written (a flag doesn't exist, an aspect ratio is rejected), do the nearest thing, and note it in `RESULTS.md`.

## The test unit

An original biped with a ranged attack. It walks, about 40 px tall in a 64×64 cell. A 24 px version is a stretch goal.

Prompt blocks, appended to every prompt:

- **[S] Style:** "Style: pixel art sprite for a late-1990s real-time strategy game. Hard-edged square pixels on one uniform grid, 1-pixel dark outline, flat shading lit from the upper left, at most 16 colours on the unit, no anti-aliasing, no gradients, no ground shadow, no text, no grid lines. One flat solid #FF00FF magenta background outside the unit."
- **[U] Unit:** "Unit: an original clockwork soldier: brass body, dark brown leather straps, a round glass dome for a head with a glowing yellow filament inside, carrying a long-barrelled lightning rifle in both hands. Team-colour parts (both shoulder plates and a sash across the chest) are saturated pure blue; no other blue anywhere."
- **[C] Camera:** "Camera: fixed high three-quarter overhead view looking down at about 50 degrees, orthographic, identical in every image."

## Step 0: setup (no generation calls)

1. Check that `gemini-api` works and find the flags (above).
2. Write `make_templates.py`, which makes layout templates on a flat white background. Each cell gets a small red cross where the feet should touch, about 80% of the way down the cell and centred.
   - `t_1x1.png`: one cell, 1:1.
   - `t_3x2.png`: 3×2 cells, 3:2.
   - `t_8x1.png`: 8 cells in a row, 8:1.
   - `t_4x1.png`: 4 cells in a row, 4:1.
   - `t_4x2.png`: 4×2 cells, 16:9.
   - Match each template's pixel size to what the CLI outputs at 1K for that aspect ratio.

## Step 1: calibration and master sprite (2.1)

**P0, calibration (3 calls, 1:1, text only).** The prompt is "[U] standing at ease, facing toward the lower right, on a N×N pixel canvas. [C][S]", once each with N = 64, 48 and 32. Run `nb-pixel extract` on each output and record the native grid it finds.

**P1, master (4 calls, 1:1, input `t_1x1.png`).** The prompt is "Image 1 is the canvas; the red cross marks where the feet touch the ground. Draw the unit standing at ease, facing toward the lower right, feet on the cross, about 40 pixels tall on a 64×64 pixel canvas. Do not draw the cross. [U][C][S]". Extract all four and pick the best as the **master**. Make a ×6 nearest-neighbour upscale of it to use as the identity reference from here on.

## Step 2: facings

**P2, all facings in one sheet (3 calls, 3:2, inputs: master ×6 and `t_3x2.png`).** The prompt is "Image 1 is the finished unit. Image 2 is the layout: a 3×2 grid with a red cross in each cell where the feet touch. Draw the unit from image 1 once per cell, standing at ease, feet on the cross, turned to face: top row toward the viewer (down), lower-right, right; bottom row upper-right, away from the viewer (up), lower-left. Same design, proportions, colours, size and pixel size as image 1 in every cell; the rifle stays in the same hands. Do not draw grid lines or crosses. [C][S]"

**P2b, one facing per call (12 calls, 1:1, inputs: master ×6 and `t_1x1.png`).** Six facings (down, lower-right, right, upper-right, up, lower-left), two calls each. Pick the best of each as that facing's **direction sprite**.

## Step 3: animations

All of these use the lower-right (SE) direction sprite, except where a second direction (right, E) is listed.

| Test | Calls | Aspect | Inputs | Prompt |
|---|---|---|---|---|
| P3 walk strip | 6 (SE ×3, E ×3) | 8:1 | direction sprite, `t_8x1.png` | P3 below |
| P3 grid variant | 3 (SE) | 16:9 | direction sprite, `t_4x2.png` | P3, worded for a 4×2 grid read left to right, top to bottom |
| P3c chained frames | 8 (SE) | 1:1 | direction sprite, previous frame, `t_1x1.png` | One frame per call: "Draw frame k of 8 of a walk-in-place cycle: (pose k). Same unit, facing, size and pixel size as image 1; image 2 is the frame before. Feet on the cross. [C][S]" |
| P4 attack strip | 3 (SE) | 4:1 | direction sprite, `t_4x1.png` | P3's wording with 4 frames: raise rifle, aim, fire (a yellow-white lightning flash at the muzzle), recoil |
| P5 death | 3 | 3:2 | master, `t_3x2.png` | "Six frames, left to right, top to bottom, of the unit from image 1 being destroyed: hit, stagger, falling, on the ground, dome cracking, a pile of brass parts. [C][S]" |

**The P3 prompt:** "Image 1 is the unit. Image 2 is the layout: equal square cells in one row, a red cross in each where the planted foot touches. Draw the unit once per cell, walking in place, so the cells loop as a walk cycle. Frames: 1 contact, right foot forward; 2 down; 3 passing; 4 up; 5 contact, left foot forward; 6 down; 7 passing; 8 up. Same design, proportions, colours, size, pixel size and facing as image 1 in every cell; planted foot on the cross; no sideways drift. Do not draw grid lines or crosses. [C][S]"

## Step 4: the same with Nano Banana Pro

Repeat P1, P2 and the P3 walk strip (SE ×3) with `gemini-3-pro-image`. That's about 10 calls. If Pro rejects 8:1, use the 4×2 grid at 16:9.

## Step 4b: PixelLab

Use the high top-down camera and a 64×64 canvas (the cheapest size tier, up to 85 px). Describe the unit with the [U] block, adapted to PixelLab's prompt fields; leave out the magenta background, since PixelLab outputs transparency. Record the generations each call uses.

| Test | Runs | What |
|---|---|---|
| L1, facings from text | 2 | Create a character with 8 directions from the unit description |
| L2, facings from the Nano Banana master | 2 | Rotate the step 1 master into 8 directions (the rotate-from-one-image or concept-plus-style tool, whichever the API offers) |
| L3, walk | 1 per character | Animate the better of L1 and L2 walking, with the text or skeleton animation tool, in every direction it supports |
| L4, attack | 1 per character | The same, firing the rifle |
| L5, death | 1 per character | The same, being destroyed, if the API supports it |

Run the same checks as below. Layout (check 1) only applies to frames PixelLab returns in a sheet.

## Step 5: processing and checks

Write `check.py`. For each sheet:

1. **Prepare:**
   - Key out the magenta.
   - Recover the pixel grid on the whole sheet, so every frame shares one grid.
   - Slice by the template's known cell geometry, not by bounding boxes.
   - Note: nb-pixel crops to the bounding box and reports no offsets. If that loses the cell geometry, measure anchors on the chroma-keyed raw cells, dividing by the detected block size.
2. **Align:** snap each frame's lowest opaque row and torso centre to the cell's cross. Report the drift before snapping too.
3. **Palette:** map all of the unit's frames together to one shared palette of at most 16 colours, plus the blue team ramp.

The checks start from the thresholds below; calibrate them on the master.

| # | Check | Pass |
|---|---|---|
| 1 | Layout | The right number of non-empty cells; no unit pixels within 2 px of a cell edge; no figure spanning two cells; no repeated pose (consecutive-frame silhouette IoU < 0.98) |
| 2 | Grid | Each cell's block size within ±5% of the whole sheet's |
| 3 | Scale | Unit height within ±2 px of the master (facings) or of that direction's sprite (animations) |
| 4 | Anchor | After snapping: lowest opaque row within ±1 px, torso centre x within ±1 px across the cycle. Report raw drift too |
| 5 | Palette | At most 16 non-team colours plus the team ramp across all frames; colour-histogram overlap ≥ 0.80 against the direction sprite (≥ 0.75 against the master for facings) |
| 6 | Team colour | Blue pixel share per frame within ±20% of the direction sprite; recoloured into 8 player colours, it lands only on the shoulder plates and sash (eye check) |
| 7 | Identity | Upper-body silhouette IoU between consecutive walk frames ≥ 0.8; "same unit as the master?" yes for at least 7 of 8 frames (eye check) |
| 8 | Facing | Each heading within one step of what was asked; rifle in the same hands from down through up; compare lower-left with a mirrored lower-right to log left/right flips (eye check) |
| 9 | Perspective | Head-to-feet height ratio within ±10% of the master across facings |
| 10 | Limbs | Two arms, two legs and the rifle intact, legs alternating correctly, in at least 7 of 8 frames (eye check) |
| 11 | Loop | Difference between the last and first frame at most 1.5× the mean difference between consecutive frames |

## Step 6: results

Put these in this folder:

- `sprites/`: extracted, aligned sprites for every test, as indexed PNGs.
- `sheets/`: a contact sheet per test at ×4 nearest-neighbour, with the master alongside.
- `previews/`: an animated GIF of each walk, attack and death at ×4, at about 10 frames a second, plus every facing side by side.
- `RESULTS.md`:
  - a table of every test and check with its numbers and pass or fail;
  - calls made and approximate cost, and PixelLab generations used;
  - anything that didn't work as written;
  - the verdict under the decision rule below.

**Decision rule** (from the research). Judge each route separately:
- **A.** Nano Banana alone.
- **B.** PixelLab alone (L1, L3–L5).
- **C.** Nano Banana's master turned and animated by PixelLab (L2–L5).

A route is **viable** if:
- its walk passes checks 2–7, 10 and 11 after automatic alignment in at least 2 directions;
- its facings pass check 8 for every direction it made;
- the attack and death pass checks 3–7.

For Nano Banana that means at least 1 of 3 sheets per test.

If several routes are viable, recommend the one with the best eye-check scores and the least cleanup. If Nano Banana's cycles pass but its facings fail, say whether route C fixes the facings. If no route is viable, say which checks failed most, so the 3D route can be weighed.

## Step 7 (only if Henry asks): mannequin references

The research's stronger version adds a grey mannequin, rendered from the game's camera in every facing and pose, as an extra reference image for P1–P3. Making it needs Blender and a rigged model, which is most of the 3D route already. Skip it unless Henry asks after seeing step 6.
