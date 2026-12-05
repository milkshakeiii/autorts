# Team value: rules (draft 3)

Claude's draft of exact rules for the approach Henry chose on 2026-12-04: a formula caps each unit while you edit, and a team has two scores: **raw strength**, from a goldfish army-building test, and **counterability**, from coverage fights against a reference library (Henry, 2026-12-04). The total comes from those two, and players can see the scores update as they build their team. Nothing here is decided until Henry reviews it. Every number is a first guess, to tune.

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

## 5. Raw strength (goldfish army-building)

Henry chose goldfishing for the base value (2026-12-04). The details below are Claude's draft.

- The bot plays the faction alone, with no enemy, from the normal start, using a fixed seed.
- It runs on maps with water and cliffs too (Henry, 2026-12-04), so naval units and climbers count. Claude's first draft has three goldfish maps: dry land, a coast with open water, and cliffs with ramps.
- It builds to put as much army strength on the field as it can (Henry, 2026-12-04: "otherwise you could game it by putting in something inefficient that you're not going to use in real play").
- The best build for minute 4 isn't the best for minute 12: a rush against an economy build. So the goldfish runs once per checkpoint, each run building for the most strength at its own checkpoint.
- Finding those builds takes a build-order planner. That belongs to the bot work, along with the general RTS player.
- **Army strength** at a moment is Σ s (section 2) over the faction's living combat units and attacking buildings. Workers and other buildings don't count.
  - Adding s is consistent with Lanchester: N identical units have N × s.
- The test reads army strength at three checkpoints: 4, 8 and 12 minutes of game time.
- A **reference faction**, fixed for each game version like the reference threats, is goldfished the same way. **Open:** what it is.
- **Raw strength = 100 × the average, over every goldfish map and checkpoint, of (your army strength ÷ the reference faction's army strength)**. 100 means "as strong as the reference".
- Economy, production speed, tech and supply prices, and how strong the units are for their difficulty all show up in this one number. Late units count only once they arrive.

## 6. Counterability (from fights)

Also called the counter-breadth adjustment.

Henry agreed (2026-12-04) that the difficulty of building a unit plays into its fight score. So the two sides of every fight are matched by difficulty D, not by resource cost alone.

**Step 1: one fight**
- One of your units fights one threat.
- Each side gets the same amount of difficulty, **F = max(1200, 2 × the larger of the two D's)**. For example, with D 100 Spearmen against D 150 Longbows, that's 12 Spearmen against 8 Longbows.
- A remainder becomes one extra unit at that fraction of its health.
- The fight happens on one of the test arenas (below). Each side starts at its own end, 20 tiles apart, with every unit on the nearest tile it can stand on.
- Buildings stand at their side's start. Mobile units attack-move toward the other side's start.
- Both sides are run by the same battle AI as real matches, abilities included. Units with mana start with what they'd have when newly built.
- A fight ends when one side has nothing left, or after 60 seconds.
- When the fight ends, each side's leftover is Σ D × (health left ÷ max health) over its units, not counting summoned units.
- **Score = (your leftover − their leftover) ÷ F**, from −1 to +1. Winning with half your side left scores +0.5. Losing while they keep a quarter scores −0.25.
- If neither side can hurt the other, the fight times out with both sides whole and scores 0. A threat that can't hurt a unit is no threat to it.

**The test arenas.** The fights happen on a mix of terrains (Henry, 2026-12-04). Claude's first draft has four arenas, each 48 × 24 tiles:
1. Open ground.
2. Lake: water fills the middle third, with land paths along the top and bottom edges.
3. Cliffs: high ground in the middle, reached by two ramps.
4. Mixed: a river with one ford, and a ridge of cliffs with one ramp.

If either side's unit can't stand anywhere on an arena (a swim-only unit on open ground), that pairing skips that arena.

**Step 2: a cell**
- Each pairing runs 8 times on each arena both sides can use: 4 with your side on the left and 4 with it on the right.
- In each run, every unit's start is nudged up to 1 tile by a fixed seed.
- The cell is the average of all those runs.
- Because the seeds are fixed, an unchanged faction always gets the same numbers.

**Step 3: the grid**
- One row per unit in your faction, and per building that attacks.
- A transformed unit gets its own row.
- Summoned units fight as part of their summoner's row.
- One column per threat.

**Step 4: your best answer to each threat.** In each column, only the highest cell counts. Your other units' results against that threat don't matter.

**Step 5: team value.** **V** is the average of the best answers, one per threat.

**Step 6: the score.** **Counterability = 100 × V**, from −100 to +100.
- It counts toward the total through **L**, its own lever, tuned separately (Henry, 2026-12-04). See section 7.
- The reference threats are a fixed set for each game version. How many there are doesn't set the size of the adjustment; L does.

**What this means while building**
- Making a unit stronger raises its fight scores. That raises counterability only in columns where it is your best answer. It may also raise raw strength, if the goldfish builds that unit.
- A unit that is nobody's best answer adds nothing to counterability.
- Leaving a threat unanswered keeps that column low, which leaves room in the budget for making other units stronger.

**A unit's worth to counterability** is 100 × (V − what V would be without it).

**Worked example** (four threats, to keep it short):

| | Swarm | Armor | Artillery | Air |
|---|---|---|---|---|
| Spearmen | +0.6 | −0.4 | −0.8 | −1.0 |
| Archers | −0.2 | −0.6 | −0.3 | +0.5 |
| Catapults | +0.8 | +0.4 | −0.9 | −1.0 |
| **Best answer** | **+0.8** | **+0.4** | **−0.3** | **+0.5** |

- V = (0.8 + 0.4 − 0.3 + 0.5) ÷ 4 = 0.35.
- Without the Catapults, the best answers would be +0.6, −0.4, −0.3 and +0.5. That's V = 0.10, so the Catapults are worth 25 counterability.
- Weakening the Catapults until they score +0.7 against Swarm and +0.3 against Armor brings V to 0.30.
- Weakening the Spearmen instead would change nothing, because they're nobody's best answer.

## 7. Total and the budget

- **Total = raw strength + L × counterability.** Henry said the total comes from the two scores "in an obvious way", and this sum is Claude's reading of that.
- A faction can be locked in only if its total is at or under the budget and every unit is within its cap.
- Both numbers are **Open**: L, and the budget.

## 8. The scorecard

Players can open it from the blueprint screen at any time. It shows:

- the grid: a row per unit, a column per threat, each cell's margin, and the best answer in each column highlighted;
- raw strength, counterability and the total against the budget;
- the goldfish: army strength over time against the reference faction's;
- each unit's worth to the adjustment, and its cap bar;
- a replay of one of a cell's fights, when you open that cell.

It recomputes in the background after every change, or when the player asks, and is marked out of date until it finishes. Lock-in waits for an up-to-date scorecard.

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

- The reference faction for the goldfish.
- The lever L.
- Whether deep-tech answers should count as much as answers in the opening set.

- Section 2's strength formula has to be redone for the unit stats in [`units.md`](units.md): three attack types and defenses, mana, regen, movement types and the ability options.
- How abilities add to strength. Henry (2026-12-05): every ability has a cooldown, and it counts toward the ability's point cost.
- Resources: how many there are, and how they combine into C.
- Research and upgrades: whether fights assume they're done, and what they cost.
- Pairs that only work together, like a healer behind a tank. These could become extra rows.
- The final reference library, and whether some threats should count more.
- The budget.
