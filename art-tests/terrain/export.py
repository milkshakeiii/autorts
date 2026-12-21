"""The finished maps as the game reads them (crates/client/src/map_art.rs).

Each bake with its props (bakes/rules/THEME_MAP_nb_w1024.png) becomes
crates/client/assets/terrain/MAP_THEME.png: an 8-bit indexed PNG a pixel to a world pixel, its palette the
map's own 64 colours (the bare bake's 48, dark to light, then the props' 16). No pixel is changed.

    python export.py [THEME MAP ...] [--bakes=DIR]    # no maps named: every finished bake of a game map
                                                      # --bakes: another checkout's bakes/ (they're local only)

The game draws only the THEMES tilesets: another theme's maps get their previews only, until the game takes them
in (map_art.rs).

The picture is written as the map's preview, previews/THEME_rules_MAP.png, unless that already has the bake's
pixels, and the game's copy is that file byte for byte, so git keeps the two as one. A layout that isn't one
of the game's maps (shapes) gets its preview only.
"""
import shutil
import sys
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
OUT = HERE.parent.parent / "crates" / "client" / "assets" / "terrain"
MAPS = ["demo", "back-door", "two-fronts", "mesa", "fords", "canyon", "causeways"]
THEMES = ["moon", "pre", "cave", "arena"]   # cave and arena since 2026-12-20 (Henry: "Add both")
Image.MAX_IMAGE_PIXELS = None


def indexed(rgb, first):
    """rgb as palette indices: the colours in first (N, 3) come first, each group dark to light."""
    flat = rgb.reshape(-1, 3).astype(np.uint32)
    key = (flat[:, 0] << 16) | (flat[:, 1] << 8) | flat[:, 2]
    keys = np.unique(key)
    cols = np.stack([(keys >> 16) & 255, (keys >> 8) & 255, keys & 255], 1).astype(np.uint8)
    fkey = set(((first[:, 0].astype(np.uint32) << 16) | (first[:, 1].astype(np.uint32) << 8) | first[:, 2]).tolist())
    lum = cols @ np.array([0.3, 0.59, 0.11])
    order = sorted(range(len(keys)), key=lambda i: (int(keys[i]) not in fkey, lum[i], int(keys[i])))
    place = np.empty(len(keys), np.uint8)
    place[order] = np.arange(len(keys), dtype=np.uint8)
    idx = place[np.searchsorted(keys, key)].reshape(rgb.shape[:2])
    return idx, cols[order]


def export(theme, m, bakes):
    src = bakes / "rules" / f"{theme}_{m}_nb_w1024.png"
    if not src.exists():
        return False
    rgb = np.array(Image.open(src).convert("RGB"))
    preview = HERE / "previews" / f"{theme}_rules_{m}.png"
    if preview.exists() and Image.open(preview).mode == "P" and (np.array(Image.open(preview).convert("RGB")) == rgb).all():
        how = "its preview as it was"
    else:
        how = "its preview redone" if preview.exists() else "its preview new"
        bare = np.array(Image.open(bakes / "rules" / f"{theme}_{m}_bare.png").convert("RGB"))
        idx, cols = indexed(rgb, np.unique(bare.reshape(-1, 3), axis=0))
        assert len(cols) <= 256, len(cols)
        im = Image.fromarray(idx, "P")
        im.putpalette(cols.reshape(-1).tolist())
        im.save(preview, optimize=True)
        assert (np.array(Image.open(preview).convert("RGB")) == rgb).all()
        how += f", {len(cols)} colours"
    if m in MAPS and theme in THEMES:
        OUT.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(preview, OUT / f"{m}_{theme}.png")
    elif m not in MAPS:
        how += "; not one of the game's maps, so the preview only"
    else:
        how += "; not a tileset the game draws, so the preview only"
    print(f"{m} {theme}: {rgb.shape[1]}x{rgb.shape[0]}, {preview.stat().st_size // 1024} KB, {how}", flush=True)
    return True


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    opts = dict(a[2:].split("=", 1) for a in sys.argv[1:] if a.startswith("--"))
    bakes = Path(opts["bakes"]) if "bakes" in opts else HERE / "bakes"
    pairs = list(zip(args[0::2], args[1::2])) or [(t, m) for m in MAPS for t in THEMES]
    done = [p for p in pairs if export(*p, bakes)]
    missing = [f"{t} {m}" for t, m in pairs if (t, m) not in done]
    if missing:
        print("no finished bake:", ", ".join(missing))
