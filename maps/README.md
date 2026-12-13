# Maps

Seven maps for one player against one. All are Claude's drafts and open to change: the demo map of 2026-12-04 (Henry: "you can draft it") and six drawn on 2026-12-12, three for open ground and three for broken ground.

The six were drawn as candidates for two places, step 3 of Henry's plan ("We design two new maps. We've been doing everything on one map which is another missing angle."). Shown them and asked which to keep, Henry kept them all (2026-12-12): "I think we should keep them all until we discover strong evidence against one. remember we'll have a map veto feature eventually." His rules for a map are in [`../design/design.md`](../design/design.md): "two ways into the main is the maximum"; "being more exposed to climbers and fliers is definitely on the cards"; "Maps should still have water ofc, but we don't need to make maps where swim-only units are viable." The six maps' names are Claude's.

![The six of 2026-12-12](overview.png)

| Map | Its name in a setup line | Files | Drawn by |
|---|---|---|---|
| The demo map | `demo` | `demo.txt`, `demo.toml`, `demo.png` | [`make_demo_map.py`](make_demo_map.py) |
| Back door | `back-door` | `back-door.txt` and so on | [`make_maps.py`](make_maps.py) |
| Two fronts | `two-fronts` | `two-fronts.*` | `make_maps.py` |
| Mesa | `mesa` | `mesa.*` | `make_maps.py` |
| Fords | `fords` | `fords.*` | `make_maps.py` |
| The canyon | `canyon` | `canyon.*` | `make_maps.py` |
| Causeways | `causeways` | `causeways.*` | `make_maps.py` |

A map is three files: its text, one character a tile (the legend is below); its resources file, which says how much a patch and a node hold; and a picture with its measurements under it.

## Playing on one

- **The start screen** has a MAP row: RANDOM, which is how it opens, and each map by name. A match's summary and its notes file say which map it was on.
- **By name**, from the command line: `autorts --map mesa` shows the map by itself, `autorts --play terran --map mesa` plays on it, `autorts --watch --map mesa` has bot v3 play itself on it, and `tools league --bots v4 --map mesa` plays a league on it.
- **To watch bot v4 on one**, give `--replay` a match's setup line, as a league prints for a stalled match: `autorts --replay "factions=terran,zerg bots=v4,v4 seed=7 minutes=15 map=mesa"`.
- **A map that isn't one of the game's yet** goes the same way, by its file: `--map maps/new.txt`, its resources file beside it as `new.toml`. A replay of a match on such a map carries the map inside it.
- A setup line says `map=mesa`. With no map named it's the demo map, so setup lines and replays from before 2026-12-12 read as they did.
- The game's maps are the list `MAPS` in [`crates/sim/src/game.rs`](../crates/sim/src/game.rs): a new map joins the game by being added there.

## The seven, measured

Distances are in tiles, a diagonal step counting 1.4. Seconds are for a Marine. "A front of N" is the widest line of units that fits through: a way in 5 wide passes a front of 5.

| | Size | Start to start on foot | For a climber | For a flier | Ways into a main | Widest front, start to start | Bases a side besides the main | A main's rim a climber can come over | Its matter from the nearest rim | Matter patches, energy nodes | Water | High ground |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| The demo map | 96×96 | 111 (37 s) | 106 | 101 | 1 (3) | 3 | 3 | 54 | 9 | 62, 24 | 3% | 16% |
| **Back door** | 128×96 | 136 (45 s) | 128 | 123 | 2 (7 and 5) | 7 | 4 | 63 | 4 | 72, 24 | 2% | 15% |
| **Two fronts** | 128×96 | 123 (41 s) | 95 | 94 | 2 (7 and 7) | 7 | 4, and 1 in the middle | 76 | 4 | 80, 25 | 1% | 19% |
| **Mesa** | 144×104 | 113 (38 s) | 113 | 106 | 1 (7) | 7 | 5 | 113 | 5 | 86, 28 | 1% | 14% |
| **Fords** | 112×112 | 137 (46 s) | 125 | 124 | 1 (5) | 5 | 4 | 50 | 9 | 72, 24 | 11% | 19% |
| **The canyon** | 128×96 | 130 (43 s) | 129 | 124 | 1 (5) | 5 | 5 | 52 | 10 | 86, 26 | 1% | 32% |
| **Causeways** | 104×104 | 134 (45 s) | 134 | 112 | 2 (7 and 5) | 5 | 3 | none: water all round | | 58, 18 | 39% | none |

(The demo map's ramp is 5 wide, but its natural's matter stands so close to the foot of it that a front of 3 is the widest that gets out.)

How far each side's bases are from its start, on foot / for a climber / for a flier:

| | Bases, nearest on foot first |
|---|---|
| The demo map | 29/29/28, 51/35/34, 55/50/49 |
| Back door | natural 32/32/31, back base 35/35/33, third 60/59/58, fourth 64/61/56 |
| Two fronts | open natural 28/28/27, pocket natural 29/29/28, north third 52/50/48, south third 54/48/48, middle base 68/48/47 |
| Mesa | natural 32/32/30, third 58/33/32, fourth 64/60/56, back base 82/27/27, far base 88/67/63 |
| Fords | natural 29/29/27, river base 56/50/47, lake base 82/61/59, shelf base 87/45/44 |
| The canyon | natural 26/26/25, third 62/59/58, shelf base 62/29/28, mesa base 71/64/62, fourth 75/66/62 |
| Causeways | natural 40/40/39, third 41/41/41, pocket 78/78/78 |

