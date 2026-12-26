# Zerg (modeled on Brood War's Zerg): draft 2

> **For testing only** (Henry, 2026-12-24: "that's just for testing, it isn't a final game feature"). Zerg is a test faction, not part of the game.
>
> **Superseded by [`../data/test_factions/zerg.toml`](../data/test_factions/zerg.toml)** (stage 1, 2026-12-04). The data file is now the source of truth, with research costs and times and every ability's numbers filled in. These tables are kept for reading and aren't updated any more.

Claude's draft for Henry's review. The numbers are Brood War's, from Claude's memory and approximate, converted with the conventions in [`factions.md`](factions.md). Nothing here is decided until Henry reviews it.

Not modeled: larvae (the Hatchery trains directly, 3 at once), creep, the Creep Colony, the Nydus Canal, the Scourge and Infested Terran ("dies when it hits"), Overlord transport, Dark Swarm and Consume.

Every Zerg unit and building regenerates 0.37 health a second, as in Brood War.

Changes in draft 2 (Henry, 2026-12-04: add planned abilities to units that should cost energy):
- **Hydralisk:** its spines poison.
- **Guardian:** its acid slows.
- **Queen and Defiler:** Ensnare and Plague without research.
- **Ultralisk:** its attack cleaves, as an area attack.
- **Devourer (stage 1):** its acid spores hit only its target for now, so its attack is ranged rather than special. It weakens the target's defenses and slows its attacks, stacking. As an on-hit effect, that keeps it at Brood War's 150/50 under the cost rule.
- **Drone:** gathers multiples-ok and instant-deposit, so the demo exercises both kinds of gathering (Henry: "let's make the demo exercise both types of resource gathering"). Terran keeps Brood War's one-per-node, carry-it-back gathering. The rates and the cap of 3 Drones a node are Claude's placeholders. The rates were 0.6 matter and 0.4 energy a second; in stage 3 they went to 1.2 matter and 1.6 energy, so a Drone earns about what an SCV does (about 70 matter a minute, and about 290 energy a minute for three at an Extractor).
- **Drone:** can swim, so it can gather the matter in the demo map's lake (Henry: "let's make Zerg Drones swim"). With instant-deposit gathering it needs no dropoff nearby.

## Units

| Unit | Health | Regen /s | Mana (start / max) | Defenses % (melee / ranged / special) | Speed (tiles/s) | Movement | Sight | Size | Supply |
|---|---|---|---|---|---|---|---|---|---|
| Drone | 40 | 0.37 | - | 0 / 0 / 20 | 3.7 | walk, swim | 7 | 1 (small) | 1 |
| Zergling | 35 | 0.37 | - | 0 / 0 / 20 | 4.1 | walk | 5 | 1 (small) | 0.5 |
| Hydralisk | 80 | 0.37 | - | 0 / 0 / 10 | 2.7 | walk | 6 | 2 (medium) | 1 |
| Lurker | 125 | 0.37 | - | 10 / 10 / 20 | 4.3 | walk | 8 | 2 (medium) | 2 |
| Lurker (burrowed) | 125 | 0.37 | - | 10 / 10 / 20 | 0 | - | 8 | 2 (medium) | 2 |
| Mutalisk | 120 | 0.37 | - | 0 / 0 / 20 | 5 | fly | 7 | 1 (small) | 2 |
| Guardian | 150 | 0.37 | - | 20 / 20 / 20 | 1.9 | fly | 11 | 3 (large) | 2 |
| Devourer | 250 | 0.37 | - | 20 / 20 / 20 | 3.7 | fly | 10 | 3 (large) | 2 |
| Queen | 120 | 0.37 | 50 / 200 | 0 / 0 / 10 | 5 | fly | 10 | 2 (medium) | 2 |
| Defiler | 80 | 0.37 | 50 / 200 | 10 / 10 / 20 | 3 | walk | 10 | 2 (medium) | 2 |
| Ultralisk | 400 | 0.37 | - | 10 / 10 / 10 | 3.8 | walk | 7 | 3 (large) | 4 |
| Overlord | 200 | 0.37 | - | 0 / 0 / 0 | 0.6 | fly | 9 | 3 (large) | 0 |
| Broodling | 30 | 0.37 | - | 0 / 0 / 20 | 4.5 | walk | 5 | 1 (small) | 0 |

| Unit | Attacks (type, damage, seconds between, range in tiles, targets) | Abilities |
|---|---|---|
| Drone | melee, 5, 0.92, melee, ground | Build (used up); Gather matter: multiples-ok (up to 3 Drones a node), instant-deposit, 0.6 a second; Gather energy: at an Extractor, multiples-ok (up to 3), instant-deposit, 0.4 a second; Burrow (research) |
| Zergling | melee, 5, 0.34, melee, ground | Burrow (research) |
| Hydralisk | ranged, 10, 0.63, 4, both | Poison: its spines poison the target; Turns into Lurker (research); Burrow (research) |
| Lurker | none | Turns into Lurker (burrowed) |
| Lurker (burrowed) | special, 20, 1.55, 6, ground (area: a line of spines) | Burrowed (invisibility): free, until it attacks; Turns back into Lurker |
| Mutalisk | special, 9, 1.26, 3, both (area: bounces 9, 3, 1) | Turns into Guardian or Devourer |
| Guardian | ranged, 20, 1.26, 8, ground | Slow: its acid slows the target |
| Devourer | ranged, 25, 4.2, 6, air | Weaken: its acid spores lower the target's defenses and slow its attacks, stacking |
| Queen | none | Ensnare: 75 mana, slows in an area; Spawn Broodling: 150 mana, deathtouch (50% of max health) on a ground unit, summons 2 Broodlings (research) |
| Defiler | none | Plague: 150 mana, poison, 300 damage over time in an area, can't kill; Burrow (research) |
| Ultralisk | special, 20, 0.63, melee, ground (area: cleaves nearby enemies) | - |
| Overlord | none | Provides 8 supply; Detection |
| Broodling | melee, 4, 0.63, melee, ground | - |

