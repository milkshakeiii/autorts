# Team value: rules (draft 5)

Claude's draft of the point rules Henry set out on 2026-12-06 (see [`design.md`](design.md)). Every unit, building and research gets a point cost. Its resource cost, supply, build time and tech depth bring that cost down, and a faction's team cost comes from its items' costs, the biggest first. Draft 3's cap, goldfish and counterability are parked (section 8).

Nothing here is decided until Henry reviews it. Every number is a lever, and each one is a first estimate (Henry: "let's start with an estimate and go from there"). They live in one place, [`data/points.toml`](../data/points.toml). The game prices factions with them (`crates/sim/src/points.rs`), and `cargo run -p autorts-tools -- points` prints the tables. Draft 4's tables for Terran and Zerg are in [`points/draft4-tables.md`](points/draft4-tables.md).

**Draft 5 (2026-12-12)** is draft 4 with seven changes, all Claude's, made after teams designed to break draft 4 did (Henry, 2026-12-11: "3. Break the team design balance rules, and then of course 4. Fix the team design balance rules"; and "You may make balance judgement calls yourself, just note them here"). Section 9 has what broke and how it was measured. Each change is marked "draft 5" where it sits:

1. **A gatherer has minimums of its own** (section 2): it costs, takes as long to make and takes as much supply as the minimal kit's worker, × how fast it gathers.
2. **A research costs what it adds to an army** (section 5), not what it adds to one unit.
3. **A free design starts with no more than the minimal kit does** (section 6).
4. **A worker's trip is measured over 5 tiles**, not 3 (section 1), from what workers bring in during matches.
5. **Uneven defenses count for more than their average**, by the geometric mean of the three, and no defense passes 90, research included (section 1).
6. **A unit's research is priced together**, not one at a time (section 5).
7. **Range counts all the way to 12 tiles**, and no attack reaches further (section 1).

What the first four have in common: draft 4 priced the economy and the clock as if they were stats, by adding points. A stat's points make a unit dearer in proportion, so they pay for themselves. Faster gathering, a cheaper worker, research and a bigger start don't work like that: each makes everything the team has come sooner, and a few points can't pay for that. The next two are about things that multiply: draft 4 added up what multiplies, and averaged what an enemy meets one at a time. The last is a number the formula stopped counting.

An eighth was written and taken out again the same day, on Henry's word: a team of walls and glass cannons isn't a break (section 9, Bulwark).

## 1. A unit's raw points

**Raw points = combat + abilities + roles.**

Combat is a product, because the lab found that a unit's stats multiply (Henry agreed: "product makes sense mostly"). Abilities and roles are added on top, because what a unit does outside a fight shouldn't grow with how well it fights (Henry: "maybe gathering ability shouldn't multiply with combat stuff").

### Combat

How it was measured:
- The pricing lab ([`crates/tools/examples/lab.rs`](../crates/tools/examples/lab.rs)) fights a test unit against five armies: bio, mech, Zergling-Hydralisk, Mutalisks and Ultralisks.
- Against each army, it finds how many of the test unit it takes to tie. The unit's value is the average, over the five, of 1 ÷ that number.
- Fights run on the practice field, with the same battle AI as real matches, for 45 seconds.
- 600 random unit designs went through the lab, and the formula below was fitted to them. It explains 91% of the spread (R² 0.91). A typical design is off by a factor of 1.37 either way.

**Combat = scale × e^c × EHP^h × DPS^d × speed^v × range^r × the multipliers below.**

| Part | Melee (range under 1) | Ranged |
|---|---|---|
| c | −9.41 | −7.51 |
| h: effective HP (HP × toughness, below) | 0.77 | 0.48 |
| d: damage per second (poison included) | 0.57 | 0.52 |
| v: speed in tiles per second, as counted below (a building counts as 1.5) | 0.87 | 0.55 |
| r: range in tiles, up to 12 | — | 0.64 |

