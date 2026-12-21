"""Props laid by Nano Banana, not by rule (Henry, 2026-12-17: "take off all the props and tell nanobanana to
place props that fit in well with the environment").

It is shown the bare rule bake (build.py --props=none) a window at a time, every art pixel a 2x2 block, and
asked to add props that fit. What it changed is taken as its props. Each one is kept only where it stands
wholly on one stretch of flat open ground (the bake's _ground mask): off every cliff face, stair, water and
rim stone, and away from bases and minerals.

    python rules/nbprops.py THEME MAP [X0,Y0 ...] [--win=1024]   # windows by their top-left px; none: the whole
                                                                 # map. --win: 1024 px windows, sent as 2K

The terrain stays exactly the bare bake. The props get colours of their own (PROP_COLOURS) on top of its 48,
so a violet crystal or a rusty barrel keeps its colour; each prop pixel takes the nearest of the two sets.

Writes raw/props/ (what was sent and what came back; a window already there is not asked again) and
bakes/rules/THEME_MAP_nb.png, with bakes/rules/THEME_MAP_nb_windows.png showing each window's three stages.
"""
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import (binary_dilation, binary_fill_holes, binary_opening, binary_propagation, center_of_mass,
                           label)

HERE = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "nano-banana-sprites"))
import gen    # noqa: E402
import place  # noqa: E402

NB3 = "gemini-nano-banana-3"
WIN = 512       # a window, px; sent at 2x
STRIDE = 448    # windows overlap, so a prop cut by one window's edge is whole in the next
EDGE = 12       # a prop must lie this far inside its window
PROP_COLOURS = 16
# units walk over props, so a prop must be small or lie flat (Henry, 2026-12-17: "if some of the props are too
# big, it will look weird for the units to walk ontop of them"): about half a tile at most, or a tile if it
# lies flat; its shadow not counted
MAX_W, MAX_H = 30, 26
FLAT_W, FLAT_H = 44, 18
ASK = "half"   # which prompt asked: part of each window's file name, so a new prompt asks afresh

WORLD = {
    "moon": dict(world="It is a moon: pale grey-blue regolith on the low ground, dark basalt plateaus with "
                       "layered grey cliffs, dark blue methane ice.",
                 props="small rocks and pebbles, scatters of rock chips, small bits of crashed sci-fi debris (a bent "
                       "panel, a strip of metal, a few bolts, a small broken part), a small violet crystal cluster, a "
                       "flat cracked slab of rock flush with the ground",
                 low="pale low ground", top="dark plateau tops", water="ice",
                 extra="- No craters: the ground already has its own.\n"),
    "pre": dict(world="It is prehistoric earth: brown dirt and grass on the low ground, red earth plateaus with "
                      "red layered cliffs, blue water.",
                props="small rocks and pebbles, small ferns and tufts of grass, a few small flowers, scattered "
                      "bones, now and then a small skull, a little flat rock slab flush with the ground, a small mud "
                      "patch",
                low="low ground", top="red plateau tops", water="water", extra=""),
    # 2026-12-20. Henry asked for the arena's: "geometric shapes for decorations"; the cave's are Claude's.
    "cave": dict(world="It is a muddy underground cavern: wet dark-brown mud on the low ground, pale packed-clay "
                       "shelves with layered earth-and-rock cliffs, murky brown-green pools.",
                 props="small rocks and pebbles, little clusters of pale cave mushrooms, a few small glowing "
                       "blue-green fungi, thin roots poking out of the mud, scattered small bones, a small puddle, a "
                       "flat stone slab flush with the ground",
                 low="mud", top="pale shelves", water="pools",
                 extra="- Nothing standing tall: no stalagmites, pillars or crystals.\n"),
    # asked afresh once its floor turned to hexagons (2026-12-20): props laid on the old panels brought bits of
    # the panels' seams with them, scribbles on the hexagons
    "arena": dict(ask="hex",
                  world="It is an abstract holographic training arena: a grey floor of hexagonal tiles ruled with thin "
                        "dark lines, lighter grey platforms with straight edges, flat ruled walls, black glossy pits.",
                  props="small simple geometric shapes in greys and white: a small cube, a small pyramid, a short "
                        "hexagonal block, a ring lying flat, a ball half sunk in the floor, and now and then a flat "
                        "marking drawn on the floor in thin white lines (a circle, a triangle, a hexagon outline, a "
                        "few chevrons)",
                  low="floor", top="platform tops", water="pits",
                  extra="- Geometric and clean: straight edges and true circles, nothing natural (no rocks, plants "
                        "or debris).\n"),
}

