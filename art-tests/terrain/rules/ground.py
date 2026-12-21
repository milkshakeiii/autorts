"""Plain ground to build a map by rule on: each class's ground over the whole map, quilted from the paintings
with no edges in it (tbn.synth with every pixel one class).

    python rules/ground.py THEME MAP [CLASSES]    # bakes/layers/THEME_MAP_C.png for C in CLASSES (LHW)
"""
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import numpy as np
from PIL import Image

import tbn
import view

HERE = Path(__file__).resolve().parent.parent


def layer_path(theme, m, c):
    return HERE / "bakes" / "layers" / f"{theme}_{m}_{c}.png"


# classes drawn by rule (rules/panels.py), not quilted: the arena's panel seams broke where quilted pieces met,
# and its quilted pits brought in odd box shapes from the paintings
RULED = {"arena": "LHW"}


def build(theme, m, classes="LHW", lib=None):
    ruled = [c for c in classes if c in RULED.get(theme, "")]
    if ruled:
        import panels
        panels.build(theme, m, "".join(ruled))
        classes = "".join(c for c in classes if c not in ruled)
        if not classes:
            return
    lib = lib or tbn.Library(theme)
    shape = view.view_labels(m).shape
    for i, c in enumerate(classes):
        t = time.time()
        img, _, _ = tbn.synth(theme, m, lib=lib, labels=np.full(shape, ord(c), np.uint8), seed=1 + 2 * i)
        layer_path(theme, m, c).parent.mkdir(parents=True, exist_ok=True)
        Image.fromarray(img).save(layer_path(theme, m, c))
        print(theme, m, c, int(time.time() - t), "s", flush=True)


if __name__ == "__main__":
    build(sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else "LHW")
