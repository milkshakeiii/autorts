# Building sprites

In the team designer, select a building and click **Sprite** to cycle forward, or Shift-click to go back.
Hover over the thumbnail or a sprite or color row to see the art at game size. **Color 1** and **Color 2**
change its two materials. Cycle back to **As drawn** to restore the original colors.
Team bands follow the team's color automatically.

Buildings with attacks choose among four towers. Adding the first attack or removing the last
resets the sprite to **Auto**. Other buildings can use any of the remaining 21 designs, regardless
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

Omitting `sprite` keeps the [automatic beetle art](beetles/buildings/README.md). Older teams
and drafted decks work as before. Unknown or incompatible sprite names also fall back to Auto.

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
