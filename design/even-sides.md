# Both sides alike

Rules for anyone changing the game or a bot, so that neither start and neither player's number is favoured, and the checks that say when one is. Henry asked for them on 2026-12-13, after a long stretch of tracing why a team won more from one end of a map than the other: "Can we help future us not create more such discrepancies in the future?" The fourteen causes found are in [`maps/README.md`](../maps/README.md), "Found while drawing them", 3a to 3n, and what the checks found after that in 3o to 3s. Every one of them was one of the four kinds of mistake below.

Read this before writing anything that picks a place, a unit or an order of doing things. Henry's decisions are in [`design.md`](design.md); the rest of this page is Claude's.

## What "alike" means

1. **The two starts.** Every map is drawn as its own image: Two fronts mirrored west to east, the other six turned half way round (two of the seven exactly so: see the end). A match between the same team and the same bot at both starts should be the same match seen in that mirror, every unit where its twin is.
2. **The two players' numbers.** A side should play the same match whether it's player 1 or player 2.

A small steady edge is enough to matter. Two equal bots that each play as the other's image decide nearly every match by whatever tells them apart, so workers bringing in 3% more at one start (3a) was part of Two fronts' 80 matches going 57 to 17.

## The four kinds of mistake, and what to do instead

**1. A tie broken by the compass, or by the order things are looked through.** "The first of east, west, south and north." A `min_by_key` over tiles looked through from the north-west corner. The first of two patches as the map lists them. All of these pick the same way by the compass from both ends of the map, which is the opposite way for one of the two sides.

*The rule: break every tie by something that looks the same from both sides.* In order of preference:

- nearer the thing in hand: the units being ordered, the place they're headed, the worker's own building;
- nearer the side's own home, or farther from the enemy's;
- nearer the middle of the map;
- and only then, for a bot, the side's own reading of the map (`Frame::key`, below), and for the game, the owner's start (`Game::start_middle`).

Never `(y, x)`, an index or "whichever comes first" ahead of those. As the very last key they settle only what's still tied after all of them (two tiles at the exact middle of the map), and a comment should say so.

What's there to use, in the game: `Layer::open_near(at, toward)` for the open tile nearest a place (ties go toward the units in `toward`, then the map's middle), and `Layer::open_near_of(at, toward, home)` where the place may be on the line through the middle of the map; `terrain::downhill_toward` for the next step of a route; `Game::ways_out` for where a unit leaves a building. In a bot: `tactics::footing`, `intel.frame.key(place)` as the last key of any sort.

Four that are easy to write without seeing them (the first three 3r):

