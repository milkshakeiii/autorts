# Sprite generation test: results (Megabeast, Dinosaur, Airship)

Run by Claude Code on 2026-12-04, following [`PLAN.md`](PLAN.md) with the changes agreed after the soldier test (see the top of the plan). The soldier test's results are in [`soldier/`](soldier/). Where a check needs a human eye, Claude's own read is marked **Claude's read**; Henry's look at the GIFs is the gate.

*In progress: the rest of PixelLab is running. This file is filled in as it finishes.*

## The gate: one PixelLab walk, judged by Henry

Three Dinosaur walks facing lower right, shown exactly as PixelLab delivered them: [`previews/dinosaur_walks_gate.gif`](previews/dinosaur_walks_gate.gif). The facings they start from are in [`previews/dinosaur_facings_gate.png`](previews/dinosaur_facings_gate.png).

| # | Route | Facings | Walk | Henry's verdict |
|---|---|---|---|---|
| 1 | C | Nano Banana master (`P1_dinosaur_1`), turned by PixelLab | PixelLab v3, from the plan's motion text | Decent; a small jump in the hands between loops |
| 2 | C | the same | PixelLab's own "walking" template (PixMiniMax) | Very usable |
| 3 | B | PixelLab alone, from the unit text | PixelLab v3, from the plan's motion text | Looks quite good. It has a stutter step that makes it look big and limping, maybe by accident |

Henry: "the difference is night and day" from the Nano Banana walks, which he judged "50x" worse. **The gate passes**, so the rest of step 3 runs.

## Spending so far

- **Nano Banana:** 14 calls (P0 ×3, P1 ×9, Pro P1 ×2), about $0.63.
- **PixelLab:** the account's subscription has expired, so generations are paid from its USD credits ($6.17 at the start), at about $0.008 a generation. The plan's cap of 300 generations, or half of what's left, comes to $2.40. Used so far: $0.08, about 10 generations.