PROMPT = """This picture is a piece of a pixel-art map for a real-time strategy game, seen from above at a \
three-quarter angle like StarCraft. Every art pixel is drawn as a 2x2 block. {world} The sun is in the upper \
left, so shadows fall to the lower right.

Add props that belong in this place: {props}. Put them in natural clusters and leave some ground bare: about \
{n} props in all.

The game's units walk over these props, so keep them low. A map tile is 32 art pixels and a unit is about \
one tile: no prop may be bigger than about half a tile (16 art pixels) unless it lies flat on the ground. So \
no trees, palms, boulders, logs, stumps, standing barrels, antennas or machines.

Rules for the props:
- Only on flat open ground: the {low} or the {top}. Never on a cliff face, on the stairs or in the {water}, and \
never touching the edge of a cliff or a plateau.
{extra}- The same pixel art as the rest: 2x2 pixel blocks, the same colours, a dark outline, and a small shadow \
to each prop's lower right.
- Change nothing else. Every pixel that is not part of a new prop or its shadow must stay exactly as it is, in \
the same place and the same colour."""


def ask(theme, m, bare, x0, y0):
    """Nano Banana's version of one window, at 1x, and the window as it was sent to it; None if the call failed.

    A window asked before is not asked again, and its props are read against what it was sent then, not the bare
    map as it is now: where a rule has changed the map since (stairs given landings, 2026-12-20), the old answer
    still shows the old ground, and that difference isn't a prop."""
    d = HERE / "raw" / "props"
    d.mkdir(parents=True, exist_ok=True)
    ask = WORLD[theme].get("ask", ASK)
    stem = f"{theme}_{m}_{x0}_{y0}" + (f"_w{WIN}" if WIN != 512 else "") + (f"_{ask}" if ask else "")
    sent = d / f"{stem}_in.png"
    got = next((f for f in d.glob(f"{stem}_out.*") if f.suffix in (".png", ".jpg", ".webp")), None)
    if got is None or not sent.exists():
        Image.fromarray(bare[y0:y0 + WIN, x0:x0 + WIN]).resize((2 * WIN, 2 * WIN), Image.NEAREST).save(sent)
    then = np.array(Image.open(sent).convert("RGB"))[::2, ::2].astype(np.float32)
    if got is None:
        try:
            n = round(10 * (WIN / 512) ** 2)
            meta = gen.generate(PROMPT.format(n=n, **WORLD[theme]), d / f"{stem}_out.png", model=NB3,
                                aspect_ratio="1:1", image_size="1K" if WIN <= 512 else "2K", inputs=[sent],
                                tag=f"terrain props {stem}")
        except RuntimeError as e:
            print(stem, "failed:", str(e)[:200], flush=True)
            return None
        got = Path(meta["out"])
    return then, np.array(Image.open(got).convert("RGB").resize((WIN, WIN), Image.BOX)).astype(np.float32)


def props_in(sent, got, ground):
    """The props in got (what changed from sent): (kept, refused) masks. A prop is kept if it stands wholly on
    one kind of open ground, well inside the window."""
    d = np.linalg.norm(got - sent, axis=2)
    base = float(np.median(d))
    core = binary_opening(d > max(40.0, 4 * base), iterations=1)
    # each prop grown out over its softer pixels (its shadow, its outline), a few px at most
    near = binary_dilation(core, iterations=6) & (d > max(18.0, 2 * base))
    mask = binary_fill_holes(binary_propagation(core, mask=near | core))
    lab, n = label(mask)
    # the prop itself, without its shadow (the ground darkened, its colour kept)
    ratio = got / (sent + 1.0)
    shade = (ratio.max(2) - ratio.min(2) < 0.12) & (ratio.mean(2) < 0.92)
    strong = (d > max(40.0, 4 * base)) & ~shade
    kept, refused = np.zeros(mask.shape, bool), np.zeros(mask.shape, bool)
    h, w = mask.shape
    for i in range(1, n + 1):
        ys, xs = np.nonzero(lab == i)
        if len(ys) < 16:
            continue
        if ys.min() < EDGE or xs.min() < EDGE or ys.max() >= h - EDGE or xs.max() >= w - EDGE:
            continue   # another window has it whole
        g = ground[ys, xs]
        cy, cx = np.nonzero(strong[ys.min():ys.max() + 1, xs.min():xs.max() + 1] & (lab[ys.min():ys.max() + 1, xs.min():xs.max() + 1] == i))
        if len(cy):
            pw, ph = cx.max() - cx.min() + 1, cy.max() - cy.min() + 1
            small = (pw <= MAX_W and ph <= MAX_H) or (pw <= FLAT_W and ph <= FLAT_H)
        else:
            small = True
        (kept if small and g.min() > 0 and g.min() == g.max() else refused)[ys, xs] = True
    return kept, refused, base


