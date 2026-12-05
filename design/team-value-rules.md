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

## 5. How fights become the team's points

Henry agreed (2026-12-04) that the difficulty of building a unit plays into its fight score. So the two sides of every fight are matched by difficulty D, not by resource cost alone.

**Step 1: one fight**
- One of your units fights one threat.
- Each side gets the same amount of difficulty, **F = max(1200, 2 × the larger of the two D's)**. For example, with D 100 Spearmen against D 150 Longbows, that's 12 Spearmen against 8 Longbows.
- A remainder becomes one extra unit at that fraction of its health.
- When the fight ends, each side's leftover is Σ D × (health left ÷ max health) over its units, not counting summoned units.
- **Score = (your leftover − their leftover) ÷ F**, from −1 to +1. Winning with half your side left scores +0.5. Losing while they keep a quarter scores −0.25.
- If neither side can hurt the other, the fight times out with both sides whole and scores 0. A threat that can't hurt a unit is no threat to it.

**Step 2: a cell**
- Each pairing runs 8 times: 4 with your side on the left and 4 with it on the right.
- In each run, every unit's start is nudged up to 1 tile by a fixed seed.
- The cell is the average of the 8 runs.
- Because the seeds are fixed, an unchanged faction always gets the same numbers.

**Step 3: the grid**
- One row per unit in your faction, and per building that attacks.
- A transformed unit gets its own row.
- Summoned units fight as part of their summoner's row.
- One column per threat.

**Step 4: your best answer to each threat.** In each column, only the highest cell counts. Your other units' results against that threat don't matter.

**Step 5: team value.** **V** is the average of the best answers, one per threat.

**Step 6: points.** **Points = round(50 × (V + 1))**, from 0 to 100:
- 50 means your best answers break even on average;
- 100 means you beat every threat cleanly;
- 0 means you have no answer to anything.

**Step 7: the budget**
- A faction can be locked in only if its points are at or under the budget and every unit is within its cap.
- The budget is 65 to start. Tune it so that a faction covering every threat can't have all its units at their caps.

**What this means while building**
- Making a unit stronger raises its scores. That raises your points only in columns where it is your best answer.
- A unit that is nobody's best answer costs no points.
- Leaving a threat unanswered keeps that column low, which leaves points for making other units stronger.

**A unit's worth** is the team's points minus what the team would score without it.

**Worked example** (four threats, to keep it short):

| | Swarm | Armor | Artillery | Air |
|---|---|---|---|---|
| Spearmen | +0.6 | −0.4 | −0.8 | −1.0 |
| Archers | −0.2 | −0.6 | −0.3 | +0.5 |
| Catapults | +0.8 | +0.4 | −0.9 | −1.0 |
| **Best answer** | **+0.8** | **+0.4** | **−0.3** | **+0.5** |

- V = (0.8 + 0.4 − 0.3 + 0.5) ÷ 4 = 0.35, so the team scores 68 points, 3 over a budget of 65.
- Without the Catapults, the best answers would be +0.6, −0.4, −0.3 and +0.5. That's V = 0.1 and 55 points, so the Catapults are worth 13.
- To get under budget, weaken the Catapults until they score +0.7 against Swarm and +0.3 against Armor. Then V = 0.30 and the team scores exactly 65.
- Weakening the Spearmen instead would save almost nothing, because they're nobody's best answer.

## 6. The scorecard

Players can open it from the blueprint screen at any time. It shows:

- the grid: a row per unit, a column per threat, each cell's margin, and the best answer in each column highlighted;
- the team's points against the budget, each unit's worth and each unit's cap bar;
- a replay of one of a cell's fights, when you open that cell.

It recomputes in the background after every change and is marked out of date until it finishes. Lock-in waits for an up-to-date scorecard.

## Henry's review notes (2026-12-04)

1. "Wouldn't that mean the number of reference threats determines the magnitude of the adjustment?"
   - Yes. Each threat counts 1/N.
   - With 4 threats, a hole (best answer −1 instead of +0.5) costs about 19 points. With 8 threats it costs about 9, and with 16 about 5.
   - Splitting one kind of threat into variants also makes answers to that kind count more.
   - *Claude's proposed fix, not decided:* group the threats into kinds (melee ground, ranged ground, air, static defense, and later casters, cloak and so on). Each kind gets a fixed weight, and the weights add up to 1. Threats within a kind share their kind's weight. V becomes the weighted sum of best answers, so a hole in a whole kind always costs the same, however many threats exist.
2. "It doesn't appear to account for the price of answers yet."
   - The price of each answering unit is in the fights, because sides are matched by difficulty. An answer twice as hard to build brings half as many units, so it only scores well if it's proportionally stronger.
   - What the fights don't see is the price of unlocking an answer at all: the prerequisite buildings and the time before the first one can be built. Tech depth's 1 + 0.15K multiplier is given back as strength by the cap, so a deep-tech answer at its cap scores the same as a first-tier one.
   - Asked Henry which price he means.

## Open

- What's inside a unit rectangle. This changes section 2.
- How abilities add to strength.
- Resources: how many there are, and how they combine into C.
- Research and upgrades: whether fights assume they're done, and what they cost.
- Pairs that only work together, like a healer behind a tank. These could become extra rows.
- The final reference library, and whether some threats should count more.
- The budget.
