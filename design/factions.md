# The first two factions, now the test factions

> **For testing only.** Terran and Zerg were the first two teams there were, and they're kept to test the game and its bot with. Henry, 2026-12-24: "that's just for testing, it isn't a final game feature. But the bot should be able to play it well because generality is our goal". They're loaded only where one of them plays: in a test match, in the tests and demos, and against a team from Sockets or Free design, for now ([`test_factions.rs`](../crates/sim/src/test_factions.rs)), and the start screen has them under TEST MATCH.

The first two teams are modeled on Brood War's **Terran** and **Zerg**: their full rosters, minus what we didn't model (Henry, 2026-12-04). They copy the classics' roles, tech trees and economy rules, under their own names and art.

## Where Brood War doesn't fit our rules (Claude's list, to settle with Henry one at a time)

Each item has Claude's proposed adaptation. None of these is decided until Henry says so.

1. **Ground-only and air-only attacks.** Many Brood War attacks hit only ground (Siege Tank, Vulture, Lurker, Guardian, Sunken Colony) or only air (Valkyrie, Scourge, Devourer, Spore Colony, Missile Turret). Several units have separate ground and air weapons (Wraith, Goliath). Our rules only say ranged and special attacks can hit fliers. **Decided** (Henry: "we definitely want only-ground and only-air, yes"): each attack chooses ground, air or both, and a unit can carry a second basic attack.
2. **Spells outside our ability list.** These map onto our list:
   - Irradiate and Plague → poison;
   - Spawn Broodling → deathtouch plus a summon;
   - Spider Mines → a summon;
   - Siege Mode → a "turns into" wire;
   - Burrow → cloak (since 2026-12-05, the one kind of invisibility, whose numbers are its mana cost and its duration or permanence);
   - Medic healing → healing;
   - splash and bounce attacks → area attack;
   - Yamato → a mana-cost attack.
   
   These don't: Stim Pack, Lockdown, EMP, Defensive Matrix, Ensnare, Parasite, Dark Swarm, Consume, Optical Flare and Restoration.

   **Decided** (Henry, 2026-12-04): "Let's look for ones that look very foundational." In order of priority:
   - **Ensnare** (slow) "seems pretty foundational".
   - **Stim**, generalized: a boost that costs mana, health, or both. "That seems like first tier to me."
   - **EMP** and **Defensive Matrix** "would be next perhaps".
   - Then perhaps **Lockdown**, "but with a different condition, not 'mechanical'". Its condition is an option the player picks: ground units, air units, water units, units with low mana, or big units.
   - Not chosen: Parasite, Dark Swarm, Consume, Optical Flare and Restoration.
3. **Transports** (Dropship, Overlord's carrying). Not modeled. **Decided** (Henry: "that looks good"): drop for v1. The Overlord keeps supply and detection.
4. **Suicide attackers** (Scourge, Infested Terran). Henry: "Dies when it hits doesn't sound like a high priority, but I could see abilities that trigger on death or on kill." So these two units are left out for now (Claude's reading).
5. **Larvae.** **Decided** (Henry: "that looks good"): the Hatchery trains Zerg units directly, with a production queue like other buildings.
6. **Creep.** **Decided** (Henry: "that looks good"): drop. Zerg buildings go anywhere a Drone can build.
7. **Building morphs** (Hatchery → Lair → Hive, Spire → Greater Spire, Creep Colony → Sunken or Spore). Turning into another building is out of v1. **Decided** (Henry: "that looks good"): Lair, Hive and Greater Spire become separate buildings that act as prerequisites; Sunken and Spore are built directly.
8. **Terran add-ons** (Machine Shop, Control Tower, Comsat, Covert Ops, Physics Lab, Nuclear Silo). **Decided** (Henry: "that looks good"): the ones that unlock units or research become separate buildings. Comsat (a building ability) and Nuclear Silo are dropped.
9. **Bunker and lifting off.** Dropped, since garrison and moving buildings are out of v1. **Decided** (Henry: "that looks good").
10. **Damage types.** Brood War uses normal, concussive and explosive damage against small, medium and large units, plus flat armor. Ours is melee, ranged and special, with percentage defenses. **Decided** (Henry: "yes", plus "my intention was for special to include all AoE attacks, so maybe put anything AoE in special for now"):
    - **Melee** is close-range single-target attacks: Zergling, Ultralisk, Broodling and worker attacks.
    - **Ranged** is single-target guns, spines and missiles.
    - **Special** is spells, energy attacks and **every area attack**: the Siege Tank's siege shot, the Lurker's spines, the Valkyrie's missiles, the Firebat's flamethrower and the Mutalisk's bouncing glaive.
    - **Defenses:** each unit's three percentages are set from its Brood War armor and size.

## Conventions for the drafts (Claude's)

The drafts are [`terran.md`](terran.md) and [`zerg.md`](zerg.md). Since stage 1, the faction data files [`../data/test_factions/terran.toml`](../data/test_factions/terran.toml) and [`../data/test_factions/zerg.toml`](../data/test_factions/zerg.toml) are the source of truth, checked by `cargo check-data`.

- **Source:** Brood War's numbers as Claude remembers them. They're approximate and meant for tuning, not exact.
- **Time:** in real seconds at Brood War's Fastest speed (23.81 frames a second). A Brood War "game second" is 0.63 s.
- **Distance:** in tiles of 32 pixels. Speed is in tiles a second.
- **Size:** Brood War's small, medium and large become 1, 2 and 3.
- **Defenses:**
  - Melee and ranged defense are both 10% per point of Brood War armor.
  - Special defense adds 20% for small units and 10% for medium ones. That's a stand-in for Brood War's explosive splash hurting small units less.
  - Buildings all share one set, as Henry decided: 0% melee, 50% ranged, 25% special.
- **Mana:** casters start with 50 of 200 and regenerate 0.75 a second, as in Brood War. Research can raise the maximum by 50.
- **Build time of buildings:** follows Henry's rule that HP sets it, at 0.05 s per HP. A 1500 HP Command Center takes 75 s, close to Brood War's.
- **Resources:** **matter** (Brood War's minerals), concentrated in groups, and **energy** (Brood War's gas), more scattered about but still not uniform across the map (Henry, 2026-12-04).
- **Costs, under Henry's rule:**
  - A unit's total cost is Brood War's minerals plus gas.
  - Energy's share is 25% for each ability, area attack or on-hit effect the unit has without research, up to 75%, rounded to 5 with halves rounding up.
  - Henry: "it's OK for now that most units would cost no gas". In draft 2, planned abilities were added to the units that cost gas in Brood War, so they cost energy again. The early units (SCV, Marine, Vulture, Drone, Zergling, Overlord) are matter only.
  - Abilities unlocked by research are paid for by the research. Otherwise Marines and Drones would need gas before anyone has any.
  - Buildings and research keep Brood War's mineral and gas costs for now.
  - Research costs and times aren't drafted yet.
- **Exemption:** the Overlord stays all resource 1, even though it detects. Zerg needs Overlords for supply long before it has any gas.
- **Claude's picks:** the Ghost's Lockdown condition is "big units", keeping its Brood War role against capital ships. The Hatchery trains 3 units at once, standing in for larvae. Lair and Hive are tech buildings only.
- **Gaps in our rules that the drafts run into:**
  - The sieged Siege Tank's minimum range, and the Broodling's limited lifetime. Both are now in the rules (Henry: "decent additions to fundamental-ish abilities").
  - Attacks that only work while burrowed, which is why the Lurker turns into a burrowed form. Since 2026-12-05 the burrowed form's hiding is the one kind of invisibility, so it's seen once it attacks.
