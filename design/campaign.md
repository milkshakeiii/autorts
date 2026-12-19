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
| 3 | | First local match | Traditional, small | Production building |
| 4 | World 2: dinosaurs | Last one standing | Hero survival | The hero (an upgradable unit after this) |
| 5 | | The rusher | Traditional, against an early rush | Research (the hero's upgrades, bought) |
| 6 | | Lanes | Lane autobattle: the opening's format, with the player's own units | Second fighter |
| 7 | World 3: beetles | Skyrace | Fliers-only arcade | The flier |
| 8 | | Ground and air | Traditional, against fliers | Air production, anti-air research |
| 9 | | Siege | Tower defense, harder (mazing, maybe) | A second tower, or tower upgrades |
| 10 | World 4: robots | Two bases | Traditional, with expanding | Tech building |
| 11 | | Waves | Hero survival, harder | Hero abilities |
| 12 | | The rival | Traditional: a full team against a rival's | Last fighter socket |
| R | Grand Arena | The final, again | The opening's autobattle, with the player's own team | - |

- The prologue shows a team the player can't have, and the last level plays its format again with the one they built.
- Genre and traditional levels alternate, so each new piece is tried alone and then in a match.
- The team ends at about 12 sockets, a little under the bigger socket templates.
- It needs many new maps; the terrain looks there are (own, moon, prehistoric, plain) could each give a world its look.

## Claude's proposals, not yet decided

- **The hero.** Experience when an enemy dies within a few tiles of the hero (shared as in Warcraft III, so nothing has to track the killing blow). Each level a free level of a research on the hero alone: research already has levels and adds damage, defenses, attack speed, range, speed, sight or mana; health would be added. Abilities unlocked at set levels (say 3 and 6) by the research that unlocks abilities, used by hand. On screen, a level and an experience bar in the unit's bar. No items, inventory, attributes or skill choices: levels go up by themselves. With Henry's "it's an upgradable unit", the same research can be what the unit is improved by in the other levels, bought there and earned by experience in hero survival.
- **What the genres need.** All three need waves, so a wave spawner comes first. Tower defense: towers are buildings that shoot, as now; new are enemies that walk to an exit instead of fighting, and lives (whether a player may maze, and never wall the way shut, is for later). The fliers-only level: a small squad steered by hand against waves, with a score.
- **How the pieces join up.** Each genre level is where one piece of the team is designed (the tower in tower defense, the flier in the fliers' level, the hero in hero survival), and the traditional levels after it play with everything so far.

## Open

- More genres, if wanted (a base held until a timer runs out, say).
