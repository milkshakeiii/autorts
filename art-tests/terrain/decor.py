"""Decorations: drawn by Nano Banana 3 on a flat magenta sheet at the game's pixel size (a 480x270
key with a raptor and a 1x1 beetle on it for scale), then cut out one by one.

    python decor.py draw THEME           # raw/decor_THEME_<sheet>_<n>.*
    python decor.py cut THEME            # decor/THEME/<n>.png, and previews/decor_THEME.png
"""
import json
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "nano-banana-sprites"))
from gen import generate  # noqa: E402
import round2  # noqa: E402

KW, KH = 480, 270
MAGENTA = (255, 0, 255)
CAST = [("dinosaurs/raptor", 1, 40, 262), ("beetles/beetle1", 0, 82, 262)]
SHEETS = {
    "pre": {
        "plants": "three small ferns, two big ferns, two cycads, a clump of horsetails, a tuft of tall grass, two small "
                  "flowering bushes, a short palm tree and a tall palm tree",
        "objects": "a fallen log, a broken tree stump, a dinosaur rib cage half sunk in the ground, a big dinosaur skull, a "
                   "small scatter of bones, three boulders of different sizes, a cluster of small rocks, a muddy puddle and a "
                   "small steaming vent",
    },
    "moon": {
        "rocks": "three small impact craters, two boulders, a cluster of small rocks, three violet crystal clusters of "
                 "different sizes and a cracked rock slab",
        "wreckage": "rusted science-fiction wreckage: a toppled antenna dish, a broken pipe section, a half-buried metal "
                    "plate, a crashed probe, a spent fuel canister, a broken robot arm, a scatter of metal debris and a small "
                    "landing beacon light",
    },
}


def key():
    im = Image.new("RGBA", (KW, KH), MAGENTA + (255,))
    boxes = []
    for sheet, row, x, y in CAST:
        f, ax, ay = round2.frame(sheet, row)
        im.alpha_composite(f, (x - ax, y - ay))
        l, t, r, b = f.getbbox()
        boxes.append((x - ax + l, y - ay + t, x - ax + r, y - ay + b))
    return im.convert("RGB"), boxes


def prompt(theme, what):
    world = {"pre": "prehistoric Earth", "moon": "science-fiction moon"}[theme]
    return ("Image 1 is a flat magenta sheet with two of the game's creatures standing in its bottom left corner, drawn at "
            "the game's real pixel size. On the magenta, away from them, draw a sheet of separate decorations for a 2D "
            f"real-time strategy game's {world} map, seen from above at a slight angle as the creatures are: {what}. Each "
            "one stands alone with flat magenta all round it, touching nothing else. Each is its true size beside the "
            "creatures. " + round2.STYLE.replace("The low ground and the plateau are clearly different shades, so the height "
                                                 "reads at a glance. ", "") +
            "No ground under them, no shadows on the magenta, no text or labels. Keep the creatures exactly as they are.")


def draw(theme, n=2):
    k, boxes = key()
    kp = HERE / "layouts" / "decor_key.png"
    k.resize((KW * 4, KH * 4), Image.NEAREST).save(kp)
    (HERE / "layouts" / "decor_key.json").write_text(json.dumps(boxes))
    jobs = [(s, i) for s in SHEETS[theme] for i in range(1, n + 1)]

    def one(j):
        s, i = j
        stem = f"decor_{theme}_{s}_{i}"
        if list((HERE / "raw").glob(stem + ".*[gp]")):
            return stem, "had"
        m = generate(prompt(theme, SHEETS[theme][s]), HERE / "raw" / stem, round2.NB3, "16:9", "2K", [kp], tag=f"terrain {stem}")
        return stem, m["px"]
    with ThreadPoolExecutor(8) as ex:
        for r in ex.map(one, jobs):
            print(*r, flush=True)


def background(a):
    """Magenta and the slightly darker magenta at its edges; not violet crystals or pink smoke, which
    have green in them."""
    r, g, b = (a[:, :, i].astype(int) for i in range(3))
    return (g < 48) & (r > 170) & (b > 170) & (np.abs(r - b) < 48)


