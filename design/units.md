# Units: what's inside a unit rectangle

Henry's decisions of 2026-12-04, compiled. Claude's readings and the gaps Claude noticed are marked as such.

Henry has built creature-building systems a few times before. The attack system below is the one he has used most, and he wants to try it as the base first.

## Health and mana

- **Max health** and **health regen**.
- **Max mana** and **mana regen**.

## Attacks and defenses

- There are three attack types: **melee**, **ranged** and **special** (or magic).
- Each unit has a **defense** against each of the three: a melee defense, a ranged defense and a special defense.
- A **basic attack** is an ability with no mana cost.

## Movement

- **Speed**.
- **Movement type**, a list of check boxes:
  - walk
  - climb
  - swim
  - flying, which unchecks the other three.
- The maps have Dune 2000 style cliffs and Age of Empires style water.
  - *Claude's reading, to confirm:* cliffs split the ground into high and low levels, and walkers cross between them only at ramps. Water is lakes, rivers and sea that walkers can't enter. Each check box adds the terrain it names: climbers can also go up and down cliffs, and swimmers can also cross water. Fliers ignore all of it.

## Abilities

- To start, a basic system: you choose from a few options. Henry's examples:
  - lifelink
  - poison
  - damage based on a percentage of max health ("deathtouch")
  - blink
  - healing
  - an area-of-effect attack
- Abilities other than basic attacks cost mana.

## From earlier decisions

- A unit rectangle is wired to the building that trains it, to the unit it can turn into, and from any summoning ability to the units it summons.
- The team-value rules ([`team-value-rules.md`](team-value-rules.md)) also need each unit's resource cost, build time and supply.

## Not covered yet (Claude's list, for Henry to check)

- **How a defense reduces damage:** a flat amount subtracted from each hit (Brood War's armor), or a percentage (Warcraft III's)?
- **What an attack holds:** its type, damage, range and time between attacks. Can an ability's effect (poison, lifelink and so on) go on a basic attack?
- **Which attack types can hit fliers.**
- **What ability options hold:** their numbers (poison damage and duration, blink range, area radius, heal amount, mana cost, cooldown), and how many abilities one unit can carry.
- **Sight range,** if there's fog of war, and cloak and detection.
- **Size:** how much room a unit takes. That matters for blocking, chokepoints and area attacks.
- **Movement:** can a unit with only climb or only swim checked move on flat ground?
- **Costs:** how many kinds of resources there are.
- **Buildings:** what goes inside a building rectangle.