## The demo map

![The demo map](demo.png)

Claude's draft of the handmade map for the first playable version, and the only map until 2026-12-12.

- **Size and symmetry:** 96 × 96 tiles. The map has 180° rotational symmetry: player 1 starts top left, player 2 bottom right, and every feature has a twin on the opposite side.
- **Mains:** each sits on a high-ground plateau in its corner, with one ramp down toward its natural expansion. Each has 8 matter patches and 2 small energy nodes.
- **Expansions:** each side has three:
  - a natural just below its ramp (7 matter patches, 1 energy node);
  - a third along its own map edge (7 matter, 1 energy);
  - a farther third on the next edge (7 matter, 2 energy).
- **Centre:** a lake, with 4 matter patches in its middle that only swimmers and fliers can gather (Henry: "there should be _something_ though, maybe a matter node in the water?"). Each side has a small high-ground hill next to the lake, with one ramp.
- **Ponds:** one beside each side's edge third.
- **Energy:** scattered across the middle ground, unevenly. There are 6 nodes per side outside the bases, so energy pulls armies into the open.
- **Ground path between the two starts:** 111 tiles with a diagonal step counted as 1.4, about 37 seconds for a Marine. (This said 144 tiles and 48 seconds until 2026-12-12: that count stepped with no diagonals.)

