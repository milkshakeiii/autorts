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
- **Units only at first**, research "eventually": it came with the Workshops setup on 2026-12-21 ("Item by item", R).
- **Twelve cards**: a rare, two uncommons, three commons, twice. Then a battle.
- **The worker is its own choice**, of three that gather equally in different ways.
- **Cards look like trading cards**: symbols, not a pile of text, and a screen that explains a card's anatomy, shown once.
- **The algorithm, with the adjective and the sprite** (2026-12-20), below under "The algorithm". Asked whether adjectives need more at uncommon or rare, and how a cheaper card would work: "for the cheaper units, I had assumed the adjective has some about of power (points) associated with it, and where other adjectives spend that on making the unit better, this could spend it on making the unit cheaper." Then: "it would make more sense to have other adjectives not be at the minimum, and perhaps reduce the minimum a bit. Why don't you write down the whole algorithm with the adjective and the sprite in simple step-by-step terms for me to review." Shown it: "Take the "perhaps." That algorithm sounds right."
- **The cheaper palette is Lost** (2026-12-20). Henry: "we need a different name for thrifty". Claude offered Scrawny, Runty, Scrappy or Lean; Henry: "Let's use "Lost"", and for its colours, "something darker". Shown four darker pairs, he chose the third, peat and ash: "Lost 3".
- **No sprite gives supply for now**: "I think supply-providing units will need to wait on new sprites. I don't think it makes sense for any of the current sprites too be supply-providing."
- **"defaults for the rest"**, which were Claude's, as asked: any creature can come at any rarity ("The sprite sets how big and costly the unit is; rarity sets how much it gets beyond its price"); the buildings, wires and research underneath are fixed, with rarer cards deeper in the tech tree; the battle is an ordinary match against a bot that drafted its own deck the same way; the face shows the headline numbers only, and the rest stays in the developer layer.

## Where it stands

Built (2026-12-19), all of it on the branch `cards` and none of it seen by Henry in play yet:

- the generator and its levers, the three workers and the fixed base;
- the card's face, drawn by the game;
- the draft itself: the screen that explains a card, the worker choice, the twelve picks over the board of the deck's setup, the deck laid out, and the battle.

Henry has been sent the first cards and the palettes on four creatures and hasn't yet said what he thinks of them ("once we get the cards looking right").

## The algorithm

As Henry agreed it on 2026-12-20 ("That algorithm sounds right"). Parts marked *(to build)* aren't in the code yet; the rest is, and its numbers are *Claude's draft*.

A card is a sprite, an adjective and a rarity, and those three alone decide the unit.

