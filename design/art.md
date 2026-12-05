# Art

Henry's decisions so far, then Claude's notes. Only the first section is decided.

## Decided (2026-12-04)

- Leaning towards Brood War style pixel art.
- Screen size: leaning toward 960×540, scaled by whole multiples.
- A unit's look is picked from a library of sprites, with color customization available.
- A player can only pick sprites that fit the unit's movement type and attack type. Size doesn't limit the choice.
- The sprite is scaled up or down to match the unit's size, as a form of customization like color.
- The sprite library is 3D models, rendered down to pixel sprites at each unit's size and colors, the way Brood War's units were made. ("That sounds cool, let's do that.")
  - **Reopened** the same evening: "Maybe this is a reason to use pixel art." A subagent is researching whether Nano Banana can output sprite sheets that animate a full unit.

## Claude's notes on scaling pixel art (asked by Henry)

- **Scaling a finished pixel sprite while the game runs doesn't work well:**
  - At sizes in between, some rows of pixels double and others don't, so the sprite looks lumpy and shimmers as it animates.
  - Smoothing it instead blurs it.
  - Whole-number scaling (2×) stays crisp, but its pixels are fatter than everyone else's on screen.
  - Shrinking throws pixels away.
- **It works if the scaling happens before the pixels are made.** That's how Blizzard made Brood War's units: 3D models rendered down into palette sprites. If each library entry is a 3D model, the game can render it at the unit's size and in its colors, then reduce it to the palette. Every size comes out crisp, and color is applied the same way.
- **3D sources also solve facings and animation.** A Brood War style unit needs many facings (Brood War drew 17 and mirrored them to make 32) and several animations, all consistent with each other. That's hard with separate 2D drawings and automatic with a model.
- **The Brood War look forgives this.** Its sprites already look like reduced renders, unlike hand-placed DOS-style pixels.
- **Possible simplification:** a few size steps (say five), rendered when a faction is locked in or ahead of time, instead of every possible size.
