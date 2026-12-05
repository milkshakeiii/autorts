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

- `cargo run --release` opens the game. It starts in borderless fullscreen. For now it shows the economy demo: the two scripted openings (Terran is player 1 in red, Zerg is player 2 in blue) building their bases. Units are circles, fliers are ringed in white, buildings are blocks, and the panel shows each side's resources, supply and production. `-- --movement` shows stage 2's movement demo instead, `-- --fight 2` shows stage 4's second fight, and `-- --fog` shows player 1's view under fog of war.
  - The arrow keys or the screen's edges scroll.
  - Click or drag on the minimap to jump there.
  - F11 switches to a window, and Esc quits.
- `cargo run --release -- --screenshot shot.png` saves one frame without opening a window. Add `--size 2560x1440` or `--camera 1200,1300` to change it, and `--ticks 4320` to run the demo three minutes first (24 ticks a second).
- `cargo run --release -- --frames DIR --ticks 7200 --every 24` saves a frame every second of game time for five minutes, for making a GIF.
- `cargo test --workspace` runs the checks.
- `cargo check-data` checks the game data in `data/`: the two factions and the shared rules.
- `cargo run --release -p autorts-tools -- bench-move` times 400 units moving without graphics. `... -- movement-frames DIR` saves an overview of the movement demo every half second.
- `cargo run --release -p autorts-tools -- fights` runs stage 4's six scripted fights and prints who's left. `... -- bench-fight 200` times 200 Marines against 200 Hydralisks.
- `cargo run --release -p autorts-tools -- openings 9` plays both scripted openings for nine minutes without graphics and prints each side's workers, bases and income, minute by minute.
