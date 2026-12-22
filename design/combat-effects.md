# Combat effects

![Sixteen examples of combat effects on moon terrain](mockups/combat-effects.gif)

The preview shows four groups at game resolution. Some units wear different sprites to
make the examples easier to distinguish. The final panel uses a smaller detection radius
to show the whole circle. In a match it follows the detector's actual sight range.

## E1 · Inventory

The baseline is the match renderer at `ab8e82f`. The lists cover [Terran](../data/terran.toml),
[Zerg](../data/zerg.toml) and the 17 [designed teams](../data/teams). The editor can rename
an ability or put it on another sprite. Rendering follows the rule, even if the name changes.

### Abilities

| Rule and names in the data | Before this pass | What the player sees now |
| --- | --- | --- |
| Build · Build, Pitch, Raise, Become | Construction progress and the worker's work loop when it stays | Gold sparks during the loop. Workers that leave or turn into a building keep their existing behaviour. |
| Gather · Gather matter, Gather energy | Work loop and a load over a returning carrier | A glint in the resource colour during work. The load stays visible on the way back. |
| Detection · Detection, Sight | Revealed units show faintly. The radius is implicit. | Select a detector to see its sight radius. Completed detecting buildings use their own sight. |
| Invisibility · Cloak, Buried, Fade, Burrowed, Shroud, Burrow | Faint to the owner or a detector, hidden otherwise, no shadow | A veil comes down over the unit in half a second, a line of light along its edge. Its owner and a detector then see its outline in violet, its team band, every fourth pixel inside and a sheen that slides across every two seconds. An enemy that can't detect it sees it go, where it stood, and then nothing. The veil lifts, quicker, when it strikes (Henry, 2026-12-21: "let's add a visual effect for invisibilty"; the look is Claude's; Henry: "Looks right"). |
| Stim | Health bar and faster movement and attacks | A red flash, lightning mark and embers while boosted. |
| Heal · Heal, Mend | Patient's health bar rises | Each successful transfer lights the healer, links the pair and raises a green cross from the patient. |
| Lockdown · Lockdown, Bind | Unit stops acting | Gold flash, brief link, padlock and clamps until release. |
| Defensive Matrix · Defensive Matrix, Aegis | Absorbed damage leaves health unchanged | Blue shield mark and moving shield rim until the pool empties or the timer ends. |
| EMP | Mana drops | Blue-white pulses expand across the affected ground. No lingering status. |
| Poison cloud · Plague, Irradiate, Blight | Health ticks down | Green cloud at the cast position and drops on affected units. |
| Slow cloud · Mire, Ensnare | Slower movement or attacks | Ice-blue mist and double down arrows on affected units. |
| Spell attack · Yamato, Smite | Instant damage to a unit or building | Orange flash, brief link and impact at the hit. |
| Deathtouch · Spawn Broodling | Health loss and the summoned units appear | Violet flash, link and impact. The simulation supplies the summons. |
| Transform · Limber up, Rise, Lurker Aspect, Dig in, Tank Mode, Metamorphosis, Unburrow, Burrow, Siege Mode | Takeoff, landing or a whirl between forms | Keep the existing transformation animation. |

Burrow is both an invisibility name and a form change in the shipped data. An ability's name alone
cannot tell the renderer which to draw.

The [editor templates and examples](../data/templates) also use these rules. Warp in
uses Build. Mine gold and Cut lumber use Gather. Permanent cloak uses Invisibility.
Archon Warp uses Transform. Slow and Disruption Web use Slow cloud. Psionic Storm uses
the single-target Spell attack rule. Generic names such as Poison Cloud and Deathtouch
use their corresponding rows above.

### The deckbuilding abilities

Added 2026-12-21 with the rules themselves (design/cards.md, N1 to N5), in the same style and
from the same stencils. The names are the creatures' own. *Claude's drafts, shown to
Henry one at a time.* Passed so far (2026-12-21): the buffs' gold ring and marks, on Stampede
("Looks right"), and the blink, on Pounce, once the ring where it lands was gone ("Looks right"),
lifelink, on Gorge ("Looks right"), the attack paid for with mana, on Piercing Shot, once
its lance was gone ("Looks right"), and the one paid for with health, on Shard Edge ("Looks right").

