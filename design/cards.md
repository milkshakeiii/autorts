# Cards: the deckbuilding layer

Henry's words first, then what Claude has built on them and what's still open. Started 2026-12-19, on the branch `cards`.

## Henry's words

After playing the campaign's first levels (2026-12-19):

> we're pivoting a bit. even the unit building screen is not something that is going to make sense players when they're thrown right into it. SO, I know what we need to do. We need to split army building into two conceptual levels.
>
> 1. The stats, points, and wires based system we have now in its full granularity, which is the true underlying system that we, the developers, balance, improve, and build in. This can also be visible to players eventually in a power-user mode after they learn how everything works (and have fun doing so).
> 2. A fun "deckbuilding" layer that is visible from the start. We will figure out a system for generating cards that can be slotted into your deck. You draft from options, win cards from opponents, etc., there's a lot we can do with this. You "deck" for now means the same thing as the socket-based building system, but there's no maximum points for each socket anymore. Instead how many points you have in each socket is just determined by the rarity of the card you drafted.
>
> Let's start this with a test mode where it just presents with a serious of choices at the same rarity (choose a rare, choose 2 uncommons, 3 commons, repeat twice, battle). Then once we get the cards looking right we'll figure out how to put them in a real game mode. Yu still pick your team color but let's have a set handful of color palettes that indicate different things about a unit. The unit's sprite, its color palette, and its rarity come together to deterministically determine its stats.
>
> Make the cards look like real trading cards, don't make them a pile of text. Use symbols. Display once at the beginning an explanation screen explaining the anatomy of a card. Again, rarity determines a unit's point values. All units of a given rarity should have that point value. Your job is to come up with a first deterministic algorithm how those points get used up given its color scheme (and come up with an adjective for each color scheme like "firey" or "poison") and its sprite.
>
> For now, let's keep the worker a separate choice from everythign else because workers need to be balanced carefully. Just present three worker options that all have the same theoretical gathering power (but in different ways)

And to Claude's questions:

> if build time stays in the developer layer it will need to be always the same per-rarity. sight can be the same per-sprite.
>
> for now we can do only units but eventually I want research in there too
>
> we can start with 12 cards
>
> special abilities also need to be on the card, maybe that's the palette's trait. there should sometimes be more than one ability though. maybe uncommons get an ability based on the sprite and rares get a better ability or two abilities based on the sprite. maybe there's also a null template that just gets you better stats but no ability.
>
> defaults for the rest

## Decided

- **Two levels.** The points, stats and wires are the developers' layer (and a power-user mode later); cards are what a player sees from the start.
- **A card is a sprite, a palette and a rarity**, and those three alone decide its stats.
- **Rarity is the points.** Every card of a rarity is worth the same.
- **A palette means something**, and has an adjective. The team colour is still the player's.
- **Build time goes by rarity; sight goes by sprite.**
- **Abilities are on the card.** The palette gives a trait; an uncommon has an ability from its sprite, a rare a better one or two; and there's a palette that gives nothing but better stats.
- **Units only for now**, research "eventually".
- **Twelve cards**: a rare, two uncommons, three commons, twice. Then a battle.
- **The worker is its own choice**, of three that gather equally in different ways.
- **Cards look like trading cards**: symbols, not a pile of text, and a screen that explains a card's anatomy, shown once.
- **"defaults for the rest"**, which were Claude's, as asked: any creature can come at any rarity ("The sprite sets how big and costly the unit is; rarity sets how much it gets beyond its price"); the buildings, wires and research underneath are fixed, with rarer cards deeper in the tech tree; the battle is an ordinary match against a bot that drafted its own deck the same way; the face shows the headline numbers only, and the rest stays in the developer layer.

## Where it stands

Built (2026-12-19), all of it on the branch `cards` and none of it seen by Henry in play yet:

- the generator and its levers, the three workers and the fixed base;
- the card's face, drawn by the game;
- the test mode: the screen that explains a card, the worker choice, the twelve picks, the deck laid out, and the battle.

Henry has been sent the first cards and the palettes on four creatures and hasn't yet said what he thinks of them ("once we get the cards looking right").

## The algorithm

