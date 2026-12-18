"""What each painting shows, read back by NB3 (2026-12-16).

NB3 moves a plateau a tile or more from its key, once five tiles, and grows or shrinks it; so the
builder can't go by the key. Nor by colour alone: some paintings give the low ground the plateau's
red, some put grass on the plateau. Which ground is raised is a reading of the picture, so NB3 is
shown its own painting and recolours it into a flat key of the same layout. That key, fitted to the
painting's own edges, is what the builder matches.

    python readback.py THEME [WINDOW...]     # reads back every painting of THEME, or those named
"""
import functools
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

import round2
import tbn

HERE = Path(__file__).resolve().parent
KW, KH = tbn.KW, tbn.KH
FLAT = {"H": (176, 176, 176), "F": (0, 0, 0), "L": (96, 96, 96), "R": (200, 200, 0), "W": (40, 80, 170),
        "U": (255, 0, 255)}  # U: the creatures

PROMPT = ("Image 1 is a painting of game terrain seen from above at a slight angle, south at the bottom: low ground, "
          "maybe a raised plateau with rock cliff faces, maybe a ramp or slope up onto it, maybe water, and two "
          "small creatures. Repaint it as a flat colour-coded map of exactly the same size and layout, with every "
          "edge exactly where it is in the painting: the plateau's flat top light grey, every rock cliff face pure "
          "black, the low ground mid grey, any ramp or slope from the low ground up onto the plateau bright yellow, "
          "water blue, and the two creatures magenta. Grass, cracks, pebbles and puddles take the colour of the "
          "ground they lie on. Flat colours only: no texture, no shading, no outlines, no text.")


@functools.lru_cache(maxsize=64)
def painting(stem):
    raw = HERE / "raw" / f"{stem}.jpg"
    im, _, _ = round2.cut(raw, Image.open(raw).width / 480)
    return np.array(im.convert("RGB"))[:KH, :KW]


def ask(stem):
    out = HERE / "raw" / f"read_{stem}"
    if list(out.parent.glob(out.name + ".*[gp]")):
        return stem, "had"
    src = tbn.SRC / f"paint_{stem}.png"
    Image.fromarray(painting(stem)).resize((KW * 4, KH * 4), Image.NEAREST).save(src)
    for attempt in range(2):
        try:
            meta = tbn.generate(PROMPT, out, tbn.NB3, "16:9", "2K", [src], tag=f"terrain readback {stem}")
            return stem, meta["px"]
        except RuntimeError as e:  # now and then refused as "prohibited content", a picture of dirt
            err = str(e)[:80]
    return stem, "failed: " + err


def flat(stem):
    """The read-back key at the painting's size, a class letter a pixel ('U' under the creatures)."""
    p = next(p for p in (HERE / "raw").glob(f"read_{stem}.*") if p.suffix in (".png", ".jpg"))
    im = np.array(Image.open(p).convert("RGB").resize((KW, KH), Image.BOX), np.float32)
    names = list(FLAT)
    cols = np.array([FLAT[c] for c in names], np.float32)
    d = ((im[:, :, None] - cols[None, None]) ** 2).sum(-1)
    return np.frombuffer("".join(names).encode(), np.uint8)[d.argmin(-1)].reshape(KH, KW)


def fit(stem, lab, reach=8):
    """Shifts the read-back key (up to reach px) to where its edges best meet the painting's."""
    img = painting(stem).astype(np.float32)
    lum = img @ np.array([0.3, 0.59, 0.11], np.float32)
    gy, gx = np.gradient(lum)
    mag = np.hypot(gx, gy)
    edge = np.zeros(lab.shape, bool)
    edge[:-1] |= lab[1:] != lab[:-1]
    edge[:, :-1] |= lab[:, 1:] != lab[:, :-1]
    edge &= lab != ord("U")
    ey, ex = np.nonzero(edge[reach:-reach, reach:-reach])
    ey, ex = ey + reach, ex + reach
    best = (-1, 0, 0)
    for dy in range(-reach, reach + 1):
        for dx in range(-reach, reach + 1):
            score = mag[ey + dy, ex + dx].mean() if len(ey) else 0
            if score > best[0]:
                best = (score, dy, dx)
    _, dy, dx = best
    out = np.roll(np.roll(lab, dy, 0), dx, 1)
    # rows and columns rolled in from the far side take their neighbours' instead
    if dy > 0:
        out[:dy] = out[dy]
    elif dy < 0:
        out[dy:] = out[dy - 1]
    if dx > 0:
        out[:, :dx] = out[:, dx:dx + 1]
    elif dx < 0:
        out[:, dx:] = out[:, dx - 1:dx]
    return out, (dy, dx)


def labels(stem, min_px=60):
    """The painting's classes for building: the read-back key fitted to the painting, specks under
    min_px and the creatures given what surrounds them, and the rim drawn round the plateau's top
    where it meets low ground or water, as view.py draws it round the map's."""
    from scipy.ndimage import label as cc, distance_transform_edt
    import view
    g, _ = fit(stem, flat(stem))
    g = g.copy()
    g[g == ord("U")] = 0
    for c in np.unique(g):
        if c == 0:
            continue
        lb, n = cc(g == c)
        g[(np.bincount(lb.ravel()) < min_px)[lb] & (lb > 0)] = 0
    if (g == 0).any():
        iy, ix = distance_transform_edt(g == 0, return_distances=False, return_indices=True)
        g = g[iy, ix]
    low = (g == ord("L")) | (g == ord("W"))
    near = distance_transform_edt(~low) <= view.RIM
    g[(g == ord("H")) & near] = ord("E")
    return g


if __name__ == "__main__":
    theme = sys.argv[1]
    stems = sorted(p.stem for p in (HERE / "raw").glob(f"{tbn.KEYSET}_{theme}_*.jpg"))
    if sys.argv[2:]:
        stems = [s for s in stems if any(w in s for w in sys.argv[2:])]
    with ThreadPoolExecutor(8) as ex:
        for stem, px in ex.map(ask, stems):
            print(stem, px, flush=True)
