# Auto-RTS (working title)

An autobattler where, instead of building a single combat force, you build an RTS faction like the ones in Warcraft and StarCraft.

Henry is designing this one himself, working together with Claude; it is not an automated game-design project. Claude asks him questions one at a time and records his answers in [`design/design.md`](design/design.md), which holds only what Henry has decided, plus the questions still open.

- [`FIRST_PLAYABLE.md`](FIRST_PLAYABLE.md): the build plan for the first playable version, in stages.
- [`data/`](data/): the game data, as TOML, each mode's in its own folder ([`data/README.md`](data/README.md)).
- [`design/`](design/): the design. Henry's decisions are in `design.md`. The rest are more detailed parts:
  - units and buildings;
  - the two test factions;
  - team-value rules;
  - art.
- [`maps/`](maps/): the demo map, and the script that draws and checks it.
- [`art-tests/`](art-tests/): sprite generation tests and their results.

## The modes

The game has four modes, each separate from the others, with its own button on the start screen:

| Mode | What the player does | Rules | Data | Notes |
|---|---|---|---|---|
| **Campaign** | Plays level by level with one team, which gets more sockets to design as the levels go on | [`campaign.rs`](crates/sim/src/campaign.rs) | [`data/campaign/`](data/campaign/), and two levels' enemies from [`data/teams/`](data/teams/) | [`design/campaign.md`](design/campaign.md) |
| **Card draft** | Drafts a deck (a setup, a worker and twelve cards) and plays one battle with it | [`cards.rs`](crates/sim/src/cards.rs) | [`data/cards/`](data/cards/) | [`design/cards.md`](design/cards.md) |
| **Sockets** | Fills in a template: its rectangles, wires and each socket's maximum are fixed | [`templates.rs`](crates/sim/src/templates.rs) | [`data/templates/`](data/templates/) | [`design/design.md`](design/design.md) |
| **Free design** | Designs a team of any shape, weighed by its team cost | [`edit.rs`](crates/sim/src/edit.rs), [`points.rs`](crates/sim/src/points.rs) | the player's own | [`design/team-value-rules.md`](design/team-value-rules.md) |

Apart from them is the **test match**, which is **for testing only**: **Terran and Zerg**, modeled on Brood War's, are test factions and not part of the game ([`test_factions.rs`](crates/sim/src/test_factions.rs), [`data/test_factions/`](data/test_factions/)). They're what the tests, the demos and the test match are played with, and what a team from Sockets or Free design plays against for now. They aren't balanced against each other.

[`crates/client/src/mode.rs`](crates/client/src/mode.rs) is where the program lists its modes.

Whatever the mode, there's one bot, which plays as well as it can ([`design/bots.md`](design/bots.md)). Easier opponents are still to be made.

## Playing it

