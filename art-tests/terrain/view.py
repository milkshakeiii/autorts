"""The map as the camera sees it, for keys and for building (Henry, 2026-12-16).

The game's wall tiles are impassable, but they are not all cliff face. Seen from the south at a slant, a
plateau shows its rock face only on its south side; its back and side edges are only a rim, the low ground
right behind. Painted as walls, NB3 stood them up as ridges, posts and shadow bands. So here walls count as
the plateau they belong to, and the face is the plateau's bottom FACE_H px wherever low ground or water lies
straight below it: one height everywhere.

Classes: L low, H plateau top, F cliff face, E the plateau's back or side rim, R ramp, W water.

    python view.py test THEME VARIANT WINDOW...   # paints WINDOW (map_x_y) from a view key
    python view.py sources THEME VARIANT N        # paints the N windows tbn.sources would
    python view.py rims THEME VARIANT MAP N       # paints N windows of MAP with the most back and side edges
"""
import json
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

import tbn
import round2
import sig

HERE = Path(__file__).resolve().parent
T, KW, KH = tbn.T, tbn.KW, tbn.KH
SIGMA = 24    # wider than the old keys' 16: the game's wall staircases skip a step now and then
FACE_H = 36   # the cliff's height on screen, px: a wall tile and a bit
RIM = 5       # how far in from the back and side edges the rim runs, px
_view = {}


def view_labels(m):
    if m in _view:
        return _view[m]
    from scipy.ndimage import gaussian_filter, distance_transform_edt
    g = np.array([[ord(c) for c in r] for r in sig.classes(m)], np.uint8)
    g[g == ord("C")] = ord("H")
    up = np.repeat(np.repeat(g, T, 0), T, 1)
    best = np.full(up.shape, -1.0, np.float32)
    lab = np.zeros(up.shape, np.uint8)
    for c in b"LHRW":
        f = gaussian_filter((up == c).astype(np.float32), SIGMA, mode="nearest")
        lab[f > best] = c
        np.maximum(best, f, out=best)
    # a wall or plateau the smoothing would all but wipe out keeps a rounded blob where it was
    from scipy.ndimage import label as components
    comp, n = components(g == ord("H"))
    for i in range(1, n + 1):
        ys, xs = np.nonzero(comp == i)
        ty0, ty1, tx0, tx1 = max(ys.min() - 1, 0), ys.max() + 2, max(xs.min() - 1, 0), xs.max() + 2
        part = np.repeat(np.repeat(comp[ty0:ty1, tx0:tx1] == i, T, 0), T, 1)
        sub = lab[ty0 * T:ty1 * T, tx0 * T:tx1 * T]
        if (sub[part] == ord("H")).mean() < 0.5:
            sub[gaussian_filter(part.astype(np.float32), 6) > 0.5] = ord("H")
    raised = lab == ord("H")
    low = (lab == ord("L")) | (lab == ord("W"))
    # how far down to the plateau's bottom edge, and what lies below it
    h, w = lab.shape
    run = np.zeros((h, w), np.int32)
    below_low = np.zeros((h, w), bool)
    for y in range(h - 1, -1, -1):
        if y == h - 1:
            run[y] = raised[y]
            below_low[y] = False
        else:
            run[y] = np.where(raised[y], run[y + 1] + 1, 0)
            below_low[y] = np.where(raised[y], np.where(raised[y + 1], below_low[y + 1], low[y + 1]), False)
    face = raised & below_low & (run <= FACE_H)
    out = lab.copy()
    out[face] = ord("F")
    near_low = distance_transform_edt(~low) <= RIM
    out[raised & ~face & near_low] = ord("E")
    _view[m] = out
    return out


def window(m, x0, y0, w=KW, h=KH):
    lab = view_labels(m)
    ys = np.clip(np.arange(y0 * T, y0 * T + h), 0, lab.shape[0] - 1)
    xs = np.clip(np.arange(x0 * T, x0 * T + w), 0, lab.shape[1] - 1)
    return lab[np.ix_(ys, xs)]


VKEY_RGB = {'L': (96, 96, 96), 'H': (176, 176, 176), 'F': (24, 24, 24), 'R': (136, 136, 136),
            'W': (40, 80, 170)}
RIM_RGB = {"a": (176, 176, 176), "b": (24, 24, 24)}

