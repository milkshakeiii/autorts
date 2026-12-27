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

- Magic's numbers, to start with: 60 cards, at most four copies of a card, a first hand of seven, and mulligans. Hands can be seeded later if mulligans aren't enough.
  - *Claude's reading of the rest of "MTG numbers":* you build a deck and keep it, a mulligan is seven new cards with one put back for each taken, you draw one card at each regular pause, and you hold seven at most.
- Henry designs the cards. The creature cards are the ones there are, each as a one-time spawn or as something added to a building.

**What things cost**

- Holo points are only for cards. Matter and energy are only for the match on the field.
- You start with some holo points, and **buildings pay them at every regular pause** (2026-12-26). What you don't spend is kept. Each kind of building pays once, however many of it there are: the bot puts up four or five Halls and seven Dens by minute six (in the matches counted for [cards.md](cards.md)), and if each one paid, whoever was ahead on the field would soon be far ahead in cards too.

**Buildings and creatures**

- Buildings are cards and creatures are cards. The Den, Lair and Sanctum of the card draft are no fixed part of this mode.
- A creature can be added to any building that trains, and something like the free builder's depth rule prices it: a fancy creature in a low building is very expensive.
- Henry's "maybe": buildings come in groups (town halls, production, research), and a building asks for levels of a group rather than for a building by name, such as two town hall levels and a research building.

## What the numbers say

**Being stuck** (worked out, for a hand of seven from 60):

| Copies in the deck | In the first hand | With one mulligan | With two |
|---|---|---|---|
| 4 | 40% | 64% | 78% |
| 8 | 65% | 88% | 96% |
| 12 | 81% | 96% | 99% |
| 24 (about what Magic decks have in lands) | 98% | 100% | 100% |
| 12 of one and 12 of another, both needed | 64% | 87% | 95% |

So four copies of a Hall leave a player without one most of the time. Magic gets round it by letting a deck have any number of basic lands.

**How much of a deck is seen.** Two of the bot with drafted decks take 13 minutes on average. With a pause a minute that's seven cards and about 13 more, a third of the deck, much as in a game of Magic. A card with one copy turns up in a third of matches, one with four in 81%.

**The depth rule as it is isn't steep.** The 17 Wild rares cost 241 on average, made for the third building deep. What the same creatures would have to cost to be worth the same points in a first building, and in a second:

| Rule | First building | Second |
|---|---|---|
| Free builder's (15% a building off the points) | ×1.26 | ×1.12 |
| The card draft's (15% off the points, and off the least cost) | ×1.69 | ×1.28 |
| The card draft's at 40% | ×2.8 | ×1.6 |
| The card draft's at 100% | ×4.8 | ×1.9 |

## Not decided

*Claude's list*, with Claude's suggestions. None of it is agreed.

1. **What a town hall level is.** How many Hall cards you've played, an upgrade with a card of its own, or how many town halls are standing.
   *Suggested:* how many you've played, with the plain Hall free of the four-copy limit, as basic lands are. Then a Hall is worth drawing all match, and a deck can have enough of them not to be stuck.
2. **Whether a Hall brings its workers.** If a worker is a card of its own, a first hand needs both.
   *Suggested:* it does, and the worker can always build a Depot.
3. **Whether a higher level pays more holo points.** With each kind of building paying once, a second Hall card pays nothing.
   *Suggested:* a town hall pays by its level. Levels come from cards, so being ahead on the field doesn't raise them.
4. **How steep the depth rule is**, and whether it raises the creature's price in matter and energy (as in the free builder, and as Claude reads it) or the card's in holo points.
5. **How often the game pauses**, and how long a player has.
6. **Aiming:** whether a spell can go into the fog, and where a one-time building can stand.
7. **What the opponents do.** The dummy needs only a list of cards. The one that plays as a player would needs a sense of what a card is worth now, and a reason to call a pause.

## What it takes in the game

Read from the code on 2026-12-26, not tried:

- What a building trains and what a worker builds are part of the team, fixed when a match starts. Here they change during it, and differently for each player.
- The bot works out its plan once, at the start: its worker, its Hall, its supply building, its first army. It has to do so again after every pause with cards played, and to manage with a team that's missing something.
- Pausing, and orders given while paused, work already.
- Between two computers, only the cards played and the pauses called have to be sent, since a match plays out the same way from the same start. Whether it does so between Windows and a Mac hasn't been checked for this.
