"""Round 2: terrain at the units' pixel size and in their style (Henry: "I think we have to
match the palette and resolution of the units").

    python round2.py draw JOB [JOB ...]   # raw/r2_<job>.*; JOB is <theme>_<layout>_<anchor>_<n>
    python round2.py cut JOB [JOB ...]    # previews/r2_<job>.png

The key is one stretch of a map at W x H game px, drawn 4 px a game px, with a few of the
game's units standing on it at their real size (anchor "in"), or shown beside it in a
second picture at the same scale (anchor "ref"). Cutting finds the picture's own pixel
grid and takes one colour a cell, then maps it to a palette: the units' own (the sprite
atlas's 96), or the terrain's own few.
"""
import sys
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(HERE.parent / "nano-banana-sprites"))
from gen import generate  # noqa: E402
from layout import KEY as COLOURS, read, ground as ground_under  # noqa: E402

NB3 = "gemini-nano-banana-3"
W, H, T, UP = 704, 396, 32, 4
# Round 3: the key exactly NB3's own pixel-art canvas, 640x360, so its pixels are the game's.
SIZE = {"canyon": (704, 396), "fords": (704, 396), "canyon3": (640, 360), "fords3": (640, 360),
        # Round 4: the key as big as NB3's smaller canvas, 480x270, to see if it then draws a pixel a game px.
        "canyon4": (480, 270), "fords4": (480, 270)}
# (map, first tile x, first tile y) of each stretch, and where its units stand (sheet, facing row, x, y).
LAYOUTS = {
    "canyon": ("canyon", 19, 15, [("dinosaurs/raptor", 1, 470, 120), ("dinosaurs/raptor", 0, 500, 150),
                                  ("beetles/beetle2", 1, 180, 140), ("beetles/beetle1", 0, 250, 220),
                                  ("dinosaurs/ostrich", 2, 600, 300)]),
    "fords": ("fords", 48, 30, [("dinosaurs/raptor", 1, 130, 330), ("dinosaurs/raptor", 0, 165, 350),
                                ("beetles/beetle2", 1, 440, 130), ("beetles/beetle1", 0, 200, 60),
                                ("dinosaurs/ostrich", 2, 420, 350)]),
    "canyon3": ("canyon", 20, 16, [("dinosaurs/raptor", 1, 440, 140), ("dinosaurs/raptor", 0, 470, 170),
                                   ("beetles/beetle2", 1, 150, 110), ("beetles/beetle1", 0, 220, 220),
                                   ("dinosaurs/ostrich", 2, 560, 300)]),
    "fords3": ("fords", 49, 30, [("dinosaurs/raptor", 1, 120, 300), ("dinosaurs/raptor", 0, 150, 322),
                                 ("beetles/beetle2", 1, 400, 110), ("beetles/beetle1", 0, 170, 50),
                                 ("dinosaurs/ostrich", 2, 380, 320)]),
    "canyon4": ("canyon", 22, 19, [("dinosaurs/raptor", 1, 360, 90), ("dinosaurs/raptor", 0, 392, 118),
                                   ("beetles/beetle2", 1, 110, 80), ("beetles/beetle1", 0, 180, 170),
                                   ("dinosaurs/ostrich", 2, 420, 215)]),
    "fords4": ("fords", 52, 31, [("dinosaurs/raptor", 1, 160, 235), ("dinosaurs/raptor", 0, 192, 257),
                                 ("beetles/beetle2", 1, 330, 70), ("beetles/beetle1", 0, 60, 40),
                                 ("dinosaurs/ostrich", 2, 300, 230)]),
}


def frame(sheet, row):
    meta = tomllib.load(open(ROOT / "art" / f"{sheet}.toml", "rb"))
    (cw, ch), (px, py) = meta["cell"], meta["point"]
    im = Image.open(ROOT / "art" / f"{sheet}.png").convert("RGBA")
    r = meta["stand"]["row"] + row
    return im.crop((0, r * ch, cw, r * ch + ch)), px, py


