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

- `cargo run --release` opens a match to play, in borderless fullscreen. You're Terran (`-- --play zerg` for Zerg), against bot v0 playing the other faction. You place buildings, queue units and research, and choose what workers gather. The bot's tactical layer runs your units: they gather outside your base, defend it, and go on the attack when the army is big enough. Units are circles, fliers are ringed in white, buildings are blocks, and the map is under fog of war.
  - Click a building or unit to select it, or drag a box round units. Right-click or Esc clears it.
  - Every kind of enemy unit your side has seen is written up with its numbers in a list: the Enemy Units button on the top bar, or Tab, shows and hides it.
  - Any unit of yours has a Scout button: it goes to look at the enemy's base, runs a lap round it, and comes back.
  - The buttons at the bottom right are what you can do with the selection: with nothing or workers selected, what to build; with a building, what it makes and researches. A worker that can gather both resources has a button for each, and selected workers have two buttons to switch what they gather. Every button has a key, shown in its corner, and the line at the bottom of the panel says what it costs or why it can't be used.
  - To build, pick a building and click the map: green is a legal spot. Right-click, Esc or the Cancel button stops placing.
  - The bar along the top shows resources, supply and the clock. Its buttons (or Space, and `-` and `=`) pause and change the speed.
  - The arrow keys or the screen's edges scroll, and a click or drag on the minimap jumps there.
  - F11 switches to a window, and Esc (with nothing to cancel) quits.
- `-- --watch` shows a match between two copies of bot v0, Terran against Zerg, with both sides' resources in the panel. `--seed 7` picks which match. `-- --replay "factions=zerg,terran bots=v0,ref0 seed=7"` shows any match: a setup always plays out the same way, so the line is the replay. It also takes a file holding such a line.
- `-- --economy` shows stage 3's economy demo, `-- --movement` stage 2's movement demo, `-- --fight 2` stage 4's second fight, and `-- --fog` a demo as player 1 sees it.
- `cargo run --release -- --screenshot shot.png` saves one frame without opening a window. Add `--size 2560x1440` or `--camera 1200,1300` to change it, and `--ticks 4320` to run the demo three minutes first (24 ticks a second).
- `cargo run --release -- --frames DIR --ticks 7200 --every 24` saves a frame every second of game time for five minutes, for making a GIF.
- `cargo test --workspace` runs the checks.
- `cargo check-data` checks the game data in `data/`: the two factions and the shared rules.
- `cargo run --release -p autorts-tools -- bench-move` times 400 units moving without graphics. `... -- movement-frames DIR` saves an overview of the movement demo every half second.
- `cargo run --release -p autorts-tools -- fights` runs stage 4's six scripted fights and prints who's left. `... -- bench-fight 200` times 200 Marines against 200 Hydralisks.
- `cargo run --release -p autorts-tools -- match 200` plays 200 matches without graphics, bot v0 against reference bot 0, as each faction and from each start, and prints win rates and match lengths. `--a` and `--b` choose the bots (`v0`, `ref0`, `idle`). A match still going after 40 game minutes counts as stalled, and its setup is saved in `replays/`. `... -- match --one "factions=zerg,zerg bots=v0,ref0 seed=7" --log` plays one match and prints both sides minute by minute.
- `cargo run --release -p autorts-tools -- plans` prints the build order the bot works out for each faction from its data, and the army it switches to against each enemy unit.
- `cargo run --release -p autorts-tools -- duel` runs even fights on open ground with the tactical layer running one side and the units' own reflexes the other.
- `cargo run --release -p autorts-tools -- openings 9` plays both scripted openings for nine minutes without graphics and prints each side's workers, bases and income, minute by minute.