def run(theme, m, windows=None):
    name = f"{theme}_{m}"
    suffix = f"_w{WIN}" if WIN != 512 else ""
    rules = HERE / "bakes" / "rules"
    bare = np.array(Image.open(rules / f"{name}_bare.png").convert("RGB"))
    ground = np.array(Image.open(rules / f"{name}_ground.png"))
    H, W = ground.shape
    if not windows:
        ys = list(range(0, H - WIN, STRIDE)) + [H - WIN]
        xs = list(range(0, W - WIN, STRIDE)) + [W - WIN]
        windows = [(x, y) for y in ys for x in xs]
    with ThreadPoolExecutor(6) as ex:
        gots = list(ex.map(lambda xy: ask(theme, m, bare, *xy), windows))
    taken = np.zeros((H, W), bool)
    props = np.zeros((H, W, 3), np.float32)
    sheet = []
    nk = nr = 0
    # each spot belongs to one window, the one whose middle is nearest: a prop is kept only from the window
    # it belongs to, so where windows overlap the props aren't twice as thick
    mids = np.array([(x + WIN / 2, y + WIN / 2) for x, y in windows])
    for j, ((x0, y0), asked) in enumerate(zip(windows, gots)):
        if asked is None:
            continue
        sent, got = asked
        kept, refused, base = props_in(sent, got, ground[y0:y0 + WIN, x0:x0 + WIN])
        lab, n = label(kept)
        for i, (cy, cx) in enumerate(center_of_mass(kept, lab, range(1, n + 1)), 1):
            if np.argmin(((mids - (x0 + cx, y0 + cy)) ** 2).sum(1)) != j:
                kept[lab == i] = False
        kept &= ~taken[y0:y0 + WIN, x0:x0 + WIN]   # a prop two windows both have: the first one's
        lab, n = label(kept)
        nk += n
        nr += label(refused)[1]
        props[y0:y0 + WIN, x0:x0 + WIN][kept] = got[kept]
        taken[y0:y0 + WIN, x0:x0 + WIN] |= kept
        shown = got.copy()
        shown[binary_dilation(refused, iterations=2) & ~refused] = (255, 0, 0)
        sheet.append((x0, y0, shown, base))
        print(f"{name} {x0},{y0}: {n} kept, {label(refused)[1]} refused, re-render noise {base:.1f}", flush=True)
    out = bare.copy()
    if taken.any():
        px = np.clip(props[taken], 0, 255).astype(np.uint8)
        own = np.array(Image.fromarray(px[None]).quantize(PROP_COLOURS, method=Image.Quantize.MEDIANCUT, kmeans=4,
                                                         dither=Image.Dither.NONE).convert("RGB"))[0]
        pal = np.concatenate([np.unique(bare.reshape(-1, 3), axis=0), np.unique(own, axis=0)]).astype(np.float32)
        near = np.argmin(((px[:, None, :].astype(np.float32) - pal[None]) ** 2).sum(2), 1)
        out[taken] = pal[near].astype(np.uint8)
    Image.fromarray(out).save(rules / f"{name}_nb{suffix}.png")
    # each window: what was sent, what came back (refused props ringed red), what was kept
    if 0 < len(sheet) <= 8:   # none when every call failed (out of credit, say)
        o = Image.new("RGB", (3 * WIN + 32, len(sheet) * (WIN + 16)), "white")
        for j, (x0, y0, shown, _) in enumerate(sheet):
            y = j * (WIN + 16)
            o.paste(Image.fromarray(bare[y0:y0 + WIN, x0:x0 + WIN]), (0, y))
            o.paste(Image.fromarray(np.clip(shown, 0, 255).astype(np.uint8)), (WIN + 16, y))
            o.paste(Image.fromarray(out[y0:y0 + WIN, x0:x0 + WIN]), (2 * WIN + 32, y))
        o.save(rules / f"{name}_nb{suffix}_windows.png")
    print(name, nk, "props kept,", nr, "refused", flush=True)


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    opts = dict(a[2:].split("=", 1) for a in sys.argv[1:] if a.startswith("--"))
    if "win" in opts:
        WIN = int(opts["win"])
        STRIDE = WIN - 64
    theme, m = args[0], args[1]
    wins = [tuple(int(v) for v in a.split(",")) for a in args[2:]]
    run(theme, m, wins or None)