LEGEND = {
    "a": ("mid grey is low ground, light grey is a raised plateau seen from the south at a slant, black is the "
          "plateau's rock cliff face, the striped patch is a ramp from the low ground up onto the plateau, and "
          "blue is water. The camera sees the cliff face only on the plateau's south side, where the key is black, "
          "all of one height. Its back and side edges, where light grey meets mid grey, are only its rim: a crisp "
          "rocky lip with the low ground right behind it, no wall, no ridge, no trench and no shadow band. "),
    "b": ("mid grey is low ground, light grey is a raised plateau seen from the south at a slant, black is the "
          "plateau's rock cliff face, the striped patch is a ramp from the low ground up onto the plateau, and "
          "blue is water. The camera sees the cliff face only on the plateau's south side, where the key is a wide "
          "black band, all of one height. The thin black line round the plateau's back and side edges is only its "
          "rim: there the cliff drops away out of sight, so show a crisp rocky lip with the low ground right "
          "behind it, no wall, no ridge, no trench and no shadow band. "),
}
TAIL = ("The key's colours are only a key: none of them should show. Keep the plateau, cliffs, ramp and water "
        "where the key puts them, at the same size, with natural irregular edges. Where the key has no ramp, the "
        "cliff has no way up. Water only where the key is blue, and nowhere else. ")


def make_key(m, x0, y0, variant):
    cls = tbn.window_classes(m, x0, y0)
    lab = window(m, x0, y0)
    a = np.zeros((KH, KW, 3), np.uint8)
    for c, rgb in VKEY_RGB.items():
        a[lab == ord(c)] = rgb
    a[lab == ord("E")] = RIM_RGB[variant]
    stripe = (lab == ord("R")) & ((np.arange(KH) % 8) < 3)[:, None]
    a[stripe] = (150, 150, 150)
    im = Image.fromarray(a).convert("RGBA")
    cast = tbn.place_cast(cls)
    boxes = []
    for sheet, row, x, y in sorted(cast, key=lambda c: c[3]):
        f, ax, ay = round2.frame(sheet, row)
        im.alpha_composite(f, (x - ax, y - ay))
        l, t, r, b = f.getbbox()
        boxes.append((x - ax + l, y - ay + t, x - ax + r, y - ay + b))
    return im.convert("RGB"), cast, boxes


# Henry (2026-12-20): "i'm looking for two more tilesets: a muddy, underground one, and an abstract holographic
# arena one (can still have shadows, i'm thinking medium-to-light grey with black highlights and straight lines
# for texture. geometric shapes for decorations.)". Each: what it is, then what plain ground may show, in place
# of tbn.NO_DECOR; and words of the legend to change. The water's look in each is Claude's.
MORE_THEMES = {
    "cave": dict(
        what=("a muddy underground cavern: the low ground wet dark-brown mud, churned and rutted, with shallow "
              "puddles, footprints and drag marks; the raised ground a shelf of packed grey-brown clay and stone, "
              "drier and lighter than the mud below; the cliffs layered earth and dark rock with thin roots "
              "poking out and wet mud streaking down them; the water a still, murky underground pool of dark "
              "brown-green water with a slick of mud at its edge. The light is dim and earthy, but the low "
              "ground, the shelf and the pool are clearly different shades. "),
        surface=("No decorations: no mushrooms, roots, bones, rocks, boulders, crystals or wreckage lying on the "
                 "ground. Only the ground's own surface: its mud, ruts, footprints, cracks, wet sheen, small "
                 "pebbles. "),
        words={}),
    "arena": dict(
        what=("an abstract holographic training arena, a simulation space: the low ground a flat medium-grey "
              "floor whose only texture is straight lines: thin black lines making a loose grid of panels of "
              "different sizes, seams and inset grooves, some panels a shade lighter or darker; the raised "
              "platforms a lighter grey with the same straight-line texture, their edges straight lines with "
              "clean bevelled corners; the cliff faces flat upright grey walls ruled with straight black lines; "
              "the ramps a flight of straight grey steps; the water a sunken pit of glossy black liquid with "
              "straight streaks of light reflected in it. Medium to light greys with black lines and black "
              "accents, almost no other colour. Shadows are clean and dark grey. "),
        surface=("No decorations: no shapes, blocks, pillars or objects on the floor. Only the floor's own "
                 "surface: its panels and straight lines. "),
        words={"rock cliff face": "wall face", "a crisp rocky lip": "a crisp straight edge",
               "natural irregular edges": "straight edges"}),
}