**Totals:** 62 matter patches (Brood War style groups, plus the lake's 4) and 24 energy nodes (small and scattered).

## Open ground

The brief: bigger than the demo map, wide ways across, little water, bases spread so a side has to choose what to defend. It's for finding out whether harassing and scouting pay, and whether a siege team is still on top when there's no one way in to sit across.

### Back door

![Back door](back-door.png)

- A corner main on a plateau with **two ways in**: a front ramp 7 wide down to the natural, and a back door 5 wide that comes up out of a bay 3 tiles below the main's matter.
- The bay opens toward the back base. Taking that base is how a side covers its back door; leaving it is an invitation.
- The middle is open: a hill with one ramp on each side of the centre, two ponds, energy scattered through it.
- Its two sides aren't quite the same: the low ground comes a tile nearer start 2's matter than start 1's ("Found while drawing them", 1). It hasn't been seen to matter: between equals, as the game is now, start 1's side won 41 matches and start 2's 34.

### Two fronts

![Two fronts](two-fronts.png)

- Mains half way up the west and east edges. **Two equal ramps**, north and south, 7 wide each, and a natural below each: the south one in a walled pocket with one opening 9 tiles across, the north one on open ground with two energy nodes.
- **The workers stand at the cliff that faces the middle**: a main's matter is 4 tiles in from it. Climbers come straight up to it (95 tiles start to start against 123 on foot), and anything below with a spotter can shoot up at it.
- Mirrored left to right, where the others are turned half way round: both sides' north is the same north. That's what lets it have one base in the very middle.
- **It's the map that showed the two starts aren't even** ("Found while drawing them", 3). As the rules stand its west side wins two matches in three between equals (48 against 24): the 3% more its workers gather, and an even melee going player 1's way, pull the same way here. With the rule changes it's 37 against 33.

### Mesa

![Mesa](mesa.png)

- **One ramp, but the main's plateau stands free of the map's edge**: 12 tiles of low ground behind it. Its rim is 113 tiles a climber can come over, twice the demo map's, and its matter is 5 tiles from the cliff at its back.
- The back base, in the corner behind the mesa, is 82 tiles on foot and 27 for a climber or a flier.
- The widest map and the shortest walk of the new six (38 s, a second more than the demo map's): the mains stand in from the corners.

## Broken ground

The brief: water and cliffs all through, a few narrow crossings, bases that climbers and fliers get to first. It's for finding out what climbing and flying are worth when the ground gets in a walker's way, and what siege is worth when there is a way in to sit across.

### Fords

![Fords](fords.png)

- A river from corner to corner between the two sides. **Walkers and climbers cross at three fords**: the middle one, which passes a front of 5 and is on the short way, and one toward each end that passes a front of 7.
- The shelf base is on high ground along the map's edge with its ramp at the far end: 87 tiles on foot from the main, 45 for a climber.
- Water stops climbers too, so this is the fliers' map of the three and a place for a siege team to sit.

### The canyon

![The canyon](canyon.png)

- A high massif fills the middle, split by **a canyon that passes a front of 5: the short way, under high ground on both sides**. The ways round the massif are longer and wider.
- Each half of the massif has one ramp and a base on top that looks down into the canyon. The shelf base beside each main is 62 tiles on foot and 29 for a climber.
- Climbers go straight over everything here; a third of the map is high ground.

### Causeways

![Causeways](causeways.png)

- Land in a lake, all on one level: lobes joined by causeways that pass a front of 5, or 7 at a main's front. **No high ground**: water does the walling, so climbers gain nothing and fliers go anywhere (112 tiles start to start against 134).
- A main has two causeways, a front one to its natural and a back one to its third. Each third is also joined to the other side's natural, so the short way between the mains goes in by a back causeway; the way through the middle island comes to a natural and a front one.
- The fewest bases: a natural, a third and a pocket a side, and each pocket is as far from the other side's main as from its own (78 tiles on foot and 79). No resource that only a flier can reach.

## What the bots made of them

Bot v4 plays both sides throughout. The teams are the two Brood War factions and eight socket teams.

### How even the two starts are

Each of the ten teams plays itself eight times, so nothing differs between the sides but the start: 80 matches a map, 25 minutes each. A cell is the wins of start 1's side, the wins of start 2's side, and the matches neither won. Chance alone is worth about 9 wins either way on one map, about 7 for one team over the seven maps, and about 22 over all 560 matches.

| | As the game stood | Mended: the game now | And the three rules changed | And every facing timed alike |
|---|---|---|---|---|
| The demo map | 27, 44, 9 | 31, 43, 6 | 37, 33, 10 | 37, 34, 9 |
| Back door | 43, 35, 2 | 41, 34, 5 | 36, 38, 6 | 38, 34, 8 |
| Two fronts | 57, 17, 6 | 48, 24, 8 | 37, 33, 10 | 36, 34, 10 |
| Mesa | 34, 39, 7 | 25, 41, 14 | 30, 37, 13 | 27, 40, 13 |
| Fords | 35, 40, 5 | 29, 41, 10 | 24, 41, 15 | 24, 42, 14 |
| The canyon | 25, 45, 10 | 37, 32, 11 | 46, 26, 8 | 43, 27, 10 |
| Causeways | 34, 41, 5 | 29, 46, 5 | 36, 35, 9 | 35, 36, 9 |
| The six turned maps | 198, 244, 38 | 192, 237, 51 | 209, 210, 61 | 204, 213, 63 |
| All seven | 255, 261, 44 | 240, 261, 59 | 246, 243, 71 | 240, 247, 73 |

The same matches by team, over the seven maps: 56 a team.

| | As the game stood | Mended: the game now | And the three rules changed | And every facing timed alike |
|---|---|---|---|---|
| Terran | 40, 8, 8 | 22, 11, 23 | 18, 12, 26 | 15, 16, 25 |
| Zerg | 15, 37, 4 | 28, 25, 3 | 30, 20, 6 | 23, 25, 8 |
| Raiders | 26, 30, 0 | 18, 38, 0 | 26, 29, 1 | 26, 29, 1 |
| Footmen | 30, 26, 0 | 28, 28, 0 | 30, 26, 0 | 30, 26, 0 |
| Legion | 25, 31, 0 | 29, 27, 0 | 30, 26, 0 | 32, 24, 0 |
| Skyfleet | 27, 26, 3 | 25, 29, 2 | 19, 34, 3 | 21, 31, 4 |
| Bombard | 21, 6, 29 | 12, 13, 31 | 10, 13, 33 | 10, 13, 33 |
| Tide | 29, 27, 0 | 25, 31, 0 | 30, 25, 1 | 30, 25, 1 |
| Longbows | 31, 25, 0 | 27, 29, 0 | 26, 30, 0 | 26, 30, 0 |
| Covenant | 11, 45, 0 | 26, 30, 0 | 27, 28, 1 | 27, 28, 1 |

- **As the game stood**, start 2's side was ahead on five of the six maps that are turned half way round, and on Two fronts the west side won three matches in four. A team's better start took 63% of the matches it decided, where chance alone gives 56%, and three teams were far out: Covenant won 11 from start 1 and 45 from start 2, Terran 40 and 8, Zerg 15 and 37.
- **The game now** has six faults mended: five of bot v4's and one of the game's ("Found while drawing them", 3e to 3j). No team is far out: a team's better start takes 56%. What's left is in the rules (3a to 3c). The most of it is the 3% more that one start gathers: start 2's side leads over the six turned maps by 237 to 192. On Two fronts that start is start 1, which an even melee already favours, and it leads by 48 to 24. Raiders, whose matches are the shortest, feel it most (18 against 38). (The siege team's matches in the last three columns were played again once its fault was mended: the same eight a map. The other nine teams' aren't touched by it.)
- **With the three rule changes** the starts are level: 246 against 243 over the seven maps, 209 against 210 over the six turned ones, 37 against 33 on Two fronts.
- **Two maps still lean in that column** by more than chance is worth on one map: The canyon to start 1's side (46 against 26) and Fords to start 2's (24 against 41). Each was played again on three copies of itself: the two starts' numbers swapped, the map flipped north to south, and the map mirrored west to east. The figures here leave the siege team's matches out (The canyon's copies were played before its fault was mended).
  - **The canyon's lean didn't come back.** Its 44 against 25 became 34 against 31, 30 against 36 and 29 against 38. Counted by player, by north and south, by west and east, or by which half of the drawing a side sat on, nothing in the four is past 54%.
  - **Fords' didn't either, as a lean to a player or to a half of the drawing**: its 24 against 41 became 36 against 31, 37 against 31 and 33 against 35. But the southern start won on all four: 149 against 119 together (56%), and 108 against 95 on the three copies. That's the one thing left that might be something. It isn't traced. It goes with the compass and not the drawing, so if it's real it's the game's and not the map's.
  - So neither lean is taken as the map's own, and nothing found is evidence against a map.
- **With every facing timed alike** as well, it's 240 against 247, and the widest team is Skyfleet at 21 against 31 (3d).
- Why a map's eighty matches lean further than eighty coin tosses would: a team's eight matches on a map aren't eight separate tosses. Both bots are the same and each plays as the other's image, so whatever small edge is left in that one layout (a building site, a route where two are as long, which tick a bot thinks on) tends to decide several of the eight the same way, and it's a different edge on the next map or copy.

### Team by team

Every pair of teams twice, once from each start: 90 matches a map, 20 minutes each, as the game is now. A team's score is its wins and half its stalled matches, out of its 18 on a map and its 126 over the seven.

| | The demo map | Back door | Two fronts | Mesa | Fords | The canyon | Causeways | All seven |
|---|---|---|---|---|---|---|---|---|
| Bombard | 83% | 86% | 81% | 81% | 94% | 89% | 94% | 87% |
| Covenant | 67% | 67% | 67% | 69% | 83% | 78% | 78% | 73% |
| Raiders | 83% | 61% | 67% | 75% | 44% | 69% | 44% | 63% |
| Tide | 53% | 61% | 61% | 67% | 64% | 56% | 64% | 61% |
| Skyfleet | 53% | 50% | 64% | 64% | 53% | 58% | 53% | 56% |
| Longbows | 56% | 67% | 53% | 50% | 47% | 53% | 50% | 54% |
| Footmen | 50% | 61% | 42% | 53% | 58% | 44% | 56% | 52% |
| Legion | 44% | 36% | 56% | 31% | 44% | 42% | 50% | 43% |
| Terran | 8% | 11% | 3% | 8% | 6% | 6% | 3% | 6% |
| Zerg | 3% | 0% | 8% | 3% | 6% | 6% | 8% | 5% |
| Matches stalled, of 90 | 4 | 3 | 12 | 13 | 4 | 11 | 4 | 51 |
| Start 1's side won, start 2's | 42, 44 | 45, 42 | 41, 37 | 35, 42 | 43, 43 | 41, 38 | 38, 48 | 285, 294 |
| Matter gathered a minute, a team | 1445 | 1776 | 1837 | 1663 | 1728 | 1901 | 1512 | |

A cell is 18 matches, so chance alone is worth 20 points or so on one. These are leanings to try again, not findings.

- **No map breaks the bot.** On every new map the ten teams between them gather more a minute than on the demo map (5% to 32% more, with more bases to take).
- **The siege team is first on every map**, open ground included: Bombard scores 81% to 94%, its two lowest on Two fronts and Mesa, the two most open. Having no one way in to sit across doesn't unseat it. Covenant is second over the seven (73%).
- **Terran and Zerg are last on every map** (11% at most): Brood War's two against eight teams built to the team points rules.
- **The climbers do worst where water does the walling.** Raiders, whose whole army climbs, score 44% on Fords and on Causeways and 61% to 83% on the other five.
- **Fliers score much the same everywhere**: Skyfleet, which only flies, has 50% to 64%. As bot v4 plays it, flying is worth no more on broken ground than on open.
- **Legion is the weakest socket team** (43%), and does worst on Mesa (31%) and Back door (36%). Not looked into.
- **51 of the 630 matches stalled**, most on Mesa (13), Two fronts (12) and The canyon (11).
- **Tried and not kept**: bot v4 counting a base as its own only if it's at least a tenth nearer its home than the enemy's, which leaves Causeways' pockets and Two fronts' middle base alone. Against bot v4 as it is, each team against itself, 160 matches a map: it won 74 and lost 70 on Causeways, and won 84 and lost 58 on Two fronts (58%, where chance alone is worth 7 points). Team by team it goes both ways: on Causeways Zerg won 13 and lost 3 for leaving the pocket, and Skyfleet won 3 and lost 10.

### Tick times

`ticktime` on two matches, bot v4 on both sides, each on the demo map and on Mesa, the biggest map at 144 × 104, on the game as it is. Terran against Zerg for 15 minutes has about 290 units at once on either map. Legion against Footmen, the biggest armies among the socket teams, has 582 at once on the demo map and 368 on Mesa, and ends at 12.8 and 11.4 minutes.

| | The demo map | Mesa |
|---|---|---|
| Terran against Zerg at normal speed with four helper threads, as the window runs: ticks over 20 ms | none (the longest 18.3 ms) | 5 (the longest 21.2 ms) |
| Legion against Footmen, the same | none (the longest 19.2 ms) | 2 (the longest 21.9 ms) |
| Either match, the same: ticks over 42 ms, a tick's whole time at normal speed | none | none |
| Terran against Zerg flat out with no helpers, as a league plays: ticks over 42 ms | 50 (the longest 84 ms) | 42 (the longest 84 ms) |
| Legion against Footmen flat out | 233 (the longest 351 ms) | 141 (the longest 198 ms) |

The biggest map adds no pause. At normal speed nothing comes near a tick's 42 ms on either map, and the few ticks over 20 ms on Mesa are the game's own step, not a bot's turn (a bot's longest turn in the four was 8.6 ms). The four were measured at the same time on one machine, so if anything they're on the long side. Flat out, where a bot tries its fights itself, the long ticks are the bots', and there are no more of them on Mesa than on the demo map.

## Found while drawing them

1. **On a map that's turned half way round, a north-facing cliff isn't the same as its twin.** A north-facing cliff has no blocked row (Henry, 2026-12-05): the ground runs right up to the wall. Its twin on the other side of the map faces south and keeps its row of rock.
   - **A ramp through one is wider.** A big unit can use every column of a ramp through a north-facing cliff, and only the middle columns of its twin, where the cliff tiles beside the ramp are in its way. The tool measured the same ramp as 5 wide for one side and 7 for the other. On the five new maps that are turned half way round, every ramp is on a cliff that faces east or west, where both sides' are the same. (Back door's back door comes down the side of a bay for this reason.)
   - **The ground below one is a row nearer.** On Back door the low ground comes within 4.5 tiles of start 2's matter and 5.8 of start 1's. On Mesa it's 6 and 5, and on the demo map, Fords and The canyon it's 9 or more for both.
   - **It hasn't been seen to decide a match.** Back door leaned to start 1 while the game's rules were being looked at, and a copy of it with those 48 cliff tiles turned to low ground leaned as much (94 wins against 56, where the map itself had 135 against 87), so the lean wasn't its cliffs.
   - A mirrored map has neither difference: Two fronts' two sides are the same to the tile.