def key(layout, units=True):
    """The key at game px (W x H), with its units if asked."""
    name, x0, y0, cast = LAYOUTS[layout]
    W, H = SIZE[layout]
    rows = read(name)
    im = Image.new("RGBA", (W, H))
    px = im.load()
    for y in range(H):
        for x in range(W):
            tx, ty = x0 + x // T, y0 + y // T
            ch = rows[ty][tx] if 0 <= ty < len(rows) and 0 <= tx < len(rows[0]) else '.'
            if ch not in COLOURS:
                ch = ground_under(rows, tx, ty)
            c = COLOURS[ch]
            if ch == '/' and (y % 8) < 3:
                c = (150, 150, 150)
            px[x, y] = c + (255,)
    if units:
        for sheet, row, x, y in sorted(cast, key=lambda c: c[3]):
            f, ax, ay = frame(sheet, row)
            im.alpha_composite(f, (x - ax, y - ay))
    return im


def cast_strip():
    """The units side by side on flat grey, for the "ref" anchor."""
    fs = [frame(s, r)[0] for s, r, *_ in LAYOUTS["canyon"][3]]
    w = sum(f.width for f in fs) + 8 * (len(fs) + 1)
    h = max(f.height for f in fs) + 16
    im = Image.new("RGBA", (w, h), (128, 128, 128, 255))
    x = 8
    for f in fs:
        im.alpha_composite(f, (x, h - 8 - f.height))
        x += f.width + 8
    return im


THEMES = {
    "moon": ("a science-fiction moon: pale grey-blue regolith dust with small craters and tracks, a darker "
             "basalt plateau, layered grey rock cliffs, the water a frozen pool of dark blue methane ice with a "
             "frosty rim. Decorations, sparingly: small craters, boulders and pebbles, a few violet crystal "
             "shards, rusted sci-fi wreckage, a toppled antenna, pipes and plates half sunk in the dust. "),
    "pre": ("prehistoric Earth: brown earth and patches of short green grass on the low ground, a reddish "
            "volcanic rock plateau with moss, layered red-brown rock cliffs with ferns at their foot, the water "
            "a clear shallow river with muddy banks and reeds. Decorations, sparingly: ferns, cycads, horsetails, "
            "fallen logs, boulders, a half-buried dinosaur rib cage, a skull, puddles. "),
}
LEGEND = ("mid grey is low ground, light grey is a raised plateau, black is the plateau's rock cliff face, "
          "the striped patch is a ramp from the low ground up onto the plateau, and blue is water. The key's "
          "colours and its square steps are only a key: none of them should show. Keep the plateau, cliffs, "
          "ramp and water where the key puts them, at the same size, with natural irregular edges. Where the "
          "key has no ramp, the cliff has no way up. Water only where the key is blue, and nowhere else: no "
          "streams, rivers or pools anywhere else. ")
STYLE = ("Pixel art in exactly the same style as these creatures: the same pixel size (one terrain pixel is "
         "exactly as big as one of their pixels), crisp hard-edged pixels, the same kind of palette: a few flat "
         "colour ramps of 3 to 5 shades per material, clean shapes, and a 1-pixel dark outline around every "
         "rock, boulder, plant, bone and piece of wreckage, as the creatures have. No blur, no soft gradients, "
         "no painterly texture, no noise; little dithering. The low ground and the plateau are clearly "
         "different shades, so the height reads at a glance. Light from the top left. ")


def prompt(theme, anchor):
    if anchor == "in":
        return ("Image 1 is a layout key for one screen of a 2D real-time strategy game map, seen from above at a "
                "slight angle with south at the bottom. A few of the game's creatures stand on it, drawn at the "
                "game's real pixel size. In the key, " + LEGEND + "Paint the finished game terrain as " +
                THEMES[theme] + STYLE + "Keep the creatures exactly as they are, where they are, unchanged. "
                "No other units, no buildings, text, labels, interface or frame.")
    return ("Image 1 is a layout key for one screen of a 2D real-time strategy game map, seen from above at a "
            "slight angle with south at the bottom. Image 2 shows the game's creatures, at the same scale as "
            "image 1: their pixels are the game's pixels. In the key, " + LEGEND + "Paint the finished game "
            "terrain as " + THEMES[theme] + STYLE + "Only terrain: no creatures, units, buildings, text, labels, "
            "interface or frame.")