- **Toughness** (draft 5) is 1 ÷ (1 − defense) against each kind of attack, and the three are joined by their geometric mean: multiplied together, and the cube root taken. Defenses that are alike count as they always did. Uneven ones count for more than their average and for less than the three taken one at a time:

  | Defenses (melee, ranged, special) | Draft 4: by the average defense | Now | One at a time (the first fix) |
  |---|---|---|---|
  | 30, 30, 30 | 1.43 times as tough | 1.43 | 1.43 |
  | 0, 50, 25 (every building) | 1.33 | 1.39 | 1.44 |
  | 25, 25, 0 | 1.20 | 1.21 | 1.22 |
  | 90, 90, 0 | 2.5 | 4.6 | 7 |

  - Why not the average defense: it made a hole in the defenses free. A Swordsman with defenses of 99, 99 and 0 counted as 3 times as tough and cost twice as much; it took a hundredth of the damage from everything but a special attack, and its team won 18 of 18 against three of the four teams it met (section 9).
  - Why not one at a time: Claude's first fix averaged the three toughnesses, which gave a hole nothing. Henry (2026-12-12): "I want to reward uneven defenses at least a little bit. I think we need some kind of middle ground because 0/50/25 should definitely cost less than 30/30/30." A hole is worth less than the defenses around it suggest because the enemy aims at it: the bots make the units whose attacks get through, and shoot what their hits hurt most.
  - The geometric mean was Claude's choice of middle ground, halfway between the two. Henry, asked whether it was the right amount of reward (2026-12-12): "Yes, keep it". The mean's power is a lever (`toughness_mean` in `data/points.toml`): −1 is draft 4's count, 1 is one at a time, 0 is the geometric mean.
  - **No defense is more than 90**, on the screen or after research (in the game too: research used to take defenses to 100, and a unit past harm). So nothing is ever out of an attack's reach altogether.
