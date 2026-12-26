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

- **A test match** has a MAP row: RANDOM, which is how it opens, and each map by name. A match's summary and its notes file say which map it was on. (A draft's battle is on one of the maps, left to chance; a team from Sockets or Free design plays on the demo map; and many of the campaign's levels have maps of their own, in `data/campaign/maps/`.)
- **By name**, from the command line: `autorts --map mesa` shows the map by itself, `autorts --test-match terran --map mesa` plays on it, `autorts --watch --map mesa` has the bot play itself on it, and `tools league --bots v5 --map mesa` plays a league on it.
- **To watch the bot on one**, give `--replay` a match's setup line, as a league prints for a stalled match: `autorts --replay "teams=terran,zerg bots=v5,v5 seed=7 minutes=15 map=mesa"`.
- **A map that isn't one of the game's yet** goes the same way, by its file: `--map maps/new.txt`, its resources file beside it as `new.toml`. A replay of a match on such a map carries the map inside it.
- A setup line says `map=mesa`. With no map named it's the demo map.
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

| | As the game stood | Six faults mended | And the three rules changed | The game now |
|---|---|---|---|---|
| The demo map | 27, 44, 9 | 31, 43, 6 | 37, 33, 10 | 38, 35, 7 |
| Back door | 43, 35, 2 | 41, 34, 5 | 36, 38, 6 | 38, 34, 8 |
| Two fronts | 57, 17, 6 | 48, 24, 8 | 37, 33, 10 | 28, 44, 8 |
| Mesa | 34, 39, 7 | 25, 41, 14 | 30, 37, 13 | 40, 28, 12 |
| Fords | 35, 40, 5 | 29, 41, 10 | 24, 41, 15 | 35, 35, 10 |
| The canyon | 25, 45, 10 | 37, 32, 11 | 46, 26, 8 | 41, 30, 9 |
| Causeways | 34, 41, 5 | 29, 46, 5 | 36, 35, 9 | 30, 42, 8 |
| The six turned maps | 198, 244, 38 | 192, 237, 51 | 209, 210, 61 | 222, 204, 54 |
| All seven | 255, 261, 44 | 240, 261, 59 | 246, 243, 71 | 250, 248, 62 |

The same matches by team, over the seven maps: 56 a team.

| | As the game stood | Six faults mended | And the three rules changed | The game now |
|---|---|---|---|---|
| Terran | 40, 8, 8 | 22, 11, 23 | 18, 12, 26 | 20, 14, 22 |
| Zerg | 15, 37, 4 | 28, 25, 3 | 30, 20, 6 | 35, 16, 5 |
| Raiders | 26, 30, 0 | 18, 38, 0 | 26, 29, 1 | 24, 32, 0 |
| Footmen | 30, 26, 0 | 28, 28, 0 | 30, 26, 0 | 21, 35, 0 |
| Legion | 25, 31, 0 | 29, 27, 0 | 30, 26, 0 | 26, 30, 0 |
| Skyfleet | 27, 26, 3 | 25, 29, 2 | 19, 34, 3 | 30, 22, 4 |
| Bombard | 21, 6, 29 | 12, 13, 31 | 10, 13, 33 | 14, 11, 31 |
| Tide | 29, 27, 0 | 25, 31, 0 | 30, 25, 1 | 31, 25, 0 |
| Longbows | 31, 25, 0 | 27, 29, 0 | 26, 30, 0 | 25, 31, 0 |
| Covenant | 11, 45, 0 | 26, 30, 0 | 27, 28, 1 | 24, 32, 0 |

- **As the game stood**, start 2's side was ahead on five of the six maps that are turned half way round, and on Two fronts the west side won three matches in four. A team's better start took 63% of the matches it decided, where chance alone gives 56%, and three teams were far out: Covenant won 11 from start 1 and 45 from start 2, Terran 40 and 8, Zerg 15 and 37.
- **With six faults mended**, five of bot v4's and one of the game's ("Found while drawing them", 3e to 3j), no team was far out: a team's better start took 56%. What was left was in the rules (3a to 3c). The most of it was the 3% more that one start gathered: start 2's side led over the six turned maps by 237 to 192. On Two fronts that start was start 1, which an even melee already favoured, and it led by 48 to 24. Raiders, whose matches are the shortest, felt it most (18 against 38). (The siege team's matches in the second and third columns were played again once its fault was mended: the same eight a map. The other nine teams' aren't touched by it.)
- **With the three rule changes**, as they were first written, the starts were level: 246 against 243 over the seven maps, 209 against 210 over the six turned ones, 37 against 33 on Two fronts. Two maps leaned in that column by more than chance is worth on one map, The canyon to start 1's side (46 against 26) and Fords to start 2's (24 against 41). Each was played again on three copies of itself: the two starts' numbers swapped, the map flipped north to south, and the map mirrored west to east. (The figures in the next two lines leave the siege team's matches out.)
  - The canyon's lean didn't come back. Its 44 against 25 became 34 against 31, 30 against 36 and 29 against 38.
  - Fords' didn't either, as a lean to a player or to a half of the drawing: its 24 against 41 became 36 against 31, 37 against 31 and 33 against 35. But the southern start won on all four: 149 against 119 together (56%).
- **The game now** has two things more: the tie in the way out is broken evenly (3a), and every attack is timed alike whichever way its unit faces (3d). Over the seven maps it's level, 250 against 248. Every match plays out differently once anything in the rules changes, so this column isn't the last one with a few matches moved: it's 560 new matches.

**More matches on the game now.** One set of 80 says little of a single map, so the same leagues were played with other seeds: all seven maps a second time, and Two fronts and The canyon a third.

| | The set above | A second | A third | Together |
|---|---|---|---|---|
| The demo map | 38, 35, 7 | 40, 33, 7 | | 78, 68, 14 |
| Back door | 38, 34, 8 | 36, 38, 6 | | 74, 72, 14 |
| Two fronts | 28, 44, 8 | 30, 41, 9 | 27, 45, 8 | 85, 130, 25 |
| Mesa | 40, 28, 12 | 34, 30, 16 | | 74, 58, 28 |
| Fords | 35, 35, 10 | 30, 41, 9 | | 65, 76, 19 |
| The canyon | 41, 30, 9 | 41, 24, 15 | 32, 36, 12 | 114, 90, 36 |
| Causeways | 30, 42, 8 | 31, 41, 8 | | 61, 83, 16 |
| The six turned maps | 222, 204, 54 | 212, 207, 61 | | 434, 411, 115 |
| All seven | 250, 248, 62 | 242, 248, 70 | | 492, 496, 132 |

Chance alone is worth about 12 wins either way on a map played twice and about 15 on one played three times.

