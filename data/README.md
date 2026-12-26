# The game's data

What the game uses is compiled into the program, so a change here needs a rebuild. (The league's teams are read from here by the tools as they run.) Each mode's data is in a folder of its own ([the modes](../README.md#the-modes)).

**For every mode**
- [`rules.toml`](rules.toml): the shared rules.
- [`points.toml`](points.toml): the levers of the points rules, which weigh everything a team is made of.

**Campaign**
- [`campaign/`](campaign/): its levels, the sockets of its team, its monsters and champions, and its own maps.
- Two of its levels' enemies are teams from [`teams/`](teams/), below: `legion.toml` and `titans.toml`.

**Card draft**
- [`cards/`](cards/): the palettes, rarities and creatures cards are made of, the research cards, the setups, and what every deck starts from.

**Sockets**
- [`templates/`](templates/): the templates to fill in, each empty. They're made by `cargo run -p autorts-tools -- templates`.
- [`templates/examples/`](templates/examples/): one filled in for each, after a real game's team. (Brood War's Terran and Zerg are among them, cut down to a template's sockets. Those are examples of filling one in, and not the test factions below, though they're made from them.)

**Free design**
- Nothing: its teams are the player's own, saved beside the program.

**For testing only, and no part of the game** (but for Legion and Titans, in the campaign)
- [`test_factions/`](test_factions/): Terran and Zerg. The tests, the demos and the test match are played with them, and a team from Sockets or Free design plays against one of them for now.
- [`teams/`](teams/): 17 teams designed to try the bot and the points rules on, in leagues (`tools league`). `teams/broken/` has one made to break the rules.
