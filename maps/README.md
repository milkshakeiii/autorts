# Demo map (draft 1)

Claude's draft of the handmade 1v1 map for the first playable version (Henry: "you can draft it", 2026-12-04). Nothing here is decided until Henry reviews it.

![The demo map](demo.png)

- [`demo.txt`](demo.txt): the map as text, one character per tile.
- [`make_demo_map.py`](make_demo_map.py): draws it and checks it.

## Layout

- **Size and symmetry:** 96 × 96 tiles. The map has 180° rotational symmetry: player 1 starts top left, player 2 bottom right, and every feature has a twin on the opposite side.
- **Mains:** each sits on a high-ground plateau in its corner, with one ramp down toward its natural expansion. Each has 8 matter patches and 2 small energy nodes.
- **Expansions:** each side has three:
  - a natural just below its ramp (7 matter patches, 1 energy node);
  - a third along its own map edge (7 matter, 1 energy);
  - a farther third on the next edge (7 matter, 2 energy).
- **Centre:** a lake, with 4 matter patches in its middle that only swimmers and fliers can gather (Henry: "there should be _something_ though, maybe a matter node in the water?"). Each side has a small high-ground hill next to the lake, with one ramp.
- **Ponds:** one beside each side's edge third.
- **Energy:** scattered across the middle ground, unevenly. There are 6 nodes per side outside the bases, so energy pulls armies into the open.
- **Ground path between the two starts:** 144 tiles, about 48 seconds for a Marine.

**Totals:** 62 matter patches (Brood War style groups, plus the lake's 4) and 24 energy nodes (small and scattered).

## Legend (`demo.txt`)

| Char | Tile | Colour in `demo.png` |
|---|---|---|
| `.` | low ground | dark sand |
| `'` | high ground | light sand |
| `#` | cliff (only climbers and fliers cross) | dark brown |
| `/` | ramp | mid sand |
| `~` | water (only swimmers and fliers cross) | blue |
| `M` | matter patch | cyan |
| `E` | energy node (2×2) | green |
| `1`, `2` | each player's starting main building | red, blue |
| `B` | an expansion's base spot (4×3) | white |

**To change: north-facing cliffs don't have a blocked-off row** (Henry, 2026-12-05, after the sprite test's mock cliffs). The plateau hides the rock face, so on screen high ground meets low ground at an edge, and units walk right up to it from both sides. A `#` tile with low ground to its north and high ground to its south becomes low ground, with a wall along its south edge that only climbers and fliers cross. This map has 44 such tiles out of its 158 cliff tiles; the south-facing and east or west ones stay `#`, and the 14 corners where a cliff turns need a rule too. See [`../FIRST_PLAYABLE.md`](../FIRST_PLAYABLE.md), Stage 7.

## Claude's choices, open to change

- **Energy nodes are small,** 2×2 rather than Brood War's 4×2 geysers, since energy is scattered. The drafts' Refinery and Extractor are 2×2 to match.
- **Amounts:** 1500 per matter patch and 1500 per energy node, as placeholders, in [`demo.toml`](demo.toml). With three workers, an energy node runs dry in about five minutes (a Brood War geyser holds 5000), so a side keeps putting up new Refineries or Extractors farther out.
- **Swimmers:** Zerg Drones can swim (Henry, 2026-12-04), so the lake's matter is Zerg's to take. Terran can only contest it with fliers.
- **Checks:** the script checks that every base can be reached on foot from both starts and that the map is exactly symmetric.
- **North-facing cliffs** (Henry, 2026-12-05: "north-facing cliffs don't have a blocked-off row"): after the symmetry check, the script turns each north-facing cliff tile (low ground to its north, high ground to its south) into low ground, 44 in all. The game puts a wall wherever high ground meets low ground with no ramp, so walkers still can't climb there. The map is symmetric except that each north-facing cliff is a wall where its south-facing twin is a row of cliff.
