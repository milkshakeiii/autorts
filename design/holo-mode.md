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

## Decided

- The AI runs everything on the field, for both sides. A player only plays cards.
- Cards are played while the game is paused, and take effect when it goes on.
- The game pauses every so often, and each player can call a few pauses more (say three). Both can play cards in any pause.
- The field starts empty, and the game starts paused.
- Cards cost holo points. You start with some, and buildings provide them.
- **Buildings pay holo points at every pause** (2026-12-26), and what you don't spend is kept. Each kind of building pays once, however many of it there are: the bot puts up four or five Halls and seven Dens by minute six (in the matches counted for [cards.md](cards.md)), and if each one paid, whoever was ahead on the field would soon be far ahead in cards too. Asked whether they should pay so, once when built, or fill up a total at every pause, Henry: "At every pause".
  - *Claude's reading, not asked:* that's the regular pauses, not the ones a player calls. His idea of a card that spends a pause for holo points would be worth little if calling one paid anyway.
- The creature cards are the ones there are, each as a one-time spawn or as something added to a building.
- Henry designs the cards.
- A map with lanes comes later.

## Not decided

*Claude's list*, with Claude's suggestions. None of it is agreed.

1. **Not being stuck at the start.** With an empty field, a first hand with no Hall or no worker is a lost game.
   *Suggested:* a Hall and a worker that are always in the first hand, outside the deck, with a Depot the worker can always build.
2. **When you've lost.** Now it's when you have no buildings, which is how this mode starts.
   *Suggested:* the same rule, from your first building on.
3. **The deck and the hand.** Where a deck comes from (drafted, built from a collection), its size, how many cards are drawn and when, the most you can hold, copies of a card, and what happens when it runs out. Two of the bot with drafted decks take 13 minutes on average, so a pause a minute is about 13 pauses.
   *Suggested:* five cards, then one at each regular pause.
4. **What a called pause gives.**
   *Suggested:* no cards and no points, only the chance to spend what you've saved. Then calling one is about the moment.
5. **What each player sees.** Whether the other's cards show as they're played or only when the game goes on, and whether a spell can be aimed into the fog.
   *Suggested:* both choose in secret, and everything shows as the game goes on.
6. **Which buildings a creature can be added to.** In a deck now, commons go in a Den, uncommons in a Lair and rares in a Sanctum, each needing the one before.
   *Suggested:* the same, so rares wait on a building card.
7. **What's paid in matter and energy.**
   *Suggested:* a card costs only holo points. What the AI trains or builds because of it costs matter and energy as always.
8. **Who plays the enemy's cards.** The bot has never played one. It needs a deck, a sense of what a card is worth now, somewhere to aim it, and a reason to call a pause.

## What it takes in the game

Read from the code on 2026-12-26, not tried:

- What a building trains and what a worker builds are part of the team, fixed when a match starts. Here they change during it, and differently for each player.
- The bot works out its plan once, at the start: its worker, its Hall, its supply building, its first army. It has to do so again after every pause with cards played, and to manage with a team that's missing something.
- Pausing, and orders given while paused, work already.