- **Range** (draft 5; Claude's estimate) counts up to 12 tiles, and **no attack reaches further than 12**, on the screen or after research. Twelve is the longest in Brood War's data here (the sieged Siege Tank's).
  - It counted up to 9, where the lab saw range level off, and the screen allowed 20. So reach past 9 was free: an Archer that shot 20 tiles cost what one that shot 9 did, and its team beat Legion and Raiders 12 times of 12 (section 9). In the lab's arena nothing can stay out of reach for long. On a map, whatever outranges the towers and the other side's guns shoots for nothing.
  - Past 9 it's priced by the same power as below 9, which is a guess: the lab didn't measure it.
- **Speed under 1 has diminishing returns** (2026-12-19), and standing still counts as 0.5: a speed v under 1 counts as 0.5 + 0.5 × v², so a crawl at the least speed, 0.25, counts as 0.53. Above 1 a speed counts as it is.
  - Before, a unit that couldn't move counted as 1.5, as the lab measured (a rifle that can't move fights about as well as one at 1.5), while a crawl counted as itself. So standing still cost more than crawling. Henry: "It makes sense for slowing to a crawl to give you points back though. The problem is really just that 0 should get you more points", then "we should just have diminishing returns below about 1".
  - The curve is Claude's choice: it meets the speed at 1 without a corner and levels off at 0. Both numbers are levers (`slow_below`, `still_speed`).
  - Asked whether the forms that stand still should keep the lab's 1.5, Henry: "bombard will get a fix of its own, we expect imbalances at this stage, what's more important is that we have a sensible foundation to build on. keeping everything below 1.5 the same doesn't make principled sense to me."
  - What it moved: no unit with an attack in the data is slower than 1.5, so only the forms that stand still. Their units are priced by their better form, and the sieged Siege Tank's is no longer it: 162 points to 77, the Lurker 43 to 9. Teams that pay the least, as the league's do, pay less to build them: Bombard's Culverin 151 matter and 2 supply (was 275 and 3), so Bombard comes to 294 (was 394); Shades' Lurk 86 and 26 (was 156 and 44), so Shades comes to 354 (was 393). Buildings keep 1.5.
- Ranged units come out close to √(HP × DPS), as Lanchester's square law predicts. Melee units come out closer to HP × DPS.
- **scale** is set so a Marine's combat is 50 points.

| Multiplier | Value | Where it comes from |
|---|---|---|
| Hits ground only | × 0.75 | the lab |
| Hits air only | × 0.27 | the lab; the panel has only one air army, so this is rough |
| Hits both | × 1.02 (0.75 + 0.27) | each target type uses its best attack |
| Flies | × 1.51 | the lab |
| Area damage | × e^(0.68 × effective radius) | the lab; effective radius is the full-damage radius plus half the falloff, × 1.0 for a circle, 1.15 for a cone, 1.3 for a line and 0.18 for a bounce |
| Minimum range | × 0.94 per tile | the lab |
| Special damage | × 0.88 | the lab |
| Slow or weaken on hit | × 1.15 each at a 30% slow for 3 s, or 10% weakening for 5 s up to 3 stacks; more or less with the percent, and with the square root of the duration and stacks | estimate |
| Size | × 0.98 per step above 1 | the lab: bigger is slightly worse |
| Sight | × 1.05 per tile above 7 | the lab sees 1.03 in a fight; scouting added as an estimate |
| Health regeneration | × 1.04 per HP per second | the lab sees fights only; estimate |
| Two free forms (siege mode, burrowed Lurker) | the better form, × 1.15 | estimate |
| Climbing; swimming as well as walking | × 1.1 each | estimate (2026-12-07) |
| Swimming only (kept to the water) | × 0.85 | estimate (2026-12-07) |
| Lifetime | × lifetime ÷ 60 s, at most 1 | estimate (2026-12-07): it fights at most that long |

### Abilities (added)

| Ability | Points | Where it comes from |
|---|---|---|
| Heal | 50 | a Medic with 4 to 8 Marines was worth 0.9 to 1.2 Marines |
| Defensive matrix | 60 | a Science Vessel with only this was worth 1.45 Marines |
| Slow cloud | 60 | a Queen with Hydralisks was worth about a Hydralisk |
| Poison cloud | 50 | a Defiler was worth a Hydralisk, or 2.7 Zerglings |
| Spell attack | 28 | on a Marine: × 1.56 |
| Deathtouch | 21 | on a Marine: × 1.42 |
| Lockdown | 15 | on a Marine: × 1.30 |
| Detection | 25 | estimate |
| EMP | 10 | estimate; no gain seen, as little in the panel has energy |
| Stim | 10 | estimate; on a Marine without healing, × 0.90 |
| Invisibility (Cloak, Burrow) | 25% of combat, + 5 | estimate; no gain seen in the lab, which has detection |
| Blink | 12 | measured on the cards' creatures (2026-12-21), for 4 tiles |
| Mana burn | 7 | the same; 0.13 of a unit's worth against an army that all has mana, nothing against one with none, so it's between |
| Enhanced attack (paid or free, lifelink) | what its extra damage, effects and costs do to the unit's own combat points | measured the same way |
| Buff (itself, an ally, an area, an aura) | what each number it raises does to a typical unit's combat points × how many it reaches × the share of a fight it's on | measured the same way; range is a guess, as the lab saw no gain |

- Spells were worth two to three times more on a caster behind fighters than on a fighter.
- **An ability's numbers count** (estimates, 2026-12-07). The points above are for the version they were measured on, Brood War's (as in `data/`, listed in `data/points.toml`). Any other version counts × its power ÷ that version's power. Power is:
  - what one cast does: damage, healing, shielding, seconds of lockdown, how much a slow slows × how long;
  - × casts in a 60-second fight, from its mana cost and the unit's mana (half way between starting and most, plus regeneration over the fight) or its cooldown;
  - × range^0.3, and × radius^1.5 for an area;
  - × 1.3 for poison that can kill, or deathtouch that hits ground and air; × (1 + 0.25 per unit deathtouch summons).
  - Invisibility counts its share of the time; stim counts how much it speeds up, the share of the time it's on, and the share of the unit's health it costs.
  - So mana (starting, most and regeneration) counts through the spells, and research that raises maximum mana counts through them too.
- A paid transform (Hydralisk → Lurker, Mutalisk → Guardian) makes a unit priced on its own. Its cost and build time include the unit it comes from.

### Roles (added; estimates)

| Role | Points |
|---|---|
| Gathering | 20 per resource, × its speed ÷ the minimal kit worker's (2026-12-07) |
| Building | 10 if the worker stays, 15 if it leaves, 5 if it's used up (2026-12-07) |
| Supply given | 4 per supply |

- **Gathering speed** is resources a second: for carrying back, the amount ÷ (the time + a trip there and back over 5 tiles at the worker's speed); for depositing instantly, the rate. Several to a node counts × (1 + 0.2 × (1 − 1 ÷ the most per node)), and no limit × 1.2.
  - *Draft 5:* 5 tiles, from 3. In matches a worker that carries 8 after 3 seconds brought in about 1.0 a second (0.83 while its base was crowded), and one that deposits 1.4 a second on the spot about 1.1. Over 3 tiles the first counted as 1.6 a second, and the second as slower than it.
  - The minimal kit's worker gathers 1.26 matter a second by this measure, and that's the speed every other worker's is divided by.

## 2. Discounts

**Points = raw points × resources × supply × build time × tech depth.** Each discount is 1 at its minimum and goes down from there. There's no floor (Henry: "Zero works").

| Discount | Minimum | Discount above the minimum |
|---|---|---|
| **Resources** | 0.8 resources per raw point (1 until 2026-12-20: below). Abilities set the energy part, everything else the matter part. | (minimum ÷ actual total)¹ |
| **Supply** | 0.01 per raw point, at least 0.5. Units that give supply have none. | (minimum ÷ supply)^0.5 |
| **Build time** | 0.1 s per raw point, at least 3 s. A building's build time is its HP × 0.05 s, so for buildings this is a minimum HP (Henry, 2026-12-07). | (minimum ÷ time)^0.25 |
| **Tech depth** | — | 1 ÷ (1 + 0.15 × depth) |

- A cost below its minimum isn't allowed. The tables flag those cases in the data as it is now. On the army-building screen, costs snap up to their minimums (Henry, 2026-12-07); a paid transform's own cost rises by what its whole cost lacks.
- **A card deck's units have lower minimums the deeper they are** (2026-12-21): cost and build time × 1.15 ÷ (1 + 0.15 × depth), from the second building on (`deeper`, 0 for every other team). It isn't for teams that choose their own buildings, which could string cheap ones to be deep (`design/cards.md`, "The rares").
- **A gatherer's minimums** (draft 5; Claude's estimate). A unit that gathers costs at least what the minimal kit's worker does, **60 matter, 12 seconds and 1 supply, × its gathering speed ÷ that worker's**, for whichever resource it gathers fastest. These are used wherever they're more than the minimums from its points.
  - The kit's own worker sits exactly on them, so it's the cheapest worker there can be for its speed.
  - The supply is in whole half-steps, rounded down: a worker a tenth quicker costs a tenth more and takes a tenth longer, and still takes 1 supply.
  - Sharing a node counts in the speed, so a worker that can share costs up to a fifth more.
  - At its minimums a gatherer isn't discounted for them, like anything else.
  - Why: a worker pays for itself. Under draft 4 a worker that gathered only matter and built four things came to 37 points, so it cost 37 matter and 3.7 seconds, against 70 and 7 for a worker with more to it. Its team's economy doubled in half the time, and beat teams with half as many points again (section 9).
- **Tech depth** counts the buildings needed before the unit can be made that a faction doesn't start with, along the cheapest way, plus any research that unlocks it (Henry: "if the unit is unlocked with a research, yes, that should count as tech depth").

**Worked example: the Marine.** Raw 50. Its minimum is 40 matter, and it costs 50: × 0.8. The supply minimum is 0.5, against its 1 supply: × 0.71. The time minimum is 5 s, against 15 s: × 0.76. It needs a Barracks, depth 1: × 0.87. **50 × 0.8 × 0.71 × 0.76 × 0.87 = 19 points.**

*The minimum came down by a fifth on 2026-12-20*, from 1 resource a raw point to 0.8, so that a card can cost less than every other card (`design/cards.md`, "The algorithm", 5). Henry, told that it makes every team and template in `data/` a fifth cheaper too, with workers and gathering as they are: "Lower it everywhere". Until then the Marine cost exactly its minimum and came to 23 points; the generated teams and templates are priced at the new minimum, and a hand-made faction's prices (Terran's, Zerg's) are as they were and count for a fifth less. The starting limit below came down with it, and a research's minimum (1 resource a point) is 0.8 too. What it did to the league (`tools league --bots v4 --dir data/teams`, 544 matches): every team's share moved within chance (the most, Titans from 59% to 65% and Gleaners from 23% to 18%); stalled matches 22 to 18; matches about half a minute shorter; a minute's gathering 8% lower, the armies being cheaper and fighting sooner (*Claude's read*); starts and players even, as before. All 114 whole matches beside their images are still their images'.

## 3. How many special abilities

Henry's "1-3-5-anynumber":

| Depth | Special abilities allowed |
|---|---|
| 0 | 1 |
| 1 | 3 |
| 2 | 5 |
| 3 or more | any number |

- Basic attacks and gathering don't count (Henry). Claude's reading: building doesn't count either.
- A transform counts.
- Nothing in Terran or Zerg is over the limit now.

## 4. Buildings

Buildings are priced the same way, with these roles (estimates):

| Role | Points |
|---|---|
| Attacking | the combat formula, with the building's defenses and a speed of 1.5 |
| Detection | 25 |
| Health | 0.02 per HP |
| Supply given | 4 per supply |
| Production | 20 per production slot |
| Resource drop-off | 15 per resource |
| Built on a resource node | 15 × collection speed |
| Regeneration (a building without an attack) | 1.2 per HP a second (2026-12-07) |
| Kept to the coast, or the water | × 0.9, or × 0.8, on all of it (2026-12-07) |

- A building's build time is its HP × 0.05 s, as in the rules now, so its build-time minimum is a minimum HP (Henry, 2026-12-07: "simpler to the same effect"). More HP makes an attacking building fight better, which raises its points and so its minimum HP again; the Sunken Colony settles at 697 HP, from 300.
- Whether being smaller or bigger should cost points is open (Henry: "Maybe smaller is better?"). Draft 4 doesn't price size for buildings.
- **Upgrades** (Claude's estimate, 2026-12-07, for Henry's review): a building upgraded from another counts for what it adds to that one, part by part (combat, roles, abilities), never below 0, since it takes that one's place. A Keep that only adds 375 HP to its Base is worth what 375 HP is. Its tech depth is one more than the building it comes from. The upgrade costs what the new building costs and takes its build time, so its minimum cost and HP work as for any building. Production counts if it trains anything, its own or what it keeps.

## 5. Research

- **Raw points** are what it adds to the units it improves: for each unit, its raw points with the research (all levels) minus without, added up.
- Its cost, research time and tech depth bring it down like a unit's. Its depth is its building's depth + 1.
- **Its minimum cost** (draft 5; Claude's estimate) is **1 resource for each raw point it adds to 2,000 resources' worth of the unit it helps most**: 2,000 × what it adds to that unit ÷ what that unit costs. Its minimum time is the build-time minimum for that many points (0.1 s each). All its levels together are held to it. Where the minimum from its own points has an energy part, the two parts grow in the same proportion.
  - So a research is worth buying once the army it improves is worth more than about 2,000, and not before. Brood War's first weapons level costs 200 for what's about 8% more: that breaks even at 2,500.
  - A research that doubles a melee unit's damage, and is the only research on it, costs 961 matter and takes 96 seconds. Under draft 4, on a 29-matter unit, it cost 14 and took 3.
  - The points it adds to the team are still what it adds to one of each unit.
- **A unit's research is priced together** (draft 5; Claude's estimate). What all of a unit's research adds to it together is shared among the researches in proportion to what each adds alone, and none counts for less than it adds alone. That's each one's raw points, and so its minimum cost.
  - Why: research on one unit multiplies. A research that doubles its damage and one that doubles its toughness make it four times the unit, and each alone only twice. Two that raise the same defense do more than multiply: 30 and then 30 more is 2.5 times as tough, where each alone is 1.43.
  - Four researches that each added 25 to every defense cost 629 matter apiece, priced one at a time, and between them made an army nothing could hurt. Priced together (and stopping at 90) they're 2,007 apiece.
  - A research that's the only one on its unit is priced as before.
- Research that unlocks a unit (Lurker Aspect) has no points of its own. It counts in that unit's depth.
- Research that raises maximum mana counts through the spells it lets the unit cast more of (2026-12-07).

## 6. Team cost

Henry's rule: sort every unit, building and research by points, biggest first. **The first counts in full, the next × 2/3, then × 4/9, and so on.** 2/3 is a lever.

**What's in play at the start** adds to the team cost directly, not to its item's points (Henry, 2026-12-07: "it's not about the strength of that unit type, after all"): 0.1 points per resource it would cost to buy. The minimal kit's Base and four Workers add 64; Terran's and Zerg's starts add 60 each.

**How much may start in play** (draft 5; Claude's estimate). A free design starts with no more than the minimal kit does:
- **Gatherers:** their gathering speeds, each ÷ the kit worker's, add up to no more than **4.4**. The kit starts with four workers; the rest is room for a slightly quicker worker, and not for a fifth. Two workers that each gather like two are four.
- **Everything else:** no more than **120 resources' worth**, each thing counted at its minimum cost. The kit's Base comes to 96; that leaves room for a sturdier main building, and not for a second building. (150 and 120 until the minimum came down by a fifth, 2026-12-20.)
- A template fixes how many of each start in play, so teams made from one aren't held to this.
- Why a limit and not a price: one more worker at the start won 23 matches of 24, and nothing a team could give up for it was worth that (section 9). At a tenth of a point a resource, six more workers cost 36 points.
- The test factions, Brood War's Terran and Zerg as they are in `data/test_factions/`, are over the first limit: their workers gather energy about a third faster than the kit's (5.5 and 5.3 plain workers' worth). Zerg is over the second too, with its Overlord (176). They aren't templates' teams, so opened in Free design they show it.

## 7. The test factions, Terran and Zerg

Full tables: [`points/draft4-tables.md`](points/draft4-tables.md).

| | Team cost | Items | In play at the start | Biggest five |
|---|---|---|---|---|
| Terran | 430 | 370 | 60 | Battlecruiser 172, Wraith 131, Siege Tank 112, Goliath 90, Missile Turret 77 |
| Zerg | 371 | 311 | 60 | Sunken Colony 176, Ultralisk 95, Spore Colony 71, Guardian 60, Lurker 43 |

These are the factions as they are in `data/test_factions/`, with costs under their minimums. Opened on the army-building screen, those costs rise to their minimums, and the numbers change again.

*Draft 5:* the table above is draft 4's, as first priced. Now (with each unit's circle from its sprite, 2026-12-11, and draft 5) Terran is 451 (391 + 60) and Zerg 431 (371 + 60) as they are in `data/test_factions/`, and 434 and 528 with every cost at its minimum. What moved them: the sieged Siege Tank's 12 tiles of range count now (107 points to 162); Zerg's carapace and the Ultralisk's plating and speed are priced together (the Ultralisk reaches defenses of 80); and their research is under its new minimum almost everywhere (Charon Boosters 200 against 757, Metabolic Boost 200 against 828), and research at its minimum isn't discounted for its cost any more. Brood War sells a unit's own speed or range for about a quarter of what draft 5 asks, and its three-level weapons and armor for more than draft 5 asks.

**What the numbers show** (the first draft's; the estimates of 2026-12-07 changed little but the SCV, which now gathers energy faster than the reference worker and is worth 68, from 45):

1. **Per-item points don't see the Zergling rush.** A Zergling is worth 6 points. It fights worse than its cost in the lab, and the formula already rates it 1.32× too high. The rush wins on timing and production, which no single item's points capture.
2. **Buildings and research come out near zero.** Their one-time costs are far above the 1-per-point minimum, so the resource discount takes most of their points. Research is priced on one of each unit it improves, but it pays off on every one of them. No research gets more than 13 points (Ship Plating). Buildings that don't attack get under 10, apart from the starting Command Center (23) and Hatchery (31).
3. **Ten units, and the Sunken Colony, cost less matter than their minimum:** the SCV, Drone, Firebat, Ghost, Vulture, Siege Tank, Goliath, Hydralisk, Mutalisk and Guardian. The Ghost, Siege Tank, Wraith and Guardian are also under their supply minimum. Some of that is the formula's error (next point).
4. **The formula misses some units.** Against the lab, relative to the Marine, it rates the Valkyrie 1.97×, Siege Tank 1.60×, Devourer 1.55× and Firebat 0.67×. With only one air army in the panel, air-only units are the least certain.
5. **Detectors have no energy cost.** The Missile Turret, Spore Colony and Overlord detect, and abilities set the minimum energy cost, so as drafted each needs 25 energy.
6. **Casters' energy is below their minimum:** the Medic's 20 against 50, the Queen's 50 against 60, and the Ghost's 25 against 27.

## 8. Parked

Henry (2026-12-06): "we might be able to do away with the economy goldfish thing entirely. let's leave it as an open question. heck, we might even be able to do away with counterability."

- Draft 3 had the cap, the goldfish (raw strength), the reference threats and counterability. That text is in this file's history, before the draft-4 commit.
- If the goldfish comes back, raw strength could be counted in points before discounts (Henry: "before I guess, yeah").

## 9. What broke draft 4 (2026-12-12)

Nine teams were designed under draft 4 at 400 points (`data/teams/`), and then more were made to break it. Matches are bot v4 against itself on the demo map, 20 minutes at most, each pair of teams playing both starts. "Won 6 of 6" is against one other team.

| Team | The idea | Points when tried | What it did | Draft 5 |
|---|---|---|---|---|
| **Reapers** | Legion without its tower, with a worker that carries three times as much. Gathering was 20 points for each multiple of the plain worker's speed. | 391 | Won 24 of 24 against Legion, Gleaners, Raiders and Tide. It gathered 2,358 a minute with 35 workers; Legion 1,286 with 36. | The worker costs, takes and counts for three. As it is now it carries twice as much and starts with two. |
| **Gleaners** | Legion with a worker that takes matter straight from the node, twelve to a node. Sharing was a fifth more gathering points at most. | 400 | Won 16 of 24: Legion 6 of 6, Raiders 6 of 6, Tide 4 of 6; lost all 6 to Reapers. | Sharing counts in what the worker costs and how long it takes. |
| **Footmen** | A worker, a Swordsman, an Archer and a tower. Its worker gathers only matter and builds four things, so it came to 37 points: 37 matter and 3.7 s, against 70 and 7 s for Legion's. | 252 | Beat Legion 6 of 6 and Raiders 6 of 6 with the same Swordsman Legion has. It had 31 workers after two minutes; Legion 15. | No worker is cheaper or quicker to make than the kit's. It wins about half its matches. |
| **Zealots** | Footmen with ten researches on its two fighters, 7 to 28 matter each. A research cost its points once, like one unit. | 253 | Won 42 of 42 against Legion, Footmen, Raiders, Tide and Shades, in 4 to 5 minutes. | A research costs what it adds to an army: 333 to 961 matter each. |
| **Settlers** | Legion without its tower, starting with ten workers. What starts in play cost a tenth of a point a resource: six more workers, 36 points. | 394 (with draft 5's worker) | Won 18 of 18 against Legion, Raiders and Zealots, in 5.6 minutes on average. | Not allowed. It's in `data/teams/broken/`, and a test checks that it stays caught. |
| (Footmen with a fifth worker) | The same, one worker. | 267 (with draft 5's worker) | Won 23 of 24 against Legion, Footmen, Raiders and Tide; 6 of 6 against Footmen itself. | Not allowed. |
| **Phalanx** | Footmen whose Swordsman has defenses of 99 against melee and ranged attacks and none against special ones. Health counted by the average of the three: three times as tough, for twice the cost. | 264 (with draft 5's worker) | Won 18 of 18 against Legion, Raiders and Covenant. Lost to Bombard (none of 6, 2 stalled), whose shells are special. | Uneven defenses count for more than their average (the geometric mean of the three), and no defense passes 90. At 90, 90 and 0 the Swordsman costs 82 matter against the plain one's 29. The team beats the teams with no special attack (17 of 18 against Legion, Raiders and Footmen) and loses to the ones with one (1 of 12 against Covenant and Bombard, 1 stalled): Covenant turns to its Warlock, the one unit it has whose attack is special. Counted one at a time, the first fix, the Swordsman cost four times the plain one and the team won 2 of 30. |
| **Longbows** | Footmen whose Archer shoots 20 tiles. The formula counted range up to 9. | 281 (with draft 5's worker) | Won 12 of 12 against Legion and Raiders, and lost to Covenant and Bombard (none of 12, 1 stalled). | Range counts up to 12 tiles and no attack reaches further. At 12 the Archer costs 107 matter, against 45 at five and a half. |
| **Bulwark** | Footmen whose two fighters are a Wall (1,500 health, half a point of damage a second) and a Glass (10 health, 120 damage a second). The formula multiplies health and damage, and the lab fights a unit on its own. | 289 | Won 6 of 6 against Footmen and 6 of 6 against Covenant, 4 of 6 against Legion, 3 of 6 against Raiders; lost to Bombard (none of 6, 2 stalled), whose shells land on the Glass. | **Left as it is.** Henry (2026-12-12): "wall-and-glass-cannon is a legitimate strategy. I don't think we want to balance it away. What we would hope instead is that more legitimate strategies and counters emerge that compete with it." Claude had written a rule for it (health and damage counted in proportion: a unit's health as at least 1.5 seconds of its own damage, its damage a second as at least a fiftieth of its health), which took the team to 688 points; with the rule, the widest Wall and Glass still allowed lost to Footmen 2 to 4. The rule is out again. |
| **Ironclads** | Footmen, and four researches that each add 25 to every defense: 629 matter apiece, priced one at a time, and defenses of 100 between them. | 263 (with draft 5's worker) | In the game a unit with all four took no damage from anything. Bot v4 doesn't wait for all four, so with it the team won only 10 of 24. | A unit's research is priced together (2,007 apiece), and stops at 90. |

What it showed:

1. **Henry's open question about research is answered: it was exploitable**, and it was the strongest of the first five.
2. **The basic team cost was missing economy levers** (Henry, 2026-12-06: "start with the basic team cost and see if we think it's missing any fundamental balance levers"). The first five all went through the economy or the clock, and none needed a mispriced fighter. Two more came from defenses: adding up what multiplies, and averaging what an enemy meets one kind at a time. One came from a number the formula stopped counting.
3. **Points don't buy strength, they buy breadth.** Everything costs a resource a raw point at its minimum, so a 250-point team's units are as good for their cost as a 400-point team's. Footmen at 261 points wins about half its matches under draft 5 against teams at 390 to 400. What the other 140 points buy (fliers, things that hit fliers, detection, hiding) only counts against an enemy that makes use of the lack, and the bots mostly don't yet. The tower that is Footmen's and Legion's second-biggest item is never built by them.
4. **Matches snowball**, so a small head start decides them: one worker in five at the start was worth 23 of 24. Anything that buys time has to be equal, or priced far above what points are worth.
5. **Not everything that wins is a break.** Henry (2026-12-12), on Bulwark: "the bot should always take advantage of everything it can to win. when that leads to truly degenerate strategies, that's when we know there's a real balance issue. but when it just leads to strategies and counters, we're happy." By that test the economy teams were breaks: nothing in the league answered them, and they won by being ahead on the clock. Ironclads was one too: its army couldn't be hurt. Phalanx and Longbows are less clear, since each lost every match to Bombard (see "Still open").

### The league under draft 5

Bot v4 on both sides, 17 teams, 8 matches a pairing (128 a team, so chance alone moves a score about 4 points), 20 minutes at most. The full table is in FIRST_PLAYABLE.md. It was played with uneven defenses counted one at a time. The count that replaced it moves no team in the league by more than 4 of its 400 points.

| Bombard | Covenant | Longbows | Raiders | Skyfleet | Tide | Titans | Shades | Footmen | Zealots | Legion | Ironclads | Gleaners | Reapers | Swarm | Zerg | Terran |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 93% | 84% | 73% | 72% | 70% | 63% | 57% | 55% | 54% | 54% | 53% | 50% | 35% | 15% | 12% | 10% | 1% |

- **There are strategies and counters in it.** Covenant beat Longbows 8-0, Longbows beat Raiders 8-0, and Raiders beat Covenant 7-1. Skyfleet, all fliers, won every match against eight teams and lost every match to Raiders and Longbows.
- **Bombard is on top of all of it**: 8-0 against twelve teams, 7-1 against Raiders, 7-0-1 against Tide. Skyfleet stalled it 8 times of 8 (Bombard can't bring fliers down fast enough, and Skyfleet can't break it), and Titans split with it 2-2-4.
- **The teams made to break draft 4 are ordinary now**, or worse: Footmen and Zealots 54%, Ironclads 50%, Gleaners 35%, Reapers 15%. Longbows, at the 12 tiles still allowed, is 73%.
- **Terran and Zerg are at the bottom.** They pay Brood War's prices, which are above the minimums nearly everywhere, against teams that pay the minimum for everything.

Still open after draft 5:

- **Changes 5 and 7 price strategies that had a counter in the league** (Phalanx and Longbows each lost every match to Bombard), where changes 1 to 4 and 6 are about the economy, the clock and a unit nothing can hurt. Henry has been through change 5 and it's where he asked for it (section 1). Change 7 charges for a number that used to be free, and Longbows still does well at its price.
- **Is Bombard degenerate, or the best of nine teams designed blind?** Tried on it, in side leagues of 6 matches a pairing: ordinary ranges (6 and 7 tiles) and no Bastion each left it over 90% against Legion, Raiders, Covenant and Tide. Without its area damage it won 75% against those four and lost to Covenant 1-5. Without area damage and with ranged attacks in place of special ones, 54%. That last version costs 313 points. So what wins is special damage that hits an area, behind cheap pikes, at any range. Something does beat it: the version without area damage, whose guns are cheaper (the Mortar about half), won 8 of 12 against it over two side leagues and lost 3. No designed team has tried to.
- **Special damage costs less than ranged (× 0.88, from the lab) and does more.** Buildings take 75% of it against 50% of ranged, and most designed units have no defense against it. The lab's random designs had every defense equally often.
- **Reapers and Swarm don't get going**, and it isn't known why: Reapers' doubled worker reaches 12 workers and 570 a minute where most teams reach 45 and 1,500, and Swarm is held up for supply 51 seconds a match. Either draft 5's price for a faster gatherer is too high, or bot v4 plays those two badly.

- **Research still adds almost nothing to the team cost.** Zealots' ten researches come to 3 points between them, at the far end of the list. Whether a team with a lot of research is too strong late in a long match is in the league results (FIRST_PLAYABLE.md), and the cost lever (2,000) is the first thing to move.
- **Production and room.** A main building's production slot is 20 points and a supply building costs about 5 matter a supply, so neither holds an economy back for long. Nothing here broke through them, but nothing priced them either.
- **The cheapest team.** A team that leaves points unspent loses nothing by it. Whether the budget should be a floor as well as a ceiling, or breadth should be asked for some other way, is Henry's.
- **The combat formula** is off by a factor of 1.37 either way on a typical design (section 1). A design out at the edge of that is an exploit of its own, and none was looked for here.

## Open

- Whether something has to price timing and production, from the Zergling rush (section 7.1). The parked goldfish is one way. *Draft 5 prices the three ways through that were found (section 9), each on its own; it doesn't measure a team's economy as a whole, as the goldfish would.*
- Research and buildings pay their cost once but get the same resource discount as units, which may make them the cheapest place to put a team's strength (section 7.2). Henry (2026-12-06): "leave it and see whether it actually is exploitable." *It was, for research (section 9); draft 5 gives research a minimum of its own (section 5). Buildings are as they were.*
- Size for buildings.
- Shared cooldowns between attacks, if that becomes a feature (Henry's example of something that shouldn't be a straight product).
- Every lever's value.
