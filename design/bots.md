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
| Cliffs | `route.rs`, `tactics.rs` | Careful ways go over cliffs for units that climb. One that shoots doesn't step back between shots over a cliff: its weapon's ready again long before it's over and back. |
| What it can't reach | `tactics/reach.rs` | Strikes something it can get at, instead of standing before what it can't. |
| Unit choice | `planner/mixes.rs` | Tries whole mixes of its units against the enemy's army, all through the match. |
| Economy and build order | `build/v4.rs` | Keeps miners at work, makes lost workers again, sees supply coming, saves for one thing after another (below), puts up a better building only for an army that's clearly better. |
| AUTOMATE | `build/v4/handed.rs` | A person's handed-over buildings are run by the bot's own build layer, unit choice included. |

### How it spends

Henry, 2026-12-24: "Maybe it needs to know how badly it needs to build units now vs waiting for the best army? Usually in RTSs you rarely want to pool resources. You tech but you do it saving for one building/tech at a time. That's not a hard rule though." It came of a fault found with Zerg, which is only for testing: v5 won about half its matches against v4 with it, and 90% with drafted decks. Henry: "the bot should be able to play it well because generality is our goal, so this looks like it might be pointing at a real issue".

While it's safe, in this order: supply, workers, the buildings on its list, research, and what's left goes on units. While the next of those can't be paid for yet nothing's left, so it saves for one thing after another, and the army waits. In danger the units come first (`build/v4.rs`, at the top). That much v4 does too. (A rule that kept back the cost of one building and not of the whole list was written, and taken out again: a cost is only kept back when it's more than there is, and then nothing else can be bought whether it's one or five. 158 matches were the same in every number with it and without.) What v5 does besides:

- At least 30% of the army it plans is always what it can make now, however much better what waits on a building would be.
- Another place to make units goes up if any unit that's planned out of it is short, and not only the one it'd be put up for.
- A research short of energy keeps no matter back. Workers are sent for the energy, and what there is of it waits for the research, or units take it as it comes in. (That's mostly for a person's side: with four Hatcheries handed over and three workers on energy, one research was got under way in four minutes, and with this five. For the bot it's all one, 52% of 64 against itself without, with Zerg.)
- A building for research waits for an army worth three times its cost. Money in the bank used to count as army.
- A building that's been upgraded counts as what it was, and one that's being upgraded as what it'll be: Zerg turned five Hatcheries into Lairs, one after another, for want of one.
- Supply is bought for the places about to be done, too.
- Buildings that shoot go up only against an enemy that's all in. They can't go anywhere, and the money's worth more as army.
- An enemy found to have more than it was reckoned at isn't reckoned low again for two and a half minutes.

No one of them is what mended Zerg. Taken out one at a time, over the same 64 matches against v4 (90% with all of them in):

| Without | Wins |
|---|---|
| 30% of what can be made now | 83% |
| Another place if any unit of its is short | 92% |
| Research keeping no matter back | 100% (97% on fresh matches, where it's 95% with: chance) |
| The building for research waiting for an army | 89% |
| All four | 70% |

The game itself changed too. Workers walk right up to what they gather from (they stopped 12 to 17 pixels short), and allow for the wait at a patch that's taken. One that a crowd keeps from its hall for a second unloads from where it stands. Units a tile wide and more that fight hand to hand can strike buildings: a lone Bullfrog couldn't at all. Units that take no supply can be made over the supply limit.

## How good it is

Measured on 2026-12-24, with the round finished, on decks nothing had been tried on (seeds 215 to 226):

| | |
|---|---|
| Against bot v4, drafted decks | 202 of 224 won, 90% (give or take 2) |
| A person's side that only presses buttons (`person5`) against v4 | 100 of 112, 89% (give or take 3) |
| Against the rush, drafted decks | 79 of 112, 71% (give or take 4); 78 and 72 of 112 on other decks before that, so 68% over the three |
| Against v4 with the 19 older teams, the same team on both sides | 135 won, 14 lost, 3 not over, 90% |
| The two of those that were weakest | Zerg 58 of 64 (about half until the last day, "How it spends"); Bulwark 34 of 48 |
| A match beside its image, for 25 minutes | 32 of 32 the same |
| The longest tick in five whole matches | 11 thousandths of a second |
| The campaign's matches, with the newest layer running the player's units | all six won, in 5 to 10½ minutes |

About the rush, Henry: "scoring about 63 65% vs a well orchestrated rush seems about right. It means rushing is possible but not a dominant strategy", and "Balance levers would be the thing that should actually move rush ofc. AI is just supposed to be as smart as possible". So it isn't tuned toward that number or away from it ([`design.md`](design.md)).

What the armies did with their time, in the 224 matches against v4:

| | v5 | v4 |
|---|---|---|
| Fighting | 37% | 31% |
| Out on the map, not fighting | 38% | 17% |
| Moving about at home | 20% | 39% |
| Standing at home | 5% | 12% |
| Kept at home, of the time it has an army | 7% | 31% |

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
- **More healers.** A healer or a pair made far too strong is found and made two to four times as much, and the armies are better in practice fights, but it wins little in matches: 3 points more, give or take 3, where a fighter as much too strong wins 31. Holding the plan to a set share of them, counting them in tried fights, full mana, and three ways of having them stand by the army all changed what they did and won nothing. Why the two disagree isn't known. It's the first job for another round.
- **Choosing what to add to the army there is**, rather than a whole army: worse answers.
- **A floor under the number of workers while in danger**: nothing.
- **Units before any saving when the army's well behind** what the enemy's reckoned to have: 47% of 168 matches with drafted decks, give or take 2.6, against saving for the next building first, and the same with Zerg.
- **More places to make units whenever there's money over while safe**: it empties the bank and wins nothing, 26 of 60, and 49 of 104 when it waits for the workers to be there first.
- **Leaving out of the army's worth what only gives supply** (Overlords), or having no building for research till a fighter can be made: with the rule about research above, both did worse than that alone.
- **An energy building for a research alone**, in a team whose units cost none (two old templates): it goes up, and hardly any more research gets done. 47% of 32.
- **Practice fights of 90 seconds in place of 35** for choosing the army. An army that's hard to kill and kills next to nothing looks good at 35, and it costs one old team, Bulwark, with its Walls: 46 of 47 against v4 with 90 seconds, where it's 35 of 48. But drafted decks do worse for it, 44% of 168, give or take 2.3. Going on to 90 only when neither side has lost half by 35 does as much for Bulwark (94 of 96), and leaves decks at 47.6% of 252, give or take 1.8: no gain, and leaning the wrong way, for one odd team.
- **Holding an army to its attack for longer**, so that it turns round less: it turned as often (1.72 times a match for 1.77) and won no more.

## Known faults

- Attacks still go in long thin lines, and break on an enemy that's grown. An attack turns round 1.8 times a match, and one in three matches has one that's home again within 25 seconds.
- Against a rush it's sometimes afraid for no reason, and makes fighters where it could grow: 40 seconds a match on average, and a minute or more in one match of eleven.
- A side that has lost all its workers but has the bigger army stays at home with it.
- Money lies unspent at times, mostly at the supply limit late in a match, and for a minute or two in the middle of one while the next places go up.
- It never puts a better building off to strike while it's the stronger: "safe" asks only whether its home would hold.
- With a small team of cheap units that all come out of the hall (`brood_war_zerg_opening`) v4 still beats it by a little: something in the tactics, and not the money.
- The Swarm, one of the old teams, loses every match to the rush, with v4 as with v5.
- An army of many cheap units worth more than the enemy's but beaten by it in a tried fight stays home, rightly by the trial, and it looks timid.
- When a hidden unit could first be here is reckoned too early if the building that makes it needs another first: Terran puts up its detection two minutes before it could be wanted. Put right it wins no more (47 and a half of 96), and no drafted deck is touched.
- Units that detect, drain mana or blink earn little of their price.
- Trials count battles only, so units that are good at raiding aren't valued for it.
- Several units sent to the same spot (where an enemy was last seen, a rally point) push each other off it and stand there still "moving", for as long as 20 to 48 seconds. That's the game's (`World::step` counts a unit as getting on before `separate` pushes it back), and walkers do it as climbers do.
- A walking worker a tile wide or more can't gather at all. That's the game's, and none of the drafts' workers are.