2. **The game and the bots measured "nearest" as the crow flies**, which the demo map never punished:
   - Bot v4 took the free base nearest home as the crow flies. On Mesa that's the back base, 82 tiles on foot, before the natural at 32. **It now measures on foot**, as its workers will walk it, and leaves out a spot they can't walk to (the older bots measure as they did). On the demo map nothing changes: 16 matches came out the same to the last tile. Against bot v4 as it was, same teams, 80 matches a map, it won 42 and lost 28 on Mesa, 44 and 28 on Fords (as first drawn), 40 and 35 on Two fronts and 32 and 37 on The canyon (the rest stalled): ahead on two maps and level on two, with chance alone worth about 11 points a map.
   - A worker carries what it gathered to the nearest drop-off as the crow flies (`nearest_dropoff` in `crates/sim/src/game.rs`), even one that's up a cliff and a long walk round. Unchanged: it's the game's rule, not a bot's.
   - Bot v4 builds on the energy node nearest one of its bases as the crow flies, out to 24 tiles. Unchanged. The tool lists nodes that are near a base that way and a long walk from it; four of the six maps had seven a side between them as first drawn, all moved since, and the demo map has none.
3. **The two starts weren't even, and no cause found is a map's.** A team against itself should win as often from one start as from the other. It didn't ("How even the two starts are"), and the causes came out one at a time: three in the game's rules, one in how an attack is timed from its sprite, five in bot v4, and one plain fault in the game. They were found one way. When both bots are the same and each plays as the other's image, a small steady edge decides nearly every match the same way, so a team that wins far more from one start than the other is pointing at something, and what it points at can be had by itself in a small test.

   *In the game's rules.* Each has a change written, on the branch `claude/even-starts`. None is in the game: they're Henry's to decide ("Open, for Henry").

   - **a. A unit came out of its building on the east side, whatever it was headed for.** A new unit went to the tile it could stand on nearest the middle of its building, and the search looked east first. On every map one start's matter is on that side and the other's isn't: workers alone for 90 seconds gathered 762 matter at one start and 738 at the other, on all seven maps. The start ahead is start 2 on the six maps that are turned half way round and start 1 on Two fronts, which is mirrored. *The change:* a worker comes out beside its building on the side nearest the resource it's sent to, and anything else on the side nearest the middle of the map. Both starts then gather exactly 762 on every map (`both_starts_gather_alike_on_every_map`).
   - **b. Units that overlap were pushed apart in the order they were made**, so the pairs within whichever side was made second always came last, and the side made first won an even melee. Two equal groups of Zerglings charging each other on an open field, each fight had from both sides of the field: the side made first won 352 fights and lost 142 at two a side, and won 389 and lost 208 at sixteen. In a match that side is player 1, whose base is made first: with player 2's made first instead, Causeways went from 51 wins against 25 for start 1's side to 36 against 36. *The change:* each player's own units are pushed apart first, exactly as now, and units of different players after, in the order they were made or the other way round as drawn from the tick. The same fights come out 234 to 256 and 299 to 298 (`an_even_fight_doesnt_go_to_the_side_made_first`); a single player's crowd moves just as it did. (Tried first and dropped: drawing the whole order afresh every tick. It was as even, but it loosened a side's own clump, and from 98 places near the stage 4 one, 9 Mutalisks beat 3 Valkyries 64 times where they had 39.)
   - **c. A unit's neighbours were pushed apart cell by cell, the north-west cell first.** So a fight turned half way round wasn't the same fight. Two blocks of twelve, each the other's image, 200 fights a kind: Zerglings won 150 from the west and 45 from the east, Marines 70 and 130; along the line from north-west to south-east the north-west block won with Hydralisks 152 to 48, with Vultures 150 to 50 and with Goliaths 124 to 52. *The change:* a unit's neighbours are pushed apart in the order they were made, wherever they stand. Marines, Zerglings, Firebats and Goliaths then draw exactly, along all four lines across the field (`a_fight_turned_half_way_round_comes_out_the_same`).

   *In how an attack is timed.* Not changed: a question for Henry.

   - **d. A sprite can let fly sooner facing one way than another, and the game times the attack by it.** Henry's rule ties attack timing to the art (2026-12-10: "the sprite you pick does matter very slightly for timing purposes"). The 2 × 2 beetle, as drawn, lets fly at once facing north, 2 ticks in facing south, south-east or east, and 5 ticks in facing north-east; in the air it's 7 ticks in facing south, 5 facing east and 2 the other ways. (The 1 × 1 beetle and the megabeast are timed the same all round. The ostrich and the raptor aren't, and no unit is drawn as either yet.) Five of Terran's kinds are on the 2 × 2 beetle (the Vulture, Wraith, Valkyrie, Battlecruiser and Science Vessel), eight of Zerg's (the Hydralisk, Lurker, Guardian and Devourer among them), and one or two in most of the socket teams.
     - So equal groups on that beetle don't fight an even fight across a line. With the three rule changes in, twelve against twelve, each block the other's image, 100 fights a line: Hydralisks went to the eastern block 76 times and never to the western, to the northern 52 against 18, to the south-eastern 76 against 24, to the north-eastern 82 against 18. Vultures went to the western block 100 times in 100, Wraiths to the southern 100 in 100, Battlecruisers to the north-western 100 in 100. The winner has one to three of its twelve left.
     - With every facing timed as the east one, every one of those fights is an exact draw.
     - In the leagues it moves less than those fights suggest ("How even the two starts are", the last column). Timing every facing alike, on top of the rule changes, changed Terran's, Zerg's, Legion's and Skyfleet's matches on every map and Raiders' and Covenant's on two of the seven; Footmen, Bombard, Tide and Longbows played the very same matches. Zerg against itself went from 30 wins for start 1's side against 20 to 23 against 25, Terran from 18 against 12 to 15 against 16, Skyfleet from 19 against 34 to 21 against 31. On a map that's turned half way round start 1's army mostly faces south-east and start 2's north-west, which on the 2 × 2 beetle on the ground is 2 ticks against 5.

   *In bot v4.* Mended, and in the game.

   - **e. Its tried fights gave player 1 the first move.** A fight bot v4 tries before it takes it ran each side's small decisions on its player's own ticks, on a field nobody could see until its first step, so player 2's side decided blind. An even fight went player 1's way whichever bot asked (six Siege Tanks a side from six tiles apart: 160 times in 160). Of two equal bots one was told it was ahead and the other behind, and Terran against itself went to player 1 in 40 of the 48 matches decided across the seven maps. Now the field sees before it starts, both sides decide on the same ticks, and they take turns at going first (`an_even_fight_tried_goes_neither_players_way`).
   - **f. Its two players were told different things of the same matchup.** Bot v4 chooses its army from practice fights between one kind of unit and another, and in those player 1's units were always on the west and made first. Firebats against Firebats scored 315 in 1000 for player 1's bot and 576 for player 2's. Now both are told 449 (`each_players_bot_is_told_the_same_of_a_matchup`). It changes few matches: these scores only shortlist what's then tried against the enemy's whole army.
   - **g. It tried a different fight from each end of the map.** The rows it laid an army out in went the same way by the compass: the first units listed were at the back of player 1's army and the front of player 2's. Asked "could I hold my base against an army like my own", one player was told yes and the other no for nine of thirteen armies on the demo map, and a bot told it can't hold makes army before workers. Now a tried fight is turned so that the enemy is to the south and east (`each_players_bot_is_told_the_same_of_a_fight`). With the rule changes in, Zerg against itself over the seven maps went to start 1's side 12 times and start 2's 38 before, and 25 and 26 after.
   - **h. It measured its way to the enemy by the compass**: from three tiles south of each home, and where two ways on were as long as each other, the one that comes first of east, south, west and north. The two players' paths were up to eight tiles out on five maps and one tile out on Two fronts. On Causeways, where a main's two ways out are exactly as long, they were on different causeways: player 1's army gathered at its front door and player 2's at its back. Now each player's path is the other's turned round, tile for tile, on all seven (`each_players_bot_measures_the_same_path`).
   - **i. It measured its side of the map from the east side of its main building.** Bot v4 takes a base only on its own side of the map: no farther from home on foot than from the enemy's home. Both walks were measured from the open tile nearest the middle of a main building, looking east first. That's the tile that faces the enemy for the player in the west and faces away for the player in the east, so a base as far from one home as the other came out five tiles nearer for the player in the west. On Causeways the bot in the west counted both pocket bases as its own and the bot in the east neither; on Two fronts the bot in the west alone counted the middle base. Zerg against itself on Causeways went to the player in the east 106 times to 15, over the map and three copies of it with the starts swapped, flipped north to south and mirrored west to east. Now each home is measured from the side the other home lies, and it's 94 to 95 (`each_players_bot_counts_the_same_bases_as_its_own`).

   *A fault in the game.* Mended, and in the game.

   - **j. When a team met itself, player 2's units couldn't switch form.** Each player has a copy of the team, with kinds of its own. A unit told to switch form had the form looked up by its name across every team in the match, and that finds the first copy's: a form no unit of the second copy turns into. So player 2's Culverins never dug in. They stayed a gun of 14 damage at 5 tiles where player 1's became one of 65 at 11. The fights a bot tries are played by the same game, so the two bots were told different things too: a Culverin against Pikemen scored 183 in 1000 for player 1's bot and 22 for player 2's.
     - It went with the player and not the place. The siege team against itself, 32 matches a map on the demo map, Back door and Mesa with the rule changes in: player 1 won 47 of the 53 that had a winner, and 48 of 56 on copies of those maps with the two starts' numbers swapped.
     - Five things were tried first, each with a league of its own, and none was it: the place, the tick a unit looks for a target on, the ticks the bots think on, which bot acts first in a tick, and whose base is made first. What found it was asking both bots the same questions with each on its own copy of the team, as in a match. The earlier check had both on one copy, and there they agreed.
     - Now the form is looked for among the unit's own forms (`a_unit_of_either_copy_of_a_team_switches_form`, `each_players_copy_of_a_team_is_its_own`). The same 192 matches played again, the three maps and their three copies: player 1 won 49 and player 2 won 51. And both bots are told the same of the siege team's kinds, of mixes of them and of whole fights, each on its own copy: 70 questions, of which 20 were answered differently before.
     - Nothing else of these leagues is touched. Terran and Zerg against themselves share the one team, and no other of the ten teams has a unit with the name of one of Bombard's two forms, so every other match plays out as it did (played again to check: Terran and Zerg against themselves on the demo map, and a round robin of the siege team and two others on Mesa, the same to the last figure). An order to train a unit, read back from a replay, had the same fault and is mended with it.
     - It has only bitten in leagues. The game's own screens start a person's socket team against Terran or Zerg, never against a copy of itself. Two socket teams have a kind that switches form, Bombard and Shades, and either would have met it the day two of them could meet in the window.

   *Known, and left as they are:*

   - The game's own route-finding takes the first way by the compass where two are as long, as the bot did in h. On Causeways a unit sent out of a main is choosing between two causeways that way.
   - Bot v4 puts its buildings round a tile just east of the middle of its main building, starting each ring at a corner drawn at random. Its bases and its energy buildings are each other's image between the two players; its other buildings aren't.
   - The two bots think on different ticks of the second: three ticks apart, and five for the part that builds. Putting both on the same ticks, or each on the other's, made no difference to who won the siege team's matches while its fault was in (j).
   - A unit with nothing to shoot at looks for a target every sixth tick, on a tick set by its number, and what a player can see is worked out every fourth. A Mortar's volley lands the moment it fires, so of two equal lines of Mortars the one whose units look first wins outright: ten a side, each line the other's image, 40 fights in 40 to the side made second along the compass lines and 27 and 28 in 40 along the diagonals, whichever player's it was and whichever side of the field. With every unit looking on the same tick, 24 and 30 of the 40 along the compass lines are draws. In a match a unit's number doesn't go with its player, so it's luck and not an edge. It's a lot to hang on one tick, though: a thing to know about a unit whose whole attack lands at once.
   - On the branch, the way out isn't quite each start's image on a map that's turned half way round: where two tiles beside a building are as near the resource, both players take the northern one. The two starts still gather exactly alike over 90 seconds (762 and 762); a first worker is a tile off its twin's place. If the change goes in, that tie should be broken by the middle of the map first.
4. **The demo map, measured the same way**: its figures are in the tables above. Its main lets out a front of 3, the narrowest of the seven.

## Legend

| Char | Tile | Colour in the pictures |
|---|---|---|
| `.` | low ground | dark sand |
| `'` | high ground | light sand |
| `#` | cliff (only climbers and fliers cross) | dark brown |
| `/` | ramp | mid sand |
| `~` | water (only swimmers and fliers cross) | blue |
| `M` | matter patch | cyan |
| `E` | energy node (2×2) | green |
| `1`, `2` | each player's starting main building | red, blue |
| `B` | an expansion's base spot (4×3) | white |

**To change: north-facing cliffs don't have a blocked-off row** (Henry, 2026-12-05, after the sprite test's mock cliffs). The plateau hides the rock face, so on screen high ground meets low ground at an edge, and units walk right up to it from both sides. A `#` tile with low ground to its north and high ground to its south becomes low ground, with a wall along its south edge that only climbers and fliers cross. The demo map has 44 such tiles out of its 158 cliff tiles; the south-facing and east or west ones stay `#`, and the 14 corners where a cliff turns need a rule too. See [`../FIRST_PLAYABLE.md`](../FIRST_PLAYABLE.md), Stage 7.

## Claude's choices, open to change

- **Energy nodes are small,** 2×2 rather than Brood War's 4×2 geysers, since energy is scattered. The drafts' Refinery and Extractor are 2×2 to match.
- **Amounts:** 1500 per matter patch and 1500 per energy node, as placeholders, in each map's resources file (the six new maps have the demo map's). With three workers, an energy node runs dry in about five minutes (a Brood War geyser holds 5000), so a side keeps putting up new Refineries or Extractors farther out.
- **Swimmers:** Zerg Drones can swim (Henry, 2026-12-04), so the demo map's lake matter is Zerg's to take. Terran can only contest it with fliers. The six new maps have no resource in water: swimming may leave v1 (Henry, 2026-12-12; being considered, not decided).
- **Checks:** each script checks that every base can be reached on foot from both starts and that the map is the same for both sides.
- **North-facing cliffs** (Henry, 2026-12-05: "north-facing cliffs don't have a blocked-off row"): after the symmetry check, the script turns each north-facing cliff tile (low ground to its north, high ground to its south) into low ground, 44 on the demo map. The game puts a wall wherever high ground meets low ground with no ramp, so walkers still can't climb there. A map that's turned half way round is symmetric except that each north-facing cliff is a wall where its south-facing twin is a row of cliff.

