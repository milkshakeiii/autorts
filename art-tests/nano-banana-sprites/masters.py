#!/usr/bin/env python3
"""Extract every Nano Banana master (P0, P1, Pro P1) to native pixels with the soldier
test's pipeline (soldier/check.py: template-mark cleaning, nb-pixel keying, run-gap grid,
core-cell sampling), and put each on a 96x96 canvas with its ground point on the
template's cross (x centred, the lowest opaque row at 80% down; the airship's centre).

    python masters.py            # writes work/extract/*.png and work/masters.json
"""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "soldier"))
import check  # noqa: E402  (soldier/check.py, reused for preparation only)

OUT = HERE / "work" / "extract"
CANVAS, FOOT = 96, round(0.80 * 96)


def on_canvas(rgba: np.ndarray, airship: bool) -> np.ndarray | None:
    ys, xs = np.nonzero(rgba[..., 3] > 128)
    if not len(xs):
        return None
    spr = rgba[ys.min():ys.max() + 1, xs.min():xs.max() + 1]
    h, w = spr.shape[:2]
    if h > CANVAS or w > CANVAS:
        return None
    out = np.zeros((CANVAS, CANVAS, 4), np.uint8)
    x0 = (CANVAS - w) // 2
    y0 = (CANVAS - h) // 2 if airship else FOOT - h
    y0 = max(0, min(CANVAS - h, y0))
    out[y0:y0 + h, x0:x0 + w] = spr
    return out


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    info = {}
    for raw in sorted((HERE / "raw").glob("*P*/*.jpg")):
        s = check.prepare(raw, "t_1x1")
        img = s["cells"][0]["img"]
        ys, xs = np.nonzero(img[..., 3] > 128)
        w, h = (int(np.ptp(xs)) + 1, int(np.ptp(ys)) + 1) if len(xs) else (0, 0)
        Image.fromarray(check.crop_opaque(img), "RGBA").save(OUT / f"{raw.stem}.png")
        c = on_canvas(img, "airship" in raw.stem)
        if c is not None:
            Image.fromarray(c, "RGBA").save(OUT / f"{raw.stem}_96.png")
        info[raw.stem] = {"block_px": round(s["block_px"], 2), "native_grid": list(img.shape[:2][::-1]),
                          "unit_wh": [w, h], "colours": int(len(np.unique(img[img[..., 3] > 128][:, :3], axis=0))),
                          "fits_96": c is not None}
        print(raw.stem, info[raw.stem])
    (HERE / "work" / "masters.json").write_text(json.dumps(info, indent=1))


if __name__ == "__main__":
    main()
