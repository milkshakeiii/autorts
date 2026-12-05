#!/usr/bin/env python3
"""Layout templates: white background, thin light-grey cell borders, and a small red
cross in each cell where the feet touch (centred, 80% of the way down the cell).

Each template's pixel size matches what the API returns at 1K for its aspect ratio
(SIZES below, confirmed from outputs; the first 8:1 and 4:1 calls used 3072x384 and
2048x512 templates before the real sizes were known, see RESULTS.md).
Writes work/templates/t_*.png. Also importable: SIZES, cell_boxes() and FOOT_Y describe the geometry
that check.py slices by.
"""
from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
OUT = HERE / "work" / "templates"

# name: (aspect, cols, rows, (width, height) at 1K)
SIZES = {
    "t_1x1": ("1:1", 1, 1, (1024, 1024)),
    "t_3x2": ("3:2", 3, 2, (1264, 848)),
    "t_8x1": ("8:1", 8, 1, (2928, 352)),
    "t_4x1": ("4:1", 4, 1, (2064, 512)),
    "t_4x2": ("16:9", 4, 2, (1376, 768)),
}
FOOT_Y = 0.80  # feet line, as a fraction of cell height


def cell_boxes(width: int, height: int, cols: int, rows: int):
    """(x0, y0, x1, y1) of each cell, row-major, for an image of the given size."""
    boxes = []
    for r in range(rows):
        for c in range(cols):
            boxes.append((round(c * width / cols), round(r * height / rows),
                          round((c + 1) * width / cols), round((r + 1) * height / rows)))
    return boxes


def make(name: str) -> Path:
    _, cols, rows, (w, h) = SIZES[name]
    im = Image.new("RGB", (w, h), (255, 255, 255))
    d = ImageDraw.Draw(im)
    for x0, y0, x1, y1 in cell_boxes(w, h, cols, rows):
        d.rectangle([x0, y0, x1 - 1, y1 - 1], outline=(200, 200, 200), width=2)
        cw = x1 - x0
        cx, cy = (x0 + x1) / 2, y0 + FOOT_Y * (y1 - y0)
        arm, t = max(6, cw * 0.035), max(2, round(cw * 0.006))
        d.line([cx - arm, cy, cx + arm, cy], fill=(230, 0, 0), width=t)
        d.line([cx, cy - arm, cx, cy + arm], fill=(230, 0, 0), width=t)
    OUT.mkdir(parents=True, exist_ok=True)
    path = OUT / f"{name}.png"
    im.save(path)
    return path


if __name__ == "__main__":
    for n in SIZES:
        print(make(n), SIZES[n][3])
