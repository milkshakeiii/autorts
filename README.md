# Auto-RTS (working title)

An autobattler where, instead of building a single combat force, you build an RTS faction like the ones in Warcraft and StarCraft.

Henry is designing this one himself, working together with Claude; it is not an automated game-design project. Claude asks him questions one at a time and records his answers in [`design/design.md`](design/design.md), which holds only what Henry has decided, plus the questions still open.

- [`FIRST_PLAYABLE.md`](FIRST_PLAYABLE.md): the build plan for the first playable version, in stages.
- [`data/`](data/): the game data. Both factions and the shared rules, as TOML.
- [`design/`](design/): the design. Henry's decisions are in `design.md`. The rest are more detailed parts:
  - units and buildings;
  - the two first factions;
  - team-value rules;
  - art.
- [`maps/`](maps/): the demo map, and the script that draws and checks it.
- [`art-tests/`](art-tests/): sprite generation tests and their results.

## Playing it

The Windows playtest build is on the [playtest release](https://github.com/milkshakeiii/autorts/releases/tag/playtest): download `autorts-playtest-windows.zip`, unzip it, and double-click `autorts.exe`. It's rebuilt by GitHub whenever the game's code or data changes on `main` ([`.github/workflows/playtest.yml`](.github/workflows/playtest.yml)). [`playtest/README.txt`](playtest/README.txt), which comes in the zip, says how to play.

Each match's replay and notes are saved in a `replays` folder beside the program: `match-001.replay` and `match-001.notes.txt`, and so on. Dropping a replay on `autorts.exe` plays it.

## Running it

With Rust installed, from this folder:

- `cargo run --release` opens the start screen, in borderless fullscreen: choose your faction, the opponent's, and the opponent (bot v3, the newest; bots v2, v1 and v0; or reference bot 0, the easiest), then Start. Your start corner is left to chance. `-- --play zerg` (or `terran`) skips the start screen. After each match comes a notes screen (how much fun it was, 1 to 5, and free text), then the start screen again. Replays and notes go in `target/release/replays`.
- In a match, you place buildings, queue units and research, and choose what workers gather. The bot's tactical layer runs your units: they gather outside your base (or at it, when the enemy's army is the stronger), defend it, and go on the attack when they reckon they'd win. Units are drawn as the sprite their faction picked for them (the 1x1, the 2x2 or the Megabeast; fliers in their flying forms, always in the air, with their shadows under them), and a unit's circle, the room it takes up, comes from its sprite: two thirds as wide as its pictures. They're in their side's team colour and their own skins, walking, attacking, working and dying as their animations show. Projectiles fly from where the art launches them and land in their impacts. Buildings are still blocks, and the map is under fog of war.
  - Click a building or unit to select it, or drag a box round units (a box with none of the player's units in it selects the player's buildings it touches, and with none of those, the enemy's units in it that can be seen). One unit selected shows its numbers in the panel, with its owner's research counted. Shift-click adds to the selection or takes out of it; a double click, or Ctrl-click, selects every building of that kind, or every unit of that kind in view. Right-click or Esc clears it.
  - With several units or buildings selected, the panel lists each kind, how many, and their health. Click a kind to keep only those, Shift-click to drop them.
  - Orders for several buildings go to the least busy one that can take them.
  - A building's Automate button hands it to the bot, which chooses what it makes (workers, supply units, its army mix suited to what it has seen of yours, research); "AUTO" marks it on the map. Stop Automating takes it back.
  - Control groups: Ctrl and a digit sets one, Shift and a digit adds to it, the digit selects it, and the digit twice moves the camera there.
  - Every kind of enemy unit your side has seen is written up with its numbers in a list: the Enemy Units button on the top bar, or Tab, shows and hides it.
  - Any unit of yours has a Scout button: it goes to look at the enemy's base, runs a lap round it, and comes back.
  - The buttons at the bottom right are what you can do with the selection: with nothing or workers selected, what to build; with a building, what it makes and researches. A worker that can gather both resources has a button for each, and selected workers have two buttons to switch what they gather. Every button has a key, shown in its corner, and the line at the bottom of the panel says what it costs or why it can't be used.
  - To build, pick a building and click the map: green is a legal spot. Right-click, Esc or the Cancel button stops placing.
  - The bar along the top shows resources, supply and the clock. Its buttons (or Space, and `-` and `=`) pause and change the speed.
  - The arrow keys, W A S D, or the screen's edges scroll, and a click or drag on the minimap jumps there. No button uses W, A, S or D.
  - F11 switches to a window. Esc with nothing to cancel, pressed twice, ends the match, as does the Leave button pressed twice.
- Socket mode (Henry, 2026-12-08) is the army-building screen's main mode: a base fixes the rectangles, wires, start counts and each socket's point maximum, and the player fills the sockets in. The bases ([`data/templates/`](data/templates/)) start empty, named only for their shape: two small ones to start with (One gate, Two techs: the openings of Brood War's Terran and Zerg, 2026-12-09), then the full ones (Add-ons, One hall, Three gates, Tiered hall). Each has the shape of a real team, whose example, filled in, can be opened too ([`data/templates/examples/`](data/templates/examples/): the Terran and Zerg openings, Brood War's Terran, Zerg and Protoss, Warcraft III's Humans). Only filled sockets are in the team. `cargo run -p autorts-tools -- templates` makes both (see [`crates/sim/src/templates.rs`](crates/sim/src/templates.rs)); `-- --factions base-N` or `example-N` opens one. The team color and each unit's skin are chosen beside a stand-in preview, and saved with the faction ([`crates/client/src/colors.rs`](crates/client/src/colors.rs)).
- The start screen's Army Building button (or `-- --factions`) opens the army-building screen ([`crates/client/src/blueprint.rs`](crates/client/src/blueprint.rs)): a faction's units and buildings as rectangles on a canvas, wired together, with the selected one's fields in a side panel and every item's points, and the team cost, updating as it changes. Drag a number to change it or click it to type one; drag from a rectangle's dot to another to wire them (what a wire means comes from its ends). Costs never go below their minimums (they snap up to them, also when a stat change raises a minimum). A building's "+ Upgrade" makes a building it can be upgraded into (a wire between two buildings, clicked twice, switches between "required first" and "upgrades into"); in a match, the building's Upgrade button turns it into the new one where it stands, and it keeps everything it could train and research. Play saves the faction and starts a match with it against bot v3, and comes back to the screen afterwards. Ctrl+Z undoes and Ctrl+Y redoes. Factions are saved in a `factions` folder beside `replays`. `--factions new|terran|zerg|base-N|example-N|FILE` opens one, and `--select ID` selects a rectangle, for screenshots.
- `-- --replay FILE` (or just `-- FILE`) watches a replay, with both sides in view: Space pauses, `-` and `=` change the speed. It also takes a bot match's setup, such as `-- --replay "factions=zerg,terran bots=v0,ref0 seed=7"`: a match between bots always plays out the same way, so its setup is its replay.
- `-- --watch` shows a match between two copies of bot v3, Terran against Zerg, with both sides' resources in the panel. `--seed 7` picks which match.
- `-- --economy` shows stage 3's economy demo, `-- --movement` stage 2's movement demo, `-- --fight 2` stage 4's second fight, and `-- --fog` a demo as player 1 sees it.
- `cargo run --release -- --screenshot shot.png` saves one frame without opening a window. Add `--size 2560x1440` or `--camera 1200,1300` to change it, and `--ticks 4320` to run the demo three minutes first (24 ticks a second).
- `cargo run --release -- --frames DIR --ticks 7200 --every 24` saves a frame every second of game time for five minutes, for making a GIF.
- `cargo test --workspace` runs the checks.
- `cargo check-data` checks the game data in `data/`: the two factions and the shared rules.
- `cargo run --release -p autorts-tools -- bench-move` times 400 units moving without graphics. `... -- movement-frames DIR` saves an overview of the movement demo every half second.
- `cargo run --release -p autorts-tools -- fights` runs stage 4's six scripted fights and prints who's left. `... -- bench-fight 200` times 200 Marines against 200 Hydralisks.
- `cargo run --release -p autorts-tools -- match 200` plays 200 matches without graphics, bot v0 against reference bot 0, as each faction and from each start, and prints win rates and match lengths. `--a` and `--b` choose the bots (`v3`, `v2`, `v1`, `v0`, `ref0`, `rush`, `idle`). A match still going after 40 game minutes counts as stalled, and its setup is saved in `replays/`. `... -- match --one "factions=zerg,zerg bots=v0,ref0 seed=7" --log` plays one match and prints both sides minute by minute.
- `cargo run --release -p autorts-tools -- replay FILE...` plays replays through without graphics and says whether each comes out as it was recorded, with the orders the person gave.
- `cargo run --release -p autorts-tools -- points [FILE...] [--lab]` prints every item's point cost and each faction's team cost as markdown tables (the draft-4 rules in [`design/team-value-rules.md`](design/team-value-rules.md), with the levers in [`data/points.toml`](data/points.toml)), for Terran and Zerg or for faction files. `--lab` compares the combat formula with what the pricing lab measured.
- `cargo run --release -p autorts-tools -- plans` prints the build order the bot works out for each faction from its data, and the army it switches to against each enemy unit.
- `cargo run --release -p autorts-tools -- duel` runs even fights on open ground with the tactical layer running one side and the units' own reflexes the other. `... -- duel-levels 3 2` runs twenty even fights with one bot's tactical layer on each side (bot v3's against bot v2's here), both ways round, and prints the health each is left with.
- `cargo run --release -p autorts-tools -- openings 9` plays both scripted openings for nine minutes without graphics and prints each side's workers, bases and income, minute by minute.
