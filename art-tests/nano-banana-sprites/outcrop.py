#!/usr/bin/env python3
"""A crystal outcrop for the movement demo's units to mine.

Henry, 2026-12-06: "we should set the demo up to make every animation show up in a
realistic way (attack something, mine something, etc)". Asked what they should dig or
gather at, he picked Claude's "Crystal outcrop, nb-pixel": violet crystals like the
Megabeast's crest, which it digs at and the scouts gather from.

    python outcrop.py draw N GRID   # nb-pixel draws N outcrops at grid hint GRID (e.g. 32x32)
    python outcrop.py tile N GRID   # the same, each to fill one 32 px tile (e.g. 16x16)
    python outcrop.py regrid        # each one-tile outcrop extracted again, 32 px across
    python outcrop.py tiles         # previews/outcrop_tiles.png
    python outcrop.py sheet         # previews/outcrop_candidates.png

Drawn with Henry's nb-pixel generate, as the crystal shot's projectile was (projectile.py),
through side_masters.py's shim, which counts each call against this test's Nano Banana
budget (gen.py). Each outcrop is shown at the size it came out.

The first four came out 39 to 104 px across. Henry: "32x32, one square, like in the
simulation", where each matter patch is one tile. So `tile` asks for one that fills a square.
"""
from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

from side_masters import NB_PIXEL, shim

HERE = Path(__file__).resolve().parent
RAW = HERE / "raw" / "outcrop"
OUT = HERE / "work" / "outcrop"
STANCE = HERE / "raw" / "pixellab" / "megabeast_se" / "stance"
GROUND = (150, 125, 90, 255)

# The crystals in the crest's own colours (projectile.py's CRYSTAL), growing from rock in the
# ground's browns. The word for a scene behind a sprite is left out: nb-pixel's auto mode
# read it and drew scenes, and sprite mode is asked for anyway.
OUTCROP = ("A cluster of crystals growing out of the ground, a mineable resource deposit in a strategy game, seen "
           "from above at a three-quarter angle: six or seven long six-sided crystal spikes of different heights "
           "leaning outward from a low mound of dark grey-brown rock and rubble, the tallest in the middle. Pale "
           "dusty lilac faces with small near-white glints, mid violet shading on one side and dark purple in the "
           "deepest facets, with a 1-pixel dark outline. Wider than it is tall. Nothing else: no ground around it, "
           "no grass, no glow, no sparkles, no cast shadow, nothing else in the picture.")


# Henry: "32x32, one square, like in the simulation": one tile, filled.
OUTCROP_TILE = ("A small compact cluster of crystals growing out of the ground, one patch of a mineable resource in a "
                "strategy game, seen from above at a three-quarter angle, filling a square: five or six short six-sided "
                "crystal spikes of different heights leaning outward from a low mound of dark grey-brown rock and "
                "rubble, the tallest in the middle. As wide as it is tall. Pale dusty lilac faces with small near-white "
                "glints, mid violet shading on one side and dark purple in the deepest facets, with a 1-pixel dark "
                "outline. Nothing else: no ground around it, no grass, no glow, no sparkles, no cast shadow, nothing "
                "else in the picture.")


def draw(n: int, grid: str, tile: bool = False) -> None:
    """nb-pixel draws n outcrops at this grid hint: work/outcrop/outcrop_<grid>_<i>.png, or, each to
    fill one tile, tile_<grid>_<i>.png."""
    env = {**os.environ, "PATH": f"{shim()}{os.pathsep}{os.environ['PATH']}"}
    RAW.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    i = 0
    for _ in range(n):
        i += 1
        prefix = "tile" if tile else "outcrop"
        while (OUT / f"{prefix}_{grid}_{i}.png").exists():
            i += 1
        stem = f"{prefix}_{grid}_{i}"
        cmd = [sys.executable, str(NB_PIXEL), "generate", OUTCROP_TILE if tile else OUTCROP, "--mode", "sprite",
               "--grid-hint", grid, "--aspect-ratio", "1:1" if tile else "3:2", "--pad", "0", "--keep-raw", str(RAW / f"{stem}.jpg"),
               "-o", str(OUT / f"{stem}.png"), "--json"]
        r = subprocess.run(cmd, env=env, capture_output=True, text=True)
        print(stem, r.returncode, (r.stdout or "")[-300:], (r.stderr or "")[-300:])


TILE = 32


