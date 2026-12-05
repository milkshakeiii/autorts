#!/usr/bin/env python3
"""Each unit's facings, both routes, with the Nano Banana master under lower-right:
previews/<unit>_facings.png (x3)."""
import sys
from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "soldier"))
import check  # noqa: E402  (fonts and ground colour)

D = ["south", "south-east", "east", "north-east", "north", "north-west", "west", "south-west"]
S = 3


def rot(unit, route, d):
    c = list((HERE / "raw" / "pixellab" / f"{unit}_{route}" / "zip").rglob(f"rotations/{d}.png"))
    return Image.open(c[0]).convert("RGBA") if c else None


def sheet(unit):
    T = max(rot(unit, r, "south").width for r in ("l1", "l2"))
    out = Image.new("RGB", (150 + 8 * (T * S + 6), 30 + 3 * (T * S + 10)), (40, 40, 40))
    dr, f = ImageDraw.Draw(out), check.font(15)
    for k, d in enumerate(D):
        dr.text((150 + k * (T * S + 6) + 4, 6), d, fill=(235, 235, 160), font=f)
    rows = [("L1: PixelLab\nfrom text", "l1"), ("L2: PixelLab turns\nthe master", "l2"), ("Nano Banana\nmaster", None)]
    for r, (lab, route) in enumerate(rows):
        y = 30 + r * (T * S + 10)
        dr.multiline_text((4, y + T * S // 2 - 16), lab, fill=(235, 235, 235), font=f)
        for k, d in enumerate(D):
            if route is None and d != "south-east":
                continue
            im = rot(unit, route, d) if route else Image.open(HERE / "work" / "masters" / f"{unit}.png").convert("RGBA")
            x = 150 + k * (T * S + 6)
            dr.rectangle([x, y, x + T * S - 1, y + T * S - 1], fill=check.GROUND)
            if im:
                b = im.resize((im.width * S, im.height * S), Image.NEAREST)
                out.paste(b, (x + (T * S - b.width) // 2, y + (T * S - b.height) // 2), b)
    p = HERE / "previews" / f"{unit}_facings.png"
    out.save(p)
    return p


if __name__ == "__main__":
    for u in sys.argv[1:] or ["megabeast", "dinosaur", "airship"]:
        print(sheet(u))