def fringe(a, fg, passes=2):
    """Magenta-tinted pixels on an object's rim, where its colour ran into the background."""
    from scipy.ndimage import binary_dilation
    r, g, b = (a[:, :, i].astype(int) for i in range(3))
    tint = (r - g > 60) & (b - g > 60) & (np.abs(r - b) < 60)
    out = np.zeros_like(fg)
    for _ in range(passes):
        rim = fg & ~out & binary_dilation(~fg | out)
        new = rim & tint
        if not new.any():
            break
        out |= new
    return out


def outline(rgba, depth=2):
    """NB3's outlines next to the magenta come out purple: those rim pixels take the decoration's own
    darkest colour instead."""
    from scipy.ndimage import binary_erosion
    a = rgba[..., :3].astype(int)
    m = rgba[..., 3] > 0
    r, g, b = a[..., 0], a[..., 1], a[..., 2]
    tint = (r - g > 25) & (b - g > 20) & (np.abs(r - b) < 70) & m
    inner = binary_erosion(np.pad(m, 1), np.ones((3, 3)), depth)[1:-1, 1:-1]
    bad = tint & ~inner
    good = m & ~tint
    if not bad.any() or good.sum() < 10:
        return
    lum = a[good].sum(1)
    dark = a[good][lum <= np.percentile(lum, 6)].mean(0)
    rgba[..., :3][bad] = dark.round().astype(np.uint8)


def cut(theme, min_px=40):
    from scipy.ndimage import label, binary_opening
    boxes = json.loads((HERE / "layouts" / "decor_key.json").read_text())
    outdir = HERE / "decor" / theme
    outdir.mkdir(parents=True, exist_ok=True)
    for old in outdir.glob("*.png"):
        old.unlink()
    n = 0
    sprites = []
    for raw in sorted((HERE / "raw").glob(f"decor_{theme}_*.jpg")):
        w = Image.open(raw).width
        if round2.canvas(raw)[0] != 480:
            print("not on the 480 canvas:", raw.name)
            continue
        im, _, _ = round2.cut(raw, w / 480)
        a = np.array(im)[:KH, :KW]
        fg = ~background(a)
        fg &= ~fringe(a, fg)
        for l, t, r, b in boxes:  # the creatures
            fg[max(0, t - 6):b + 6, max(0, l - 6):r + 6] = False
        fg = binary_opening(fg, np.ones((2, 2)))
        lab, k = label(fg, np.ones((3, 3)))
        for i in range(1, k + 1):
            ys, xs = np.nonzero(lab == i)
            if len(ys) < min_px:
                continue
            y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
            rgba = np.zeros((y1 - y0, x1 - x0, 4), np.uint8)
            sel = lab[y0:y1, x0:x1] == i
            rgba[..., :3] = a[y0:y1, x0:x1]
            rgba[..., 3] = sel * 255
            outline(rgba)
            Image.fromarray(rgba).save(outdir / f"{n:02d}.png")
            sprites.append(rgba)
            n += 1
    # a sheet of them on the game's ground colour, doubled
    W_ = 960
    x = y = 0
    rowh = 0
    sheet = Image.new("RGBA", (W_, 2000), (120, 100, 80, 255))
    for i, s in enumerate(sprites):
        h, w_ = s.shape[:2]
        if x + w_ + 6 > W_:
            x, y, rowh = 0, y + rowh + 6, 0
        sheet.alpha_composite(Image.fromarray(s), (x + 3, y + 3))
        x += w_ + 6
        rowh = max(rowh, h)
    sheet = sheet.crop((0, 0, W_, y + rowh + 6)).convert("RGB")
    sheet.resize((sheet.width * 2, sheet.height * 2), Image.NEAREST).save(HERE / "previews" / f"decor_{theme}.png")
    print(n, "decorations")


if __name__ == "__main__":
    cmd, theme = sys.argv[1], sys.argv[2]
    {"draw": draw, "cut": cut}[cmd](theme)
