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

- `cargo run --release` opens the game. It starts in borderless fullscreen. For now it shows a movement demo, with units as circles: red is player 1, blue is player 2, and fliers are ringed in white.
  - The arrow keys or the screen's edges scroll.
  - Click or drag on the minimap to jump there.
  - F11 switches to a window, and Esc quits.
- `cargo run --release -- --screenshot shot.png` saves one frame without opening a window. Add `--size 2560x1440` or `--camera 1200,1300` to change it.
- `cargo test --workspace` runs the checks.
- `cargo check-data` checks the game data in `data/`: the two factions and the shared rules.
- `cargo run --release -p autorts-tools -- bench-move` times 400 units moving without graphics. `... -- movement-frames DIR` saves an overview of the movement demo every half second.
