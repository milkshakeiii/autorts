# The mode where you only play cards

No name yet; "holo mode" is only what this file is called. Henry's words first, then what isn't decided. Started 2026-12-26. Nothing is built.

## Henry's words

2026-12-26:

> This mode starts with a deck of cards. You don't control the units OR the buildings, the strong, general AI does that. Instead, in this mode you draw cards from your deck and influence the game that way. Periodically, the game pauses and players get the opportunity to play cards. The cards take effect after the game resumes. We will need to design the cards ourselves- mostly me, with maybe some suggestions from you.
>
> The game starts paused with nothing on the field. Cards are like: place a building one-time, add a building to a worker type for the ai to build, add a unit to a building type for the ai to train, research a research directly, add a research to a buidling for the AI to build, perform a one-type battlefield spell, send a special team on a worker raid, perhaps add or remove a terrain blocker, gain a one-time resource boost, perhaps gain holo points or draw cards, and so forth. for now the creature cards we already have will be used. there can be one-time spawns and add-to-building-types.
>
> For this game mode, buildings will have an additional attribute: holo points provided. holo points are what you spend to play cards. you start with some holo points.
>
> i believe there should be both periodic pauses to play cards, and also each player should get to call say 3 pauses per game (idea for another card: increase the number of pauses you get, or spend a pause for holo points). both players can play cards when a pause is called.
>
> i believe we will also want a new map shaped somewhat similarly to the dota map because I think the lanes shape will work well for this mode, but that's for later.

The same day, answering Claude's list of what was missing (who plays the enemy's cards; not being stuck at the start; when you've lost; the deck and the hand; what a called pause gives; what each player sees; which buildings a creature can go in; what's paid in matter and energy):

> 1. in theory this is a PvP mode, but we can have automatic opponents that play like players, and even dummy opponents who just play a preset sequence of cards.
> 2. i'd allow mulligans. we can also seed hands but start with mulligans. I'm thinking MTG-type decks
> 3. yes
> 4. 60 cards, maximum 4 copies of a card, 7 card opening hands, go with MTG numbers to start with?
> 5. that sounds right to start with
> 6. yes, simultaneous turns revealed at the end
> 7. this is the wrong way of thinking about it. you have building cards and creature cards. there should be something like the depth rule from the free builder so that a fancy creature attached to a low tier building is very expensive. maybe buildings themselves can be separated by dependency groups where something needs 2 town hall levels and a research building, or 3 turn hall levels and a production building or something, but Den Lair and Sanctum are not any fixed part of this mode
> 8. yes holo points are only for cards, and matter and energy are only for the RTS

Then, told that four copies of a Hall leave most first hands without one, and asked what a town hall level should be:

> Well I think the assumption to remove here is that the town hall has to be the first building you build. You just need some way of having workers drop off resources. We could have any building built on an on-map town hall spot gain the ability to train a basic worker and be a resource dropoff. Then the only thing you need is to have a good number of buildings, which seems logical. We could even have it so you can spend an add-a-building card to build a building as a special rule on a town hall spot only. Then town halls can have upgrade cards and just be one of the buildings in your base. Or is that all too confusing? We could also go down to 50 cards or something since people won't have to have a bunch of basic lands in the deck.

And of the size: "40 maybe so that it's a multiple of 4."

Of where supply comes from:

> well supply just comes from... the buildings that provide supply. we haven't designed the building cards yet. it is likely we will default to designing depos. the base-spot can add supply that makes sense. other than that it's just any building that we decide provides supply

And taking back the first message's "for now the creature cards we already have will be used":

> Actually I'm reconsidering my choice above to reuse all the existing draft creatures. Those should stay for that mode but I think we should start from scratch for this mode. We may want to tie creatures more tightly to the buildings that build them.

