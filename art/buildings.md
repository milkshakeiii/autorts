# Building sprites

In the team designer, select a building and click **Sprite** to cycle forward, or Shift-click to go back.
Hover over the thumbnail or a sprite or color row to see the art at game size. **Color 1** and **Color 2**
change its two materials. Cycle back to **As drawn** to restore the original colors.
Team bands follow the team's color automatically.

Buildings with attacks choose among four towers. Adding the first attack or removing the last
resets the sprite to **Auto**. Other buildings can use any of the remaining 37 designs, regardless
of which units they train. The size below is the space the artist allowed for the base. The designer's
width and height still govern placement, selection and collision. A larger picture can overhang a
small footprint. The client never resizes the art in a match.

A saved team can mix designs freely. The choice belongs to a building definition, for example

```toml
# Inside a [[building]] entry
sprite = "sun_gate"
skin = "jade"
skin2 = "gold"
```

Omitting `sprite` selects **Auto**, which normally uses [beetle art](beetles/buildings/README.md).
Hall upgrades can inherit another set as described below. Unknown or incompatible sprite names also fall back to Auto. A drafted deck's
buildings always have a `sprite`: one from the set of the most of their units, unless the player
chooses another ([design/cards.md](../design/cards.md)).

## Catalog

| Native tiles | Beetles | Amphibians | Dinosaurs |
| --- | --- | --- | --- |
| 4×3 hall | `great_nest` | `lotus_hall` | `sun_gate` |
| 2×2 supply | `supply_pod` | `lily_pond` | `clutch_vault` |
| 2×2 extractor | `extractor` | `springwheel` | `deepwell` |
| 3×3 research | `observatory` | `marsh_alchemist` | `fossil_archive` |
| 3×2 production | `warren` | `reedguard` | `horn_guard` |
| 2×2 production | `roost` | `nursery` | `ember_eye` |
| 4×3 heavy production | `beast_den` | `drum_lodge` | `titan_works` |
| 2×2 defense | `spitter`, `needle` | `pearl_sling` | `stone_gaze` |

### Hall upgrades

![The five hall families at levels one through three](../art-tests/nano-banana-sprites/previews/upgraded-halls.gif)

The columns show the original hall and its two upgrades. Each stays on a 4×3 footprint.
The rows are `great_nest`, `lotus_hall`, `sun_gate`, `player_hub` and the robot `works`.
Add `_2` or `_3` to any of those names to select a specific upgrade in a team file.

For example, choose `sun_gate` on the original hall and leave its two upgrades on **Auto**
to get the gold relief and then the green dinosaur head. Auto uses the building's place in
the upgrade chain and stops at the third picture. This applies to full-size halls with a
resource drop-off in their chain. A chosen picture always takes priority for that building.
Each definition still controls its own material colors. Draft choices keep the original designs.

The upgrade sheets have 48 cells of 128×172 pixels. The anchor is (64, 164) and the single
shadow uses (64, 80). Sun Gate keeps its open-while-busy doors at all three levels.

### Amphibians

![Amphibian village](../art-tests/nano-banana-sprites/previews/amphibian-village.gif)

The Lotus Hall lanterns flicker independently of the violet doorway. Each Lily Pond keeps one
of four layouts and its own phase. The Springwheel's green energy stays fixed when recolored.
The Marsh Alchemist uses a separate idle sheet for the bottles on their raft.

### Dinosaurs

![Dinosaur camp](../art-tests/nano-banana-sprites/previews/dinosaur-camp.gif)

Sun Gate opens once, loops frames 16–47 across consecutive jobs, then closes by reversing the
opening sequence. Starting or stopping mid-transition reverses the doors in place. Each Clutch
Vault keeps a sliding lid or a lifting cap. After construction, frames 1–16 play once at 12 fps,
then the vault holds frame 0. Existing vaults start closed. Both clocks advance off camera.

### Holoplayers and robots

| Native tiles | Holoplayers | Robots |
| --- | --- | --- |
| 2×2 | Cube Cache (`cube_cache`) | Fan House (`turbine`) |
| 3×3 | Phase Gate (`phase_gate`) | Relay Station (`relay`) |
| 4×3 | Player Hub (`player_hub`) | Assembly Bay (`works`) |

![Holoplayer and robot buildings coming online and working](../art-tests/nano-banana-sprites/previews/new-buildings.gif)

These six choices work on any unarmed building. Frame 0 is idle. Active buildings play 48 frames at 12 fps.
The Relay Station has a matching shadow for every position of the dish. The other five use one shadow each.
Holoplayers have team-colored projections, opal shells and copper trim. Robots have team-colored bands,
yellow armor and steel. **Color 1** changes the shell or armor and **Color 2** changes the trim or steel.
[See both sets in jade and gold](../art-tests/nano-banana-sprites/previews/building-materials.png).

### Construction

![Five styles of construction sites](../art-tests/nano-banana-sprites/previews/building-sites.gif)

The chosen building sprite determines the foundation, even on a team that mixes sets.
Automatic choices use beetle foundations. The site follows the building's actual width and height.
The finished art still has its native dimensions.

In the last 2.5 seconds of work, a team-colored outline appears and a bright scan brings the
finished sprite and its shadow into view. On shorter jobs the effect fits the available time.
The scan pauses with the build and ends on the completion tick. Buildings already on the map start
fully drawn. The circle view retains its checkerboard, and the simulation never loads the art.

Each set's `buildings/site.png`, `site.mask.png` and `site.shadow.png` use the same 336×336 layout.
Along each axis the sections for 1, 2, 3 and 4 tiles begin at pixels 0, 36, 104 and 204.
Each section includes four extra pixels for shadow. Longer sides repeat the two 16-pixel interior
strips of the four-tile section, leaving the ends and center intact. Mask value 1 selects team color.
The [construction renderer](../crates/client/src/unit_art/buildings/construction.rs) adds the projector
lights and derives the silhouette from each building's idle art.

### Tower attacks

[Stone Gaze](../art-tests/nano-banana-sprites/previews/stone-gaze.gif) and
[Pearl Sling](../art-tests/nano-banana-sprites/previews/pearl-sling.gif) are staged art references.
The capture below shows both in a match with ground and air targets returning fire.

![Stone Gaze and Pearl Sling in a match](../art-tests/nano-banana-sprites/previews/building-towers.gif)

The weapon controls the targets, cooldown, travel time and damage. The sprite controls the
appearance. All towers release on frame 21. The pearl flies from the fork. Stone Gaze draws
two rays to a single target, masking the far ray behind the stone. Their tips advance during
the existing travel interval. Impact starts on the simulation's arrival tick and deals one hit.

The [client catalog](../crates/client/src/unit_art/buildings.rs) gives the anchors and row counts.
The [sheet layout](beetles/buildings/README.md#sheet-layout) uses 48 columns. The halls run at
18 fps, the towers at 20 fps and the other loops at 12 fps. The client loads the sheets as needed.
Headless matches do not read them.
