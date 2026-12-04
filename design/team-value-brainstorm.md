# Team value: brainstorm

Ideas for calculating a team's point value, from the brainstorm of 2026-12-04. Henry's idea is marked; the rest are Claude's suggestions. Nothing here is decided until it moves to [`design.md`](design.md).

1. **Test games against a gauntlet** (Henry's idea). A team's value is its win rate against a fixed set of reference factions, played by the same bot that plays real matches.
   - For: it catches synergies and variety without anyone writing them down. It also measures the faction as the bot will really play it.
   - Against: it's slow, because 100 games pin a win rate only to about ±5%. A faction the bot can't use well looks cheap, and every bot upgrade reprices every team. The value also depends on which factions are in the gauntlet. If players place buildings and queue units themselves, they may get more out of a faction than the bot did when it was valued.
2. **A formula on a unit's stats, against how hard it is to build.** Price power from health, damage, range, speed and so on, and cap it by cost, build time and tech depth.
   - A useful rule from Lanchester's square law (ranged units all firing at once): two units of cost *c* fight like one unit of cost 2*c* only if the bigger one has four times the damage × health. So damage × health should grow with the square of the cost.
   - For: it's instant and easy to read.
   - Against: abilities and synergies are hard to price, and players find whatever the formula misses.
3. **A formula while you edit, test games to settle it.** The formula updates live as you drag rectangles. When you lock a faction in, test games run, and their number is the one that counts. Over time the formula could be refit to match the test results.
4. **Coverage, for variety.** Treat a faction as a menu of answers rather than an army.
   - Run small, equal-cost fights between each of your units and a set of reference units.
   - For each reference threat, take how well your best answer to it does, then average over the threats.
   - A unit that beats something none of your other units beat adds a lot of value. A near-duplicate adds little.
   - These fights are much faster than full games, but they miss economy, timing and combinations of units.
5. **A rising surcharge per unit or building type.** The second type costs a little, the fifth a lot more. It's crude, but anyone can understand it.
6. **Prices that correct themselves from results.** Once teams are playing each other, a team that wins more than its points predict gets repriced upward, like an Elo rating for designs.

## 2 while you edit, 4 when you lock in (Henry asked what this would look like)

- **While editing:** every unit rectangle shows a bar: its power (from its stats and abilities) against its cap (from how hard it is to build: cost, build time, supply, and how many wires deep it sits in the tech tree). Over the cap, the bar turns red and the faction can't be locked in.
- **On lock-in:** hidden equal-cost fights run between each of your units and each unit in a library of reference threats (swarm, armor, artillery, air, cloak and so on). A cell is how decisively your unit won, from −1 to +1. For each threat take your best answer, then average; that is the team's value against the budget.
- **Worked example:**

| | Swarm | Armor | Artillery | Air |
|---|---|---|---|---|
| Spearmen | +0.6 | −0.4 | −0.8 | −1.0 |
| Archers | −0.2 | −0.6 | −0.3 | +0.5 |
| Catapults | +0.8 | +0.4 | −0.9 | −1.0 |
| **Best answer** | **+0.8** | **+0.4** | **−0.3** | **+0.5** |

  Value: 0.35. Adding a griffin rider that scores +0.6 against artillery lifts that column and the value to 0.575. Adding a second spearman-like unit changes no column and adds nothing.
- **Speed:** a few hundred small fights in a headless simulation may well take under a second, so coverage might run on every edit and not only at lock-in. Unmeasured.
- **What it misses:** pairs that only work together (a healer behind a tank), economy and timing (a weak early game is invisible), and anything the reference library leaves out. Pairs could be added as extra rows.