- **Over all, the two starts are level**: 492 against 496 over the two full sets, and 434 against 411 on the six turned maps. (These tables are of the game before the last four of bot v4's faults were mended, 3k to 3n. With them mended Two fronts' twelve sets were played again, below, and one set on each of the other six, which come to 214 against 206 together: the demo map 36, 31, 13; Back door 33, 40, 7; Mesa 38, 31, 11; Fords 42, 29, 9; The canyon 30, 38, 12; Causeways 35, 37, 8. None is out by more than one set can say.)
- **No team leans by more than chance.** Zerg's 35 against 16 in the first set was 24 against 24 in the second. Over the two sets the widest is Covenant, 43 against 68, and with ten teams one that wide turns up by chance about one time in six.
- **A team's eight matches on a map are close to eight coin tosses.** Over the 149 such cells played on the game now, a cell is 1.1 times as far from even as tosses would put it, and the way a cell leans in one set says nothing of the next (over the 70 cells played twice the two sets go together by 0.06, where 1 is always and 0 is not at all). So one cell far out, or one team in one set, is chance. A lean worth chasing is one a map shows across its teams and across sets.
- **Two fronts leaned to its east start, and is level now that the causes are mended.** Start 2's side won 130 and start 1's 85 over the three sets. Nine more sets with other seeds made it 403 against 474 over twelve: start 1's side took 46% of the matches decided, where chance is worth about 30 wins either way. So it was real, and smaller than three sets made it look. Four faults of bot v4's were behind it (3k to 3n), and none of them is the map's.

  | Two fronts | Start 1's side, start 2's, neither |
  |---|---|
  | Twelve sets of the ten teams, 960 matches, on the game as it was | 403, 474, 83 |
  | The same twelve with bot v4's scouts mended ("Found while drawing them", 3k) | 399, 459, 102 |
  | The same twelve with orders at buildings mended as well (3l) | 417, 431, 112 |
  | The same twelve with all four mended (3k to 3n) | 442, 430, 88 |
  | Longbows against itself, 128 matches, as it was | 44, 84, 0 |
  | The same 128, mended | 62, 65, 1 |
  | Longbows with the two starts' numbers swapped, 128, as it was | 62, 66, 0 |
  | The same 128, mended | 64, 63, 1 |

  - **One team leaned for certain, Longbows**: 34 against 61 in the twelve sets, and 44 against 84 over 128 matches of its own. That's traced. Bot v4's scouts kept the map in squares counted from its north-west corner, which gave the scout sent east a quarter more to look at than the one sent west (3k). Mended, the same 128 come to 62 against 65, and Longbows' twelve sets to 43 against 53.
  - **With only the scouts mended the map as a whole leaned as it had**: 399 against 459, 46.5% where it was 46.0%. Every match plays out differently once the bot changes, so the two twelves are two samples of 960, and both said the same: together 802 against 933. Eight of the ten teams leaned east, Skyfleet the most (36 against 59), and Raiders leaned west (60 against 36).
  - **Orders at buildings were the next cause** (3l): bot v4 sent its armies to the east side of whichever main building they attacked, which is the mining line at the west base and the back wall at the east one. With the bot picking its own tile the twelve sets came to 417 against 431, 49.2%.
  - **Skyfleet's lean was to a player, not to a start** (3n): it was still 36 against 59 in those twelve sets. Player 2's bot thought a few ticks before player 1's in every match, and Skyfleet against itself went to player 2 in 157 of 254, whichever end player 2 sat at. Which bot thinks first is drawn for each match now, and the same 256 matches come to 125 against 130.
  - **With all four mended**: 442 against 430 over the twelve sets, 50.7% for start 1's side. No team is out by more than chance in it. The widest are Legion (40 against 55), Longbows (41 against 55), Raiders (55 against 41) and Covenant (54 against 40), two leaning each way and each about one and a half times what chance is worth for one team. Skyfleet is 50 against 46.
  - **Two teams have leaned the same way in each of the last three twelves, and that isn't traced**: Raiders to the west (60 against 36, 54 against 42, 55 against 41) and Legion to the east (41 against 55, 43 against 52, 40 against 55). Any one of those is within chance. The three share their seeds and aren't three fresh samples, so how much they say together isn't certain, but Raiders' 169 against 119 is more than chance would give if they were. Raiders against itself, as drawn and swapped, gave the west side 144 of 256 before 3n and 135 with it. So there may be something small left for those two teams, pulling opposite ways. What's known to be left and lopsided on this map is the game's own ("Open, for Henry").
  - What was ruled out on the way, on this map: plain mining is the same at both ends to the tick; with the scouts mended, Longbows' first five minutes are the same at both ends (22.6 workers made at each, 75 seconds of its main building idle at each); and blocks of units that are each other's image fight to a draw.
  - The first three sets' seeds were also played with the two starts' numbers swapped (109 against 107) and on the game before the last two changes (106 against 110). Three sets can't tell 46% from even, so neither says much now. Longbows' own matches say the swap matters, though: 62 against 66 swapped where it was 44 against 84 as drawn.
- **The canyon is within chance** over three sets, 114 against 90, though start 1's side led in the column before as well (46 against 26). Most of it is one team: Skyfleet won 18 from start 1 and 5 from start 2, and the other nine come to 96 against 85. With the starts' numbers swapped, one set: 33 against 40.
- **Causeways is at the edge of chance** over two sets, 61 against 83. **Fords is within it**, 65 against 76, the southern start ahead again. Mesa (74 against 58), the demo map (78 against 68) and Back door (74 against 72) are within it.
- **With the game's own ties made even** ("Found while drawing them", 3o to 3q; 2026-12-13) the leagues were played in their new form: of a team's eight matches on a map, four are on the map as drawn and four on the map with its two starts' numbers exchanged, so a start's wins and a player's are counted apart. One set on each of the six turned maps and four on Two fronts:

  | | Start 1's side, start 2's, neither | Player 1, player 2 |
  |---|---|---|
  | The demo map | 31, 37, 12 | 35, 33 |
  | Back door | 40, 29, 11 | 30, 39 |
  | Mesa | 29, 35, 16 | 31, 33 |
  | Fords | 32, 32, 16 | 37, 27 |
  | The canyon | 34, 32, 14 | 31, 35 |
  | Causeways | 36, 35, 9 | 42, 29 |
  | The six turned maps | 202, 200, 78 | 206, 196 |
  | Two fronts, four sets | 136, 149, 35 | 146, 139 |

  - **The starts are level and so are the players' numbers.** Chance alone is worth about 8 wins either way on one map's set and about 20 over the six. No map is out by twice its 8 on either count: the widest are Causeways by player (42 against 29) and Back door by start (40 against 29). No team is out by twice its own chance over the six maps, which is about 7: the widest is Footmen by player, 29 against 17. Two fronts' four sets were 31 against 40, 41 against 31, 33 against 39 and 31 against 39 by start: 136 against 149 together, where chance is worth about 17, and 146 against 139 by player. No team is out there either: the widest by start is Longbows, 13 against 19, and by player Legion, 11 against 20. Raiders and Legion, which had each leaned the same way through the last three twelves of sets, are 15 against 17 and 17 against 14 by start.
  - These leagues can't be laid beside the earlier ones match for match: every match plays out differently once a rule changes. What they say is that nothing was lost. What the change bought is under 3o to 3q: a lean of this kind now fails a test.
  - **Bot v4 is as strong as it was.** Against bot v3 with the same team on both sides, 32 matches a team on the demo map: 255 won, 43 lost and 54 neither, 80%, where it was 260, 58 and 34, 79%, on 2026-12-12 (before e to q).
- **With what bot v4 goes by made even as well** (3r; 2026-12-14), the same again: Two fronts over two sets, 66 for start 1's side against 74 with 20 neither, and 72 for player 1 against 68; Causeways over one, 37 against 35 by start and 37 against 35 by player. Chance is worth about 12 either way over the two sets and 8 over the one. Bot v4 against bot v3, the same 352 matches: 256 won, 43 lost and 53 neither, 80%. So it moved nothing in who wins, as o to q didn't: none of the ten was big enough to show in a league, which is why no league had found them.
- **Nothing found is evidence against a map.**

### Team by team

Every pair of teams twice, once from each start: 90 matches a map, 20 minutes each, on the game as it was before the last four of bot v4's faults were mended (3k to 3n). They haven't been played again since. A team's score is its wins and half its stalled matches, out of its 18 on a map and its 126 over the seven.

| | The demo map | Back door | Two fronts | Mesa | Fords | The canyon | Causeways | All seven |
|---|---|---|---|---|---|---|---|---|
| Bombard | 86% | 94% | 81% | 78% | 89% | 92% | 94% | 88% |
| Covenant | 72% | 75% | 67% | 72% | 75% | 69% | 78% | 73% |
| Raiders | 83% | 56% | 69% | 69% | 56% | 64% | 58% | 65% |
| Longbows | 64% | 67% | 58% | 58% | 56% | 53% | 56% | 59% |
| Tide | 56% | 47% | 72% | 67% | 56% | 50% | 58% | 58% |
| Skyfleet | 50% | 56% | 58% | 53% | 53% | 56% | 56% | 54% |
| Footmen | 39% | 50% | 33% | 47% | 61% | 47% | 56% | 48% |
| Legion | 39% | 44% | 50% | 42% | 44% | 56% | 33% | 44% |
| Zerg | 11% | 3% | 6% | 11% | 6% | 6% | 3% | 6% |
| Terran | 0% | 8% | 6% | 3% | 6% | 8% | 8% | 6% |
| Matches stalled, of 90 | 5 | 5 | 12 | 9 | 3 | 11 | 6 | 51 |
| Start 1's side won, start 2's | 46, 39 | 41, 44 | 42, 36 | 43, 38 | 45, 42 | 41, 38 | 43, 41 | 301, 278 |
| Matter gathered a minute, a team | 1451 | 1758 | 1787 | 1742 | 1709 | 1994 | 1531 | |

