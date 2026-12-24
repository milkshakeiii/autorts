# The bots

What the newest bot does, how to tell whether a change to it is any good, and what has been tried and didn't pay. Henry's decisions are in [`design.md`](design.md); what's quoted here is Henry's, and the rest is Claude's. How each part works, with its numbers, is written at the top of its own file in `crates/bot/src`; this page is the way in.

## What it's for

- "We want very general purpose strong", and "it shouldn't be tied to specific units or factions": it goes by the units' numbers, never by a unit's, card's or building's name.
- It never cheats the fog of war. Everything it knows comes through `intel`.
- "The player should always get the best unit micro, including scouting and harassing and so forth": the layer that runs the newest bot's units runs the player's too (`HUMAN_BOT`). Nothing is given to one and not the other.
- It's judged by watching as well as by wins. "It doesn't look good when you build an army and the AI just keeps it sitting where you built it."
- Unit choice looks for the best army against the enemy's, not for variety: "Wider variety isn't exactly the goal, ideal army composition is. Technically if we (accidentally ) made one unit very overpowered, we'd hope the bot's decision making would be general enough to figure that out and abuse it."
- Both ends of a map and both players' numbers are played alike ([`even-sides.md`](even-sides.md)).
- A tick is 42 thousandths of a second. A practice fight goes through `fight::ask` to a helper thread, and its answer is taken at a set later tick, so a match is the same on any machine.

## The bots by name

`v5` is the newest, made in the round of 2026-12-22 to 24 for drafted teams. `v0` to `v4` are kept exactly as they were, as yardsticks: a change for the newest is behind `level >= 5`, and `tools drafts --bots v4,v4` has to give the same matches before and after. `v5x` is `v5` with whatever is being tried switched on (`alt`); with nothing being tried the two are the same. `tactics5` runs a person's units, and `person5` is a stand-in for a person who only presses buttons, with `tactics5` running the units, for measuring what a person's side looks like. `rush` is a yardstick for meeting an early attack. The full list is at the top of `lib.rs`.

## What v5 does that v4 didn't

| What | Where | In short |
|---|---|---|
| Army out on the map | `tactics/post.rs` | Waits at a post on the way to the enemy, not where it was built. New ones gather at the front door and go out together. |
| Attacks | `tactics/attack.rs`, `lots.rs`, `finish.rs` | One bad answer on the way doesn't turn an attack round. New ones cross in lots. A beaten enemy is finished by parties, each with a base of its own, and then round its home. |
| Defence | `tactics/parties.rs`, `field.rs` | Enemies near home are sorted into parties, each answered by as many as it takes. Workers fight only when trying it says it's won or a fair trade. |
| Raids | `tactics/raids.rs` | Two to five units at a time at workers, by careful ways, while the armies are elsewhere. |
| Scouting and vision | `tactics/eyes.rs`, `route.rs` | One or two scouts all match, watchers ahead of the army, every open base spot looked at at least once ("it would be nice for it to scout out expansion locations"). |
| Meeting a rush | `tactics.rs` (`safety`, `all_in`) | Knows an enemy that puts everything into fighters, by its places to make them, and holds the base before it grows. |
| Spells and micro | `tactics/casting.rs` | Every spell is reckoned by what it would come to, and the best one is cast. |
| What it can't reach | `tactics/reach.rs` | Strikes something it can get at, instead of standing before what it can't. |
| Unit choice | `planner/mixes.rs` | Tries whole mixes of its units against the enemy's army, all through the match. |
| Economy and build order | `build/v4.rs` | Keeps miners at work, makes lost workers again, sees supply coming, saves for dear units, puts up a better building only for an army that's clearly better. |
| AUTOMATE | `build/v4/handed.rs` | A person's handed-over buildings are run by the bot's own build layer, unit choice included. |

The game itself changed too. Workers walk right up to what they gather from (they stopped 12 to 17 pixels short), and allow for the wait at a patch that's taken. Units a tile wide and more that fight hand to hand can strike buildings: a lone Bullfrog couldn't at all. Units that take no supply can be made over the supply limit.

## Is a change any good?

- `tools drafts --bots v5x,v5 --pairs 56 --seed N`: whole matches with drafted decks, each pair of decks played twice with the bots exchanged. It gives the score with its error and what each army did with its time. 56 pairs are good to about three points; under twice the error is nothing shown. Settle what you're choosing on some seeds and check it on others.
- `tools armylab`: how good the armies it chooses are, against the best there are. `blind` makes one unit or pair far too strong and sees whether it's found out. `drafts --strong` does the same in whole matches.
- `tools mirror --bots v5`: a match beside its image, for a side being favoured.
- The `ticktime` example: how long the ticks take, and what the long ones were at.
- `drafts --timeline --from N` follows one match. Follow some from beginning to end before believing a number: most of the faults mended in this round were found that way.

## Tried, and not worth it

These cost days to find out. Each is written up where it would have gone.

- **Raids win no more matches.** They kill 11 to 16 workers a match and trade well, and the enemy gathers only 3% less. They're there because harassment was asked for, and look right.
- **Scouting better wins no more either**, past a point. Enemy bases are seen a minute sooner.
- **Chasing the enemy's scouts away** lost matches. A scout is the quickest thing there is.
- **Striking at the base the enemy's army can't get to in time**: no difference.
- **Judging the unseen enemy with the truth**, to see what a perfect estimate would be worth: a strong army still stood at home 11% of the time, and no more matches were won.
- **More healers.** A healer or a pair made far too strong is found and made two to four times as much, and the armies are better in practice fights, but it wins next to nothing in matches. Holding the plan to a set share of them, counting them in tried fights, full mana, and three ways of having them stand by the army all changed what they did and won nothing. Why the two disagree isn't known. (Units that attack and are far too strong do win: 70 to 75%.)
- **Choosing what to add to the army there is**, rather than a whole army: worse answers.
- **A floor under the number of workers while in danger**: nothing.

## Known faults

- Attacks still go in long thin lines, and break on an enemy that's grown.
- An army of many cheap units worth more than the enemy's but beaten by it in a tried fight stays home, rightly by the trial, and it looks timid.
- Units that detect, drain mana or blink earn little of their price.
- Trials count battles only, so units that are good at raiding aren't valued for it.
- A walking worker a tile wide or more can't gather at all. That's the game's, and none of the drafts' workers are.
