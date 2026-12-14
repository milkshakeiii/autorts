# Both sides alike

Rules for anyone changing the game or a bot, so that neither start and neither player's number is favoured, and the checks that say when one is. Henry asked for them on 2026-12-13, after a long stretch of tracing why a team won more from one end of a map than the other: "Can we help future us not create more such discrepancies in the future?" The fourteen causes found are in [`maps/README.md`](../maps/README.md), "Found while drawing them", 3a to 3n. Every one of them was one of the four kinds of mistake below.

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

What's there to use, in the game: `Layer::open_near(at, toward)` for the open tile nearest a place (ties go toward the units in `toward`, then the map's middle); `terrain::downhill_toward` for the next step of a route; `Game::ways_out` for where a unit leaves a building. In a bot: `tactics::footing`, `intel.frame.key(place)` as the last key of any sort.

**2. A grid or a rounding hung from the north-west corner.** Squares counted from tile (0, 0) on a map that isn't a whole number of squares across. A mean of places divided with `/`, which rounds toward the north-west. "The middle tile" of a building an even number of tiles wide, which is its eastern one. The tile a point is in, when the point is exactly on the line between two tiles.

*The rule: measure from true middles, lay grids out from the middle of the map, and round the way the side reads the map.*

- A building's middle is a point (`x * TILE + w * TILE / 2`), not a tile.
- A grid starts at the map's middle, a line through it each way (`intel`'s scouting squares).
- A bot rounds with its `Frame` (`crate::frame`): each side reads the map its own way round, the side whose home is west-most as drawn and the other as its image. `Frame::tile(p)` for the tile of a point, `Frame::mean(places)` for a middle, `frame::ring(...)` for the tiles round a point in the side's own order, `Frame::signs()` for "south of home as this side reads it".
- In the game nothing stands exactly on the line between two tiles: a step or a push that would land on one stops a sub-pixel short (`terrain::short_of_lines`). A place given to the game exactly on a line counts as in both tiles (`Layer::open_near`).

**3. Something that goes by the player's number.** Player 1's base is made first, so its units have the lower numbers, and anything done "in the order units were made" does player 1's first. Player 2's bot thought first, every match. A form looked up by name found player 1's copy of the team.