def draw(job):
    theme, layout, anchor, _ = job.split("_")
    W, H = SIZE[layout]
    k = key(layout, anchor == "in").convert("RGB").resize((W * UP, H * UP), Image.NEAREST)
    kp = HERE / "layouts" / f"r2_{layout}_{anchor}.png"
    k.save(kp)
    inputs = [kp]
    if anchor == "ref":
        s = cast_strip().convert("RGB")
        s = s.resize((s.width * UP, s.height * UP), Image.NEAREST)
        sp = HERE / "layouts" / "r2_cast.png"
        s.save(sp)
        inputs.append(sp)
    size = "2K" if job.split("_")[-1].startswith("h") else "4K"
    m = generate(prompt(theme, anchor), HERE / "raw" / f"r2_{job}", NB3, "16:9", size, inputs, tag=f"terrain r2 {job}")
    print(job, m["px"], m["secs"], flush=True)


# ---- cutting to the picture's own pixels ------------------------------------------------------------

def grid(a, axis, lo=5.0, hi=12.0):
    """The period and phase of the pixel grid along an axis, from where colour changes."""
    g = np.abs(np.diff(a.astype(np.float32), axis=axis)).sum(axis=2)
    e = g.sum(axis=1 - axis)
    e = e / (e.mean() + 1e-6)
    best = (0, lo, 0)
    n = len(e)
    for p in np.arange(lo, hi, 0.02):
        for ph in np.arange(0, p, 0.25):
            idx = np.round(np.arange(ph, n - 1, p)).astype(int)
            idx = idx[idx < n]
            s = e[idx].mean()
            if s > best[0]:
                best = (s, p, ph)
    return best


def cut(raw, period=None):
    """One colour a cell of the picture's own grid: the commonest, after a light snap of the grain."""
    a = np.array(Image.open(raw).convert("RGB"))
    sx, px_, phx = grid(a, 1)
    sy, py_, phy = grid(a, 0)
    if period:
        px_ = py_ = period
    xs = np.arange((phx + px_ / 2) % px_, a.shape[1], px_)
    ys = np.arange((phy + py_ / 2) % py_, a.shape[0], py_)
    out = np.zeros((len(ys), len(xs), 3), np.uint8)
    r = max(1, int(min(px_, py_) * 0.3))
    for j, y in enumerate(ys):
        for i, x in enumerate(xs):
            y0, x0 = int(y), int(x)
            patch = a[max(0, y0 - r):y0 + r + 1, max(0, x0 - r):x0 + r + 1].reshape(-1, 3)
            out[j, i] = np.median(patch, axis=0)
    return Image.fromarray(out), (px_, phx, sx), (py_, phy, sy)


def canvas(raw, widths=(360, 480, 640, 720, 960)):
    """Which of NB3's canvases a picture was drawn on: the width whose grid the colour changes
    fall on best, and that score."""
    a = np.array(Image.open(raw).convert("RGB"))
    out = {}
    for w in widths:
        p = a.shape[1] / w
        sc = 0
        for axis in (0, 1):
            g = np.abs(np.diff(a.astype(np.float32), axis=axis)).sum(axis=2)
            e = g.sum(axis=1 - axis)
            e = e / e.mean()
            sc += max(e[np.round(np.arange(ph, len(e) - 1, p)).astype(int)].mean() for ph in np.arange(0, p, 0.25))
        out[w] = sc / 2
    return max(out, key=out.get), out


def units_palette():
    """Every colour the units are drawn in: each creature's own, and the blue team's band and light."""
    sprites = ROOT / "crates/client/assets/test-sprites"
    own = {tuple(bytes.fromhex(p[2])) for line in open(sprites / "sprites.txt")
           if (p := line.split())[:1] == ["colour"]}
    team = np.array(Image.open(sprites / "atlas.png").getpalette()[96 * 3:110 * 3]).reshape(-1, 3)
    return np.concatenate([team, np.array(sorted(own))])


