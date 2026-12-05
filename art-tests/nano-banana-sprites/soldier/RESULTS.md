# Nano Banana sprite-sheet test: results (clockwork soldier)

Run by Claude Code on 2026-12-04, following the first version of the plan, copied here as [`PLAN.md`](PLAN.md). The plan was then revised to three bigger units and PixelLab: see [`../PLAN.md`](../PLAN.md). Where a check needed a human eye, the call is marked **Claude's read**; Henry makes the final call from [`sheets/`](sheets/) and [`previews/`](previews/).

## Verdict

**Henry watched all 13 walk cycles ([`previews/all_walks.gif`](previews/all_walks.gif)) and none of them look usable. Nano Banana is for concept art and standing masters only.**

The plan's decision rule agrees:
- **Walks:** no SE or E walk sheet passed all of checks 1–7, 10 and 11 (0 of 3 for each direction). The rule needs at least 1 of 3 for both.
- **Facings:** P2 never got all six facings right in one sheet (0 of 3 tries with 2.1, 0 of 3 with Pro).

**Claude's read was wrong, and the checks were too lenient.** Before Henry watched them, Claude called `P3_SE_1` a near miss that "looks like a real walk", and said Nano Banana animated well. That rested on the numeric checks and on still frames. The checks measure size, colours, outline, silhouette overlap and whether the poses repeat. None of them measures whether the motion looks right, so a walk can pass most of them and still look awful. A later measurement did find a real two-step rhythm in most walks (the body bobs and the feet spread on a 4-frame beat), which also says nothing about whether the walk looks right.

Claude's read on why they look bad, not yet confirmed by Henry:
- **Shimmer:** every frame is a fresh painting. The shading, rifle, sash and dome are all redrawn each frame, so the whole figure crawls. In a hand-made pixel walk the upper body keeps its pixels and moves by 1 px, and only the legs change.
- **Legs:** they don't read as one leg passing the other.
- **Size:** the unit grows and shrinks by a few pixels between frames.

Other findings:
- **Attacks and deaths:** Claude's read was that they looked right. Henry hasn't judged them, and after the walks that read shouldn't be trusted.
- **Obedience and facings:**
  - 3 of the 6 one-row walk strips drew 10 figures instead of 8.
  - Some sheets copied the template's white background or grid lines.
  - Facings come back mirrored or as repeats of lower-right.
  - Pro never drew a back view.

**What came next:** the revised plan ([`../PLAN.md`](../PLAN.md)) drops Nano Banana's animation tests. It uses Nano Banana only for each unit's standing master, and Henry judges one PixelLab walk before the rest of PixelLab is run.

## Calls and cost

| Model | Calls | Mean time | Approx. cost |
|---|---|---|---|
| `gemini-nano-banana-2.1` | 45 | 22 s | 45 × ~$0.03 ≈ $1.35 |
| `gemini-3-pro-image` | 10 | 13 s | 10 × ~$0.134 ≈ $1.34 |
| **Total** | **55** of the 120 allowed | | **≈ $2.70** |

- **Uncounted calls:** 3 more Pro calls asked for 8:1 and were rejected (HTTP 400, not billed).
- **Prices:**
  - 2.1's price is the research's figure.
  - Pro's is Google's list price for a 1K–2K image as Claude knows it.
  - Input tokens (the reference images, 115k in all) add a few cents.
  - Check the billing page for the real total.
- **What the calls returned:**
  - Every output was a JPEG at the 1K size for its aspect ratio: 1:1 = 1024×1024, 3:2 = 1264×848, 16:9 = 1376×768, 4:1 = 2064×512, 8:1 = 2928×352.
  - 2.1 also spends about 900 thinking tokens per image.

## Step 1: calibration and master

**P0, calibration (2.1, text only).** The model ignores the canvas size it's given. It drew the unit 57–76 px tall every time.

| Prompt | Block size found | Native canvas | Unit (w×h) | nb-pixel's own block size |
|---|---|---|---|---|
| N = 64 | 10.2 px | ~100×100 | 69×76 | 10.23 (agrees) |
| N = 48 | 15.3 px | ~67×67 | 55×57 | 3.79 (wrong: a harmonic) |
| N = 32 | 10.3 px | ~100×100 | 67×71 | 20.44 (wrong: twice the size) |

