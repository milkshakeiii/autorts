# Beetle buildings

![Beetle base with workers, active buildings and two defensive towers](../../../art-tests/nano-banana-sprites/previews/beetle-base-blue.gif)

**Base demo** · [Original blue](../../../art-tests/nano-banana-sprites/previews/beetle-base-blue.gif) · [Jade](../../../art-tests/nano-banana-sprites/previews/beetle-base-jade.gif) · [Moon](../../../art-tests/nano-banana-sprites/previews/beetle-base-moon.gif)

Keep these eight-second loops as visual references. The camera, building placement, worker routes,
simultaneous activity and attacks were staged. In a match the map, orders, production queues and
combat determine what happens. The game only reads the PNGs in this directory.

## What appears in a match

This set supplies the automatic art for buildings without a [chosen sprite](../../buildings.md).
The [client](../../../crates/client/src/unit_art/buildings.rs) picks automatic pictures by function.
A team's existing tile rectangles still govern placement, blocking,
selection and combat. Each picture stays at native resolution, centered on its own footprint.
Tall roofs can extend over the tile behind them.

| Sheet | Native tiles | Use | Cell in pixels |
|---|---|---|---|
| `great_nest` | 4×3 | Resource drop-off and its upgrades | 128×128 |
| `supply_pod` | 2×2 | Supply, with three stable variants | 64×64 |
| `extractor` | 2×2 | Resource node | 64×64 |
| `observatory` | 3×3 | Research and other technology buildings | 96×96 |
| `warren` | 3×2 | Ordinary production | 96×64 |
| `roost` | 2×2 | Production of flying units only | 64×112 |
| `beast_den` | 4×3 | Wide production buildings training large ground units | 128×112 |
| `spitter` | 2×2 | Ground or dual-purpose defenses | 96×120 |
| `needle` | 2×2 | Air-only defenses | 96×120 |

Two-tile-wide research and production buildings borrow the Roost silhouette. Narrow halls
use the pod. Construction, the circle view and custom footprints narrower or shorter than
two tiles keep the labelled blocks. The minimap uses the same team rectangles as before.

Production, upgrades and research animate while a job runs. Extractors animate while harvesting.
Pods pulse on independent phases. The building ID and tile choose the pod and its phase without
using the game's random state. Team colour is automatic. The optional `skin` and `skin2` fields on a
`[[building]]` use the same colour names as units. Omit either to keep that material as drawn.

## Sheet layout

- Each RGBA sheet has 48 columns. Frame zero is the resting pose. The Great Nest runs at 18 fps,
  the other work loops at 12 fps. Pods use three rows in A, C, D order.
- The matching `.mask.png` uses one grayscale byte per pixel. Values 0, 1, 2 and 3 mean original
  colour, team band, first skin and second skin. Skin changes preserve light and shade.
- The `.shadow.png` rows match the body rows. Nonzero pixels shade the terrain. Moving casts
  have 48 columns and static casts have one. The body and cast each have their own anchor in
  the client's `ART` table. Draw both at the same ground point.
- Towers and their `.shot.png` files have eight rows in S, SE, E, NE, N, NW, W, SW order.
  The [simulation](../../../crates/sim/src/art.rs) schedules the launch on zero-based frame 21
  of 48 at 20 fps, speeding up the windup for short cooldowns just as it does for units.
  The Spitter fires at 20 pixels per tick and the Needle at 32. Distance at launch determines
  the arrival tick. The shot tracks the target and deals damage when the impact starts.
  Once airborne it can outlive the tower or overlap another shot.
- Each 80×80 shot cell centers the tip or impact at (40, 40). The first seven Spitter cells and
  first five Needle cells cover flight. The rest show impact at 20 fps. Flight duration follows
  the simulation even when the tower starts its next attack. Headless matches load no images.
