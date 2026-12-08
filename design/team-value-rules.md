# Team value: rules (draft 4)

Claude's draft of the point rules Henry set out on 2026-12-06 (see [`design.md`](design.md)). Every unit, building and research gets a point cost. Its resource cost, supply, build time and tech depth bring that cost down, and a faction's team cost comes from its items' costs, the biggest first. Draft 3's cap, goldfish and counterability are parked (section 8).

Nothing here is decided until Henry reviews it. Every number is a lever, and each one is a first estimate (Henry: "let's start with an estimate and go from there"). They live in one place, [`data/points.toml`](../data/points.toml). The game prices factions with them (`crates/sim/src/points.rs`), and `cargo run -p autorts-tools -- points` prints the tables. The results for Terran and Zerg are in [`points/draft4-tables.md`](points/draft4-tables.md).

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
| h: effective HP (HP ÷ (1 − average defense)) | 0.77 | 0.48 |
| d: damage per second (poison included) | 0.57 | 0.52 |
| v: speed in tiles per second (a building counts as 1.5) | 0.87 | 0.55 |
| r: range in tiles, up to 9 | — | 0.64 |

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

- **Gathering speed** is resources a second: for carrying back, the amount ÷ (the time + a trip there and back over 3 tiles at the worker's speed); for depositing instantly, the rate. Several to a node counts × (1 + 0.2 × (1 − 1 ÷ the most per node)), and no limit × 1.2.

## 2. Discounts

**Points = raw points × resources × supply × build time × tech depth.** Each discount is 1 at its minimum and goes down from there. There's no floor (Henry: "Zero works").

| Discount | Minimum | Discount above the minimum |
|---|---|---|
| **Resources** | 1 resource per raw point. Abilities set the energy part, everything else the matter part. | (minimum ÷ actual total)¹ |
| **Supply** | 0.01 per raw point, at least 0.5. Units that give supply have none. | (minimum ÷ supply)^0.5 |
| **Build time** | 0.1 s per raw point, at least 3 s. A building's build time is its HP × 0.05 s, so for buildings this is a minimum HP (Henry, 2026-12-07). | (minimum ÷ time)^0.25 |
| **Tech depth** | — | 1 ÷ (1 + 0.15 × depth) |

- A cost below its minimum isn't allowed. The tables flag those cases in the data as it is now. On the army-building screen, costs snap up to their minimums (Henry, 2026-12-07); a paid transform's own cost rises by what its whole cost lacks.
- **Tech depth** counts the buildings needed before the unit can be made that a faction doesn't start with, along the cheapest way, plus any research that unlocks it (Henry: "if the unit is unlocked with a research, yes, that should count as tech depth").

**Worked example: the Marine.** Raw 50. It costs 50 matter, so the resource discount is 1. The supply minimum is 0.5, against its 1 supply: × 0.71. The time minimum is 5 s, against 15 s: × 0.76. It needs a Barracks, depth 1: × 0.87. **50 × 0.71 × 0.76 × 0.87 = 23 points.**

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
- Research that unlocks a unit (Lurker Aspect) has no points of its own. It counts in that unit's depth.
- Research that raises maximum mana counts through the spells it lets the unit cast more of (2026-12-07).

## 6. Team cost

Henry's rule: sort every unit, building and research by points, biggest first. **The first counts in full, the next × 2/3, then × 4/9, and so on.** 2/3 is a lever.

**What's in play at the start** adds to the team cost directly, not to its item's points (Henry, 2026-12-07: "it's not about the strength of that unit type, after all"): 0.1 points per resource it would cost to buy. The minimal kit's Base and four Workers add 64; Terran's and Zerg's starts add 60 each.

## 7. Terran and Zerg

Full tables: [`points/draft4-tables.md`](points/draft4-tables.md).

| | Team cost | Items | In play at the start | Biggest five |
|---|---|---|---|---|
| Terran | 430 | 370 | 60 | Battlecruiser 172, Wraith 131, Siege Tank 112, Goliath 90, Missile Turret 77 |
| Zerg | 371 | 311 | 60 | Sunken Colony 176, Ultralisk 95, Spore Colony 71, Guardian 60, Lurker 43 |

These are the factions as they are in `data/`, with costs under their minimums. Opened on the army-building screen, those costs rise to their minimums, and the numbers change again.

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

## Open

- Whether something has to price timing and production, from the Zergling rush (section 7.1). The parked goldfish is one way.
- Research and buildings pay their cost once but get the same resource discount as units, which may make them the cheapest place to put a team's strength (section 7.2). Henry (2026-12-06): "leave it and see whether it actually is exploitable."
- Size for buildings.
- Shared cooldowns between attacks, if that becomes a feature (Henry's example of something that shouldn't be a straight product).
- Every lever's value.