**P1, master (4 calls each model; asked for about 40 px tall on a 64×64 canvas).**

| Try | Block | Unit (w×h) | Claude's read |
|---|---|---|---|
| `P1_1` | 5.1 px | 36×40 | The only one at 40 px. Its glass dome is drawn as see-through magenta, which keys out to a hole. Pink filament. |
| **`P1_2`** | 5.1 px | 53×58 | **Master.** Clear dome with a yellow filament, blue shoulder plates and sash, brown straps, rifle to the lower right. |
| `P1_3` | 4.0 px | 63×74 | Good, but larger. |
| `P1_4` | 7.9 px | 76×95 | Too large. |
| `PRO_P1_1` | 4.0 px | 170×206 | Fine detail; not sprite scale. |
| **`PRO_P1_2`** | 12.8 px | 52×64 | **Pro master.** The only Pro try at sprite scale. Faces the viewer more than lower right. |
| `PRO_P1_3` | 5.1 px | 135×159 | Drew the red cross. |
| `PRO_P1_4` | 5.1 px | 116×146 | Not sprite scale. |

The master is **58 px tall, not 40**. Everything after it followed the master's size, not the prompt's "40 px". With the master as a reference, 2.1 mostly kept the unit 53–61 px tall: in 9 of the 12 P2b tries and in most walk frames. Meanwhile its block size swung from 5.5 px to 17.8 px between images. The exceptions run up to 65 px in walks and 82 px in P2b. So extracting each image's native grid matters far more than the canvas size named in the prompt. The 24 px stretch goal wasn't tried.

## Step 2: facings