A cell is 18 matches, so chance alone is worth 20 points or so on one. These are leanings to try again, not findings. The same table was made before the rules were changed on 2026-12-13, and where the two disagree it says so below.

- **No map breaks the bot.** On every new map the ten teams between them gather more a minute than on the demo map (6% to 37% more, with more bases to take).
- **The siege team is first on every map**, open ground included: Bombard scores 78% to 94%, its two lowest on Mesa and Two fronts, the two most open. Having no one way in to sit across doesn't unseat it. Covenant is second over the seven (73%). Both tables say the same.
- **Terran and Zerg are last on every map** (11% at most): Brood War's two against eight teams built to the team points rules. Both tables say the same.
- **The order of the eight socket teams is the same in both tables but for Longbows**, which goes from sixth to fourth, past Skyfleet and Tide (54% before, 59% now).
- **Whether the climbers do worst where water does the walling isn't settled.** Raiders, whose whole army climbs, scored 44% on Fords and on Causeways before and 61% to 83% on the other five. Now it's 56% and 58% there, 56% on Back door too, and 64% to 83% on the other four.
- **Fliers score much the same everywhere**: Skyfleet, which only flies, has 50% to 58% (50% to 64% before). As bot v4 plays it, flying is worth no more on broken ground than on open.
- **Legion is the weakest socket team** (44%, and 43% before). Its worst maps were Mesa and Back door before and are Causeways and the demo map now, so a worst map of its own isn't shown.
- **51 of the 630 matches stalled**, most on Two fronts (12), The canyon (11) and Mesa (9).
- **Tried and not kept** (before the rules were changed): bot v4 counting a base as its own only if it's at least a tenth nearer its home than the enemy's, which leaves Causeways' pockets and Two fronts' middle base alone. Against bot v4 as it is, each team against itself, 160 matches a map: it won 74 and lost 70 on Causeways, and won 84 and lost 58 on Two fronts (58%, where chance alone is worth 7 points). Team by team it goes both ways: on Causeways Zerg won 13 and lost 3 for leaving the pocket, and Skyfleet won 3 and lost 10.

### Tick times

`ticktime` on two matches, bot v4 on both sides, each on the demo map and on Mesa, the biggest map at 144 × 104, on the game as it is now, the last of bot v4's mends in ("Found while drawing them", 3k to 3n). Terran against Zerg for 15 minutes has 378 units at once on the demo map and 208 on Mesa. Legion against Footmen, the biggest armies among the socket teams, has 352 at once on the demo map, where it ends at 10.4 minutes, and 371 on Mesa, where it ends at 11.4.

| | The demo map | Mesa |
|---|---|---|
| Terran against Zerg at normal speed with four helper threads, as the window runs: ticks over 20 ms | none (the longest 10.0 ms) | none (the longest 16.3 ms) |
| Legion against Footmen, the same | none (the longest 8.9 ms) | none (the longest 15.3 ms) |
| Either match, the same: ticks over 42 ms, a tick's whole time at normal speed | none | none |
| Terran against Zerg flat out with no helpers, as a league plays: ticks over 42 ms | 90 (the longest 118 ms) | 4 (the longest 57 ms) |
| Legion against Footmen flat out | 120 (the longest 240 ms) | 205 (the longest 257 ms) |

The biggest map adds no pause, and neither do the rule changes of 2026-12-13, which put a second pass in the pushing apart, nor bot v4's mends since. At normal speed nothing comes near a tick's 42 ms on either map, and the longest ticks are the game's own step, not a bot's turn: a bot's longest turn in the four was 6.2 ms and the game's longest step 15.1 ms. The four were measured at the same time on one machine, so if anything they're on the long side. Flat out, where a bot tries its fights itself, the long ticks are the bots': the game's own step is never over 13 ms. These aren't the matches measured before (every match plays out differently once the bot changes), so the figures aren't to be laid side by side with the earlier ones: before 3k to 3n it was 4, 1 and 1 ticks over 20 ms, the longest 22.0 ms and a bot's longest turn 9.5 ms; and before the rule changes 5 and 2 ticks over 20 ms on Mesa, none on the demo map, and the longest 21.9 ms.

**With the game's own ties made even** (3o to 3q; 2026-12-13) the same four matches were timed again, at normal speed with four helper threads. The machine had other work on it that day, so each match was played by the game as it was and by the game as it is at the same moment, and the two columns are to be read against each other and not against the table above.

| At normal speed: the longest tick, and ticks over 20 ms | The game as it was | The game now |
|---|---|---|
| Terran against Zerg, the demo map | 20.7 ms, 1 | 20.6 ms, 1 |
| Legion against Footmen, the demo map | 14.1 ms, none | 14.8 ms, none |
| Terran against Zerg, Mesa | 19.2 ms, none | 19.8 ms, none |
| Legion against Footmen, Mesa | 22.4 ms, 1 | 21.0 ms, 1 |

No tick of the eight is over a tick's 42 ms. The longest bot's turn is 9.8 ms as it was and 7.7 ms now, and the longest ticks are still the game's own step. The matches aren't the same ones (the new Legion against Footmen on the demo map has 575 units at once where the old had 352). Flat out, the game's own step took 7.0 s of the old Terran against Zerg on the demo map and 7.7 s of the new, over much the same number of units; movement and fights by themselves are within 4% (`tools bench-move 400 60`, `tools bench-fight 100`). The middle of each player's start is found once and kept, since a worker asks for it whenever it picks a patch.

**With bot v4 deciding alike from both ends for a whole match** (3r; 2026-12-14) the four were timed the same way again, the game as it was beside the game as it is at the same moment. The machine had heavier work on it that night than either time before, so these two columns too are to be read against each other only.

| At normal speed: the longest tick, and ticks over 20 ms | The game as it was | The game now |
|---|---|---|
| Terran against Zerg, the demo map | 28.1 ms, 9 | 23.3 ms, 8 |
| Legion against Footmen, the demo map | 24.6 ms, 9 | 23.4 ms, 4 |
| Terran against Zerg, Mesa | 30.4 ms, 44 | 31.7 ms, 34 |
| Legion against Footmen, Mesa | 29.5 ms, 40 | 27.0 ms, 24 |

No tick of the eight is over a tick's 42 ms, the game waited for no fight a bot had asked about, and the longest ticks are still the game's own step, which the work of 3r doesn't touch. The longest bot's turn is 14.3 ms as it was and 9.9 ms now.