Shown three ways to tie them (by set, by the one building, or on the building's own card):

> By set a bit like magic's colors yes. Maybe holoplayers are robots are mixins? But we can deifnitely also just draw more buildings.

Shown the two as different kinds of mixin, the Holoplayers as one-time spawns and cards about the card game, the robots as creatures for any building:

> yes I like that idea for what the holoplayers do a lot

Shown a first idea of the three sets, with the beetles as the many and cheap:

> I don't think beetles are really about swarms, in fact they're a bit top-heavy with the megabeast and giraffe beetle

Shown the split by size (small amphibians, armored far-shooting beetles, attacking dinosaurs):

> that sounds better yes. of course transform-to-flying-form is the other main beetle thing. we should sort the special abilities out to see who gets what, exclusive and non-exclusive. if we come up with one or two abilities we want to add as wlel that's okay

Shown Claude's draft of who has which ability, with a charge for the dinosaurs and a poison pool where an amphibian dies as the new ones:

> charge is a good addition, it can feel cheap when your melee unit is kited and there's just nothing it can do. poison pool on death I don't really like, I would swap that out for poison skin that damages attackers.
>
> dig in would need new animations for the megabeast and... that's it? I do like being able to reuse our tank AI.
>
> adding AI for flying forms seems valuable. if we could even make it work generally on creatures with multiple forms that would be ideal

2026-12-27, shown a first job for each of the beetles' buildings:

> let's formalize the role distinctions and think about whether we can use things from one set as prerequesites for other sets.

Shown five roles, with research held only by research buildings:

> I think we want to leave it open that we might put research on town halls and productions

Asked whether prerequisites should take any set's buildings, with each set's deepest building also needing one of its own: "Yes, use that".

2027-01-01, asked whether to go with Claude's six beetle creatures and its two rules (a spare creature card brings a few at once; a big creature in a low building costs a little more, and not double): "Use them".

The same day, asked whether to go with Claude's six dinosaurs as the working draft, told that they beat the beetles 28 to 11 and that Claude would keep the two quick ones quick till the amphibians are there: "Use them".

And asked whether to go with Claude's six amphibians as the working draft, told that they come out about even with both other sets, where the plan was to beat the dinosaurs and lose to the beetles, and that the beetles look the weakest: "Use them".

## Decided

**The match**

- The AI runs everything on the field, for both sides. A player only plays cards.
- It's for two players, one against the other. There can also be opponents that play as a player would, and dummies that play a set list of cards in order.
- The field starts empty, and the game starts paused.
- You've lost when you have no buildings, counted from your first building on.
- A map with lanes comes later.

**Pauses**

- The game pauses every so often, and each player can call a few pauses more (say three). Both can play cards in any pause.
- Both choose at once and in secret. Everything shows when the game goes on, and takes effect then.
- A called pause brings no cards and no holo points, to start with: it's for spending what you've saved.

**Decks**

- Magic's numbers, to start with, but for the size: 40 cards, ten sets of four (it was 60 until no deck needed basic lands), at most four copies of a card, a first hand of seven, and mulligans. Hands can be seeded later if mulligans aren't enough.
  - *Claude's reading of the rest of "MTG numbers":* you build a deck and keep it, a mulligan is seven new cards with one put back for each taken, you draw one card at each regular pause, and you hold seven at most.
- Henry designs the cards.
- **This mode has creatures of its own, designed from scratch.** The card draft keeps its creatures, and nothing of theirs (stats, palettes, rarities) carries over. *Claude's reading:* the sprites can still be used; it's the cards that are new.
- A creature card is a one-time spawn or something added to a building.

**What things cost**

- Holo points are only for cards. Matter and energy are only for the match on the field.
- You start with some holo points, and **buildings pay them at every regular pause** (2026-12-26). What you don't spend is kept. Each kind of building pays once, however many of it there are: the bot puts up four or five Halls and seven Dens by minute six (in the matches counted for [cards.md](cards.md)), and if each one paid, whoever was ahead on the field would soon be far ahead in cards too.

**Bases**

- **Any building on a base spot is a base**: it trains the basic worker, workers drop matter and energy off at it, and it gives some supply for being there. (Base spots are the maps' starts and expansions; Henry calls them town hall spots.) So no particular building has to come first.
- **A card that adds a building to a worker can be spent instead to put that building on a base spot**, and only there. So either kind of building card starts a base.
- A town hall is one building among the others, and gets its levels from upgrade cards.
- **Supply comes from the buildings designed to give it**, besides what a base spot adds. There'll likely be a Depot card. No worker knows how to build one without it.

**Buildings and creatures**

- Buildings are cards and creatures are cards. The Den, Lair and Sanctum of the card draft are no fixed part of this mode.
- **Creatures go by set, a bit like Magic's colors**: one goes in any building of its own set. A deck plays a set or two, and mixing them makes its draws less sure. The beetles, amphibians and dinosaurs are full sets.
- **What the full sets are about** (Henry: "that sounds better yes"): beetles are slow, armored and shoot far, win by holding ground and pushing out from it, and turn into flying forms, "the other main beetle thing". Amphibians are many and small, kept alive by healing. Dinosaurs have a creature of every size, and win by attacking early and not stopping.
- **The Holoplayers are a mixin about the card game itself**: holo points, draws, pauses. Their creatures come only as one-time spawns, being projections, so nothing trains them.
- **The robots are a mixin that goes in any building**, whatever its set, as Magic's artifacts go in any deck. (*Claude's reading:* Henry's yes named only the Holoplayers.) *Suggested:* a little dearer or plainer than a set's own creatures, or every deck would run them.
- **A creature in a building that falls short of its depth costs a little more** (2027-01-01): for each step short, 1 holo point more for the card, and a tenth more matter and energy for the creature. (Henry's first word was "very expensive", like the free builder's depth rule, said when a creature could go in any building. In matches, double the matter made the card a trap: "A big creature in a Warren", below.)
- **Any creature card can be spent instead for a few of the creature at once**, by a base of yours (2027-01-01), so that a second copy has a use. How many is on the card.
- **The beetles' six creatures, the dinosaurs' six and the amphibians' six** (2027-01-01) are the working draft: "Their creatures", under each set below. So all three full sets have one.
- **A building asks for roles, not for buildings by name** (2026-12-27; it was Henry's "maybe", as groups): so many town hall levels, a production building, a research building. "Roles", below, has them.
- **What's asked for can come from any set, and each set's deepest building asks for one thing of its own set besides** (2026-12-27). So two sets in a deck help each other, and a deck of one set is about as quick to its best building.
- Research may go on town halls and production buildings, and not only on research buildings (2026-12-27).

## What the numbers say

**Being stuck** (worked out: a building that can go first, in a hand of seven):

| Such buildings in the deck | Of 60: first hand, with one mulligan | Of 50 | Of 40 |
|---|---|---|---|
| 4 | 40%, 64% | | |
| 8 | 65%, 88% | 73%, 93% | 82%, 97% |
| 12 | 81%, 96% | 87%, 98% | 94%, 99.6% |
| 16 | 90%, 99% | 95%, 99.7% | 98%, 100% |

Only buildings that ask for nothing first count, so a deck of 40 wants about 12 of those: three kinds, four of each, of its ten.

**How much of a deck is seen.** Two of the bot with drafted decks take 13 minutes on average. With a pause a minute that's seven cards and about 13 more: half the deck. A card with one copy then turns up in half of matches, one with four in 95%. The longest of those matches took 26 minutes, which is 33 cards, so a deck of 40 lasts unless cards draw more.

**A chain of named cards is slow to come together.** The chance of having drawn at least one of each, four copies apiece in a deck of 40, one card a pause and no mulligan:

| Different cards needed | First hand | By the 5th pause | 10th | 13th |
|---|---|---|---|---|
| 1 | 55% | 78% | 90% | 95% |
| 2 | 29% | 59% | 81% | 90% |
| 3 | 13% | 44% | 73% | 85% |
| 4 | 6% | 33% | 65% | 80% |
| 5 | 2% | 23% | 58% | 75% |

Asking for a role and not a name helps only where a deck has more than one building of it: "Roles" and "One set's buildings as what another's ask for", below.

**Bases don't get cheaper by the rule.** In the card draft a Hall costs 96 matter and a Den 100. Every building there is, at most 4×3, fits on a base spot.

**What's drawn, by set:**

| Set | Creatures | Buildings, besides towers |
|---|---|---|
| Beetles | beetle, stag beetle (both with a flying form), giraffe beetle, megabeast | 7 |
| Amphibians | toad, axolotl, tree frog, bullfrog, salamander, caecilian | 7 |
| Dinosaurs | ostrich, raptor, pterosaur, triceratops, sauropod, kentrosaurus | 7 |
| Robots | small, middle (the transformer: a robot, a buggy and a flier) and large | 3 |
| Holoplayers | cube worker, guard, mage, skirmisher, rider | 3 |

Counting every form as a creature, the beetles have six and the robots five.

The three full sets by the size each creature is drawn at, in tiles across, without the beetles' flying forms:

| Set | 1 | 2 | 3 | 4 |
|---|---|---|---|---|
| Beetles | beetle | stag beetle | giraffe beetle, megabeast | |
| Amphibians | toad, axolotl, tree frog | bullfrog, salamander, caecilian | | |
| Dinosaurs | ostrich | raptor, kentrosaurus | triceratops, pterosaur | sauropod |

All four beetles have something solid to throw: a stone, a horn, a crossbow bolt, a crystal. And theirs is the one set with two towers drawn.

**The depth rule as it is isn't steep.** The 17 Wild rares cost 241 on average, made for the third building deep. What the same creatures would have to cost to be worth the same points in a first building, and in a second:

| Rule | First building | Second |
|---|---|---|
| Free builder's (15% a building off the points) | ×1.26 | ×1.12 |
| The card draft's (15% off the points, and off the least cost) | ×1.69 | ×1.28 |
| The card draft's at 40% | ×2.8 | ×1.6 |
| The card draft's at 100% | ×4.8 | ×1.9 |

## Not decided

*Claude's list*, with Claude's suggestions. None of it is agreed.

1. **Which set has which ability.** Claude's draft is "Who has which ability", below.
2. **The first workers.** A match starts with 50 matter and four workers; a worker costs 60. From an empty field the first base couldn't train one.
   *Suggested:* start with more matter, about 300, enough for four workers and what's left over now.
   **The first holo points:** *suggested*, 7 ("Their numbers", below).
3. **What the rest of a base does.** Whether a creature building on a base spot trains its creatures and workers in turn, or has a place for the worker besides its own.
4. *(Decided 2027-01-01: how steep the depth rule is. "Buildings and creatures", above.)*
5. **Whether an upgraded town hall pays more holo points.** *Suggested:* 1 more a level.
6. **How often the game pauses**, and how long a player has. The numbers so far take it to be once a minute.
7. **Aiming:** whether a spell can go into the fog, and where a one-time building can stand.
8. **What the opponents do.** The dummy needs only a list of cards. The one that plays as a player would needs a sense of what a card is worth now, and a reason to call a pause.

## Who has which ability

*Claude's draft*, with Henry's changes; he hasn't objected to the rest. It's every ability and on-hit effect in the game, and two that aren't in it.

**Only theirs:**

| Set | Abilities | Why |
|---|---|---|
| Beetles | Flying form (the transformer among the robots is the one other with it); dig in (a form that can't move, and shoots farther); attacks that hit an area | Hold, outrange, then fly over the wall |
| Amphibians | Heal; poison, on hits and as a cloud; swallow (a share of the target's whole health); **poison skin** *(new)* | Stay alive, and bring down what's far bigger |
| Dinosaurs | Frenzy (faster for a while, for some health); lifelink; **charge** *(new)* | Get there first and keep going |
| Robots | Shield on an ally; mana drain over an area | Support that any army can use |
| Holoplayers | Invisibility; blink; a life that runs out | Projections: here, then gone |

**Shared:**

| Ability | Who |
|---|---|
| Detection | Everyone, so that no deck is without an answer to invisibility |
| A spell hit on one target | Everyone |
| Slow, on hits and as a cloud | Amphibians, Holoplayers |
| Stun | Beetles, robots |
| Weaken, on hits | Beetles, dinosaurs |
| Stronger hits that cost mana or health | Beetles, robots |
| Mana burn | Robots, Holoplayers |
| Climbing cliffs | Amphibians, dinosaurs (beetles fly over them) |
| Buffs, on itself, an ally, an area or as an aura | Everyone, each its own: beetles defenses, amphibians health regained, dinosaurs damage and speed, robots attack speed, Holoplayers range |

**The two new ones:**

- **Charge** (dinosaurs): Henry's reason is that a melee unit being kited has nothing it can do. So, *as Claude would have it now*: with its target a few tiles off, it rushes at it several times as fast as it walks, and that first hit does more. Then it waits before the next. (Claude's first version came after a run-up and pushed the target back, which would have helped whoever was kiting.)
- **Poison skin** (amphibians): what attacks it is poisoned. *Claude's reading:* what attacks it up close, since a shot never touches the skin. It takes the place of a poison pool where it dies, which Henry didn't like.

**Who does what among the beetles** (*Claude's reading* of "for the megabeast and... that's it?"): the beetle and the stag beetle fly, the giraffe beetle shoots far as it is, and the Megabeast digs in.

Digging in needs no new rule: it's how the test faction's Siege Tank works, a change into a form with no speed. The bot already digs in and packs up by itself. **It's drawn** (on main since 2026-12-27): digging down, standing dug in, shooting and climbing out. Its crystal flies 0.9 seconds before it hits, where a dug-in unit's hit used to land at once, so digging in is worth a little less than it was: six dug-in test tanks beat 51 small attackers now and 62 before, three beat 15 and 18, and about as many large ones as before.

**The bot uses every form now** (built 2026-12-27, on main), for any creature with more than one: [bots.md](bots.md), "Which form a unit takes". Digging in keeps the rule made for tanks, which did better in whole matches than the general one, so a Megabeast that digs in would go by it.

**How the three meet:** beetles' area attacks beat a crowd of amphibians; amphibians' poison, skin and swallow beat a few huge dinosaurs; dinosaurs' charge beats slow beetles before they've dug in. A guess until it's played. *2027-01-01, in matches of the bot:* dinosaurs do beat beetles, two to one. The other two come out about even ("The amphibians", below).

## What a building card has to say

*Claude's draft*, of what the rules so far ask of one:

- its role and level, and what it asks for first ("Roles", below);
- what it costs to play, in holo points, and what the AI pays to build it, in matter and energy;
- the holo points it pays at each regular pause;
- the supply it gives, if any;
- how many units it trains at once, if any, and how tough it is.

## Roles

*Claude's draft*, 2026-12-27, with Henry's change that **research may go on town halls and production buildings too**; he hasn't objected to the rest. So a role isn't what a building is allowed to do. It's what the building counts as when something asks for it. Every building has exactly one, printed on its card, and nothing added to it later changes it:

| Role | What it's mainly for | What it counts for when something asks for it |
|---|---|---|
| Town hall | Paying the most holo points. The only role with levels, from upgrade cards | its level |
| Production | Training creatures. The only role creature cards go on | 1 |
| Research | Research, with nothing else to hold up | 1 |
| Tower | Shooting | can't be asked for |
| Support | None of the above: its supply, holo points or sight | can't be asked for |

- Holo points, supply, sight, toughness, cost and research aren't roles. Any building can have them.
- **A Warren with a research on it is still a production building**, and doesn't count as research for a Beast Den.
- **Why have research buildings at all, then:** a building that's researching can't train anything until it's done (the game's rule now), so research on a Warren holds up its creatures, and on a Great Nest its workers. A research building holds up nothing, and it's what deeper buildings ask for.
- A research card would say which roles it can go on, as a creature card goes by its set.
- **Being a base isn't a role either**: any building on a base spot is one.
- **Each kind of building counts once**, however many of it stand, as each kind pays holo points once. (So a second Great Nest isn't a second level, which Claude had suggested before. The bot puts up four or five Halls by minute six, and whatever asked for levels would soon have them for nothing.)
- **A building's depth is how much it asks for, added up**: 0 for one that asks for nothing, 3 for one that asks for two town hall levels and a research building. That's the number the depth rule prices creatures by.

Every building drawn, by role:

| Role | Beetles | Amphibians | Dinosaurs | Robots | Holoplayers |
|---|---|---|---|---|---|
| Town hall | Great Nest | Lotus Hall | Sun Gate | Assembly Bay | Player Hub |
| Production | Warren, Beast Den | Nursery, Reedguard, Drum Lodge | Ember Eye, Horn Guard, Titan Works | | |
| Research | Observatory, Roost | Marsh Alchemist | Fossil Archive | Relay Station | Phase Gate |
| Support | Supply Pod | Lily Pond | Clutch Vault | Fan House | Cube Cache |
| Tower | Spitter, Needle | Pearl Sling | Stone Gaze | | |

**Every town hall is drawn at three levels** (on main since 2026-12-27), the robots' Assembly Bay among them, so *Claude has moved it* here from production: robots go in any building, and need none of their own to train them.

The Roost is the one moved from what it was drawn for (training fliers): it comes with one research, flying. The three energy buildings (Extractor, Springwheel, Deepwell) are left out.

## One set's buildings as what another's ask for

Decided 2026-12-27 ("Yes, use that"). A building asks for roles, and each thing it asks for is either from any set or from its own, as a Magic card costs some mana of any color and some of its own.

The chance of having what a Beast Den needs, and the Den, when it asks for a town hall level and a research building. Four copies of each, a deck of 40, a card a pause, no mulligan:

| Rule | Deck | By the 5th pause | 10th |
|---|---|---|---|
| | One set | 54% | 80% |
| Only its own set counts | Two sets | 44% | 73% |
| Any set counts | Two sets | 71% | 89% |
| **Any town hall, a beetle research building** | Two sets | 56% | 81% |

(The deck of one set has a Great Nest, Observatory, Roost and Warren. The deck of two has both sets' town hall and research building; with a Roost and Warren as well, the last row is 68% and 88%.)

So with only its own set counting, two sets are two half decks that don't help each other. With any set counting, two sets are better than one at reaching either's best building. Asking for one thing of its own makes them about even.

So what a building asks for is from any set, but a set's deepest building asks for one thing of its own.

*What goes with it, as Claude suggested; Henry hasn't objected:*

- A creature still goes only in production of its own set, so a second set takes its own production building, whatever else it shares.
- The Holoplayers' and robots' buildings count as any set's. A deck of one set can get its second kind of town hall from the Player Hub or the Assembly Bay.
- Later, perhaps: a few cards that ask for two sets by name, as Magic's cards of two colors do.

## The beetles' buildings

Begun 2026-12-27: Henry chose to design the beetles' first. Everything here is *Claude's suggestion*, not agreed.

| Building | Tiles | Role | What it's for | Asks for first | Depth |
|---|---|---|---|---|---|
| Great Nest | 4×3 | Town hall | Pays the most holo points | nothing | 0 |
| Warren | 3×2 | Production | Small creatures, several at once | nothing | 0 |
| Supply Pod | 2×2 | Support | Supply | nothing | 0 |
| Observatory | 3×3 | Research | Research cards, and it sees the invisible | a town hall level, any set | 1 |
| Roost | 2×2 | Research | Comes with flying, for beetles and stag beetles | a production building, any set | 1 |
| Beast Den | 4×3 | Production | The giraffe beetle and Megabeast at their fair price | a town hall level, any set, and a beetle research building | 2 |
| Spitter, Needle | 2×2 | Tower | A card puts one up once, where the player says | nothing | 0 |

- Three besides the towers ask for nothing. They're twelve cards of a deck of 40, which is what "Being stuck" wants.
- The Roost was drawn for buildings that train only fliers, and no beetle only flies, so it needs another job.
- The Extractor is left out: workers can gather energy without one, as in the card draft.

### Their numbers

2026-12-27: Henry chose the numbers on the buildings as what comes next. *Claude's draft*, with Henry's change to what a base spot costs; he hasn't objected to the rest. All of it takes a pause to come once a minute, which isn't decided.

| Building | Its card, in holo points | Pays each pause | Matter, energy | Health, and time to build | Supply |
|---|---|---|---|---|---|
| Supply Pod | 2 | 1 | 35 | 500, 25 s | 8 |
| Warren | 3 | 1 | 150 | 800, 40 s | 8 |
| Great Nest | 4 | 2 | 25 | 1,500, 75 s | none of its own |
| Roost | 4 | 1 | 50 | 600, 30 s | |
| Observatory | 4 | 1 | 50, 20 | 800, 40 s | |
| Beast Den | 5 | 1 | 100, 25 | 1,200, 60 s | 8 |
| Spitter, Needle | 3 | nothing | nothing | not set | |

- **You start with 7 holo points**: a Great Nest and a Warren, or a Supply Pod, a Warren and a small creature.
- **A card's price goes by its role**, so that other sets' buildings can be priced the same way: 2 for support, 3 for production, research and towers, 4 for a town hall, and 1 more for each thing it asks for first.
- **Every kind of building pays 1 and a town hall 2.** Towers pay nothing, since a card puts one up at once. An upgraded town hall would pay 1 more a level.
- **The base spot gives 10 supply**, trains the worker and takes in what's gathered. By the rule that prices buildings, that's 72 of the 96 matter a Hall costs in the card draft. So a Supply Pod on a base spot would be a base for 35, a third of what one costs now.
- **Any building put on a base spot costs 75 matter more, a town hall too** (Henry, 2026-12-27). A town hall's own price is 75 less for it, 25, which is what its health alone comes to by the same rule. Claude's draft had it at 100, and nothing more on a base spot; Henry's reason is that a base shouldn't hang on when you draw your town halls. So the cheapest bases are a Great Nest for 100 and a Supply Pod for 110, and a Great Nest anywhere else is 25.
- **What a card puts down itself costs no matter and stands at once**: the first base has to, with no workers to build it. That's a tower, and any building card spent on a base spot, which *Claude takes* to be free of the 75 as well.
- The Warren trains two creatures at once, the Beast Den one.

**Tried in matches.** Two of the newest bot with these buildings (drafted beetles and Megabeasts standing in for the creatures, and all the cards there from the start), 16 sides each. (A Great Nest cost 100 wherever it stood. On a base spot it still does.)

| | First one up, in minutes | Would have paid for its card by |
|---|---|---|
| Great Nest | 0 | 2nd pause |
| Supply Pod | 1.2 | 3rd |
| Warren | 2.6 | 5th |
| Roost | 3.9 | 7th |
| Observatory | 4.0 | 7th or 8th |
| Beast Den | about 6 | 11th |

- *The Beast Den's matter is half what the card draft's deepest building costs* (200 and 50). At that price it came up at 7.4 minutes, of matches that take 13, and here its card has to be drawn first as well.
- *Two at once for 150 rather than one for 100:* 3 or 4 Warrens at minute eight where there were 8, so fewer buildings, each worth more to who's watching. It's also the better deal: against a side with the other kind it won 20 matches and lost 4 (4 weren't over at 16 minutes), and at 200 it still won 17 and lost 8. So the other sets' production has to be priced against this one, not against the card draft's Den.
- *Supply on the Warren*, for a side that hasn't drawn its Supply Pod (a fifth of them at the third pause, by the reckoning below). Without a Pod, a side had 593 matter of army at minute five with 8 supply a Warren and 466 with 4. With a Pod it's 999. So it's slowed and not stuck, and the Pod is still worth having.

**Reckoned, not played:** one side's cards over 13 pauses, 20,000 times, played by a simple rule, with the times above. The deck has 20 buildings (four each of Great Nest, Warren and Supply Pod, three Observatories, two Roosts, three Beast Dens) and 20 other cards at 2 to 7 points.

| Pause | First | 1st | 2nd | 3rd | 5th | 8th | 10th | 13th |
|---|---|---|---|---|---|---|---|---|
| Points that come in | 7 | 1.7 | 2.3 | 2.9 | 3.7 | 4.7 | 5.2 | 5.8 |
| Points left over | 0.6 | 0.9 | 1.1 | 1.1 | 1.3 | 1.8 | 2.5 | 4.4 |
| A creature, and somewhere to train it | 23% | 46% | 65% | 70% | 85% | 94% | 97% | 99% |
| Its Beast Den's card played | 0 | 0 | 0 | 4% | 26% | 47% | 59% | 74% |

- About 60 points come in over a match, for 17 cards: two in the first pause and then about one a pause, as one is drawn a pause.
- **Points stay tight all through.** With every card at about half to two thirds of these prices, what's in hand could nearly always be paid for from the fourth or fifth pause on, and 23 to 30 points were lying unspent at the end.
- With a Great Nest paying 1, there are 12 fewer points and two or three fewer cards played. Paying 3, points pile up from the eighth pause.
- **The Beast Den comes late for a set that's meant to be top-heavy.** With four each of the Observatory, Roost and Beast Den, half the decks have played it by the 6th pause and three quarters by the 10th. If it asked for a town hall level alone, half would have it by the 7th pause with the deck above, where now it's the 9th.

### Their creatures

2026-12-28, Henry: "Show me a draft". Claude's draft, and since 2027-01-01 ("Use them") the working one, with the two rules below. Six cards, and every picture they need is drawn. ([The six together](mockups/holo-beetle-creatures.png): what's on them, not how a card would look.)

| Creature | Its card, in holo points | Matter, energy | Supply | Health | Armor: melee, ranged, special | Damage | Reach, tiles | Speed | What's special |
|---|---|---|---|---|---|---|---|---|---|
| Slinger (the beetle) | 2 | 55 | 1 | 65 | 10, 30, 0 | 10 every 1.0 s | 5.5 | 2.6 | Hits air. Flies |
| Stag Beetle | 3 | 65 | 2 | 180 | 35, 35, 10 | 16 every 1.3 s | touch | 2.6 | What it hits loses 8 armor for 4 s, up to three times over. Flies |
| Lancer (the stag beetle, shooting its horn) | 3 | 120 | 2 | 110 | 20, 20, 10 | 13 every 1.6 s | 6.5 | 2.6 | Hits everything in a line. Flies |
| Lantern Beetle (the beetle, glowing) | 3 | 30, 65 | 2 | 80 | 10, 30, 20 | 4 every 1.2 s | 4 | 2.6 | Sees the invisible. Allies within 3 tiles have 20 more melee and ranged armor. Hits air. Flies |
| Giraffe Beetle | 4 | 180, 30 | 3 | 200 | 20, 20, 10 | 45 every 3.0 s | 9 | 2.3 | Hits air |
| Megabeast | 5 | 220, 70 | 4 | 600 | 40, 40, 0 | 45 every 2.0 s, around it | touch | 2.0 | Digs in: 75 every 3.0 s over an area, 10 tiles off, ground only, and it can't move |

- **A card costs 1 more than its creature's supply**, in holo points.
- **The first four are made for the Warren, and the last two for the Beast Den.**
- **What beats what**, for the same money on open ground: Lancers beat Slingers and Stags. Giraffes beat Lancers and Megabeasts. Stags beat Giraffes. Megabeasts beat Slingers, Stags and Lancers. A Slinger is about even with a Stag or a Giraffe; it's the cheap one, and it shoots at the air from the start.
- **Flying is the Roost's research** (150 matter and 50 energy here), for the four small ones, and free to go in and out of. In the air the shell is open: no melee or ranged armor, two thirds of the damage and a shorter reach, for speed 3.2 to 3.4 and whatever can't shoot up. So it's a choice and not a better version. Without the Roost a side did about as well (45 of 100, give or take 6, with a slightly stronger Megabeast), and with it the small ones spent about a third of their time in the air.
- **Two pairs share a picture** (Slinger and Lantern Beetle, Stag Beetle and Lancer), so each would want colors of its own.
- Left for other cards: the beetles' stun, their spell hit, and stronger hits that cost mana.

**A second copy needs a use.** Once Slingers are in the Warren, another Slinger card does nothing there. *Agreed:* any creature card can be spent instead for a few of it at once, as a building card can be spent on a base spot: 3 Slingers, 3 Stags, 2 Lancers, 2 Lantern Beetles, 2 Giraffes or 2 Megabeasts, by a base of yours. It's a little help and no more: 3 Slingers or 3 Stags given to one side at minute three, 2 Giraffes at five or 2 Megabeasts at eight left it at 59, 55, 50 and 53 of 100 (14 matches each, give or take 6).

**A big creature in a Warren.** The depth rule, as Claude had it, would have charged double the matter. In matches that made the card a trap: the AI went on buying Megabeasts, as the player can't tell it to stop, and lost 11 of 12 to the same side without the card.

| Megabeasts and Giraffes in the Warren, for | Against small creatures alone | Against the same with a Beast Den |
|---|---|---|
| their usual price | 63 | 64 |
| a fifth more | 63 | 44 |
| half more | 20 | 26 |
| double | 2 | 6 |

(What a side kept of both armies' worth when it was over or at 14 minutes, of 100; 50 is even. 12 matches each, give or take 2 to 11, with a Lancer that hit a little harder. With the one above, a fifth more came to 60 and 49.) *So, as agreed:* **for each step a building falls short of a creature's depth, the card costs 1 holo point more, and the creature a tenth more matter and energy.** A Megabeast in a Warren is then a card for 7 and a creature for 264 and 84. And it answers the late Beast Den: half the decks have a big creature by the 6th pause that way, where it's the 10th with only the Den to take them.

**Tried, for all of this:** the pairs above in even fights, and whole matches of the newest bot against itself with every card there from the start. It makes all six, but leans on the big two once there's a Beast Den: 55 to 70% of what it spends goes on Megabeasts, 15 to 20% on Giraffes and about 10% on Lancers. The whole set against small creatures alone kept 92 of 100 (give or take 3).

- *These matches are long.* Two beetle armies dug in against each other were still at it at 14 minutes in most of them, and often at 21, where the stand-ins took about 13. That's the beetles against themselves only; there's no other set to try them on yet. *2027-01-01:* it came mostly of having every card from the start. With the cards coming as they would ("The dinosaurs", below), 7 of 8 were over by 14 minutes, at 11 on average, and hardly a big creature was made.
- *Giraffes against Megabeasts came out the other way when it was tried again* (2027-01-01, with the test written afresh, as the first one was never put in the repository): the Giraffes kept 17 to 42 of 100, however far apart they started and however long digging in took. The other pairs came out as above. Which is right isn't known.
- *Prices aren't the points rule's everywhere.* It prices a slow, armored creature that has to touch what it hits far too low (36 matter for the Stag Beetle; the sturdier ones tried first, at the rule's price, beat nearly everything), and the Slinger a little high (64).
- The Lantern Beetle is hardly made once big creatures are to be had, and what it's worth against an invisible enemy wasn't tried.

## The dinosaurs

Begun 2027-01-01, as the set to try the beetles against. The six creatures, and where each is trained, are the working draft ("Use them", the same day). The rest of what's on the buildings is *Claude's draft*.

### Their buildings

| Building | Tiles | Role | Asks for first | Depth | Its card, in holo points | Pays each pause | Matter, energy | Health, and time to build | Supply |
|---|---|---|---|---|---|---|---|---|---|
| Sun Gate | 4×3 | Town hall | nothing | 0 | 4 | 2 | 25 | 1,500, 75 s | none of its own |
| Horn Guard | 3×2 | Production | nothing | 0 | 3 | 1 | 150 | 600, 30 s | 8 |
| Clutch Vault | 2×2 | Support | nothing | 0 | 2 | 1 | 35 | 500, 25 s | 8 |
| Ember Eye | 2×2 | Production | a production building, any set | 1 | 4 | 1 | 75, 20 | 600, 30 s | |
| Fossil Archive | 3×3 | Research | a town hall level, any set | 1 | 4 | 1 | 50, 20 | 800, 40 s | |
| Titan Works | 4×3 | Production | a town hall level, any set, and a dinosaur production building | 2 | 5 | 1 | 100, 25 | 1,200, 60 s | 8 |
| Stone Gaze | 2×2 | Tower | nothing | 0 | 3 | nothing | nothing | not set | |

- **The Titan Works asks only for what a deck plays anyway**, a town hall and somewhere to train, where the Beast Den wants a research building as well. It's the set that attacks early.
- The Horn Guard trains two at once, as the Warren does, and costs as much, and is up 10 seconds sooner with a quarter less health. The other two train one.
- The Ember Eye is for the Pterosaur, as it was drawn to be. A creature card can go in it too, or in the Titan Works, as in any building deep enough.

### Their creatures

Every picture is drawn. ([The six together](mockups/holo-dinosaur-creatures.png).) Each has one thing that's its own.

| Creature | Its card, in holo points | Made for | Matter, energy | Supply | Health | Armor: melee, ranged, special | Damage | Reach, tiles | Speed | What's special |
|---|---|---|---|---|---|---|---|---|---|---|
| Strider (the ostrich) | 2 | Horn Guard | 60 | 1 | 75 | 5, 20, 20 | 10 every 1.0 s | 5 | 3.8 | Frenzy: for 8 health, attacks 40% and moves 30% faster for 6 s. Hits air. Climbs |
| Raptor | 3 | Horn Guard | 75 | 2 | 150 | 15, 25, 0 | 17 every 0.8 s | touch | 3.8 | Lifelink: heals by 30% of the damage it does. Climbs |
| Quillback (the kentrosaurus) | 3 | Horn Guard | 115 | 2 | 165 | 25, 20, 10 | 20 every 1.5 s | 6 | 2.8 | What it hits loses 8 armor for 4 s, up to three times over |
| Triceratops | 4 | Horn Guard | 185, 20 | 3 | 560 | 40, 30, 15 | 45 every 1.5 s | touch | 2.8 | Charge: rushes at a target up to 4 tiles off, every 8 s |
| Pterosaur | 4 | Ember Eye | 150, 50 | 3 | 170 | 0, 15, 20 | 17 every 1.2 s | 5 | 3.6 | Flies. Hits air. Sees the invisible |
| Sauropod | 6 | Titan Works | 310, 90 | 5 | 900 | 30, 30, 20 | 70 every 2.0 s | 6 | 2.3 | War drums: allies within 4 tiles do 20% more damage and move 15% faster. Hits air |

- **A creature of every size, and four of the six from the first building.** With the Triceratops a building deeper, big creatures were 5% of what was made: their cards came about the 9th pause, and the match was over by then. With the Quillback deeper instead, they lost 9 of 12, having nothing early that outshoots a Lancer.
- **What beats what**, for the same money on open ground (50 is even):

| | Slinger | Stag Beetle | Lancer | Giraffe Beetle | Megabeast |
|---|---|---|---|---|---|
| Strider | 0 | 36 | 16 | 84 | 0 |
| Raptor | 99 | 92 | 0 | 87 | 33 |
| Quillback | 33 | 57 | 100 | 32 | 0 |
| Triceratops | 66 | 33 | 79 | 83 | 50 |
| Pterosaur | 0 | 100 | 100 | 2 | 100 |
| Sauropod | 82 | 80 | 100 | 75 | 49 |

- *Some of these turn on very little.* A Strider for 55 matter beat a Slinger every time, and for 60 it never does, as there's one fewer of them. So the matches count for more.
- **Every ability tells**, in the same fights with it taken away: charge is 33 and not 0 for a Triceratops against a Stag Beetle, and 50 and not 33 against a Megabeast; lifelink 92 and not 58 for a Raptor against a Stag Beetle; weakening 57 and not 24 for a Quillback against one; frenzy 16 and not 0 for a Strider against a Lancer. The drums take a late army against Megabeasts from 12 to 31.
- **Charge isn't in the game.** A blink stood in for it: it gets there, but has no harder first hit, and it crosses cliffs.

**Tried against the beetles, with cards coming as they would.** In each match both sides are dealt a deck, and what a card adds is there only from the pause that card would be played at, once a minute, with the bot planning afresh each time. So a side can be short of a place to train, or wait long for its big creatures, as in the mode. 42 matches each, sides taken in turn on all seven maps, rows two to four on the same decks:

| | Dinosaurs won, lost, not over at 14 minutes | What they kept, of 100 |
|---|---|---|
| About 7% cheaper, other decks | 29, 10, 3 | 70, give or take 10 |
| **As above** | 28, 11, 3 | 70, give or take 10 |
| Triceratops with 500 health, Quillback with 18 damage | 28, 13, 1 | 67, give or take 11 |
| Strider and Raptor at speed 3.1, not 3.8 | 22, 14, 6 | 58, give or take 10 |
| As above again, later the same day, with a lucky deck meeting one as lucky | 24, 11, 7 | 65, give or take 9 |

- **The dinosaurs beat the beetles by more than two to one, and not by fighting better**: the same money of early creatures loses to the beetles' early ones outright. They have the bigger army from the third minute on. Speed looks to be a good part of it, though 70 and 58 are near enough for chance. That dinosaurs beat slow beetles was the plan ("How the three meet"), if not by how much. *Left as it is.* (The two quick ones were to be the first to slow once the amphibians were there, and that turned out not to help the amphibians.)
- **These matches end**: 9 minutes on average.
- Made: Triceratops 32%, Striders and Quillbacks 28% each, Raptors 8%, Sauropods 3%, and hardly a Pterosaur. Half the decks have a Sauropod or a Pterosaur only by the 10th pause.
- *Not decided:* the Triceratops is drawn with a cannon on its back, and here it only charges. (The Sauropod fires its launchers.)
- *Not tried:* the big ones in a low building for more, and how many a spare card brings. *Suggested:* 3 Striders, 3 Raptors, 2 Quillbacks, 2 Triceratops, 2 Pterosaurs or 1 Sauropod.

**To measure again:** the two sets and the programs are in [`crates/tools/examples/holo/`](../crates/tools/examples/holo/): `cargo run --release -p autorts-tools --example holo -- duels dinosaurs beetles` for the fights, `cards.py` for when cards come, `picture.py` for the picture. The matches are `cards.py --deal dinosaurs 21 52` and `--deal beetles 21 53` (and `amphibians 21 51`), each into a file, and then `-- matches dinosaurs beetles --n 42 --seed 400 --deals FILE FILE`. (Only the last row of the table can be had again. The decks of the others were dealt another way, and the dinosaurs' were luckier than most: a first creature at pause 1.3, where 2.1 is usual.)

## The amphibians

Begun 2027-01-01 (Henry: "Draft them"), the last of the three full sets. The six creatures, and where each is trained, are the working draft ("Use them", the same day). The rest of what's on the buildings is *Claude's draft*.

### Their buildings

| Building | Tiles | Role | Asks for first | Depth | Its card, in holo points | Pays each pause | Matter, energy | Health | Supply |
|---|---|---|---|---|---|---|---|---|---|
| Lotus Hall | 4×3 | Town hall | nothing | 0 | 4 | 2 | 25 | 1,500 | none of its own |
| Reedguard | 3×2 | Production | nothing | 0 | 3 | 1 | 150 | 700 | 8 |
| Lily Pond | 2×2 | Support | nothing | 0 | 2 | 1 | 35 | 500 | 8 |
| Nursery | 2×2 | Production | a production building, any set | 1 | 4 | 1 | 75, 20 | 600 | |
| Marsh Alchemist | 3×3 | Research | a town hall level, any set | 1 | 4 | 1 | 50, 20 | 800 | |
| Drum Lodge | 4×3 | Production | a town hall level, any set, and an amphibian production building | 2 | 5 | 1 | 100, 25 | 1,200 | 8 |
| Pearl Sling | 2×2 | Tower | nothing | 0 | 3 | nothing | nothing | not set | |

- The same shape as the dinosaurs', with each building doing what it was drawn for: the Reedguard trains, two at once, the Nursery is for the flier, and the Drum Lodge for the biggest. Building times weren't set.
- The other way round was tried first, with the Tree Frog in the first building and the Bullfrog a step deeper. Hardly a Bullfrog was ever made.

### Their creatures

Every picture is drawn. ([The six together](mockups/holo-amphibian-creatures.png).)

| Creature | Its card, in holo points | Made for | Matter, energy | Supply | Health | Armor: melee, ranged, special | Damage | Reach, tiles | Speed | What's special |
|---|---|---|---|---|---|---|---|---|---|---|
| Toad | 2 | Reedguard | 35 | 1 | 80 | 15, 15, 0 | 10 every 0.9 s | touch | 3.2 | **Poison skin**: each hit on it up close poisons whoever struck it, 20 over 4 s. Climbs |
| Axolotl | 2 | Reedguard | 35, 30 | 1 | 70 | 0, 5, 25 | 9 every 1.2 s | 4 | 3.0 | Heals one ally at a time within 5 tiles, 20 health a second, 4 for each mana. Hits air |
| Caecilian | 3 | Reedguard | 90, 20 | 2 | 150 | 20, 15, 15 | 12 every 1.3 s | 5 | 2.9 | Its hits poison, 9 over 3 s. Sees the invisible. Hits air. Climbs |
| Bullfrog | 4 | Reedguard | 120, 50 | 3 | 440 | 25, 25, 10 | 36 every 1.3 s | touch | 3.0 | Swallow: takes 35% of a ground target's whole health, for 75 mana |
| Tree Frog | 2 | Nursery | 60, 15 | 1 | 60 | 0, 10, 15 | 9 every 1.1 s | 4.5 | 3.3 | Flies. Its hits slow: 30% in moving, 15% in attacking, for 2 s. Hits air |
| Salamander | 5 | Drum Lodge | 190, 90 | 4 | 300 | 10, 15, 30 | 28 every 1.3 s, special | 5 | 2.8 | Wildfire: a cloud 2 tiles around, 110 poison over 5 s, for 75 mana. Hits air |

- **What beats what**, for the same money on open ground (50 is even):

| | Strider | Raptor | Quillback | Triceratops | Pterosaur | Sauropod | Slinger | Stag Beetle | Lancer | Lantern Beetle | Giraffe Beetle | Megabeast |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Toad | 100 | 100 | 45 | 100 | 0 | 19 | 100 | 100 | 0 | 100 | 85 | 1 |
| Axolotl | 67 | 9 | 52 | 64 | 100 | 28 | 24 | 93 | 44 | 100 | 43 | 0 |
| Caecilian | 0 | 43 | 0 | 77 | 100 | 0 | 0 | 46 | 56 | 100 | 67 | 0 |
| Bullfrog | 100 | 67 | 51 | 100 | 0 | 70 | 53 | 67 | 76 | 100 | 93 | 100 |
| Tree Frog | 0 | 100 | 100 | 100 | 67 | 0 | 0 | 100 | 100 | 100 | 6 | 100 |
| Salamander | 100 | 100 | 100 | 40 | 100 | 0 | 100 | 100 | 100 | 100 | 87 | 31 |

- **The crowd does die to area attacks, as planned**: Toads to a Lancer's line and a Megabeast's stamp. But what answers a Megabeast is the Bullfrog, which kept everything.
- **Nearly every ability tells**, in the same fights with it taken away. Swallow: 100 and not 8 against Triceratops, 70 and not 7 against Sauropods. The Caecilian's poison: 77 and not 2 against Triceratops. Healing, for Toads and Caecilians with one part in seven Axolotls: 89 and not 36 against early dinosaurs, 68 and not 0 against early beetles. Wildfire: 40 and not 0 against Triceratops. The Tree Frog's slow: 67 and not 33 against Pterosaurs.
- **Poison skin decides one pair**: a Toad against a Raptor, 100 and not 0. Against a Triceratops or a Stag Beetle the Toads win without it, and it does nothing to what shoots.
- **Poison skin isn't in the game.** It was tried in a copy of it, with a change of a dozen lines ([poison-skin.patch](../crates/tools/examples/holo/poison-skin.patch)). Before that a stand-in was used, Toads whose own hits poison, and it made them look far better against Quillbacks than the skin does (66 and not 15, with the Toad of the time).

**Tried against both other sets, with cards coming as they would**, as for the dinosaurs, 42 matches for each pair of sets. Here a lucky deck meets one as lucky, so that it's less the deal that wins:

| | Won, lost, not over at 14 minutes | What the first kept, of 100 |
|---|---|---|
| Amphibians against dinosaurs | 17, 21, 4 | 47, give or take 10 |
| Amphibians against beetles | 20, 15, 7 | 55, give or take 10 |
| Dinosaurs against beetles | 24, 11, 7 | 65, give or take 9 |

- **The amphibians are about even with both.** So the circle that was planned ("How the three meet") shows on one side only: dinosaurs beat beetles. Amphibians don't yet beat dinosaurs for sure, nor lose to beetles.
- **The beetles look the weakest of the three.** They won 26 of 84, and lost 44. They make about as much as the others, but their answer to a crowd, the Megabeast, was 5 to 10% of it: it's late.
- **What an amphibian deck has early matters most.** With a first draft of these, the matches lost outright were mostly those with only Toads and Axolotls to begin with. An army of them won even fights and was then picked off in matches. So the Axolotl now hits nearly twice as hard, the Toad is a little tougher and its skin stronger, and the Caecilian has less health: with it, 3 won and 12 lost against the dinosaurs became 6 and 9, on the same decks.
- **Slowing the Strider and the Raptor didn't help the amphibians** (29 and 32 of 100 kept at six minutes, with them at speed 3.1 and 3.4, and 26 as they are; give or take 7). Nor did faster Toads, or hits that slow on the Toad, the Axolotl or the Caecilian. So *Claude would leave the dinosaurs as they are*, and look at the beetles.
- These matches end: 9 minutes on average. Made: Axolotls 30%, Caecilians and Toads about 25% each, Bullfrogs 13%, and only 3% each of Tree Frogs and Salamanders. Half the decks have a Salamander only by the 10th pause.
- *Not tried:* two sets in one deck, the big ones in a low building for more, and how many a spare card brings. *Suggested:* 5 Toads, 3 Axolotls, 2 Caecilians, 3 Tree Frogs, 2 Bullfrogs or 1 Salamander.

**To measure again:** as for the dinosaurs, above, with the patch put on first (`git apply crates/tools/examples/holo/poison-skin.patch`, and off again with `-R`). Without it the Toads have no skin.

## What it takes in the game

Read from the code on 2026-12-26, not tried:

- What a building trains and what a worker builds are part of the team, fixed when a match starts. Here they change during it, and differently for each player.
- The bot works out its plan once, at the start: its worker, its Hall, its supply building, its first army. It has to do so again after every pause with cards played, and to manage with a team that's missing something.
- What trains workers and takes what they carry goes by the kind of building now, not by where it stands. And the bot takes it that one kind of building is its Hall: what it expands with, where it keeps workers, what it defends. Both have to go by the base spot.
- What a building asks for is a list of buildings by name now. It has to be able to be a role, a level and perhaps a set, in the game's check and in the bot's plan.
- Pausing, and orders given while paused, work already.
- Between two computers, only the cards played and the pauses called have to be sent, since a match plays out the same way from the same start. Whether it does so between Windows and a Mac hasn't been checked for this.