def prompt(theme, variant):
    if theme in MORE_THEMES:
        t = MORE_THEMES[theme]
        legend, tail = LEGEND[variant], TAIL
        for a, b in t["words"].items():
            legend, tail = legend.replace(a, b), tail.replace(a, b)
        what, surface = t["what"], t["surface"]
    else:
        legend, tail, what, surface = LEGEND[variant], TAIL, round2.THEMES[theme], tbn.NO_DECOR
    return ("Image 1 is a layout key for one screen of a 2D real-time strategy game map, seen from above at a slight "
            "angle with south at the bottom. Two of the game's creatures stand on it, drawn at the game's real pixel "
            "size. In the key, " + legend + tail + "Paint the finished game terrain as " +
            what + surface + round2.STYLE + "Keep the creatures exactly as they are, where "
            "they are, unchanged. No other units, no buildings, text, labels, interface or frame.")


def draw(theme, variant, m, x0, y0, stem=None):
    stem = stem or f"view{variant}_{theme}_{m}_{x0}_{y0}"
    key, cast, boxes = make_key(m, x0, y0, variant)
    kp = tbn.SRC / f"vkey{variant}_{m}_{x0}_{y0}.png"
    key.resize((KW * 4, KH * 4), Image.NEAREST).save(kp)
    (tbn.SRC / f"vkey{variant}_{m}_{x0}_{y0}.json").write_text(json.dumps({"map": m, "x0": x0, "y0": y0, "cast": cast, "boxes": boxes}))
    if list((HERE / "raw").glob(stem + ".*[gp]")):
        return stem, "had"
    meta = tbn.generate(prompt(theme, variant), HERE / "raw" / stem, tbn.NB3, "16:9", "2K", [kp], tag=f"terrain view {stem}")
    return stem, meta["px"]


def sources(theme, variant, n):
    """The same windows the earlier keys were drawn for (tbn.sources), from view keys."""
    chosen = [c[0] for c in sig.windows(KW // T, KH // T, n)[0]]
    with ThreadPoolExecutor(8) as ex:
        for stem, px in ex.map(lambda c: draw(theme, variant, *c), chosen):
            print(stem, px, flush=True)



def rim_windows(m, n):
    """n windows of map m, chosen one by one for the most rim (back and side edges) not yet in a
    window: those edges are scarce in paintings of the game's maps, most of whose plateau edges are
    faces."""
    lab = view_labels(m)
    rim = (lab == ord("E")).astype(np.int64)
    th, tw = lab.shape[0] // T, lab.shape[1] // T
    wt, ht = KW // T, KH // T
    left = rim.copy()
    out = []
    for _ in range(n):
        ic = np.pad(np.cumsum(np.cumsum(left, 0), 1), ((1, 0), (1, 0)))
        best = None
        for y0 in range(0, th - ht):
            for x0 in range(0, tw - wt + 1):
                ys, xs = y0 * T, x0 * T
                c = ic[ys + KH, xs + KW] - ic[ys, xs + KW] - ic[ys + KH, xs] + ic[ys, xs]
                if best is None or c > best[0]:
                    best = (c, x0, y0)
        c, x0, y0 = best
        if c < 200:
            break
        out.append((m, x0, y0))
        left[y0 * T:y0 * T + KH, x0 * T:x0 * T + KW] = 0
    return out


if __name__ == "__main__":
    if sys.argv[1] == "sources":
        sources(sys.argv[2], sys.argv[3], int(sys.argv[4]))
    if sys.argv[1] == "rims":
        theme, variant, m, n = sys.argv[2], sys.argv[3], sys.argv[4], int(sys.argv[5])
        with ThreadPoolExecutor(8) as ex:
            for stem, px in ex.map(lambda c: draw(theme, variant, *c), rim_windows(m, n)):
                print(stem, px, flush=True)
    if sys.argv[1] == "test":
        theme, variant = sys.argv[2], sys.argv[3]
        jobs = []
        for wname in sys.argv[4:]:
            m, x0, y0 = wname.rsplit("_", 2)
            jobs.append((m, int(x0), int(y0)))
        with ThreadPoolExecutor(8) as ex:
            for stem, px in ex.map(lambda j: draw(theme, variant, *j), jobs):
                print(stem, px, flush=True)

