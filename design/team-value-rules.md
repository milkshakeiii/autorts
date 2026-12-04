# Team value: rules (draft 1)

Claude's draft of exact rules for the approach Henry chose on 2026-12-04: a formula caps each unit while you edit, and coverage fights against a reference library set the team's points. Nothing here is decided until Henry reviews it. Every number is a first guess, to tune.

Some rules depend on questions still open, such as what you set inside a unit rectangle, how abilities work and how many resources there are. Those spots are marked **Open**.

## 1. Difficulty

For each unit (and each building that attacks):

- **C**: its total resource cost. **Open:** how resources combine, if there's more than one.
- **T**: its build time in seconds.
- **S**: its supply.
- **K**: its tech depth. This is the number of buildings that must be built before it can be made, counting the one that makes it, along the cheapest chain of wires from the buildings a faction starts with.
- A unit that comes from transforming another adds the other unit's C and T to its own, and its K is the other unit's K plus any buildings the transformation needs.

**D = (C + 2T + 25S) × (1 + 0.15K)**

## 2. Strength

Assumed stats (**Open**, until we settle what you set inside a unit rectangle):
- health H;
- damage per attack, and seconds between attacks;
- range R in tiles (1 or less is melee);
- speed v in tiles per second;
- what it can hit (ground, air or both), and whether it flies.

Strength is calculated as follows:

- dps = damage ÷ seconds between attacks
- **s = √(dps × H) × (1 + 0.1 × max(0, R − 1)) × (v ÷ 3)^0.25 × 1.15 if it can hit both ground and air × 1.2 if it flies × ability multipliers (Open)**
- A building that attacks uses 0.6 in place of the speed factor.

√(dps × H) comes from Lanchester's square law: with it, strength grows in step with cost for units that are equally good per cost.

## 3. The cap (live, while you edit)

- A unit is within its cap if **s ≤ 0.23 × D**.
- Every unit rectangle shows s against 0.23 × D as a bar, updated as you edit.
- A unit over its cap blocks lock-in.

Where 0.23 comes from: using Brood War's marine, zealot and dragoon stats as I remember them, all three come out at roughly 0.21 to 0.24.

## 4. The reference library

The threats are a fixed set of unit types, each built exactly at its cap. The first draft has eight, all made only from the stats above:

| Threat | Shape |
|---|---|
| Swarm | cheap, fast, melee |
| Heavies | slow, tough, melee |
| Rifles | range 4, hit ground and air |
| Longbows | range 7, fragile, slow, hit ground only |
| Raiders | fast, range 3, fragile |
| Fighters | fly, hit air only |
| Gunships | fly, hit ground only |
| Tower | a building; range 6, hits ground and air |

- More threats join as abilities are designed: splash, cloak, healing and summons.
- Exact stats live with the game data.
- All threats count equally.

## 5. One fight

**Who fights**
- Rows are every unit in the faction and every building that attacks.
- A transformed unit gets its own row.
- Summoned units fight as part of their summoner's row.

**Setup**
- The arena is open flat ground, 48 × 24 tiles, with no obstacles.
- Each side gets value **F = max(1200, 2 × the larger of the two D's)**.
- A side holds floor(F ÷ D) units at full health. If there's a remainder, it gets one more unit at that fraction of its health.
- Units start in a block, with the two blocks 20 tiles apart.
- Buildings stand at their side's start. Mobile units attack-move toward the other side's start.
- Both sides are run by the same battle AI as real matches, abilities included.
- Units with energy start with what they'd have when newly built.

**End and scoring**
- A fight ends when one side has nothing left, or after 60 seconds.
- A side's surviving value is Σ D × (health left ÷ max health) over its units, not counting summoned units.
- **Margin m = (your surviving value − the threat's surviving value) ÷ F**, from −1 to +1.
- If neither side can hurt the other, the fight times out with both sides whole and the margin is 0. A threat that can't hurt a unit is no threat to it.

**Repeats**
- Each pairing runs 8 times: 4 with your side on the left and 4 with it on the right.
- In each run, every unit's start is nudged up to 1 tile by a fixed seed.
- A cell is the average of the 8 runs.
- Because the seeds are fixed, an unchanged faction always gets the same scorecard.

## 6. Team points

- For each threat, the best answer is the highest margin in its column.
- **V** = the average of the best answers.
- **Points = round(50 × (V + 1))**, from 0 to 100.
- A faction can be locked in only if every unit is within its cap and its points are at or under the **budget**.
  - The budget is 65 to start.
  - Tune it so that a faction covering every threat can't have all its units at their caps.
- A unit's **worth** is its team's points minus what the team would score without it. A unit that is no column's best answer is worth 0.

## 7. The scorecard

Players can open it from the blueprint screen at any time. It shows:

- the grid: a row per unit, a column per threat, each cell's margin, and the best answer in each column highlighted;
- the team's points against the budget, each unit's worth and each unit's cap bar;
- a replay of one of a cell's fights, when you open that cell.

It recomputes in the background after every change and is marked out of date until it finishes. Lock-in waits for an up-to-date scorecard.

## Open

- What's inside a unit rectangle. This changes section 2.
- How abilities add to strength.
- Resources: how many there are, and how they combine into C.
- Research and upgrades: whether fights assume they're done, and what they cost.
- Pairs that only work together, like a healer behind a tank. These could become extra rows.
- The final reference library, and whether some threats should count more.
- The budget.
