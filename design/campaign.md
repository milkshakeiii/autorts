# Battlegram: the campaign

Henry's words first, then what Claude has proposed and what's still open. Talked through on 2026-12-19.

## Where it stands

**Barely tested** (2026-12-19). Henry has played the opening, the first match and the start of tower defense, and stopped there: "note that the campaign mode is only barely tested (I got stuck on tower defense when there were two problems: I didn't get to design a twoer and I couldn't tell how to win. is winning possible?)". Everything after level 2 has been played only by stand-ins and bots (below, "How each was tried").

- **He didn't get to design a tower.** No screen opens for a building before level 5: asked earlier whether the team's screen should first show at level 5 or at level 2 "so the tower can be designed", he kept level 5. Played, it's a problem: the level that's about the tower gives no say in the tower.
- **He couldn't tell how to win.** Nothing on the level's card or on its screen says that the workers build towers from the card, that a kill pays matter, or that it's won by getting through the eight waves with a life left. Along the top there's only WAVE, NEXT and LIVES.
- **Winning is possible.** With his own saved team, the stand-in that puts a tower up along the inside of the last bend whenever there's the matter (ten by the end, the first two up at 32 and 34 seconds) wins with 17 of 20 lives. That says the numbers allow it, not that a person would find it.
- **Since 2026-12-21 tower defense is too hard.** The beetle buildings PR made a tower wind up before it fires, as units do, and its shot fly to the target and hit on arrival. With that, the stand-in wins level 2 with 9 lives (it had 17), and loses level 9 at any starting matter from 300 to 700 and any bounty from 1 to 2.5. Taken out in a scratch copy, the wind-up alone leaves level 2 at 11 lives, the flight alone at 11, both at a pass. Claude's read: towers now spend shots on monsters already dying and lose time turning between them in a crowd of weak ones. Henry: push it with the break noted; the test is marked ignored, and whether the levels or the towers change is decided when the campaign is picked up again.

The same day the work turned to a card layer over army building (design.md, "Cards over the army builder"), and the campaign waits on that: "once we get the cards looking right we'll figure out how to put them in a real game mode".

## Decided