def to_palette(im, pal):
    a = np.array(im.convert("RGB")).astype(np.float32)
    p = pal.astype(np.float32)
    # weighted RGB distance, a rough stand-in for how far apart colours look
    w = np.array([0.3, 0.59, 0.11]) * 3
    d = (((a[:, :, None, :] - p[None, None]) ** 2) * w).sum(-1)
    return Image.fromarray(p[d.argmin(-1)].astype(np.uint8))


def own_palette(im, n=32):
    return im.quantize(n, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).convert("RGB")


def place_units(im, layout, scale):
    """The real units over the cut, where the key had them (scale: cut px a game px)."""
    im = im.convert("RGBA")
    for sheet, row, x, y in sorted(LAYOUTS[layout][3], key=lambda c: c[3]):
        f, ax, ay = frame(sheet, row)
        if scale != 1:
            f = f.resize((round(f.width * scale), round(f.height * scale)), Image.NEAREST)
        im.alpha_composite(f, (round((x - ax) * scale), round((y - ay) * scale)))
    return im.convert("RGB")


if __name__ == "__main__":
    cmd, jobs = sys.argv[1], sys.argv[2:]
    if cmd == "draw":
        with ThreadPoolExecutor(8) as ex:
            list(ex.map(draw, jobs))


def preview(job, period=8.5):
    """The cut at native pixels in three palettes (as drawn, the units', its own 32), the real units
    standing where the key had them, each doubled as the window doubles it."""
    raw = next((HERE / "raw").glob(f"r2_{job}.*[gp]"))
    im, gx, gy = cut(raw, period)
    layout = job.split("_")[1]
    scale = im.width / W
    upal = units_palette()
    outs = {}
    for tag, f in [("drawn", lambda i: i), ("units", lambda i: to_palette(i, upal)), ("own32", own_palette)]:
        p = f(im)
        p = place_units(p, layout, 1)  # units at their real pixels
        outs[tag] = p
    return im, outs, scale


def place_units(im, layout, _scale_unused=1):
    """The real units at their real pixel size, where the key had them, the key's positions
    scaled to the cut's width."""
    im = im.convert("RGBA")
    s = im.width / SIZE[layout][0]
    for sheet, row, x, y in sorted(LAYOUTS[layout][3], key=lambda c: c[3]):
        f, ax, ay = frame(sheet, row)
        im.alpha_composite(f, (round(x * s) - ax, round(y * s) - ay))
    return im.convert("RGB")


def sheet(names, out, canvas=480, colours=48):
    """Screens cut on NB3's canvas, in `colours` colours, the real units on them, doubled as the window
    doubles them, numbered, two across."""
    from PIL import ImageDraw, ImageFont
    font = ImageFont.truetype("arialbd.ttf", 40)
    tiles = []
    for n in names:
        im, _, _ = cut(next((HERE / "raw").glob(f"r2_{n}.*[gp]")), 5440 / canvas)
        im = im.quantize(colours, method=Image.Quantize.MEDIANCUT, kmeans=8, dither=Image.Dither.NONE).convert("RGB")
        im = place_units(im, n.split("_")[1])
        tiles.append(im.resize((im.width * 2, im.height * 2), Image.NEAREST))
    w, h = tiles[0].size
    c = Image.new("RGB", (2 * w + 12, ((len(tiles) + 1) // 2) * (h + 12) - 12), (20, 20, 20))
    d = ImageDraw.Draw(c)
    for i, t in enumerate(tiles):
        x, y = (i % 2) * (w + 12), (i // 2) * (h + 12)
        c.paste(t, (x, y))
        d.rectangle([x + 10, y + 10, x + 62, y + 62], fill=(0, 0, 0))
        d.text((x + 24, y + 14), str(i + 1), font=font, fill=(255, 255, 255))
    c.save(out)
    return out