**P2b picks** (Claude's read; two tries per facing):

| Facing | Pick | Height vs 58 | Why |
|---|---|---|---|
| S (down) | `P2b_S_1` | +0 | Neither try really faces down; both read as lower-right turned a little toward the viewer. `S_2` is also 71 px tall. |
| SE | `P2b_SE_1` | +0 | Matches the master. |
| E | `P2b_E_2` | +3 | Turned right (pack on the left), but holds the rifle upright in one hand. `E_1` still faces lower right. |
| NE | `P2b_NE_2` | **+11** | Right facing (pack visible, rifle up and right), but too big. `NE_1` faces right or away. |
| N (up) | `P2b_N_2` | **+24** | Back view, but 82 px tall. `N_1` faces the viewer. |
| SW | `P2b_SW_1` | +0 | Faces lower left; close to a straight mirror of SE. `SW_2` is a copy of SE. |

So separate calls with one reroll gave a recognisable sprite for every facing except "down". Only S, SE and SW came out at the right size. See [`previews/facings_P2b_picks.png`](previews/facings_P2b_picks.png).

**Check 8 (facing) on P2 sheets**, Claude's read. A ✅ means within one step of what was asked.

| Try | S | SE | E | NE | N | SW | Right |
|---|---|---|---|---|---|---|---|
| `P2_1` | ✅ reads as SE | ✅ | ❌ faces W (mirrored) | ✅ | ✅ back | ✅ drawn, not mirrored | 5/6 |
| `P2_2` | ✅ reads as SE | ✅ | ✅ | ❌ faces NW | ✅ back | ❌ copy of SE | 4/6 |
| `P2_3` | ✅ reads as SE | ✅ | ✅ | ❌ faces NW | ✅ back | ❌ front view, rifle to lower right | 4/6 |
| `PRO_P2_1` | ✅ | ✅ | ✅ | ❌ front view | ❌ front view | ✅ | 4/6 |
| `PRO_P2_2` | ✅ | ✅ | ✅ | ❌ front view | ❌ front view | ❌ rifle to lower right | 3/6 |
| `PRO_P2_3` | ✅ | ✅ | ✅ | ❌ front view | ❌ front view | ✅ | 4/6 |

- **"Rifle in the same hands":** can't be judged reliably at 58 px.
- **Mirrored lower-right against lower-left:** these sit side by side in `previews/facings_*.png` (the last tile).

## Checks

**How sheets were prepared** (detail under "What didn't work as written"):

1. Paint out template marks the model copied.
2. Key out the magenta with nb-pixel.
3. Recover one pixel grid for the whole sheet.
4. Slice by the template's cells.
5. Snap each frame's lowest pixel and torso centre to the cross.
6. Map every frame of a model's unit to one shared palette: 16 colours plus a 4-step blue team ramp, fitted on everything from P2 on.

**Thresholds are the plan's.** I calibrated them on the master: sprites that are near-copies of it (`P2b_SE_1`, `SE_2`, `S_1`, `SW_2`) differ from it by 0–1 px in height, 0.87–0.94 in histogram overlap, −7% to +4% in team share and −2% to +7% in head ratio. So measuring noise sits inside every threshold, and none was changed.

**How to read the table:**
- ✅ is pass, ❌ is fail and – means the check doesn't apply. Eye checks are in the next section.
- **Layout:** "edge" is the closest unit pixel to a cell edge (needs ≥ 2), "span" counts figures crossing cells, and "IoU≤" is the largest silhouette overlap between consecutive frames (needs < 0.98).
- **Grid:** the sheet's block size, and the worst cell's difference from it.
- **Scale:** height difference in px from the reference (the master for facings, the direction sprite for animations).
- **Anchor:** check 4 passes by construction after snapping, so the raw drift before snapping is the useful number (x: torso centre, y: lowest pixel, both against the cross).
- **Palette:** worst frame's histogram overlap with the reference.
- **Team:** range of each frame's blue share, relative to the reference.
- **Identity:** worst upper-body IoU between consecutive walk frames.
- **Persp.:** head-height ratio against the master.
- **Loop:** silhouette difference, last frame to first against the mean between consecutive frames (needs ≤ 1.5×).
- **Death:** checks 3 and 6 aren't scored for death, which changes shape and colour by design.
- **All numbers:** in `work/metrics.json` when `check.py all` is run; it isn't committed.

| Test | Try | Cells | 1 Layout | 2 Grid | 3 Scale | 4 Anchor (raw drift x / y) | 5 Palette | 6 Team | 7 Identity | 9 Persp. | 11 Loop |
|---|---|---|---|---|---|---|---|---|---|---|---|
| P2 | P2_1 | 6/6 | ❌ edge 2, span 0, IoU≤0.98 | ✅ 6.64 px, ±3% | ✅ -1…+1 vs 58 | ✅ -11…+10 / +8…+10 | ✅ min 0.79 | ❌ -60%…+1% | – – | ✅ -9%…+2% | – – |
| P2 | P2_2 | 6/6 | ❌ edge 1, span 0, IoU≤0.92 | ❌ 6.51 px, ±8% | ✅ -2…+1 vs 58 | ✅ -5…+2 / +8…+10 | ✅ min 0.76 | ❌ -43%…+0% | – – | ❌ -7%…+13% | – – |
| P2 | P2_3 | 6/6 | ✅ edge 2, span 0, IoU≤0.95 | ❌ 7.03 px, ±6% | ❌ -5…-1 vs 58 | ✅ -5…+0 / +7…+9 | ✅ min 0.78 | ❌ -32%…-2% | – – | ❌ -12%…+2% | – – |
| P2b | P2b_S_1 | 1/1 | ✅ edge 2, span 0 | ✅ 16.73 px, ±2% | ✅ +0 vs 58 | ✅ -3 / +10 | ✅ min 0.87 | ✅ +4%…+4% | – – | ✅ +0%…+0% | – – |
| P2b | P2b_S_2 | 1/1 | ✅ edge 9, span 0 | ✅ 10.25 px, ±0% | ❌ +13 vs 58 | ✅ -1 / +4 | ✅ min 0.85 | ✅ +11%…+11% | – – | ✅ +4%…+4% | – – |
| P2b | P2b_SE_1 | 1/1 | ❌ edge 1, span 0 | ✅ 16.88 px, ±0% | ✅ +0 vs 58 | ✅ -11 / +10 | ✅ min 0.94 | ✅ +0%…+0% | – – | ✅ +0%…+0% | – – |
| P2b | P2b_SE_2 | 1/1 | ✅ edge 2, span 0 | ✅ 15.5 px, ±0% | ✅ +1 vs 58 | ✅ -6 / +7 | ✅ min 0.94 | ✅ +2%…+2% | – – | ✅ +7%…+7% | – – |
| P2b | P2b_E_1 | 1/1 | ✅ edge 15, span 0, grid lines drawn | ✅ 10.99 px, ±0% | ✅ -2 vs 58 | ✅ -5 / +0 | ✅ min 0.94 | ✅ -8%…-8% | – – | ✅ +4%…+4% | – – |
| P2b | P2b_E_2 | 1/1 | ✅ edge 3, span 0 | ✅ 14.55 px, ±0% | ❌ +3 vs 58 | ✅ -4 / +6 | ✅ min 0.86 | ✅ -3%…-3% | – – | ✅ +4%…+4% | – – |
| P2b | P2b_NE_1 | 1/1 | ✅ edge 17, span 0 | ✅ 10.25 px, ±0% | ❌ -5 vs 58 | ✅ -2 / +2 | ✅ min 0.81 | ❌ -40%…-40% | – – | ✅ -1%…-1% | – – |
| P2b | P2b_NE_2 | 1/1 | ✅ edge 5, span 0 | ✅ 12.86 px, ±0% | ❌ +11 vs 58 | ✅ +0 / +10 | ✅ min 0.80 | ✅ +0%…+0% | – – | ✅ -9%…-9% | – – |
| P2b | P2b_N_1 | 1/1 | ✅ edge 3, span 0 | ✅ 14.19 px, ±0% | ✅ +0 vs 58 | ✅ -3 / +7 | ✅ min 0.82 | ✅ +14%…+14% | – – | ✅ +0%…+0% | – – |
| P2b | P2b_N_2 | 1/1 | ✅ edge 24, span 0 | ✅ 7.75 px, ±0% | ❌ +24 vs 58 | ✅ -2 / +2 | ✅ min 0.79 | ✅ +4%…+4% | – – | ✅ -4%…-4% | – – |
| P2b | P2b_SW_1 | 1/1 | ✅ edge 3, span 0 | ✅ 16.1 px, ±0% | ✅ +0 vs 58 | ✅ +4 / +9 | ✅ min 0.94 | ✅ +1%…+1% | – – | ✅ +0%…+0% | – – |
| P2b | P2b_SW_2 | 1/1 | ✅ edge 3, span 0 | ✅ 15.5 px, ±0% | ✅ +1 vs 58 | ✅ +1 / +9 | ✅ min 0.90 | ✅ -7%…-7% | – – | ✅ -2%…-2% | – – |
| P3_SE | P3_SE_1 | 8/8 | ❌ edge 0, span 0, IoU≤0.79 | ✅ 5.5 px, ±0% | ❌ -1…+3 vs 58 | ✅ -1…+9 / +9…+11 | ✅ min 0.89 | ✅ -16%…+5% | ✅ 0.80 | – – | ✅ 0.18 vs 0.26 |
| P3_SE | P3_SE_2 | 8/8 | ❌ edge 0, span 0, IoU≤0.79, white bg, grid lines drawn | ❌ 6.02 px, ±6% | ❌ -5…+0 vs 58 | ✅ -2…+2 / +7…+11 | ✅ min 0.83 | ✅ -7%…+1% | ❌ 0.77 | – – | ✅ 0.17 vs 0.30 |
| P3_SE | P3_SE_3 | 8/8 | ❌ edge 0, span 4, IoU≤0.62 | ✅ 5.52 px, ±0% | ✅ -2…+2 vs 58 | ✅ -14…+13 / +8…+12 | ✅ min 0.85 | ✅ -17%…-3% | ❌ 0.11 | – – | ✅ 0.31 vs 0.66 |
| P3_E | P3_E_1 | 8/8 | ❌ edge 0, span 5, IoU≤0.45, grid lines drawn | ✅ 5.66 px, ±3% | ✅ -2…+0 vs 61 | ✅ -10…+8 / +10…+12 | ✅ min 0.84 | ✅ -16%…+2% | ❌ 0.14 | – – | ✅ 0.46 vs 0.70 |
| P3_E | P3_E_2 | 8/8 | ❌ edge 0, span 0, IoU≤0.93 | ✅ 5.63 px, ±2% | ❌ -5…-1 vs 61 | ✅ +0…+2 / +8…+12 | ✅ min 0.83 | ✅ -11%…+3% | ❌ 0.70 | – – | ✅ 0.17 vs 0.22 |
| P3_E | P3_E_3 | 8/8 | ❌ edge 0, span 4, IoU≤0.49 | ✅ 5.24 px, ±0% | ❌ +0…+4 vs 61 | ✅ -12…+12 / +12 | ✅ min 0.82 | ❌ -27%…+8% | ❌ 0.14 | – – | ✅ 0.47 vs 0.68 |
| P3g_SE | P3g_SE_1 | 8/8 | ❌ edge 0, span 0, IoU≤0.83 | ✅ 5.49 px, ±0% | ❌ -5…+1 vs 58 | ✅ -5…-3 / +2…+6 | ✅ min 0.83 | ✅ -19%…+5% | ❌ 0.75 | – – | ✅ 0.28 vs 0.28 |
| P3g_SE | P3g_SE_2 | 8/8 | ❌ edge 0, span 0, IoU≤0.83 | ✅ 5.5 px, ±0% | ❌ -1…+5 vs 58 | ✅ -3…-2 / +4…+8 | ✅ min 0.87 | ✅ -15%…+0% | ❌ 0.78 | – – | ✅ 0.33 vs 0.26 |
| P3g_SE | P3g_SE_3 | 8/8 | ❌ edge 0, span 0, IoU≤0.84 | ✅ 5.5 px, ±4% | ❌ +0…+7 vs 58 | ✅ -5…-2 / +6…+11 | ✅ min 0.89 | ❌ -20%…-1% | ❌ 0.79 | – – | ❌ 0.44 vs 0.25 |
| P3c_SE | P3c_SE | 8/8 | ❌ edge 1, span 0, IoU≤1.00 | ❌ 17.08 px, ±10% | ❌ -5…+0 vs 58 | ✅ -12…-8 / +6…+10 | ✅ min 0.89 | ✅ -4%…+2% | ❌ 0.78 | – – | ❌ 0.33 vs 0.19 |
| P4_SE | P4_SE_1 | 4/4 | ❌ edge 0, span 0, IoU≤0.87 | ✅ 8.58 px, ±0% | ✅ -1 vs 58 | ✅ -10…-4 / +10 | ✅ min 0.90 | ❌ -46%…+2% | – – | – – | – – |
| P4_SE | P4_SE_2 | 4/4 | ❌ edge 0, span 0, IoU≤0.78 | ✅ 8.32 px, ±0% | ✅ +0 vs 58 | ✅ -9…-4 / +10 | ✅ min 0.91 | ❌ -37%…+5% | – – | – – | – – |
| P4_SE | P4_SE_3 | 4/4 | ❌ edge 0, span 0, IoU≤0.80 | ✅ 8.64 px, ±0% | ✅ -1 vs 58 | ✅ -11…-7 / +10 | ✅ min 0.88 | ❌ -32%…+1% | – – | – – | – – |
| P5 | P5_1 | 6/6 | ❌ edge 1, span 0, IoU≤0.61 | ✅ 7.05 px, ±1% | – -24…-4 vs 58 | ✅ -6…-2 / +7…+9 | ❌ min 0.79 | – -11%…+4% | – – | – – | – – |
| P5 | P5_2 | 6/6 | ✅ edge 2, span 0, IoU≤0.57 | ❌ 5.3 px, ±22% | – -15…+15 vs 58 | ✅ -9…+1 / +7…+13 | ✅ min 0.82 | – -22%…+19% | – – | – – | – – |
| P5 | P5_3 | 6/6 | ❌ edge 1, span 0, IoU≤0.65 | ❌ 4.22 px, ±54% | – +0…+34 vs 58 | ✅ -10…-1 / +6…+18 | ✅ min 0.81 | – -4%…+22% | – – | – – | – – |
| PRO_P2 | PRO_P2_1 | 6/6 | ❌ edge 1, span 0, IoU≤0.66 | ❌ 7.05 px, ±10% | ❌ -17…-7 vs 64 | ✅ -1…+1 / +1…+10 | ✅ min 0.81 | ❌ -17%…+24% | – – | ❌ +1%…+17% | – – |
| PRO_P2 | PRO_P2_2 | 6/6 | ✅ edge 2, span 0, IoU≤0.71 | ❌ 6.0 px, ±30% | ❌ -7…+0 vs 64 | ✅ -2…+1 / +5…+10 | ❌ min 0.68 | ❌ -8%…+27% | – – | ❌ +0%…+11% | – – |
| PRO_P2 | PRO_P2_3 | 6/6 | ✅ edge 4, span 0, IoU≤0.81 | ❌ 5.5 px, ±24% | ❌ -2…+5 vs 64 | ✅ -4…+2 / +5…+10 | ❌ min 0.70 | ✅ -6%…+5% | – – | ✅ +0%…+6% | – – |
| PRO_P3g_SE | PRO_P3g_SE_1 | 8/8 | ❌ edge 0, span 0, IoU≤0.85 | ✅ 5.61 px, ±2% | ❌ -8…+1 vs 64 | ✅ -7…-4 / +7…+11 | ❌ min 0.74 | ✅ -14%…+3% | ❌ 0.58 | – – | ✅ 0.17 vs 0.36 |
| PRO_P3g_SE | PRO_P3g_SE_2 | 8/8 | ✅ edge 2, span 0, IoU≤0.96, white bg, grid lines drawn, cross drawn | ✅ 4.83 px, ±3% | ❌ -4…+2 vs 64 | ✅ -2…-1 / +1…+6 | ❌ min 0.69 | ✅ -11%…+5% | ❌ 0.80 | – – | ✅ 0.12 vs 0.20 |
| PRO_P3g_SE | PRO_P3g_SE_3 | 8/8 | ✅ edge 2, span 0, IoU≤0.78 | ✅ 5.37 px, ±2% | ❌ -6…+4 vs 64 | ✅ -11…-5 / +8…+12 | ❌ min 0.71 | ✅ -11%…+7% | ❌ 0.60 | – – | ✅ 0.40 vs 0.40 |

**Decision-rule rows.** Failed checks for each walk:

| Walk | Failed checks |
|---|---|
| `P3_SE_1` | 1, 3 |
| `P3_SE_2` | 1, 2, 3, 7 |
| `P3_SE_3` | 1, 7 (10 figures) |
| `P3_E_1` | 1, 7 (10 figures) |
| `P3_E_2` | 1, 3, 7 |
| `P3_E_3` | 1, 3, 6, 7 (10 figures) |

The other tests, for comparison:

| Test | Failed checks |
|---|---|
| Grid variant (`P3g`) | 1, 3 and 7 in every try, plus 6 and 11 in the third |
| Chained frames (`P3c`) | 1 (frames 7 and 8 are the same image), 2 (block size 15.4–17.8 px from call to call), 3, 7, 11 |
| Pro walks (`PRO_P3g`) | 3, 5 and 7 in every try, plus 1 in the first |

## Eye checks (Claude's read)

- **6, team colour:** recoloured into 8 player colours, the team ramp lands on the shoulder plates and sash only, plus a small blue sash end at the hip in 2.1's sprites. Pass. See [`sheets/team_colours.png`](sheets/team_colours.png) and the second row of each contact sheet, where frame k is in player colour k. Pro's palette picked up one magenta entry, from fringe the keying left inside its sprites.
- **7, same unit as the master:**
  - Yes in 8 of 8 frames for `P3_SE_1`, `P3_SE_2`, `P3_E_2`, all three `P3g`, `P3c` and all three `P4`.
  - No for the three 10-figure strips, whose cells hold cut-up figures.
  - 2.1's walking unit grew a bigger backpack than the master's small pack, but kept it the same in every frame.
  - Pro's walks are the same unit throughout.
- **10, limbs:**
  - Two arms, two legs and the rifle are intact in 8 of 8 frames in every walk except the 10-figure strips.
  - The legs visibly alternate between strides.
  - Whether the order matches the 8 named poses can't be confirmed from stills; watch the GIFs.
- **Attack (P4):** all three read clearly as raise, aim, fire (with a yellow-white flash) and recoil.
- **Death (P5):** all three read as hit, stagger, fall, down, dome cracking, pile of parts. `P5_2` and `P5_3` mix block sizes between cells (run-gap score 0.62 and 0.44, against 0.92 for `P5_1`). Their extracted sprites are less reliable and come out up to 1.6× larger.

## What didn't work as written

### Tools and setup

1. **No `gemini-api` CLI on this computer.**
   - `gen.py` stands in for `gemini-api image`, calling the same REST API with reference images (`-i`), `--aspect-ratio`, `--image-size 1K` and `-m`.
   - It logs every call to `raw/calls.jsonl` and refuses past 120.
   - Both model IDs were confirmed in the API's model list.
2. **Getting nb-pixel.** The local `naibihpma-arcade` checkout is on another branch. Rather than switch it, I exported `tools/nb-pixel/nb_pixel.py` from `origin/master` (commit `97fdc7a`) into `work/nb-pixel/`. It is imported unchanged; `check.py` uses its keying, period detection and grid-line fitting.
3. **nb-pixel's grid detection was wrong on 31 of 55 images.**
   - It usually locked onto a fraction of the real block size: 1/2 to 1/5, for example 2.67 px instead of 8.0, or 3.79 instead of 15.3. Once it found twice the size (20.4 instead of 10.2).
   - `check.py` adds a run-gap estimate: the largest block size that explains nearly every colour-run length. nb-pixel's value is kept when the two agree within 4%.
4. **nb-pixel crops to the bounding box.** So `check.py` samples the native grid itself with nb-pixel's core-cell rule, without cropping, and slices by template cells.

### Templates

5. **Template sizes for 8:1 and 4:1 were guesses.** I made them 3072×384 and 2048×512 before any output showed the real sizes (2928×352 and 2064×512). The aspect differs by a few percent; slicing uses each output's real size. `make_templates.py` now has the real sizes.
6. **The templates have thin light-grey cell borders**, so the model can see the cells; the plan only mentions crosses.
   - The model sometimes copied them: grid lines in `P2b_E_1`, `P3_E_1`, `P3_SE_2` and `PRO_P3g_SE_2`; white cells in `P3_SE_2` and `PRO_P3g_SE_2`; a red cross in `PRO_P1_3` and `PRO_P3g_SE_2`.
   - These are painted out before keying and noted in the Layout column.

### Calls

7. **Pro rejects 8:1** ("Aspect ratio 8:1 is not supported for this model"). As the plan said, Pro's walk used the 4×2 grid at 16:9.
8. **Pro had no P2b step.** So its P3 used Pro's master as the SE sprite, and that master faces the viewer more than lower right.

### Prompts

9. **Wording changes:**
   - **P5:** the plan's prompt doesn't mention image 2. I added the layout sentence and "Do not draw grid lines or crosses."
   - **P2b:** the plan didn't give its prompt, so it is P2's wording for one cell.
   - **P0:** "[U] standing at ease" became "… Standing at ease".
10. **P3c uses three images:** the direction sprite, the previous frame (its extracted sprite at ×6) and the canvas. Frame 1 has no previous frame, so image 2 is the direction sprite, described as the standing pose.

### Checks

11. **Check 4** passes by construction after snapping; the raw drift is reported instead.
12. **Check 11** uses silhouette difference (1 − IoU). A palette-index difference is in `work/metrics.json` too, but frame-to-frame shading noise swamps it: consecutive frames differ in about 85% of pixels.
13. **Check 9** reads "head-to-feet height ratio" as the glass dome's height over the height from the dome's top to the feet. The dome is found by colour.
14. **Torso centre** is the median x of the band 30–60% of the way down the sprite. The median keeps the long rifle from pulling it sideways.

## Files

- **Scripts:**
  - `gen.py`: the API stand-in.
  - `make_templates.py`: the templates, written to `work/templates/`.
  - `run_tests.py`: the prompts and calls.
  - `check.py`: preparation, checks and outputs. Its `PICKS` table records the master and direction-sprite picks.
  - `make_walks_gif.py`: `previews/all_walks.gif`, every walk numbered on one sheet, the GIF Henry judged.
- **`sprites/`:** one indexed PNG strip per try, with frames left to right. Every frame of a test sits on one canvas with the foot point in the same place. Index 0 is transparent, 1–16 are the unit's colours and 17–20 are the team ramp; 2.1 and Pro each have their own palette.
- **`sheets/`:** a contact sheet per test at ×4. The first tile in each row is the reference. The row under each try shows the frames recoloured, frame k in player colour k.
- **`previews/`:**
  - GIFs of every walk and attack at ×4 and 10 fps, and every death at about 7 fps.
  - `all_walks.gif`: all 13 walks at ×3 and 10 fps, numbered.
  - `facings_*.png`: the six facings side by side, plus lower-right mirrored.
- **Not committed:** raw model outputs (`raw/`) and intermediate files (`work/`).

To rerun the processing (no calls) from raw outputs:

```powershell
python make_templates.py; python check.py all
```

Each test's calls are `python run_tests.py <test>`. A call whose output already exists is skipped.
