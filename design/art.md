# Art

Henry's decisions so far, then Claude's notes. Only the first section is decided.

## Decided (2026-12-04)

- Leaning towards Brood War style pixel art.
- Screen size: leaning toward 960×540, scaled by whole multiples.
- One shared 256-color palette, with a reserved band for player color customization. The palette is built from the art rather than chosen by hand.
- A unit's look is picked from a library of sprites, with color customization available.
- A player can only pick sprites that fit the unit's movement type and attack type. Size doesn't limit the choice.
- The sprite is scaled up or down to match the unit's size, as a form of customization like color.
- The sprite library is 3D models, rendered down to pixel sprites at each unit's size and colors, the way Brood War's units were made. ("That sounds cool, let's do that.")
  - **Reopened** the same evening: "Maybe this is a reason to use pixel art." A subagent is researching whether Nano Banana can output sprite sheets that animate a full unit.
- The first playable gets a full attempt at art, with facings and animations, from whichever route passes the test: "it's AI generated, after all."
- **Henry is consulted on the real skins.** For the skins we add beyond the test units, ask Henry about theme, artistic direction and color palette before making them. The test units (Megabeast, Dinosaur, Airship) don't set the direction.
- **Test custom recoloring before going far into artistic design.** Player color customization should be tried on generated sprites first, since how well sprites recolor may shape the art direction and palette. The PixelLab test only checks a simple version: shifting the blue team band into 8 fixed player colors.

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

## PixelLab (Henry asked, 2026-12-04)

From PixelLab's own docs; no independent quality tests were found.

- **What it is:** a tool made for pixel-art game sprites. It runs in the browser or as an Aseprite extension, and has an API and an MCP server (`https://api.pixellab.ai/mcp`), so Claude can call it directly.
- **Facings:** it makes all 8 facings in one run (S, SE, E, NE, N, NW, W, SW), from a low top-down, high top-down or side camera, at up to 168×168 px per frame.
  - It can start from text, from 1–4 concept images (so Nano Banana concept art could feed it), or rotate a single sprite you give it.
  - Cost: 10 "generations" per run at up to 85 px. It needs a paid tier, and the prices didn't load on its site.
- **Animation:** animating from text, skeleton-based animation, and interpolating between frames.
- **Limits:**
  - 8 directions at most. Brood War had 32; 8 is closer to Warcraft II.
  - Color reduction, but no locking to a fixed palette, so we'd map to our own palette ourselves.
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
