#!/usr/bin/env python3
"""The Dinosaur walks from PixelLab, exactly as delivered (no realignment), numbered, x4,
10 fps, on one sheet: previews/dinosaur_walks_gate.gif."""
import sys
from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "soldier"))
import check  # noqa: E402  (fonts only)

S, FPS = 4, 10
WALKS = [
    ("dinosaur_l2", "walk_v3", "Nano Banana master, PixelLab turns it,", "PixelLab v3 walk from the plan's text"),
    ("dinosaur_l2", "walk_pixminimax_template", "Nano Banana master, PixelLab turns it,", "PixelLab's own 'walking' template"),
    ("dinosaur_l1", "walk_v3", "PixelLab alone, from text,", "PixelLab v3 walk from the plan's text"),
]
tiles = []
for folder, anim, l1, l2 in WALKS:
    fr = sorted((HERE / "raw" / "pixellab" / folder / "zip").rglob(f"animations/{anim}/south-east/frame_*.png"))
    tiles.append((l1, l2, [Image.open(p).convert("RGBA") for p in fr]))
fw = max(f.width for t in tiles for f in t[2]) * S
fh = max(f.height for t in tiles for f in t[2]) * S
N = max(len(t[2]) for t in tiles)
TOP, PAD = 48, 10
W, H = len(tiles) * (fw + PAD) + PAD, TOP + fh + PAD
big, small = check.font(16), check.font(13)
frames = []
for k in range(N):
    im = Image.new("RGB", (W, H), (30, 30, 30)); d = ImageDraw.Draw(im)
    for i, (l1, l2, fr) in enumerate(tiles):
        x0 = PAD + i * (fw + PAD)
        d.text((x0 + 2, 4), f"{i + 1}. {l1}", fill=(240, 240, 240), font=big)
        d.text((x0 + 2, 26), l2, fill=(200, 200, 160), font=small)
        d.rectangle([x0, TOP, x0 + fw - 1, TOP + fh - 1], fill=check.GROUND)
        f = fr[k % len(fr)]
        b = f.resize((f.width * S, f.height * S), Image.NEAREST)
        im.paste(b, (x0 + (fw - b.width) // 2, TOP + fh - b.height), b)
        d.text((x0 + fw - 22, TOP + fh - 18), str(k % len(fr) + 1), fill=(60, 60, 60), font=small)
    frames.append(im)
mosaic = Image.new("RGB", (W, H * len(frames)))
for k, f in enumerate(frames):
    mosaic.paste(f, (0, k * H))
ref = mosaic.quantize(256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
q = [f.quantize(palette=ref, dither=Image.Dither.NONE) for f in frames]
out = HERE / "previews" / "dinosaur_walks_gate.gif"
q[0].save(out, save_all=True, append_images=q[1:], duration=1000 // FPS, loop=0)
print(out, (W, H), [len(t[2]) for t in tiles], [t[2][0].size for t in tiles], out.stat().st_size // 1024, "KB")