- **The name and the premise.** "I'm thinking the game should be called "battlegram" and you're a player of a holographic battle game that defines your journey through the galaxy, kind of like Yu Gi Oh". The name was looked for by web search on 2026-12-19 (search results only; the pages weren't read and no trademark register was searched). Two small uses turned up, both crypto: a group-battle bot on Telegram (t.me/s/battlegram_onsol, last post about two years old) and a play-to-earn NFT app's Facebook page (facebook.com/battlegram.game). No game of the name turned up on Steam, itch.io or the app stores. Henry on how much that weighs: "there's probably 20 games called "BattleCraft" but none of them big". So it stays, as the working title; the registers and the stores themselves are to be searched before there's a store page.
- **What it's made of.** "a sort of "greatest hits of WC3 custom maps" thing interspersed with traditional levels". Their genres, not any one map: "Yes the genres. I'm interested in tower defense and hero survival. Might want to sneak a fliers-only fast moving one in there for an arcadey change of pace."
- **How it opens.** "it should start with a big autobattle where you Spawn many kinds of predesigned units. Then you get teleported somewhere far away and have to start from almost nothing."
- **Stranded, it's still the game.** Asked whether the levels after the teleport are still games of Battlegram or real fights: "They're still games after being stranded."
- **You design the hero.** "I think you design the hero since that's kind of this game's thing."
- **The team grows, and you keep what you make.** "you should be slowly building up your team throughout, so you actually keep your tower, your flier, your hero".
- **A small hero system.** "We need to decide if/how to implement a hero system. I'm thinking just a little fake one for the hero survival."
- **The team grows by sockets.** Claude's pick, each level opening a socket with its own share of points; Henry: "Agreed re sockets."
- **A hero is a hero only in hero survival.** "Hero level should not carry over, in fact it's not really a hero outside of the hero defense; it's an upgradable unit." So its levels start over each time, and in the other levels it's a unit like the rest, improved by research.
- **What's handed over free has its cost locked.** A hero level hands its heroes over free, so a higher cost bought points for nothing. "I guess yes, we should lock in the hero unit's cost for that level, and then probably open it up to be changed later." With three heroes (next) that are never paid for, theirs stays locked and the army's copy of one is the one opened up; that split is Claude's reading.
- **Hero survival is in three parts, with a hero more each.** "perhaps the level should split into 3 parts. you design one hero before each of the parts, and by the end you're fighting with three heroes. then at the end, you pick one to add to your army, but it saves them and you get your original 3 back for level 11".
- **The three parts are three fights.** Asked whether they should be three separate fights or one long fight with breaks to design in: "Three fights". Each starts fresh, with the heroes at level 1.
- **One screen after another, and a placeholder plot.** "Add some sort of placeholder plot and don't show the full team design screen until several levels in. Just keep it as a progression from one screen to the next. The player shouldn't even need to figure out they have to press build team before pressing play, it should just go to the right screen. There can be a little star map that functions like the mario overworld, but the player doesn't have to control it, it just shows you going from one level to the next. (The player should design a unit in the single unit design screen, but not need to check the full team design screen at first.)"
- **The team's screen first shows at level 5.** Asked whether it should first appear at level 5, or at level 2 so the tower can be designed: "Keep level 5". So the tower in level 2 is played as it starts out (no screen before level 5 can change a building), and can be changed from level 5 on; level 9 is the harder tower defense.
- **A nest's guards follow what they chase.** Shown the first match a minute in with nothing trained, six guards in the base behind a returning scout, and asked whether they should go back to their post instead of following a scout home: "Leave them".
- **The opening's units have defenses for their roles.** Told that every unit in the campaign has all three defenses at 0: "the units in the first level should have defenses appropriate to their roles". Which defenses is Claude's (below).
- **No unit is without a defense unless that's meant.** Told the team as it starts and the monsters were still at 0: "every unit should have at least some points in some defense stat unless it's a conscious decision not to". Which defenses is Claude's (below). The rule is the game's and not only the campaign's: design.md, "No unit bare by neglect". The league teams are left as they are, "the league was just for AI testing anyway, leave it", so legion and titans, which levels 10 and 12 are against, keep six units with none (legion's laborer, archer, cleric and ballista; titans' serf and thrall).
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
| 4.1 | World 2: dinosaurs | Last stand | Hero survival, one hero | The first hero |
| 4.2 | | Last stand | Hero survival, two heroes | The second hero |
| 4.3 | | Last stand | Hero survival, three heroes | The third hero |
| 5 | | The rusher | Traditional, against an early rush | The army's hero (one of the three, picked and copied; an upgradable unit), and research (its upgrades, bought) |
| 6 | | Lanes | Lane autobattle: the opening's format, with the player's own units | Third fighter |
| 7 | World 3: beetles | Skyrace | Fliers-only arcade | The flier |
| 8 | | Ground and air | Traditional, against fliers | Air production, anti-air research |
| 9 | | Siege | Tower defense, harder: two ways in | A second tower |
| 10 | World 4: robots | Two bases | Traditional, with expanding | Tech building |
| 11 | | Waves | Hero survival, harder, with the three heroes again | Hero abilities (for the army's hero) |
| 12 | | The rival | Traditional: a full team against a rival's | Last (fourth) fighter |
| R | Grand Arena | The final, again | The opening's autobattle, with the player's own team | - |

- The prologue shows a team the player can't have, and the last level plays its format again with the one they built.
- Genre and traditional levels alternate, so each new piece is tried alone and then in a match.
- The team ends at 21 sockets (the draft said about 12): level 3 opens three at once, since a production building with nothing new to train isn't worth a level, and the supply building had to come from somewhere; and the three heroes are three more.
- It needs many new maps; the terrain looks there are (own, moon, prehistoric, plain) could each give a world its look.

## Built so far (branch `campaign`, 2026-12-19)

All 16 levels start, play and end, and winning one goes on to the next by itself. It's a first build to try: every number in it is Claude's guess, set by playing each level with a simple stand-in for a player (below), not by a person.

**Trying it.** CAMPAIGN on the start screen. Or from the command line: `--campaign` (the campaign as it was left), `--level ID` (one level by itself, `p`, `1` to `12` or `r`, with 4 as `4.1`, `4.2`, `4.3`, and the team someone reaching it would have; nothing is saved), `--campaign-at ID` (the campaign from that level's card on, saving nothing; with `--team`, the place to design before it).

**Where it is.**
- `data/campaign/levels.toml`: the levels, one block each; its heading explains every field.
- `data/campaign/team.toml`: the team's 21 sockets, what each starts from when it's filled in, and its maximum.
- `data/campaign/monsters.toml`, `champions.toml`: the wave monsters (each costs what a unit of the team's with its points would; what killing one pays, the bounty and the experience, is `kill` in the level file) and the opening's predesigned units.
- `data/campaign/maps/`: seven maps of its own (`make_maps.py` draws them); the other matches are on the game's maps.
- `crates/sim/src/campaign.rs`: the rules. `crates/bot/src/campaign.rs`: a level's bots, and playing one without a window. `crates/client/src/campaign_screen.rs`: the campaign's run of screens, and what's saved.
- Saved in a `campaign` folder beside the replays: `progress.toml` (levels won) and `team.toml` (the team as the player has made it).

**The run of screens.** The campaign is one screen after another, with nothing to find. For each level:
- *Its card.* Where it is, its name, its kind, the plot's lines, and what it opens (NEW). It waits for a click or Enter.
- *The star map.* The worlds as discs, each with one of its creatures on it; a dot for every level in a row under its world; home (the Grand Arena, where it starts and ends) at the top right and the four worlds from the far left back towards it. The marker goes from the level just won to this one by itself, stays a second, and the map goes on. The teleport is an arc across the bottom. A click skips the wait.
- *The pick*, at level 5 only: the three heroes as they're drawn, one to take into the army.
- *The place to design.* Before level 5 it's one unit's own screen, the unit the level file names as its `design`: the first fighter (1), the second (3), each hero (4.1 to 4.3). A tab along the top for each other unit that plays in the level; no way to the team's screen. From level 5 on (`team_screen_from` in the level file) it's the whole team's screen. Either way PLAY starts the level and MENU leaves, keeping the team.
- *The level.* Won: the next level's card. Lost: a card that says so, RETRY, and the place to design again. Left: its card again.
- A level with nothing to design goes from the map straight in: the opening (its team is ready-made) and level 2 (the plot has the pond elders lend the tower).
- Opened again, the campaign is at the card of the level it was left at. After the last level there's a last card.

**The five kinds of level.**
- *Match.* The game as it is. The player's units are run by the tactical layer, as in any match.
- *Towers.* Runners walk a trench from where they come in to the way out and fight nothing. One that gets out costs a life; at none it's lost. A kill pays the monster's cost in matter (times the level's `bounty`). Towers go on the high ground along the trench and never in it, so the way can't be walled shut. The player has a hall and workers, and no bot.
- *Hero.* The level's heroes and nothing else, ordered by hand (right click, and MOVE, ATTACK, STOP, HOLD and their abilities on the card); all are selected at the start. Waves come from the map's edges and each monster goes for the hero nearest it. The heroes share one level: experience is the cost of what dies, whoever killed it; a level costs `hero_xp` times the level it's leaving, adds damage and defense to every hero, and heals those still up. A hero that falls is gone for that fight. Lost when the last falls.
- *Fliers.* A squad of the flier, by hand, through gates in order, past guards and with wasps after it. Each gate heals the squad. Won at the last gate, lost with none left.
- *Lanes.* No workers: matter comes in by itself, the buildings that train stand beside the hall, and whatever's trained walks at the other base. In the opening the teleport cuts it off after two and a half minutes, however it's going.
- In all but a match the whole field shows, with no fog. A level's numbers are along the top: wave, time to the next, lives, the hero's level and experience, gates, time left.

**The team's sockets, by the level that opens them.** 1: worker, hall, fighter. 2: tower. 3: barracks, second fighter, depot. 4.1, 4.2, 4.3: the first, second and third hero. 5: the army's hero, hero training (research). 6: third fighter. 7: flier. 8: aerie, air weapons (research). 9: second tower. 10: tech building, weapons (research). 11: hero ability (research). 12: last fighter. A socket is filled in with what `team.toml` says it starts from as it opens, so a level can always be played without a visit to the team; the army's hero is the one exception, filled by the pick. Sockets no level has opened yet show as LOCKED on the team's screen.

**The three heroes and the army's.** The heroes are sockets of their own (`hero_1`, `hero_2`, `hero_3`): nothing trains them, they're left out of every level but hero survival, and their price is always held (200 matter, 50 energy, 3 supply, 30 s). They start as a bullfrog that fights up close and has Frenzy, an axolotl that shoots at ground and air, and a salamander whose flame splashes; a hero's abilities are its own from the start. Once the third part is won, level 5's card and map are followed by the pick: the three as they're drawn, by name. Picking one copies it into the army's hero socket: body, attacks, abilities and price, with the army's own name, wires and socket. The copy's price is the player's to change, it's trained at the barracks, and its abilities wait on the HERO ABILITY research that level 11 opens. The three stay as designed, and level 11 plays them again. Emptying the army's hero socket on the team's screen brings the pick back before the next level.

**Who's across the field.** Levels 3, 5 and 8 are against the locals' copy of the campaign team as far as it's open (level 8's cut to fliers and towers). Levels 10 and 12 are against the teams legion and titans from `data/teams`. The bot plays all of them but level 5, which is the script that rushes. (Till 2026-12-26 they were played by older, weaker bots, one better than the last. There's one bot now, so what makes a match easier is the level's own `enemy_train_speed`: on levels 3 and 8 the enemy's units take twice as long to train. With the bot on both sides at full speed the player's side won 3 of 8 matches of level 3 and none of 8 of level 8; at half speed 8 of 8 of each, in 8 and 10½ minutes, and 8 of 8 of levels 10 and 12 at full speed. Claude's numbers, to be set properly when easier opponents are designed.) Level 1's monsters only stand guard. Every enemy is redrawn as its world's creatures, each unit keeping its size.

**How each was tried.** There are tests for all of this (`cargo test --release -p autorts-sim campaign`, `-p autorts-client campaign`, and `-p autorts-bot the_matches -- --ignored` for the matches, which take a minute).
- Matches: the bot playing the team someone reaching the level would have wins all six, in 5½ to 11½ minutes. That isn't how a person plays one: a person's units are run by the tactical layer alone, and the person presses the buttons. Level 1 is now tried that way too (the tactical layer, and a stand-in that has the hall make workers up to so many and then fighters): won in 2½ to 5½ minutes with the team as it starts, and in a minute and a half to two with the team Henry played it with. **The other five matches are still tried only with the bot playing the whole side**, which is the gap that hid level 1's fault (below).
- Towers: someone who buys a tower at the next of ten spots whenever there's the matter wins level 2 with 17 of 20 lives and level 9 with 7. With no towers both are lost. (That was before towers wound up and their shots flew: see "Where it stands".)
- Hero: tried over five seeds each. Heroes as they start out that only stand and fight fall about 205 seconds into part one's 215, 165 to 200 into part two's 210 (one seed of the five wins it), 205 to 245 into part three's 260 (one seed wins), and 200 to 250 into level 11's 290. Heroes built up to their sockets' 100 points (health and damage raised together, about a quarter more of each, which is one way to spend them and not the best) and standing just the same win part one every time, parts two and three in four seeds of five, and level 11 in three of five. So what's designed decides the early parts, and the later ones want the heroes moved as well. Level 11 is easier for them than it was (one seed of five before the defenses): a hero's own defenses add to what each level gives it. Nobody has played any of it by hand.
- Fliers: a squad sent at each gate in turn gets through with 5 of 6, as before the defenses.
- Lanes: someone who trains one of everything whenever the queue is empty wins levels 6 and R; someone who trains nothing loses.

**Claude's choices, to look over.**
- Before level 5 only the level's new unit has a screen opened for it; the others that play have a tab. Buildings and research are as they start out.
- Sockets are filled in as they open (they used to open empty, for the player to fill in on the team's screen).
- The list of levels is gone, and with it the way to play a level already won again.
- The plot is a placeholder, Claude's: a teleporter misfire at the final, a ride won from each world's champion, a rival who turns out to have caused it. It's `story` in the level file, a few lines a level.
- The map's look is a placeholder: stars as dots, flat discs, the first ground sprite of each world's set on its disc, a ring for the marker.
- The cards are the one place with sentences on a screen.
- Locked sockets show in the army-building screen by name, so what's coming is known.
- The heroes' levels are the level file's (so much damage and defense a level), not a research the player designs.
- A level heals the heroes; there's no health stat for research yet.
- One level for all the heroes and not one each, so a hero kept at the back isn't left behind.
- A hero that falls stays down until the fight's over.
- The three starting heroes and their sprites are placeholders, picked so the three differ: up close, ranged, splash.
- The army's copy keeps the army socket's name ("Army hero"), and its abilities are bought with the research where the heroes have theirs free.
- The first design had the hero's ability come with its third level in level 11. With abilities the heroes' own from the start, that's gone.
- In matches the tactical layer still runs the player's units; only the heroes and the fliers are by hand.
- The socket maximums and what each socket starts from are estimates. The tower's had to be 140, about a sunken colony's worth, for a tower worth building to fit.

**The defenses.** Melee, ranged, special, in percent; none above 40, none even. All Claude's numbers. First the champions, then the team as it starts and the monsters, by the same reckoning.

| Champion | What it's there to do | Melee | Ranged | Special |
|---|---|---|---|---|
| Toad | holds the line | 10 | 20 | 0 |
| Stag beetle | holds the line, in a shell | 30 | 30 | 0 |
| Triceratops | breaks the line | 40 | 20 | 0 |
| Megabeast | the biggest thing on the field | 30 | 30 | 0 |
| Raptor | runs through fire to the shooters | 0 | 30 | 0 |
| Axolotl | shoots from behind the line | 0 | 0 | 20 |
| Ostrich | shoots from further back | 0 | 10 | 20 |
| Pterosaur | flies over the line (only fire reaches it) | 0 | 10 | 20 |
| Robot | the special gun that's meant to crack the line | 20 | 0 | 20 |

| The team as it starts | | Melee | Ranged | Special |
|---|---|---|---|---|
| Worker | gets raided | 10 | 0 | 0 |
| Fighter (toad) | fights up close | 10 | 20 | 0 |
| Second fighter (axolotl) | shoots | 0 | 0 | 20 |
| Third fighter (salamander) | throws a special attack from far off | 10 | 0 | 20 |
| Flier | shoots from the air | 0 | 10 | 20 |
| Last fighter (bullfrog) | the big one up close | 30 | 20 | 0 |
| Army hero, first hero | fight up close | 20 | 20 | 0 |
| Second hero | shoots | 0 | 10 | 20 |
| Third hero | splashes a special attack | 10 | 0 | 20 |

| Monster | | Melee | Ranged | Special |
|---|---|---|---|---|
| Grub | comes up close, in numbers | 10 | 10 | 0 |
| Runner | gets through fire | 0 | 20 | 0 |
| Spitter | shoots | 0 | 0 | 20 |
| Wasp | shoots from the air | 0 | 10 | 20 |
| Brute | the big one up close | 20 | 20 | 0 |
| Boss | the biggest | 30 | 30 | 0 |

What giving the team and the monsters theirs changed, and what was set again by the same stand-ins as before:
- **Sockets.** A defense is worth points, and two sockets had none to spare. The flier was at its minimum price and nearly at its maximum, so with a defense it went from 90 matter to 114: its socket is 50 points now (45) and it costs 95. The heroes' sockets are 100 (90), so a hero has about as much left to build up with as it had.
- **Hero survival** moved most. A hero's defenses add to the eight points every level gives it, so a first hero that only stood there began to win part one. The experience for a level is 50, 55 and 45 in the three parts (36, 41 and 43); level 11's is left at 106.
- **Tower defense.** Level 2 as it was: 17 lives where there were 18. Level 9 was won with 4 lives where there were 7, so it starts with 700 matter (600), which gives 7.
- **The last level.** With the team defended as well as the champions, its income is 34 again, by its rule (the least, in steps of 4, at which someone who trains everything takes the projector).
- **The first match**, as a person plays it: as it was with Henry's team (a minute and a half to two, nothing lost); with the team as it starts, 2½ minutes making fighters from the first, and 5½ making seven workers first (4 before).
- **The monsters' costs**, by their rule: the brute 90 (85), the boss 510 (460); the rest as they were.
- **The opening** can't be lost, and for the stand-in that trains the cheapest first it ends with the projector at a third of its health where it had five sixths. That came with the champions' defenses.
- **A campaign already saved** takes the outline's units in every socket not yet filled in, so the defenses reach the levels still to come. What the player has made is left alone (Henry's worker and fighter are his).

So blows are for shooters, fire is for robots and fliers, and special attacks are for the line and the beasts. Tried with groups of about the same cost sent at each other, with the defenses and with all at 0:
- Blows against shooters holds, and more so: 7 raptors against 9 axolotls leave 6 raptors (4 before), 14 toads against 10 axolotls leave 12 (10 before).
- Fire against robots is new: 10 axolotls against 5 robots leave 5 axolotls, where before the robots won with 3 left.
- **Special attacks against the line doesn't hold, and didn't before.** 5 robots against 4 stag beetles kill none of them, with the defenses or without; 6 robots against 3 triceratops leave 2 (3 before). The line has nothing against a special attack, but the robot is weak for its 140 matter (110 health, 16 damage every second and a half). No defense mends that: it wants the robot itself changed, which wasn't asked.
- The last level is against the same nine, so it got harder: the stand-in that took the projector at an income of 34 loses at 34 now and wins from 38. Its income is 38 (Claude's retuning, by the same stand-in it was set with).

**What building it turned up.** Three kinds of thing, kept apart.

*Rules of the game, changed after Henry said how:*
- **What's handed over free has its price held.** A socket's maximum counts what a unit is worth against its price: points fall as matter, energy, supply or build time go up. The hero's level and the fliers' hand the unit over free, so a hero priced at 2000 matter could be as strong as its stats went and still fit. Now a level names the sockets whose price it holds (`fixed_price` in the level file; a socket's `fixed_price` in the team). While it's held the price stays what the team's outline gives it, and the army-building screen shows it LOCKED and says PRICE LOCKED. A stat that would raise the minimum cost past the held one stops there too. Level 7 holds the flier's (90 matter, 2 supply, 20 s) until it's won. The three heroes are never paid for, so theirs (200 matter, 50 energy, 3 supply, 30 s) is held for good, and a unit so held needs nothing in the team to make it. The 50 energy is there because an ability's worth sets the least energy its unit may cost: with none in the held price a hero could have no ability. Supply and build time are held with the cost, which is Claude's reading of "cost": each buys points and neither is paid in those levels. The flier got the same lock in place of the squad budget first offered: with a budget the cheapest flier is always the best buy, and supply and build time stayed free.
- **A building can't be ordered without the money.** The cost is promised when a building is placed and shows as spent from then; it's taken when the worker puts it down. The card and every bot asked `check_build` before ordering, so nobody playing could order what they couldn't pay for. But `order_build` itself didn't look, and a caller that skipped the question (a test's stand-in player did) sent a worker to wait 30 seconds and give up. Now `order_build` refuses. The five bot matches play out tick for tick as before.

*A rule of the game, left as it is and worked round:*
- **A unit gives up on a winding path.** A unit whose straight-line distance to where it's going doesn't shrink for four seconds counts as arrived. Runners stopped at the trench's first bend, so the script sends them corner by corner. The rule itself is untouched.

*Claude's own mistakes in the campaign, fixed in the campaign:*
- **Redrawn enemies changed size.** A unit's sprite is also its body: how wide its circle is and how its attack is timed. The first redrawing of an enemy team as a world's creatures handed sprites out by sturdiness, frailest to the smallest, so a marine-sized unit with a lot of health became a beast three tiles wide and couldn't get through the gaps to the player's base. Now each unit takes one of the world's sprites of the size it already has.
- **Fliers in a hero level.** The second hero level had wasps in its waves and the starting hero hits only the ground, so it couldn't end. They're out.
- **The tower's socket was too small.** At a maximum of 30 the pricing raised the starting tower to 771 matter to fit. It's 140 now, about a sunken colony's worth.
- **AUTOMATE with nobody to hand over to.** Where a script sends the enemy in, the player's side has no bot, and the button marked a building AUTO and did nothing. It's hidden there.

*What Henry's first playtest turned up (2026-12-19), and what was done:*
- **Workers walked to the patches beside the nest.** "it even sends my workers to the enemy matter sites. that at least is a plain bug." His worker gathers standing, one to a patch, and home has seven patches: the eighth took the nearest patch with room, which was across the map, and so did all of them once the patches at home ran dry. It's a rule of the game, not of the campaign, and it was in ordinary matches too (one of the thirteen pinned old-bot matches played differently once it was mended). Now a worker takes a patch only on its own side of the map, or within ten tiles of a finished building of its side's; with nothing left there it waits at home. What "its own side" means is Claude's: see design.md, "A worker keeps to its own side of the map".
- **The army stayed at home.** "it can easily win and yet is doing nothing". Played again with his saved team, five of his fighters (25 damage three times a second) stood at the hall for ten minutes across the map from six grubs and two spitters, and went only when the last guard had followed a scout home and died there. Three things, all to do with the nest not being a match's other side:
  - The tactical layer takes an enemy it can't see to have made as much army as its own side has. A nest makes nothing. Now, against a side with nothing that trains a fighter, what's been seen of it is all there is.
  - It weighs a fight by what each side loses, at what the units cost, and a monster's cost was its bounty: 6 to 25 matter. His 550 matter of fighters was reckoned to face 270 matter of monsters, some thirty of them, and killing a 6-matter grub for a scratch on a 110-matter fighter read as a bad trade. Now a monster costs what a unit of the team's with its points would (grub and runner 20, spitter 50, wasp 60, brute 85, boss 460; Claude's numbers), and what killing one pays is written apart, unchanged, so the tower and hero levels play as they did.
  - With no army of the enemy's known, it waited for an army of its own worth about twenty-five marines before going at all, more than the hall's ten supply holds. Now, against such a side, it goes once a scout has seen something of it and none of its army is known to be left.
  - Claude's mistake under all three: the matches were tried with bot v4 playing the whole side, and bot v4 won this level. Nobody had tried it with the tactical layer alone and someone pressing buttons, which is the only way a person plays it.
- **"the AI keeps losing my workers".** Two things. The first is the scout, and it's the tactical layer's in any match, not this level's: bot v4's layer keeps one scout out all match, a worker until there are six fighters, and when one is lost or comes home hurt the next goes within twenty seconds, with no end to it. Against anything that catches every scout that's a worker a minute or so: six in ten minutes when his team was played again (his worker moves at 1.4, the grubs at 3). The count it keeps of scouts lost missed all six, since each had been called home hurt before it died. Not changed: Henry, "this is probably something to integrate into the next round of AI improvements". In this level it now costs one worker at most, because the army goes after the first look. The second is the level's: the guards have no post to go back to, so they follow a scout all the way home and fight whatever is there. Henry: "Leave them".
- **Every unit had all three defenses at 0.** Asked "do all the units of all 0s defense?": yes, the opening's champions, the team as it starts and the monsters alike, so the three kinds of damage differed in name only. The champions have defenses now, and so do the team as it starts and the monsters (below).

*Still open:*
- **A locked socket still counts.** What a socket starts with is held to its maximum even while it's locked, as with any empty socket. With one hero this stopped it growing at about twice its starting worth (HERO TRAINING IS AT ITS SOCKET'S MAXIMUM, while hero training was two levels from opening). The three heroes aren't what hero training improves, so they reach their full 90 points; the rule is the same, and could bite elsewhere.
- **How much the design should decide.** The starting heroes use 31, 43 and 48 of their 90 points. As set, built-up heroes win the first two parts without being touched. Whether that's right, or every part should need the heroes moved, hasn't been decided.
- **A hero is never paid for.** In the army a strong hero costs more; in hero survival nothing weighs a hero but its socket's 90 points.
- **The robot.** Whether to make it strong enough that special attacks beat the line at the same cost (above).
- **The scout.** What the tactical layer should do when its scouts keep dying (above): for the next round of work on the bot.
- **Ten supply in the first match.** The hall gives 10 and nothing else gives any until the depot opens at level 3. With the worker as it starts that's four workers and six fighters; with Henry's worker at a supply and a half, four workers and four fighters.
- **Matches tried as a person plays them.** Levels 3, 5, 8, 10 and 12 want the same stand-in level 1 has now, one that also places buildings.

**Not built.**
- The story proper: what there is is a placeholder (above). The teleport is a line on a card and an arc on the map.
- A world's sprites unlocking for the player's designs when it's won.
- Each world's own terrain look.
- A score for the fliers' level; mazing in tower defense.
- Health as something research can add.
- Replays of levels, and playing a level already won again.
- Starting the campaign over from inside the game (deleting its `campaign` folder does it).

## Claude's proposals, not yet decided

- **The hero.** Experience when an enemy dies within a few tiles of the hero (shared as in Warcraft III, so nothing has to track the killing blow). Each level a free level of a research on the hero alone: research already has levels and adds damage, defenses, attack speed, range, speed, sight or mana; health would be added. Abilities unlocked at set levels (say 3 and 6) by the research that unlocks abilities, used by hand. On screen, a level and an experience bar in the unit's bar. No items, inventory, attributes or skill choices: levels go up by themselves. With Henry's "it's an upgradable unit", the same research can be what the unit is improved by in the other levels, bought there and earned by experience in hero survival.
- **What the genres need.** All three need waves, so a wave spawner comes first. Tower defense: towers are buildings that shoot, as now; new are enemies that walk to an exit instead of fighting, and lives (whether a player may maze, and never wall the way shut, is for later). The fliers-only level: a small squad steered by hand against waves, with a score.
- **How the pieces join up.** Each genre level is where one piece of the team is designed (the tower in tower defense, the flier in the fliers' level, the hero in hero survival), and the traditional levels after it play with everything so far.

## Open

- More genres, if wanted (a base held until a timer runs out, say).