def regrid() -> None:
    """Each one-tile outcrop, extracted again by nb-pixel from its raw picture at the grid that
    makes it TILE px across: work/outcrop/tile32_<stem>.png. nb-pixel finds its own grid, and
    asked for a tile it drew them 15 to 57 px across. This is its own extract with the grid
    given, as projectile.py's regrid: it still fits the grid lines and samples each cell."""
    import importlib.util
    spec = importlib.util.spec_from_file_location("nb_pixel", NB_PIXEL)
    nb = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(nb)
    found = nb.detect_native_period
    for raw in sorted(RAW.glob("tile_*.jpg")):
        out = OUT / f"tile32_{raw.stem.removeprefix('tile_')}.png"
        info = nb.extract_file(raw, out, mode="sprite")
        period = float(info.get("period_x") or info.get("period") or 1024 / max(info["width"], info["height"]))
        for _ in range(3):
            w, h = Image.open(out).size
            period *= max(w, h) / TILE
            nb.detect_native_period = lambda *a, q=period: (q, q, 1.0)
            try:
                nb.extract_file(raw, out, mode="sprite")
            finally:
                nb.detect_native_period = found
        print(out.name, f"grid {period:.1f}", Image.open(out).size)


def tiles(scale: int = 4) -> Path:
    """The one-tile outcrops, 32 px across: each at 4x on its tile, then at 1x in a row of
    tiles beside the Megabeast."""
    ps = sorted(OUT.glob("tile32_*.png"))
    mega = Image.open(STANCE / "south-west.png").convert("RGBA")
    font = ImageFont.truetype("arial.ttf", 14)
    cw = TILE * scale + 16
    W = max(len(ps) * cw + 16, 16 + len(ps) * (TILE + 8) + mega.width + 60)
    H = 40 + TILE * scale + 30 + mega.height + 20
    im = Image.new("RGBA", (W, H), GROUND)
    dr = ImageDraw.Draw(im)
    dr.text((12, 4), "Crystal outcrops, one 32 px tile each: at 4x on its tile, then at 1x beside the Megabeast",
            fill=(255, 255, 255), font=font)
    for k, p in enumerate(ps):
        c = Image.open(p).convert("RGBA")
        x = 16 + k * cw
        dr.text((x, 22), f"{k + 1}: {p.stem.removeprefix('tile32_')} ({c.width}x{c.height})", fill=(255, 255, 160),
                font=font)
        dr.rectangle([x - 1, 41, x + TILE * scale, 42 + TILE * scale], outline=(120, 100, 70))
        # Standing on the tile's bottom edge, centred.
        im.alpha_composite(c.resize((c.width * scale, c.height * scale), Image.NEAREST),
                           (x + (TILE - c.width) * scale // 2, 42 + (TILE - c.height) * scale))
    y = 42 + TILE * scale + 20
    for k, p in enumerate(ps):
        c = Image.open(p).convert("RGBA")
        x = 16 + k * (TILE + 8)
        dr.rectangle([x, y + mega.height - TILE, x + TILE - 1, y + mega.height - 1], outline=(120, 100, 70))
        im.alpha_composite(c, (x + (TILE - c.width) // 2, y + mega.height - c.height))
    im.alpha_composite(mega, (16 + len(ps) * (TILE + 8) + 10, y))
    path = HERE / "previews" / "outcrop_tiles.png"
    im.save(path)
    return path


def sheet(scale: int = 2) -> Path:
    """Every outcrop drawn so far, at 2x, then at 1x beside the Megabeast for size."""
    outcrops = sorted(OUT.glob("outcrop_*.png"))
    mega = Image.open(STANCE / "south-west.png" if (STANCE / "south-west.png").exists()
                      else STANCE / "south-east.png").convert("RGBA")
    font = ImageFont.truetype("arial.ttf", 14)
    cw = max(max(Image.open(p).width for p in outcrops) * scale, mega.width + 80)
    ch = max(Image.open(p).height for p in outcrops) * scale
    W, H = len(outcrops) * (cw + 12) + 12, ch + mega.height + 70
    im = Image.new("RGBA", (W, H), GROUND)
    dr = ImageDraw.Draw(im)
    dr.text((12, 4), "Crystal outcrops, nb-pixel: each at 2x, then at 1x beside the Megabeast (one tile is 32 px)",
            fill=(255, 255, 255), font=font)
    for k, p in enumerate(outcrops):
        c = Image.open(p).convert("RGBA")
        x = 12 + k * (cw + 12)
        dr.text((x, 22), f"{k + 1}: {p.stem.removeprefix('outcrop_')} ({c.width}x{c.height})", fill=(255, 255, 160),
                font=font)
        im.alpha_composite(c.resize((c.width * scale, c.height * scale), Image.NEAREST), (x, 42))
        y = 50 + ch
        im.alpha_composite(c, (x, y + mega.height - c.height - 8))
        im.alpha_composite(mega, (x + c.width - 10, y))
    path = HERE / "previews" / "outcrop_candidates.png"
    im.save(path)
    return path


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd in ("draw", "tile"):
        draw(int(sys.argv[2]), sys.argv[3], tile=cmd == "tile")
    elif cmd == "regrid":
        regrid()
    elif cmd == "tiles":
        print(tiles())
    elif cmd == "sheet":
        print(sheet())
    else:
        print(__doc__)
