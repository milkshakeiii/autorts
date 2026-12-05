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

## Running it

With Rust installed, from this folder:

- `cargo run --release` opens a match to play, in borderless fullscreen. You're Terran (`-- --play zerg` for Zerg), against Zerg's scripted opening. You place buildings, queue units and research, and choose what workers gather; the units themselves will be the bot's (stage 6), so for now they stand where they're made. Units are circles, fliers are ringed in white, buildings are blocks, and the map is under fog of war.
  - Click a building or unit to select it, or drag a box round workers. Right-click or Esc clears it.
  - The buttons at the bottom right are what you can do with the selection: with nothing or workers selected, what to build; with a building, what it makes and researches. A worker that can gather both resources has a button for each, and selected workers have two buttons to switch what they gather. Every button has a key, shown in its corner, and the line at the bottom of the panel says what it costs or why it can't be used.
  - To build, pick a building and click the map: green is a legal spot. Right-click, Esc or the Cancel button stops placing.
  - The bar along the top shows resources, supply and the clock. Its buttons (or Space, and `-` and `=`) pause and change the speed.
  - The arrow keys or the screen's edges scroll, and a click or drag on the minimap jumps there.
  - F11 switches to a window, and Esc (with nothing to cancel) quits.
- `-- --watch` shows stage 3's economy demo instead (both openings, both sides' resources in the panel), `-- --movement` stage 2's movement demo, `-- --fight 2` stage 4's second fight, and `-- --fog` a demo as player 1 sees it.
- `cargo run --release -- --screenshot shot.png` saves one frame without opening a window. Add `--size 2560x1440` or `--camera 1200,1300` to change it, and `--ticks 4320` to run the demo three minutes first (24 ticks a second).
- `cargo run --release -- --frames DIR --ticks 7200 --every 24` saves a frame every second of game time for five minutes, for making a GIF.
- `cargo test --workspace` runs the checks.
- `cargo check-data` checks the game data in `data/`: the two factions and the shared rules.
- `cargo run --release -p autorts-tools -- bench-move` times 400 units moving without graphics. `... -- movement-frames DIR` saves an overview of the movement demo every half second.
- `cargo run --release -p autorts-tools -- fights` runs stage 4's six scripted fights and prints who's left. `... -- bench-fight 200` times 200 Marines against 200 Hydralisks.
- `cargo run --release -p autorts-tools -- openings 9` plays both scripted openings for nine minutes without graphics and prints each side's workers, bases and income, minute by minute.