1. **The rarity** sets the card's points (25, 62 or 150; 25, 50 and 100 until 2026-12-21, "The rares" below), its build time (16, 24 or 32 s), how many buildings deep it is (one, two or three), and how many of the sprite's two abilities it gets: none, the first, or both.
2. **The sprite** sets the body: its size, which is its supply; whether it walks or flies; its speed and sight; its attack (melee, ranged or special; its cooldown, its range and what it can hit); its three defenses; how much health it has for each point of damage; and its two abilities, with a fixed pool of mana if one spends it. And its **tilt** (`grows`; built 2026-12-21): how fast its range and speed grow beside its health and damage as the card gets stronger. Its range and speed as written are its uncommon Wild card's; at other cards each is times (the card's scale ÷ that card's) to its power, where health and damage grow at 1. *Claude's draft:* a shooter's range at about a third (0.25 to 0.4), speed at 0.2 for the runners (ostrich, raptor, buggy), 0.1 for the heavy and the slow, 0.15 for the rest. A melee reach is the rule's and doesn't grow. So a Wild Ostrich shoots 3.5, 4 and 4.6 tiles at common, uncommon and rare, and runs at 4.19, 4.6 and 5.09. Henry, 2026-12-20: "creatures should also have range and a little bit of speed as part of their tilt".
3. **The adjective** sets the two skin colours, one trait, and its own **tilt** (built 2026-12-21): steps toward or away from health, damage, range, defenses and speed, the same at every rarity. A step is ×1.2 on health, damage or range, +10 on all three defenses, and ×1.08 on speed, the least (`[tilt]` in the cards' levers; *Claude's draft*). Health and damage are scaled after it (step 6), so it moves power between stats and adds none. A range step does nothing for a melee attack. Henry, 2026-12-20: "palettes should have tilt values for health, damage, range, defenses, and (lesser effect) speed too". Every adjective is tuned once to take about the same share of its card, 15%, counted in points: how much less its card is worth by the points rules without its trait, against the Wild card (before 2026-12-21 it was counted in health and damage, which a tilt moves out of). Where its trait can't take that much, it takes what it can and the rest stays in the body. Wild has no trait and no tilt. Lost's trait is its price (step 5), and it has no tilt.
4. **Which pairs there are** *(to build)*: an adjective is offered only where it makes sense on the sprite (climbing only on walkers that have a jump) and at the rarities where its trait fits its share (detection not at common).
5. **The price.** The points rules give every unit a lowest price, from its strength. For a card it falls with depth, 15% a building past the first (`deeper` in `[price]`, 2026-12-21; "The rares" below). Every card but Lost costs a set amount above it, 25% (`[price]` in the cards' levers), which the rules count against it, so it gets more health and damage for the extra. Lost costs the lowest price: cheaper and weaker. Henry took the "perhaps" of lowering the lowest price a bit, and it's a fifth lower (`resource_per_point` 0.8, from 1.0). It's the developer layer's, and every team and template in `data/` is priced at it, so all of them are a fifth cheaper too, with workers and gathering as they are; told so, Henry: "Lower it everywhere" (`design/team-value-rules.md`).
6. **Health and damage** go up together, in the sprite's proportion leaned by the adjective's tilt, and range and speed with them at the sprite's rates, until the unit comes to exactly its rarity's points at its price. That's where the adjective's share and the abilities are paid for. Steps 5 and 6 are worked out together.
7. **Supply** is the sprite's size, or more if the rules ask more for a unit that strong. No sprite gives supply for now.
8. **The same whatever the card**: sight is the sprite's; build time is the rarity's, but for Quick *(to build)*, which trains faster.
9. **Rounding**: the price up to fives (matter for the body, energy for the abilities), then health and damage worked out again at that price; health a whole number; every card within 0.02 of its rarity's points.

As before: an attack that splashes becomes special, and poison lasts no longer than the attack's cooldown.

### As it was built first (2026-12-19)

*Claude's draft*, all of it; every number is a lever in [`data/cards/cards.toml`](../data/cards/cards.toml), and the code is [`crates/sim/src/cards.rs`](../crates/sim/src/cards.rs). A card's unit is an ordinary unit, priced by the points rules like any other, so nothing about a card is outside what the developers' layer can make.

1. **The creature gives the body.** Its size in tiles, whether it flies, its speed and sight, how it attacks (melee, ranged or special; its cooldown, range and what it can hit), its defenses, how tough it is for its damage (health for each point of damage a second), and two abilities in order.
2. **The palette gives one trait and the two skin colours.** A splash, poison, a slow, a weakening, more defense, more speed, or mending. Wild gives none, and its creature keeps the colours it was drawn in.
3. **The rarity gives the points, the build time, how many buildings deep it is, and how many of the creature's abilities the card has**: none, the first, or both.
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
| Common | 25 | 16 s | Den | none | 60 to 90 matter |
| Uncommon | 62 | 24 s | Lair (needs a Den) | the first | 100 to 135 matter, 5 to 35 energy |
| Rare | 150 | 32 s | Sanctum (needs a Lair) | both | 185 to 235 matter, 5 to 55 energy |

What it comes to is the Wild cards', as built on 2026-12-21 ("The rares", next). Until then an uncommon was 50 points (95 to 140 matter, 5 to 25 energy) and a rare 100 (175 to 215 and 10 to 45). Those were at 25% above the lowest price, with the lowest price a fifth lower, since 2026-12-20. As first built, at the old lowest price, they came to 55 to 80, 70 to 125 and 140 to 185 matter; a Wild card is now 9 to 28% dearer than it was, for 9 to 36% more health and damage. In 24 deck matches (`tools cards 24`) all still end: in 11.6 minutes on average, where they took 11.7 before the price changed, with 213 units lost a match where it was 226 (and 13.4 minutes, 208 lost, with the premium alone).

For scale: Terran's Marine is 19 points (23 until the lowest price came down). Each tier was twice the one before as first built, and its building is a step deeper in the tree, which is what makes a rare cost only about three times a common rather than four.

### The rares

Built 2026-12-21. The setups' matches turned up that rares were hardly made and weren't worth making ("Item by item", S). Henry: "i think the principled way to think about that balance lever would be the amount by which increasing material/energy costs reduces point cost. Because the issue we're seeing is essentially that rares aren't worth their material/energy costs, right? also I would be curiosu if this applies to wild rares and mixed armies or if the issue is jsut accumulating too many overlapping effects". Then: "why not just give rares more points?", and shown both together: "you can also spend point on decreasing cost but I see how that doesn't fit in particularly well with how the cards work. okay, more points at about the same price works".

How an army does against the same deck's commons for the same money (2,500 resources a side, 200 drafted decks, fought from both sides; 50 is even, 100 kills everything and loses nothing; each within about 2 or 3):

| | All uncommons | All rares | Half commons, half rares | A third of each |
|---|---|---|---|---|
| As it was | 42 | 37 | 45 | 47 |
| Every card Wild | 44 | 39 | 46 | 48 |
| Every card Wild, no abilities | 48 | 44 | 47 | 49 |
| Cost counted half as sharply, to twice (`resource_exponent` 0.5 to 2) | 42 to 43 | 38 to 40 | 45 to 46 | 47 to 49 |
| Rares at 150 points, nothing else changed | 42 | 42 | 46 | 48 |
| Cheaper with depth, the points as they were | 52 | 55 | 59 | 61 |
| **As built: 62 and 150 points, cheaper with depth** | **54** | **55** | **58** | **61** |

- *It wasn't the effects piling up*, or only a little of it. With six creatures the same on both sides, rares went from 39 to 40 without their abilities.
- *How sharply cost counts* does nothing, because every card but Lost sits the same 25% above its lowest price.
- *More points alone* make a card dearer as they make it stronger: a Wild rare at 150 cost 293 on average, where it had been 224.
- *The lowest price* was what was wrong: the same for each raw point however deep a unit is. Depth took points off, which a card has as many of as its rarity says, and no money, which is what a match is short of. Now it takes the same 15% a building off both.

As built a Wild rare costs 241 on average (224 before), with 344 health (265) and 37 damage a second (28), and takes 3.1 supply (2.7). An uncommon costs 131 (128), with 212 health (187) and 22 damage a second (19). Commons cost what they did.

The least build time comes down with the price, or a rare this strong could hardly train faster than the 32 seconds every rare takes, and Ready would be worth nothing on one: a Ready rare takes 23 to 25 seconds (19 to 24 before). It gives up only about 4% of its card for that now, where it's 9% on a common or an uncommon.

*In whole matches* between two of the newest bot with decks and setups by chance, 28 of them, the same decks before and after: rares went from 4 to 8% of the units trained and from 11 to 18% of the money spent on them, uncommons from 17 to 21% and 26 to 30%, and sides that never made a rare from 23 of 56 to 14. All ended, in about 14 minutes as before.

Two things it leaves:

- **Climbing still doesn't pay for the bot.** With the same deck on both sides and one of them held to its commons, the side that could climb won 10 and lost 16 of 28 (8 and 20 before). With the Lair and Sanctum nearly free and three times as quick to build, and cards 15% a building cheaper, it was 13 to 13. Whether the climb costs too much or the bot times it badly isn't known.
- **The setups aren't even any more**: the one that gets the most out of the tree gains the most ("Item by item", S).

**Only cards get it.** Claude had told Henry it would go in for every team, which he didn't object to, and then tried to break it. A team that chooses its own buildings can string three of 1 matter each before its first ones, which makes every unit it has 28% cheaper: Footmen, Legion and Raiders with such a string won 29 of 30 against themselves without it, and lost none. A deck's buildings are fixed, so it can't. In `data/points.toml` it's 0, and no other team changed.

### The palettes

| Adjective | Colours | Trait | What it does |
|---|---|---|---|
| Wild | as drawn | none | The most health and damage |
| Fiery | crimson, gold | Blast | Its attack splashes (radius 0.44) and is special |
| Venomous | jade, chitin | Venom | Each hit poisons for 37% more, past defenses |
| Frost | pale, steel | Chill | Each hit slows: 50% slower moving, 25% slower attacking, 3 s |
| Iron | steel, dark | Plate | +20 to each defense |
| Swift | gold, pale | Fleet | 35% faster |
| Cursed | chitin, crimson | Hex | Each hit weakens: 12% less defense and damage, 5 s, up to 3 times |
| Mossy | dark, jade | Regrow | Mends 3% of its health a second |
| Lost | peat, ash | Efficient | Costs the lowest price, where the others cost 25% above it |
| Shelled | amber, dark | Shell | +45 against ranged, −10 against special |

Each takes about 15% of its card against the Wild card, in points ("The algorithm", 3): from 14.6% (Cursed) to 15.4% (Fiery), the middle of every creature at every rarity (2026-12-21, with the new abilities). Until 2026-12-20 they took from 7.5% (Mossy, with 1.5%) to 24% (Fiery, at 0.6). A test keeps them within 2.5 points of 15% (`every_adjective_takes_about_the_same_share`), and `cards::tests::tune` gives each one's number for 15%.

**Lost** (Henry's name for what was Thrifty) has the trait `thrift`: it costs the lowest price. It gives up 11.7% for being cheaper, less than the others' 15%, and isn't tuned by a number of its own: its share is set by what every other card costs above the lowest price. At 25% above it's 11.7% (12.9% before the lowest price came down a fifth); a third above would make it 15% (`cards::tests::tune`), and the share test lets it be from 10%. Its card says EFFICIENT, with no number (Henry: "The card trait should say "EFFICIENT" not "THRIFT""). Asked whether to raise the 25% to a third, so that Lost gives up 15% too: "Leave it at 25 for now".

Lost's colours, peat and ash, are two skins only the cards use (`colors::CARD_SKINS` in the client). The unit screen's eight swatches have palette entries of their own and there's no room below the sprites' colours for more, so a card skin's swatch and frame are drawn with the units' nearest colour entries. The units' colours are fitted to every skin, these two included, and every skin still comes out within 4 ΔE of its own shades on average (`skins_are_drawn_near_their_own_shades`). Claude's draft of the other six palettes' colours, with eight more skins, came out up to 6.5 ΔE off, the as-drawn colours worst; more skins will need more entries or a fit to the skins in use. With Shelled's amber alone the as-drawn amphibians came out 4.1 off; the fit now weighs the colours as drawn half as much again as a palette's (every unit in an ordinary match wears them), and the worst of any skin is 3.4. A palette's word over the card's name is drawn in its main colour, or its second where the main is too dark to read on the name plate (under twice the plate's contrast), as Lost's peat is.

With Lost among the palettes, 24 deck matches (`tools cards 24`) all still end: 69 of the 576 cards drafted were Lost (a ninth of them, as a ninth of the palettes); player 1 won 13 and player 2 11; 11.1 minutes on average, with 194 units lost a match (11.6 minutes and 213 before Lost; the decks drawn are all different, as a draw picks from the palettes).

The colours are the eight skins the game already has, in pairs. There's no blue among them, so Frost is cream and grey; a palette that wants a colour the game doesn't have needs a new skin first. A shadow palette (invisible) was left out: it needs a detector on every team, and a deck has no way to promise one yet.

### The creatures

Fourteen, every drawn creature but the worker-like ones and the sauropod (which isn't finished). Three more, the flying forms of the beetle, the stag beetle and the robot, are only ever what another card turns into (T3).

| Creature | Tiles | Attack | Defenses (melee/ranged/special) | First ability | Second ability |
|---|---|---|---|---|---|
| Toad | 1 | melee | 10/15/0 | Frenzy (a rush of speed) | Quake (a slowing cloud) |
| Axolotl | 1 | ranged, ground and air | 0/0/25 | Mend (heals) | Bubble (a shield) |
| Beetle | 1 | ranged | 0/45/0 | Volley (a rush) | Boulder (a spell hit) |
| Ostrich | 1 | ranged | 0/10/20 | Sprint (a rush) | Dust (a slowing cloud) |
| Tree Frog | 1, flies | ranged | 0/10/15 | Lullaby (a slowing cloud) | Hush (stuns a flier) |
| Bullfrog | 2 | melee | 15/15/0 | Swallow (kills a weak one outright) | Bellow (a slowing cloud) |
| Salamander | 2 | special, ground and air | 10/0/20 | Wildfire (a poison cloud) | Fire Bolt (a spell hit) |
| Stag Beetle | 2 | melee | 25/25/0 | Pin (stuns a ground unit) | Charge (a rush) |
| Raptor | 2 | melee | 0/35/0 | Eye Beam (a spell hit) | Pounce (a rush) |
| Robot | 2 | special, ground and air | 20/0/20 | Shield | Surge (drains mana and shields) |
| Buggy | 2 | ranged, ground and air | 0/25/15 | Overdrive (a rush) | Tether (stuns a big one) |
| Triceratops | 3 | melee | 45/20/0 | Bulwark (a shield) | Stampede (a rush) |
| Pterosaur | 3, flies | ranged, ground and air | 0/15/25 | Death Ray (a spell hit) | Screech (a slowing cloud) |
| Megabeast | 4 | special, a stomp that splashes | 35/35/0 | Tremor (a slowing cloud) | Shard Storm (a poison cloud) |

Every one has a defense, by Henry's rule that no unit is bare by neglect. Which kinds is its role's; how much is its body's, in fives (P1, built 2026-12-21; Claude's rule): 25 in all for soft skin, 30 for feathers, 35 for metal, 45 for a shell, 55 for hide and horn, and 5 more for each tile past the first, shared among the kinds as they were. The bot's tactical layer already casts every one of these abilities.

## The workers

Three, in [`data/cards/base.toml`](../data/cards/base.toml). Each costs 60 matter, takes 12 seconds, and four start in play; each gathers energy the same way; and each brings home the same matter over time by the points rules' own measure (within a thousandth), and is worth the same points (57.6 to 57.8 raw).

| Worker | Looks like | How it gathers matter | Health | Speed |
|---|---|---|---|---|
| Hauler | the toad | Carries 10 at a time, slowly | 53 | 2.5 |
| Runner | the ostrich | Carries 6 at a time, fast | 32 | 4 |
| Siphon | the axolotl | Draws it where it stands, no trips | 45 | 3 |

So the Hauler suits patches near the hall and is the hardest to kill, the Runner loses the least to a long walk and escapes, and the Siphon doesn't care how far the patch is, once it's there.

## The base

Every deck has a Hall (trains the worker) and a Depot (supply), and the buildings of the setup chosen for it, one of four ([`data/cards/setups.toml`](../data/cards/setups.toml); "S. Setups" below has them). One of the four, Workshops, has a building for research.

## What it turned up

- **Size and rarity pull against each other.** The points count strength itself, so two cards of a rarity are about as strong as each other whatever their size. With every card at its fair price (the first version), a rarity is close to a price tier, and a big creature at common has small numbers for its size: a common Megabeast is 80 matter, 4 supply and 259 health, where a common Toad is 55 matter, 1 supply and 190. What size still changes: supply, how many fit through a gap, what Tether and the like can hit. If big commons feel wrong, the two other ways are a price floor by size (a big common that's overpriced for what it does, since the points rules give back for overpaying only so much) or keeping the big creatures out of the lower rarities. *Not yet put to Henry as a question; shown to him as the common Megabeast's card.*
- **Poison is undercounted when it outlasts the cooldown.** In a fight each hit lays its own poison and they stack, past defenses; the points rules count one at a time. So a slow poison on a fast attack is worth more than it's priced at. Venomous keeps its poison as long as the cooldown, where the two agree. A break in the rules to fix together.
- **A short stun is nearly free.** Pin, Hush and Tether come to a point or two. Left as the rules have it.
- **Area attacks must be special**, by the faction check, so Fiery changes the kind of attack and with it which defense answers it.

## The face

*Claude's draft*, drawn by the game itself ([`crates/client/src/card.rs`](../crates/client/src/card.rs)); `autorts --cards toad:wild:common,raptor:fiery:rare` shows cards side by side and `autorts --cards palettes` every palette on four creatures (`palettes:wild,lost` some of them).

- The frame is the palette's colour, with a line of the rarity's metal inside it: bronze, silver or gold.
- Top: the adjective small, the creature's name big, and the price at the right behind a crystal (matter) and a bolt (energy).
- The window: the creature in the palette's colours, wearing the team colour, on a glow of the palette's shade. It's three times its size if that fits, or else twice, or else once, whole times so its pixels stay square, and always whole: the stag beetle, robot, buggy, triceratops, pterosaur and megabeast are once (Henry, 2026-12-20, of their being shown close up and cut off: "fix those sprites which don't fit inside the card picture"). Asked whether the stag beetle, the smallest of them in its window, looked too small: "Looks fine". The small cards of the deck still show those six from the top down, as much as fits, as halving is the only smaller whole size.
- Under it: its set, a pip for each tile of its size, wings if it flies or a ledge (an arrow up beside a step) if it climbs (Henry: "Reads fine"), and one, two or three gems for its rarity.
- The box: the palette's trait and the creature's abilities, a symbol and a word or two each. A card with neither shows a paw.
- Bottom, big: damage a second behind its kind of attack (a sword, an arrow or a star, and a wing if it can hit fliers), and health behind a heart. Small: range, speed, supply, and the three defenses as shields marked with the kind they answer.

Not on the face: build time, sight, the cooldown, mana, what each ability's numbers are. Those are the developers' layer for now.

**A research card's** is the same card with no creature: the symbol of what it raises (or both symbols) in the window, and RESEARCH under it. The frame is its adjective's, grey for a family's and the team's for everyone's. The box says who it helps and what it raises; the bottom, by how much, how long it takes, and how many of the deck's unit cards it helps. `autorts --cards fiery:fury,dinosaurs:family_haste,everyone:war_drums` shows some. Its name is at most nine letters, so that it clears its price.

## The card draft

*Claude's draft* of every screen. From the start screen, CARD DRAFT; or `autorts --draft`. (`autorts --draft-at anatomy|setup|worker|pick|pick:N|buildings|deck --seed N` is one of its screens by itself, saving nothing, for pictures, and `--setup two_paths` one on another setup.) The code is [`crates/client/src/draft.rs`](../crates/client/src/draft.rs).

1. **A card, explained.** One card with its parts named by a word or two each, and the numbers' symbols laid out as the numbers are. (What each palette gives and each kind of ability's symbol were listed on it until 2026-12-21; N8.) It shows the first time (a mark is kept in `cards/seen` beside the replays) and is behind `?` on every screen after.
2. **The base**: the four setups, each a tree with the Hall at its top, every building over the places it trains, its price in it. A place for research has an arrow up over its gems. A click or the number keys choose, here and after.
3. **The worker**: the three, as cards framed in the team's colour.
4. **Twelve picks**, a rare, two uncommons, three commons, twice: three cards each time, every one a different creature, none a card already in the deck. On Workshops the second round's rare, second uncommon and last common are research cards, three that do different things, each for something the deck has two cards of already.

Under the cards, on the worker's screen and the picks', is **the board**: the places the deck's setup has. Each place hangs under the building that trains it (the worker's under the Hall; in One path the six commons' under the Den, the four uncommons' under the Lair, the two rares' under the Sanctum), and each building shows its price, with green wires to what it trains and grey ones to what needs it first, as the army-building screen draws them. A place shows its rarity's gems until it's filled. The building the pick goes to is edged in white, and the card under the pointer shows in the place it would fill; a filled place under the pointer shows its card whole. Henry asked for it ("what would it look like to put a representation of the sockets on the card selection screen? that info needs to be available somehow") and chose it of two mocks, the other a tech tree beside the cards (2026-12-20): "The board actually seems to work better, we'll need to watch how it generalizes to other shapes." In Two paths, whose seven buildings leave some as narrow as one place, a price is under its name, and a Sanctum is only that, west or east by where it is. In One hall the Hall is over the whole row, and the buildings that open its cards are in grey between, its green wires passing through them. In Workshops the Workshop is slate, the army-building screen's colour for research, and the wire from the Den it needs goes over the Lair and the Sanctum.
5. **What it looks like.** Henry, 2026-12-25: "There should perhaps just be a customization screen after the draft is done where you choose your buildings and team color." The deck's own buildings stand on a map at the size they'll be in the battle, each named; the pictures the one clicked can have are along the top, each over whose it is; and the eight team colours are along the bottom. It opens on the Hall, and every building already has a picture that goes with its units. A click or a number key chooses. The colour is kept for the next draft; the buildings start again, as they go by the deck's units. (The first version, the same day, had the five sets along the top, one for the whole base or for a building clicked first. Henry: "I think we should just let people select each building separately for now among buildings of that size.")
6. **The deck**, laid out like a hand, the card under the pointer lifted out; BATTLE under it, BUILDINGS to go back and change its looks, and NEW DRAFT.
7. **The battle**: an ordinary match on a map left to chance, against the bot with a deck drafted by chance (a worker and a setup by chance, and one of each pick's three by chance), in another team colour, its buildings in the pictures that go with its units. The player builds and trains; the tactical layer fights, as in every match. It comes back to the deck, which says WON or LOST, and can be fought again.

**What a card does** is said on a strip while the pointer is on it: a line for its trait and each of its abilities (a worker's, how it gathers), with what using it takes at the right, its mana and range. It's under the cards to pick from and under the deck, over the card a filled place shows, and in the battle over the panel, for the card on the button that trains it or researches it. A research card's line says who it helps and by how much, and at the right the building it needs besides the Workshop. Each line is made from the ability's own numbers ([`describe.rs`](../crates/client/src/describe.rs)), so another version of an ability says its own. How long until an ability can be used again isn't said: mana holds every one of them back longer than that.

The team colour's eight swatches were along the top of every screen but the first until 2026-12-25; now they're only on the screen where the deck's looks are chosen, and the cards before it wear the last colour chosen (blue at first).

In the battle the buttons that train a card are the card small (its picture in its colours, its price), and the button of a building that trains or opens commons, uncommons or rares carries one, two or three gems. Before that they were the unit's name cut to ten letters a line, as in every match ("TRICERATOP").

Tried as a player would, by mouse alone, in a test (`a_drafted_deck_is_played_by_mouse_alone`): workers for matter and energy from the Hall, a Depot, the three buildings in turn, and a card of each rarity out by 4 minutes 26. And bot against bot, 24 matches between decks drafted by chance (`tools cards 24`): all ended, 11 to 13 between the two starts, in 6 to 26 minutes, 13 on average.

Whole battles, by a stand-in for a player that only presses buttons (`deck_battles_by_a_stand_in_player`, kept out of the ordinary run; `AUTORTS_AGAINST` names the bot): workers to sixteen a Hall, a Hall at the next field at 1:30, 4:00 and 7:00, Depots as supply runs short, the three buildings and up to twelve more of them, AUTOMATE on each. Six drafts, six battles each:

| Against | Won | Lost | Not over at 40 minutes |
|---|---|---|---|
| the reference bot | 6 | 0 | 0 |
| the oldest bot (v0) | 3 | 1 | 2 |
| the newest bot then (v4), which the draft's battle was against | 0 | 6 | 0 |

Again on 2026-12-24, with bot v5 what the draft's battle is against, and its unit layer running the stand-in's units:

| Against | Won | Lost | Not over at 40 minutes |
|---|---|---|---|
| the oldest bot (v0) | 5 | 1 | 0 |
| the bot before (v4) | 2 | 2 | 2 |
| the newest bot (v5) | 0 | 6 | 0 |

The six against v5 were over in 7 to 10½ minutes. Henry: "that makes sense in fact it's great."

What follows is of the first six drafts, with v4 the newest. So a battle can be won by buttons alone, and the newest bot beats this stand-in every time, in 9 to 25 minutes. It's out-built rather than out-carded: by minute six the bot has four or five Halls and seven Dens to the stand-in's two or three and three, and bot against bot the same decks come out even. *Claude's read:* a first battle against the newest bot is a loss for nearly anyone.

## Still to come (Henry, 2026-12-20)

Henry's notes, after the draft and the board, written down with what the game has for each now and *Claude's proposals*. None of it is decided or built. His words: "these should all be written down and/or solutions proposed for them. any corrections or additions you have are welcome".

What the game has, in short: invisibility, detection, climbing, units that provide supply, research and transformations are all in the game already, priced by the points and used in matches; what's missing for them is the card side. Lifelink, buffs on others, blink, mana burn and attacks that cost mana or health aren't in the game at all.

### More axes for the palettes

"there are some axes that we currently do not use that we will want to add to the palettes: other defense numbers than 0/10/20, invisibility, detection, reduced cost, an ability "fast training" to be an exception to the rarity-build-time rule, climbing, an ability "far vision," supply-providing units (only for certain socket setups)"

Each costs points like everything else, so a palette that adds one takes it out of the card's health and damage, as Plate and Fleet do now.

- **Defenses besides 0, 10 and 20.** Now each creature has 0, 10 or 20 against each kind of attack, by its role, and Iron adds 20 to all three. *Proposal:* creatures' defenses in fives, and palettes that move defense from one kind to another, not only add (a "Shelled" with +30 against ranged and −10 against special, say), so two cards of one creature can be armoured differently.
- **Invisibility.** In the game as an ability: always on, or for a while for mana. *Proposal:* a palette that's always invisible while it isn't attacking. *Claude's addition:* nothing in a deck detects now (the base has no detector, and no card does), so invisibility can't come in before detection is in every deck's reach. Otherwise it's a team with no counter, one of Henry's signals that the rules need changing. One way: the Hall detects around itself, and a card can detect.
- **Detection.** In the game as an ability, priced flat. *Proposal:* a creature's second ability or a palette trait ("Watchful"), offered so that a deck can always get one.
- **Reduced cost.** *Proposal:* a "Thrifty" palette (now Lost) at three quarters of the price. The points take a cheaper unit's stats down to keep it at its rarity's points, so it's a weaker unit in greater numbers.
- **Fast training.** Build time goes by rarity (16, 24 and 32 seconds). *Proposal:* a "Quick" trait at half its rarity's time, shown on the card as the time beside a symbol. The points price build time already, so it costs stats.
- **Climbing.** In the game, with its jumps up and down cliffs, and priced; no card climbs now (a card walks or flies as its sprite does). *Proposal:* a palette trait, offered only on creatures that walk.
- **Far vision.** Sight goes by sprite now. *Proposal:* a passive trait, +4 sight, which the points price already. A cast that reveals somewhere far off, as Warcraft III's Far Sight does, isn't in the game; it would be one more ability to build.
- **Units that provide supply**, "only for certain socket setups". In the game (the Overlord), and priced. *Proposal:* the deck's base becomes one of a few socket setups. One has a Depot, as now; another has none, and a supply place under the Hall that only a supply-giving card can fill.

*Claude's addition:* there are eight palettes now, one for each skin colour pair the sprites can wear. Eight more axes won't each get a colour scheme of their own that reads at a glance. Some could pair colours already used in a new way (crimson with steel). Others could go by rarity or creature instead of palette: a creature that climbs, or fast training on commons only. To settle as they come in.

### Research and transformations

"we will also need to add research and unit transformations (should have restrictions like must be same palette or sprite-linked like robots and beetle flying forms) as part of other socket setups"

- **Research.** In the game: a research is a line in a building, with levels, that raises stats or unlocks an ability. *Proposal:* research cards in research places inside the buildings, their points by rarity as a unit's are. What a research card does could be tied to the deck: "+2 damage for every Fiery card", or a creature's second ability unlocked early. That would make the palettes matter across cards.
- **Transformations.** In the game, drawn as a change from one form to the other, with its time. *Proposal:* a transformation card fills a place wired TURNS INTO from a unit's place, and may only go there if it has that card's palette, or is its sprite's other form. The other forms the sprites name already are the flying ones (the beetles' and the 2x2 robot's `air_form`). The robot's buggy isn't linked to the robot in its manifest, only by its name, so it would need a link written in.
- Both need the setups above, and the board will need a way to show places inside a building and places hanging off a unit. That's Henry's "watch how it generalizes".

### Abilities to finish

"we should finish up implementing some of the abilities that we want but never got to like lifelink/vampiric, area and targeted stat buff spells (incl. area-around-self), blink, mana burn, mana-or-hp-costing-attacks(think autocast extra damage from wc3)"

None of these is in the game. The abilities there are build, gather, detection, invisibility, stim, heal, lockdown, defensive matrix, EMP, poison cloud, slow cloud, spell attack, deathtouch and transform; the on-hit effects are poison, slow and weaken. *Proposals:*

- **Lifelink**: an on-hit effect that heals the attacker a share of the damage it deals.
- **Buffs**: one ability for all of them. It names who it's on (itself, an ally, an area, or an aura around itself), what it raises (attack speed, move speed, damage, defenses) and for how long. That covers Warcraft III's Bloodlust, Inner Fire and the auras. Stim is the self-only case of it already.
- **Blink**: to a spot in range that it could walk or fly to, for mana.
- **Mana burn**: on one enemy, takes up to so much mana and deals as much damage. (EMP takes all the mana in an area and deals none.)
- **Attacks that cost mana or health**: an attack that spends so much each time for more damage or an on-hit effect, on by itself while it can pay, as Warcraft III's Searing Arrows. Stim's health cost is the one way health is spent now.
- Each needs a price in the points, the bot's tactical layer to know when to use it, a symbol on the card, and a look (below).

### Projectiles and effects

"we should note down the fact that we need more projectiles and sfx for all abilities and special attacks. there are a lot of invisible effects right now, which hurts the fun."

What's drawn now: an attack's projectile, beam or flame where its sprite has one, and invisible units. Nothing shows the casting or the result of stim, heal, defensive matrix, lockdown, EMP, poison and slow clouds, spell hits or deathtouch, or anything for poison, slow, weaken, splash and regeneration. There's no sound in the game at all. *Proposal:* each ability and effect gets a cast flash, a projectile where something travels, an impact, and a mark on the unit while it lasts. They'd be drawn by rule from a few effect sprites coloured by the card's palette, as the terrain is drawn by rule. The looks are Henry's to choose. Sound, if "sfx" means sound too, needs a sound library and a set of sounds: a choice of its own.

### Buildings, and their set

"we are also of course still missing buildings, which I will certainly handle in another session, but once I have them, we will want to prompt the player for which building skin set they want."

Built 2026-12-25 as a screen of its own after the last pick (step 5 of the card draft, above), not along the top of the draft's screens as first proposed. The board is there only before it, so its buildings are still bars with a name and a price.

**What a building can look like** (`cards::pictures`). Henry, 2026-12-25: "I think we should just let people select each building separately for now among buildings of that size. Maybe add a condition that one of the units related to it should match the building type?" So:

- **Its size** is what the building is, not what it looks like: 4x3 for the Hall and what trains a big walker, 3x3 for what trains nothing, 3x2 for what trains anything else, 2x2 for the Depot and what trains only fliers (`BuildingRole` in [`art.rs`](../crates/sim/src/art.rs)). It can have any picture of that size but a tower's, whatever that was drawn for, so what's chosen never changes a match.
- **The condition**: the picture's set has to be one of its units'. Those are the ones it trains, opens or has research for. *Claude's reading:* the Hall and the Depot have to do with every unit in the deck, as the workers are only ever amphibians or dinosaurs and a Depot trains nothing.
- **Where none of its units has a picture that size** (robots alone in a 3x2 building: the robots have none), it can have every picture of the size.
- **The one it has to start with** is from the set of the most of its units, and the opponent's buildings keep theirs.

Over 200 decks drafted by chance on each setup, the pictures a building has to choose from:

| | Mean | Only one |
|---|---|---|
| Hall | 6.4 to 6.7 | never |
| Depot | 9.2 to 9.7 | never |
| Workshop | 3.5 | never |
| Dens | 3.0 to 5.0 | 0 to 12% |
| Lairs | 2.2 to 3.8 | 4 to 32% |
| Sanctums | 1.6 to 2.2 | 22 to 62% |

No creature a card has is a Holoplayer yet, so with the condition none of the Holoplayers' three buildings can be chosen until some are.

### Attacks and abilities that stand still

"I think we might need to add movement-locked frames for most unit actions. it seems that sometimes units can jiggle themselves around and do attacks/abilities at the same time, which further hurts readability of the battle (and therefore hurts fun)"

Measured (`how_far_units_move_mid_swing`, ignored in the ordinary run). Four battles between drafted decks, the newest bot on both sides, counting from an attack's start to its strike or launch, the frame its sprite times it by:

| | Swings | Moved over 1 px | Over 4 px | Over 8 px | Median | 90th | Most |
|---|---|---|---|---|---|---|---|
| Melee | 1,789 | 52% | 40% | 28% | 2 px | 26 px | 57 px |
| Ranged | 14,810 | 45% | 35% | 25% | 1 px | 22 px | 107 px |

No unit starts an attack while walking, but a quarter of them move more than a quarter of a tile before it lands. Of those that moved more than 8 px, most walked during the wind-up (80% of the melee ones, 85% of the ranged), on a move or a chase; the rest were pushed by other units. Melee hits only land if the target is still in reach. A ranged shot leaves however far its thrower has walked since it started: free kiting during the wind-up, a rule gap of its own.

*Proposals:*
- A unit stands still from an attack's start to its strike or launch; a move ordered meanwhile waits for it, and the tactical layer knows it does.
- Perhaps through the rest of the attack's frames too, unless the player orders it away. To decide: it's slower, but reads better.
- An attacking unit isn't pushed by its own side's units, as a unit holding position isn't.
- Abilities get cast frames and stand still the same way. That's an animation for every sprite, so it comes with the projectiles and effects above.
- What it costs: kiting gets dearer, so ranged units lose some damage while moving, and the bots' fights and every league result change. A league before and after, to see by how much.

Decided (Henry, 2026-12-20), to the strike: "Yes, to the strike, so sprites will have another way in which they slightly affect balance, which is OK." And for abilities: "I intend the special animation to be used for abilities. In some cases the melee or ranged one may be more appropriate, I'll leave that to you to make your best attempt at figuring that out." *Claude's rule* for that is M7 below.

**Built** (2026-12-20). Shown the dinosaur fight with it and asked whether it reads better, Henry: "Reads better".
- A unit stands still while an attack is under way, from its start to its strike or launch (the last of a burst's), and while it casts. An order given meanwhile waits for it (`combat::Fighter::rooted`).
- Every ability but healing, transformations and passives is cast. The unit plays its sprite's animation by M7's rule, at the animation's own speed, and the ability takes effect at its frame and is paid for then. A cast at a hit's reach misses if its target has stepped away, as a melee hit does; one that can't be paid for by then does nothing. A cast waits for an attack under way to strike first (`combat::Casting`, `abilities.rs`).
- Healing is a channel, not a cast: the healer already stood still to heal, and now plays its special animation over and over while it does.
- The newest bot's tactical layer (v4's, which runs the player's units too) counts the wait before stepping back between shots, doesn't cast at what another of its casters is already casting at, and leaves a caster alone until it has cast. The older bots play as they did: with the new rule switched off, their thirteen recorded matches came out the same.
- The client draws casts and healing. A walk already ended an attack's animation only once its strike frame had shown.
- M2 as proposed, a unit standing still to strike not pushed at all, made walls of units shooting: those walking up behind them queued in a line. A Lurker against 8 Marines, which the Marines won with all 8 left, they won with 2, and Valkyries beat 9 Mutalisks from 44 of 49 start places rather than 30. So it gives way as a stopped unit does instead, a quarter of a push, and all six of those fights come out as they did.

Measured again (`how_far_units_move_mid_swing`, four battles between drafted decks, the newest bot on both sides):

| | Swings | Moved over 4 px | Over 8 px | 90th | Most |
|---|---|---|---|---|---|
| Melee | 3,035 | 27% (was 40%) | 11% (was 28%) | 9 px (was 26) | 42 px (was 57) |
| Ranged | 16,191 | 22% (was 35%) | 8% (was 25%) | 8 px (was 22) | 42 px (was 107) |

What's left is all pushing, since a unit can't walk before its strike: a crowd standing to shoot is shoved by those walking through it. Before, pushing moved 4 to 5% of attacks over 8 px; now it's 8 to 11%, since units that used to walk off now stand in the crowd. Not pushing them at all would end it, and bring back the walls.

A league before and after (`tools league --bots v4 --dir data/teams`: every pair of the 17 teams four times, 544 matches, bot v4 on both sides), each team's share of its matches won:

| Team | Before | After |
|---|---|---|
| Bombard | 94% | 88% |
| Bulwark | 73% | 63% |
| Covenant | 69% | 74% |
| Footmen | 44% | 41% |
| Gleaners | 25% | 23% |
| Ironclads | 41% | 32% |
| Legion | 41% | 50% |
| Longbows | 56% | 62% |
| Phalanx | 59% | 59% |
| Raiders | 62% | 41% |
| Reapers | 3% | 5% |
| Shades | 72% | 69% |
| Skyfleet | 69% | 74% |
| Swarm | 3% | 3% |
| Tide | 46% | 65% |
| Titans | 47% | 59% |
| Zealots | 48% | 42% |

- Raiders, the fast team that hits and runs, fell from 62% to 41%. *Claude's read*: stepping back between shots got dearer.
- Tide, all melee, rose from 46% to 65%. *Claude's read*: melee hits land now where they used to be pushed off.
- Titans rose from 47% to 59%, about twice what chance is worth.
- The rest moved within chance, about 6 points either way.
- Stalled matches went from 14 to 22, most of them Bombard's.
- Wins by start and by player stay within chance, before and after.

Deck matches (`tools cards 24`: two drafted decks a match, bot v4 on both sides):

| | Player 1 won | Player 2 won | Minutes, on average |
|---|---|---|---|
| Before | 14 | 10 | 12.0 |
| After | 19 | 5 | 11.7 |
| After, each player holding the other's deck (`--swapped`) | 7 | 17 | 11.8 |

- 5 of the 24 changed hands, all to player 1.
- With the decks swapped, 20 of the 24 went to the same deck both ways. So the lean was in the decks drawn, not the players' numbers: over the 48 matches player 1 won 26.

Played beside their images (`tools mirror --seconds 1200 --seeds 3`), 112 of the 114 whole matches were their images' to the end. The other two parted at a tie the game broke by the compass, now mended (`maps/README.md`, "Found while drawing them", 3s), and with it all 114 are. The league and deck matches above were played before it was mended. With the players' numbers exchanged (`tools mirror --exchanged`), every match is the same as before until the sides meet.

### Item by item

Henry: "Please break this new list down into a list of more specific design additions/changes". The letters are for referring to them. Bold marks what's for Henry to decide; everything else is *Claude's proposal* unless it says it was decided.

**M. Standing still to strike** (decided: to the strike). Built 2026-12-20, M2 as a smaller push than proposed; see "Built" above.
- M1. A unit stands still from an attack's start to its strike or launch frame. A move or attack order given in that time waits for it. After the strike, walking can still cut the rest of the animation short, as now.
- M2. While a unit stands still to strike, other units don't push it (*proposal*; pushes caused 15 to 20% of the big moves). Built instead as: it gives way as a stopped unit does, since not at all made walls of units shooting.
- M3. The tactical layer and its tried fights (`fight::ask`) know about the wait, so they don't give orders a unit can't follow yet.
- M4. The client never draws an attack on a walking unit.
- M5. How long a sprite takes to strike now changes how much its unit is worth. Henry: that's OK, so the points don't price it. Run a league before and after, and `tools mirror`, to see how far the results move.
- M6. Abilities get a cast: the unit stands still from the cast's start to the frame where it takes effect. Today an ability takes effect at once, with no animation.
- M7. Which animation a cast plays, *Claude's rule* (Henry left it to me):
  - **special** (takes effect halfway, as a special attack lands): anything on the caster or around it, such as stim, invisibility, a buff on itself, an aura, blink or far vision; and help for allies, such as heal, defensive matrix or a buff on others;
  - **ranged** (takes effect at the launch frame, sent as a projectile): anything sent at an enemy or a spot, such as lockdown, EMP, clouds, spell attacks or mana burn;
  - **melee** (takes effect at the strike frame): anything cast on an enemy within a tile, such as a short-range deathtouch;
  - **no cast**: passives such as detection, lifelink and supply. Build and gather keep the work animation, transform keeps its morph, and attacks that cost mana or health play the attack's own animation.
- M8. A cast plays at its animation's own speed, so cast time varies by sprite too.

**P. More axes for the palettes**
- P1. Creature defenses in steps of 5 (in `data/cards/cards.toml`), still with no creature bare. Built 2026-12-21 by Claude's rule (above, "The creatures"): which kinds by role as before, how much by the body. Ten creatures changed (toad 10/15/0, axolotl 0/0/25, beetle 0/45/0, tree frog 0/10/15, bullfrog 15/15/0, raptor 0/35/0, buggy 0/25/15, triceratops 45/20/0, pterosaur 0/15/25, megabeast 35/35/0); the ostrich, salamander, stag beetle and robot already fit. The cards move by a few percent (the Wild Beetle's uncommon has 79 health where it had 84). Iron's plate got more out of the higher defenses, 19.6% of its card, so it's +20 now (+25), which `tune` gives for 15%. The same 24 deck matches all end, 13 to 11, in 12.3 minutes with 270 units lost a match, from the tilt's 11.3 and 212. The towers' wind-up and flying shots came in between the two runs as well, so this doesn't say which of them made the matches longer, or whether it's chance.
- P2. Palettes that move defense from one kind of attack to another rather than only add it ("Shelled": +30 against ranged, −10 against special). Built 2026-12-21 as Shelled, the trait `shift` (a number for each kind of attack, added after the tilt). At +30 it took 9.2% of its card; +40 is the five nearest `tune`'s 41 for 15%, and takes 14.4%. With its tilt toward defenses (+10 each), a Shelled card has 50 more against ranged than its Wild card and the same against special, up to the 90 that's the most: the Shelled beetle is at 90 against ranged at every rarity (45, +10, +40), the raptor at 85, the stag beetle at 75. Its card pays for it: the uncommon Shelled beetle has 65 health and 11 damage a second where the Wild one has 79 and 13. 24 deck matches with it in the drafts (58 cards, in 36 of the 48 decks) all end, 11 to 13, in 13.2 minutes with 281 units lost a match. Shown the Shelled beetle, triceratops and toad beside a Wild beetle, Henry, 2026-12-21: "Looks right". It went to +45 the same day, when the new abilities (N7) moved the creatures' prices and +40 had come down to 12.1%; at +45 it takes 14.7%.
- P3. Detection within every deck's reach, before any invisibility comes in. *Proposal:* the Hall detects around itself. Nothing in a deck detects today, and the bot answers invisibility by building detectors that the card base doesn't have. Built 2026-12-20: the Hall sees invisible units within its sight (10 tiles; `data/cards/base.toml`). The points price it, so what a deck starts with besides its workers comes to 116, from 96, under the 120 the rules allow. No card is invisible yet, so no match changes. Taken off again 2026-12-21, with Veiled drafted (Henry: "remove detection from the default halls"): only the Watchful cards detect now, so a deck without one sees a Veiled unit when it attacks and not before.
- P4. A palette that detects ("Watchful"). *Drafted* 2026-12-21, from uncommon: seeing the invisible is 25 points at any size, 20% of an uncommon card and 12% of a rare, and it would be 34% of a common. A drafted deck has one 35% of the time.
- P5. An invisible palette, Veiled: invisible until it attacks, as all invisibility is. Claude had asked whether it should be always invisible "as the game has it now", which was wrong; Henry, 2026-12-20: "if I recall correctly we decided a long time ago that attacking always breaks invisibility". It was decided on 2026-12-05 ("attacking breaks invisibility", design.md) and the game does it. *Drafted* 2026-12-21, from uncommon: it costs about 21% of the card (25% at common), more than an adjective's 15%. It hides again 10 seconds after it was seen, and its units hide whenever nothing is in their reach. Against the same deck in Wild it lost all twelve bot matches, which is as it should be (Henry: "veiled losing to wild doesn't sound like something to debug, I honestly couldn't imagine it any other way?"): it's for choosing fights, which the bot doesn't plan. How it looks is in [combat-effects.md](combat-effects.md).
- P6. A cheaper palette, Lost (first "Thrifty"). Decided 2026-12-20 as "The algorithm", 5: every other card costs 25% above the lowest price, and Lost the lowest. Built, with Henry's name and colours.
- P7. A quick-training palette, Ready: half its rarity's build time, shown on the card; the one exception to build time by rarity. Henry, 2026-12-20: "Instead of "Quick" let's do "Ready" - quick is too similar to swift. And if you need an ability name, "Battle ready," or "Rapid deployment."" *Drafted* 2026-12-21 as "Rapid Deployment", with its seconds: half the time, or the least the points rules allow a unit so strong (8 or 9 s of 16 at common, 12 to 15 of 24 at uncommon, 19 to 24 of 32 at rare; 23 to 25 at rare since rares are stronger). It takes about 10% of the card.
- P8. A climbing palette, for walkers only. The beetles and the robots have no jump animation, so they'd need jumps drawn or never get this palette. Henry, 2026-12-20: "can some sprites get climb on their own? It seems only one palette having climb is not quite enough." Claude counted eight that could, the walkers with jumps drawn (toad, axolotl, ostrich, bullfrog, salamander, raptor, triceratops, megabeast), and offered five of them climbing by themselves. Henry: "I think you might be forgetting the the flyer transform animation can be used to jump but I'm good with having those 5 be able to learn to climb. Some when uncommon some only when rare?" So:
  - The five learn to climb at a rarity, as a creature's abilities come: the toad, salamander and raptor from uncommon (small, or climbers and leapers by nature); the bullfrog and axolotl only at rare (heavy, and a swimmer). Claude's split; Henry: "Use that split". Built 2026-12-20 (`climbs_from` in the creatures' data): a climber pays for it out of its health and damage, as the points price climbing, and its card shows a ledge beside its size. The same 24 deck matches as with Lost (the same decks drawn) all still end: player 1 won 13 and player 2 11 again, in 12.2 minutes on average with 246 units lost a match, where it was 11.1 and 194 before climbing.
  - Nimble gives climbing to any walker that doesn't climb by itself at that rarity: one with jumps drawn, or one with a flying form, whose take-off and landing make its hop up a cliff (the beetle, stag beetle and robot). Only the buggy can't. *Drafted* 2026-12-21: it takes about 9% of the card. (Since 2026-12-25 matches play the jump, those three on their wings: [`units.md`](units.md), "Movement".)
- P9. A far-vision palette: +4 sight. (An active far sight is N6.) *Drafted* 2026-12-21, "Keen", about 17% of the card.
- P10. A supply palette. Not for now: "I think supply-providing units will need to wait on new sprites. I don't think it makes sense for any of the current sprites too be supply-providing" (Henry, 2026-12-20).
- P11. Colours. The eight palettes use the eight skin colour pairs, and P2 to P10 add up to eight more. Lost's are Henry's pick (peat, ash). Claude's draft for the other six (Shelled amber and dark, built 2026-12-21, "Looks right"; Watchful azure and gold, Keen teal and pale, Veiled ink and violet, Ready rose and pale, Nimble violet and natural) has been shown to Henry; each comes with its palette.
- P12. A symbol for each new trait, on the card and in the anatomy screen's legend, which will need more room. Shelled's, drawn by Claude and passed by Henry with its colours: a turtle's shell from the side, a dome of scutes on its rim. Its line on the card shows each defense it moves behind the defense's own shield, as on the card's numbers (SHELL, the arrow's shield +40, the star's shield −10). The palettes screen drops a trait's word where the line is wider than its column. The anatomy screen's legend holds ten in two columns of five.
- (Henry, 2026-12-21, after a game with the last five palettes in the draft: "i tried a game and everything seemed to work".)
- P13. Tilt (Henry, 2026-12-20: "I think creatures should also have range and a little bit of speed as part of their tilt, and palettes should have tilt values for health, damage, range, defenses, and (lesser effect) speed too"). Claude asked what tilts a card so far: only the creature's `tough`, its health for each point of damage, and rarity changes nothing. Claude's draft was shown and Henry said "Build it"; built 2026-12-21 as "The algorithm", 2, 3 and 6. The palettes' tilts (*Claude's draft*; ↑ a step toward, ↓ a step away):

  | Palette | Tilt |
  |---|---|
  | Wild, Lost | none |
  | Fiery | damage ↑, health ↓ |
  | Venomous | damage ↑, defenses ↓ |
  | Frost | defenses ↑, speed ↓ |
  | Iron | defenses ↑, health ↑, damage ↓, speed ↓ |
  | Swift | damage ↑, defenses ↓ (hit and run; its trait is speed) |
  | Cursed | range ↑, health ↓ |
  | Mossy | health ↑, damage ↓ |
  | Shelled | defenses ↑, speed ↓ |
  | Watchful, Keen *(to build)* | range ↑, damage ↓ |
  | Nimble *(to build)* | speed ↑, defenses ↓ |
  | Veiled *(to build)* | damage ↑, health ↓ |
  | Ready *(to build)* | none |

  The traits were tuned again for it, rounded for the face: splash 0.44, poison 0.37, slow 50/25, regrow 3%; plate stays +25, in fives as defenses are, so Iron takes 16.7%. A Cursed melee card gets nothing for its range step, so it leans to damage over health. A trait's share comes out of the range and speed that grow, as well as health and damage, so a Lost card shoots a little shorter than a Wild one. The same 24 deck matches as before all end: player 1 won 15 and player 2 won 9, within chance; 11.3 minutes and 212 units lost a match, from 12.2 and 246. Shown four uncommon triceratops (Wild, Fiery, Iron, Frost), Henry, 2026-12-21: "looks right to me".

**S. Setups** (what a deck's cards go in: "the sockets", as Henry puts it. In the code a *socket* is only a template's, in the Sockets mode, and these are a deck's *setup* and its *places*)
- S1. *(Built 2026-12-21.)* A setup in the data: its buildings, the places under each (by rarity and by kind: unit, research, transformation or supply), and the order of the picks. Today's base becomes the first setup.
- S2. A supply setup: no Depot, and a supply place under the Hall.
- S3. *(Built 2026-12-21: Workshops, with the places in a building of their own.)* A research setup: research places inside the buildings.
- S4. *(Built 2026-12-21: Changers.)* A transformation setup: places that hang off unit places.
- S5. *(Built 2026-12-21: chosen at the start.)* **Henry's call:** how a deck gets its setup: chosen at the start, drafted as a pick, or left to chance.
- S6. *(Built 2026-12-21 for the five there are.)* The board draws every setup: places inside buildings, places hanging off places by a TURNS INTO wire, and a second row when the first fills.
- S7. *(Built 2026-12-21 for research and transformations.)* Only cards that fit a place are offered for it: supply cards for a supply place, and for a transformation place, cards some unit in the deck can turn into.
- S8. *(Built 2026-12-21 for the decks.)* Every building's size matched to its picture. The decks' Depot went from 3x3 to 2x2 on 2026-12-21 (Henry: "the depots are 3x3 but they should be 2x2 (the art is 2x2)"), and the rest wait for this: "just the decks. the other buildings are weird too so we can fix them when we do the full socket-based draft rule set". What the pictures are drawn for: Hall 4x3, supply pod, extractor, roost and towers 2x2, warren 3x2, beast den 4x3, observatory 3x3. The decks' Den, Lair and Sanctum are 4x3 whichever of the warren, roost and beast den they're drawn as; fifteen of the older teams' supply buildings are 3x3, and Terran's is 3x2.

*Claude's draft of the setups*, 2026-12-21. Henry: "Build them", so One path, Two paths and One hall are built (S1, S5, S6 and S8, above), then Workshops with the research cards (S3), and Changers with transformations (S4, T). Of the screen to choose one and the two new boards: "Looks right". The picture is [`mockups/socket-setups.png`](mockups/socket-setups.png), at the draft's prices.

Two rules hold for every setup:

- **The same twelve places**: six commons, four uncommons, two rares, picked in today's order (a rare, two uncommons, three commons, twice). Only what the places hang from, and what kind of card fits them, changes. So no deck is worth more for its setup.
- **A common is always one building deep, an uncommon two, a rare three.** A card's points count how deep it is, so at another depth the same card would be another unit.

| Setup | What it is | What it asks for |
|---|---|---|
| **One path** | Today's: Den 100, Lair 150, Sanctum 200 and 50 | built |
| **Two paths** | Two of each building, side by side, each path with three commons, two uncommons and a rare: Den 50, Lair 60, Sanctum 100 and 20. Each half of the draft fills one path. In the match, which one to climb first is the choice | built |
| **One hall** | The Hall trains every card. A small Den 75, Lair 100 and Sanctum 150 and 50 only open them up. More army at once means more Halls, which cost 125 here, not 96 | built |
| **Workshops** | One path, with a Workshop (75, needs the Den) beside it for three research cards: five commons, three uncommons and a rare to train, and a research of each rarity | built |
| **Changers** | Two uncommons and both rares are forms: they hang off a unit that turns into them, two under commons (once there's a Lair) and two under the trained uncommons (once there's a Sanctum). The buildings cost what One path's do | built |

- In Changers the form is picked before the unit under it, since the rarer card comes first in the order; the three cards offered for that unit's place are then ones that can turn into the form (T2). So eight of its twelve rounds are for one or the other, as Henry asked ("I assume we want to have specific draft rounds where we pick from units that can be upgraded from and to?"), and Workshops has three for research:

  | Pick | Round |
  |---|---|
  | 1, 7 (rare) | what something changes **into** |
  | 2, 8 (uncommon) | what changes: only cards that can become pick 1, or 7 |
  | 3, 9 (uncommon) | what something changes **into** |
  | 4, 10 (common) | what changes: only cards that can become pick 3, or 9 |
  | 5, 6, 11, 12 (common) | any card |

  The line along the top says which kind a round is: the change's symbol and FORM, or BECOMES and the card picked already.
- *Supply* (S2) stays out until there are sprites for it; One hall is where it would go, with no Depot and a supply place under the Hall.
- *How a deck gets its setup* (S5): one of those built, chosen at the start, before the worker, as the worker is. The enemy's is left to chance.
- *Sizes* (S8): a building takes the size of the picture it's drawn as, by the rule there is for choosing it: 2x2 if everything it trains flies (the roost), 4x3 if it trains a big walker (the beast den), 3x2 otherwise (the warren), and 3x3 if it trains nothing (the observatory: One hall's three).
- *The board* (S6) stays one row of places. Two paths has seven buildings over it, some only as wide as one place, so their prices are under their names. One hall's Hall is over the whole row, with the buildings that open its cards in grey between. Workshops' research places are a group of their own at the end of the row. In Changers the cards that turn into others are at the end of their building's places and the forms at the start of the next's, so the white wires between them go under the row one inside the other; the Lair is over the two it opens (grey wires) and the two it trains (green), and the Sanctum, grey, over the two it opens.

*Tried for the draft*, in matches between two of the newest bot with the same deck, one on today's base and one on the other, over the seven maps, sides taken in turn, 28 matches each (a scratch program, not in the repository):

| Against One path | Won | Lost |
|---|---|---|
| Two paths (60, 75, 125 and 25) | 14 | 14 |
| Two paths, dearer (75, 100, 150 and 35) | 8 | 20 |
| One hall | 14 | 14 |
| A fork: one Den, then two Lairs and two Sanctums (100, 100, 150 and 35) | 8 | 20 |
| The fork, cheaper (100, 75, 125 and 25) | 10 | 17 (one hadn't ended at 40 minutes) |

28 matches tell a shape that's far off from one that's near, not a small lean. That's how the bot plays them; a person may find more in one than it does. The fork is left out: it's Two paths with less to choose.

*Tried again as built*, with each setup against each of the others, 28 matches a pair unless it says so. At the draft's prices One hall was too strong and Two paths too weak:

| | Won | Lost |
|---|---|---|
| Two paths against One path | 9 | 19 |
| One hall against One path | 16 | 12 |
| One hall against Two paths | 23 | 5 |

The buildings' new sizes weren't why (Two paths with every building 4x3 again: 9 to 18). So Two paths' buildings are cheaper now, and One hall's Halls dearer, as they train the army and bring supply and take in what's gathered besides. At today's prices:

| | Won | Lost |
|---|---|---|
| Two paths against One path | 13 | 15 |
| One hall against One path | 13 | 15 |
| One hall against Two paths | 17 | 11 |

**One hall still leads Two paths**, and prices don't seem to be the reason: with Two paths cheaper again (40, 50, 80 and 15) it's 28 to 28 against One path but 14 to 41 against One hall (56 matches each), and a Hall at 150 leaves it 8 to 20. *Claude's guess*, not tried: a Hall can train whichever card answers the enemy, while a west Den has three to choose from. How a person fares with each isn't known yet.

**Since rares and uncommons got stronger** (2026-12-21, "The rares"), the same matches lean much further, and the setups' prices want setting again:

| | Won | Lost |
|---|---|---|
| Two paths against One path | 6 | 22 |
| One hall against One path | 21 | 7 |
| One hall against Two paths | 22 | 6 |

Rares are 21% of what One hall trains there, 9% of One path's and 11% of Two paths'. *Before that:*

One hall also gets the most out of the tree: 13 to 14% of the units it trains are rares and about 30% uncommons, to 5 to 8% and 17 to 20% in the other two.

In 24 matches of the card draft's own kind (two decks by chance, setups too), all ended, in 9 to 16 minutes, 12 on average, 14 won from one start and 10 from the other. The stand-in player that only presses buttons, on each setup at the draft's prices, loses to the newest bot as it did (17 of 18; one hadn't ended at 40 minutes).

*It turned up a problem with the rares*, since dealt with ("The rares", above). On today's base, in those 140 matches, 77% of the units trained were commons, 17% uncommons and 6% rares; in 25 of them that side never made a rare, and it made nine of its twelve cards on average. That's one of his signals that the rules need changing ("Some sockets never get reached or units/researches never get built"). The bot has reason to: for the same money a rare is no better. Each creature's Wild card against a mix of every common, 2,500 resources a side, scored from 0 to 1000 for what it kills and keeps: commons 332, uncommons 309, rares 282. For the same supply it's 381, 588 and 712, but supply is seldom what's short. The cause is in the price: the points rules ask 0.8 resources for each raw point however deep a unit is, so a rare costs as much more as it's stronger, and the 450 matter and 50 energy of buildings under it buy nothing. With the price as it is, a rare would need about 10% more health and damage to match commons for the same money (351), and 20% to be clearly worth the climb (417).

**R. Research cards**
- R1. *(Built 2026-12-21, and R2 to R5.)* A research card: a rarity, points by rarity as a unit's are, and an effect.
- R2. Its effects: a stat up for the deck's cards of one palette, one creature or all of them; or an ability for cards that have none.
- R3. Priced by the points' research rule over the cards it reaches.
- R4. A face of its own, with no creature: the stat's symbol, in the colours of the palette it reaches. Its look is Henry's.
- R5. In a match it's researched at its building, as research is now. The bot researches the ones its deck has.

*Claude's draft of the research cards*, 2026-12-21. Asked whether to build them this way or keep every research to one adjective or family, Henry: "Build them". They are in [`data/cards/research.toml`](../data/cards/research.toml). The draft's picture is [`mockups/research-cards.png`](mockups/research-cards.png).

- *What makes one* (R1): who it reaches, what it does, and a rarity, as a unit card is a creature, an adjective and a rarity.
- *Who it reaches goes by rarity* (R2): a common, one adjective's cards or one family's (amphibians, beetles, dinosaurs, robots: the word already on every card); an uncommon, every card in the deck; a rare, every card, with two effects. It's only offered for an adjective or a family the deck has two cards of already.
- *What it does*: damage, all three defenses, speed, or range (range isn't offered to a deck or a group that mostly fights in melee).
- *Its points* (R3) are its rarity's as a unit's are, 25, 62 and 150, in a middling deck; the card's number is fixed, so it's worth more in a deck that has more of whom it reaches. Its price is fixed as well, 25% above the lowest the research rule allows for it by itself in a middling deck:

| | Damage | Defenses | Speed | Range |
|---|---|---|---|---|
| Common, an adjective | +30%: 320 matter, 26 s | +15: 335, 27 s | +25%: 420, 34 s | +40%: 480, 39 s |
| Common, a family | +20%: 235, 19 s | +10: 215, 18 s | +15%: 260, 21 s | +30%: 375, 30 s |
| Uncommon, everyone | +25%: 305, 25 s | +12: 360, 29 s | +15%: 285, 24 s | +35%: 485, 39 s |

| Rare, everyone | |
|---|---|
| Damage +30% and speed +20% | 805 matter, 65 s |
| Damage +30% and defenses +15 | 910, 73 s |
| Defenses +15 and speed +20% | 920, 74 s |

- *Beside a deck's other two researches the price is nearer the lowest*, since the rule counts what they add up to on the same units: about 12% above in the middle of 400 decks drafted by chance, and under it in about a quarter of cases (half the time for a family's armor, four in ten for everyone's, over a third for War paint and War march; hardly ever for everyone's haste or range). In points they come to about 20, 65 to 100, and 195 to 215 there, against a unit card's 25, 62 and 150. The prices are left as Henry was shown them. The faction check, which wants every price at the lowest or over, isn't asked of decks. (`research_prices`, an ignored test, counts it all again.)

- *The setup*, Workshops: One path with a Workshop beside it (75 matter, needs the Den) that holds the three research places, common, uncommon and rare; the uncommon one needs the Lair too and the rare one the Sanctum. Five commons, three uncommons and a rare to train. **Not a place inside each building, as the setups' draft had it**: a building can't train while it researches, so each research would have stopped the army.
- *The draft*: the second round's rare, second uncommon and last common are the research cards, so there are units to choose them for.
- *The face* (R4): the effect's symbol in the window where the creature is, in the adjective's colours, grey for a family, the team's colour for everyone; then who it reaches, how much, how long it takes, and how many of the deck's cards it reaches.

*Tried for the draft*, in matches between two of the newest bot, a deck of twelve units on One path against the same deck with its last rare, uncommon and common taken out for three researches, 28 matches each (a scratch program; the numbers a little under the table's and priced for each deck): with a Workshop, 12 won and 16 lost; with a place inside each building, 15 and 13. So a research is worth about the unit it takes the place of.

*Tried again as built*, a deck drafted on Workshops against the units the same seed drafts on One path, 56 matches each way of playing it. The bot spent all it had on units before research, so it was tried putting the money by for one, once its units that the research helps are worth so many times its price:

| The bot puts money by | Won | Lost | Commons, uncommons and rares researched | Matches with none |
|---|---|---|---|---|
| Never (as it was) | 33 | 22 | 28, 36, 26 | 18 |
| At 4 times the price | 32 | 24 | 27, 45, 31 | 11 |
| At 2 times | 28 | 27 | 25, 46, 32 | 10 |
| At the price (28 matches) | 12 | 15 | 14, 23, 15 | 5 |

So it puts money by at 4 times: as many matches won, and more of the deck used. Fourteen teams with research (the older ones, Terran and Zerg), each against itself, 84 matches with only one side putting money by: 42 won, 38 lost, 4 not over at 40 minutes, and 184 researches to 116. A match in five still sees none.

- **Research goes to the side that's winning already**: 2.5 of the three in a match won and 0.3 in one lost, as the bot researches only while its army at home would win against the enemy's.
- **Workshops leans over One path**, 33 to 22, by less than One hall does.

*Left out*: a research that teaches cards an ability. The research rule prices one for every common at 760 energy, which no one would pay. It needs a rule of its own first.

**T. Transformation cards** *(Built 2026-12-21, with Changers.)* Henry: "Let's finish the five setups", and of what was built: "Looks right".
- T1. A transformation card fills a place hanging off a unit's place. In a match that unit can turn into it, as transformations work now. *Built*: an ordinary card in every way but how it's made. Nothing trains it; the unit under it turns into it once the building it needs is up, one way.
- T2. It's allowed under a unit of the same palette, or one its sprite is linked to. *Built* (`Cards::turns_into`), and *Claude's rules* besides: never into the same creature, a smaller one, or one that costs less of either resource or is trained as fast; and never from the air to the ground, as it could be over a cliff.
- T3. *Built*, in the cards' data and not the sprite's manifest: `form_of` on the buggy (the robot's) and on three new creatures, the flying forms already drawn for the beetle, the stag beetle and the robot. These are only ever offered as forms (`only_form`), so the other setups' cards are the ones they were. Sky Beetle, Sky Stag and Sky Robot: the names, and their numbers, are *Claude's draft*. They have their ground form's abilities, and the Sky Stag shoots its horn.
- T4. *Built, but for the time*: its stats come from its own sprite, palette and rarity, as any card's do, so it's the same unit it would be if it were trained. The change costs the difference between the two cards' prices and takes the difference between their training times: 8 seconds, but 4 between two Ready cards, and 16 from a Ready one to a linked form that isn't. So a form costs what a trained card does in all, and its points come out the same.
- T5. *Built*: the bot turns the deck's units into their transformations. (This said it did so in matches already. It only did for forms that cost nothing and turn back, as a Siege Tank's.) A form's share of the army is trained as the unit under it, and that one is changed once what it needs is up, near a building with no enemy about, a quarter of the army at once at most. Zerg gets Guardians and Devourers by it, but not Lurkers, which take a research as well.
- *In a battle* the button for a change is on the building that opens it, which picks a unit out of the enemy's way, nearest home, since the tactical layer moves them all; and on a unit that's selected, for that one. It's the form's card, small, with the change's symbol and price, as the cards are on the buttons that train them.

*Tried*, two of the newest bot with the same seed's deck on Changers and on One path, 28 matches: Changers won 19 and lost 9, 13.2 minutes on average. A form was made in 27 of them and a rare one in 21; the first rare form was made in 19 and the second in 17. By the numbers it leans over One path as Workshops does, at the same prices, so it's for the evening out of all five. The stand-in player won 1 of 6 on it, against 0 on One path, Two paths and Workshops and 2 on One hall. Zerg, with the bot making its Guardians and Devourers, against Terran without, 28 matches with the bot as it was and the same 28 as it is: 19 won, 8 lost and 1 not over at 40 minutes, and 19 won and 9 lost. So it's no worse for it, and no better.

**N. New abilities.** Each needs a rule in the game, a price in the points, the tactical layer's use of it, a symbol on the card, effects (E) and a cast (M7).
Built 2026-12-21, after Henry passed who gets which (N7): "Looks good. Just to check, when we add for example aura and targetted buffs, we will add versions that are as generalized as reasonable, so that we can also, for example, create equivalent abilities that buff ally's other stats such as damage, speed, defenses, range, etc?" They are: every number below is the ability's own data, so another version is a few lines in `data/cards/cards.toml` (or a row in the ability editor), with its price, its mark on the unit and the bot's use of it coming along.
- N1. Lifelink: an on-hit effect that heals the attacker a share of the damage it deals. *Built* as an effect beside poison, slow and weaken (`lifelink`, a percent). It heals by the health actually lost, off buildings too, after every hit of the tick has landed: it can't save a unit that dies in the same tick.
- N2. Buff, one ability for all of them. *Built* (`buff`) as two choices that don't depend on each other. Who it's on: itself, one ally, an area, or an aura around itself for as long as it lives. What it raises, one or several: damage, attack speed, move speed, range, each of the three defenses, health regeneration. Two buffs that raise the same number don't add up; the higher counts.
- N3. Blink: to a spot in range that the unit could walk or fly to. *Built* (`blink`): it lands on the nearest open tile to the spot, on ground connected to where it stands, so it crosses a gap or a row of units but not a cliff it couldn't walk around.
- N4. Mana burn: on one enemy, it takes up to so much mana and deals as much damage. *Built* (`mana_burn`), as a special attack, so special defense lessens it, with the damage for each mana a number of its own.
- N5. Paid attacks: each attack spends so much mana or health for more damage or an on-hit effect, on by itself while the unit can pay; the player can switch it off. *Built* (`enhanced_attack`). It pays as the attack starts and gets it back if the attack is called off. It never takes the last of a unit's health. With no cost it's just a stronger attack, which is how lifelink is given.
- *How the bot uses them.* It blinks a melee unit onto its target when there aren't more than twice as many enemies there as friends near, and a ranged one away when it's caught or badly hurt; burns mana from whoever has at least 60% of what it can take; casts an area buff when it would help three units, or half of those about; switches a mana attack off when it's saving for a dearer spell, and a health attack off under a quarter of its health and on again over 35%.
- *Prices* (`data/points.toml`). Measured in fights between armies of 3 to 8 (`cargo run --release -p autorts-tools --example lab -- raises`), and set to agree: an aura of attack speed gained 1.25 where it's priced at 1.30, an area of it 0.74 and 0.69. A range aura is priced at 0.45 and gained about nothing in those fights, so its price is a guess.
- N6. Far sight (maybe): reveals a spot far off, for a while.
- N7. The new abilities shared out among the creatures' two in `data/cards/cards.toml`, so each turns up in drafts.
  - *Claude's draft*, passed by Henry 2026-12-21 ("Looks good") and built. Seven of the 28 places are a self-only speed boost and six a slowing cloud, so most of the new ones take those places. Eleven change:

    | Creature | First, from uncommon | Second, at rare |
    |---|---|---|
    | Toad | **Gorge**: lifelink, heals 40% of the damage it deals (was Frenzy) | Quake |
    | Axolotl | Mend | Bubble |
    | Beetle | **Piercing Shot**: 5 mana a shot for 40% more damage (was Volley) | Boulder |
    | Ostrich | **Dash**: blink 4 tiles (was Sprint) | Dust |
    | Tree Frog | Lullaby | **Hush**: burns up to 40 mana and deals as much (was a stun on fliers) |
    | Bullfrog | Swallow | **Bellow**: its side within 3 tiles deals 25% more damage for 8 s (was a slow) |
    | Salamander | Wildfire | **Burnout**: burns up to 40 mana and deals as much (was Fire Bolt) |
    | Stag Beetle | Pin | Charge |
    | Raptor | **Pounce**: blink 4 tiles (was a boost, and second) | Eye Beam |
    | Robot | Shield | Surge |
    | Buggy | **Overclock**: one of its side attacks 40% faster for 10 s (was Overdrive, itself only) | Tether |
    | Triceratops | **Bulwark**: an aura, +10 to every defense of its side within 3 tiles (was a shield on one) | **Stampede**: its side within 3 tiles moves 40% faster for 8 s (was itself only) |
    | Pterosaur | Death Ray | Screech |
    | Megabeast | **Shard Edge**: 8 health an attack for 40% more damage (was Tremor) | Shard Storm |

  - *Two numbers changed in the building, Claude's picks.* Bulwark reaches 3 tiles, not the 4 shown to Henry: at 4 it was worth 56 points, 40% of the uncommon card, which left the uncommon Triceratops with less health (372) than its common (375); at 3 it's 39 points, and the uncommon has 422. And Shelled went from +40 to +45 (P2).
  - *Matches with them*, 24 between drafted decks: all end, 12 to 12, in 11.4 minutes on average (the longest 17.2), with 218 units lost a match. Before them it was 15 to 9, 12.3 minutes and 261 units, which 24 matches can't tell from chance.
  - *Mana burn seldom has a target.* A common has no mana, and most of a deck's units are commons. In four matches between decks full of the new abilities, a unit with Hush or Burnout was near an enemy 2,218 times it was looked at, and one of those enemies had any mana 39 times. It's cheap (7 points), so little is lost, but as a rare's second ability it's nearly blank against most decks. Not decided.
  - N6, far sight, left out for now (*Claude's proposal*): Keen gives sight already, and the bot would need a reason to look.
  - Every ability already in the game has its effect drawn ([combat-effects.md](combat-effects.md)), so each new one gets one in the same style when it's built, shown to Henry.
- N8 (built and passed 2026-12-21, "Looks right"). After N1 to N7: a description of each ability when the mouse is over a card that has it. Henry, 2026-12-21, circling the anatomy screen's two lists (the palettes with their traits, and the abilities' symbols): "these parts don't add much. I think what would add more is a description of each ability when you mouse over the card that has it. not right now- let's do that after we implement the new abilities". Both lists are off the anatomy screen, and a palette's trait gets a description too. *Claude's additions:* a worker's line, and the strip in a battle. Tether's says A BIG ENEMY, not a size: big goes by the unit's circle, and the Buggy's is big though its card shows two pips.

**E. Projectiles, effects and sound**
- E1. A list of every ability, on-hit effect and special attack, with what's drawn for it now. Today nothing is drawn but projectiles, beams, flames and invisibility.
- E2. Each gets up to four parts: a flash on the caster, a projectile if something travels, an impact, and a mark on the unit while it lasts.
- E3. All drawn by rule from a few effect sprites recoloured by the palette, with masters drawn in nb-pixel. The looks are Henry's.
- E4. Marks for poison, slow, weaken, stim, defensive matrix, lockdown, healing and buffs.
- E5. Areas drawn on the ground: poison and slow clouds, EMP, auras.
- E6. Splash and regeneration shown.
- E7. **Henry's call:** sound. There's no sound in the game at all. If "sfx" means sound, it needs a sound library and a set of sounds.

**B. Buildings**
- B1. Henry makes the building sets in another session. *(In the game 2026-12-22: amphibian and dinosaur sets beside the beetles', a sprite and two colours chosen for each building in the team designer. The robots' and the Holoplayers' three each came 2026-12-24.)*
- B2 (built 2026-12-25). The draft asks what each of the deck's buildings looks like, as pictures beside the team colours, after the last pick.
- B3 (built 2026-12-25). The match draws the deck's buildings as chosen. (The board comes before they're chosen.)
- B4 (built 2026-12-25). Every setup's buildings can have the pictures of their size from their units' sets, or all of that size where those have none.

**W. To watch**
- W1. How the board copes with each new setup (Henry: "watch how it generalizes").

## Open

- Whether the face and the palettes are right (Henry's to say).
- What the draft's battle is against. It's the bot now, as well as it can play: there's no easier one yet.
- Whether a deck should be able to hold the same creature several times over (it can now: only the very same card is kept out of the offers).
- The battle's other screens still speak in the match's words: a unit selected shows its numbers as text, and the enemy's units seen are written up as text.
- Big creatures at the lower rarities (above).
- How the board shows other setups: transformations hanging off units, more places than fit in a row.
- How a card is won from an opponent, and what a collection is, once there's more to this than one draft and one battle.
