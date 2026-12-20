# Battlegram: the campaign

Henry's words first, then what Claude has proposed and what's still open. Talked through on 2026-12-19.

## Decided

- **The name and the premise.** "I'm thinking the game should be called "battlegram" and you're a player of a holographic battle game that defines your journey through the galaxy, kind of like Yu Gi Oh". (The name hasn't been checked against other games and apps yet.)
- **What it's made of.** "a sort of "greatest hits of WC3 custom maps" thing interspersed with traditional levels". Their genres, not any one map: "Yes the genres. I'm interested in tower defense and hero survival. Might want to sneak a fliers-only fast moving one in there for an arcadey change of pace."
- **How it opens.** "it should start with a big autobattle where you Spawn many kinds of predesigned units. Then you get teleported somewhere far away and have to start from almost nothing."
- **Stranded, it's still the game.** Asked whether the levels after the teleport are still games of Battlegram or real fights: "They're still games after being stranded."
- **You design the hero.** "I think you design the hero since that's kind of this game's thing."
- **The team grows, and you keep what you make.** "you should be slowly building up your team throughout, so you actually keep your tower, your flier, your hero".
- **A small hero system.** "We need to decide if/how to implement a hero system. I'm thinking just a little fake one for the hero survival."
- **The team grows by sockets.** Claude's pick, each level opening a socket with its own share of points; Henry: "Agreed re sockets."
- **A hero is a hero only in hero survival.** "Hero level should not carry over, in fact it's not really a hero outside of the hero defense; it's an upgradable unit." So its levels start over each time, and in the other levels it's a unit like the rest, improved by research.
- **The hero's cost is locked for its level.** The level hands the hero over free, so a higher cost bought points for nothing. "I guess yes, we should lock in the hero unit's cost for that level, and then probably open it up to be changed later."
- **A building is paid for when it's placed.** "you're supposed to pay for it when you place it."

## The levels

Claude's draft; Henry: "Looks good for starters. Please write this down and implement it on a branch." So it's the list to build and try, not a final one. The names are Claude's placeholders.

Two ideas hold it together:
- **Each world plays with one of the creature sets.** The locals field that set, and winning there unlocks its sprites for the player's own designs.
- **Each level opens one or two sockets.** A genre level opens the piece designed in it; the traditional level after it plays with everything so far.

| # | Where | Level | Genre | Opens (sockets) |
|---|---|---|---|---|
| P | Grand Arena | The exhibition final | Big lane autobattle: predesigned units from every set are spawned, and the teleport cuts it off | Nothing: it's all lost |
| 1 | World 1: amphibians | Scraps | Traditional, tiny: a worker and a base | Worker, main building, first fighter |
| 2 | | Hold the pond | Tower defense | The tower |
| 3 | | First local match | Traditional, small | Production building, second fighter, supply building |
| 4 | World 2: dinosaurs | Last one standing | Hero survival | The hero (an upgradable unit after this) |
| 5 | | The rusher | Traditional, against an early rush | Research (the hero's upgrades, bought) |
| 6 | | Lanes | Lane autobattle: the opening's format, with the player's own units | Third fighter |
| 7 | World 3: beetles | Skyrace | Fliers-only arcade | The flier |
| 8 | | Ground and air | Traditional, against fliers | Air production, anti-air research |
| 9 | | Siege | Tower defense, harder: two ways in | A second tower |
| 10 | World 4: robots | Two bases | Traditional, with expanding | Tech building |
| 11 | | Waves | Hero survival, harder | Hero abilities |
| 12 | | The rival | Traditional: a full team against a rival's | Last (fourth) fighter |
| R | Grand Arena | The final, again | The opening's autobattle, with the player's own team | - |

- The prologue shows a team the player can't have, and the last level plays its format again with the one they built.
- Genre and traditional levels alternate, so each new piece is tried alone and then in a match.
- The team ends at 18 sockets (the draft said about 12): level 3 opens three at once, since a production building with nothing new to train isn't worth a level, and the supply building had to come from somewhere.
- It needs many new maps; the terrain looks there are (own, moon, prehistoric, plain) could each give a world its look.

## Built so far (branch `campaign`, 2026-12-19)

All 14 levels start, play and end, and winning one opens the next one's sockets. It's a first build to try: every number in it is Claude's guess, set by playing each level with a simple stand-in for a player (below), not by a person.

**Trying it.** CAMPAIGN on the start screen. Or from the command line: `--campaign` (the campaign as it was left), `--level ID` (one level by itself, `p`, `1` to `12` or `r`, with the team someone reaching it would have; nothing is saved), `--campaign-at ID` (the campaign's screen as it would be there; with `--team`, its team).

**Where it is.**
- `data/campaign/levels.toml`: the levels, one block each; its heading explains every field.
- `data/campaign/team.toml`: the team's 18 sockets, what each starts from when it's filled in, and its maximum.
- `data/campaign/monsters.toml`, `champions.toml`: the wave monsters (a cost is a bounty and experience) and the opening's predesigned units.
- `data/campaign/maps/`: seven maps of its own (`make_maps.py` draws them); the other matches are on the game's maps.
- `crates/sim/src/campaign.rs`: the rules. `crates/bot/src/campaign.rs`: a level's bots, and playing one without a window. `crates/client/src/campaign_screen.rs`: the screen, and what's saved.
- Saved in a `campaign` folder beside the replays: `progress.toml` (levels won) and `team.toml` (the team as the player has made it).

**The five kinds of level.**
- *Match.* The game as it is. The player's units are run by the tactical layer, as in any match.
- *Towers.* Runners walk a trench from where they come in to the way out and fight nothing. One that gets out costs a life; at none it's lost. A kill pays the monster's cost in matter (times the level's `bounty`). Towers go on the high ground along the trench and never in it, so the way can't be walled shut. The player has a hall and workers, and no bot.
- *Hero.* The hero alone, ordered by hand (right click, and MOVE, ATTACK, STOP, HOLD and its abilities on the card). Waves come from the map's edges. Experience is the cost of what dies; a level costs `hero_xp` times the level it's leaving, adds damage and defense, and heals it. Lost when it dies.
- *Fliers.* A squad of the flier, by hand, through gates in order, past guards and with wasps after it. Each gate heals the squad. Won at the last gate, lost with none left.
- *Lanes.* No workers: matter comes in by itself, the buildings that train stand beside the hall, and whatever's trained walks at the other base. In the opening the teleport cuts it off after two and a half minutes, however it's going.
- In all but a match the whole field shows, with no fog. A level's numbers are along the top: wave, time to the next, lives, the hero's level and experience, gates, time left.

**The team's sockets, by the level that opens them.** 1: worker, hall, fighter. 2: tower. 3: barracks, second fighter, depot. 4: hero. 5: hero training (research). 6: third fighter. 7: flier. 8: aerie, air weapons (research). 9: second tower. 10: tech building, weapons (research). 11: hero ability (research). 12: last fighter. A socket opens empty and is filled in with FILL IN in the army-building screen, which gives it what `team.toml` says it starts from; a level can't be played until the sockets it needs are filled. Sockets no level has opened yet show as LOCKED there.

**Who's across the field.** Levels 3, 5 and 8 are against the locals' copy of the campaign team as far as it's open (level 8's cut to fliers and towers), played by bots ref0, rush and v2. Levels 10 and 12 are against the teams legion and titans from `data/teams`, played by v3 and v4. Level 1's monsters only stand guard. Every enemy is redrawn as its world's creatures, each unit keeping its size.

**How each was tried.** There are tests for all of this (`cargo test --release -p autorts-sim campaign`, `-p autorts-client campaign`, and `-p autorts-bot the_matches -- --ignored` for the matches, which take a minute).
- Matches: bot v4 playing the team someone reaching the level would have wins all five, in 5 to 9 minutes.
- Towers: someone who buys a tower at the next of ten spots whenever there's the matter wins level 2 with 18 of 20 lives and level 9 with 7. With no towers both are lost.
- Hero: a hero as it starts out that only stands and fights falls about 200 seconds into level 4's 255 and 158 into level 11's 290. Each is set one notch past where standing still wins, so moving, and in level 11 the ability, should be enough. Nobody has tried that by hand.
- Fliers: a squad sent at each gate in turn gets through with 5 of 6.
- Lanes: someone who trains one of everything whenever the queue is empty wins levels 6 and R; someone who trains nothing loses.

**Claude's choices, to look over.**
- Sockets open empty, as the army-building screen's own bases do ("I want the default to be an empty slate"), so each new level starts with a visit to the team.
- Locked sockets show in the army-building screen by name, so what's coming is known.
- The hero's levels are the level file's (so much damage and defense a level), not a research the player designs.
- A level heals the hero; there's no health stat for research yet.
- In matches the tactical layer still runs the player's units; only the hero and the fliers are by hand.
- The socket maximums and what each socket starts from are estimates. The tower's had to be 140, about a sunken colony's worth, for a tower worth building to fit.

**What building it turned up.** Three kinds of thing, kept apart.

*Rules of the game, changed after Henry said how:*
- **What's handed over free has its price held.** A socket's maximum counts what a unit is worth against its price: points fall as matter, energy, supply or build time go up. The hero's level and the fliers' hand the unit over free, so a hero priced at 2000 matter could be as strong as its stats went and still fit. Now a level names the sockets whose price it holds (`fixed_price` in the level file; a socket's `fixed_price` in the team). Until the level is won the price stays what the team's outline gives it, and the army-building screen shows it LOCKED and says PRICE LOCKED. A stat that would raise the minimum cost past the held one stops there too. Level 4 holds the hero's (200 matter, 3 supply, 30 s) and level 7 the flier's (90 matter, 2 supply, 20 s); winning the level opens it. Supply and build time are held with the cost, which is Claude's reading of "cost": each buys points and neither is paid in those levels. The flier got the same lock in place of the squad budget first offered: with a budget the cheapest flier is always the best buy, and supply and build time stayed free.
- **A building can't be ordered without the money.** The cost is promised when a building is placed and shows as spent from then; it's taken when the worker puts it down. The card and every bot asked `check_build` before ordering, so nobody playing could order what they couldn't pay for. But `order_build` itself didn't look, and a caller that skipped the question (a test's stand-in player did) sent a worker to wait 30 seconds and give up. Now `order_build` refuses. The five bot matches play out tick for tick as before.

*A rule of the game, left as it is and worked round:*
- **A unit gives up on a winding path.** A unit whose straight-line distance to where it's going doesn't shrink for four seconds counts as arrived. Runners stopped at the trench's first bend, so the script sends them corner by corner. The rule itself is untouched.

*Claude's own mistakes in the campaign, fixed in the campaign:*
- **Redrawn enemies changed size.** A unit's sprite is also its body: how wide its circle is and how its attack is timed. The first redrawing of an enemy team as a world's creatures handed sprites out by sturdiness, frailest to the smallest, so a marine-sized unit with a lot of health became a beast three tiles wide and couldn't get through the gaps to the player's base. Now each unit takes one of the world's sprites of the size it already has.
- **Fliers in a hero level.** The second hero level had wasps in its waves and the starting hero hits only the ground, so it couldn't end. They're out.
- **The tower's socket was too small.** At a maximum of 30 the pricing raised the starting tower to 771 matter to fit. It's 140 now, about a sunken colony's worth.
- **AUTOMATE with nobody to hand over to.** Where a script sends the enemy in, the player's side has no bot, and the button marked a building AUTO and did nothing. It's hidden there.

*Still open:*
- **The second hero level holds nothing.** By level 11 the hero's price is the player's, so there a dear hero is strong for nothing again.
- **A locked socket still counts.** What a socket starts with is held to its maximum even while it's locked, as with any empty socket. So at level 4 the hero stops growing at about twice its starting worth, with HERO TRAINING IS AT ITS SOCKET'S MAXIMUM, 15 POINTS, while hero training is two levels from opening.
- **The levels are set to the starting designs.** The starting hero uses 8 of its 90 points. One built up as far as the screen allows is about twice as strong, and level 4 was set so the starting one almost lasts.

**Not built.**
- The story: the teleport, the worlds as places, anything said between levels.
- A world's sprites unlocking for the player's designs when it's won.
- Each world's own terrain look.
- A score for the fliers' level; mazing in tower defense.
- Health as something research can add.
- Replays of levels.

## Claude's proposals, not yet decided

- **The hero.** Experience when an enemy dies within a few tiles of the hero (shared as in Warcraft III, so nothing has to track the killing blow). Each level a free level of a research on the hero alone: research already has levels and adds damage, defenses, attack speed, range, speed, sight or mana; health would be added. Abilities unlocked at set levels (say 3 and 6) by the research that unlocks abilities, used by hand. On screen, a level and an experience bar in the unit's bar. No items, inventory, attributes or skill choices: levels go up by themselves. With Henry's "it's an upgradable unit", the same research can be what the unit is improved by in the other levels, bought there and earned by experience in hero survival.
- **What the genres need.** All three need waves, so a wave spawner comes first. Tower defense: towers are buildings that shoot, as now; new are enemies that walk to an exit instead of fighting, and lives (whether a player may maze, and never wall the way shut, is for later). The fliers-only level: a small squad steered by hand against waves, with a score.
- **How the pieces join up.** Each genre level is where one piece of the team is designed (the tower in tower defense, the flier in the fliers' level, the hero in hero survival), and the traditional levels after it play with everything so far.

## Open

- More genres, if wanted (a base held until a timer runs out, say).