## Drawing a new map

[`mapkit.py`](mapkit.py) is the demo map's script made general (2026-12-12): a map's script draws high ground, ramps, water, starts and bases on a `Kit`, everything is copied to the other side (turned half way round, or mirrored), and `finish()` checks the map, measures it and writes its text, its resources file and a picture with the measurements under it. [`make_maps.py`](make_maps.py) is the six maps drawn this way: to change one, change its few lines there and run `python make_maps.py` (or `python make_maps.py mesa` for one). `python mapkit.py` measures the demo map.

What it checks: both sides are the same; every base can be reached on foot from both starts, by a big unit too; every patch and node can be reached; base spots, starts and energy nodes are the right shapes; and a main has one or two ways in on foot (Henry, 2026-12-12: "two ways into the main is the maximum"). A way into a main that isn't a ramp has to be marked with `gate()`.

What it measures: the walk between the starts, and the same trip for a climber and a flier; how wide each way into a main is, and the widest front that can walk from start to start; how much of a main's rim a climber can come over and how near its matter that is; each base's distance on foot, climbing and flying; water and high ground.

Two things to keep to:

- **On a map that's turned half way round, put ramps on cliffs that face east or west.** A north-facing cliff has no blocked row, so a ramp through one is two columns wider for a big unit than its twin through a south-facing cliff.
- **Keep energy off the far side of a cliff or a river from a base.** A worker carries to the nearest drop-off as the crow flies, and bot v4 builds on the node nearest a base as the crow flies, out to 24 tiles. The tool lists the nodes that are near a base that way and a long walk from it.

