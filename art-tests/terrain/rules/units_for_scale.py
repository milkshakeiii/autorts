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
        # The team band and its light are the atlas's own colours; a creature's own, from index
        # 110, are listed in sprites.txt under its palette.
        shared = np.array(at.getpalette()[:768], np.uint8).reshape(-1, 3)
        palettes, worn = {}, {}
        for line in open(SPRITES / "sprites.txt"):
            p = line.split()
            if p[:1] == ["palette"]:
                own = palettes[p[1]] = shared.copy()
                n = 110
            elif p[:1] == ["colour"]:
                own[n] = tuple(bytes.fromhex(p[2]))
                n += 1
            elif p[:1] == ["wears"]:
                worn[p[1]] = p[2]
            if len(p) > 12 and p[0] == "frame" and p[2] == "S" and p[3] == "stand" and p[4] == "0":
                x, y, w, h = map(int, p[5:9])
                i = idx[y:y + h, x:x + w]
                a = np.where(i == 0, 0, 255).astype(np.uint8)   # index 0 is transparent
                _frames[p[1]] = (np.dstack([palettes[worn[p[1]]][i], a]), float(p[9]), float(p[10]))
    return _frames


def stand(img, units):
    out = Image.fromarray(img).convert("RGBA")
    for name, x, y in sorted(units, key=lambda u: u[2]):
        a, ax, ay = frames()[name]
        out.alpha_composite(Image.fromarray(a), (int(x - ax), int(y - ay)))
    return np.array(out.convert("RGB"))
