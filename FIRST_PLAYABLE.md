# First playable: build plan

The plan for the first version of Auto-RTS that Henry can play. Written by Claude on 2026-12-04, from the decisions in [`design/design.md`](design/design.md).

**To run a stage:** open this repository in Claude Code and say "Do stage N of FIRST_PLAYABLE.md". Each stage ends with checks; don't start a stage until the one before it passes them.

**Before stage 6** (the bot's brain), stop and let Henry switch the model to Fable.

## What the first playable is

A 1v1 match on the demo map ([`maps/README.md`](maps/README.md)): Terran against Zerg, the player against the bot. It's the experiment Henry chose to try first.

- **The player** places buildings and queues units and research: the build order, and nothing else.
- **Bot-run units:** the bot's tactical layer runs every unit on both sides: fighting, moving, using abilities, and pulling workers away from danger.
- **Worker jobs:** when the player queues a worker, they choose whether it gathers matter or energy, and they can switch it later from the selected worker. The bot sends a worker to build whatever the player places.
- **The opponent:** the same bot, with its own build-order layer playing the other side. So the player replaces the bot's build-order layer, and nothing else.
- **Winning:** a side wins when it has destroyed all of the other side's buildings.
- **Factions:** modeled on Brood War's Terran and Zerg: [`design/terran.md`](design/terran.md) and [`design/zerg.md`](design/zerg.md), under the conventions in [`design/factions.md`](design/factions.md).
- **Art:** a full attempt, with facings and animations, from whichever sprite route passes Henry's eye ([`design/art.md`](design/art.md)).

**Not in the first playable:**
- the blueprint editor;
- the scorecard, goldfish and test-fight valuation;
- live and asynchronous PvP;
- music;
- the bot ladder past the first reference bots.

## Choices this plan makes (Henry can change any of them)

**Technology**
- **Language:** Rust, in this repository, as a Cargo workspace:
  - `sim`: the deterministic simulation, with no graphics;
  - `bot`;
  - `client`: window, rendering, input and UI;
  - `tools`: the headless match runner and the data checker.
- **Window and pixels:** `winit` with `pixels`, or a similar crate that gives an integer-scaled pixel buffer on Windows. The stage 0 session picks the exact crates and versions.

**Screen**
- **Size:** 960×540, as Henry leaned. It's scaled by the largest whole number that fits (2× on 1080p, 4× on 4K), with black bars around any remainder.
- **Palette:** one shared 256-color palette. The game's own colors are below 96, and the sprites' 160 are from 96 up. Since 2026-12-17 a map's art keeps 64 colors of its own beside these (Henry, shown a strict 256 beside it: "Keep as is"; [`design/terrain.md`](design/terrain.md#in-the-game-2026-12-17)). Each side has its own ramps for a unit's team band and its two main colors, which a player picks (2026-12-09, [`design/sprite-format.md`](design/sprite-format.md)).
- **Scanlines:** none.

**Simulation**
- **Tick rate:** 24 ticks a second, close to Brood War's Fastest speed. Rendering draws once per tick.
- **Determinism:** positions are fixed-point and every random choice comes from a seeded generator. The same seed and the same orders always give the same match, so replays, bug reports and bot comparisons repeat exactly.
- **Speed:** the simulation must run headless at least 100× real time with 400 units, so the bot can be tested over thousands of matches.

**Data and maps**
- **Data:** each faction is a TOML file in `data/`, converted from the faction drafts, plus `data/rules.toml` for shared numbers: the tick rate, building defenses, mana regeneration and so on.
- **Maps:** text files in `maps/`, like `maps/demo.txt`, with resource amounts in a small TOML file beside each.
- **Sprite sizes:** each sprite gets a canvas by unit size: small 32 px, medium 48 px, large 64 px, and 96 px for the biggest units (Ultralisk, Battlecruiser).

**Controls**
- **Pause and speed:** the player can pause and still place buildings and queue units while paused. Speeds are 0.5×, 1× and 2×, so build decisions never have to be rushed.

## Stages

### Stage 0: window, map and camera

- **Build:**
  - the workspace;
  - a window showing the 960×540 indexed framebuffer at whole-number scale;
  - `maps/demo.txt` drawn with flat debug colors;
  - a camera that scrolls with the arrow keys and the screen edge;
  - a minimap;
  - a hardware mouse cursor.
- **Checks:**
  - every on-screen pixel is an exact N×N block;
  - the map matches `maps/demo.png`;
  - the camera reaches every edge and stops there.

**Done (2026-12-04).** All three checks are automated tests and pass: `cargo test --workspace`.
- The window was also run under a virtual display.
- Notes:
  - The window uses `winit` 0.30 with `softbuffer` 0.4, scaled on the CPU in our own code, so the N×N rule is ours to test.
  - The view is 960×420 above a 120-pixel panel that holds the minimap.
  - It starts in borderless fullscreen, because a maximized window on a 1080p screen loses enough height to drop from 2× to 1×.
  - In a window (F11), the size is the largest whole-number scale that fits the monitor.

### Stage 1: game data

- **Build:**
  - the schema for units, buildings, attacks, abilities, research and wires, following [`design/units.md`](design/units.md) and [`design/buildings.md`](design/buildings.md);
  - `data/terran.toml` and `data/zerg.toml`, converted from the drafts;
  - a data checker, `tools check-data`. It fails on:
    - a broken wire;
    - a prerequisite that can never be met;
    - a unit no building can make;
    - an ability with numbers out of range;
    - a cost that disagrees with Henry's cost rule.
- **Checks:**
  - both factions load and pass the checker;
  - the checker catches a planted mistake of each kind.

**Done (2026-12-04).** `cargo check-data` passes on both factions, and tests plant one mistake of each kind and see it caught.
- The checker also catches:
  - duplicate ids;
  - broken game rules: melee hitting air, flying mixed with other movement, climbing without walking;
  - misspelled field names.
- The data files are now the source of truth; the markdown drafts are kept for reading.
- **For Henry's review:** the research costs and times (Brood War's, as Claude remembers them), and the numbers inside abilities and on-hit effects (Claude's).
- **Two small changes:**
  - Energy now rounds halves up, which moves the Siege Tank and Wraith to 185/65 and the Science Vessel to 160/165.
  - The Devourer's acid spores hit only its target for now, as a stacking on-hit weakening.

### Stage 2: movement

- **Build:**
  - units that move by movement type:
    - walk: low ground, high ground and ramps;
    - climb: cliffs too;
    - swim: water;
    - fly: everywhere;
  - tile-level pathfinding with group movement and simple local avoidance, so units don't stack;
  - unit size used for collision and for narrow passages;
  - the fixed-tick loop;
  - headless mode.
- **Checks:**
  - a Drone swims to the lake's matter;
  - a Marine walks around the lake and up the main ramp;
  - a Wraith flies straight;
  - 400 units run headless at 100× real time or better;
  - the same seed gives the same positions after 10 minutes.

**Done (2026-12-05).** All five checks are automated: `cargo test --workspace`, and `cargo run --release -p autorts-tools -- bench-move` for speed.
- **Speed:** 400 units moving ran at about 145× real time.
- **How it works:**
  - Positions are whole numbers of sub-pixels (256 per pixel).
  - Ground units follow a flow field toward their goal, shared by everyone headed to the same tile. They look ahead for the farthest point they can walk to in a straight line, so paths aren't zigzags.
  - Overlapping units are pushed apart, and a stopped unit gives way less than a moving one.
  - A group stops in a circle sized to fit it, and a unit that bumps a groupmate who has already arrived stops too.
- **Unit sizes:** a unit's radius comes from its size: 8, 11 and 16 pixels for small, medium and large. Large units are too big for one-tile gaps. *Changed 2026-12-11:* each unit's radius comes from its sprite (stage 8, "Each unit's circle from its sprite").
- **For now:** the window and `tools movement-frames` run a movement demo (groups of both factions crossing the map) with units drawn as debug circles.
- **Checker:** a flier's melee must target only fliers, after Henry's rule of 2026-12-04.

### Stage 3: economy and production

- **Build:**
  - both kinds of gathering:
    - Terran: one-per-node, carry it back to a dropoff;
    - Zerg: up to 3 per node, instant deposit, Drones able to swim;
  - energy gathered at Refineries and Extractors;
  - supply from buildings and from Overlords;
  - production queues: 1 at a time for Terran buildings, 3 at once for the Hatchery;
  - prerequisites and research;
  - building placement on legal ground (energy nodes, footprints);
  - construction by build mode: the SCV stays until it's done, the Drone is used up;
  - build time from HP (0.05 s per HP);
  - the starting units and buildings.
- **Checks:**
  - headless scripted openings for each faction, comparing income at minutes 3, 6 and 9 against Brood War-like expectations (written down in the stage's results);
  - no unit can be made before its prerequisites;
  - supply blocks work.

**Done (2026-12-05).** All three checks are automated in `cargo test --workspace`. `cargo run --release -p autorts-tools -- openings 9` prints the openings' table.
- **The openings** (in `crates/sim/src/opening.rs`) keep workers coming, keep supply ahead, save up for the next building, staff each energy building with 3 workers and replace one when its node runs dry. They make no army.
  - Terran: Barracks at 11 workers, Refinery at 12, expand at 15, Factory at 20, Refinery at 24, a third base at 34, Refinery at 40.
  - Zerg: Spawning Pool at 9, Extractor at 10, expand at 12, Extractor at 22, a third base at 30, Extractor at 38.
- **Results** (income in the minute just ended):

  | | Terran 3:00 | Terran 6:00 | Terran 9:00 | Zerg 3:00 | Zerg 6:00 | Zerg 9:00 |
  |---|---|---|---|---|---|---|
  | Workers | 17 | 37 | 55 | 17 | 51 | 53 |
  | Bases | 1 | 2 | 3 | 1 | 3 | 3 |
  | Matter a minute | 792 | 1896 | 3104 | 782 | 2541 | 2812 |
  | Matter a minute per matter worker | 61 | 70 | 72 | 60 | 72 | 64 |
  | Energy a minute | 176 | 568 | 904 | 230 | 583 | 810 |

- **Against Brood War:**
  - Matter per worker: one worker alone on a patch makes about 64–75 minerals a minute ([TL.net](https://www.teamliquid.net/forum/bw-strategy/612417-fighting-spirit-mining-rates)). SCVs make 69–73 once mining is under way, Drones 60–74. In range.
  - Energy per building: a geyser with 3 workers makes 240–296 gas a minute ([TL.net](https://tl.net/forum/bw-strategy/551478-efficient-gas-mining)). Ours make 284–312 in minutes when the number of energy buildings didn't change. In range, or just over.
  - Workers: Claude's rough Brood War-like ranges were 14–20 at 3:00, 28–40 at 6:00 and 40–60 at 9:00. Both are in range at 3:00 and 9:00. At 6:00 Terran is in range and Zerg is over, with 51 (see below).
  - Matter a minute: Claude's rough ranges were 500–1000 at 3:00, 1000–2000 at 6:00 and 1500–3000 at 9:00. Terran is in range until 9:00, just over at 3104. Zerg is over at 6:00 (2541) and in range at 9:00.
  - Claude's first guess for energy was 120–250 a minute per building; the Brood War measurements above replaced it.
- **For Henry's review:**
  - **Drone rates.** They were placeholders of 0.6 matter and 0.4 energy a second, which left Zerg's income at less than half of Terran's. They're now 1.2 matter and 1.6 energy, so a Drone earns about what an SCV does.
  - **The Hatchery's 3 slots** (in place of larvae) let Zerg make workers much faster than Brood War's larvae would: 51 Drones at 6:00 against Terran's 37 SCVs. Zerg is also never short of production. Maybe fine, maybe a lever.
  - **Energy runs dry.** With 1500 a node and 3 workers, a node lasts about five minutes (a Brood War geyser has 5000). The openings rebuild farther out, which suits "energy pulls armies into the open", but the amount is a placeholder.
  - **Supply.** A unit is paid for when it's queued and waits in the queue until there's supply for it. Brood War refuses the order instead. A job waiting for supply doesn't hold up the ones behind it, so an Overlord queued behind a Drone still starts. A unit that takes no supply starts even when its side is over the limit, as after losing its Overlords (Henry, 2026-12-23: "allow it, same as Overlords.").
  - **Building costs** are paid when the worker reaches the spot and puts the building down, as in Brood War.
  - **Queues** (after Henry's note of 2026-12-05): a building holds 4 orders waiting beside the ones under way, so 5 in all for Terran buildings and 7 for the Hatchery. Extra slots will add to a building's cost once Henry sets how much.
- **How it works:**
  - Each matter patch is its own node. Each 2×2 energy node takes one Refinery or Extractor.
  - SCVs: one at a time on a node (another waits or tries the next node), 8 a trip, carried to the nearest Command Center. In a Refinery, the SCV is out of sight while it works.
  - Drones: up to 3 on a node, gathering straight into the bank. A worker told to gather energy with no Refinery or Extractor to use gathers matter meanwhile.
  - **A place each at the patch** (2026-12-18), for every worker that gathers standing at a node, straight into the bank: Drones (matter, and energy at an Extractor), the Gleaners' Laborers (matter), the Swarm's Grubs (both), and for energy the Raiders' Drovers and the Skyfleet's Tenders, which fly. Henry, of a Drone that stood idle behind two others in his playtest: "it should just not get stuck" ([`design/design.md`](design/design.md)). That it mustn't is his; how is *Claude's*, open to change.
    - *What was wrong.* A Drone took the nearest patch with fewer than three Drones on it and walked straight at it. Three coming the same way lined up in single file, and the third couldn't get within reach. After ten seconds it gave up, picked again, and got the same patch: it was still the nearest with fewer than three. Bot against bot on every map, Drones spent 4.5% of their time standing like that and Laborers 2.1% (Grubs 0.1%: there are few of them). In the first two minutes of Henry's match it was 9.9%.
    - *The rule now:*
      - A patch has standing places round it: against each side as many as fit shoulder to shoulder, and one off each corner. That's 8 round a one-tile patch for a worker the Drone's size, fewer where patches stand in a row or against a cliff.
      - A worker takes a patch only if a place there is free for it: one it can walk to, overlapping no place another worker holds at that patch or the next. The place is its own until it leaves the patch. With no room anywhere it has no patch, waits where it is, and looks again each tick.
      - Each worker already on a patch counts as four tiles of extra distance, so workers spread over the patches round them before they double up (Henry: "the spreading out seems reasonable").
      - It gathers from the tick it's within reach of the patch, and walks on to its place as it does. Pushed off its place, it walks back, gathering still.
      - **A worker walking to its place walks through its own side's workers standing at theirs.** Neither pushes the other. It's solid to everything else, and so are they: two workers both walking, a worker and an army unit, the other side's units. It's there so that "can't be shut out" is a rule and not a matter of how the shoving goes: with everything solid, a worker's way to its place can be across other workers' places. In the same 84 sides' matches played without it no worker was held up either, so what it buys is certainty, at the cost of sometimes seeing one worker pass through another at a patch. Henry, shown both (2026-12-18): "Keep it".
      - If a building goes up on its place or across its only way there, it lets go and picks again at once.
      - The ten-second "can't get there, pick again" rule is gone for these workers. It stays for workers that carry loads home, which are unchanged: a Terran mirror match plays out tick for tick as before.
    - *What it did* (bot v4 against itself, 7 maps, 3 seeds, 8 minutes 20, both sides):

      | | time standing short of the patch | longest stand on the way | matter gathered a side |
      |---|---|---|---|
      | Drones, before | 4.5% | 10 s, then again | 9,364 |
      | Drones, now | 0.04% | 1 tick | 10,130 |
      | Laborers, before | 2.1% | 10 s, then again | 9,935 |
      | Laborers, now | 0.03% | 1 tick, and once 2.5 s | 10,445 |
      | Grubs, before | 0.09% | 10 s, then again | 2,455 |
      | Grubs, now | 0.07% | 1 tick | 2,758 |

      The 2.5 seconds: one Laborer, held by 28 of its own Swordsmen packed in a lane between buildings, far from its patch. What's left of "standing short" is the single ticks on which a worker is told to go on. The Drovers and Tenders gather only energy this way, and bot v4 gathered none with either team in these matches, so theirs came out with the same figures as before; the tests below are what covers them. In Henry's own match's first two minutes, played again from its replay: 9.9% to 0.1%, and 918 matter to 1,096.
    - *What it changes besides.* Zerg, the Gleaners and the Swarm bring in more than they did on the same numbers: about 8%, 5% and 12% over these matches, more early on. Nothing was rebalanced for it. Ticks aren't longer for it (`ticktime`, ten minutes of Zerg on Mesa and of the Gleaners on Two fronts: the game's own step is never over 10 thousandths, and takes 2.5 and 2.7 seconds in all where it took 3.2 and 3.6, though the matches aren't the same ones any more). The older bots' recorded matches came out differently and their table was brought up to date; the rush that beats bot v1 does it on seed 3 now.
    - *Limits.* A worker on the ground a tile wide or more can't stand beside a patch and has no places. It never could gather, and nothing in the data is one (the Tender is wider than a tile, but flies). The Gleaners' twelve to a patch is more than a one-tile patch has room for. Where both sides' workers want the last room at one node on the same tick, the worker made first gets it, as it did before ([`design/even-sides.md`](design/even-sides.md), "What the checks don't cover").
    - *Tests* (`crates/sim/src/game.rs`): `a_worker_that_gathers_standing_always_gets_to_its_patch` (every map: 44 Drones, Laborers or Grubs a side on matter, and a node's worth of Grubs, Drovers or Tenders on energy), `drones_in_single_file_at_a_patch_all_gather` (Henry's three), `workers_that_gather_standing_take_their_places_as_their_twins` (the same crowds), `a_worker_walks_through_its_sides_gatherers_to_its_place`.
    - *Found on the way: bot v4 measured a building on its way from its north-west tile.* With the new mining, 3 of 20 whole matches parted from their images 15 to 18 minutes in (Zerg against itself on Causeways, Zerg against Terran twice), where 20 of 20 on the old rules hadn't. It wasn't the mining. Asking whether a base has a detecting building in reach, the bot measured one that's built from its middle and one a worker is on its way to build from its north-west tile, which is a tile nearer the bases north-west of it than its twin's is to its own. One side saw a base as covered and its twin didn't, and they spent differently. It measures both from the middle now (`build/v4.rs`, `detection4`), and whole matches are their images' again: 42 of 42 for 20 minutes (the five teams above each against itself on Two fronts and Causeways, three seeds, and three pairs of different teams). The rule was already written down ([`design/even-sides.md`](design/even-sides.md), 2); the two-minute kept test can't see what happens at minute 15.
  - When a node runs dry, its workers let go and choose another; a worker carrying a load takes it home first.
  - Buildings block the ground under them. Units standing there are moved off, and paths go around.
  - The SCV stays with its building, which only grows while the SCV is there. The Drone is used up and its supply given back.
- **The window** now shows this economy demo by default, with buildings as blocks, loads being carried, and each side's resources, supply and production in the panel. It has a small debug font. `--movement` shows the stage 2 demo, and `--frames DIR` saves frames for GIFs.

### Stage 4: combat and abilities

- **Build:**
  - attacks:
    - melee, ranged and special;
    - percentage defenses;
    - ground-only, air-only or both;
    - area attacks;
    - several basic attacks on one unit;
  - health and mana regeneration;
  - every ability in the drafts:
    - Stim, cloak and detection (cloak breaks on attacking);
    - turning into another form (Siege Tank, Lurker) and summons (Broodlings);
    - poison (Irradiate, Plague, the Hydralisk's spines) and slow (Ensnare, the Guardian's acid);
    - healing, Defensive Matrix, EMP, Lockdown with its condition, Yamato, and deathtouch (Spawn Broodling);
  - fog of war and sight;
  - the win condition.
- **Two more abilities Henry added:** a per-attack **minimum range** (the sieged tank) and a per-unit **limited lifetime** (Broodlings).
- **Checks:** scripted fights with outcomes written down beforehand from Brood War experience and checked against the simulation. For example:
  - 12 Marines against 12 Zerglings;
  - Siege Tanks against Hydralisks;
  - Mutalisks against Valkyries;
  - a Lurker against Marines, with and without detection.

**Predictions, written before any combat code** (2026-12-05). Each fight is on flat open ground, with no upgrades and no micro: both sides attack-move at each other from about 12 tiles apart, unless it says otherwise. The numbers are units left on the winning side.
1. **12 Marines against 12 Zerglings** (our Zergling is one, not Brood War's pair): close. Zerglings win one on one in melee, and Marines get a volley or two as they come in. Whoever wins keeps 5 or fewer.
2. **3 sieged Siege Tanks against 10 Hydralisks** walking in from 14 tiles: the tanks win, and at least 2 survive. The tanks get two volleys of splash before the Hydralisks can shoot.
3. **3 Siege Tanks in tank mode against 10 Hydralisks:** the Hydralisks win with 6 or more left.
4. **9 Mutalisks against 3 Valkyries:** the Valkyries win, with 1 to 3 left. Their splash hits the whole clump of Mutalisks.
5. **1 burrowed Lurker against 8 Marines, no detection:** the Marines can't shoot it and don't flee (there's no bot yet). The Lurker kills all 8 and takes no damage.
6. **The same, with a Science Vessel detecting for the Marines:** the Marines kill the Lurker and lose 3 or fewer.

**Done (2026-12-05).** The checks are automated in `cargo test --workspace`. `cargo run --release -p autorts-tools -- fights` prints the six fights, and `-- --fight N` in the game window shows one.
- **The fights** (one run each; they repeat exactly):

  | | Prediction | Result |
  |---|---|---|
  | 1. 12 Marines vs 12 Zerglings | close; the winner keeps 5 or fewer | **Missed:** Marines win with 7 left, in 5 s (6 since stage 6, when hits in the same tick began landing together). Since attacks land when the art says (2026-12-10), Zerglings win with 3 left, in 8 s |
  | 2. 3 sieged tanks vs 10 Hydralisks | tanks win, 2 or more survive | Tanks win with 2 left, in 7 s (with all 3 and no Hydralisk shooting before splash fell off) |
  | 3. 3 tanks in tank mode vs 10 Hydralisks | Hydralisks win with 6 or more | Hydralisks win with 8 |
  | 4. 9 Mutalisks vs 3 Valkyries | Valkyries win with 1 to 3 | Valkyries win with 3, in 6 s (3 s before splash fell off) |
  | 5. Lurker vs 8 Marines, no detection | Lurker kills all 8, unhurt | As predicted at first. Since Henry's invisibility rule (below), Marines win, losing none |
  | 6. Lurker vs 8 Marines and a Science Vessel | Marines win, losing 3 or fewer | Marines win, losing none |

  - Fight 1 missed because the Zerglings all go for the three nearest Marines and get in each other's way, instead of surrounding the group. Spreading out is target choice, which is the bot's tactical layer (stage 6).
  - Fights 2 and 4 went as predicted, but at first more lopsided than Brood War, because splash did full damage everywhere. Henry then decided splash can fall off (below).
- **For Henry's review:**
  - **Splash falls off** (Henry: "Splash damage can fall off", 2026-12-05). An area can have a full-damage radius. Inside it, full damage; out to halfway from there to the edge, half; beyond, a quarter. These are Brood War's rings, which fit this rule for the sieged tank (10, 25 and 40 pixels) and roughly for the Firebat and Valkyrie. In the data, the sieged tank's full-damage radius is 0.3 tiles and the Valkyrie's 0.5 (a placeholder). Areas without one still do full damage everywhere.
  - **Deathtouch** (Henry, the same day) takes a percentage of the target's maximum health, as special damage, instead of killing outright. Spawn Broodling is 50% (a placeholder) and still summons its 2 Broodlings.
  - **No friendly fire** (Henry, 2026-12-05): area attacks and area spells hit only enemies.
  - **Transformations:** switching between two forms that turn back and forth (Siege Mode and Tank Mode, a Lurker burrowing) is free and takes the quicker form's time, 1.26 s. A one-way change (Hydralisk to Lurker, Mutalisk to Guardian or Devourer) costs the new form's cost, takes its build time, and needs its prerequisites and any extra supply.
  - **Invisibility** (Henry, the same day): one kind, with a mana cost and either a duration or "until it attacks"; attacking breaks it. Brood War's Cloak, Burrow and the burrowed Lurker's hiding are all this one ability, so a Lurker is seen once it attacks, which changed fight 5. In the data, the Wraith's and Ghost's Cloak is 25 mana for 30 s (a placeholder), and Burrow and the burrowed Lurker's are free and last until they attack. An invisible unit fights like any other, so left idle it gives itself away; holding back is for the bot. Casting a spell doesn't break invisibility.
  - **Lockdown's "low mana"** is under 50. A unit with no mana counts.
  - **Healing:** a Medic heals 12 health a second (a placeholder), 2 health per mana, and heals any friendly unit. Our rules have no living-or-mechanical distinction.
  - **No repair for now** (Henry: "we have heal"). It's gone from the SCV.
  - **Cooldowns** (Henry, 2026-12-05): every ability that's used has one, and it will count toward the ability's point cost. Invisibility's and Stim's start when they end; a unit that has just changed form waits out its change-back's cooldown. The numbers are Claude's placeholders: Cloak 10 s; Burrow 5 s; Stim 10 s; Lockdown, EMP, Plague, Yamato and Spawn Broodling 10 s; Defensive Matrix, Irradiate and Ensnare 5 s; switching forms 3 s (one-way changes 0). The Medic's heal is now 6 health a use, every 0.5 s.
  - **Irradiate and Plague** poison the enemies in their radius when cast. Brood War's Irradiate follows its target around instead.
  - **Hits land at once,** with no projectile travel time.
- **How it works:**
  - Health and mana are whole thousandths, and defenses tenths of a percent, so fights repeat exactly.
  - Ranges are measured edge to edge, as in Brood War. A unit stops to fire, and chases a target that's out of range. One that can't get at its target for a second picks another.
  - Orders: move, attack-move, attack one target, hold, stop. Idle units fight back and attack what comes into sight. Workers at work don't fight unless told to.
  - Targets are threats first (anything with an attack or spells), then other units, then buildings, nearest first.
  - Sight: each side sees what its units and buildings see, worked out every 4 ticks. Low ground can't see up onto high ground, and nobody can shoot what their side can't see. Cloaked and burrowed units also need a detector in range.
  - Research changes damage, range, defense, speed, sight, attack speed and maximum mana.
  - A destroyed building frees its ground and gives back the supply of the units it was making. A player with no buildings left loses.
- **Speed:** 200 Marines against 200 Hydralisks run at about 50 times real time; 400 against 400 at about 14. Movement alone is still about 155.
- **The window** shows health bars, and a dotted ring around invisible units. `--fog` shows player 1's view under fog of war.

### Stage 5: the player's controls

- **Build:**
  - selection of buildings and workers;
  - building placement with a footprint preview that shows legal spots;
  - production and research buttons with costs and missing prerequisites;
  - the worker matter-or-energy choice when queuing, and the switch on a selected worker;
  - resources and supply on the HUD;
  - pause and speeds;
  - every action as an on-screen button as well as a key.
- **Checks:** Henry, or a test script, can play a whole opening by mouse alone, paused and unpaused.

**Done (2026-12-05).** `cargo run --release` opens a match to play (Terran; `-- --play zerg` for Zerg) against the other faction's scripted opening. The check is `cargo test --workspace`: a test script plays an opening by mouse alone, clicking in screen pixels as a person would. It pauses, queues an SCV while paused, unpauses, keeps SCVs coming, places a Supply Depot, a Barracks and a Refinery, switches a worker to energy, then speeds up and queues a Marine by its key.
- **Before this stage:** the sim's north-facing cliffs became walls (stage 7's item, done early at Henry's word; see below).
- **The screen:**
  - **Top bar:** matter, energy, supply (with BLOCKED when a queued unit is waiting for supply), the clock, the speed, and Pause, slower and faster buttons (Space, `-` and `=`). Speeds are 50%, 100%, 150%, 200% and 400%.
  - **Map:** fog of war for the player. Selected buildings are outlined and selected units ringed. A building being placed shows its footprint, green where it can go and red where it can't. Buildings on resource nodes snap onto the nearest node.
  - **Panel:** the minimap (fogged, and only what the player can see), the selection's details (health, mana, what a building is making and what's queued, what a worker gathers), and the command card: up to 18 buttons, each with a key in its corner. A blocked button is greyed, and the line at the bottom says why ("NEEDS BARRACKS", "NOT ENOUGH RESOURCES", "QUEUE FULL") and what it costs.
- **Selection:** a click selects one building or unit; a box selects the player's units in it, only the workers if there are any. Units other than workers show their details but have no buttons, since the AI controls them.
- **Claude's choices:**
  - With nothing selected, the card shows what can be built, since placing buildings is most of what the player does. Placing a building doesn't need a worker selected: the game sends the nearest one (Henry: "the bot sends one").
  - A building can only be placed when it's affordable on top of what's promised to buildings whose workers are on the way, as in Brood War. (Since 2026-12-09, training, research and upgrades leave it alone too.)
  - The other side's resources and production aren't shown while playing. `--watch` still shows both.
- **Not yet:** cancelling queued units, rally points, and control groups. None were asked for; say if you want them.

### Stage 6: the bot, version 0

**Before starting this stage, stop and tell Henry.** It's the main bot-brain work, and he wants to switch the session's model to Fable first. Don't begin until he says the switch is done.

- **Build:**
  - **The tactical layer,** for units on both sides:
    - choosing targets and focusing fire;
    - pulling back hurt units;
    - using abilities;
    - defending with workers, or fleeing with them;
    - gathering an army before attacking.
  - **The build-order layer,** for the opponent: scripted build orders for each faction, with simple reactions such as building detection when it sees cloak.
  - **Reference bot 0,** deliberately simple: workers, one production building and a timed attack. It's the first rung of the ladder Henry described: "beat a reference bot, then a better reference bot, and so on."
  - **The headless runner** `tools match`. It plays bot against bot over many seeds on both sides and both factions, and reports win rates and match lengths.
- **Checks:**
  - bot v0 beats reference bot 0 in at least 80% of 200 matches, as both Terran and Zerg, from both starts;
  - no match stalls: every match ends, or is flagged and saved as a replay.

**Done (2026-12-05).** Both checks pass:

| Bot v0 against reference bot 0 | Won | Stalled | Average length |
|---|---|---|---|
| As Terran from start 1, against Terran | 25 of 25 | 0 | 8.0 min |
| As Terran from start 2, against Terran | 25 of 25 | 0 | 8.1 min |
| As Terran from start 1, against Zerg | 25 of 25 | 0 | 7.0 min |
| As Terran from start 2, against Zerg | 25 of 25 | 0 | 6.8 min |
| As Zerg from start 1, against Terran | 25 of 25 | 0 | 6.0 min |
| As Zerg from start 2, against Terran | 25 of 25 | 0 | 5.9 min |
| As Zerg from start 1, against Zerg | 24 of 25 | 0 | 8.4 min |
| As Zerg from start 2, against Zerg | 25 of 25 | 0 | 8.3 min |
| **All** | **199 of 200** | **0** | |

These are with build orders the bot works out for itself (below). With the hand-written ones it replaced, the same check came out 200 of 200.

- **Running it:**
  - `cargo run --release -p autorts-tools -- match 200` plays those 200 matches in about three minutes and prints the table. `--a` and `--b` choose the bots. A match still going after 40 game minutes counts as stalled, and its setup is saved in `replays/`.
  - A match is fixed by one line, such as `factions=zerg,terran bots=v0,ref0 seed=7`: the same line always plays out the same way, so the line is the replay. `cargo run --release -- --replay "LINE"` shows it in the window, and `tools match --one "LINE" --log` prints it minute by minute.
  - `cargo run --release -- --watch` shows bot v0 against itself, Terran against Zerg.
  - `cargo run --release` is now a real match: you against bot v0, with the tactical layer running your units.
  - `cargo run --release -p autorts-tools -- plans` prints the build order the bot works out for each faction, and what it switches to against each enemy unit.
- **The layers** (the new `crates/bot`):
  - **What a bot knows.** Only what its side can see, plus what it remembers: enemy buildings as last seen, and each enemy fighter seen in the last two and a half minutes, unless it was seen to die. It reads nothing hidden by fog of war. It does know the map, including where the enemy starts (the map has two starts), and for an enemy unit in sight it reads its health and mana, which the player's panel shows too, and the effects on it (slowed, locked down). It notices invisibility when a unit in view vanishes, as a player watching would.
  - **Strength.** Each unit kind gets a strength from its numbers alone: the root of damage a second times health, with a bonus for range. A Marine is about 250. The tactical layer compares armies by adding these up.
  - **The tactical layer** works from stats and ability kinds, never from unit names, so it should run designed factions too.
    - *Gathering and attacking.* The army gathers a little way along the path to the enemy. It goes on the attack when it's about 25 Marines' worth, or, just after a scout has had a proper look, when it's at least 1.4 times what the scout saw. It also goes at 92% of maximum supply. On the way it closes up if it gets strung out. If it meets something clearly stronger before the fight is joined, it falls back and waits for a bigger army. It comes home for a serious attack on a base. New units wait at the gathering point and join in batches.
    - *Targets.* Ranged units shoot what gives the most strength removed per point of health left, and don't waste shots on a target that shots already on the way will kill. Melee units take the nearest enemy that still has room around it.
    - *Hurt units* under 35% health step back out of the fight for a few seconds, unless they're poisoned or a healer is near. Fast ranged units kite slower, shorter-ranged enemies.
    - *Abilities,* by kind: units with a free two-way form (Siege Mode, a Lurker burrowing) switch to the form that fits what's near; area spells go where they hit the most; single-target spells go to the strongest fitting target; Stim is used when a fight starts; invisibility is used to close in; healers and casters follow the army's middle; a detector follows once the enemy has shown invisibility.
    - *Workers* near an attack fight if that would win it, flee to another base if there is one, and otherwise fight anyway. They go back to work afterwards. Workers putting up a building are left alone.
    - *Scouting.* A scout goes to the enemy's base, runs a lap round the enemy's first building, and comes home; it turns back early if it's hurt. A bot sends one now and then by itself (a fast fighter, or a worker early on). The human player's side doesn't: instead any unit of the player's has a **Scout** button (Henry, 2026-12-05: "let's allow a player to click a button on any unit to turn it into a scout"). A worker goes back to work afterwards and a fighter back to the army.
  - **The build order is worked out from the faction's data** (Henry, 2026-12-05: the bot "shouldn't be tied to specific units or factions", and "build calculated build orders"; this is for AI opponents, since "the human player decides their own build order"). No unit, building or faction is named anywhere in the bot. `tools plans` prints what it comes up with.
    - *The basics* are read off the data: the worker is the unit that gathers, the main building is what trains it, supply comes from whatever provides it, energy from the building that stands on energy nodes.
    - *Each fighting unit gets a score:* strength for its cost, times strength for its supply, marked down for how much has to be built before it can be trained. Melee units count for 70%, since only the front of a crowd can reach.
    - *The opening army* is the best-scoring units (up to four, each at least 40% as good as the best), always including the one that takes the least to unlock, with shares that follow the scores. A unit that heals and doesn't fight is added at one for every 6 supply of army. If nothing chosen can shoot up, the best unit that can is added.
    - *The buildings* those units need go up cheapest first, on a fixed timetable of worker counts (10, 12, 16, 21 and so on), with a second and third place to make the opening unit, energy buildings, expansions, and the buildings for the best research fitted in. A faction whose main building makes its army (Zerg) takes a second main building first.
    - *Research* is whatever improves the current army most for its cost.
    - *Once it has seen the enemy's army, it chooses its own again to suit it,* every ten seconds. For each unit it could train and each kind of enemy unit it has seen, it tries a practice fight for the same money on open ground (two runs, with the tactical layer on its own side), and scores the unit by how much of the enemy it destroys and how much of itself it keeps. It makes the units that do best, in proportion, and builds what they need. Three limits keep this from getting it killed: it always keeps the best unit it can already make; it starts no new buildings for this while the enemy's known army is stronger than its own; and it spends at most half its army's worth on each unit's buildings. It always keeps something that can shoot up.
    - *What comes out for the demo factions.* Terran opens with two Barracks, a Refinery, an Academy, an expansion and a Factory, making Marines, Vultures, Goliaths, Siege Tanks and Medics. Zerg opens with a second Hatchery, a Spawning Pool, a Hydralisk Den and two Sunken Colonies, making Zerglings and Hydralisks. Against Zerglings, Terran switches to Vultures, Firebats and Wraiths; against Marines, Zerg makes mostly Zerglings; against Vultures or Firebats, Zerg goes for Mutalisks.
    - *Why practice fights:* strength numbers alone got it badly wrong. 15 Marines and 2 Medics lose to 30 Zerglings every time, and 12 Marines, 2 Medics and 3 Firebats beat 44 with 7 left. The first worked-out build order had no Firebats, and as Terran it lost all 12 of its first matches against reference Zerg.
  - **Following the build order:** the layer underneath keeps workers and supply coming, puts up the buildings as they come due, replaces the ones it loses, staffs energy, saves for the next building, and adds production when money piles up.
    - *Reactions:* when the enemy shows invisibility, it builds the cheapest building that detects, one per base, and whatever that needs (Terran: an Engineering Bay and Missile Turrets; Zerg: an Evolution Chamber and Spore Colonies). When the enemy's known army is stronger than its own, the army comes before everything else, and a faction with a building that shoots at the ground adds up to 5 of them (Zerg's Sunken Colony).
  - **Reference bot 0** uses the same planner in its simple form: workers (16), the buildings for the one unit that takes the least to unlock (a Barracks for Marines, a Spawning Pool for Zerglings), that unit without pause, and no tactical layer, research or adapting. At about five minutes, and every 45 seconds after, every idle fighter is sent at the enemy.
- **What the tactical layer is worth** (`tools duel`): even fights on open ground, 24 runs each, with the tactical layer on one side and the units' own reflexes on the other.

  | Fight | Reflexes on both sides | Tactics on the first side |
  |---|---|---|
  | 12 Marines each | 10 of 24 | 24 of 24 |
  | 12 Hydralisks each | 11 of 24 | 23 of 24 |
  | 10 Marines and 2 Medics each | 9 of 24 | 22 of 24 |
  | 6 Vultures against 20 Zerglings | 0 of 24 | 24 of 24 (by kiting) |
  | 3 Lurkers and 8 Zerglings against 14 Marines | 0 of 24 | 24 of 24 (the Lurkers burrow) |
  | 4 Siege Tanks and 8 Marines against 14 Hydralisks and 16 Zerglings | 0 of 24 | 2 of 24, but the Zerg are left with 7 units, not 23 |

- **Changes to the game itself, found on the way:**
  - **Hits in the same tick land together.** Before, units fired in order of their numbers, so player 1's unit could kill player 2's before it fired back, and player 1 won most mirror fights.
  - **An unfinished building that loses its worker gets another.** A Terran building whose SCV was killed stayed unfinished for ever, and one whose SCV was called away kept growing without it. Now it stops, and the game sends the nearest worker that's at work to carry on, once no enemy is in sight around it. This fits Henry's "the bot sends one" for placing buildings. It was behind every one of bot v0's last losses: a half-built Academy, and no Medics.
  - **Seeing a Zergling isn't seeing invisibility.** A unit that would need research to hide only counts once one is seen to vanish. Units that can hide whenever they like (a Wraith, a Lurker) still count on sight.
- **For Henry's review:**
  - **Your army attacks on its own** when it's big enough, by the rule above. You have no say in when. Henry (2026-12-05): no hold or go switch, "that's the AI's job (because if BW is any guide, ultimately the strong AIs won't just blob their armies; they will engage on many fronts)."
  - **How general the bot is.** Nothing in it names a unit, a building or a faction, and a test checks it: with every unit and building of both factions renamed, the same match plays out move for move the same. What it hasn't had is a faction built differently from these two. Things that could trip it: the timetable's worker counts are fixed numbers that suit these factions' costs; it only makes units a building trains, so not ones made by changing another unit (Lurkers, Guardians); and it doesn't make spell-casters other than healers.
  - **What a side knows about the enemy's units.** Once the bot has seen a kind of enemy unit, it uses that kind's numbers and cost for its practice fights. Henry (2026-12-05): "i think that's fair. we should populate that information somewhere during live gameplay for the human, not force them to spot, click, and memorize it." So the human gets the same: every kind of enemy unit their side has seen is written up (cost, supply, health, defenses, speed, each attack, abilities) in a list over the right of the map, opened by the Enemy Units button on the top bar or by Tab. The button counts the kinds seen, and a first sighting is announced. Enemy buildings that shoot or detect are listed too. The numbers are the kind's own, before research. The list starts closed, since it covers part of the map. Henry (2026-12-05): "We'll figure out the GUI details later."
  - **Reference bot 0 as Zerg is strong for a first rung.** The Hatchery's 3 production slots give it about 47 Zerglings at its five-minute attack; as Terran it has about 12 Marines. Bot v0 holds both, but the two reference bots aren't equally hard. Henry (2026-12-05): balancing reference Zerg "is not a high priority, especially while the AI is presumably still non-optimal."
  - **The two starts aren't quite even** in one small way: the same seed gives each start a different match, and a mirror match between two copies of the same bot is won a little more often from start 2 (10 of 16 in one small sample). It could be chance. Stage 8's balance run will show.
- **Not done:** practice fights are one kind against one kind, on open ground, with no research, so the bot doesn't see how units work together (Medics behind Marines) or what cliffs and choke points change. Two copies of bot v0 against each other went past 40 minutes in 2 of 24 matches.

### Stage 7: art

**Before making any skins, stop and ask Henry about their theme, artistic direction and color palette.** The test units don't set the direction. Henry's first answer (2026-12-05): one set is beetle-like aliens, two- and four-legged, with the Megabeast as the example, crystals included ([`design/art.md`](design/art.md)). The palette is still to ask.

**First, a playable movement demo** with the test sprites. Henry: "we should probably do a playable movement demo to check if thte animations string together acceptably as well." Test custom recoloring on generated sprites first, since how well they recolor may shape the art direction and palette ([`design/art.md`](design/art.md)).

- **Walking: built, waiting on Henry's eye** (2026-12-05). `autorts --sprites` opens it: the sprite test's scout, Dinosaur and Megabeast on a small map with a plateau and a ramp. Left-click or drag selects, right-click moves. Walks advance by distance, one frame per stride measured for each facing; units turn one facing a tick and stand once stopped. Run with `--frames` instead, the units follow a script.
  - [`art-tests/nano-banana-sprites/export_demo.py`](art-tests/nano-banana-sprites/export_demo.py) exports the frames, their ground points and the strides to `crates/client/assets/test-sprites`, in one 160-colour palette (200 until 2026-12-09).
- **Jumps: built, and they chain with walking** (2026-12-05). Henry: "It looks pretty good … The walking and climbing chained together well." Scouts and Dinosaurs jump the plateau's cliffs, up and down, on all four faces, following the rules the jump mocks passed with ([`design/sprite-sheets.md`](design/sprite-sheets.md) sections 4 and 5): takeoff and landing set by the feet, half walking speed carried through the air, eased up and down, and the row shift on east and west faces. The Megabeast couldn't jump then and took the ramp; since 2026-12-09 it jumps too (below).
  - The sim doesn't know jumps yet, so the demo does them itself ([`crates/client/src/jumps.rs`](crates/client/src/jumps.rs)): it routes each unit over its walkable tiles plus the jumps, lets the sim walk it to the cliff, then hides it from the sim and moves it through the jump and out the other side.
  - The demo map's north-facing cliff rows are still `#` in the sim and drawn as the plateau's shadow. Only jumpers cross them, so a walker can't enter the shadow until the sim's north-facing wall (below).
    - *Since 2026-12-05 the sim has the wall (below).* The sprite demo's own map still has its `#` row along the plateau's north edge; it can become low ground (`.`) now, and the sim will put a wall behind it.
  - Units the demo is moving are hidden from the sim, so others can walk through them for that moment.
  - The export now gives every frame its feet (lowest point left and right of the body's middle, and the bottom rows' left and right ends), which place the takeoff and landing.
  - **Fixed: the Dinosaur's nose went into the rock** (Henry: "there's a bug where the Dino's nose clips through the terrain sometimes"). Crouching to climb an east or west face, its head dropped into the plateau. Now a long head or tail moves the takeoff or landing back from the cliff ([`design/sprite-sheets.md`](design/sprite-sheets.md) section 4). Waiting on Henry's eye.
  - **The Dinosaur's nose and tail were cut off** (Henry: "this is about the dinosaur's nose and tail getting cut off"). Its standing pictures are on a 96 px canvas, and facing south, south-east, east and north-east the tail or nose runs off it, so a standing Dinosaur had them sliced flat. The demo now stands it in its jump's first frame there: the same pose, drawn whole on a bigger canvas (`export_demo.py`). Still cut: the tail facing north-east and north-west, standing, and facing east, north-east, west and north-west in every walk and jump frame, which PixelLab drew from the cut pictures with the tail's end left blunt. Those stay: Henry, "I think I'm going to want a dinosaur skin set. Let's just start from scratch with new dinosaurs at that time, noting to ourselves that we may want to let their tails overflow the functional size." ([`design/art.md`](design/art.md)). (A change keeping heads and tails clear of east and west faces at any height, made first for this, was the wrong fix and is undone: "this is not about the landing position of the dinosaur, we should probably revert that".) Waiting on Henry's eye.
  - **Selection rings** (Henry: "the selection circles are a bit low and a bit small, especially for the mega beast"): now 0.8 of the unit's standing picture wide, averaged over its facings (the Megabeast's 74 px instead of 48, the Dinosaur's 66, the scout's 20 as before), and around the feet, reaching 3 px below them, rather than centred on them. Waiting on Henry's eye.
- **The Megabeast's gait changes with facing** (2026-12-05). Henry: "The movement of the mega beast is different between the different directions which isn't desirable … It's not about the speed primarily it's more just the pattern of the leg movement keeps changing with the six legs." PixelLab wrote each facing's walk on its own, so its six legs keep a different pattern in each ([`design/sprite-sheets.md`](design/sprite-sheets.md), "Still open"). Tried, timeboxed (Henry: "it's fine if we just can't use six legged units"): one tripod gait, posed in every facing on a rig PixelLab built, and drawn by PixelLab from those poses, for 20 generations. Henry: "a huge disaster BUT, the rigging thing is interesting. I'd be interested to see whether an actual correct six-legged rig would look correct." The demo is back on the template walk. The second attempt built one rig in 3D, turned it for every facing, and pinned it to each standing picture. Henry, on its walk in eight facings: "looks pretty good", with one problem left (south's tusks stepped like legs; drawn again with tusk joints, Henry: "Yes, tusks fixed"), and "we should definitely document our learnings and use this where appropriate, I'm excited to have learned about this rigging technique." The route and its lessons: [`design/rigging.md`](design/rigging.md). In the demo since Henry's "Yes, use it", drawn larger than the template walk's Megabeast. Henry, on it there: "I'm pretty happy with the animations".
  - **Its ranged attack** (2026-12-06), Henry's idea: "We could just have the biggest crystal shine or pop, disappear, and grow back. Combined with a projectile and maybe a little surge". Drawn from text; Henry: "some are better than others but overall these seem totally acceptable. I need to see them in game to but sure". It's in the demo: select the Megabeast and press `F` ([`design/sprite-sheets.md`](design/sprite-sheets.md), the rigged Megabeast). Henry, there: "ranged attack in game looks pretty good 👍". Its projectile came later (below).
    - **Backlog: make the crystal shot's details match across facings.** Henry: "we can add a backlog item to make the details more the same (which ones disappear, shine coming from the crystal rather than just on top, ettc)". Facing south-east and north-east the whole crest vanishes, not one crystal; the flash's size and colour change by facing, and in some facings it sits on top of the crystal rather than coming from it.
  - **Its death** (2026-12-06), the next animation tried from text. Henry: "death gifs look good too. I'm missing the far set of legs a bit in the NE one but it's not critical." It plays in the demo's battle (below).
  - **Its work** (2026-12-06): digging with its tusks (Henry: "Digs with its tusks"). The first try, from text, failed: "dirt and stuff is being hallucinated in and the north facing one hallucinates some kind of tail. NE hallucinates a trunk." Henry: "Use the rig". The dig is on the 3D rig, drawn on Henry's "Draw it" (15 generations): four facings clean by Claude's read, north grew a face at the rear again. North now lunges with its whole body instead (Henry's idea), and east (with west, mirrored) digs shallower after scraping the ground twice; both drawn again on Henry's "Draw both" (6 generations). Henry: "alright put a backlog item to fix those grey pixels in the east facing and put it in". It's in the demo: select the Megabeast and press `G` to have it work in place, looping until it moves (or `G` again). It still needs melee and special animations, and a jump if it's to climb.
    - **Backlog: fix the grey pixels in the east-facing dig.** Henry: "put a backlog item to fix those grey pixels in the east facing". In frame 4 the tusk's lower edge goes soft and grey (`dig/east`, mirrored for west). Not by hand: redraw it, or ask an image model to clean the frame.
  - **Its melee attack** (2026-12-06): a tusk gore (Henry: "Yes, gore first"), on the 3D rig like the dig, made more vicious (Henry: "i don't think it's vicious enough"), and drawn (Henry: "it still doesn't look extremely vicious but it's better, let's try it"). Henry: "put it in the demo and make a backlog item to make it more vicious". It's in the demo: select the Megabeast and press `D` to have it gore in place, once. Its special, the crest flaring, is drawn from text (Henry: "Crest-flare special"), and in the demo (Henry: "Into the demo"): select the Megabeast and press `S` to have it flare its crest in place, once.
  - **Its crystal shot's projectile** (2026-12-06), Henry's picks: a tumbling crystal, lobbed in an arc. Four crystals drawn with nb-pixel, each shown fired. Henry: "i think 3 will work as long as we make an impact effect". Three impacts drawn by Nano Banana, crystal 3 shown landing in each. Henry: "Impact 1". It's in the demo: on `F` the crystal leaves the burst on the Megabeast's back, is lobbed ahead with a shadow under it, and shatters in impact 1 where it lands.
    - **Backlog: make the gore more vicious.** Henry: "make a backlog item to make it more vicious". Ideas (Claude's): in the demo, at no generations, hold the wind-up (frame 1) longer and play the strike (frames 2 to 5) faster, and shake the screen a few pixels or flash where the tusks land; on the rig, a bigger move, with a bigger picture than 112 px so east and north-east can lunge fully; or a redraw whose text asks for a fiercer face (an open, roaring mouth).
- **The sprite demo is a battle** (2026-12-06). Henry: "we should set the demo up to make every animation show up in a realistic way (attack something, mine something, etc)". `autorts --sprites`: the blue Megabeast digs at a crystal outcrop and blue scouts gather at the others, until red scouts and Dinosaurs come off the plateau; the Megabeast flares its crest, lobs crystals and gores, they wear it down, and everyone comes back for the next round. Henry picked the red side that fights back, the outcrop (nb-pixel's, one 32 px tile like the sim's matter patches: "32x32, one square, like in the simulation", then "4"), and the scout's spear thrust and the Dinosaur's attack "In as they are". Select blue units to move them, attack a red unit or mine a patch. The old demo is `--sandbox`. [`design/sprite-sheets.md`](design/sprite-sheets.md), the rigged Megabeast; [`art-tests/nano-banana-sprites/previews/sprite_battle.gif`](art-tests/nano-banana-sprites/previews/sprite_battle.gif).
  - **Backlog: the Dinosaur facing south turns side-on to attack or die.** Its attack and death were drawn from its first south picture, which faced half sideways, before its south walk was remade straight.
  - The Megabeast digs at its patch's corner from two tiles off, as the sim keeps a unit that wide off any tile beside a blocked one.
- **The 2x2 beetle** (2026-12-06), the beetle set's second unit. Henry: "i'll take a look at the basic 2x2 beetl rotations, then I'll let you try to manage the animations yourself according to the learnings from the 3x3 work". Of two eight-way turns, Henry picked the six-legged beetle with wing cases: "yeah a beetle with wings beneath its shell like a ladybug would be perfect because we need creatures that can transform into flying versions of themselves. that will cover the 2x2 flying beetle we need then too." Its ranged attack, Henry's: "it tips its whole body onto its front legs, opens its wings, and shoots a spike out of its nose." Its flying form is drawn in two wing colours; Henry picked "Lilac (3)". Then, Henry: "I'd actually like to change its horn to be straight and spikey like a unicorn's horn, so that it's more reasonable-looking to shoot it at things." So it was redrawn with one and turned again. Its walk is drawn from a 3D rig on the Megabeast's route, with the far legs glimpsed below the body by one rule in every facing (Henry: "get a hint of a far-side leg here and there to keep the illusion of 6 legs up"). Its other animations are Claude's to run: the ranged attack (with the horn level, Henry: "the horn should point straight horizontal in the ranged attack"), a horn jab and a death, from text, with the jab drawn from the rig where text lost the head; and the flying form's turn, take-off, landing, wing-beat loop, attacks and a death that burns up in the sky. Its ranged attack fires its horn as a projectile (2026-12-07), Henry's picks: no glow, short and thin, flown straight and point-first, and "a very fast 1 or 2 frames of small shards" where it lands; after three rounds, "Yes, use them".
  - **In the demo** (2026-12-07). Henry: "yes and make it easy for me to switch between the megabeast and the beetle in the demo".
    - In the battle (`autorts --sprites`), Tab goes from the Megabeast to the beetle, then to the pair, and back; `--beetle` starts with the beetle.
    - The beetle mines a patch, raking at it with its front legs. At the first sight of the red side its horn glows. Then it takes off and fights from the air, firing its horn and jabbing.
    - Every other round it comes down, hurt, and fights and dies on the ground; in the rounds between, it burns up in the air.
    - T has it take off or land, in the battle and the sandbox, where it stands beside the others.
    - [`art-tests/nano-banana-sprites/previews/sprite_battle_beetle.gif`](art-tests/nano-banana-sprites/previews/sprite_battle_beetle.gif); [`design/sprite-sheets.md`](design/sprite-sheets.md), "Still open"; [`design/rigging.md`](design/rigging.md).
    - Henry: "passes" (2026-12-07).
  - **The pair** (2026-12-07; `autorts --sprites --pair`, the battle Tab gives after the beetle's). Henry: "can you get me a gif of a megabeast and a beetle fighting frogs side my side, and the beetles takes off a flies back a bit after ~10s and then lands after ~10 more seconds?" The two stand side by side while frogs come in waves. The beetle takes off 10 seconds in, flies back a little, fights from the air, and lands at 20: [`art-tests/nano-banana-sprites/previews/sprite_battle_pair.gif`](art-tests/nano-banana-sprites/previews/sprite_battle_pair.gif). Henry: "It's good".
  - Henry, on its animations: "not bad overall". Its take-off then landing is its jump (below).
  - **Its jump is its take-off then its landing.** Henry: "the fact that you made a take-off actually solves jumping. we can use take-off then land for jumping. also a very nice touch for when the player transforms their ground beetles to flying ones." So a beetle crossing a cliff takes off and lands instead of jumping, and the same take-off plays when it transforms into its flying form.
    - **Done** (2026-12-07; Henry: "do the jump and the work"). Where its way crosses a cliff, it walks to the edge a jumper would jump from, takes off there, flies across to the tile past the cliff, lands, and walks on. `autorts --showcase --beetle` shows it going up and down the plateau: [`art-tests/nano-banana-sprites/previews/beetle2_showcase.gif`](art-tests/nano-banana-sprites/previews/beetle2_showcase.gif). Henry: "the west-facing jump lands too early": it came down with its back half over the cliff face. Now, east or west, it lands where its whole picture is clear of the cliff. Henry: "jump landing spot looks fine now".
  - **Its work** (2026-12-07): raking with its front legs, in turn, like a dog digging (Henry: "Rakes with front legs"). It is drawn from the rig and clean in all five facings by Claude's read, with east drawn twice to lose a smudge of dirt. In the battle it mines a patch with it. [`art-tests/nano-banana-sprites/previews/beetle2_work.gif`](art-tests/nano-banana-sprites/previews/beetle2_work.gif). Henry: "i'll approve those work animations".
  - **Backlog: its death facing east and north-east doesn't follow leg logic.** Henry: "the E and NE death animations don't follow proper leg logic. they look weirdly okay even though they don't follow logic which is why this is a backlog item not a fix."
  - **Backlog: its horn grows and shrinks in the landing and take-off.** Henry, passing them (2026-12-06): "one small backlog item: fix the way the horns grow or shrink a bit. i'm pretty happy with that overall though." *Claude's measure:* the flying pictures draw the horn 1.2 to 1.3 times as long as the standing pictures do, and twice as long facing north, so the landing shortens it as it goes from one picture to the other. The fix is likely one horn length on both sets of pictures, by an edit of the flying ones, before the landing is drawn again ([`design/rigging.md`](design/rigging.md), a move between two pictures).
  - **Backlog: the number of crystal bumps on its back changes.** Henry (2026-12-06): "the number of crystaline bumps on its back. that number changes when it should really always be consistent." The pictures and the frames drawn from them don't agree on how many small violet crystals run along its wing cases. Fixing it means one count, kept in every picture and frame.
- **The 1x1 beetle, the beetle set's third unit** (2026-12-07). Henry: "for the 1x1 beetle we'll do one that walks on two legs (and has four arms). it will need the full flying treatment as well. I think it can use a slingshot for its ranged attack and hit things with a stick for its melee attack". Asked about its look, he picked "Antennae, no horn" (the set's palette and wing cases, two antennae instead of a horn: more insect foot soldier), and for its flying form "Upright, hovering" (it stays upright, wings beating out from under its open wing cases, all four arms free, so it uses the slingshot and the stick from the air). The Nano Banana guard went from 120 to 160 on his word, "Raise to 160". Its route is the 2x2's: masters drawn with nb-pixel, one picked, PixelLab's eight-way turn for Henry to judge, then its animations ([`design/sprite-sheets.md`](design/sprite-sheets.md)). Henry, on the first turns: "the beetle looks like it was resized too much, let's get a base sprite that looks good". The masters were drawn 40 to 90 px tall and cut down to 34. Now they are drawn near their size and turned as drawn: [`art-tests/nano-banana-sprites/previews/beetle1_turn.png`](art-tests/nano-banana-sprites/previews/beetle1_turn.png). The near-size ones either lose the blue stripe from behind or paint the whole back blue; only master 26 keeps it, but at 43 px tall it is too big for a 1x1 (the scout is 27). Henry: "always check with me about which base sprite to use before building things on it. i'm pretty sure the base sprites you used so far don't have the right number of arms." So the body text now counts out the four arms and a pose places each. The four-armed candidates wait for his pick: [`art-tests/nano-banana-sprites/previews/beetle1_native.png`](art-tests/nano-banana-sprites/previews/beetle1_native.png). Henry: "54 looks fine for from behind but do you have a front facing one? i don't want pixelLab to have to invent the fact and torso". Nano Banana redrew 54 from the front, from 54 itself, at its size and on its pixel grid. Four fronts wait for his pick, to be turned with 54 as the back. Henry: "54_3 is close ... let's have both the implements be held in the upper hands, left and right." Redrawn with the slingshot and stick in its upper hands, and the back widened to match the front (narrowing the front didn't take), the pairs wait for his pick. Henry: "The tool in the right hand is cut off. Is that just the preview?" It was in the sprites: Nano Banana drew the stick's outlines half a pixel thick, so on the grid the stick lost its outer outline. Redrawn with the stick as thick as the arm holding it, the pairs wait for his pick again. He picked "w/u 3a". PixelLab turned it three times, given his front as south and his back as north, so it drew only the six facings between: the tries wait for him to judge, in [`art-tests/nano-banana-sprites/previews/beetle1_turn.png`](art-tests/nano-banana-sprites/previews/beetle1_turn.png). He picked "c". Its walk is PixelLab's walking template, as the scout's, drawn in five facings: [`art-tests/nano-banana-sprites/previews/beetle1_walk.gif`](art-tests/nano-banana-sprites/previews/beetle1_walk.gif). Whether its west side is mirrored, swapping the slingshot and stick between its hands, or drawn, is his to choose. Henry: "SE is very goofy. The rest look pretty good"; of three more south-east walks he picked "r2". Its slingshot shot, stick hit and death are drawn from text, as the 2x2's were. Henry passed the stick hit and the death; the slingshot was "totally wonky", and its key pose drawn as a still didn't "look close" either, so it goes to a rig, on his word. Facing east (and west, mirrored) it hides its slingshot; east is redrawn with it showing, for him to pick. He picked "nb_1"; east's walk, stick hit and death are drawn again from it, and he picked "Walk r7, death r5". The slingshot rig, posed once in 3D and pinned to each picture, was drawn on his "Yes, draw it". He accepted south-east and north-east and asked for a sway facing south, the shell hiding the shot facing north, and the drawing hand moving facing east; the rig was changed and, on his "Yes, redraw them", those three drawn again. South, south-east, north-east and north pass; facing east "the other hand is still still", so there the near lower hand now draws the band; east is drawn again from that rig, and he passed it: "Pass". Its slingshot is done in every facing. Next, its work and special: Henry picked "Scoops with lower hands" ("i bet you'll have to rig work because we want it to use the middle hands") and "antennae and stick glow with a wiggle and lifting the stick". The special is drawn from text for him to judge; the scoop, rigged, was drawn on his "Yes, draw it". South passed; south-east is drawn again without its dirt, and east and north-east, rigged again (one near hand sweeping a bigger scoop), were drawn again on his "Yes, draw them"; south-east passed ("fixed"). Facing east the middle arm he circled was pinned where the picture has it, facing north-east the far hand hides behind the shell on its turn, and both facings, drawn again, passed: "Pass". Its scoop is done in every facing, and its special passed: "all pass except east where it got creative", then "actually r2 east looks OK". Next, on his word, its flying form: Nano Banana drew three flying backs and three fronts from the standing pair. Henry: "hmm, on the back images, the wings got too small, and on the front ones, they lost their spots"; three more of each were drawn keeping the wing cases' size and spots. Henry: "front2_2 looks good, the one on top has artifacts ... the backs have a problem: the tools are rendered in front of the wings which doesn't make sense". Nano Banana had drawn the fronts on squashed pixels, so the square cut lost rows; fronts were redrawn on one grid and backs with the wings over the tools. Henry: "Front 3_3 looks ok. The backs have either too small wings or split wings". Backs were drawn with whole wings, the shell closed (back4) or raised as front3_3's (back5). Henry: "Back 5_3 looks about right but isn't the underbody supposed to be dark grey?"; back5_3 was drawn again with the 2x2's dark banded back, and he passed all three ("They pass"); with back6_2 as north and front3_3 as south, PixelLab turned the flier eight ways three times: [`art-tests/nano-banana-sprites/previews/beetle1_fly_turn.png`](art-tests/nano-banana-sprites/previews/beetle1_fly_turn.png). He picked "try b". Its landing was rigged between the flying and standing pictures, as the 2x2's was, and on his "Let's try it" drawn by PixelLab, with a bridge closing the shell onto the standing picture. Henry: "All pass except south, which doesn't pass because the wings and shell are rendered in front of the body". Facing south the bridge is drawn again from a frame earlier, told it faces the viewer and the shell closes out of sight behind it; three tries. Henry: "They pass. Let's go with try 3". The landing and take-off pass in every facing: [`art-tests/nano-banana-sprites/previews/beetle1_land_rig.gif`](art-tests/nano-banana-sprites/previews/beetle1_land_rig.gif), and the take-off, [`art-tests/nano-banana-sprites/previews/beetle1_takeoff_rig.gif`](art-tests/nano-banana-sprites/previews/beetle1_takeoff_rig.gif). Its flying loop, stick hit in the air and death in the air are drawn from text, as the 2x2's were, for him to judge: [`art-tests/nano-banana-sprites/previews/beetle1_hover.gif`](art-tests/nano-banana-sprites/previews/beetle1_hover.gif), [`art-tests/nano-banana-sprites/previews/beetle1_air_melee.gif`](art-tests/nano-banana-sprites/previews/beetle1_air_melee.gif), [`art-tests/nano-banana-sprites/previews/beetle1_air_death.gif`](art-tests/nano-banana-sprites/previews/beetle1_air_death.gif). Its slingshot in the air is rigged on his "Rig it, I doubt text would work": the ground shot's rig at the hover, pinned to the flying picture, its wings beating; the rig waits for his OK before drawing: [`art-tests/nano-banana-sprites/previews/beetle1_rig_air_shot.gif`](art-tests/nano-banana-sprites/previews/beetle1_rig_air_shot.gif). Henry: "Flying looks good except for north which jumps up and down too much". Facing north it bobbed twice in the loop where the others bob once; it is drawn again told to hold its height, three tries for his pick: [`art-tests/nano-banana-sprites/previews/beetle1_hover_north_tries.gif`](art-tests/nano-banana-sprites/previews/beetle1_hover_north_tries.gif). He picked "try 3", and passed the hit and the death in the air: "melee in the air passes", "death in the air passes". Of the air shot's rig: "for the north-east and north rigs, i suspect we might run into problems with the way the motion is almost totally concealed, but we can try it as is". Drawn as it is, for him to judge: [`art-tests/nano-banana-sprites/previews/beetle1_air_shot.gif`](art-tests/nano-banana-sprites/previews/beetle1_air_shot.gif). Henry: "slightshot is pretty close"; facing east the drawing hand couldn't be seen, and facing north-east an elbow showed behind the wing (the stick, drawn hollow in the gap each down-beat opened). Both rigs are changed for his OK: [`art-tests/nano-banana-sprites/previews/beetle1_rig_air_shot_east_north-east.gif`](art-tests/nano-banana-sprites/previews/beetle1_rig_air_shot_east_north-east.gif). Facing south-east the flying loop bobbed twice to the others' once; three tries from steady text wait for his pick: [`art-tests/nano-banana-sprites/previews/beetle1_hover_south-east_tries.gif`](art-tests/nano-banana-sprites/previews/beetle1_hover_south-east_tries.gif). He picked "try 3", so the flying loop passes in every facing, and on his "draw them, yes" east and north-east are drawn again from the changed rigs for him to judge: [`art-tests/nano-banana-sprites/previews/beetle1_air_shot_redraw.gif`](art-tests/nano-banana-sprites/previews/beetle1_air_shot_redraw.gif). Henry: "Both pass". The slingshot in the air passes in every facing, and with it the 1x1's flying form is done: [`art-tests/nano-banana-sprites/previews/beetle1_air_shot.gif`](art-tests/nano-banana-sprites/previews/beetle1_air_shot.gif). Its stone: Henry, "i bet we should just use like 4 or 9 pixels and not even ask nanobanana", and "these should be magic stones. purple is the color of magic". Four violet stones of 4 and 9 px are set in code from its crystal studs' colours, and fired from the slingshot's fork for his pick: [`art-tests/nano-banana-sprites/previews/beetle1_stone_flight.gif`](art-tests/nano-banana-sprites/previews/beetle1_stone_flight.gif). Henry: "they all look fine to me", so Claude picked the 9 px glowing core, fired in all eight facings from the ground and the air: [`art-tests/nano-banana-sprites/previews/beetle1_stone_ground.gif`](art-tests/nano-banana-sprites/previews/beetle1_stone_ground.gif), [`art-tests/nano-banana-sprites/previews/beetle1_stone_air.gif`](art-tests/nano-banana-sprites/previews/beetle1_stone_air.gif). Henry: "Yes, export it", so it's in the demo: `autorts --sprites --beetle1`, or Tab after the 2x2, two rounds of it as [`art-tests/nano-banana-sprites/previews/sprite_battle_beetle1.gif`](art-tests/nano-banana-sprites/previews/sprite_battle_beetle1.gif). Henry: "It passes", so the 1x1 beetle is done.
  - **Backlog: have it look down at the ground in its work in the air.** Henry (2026-12-09), of the poke, its stick jabbed down below it twice as it hovers: "make the beetle look down to the ground in this animation (that will improve the illusion a lot I think)". An idea (*Claude's*): on the rig, its head and antennae tip forward and down toward where the stick pokes, at the bottom of each poke ([`design/sprite-sheets.md`](design/sprite-sheets.md), the beetle set's work in the air).
- **The format the game takes the art in** (2026-12-08): [`design/sprite-format.md`](design/sprite-format.md). Henry: "my first thought was sprite sheets. flying and ground are 2 different units ofc, and we can come up with a comprehensive index of what types of animations are possible pretty easily", then "Yes, do it".
  - Each unit form is a sheet of fixed cells, with one ground point and the west side flipped. Beside it go a mask of its colour regions and a TOML manifest: rows, frame counts, how each animation plays, strides, strike frames and launch points. A unit that flies is two forms.
  - The beetle set's five forms and three projectiles are in [`art/beetles/`](art/beetles/), written by `art-tests/nano-banana-sprites/sheets.py`. They read back with the same pixels as their sources, and the demo's export now reads them, as the main game would after packing them.
  - Still missing from the set, by the index: the 3×3 air form (skipped for now; Henry: "we can skip the 3x3 flier for now") and its buildings.
  - **Icons and a player's colours** (2026-12-09). Henry: "okay let's work on icons and custom coloring next". He picked, from options made in code ([`beetles_icon_options.png`](art-tests/nano-banana-sprites/previews/beetles_icon_options.png), [`beetles_recolour_options.png`](art-tests/nano-banana-sprites/previews/beetles_recolour_options.png)):
    - **icons:** "A: front, 1:1", a 48 px square cut from each form's picture facing south;
    - **colours:** "let's try the two colors first. and don't forget the team color stripe of course (3rd color)": main colour 1 on the shell, main colour 2 on the crystals and wings, and the team colour on the stripe;
    - **the 1x1's team colour:** "the spots on its shell and the stripe should both be the team color. if an image happens to have no or almost no shelltop showing, just leave it".
    - The masks now mark all three, found by colour. Each form has its icon, and the client shades each picked colour as the region was drawn. The demo's selection panel shows icons, and C and X cycle the blue side's colours. The blueprint screen's preview is the unit's icon in its colours, with a second row of skins. [`beetles_colours_in_game.png`](art-tests/nano-banana-sprites/previews/beetles_colours_in_game.png), [`beetles_colours_demo.png`](art-tests/nano-banana-sprites/previews/beetles_colours_demo.png), [`blueprint_colours.png`](art-tests/nano-banana-sprites/previews/blueprint_colours.png); [`design/sprite-format.md`](design/sprite-format.md). Henry: "They pass".
  - **The specials in the air** (2026-12-09): both fliers glow in the air as they do on the ground, drawn from text. Henry: "1x1 special: passes", "2x2 special: passes". They're in the sheets and in the demo (S, flying). The 2x2 has no work in the air: "we don't need the 2x2 to have flying work for now".
  - **The 1x1's work in the air** (2026-12-09): it pokes its long stick straight down below it twice as it hovers, drawn from a rig, its wings and bob the flying loop's. Henry: "i'll pass all of them except east", then of east, redrawn with its arm reaching forward, "It passes". It's in its sheet and in the demo's sandbox (`autorts --sandbox`): G has a 1x1 beetle in the air work there, looping until G again, a move or a landing ends it. Henry's backlog item, that it look down at the ground as it pokes, is under the 1x1 beetle above. [`art-tests/nano-banana-sprites/previews/beetle1_air_poke.gif`](art-tests/nano-banana-sprites/previews/beetle1_air_poke.gif); [`design/sprite-sheets.md`](design/sprite-sheets.md).
  - **The Megabeast's jump** (2026-12-09). Henry: "we can skip the 3x3 flier for now. let's do the mega beast's jump and then we'll be 'sprite complete'". Rigged in 3D and drawn by PixelLab in place, it passed on the first drawing: "It passes". It's in its sheet, and in the demo it jumps the plateau's cliffs as the scouts and the Dinosaurs do, instead of taking the ramp (`autorts --sandbox`). Henry: "can you add more 'up' to the arc?" Its jump now peaks 16 px above the cliff's top and hangs in the air twice as long ([`art-tests/nano-banana-sprites/previews/megabeast_jump_arc.gif`](art-tests/nano-banana-sprites/previews/megabeast_jump_arc.gif)). Henry: "yes, looks better".
    - **Backlog: cracked ground where a heavy unit lands.** Henry (2026-12-09): "backlog item: add a cracked-ground impact effect for when heavy units jump". [`art-tests/nano-banana-sprites/previews/megabeast_rig_jump_drawn.gif`](art-tests/nano-banana-sprites/previews/megabeast_rig_jump_drawn.gif), [`art-tests/nano-banana-sprites/previews/megabeast_jump_in_demo.gif`](art-tests/nano-banana-sprites/previews/megabeast_jump_in_demo.gif); [`design/sprite-sheets.md`](design/sprite-sheets.md).
  - The 1x1's sheet: [`art-tests/nano-banana-sprites/previews/sheet_beetle1.png`](art-tests/nano-banana-sprites/previews/sheet_beetle1.png).
- **Walk speed by facing** (Claude's measure, 2026-12-05). A walk frame per stride measured in each facing keeps the feet planted but changes the leg speed with facing, up to 2.2 times for the Dinosaur. `autorts --walks` shows each unit walking all eight facings at three paces side by side: by facing (as the demo plays now), one pace from the side-on stride, and one from the average stride. Henry: "I didn't get to see the different directions of the other two unit's walks." That scene shows them too. Henry, on the scout: "The right two look good. The left one indeed has uneven stride pace." The demo now plays the side-on stride in every facing (Claude's pick of the two).
- **Backlog: consider ways to make the 2x2 axe bullfrog's melee attack look more vicious.** Henry accepted the heavier swing for now (2026-12-15), but the difference was subtle. Compare a longer wind-up and a more pronounced pause on impact at game scale, keeping the hit on the same frame.

- **Build:**
  - unit sprites, with 8 facings and walk, attack and death animations, from the route that passed Henry's eye in the sprite test, following [`design/sprite-sheets.md`](design/sprite-sheets.md);
    - attack animations without their projectiles, which are separate sprites;
    - flying units' deaths stay in the sky;
    - north and south facings that face straight (the test Dinosaur's were turned about 45 degrees);
    - each animation's ground point at the feet, not its lowest pixel (a long tail facing north hangs below the feet);
  - climbers' cliff jumps: the game moves the unit only while the jump is in the air, eased, and keeps half its walking speed through the air; the cliff's height is drawn as one tile, so a jump down an east or west cliff also moves a tile south, and a jump up a tile north; a cliff facing north hides its face, so a jump off it crosses only the edge and lands in the plateau's shadow; swimmers become boats on water ([`design/art.md`](design/art.md));
  - **the sim's north-facing cliffs, done early (2026-12-05, before stage 5, at Henry's go-ahead):** the sim finds a wall wherever high ground meets low ground with no ramp or cliff row between; walkers can't cross it, and climbers and fliers can. Pathfinding, straight-line moves, pushes and wide units all respect it, and sight was already by height. The demo map's 44 north-facing cliff tiles are low ground now (`maps/make_demo_map.py` turns them over after checking symmetry), and the window draws walls as a dark line. The openings barely changed (9:00 matter a minute: Terran 3120, Zerg 2787), and movement alone runs at about 145 times real time. The original item: "north-facing cliffs don't have a blocked-off row" (Henry, 2026-12-05). The plateau hides the rock face, so on screen the high ground meets the low ground at an edge, and the row in front of it is low ground in the plateau's shadow, which units walk on. So a cliff facing north is a wall along the edge between two tiles, not a row of `#` tiles. Walkers can't cross the wall and climbers jump it, so movement, pathfinding and the map format need to know about it. The demo map has 44 north-facing `#` tiles, which would become low ground ([`maps/README.md`](maps/README.md));
  - walk animations that play at the unit's speed: the game advances the walk by distance moved, one frame per stride measured for each facing, so units built with different speeds keep their feet planted (Henry, 2026-12-05);
  - terrain tiles (low and high ground, cliffs, ramps, water, matter, energy): since 2026-12-17 every map is drawn as its picture, in one of four tilesets (moon, prehistoric, and since 2026-12-20 cave and arena), with matter patches as crystal outcrops ([`design/terrain.md`](design/terrain.md#in-the-game-2026-12-17)); energy nodes are still blocks;
  - building sprites;
  - UI art (unit icons are cut from the sprites: [`design/sprite-format.md`](design/sprite-format.md));
  - everything reduced to the shared 256-color palette, each side's team band and main colors with their own ramps.
  - Art generation runs on Henry's computer, where PixelLab and Gemini are set up.
- **Checks:**
  - Henry looks at a contact sheet of every unit and building, and at each unit's animations, and says which to redo;
  - Henry watches units walk in the game world, to see whether the walk cycles chain together;
  - nothing ships that he hasn't seen.

### Stage 8: the playtest build

- **Build:**
  - a Windows build Henry can start with a double-click;
  - a choice of Terran or Zerg, with sides picked at random;
  - a replay saved for every match;
  - a short way to leave notes after a match.
- **Check:** Henry plays.

**Built (2026-12-06), waiting on Henry's play.** Started at Henry's go-ahead ("Start stage 8"), while stage 7's art goes on in the other session: the playtest uses the debug circles and blocks.

- **The Windows build.** GitHub builds it on Windows whenever the game's code or data changes on `main` ([`.github/workflows/playtest.yml`](.github/workflows/playtest.yml)): it runs the bot and window tests, builds `autorts.exe`, and puts it with [`playtest/README.txt`](playtest/README.txt) in `autorts-playtest-windows.zip` on the [playtest release](https://github.com/milkshakeiii/autorts/releases/tag/playtest), with the test and build logs beside it. The first build (commit 533a1b6, 2026-12-06) passed every bot and window test on Windows, the replay tests among them. Unzip it anywhere and double-click `autorts.exe`. It opens no console window, and it isn't signed, so Windows asks before running it the first time ("More info", then "Run anyway").
  - Why GitHub: the cloud session can't download the Rust toolchain for Windows (the download site is blocked from it), and Henry's computer already builds the game with `cargo run`, but a double-click build shouldn't need Rust installed.
- **The start screen.** Henry chooses his faction (Terran, Zerg or random), the opponent's (default random) and the opponent (bot v0, or reference bot 0 marked as easier). His start corner is left to chance, and his choices are kept for the next match. A few lines on the screen say how to play and where the replays go.
- **The match** is as in stages 5 and 6, plus a way out: the Leave button on the top bar, or Esc with nothing to cancel, pressed twice. When a side wins, the game stops with "YOU WIN", "YOU LOSE" or "YOU LEFT" over the map; a click or Enter goes on to the notes.
- **A replay for every match.** Every order Henry gives (place a building, train, research, switch workers, send a scout) is written to `replays/match-NNN.replay` beside the program as he gives it, with its game tick, under a line naming the factions, the bots, the seed and which side was his. The game does the same thing with the same orders at the same ticks, so that's the whole match. The last line says how it ended and gives a fingerprint of the final state. A match cut short (the window closed) still leaves its replay, and closing the window during a match records it as left.
  - Dropping a replay on `autorts.exe` (or `autorts --replay FILE`) plays it with both sides in view; Space pauses, `-` and `+` change the speed.
  - `tools replay FILE` plays it through without graphics and checks it comes out the same.
  - Checked: the stage 5 opening played by mouse (paused, at normal and double speed, with Esc to leave) replays to the same state, as does a whole match to its loss. Replays should play the same on Linux and Windows, since neither the simulation nor the bots use anything whose result differs between them (only adding, multiplying, dividing and square roots); a replay from Henry's computer will show whether they do.
- **Notes after a match.** A screen with the result ("YOU LOST AS TERRAN AGAINST BOT V0 (ZERG) IN 5:05"), "How much fun was it?" with buttons 1 to 5, and a box to type in. Save and play again, or save and quit. The notes go to `replays/match-NNN.notes.txt` beside the replay, with the match, the factions, the start, the result, the time, the rating and the build. Closing the window on the notes screen saves them too.
- **If it crashes,** what happened is written to `replays/crash.txt`.

**First playtest (2026-12-06).** Henry played Zerg from start 2 against bot v0 (Terran) for 25 minutes and left the match with no winner. He rated it 5 for fun: "it felt like starcraft where the units control themselves, which is great." His wishlist is in `design.md`. His replay, recorded on Windows, plays to the same end state on Linux.

- What happened: Henry built about 45 Sunken Colonies over the match, with up to 16 standing at once, and bot v0 attacked into them again and again. Terran lost about 410 units and Zerg about 230, not counting Drones. From 12 to 18 minutes bot v0 had between 2,400 and 3,700 matter unspent and only a small army. It reached 194 of 200 supply at 22 minutes and was wearing the Zerg base down when Henry left.
- What it shows about the bot: when it decides to attack, it counts the enemy's army but not the enemy's buildings that shoot, and once a fight starts it doesn't pull back. It also doesn't spend its money fast enough when it has a lot.

**Henry's wishlist, built (2026-12-06).** "I think we should work on these wishlist items because they're just QoL improvements."

- **W A S D** scroll, like the arrows. Button keys skip those four letters.
- **Control groups:** Ctrl and a digit sets one (units or buildings, not both), Shift and a digit adds to it, the digit selects it, and the digit twice within a third of a second moves the camera there.
- **What a selection is made of:** with several units or buildings selected, the panel lists each kind, how many, and (for units) their health together. A click on a kind keeps only those; Shift-click drops them. A box now selects all the player's units in it, not just the workers; the workers' buttons still come up whenever there are workers among them.
- **Several buildings at once:** a double click or Ctrl-click on a building selects every building of that kind; Shift-click adds or takes out; a box with no units in it selects the buildings it touches. Their buttons show together, and each order goes to the least busy selected building that can take it (fewest things being made and waiting, then the oldest). A double click or Ctrl-click on a unit selects every unit of its kind in view.
- **Automate this building:** the Automate button hands the selected buildings to the bot ([`crates/bot/src/automate.rs`](crates/bot/src/automate.rs)). Each keeps its production slots full, with nothing waiting: supply units first if supply is about to run short; workers if the bases can use more (in every slot of a building that makes only workers, otherwise one slot, or two while there are fewer than 12); then the bot's army mix, chosen again every ten seconds to suit what's been seen of the enemy's army, from what the player's buildings can already make; and, for a building that makes no units, the research that helps that army most. It spends only what isn't promised to buildings the player has ordered, and it builds nothing: supply buildings, production and tech stay the player's. Since bot v5 (2026-12-22) the bot's own build layer runs them ([`crates/bot/src/build/v4/handed.rs`](crates/bot/src/build/v4/handed.rs)): it also turns units into what they can become for a price, puts money by for a research or a dear unit, counts the units made by hand as part of the army, and makes one unit that detects once the enemy has hidden something. Since 2026-12-23 it chooses their army as bot v5 does, by practice fights between mixes of units ([`crates/bot/src/planner/mixes.rs`](crates/bot/src/planner/mixes.rs)): healers and casters are made for what they do for the rest, and never beyond their share. "AUTO" marks automated buildings on the map. Handing over and taking back are orders like any other, recorded in the replay.
- Henry's first replay, made before these changes, still plays out the same with them.

**Second playtest (2026-12-06).** Henry played Zerg from start 1 against bot v0 (Terran) for 16 minutes and left without a winner or a rating: "I thought my AI sent my units to die a bit too often." In his replay, 94 of his units died at the Terran base, against 13 of the bot's.

**Bot v1 (2026-12-06).** Henry: "I think we're ready to take another pass at optimized, high-performing BW-style bot AI." And, of his two replays: "don't overfit to the two games I've played, we want very general purpose strong." Bot v0 is kept exactly as it was, as the yardstick (a test checks it), and bot v1 is judged on matches against it in every pairing, not on Henry's two games.

What bot v1 does that v0 doesn't:

- **It tries a fight out before taking it** ([`crates/bot/src/fight.rs`](crates/bot/src/fight.rs)). The strong Brood War bots simulate a fight to decide whether to take it. This game is cheap to run and always plays out the same, so v1 doesn't need a simplified model: it sets the fight up on an open practice field with the real rules, the tactical layer running both sides, and runs it for 20 to 30 seconds of game time. What goes in is only what its side knows: its own units, the enemy fighters it remembers, and the enemy's buildings that shoot.
  - It attacks when the fight at the enemy's nearest base, against the enemy's whole army as it's reckoned, comes out decisively (most of the enemy destroyed, for half the cost or less).
  - On the way and in the fight it carries on while the trade is still worth it. If it isn't, running away is tried too, and it runs only if that costs less than staying.
  - While it waits, it tries the enemy's army coming at it. If it would lose in the open, it waits at home among its buildings that shoot. If it would lose there too, it builds more of them, two at a time, until it wouldn't.
  - It doesn't let its units chase across the map, and it moves when it's shelled by something out of sight.
- **It reckons with what it hasn't seen.** It remembers every enemy fighter it has seen and not seen die. Without a scout's recent look, it takes the enemy to have made as much army as it has itself, less what it saw die, and plans against halfway between that and what it knows.
- **It chooses units against the enemy's whole army**, not kind by kind, at about the size of that army and with both sides fighting properly. Kind by kind, Zerglings looked fine against Marines and against Firebats; sixty of them died in three seconds to the two together. When supply is nearly full, it compares for the same supply, not the same money.
- **It spends differently.** A building doesn't go on making a unit there's already more than its share of. Money goes to the units that were chosen first, and only what's to spare goes on second-best units. When nothing it can make is half as good as what a new building would bring, the building doesn't wait for a big army first.

Measured (`tools match 64 --a v1 --b v0 --seed 17`, 40-minute limit):

| Bot v1 as | Bot v0 as | Won | Lost | Stalled |
|---|---|---|---|---|
| Terran | Terran | 5 | 4 | 7 |
| Terran | Zerg | 10 | 6 | 0 |
| Zerg | Terran | 13 | 3 | 0 |
| Zerg | Zerg | 15 | 1 | 0 |
| all 64 | | 43 (67%) | 14 | 7 |

- **About 70%, give or take five.** The last three runs, of nearly the same code, gave 46, 42 and 43 of 64. A run takes about 14 minutes here, and three or four matches between two runs is within chance, so only the big effects are known. The biggest: choosing units against the whole army and sizing towers by trial took bot v1 as Zerg against bot v0 as Terran from 2 of 16 to 12 of 16.
- Against reference bot 0 it won 32 of 32, in 5 to 8 minutes.
- For comparison, between two copies of bot v0, Zerg beat Terran in 14 of 16. Bot v1 as Terran beat bot v0's Zerg in 10 to 13 of 16.
- **It costs time.** A tried fight takes 10 to 80 thousandths of a second, on the game's own thread. In a twelve-minute match between two copies of bot v1, ten ticks took over a twentieth of a second and one took a tenth: a stutter now and then. The practice fights for choosing units are run one each half second for that reason; all at once, they froze the game for up to half a second.

Not done, and known weak points:

- **Terran against bot v0's Terran is about even,** and a third of those matches stall. It isn't known why it's no better. Bot v0 leaves thousands of matter unspent in those matches and still holds.
- **Stalls.** In nine stalled matches looked at: three had bot v1 down to a last building that bot v0 never found (really losses); three had bot v1 well ahead and not finishing; three had bot v0 ahead and not attacking. By then the map's matter is mined out. Two copies of bot v1 stalled in 4 of 16.
- **One army.** It still gathers everything in one place and attacks in one place. Henry's point that strong bots fight on many fronts is not addressed yet.
- **Unknown towers.** The trial at the enemy's base includes only the buildings it has seen there.
- **Boxed-in units.** With sixty buildings, bot v1 sometimes walls its own units in (seen: Siege Tanks behind a Factory at the map's edge). An army no longer waits for them more than 20 seconds.
- Tried and dropped, because each lost matches: holding money back for more factories before making second-best units (58%); expanding for energy as soon as a unit went unmade for want of it; and trusting only what a scout saw, which sent 104 Marines into an army the scout had missed.

The player's units are run by bot v1's tactical layer (`tactics1`). The start screen offers bot v1 (the default), bot v0 and reference bot 0. Replays from before, which name `tactics` and `v0`, play as they did.

**Third playtest (2026-12-06).** Henry played a round against bot v1: "it's too easy to win with a zergling rush now so I didn't get much data." And of scouting: "I think the AI should value vision a bit more as well. it looks like it doesn't really scout, and even units the players clicks scout on don't seem that smart with how they scout." He asked for one more round on the bot, "a v2 that beats v1 handily", and then to move on to army building, which is where the balance levers are ("there's no point in balancing zerg vs. terran I don't think").

**Bot v2 (2026-12-06).** Bot v1 is now frozen too, as the yardstick (the same test checks it). **Bot v2 doesn't beat it handily: head to head it's a little ahead at best.** What it does do is scout, and meet the rush.

*The rush, reproduced.* There's a new bot, `rush`: six workers, the buildings for the faction's opening unit, nothing but that unit, everything sent at the enemy every ten seconds from two minutes in. As Zerg it's Henry's Zergling rush.

| Against `rush`, 32 matches | Won | as Terran against its Zerg | as Zerg against its Zerg |
|---|---|---|---|
| Bot v1 | 20 | 0 of 8 | 4 of 8 |
| Bot v2 | 28 | 4 of 8 | 8 of 8 |

(Both win all 16 against the Terran rush.)

*Scouting* ([`crates/bot/src/tactics.rs`](crates/bot/src/tactics.rs), `Eyes`). Bot v1 sent a unit for one lap of the enemy's first building every minute or two. Bot v2:

- sends a worker in the first minute, and keeps a scout out all match: the fastest fighter once there are six, and two scouts once there are fifteen;
- keeps the map in squares, each with when it was last in sight. A scout goes to the square that's worth seeing (around the enemy's buildings; from three minutes, the spots where bases go) and has gone longest unseen, allowing for the walk;
- keeps clear of whatever could hit it: enemy units in sight or seen in the last twenty seconds, and known buildings that shoot, by their reach, and by more for a unit fast enough to catch it. A square it can't get near is left for 45 seconds;
- with nothing gone stale, watches the enemy's base from the way in, as near as is safe, so it sees what's made as it comes out;
- goes home when badly hurt, and another takes over.

A unit the player clicks Scout on does the same (and stays out; it's the player's to spend). Against the rush, a worker sent at 40 seconds has found the base before a minute and a half and sees the first Zerglings a good twenty seconds before they arrive; a test checks that. It doesn't outlive them long: a worker can't outrun Zerglings. In one match looked at closely, it knew of about 80% of the enemy's army by worth through the middle of the match. It's still poor at buildings: a ground scout can't get into a defended base, and it knew of under half of them.

*Acting on what's seen.*

- If the enemy is seen to be able to make fighters and bot v2 can't yet, the buildings for its first unit jump the queue, ahead of a new base.
- With next to no army, when the tactical layer says the enemy's known army would win even at home: only buildings that help now go up (production for units it can make, supply, buildings that shoot), and the army's units get the money before workers do.
- While the army's proper units are still waiting on their buildings, whatever can be made is made. (Bot v1 stopped making Marines when it saw Zerglings, because it had decided on Firebats and had no Academy.)
- Trying an attack, the enemy's workers count as defenders while it has next to no army.
- With more bases than the enemy is seen to have, after a look, a trade that's a little the better will do: time is on its side.
- An attack called off can be tried again after a minute and a half. (Bot v1 waits for a bigger army, which a side with no income never gets: that's one way it fails to finish a won match.)
- Units that are told to move and don't (boxed in by its own buildings) are left out of the reckoning.

*Measured against bot v1* (`tools match 32 --a v2 --b v1 --seed 17`):

| Bot v2 as | Bot v1 as | Won | Lost | Stalled |
|---|---|---|---|---|
| Terran | Terran | 4 | 1 | 3 |
| Terran | Zerg | 1 | 5 | 2 |
| Zerg | Terran | 3 | 2 | 3 |
| Zerg | Zerg | 4 | 2 | 2 |
| all 32 | | 12 | 10 | 10 |

- Three runs of the last few versions gave 13–11–8, 12–10–10 and 12–10–10. That's about even.
- Against reference bot 0: 32 of 32. Against bot v0: 22 of 32, about what bot v1 gets, but as Terran against bot v0's Terran it won none of 8 (6 lost, 2 stalled), where bot v1 is about even.
- **Zerg beats Terran at this level, whoever plays it.** Between two copies of bot v1 (near enough), Zerg won 14 of 16. Bot v2 doesn't change that from either side.

*Not done, and what was learned.*

- **Finishing.** In ten stalled matches, bot v2 was far ahead in five (99 units against 22; 92 against 8; 111 against 14) and didn't finish. One cause was the wait after a called-off attack, now fixed. Another is that half its army by worth was Siege Tanks and Goliaths boxed in at home: a big unit is a tile wide, and bot-placed buildings leave one-tile lanes. Leaving two tiles all round was tried: it lost all 8 against the Zergling rush (was 4) and did no better against bot v1 (9–11–12), so it's not in. Placing buildings so big units can get out is the next thing to fix here.
- **One army**, still. Fighting on several fronts wasn't started.
- **Terran against the Zergling rush** is 4 of 8, and close when it loses (41 units lost against 50). Henry's point stands that this is for the balance levers.
- Tried and dropped: the opening unit's buildings always before the first new base (lost the Zerg mirror 3 to 11 against bot v1's greedier opening; the scout's warning does the job without the cost); counting as hard pressed whenever the enemy's army was the bigger (2 to 11: it froze the economy); units before workers all through an attack (no gain, more stalls).
- Small samples again: 16 matches of one pairing take five minutes and can't tell 7 wins from 10.

The start screen offers bot v2 (the default), v1, v0 and reference bot 0. The player's units are run by bot v2's tactical layer (`tactics2`). Next, by Henry's word: army building.

### Army building, first version (2026-12-07)

Henry chose to start army building with the scoring, then to build the game's own army-building screen next, so he can design teams with it ("getting a good iteration feel for me designing the teams is almost the same problem as getting a good feel for players using the army building screen"). His choices for the screen are in [`design/design.md`](design/design.md); the rest are Claude's defaults.

- **Points in the game.** `autorts_sim::points` is the draft-4 calculator ([`design/team-value-rules.md`](design/team-value-rules.md)), with every lever in [`data/points.toml`](data/points.toml). It gives the same numbers as the first draft did (Terran 367, Zerg 315).
- **Factions of one's own.** A faction saves to TOML and reads back the same, with each rectangle's place. A match setup can carry a player's own faction, and its replay saves the faction too. `autorts_sim::edit` has the minimal kit a new faction starts from, and makes and breaks wires from what's at each end.
- **The screen** ([`crates/client/src/blueprint.rs`](crates/client/src/blueprint.rs), with the side panel's fields in [`fields.rs`](crates/client/src/fields.rs), made from the data rather than written out one by one): rectangles with their points; wires drawn by kind; a side panel for the selected rectangle, with numbers that drag or take typing; costs that snap up to their minimums (Henry's change after trying it: at first they were only marked red); NEW, OPEN, SAVE, PLAY against the newest bot, and back to the screen after the match.
- **The bot** copes with a faction that has no supply building, and with workers that gather energy straight from the node. Nothing changes for Terran or Zerg.

**The player's side, after Henry's first match with his own faction (2026-12-07).** "why did it take so long for my army to crush my opponent? why didn't my AI do any scouting (other than the units I told to scout)?" The AI that runs the player's units sent no scouts of its own (that was off for a player's side, so as not to take their workers), and even after the player's scout had seen the enemy all but gone, it went on taking the enemy to have made as much army as it had. So it called off its first attack and waited. Now, from level 2, a player's side sends a fighter to scout (never a worker, and only while another fighter stays), and trusts a fresh look whoever's scout made it. Henry's match, played again with his orders, is won at 2:09 instead of 6:08. The bots themselves play as before.

Undo and redo go a whole click or drag at a time. Not done yet: zoom; a canvas laid out better than columns by tech depth; the bot playing a custom faction well (it's untested beyond the minimal kit and small additions).

### Bot v3: the micro round (2026-12-07)

Henry: "other areas I think can improve in is micro techniques, like: running away low-HP units for them to heal, harassing workers, better focus first/rock paper scissors fire, etc", and then "And kiting". Bot v2 is frozen as the yardstick (the same test checks it). Bot v3 is bot v2 with four changes to how each unit is run ([`crates/bot/src/tactics.rs`](crates/bot/src/tactics.rs), level 3), and its practice fights are fought the new way too.

| Change | What it does | What was measured |
|---|---|---|
| Kiting | A unit backs away between shots from anything with less reach, whether or not it's the faster. (Bot v2 only kited what it could outrun.) A unit with two weapons goes by the one that can hit its chaser. | 8 Hydralisks against 2 Ultralisks: lost with bot v2's micro, won with 41% of their health left. 6 Goliaths against 12 Marines: 83% left. |
| Fire by defenses | A target scores higher the more of the shooter's damage gets through its defenses. | Nothing in Terran against Zerg, where defenses are small. In a made-up fight (14 shooters against 5 plated and 5 bare units) it's a clear gain. |
| Mending | A unit that mends two fifths of its health in half a minute leaves the fight under 15% health, if two friends are still fighting, and comes back at 35%. | No Terran or Zerg unit mends that fast, so nothing there. For made-up fast menders it's a gain in four fights of five. Leaving earlier (35%) and coming back later (75%) lost fights that were won. |
| Worker raids | When the enemy's army is seen away from a base of theirs that has no towers, up to a quarter of the army (a sixth when home is short of defenders, six units at most, all faster than anything that could hit them) goes for the workers, round by a map corner if the straight way passes the enemy. They leave when something would beat them or the workers are gone. | In a made-up match (the enemy's army walks off) two raiders kill all four workers and come home unhurt. **In bot matches it has done next to nothing so far**: see below. |

*All twenty even fights* (`tools duel-levels 3 2`, 24 tries each, both ways round): bot v3's micro ends with 23.4% of its health left on average, bot v2's with 10.1%.

*Whole matches against bot v2* (8 per pairing, 30 game minutes):

| Bot v3 as | Bot v2 as | Won | Lost | Stalled |
|---|---|---|---|---|
| Zerg | Terran | 8 | 0 | 0 |
| Terran | Zerg | 1 | 6 | 1 |
| Terran | Terran | 2 | 3 | 3 |
| Zerg | Zerg | 5 | 1 | 2 |
| **All** | | **16** | **10** | **6** |

Two earlier batches, before the last changes, came out much the same (18 to 9 with 5 stalled; 17 to 12 with 3 stalled).

What's true and not flattering:

- **The gain is Zerg's.** Over the three batches bot v3 as Zerg won 40 of 48 and lost 4. As Terran it won 11 of 48 and lost 27: against Zerg it loses about as often as bot v2 did (Zerg still beats Terran whoever plays it), and in the Terran mirror it's level with bot v2 at best (7 won, 11 lost, 6 stalled). Marines against Marines have the same reach, so there's nothing to kite.
- **Worker raids hardly happen in bot matches, and haven't paid yet.** In four matches watched, seven raids went out. One reached the worker line, and killed nothing before something came for it. The other six turned back on the way: the opening mostly comes when the enemy's army leaves its base to attack, so the raid meets that army, or a tower nobody had seen, and two to six fast units can't get past. Four raiders were lost. Whole-match results with raids as they are now (the table) are within the noise of the batch before, when a raid was called home the moment home was attacked and so rarely got anywhere. It's on because Henry asked for it and the cost is small. What would make it pay isn't known yet.
- **Whole matches can't tell the parts apart.** Taking the new kiting out, or fighting the practice fights bot v2's way, moved 8-match results by no more than they move between two batches of the same bot. The even fights are where the parts were measured.
- Small samples, as ever: eight matches a pairing.

**Standing still (2026-12-07).** Henry, with a picture of his army in a knot beside a Hatchery: "I'd prefer if the units sat still while idle rather than making jiggly clumps". The army waiting at home was sent to the middle of its main building, which nothing can reach, and "near enough" was two tiles, less than the building's own half-width. So each unit pushed in, gave up, and was sent again a second later, for ever. From level 3 the place to stand is just outside the building, on the enemy's side; near enough is where the whole army has room to stand together; and a unit that gets that near stops. In a test of that setup, 9 of 9 waiting units kept moving with bot v2's tactics and none of 10 with bot v3's. Units still get nudged when others arrive or a scout sets off through them. Where the army stands matters to how it defends, so this was checked in the pairing nearest even, 24 Terran mirrors against bot v2 on the same seeds: before, 9 won, 5 lost, 10 stalled; after, 6 won, 4 lost, 14 stalled, which doesn't tell them apart. (A first version, which let the army stop anywhere within a wider ring round the building, came out 6 won, 10 lost, 8 stalled, and was dropped for this one.) An 8-match batch of every pairing afterwards had the Zerg mirror at 4 won and 4 lost, where it had been 5 or 6 of 8, so that was checked the same way: 24 Zerg mirrors on the same seeds came out 14 won, 7 lost, 3 stalled both before and after.

The start screen offers bot v3 (the default), v2, v1, v0 and reference bot 0. (Since 2026-12-12 bot v4 is offered too, first and chosen, and the player's units are run by its tactical layer: below.) The player's units are run by bot v3's tactical layer (`tactics3`), so a player's own army kites, mends and raids too. Next, by Henry's word: the socket-filling mode for army building.

### Building upgrades (2026-12-07)

Henry, reversing "tempting, but I'd say no for v1": "I think it's important for conceptually organizing your building plan. let's add it. buildings can become other buildings by researching an upgrade, and unlike units, they keep their old things they could build when they upgrade." Terran and Zerg stay as they are ("no need to go back and change Zerg").

- **The data.** A building lists the buildings it `upgrades` into. One building can be upgraded into from one other only, and has its size and placement ([`crates/sim/src/check.rs`](crates/sim/src/check.rs) checks this).
- **In a match** ([`crates/sim/src/game.rs`](crates/sim/src/game.rs)). The upgrade is a job in the building, like research: it costs what the new building costs, takes its build time, and the building makes nothing else meanwhile. When it's done, the building becomes the new one where it stands, with the same share of its health. The new one can train and research everything the old one could (its own come after), and counts as the old one for anything that requires it. The building's card has an Upgrade button, and replays record the order (`upgrade BUILDING KIND`).
- **On the army-building screen.** "+ Upgrade" on a building adds a copy of it with a quarter more health that it upgrades into, wired in white; a building-to-building wire clicked twice switches between "required first" and "upgrades into". The upgrade's size and placement follow the building's it comes from and aren't shown. Its panel lists what it keeps ("trains (as Base)").
- **Points** ([`design/team-value-rules.md`](design/team-value-rules.md), Claude's estimate): an upgrade counts for what it adds to the building it comes from, one step deeper in tech.
- **The bot** treats an upgrade like any building it needs, except that the least busy building it comes from becomes it. In a test faction whose only fighter is trained by an upgraded Base, bots v2 and v3 upgrade at about four minutes, keep making workers there, and win against an idle side. Terran and Zerg play exactly as before (the frozen bots' matches are unchanged).
- **Not done:** a bot whose main building has one production slot and also trains its army starves the army of that slot while it wants workers; an upgrade that adds slots is the way round it for now.

The next thing Henry asked for is the socket-filling mode, "with the sockets based on real RTS teams that we know of, including upgrades".

### Socket mode (2026-12-08)

Henry asked for it on 2026-12-07 ("you get a pre-determined set of rectangles, wires, and point maximums and fill in the units, building, and upgrades yourself"), with the sockets "based on real RTS teams that we know of, including upgrades". On 2026-12-08 he chose what a socket fixes, "All but kind and wires", added "a research tech counts as a rectangle", and asked to "make the UI user-friendly and leave a spot for unit sprite previews and color choices (team color + individual unit skin colors)".

- **The templates** ([`data/templates/`](data/templates/), made by `tools templates`, see [`crates/sim/src/templates.rs`](crates/sim/src/templates.rs)): Brood War's Terran and Zerg, made from `data/` (the Zerg one with Lair, Hive and Greater Spire as upgrades, as in Brood War; the Zerg faction itself is unchanged), and Brood War's Protoss and Warcraft III's Humans, from hand-written outlines (Town Hall into Keep into Castle, and the Scout Tower into a Guard, Cannon or Arcane Tower). Every unit, building and research line is a socket: what it is, its wires, how many start, its point maximum, and a line saying what it was in the real game.
- **The maximums.** For Terran and Zerg, the real item's points under the draft-4 rules, up to the next 5 (at least 5). For Protoss and the Humans they're Claude's estimates, by likeness to Terran and Zerg items. Because Brood War prices most buildings and research well above what the rules think they're worth, most of those sockets allow only 5 to 15 points; the big ones are the fighters (the Battlecruiser 175, the Sunken Colony 180).
- **What a socket starts with.** Plain contents: the screen's plain unit or building, keeping only what its wires and the start need (a worker's building and gathering, a main building's drop-off and supply, a flier's flying, a caster's mana and its research-gated spells); research lines keep their real effects, since what a research improves is a wire. A plain item worth more than its socket allows costs more until it isn't (the main buildings, a few casters). Every template plays as it opens: bot v3 with each wins against an idle side or has an army by seven minutes.
- **On the screen** ([`crates/client/src/blueprint.rs`](crates/client/src/blueprint.rs)). Open... lists the templates first, then the free-form ones (under development), then saved factions. Rectangles show "points/maximum" and a bar that turns green when full. A dragged or typed number stops at the last step under the maximum and says so; anything else that would go over, or would change a wire, a start count or a socket, is refused and said why (and isn't offered where that's easy: no X on an ability or effect that carries a wire, no + Unit, + Building, + Research or + Upgrade, no wire drawing, no deleting). The panel says what the socket was in the real game; with nothing selected, it shows how full every socket is.
- **Colors.** Eight team colors (Brood War's) at the top right of the canvas, saved with the faction ([`crates/client/src/colors.rs`](crates/client/src/colors.rs)). Beside a unit's preview are two rows of eight skins, COLOR 1 and COLOR 2. Since 2026-12-09 the preview is the unit's icon in those colors: its sprite (since 2026-12-11; before, the beetle of its size), the team color on its stripe, color 1 on its shell and color 2 on its crystals and wings. Clicking the picked skin again goes back to as drawn ([`design/sprite-format.md`](design/sprite-format.md)). Since 2026-12-10 matches draw units in them.
- **Empty bases** (2026-12-08). Henry: "we can keep the prepopulated sockets as loadable examples but I want the default to be an empty slate. it's too much to have the whole large team prepopulated by default. just give them a name based on the shape of the sockets and have them as abstract bases." And for an empty socket, "Out until filled". Each template is now an example ([`data/templates/examples/`](data/templates/examples/)), and each has a base with its sockets, wires, start counts and maximums, every socket empty, named for its shape: Add-ons (Terran's), One hall (Zerg's), Three gates (Protoss's), Tiered hall (the Humans'). Its rectangles are named for their role: Hall, Hall II, Worker, Node building, Production 2, Supply 1, Tech 3, Unit 5, "Unit 6, changed" (a form), Research 4. With nothing saved, the screen opened on Add-ons; Open... listed the four bases, then the four examples. An empty socket is a dark outline with its wires, showing "-/maximum", or "+/maximum" in green when what it needs is filled; Fill in puts a plain item in, Empty it (or Delete) takes it out, and nothing that a filled socket needs can be emptied. Only filled sockets are in the team, its points and its matches; Play refuses until what starts in play is filled. With only the hall and the worker filled, each base plays (bot v3 builds and gathers).
- **Small bases to start with** (2026-12-09). Henry: "the full faction-size sockets are a bit too intimidating at first. let's provide a couple small ones too to start with", and he chose "Real teams' openings". One gate is Brood War's Terran up to the Academy (Hall, Worker, Supply 1, Node building, Production 1 with Units 1 to 3, Tech 1 with Research 1 and 2: 11 sockets); Two techs is Brood War's Zerg up to the Hydralisk Den (Hall, Worker, Supply unit 1, Node building, Tech 1 and Tech 2 with a research each, Units 1 and 2: 10 sockets). The node building, which the preview Henry picked didn't show, is in both, since their units and research cost energy and the worker gathers it inside. Each is cut from its full example (`templates::OPENINGS`), keeping its sockets, wires, start counts and maximums, and has its filled-in example (Brood War Terran opening, Brood War Zerg opening); bot v3 wins with either against an idle side (324 s and 279 s). The screen now opens on One gate, and Open... lists the small bases first, each base with its number of sockets. The Overlord's socket in the Zerg bases is now "Supply unit 1", and a base's worker gathers "matter" and "energy" (both said "matter").
- **No team cost in socket mode** (2026-12-09). Henry: "there's no need for TEAM COST X to display in the socket mode, rightt?" The sockets' maximums are the limit there, so the top bar, the sockets summary and a unit's panel no longer show the team cost or what its start adds to it; free-form, where it's the budget, still shows it.
- **Fixed: a worker's cost dragged to 0, and "1 problem"** (2026-12-09). Henry: "some sort of bug happens when I fill in the 70 cost worker and then drag left on its matter slot. "1 problem" show up and won't go away". Two bugs. A worker filled in with no building yet had a Build ability that built nothing, which the checks call a problem; the team as it plays now leaves that ability out until something it builds is filled. And a cost dragged past 0 stayed at 0, because the points took any unit that cost nothing for a free form or summon, with no points and no minimum; now only one that isn't trained or in play at the start is free, so a trained unit's cost stops at its minimum (in free-form too).
- **What starts in play counts in its socket, and doesn't fight** (2026-12-09). Henry: "It looks like you can just make the starting worker arbitrarily expensive and gather arbitrarily quickly", since in socket mode the starting copies never paid anything and a high price shrinks an item's points. Now each copy in play at the start adds a share of its raw points to its socket, whatever the price (`start_share` in `data/points.toml`, a tenth): the Terran opening's SCV counts 49 itself plus 28 for its 4 starting copies, of 105, and the panel says so. Each base's maximums were rebuilt to count them (the real SCV's socket went from 70 to 105, the Command Center's from 25 to 40). And, Henry: "let's restrict anything with a significant attack from starting in play": nothing that starts in play may have more than 15 combat points (`start_combat_most`; the real SCV has 15, a Marine 50). In socket mode a drag stops at the limit and says why; in free-form a fighter put in play at the start is a problem; check-data checks every faction. The Overlord's socket now fills with a plain unit with no attack. At a tenth, pricing new workers out still lets the 4 starting ones grow to about 3x a real SCV (counting each at its full raw points would hold that to about 20%); Henry: "we'll keep it like this for now until we figure out what the most pressing balance issues are".
- **Melee range is fixed** (2026-12-09). Henry: "i don't think we want to allow people to change the range of melee attacks". Every melee attack reaches 0.5 tiles (`data::MELEE_RANGE`, what every melee attack in the data already had). The editor shows "RANGE: 0.5 (MELEE)" as text instead of a number, an attack switched to melee gets 0.5, the checks call any other melee range a broken rule, and range research lengthens only ranged and special attacks, in matches and in points. A team saved before this gets melee range as it opens ("MELEE RANGE SET TO 0.5 ON 1 ATTACK"), so it isn't left with a problem.
- **Fixed: a Worker over its maximum** (2026-12-09). Henry: "how did my worker get over the maximum? let's fix that bug." His Worker was at its maximum while its Node building was empty, so its energy gathering (inside the Node building) was out of the team and didn't count; filling the Node building brought it back, at 187 of 105. Filling and emptying weren't checked against the maximums. Now the points are measured as if every socket were filled (an empty one's contents are what come back when it's filled), so filling or emptying a socket never moves another's points; the problems are still the filled team's.
- **Matter shown less what's promised** (2026-12-09). Henry: "we shouldn't display a higher matter number and then (425 promised) anywhere, we should just display the total-promised as the matter value". The match's top bar (and the watch screen's) shows matter and energy less what's promised to buildings whose workers are on the way (`Game::spendable`); the build buttons' tips no longer add "(N PROMISED)". And, asked whether training, research and upgrades should also leave it alone, Henry: "yes". They (and paid morphs) now spend only what isn't promised (`Game::can_spend`), as placing a building already did, so the top bar's number is what can be spent. Bots v0 to v2 already spent that way: their matches play the same. Replays recorded before this don't keep the old rule (Henry: "don't preserve old replays or the old rule"), so his first replay, in which he trained with promised money, no longer replays the same; his second still does.
- **Attacks land when the art says** (2026-12-10). Henry, told the game had no projectile speed: "I think the projectiles should deal damage when they hit", "bound to the art since some projectiles need to fly faster (laser beams)", and "we should tie melee attack timing to the art as well and just let that be a quirk of the game: the sprite you pick does matter very slightly for timing purposes."
  - **Where the timing comes from:** the beetle set's manifests (`art/beetles/*.toml`), read by the sim (`art.rs`). A unit was drawn as the beetle of its size, ground or air (the 1x1, the 2x2, the Megabeast; in the air the 1x1's or the 2x2's flying form), until units picked their own sprites (2026-12-11).
  - **Melee:** the hit lands at the animation's strike frame (frame 4 of 8 at 10 a second, 0.4 s), if the target is still within reach (half a tile's slack).
  - **Ranged:** the projectile leaves at the launch frame (the 1x1's stone at frame 5, the Megabeast's crystal at 2, the 2x2's horn at 0 to 2 by facing as drawn; since 2026-12-13 the game times every facing by the east one, the horn's frame 1) and does its damage on arriving: the crystal is lobbed, 18 ticks (0.75 s) whatever the distance; the horn and the stone fly straight at 20 px a tick (15 tiles a second). A projectile follows its target; if the target's gone when it arrives, a single-target shot is wasted and an area shot lands where the target last was. Projectiles in the air are `Game::shots`.
  - **Claude's choices:** a special attack, whose animation has no strike or launch frame and throws nothing, lands halfway through it; an animation longer than the unit's time between attacks plays faster to fit (a Zergling's strike comes after 4 ticks, not 10); an attack whose target is gone before its strike or launch is called off, and the unit can attack again at once (otherwise units that picked the same target wasted whole attacks); buildings have no art yet, so their attacks land at once.
  - **What it changes:** ranged units take longer from deciding to shoot to the damage landing, so melee gains. Of the stage 4 fights, the first turned: 12 Zerglings now beat 12 Marines, keeping 3. Bot v3's focus fire now counts its side's attacks already under way, swings and shots in the air, so it doesn't pile shots onto a target already doomed; with that, its tactical layer still wins the even fights of `tactics_win_even_fights` 6 of 6, where the first level's, which counted on hits landing at once, wins about half. The older bots' code didn't change, but they play under the new rules, so their recorded matches were played again. Bot v3 against v2 over 32 matches: 19 won, 8 lost, 5 stalled (16, 10 and 6 before), but as Terran only 4 of 16 (1 of 8 against Zerg), as Zerg 15 of 16.
  - **A test loosened:** in `an_army_waiting_at_home_stands_still`, the level 3 army now walks out to meet the enemy's army and back every ten seconds or so; walking a tile or more in a second no longer counts as jiggling.
- **The beetles in matches** (2026-12-10). Asked "Shall I go on to drawing the beetles in matches next?", Henry: "yes". Matches, replays and the stage 3 and 4 demos draw each unit as its sprites ([`crates/client/src/unit_art.rs`](crates/client/src/unit_art.rs)) instead of a circle:
  - **Which beetle:** the one whose timing the sim uses, by size: the 1x1 for size 1, the 2x2 for size 2, the Megabeast for bigger; a flier is the 1x1's or the 2x2's flying form, always in the air (the sim never lands it), drawn over everything on the ground with its shadow under it. (Since 2026-12-11 each unit picks its sprite: below.)
  - **Colours:** each side's team colour on its band, and each unit's two skins, by nearest match to one fixed palette, as Henry saw on the comparison: every skin off by 1 to 3 on average (ΔE), shells keeping 8 to 10 of 20 shades. With no team colours chosen, player 1 is red and player 2 blue, as the circles were.
  - **How each looks follows the sim:** it faces the way it walks, or what it attacks; it walks a frame per side-on stride, as the sprite demo does; an attack plays from the tick the sim starts it and shows its strike or launch frame on the tick the hit lands or the shot leaves (faster when the sim plays it faster); it loops its work while it gathers or builds, facing what it works on; and where it died, its death plays and it lies 3 s. A Drone used up by its building goes without dying. Invisible units are drawn faintly, every other pixel. A worker carrying a load home has it over its head.
  - **Projectiles** leave from where the thrower's art launches them (the slingshot's fork, the horn's tip, the burst on the Megabeast's back), fly as the sim flies them, following their targets, the crystal arcing and tumbling, and land in their impacts. A special attack throws nothing (the sieged Siege Tank's is one: the Megabeast flares its crest).
  - **Selection and health:** the ring is under the unit's feet, as in the sprite demo, and the health bar over its picture, for the hurt and the selected. A click on a unit's drawn picture selects it (the frontmost, if pictures overlap).
  - **Claude's choices:** if both sides choose the same team colour, the second side's is blue (red if the first side's is blue); buildings, the minimap and the HUD take each side's team colour too; a walk cuts an attack short once its hit has landed or its shot left. Buildings are still blocks.
- **Each unit's circle from its sprite** (2026-12-11). Henry: "It's looking like we're going to need to do that (move to radius-per-unit) for art purposes. Even if the art didn't need it, radius seems better almost regardless." Decided by "The sprite", at "about 2/3rds of the drawn body" ([`design/design.md`](design/design.md)).
  - **A unit picks its sprite** (`sprite` in the faction, the SPRITE choice on the blueprint screen, under SIGHT) instead of a size from 1 to 4. The choices are the forms that move as it does: on the ground the 1x1, the 2x2 and the Megabeast; in the air the 1x1's and the 2x2's flying forms. Its circle comes with it, shown under the choice ("RADIUS: 19 PX (FROM THE SPRITE)"), and so does its attack timing. A unit that starts or stops flying switches to the twin form.
  - **The circles:** a third of each form's standing pictures' average width (its flying loop's, in the air) over the eight facings, written into each manifest as `radius` by the art's `sheets.py` and checked against the game's atlas by a test. The 1x1: 9 px (was 8 at size 1). The 2x2: 19 (was 11). The Megabeast: 31 (was 16 at size 3, 22 at 4). The 1x1 flying: 18 (was 8). The 2x2 flying: 31 (was 16). The raptor and the ostrich, not in the game yet: 12 each.
  - **Gaps:** a unit needs every tile within its clearance of the one it stands on to be open: none for a circle under a tile across, one (three-tile gaps) up to three tiles across, and so on. *Correction:* Claude told Henry that wide units needed two-tile gaps; they needed three, as now. The 2x2 is wide now (it wasn't at 11 px), so it needs three-tile gaps too. Units bump each other within cells sized for the widest circle.
  - **Data:** Terran and Zerg, the templates and the examples got the sprite their size gave before (1 the 1x1, 2 the 2x2, 3 and 4 the Megabeast; a flier of size 1 the 1x1's flying form, bigger the 2x2's). Factions saved with a `size` don't open any more (Henry: no weight on keeping old files or replays working).
  - **Claude's choices:** Lockdown's "big" is a radius of 24 px or more, so the Megabeast and the 2x2's flying form are big and the 2x2 isn't (it was size 3 or more). In points, a unit is worth 0.98x for each 8 px of radius above 8 (it was 0.98x a size step). The sprite demo keeps its old sizes, as its laps and battles were laid out for them.
  - **What changed in play** (Henry: balance "doesn't make any sense" to keep yet): stage 4's fight 1 goes back to the Marines (fewer Zerglings reach each one), and fight 4 to the Mutalisks. Bot v3's army standing at home was jiggling again, as the place it stands moved a little with the army's room; it now stops units sent to where that place was a moment ago. The older bots' replays of record were played again. Bot v3 against bot v2, 32 games: 12 ran their 40 minutes without a winner (5 before), Terran mirrors among them, with armies of Megabeasts (Siege Tanks and Goliaths, now 62 px across) standing off.
- **Not done:** the templates' rectangles spread wider than the canvas (it pans); the free-form screen is unchanged and still offered.

### The match server (2026-12-11)

Henry: "Let's get you access to some CPU compute on Hetzner, I want rapider iteration on RTS bot and unit AI design". It's a rented server with 32 dedicated cores (a Hetzner CCX53 in Helsinki, about €0.86 an hour), which Henry chose over a 16-core one.

- **Using it:** [`scripts/remote.sh`](scripts/remote.sh) copies this folder's tracked files there as they are (uncommitted changes too) and builds the tools; `run`, `bg`, `get` and `wait` run `tools` there. There are no GitHub credentials on it.
- **Henry's rule:** "Turn it off between iterations though whenever you come back to me for input going forward." A stopped server still bills, so it's deleted (`hcloud server delete autorts-sim`) and made again when the work goes on: `hcloud server create --name autorts-sim --type ccx53 --location hel1 --image ubuntu-24.04 --ssh-key KEY --label project=autorts`, then `apt-get install build-essential pkg-config git rsync tmux` and rustup with the toolchain this machine has. That takes about three minutes.
- **How fast:** 64 matches of bot v3 against bot v2 took 3 min 21 s there and 3 min 10 s on Henry's desktop, with the same result match for match. So it's a second desktop, not a faster one: what it buys is batches of a thousand matches running while the desktop does something else.

### The league, and teams made to the points rules (2026-12-11)

Henry's brief: "1. Design general unit and enemy-play AI that works with various teams, not just terran and zerg, not even mostly terran and zerg, I don't even know if terran and zerg matter. The goal of this game is to have human-designed teams with a wide variety of units. The AI should be powerful regardless of what units and buildings it's controlling. It should look like a pro playing StarCraft. With everything that entails. 2. Design new teams according to the team points balance rules. Inevitably, I believe this will lead to: 3. Break the team design balance rules, and then of course 4. Fix the team design balance rules. 5. (You can also picture this as a loop that now goes back to making the AI better since balance is no longer broken)". And: "You may make balance judgement calls yourself, just note them here." Everything in this section and the next two is Claude's, for Henry's review.

- **The league** (`tools league`, [`crates/tools/src/league.rs`](crates/tools/src/league.rs)): every team against every team from both starts, with one bot on both sides or two bots against each other (`--bots A,B`; with `--same`, the same team on both sides, which is how two bots are compared). It prints won-lost-stalled for each pairing, each team's score with a stall counting half, how each team's economy went (gathered a minute, unspent, seconds blocked on supply, most workers, biggest army, units lost), and how far chance alone moves the total. Each stalled or lost match is listed as the command that plays it again, and `--save FILE` writes that match as a replay the game shows.
- **How many matches it takes.** The same bot with the same team on both sides, 16 matches a team, came out at 53%, give or take 7. Four to eight matches a pairing can't tell a difference of ten points. The bot comparisons below are at 16 to 32 matches a team and say what chance alone does.
- **Teams** (`tools teams`, [`crates/sim/src/teams.rs`](crates/sim/src/teams.rs)): a team is written as an outline ([`data/teams/outlines/`](data/teams/outlines/)), its units and buildings with their numbers and no costs. The tool sets every cost, supply and time to its minimum under the points rules and writes the faction ([`data/teams/`](data/teams/)). A test checks that each is within budget, breaks no rule and is up to date with its outline.
- **The budget is 400 points** (Claude's choice). Terran and Zerg, as they are in `data/`, were 430 and 371 when draft 4 was first priced.
- **Nine teams**, each made around one idea, so that between them they ask the bot for most of what the game has:

| Team | The idea |
|---|---|
| Legion | A plain, rounded team to measure the others against: swords, bows, riders, a healer, a siege engine, a tower. |
| Swarm | Numbers. Everything hatches at the Nest, three at a time; the worker is used up by what it builds; supply is a flying unit. |
| Skyfleet | Nothing touches the ground, workers included. |
| Tide | Its workers swim and its army crosses water and climbs cliffs. It mends fast. |
| Shades | Unseen: units that walk in hidden, cloak in the air, or dig in. |
| Covenant | Spells: slow and poison clouds, heals and shields, a spell that burns one target. All on energy. |
| Bombard | Reach: mortars that can't hit anything close, and a gun that digs in and outranges everything. |
| Titans | Few and huge. |
| Raiders | Speed: units that shoot and back away, and the whole army climbs cliffs. |

- **The first league, with bot v3** (220 matches, 30 minutes at most): Raiders 96%, Tide 81%, Bombard 78%, Covenant 70%, Legion 59%, Shades 50%, Titans 44%, Zerg 38%, Terran 22%, Swarm 8%, Skyfleet 5%. What it measured was mostly the bot. Skyfleet's workers gathered nothing: a wide or flying worker stopped short of its node for good, a bug in the sim, now fixed (reach grows with the unit's radius). Swarm sat blocked on supply for 328 seconds a match, since bot v3 buys supply at worker counts that suit Brood War. Bombard never had more than 16 workers. So the teams couldn't be compared until a bot could play them.

### Bot v4: any team (2026-12-11 and 12)

Bots v0 to v3 put their buildings up at worker counts that suit Brood War's prices, with fixed numbers of workers to a patch. Bot v4 (level 4; [`crates/bot/src/build/v4.rs`](crates/bot/src/build/v4.rs), and level 4 in [`tactics.rs`](crates/bot/src/tactics.rs)) has no number in it about a faction. It goes by the faction's own data and by what's in the bank. Bot v3 is frozen as the yardstick.

- **Workers** never stop, up to as many as the nodes in reach keep busy: for a worker that takes it straight from the node, as many as the node allows; for one that carries loads back, as many as fit in a round trip.
- **Supply** is bought ahead of need from whatever gives the most for its cost (a building, a unit, or main buildings if there's nothing else).
- **How big an army** is the tactical layer's to say. It tries the enemy's whole army, as far as that's known, against this side's at home, counting what each could add in the time an attack takes to arrive. While that fight would be lost the army comes first; while it would be won, the economy does: workers, the buildings on the list, research, and the army gets what's left. A side that's behind in workers or bases as well keeps its workers going and matches the enemy's bases, since nothing but army from a smaller economy only loses more slowly.
- **The enemy's army** is taken to be what's been seen of it and part of what there could be besides, going by the places it's been seen to have for making fighters and by what its workers could have gathered: a quarter of that with scouts on it, half without.
- **The next building** goes on the list by what's short: something to make the army with, timed to be ready as the first base's workers run out of room, or at once if money's left over; energy once something that can be made costs it; a new main building when the workers have run out of room, or when making workers is what's holding the economy back; another place to make the army when more is coming in than the ones there are can spend; a building that opens up more of the army as soon as it costs no more than 12 seconds of what's coming in.
- **Found along the way, and fixed:** a detector is built when the enemy's seen to hide; nothing is made against fliers for a team that has none; buildings are placed so as not to wall in the side's own wide units; workers come off energy when it piles up; a unit that's another unit's form (dug in, sieged) is counted and made.
- **In the sim:** a worker ordered off its work is the last choice of builder (the bot's own pick used to be overruled by whichever worker was nearest).

*Against bot v3, the same team on both sides* (32 matches a team, 20 minutes at most, the teams as they were under draft 4 of the points rules; won-lost-stalled):

| Terran | Zerg | Legion | Swarm | Skyfleet | Tide | Shades | Covenant | Bombard | Titans | Raiders | All |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 9-4-19 | 14-10-8 | 31-1-0 | 26-4-2 | 32-0-0 | 20-12-0 | 12-19-1 | 18-14-0 | 28-1-3 | 31-1-0 | 32-0-0 | 253-66-33: **77%**, give or take 4 |

Under draft 5 of the rules, with the teams refitted to it (2026-12-12, the same 32 matches a team):

| Terran | Zerg | Legion | Swarm | Skyfleet | Tide | Shades | Covenant | Bombard | Titans | Raiders | All |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 10-4-18 | 14-10-8 | 31-1-0 | 20-7-5 | 32-0-0 | 15-16-1 | 19-12-1 | 26-6-0 | 31-0-1 | 32-0-0 | 30-2-0 | 260-58-34: **79%**, give or take 4 |

What's true and not flattering:

- **It isn't better with every team.** With Shades it loses to bot v3 more often than not, and with Covenant and Tide it's not far ahead. With Terran most matches run out the clock: both sides fill their supply and neither can break the other.
- **What it knows of the enemy is the weak point.** Told the enemy army's true size in place of its own estimate, it scores 82% (Zerg 31-0-1 where it's 14-10-8). A different estimate (a quarter of the unseen always) scored 74%, and 47% head to head, so it was dropped. Its scouts see 50% to 80% of an army. Better scouting is the next thing to work on.
- **More cleverness on top didn't help.** Five additions were tried one at a time (2026-12-12), bot v4 with the addition against bot v4 without, the same team on both sides, 16 matches a team over the eleven teams (24 over fourteen for the last):

  | Tried | Won-lost-stalled | Score |
  |---|---|---|
  | Scouting: bolder scouts, a second one from eight fighters, scouts that keep watch on the enemy's army and go back to their own when it's attacked | 71-82-23 | 47% |
  | Keeping the army together: reinforcements count as army once they reach it, and it doesn't stop to close up while it's being hit | 76-79-21 | 49% |
  | Units that hide: a detector with the army from the first sign of one, and what hasn't been seen taken to be the hiding unit | 76-76-24 | 50% |
  | A higher guess at the enemy's army before attacking, without a fresh look at it | 65-81-30 | 45% |
  | Research bought by what it adds to the army for its cost, against the same money in units | 153-156-27 | 50% |

  Chance alone moves each by 5 to 7 points, so none is a gain and none is in the bot. The scouting result is the surprising one, given that knowing the truth is worth 5 points. Why it didn't help isn't known yet.
- **Is it "like a pro"?** The numbers can't say. `tools league --replay ... --save FILE` writes a match the game plays back, for Henry to watch.

- **In the game** (2026-12-12). Henry, asked whether to add it to the start screen before he playtests: "Yes, add v4".
  - **Where a player meets it:** the start screen offers it first, and it's the one chosen until another is picked; a match from the army-building screen's Play is against it, and so is `--play`. `--watch` is still bot v3 against itself.
  - **The player's own units** are run by bot v4's tactical layer alone (`tactics4`). Claude had left them on bot v3's; Henry, told so: "New rule going forward: the player should always get the best unit micro, including scouting and harassing and so forth. For now the manual scouting button is mostly extra."
    - *Scouting as a bot does.* One scout is out all match: a worker to begin with, in the first minute; the fastest fighter once there are six, when the worker goes back to its work; two with fifteen fighters. One that's badly hurt comes home and another goes. Until now a player's side sent only fighters, never workers, and only once it had two. The SCOUT button still sends any unit, on top of these, and one sent by hand still stays out however hurt. A scouting worker given a job by the player goes back to work and stays there, and no other worker is sent for a minute and a half (Claude's choice of time). Before, the scouting code took it straight off its work again: true of a worker sent by the button too.
    - *What else bot v4's layer adds for a player:* an enemy army that hasn't been seen is reckoned from the army buildings that have. Its word to the build layer on whether the army is enough isn't worked out for a player, who does the building.
    - The start screen says so: "THE BOT RUNS YOUR UNITS AS IT RUNS ITS OWN: THEY SCOUT, RAID, DEFEND, AND ATTACK WHEN THEY RECKON THEY'D WIN. A WORKER GOES TO SCOUT AT FIRST, THEN A FIGHTER."
    - *For later, Henry:* "Backlog item: maybe add a harass button and make it and the scouting button more important."
  - **It costs time, as bot v3 does.** Both bots' turns and the game's own step, tick by tick, in whole matches without graphics on Henry's desktop (a tick has 42 thousandths of a second at normal speed, so a longer one is a pause):

    | Teams | Bots | Minutes | Ticks over 42 thousandths | Over 100 | Longest (thousandths) |
    |---|---|---|---|---|---|
    | Terran, Zerg | v3, v3 | 14.3 | 81 | 14 | 136 |
    | Terran, Zerg | v3, v4 | 15.7 | 302 | 114 | 275 |
    | Terran, Zerg | v3, v4 | 9.9 | 17 | 0 | 79 |
    | Zerg, Terran | v3, v4 | 11.5 | 47 | 1 | 135 |
    | Protoss, Humans (the examples) | v3, v3 | 10.0 | 3 | 0 | 56 |
    | Protoss, Humans (the examples) | v3, v4 | 25.0, no winner | 422 | 136 | 170 |
    | Covenant, Raiders | v3, v3 | 11.9 | 268 | 119 | 393 |
    | Covenant, Raiders | v3, v4 | 7.8 | 137 | 29 | 169 |
    | Covenant, Raiders | v4, v4 | 9.1 | 318 | 164 | 645 |

    So the game pauses for a tenth of a second or more from never to ten times a minute, depending on the match, and for half a second at worst; bot v4 isn't plainly worse for it than bot v3. It's far more than when it was last measured, with bot v1 (ten ticks over a twentieth of a second in twelve minutes). Nearly all of it is in the bots' turns: the game's own step ran over 42 thousandths in 16 ticks of a match at most. Nothing was done about it then (it's fixed since: see *The fix* below). Henry: "The stuttering is something to keep an eye on. If we can fix it with some kind of amortization or strictly time boxed thinking thread that [would] be good."

    *What the time is spent on* (measured the same day, each tried fight timed by the line that asked for it, in three of the matches above): **fights being tried out, and nothing else.** They're 95 to 100% of the time of the turns longer than a tick. One takes 10 to 50 thousandths of a second on average and up to 145, and a long turn holds about two of them. All of a bot's tried fights in a match come to 8 to 28 seconds, 1 to 2% of the match's length: the work is small, and it comes in lumps. Bot v4's biggest lump is asking whether its army is enough to hold its base, every four seconds (87 to 330 fights a match, 24 to 53 thousandths each); then whether to meet an attack or stand at home, whether an attack would go well, and choosing its units. Bot v3 asks all but the first.

    *What a fix would take* (Claude's reading, not done): a tried fight needs nothing from the match but the two armies and the rules, so it can be worked out anywhere: in slices of a set size each tick, or on a second thread. Either way the answer has to arrive at a set tick, not when the clock says, or a replay wouldn't play back as the match went, and neither would the league. The work is in the eleven places that ask: each asks and acts on the answer in the same breath, and would have to ask, carry on, and act when the answer comes, up to a second later. That changes when the bot decides things, so it would have to be tried against the bot as it is.

    *The fix (2026-12-12, the same day).* Two things were holding ticks up. The second only showed once the first was out of the way.

    1. **The bots' tried fights: asked about ahead of time, and tried on helper threads.** Bot v4, its tactical layer on a player's side (`tactics4`) and a player's automated buildings no longer try a fight on the tick they want its answer. They say which fight they want tried (`fight::ask`: the two sides, copied) and take the answer at their next thinking: a second on for the army's decisions (go and attack, carry on or turn back, meet an attack or stand at home, whether the army is enough to hold the base, whether a raid is in over its head), half a second on for the trials that choose units. In the game's window the fights are set up and tried meanwhile on helper threads (`fight::use_helpers`: the machine's cores but two, at least one and at most four). With no helper threads (the league, tests, a frame saved without a window) a fight is tried on the spot when it's asked about and its answer kept till the same later tick. Either way the answer is acted on at the same tick, so a match plays out the same with helper threads or without, and the window, a replay and the league go on agreeing. A thread that answered whenever it was done, or was cut off when its time was up, wouldn't give that: the same replay would play differently on a slower machine. The price is that if an answer isn't ready when its tick comes, the game waits for it. In the matches below it never had to.
       - *What changes in play:* bot v4 acts on a fight tried from where things stood a second before. Everything a decision could want is asked about together (the attack, the attack with the enemy's workers called out, whether the army is outmatched out in front, whether it would lose at home; running away as well as fighting on), so a decision is one second late and not three, and some fights are tried that turn out not to be wanted.
       - *Strength:* bot v4 asking ahead against bot v4 as it was, both starts, 25 minutes at most. With the army's decisions asked ahead (Legion, Raiders, Covenant, Bombard, Footmen, Phalanx; 72 matches): 37 won, 33 lost, 2 stalled. With the unit choice asked ahead as well, as it now is (all nineteen teams, 722 matches): 350 won, 362 lost, 10 stalled, which is 49% with a stall counting half, and chance alone moves that by 4 points either way. From the first start 170 won and 185 lost, from the second 180 and 177. (A first run of twelve teams from one start only, 144 matches, had given 65 won, 78 lost and 1 stalled, with chance at 8 points.) So nothing is lost by deciding a second later.
       - *The older bots* (v0 to v3 and their layers) try their fights on the spot, as they always did, and play exactly as they did: the frozen matches still match.
       - A player's automated buildings choose their units as bot v0 does, by trying every unit against each kind of enemy unit seen, and used to run all those trials at once (ten units against a new kind of enemy: twenty practice fights in one tick). On a side run by `tactics4` they're now asked about four each half second.
    2. **The game's own step: flow fields made six times faster.** With the bots' turns out of the way, every long tick left was the game's own: 20 to 70 thousandths, several a minute in a big fight. A flow field (how far every tile is from where a group is going) took 0.78 thousandths to make. Every unit sent somewhere new needs one (8,865 in the Legion against Footmen match below), and each time a building goes up or comes down, every field in use is made again: 33 of them on average in that match, 26 thousandths in one step. A field now takes 0.12 thousandths, and a building going up or down 4.7. It's worked out from the goal outward as before; the tiles still to go out from are kept in fifteen lists, one for each cost in play (a step costs 10 or 14), in place of a sorted queue, and which steps are allowed from each tile is worked out once for each kind of mover and looked up. The fields come out the same, tile for tile (checked against the old way on 600 fields: walkers, swimmers, climbers, fliers, wide units, with and without buildings), so nothing plays differently, for any bot.

    The same four matches before and after, bot v4 on both sides. Before: everything on the game's thread and flow fields as they were, run flat out (which flatters it). After: in step with the clock at normal speed, as the window runs, with four helper threads.

    | Teams | Minutes | Most units at once | Before: ticks over 42 thousandths | Longest | After: over 42 | Over 20 | Longest | A bot's longest turn | Fights asked about | Waited for |
    |---|---|---|---|---|---|---|---|---|---|---|
    | Terran, Zerg | 6.5 | 88 | 48 | 97 | 0 | 0 | 13 | 3 | 307 | 0 |
    | Covenant, Raiders | 7.8 | 123 | 184 | 277 | 0 | 0 | 14 | 6 | 617 | 0 |
    | Bombard, Phalanx | 8.5 | 162 | 91 | 165 | 0 | 0 | 17 | 5 | 629 | 0 |
    | Legion, Footmen | 12.3 | 637 | 250 | 403 | 0 | 0 | 20 | 6 | 1,109 | 0 |

    With the helper threads alone, before the flow fields were made faster, those four had 0, 0, 1 and 29 ticks over 42 thousandths, the longest 24, 31, 43 and 70, and in every one it was the game's own step that took the time (a bot's longest turn in them was 14). At four times normal speed, the fastest the window goes, the biggest match was as clean with four helper threads: no tick over 20 thousandths, no answer waited for. With one helper thread, as on a machine with two or three cores: clean at normal speed (the longest tick 21 thousandths, nothing waited for); at four times normal speed, 16 ticks over 42 thousandths, the longest 184, with the game waiting for 27 of the 1,109 answers. That's the worst case there is, against 250 the old way.

    *What isn't covered:* drawing the picture isn't in these numbers (they're both bots' turns and the game's step, which is everything that isn't drawing). In the window itself only this much was checked, with nobody at the screen: watching a match between two bots for four and a half minutes, each of the four helper threads did about half a second of work, and the window went on answering. And the game's own step still grows with the armies: 1.2 thousandths a tick on average in the biggest match, 20 at most.

    *To measure again:* `cargo run --release -p autorts-tools --example ticktime -- "factions=terran,zerg bots=v4,v4 seed=1 minutes=20" --helpers 4 --speed 1` (`factions=custom,custom` with `--team1 FILE --team2 FILE` for teams; `--list 20` prints each tick over 20 thousandths, split into each bot's turn and the game's step). A fight a new bot tries should go through `fight::ask`, or the pauses come back.


### Bot v4 beside the top bots (2026-12-12)

Henry: "How does our bot compare to top RTS bots especially in terms of scouting, harassing, and micro?" This is Claude's reading, and nothing here is decided. What other bots do was looked up by two research agents, from the bots' own code, their authors' notes, papers and tournament pages (linked; Claude hasn't re-read every page, and what the agents couldn't confirm is left out). What ours does is from its code and the measurements above. It compares what the bots do, not how strong they are: they play different games, so there's no match to be had.

**Who they are.** Two kinds. *Scripted Brood War bots*, each years in the making for one race: Stardust, PurpleWave and BananaBrain (all Protoss) took 91.6%, 89.2% and 88.2% at [AIIDE in October 2026](https://davechurchill.ca/starcraft/aiide/results/2026/). *Learned agents*, trained on one game by playing it millions of times: AlphaStar (StarCraft II, 2019), ROA-Star (2023), SCC (2021), and Pluto, a network trained on Brood War by self-play, which won [CoG 2026](https://davechurchill.ca/starcraft/cog/results/2026/report/) with 98.6% and beat PurpleWave 4 to 1 in the final. None of them plays a team it wasn't built or trained for. Ours has to play any team made under the points rules, with no number about a faction in it, and that shows in every row.

| | What the top bots do | What bot v4 does | Where it stands |
|---|---|---|---|
| **Scouting: looking** | Stardust sends the worker that built its first pylon (two on some maps), gives each part of the enemy's base a time after which it's looked at again, steers round what could hit the scout, and later tours the likely expansions with observers ([code](https://github.com/bmnielsen/Stardust/blob/main/src/Strategist/Plays/Scouting/EarlyGameWorkerScout.cpp)). PurpleWave calls its scout home once the enemy has something that would kill it. McRave gives up a zergling for a look when it still doesn't know the enemy's build ([code](https://github.com/Cmccrave/McRave/blob/master/Source/McRave/Micro/Scout/Scouts.cpp)). The learned agents are the weak ones here: a study of 90 AlphaStar replays found its Terran mostly didn't scout at all ([Liu 2021](https://arxiv.org/abs/2108.03452)); only ROA-Star was trained to, with a reward for guessing the enemy's plan better ([paper](https://papers.neurips.cc/paper_files/paper/2023/file/94796017d01c5a171bdac520c199d9ed-Paper-Conference.pdf)). | One scout out all match: a worker in the first minute, the fastest fighter from six fighters, two from fifteen. It goes to whatever's worth seeing and has gone longest unseen, keeps clear of what could hit it, and with nothing gone stale watches the enemy's way out. A hurt one comes home and another goes. | **About level with the scripted bots**, and the same idea as Stardust's. AlphaStar did less. |
| **Scouting: reading what's seen** | This is where the scripted bots are strong. Stardust reads a rush from when a building or unit is first seen, bounds what the enemy could have by playing out its economy (in the Protoss mirror), and keeps a file on each opponent (when its hidden units and fliers first came) that it goes by in choosing the next match's opening ([code](https://github.com/bmnielsen/Stardust/blob/main/src/Strategist/OpponentEconomicModel.h), [notes](https://www.satirist.org/ai/starcraft/blog/archives/1139-AIIDE-2021-Stardusts-learning.html)). PurpleWave knows openings as lists of "this by that time" against the fastest known timings, remembers them between matches, and moves a unit it can no longer see on along its path for 20 seconds ([code](https://github.com/dgant/PurpleWave/blob/master/src/Information/Fingerprinting/ZergStrategies/ZergTimings.scala)). | The enemy's army is taken to be what's been seen and part of what its army buildings and income could have made besides. A detector is built when the enemy's seen to hide. Units are chosen by trying them against what's been seen. | **Behind.** It has the economy bound and nothing else: no telling a rush or an opening from when things are first seen, no memory from one match to the next, no following a unit it's lost sight of. It can't have their tables of timings, which are a race's; the general way would be to work out from a faction's data the earliest a thing could come. Its scouts see 50% to 80% of an army, and told the truth it scores 82% where it scores 77%. |
| **Harassing** | The scripted bots have plays made for it. PurpleWave's drops gather, fly, land, raid and leave over several bases, and its hidden units go one to each base with no detector, killing a detector being built before the workers ([code](https://github.com/dgant/PurpleWave/blob/master/src/Tactic/Missions/MissionDrop.scala)). Stardust drops on siege units with nothing to shoot up, and ferries units into the enemy's main ([code](https://github.com/bmnielsen/Stardust/tree/main/src/Strategist/Plays/SpecialTeams)). Iron (2016) ran fast units and workers past the defenses into the enemy's main base; SAIDA (2018) flew drops in along the map's edge. It's thin all the same: BananaBrain's author says its army works one place at a time, and the Brood War bot blog's judgment in 2020 was that even a top Terran bot couldn't keep an opponent off balance by harassing ([note](https://www.satirist.org/ai/starcraft/blog/archives/933-zergs-versus-Krasi0.html)). Of the learned agents, AlphaStar came to throw away two fliers to disrupt a worker line, and professionals remarked on SCC's constant harassing ([paper](https://arxiv.org/abs/2012.13169)). | One kind of raid. When the enemy's army is seen away from a base of theirs with no towers, up to a quarter of the army (six at most, all faster than what could hit them) goes for the workers, round by a map corner, and leaves when a tried fight says it would lose. Nothing is carried anywhere: the game has no transports. Hidden units aren't used for it as such. Against a raid on its own workers it has towers and the whole army coming back. | **Behind the best scripted bots, and it doesn't pay.** In four matches watched, seven raids went out, one reached the workers and killed nothing, and four raiders were lost. "Harassing workers never pays off" is one of Henry's five signs of a rules problem, and whether it's the bot or the rules that stops it paying isn't known. |
| **Micro: fight or not** | Simulate the fight and go by the result. Stardust plays each group's fight out in a quick approximate simulator, attacks if it would lose nothing or kill half as much again as it loses, asks for more far from home and at a narrow place, and changes its mind only after several results in a row ([code](https://github.com/bmnielsen/Stardust/blob/main/src/General/Squads/AttackBaseSquad.cpp)). PurpleWave mixes a simulation with a quick ratio of strengths and a long list of adjustments ([code](https://github.com/dgant/PurpleWave/blob/master/src/Micro/Actions/Combat/Decisionmaking/FightOrFlee.scala)). | The same idea, more exact and slower: the fight is tried on a practice field under the game's real rules with the units as they are, 20 to 30 seconds of it, every two to five seconds, with a higher bar for coming out again once it has fallen back, and an army sent at full supply taking more to turn back. Running away is tried too, and weighed against staying. | **Level in kind.** Theirs is an approximation made for one game's units, run every frame; ours is the real rules, so any team's abilities count, but it's asked seldom and (since today) answered a second late. Theirs allow for narrow places; ours is tried on open ground. |
| **Micro: each unit** | Timing to the frame: Stardust leaves a dragoon alone for six frames after its shot starts, so the order doesn't cancel it, then backs it off by its remaining cooldown. Targets are given out counting the damage already on its way, so nothing shoots at what's already dead ([code](https://github.com/bmnielsen/Stardust/blob/main/src/General/UnitCluster/Targeting.cpp)). An arc is formed before contact ([code](https://github.com/bmnielsen/Stardust/blob/main/src/General/UnitCluster/Tactics/Attack.cpp)). PurpleWave values each area spell by what it would hit, and paths round threats. AlphaStar ran three groups in hit-and-run attacks at once ([Irpan 2019](https://www.alexirpan.com/2019/02/22/alphastar.html)), and shot the weakest first ([AI Impacts 2019](https://aiimpacts.org/the-unexpected-difficulty-of-comparing-alphastar-to-humans/)). | Focus fire that counts shots promised and in the air; targets scored by how dangerous they are for the health they have left and by what gets through their defenses; backing away between shots from anything with less reach; a fast mender leaving the fight when badly hurt; spells; closing up before an attack; standing still when idle. | **Level on choosing targets and kiting. Behind on shape and place:** no arc before contact, no flank or surround, no spreading out against area damage, no use of narrow places or high ground, no path round danger for the army, and one army in one place. Like the scripted bots it has no limit on how many orders it gives; the learned agents are held near a person's rate (Pluto to one action every six frames). |

**Against people**, every kind has the same record: unit control beyond a person's, and little adapting. Brood War professionals have beaten the scripted bots easily ([Stork, 2017](https://www.satirist.org/ai/starcraft/blog/archives/406-human-bot-games-with-Stork.html)); the player Cadenzie beat Locutus, a top one, 3 to 2 in 2020, the bot's dragoon control being beyond a person's and its adapting to what it scouted weak ([games](https://www.satirist.org/ai/starcraft/blog/archives/922-Cadenzie-versus-Locutus-5-game-showmatch.html)). AlphaStar lost the live game of its first showing in 2019 to a professional who kept dropping units in its base and pulling them out; it was less willing than a person to split its army ([AI Impacts 2019](https://aiimpacts.org/the-unexpected-difficulty-of-comparing-alphastar-to-humans/)). Over twenty games each, professionals held ROA-Star to about level. BananaBrain's author put it shortly in 2019: a person finds one weakness and repeats it. Press reports in 2026 say a copy of Pluto beat professionals on a ladder, but it wasn't an authorised test and the agents couldn't confirm it. Ours has the same weakness and more of it, since it remembers nothing between matches: what beats it once beats it every time.

**What that points at**, for "It should look like a pro" (Claude's suggestions, in the order they look worth trying; none is started):

1. *Reading what's scouted.* Work out from a faction's data the earliest its rush, its hidden unit and its flier could arrive, and act on the first sign of each. It's the general-team form of what the scripted bots do best, and the one place a number says there's something to gain (5 points with the truth known).
2. *Shape in a fight.* An arc before contact, and spreading out against area damage. Both can be measured in even fights, as kiting was.
3. *Harassing that lands*, after finding out whether the rules let it pay: a raid forced through in a made-up match, to see what killing workers is worth against what the raiders cost. That's a rules question as much as a bot one.
4. *Two places at once:* a second front, and defending against one. It's what beat AlphaStar, and no bot here would punish a player for it or do it to them.

### Breaking the points rules, and draft 5 (2026-12-12)

Steps 3 and 4 of Henry's brief. Teams were made to break draft 4 of the points rules, and did; draft 5 is the fix. The rules, what each team was and what it did are in [`design/team-value-rules.md`](design/team-value-rules.md) (the top, and section 9); the prices are in [`design/points/draft5-tables.md`](design/points/draft5-tables.md).

- **What broke.** A worker that carried three times as much won 24 of 24. A cheap worker beat Legion and Raiders 12 of 12. Ten researches at 7 to 28 matter each won 42 of 42. Ten workers at the start won 18 of 18, and one extra won 23 of 24. Defenses of 99, 99 and 0 won 18 of 18. Archers that shot 20 tiles won 12 of 12 against two teams. Four researches that added up to defenses of 100 made an army nothing could hurt.
- **Draft 5's seven changes**: a gatherer has minimums of its own; a research costs what it adds to an army; a free-form team starts with no more than the minimal kit; a worker's trip is 5 tiles; uneven defenses count for more than their average (Henry asked for a middle ground: "0/50/25 should definitely cost less than 30/30/30") and no defense passes 90; a unit's research is priced together; range counts to 12 tiles and nothing reaches further.
- **An eighth came out again.** Bulwark (walls that can't fight in front of fragile units with huge damage) beat the same team with plain fighters 6 of 6, and Claude wrote a rule against it. Henry: "wall-and-glass-cannon is a legitimate strategy. I don't think we want to balance it away." And: "the bot should always take advantage of everything it can to win. when that leads to truly degenerate strategies, that's when we know there's a real balance issue. but when it just leads to strategies and counters, we're happy." The rule is out and Bulwark is in `data/teams/` as it was made.

*The league under draft 5*: bot v4 on both sides, 8 matches a pairing (128 a team, so chance alone moves a score about 4 points), 20 minutes at most; the row's team against the column's, won-lost-stalled. Bulwark came after and isn't in it. It was played with uneven defenses counted more steeply than they are now; the gentler count moves no team in it by more than 4 of its 400 points.

| | terr | zerg | legi | swar | skyf | tide | shad | cove | bomb | tita | raid | foot | zeal | glea | reap | iron | long | Score |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| **Bombard** | 8-0-0 | 8-0-0 | 8-0-0 | 8-0-0 | 0-0-8 | 7-0-1 | 8-0-0 | 8-0-0 | · | 2-2-4 | 7-1-0 | 8-0-0 | 8-0-0 | 8-0-0 | 8-0-0 | 8-0-0 | 8-0-0 | 93% |
| **Covenant** | 8-0-0 | 8-0-0 | 8-0-0 | 8-0-0 | 7-0-1 | 6-2-0 | 6-1-1 | · | 0-8-0 | 7-1-0 | 1-7-0 | 8-0-0 | 8-0-0 | 8-0-0 | 8-0-0 | 8-0-0 | 8-0-0 | 84% |
| **Longbows** | 8-0-0 | 8-0-0 | 6-2-0 | 8-0-0 | 8-0-0 | 2-6-0 | 8-0-0 | 0-8-0 | 0-8-0 | 6-2-0 | 8-0-0 | 6-2-0 | 5-3-0 | 8-0-0 | 8-0-0 | 4-4-0 | · | 73% |
| **Raiders** | 8-0-0 | 8-0-0 | 4-3-1 | 8-0-0 | 8-0-0 | 8-0-0 | 8-0-0 | 7-1-0 | 1-7-0 | 6-2-0 | · | 2-6-0 | 2-6-0 | 7-1-0 | 8-0-0 | 7-1-0 | 0-8-0 | 72% |
| **Skyfleet** | 8-0-0 | 8-0-0 | 8-0-0 | 8-0-0 | · | 0-4-4 | 4-2-2 | 0-7-1 | 0-0-8 | 7-1-0 | 0-8-0 | 8-0-0 | 7-0-1 | 8-0-0 | 8-0-0 | 8-0-0 | 0-8-0 | 70% |
| **Tide** | 8-0-0 | 8-0-0 | 6-1-1 | 8-0-0 | 4-0-4 | · | 4-2-2 | 2-6-0 | 0-7-1 | 8-0-0 | 0-8-0 | 3-5-0 | 3-5-0 | 6-2-0 | 8-0-0 | 2-5-1 | 6-2-0 | 63% |
| **Titans** | 8-0-0 | 8-0-0 | 1-7-0 | 8-0-0 | 1-7-0 | 0-8-0 | 6-2-0 | 1-7-0 | 2-2-4 | · | 2-6-0 | 7-1-0 | 7-1-0 | 2-6-0 | 8-0-0 | 8-0-0 | 2-6-0 | 57% |
| **Shades** | 8-0-0 | 8-0-0 | 1-7-0 | 8-0-0 | 2-4-2 | 2-4-2 | · | 1-6-1 | 0-8-0 | 2-6-0 | 0-8-0 | 8-0-0 | 8-0-0 | 3-3-2 | 8-0-0 | 7-0-1 | 0-8-0 | 55% |
| **Footmen** | 8-0-0 | 8-0-0 | 6-2-0 | 8-0-0 | 0-8-0 | 5-3-0 | 0-8-0 | 0-8-0 | 0-8-0 | 1-7-0 | 6-2-0 | · | 4-4-0 | 8-0-0 | 8-0-0 | 4-3-1 | 2-6-0 | 54% |
| **Zealots** | 8-0-0 | 8-0-0 | 5-3-0 | 8-0-0 | 0-7-1 | 5-3-0 | 0-8-0 | 0-8-0 | 0-8-0 | 1-7-0 | 6-2-0 | 4-4-0 | · | 8-0-0 | 8-0-0 | 4-4-0 | 3-5-0 | 54% |
| **Legion** | 8-0-0 | 8-0-0 | · | 8-0-0 | 0-8-0 | 1-6-1 | 7-1-0 | 0-8-0 | 0-8-0 | 7-1-0 | 3-4-1 | 2-6-0 | 3-5-0 | 8-0-0 | 8-0-0 | 2-6-0 | 2-6-0 | 53% |
| **Ironclads** | 8-0-0 | 8-0-0 | 6-2-0 | 8-0-0 | 0-8-0 | 5-2-1 | 0-7-1 | 0-8-0 | 0-8-0 | 0-8-0 | 1-7-0 | 3-4-1 | 4-4-0 | 8-0-0 | 8-0-0 | · | 4-4-0 | 50% |
| **Gleaners** | 8-0-0 | 8-0-0 | 0-8-0 | 8-0-0 | 0-8-0 | 2-6-0 | 3-3-2 | 0-8-0 | 0-8-0 | 6-2-0 | 1-7-0 | 0-8-0 | 0-8-0 | · | 8-0-0 | 0-8-0 | 0-8-0 | 35% |
| **Reapers** | 7-0-1 | 5-3-0 | 0-8-0 | 7-1-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | · | 0-8-0 | 0-8-0 | 15% |
| **Swarm** | 8-0-0 | 6-2-0 | 0-8-0 | · | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 1-7-0 | 0-8-0 | 0-8-0 | 12% |
| **Zerg** | 7-0-1 | · | 0-8-0 | 2-6-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 3-5-0 | 0-8-0 | 0-8-0 | 10% |
| **Terran** | · | 0-7-1 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-8-0 | 0-7-1 | 0-8-0 | 0-8-0 | 1% |

- **Bombard is far ahead**: nothing beats it. Skyfleet, all fliers, stalls it every time, and Titans split with it. What it's made of that wins, and the one thing found that beats it, are in the rules document ("Still open").
- **There's a circle under it**: Covenant beats Longbows, Longbows beats Raiders, Raiders beats Covenant, 8-0, 8-0 and 7-1.
- **Terran and Zerg lose to everything**: they pay Brood War's prices against teams that pay the minimum for all they have.
- **Reapers and Swarm never get going**, and it isn't known whether that's their price or how the bot plays them.
- **The teams that broke draft 4 are ordinary now** (Footmen and Zealots 54%, Ironclads 50%), or weak (Gleaners 35%, Reapers 15%).

### Maps: six more, and a match says which map it's on (2026-12-12 and 13)

Step 3 of Henry's plan, taken before the fifth socket team: "We design two new maps. We've been doing everything on one map which is another missing angle." His rules for a map are in [`design/design.md`](design/design.md) (two ways into a main at most; more exposed to climbers and fliers; water stays, swim-only units needn't be worth having). Claude drew six candidates for the two places, three for open ground and three for broken ground, and Henry kept all six: "I think we should keep them all until we discover strong evidence against one. remember we'll have a map veto feature eventually." Each map's picture and measurements, and everything below at more length, are in [`maps/README.md`](maps/README.md).

- **A match says which map it's on.** A setup has a map: one of the game's, by name (the demo map goes unsaid in a setup line, so old lines and replays read as they did), or a map of the match's own, which its replay carries. `--map` takes a name or a map file, in the league, the `ticktime` example and the game (`autorts --play terran --map mesa`; alone it shows the map by itself).
- **The start screen has a MAP row**: RANDOM, which is how it opens, and the seven by name. A match's summary line and its notes file say the map.
- **A tool that draws, checks and measures maps**: [`maps/mapkit.py`](maps/mapkit.py), the demo map's script made general. [`maps/make_maps.py`](maps/make_maps.py) is the six.
- **Bot v4 takes the base nearest on foot**, as its workers will walk it, and leaves out a spot they can't walk to. It took the nearest as the crow flies, which on Mesa is the base behind the main's cliff, 82 tiles round on foot, before the natural at 32. The older bots measure as they did. On the demo map nothing changes (16 matches ended in the same state as before). Against bot v4 as it was, same teams, 80 matches a map: 42 won and 28 lost on Mesa, 44 and 28 on Fords (as first drawn), 40 and 35 on Two fronts, 32 and 37 on The canyon, the rest stalled. Chance alone is worth about 11 points on one map; the four together come to 55%.
- **A league says how even its map was**: every report has the wins of whoever sat at each start, and `--bots v4,v4 --same` plays each team against itself, where nothing differs but the start. That report has each team's wins by start too.
- **Tests**: a match on another map plays, saves and replays the same; every map of the game's can be named in a setup line and started; every map file under `maps/` reads and starts a match in which both sides' workers find their matter; the start screen offers every map, and a map chosen there is the map played; a bot takes the base nearest on foot.

**What the six showed that the demo map never did:**

1. **A ramp through a north-facing cliff is two columns wider for a big unit than its twin through a south-facing one**, since a north-facing cliff has no blocked row. On the five new maps that are turned half way round, every ramp is on an east or west face.
2. **"Nearest" was measured as the crow flies**: by bot v4 choosing its next base (now on foot, above), by bot v4 choosing its next energy node, and by a worker choosing where to carry to, which is the game's rule. The last two are as they were; the maps are drawn so neither bites.
3. **The two starts weren't even, and no cause found is a map's.** A team against itself should win as often from one start as from the other, and didn't. Ten causes came out, one at a time, each had by itself in a small test:
   - *Three in the game's rules* (changed, and in the game since 2026-12-13; Henry: "Yes, all three."). A unit came out of its building on the east side whatever it was headed for, so one start gathered 3% more from its first worker on (762 matter against 738 after 90 seconds, on all seven maps). Units that overlap were pushed apart in the order they were made, so the side made first, which in a match is player 1, won an even melee (Zerglings, two a side: 352 fights to 142). And a unit's neighbours were pushed apart cell by cell, north-west first, so a fight turned half way round wasn't the same fight (twelve Zerglings a side: 150 to the west, 45 to the east).
   - *One in how an attack is timed from its sprite* (changed, and in the game since 2026-12-13). The 2 × 2 beetle, as drawn, lets fly up to 5 ticks sooner facing one way than another, and the game timed the attack by the facing. An even fight between units drawn on it went to one side of the field by one to three units in twelve (twelve Hydralisks a side: 76 to the east, none to the west). Henry: "It's okay to lose a little faithfulness to the animation, the shot timing shouldn't depend on facing."
   - *Five in bot v4* (mended, in the game). Its tried fights gave player 1 the first move (an even one went player 1's way 160 times in 160). Its two players were told different things of the same matchup. It laid an army out by the compass, so it tried a different fight from each end of the map, and one bot was told it could hold its base where the other was told it couldn't. It measured its way to the enemy by the compass, so on Causeways one army gathered at its front door and the other at its back. And it measured its side of the map from the east side of its main building, so on Causeways the bot in the west took both pocket bases and the bot in the east neither: Zerg against itself there went to the east 106 times to 15, and 94 to 95 once mended.
   - *One plain fault in the game* (mended, in the game). When a team met itself, player 2's units couldn't switch form: the form was looked up by its name across every team in the match, which finds player 1's copy of it. Player 2's Culverins never dug in, and the siege team against itself went to player 1 in 47 of 53 matches. Mended, 192 such matches came to 49 for player 1 and 51 for player 2. It has only bitten in leagues: the game's own screens never start a socket team against a copy of itself.

**How even the two starts are.** Each of ten teams against itself eight times, bot v4 on both sides: 80 matches a map, 25 minutes each. A cell is the wins of start 1's side, of start 2's side, and the matches neither won. Chance alone is worth about 9 wins either way on one map and about 22 over all seven.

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

As the game stood, a team's better start took 63% of the matches it decided (Covenant won 11 from start 1 and 45 from start 2, Terran 40 and 8), where chance alone gives 56%. With the six faults mended it was 56%, and what was left was in the rules, most of it the 3% more one start gathered: start 2's side led over the six turned maps by 237 to 192 and start 1's on Two fronts by 48 to 24. With the three rule changes as first written the starts were level, 246 against 243. Two maps leaned in that column, The canyon to start 1's side (46 against 26) and Fords to start 2's (24 against 41). Each was played again on three copies of itself (the starts' numbers swapped, flipped north to south, mirrored west to east), and neither lean came back as a lean to a player or to a half of the drawing; on Fords the southern start won on all four, 56% together.

**The game now** has the tie in the way out broken evenly and every attack timed alike as well (below). It's level over the seven maps: 250 against 248, and 492 against 496 with a second set of 560 matches played with other seeds. No team leans by more than chance, and a team's eight matches on a map turn out close to eight coin tosses: which way they lean in one set says nothing of the next.

**One map leaned: Two fronts, to its east start.** Over three sets of 80, start 2's side won 130 and start 1's 85. Nine more sets made it 403 against 474 over twelve: 46% for start 1's side, where chance is worth about 30 wins either way. The canyon (114 against 90 over three sets) and the other five are within chance. Nothing found is evidence against a map.

**That lean was four faults of bot v4's, all mended on 2026-12-13** (`maps/README.md`, "Found while drawing them", 3k to 3n). With all four mended the twelve sets come to 442 against 430, and one set on each of the other six maps to 214 against 206 together. The first was its scouts:

- A scout goes round the squares worth seeing, six tiles a side, and they were counted from the map's north-west corner. Two fronts is 128 tiles wide, so its west base lay in four columns of squares and its east base in five: the scout sent east had 20 squares to look at and the one sent west 16. Longbows against itself, the same player with the same draws at one end and then the other, 128 of each: the west side knew of more of the enemy (6.4 workers against 5.7, 130 seconds in), was told for longer that it couldn't hold its base, and had made 0.4 fewer workers by 200 seconds. Of 128 such matches the east side won 84.
- From bot v4 on the squares are laid out from the middle of the map. Two faults came out with it and are mended too: a scout at the foot of a cliff never saw a square whose middle was on top, and stood there for the rest of the match; and a scout sent to a tile it couldn't stand on was sent by the game to the open tile east of it, which is inside one base and outside the other. The scout now counts a square it has got right up to as looked at, and picks a tile it can stand on itself.
- With that, the same 128 pairs of openings are the same at both ends (6.4 workers known and 6.3, 12.97 workers made and 12.95), and Longbows' 128 matches come to 62 against 65 where they were 44 against 84.
- With only that mended the map as a whole leaned as it had: 399 against 459 over the twelve sets, 46.5% where it was 46.0%.
- **Its orders at a building ended on the building's east side, from both ends of the map** (3l). Bot v4 aims an attack at the middle of a building, and the game sends a ground unit ordered there to the open tile nearest it, east first. East of Two fronts' west main is the mining line, and east of its east main is the back wall. So the army from the east arrived among the workers and the one from the west behind the building. The bot picks its own tile now, the same one from both ends (`tactics::footing`), and the twelve sets came to 417 against 431.
- **A pair of units closed up on its western one** (3m): the middle of an army was rounded down. Mended, and too small to show in a league.
- **Player 2's bot always thought first** (3n). A match's two bots think a few ticks apart, so that no tick has both to wait for, and it was always player 2's that came first. Skyfleet, the team that still leaned, was played against itself on the map as drawn and with the starts' numbers swapped, 128 of each: player 2 won 157 of 254, at whichever end it sat. With each bot on the other's ticks player 1 won 146 of 255. Most of it is one look: a bot reckons every four seconds whether it could hold its base, and in the match traced the answer changed in the three ticks between the two bots' looks. The bot that looked second was told at 113 seconds that it couldn't and the other not until 126. It put its army first, and that side was five workers behind at eight minutes. Which bot has which ticks is drawn from each match's seed now. The same 256 come to 125 against 130.
- A league couldn't have said that by itself: player 1 always sits at start 1, so a player's edge looks like a start's.
- Checking the mend on the other maps turned up one more thing, which is the game's and so Henry's to decide: a side's first four workers are split apart the same way up at both starts, and on a map turned half way round that isn't the same at both. Start 2's loads come in a little sooner, and Longbows' bot begins its first Garrison at 67 seconds from start 2 and at 75 from start 1 on the demo map and on Mesa alike (3, "Known").

**The three rule changes and the one timing went into the game on 2026-12-13**, on Henry's word ("Yes, all three.", and of the timing the words above):

- **The way out**: a worker comes out beside its building on the side nearest the resource it's sent to, and anything else on the side nearest the middle of the map (`Game::way_out`). Of two patches as near, a worker is headed for the one nearer the middle of the map, so that each start's units come out where the other's do, turned round or mirrored. Both starts then gather the same to the last unit of matter on every map: 762 after a minute and a half with Zerg's workers, 736 with Terran's.
- **The pushing between players**: each player's own units are pushed apart first, exactly as before, and units of different players after, in the order made or the other way round as drawn from the tick (`World::separate`). The Zergling fights then come out 234 to 256 and 299 to 298; a single player's crowd moves just as it did, and the stage 4 fights still come out as their test says. Drawing the whole order afresh each tick was tried first and dropped: as even, but it loosened a side's own clump, and 9 Mutalisks beat 3 Valkyries from 64 of 98 nearby places where they had from 39.
- **The pushing among neighbours**: a unit's neighbours are pushed apart in the order they were made, wherever they stand, where it was cell by cell.
- **One timing for a sprite**: every attack, melee too, is timed by its sprite's east facing whichever way the unit faces (the sim's `art::TIMED`; which facing is Claude's choice). The sprite picked still sets the timing. The window shows each facing's own strike or launch frame on the game's tick, as it already did, playing up to it slower or faster than drawn: within 3 ticks on the 2 × 2 beetle, and a third of a second late at the most (the raptor's slash facing north, which no team's unit uses yet).
- With the last two, blocks of twelve Marines, Zerglings, Firebats, Goliaths, Hydralisks, Vultures, Wraiths or Battlecruisers, each block the other's image, fight to an exact draw along all four lines across a field.
- **Every match plays out differently in its details.** The older bots' pinned matches are played again, a replay saved by a build from before won't play back as it went, and the tried fight in `a_fight_tried_first_says_how_it_would_go` is against 32 Zerglings where it was 34 (against 34 the group still wins, at half its own worth).

**Both sides alike, and checks that say so (2026-12-13).** Henry, once the fourteen causes above were traced: "That was quite a lot of work to trace down those E/W and player 1/2 discrepancies. Can we help future us not create more such discrepancies in the future?" Asked whether to build three guards and make the game's own tie-breaks even as well: "Yes, all of it". The rules are in [`design/even-sides.md`](design/even-sides.md), and what was changed and found is in [`maps/README.md`](maps/README.md), "Found while drawing them", 3o to 3q.

- **A match is played beside its image**, the same match with each player at the other start, and stopped at the first tick a unit isn't where its twin is (`bot::mirror`, `tools mirror`). It needs no guess at what's wrong. On its first day it found bot v4 choosing its buildings' tiles by the compass (every team's match had parted from its image by 43 seconds), six more spots where bot v4 rounded toward the north-west, and five ties in the game itself.
- **A match is played with the players' numbers exchanged**, each side keeping its start, which catches what goes by a player's number. Nothing new turned up there.
- **Both are tests now.** Every team in `data/teams`, Terran and Zerg, bot v4 at both starts, on Two fronts and Causeways: all are their images' for two minutes (147 seconds or more over three seeds, and 51 of 114 for five minutes). What parts the rest after that isn't traced.
- **A league says a start's wins and a player's apart.** Half of every pairing's matches are on the map with its starts' numbers exchanged, and a lean past chance is marked. Before, player 1 always sat at start 1, and Skyfleet's lean to a player read as Two fronts' lean for three rounds of leagues.
- **The game's own ties go by where things are, not by the compass**: an order onto a tile a unit can't stand on goes to the nearest open tile on the side of the units ordered; the worker sent to build is the one nearest the building's middle; a side's first workers start on a tile each; of two ways round as long as each other a unit takes the one nearer where it's going. Those four were put to Henry. Five more of the same kind were changed as the check found them, and are listed for him in `maps/README.md`, "Open, for Henry": a worker's pick between two patches as good as each other, how units exactly on top of each other are split, nothing standing exactly on the line between two tiles, the last tie in a unit's way out of a building, and the older bots' matches changing with all of it.
- **Bot v4 reads the map its own way round from each side** (`bot::frame`): the side farther west as drawn, the other as its image. The older bots are as they were.
- **Nothing moved in who wins.** In the league's new form the six turned maps come to 202 wins for start 1's side against 200, and 206 for player 1 against 196; Two fronts over four sets to 136 against 149 by start and 146 against 139 by player. Bot v4 against bot v3 is 80% where it was 79%. No tick at normal speed is over 42 thousandths of a second, with the old game and the new timed side by side.

**What still parted a match from its image, traced to the end (2026-12-14).** About half the matches parted from their images between two and a half and five minutes in. Asked whether to trace it, Henry: "Alright, we've come this far, trace it, but hopefully it's something intended? I mean, there are legitimate reasons why mirror matches aren't just perfect mirror images, right?" In a match that's played there are (each player's own luck, which bot thinks first, five maps that aren't quite their own image). This check has none of them, and nothing found was meant. All of it is in [`maps/README.md`](maps/README.md), "Found while drawing them", 3r.

- **The check looks deeper, and the bots say what they went by.** It compares everything the game keeps, twice a tick, and what each bot says it knows, means to do and was told by the fights it tried (`bot::trace`). So a difference is named at the decision, where before it showed when a unit had walked somewhere else.
- **Ten causes: nine in bot v4, one in the game.** Of two enemies as good to shoot it shot the north-western (most of it). A place exactly on the line between two tiles was in one tile from one end and the other from the other: where an army is sent, where healers stand, where an army waits. Each bot reckoned the other's income from the middle tiles of buildings and patches. Its builder looked east first for big units' way out. It forgot a razed building by the building's north-west tile. A fight it tried was turned over from one end of the map and not from the other when the two sides were level to a sub-pixel: twelve Zerglings a side, and one end was told it would win and the other that it would lose. The game's: a unit that needs room round it, made in a building on a map's middle line, came out on the north-western of two tiles as good.
- **Every one was at an awkward place**: exactly on a tile line, exactly level with the other side, at a building an even number of tiles across, or on the line through the middle of the map. `design/even-sides.md` says to test there.
- **Whole matches are their images' now.** Every team against itself on Two fronts and Causeways, three seeds: 114 of 114 for 20 minutes, where it was 51 of 114 for five. Five pairs of different teams: 30 of 30. With the players' numbers exchanged: 228 of 228 for the first minute, as before.
- **Nothing moved in who wins**, again. Bot v4 against bot v3: 256 won, 43 lost, 53 neither, 80%. Two fronts over two sets: 66 against 74 by start, 72 against 68 by player. Causeways over one: 37 against 35 both ways. No tick at normal speed is over 42 thousandths of a second, the game as it was and as it is timed side by side. Bot v4's turns had got longer on the way (Terran's longest from 7 thousandths of a second to 14, in its builder's check that a building leaves big units a way out); that check is made quicker than it was, with nothing it decides changed, and the longest turn is 10.
- **Every match plays out differently in its details again**: the older bots' pinned matches are played again, and a replay saved by a build from before won't play back as it went.

**Team by team, on the game as it is** (every pair of the ten teams twice on each map, 630 matches; [`maps/README.md`](maps/README.md) has the table, and it was made before the rule changes too). No map breaks the bot: on every new map the teams gather more a minute than on the demo map. The siege team is first on every map, open ground included (Bombard 78% to 94%; Covenant second over the seven at 73%), and Terran and Zerg are last on every map: both tables say so. Skyfleet, which only flies, scores much the same everywhere (50% to 58%). Raiders, whose army climbs, did worst where water does the walling before the rule changes (44% on Fords and Causeways, 61% to 83% elsewhere) and less clearly now (56% and 58% there, 56% on Back door too). A cell is 18 matches, so these are leanings, not findings. And neither the biggest map nor the rule changes add a pause: on Mesa as on the demo map, no tick of a match at normal speed is over 42 ms (the longest of four matches 22.0 ms).

**Bot v5, made with the drafted teams (2026-12-22 to 24).** Henry, with the five setups done: "With these new draft teams that showcase a wide range of units and abilities, let's do a round of bot improvements. Other than just better micro and ability usage, I'm also interested in unit choice and build order (make sure the player auto feature gets the unit choice portion of that), and better scouting, vision control, worker harassment, and keeping engaged as much as possible." What it does, how good it is, how a change to it is tried and what didn't pay are in [`design/bots.md`](design/bots.md).

- **It wins 90% against bot v4** with drafted decks and with the older teams, and its army is kept at home 7% of the time it has one, where v4's is 31%.
- **It saves for one thing after another and spends the rest.** Henry: "Usually in RTSs you rarely want to pool resources. You tech but you do it saving for one building/tech at a time." Looking for money that sat turned up a handful of faults, none of them the whole of it, and mending them took Zerg, played by v5 against v4 with it, from about half to 91%.
- **The player's units are run by the same layer** (`HUMAN_BOT`), scouting and raids included, and AUTOMATE chooses units the way the bot does. A side that only presses buttons wins 89% against v4.
- **Four things changed in the game itself.** Workers walk right up to what they gather from, allow for the wait at a patch that's taken, and unload from where they stand if a crowd keeps them from the hall. Big units that fight hand to hand can strike buildings. The Hauler carries 10 at a time in 3.92 seconds, for 12 in 5.5, so that it doesn't queue. A unit that takes no supply can be made over the supply limit.

**The question this whole plan exists to answer:** is placing buildings and queueing units while the bot fights fun?

## Still open (from the design)

- How deep-tech answers should count in a team's value. This only matters once the scorecard is built.
- Attacks that only work while burrowed. The Lurker turns into a burrowed form instead.
- Research costs and times. They're not in the drafts yet, so stage 1 fills them in from Brood War, marked for Henry's review.
- The sprite route: PixelLab passed Henry's gate on the Dinosaur walk. The rest of its test (Megabeast and Airship, attacks and deaths) is running.