The tests play a match on every map file in this folder (`every_map_in_the_maps_folder_can_be_played`), so a draft left here is tried before it's one of the game's.

## Open, for Henry

- **Whether the three rule changes go in the game.** They're on the branch `claude/even-starts`, on top of the game as it stands: where a unit comes out of its building, the order units of different players are pushed apart in, and the order a unit's neighbours are pushed apart in ("Found while drawing them", 3a to 3c). Claude would put all three in. With any of them every match plays out differently in its details: the older bots' pinned matches are played again on the branch, a replay saved by a build from before won't play back as it went, and one tried fight in the tests is against 32 Zerglings where it was 34. One tie in the first is still to break evenly before it goes in (3, "Known").
- **Whether an attack is timed the same whichever way the unit faces** (3d). As drawn, the 2 × 2 beetle lets fly up to 5 ticks sooner facing one way than another (a fifth of a second), and an even fight between units drawn on it goes to one side of the field by one to three units in twelve. Claude would give each sprite one timing, its east facing's, and have the picture keep up: the window already plays an attack so that its drawn launch frame lands on the game's tick. The sprite picked would still set the timing, as Henry's rule has it; the way it faces wouldn't. It's his rule and his eye, so nothing is changed, and clips of the beetle firing each way at one timing can be made first.
- **On Fords the southern start wins a little more**: 56% over the map and three copies of it, with the rule changes in ("How even the two starts are"). It goes with the compass and not the drawing. Not traced, and it may be chance.
- **An even fight of Mortars goes outright to whoever fires first**, by one tick (3, "Known"). It isn't a matter of the starts. It's something to weigh when the siege team is looked at: its whole volley lands at once.
- **A worker's drop-off, and bot v4's next energy node, are still the nearest as the crow flies** (2). The six maps are drawn so that neither bites.
- **Causeways' pocket bases are no one's**: 78 tiles on foot from one main and 79 from the other. Bot v4 takes the one past its third. Zerg does far better leaving it and Skyfleet far better taking it ("Team by team"), so when a base that near the enemy is worth taking is something for the bot to learn, team by team.
- **The demo map's main lets out a front of 3**, where the six let out 5 or 7. Widen it, or keep it as the tight map of the seven?
- **Every main of the seven is on a plateau or an island.** A main on open low ground behind two gates isn't drawn.
- **One map is mirrored (Two fronts) and six are turned half way round.** With the three rule changes neither kind leans by itself: the six turned maps come to 209 wins for start 1's side against 210, and Two fronts to 37 against 33. As the rules stand each kind favours a start: start 2 on a turned map (192 against 237 over the six), where the 3% more it gathers outweighs player 1's edge in a melee, and start 1 on the mirrored one (48 against 24), where the two pull the same way.
- **The names** of the six are Claude's.
- **The map veto** ("remember we'll have a map veto feature eventually") isn't started. The start screen's MAP row opens on RANDOM.
- **`--watch` still plays bot v3 against itself**; bot v4 is watched from a setup line ("Playing on one").
- **Swimming**: no resource on the six is in water, so nothing on them needs a swimmer.
