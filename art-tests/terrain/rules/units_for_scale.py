"""Some of the game's units standing on a bake, facing south, for judging props' size against them.

    from units_for_scale import stand
    stand(img_rgb_uint8, [("toad", x, y), ...])   # (x, y): where each stands, its feet
"""
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[3]
SPRITES = ROOT / "crates" / "client" / "assets" / "test-sprites"
_frames = {}


def frames():
    if not _frames:
        at = Image.open(SPRITES / "atlas.png")
        idx = np.array(at)
        rgba = np.array(at.convert("RGBA"))
        rgba[..., 3] = np.where(idx == 0, 0, 255)   # index 0 is transparent
        for line in open(SPRITES / "sprites.txt"):
            p = line.split()
            if len(p) > 12 and p[0] == "frame" and p[2] == "S" and p[3] == "stand" and p[4] == "0":
                x, y, w, h = map(int, p[5:9])
                _frames[p[1]] = (rgba[y:y + h, x:x + w], float(p[9]), float(p[10]))
    return _frames


def stand(img, units):
    out = Image.fromarray(img).convert("RGBA")
    for name, x, y in sorted(units, key=lambda u: u[2]):
        a, ax, ay = frames()[name]
        out.alpha_composite(Image.fromarray(a), (int(x - ax), int(y - ay)))
    return np.array(out.convert("RGB"))
