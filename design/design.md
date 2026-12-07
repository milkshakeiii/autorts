# Auto-RTS: design

Only Henry's decisions go here, in his words where possible, with the date. Claude's questions sit under *Open questions* until Henry answers them; nothing Claude suggests is a decision.

## Decided

**2026-12-04**
- Working title: "auto-RTS".
- "It's like an autobattler, but instead of just building a single combat force, you build an RTS faction like the ones in Warcraft and Starcraft."
- Art needs designing. Leaning towards Brood War style pixel art.
- Music and theme: inspired by Henry's *Many Worlds* compilation album.
- Not an automated design task: Henry and Claude design it together.
- It lives in this repository, not in naibihpma-arcade: Brood War graphics differ from that repo's DOS rules.
- Some of Henry's other projects have had less human attention, so things are taken from them only with careful human scrutiny.
- "I want the main thinking and time to be spent in a Unreal blueprints-type modular drag and drop screen where you build a whole RTS faction: units, buildings, and abilities." (His answer to whether you choose a faction's roster, its plan for the match, or both.)
- The faction plays its matches itself: "I'm hoping to use algorithms like the top BW automatic players to have the team play itself intelligently."
- "That's the part that I'll use AI assistance for — not the game design, but for the general RTS player, which is a more well defined success condition. (Beat a reference bot, then a better reference bot, and so on, and make it work with multiple input teams)"
- To experiment with, to make the battles themselves more fun: the players decide the build order during the battle by doing just that part of the RTS controls. "They place buildings and queue units, but the units are controlled by the AI."
- "I believe units, buildings, and abilities are the right things to be the rectangles on the blueprint screen. In fact abilities may not need to be their own top level rectangles. They can go inside units and buildings, probably."
- Wires between rectangles mean all of these: this building trains that unit; this worker builds that building; that building is required before this one; this unit turns into that one. "Also, from like a 'raise dead' ability to the skeletons it summons, for example."
- "There will be a points budget. Both variety and raw power need to factor in to the ultimate point value of a team."
- "I think it should be something like a unit's max points are based on how difficult it is to build that unit (which itself breaks down into multiple factors). But adding multiple units doesn't just count the value against the team value."
- How to calculate team value was brainstormed ([`team-value-brainstorm.md`](team-value-brainstorm.md)). Henry's first idea: "we could run a series of invisible test games to automatically valuate a team."
- Chosen: a formula caps each unit while you edit (a unit's cap comes from how hard it is to build), and coverage fights against reference threats set the team's points. "That seems to make sense because there's still strategy to it. If you leave holes in units that defeat you, you get to spend more points to make other units stronger, which might give you an advantage in a real game."
- "We'd want to show people a scorecard for the reference battle and let them check it at any time."
- Exact rules: Claude's draft 1 is in [`team-value-rules.md`](team-value-rules.md), waiting for Henry's review.
- Of the draft rules, the difficulty formula, strength, the cap and the reference library "make sense".
- "The difficulty of building the counter should play into the score for the fight": the reference fights match sides by difficulty.
- The reference threats are a fixed group for each game version. Their number "doesn't change the magnitude of the counter-breadth adjustment, which is a separate lever."
- A team's value is a base value (units and buildings) plus the counter-breadth adjustment.
- On the price of answers: "it does partially account for that. That seems okay."
- For the base value, "goldfish army-building is tempting": the bot builds the faction with no enemy, and the test measures the army it fields.
- "The player would have two scores, a 'raw strength' one and a 'counterability' one, their total score would be calculated from that in an obvious way, and they could update it or see it update as they build their team."
- The goldfish builds for the most army strength: "otherwise you could game it by putting in something inefficient that you're not going to use in real play."
- What's inside a unit rectangle is compiled in [`units.md`](units.md):
  - attacks: melee, ranged and special (magic) attack types, with a defense against each;
  - movement: speed, and walk, climb and swim check boxes plus flying;
  - terrain: Dune 2000 style cliffs and Age of Empires style water;
  - abilities: chosen from a short list (lifelink, poison, deathtouch, blink, healing, area attack and so on); a basic attack is an ability with no mana cost;
  - stats: max health, max mana, health regen and mana regen.
- Answers on units (2026-12-04, folded into [`units.md`](units.md)):
  - defenses are percentages to start;
  - an attack has damage, range and time between attacks, and effects can go on basic attacks if priced in;
  - ranged and special attacks can hit fliers; a flier's melee hits only fliers, and fliers can be workers (2026-12-04);
  - players choose ability numbers, and the choices are priced;
  - sight range is a stat, and there's fog of war;
  - size is a stat;
  - climb is a sub-box of walk;
  - two resources (proposed, with a question mark): one for raw, ability-less stuff, and units with special abilities get part of their cost funneled into the second.
- Buildings have HP (which also sets build time), vision range, size, an optional ranged attack, whether they're a resource dropoff, what they build, their prerequisites, and whether they must be built on the coast or water. See [`buildings.md`](buildings.md).
- There is a supply feature ("The classics have that for a reason"). Supply provided can be on buildings and on units, like Zerg overlords.
- The rest of a building rectangle is settled in [`buildings.md`](buildings.md):
  - cost is adjustable, maybe with a base cost;
  - every building has the same defenses: strong against ranged, medium against special, weak against melee;
  - buildings on resource nodes have a collection speed;
  - buildings have research, production and health regen, and a number in play at start;
  - how a building gets built is a property of the units' build ability;
  - abilities on buildings, turning into another building, garrison and moving buildings are left out of v1.
- A research is a line inside the building that researches it, with a wire to each unit it improves. It can raise stats, give an ability, or both.
- No limit on how many abilities a unit carries until there's a need for one.
- v1 has cloak and detection. Cloak breaks when the unit attacks, which makes it "slightly less punishing if you don't want to have to put detection into every army."
- Buildings can detect.
- Units also have a number in play at start, as buildings do.
- Gathering is an ability units can have, with numbers the player sets: one-per-node or multiples-ok gathering, and instant-deposit or carry-it-back gathering.
- Matches: both live play against another player and play against someone's saved faction run by the bot are options. Start with playing against the AI, for testing.
- Matches are 1v1 to start.
- Maps are handmade. A match's map is probably random from a pool, with vetoes.
- The test fights for counterability happen on a mix of terrains, and the goldfish runs on maps with water and cliffs too.
- *Many Worlds* is not a priority: "I think it might make a good soundtrack and unit art inspiration."
- It runs on desktop.
- Screen size: leaning toward 960×540, scaled by whole multiples (2× on 1080p, 4× on 4K).
- One shared 256-color palette, with a reserved band of colors swapped for player color customization. Henry: "I'm not good at color stuff but 256 sounds like plenty to choose from." The palette gets built from the art, not picked by hand.
- First playable version: "design two teams in pure data and first work on the human-buildings bot-units gameplay" (no blueprint screen yet).
- The two first teams are modeled on classic RTS factions: "that will ground them nicely." They are modeled on Brood War's Terran and Zerg.
- The full rosters, minus the stuff we didn't model: "that seems like a relatively small casualty list." Where Brood War doesn't fit is listed in [`factions.md`](factions.md).
- Each attack can be ground only, air only, or both, and a unit can carry more than one basic attack.
- New ability options from the Brood War spells, in order of priority: slow (Ensnare), a boost costing mana, health or both (Stim), then perhaps EMP and Defensive Matrix, then perhaps Lockdown, whose condition the player picks: ground, air, water, units with low mana, or big units. Parasite, Dark Swarm, Consume, Optical Flare and Restoration aren't chosen.
- Henry approved Claude's simplifications ([`factions.md`](factions.md) items 3 and 5–9): no transports, larvae or creep; Lair, Hive and Greater Spire as separate buildings; Terran add-ons that unlock things as separate buildings; no Comsat, Nuclear Silo, Bunker or lifting off.
- "Dies when it hits" isn't a high priority, so the Scourge and Infested Terran are left out for now. Henry "could see abilities that trigger on death or on kill".
- Damage types for the Brood War factions: melee for close-range attacks, ranged for single-target guns, spines and missiles, special for spells, energy attacks and all area attacks ("my intention was for special to include all AoE attacks"). Defenses come from each unit's Brood War armor and size.
- Costs follow Henry's rule ("let's try my rule"): the second resource pays for the abilities part of a unit's cost. Claude's drafts of both factions are [`terran.md`](terran.md) and [`zerg.md`](zerg.md), with their conventions in [`factions.md`](factions.md).
- The resources are **matter** (like minerals), concentrated in groups, and **energy** (like gas), more scattered about but still not uniform across the map.
- It's OK for now that most units cost no energy. Draft 2 gives planned abilities to the units that should cost energy, and moves Stim off the Marine so Terran has a matter-only early unit.
- Gathering each resource is its own ability (gathering both takes two), and buildings can be set up in their data to work like gas extractors. This already covers how energy is gathered.
- The demo exercises both kinds of gathering: Terran gathers one-per-node and carries it back; Zerg gathers multiples-ok with instant deposit.
- In a match, when the player builds a unit that can gather both resources, they choose matter or energy. They can switch it later from the selected unit. A unit that gathers only one resource needs no choice. The AI micromanages workers, fighting with them or running them from danger.
- When the player places a building, the bot sends a worker to build it.
- A match ends when one side has destroyed all the enemy's buildings, as in Brood War.
- Claude drafts the demo map: [`../maps/README.md`](../maps/README.md). Henry: "it looks about right". Not every map needs central water use, but there should be something, so the lake gets matter in its middle.
- Zerg Drones can swim, so Zerg can gather the lake's matter.
- Minimum range (per attack) and limited lifetime (per unit) are "decent additions to fundamental-ish abilities."
- The build plan for the first playable is [`../FIRST_PLAYABLE.md`](../FIRST_PLAYABLE.md). Henry added a stop before the bot-brain work (stage 6), so he can switch the model to Fable. "Nothing missing comes to mind": it's ready for stage 0.
- The first playable gets a full attempt at art, facings and animations included: "it's AI generated, after all." It uses whichever sprite route passes Henry's eye in the test (first idea: unanimated PixelLab or Nano Banana sprites, not placeholder shapes).
- The first matches try the experiment: the player places buildings and queues units, and the bot controls the units. "We'll consider other playstyles if we have to."
- A unit's look is picked from a library of sprites, with color customization available (proposed, with a question mark).
- A player can only pick sprites that fit the unit: its movement type and attack type, not its size.
- The sprite is scaled up or down based on the unit's size, "a form of customization like color". Art decisions are gathered in [`art.md`](art.md), with Claude's notes on scaling pixel art.
- The sprite library is 3D models, rendered down to pixel sprites at each unit's size and colors, the way Brood War's units were made. Reopened the same evening: "Maybe this is a reason to use pixel art." Henry asked for a subagent to find out whether Nano Banana can output sprite sheets that animate a full unit.
- A building's production slots (how many units it trains at once) are a number on the building, and a unit's build time is on the unit. Extra slots add to the building's cost (2026-12-05): "flat amount per slot sounds more correct to me." The amount is open.
- A building that trains several at once needs a longer queue than 5 (2026-12-05). Claude's reading: room for 4 orders waiting beside the ones under way, so 5 in all with one slot (as in Brood War) and 7 for the Hatchery.
- One kind of invisibility (2026-12-05): "Faithfulness to BW is not really the goal here: let's just make one type of invisibility. It's mana cost and duration or permanence is variable, and attacking breaks invisibility. Just that for now." Cloak, Burrow and the burrowed Lurker's hiding are all this one ability.
- Splash damage can fall off (2026-12-05). Claude's draft of how: Brood War's rings, full damage near the middle, then half, then a quarter.
- Deathtouch is damage of a percentage of max health, not an instant kill (2026-12-05): "since you said you implemented it as instant kill, which we don't want."
- Henry leaves it to Claude when to build the abilities not built yet (lifelink, blink, and the rest) (2026-12-05).
- No friendly fire (2026-12-05): area attacks and area spells hurt only enemies.
- Repair isn't needed for now: "we have heal" (2026-12-05).
- Every ability that's used has a cooldown, and it counts toward the ability's point cost (2026-12-05). That includes invisibility, which closes the gap of turning free invisibility straight back on after attacking. Claude's reading: for abilities that last on their user (invisibility, Stim), the cooldown starts when the effect ends.
- Each kind of ability has one name and one code path in the code (2026-12-05): "In the code there should only be one name and one code path. If there's a different name in a name field in the team data, that's fine."
- The bot isn't tied to particular units or factions (2026-12-05): "it shouldn't be tied to specific units or factions."
- Build orders are calculated, not written per faction (2026-12-05): "build calculated build orders, although that will only be relevant for AI opponents; the human player decides their own build order, of course."
- For the first version, the player can click a button on any of their units to turn it into a scout (2026-12-05).
- A side knows an enemy unit's numbers and cost once it has seen that kind of unit (2026-12-05): "i think that's fair." The game shows them to the human player during play without their having to find, click and remember: "we should populate that information somewhere during live gameplay for the human, not force them to spot, click, and memorize it."
- The bots don't cheat the fog of war (2026-12-05, asked as "the bots aren't cheating the fog of war, right?").
- The player gets no hold or go switch for the army: when and where to fight is the AI's job (2026-12-05): "because if BW is any guide, ultimately the strong AIs won't just blob their armies; they will engage on many fronts."
- Henry's wishlist after the first playtest (2026-12-06): control groups; WASD to move the camera; when several units are selected, showing what the selection is made of; an "automate this building" button that has the AI take over what a building produces; selecting several buildings at once, with the orders given spread across them. Henry: "I think we should work on these wishlist items because they're just QoL improvements."
- The bot should be strong in general, not fitted to the matches Henry has played (2026-12-06): "don't overfit to the two games I've played, we want very general purpose strong." After his second playtest: "I thought my AI sent my units to die a bit too often."
- The bot should value vision (2026-12-06): "I think the AI should value vision a bit more as well. it looks like it doesn't really scout, and even units the players clicks scout on don't seem that smart with how they scout."
- After bot v2, the next work is army building, which is where the balance levers are (2026-12-06): "there's no point in balancing zerg vs. terran I don't think".
- Balancing the reference bots against each other is not a high priority while the AI is still far from its best (2026-12-05, of reference Zerg being stronger than reference Terran).
- Army building starts with the scoring, not the blueprint screen (2026-12-06).
- Everything that makes a unit stronger costs points, and each thing's points are a balance lever (2026-12-06): "everything that makes a unit stronger costs points, and we just tune the points of each thing as a balance lever." The approximate contributions are first inferred from "a variety of simulations".
- Proposed (2026-12-06, "I propose"): a unit starts from a raw point cost, and a minimum resource cost comes from that. The player can bring the point cost down by adding resource cost and tech depth. Tech depth also raises the maximum number of special abilities a unit can have ("I think").
- Supply and build time work like resource cost (2026-12-06): "those should have relatively low minimums and increasing them brings the cost down, I think."
- Tech depth counts the buildings needed before a unit can be made (Claude's draft) and, for a unit unlocked by research, that research (2026-12-06): "if the unit is unlocked with a research, yes, that should count as tech depth."
- Research is priced by how much it improves units, and its own resource cost, research time and tech depth bring its points down the same way (2026-12-06): "i think we can price the research based on how much it improves units. yes to research having those factors accounted for."
- No floor: the discounts can take a unit's points to zero (2026-12-06): "I don't see any reason to add a floor unless it's a very low floor. Zero works."
- How many special abilities a unit can have goes up with its tech depth: "1-3-5-anynumber". Basic attacks and gathering don't count (2026-12-06). The 1 is for depth 0 (a unit trained at a starting building), so depth 1 (a Marine) allows 3, depth 2 allows 5, and depth 3 or more any number.
- Buildings get a point cost the same way: what they do (attacking, detection, production slots, supply, gathering speed) and their HP cost points, and their resource cost, build time and depth bring it down (2026-12-06): "yes, you've got it. and HP too." Whether being smaller or larger is better is open: "I don't know. Maybe smaller is better?"
- From units to a team (2026-12-06): the 12-04 idea stays ("that's the idea"), but the part before the counterability adjustment isn't a sum either: "the highest point-cost unit counts at full point cost, then the next one costs at (2/3) that, and then (2/3) that, and so forth? (2/3) of course being tunable." So units worth 30, 20 and 10 points count as 30 + 2/3 × 20 + 4/9 × 10. Buildings and research go in the same list: "buildings will be unlikely to be high up in the list. research techs might be high up in the list if they give big bonuses."
- The goldfish still has a part, since it's "more about economy than about unit point cost" (2026-12-06). Proposed, with a question mark: "'raw strength' could be measured in point cost?" Counted before the discounts (2026-12-06, "before I guess, yeah"), so a unit's resource cost and build time show up in the goldfish only as fewer of it being fielded.
- Start with the basic team cost alone (the discounted list), and see whether it's missing any fundamental balance levers (2026-12-06): "I think we should just start with the basic team cost and see if we think it's missing any fundamental balance levers that we need." The goldfish and counterability are open questions: "we might be able to do away with the economy goldfish thing entirely. let's leave it as an open question. heck, we might even be able to do away with counterability."
- The minimum resource cost still splits as before (2026-12-06): the points from a unit's special abilities set its minimum energy cost, and the rest its minimum matter cost.
- A unit's points are mostly a product, not a sum (2026-12-06, after the first lab simulations showed the contributions multiply): "i believe product makes sense mostly, yes. there might be something that shouldn't just be a straight product. like if two attacks have a shared cooldown (although I guess that's not a feature currently), for example. or, like, maybe gathering ability shouldn't multiple with combat stuff."
- What a straight fight barely sees (sight, health regeneration, size, speed on a ranged unit) starts from an estimate (2026-12-06): "let's start with an estimate and go from there."
- That point cost is for a single unit. A faction's cost isn't the sum of its units' (2026-12-06): "just a sum wouldn't make sense. what I described is just for a single unit, and then we need to decide on how we go from single costs to the team cost."
- The scoring only needs to be roughly right before we start designing teams with it, and it's judged from those teams, not from the StarCraft-like factions (2026-12-06, after draft 4 priced Terran and Zerg): "I think we just want to get something in approximately the right shape and then start designing teams with it and thinking about it from that perspective rather than from our starcraft teams, which come from a different game than ours after all."
- Research and buildings keep the same resource discount as units for now, even though their cost is paid once (2026-12-06). Claude pointed out that this may make them the cheapest place to put a team's strength; Henry: "leave it and see whether it actually is exploitable."
- Teams get designed on the game's own army-building screen, with live points, built now (2026-12-06): "I know we're building it on rules we expect to change, but I don't think we expect the whole shape of the rules to change, and getting a good iteration feel for me designing the teams is almost the same problem as getting a good feel for players using the army building screen, so that UI work is worth it."
- Trying out a change on the army-building screen is mainly playing a match with the faction right away (Henry places buildings, the bot runs the units), then landing back on the screen where he left off (2026-12-06, "probably the first one, primarily"). Watching a bot match or a quick fight test of one unit were the other options.
- On the army-building screen, rectangles stay small on the canvas (name, icon, points), and clicking one opens all its fields in a side panel, like Unreal's Details panel (2026-12-06, Henry chose this over rectangles that open in place, or that always show every field).
- A number in the side panel changes by pressing on it and dragging left or right, as in Unreal and Blender; clicking without dragging types an exact value (2026-12-06). Points and team cost update as it changes.
- A new faction starts with a minimal kit: one main building (a drop-off that trains a worker and starts in play) and one worker that gathers and builds, wired up, with plain stats, so it can play a match from the start (2026-12-06; Henry chose this over an empty canvas or a copy of a faction).
- ~~Something priced below its minimum is marked on the screen (the rectangle and the field turn red and say why), but PLAY still works, so ideas can be tried before the price is fixed; locking a faction in for real would still need it fixed (2026-12-07; Henry chose this over blocking PLAY, or fields that stop at the minimum).~~ Replaced the same day, after trying the screen: costs snap to their minimums instead (Henry: "it seems like the costs should probably just snap to their minimums if they would go below them?"). Claude's reading: resource cost, supply and build time never go below their minimums. Dragging or typing one lower stops at the minimum, and a change that raises a minimum (more health, say) raises the cost with it. A building's build time comes from its HP, so at first it couldn't snap and was marked red; it now has a minimum HP instead (below). Having more special abilities than the depth allows is still marked red.
- A building has a minimum HP rather than a minimum build time, since its build time is its HP × the rules' seconds per HP (2026-12-07): "it sounds like we should just have a minimum HP rather than a minimum build time. simpler to the same effect." HP already sets both toughness and build time ("it already does, right?": yes).
- Wishlist (2026-12-07): a fourth worker build mode, **collaborate**, "which works like stays but multiple workers can build the same building at once"; and "you can buy extra build speed on your builders."

## Open questions

Asked one at a time.

- Sprites: after the soldier test, Nano Banana is for concept art and standing masters only (Henry watched its walks: none usable). PixelLab's Dinosaur walk passed Henry's gate ("very usable" with PixelLab's own walking template; "night and day" against Nano Banana). The rest of the PixelLab test is running. 3D models remain the fallback. Research summary in [`art.md`](art.md). Henry will run the hands-on test, [`art-tests/nano-banana-sprites/PLAN.md`](../art-tests/nano-banana-sprites/PLAN.md), with Claude Code on his computer, where the Gemini CLI is authenticated. It also tests PixelLab, which Henry has API access to, alone and turning Nano Banana's design.

- How much matter (or energy) each extra production slot adds.

- Whether the economy goldfish stays, and how it would combine with the list (2026-12-06). Its overlap with the list: gathering speed, production slots and supply are priced in both.
- Whether counterability stays (2026-12-06).

Still to ask later:
- Should deep-tech answers "penalize" you just as much as having an answer to everything in your opening set does? (Henry's question.)
