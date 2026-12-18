"""A whole map's art: ground and cliffs quilted from NB3's paintings (tbn.py), decorations scattered
over it (place.py), cut to its own 48 colours.

    python bake.py THEME MAP [SEED]     # bakes/THEME_MAP.png at game pixels
"""
import random
import sys
from pathlib import Path

import numpy as np
from PIL import Image

import place
import round2
import sig
import tbn

HERE = Path(__file__).resolve().parent
T = 32


def bake(theme, mapname, seed=1, colours=48):
    raw = HERE / "bakes" / f"{theme}_{mapname}_raw.png"
    if raw.exists():
        img = np.array(Image.open(raw))
    else:
        img, _, _ = tbn.synth(theme, mapname, seed=seed)
        Image.fromarray(img).save(raw)
    dec, placed = place.decorate(img, mapname, theme, seed=seed)
    out = place.palette(dec, colours)
    Image.fromarray(out).save(HERE / "bakes" / f"{theme}_{mapname}.png")
    print(theme, mapname, len(placed), "decorations", flush=True)
    return out


CAST = [("dinosaurs/raptor", 8), ("dinosaurs/ostrich", 8), ("beetles/beetle1", 8), ("beetles/beetle2", 8),
        ("amphibians/bullfrog", 8), ("amphibians/toad", 8)]


def screen(theme, mapname, tx, ty, units=6, seed=3, w=960, h=420):
    """A screen of the map at (tx, ty) tiles, with a few units on its open ground, doubled as the
    window doubles it."""
    img = Image.open(HERE / "bakes" / f"{theme}_{mapname}.png").convert("RGBA")
    g = sig.classes(mapname)
    rng = random.Random(seed)
    open_ = [(x, y) for y in range(ty + 1, ty + h // T - 1) for x in range(tx + 1, tx + w // T - 1)
             if all(g[y + dy][x + dx] in "LH" for dy in (-1, 0, 1) for dx in (-1, 0, 1))]
    spots = rng.sample(open_, min(units, len(open_)))
    picks = []
    for (x, y), (sheet, rows) in zip(spots, rng.sample(CAST * 2, len(spots))):
        picks.append((y, x, sheet, rng.randrange(rows)))
    for y, x, sheet, row in sorted(picks):
        try:
            f, ax, ay = round2.frame(sheet, row)
        except Exception:
            f, ax, ay = round2.frame(sheet, 0)
        img.alpha_composite(f, (x * T + T // 2 - ax, y * T + T // 2 + 8 - ay))
    crop = img.crop((tx * T, ty * T, tx * T + w, ty * T + h)).convert("RGB")
    return crop.resize((w * 2, h * 2), Image.NEAREST)


if __name__ == "__main__":
    theme, mapname = sys.argv[1], sys.argv[2]
    bake(theme, mapname, int(sys.argv[3]) if len(sys.argv) > 3 else 1)
