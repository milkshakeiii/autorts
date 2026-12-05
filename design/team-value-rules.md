# Team value: rules (draft 2)

Claude's draft of exact rules for the approach Henry chose on 2026-12-04: a formula caps each unit while you edit, and coverage fights against a reference library give a counter-breadth adjustment. A team's value is a base value plus that adjustment (Henry, 2026-12-04). The base value isn't designed yet. Nothing here is decided until Henry reviews it. Every number is a first guess, to tune.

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

## 5. The counter-breadth adjustment (from fights)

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

**Step 6: the adjustment.** The **adjustment = L × V**.
- **L** is its own lever, tuned separately (Henry, 2026-12-04).
- The reference threats are a fixed set for each game version. How many there are doesn't set the size of the adjustment; L does.

**What this means while building**
- Making a unit stronger raises its scores. That raises the adjustment only in columns where it is your best answer.
- A unit that is nobody's best answer adds nothing to the adjustment.
- Leaving a threat unanswered keeps that column low, which leaves room in the budget for making other units stronger.

**A unit's worth to the adjustment** is L × (V − what V would be without it).

**Worked example** (four threats, to keep it short):

| | Swarm | Armor | Artillery | Air |
|---|---|---|---|---|
| Spearmen | +0.6 | −0.4 | −0.8 | −1.0 |
| Archers | −0.2 | −0.6 | −0.3 | +0.5 |
| Catapults | +0.8 | +0.4 | −0.9 | −1.0 |
| **Best answer** | **+0.8** | **+0.4** | **−0.3** | **+0.5** |

- V = (0.8 + 0.4 − 0.3 + 0.5) ÷ 4 = 0.35.
- Without the Catapults, the best answers would be +0.6, −0.4, −0.3 and +0.5. That's V = 0.10, so the Catapults are worth 0.25 × L.
- Weakening the Catapults until they score +0.7 against Swarm and +0.3 against Armor brings V to 0.30.
- Weakening the Spearmen instead would change nothing, because they're nobody's best answer.

## 6. Team value and the budget

- **Team value = base value + adjustment.**
- The base value covers units and buildings before the adjustment. **Open**: not designed yet.
- A faction can be locked in only if its team value is at or under the budget and every unit is within its cap.

## 7. The scorecard

Players can open it from the blueprint screen at any time. It shows:

- the grid: a row per unit, a column per threat, each cell's margin, and the best answer in each column highlighted;
- the team's value against the budget, split into base value and adjustment;
- each unit's worth to the adjustment, and its cap bar;
- a replay of one of a cell's fights, when you open that cell.

It recomputes in the background after every change and is marked out of date until it finishes. Lock-in waits for an up-to-date scorecard.

## Henry's review notes (2026-12-04)

1. "Wouldn't that mean the number of reference threats determines the magnitude of the adjustment?"
   - Yes. Each threat counts 1/N.
   - With 4 threats, a hole (best answer −1 instead of +0.5) costs about 19 points. With 8 threats it costs about 9, and with 16 about 5.
   - Splitting one kind of threat into variants also makes answers to that kind count more.
   - Henry: "we should just have our group of reference threats and whatever group of whatever size we have decided upon for any given game version, that doesn't change the magnitude of the counter-breadth adjustment, which is a separate lever." That's the lever L in section 5. Claude's idea of weighting threats by kind is dropped.
2. "It doesn't appear to account for the price of answers yet."
   - The price of each answering unit is in the fights, because sides are matched by difficulty. An answer twice as hard to build brings half as many units, so it only scores well if it's proportionally stronger.
   - What the fights don't see is the price of unlocking an answer at all: the prerequisite buildings and the time before the first one can be built. Tech depth's 1 + 0.15K multiplier is given back as strength by the cap, so a deep-tech answer at its cap scores the same as a first-tier one.
   - Henry: "okay, so it does partially account for that. that seems okay. although I agree it's a potential question whether deep tech answers should 'penalize' you just as much as having an answer to everything in your opening set does."

## Open

- The base team value, buildings included.
- The lever L.
- Whether deep-tech answers should count as much as answers in the opening set.

- What's inside a unit rectangle. This changes section 2.
- How abilities add to strength.
- Resources: how many there are, and how they combine into C.
- Research and upgrades: whether fights assume they're done, and what they cost.
- Pairs that only work together, like a healer behind a tank. These could become extra rows.
- The final reference library, and whether some threats should count more.
- The budget.