- **A grid looked through for what's near.** Whatever comes out of a grid of squares, a map of tiles or a hash comes out in the grid's order, and "the best, and of several as good the first" then goes by the compass. Put what's found in an order of its own before choosing from it: the order the things were made in (`Near::within`), which is the same for both sides.
- **"Which of these two is farther north?"** asked of two middles is a tie when they're level, and it's a tie for one side only when they're a sub-pixel apart and each has been rounded. Compare them as sums (`Trial::the_same_way_round`), and say what settles an exact tie.
- **`<` on one side of a block and `<=` on the other.** "Inside the building" written `x >= left && x < right` has the west wall inside and the east wall outside. A place exactly on an edge is either in on every side or out on every side (`tactics::in_or_on`).
- **The least of some pairs.** `.min()` of (how far, which tiles a building's on) takes the one farther west of two as near. How long a wait a taken patch is goes by the nearest hall, and that was picked so until 2026-12-24 (`game::nearest_middle`): between a hall beside a patch and one above it, as near by their middles but not by their walls, each side's workers measured to a different one. Put in the pair only what's the same from both sides.

**2. A grid or a rounding hung from the north-west corner.** Squares counted from tile (0, 0) on a map that isn't a whole number of squares across. A mean of places divided with `/`, which rounds toward the north-west. "The middle tile" of a building an even number of tiles wide, which is its eastern one. The tile a point is in, when the point is exactly on the line between two tiles.

*The rule: measure from true middles, lay grids out from the middle of the map, and round the way the side reads the map.*

- A building's middle is a point (`x * TILE + w * TILE / 2`), not a tile, and so is a patch's. Distances to a building are measured to that point, and so are distances to one a worker is on its way to build, whose task holds its north-west tile (`Task::Build`). (Bot v4 measured those from that tile until 2026-12-18, asking whether a base had a detecting building in reach: whole matches parted from their images about 15 minutes in. And bot v5 measured so until 2026-12-24 how near an enemy's building is to a spot for its next base, as bot v4 still does and is left to.) "Is it in view", "is it near" and the like are asked of all its tiles or of its middle, never of its north-west tile, which is its near corner from one end of the map and its far one from the other.
- The tile of a point that may be exactly on a tile line (a building's middle, a mean of places) is `Intel::tile_of(p)` in a bot, never `p.tile()`, which rounds down. Where the question is whether a unit can stand at the point, it can if either tile is open (`tactics::footing`).
- A place that isn't known yet is `None`, never `Pos::default()`: that's the map's north-west corner, and whatever's in that corner is near it. (Bot v5's fighters who go after an attacking army in a lot keep to where the lot's going, and a new lot was going to that corner. With the army split up and a party of it headed for a building there, new lots crossed the map to it, where their twins joined the nearest party: `tactics/lots.rs`, 2026-12-24.)
- A grid starts at the map's middle, a line through it each way (`intel`'s scouting squares).
- A bot rounds with its `Frame` (`crate::frame`): each side reads the map its own way round, the side whose home is west-most as drawn and the other as its image. `Frame::tile(p)` for the tile of a point, `Frame::mean(places)` for a middle, `frame::ring(...)` for the tiles round a point in the side's own order, `Frame::signs()` for "south of home as this side reads it".
- In the game nothing stands exactly on the line between two tiles: a step or a push that would land on one stops a sub-pixel short (`terrain::short_of_lines`), and so does each tick of a jump over a cliff (until 2026-12-25 one could be exactly on a line in the air, and matches between climbing teams parted from their images). A place given to the game exactly on a line counts as in both tiles (`Layer::open_near`).

**3. Something that goes by the player's number.** Player 1's base is made first, so its units have the lower numbers, and anything done "in the order units were made" does player 1's first. Player 2's bot thought first, every match. A form looked up by name found player 1's copy of the team.

*The rule: nothing turns on which number a side has, unless it's drawn from the match's seed.* A pass over both players' units either can't be told from the same pass the other way round, or draws its order (`World::separate` draws which way round different players' units are pushed apart, from the tick; `Setup::start` draws which bot thinks on which ticks). A bot's own random numbers are its side's, not its number's, in the exchanged check below.

**4. A number that changes with the way a unit faces.** An attack was timed from its sprite, and a sprite can be drawn to let fly sooner facing north than east.

*The rule: no number of the game's depends on facing* (Henry, 2026-12-13: "the shot timing shouldn't depend on facing"). The picture may; the tick it happens on may not.

## A test with every new decision

Anything new that returns a place, a unit or an order gets a test of this shape: **ask it for both sides, on every map, and check that each side's answer is the other's image.** The ones there are show how:

- in the game (`crates/sim/src/game.rs`, with the helper `maps_with_twins`): `a_unit_sent_where_it_cant_stand_goes_where_its_twin_would`, `a_unit_takes_the_way_its_twin_would`, `a_sides_first_units_start_and_stay_as_their_twins`, `workers_that_gather_standing_take_their_places_as_their_twins`; and in `fights.rs`, `a_fight_turned_half_way_round_comes_out_the_same` and `an_even_fight_doesnt_go_to_the_side_made_first`;
- in the bots (`crates/bot/src/tests.rs`, with the helper `begun`, which gives a match just started, its two bots and what turns a place into its twin): `each_players_bot_measures_the_same_path`, `each_players_bot_is_told_the_same_of_a_fight`, `the_scouts_squares_are_the_same_from_both_ends_of_every_map`, `an_order_at_a_building_ends_on_the_same_side_from_both_ends`, `the_enemies_near_a_place_come_in_the_same_order_from_both_ends`, `each_sides_bot_reckons_the_others_income_the_same`, `a_building_shuts_big_units_in_alike_from_both_ends`, and the others there named "each", "both", "same" or "alike".

Ask it at the awkward places: exactly on a tile line, exactly level with the other side, at a building an even number of tiles across, on the line through the middle of the map. Every cause in 3r was at one of those and nowhere else.

Check that the test can fail: put the compass back for a moment and see it go red. (The route test was checked that way: with the old tie-break back it fails on Two fronts.)

## The three checks that are kept

**A match beside its image** (`bot::mirror::beside_its_image`). The same match is played twice, once on the map and once on the map with its two starts' numbers exchanged, and stopped at the first tick one isn't the other's image. It needs no idea of what might be wrong, and it names the tick and what differed.

- **What's compared** is everything the game keeps: where each unit and building is and its health, and inside each its orders, target, cooldowns, timers, job and queue; the patches, the shots in the air, what each player has gathered, lost and researched, and what each sees. It's looked at twice a tick, after the game's step and again after the bots' orders, and the message says which ("in what the bots ordered").
- **The bots say what they went by** (`bot::trace`), and that's compared too: what a bot knows of the enemy, what its builder means to do, what its army is doing and why, each fight it tries and the answer. So a difference shows at the decision, in the bot's words, where a unit in a different place shows seconds or minutes after. Nothing is worked out unless something's listening.
- **A new decision in a bot says what it went by**: `crate::trace::say(|| format!("player {me} ..."))`, with any place given as the side reads it (`intel.frame.as_read(p, w, h)`), never as drawn.

- In the tests: `a_match_and_its_image_are_the_same_for_two_minutes` plays every team in `data/teams`, Terran and Zerg, the bot against itself, on Two fronts and Causeways. `a_match_that_isnt_its_image_is_caught` shows it catching one: a match on the demo map, whose ground isn't quite its own image.
- By hand: `tools mirror [--teams FILE,...] [--bots v5] [--map two-fronts,causeways] [--seconds 300] [--seeds 3]`. With nothing given it plays every team on both maps for two minutes. `--against` plays the first team given against the second, where otherwise each plays itself. `--drafts 4 --seed 60` plays drafted decks against each other, the first four pairs `tools drafts --seed 60` would (2026-12-22).
- **Whole matches, after a change to how a bot or the game decides anything**: `tools mirror --seconds 1200 --seeds 3`, 114 matches of 20 minutes, about 20 minutes on 32 cores. All 114 are their images' to the end (2026-12-14, and 2026-12-20 after 3s). The test asks for two minutes to keep the tests quick, and nothing found in 3r showed before two and a half. For bot v5, `tools mirror --bots v5 --drafts 4 --seconds 1200 --seed N` as well: of 64 such matches (seeds 1 to 8) four parted, 10 to 12 minutes in, all at the lot above, and with that mended none of the four does (2026-12-24).

**A match with the players' numbers exchanged** (`bot::mirror::with_players_exchanged`). Each side keeps its start, team, bot, luck and thinking ticks, and has the other's number. Until the two sides' units meet, about 75 seconds in, the two matches must be the same.

- In the tests: `a_side_plays_the_same_with_either_players_number`, a minute of every team on four maps.
- By hand: `tools mirror --exchanged`.

**A league that says which it is** (`tools league --same`). Half of every pairing's matches are played on the map with its starts' numbers exchanged, so the report can say both "by start" and "by player", and it marks either `LEANS` when the difference is more than twice what chance is worth (three times, for one team's own line: a league has two such figures for every team). Before this, player 1 always sat at start 1, and Skyfleet's lean to a player was read as Two fronts' through three rounds of leagues (3n). A match on the exchanged map is played again with `--replay ... --swapped`.

## When a league leans

1. **Which line leans?** "By start" is a place: kinds 1, 2 and 4. "By player" is kind 3. Look at the teams' own lines: one team's lean can hide under another's the other way.
2. **Don't reason about it. Play it beside its image.** `tools mirror --teams data/teams/THAT.toml --map THE-MAP --seconds 1200 --seeds 3`. The first difference is the cause of everything after it, so mend the earliest and play again. If what's named is a unit's order and not why, add a `trace::say` where the order's decided and play it again. Guessing from a league's figures is slow: five guesses at the siege team's lean were each tried with a league of its own, and none was it (3j). A match beside its image found 3l at its first run, and everything in 3p, 3q and 3r.
3. **For a player's lean**, `tools mirror --exchanged` covers the opening. Past it, play the one team's league in both forms and look for what a side is told or does sooner: `tools league --replay ... --log`.
4. **A lean is the map's only when the same lean shows with the starts' numbers exchanged and the match beside its image is the same.** None of the fourteen causes was a map's.
5. **Is it chance?** Chance is worth the root of the matches decided, either way, in the difference between two sides' wins. Play more before tracing a lean under twice that.

## What the checks don't cover

- **Five of the seven maps aren't exactly their own image.** A north-facing cliff has no blocked row and its twin, a south-facing one, has (Henry, 2026-12-05; `maps/README.md`, "Found while drawing them", 1). So on the demo map, Back door, Mesa, Fords and the canyon a match and its image part when a unit first walks by such a cliff, and that's the map as designed. The exact checks play Two fronts (mirrored) and Causeways (turned), which between them have both kinds of image. Single decisions and openings are checked on all seven.
- **The kept test is two minutes, not a whole match.** Whole matches are their images' (above), and that's checked by hand, not on every change.
- **Mostly each team against itself.** A match between two different teams has an image too (`tools mirror --against`). Five pairs were played through, 30 matches of 20 minutes, and all were their images'; the other pairs haven't been.
- **The exchanged check stops when the sides meet**, since a fight has both players' units in it and the unit made first is then a different side's.
- **Workers choose their patches in the order they were made.** Where a worker of each side wants the last room at the same node on the same tick, the one made first gets it (`Game::pick_node`). It takes a node as near one side as the other, both sides out of room nearer home, and the same tick; no match beside its image has parted there.
- **The scripts aren't alike.** The rush (`build/rush.rs`) goes by the compass in places. The bot reads the map its own way round everywhere. (The older bots, which placed buildings and rounded by the compass, were taken out on 2026-12-26.)
- **What a person does** isn't checked: a person's own orders go through the game's rules (alike) and the bot's tactics (alike), but which player a person is isn't exchanged anywhere.