*The rule: nothing turns on which number a side has, unless it's drawn from the match's seed.* A pass over both players' units either can't be told from the same pass the other way round, or draws its order (`World::separate` draws which way round different players' units are pushed apart, from the tick; `Setup::start` draws which bot thinks on which ticks). A bot's own random numbers are its side's, not its number's, in the exchanged check below.

**4. A number that changes with the way a unit faces.** An attack was timed from its sprite, and a sprite can be drawn to let fly sooner facing north than east.

*The rule: no number of the game's depends on facing* (Henry, 2026-12-13: "the shot timing shouldn't depend on facing"). The picture may; the tick it happens on may not.

## A test with every new decision

Anything new that returns a place, a unit or an order gets a test of this shape: **ask it for both sides, on every map, and check that each side's answer is the other's image.** The ones there are show how:

- in the game (`crates/sim/src/game.rs`, with the helper `maps_with_twins`): `a_unit_sent_where_it_cant_stand_goes_where_its_twin_would`, `a_unit_takes_the_way_its_twin_would`, `a_sides_first_units_start_and_stay_as_their_twins`; and in `fights.rs`, `a_fight_turned_half_way_round_comes_out_the_same` and `an_even_fight_doesnt_go_to_the_side_made_first`;
- in the bots (`crates/bot/src/tests.rs`): `each_players_bot_measures_the_same_path`, `each_players_bot_is_told_the_same_of_a_fight`, `the_scouts_squares_are_the_same_from_both_ends_of_every_map`, `an_order_at_a_building_ends_on_the_same_side_from_both_ends`, and the others there named "each", "both" or "same".

Check that the test can fail: put the compass back for a moment and see it go red. (The route test was checked that way: with the old tie-break back it fails on Two fronts.)

## The three checks that are kept

**A match beside its image** (`bot::mirror::beside_its_image`). The same match is played twice, once on the map and once on the map with its two starts' numbers exchanged, and stopped at the first tick a unit isn't where its twin is. It needs no idea of what might be wrong, and it names the tick and the unit.

- In the tests: `a_match_and_its_image_are_the_same_for_two_minutes` plays every team in `data/teams`, Terran and Zerg, bot v4 against itself, on Two fronts and Causeways. `a_bot_that_goes_by_the_compass_is_caught_by_its_image` shows it failing, with bot v3.
- By hand: `tools mirror [--teams FILE,...] [--bots v4] [--map two-fronts,causeways] [--seconds 300] [--seeds 3]`. With nothing given it plays every team on both maps for two minutes. `--against` plays the first team given against the second, where otherwise each plays itself.

**A match with the players' numbers exchanged** (`bot::mirror::with_players_exchanged`). Each side keeps its start, team, bot, luck and thinking ticks, and has the other's number. Until the two sides' units meet, about 75 seconds in, the two matches must be the same.

- In the tests: `a_side_plays_the_same_with_either_players_number`, a minute of every team on four maps.
- By hand: `tools mirror --exchanged`.

**A league that says which it is** (`tools league --same`). Half of every pairing's matches are played on the map with its starts' numbers exchanged, so the report can say both "by start" and "by player", and it marks either `LEANS` when the difference is more than twice what chance is worth (three times, for one team's own line: a league has two such figures for every team). Before this, player 1 always sat at start 1, and Skyfleet's lean to a player was read as Two fronts' through three rounds of leagues (3n). A match on the exchanged map is played again with `--replay ... --swapped`.

## When a league leans

1. **Which line leans?** "By start" is a place: kinds 1, 2 and 4. "By player" is kind 3. Look at the teams' own lines: one team's lean can hide under another's the other way.
2. **Don't reason about it. Play it beside its image.** `tools mirror --teams data/teams/THAT.toml --map THE-MAP --seconds 600 --seeds 3`. The first difference is the cause of everything after it, so mend the earliest and play again. Guessing from a league's figures is slow: five guesses at the siege team's lean were each tried with a league of its own, and none was it (3j). A match beside its image found 3l at its first run, and everything in 3p and 3q.
3. **For a player's lean**, `tools mirror --exchanged` covers the opening. Past it, play the one team's league in both forms and look for what a side is told or does sooner: `tools league --replay ... --log`.
4. **A lean is the map's only when the same lean shows with the starts' numbers exchanged and the match beside its image is the same.** None of the fourteen causes was a map's.
5. **Is it chance?** Chance is worth the root of the matches decided, either way, in the difference between two sides' wins. Play more before tracing a lean under twice that.

## What the checks don't cover

- **Five of the seven maps aren't exactly their own image.** A north-facing cliff has no blocked row and its twin, a south-facing one, has (Henry, 2026-12-05; `maps/README.md`, "Found while drawing them", 1). So on the demo map, Back door, Mesa, Fords and the canyon a match and its image part when a unit first walks by such a cliff, and that's the map as designed. The exact checks play Two fronts (mirrored) and Causeways (turned), which between them have both kinds of image. Single decisions and openings are checked on all seven.
- **Two minutes, not a whole match.** Over three seeds, every team is the same as its image for 147 seconds or more on those two maps, and 51 of the 114 matches for five minutes. What parts the rest hasn't been traced: a flier choosing between two targets as near as each other is one; `Ways::exit` in the builder, which looks east first, may be another. `tools mirror --seconds 300` lists where each stops.
- **The exchanged check stops when the sides meet**, since a fight has both players' units in it and the unit made first is then a different side's.
- **The bots below v4 aren't alike** and are left as they were, so that old results can be played again: they place buildings and round by the compass. A bot reads the map its own way round from level 4 up (`Intel::alike`), so a new bot gets it without asking.
- **What a person does** isn't checked: a person's own orders go through the game's rules (alike) and the newest bot's tactics (alike), but which player a person is isn't exchanged anywhere.
