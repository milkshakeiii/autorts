# Units: what's inside a unit rectangle

Henry's decisions of 2026-12-04, compiled. Claude's readings and the gaps Claude noticed are marked as such.

Henry has built creature-building systems a few times before. The attack system below is the one he has used most, and he wants to try it as the base first.

## Health and mana

- **Max health** and **health regen**.
- **Max mana** and **mana regen**.

## Attacks and defenses

- There are three attack types: **melee**, **ranged** and **special** (or magic). Special includes **every area attack**, for now.
- Ranged and special attacks can hit fliers. A ground unit's melee can't.
- Fliers can have a melee attack, but only against other fliers: "air needs melee for air vs. air at least. I don't think we'll allow air to melee attack ground." (2026-12-04)
- Each attack can be **ground only**, **air only**, or both.
- A unit can carry more than one basic attack, for example a ground weapon and an air weapon like Brood War's Wraith or Goliath. This follows from having no limit on abilities.
- Each unit has a **defense** against each of the three attack types.
  - A defense is a **percentage** of the damage it blocks. Henry is torn between percentage and flat (subtracted from each hit), and is starting with percentage.
- An attack has **damage**, **range** and **time between attacks**. It can also have a **minimum range**, inside which it can't hit (like Brood War's sieged tank).
- A **basic attack** is an ability with no mana cost.
- Effects (poison, lifelink and so on) can go on basic attacks. They just need to be priced in.

## Senses and size

- **Sight range** is a stat, and there's fog of war.
- **Size** is a stat.

## Movement

- **Speed**. The walk animation plays faster or slower to match it, so units built with different speeds keep their feet planted (Henry, 2026-12-05; see [`art.md`](art.md)).
- **Movement type**, a list of check boxes:
  - walk
    - climb, which is a sub-box of walk: climbing only makes sense if you can walk;
      - on screen a climber crosses a one-tile cliff with a jump (art test, 2026-12-05; see [`art.md`](art.md));
      - the cliff's height is drawn as one tile, so a climber going down also moves a tile south, and going up a tile north. Crossing a cliff that runs north to south is a diagonal move: a tile east or west plus a tile south or north (Henry, 2026-12-05);
      - a cliff facing north hides its face, so it has no row of its own: "north-facing cliffs don't have a blocked-off row" (Henry, 2026-12-05). It's a wall between two tiles, and a climber's jump off it lands just past the edge.
      - **Matches play the jump** (2026-12-25; the rules are in `crates/sim/src/jump.rs`). A climber stands only where a walker does. At a cliff it walks to the edge, crouches, crosses in the air and lands, about two thirds of a second in all for most sprites. Until it's landed it can't strike, cast or change its mind, and it can be hit the whole time. There's no crossing at a cliff's corners. Henry, of the salamander's in a match, once it kept clear of the wall: "Much better, that works now".
      - Where it takes off and lands, and how long it takes, are its sprite's own, from the frames, whatever the unit's speed ([`sprite-format.md`](sprite-format.md), "The jump").
      - *Claude's picks:* the beetles and the flying robot open their wings, beat them a few times over the cliff and land, with the take-off and landing played a frame a tick, so a crossing takes a bit over a second; the buggy hops with its standing picture. A jump counts as a tile more than its distance when a unit looks for the shortest way. One that others keep from the edge for a quarter of a second goes from where it is, so a row of units shooting from the foot of a cliff doesn't hold up those behind.
  - swim;
  - flying, which unchecks the others.
- The maps have Dune 2000 style cliffs and Age of Empires style water.
  - Henry: "this game will only have 1-tall cliffs I think" (2026-12-04).
  - A unit with swim checked turns into a boat on water, the Civilization way (Henry, 2026-12-05, after PixelLab couldn't draw swimming). See [`art.md`](art.md), "Skin sets".
  - *Claude's reading:* cliffs split the ground into high and low levels, and walkers cross between them only at ramps; climbers can also go up and down cliffs. Water is lakes, rivers and sea that only swimmers enter. A unit with only swim checked stays in the water, like an Age of Empires ship. Fliers ignore all of it.

## Abilities

- To start, a basic system: you choose from a few options. Henry's examples:
  - lifelink
  - poison
  - damage based on a percentage of max health ("deathtouch"); not an instant kill (2026-12-05)
  - blink
  - healing
  - an area-of-effect attack; splash damage can fall off toward the edge (2026-12-05)
- More ability options, from the Brood War spells, in order of priority:
  - slow (Ensnare);
  - a boost that costs mana, health, or both (a generalized Stim Pack);
  - then perhaps draining mana in an area (EMP) and a temporary damage-absorbing shield on an ally (Defensive Matrix);
  - then perhaps freezing a unit (Lockdown), under a condition the player picks: ground units, air units, water units, units with low mana, or big units.
- A unit can have a **limited lifetime**, after which it dies (like Brood War's Broodlings). Henry, on minimum range and limited lifetime: "decent additions to fundamental-ish abilities."
- Henry "could see abilities that trigger on death or on kill". "Dies when it hits" isn't a high priority.
- Abilities other than basic attacks cost mana.
- The player chooses each ability's numbers, and every choice is priced.
- A unit can have a **build ability**. How the building gets built (the worker stays until it's done, starts it and leaves, or is used up) is a property of that ability.
- Units can have a **repair ability**. Not needed for now: "we have heal" (2026-12-05).
- Fliers can be workers, with build and gathering abilities: "I want air workers to be possible." (2026-12-04)
- Every ability that's used has a **cooldown**, and it counts toward the ability's point cost (2026-12-05).
- No friendly fire: area attacks and area spells hurt only enemies (2026-12-05).
- Units can have a **gathering ability**, with numbers the player sets. Gathering both resources takes two gathering abilities, one for each. Buildings can also be set up in their data to work like gas extractors. Its kinds:
  - **one-per-node** gathering, or **multiples-ok** gathering;
  - **instant-deposit** gathering, or **carry-it-back** gathering.
- When the player builds a unit that can gather both resources, they choose whether it gathers matter or energy. They can change that later, as an option when the unit is selected. A unit that gathers only one resource needs no choice.
- The AI micromanages workers: it can fight with them or have them run from danger.
- When the player places a building, the bot sends a worker to build it.

## Cost

- The classic two resources, as Henry proposes it (with a question mark): one resource pays for raw, ability-less stuff. Units with special abilities automatically get part of their cost funneled into the second resource.
- The two resources are **matter**, concentrated in groups like Brood War's minerals, and **energy**, more scattered about but still not uniform across the map. Henry chose to try his rule for the first factions.
- The team-value rules ([`team-value-rules.md`](team-value-rules.md)) also use each unit's build time and supply.

## Start of a match

- **Number in play at start**: how many of this unit a faction starts the match with, such as its starting workers.

## Supply

- There is a supply feature, as in the classics.
- A unit uses supply, and it can also provide supply, like a Zerg overlord.

## Wires (from earlier decisions)

- A unit rectangle is wired to the building that trains it, to the unit it can turn into, and from any summoning ability to the units it summons.

- No limit on how many abilities one unit can carry. That "can wait until we see a need for it."

## Invisibility and detection

- v1 has invisibility (cloak) and detection.
- There's one kind of invisibility (2026-12-05): "It's mana cost and duration or permanence is variable, and attacking breaks invisibility. Just that for now." "Faithfulness to BW is not really the goal here." Brood War's Cloak and Burrow are both this one ability.
- Buildings can detect too (see [`buildings.md`](buildings.md)).
- Invisibility breaks when the unit attacks. "That makes it slightly less punishing if you don't want to have to put detection into every army."
