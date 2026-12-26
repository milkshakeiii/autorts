# Terran (modeled on Brood War's Terran): draft 2

> **For testing only** (Henry, 2026-12-24: "that's just for testing, it isn't a final game feature"). Terran is a test faction, not part of the game.
>
> **Superseded by [`../data/test_factions/terran.toml`](../data/test_factions/terran.toml)** (stage 1, 2026-12-04). The data file is now the source of truth, with research costs and times and every ability's numbers filled in. These tables are kept for reading and aren't updated any more.

Claude's draft for Henry's review. The numbers are Brood War's, from Claude's memory and approximate, converted with the conventions in [`factions.md`](factions.md). Nothing here is decided until Henry reviews it.

Not modeled: the Dropship (transports), Spider Mines ("dies when it hits"), the Bunker, Comsat Station, Nuclear Silo and lifting off.

Changes in draft 2 (Henry, 2026-12-04: add planned abilities to units that should cost energy, and move the Marine's Stim to another unit):
- **Marine:** no Stim. It stays a plain, matter-only early unit.
- **Firebat:** keeps Stim, now without research.
- **Ghost and Wraith:** cloak without research.
- **Siege Tank:** turns into its sieged form without research.
- **Battlecruiser:** Yamato without research.
- **Goliath:** its air missiles become an area attack.
- **Rounding (stage 1):** energy now rounds halves up, as the data checker does. That moves the Siege Tank and Wraith to 185/65, and the Science Vessel to 160/165.

## Units

| Unit | Health | Regen /s | Mana (start / max) | Defenses % (melee / ranged / special) | Speed (tiles/s) | Movement | Sight | Size | Supply |
|---|---|---|---|---|---|---|---|---|---|
| SCV | 60 | - | - | 0 / 0 / 20 | 3.7 | walk | 7 | 1 (small) | 1 |
| Marine | 40 | - | - | 0 / 0 / 20 | 3 | walk | 7 | 1 (small) | 1 |
| Firebat | 50 | - | - | 10 / 10 / 30 | 3 | walk | 7 | 1 (small) | 1 |
| Medic | 60 | - | 50 / 200 | 10 / 10 / 30 | 3 | walk | 9 | 1 (small) | 1 |
| Ghost | 45 | - | 50 / 200 | 0 / 0 / 20 | 3 | walk | 9 | 1 (small) | 1 |
| Vulture | 80 | - | - | 0 / 0 / 10 | 4.8 | walk | 8 | 2 (medium) | 2 |
| Siege Tank | 150 | - | - | 10 / 10 / 10 | 3 | walk | 10 | 3 (large) | 2 |
| Siege Tank (sieged) | 150 | - | - | 10 / 10 / 10 | 0 | - | 10 | 3 (large) | 2 |
| Goliath | 125 | - | - | 10 / 10 / 10 | 3.4 | walk | 8 | 3 (large) | 2 |
| Wraith | 120 | - | 50 / 200 | 0 / 0 / 0 | 5 | fly | 7 | 3 (large) | 2 |
| Science Vessel | 200 | - | 50 / 200 | 10 / 10 / 10 | 3.7 | fly | 10 | 3 (large) | 2 |
| Battlecruiser | 500 | - | 50 / 200 | 30 / 30 / 30 | 1.9 | fly | 11 | 3 (large) | 6 |
| Valkyrie | 200 | - | - | 20 / 20 / 20 | 4.9 | fly | 8 | 3 (large) | 3 |

| Unit | Attacks (type, damage, seconds between, range in tiles, targets) | Abilities |
|---|---|---|
| SCV | melee, 5, 0.63, melee, ground | Build (stays until done); Gather matter: one-per-node, carry it back, 8 per trip; Gather energy: at a Refinery, one worker inside at a time, carry it back, 8 per trip |
| Marine | ranged, 6, 0.63, 4, both | - |
| Firebat | special, 16, 0.92, 1, ground (area: short cone) | Stim: −20 health, +50% attack and move speed for about 10 s |
| Medic | none | Heal: about 2 health per mana, touch range |
| Ghost | ranged, 10, 0.92, 7, both | Cloak (invisibility): 25 mana, 30 s; Lockdown: 100 mana, range 8, about 40 s; condition: big units (research) |
| Vulture | ranged, 20, 1.26, 5, ground | - |
| Siege Tank | ranged, 30, 1.55, 7, ground | Turns into Siege Tank (sieged) |
| Siege Tank (sieged) | special, 70, 3.15, 12, ground (area; minimum range 2 tiles) | Turns back into Siege Tank |
| Goliath | ranged, 12, 0.92, 6, ground; special, 20, 0.92, 5, air (area: Hellfire missiles) | - |
| Wraith | ranged, 8, 1.26, 5, ground; ranged, 20, 0.92, 5, air | Cloak (invisibility): 25 mana, 30 s |
| Science Vessel | none | Detection; Defensive Matrix: 100 mana, absorbs 250 damage on an ally; EMP: 100 mana, drains mana in an area (research); Irradiate: 75 mana, poison, 250 damage over time in a small area (research) |
| Battlecruiser | ranged, 25, 1.26, 6, both | Yamato: 150 mana, a special attack of 260 damage at range 10 |
| Valkyrie | special, 48, 2.69, 6, air (area: 8 missiles of 6) | - |

| Unit | Cost in Brood War (minerals / gas) | Cost under Henry's rule (matter / energy) | Build time (s) | Made at | Requires | Notes |
|---|---|---|---|---|---|---|
| SCV | 50 / 0 | 50 / 0 | 12.6 | Command Center | - | Starts: 4 |
| Marine | 50 / 0 | 50 / 0 | 15.1 | Barracks | - |  |
| Firebat | 50 / 25 | 35 / 40 | 15.1 | Barracks | Academy |  |
| Medic | 50 / 25 | 55 / 20 | 18.9 | Barracks | Academy | No attack |
| Ghost | 25 / 75 | 75 / 25 | 31.5 | Barracks | Academy, Covert Ops |  |
| Vulture | 75 / 0 | 75 / 0 | 18.9 | Factory | - | Spider Mines left out: they need "dies when it hits" |
| Siege Tank | 150 / 100 | 185 / 65 | 31.5 | Factory | Machine Shop |  |
| Siege Tank (sieged) | 0 / 0 | 0 / 0 | 1.3 | turns from Siege Tank | - | Can't move |
| Goliath | 100 / 50 | 110 / 40 | 25.2 | Factory | Armory | Two basic attacks |
| Wraith | 150 / 100 | 185 / 65 | 37.8 | Starport | - | Two basic attacks |
| Science Vessel | 100 / 225 | 160 / 165 | 50.4 | Starport | Control Tower, Science Facility | No attack |
| Battlecruiser | 400 / 300 | 525 / 175 | 83.8 | Starport | Control Tower, Physics Lab |  |
| Valkyrie | 250 / 125 | 280 / 95 | 31.5 | Starport | Control Tower, Armory |  |

## Buildings

| Building | HP | Build time (s) | Cost (matter / energy) | Size (tiles) | Vision | Supply | Trains | Requires | Research | Notes |
|---|---|---|---|---|---|---|---|---|---|---|
| Command Center | 1500 | 75 | 400 / 0 | 4×3 | 10 | 10 | SCV | - | - | Resource dropoff. Starts: 1. Comsat and Nuclear Silo left out |
| Supply Depot | 500 | 25 | 100 / 0 | 3×2 | 8 | 8 | - | - | - |  |
| Refinery | 750 | 37.5 | 100 / 0 | 2×2 | 8 | - | - | - | - | On an energy node; one worker inside at a time, 8 energy per trip |
| Barracks | 1000 | 50 | 150 / 0 | 4×3 | 8 | - | Marine, Firebat, Medic, Ghost | Command Center | - |  |
| Engineering Bay | 850 | 42.5 | 125 / 0 | 4×3 | 8 | - | - | Command Center | Infantry weapons and armor (3 levels each) |  |
| Missile Turret | 200 | 10 | 75 / 0 | 2×2 | 11 | - | - | Engineering Bay | - | Attack: ranged, 20, 0.63 s, range 7, air only. Detection |
| Academy | 600 | 30 | 150 / 0 | 3×2 | 8 | - | - | Barracks | U-238 Shells (+1 Marine range); Caduceus Reactor (+50 Medic mana) |  |
| Factory | 1250 | 62.5 | 200 / 100 | 4×3 | 8 | - | Vulture, Siege Tank, Goliath | Barracks | - |  |
| Machine Shop | 750 | 37.5 | 50 / 50 | 2×2 | 8 | - | - | Factory | Ion Thrusters (Vulture speed); Charon Boosters (+3 Goliath air range) | Was an add-on |
| Armory | 750 | 37.5 | 100 / 50 | 3×2 | 8 | - | - | Factory | Vehicle weapons and plating, ship weapons and plating (3 levels each) |  |
| Starport | 1300 | 65 | 150 / 100 | 4×3 | 8 | - | Wraith, Science Vessel, Battlecruiser, Valkyrie | Factory | - |  |
| Control Tower | 500 | 25 | 50 / 50 | 2×2 | 8 | - | - | Starport | Apollo Reactor (+50 Wraith mana) | Was an add-on |
| Science Facility | 850 | 42.5 | 100 / 150 | 4×3 | 8 | - | - | Starport | EMP; Irradiate; Titan Reactor (+50 Science Vessel mana) |  |
| Covert Ops | 750 | 37.5 | 50 / 50 | 2×2 | 8 | - | - | Science Facility | Lockdown; Ocular Implants (Ghost sight); Moebius Reactor (+50 Ghost mana) | Was an add-on |
| Physics Lab | 600 | 30 | 50 / 50 | 2×2 | 8 | - | - | Science Facility | Colossus Reactor (+50 Battlecruiser mana) | Was an add-on |