It wasn't so at the first timing of 3r's work. Terran's turns on the demo map had gone from 2.1 s in all, the longest 7 ms and none over 10 ms, to 3.8 s, the longest 13.9 ms and 53 over 10 ms: still far inside a tick, and twice what they were. Both causes were in the builder's check that a building leaves big units a way out (3r says what they were), and with both mended the same match has 2.3 s of Terran's turns, the longest 9.9 ms and none over 10 ms. The mends change the time and nothing bot v4 decides: the match ends in the same state to the last unit with and without them, and so does a league of 80. Where a turn's time went was found by timing its parts (the builder, then the two halves of that check), not by reading.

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
3. **The two starts weren't even, and no cause found is a map's.** A team against itself should win as often from one start as from the other. It didn't ("How even the two starts are"), and the causes came out one at a time: three in the game's rules, one in how an attack is timed from its sprite, nine in bot v4, and one plain fault in the game. They were found one way. When both bots are the same and each plays as the other's image, a small steady edge decides nearly every match the same way, so a team that wins far more from one start than the other is pointing at something, and what it points at can be had by itself in a small test. The first four were Henry's to decide, and he decided them on 2026-12-13. All fourteen are mended or changed in the game now. The last four (k to n) were found on Two fronts, which leaned to its east start once the first ten were in. With them mended it's level: 442 against 430 over twelve sets, where it was 403 against 474. Things of the game's own that were seen on the way were left for Henry, and on 2026-12-13 he had them made even as well, with checks that catch the next one (o to q).

   *In the game's rules.* Changed, and in the game since 2026-12-13. Asked whether the three changes should go in, Henry: "Yes, all three."

   - **a. A unit came out of its building on the east side, whatever it was headed for.** A new unit went to the tile it could stand on nearest the middle of its building, and the search looked east first. On every map one start's matter is on that side and the other's isn't: workers alone for 90 seconds gathered 762 matter at one start and 738 at the other, on all seven maps. The start ahead is start 2 on the six maps that are turned half way round and start 1 on Two fronts, which is mirrored. *The change:* a worker comes out beside its building on the side nearest the resource it's sent to, and anything else on the side nearest the middle of the map (`Game::way_out`). Of two patches as near its building, a worker is headed for the one nearer the middle of the map. (As first written it was the first as the map lists them, the northern one for both sides, and on the six maps that are turned half way round start 1's first workers started a tile off the image of start 2's.) So on every map a side's first workers, the workers it makes and an Overlord come out where the other side's do, turned round or mirrored (`each_starts_units_come_out_where_the_others_do`). And the two starts gather the same to the last unit of matter, on all seven: with nothing made but workers, 762 after a minute and a half and 1734 after three minutes with Zerg's, 736 and 1864 with Terran's (`both_starts_gather_alike_on_every_map`).
   - **b. Units that overlap were pushed apart in the order they were made**, so the pairs within whichever side was made second always came last, and the side made first won an even melee. Two equal groups of Zerglings charging each other on an open field, each fight had from both sides of the field: the side made first won 352 fights and lost 142 at two a side, and won 389 and lost 208 at sixteen. In a match that side is player 1, whose base is made first: with player 2's made first instead, Causeways went from 51 wins against 25 for start 1's side to 36 against 36. *The change:* each player's own units are pushed apart first, exactly as before, and units of different players after, in the order they were made or the other way round as drawn from the tick (`World::separate`). The same fights come out 234 to 256 and 299 to 298 (`an_even_fight_doesnt_go_to_the_side_made_first`); a single player's crowd moves just as it did. (Tried first and dropped: drawing the whole order afresh every tick. It was as even, but it loosened a side's own clump, and from 98 places near the stage 4 one, 9 Mutalisks beat 3 Valkyries 64 times where they had 39.)
   - **c. A unit's neighbours were pushed apart cell by cell, the north-west cell first.** So a fight turned half way round wasn't the same fight. Two blocks of twelve, each the other's image, 200 fights a kind: Zerglings won 150 from the west and 45 from the east, Marines 70 and 130; along the line from north-west to south-east the north-west block won with Hydralisks 152 to 48, with Vultures 150 to 50 and with Goliaths 124 to 52. *The change:* a unit's neighbours are pushed apart in the order they were made, wherever they stand. Marines, Zerglings, Firebats and Goliaths then draw exactly, along all four lines across the field (`a_fight_turned_half_way_round_comes_out_the_same`).

   *In how an attack is timed.* Changed, and in the game since 2026-12-13.

   - **d. A sprite can be drawn to let fly sooner facing one way than another, and the game timed the attack by it.** Henry's rule ties attack timing to the art (2026-12-10: "the sprite you pick does matter very slightly for timing purposes"). The 2 × 2 beetle, as drawn, lets fly at once facing north, 2 ticks in facing south, south-east or east, and 5 ticks in facing north-east; in the air it's 7 ticks in facing south, 5 facing east and 2 the other ways. (The 1 × 1 beetle, the megabeast and the triceratops are drawn the same all round. The ostrich and the raptor aren't, and no team's unit is drawn as either yet.) Five of Terran's kinds are on the 2 × 2 beetle (the Vulture, Wraith, Valkyrie, Battlecruiser and Science Vessel), eight of Zerg's (the Hydralisk, Lurker, Guardian and Devourer among them), and one or two in most of the socket teams.
     - So equal groups on that beetle didn't fight an even fight across a line. With the three rule changes in, twelve against twelve, each block the other's image, 100 fights a line: Hydralisks went to the eastern block 76 times and never to the western, to the northern 52 against 18, to the south-eastern 76 against 24, to the north-eastern 82 against 18. Vultures went to the western block 100 times in 100, Wraiths to the southern 100 in 100, Battlecruisers to the north-western 100 in 100. The winner has one to three of its twelve left.
     - *The change* (Henry, 2026-12-13: "It's okay to lose a little faithfulness to the animation, the shot timing shouldn't depend on facing"): every attack, melee too, is timed by its sprite's east facing, the side-on one, whichever way the unit faces (the sim's `art::TIMED`; which facing is *Claude's choice*). The sprite picked still sets the timing. Every one of those fights is then an exact draw (`a_fight_turned_half_way_round_comes_out_the_same`, which has Hydralisks, Vultures, Wraiths and Battlecruisers in it now), and a Hydralisk's horn leaves as many ticks in facing each of the eight ways (`an_attack_is_timed_alike_whichever_way_it_faces`).
     - The picture keeps up. The window already played an attack so that its drawn strike or launch frame landed on the game's tick, and it still does, with each facing's own frame: it plays up to that frame slower or faster than drawn (`an_attack_shows_its_own_facings_launch_frame_whenever_the_game_lets_fly`). On the 2 × 2 beetle no facing is more than 3 ticks from its drawing, an eighth of a second. The furthest out of any sprite is the raptor's slash facing north: drawn landing at its second frame, it lands a third of a second later, when the east facing's fifth frame would.
     - In the leagues it moved less than those fights suggest. Tried first with a switch, on top of the rule changes as they then were: it changed Terran's, Zerg's, Legion's and Skyfleet's matches on every map and Raiders' and Covenant's on two of the seven; Footmen, Bombard, Tide and Longbows played the very same matches. Zerg against itself went from 30 wins for start 1's side against 20 to 23 against 25, Terran from 18 against 12 to 15 against 16, Skyfleet from 19 against 34 to 21 against 31, and all seven maps from 246 against 243 to 240 against 247. On a map that's turned half way round start 1's army mostly faces south-east and start 2's north-west, which on the 2 × 2 beetle on the ground was 2 ticks against 5.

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

   *In bot v4, found once the rest were in.* Mended 2026-12-13.

   - **k. Its scouts kept the map in squares counted from the north-west corner.** A scout of bot v4's goes round the squares worth seeing, six tiles a side: those within ten tiles of the enemy's first building and within seven of every building of the enemy's it knows. A map that isn't a whole number of squares across falls in them differently at its two ends. Two fronts is 128 tiles wide: its west base lay in four columns of squares and its east base in five, 16 squares to look at against 20. (Only the demo map, 96 by 96, is a whole number each way.)
     - So the scout sent east had a quarter more to look at, and saw more. Longbows against itself, the same player with the same draws sitting west in one match and east in another, 128 of each: 130 seconds in, the west side knew of 6.4 of the enemy's workers and 3.4 of its buildings, and the east side of 5.7 and 3.0.
     - Until the scouts arrive, 95 seconds in, the two ends of Two fronts can't be told apart: the same buildings begun in the same seconds and the same matter gathered, and plain mining with nobody playing is the same at both ends to the tick. From then on they can. A bot v4 that has seen the enemy's places for making an army tries a fight at home against the army it reckons they've made, and while it's told it would lose, it puts its army before its workers. Both sides were told so from about 130 seconds in, and the west side for longer: 13.1 of the seconds from 150 to 170 against 10.7. By 200 seconds the west side's main building had stood idle for 43 seconds to the east's 38, and it had made 12.6 workers to the east's 13.0.
     - Of 128 such matches the east side won 84 and the west 44. Longbows showed it most ("How even the two starts are").
     - *The mend* is in three parts, all from bot v4 on. The older bots keep their squares as they were.
       - **The squares are laid out from the middle of the map**, a line between two squares running through it each way, so a map that's its own image has the same squares at both ends. A square's middle then lies where four tiles meet, and the square counts as seen when all four are in sight (it was the one tile its middle fell in). Which squares are about a point is worked out the same way round from either end, and of two squares as good as each other the scout takes the one nearer the enemy's first building and then the one nearer the middle of the map, where it took the one further east (`the_scouts_squares_are_the_same_from_both_ends_of_every_map`).
       - **A square the scout has got right up to counts as looked at.** Low ground can't see up onto high ground, so a scout at the foot of a cliff never saw a square whose middle was on top. It gave the square up, was sent to it again at once (it was the square longest unseen still), and stood there for the rest of the match or until it was chased off. That was in bot v4 as it stood: over 126 trial matches, a scout stood for 15 seconds or more of the first three minutes in 2. With the squares moved and nothing else it was 12, since a middle where four tiles meet lies on a cliff's line far more often. Now it's none (`a_scout_doesnt_stand_under_a_cliff_it_cant_see_up`).
       - **The scout is sent to the nearest of those four tiles that it can stand on.** Sent to the point where they meet, it was sent to the south-east one of the four at either end of the map. And where that one is a cliff, the game sends a unit to the open tile nearest it, looking east first: up onto the high ground at one base, and out to the foot of the cliff at the other. On the demo map with the first two parts alone, one side's scout knew of 6.3 workers two minutes in and the other's of 4.9.
     - With all three, the same 128 pairs of openings on Two fronts: 6.4 workers known and 6.3, both sides told they couldn't hold for 11.9 of the seconds from 150 to 170, 39 seconds idle and 40, 12.97 workers made and 12.95. The scouts were uneven on the turned maps too, and are level there now: 130 seconds in, 7.5 workers known and 7.0 on the demo map before and 6.9 and 7.0 after, and 7.9 and 7.0 on Mesa before and 8.0 and 8.0 after.
     - In the leagues: Longbows against itself on Two fronts, the same 128 matches, 62 for the west side and 65 for the east where it was 44 and 84, and 64 and 63 with the starts' numbers swapped. Two fronts' twelve sets of all ten teams, 399 against 459 where it was 403 against 474: Longbows' part of the lean is gone and the rest isn't ("How even the two starts are").
     - *Claude's reading* of what it shows about the bot, which is left as it is: from 130 seconds each side's bot is told by a tried fight that it couldn't hold its base, against an army nobody has made yet, and its main building stands idle for more than half of the next forty seconds (some of them at its supply limit). On Two fronts the side whose scout had seen more was told so for longer. That's worth a look of its own.

   - **l. An order at a building ended on its east side, from both ends of the map.** Bot v4 aims every attack at the middle of the nearest enemy building it knows of, where nothing on the ground can stand. The game sends a unit ordered onto such a tile to the open tile nearest it, and of several as near, to the first of east, west, south and north (`Layer::nearest_open`). The middle of a building an even number of tiles wide is on the line between two tiles, and counts as the eastern one. So an army sent at a main building, four tiles wide, made for the tile against its east wall, whichever end of the map it had come from. A scout with no open tile in the middle of its square went the same way.
     - On Two fronts those aren't the same place. East of the west main is its mining line, between the building and its patches. East of the east main is the back of the base, seven tiles from the workers. So the army from the east arrived among the enemy's workers, and the one from the west behind the enemy's main building.
     - It was found by playing a match beside the same match on the map with the starts' numbers swapped, and stopping at the first tick one wasn't the other's image west to east. (That took a copy of the game with half a dozen things switched to go the same way from both ends, those under "Known" among them. It isn't in the game. With them Longbows' matches are each other's image for their first 92 to 147 seconds and Skyfleet's for 142 to 147.)
     - *The mend*, from bot v4 on: the bot picks the tile itself (`tactics::footing`). A ground unit ordered to a place it can't stand goes to the middle of the open tile nearest that place (the place itself, not the tile it's in), and of several as near, to the one nearest its own side's home, and then the one nearest the middle of the map. Every order the tactical layer gives goes through it. Fliers go where they're told. (`an_order_at_a_building_ends_on_the_same_side_from_both_ends`: on all seven maps, from every tile of a main building and from its middle, the two sides are sent to tiles that are each other's image. The same test has the game's own search still giving the tile east of each main on Two fronts.)
     - In the leagues, Two fronts' twelve sets with it: 417 against 431, where they were 399 against 459 with the scouts mended and 403 against 474 before. That's 49.2% of the matches decided for start 1's side, where it was 46.5% and 46.0%: level within chance, which is worth about 29 wins either way. (Twelve sets can't tell 49.2% from 46.5% for certain either. What's certain is the test.)
     - The game's own walk up to a building that a unit's been told to attack goes the same way (the unit is sent at the building's middle, through the same search), and so does a player's order onto a building or a cliff. That's the game's, and Henry's ("Open, for Henry"). It was tried in a copy of the game, with the search made from the place ordered and looking toward the units ordered: six of the twelve sets came to 226 against 202 with it and 217 against 211 without. Six sets can't tell those apart.
   - **m. A pair of units closed up on its western one.** An army measures from the unit of its own nearest its middle, and closes up on it when it's strung out. The middle was rounded down, so of two units, as near the middle as each other, it was always the one to the west or north: the one in front for a pair come from the east and the one behind for a pair from the west. From bot v4 on the middle is exact and a tie goes to the unit nearer home (`a_pair_of_units_gathers_on_the_same_one_from_both_ends`). It's too small to show in a league: Skyfleet's and Raiders' matches against themselves (n) came out within 2 wins a cell with it and without.
   - **n. Player 2's bot always thought first.** A match's two bots think on different ticks, so that no tick has both to wait for: what each knows and what its army does three ticks apart, and what it builds five ticks apart. It was player 2's bot that came first, every time.
     - That's a lean to a player and not to a start, and a league can't tell the two apart: player 1 always sits at start 1. Skyfleet leaned east the most on Two fronts, in all three twelves (41 against 55, 36 against 59 and 36 against 59). Against itself, 128 matches on the map as drawn and 128 with the starts' numbers swapped, it was player 2 that won, at either end:

       | Skyfleet against itself on Two fronts | As drawn: player 1 (west), player 2 | Swapped: player 1 (east), player 2 | Player 1 won |
       |---|---|---|---|
       | As it was, with l and m in | 52, 74 | 45, 83 | 97 of 254 |
       | Each bot on the other's ticks | 74, 54 | 72, 55 | 146 of 255 |
       | Both bots on the same ticks | 72, 56 | 59, 69 | 131 of 256 |
       | Which has which drawn from the seed (the mend) | 60, 67 | 65, 63 | 125 of 255 |

     - So the bot that thought first won 303 of 509. How so little tells: its first worker is begun five ticks sooner, and it has gathered 13 more matter by two minutes (1010 against 997). The rest is a look taken every four seconds. A bot v4 reckons every four seconds whether it could hold its base against what the enemy could have made by then, and one with no army and none on the way is told it couldn't the moment the enemy could have made anything. In the match traced that moment came between tick 2706, when player 2's bot looked, and tick 2709, when player 1's did. Player 1's bot was told at once, 113 seconds in, put its army first and began a third Hangar. By player 2's next look it had a unit on the way, the fight was tried, and it wasn't told until 126 seconds. Over 128 openings each (64 matches as drawn and 64 swapped, bot v4 before l to n), player 1 had a third Hangar begun by two minutes in 34 and player 2 in 6, and at eight minutes player 1 had 44.4 workers to player 2's 49.6.
     - *The mend*: a match between two bots v4 draws from its seed which of them thinks on which player's ticks (`Setup::start`, `Bot::think_on`; `two_bots_v4_draw_which_of_them_thinks_first`). A person's side is such a bot in its army's decisions, and is drawn with the bot it plays against. Against an older bot each keeps its own player's ticks. The two still think on different ticks, so no tick is longer for it. In any one match one bot still thinks first. It isn't the same player's every time, so a league no longer leans with it.
     - With it, Skyfleet's 256 come to 125 for player 1 and 130 for player 2. Raiders' 256, which leaned west before it (78 against 50 as drawn and 62 against 66 swapped: 144 for the west side), come to 67 against 61 and 60 against 68: 135 for the west, within chance.
     - Putting both bots on the same ticks would take it out of a single match too. That isn't done: a tick would then have both bots' thinking in it ("Open, for Henry").
     - *Claude's reading* of what it shows about the bot, which is left as it is: the side told sooner that it couldn't hold its base is the side that lost more. The alarm is against an army nobody has made yet (as under k), and answering it a few seconds sooner cost five workers by eight minutes. That's worth a look of its own.

   *In the game's own ties, and in how bot v4 reads the map.* Changed 2026-12-13. After n, Henry: "That was quite a lot of work to trace down those E/W and player 1/2 discrepancies. Can we help future us not create more such discrepancies in the future?" Asked whether to build three guards and make the game's own tie-breaks even as well: "Yes, all of it". The guards and the rules are in [`design/even-sides.md`](../design/even-sides.md). This is what was changed, and what the guards found on their first day.

   - **o. Four ties the game broke by the compass, it breaks by where things are.** These are the four put to Henry.
     - **An order onto a tile a unit can't stand on** went to the open tile nearest that tile, and of several as near, to the first of east, west, south and north (l). Now it's the open tile whose middle is nearest the place ordered, and of several as near, the one that's least far for the units ordered, and then the one nearest the middle of the map (`Layer::open_near`). A place exactly on the line between two tiles, as the middle of a main building is, counts as in both. So a right-click on a building sends ground units to the side they're coming from, where it was the east wall from anywhere (`a_unit_sent_where_it_cant_stand_goes_where_its_twin_would`).
     - **The worker sent to put up a building** is the one nearest the building's middle, where it was the one nearest its north-west tile (`the_worker_nearest_a_buildings_middle_puts_it_up`).
     - **A side's first workers each start on a tile of their own** beside the main building: the best way out toward the patches for the first, the next best for the next (`Game::ways_out`). They all started on one tile and were split apart north and south at both starts, which on a map turned half way round isn't the same thing at both.
     - **Of two ways round as long as each other** a unit takes the one whose next tile is nearer where it's going, then nearer where it stands, then nearer the middle of the map (`terrain::downhill_toward`). It was the first of east, south, west and north. With that put back for a moment, a unit on Two fronts and its twin step to tiles that aren't each other's image (`a_unit_takes_the_way_its_twin_would`).
   - **p. Five more ties of the same kind showed as soon as a match could be played beside its image, and are changed the same way.** Listed for Henry, and asked whether to push with them in or which to take out: "Yes, push" (2026-12-14).
     - **A worker choosing between two patches as good as each other** took the first as the map lists them, which is the northern one at both starts. Once the first workers stood on tiles of their own, Drones making Drones for 90 seconds gathered 684 matter from one start and 763 from the other, on all six turned maps. Now it takes the one with fewer workers at it, then the one nearer the middle of the map, then the one nearer its own start (`Game::pick_node`), and both starts gather the same again (`both_starts_gather_alike_on_every_map`, and `a_sides_first_units_start_and_stay_as_their_twins`: every unit where its twin is for the first 100 seconds, Terran and Zerg, on all seven maps).
     - **Units exactly on top of each other** were split along a compass direction drawn from their numbers. Now it's along the line out from the middle of the map, the one made later going outward.
     - **Nothing stands exactly on the line between two tiles.** A unit's tile is its place rounded down, so a unit exactly on a line is in the tile east or south of it, and its twin, on a line too, is in the tile that isn't the twin of that. The two went different ways from there. Now a step or a push that would land on a line stops a sub-pixel short of it, a 256th of a pixel (`terrain::short_of_lines`), and a straight walk is tested on the side of each line it comes from.
     - **A unit's way out of its building, and the patch a worker is headed for, break their last tie by the unit's own start.** A main building on the line through the middle of a turned map has two ways out that are each other's twins, and nothing about the map tells them apart.
     - **The older bots call the same searches**, so their matches changed too and their pinned matches are played again. Their own code is as it was: with the old bot code on the new game the thirteen pinned matches come out the same as with the new.
   - **q. Bot v4 read the map by the compass, and now each side reads it its own way round.** Played beside its image, every team's match had parted from it by 43 seconds, where bot v4 chooses the tile for a building (Swarm's by 7).
     - **Its buildings went round a tile just east of the middle of its main building**, ring by ring from a corner by the compass. Now the rings are measured from the building's true middle and gone round in the side's own order (`frame::ring`).
     - **Each side reads the map its own way round** (`bot::frame::Frame`): the side whose home is farther west reads it as drawn, and the other reads its image. The order that tiles and places are gone through, the last key of every sort, which tile a point on a line is in, and which way a middle is rounded all go by that. It's from bot v4 on (`Intel::alike`); the older bots are as they were.
     - **The middle of a group of places was rounded toward the north-west** in six more spots than m's: where an army stands at home, where the enemy's bases are, where a shy scout backs off from. It's a sub-pixel, and a sub-pixel parts two matches for good.
     - **"Three tiles south of home"**, where its paths to the enemy start, and the lap its scout walks round the enemy's main building, were the same way up by the compass for both sides. And where it looks for an enemy it has lost was a list in the map's own order.
     - As each was mended the first of 38 matches to part from its image moved later: 43 seconds, then 55, 61, 120 and 153.
   *In what bot v4 goes by, found by having the bots say it.* Changed 2026-12-14. About half the matches still parted from their images between two and a half and five minutes in (q). Asked whether to trace that, Henry: "Alright, we've come this far, trace it, but hopefully it's something intended? I mean, there are legitimate reasons why mirror matches aren't just perfect mirror images, right?" In a match that's played there are: each player's luck is its own, which bot thinks first is drawn, and five of the seven maps aren't quite their own image (1). This check has none of them. Both matches have the same seed, and Two fronts and Causeways are exactly their own image, so whatever parts a match from its image there goes by the compass, by a grid's corner or by a rounding. Nothing found was meant.

   - **r. Ten more: nine of bot v4's, one of the game's.** All 66 of the 114 matches that parted inside five minutes parted at an order a bot gave, none at a step of the game's.
     - **The check was made to look deeper first.** It compared where units and buildings stood, so a decision showed when a unit had walked somewhere else: seconds or minutes after. Now it compares everything the game keeps (orders, targets, cooldowns, timers, queues, patches, shots in the air, what each player sees), twice a tick, after the game's step and after the bots' orders. And the bots say what they went by as they go (`bot::trace`: what a bot knows of the enemy, what its builder means to do, what its army's doing and why, each fight it tries and the answer), and those are compared too, places read as each side reads the map. A difference is named at the decision, in the bot's own words.
     - **Of two enemies as good to shoot, a unit shot the north-western.** It took the first it came to, and came to them as a grid of squares is looked through from its north-west corner (`Near::within`). Now it's the one made first. About 45 of the 66.
     - **An army sent to a place exactly on the line between two tiles** went to the place from one end of the map and to a tile's middle beside it from the other (`footing`): the place's tile was taken rounding down. A place on a line is in both tiles now, as the game has it.
     - **Each bot reckoned the other's income differently**, and so how big an army it could have: by a twelfth, 165 seconds into Zerg against itself on Two fronts. It counts the patches within ten tiles of the enemy's bases (`Tactics::tally`), and measured between the middles of middle tiles, which for a building or a patch an even number of tiles across is the eastern or southern one. A patch just ten tiles off counted from one end and not from the other. True middles now.
     - **A building was refused at one end of a map where its twin was allowed at the other**: bot v4 doesn't put a building where it would shut big units in (`Ways`), and it worked out where they come out looking east first, from the building's middle tile. Four teams with big units put a building up two tiles off its twin's place on Causeways, four minutes in. Now it's the open tile nearest the building's true middle, as the game has it.
     - **Units that don't fight stood on a different tile behind the army**, and a threat and a waiting place were in a different tile, wherever the spot was exactly on a tile line: the middle of a main building is (`Intel::tile_of` in `behind`, `threat_at` and the waiting place). And a waiting place exactly on a building's edge was inside the building on its west and north edges and outside on its east and south (`in_or_on`): Skyfleet's army on Causeways.
     - With those six, all 114 were their images' for five minutes. Whole matches of 20 minutes next: 93 of 114, the first parting at 6 minutes 50, and three more causes.
     - **A bot forgot a razed building sooner from one side than the other.** It forgets an enemy building when where it stood is in view and it's gone, and looked at the building's north-west tile: the near corner from the west, the far one from the east. One bot still had it down as standing and chose its next target by it. 18 of the 21. Any tile of where it stood will do now.
     - **A fight tried from one end of the map was turned over, and from the other it wasn't.** Bot v4 turns every fight it tries the same way round, the enemy to the south and east (`Trial::the_same_way_round`), going by the two sides' middles as whole numbers. Two middles a sub-pixel apart north to south were level from one end and not from the other. Twelve Zerglings a side, level to a sub-pixel: one end was told it would win with 29 of its 300 left, and the other that it would lose with 8 of the enemy's left. Now the middles are compared as they are, and when they're exactly level it's the side of the map the asker's on that says. Beside it, and found by reading: an army imagined for such a fight was laid out south-first when the enemy was exactly level with it (`Tactics::placed`); it's as the side reads the map now.
     - **The game's: a unit that needs room round it, made in a building on the line down the middle of a map, came out on the north-western of two tiles as good.** A Hatchery on the middle base of Two fronts put its Hydralisks out west of the line for both sides, 13 minutes in. It's 3p's last tie in a unit's way out (the unit's own start), which hadn't been given to units that can't stand beside a building (`Game::way_out`, `Layer::open_near_of`; `a_unit_made_on_the_middle_line_comes_out_on_its_own_sides_side`). 2 of the 21. It's the one change to the game here: "Open, for Henry".
     - **Each has a test** that asks the decision of both sides and fails with the old way put back: `the_enemies_near_a_place_come_in_the_same_order_from_both_ends`, `an_order_onto_the_line_between_two_tiles_ends_alike_from_both_ends`, `each_sides_bot_reckons_the_others_income_the_same`, `a_building_shuts_big_units_in_alike_from_both_ends`, `healers_stand_behind_the_army_alike_from_both_ends`, `both_sides_see_a_building_is_gone_from_as_far_off`, `an_imagined_army_is_laid_out_alike_from_both_ends`, and the level groups in `each_players_bot_is_told_the_same_of_a_fight`.
     - **Bot v4's turns got longer on the way, and that's mended.** Both causes are in its builder's check for big units' ways out. Big units really come out toward the middle of the map, which is the side bot v4 builds on, so more of the tiles it tried were refused (a third; it was 28% on the demo map and 8% on Mesa), and every tile tried went over the whole map. And a turn that looks for places for ten buildings worked out the map's open stretches afresh for each, which Terran's match on the demo map now came to late on and hadn't before. Terran's longest turn at normal speed went from 7 thousandths of a second to 14. Now each tile is walked from toward the goal until it meets it (`Ways::joined`, which says what going over the whole map says: `the_quick_way_out_says_what_the_whole_map_says`), and what's worked out about the map is kept for the turn (`Builder::ways`). Neither changes an answer: a league of 80 matches comes out the same to the line with and without them. The times are under "Tick times".
     - The bots below v4 are as they were: every change is from level 4 up, and their pinned matches come out the same.

   *Found after units began to stand still to strike.* Changed 2026-12-20.

   - **s. A path whose goal was built on made for the open tile nearest it, and of two as near, the first by the compass.** When a building goes up, every path in use whose goal tile is now taken makes for the open tile nearest that goal (`World::set_blocked`), and it asked with nothing to break a tie by but the middle of the map and then `(y, x)`. A goal in the corner of Causeways, on the map's diagonal, has the tiles east and south of it as near and as near the middle: one side's path took the east one and its twin's the north one, which is the twin of west. Now it asks as a group's order does, nearest the units on that path (`Layer::open_near`). Gleaners on Causeways parted from its image at 4 minutes 50 and Bombard at 16 minutes, the first two whole matches to part since 2026-12-14, once standing still to strike had changed where things stood. With it, both are their images' to the end, and `a_path_built_on_makes_for_the_nearest_open_tile_alike_for_twins` fails with the old way back.
   - **What holds now.** Every team in `data/teams`, and Terran and Zerg, bot v4 at both starts, on Two fronts and Causeways (the two maps whose ground is exactly its own image, 1): over three seeds all 114 matches are their images' for a whole match of 20 minutes, or until it's won (2026-12-14, and again on 2026-12-20 with s mended). That's the game's state, the bots' orders and what the bots say they went by. (Before r, with only places compared: all 114 for 147 seconds or more, and 51 for five minutes.) With the two players' numbers exchanged, each side keeping its start, 228 of 228 on four maps are the same for the first minute, which is until the scouts arrive. Both are tests now (`a_match_and_its_image_are_the_same_for_two_minutes`, `a_side_plays_the_same_with_either_players_number`), and `tools mirror` plays any match that way and says the first tick and unit that differ.
   - **It moved nothing in who wins**, which was level already: the leagues are under "How even the two starts are". What it buys is the check. A new lean of this kind now fails a test that names the tick, where each of a to n took a league or several to find. And two different teams' matches are their images' too: five pairs (Terran and Zerg, Footmen and Longbows, Bombard and Skyfleet, Legion and Raiders, Covenant and Tide), 30 of 30 for a whole 20 minutes (`tools mirror --against`).
   - **One test's own fights weren't a fair sample**, and that's mended in the test. `an_even_fight_doesnt_go_to_the_side_made_first` has 300 pairs of fights, each exactly its own image until something tells the sides apart, and the first thing that does is the draw of which way round different players' units are pushed apart (b). That draw comes from the tick, every fight began at tick 0, and so every fight had the same run of draws and leaned the way that run happened to. Until nothing stood on a tile line, a fight stopped being its own image sooner and this didn't show. 3,000 fights at sixteen a side went 1,637 against 1,359 to the side made first with the draw as it is, 1,413 against 1,565 with it taken from other bits of the same number, and 1,510 against 1,472 with each fight begun at a tick of its own, which is what the test does now. In a match fights begin at any tick.

   *Known, and left as they are:*

   - A match's two bots think on different ticks of the second: three ticks apart, and five for the part that builds. Which of the two comes first was always player 2's bot, and is drawn from the match's seed now (n). Putting both on the same ticks is left: it would put both bots' thinking in one tick.
   - A unit with nothing to shoot at looks for a target every sixth tick, on a tick set by its number, and what a player can see is worked out every fourth. A Mortar's volley lands the moment it fires, so of two equal lines of Mortars the one whose units look first wins outright: ten a side, each line the other's image, 40 fights in 40 to the side made second along the compass lines and 27 and 28 in 40 along the diagonals, whichever player's it was and whichever side of the field. With every unit looking on the same tick, 24 and 30 of the 40 along the compass lines are draws. In a match a unit's number doesn't go with its player, so it's luck and not an edge. It's a lot to hang on one tick, though: a thing to know about a unit whose whole attack lands at once.
   - The bots before bot v4 were left as they were, so that their old results could be played again (they're only in the git history since 2026-12-26): their scouts keep their squares counted from the north-west corner and stand under cliffs (k), and they place their buildings and round their middles by the compass (q). Bot v3 against itself parted from its image inside a minute. One sign of it: on the demo map the rush beats bot v1 in 1 match of 8 from start 1 and in 5 of 8 from start 2.
   - Five of the seven maps' ground isn't exactly its own image, by design (1), so on those a match parts from its image when a unit first walks by a north-facing cliff. The whole-match checks play Two fronts and Causeways; single decisions and openings are checked on all seven.
   - Seven other searches for the open tile nearest a place still have nothing to break a tie by but the middle of the map and then `(y, x)`: a unit put out of a new building, or made or changed into a kind where it can't stand (`World::set_blocked`, `World::spawn`), which ground a unit that's been pushed off any counts as on (`game.rs`), and three paths bot v4 plans (`build.rs`, `tactics.rs`). None has parted a match from its image (s was found the same way: by a match that parted).
   - Which way round different players' units are pushed apart is drawn from the tick alone (b), so two fights begun on the same tick get the same run of draws. It evens out over a match's fights, and it tripped a test whose fights all began at tick 0 (above).

   *Were on that list until 2026-12-13, and are changed now (o to q). As they were written then:*

   - The game's own route-finding takes the first way by the compass where two are as long, as the bot did in h. On Causeways a unit sent out of a main is choosing between two causeways that way.
   - Bot v4 puts its buildings round a tile just east of the middle of its main building, starting each ring at a corner drawn at random. Its bases and its energy buildings are each other's image between the two players; its other buildings aren't.
   - A unit that comes out exactly on top of another (a second Overlord where the first still hangs) is split from it along a direction drawn from the two units' numbers, which isn't its twin's on the other side. For most units it doesn't go with a player. **For a side's first workers it goes with the start, on a map that's turned half way round** (found 2026-12-13, while checking k on the other maps):
     - A side's first four workers all start on one tile beside its main building and are split apart north and south. Both sides' are split the same way up by the compass, where on a turned map the twin of north is south. So the four pair off with the patches differently at the two starts, from the first tick. With nobody playing, both starts have gathered the same by a minute and a half, as measured before, but start 2's loads come in sooner on the way: it's one load of 8 ahead at 20, 30, 60 and 100 seconds, on the demo map and on Mesa alike. On Two fronts, mirrored west to east, north is north for both and the two starts are the same to the tick.
     - Bot v4 turns that into seconds. Longbows' bot puts up its first Garrison when it has the 40 for it and the 60 for its next worker besides. In the opening traced, start 2's side has exactly 100 at 66 seconds and start 1's has 84, so start 1's buys the worker and waits for the Garrison. Over 128 pairs of openings on each of the demo map and Mesa, the same player with the same draws at one start and then the other: start 2's first Garrison begins at 67 seconds in the middle opening of the 128 and start 1's at 75, as both sides' does on Two fronts. By 200 seconds start 1's main building has stood idle for 52 seconds to start 2's 44 on the demo map and 51 to 42 on Mesa, and by five minutes start 1 has made one worker fewer (19.8 against 20.8, and 20.4 against 21.5). It was so before k was mended as well.
     - It isn't known to tell in who wins: the six turned maps were level over two sets ("How even the two starts are"), and it's one team's build order measured here. It's the game's, and so Henry's to decide: "Open, for Henry".
   - A unit ordered to a tile it can't stand on is sent to the open tile nearest it, and of several as near, to the first of east, west, south and north (`Layer::nearest_open`). The middle of a building an even number of tiles wide counts as the eastern of its two middle tiles, so an order at a main building ends on its east side. That's what took bot v4's scouts onto the high ground at one base and out of the other (k) and its armies round to the east of both mains (l); the bot now picks the tile itself. The game's own walk up to a building it's told to attack, and a player's order onto a cliff or a building, still go that way.
   - In a league player 1 always sits at start 1, so a league by itself can't tell a start from a player's number. A map's copy with the starts' numbers swapped, given to `--map` as a file, tells them apart (n).
   - Bot v4 rounds the middle of a group of places down, toward the north-west, in a few more spots than m's: a sub-pixel or three, in where a shy scout backs off to and the like.
   - The worker the game sends to put up a building is the one nearest the building's north-west tile, not its middle (`Game::order_build`; the worker sent to carry on a building is the one nearest its middle). Seen in the code while tracing k, and tried with the middle in a copy of the game: every figure of the openings above came out the same.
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
- **Keep energy off the far side of a cliff or a river from a base.** A worker carries to the nearest drop-off as the crow flies, and the bot builds on the node nearest a base as the crow flies, out to 24 tiles. The tool lists the nodes that are near a base that way and a long walk from it.

- **If a map's ground is exactly its own image, say so in the tests.** Two of the seven are (Two fronts and Causeways), and a match on one of those can be played beside its image to the tick, which is how a tie broken by the compass gets caught ([`design/even-sides.md`](../design/even-sides.md)). A turned map with a north-facing cliff anywhere isn't, by the rule above. A new map that is goes into `a_match_and_its_image_are_the_same_for_two_minutes`.

The tests play a match on every map file in this folder (`every_map_in_the_maps_folder_can_be_played`), so a draft left here is tried before it's one of the game's.

## Open, for Henry

- **Two fronts' lean to its east start is traced**: it's level now, 442 wins against 430 over twelve sets where it was 403 against 474 ("How even the two starts are"). Four faults of bot v4's were behind it and are mended (3k to 3n): its scouts' squares, where its orders at a building ended, which of a pair of units an army gathers on, and which bot thinks first. None is the map's.
- **The game's own ties are even now, on Henry's "Yes, all of it"** (3o): orders onto blocked tiles, the worker sent to build, the first workers, and routes. **Five more of the same kind were changed with them** (3p): a worker's choice between two patches as good as each other; how units exactly on top of each other are split; nothing standing exactly on the line between two tiles; the last tie in a unit's way out of its building; and the older bots' matches, which changed with all of these. Each was needed before a match and its image stayed the same past the first minutes. Asked on 2026-12-14 whether to push with the five included, or which to take out, Henry: "Yes, push".
- **What parted half the matches from their images after two and a half minutes is traced** (3r), on Henry's "trace it, but hopefully it's something intended?": none of it was. Ten causes, nine in bot v4 and mended there. **One is the game's, and changed without his being asked about it by itself**: a unit that needs room round it, made in a building on the line down the middle of a map, comes out on its own side's side of that line, where it was the north-western of the two tiles for both sides. It's the rule 3p already has for a unit's way out, given to the units it had missed. All 114 matches are their images' for a whole 20 minutes now ("What holds now").
- **A path whose goal is built on breaks its tie the same way from both sides now** (3s, 2026-12-20). **It's the game's, and changed without his being asked about it by itself**, under the rule that no tie goes by the compass: of two open tiles as near the taken goal, the one nearer the units on that path, where it was the first by `(y, x)`. It parted two whole matches from their images once units stood still to strike, and all 114 are their images' again with it.
- **How long a wait a taken patch is goes by the same drop-off from both sides now** (2026-12-24). **It's the game's, and changed without his being asked about it by itself**, under the same rule: a worker that carries reckons that wait from the drop-off nearest the patch, and of two whose middles are as near it's the one whose wall is nearer, where it was the one farther west for both sides. A test shows it (`a_patch_between_two_halls_is_as_far_from_them_as_its_twin`); none of 96 matches of drafted decks parted from their images there ([`design/even-sides.md`](../design/even-sides.md)).
- **Which of a match's two bots thinks first is drawn for each match now** (3n), where it was always player 2's. Both on the same ticks would take even that out of a single match, and would put both bots' turns in one tick: at normal speed a bot's longest turn is 6 ms and the game's own step 15 ms, of a tick's 42 ("Tick times"), so there's room for it there, and less on a slower machine or at a faster speed. Left as it is: it weighs a longer tick against an evenness nobody playing would see, and that's Henry's.
- **A league says a start's wins and a player's apart now** (`tools league --same`: half of every pairing's matches are on the map with its starts' numbers exchanged), and marks either when it's past chance. It was Claude's to do, and is done.
- *(Seen in bot v4; bot v5, the one there is now, hasn't been measured for it.)* **It's told it couldn't hold its base against an army nobody has made** (3k, 3n), from about two minutes in, and the side told sooner loses more. It's the bot's, and Claude's to look at next to the other bot work.
- **On Fords the southern start won a little more** before the last two changes: 56% over the map and three copies of it. On the game before the ties were made even the map itself was 65 against 76 over two sets, the southern start ahead again and within chance. With them even, one set in the league's new form: 32 against 32. It may have been chance.
- **An even fight of Mortars goes outright to whoever fires first**, by one tick (3, "Known"). It isn't a matter of the starts. It's something to weigh when the siege team is looked at: its whole volley lands at once.
- **A worker's drop-off, and the bot's next energy node, are still the nearest as the crow flies** (2). The six maps are drawn so that neither bites.
- **Causeways' pocket bases are no one's**: 78 tiles on foot from one main and 79 from the other. Bot v4 took the one past its third (bot v5 hasn't been looked at for it). Zerg does far better leaving it and Skyfleet far better taking it ("Team by team"), so when a base that near the enemy is worth taking is something for the bot to learn, team by team.
- **The demo map's main lets out a front of 3**, where the six let out 5 or 7. Widen it, or keep it as the tight map of the seven?
- **Every main of the seven is on a plateau or an island.** A main on open low ground behind two gates isn't drawn.
- **One map is mirrored (Two fronts) and six are turned half way round**, and both kinds are level in the league's new form, with the game's ties even: 202 against 200 over the six, 136 against 149 over four sets of Two fronts ("How even the two starts are"). What follows is as it was written before that. The six turned maps are level: 434 wins for start 1's side against 411 over two sets before the last four of bot v4's faults were mended, and 214 against 206 over one set since. The mirrored one leaned to its east start until they were mended, and is level now (above). Before the rules were changed each kind favoured a start: start 2 on a turned map (192 against 237 over the six), where the 3% more it gathered outweighed player 1's edge in a melee, and start 1 on the mirrored one (48 against 24), where the two pulled the same way.
- **The names** of the six are Claude's.
- **The map veto** ("remember we'll have a map veto feature eventually") isn't started. The test match's MAP row opens on RANDOM.
- **Swimming**: no resource on the six is in water, so nothing on them needs a swimmer.