The Windows playtest build is on the [playtest release](https://github.com/milkshakeiii/autorts/releases/tag/playtest): download `autorts-playtest-windows.zip`, unzip it, and double-click `autorts.exe`. It can be older than `main`: GitHub rebuilds it only when someone starts [`.github/workflows/playtest.yml`](.github/workflows/playtest.yml), from the Actions page or with `gh workflow run playtest.yml`. [`playtest/README.txt`](playtest/README.txt), which comes in the zip, says how to play.

Each match's replay is saved in a `replays` folder beside the program (`match-001.replay`, and so on), except a campaign level's, and with it the notes you give after a test match (`match-001.notes.txt`). Dropping a replay on `autorts.exe` plays it.

## Running it

With Rust installed, from this folder:

- `cargo run --release` opens the start screen, in borderless fullscreen: choose a mode. `-- --campaign`, `-- --draft`, `-- --sockets last` and `-- --free-design last` go straight to one, and `-- --test-match zerg` (or `terran`) straight into a test match. In a test match you choose which test faction to play, which to play against, the map and how it's drawn; your start corner is left to chance; and after it comes a notes screen (how much fun it was, 1 to 5, and free text). Replays and notes go in `target/release/replays`.
- In a match, you place buildings, queue units and research, and choose what workers gather. The bot's tactical layer runs your units: they gather outside your base (or at it, when the enemy's army is the stronger), defend it, and go on the attack when they reckon they'd win. Units are drawn as the sprite their faction picked for them (the 1x1, the 2x2 or the Megabeast; fliers in their flying forms, always in the air, with their shadows under them), and a unit's circle, the room it takes up, comes from its sprite: two thirds as wide as its pictures. They're in their side's team colour and their own skins, walking, attacking, working and dying as their animations show. Projectiles fly from where the art launches them and land in their impacts. The maps are drawn as their pictures, on a moon, a prehistoric earth, a cave or an arena, each map with its own (`--terrain`, or for a test match its TERRAIN row, chooses another, or flat tiles), with matter patches as crystal outcrops. Buildings are drawn as pictures too (after a card draft, those the player chooses). Energy nodes are still blocks, and the map is under fog of war.
  - Click a building or unit to select it, or drag a box round units (a box with none of the player's units in it selects the player's buildings it touches, and with none of those, the enemy's units in it that can be seen). One unit selected shows its numbers in the panel, with its owner's research counted. Shift-click adds to the selection or takes out of it; a double click, or Ctrl-click, selects every building of that kind, or every unit of that kind in view. Right-click or Esc clears it.
  - With several units or buildings selected, the panel lists each kind, how many, and their health. Click a kind to keep only those, Shift-click to drop them.
  - Orders for several buildings go to the least busy one that can take them.
  - A building's Automate button hands it to the bot, which chooses what it makes (workers, supply units, its army mix suited to what it has seen of yours, research); "AUTO" marks it on the map. Stop Automating takes it back.
  - Control groups: Ctrl and a digit sets one, Shift and a digit adds to it, the digit selects it, and the digit twice moves the camera there.
  - Every kind of enemy unit your side has seen is written up with its numbers in a list: the Enemy Units button on the top bar, or Tab, shows and hides it.
  - Any unit of yours has a Scout button: it goes to look at the enemy's bases, keeps clear of what could hit it, and stays out looking for as long as it lives.
  - The buttons at the bottom right are what you can do with the selection: with nothing or workers selected, what to build; with a building, what it makes and researches. A worker that can gather both resources has a button for each, and selected workers have two buttons to switch what they gather. Every button has a key, shown in its corner, and the line at the bottom of the panel says what it costs or why it can't be used.
  - To build, pick a building and click the map: green is a legal spot. Right-click, Esc or the Cancel button stops placing.
  - The bar along the top shows resources, supply and the clock. Its buttons (or Space, and `-` and `=`) pause and change the speed.
  - The arrow keys, W A S D, or the screen's edges scroll, and a click or drag on the minimap jumps there. No button uses W, A, S or D.
  - F11 switches to a window. Esc with nothing to cancel, pressed twice, ends the match, as does the Leave button pressed twice.
- **Sockets** (Henry, 2026-12-08): the start screen's SOCKETS button, or `-- --sockets last`. A base fixes the rectangles, wires, start counts and each socket's point maximum, and the player fills the sockets in. The bases ([`data/templates/`](data/templates/)) start empty, named only for their shape: two small ones to start with (One gate, Two techs: the openings of Brood War's Terran and Zerg, 2026-12-09), then the full ones (Add-ons, One hall, Three gates, Tiered hall). Each has the shape of a real team, whose example, filled in, can be opened too ([`data/templates/examples/`](data/templates/examples/): the Terran and Zerg openings, Brood War's Terran, Zerg and Protoss, Warcraft III's Humans). Only filled sockets are in the team. `cargo run -p autorts-tools -- templates` makes both (see [`crates/sim/src/templates.rs`](crates/sim/src/templates.rs)); `-- --sockets base-N` or `example-N` opens one. It's on the same screen as free design, below, and saves in the same folder, but each lists only its own teams. Play is a match against a test faction. The team color and each unit's skin are chosen beside a stand-in preview, and saved with the faction ([`crates/client/src/colors.rs`](crates/client/src/colors.rs)).
- **Free design**: the start screen's FREE DESIGN button, or `-- --free-design last`. The army-building screen ([`crates/client/src/blueprint.rs`](crates/client/src/blueprint.rs)) with nothing fixed: a team's units and buildings as rectangles on a canvas, wired together, with the selected one's fields in a side panel and every item's points, and the team cost, updating as it changes. Drag a number to change it or click it to type one; drag from a rectangle's dot to another to wire them (what a wire means comes from its ends). Costs never go below their minimums (they snap up to them, also when a stat change raises a minimum). A building's "+ Upgrade" makes a building it can be upgraded into (a wire between two buildings, clicked twice, switches between "required first" and "upgrades into"); in a match, the building's Upgrade button turns it into the new one where it stands, and it keeps everything it could train and research. Play saves the team and starts a match with it against the bot, which has a test faction, and comes back to the screen afterwards. Ctrl+Z undoes and Ctrl+Y redoes. Teams are saved in a `factions` folder beside `replays`. `--free-design new|terran|zerg|FILE` opens one (`terran` and `zerg` are copies of the test factions), and `--select ID` selects a rectangle, for screenshots.
- `-- --replay FILE` (or just `-- FILE`) watches a replay, with both sides in view: Space pauses, `-` and `=` change the speed. It also takes a bot match's setup, such as `-- --replay "teams=zerg,terran bots=v5,rush seed=7"`: a match between bots always plays out the same way, so its setup is its replay.
- `-- --watch` shows a match between the bot and itself, test Terran against test Zerg, with both sides' resources in the panel. `--seed 7` picks which match.
- `-- --economy` shows stage 3's economy demo, `-- --movement` stage 2's movement demo, `-- --fight 2` stage 4's second fight, and `-- --fog` a demo as player 1 sees it.
- `cargo run --release -- --screenshot shot.png` saves one frame without opening a window. Add `--size 2560x1440` or `--camera 1200,1300` to change it, and `--ticks 4320` to run the demo three minutes first (24 ticks a second).
- `cargo run --release -- --frames DIR --ticks 7200 --every 24` saves a frame every second of game time for five minutes, for making a GIF.
- `cargo test --workspace` runs the checks.
- `cargo check-data` checks the game data in `data/`: the two test factions, the templates and the shared rules.
- `cargo run --release -p autorts-tools -- bench-move` times 400 units moving without graphics. `... -- movement-frames DIR` saves an overview of the movement demo every half second.
- `cargo run --release -p autorts-tools -- fights` runs stage 4's six scripted fights and prints who's left. `... -- bench-fight 200` times 200 Marines against 200 Hydralisks.
- `cargo run --release -p autorts-tools -- match 200` plays 200 matches without graphics, the bot against the script that rushes, as each test faction and from each start, and prints win rates and match lengths. `--a` and `--b` choose who plays each side (`v5` is the bot, `rush` and `idle` are scripts; [`design/bots.md`](design/bots.md) has the list). A match still going after 40 game minutes counts as stalled, and its setup is saved in `replays/`. `... -- match --one "teams=zerg,zerg bots=v5,rush seed=7" --log` plays one match and prints both sides minute by minute.
- `cargo run --release -p autorts-tools -- replay FILE...` plays replays through without graphics and says whether each comes out as it was recorded, with the orders the person gave.
- `cargo run --release -p autorts-tools -- points [FILE...] [--lab]` prints every item's point cost and each faction's team cost as markdown tables (the draft-5 rules in [`design/team-value-rules.md`](design/team-value-rules.md), with the levers in [`data/points.toml`](data/points.toml)), for the two test factions or for faction files. `--lab` compares the combat formula with what the pricing lab measured.
- `cargo run --release -p autorts-tools -- teams [NAME...] [--check]` makes the designed teams in [`data/teams/`](data/teams/) from their outlines in [`data/teams/outlines/`](data/teams/outlines/), every cost at its minimum under the points rules, and prints what each comes to against the 400-point budget.
- `cargo run --release -p autorts-tools -- league [--teams A,B,...] [--bots BOT[,BOT]] [--games N] [--minutes M] [--same]` plays every team against every team without graphics (all of `data/teams/` and the two test factions unless teams are named; a team is `terran`, `zerg` or a faction file) and prints each pairing's won-lost-stalled and each team's score. With two bots, the first plays the second; `--same` gives both the same team, which is how a change to the bot (`v5x`) is compared with the bot without it (`v5`). `... -- league --replay TEAM_A TEAM_B BOT_A BOT_B START SEED [MINUTES] --save FILE` plays one match and writes it as a replay to watch with `-- --replay FILE`.
- [`scripts/remote.sh`](scripts/remote.sh) runs the tools on the rented match server ([`FIRST_PLAYABLE.md`](FIRST_PLAYABLE.md), "The match server").
- `cargo run --release -p autorts-tools -- plans` prints what the bot works out from each faction's data: its worker, its supply, the army it sets out with, and what it builds against a rush and against what hides. `... -- armylab` is for the army it chooses once it's seen the enemy's.
- `cargo run --release -p autorts-tools -- duel` runs even fights on open ground with the tactical layer running one side and the units' own reflexes the other.
- `cargo run --release -p autorts-tools -- openings 9` plays both scripted openings for nine minutes without graphics and prints each side's workers, bases and income, minute by minute.
