"""Shows a drawn terrain picture as the game would: one screen, 960x540, a set number of
colours, with units standing on it at their real size, doubled as the window doubles it.

    python show.py NAME [--colours N] [--raw]     # writes previews/NAME.png
"""
import sys
import tomllib
from pathlib import Path
from PIL import Image

HERE = Path(__file__).resolve().parent
ART = HERE.parent.parent / "art"
W, H = 960, 540

# (sheet, facing row, x, y of its ground point) a layout's units stand at, in screen px.
CAST = {
    "canyon": [("dinosaurs/raptor", 1, 640, 250), ("dinosaurs/raptor", 1, 676, 268), ("dinosaurs/raptor", 0, 650, 292),
               ("beetles/beetle2", 1, 250, 230), ("beetles/beetle1", 0, 300, 300), ("beetles/beetle1", 1, 330, 270),
               ("dinosaurs/ostrich", 2, 820, 160), ("dinosaurs/triceratops", 1, 800, 430), ("amphibians/toad", 0, 160, 120)],
    "fords": [("dinosaurs/raptor", 1, 300, 380), ("dinosaurs/raptor", 1, 336, 398), ("dinosaurs/raptor", 0, 310, 424),
              ("beetles/beetle2", 1, 650, 140), ("beetles/beetle1", 0, 560, 230), ("beetles/beetle1", 1, 600, 200),
              ("dinosaurs/ostrich", 2, 120, 470), ("dinosaurs/triceratops", 1, 520, 470), ("amphibians/toad", 0, 280, 200)],
}


def frame(sheet, row):
    meta = tomllib.load(open(ART / f"{sheet}.toml", "rb"))
    (cw, ch), (px, py) = meta["cell"], meta["point"]
    im = Image.open(ART / f"{sheet}.png").convert("RGBA")
    r = meta["stand"]["row"] + row
    return im.crop((0, r * ch, cw, r * ch + ch)), px, py


def ground(name, colours=64):
    raw = next((HERE / "raw").glob(f"{name}.*[gp]"))
    im = Image.open(raw).convert("RGB").resize((W, H), Image.BOX)
    if colours:
        im = im.quantize(colours, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).convert("RGB")
    return im


def show(name, colours=64, units=True):
    im = ground(name, colours).convert("RGBA")
    layout = name.split("_")[1]
    if units:
        for sheet, row, x, y in sorted(CAST[layout], key=lambda c: c[3]):
            f, px, py = frame(sheet, row)
            im.alpha_composite(f, (x - px, y - py))
    im = im.convert("RGB").resize((W * 2, H * 2), Image.NEAREST)
    out = HERE / "previews" / f"{name}.png"
    out.parent.mkdir(exist_ok=True)
    im.save(out)
    return out


if __name__ == "__main__":
    a = sys.argv[1:]
    n = int(a[a.index("--colours") + 1]) if "--colours" in a else 64
    print(show(a[0], n))


def overlay(name, colours=64):
    """The picture with the layout's edges drawn over it in red: how closely it kept to them."""
    from layout import KEY  # noqa: F401
    lay = Image.open(next((HERE / "layouts").glob(f"{name.split('_')[1]}_*.png"))).convert("RGB")
    im = ground(name, colours).resize((W * 2, H * 2), Image.NEAREST)
    px, lp = im.load(), lay.load()
    for y in range(min(H, lay.height) - 1):
        for x in range(W - 1):
            if lp[x, y] != lp[x + 1, y] or lp[x, y] != lp[x, y + 1]:
                for d in range(2):
                    px[2 * x + d, 2 * y + d] = (255, 40, 40)
    out = HERE / "previews" / f"{name}_edges.png"
    im.save(out)
    return out
