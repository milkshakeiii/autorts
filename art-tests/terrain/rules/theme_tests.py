"""Test paintings of a theme from view keys (view.py test), as the game would show them: cut on NB3's 480
canvas (a pixel to a game pixel), in 48 colours, the real units over the ones NB3 redrew, doubled as the
window doubles them, two across.

    python rules/theme_tests.py OUT THEME WINDOW...     # WINDOW as map_x_y
"""
import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import round2  # noqa: E402
import tbn  # noqa: E402

HERE = Path(__file__).resolve().parent.parent


def shown(theme, w, colours=48):
    raw = next(p for p in (HERE / "raw").glob(f"viewb_{theme}_{w}.*") if p.suffix in (".jpg", ".png"))
    width = Image.open(raw).width
    im, _, _ = round2.cut(raw, width / 480)
    im = im.crop((0, 0, tbn.KW, tbn.KH))
    im = im.quantize(colours, method=Image.Quantize.MEDIANCUT, kmeans=8, dither=Image.Dither.NONE).convert("RGBA")
    meta = json.loads((tbn.SRC / f"vkeyb_{w}.json").read_text())
    for sheet, row, x, y in sorted(meta["cast"], key=lambda c: c[3]):
        f, ax, ay = round2.frame(sheet, row)
        im.alpha_composite(f, (x - ax, y - ay))
    im = im.convert("RGB")
    return im.resize((im.width * 2, im.height * 2), Image.NEAREST)


def sheet(out, theme, windows):
    font = ImageFont.truetype("arialbd.ttf", 22)
    tiles = [shown(theme, w) for w in windows]
    tw, th = tiles[0].size
    c = Image.new("RGB", (2 * tw + 12, ((len(tiles) + 1) // 2) * (th + 12) - 12), (20, 20, 20))
    d = ImageDraw.Draw(c)
    for i, (t, w) in enumerate(zip(tiles, windows)):
        x, y = (i % 2) * (tw + 12), (i // 2) * (th + 12)
        c.paste(t, (x, y))
        d.rectangle([x + 8, y + 8, x + 16 + d.textlength(w, font=font), y + 38], fill=(0, 0, 0))
        d.text((x + 12, y + 10), w, font=font, fill=(255, 255, 255))
    c.save(out)


if __name__ == "__main__":
    sheet(sys.argv[1], sys.argv[2], sys.argv[3:])