| Unit | Cost in Brood War (minerals / gas) | Cost under Henry's rule (matter / energy) | Build time (s) | Made at | Requires | Notes |
|---|---|---|---|---|---|---|
| Drone | 50 / 0 | 50 / 0 | 12.6 | Hatchery | - | Starts: 4 |
| Zergling | 25 / 0 | 25 / 0 | 8.8 | Hatchery | Spawning Pool | One zergling, half of Brood War's pair |
| Hydralisk | 75 / 25 | 75 / 25 | 17.6 | Hatchery | Hydralisk Den |  |
| Lurker | 50 / 100 | 110 / 40 | 25.2 | turns from Hydralisk | Lair | Can't attack until burrowed |
| Lurker (burrowed) | 0 / 0 | 0 / 0 | 1.3 | turns from Lurker | - | Can't move |
| Mutalisk | 100 / 100 | 100 / 100 | 25.2 | Hatchery | Spire |  |
| Guardian | 50 / 100 | 110 / 40 | 25.2 | turns from Mutalisk | Greater Spire |  |
| Devourer | 150 / 50 | 150 / 50 | 25.2 | turns from Mutalisk | Greater Spire |  |
| Queen | 100 / 100 | 150 / 50 | 31.5 | Hatchery | Queen's Nest | No attack |
| Defiler | 50 / 150 | 150 / 50 | 31.5 | Hatchery | Defiler Mound | No attack. Loses Dark Swarm and Consume |
| Ultralisk | 200 / 200 | 300 / 100 | 37.8 | Hatchery | Ultralisk Cavern |  |
| Overlord | 100 / 0 | 100 / 0 | 25.2 | Hatchery | - | Starts: 1. No transport in v1 |
| Broodling | 0 / 0 | 0 / 0 | 0 | summoned by Queen | - | Lives 30 s, like Brood War's timed life |

## Buildings

| Building | HP | Build time (s) | Cost (matter / energy) | Size (tiles) | Vision | Supply | Trains | Requires | Research | Notes |
|---|---|---|---|---|---|---|---|---|---|---|
| Hatchery | 1250 | 62.5 | 300 / 0 | 4×3 | 10 | 1 | every Zerg unit, 3 at once | - | Burrow; Pneumatized Carapace (Overlord speed, needs Lair); Antennae (Overlord sight, needs Lair) | Resource dropoff. Starts: 1. Trains directly, no larvae |
| Lair | 1800 | 90 | 150 / 100 | 4×3 | 10 | - | - | Hatchery, Spawning Pool | - | Was a Hatchery upgrade; now a separate building |
| Hive | 2500 | 125 | 200 / 150 | 4×3 | 10 | - | - | Lair, Queen's Nest | - | Was a Lair upgrade; now a separate building |
| Extractor | 750 | 37.5 | 50 / 0 | 2×2 | 8 | - | - | - | - | On an energy node; up to 3 Drones gather at once, instant-deposit |
| Spawning Pool | 750 | 37.5 | 200 / 0 | 3×2 | 8 | - | - | Hatchery | Metabolic Boost (Zergling speed); Adrenal Glands (Zergling attack speed, needs Hive) |  |
| Evolution Chamber | 750 | 37.5 | 75 / 0 | 3×2 | 8 | - | - | Hatchery | Melee attacks, missile attacks and carapace (3 levels each) |  |
| Hydralisk Den | 850 | 42.5 | 100 / 50 | 3×2 | 8 | - | - | Spawning Pool | Muscular Augments (Hydralisk speed); Grooved Spines (+1 Hydralisk range); Lurker Aspect (needs Lair) |  |
| Spire | 600 | 30 | 200 / 150 | 2×2 | 8 | - | - | Lair | Flyer attacks and carapace (3 levels each) |  |
| Greater Spire | 1000 | 50 | 100 / 150 | 2×2 | 8 | - | - | Spire, Hive | - | Was a Spire upgrade; now a separate building |
| Queen's Nest | 850 | 42.5 | 150 / 100 | 3×2 | 8 | - | - | Lair | Spawn Broodling; Gamete Meiosis (+50 Queen mana) |  |
| Defiler Mound | 850 | 42.5 | 100 / 100 | 4×2 | 8 | - | - | Hive | Metasynaptic Node (+50 Defiler mana) |  |
| Ultralisk Cavern | 600 | 30 | 150 / 200 | 3×2 | 8 | - | - | Hive | Anabolic Synthesis (Ultralisk speed); Chitinous Plating (+20% Ultralisk defenses) |  |
| Sunken Colony | 300 | 15 | 125 / 0 | 2×2 | 10 | - | - | Spawning Pool | - | Attack: ranged, 40, 1.34 s, range 7, ground only. Built directly, no Creep Colony |
| Spore Colony | 400 | 20 | 125 / 0 | 2×2 | 10 | - | - | Evolution Chamber | - | Attack: ranged, 15, 0.63 s, range 7, air only. Detection. Built directly |
