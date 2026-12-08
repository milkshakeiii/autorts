# Buildings: what's inside a building rectangle

Henry's decisions of 2026-12-04.

## In a building rectangle

- **HP**, which also sets how long the building takes to build.
- **Health regen**. Units could also have a repair ability; not needed for now (2026-12-05).
- **Cost**: an adjustable stat. "We'll have to see, we might want to put a non-optional base cost."
- **Defenses**: the same for all buildings. Strong against ranged, medium against special, weak against melee.
- **Vision range**.
- **Size**.
- An optional **ranged attack**.
- Whether it **detects** cloaked units. Buildings can detect, even though they have no abilities in v1.
- Whether it's a **resource dropoff point**.
- Whether it's built on a **resource node**. If it is, it has a **collection speed**.
- Whether it has to be built on the **coast** or on **water**.
- **Supply provided.** There is a supply feature: "The classics have that for a reason." Units can provide supply too, like Zerg overlords.
- **What it builds**, and its **production**: how many it can make at once, or its queue.
  - **Production slots**: how many units it trains at once. Each extra slot adds a flat amount to the building's cost (Henry, 2026-12-05; the amount is open). Its queue holds 4 orders waiting beside the ones under way.
- **Research**: buildings can research upgrades. A research is a line inside the building that researches it, with a wire to each unit it improves. A research can raise a unit's stats, give it an ability, or both.
- Its **prerequisites**.
- **Number in play at start**: how many of this building a faction starts the match with.
- Walls and gates are just regular buildings.

## Elsewhere

- **How a building gets built** (the worker stays, leaves, or is used up) is a property of the **build ability** that units can have.

## Not in v1

"Man you've got me wanting to build a fully featured WC-SC-AoE faction framework! I want it too, but again let's have some restraint."

- Abilities on buildings ("maybe not for buildings").
- ~~Turning into another building ("tempting, but I'd say no for v1").~~ Back in (2026-12-07): a building becomes another by researching an upgrade, and keeps what it could build. See [`design.md`](design.md).
- Garrison ("again tempting but no for v1").
- Lifting off or moving.