| Rule and names in the data | What the player sees |
| --- | --- |
| Lifelink · Gorge | Green flecks stream from what was hit back to the attacker, and a green cross rises from it. |
| Paid attack, mana · Piercing Shot | The shot trails blue and lands in a blue sparkle. (A blue lance went through the target too: "i'm not sure how that thick swipe on the target will look in game. looks like there's a tail and a landing sparkle already, that should be engouh", Henry, 2026-12-21.) |
| Paid attack, health · Shard Edge | Red drops fall off the attacker, and what it hits sparkles red. (Its red lance went with the blue one.) |
| Blink · Dash, Pounce | A violet flash and a closing ring where it was, a trail, then a flash where it lands. (It had an opening ring there too: "i think we could do without the purple circle at the target location", Henry, 2026-12-21.) |
| Mana burn · Hush, Burnout | A line and a burst of fire on the target. Its mana bar shows under its health bar for a second: as it was, then what's lost flares white and burns down to what's left, while blue drops drip off it and turn to fire. (First a blue link and drops flying up: "it's not clear that the toad is _losing_ mana", Henry, 2026-12-21. Blue going in and drops going up looked like a gain. Mana isn't drawn over a unit at any other time.) |
| Buff on one ally · Overclock | A gold link and a flash on the ally. |
| Buff on an area · Bellow, Stampede | A gold ring opens to the edge of the area, with sparks rising inside. |
| Aura · Bulwark | A dashed gold ring at its edge while its bearer is selected. |
| Anyone raised by a buff or an aura | A gold mark over it for each number raised: a blade (damage), a bolt (attack speed), chevrons (move speed), an arrow (range), a shield (defenses), a cross (health regeneration). |

### Travel and impacts already in the game

| Art | Existing effect |
| --- | --- |
| Small beetle, large beetle, Megabeast | Stone, horn and crystal respectively, with impact frames |
| Raptor | Eye beam with a held spark and fade |
| Ostrich | Pellet burst |
| Pterosaur, Triceratops and Sauropod | Bolts |
| Toad, Axolotl, Bullfrog and flying frog | Spit, orb, croak and chime respectively |
| Salamander | Flame stream with a trailing end |
| Walking robot, buggy and flying robot | Energy pulse |

The [art manifests](../art) decide the release frame, travel and impact. Changing the
equipped art can change the projectile even when the combat rule stays the same.

### On-hit effects

The baseline drew the ordinary projectile and its impact for these attacks. None had a mark
that lasted beyond the hit. The extra burst starts on contact, including on the first shot
of a burst when it carries the effect.

| Effect | Shipped attacks | Original projectile | New mark |
| --- | --- | --- | --- |
| Poison | Zerg Hydralisk | Horn | Green drop while any poison remains |
| Poison | Tide Frogman | Stone | Green drop while any poison remains |
| Slow | Zerg Guardian, Raiders Chief | Horn | Cyan double chevron until the slow ends |
| Weaken | Zerg Devourer | Horn | Violet cracked shield, with up to four pips for stacked hits |

### Special attacks

The original unit animation still plays. None of these 15 attacks has a travelling projectile
in its shipped special animation. The old building attack had no animation. Figures are in tiles.
For splash the second number, where shown, is the inner radius for full damage.

| Shape | Attacker | Original cue | Radius |
| --- | --- | --- | --- |
| Cone | Terran Firebat | Small beetle antennae and stick glow | 1 |
| Cone | Zerg Ultralisk | Megabeast crest flare | 1 |
| Cone | Tide Leviathan | Megabeast crest flare | 1.5 |
| Splash | Terran Siege Tank (sieged) | Megabeast crest flare | 1.25 / 0.3 |
| Splash | Terran Goliath | Megabeast crest flare | 0.5 |
| Splash | Terran Valkyrie | Flying beetle horn glow | 1.5 / 0.5 |
| Splash | Bombard Mortar | Beetle horn glow | 1.4 / 0.4 |
| Splash | Bombard Culverin (dug in) | Megabeast crest flare | 1 / 0.3 |
| Splash | Skyfleet Bomber | Flying beetle horn glow | 1 |
| Splash | Titans Thrower | Megabeast crest flare | 1.2 / 0.4 |
| Line | Zerg Lurker (burrowed) | Beetle horn glow | 0.6 half-width |
| Line | Shades Lurk (dug in) | Beetle horn glow | 0.5 half-width |
| Bounce | Zerg Mutalisk | Flying small beetle antennae and stick glow | 1.5 per jump |
| Single | Covenant Warlock | Beetle horn glow | One target |
| Single | Covenant Ward | Building, no attack art | One target |

## E2 and E3 · How a cue is assembled

1. **Caster**. A short star and radial sparks identify a successful cast or special strike.
2. **Travel**. The existing shot, beam or flame stream plays when the art specifies one.
   A brief link between two points on an instant cast carries no travel time.
3. **Impact**. Ground shapes use the position and dimensions at resolution. Individual hits
   use the victims that the combat rules selected, including their order for a bounce.
4. **Mark**. Read the live timer, stacks or remaining shield from the unit. Separate marks
   can coexist above its health bar. Each disappears independently.

[The renderer](../crates/client/src/unit_art/effects.rs) uses shared pixel stencils, rings,
sparks and links. It matches their colours to the existing indexed palette. A different skin
or team colour does not change the meaning of a mark. Positions and animation phases are
in world pixels and game ticks, so pausing and panning keep them stable.

[Combat observations](../crates/sim/src/combat_events.rs) last one second so a view can draw
several simulation steps together. A headless game never subscribes. Visibility and viewport
clipping apply to the new drawing, including points on the far side of a cloud.

## E4 to E6 · Durations, areas and recovery

- **Buffs**. Stim and Matrix have their own marks. A gold up arrow on selection indicates a
  positive researched stat bonus. A timed buff shows a gold mark for each number it raises,
  until it ends.
- **Auras**. Detection's outline follows the selected detector and includes sight research. A
  unit in the middle of a transformation cannot detect. A buff aura has a dashed gold outline
  while its bearer is selected, and marks everyone it's on whether or not it's selected.
- **Clouds and EMP**. The simulation applies each once. The ground cue fades in under a second.
  A late arrival gets no mark. An affected unit carries its mark away from the area.
- **Special attacks**. A splash ring includes the full-damage boundary when smaller. The line
  uses range plus attacker radius. The game's cone is a disc clipped to the forward half-plane.
  A bounce links the actual targets. Target edges can cross a boundary before their centres do.
- **Recovery**. Injured regenerating units and finished buildings emit small rising crosses.
  A selected unit recovering mana emits blue motes. Health and mana bars were the only
  feedback for recovery where shown before this pass.