*Claude's draft*, all of it; every number is a lever in [`data/cards/cards.toml`](../data/cards/cards.toml), and the code is [`crates/sim/src/cards.rs`](../crates/sim/src/cards.rs). A card's unit is an ordinary unit, priced by the points rules like any other, so nothing about a card is outside what the developers' layer can make.

1. **The creature gives the body.** Its size in tiles, whether it flies, its speed and sight, how it attacks (melee, ranged or special; its cooldown, range and what it can hit), its defenses, how tough it is for its damage (health for each point of damage a second), and two abilities in order.
2. **The palette gives one trait and the two skin colours.** A splash, poison, a slow, a weakening, more defense, more speed, or mending. Wild gives none, and its creature keeps the colours it was drawn in.
3. **The rarity gives the points, the build time, the building it's trained at, and how many of the creature's abilities the card has**: none, the first, or both.
4. **Health and damage are scaled up together** (kept in the creature's proportion) until the unit comes to exactly its rarity's points at the least price the points rules allow. So a trait or an ability is paid for in health and damage, and the Wild card, with no trait, has the most of both.

Small print of step 4, so that every card is a team the checks pass:

- **Supply is the creature's size in tiles**, or more if the points rules ask more for a unit that strong (in halves).
- **The price is the least the rules allow**, rounded up to fives: matter for the body, energy for the abilities. Then health and damage are solved again at that price, since rounding the price up gives a little back.
- **Health is a whole number; damage, poison and mending are in thousandths**, so the points land within 0.02 of the rarity's.
- **A splash makes the attack special**, because the game's rule is that area attacks are.
- **Poison lasts as long as the attack's cooldown**, no longer (see "What it turned up").

### The rarities

| | Points | Build time | Trained at | Abilities | What it comes to |
|---|---|---|---|---|---|
| Common | 25 | 16 s | Den | none | 55 to 80 matter |
| Uncommon | 50 | 24 s | Lair (needs a Den) | the first | 70 to 125 matter, 5 to 25 energy |
| Rare | 100 | 32 s | Sanctum (needs a Lair) | both | 140 to 185 matter, 10 to 45 energy |

For scale: Terran's Marine is 23 points. Each tier is twice the one before, and its building is a step deeper in the tree, which is what makes a rare cost only about three times a common rather than four.

### The palettes

| Adjective | Colours | Trait | What it does |
|---|---|---|---|
| Wild | as drawn | none | The most health and damage |
| Fiery | crimson, gold | Blast | Its attack splashes (radius 0.6) and is special |
| Venomous | jade, chitin | Venom | Each hit poisons for 40% more, past defenses |
| Frost | pale, steel | Chill | Each hit slows: 40% slower moving, 20% slower attacking, 3 s |
| Iron | steel, dark | Plate | +20 to each defense |
| Swift | gold, pale | Fleet | 35% faster |
| Cursed | chitin, crimson | Hex | Each hit weakens: 10% less defense and damage, 5 s, up to 3 times |
| Mossy | dark, jade | Regrow | Mends 1.5% of its health a second |

The colours are the eight skins the game already has, in pairs. There's no blue among them, so Frost is cream and grey; a palette that wants a colour the game doesn't have needs a new skin first. A shadow palette (invisible) was left out: it needs a detector on every team, and a deck has no way to promise one yet.

### The creatures

Fourteen, every drawn creature but the worker-like ones and the sauropod (which isn't finished).

| Creature | Tiles | Attack | Defenses (melee/ranged/special) | First ability | Second ability |
|---|---|---|---|---|---|
| Toad | 1 | melee | 10/20/0 | Frenzy (a rush of speed) | Quake (a slowing cloud) |
| Axolotl | 1 | ranged, ground and air | 0/0/20 | Mend (heals) | Bubble (a shield) |
| Beetle | 1 | ranged | 0/20/0 | Volley (a rush) | Boulder (a spell hit) |
| Ostrich | 1 | ranged | 0/10/20 | Sprint (a rush) | Dust (a slowing cloud) |
| Tree Frog | 1, flies | ranged | 0/10/20 | Lullaby (a slowing cloud) | Hush (stuns a flier) |
| Bullfrog | 2 | melee | 20/20/0 | Swallow (kills a weak one outright) | Bellow (a slowing cloud) |
| Salamander | 2 | special, ground and air | 10/0/20 | Wildfire (a poison cloud) | Fire Bolt (a spell hit) |
| Stag Beetle | 2 | melee | 25/25/0 | Pin (stuns a ground unit) | Charge (a rush) |
| Raptor | 2 | melee | 0/30/0 | Eye Beam (a spell hit) | Pounce (a rush) |
| Robot | 2 | special, ground and air | 20/0/20 | Shield | Surge (drains mana and shields) |
| Buggy | 2 | ranged, ground and air | 0/20/10 | Overdrive (a rush) | Tether (stuns a big one) |
| Triceratops | 3 | melee | 40/20/0 | Bulwark (a shield) | Stampede (a rush) |
| Pterosaur | 3, flies | ranged, ground and air | 0/10/20 | Death Ray (a spell hit) | Screech (a slowing cloud) |
| Megabeast | 4 | special, a stomp that splashes | 30/30/0 | Tremor (a slowing cloud) | Shard Storm (a poison cloud) |

Every one has a defense, by Henry's rule that no unit is bare by neglect. The bot's tactical layer already casts every one of these abilities.

## The workers

Three, in [`data/cards/base.toml`](../data/cards/base.toml). Each costs 60 matter, takes 12 seconds, and four start in play; each gathers energy the same way; and each brings home the same matter over time by the points rules' own measure (within a thousandth), and is worth the same points (57.6 to 57.8 raw).

| Worker | Looks like | How it gathers matter | Health | Speed |
|---|---|---|---|---|
| Hauler | the toad | Carries 12 at a time, slowly | 53 | 2.5 |
| Runner | the ostrich | Carries 6 at a time, fast | 32 | 4 |
| Siphon | the axolotl | Draws it where it stands, no trips | 45 | 3 |

So the Hauler suits patches near the hall and is the hardest to kill, the Runner loses the least to a long walk and escapes, and the Siphon doesn't care how far the patch is, once it's there.

## The base

The buildings under a deck are fixed, the same for everyone: a Hall (trains the worker), a Depot (supply), and the Den, Lair and Sanctum, each needing the one before. No research yet.

## What it turned up

- **Size and rarity pull against each other.** The points count strength itself, so two cards of a rarity are about as strong as each other whatever their size. With every card at its fair price (the first version), a rarity is close to a price tier, and a big creature at common has small numbers for its size: a common Megabeast is 80 matter, 4 supply and 259 health, where a common Toad is 55 matter, 1 supply and 190. What size still changes: supply, how many fit through a gap, what Tether and the like can hit. If big commons feel wrong, the two other ways are a price floor by size (a big common that's overpriced for what it does, since the points rules give back for overpaying only so much) or keeping the big creatures out of the lower rarities. *Not yet put to Henry as a question; shown to him as the common Megabeast's card.*
- **Poison is undercounted when it outlasts the cooldown.** In a fight each hit lays its own poison and they stack, past defenses; the points rules count one at a time. So a slow poison on a fast attack is worth more than it's priced at. Venomous keeps its poison as long as the cooldown, where the two agree. A break in the rules to fix together.
- **A short stun is nearly free.** Pin, Hush and Tether come to a point or two. Left as the rules have it.
- **Area attacks must be special**, by the faction check, so Fiery changes the kind of attack and with it which defense answers it.

## The face

*Claude's draft*, drawn by the game itself ([`crates/client/src/card.rs`](../crates/client/src/card.rs)); `autorts --cards toad:wild:common,raptor:fiery:rare` shows cards side by side and `autorts --cards palettes` every palette on four creatures.

- The frame is the palette's colour, with a line of the rarity's metal inside it: bronze, silver or gold.
- Top: the adjective small, the creature's name big, and the price at the right behind a crystal (matter) and a bolt (energy).
- The window: the creature in the palette's colours, wearing the team colour, on a glow of the palette's shade. A creature too big for the window is shown close up.
- Under it: its set, a pip for each tile of its size, wings if it flies, and one, two or three gems for its rarity.
- The box: the palette's trait and the creature's abilities, a symbol and a word or two each. A card with neither shows a paw.
- Bottom, big: damage a second behind its kind of attack (a sword, an arrow or a star, and a wing if it can hit fliers), and health behind a heart. Small: range, speed, supply, and the three defenses as shields marked with the kind they answer.

Not on the face: build time, sight, the cooldown, mana, what each ability's numbers are. Those are the developers' layer for now.

## The test mode

*Claude's draft* of every screen. From the start screen, CARD DRAFT; or `autorts --draft`. (`autorts --draft-at anatomy|worker|pick|pick:N|deck --seed N` is one of its screens by itself, saving nothing, for pictures.) The code is [`crates/client/src/draft.rs`](../crates/client/src/draft.rs).

1. **A card, explained.** One card with its parts named by a word or two each, what each palette gives, the nine kinds of ability by their symbols, and the numbers' symbols laid out as the numbers are. It shows the first time (a mark is kept in `cards/seen` beside the replays) and is behind `?` on every screen after.
2. **The worker**: the three, as cards framed in the team's colour.
3. **Twelve picks**, a rare, two uncommons, three commons, twice: three cards each time, every one a different creature, none a card already in the deck. The deck fills in along the bottom, each place showing its rarity's gems until it's picked; a filled place under the pointer shows its card whole. A click or the keys 1 to 3 pick.
4. **The deck**, laid out like a hand, the card under the pointer lifted out; BATTLE under it, and NEW DRAFT.
5. **The battle**: an ordinary match on a map left to chance, against the newest bot with a deck drafted by chance (a worker by chance, and one of each pick's three by chance), in another team colour. The player builds and trains; the tactical layer fights, as in every match. It comes back to the deck, which says WON or LOST, and can be fought again.

The team colour's eight swatches are along the top of every screen but the first, and the cards wear it as it changes.

In the battle the buttons that train a card are the card small (its picture in its colours, its price), and the Den, Lair and Sanctum's buttons carry one, two and three gems. Before that they were the unit's name cut to ten letters a line, as in every match ("TRICERATOP").

Tried as a player would, by mouse alone, in a test (`a_drafted_deck_is_played_by_mouse_alone`): workers for matter and energy from the Hall, a Depot, the three buildings in turn, and a card of each rarity out by 4 minutes 26. And bot against bot, 24 matches between decks drafted by chance (`tools cards 24`): all ended, 11 to 13 between the two starts, in 6 to 26 minutes, 13 on average.

Whole battles, by a stand-in for a player that only presses buttons (`deck_battles_by_a_stand_in_player`, kept out of the ordinary run; `AUTORTS_AGAINST` names the bot): workers to sixteen a Hall, a Hall at the next field at 1:30, 4:00 and 7:00, Depots as supply runs short, the three buildings and up to twelve more of them, AUTOMATE on each. Six drafts, six battles each:

| Against | Won | Lost | Not over at 40 minutes |
|---|---|---|---|
| the reference bot | 6 | 0 | 0 |
| the oldest bot (v0) | 3 | 1 | 2 |
| the newest bot (v4), which the draft's battle is against | 0 | 6 | 0 |

So a battle can be won by buttons alone, and the newest bot beats this stand-in every time, in 9 to 25 minutes. It's out-built rather than out-carded: by minute six the bot has four or five Halls and seven Dens to the stand-in's two or three and three, and bot against bot the same decks come out even. *Claude's read:* a first battle against the newest bot is a loss for nearly anyone.

## Open

- Whether the face and the palettes are right (Henry's to say).
- What the draft's battle is against. It's the newest bot now, as the start screen's default is.
- Whether a deck should be able to hold the same creature several times over (it can now: only the very same card is kept out of the offers).
- The battle's other screens still speak in the match's words: a unit selected shows its numbers as text, and the enemy's units seen are written up as text.
- Big creatures at the lower rarities (above).
- What an ability's symbol should say about what it does: the anatomy screen can name the symbols, but nine abilities are a lot of symbols to learn.
- Research on cards ("eventually").
- How a card is won from an opponent, and what a collection is, once this is more than a test mode.
