"""Every walk cycle, numbered, in place, x3, at 10 fps, for a human to judge."""
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw
HERE = Path(__file__).resolve().parent; sys.path.insert(0, str(HERE))
import check

S, N, FPS, LOOPS = 3, 8, 10, 3
WALKS = [  # (sprite, label)
    ("P3_SE_1", "2.1, 8 in a row"), ("P3_SE_2", "2.1, 8 in a row"), ("P3_E_2", "2.1, 8 in a row, facing E"),
    ("P3g_SE_1", "2.1, 4x2 grid"), ("P3g_SE_2", "2.1, 4x2 grid"), ("P3g_SE_3", "2.1, 4x2 grid"),
    ("P3c_SE", "2.1, one call per frame"),
    ("PRO_P3g_SE_1", "Pro, 4x2 grid"), ("PRO_P3g_SE_2", "Pro, 4x2 grid"), ("PRO_P3g_SE_3", "Pro, 4x2 grid"),
    ("P3_SE_3", "layout broke: 10 figures"), ("P3_E_1", "layout broke: 10 figures"), ("P3_E_3", "layout broke: 10 figures"),
]
tiles = []
for nm, lab in WALKS:
    im = Image.open(HERE / "sprites" / f"{nm}.png"); idx = np.asarray(im)
    pal = np.array(im.getpalette()[3:3 + 20 * 3], np.uint8).reshape(20, 3)
    w = idx.shape[1] // N
    tiles.append((nm, lab, [check.rgba_from_idx(idx[:, k * w:(k + 1) * w], pal, 16, None) for k in range(N)]))
fh = max(t[2][0].shape[0] for t in tiles) + 6; fw = max(t[2][0].shape[1] for t in tiles) + 6
COLS, TOP, PAD = 5, 38, 8
cw, ch = fw * S, TOP + fh * S
rows = (len(tiles) + COLS - 1) // COLS
W, H = COLS * (cw + PAD) + PAD, rows * (ch + PAD) + PAD
big, small = check.font(16), check.font(13)
out = []
for t in range(N * LOOPS):
    k = t % N
    im = Image.new("RGB", (W, H), (30, 30, 30)); d = ImageDraw.Draw(im)
    for i, (nm, lab, fr) in enumerate(tiles):
        x0, y0 = PAD + (i % COLS) * (cw + PAD), PAD + (i // COLS) * (ch + PAD)
        d.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=check.GROUND)
        d.text((x0 + 2, y0 + 1), f"{i + 1}. {nm}", fill=(240, 240, 240), font=big)
        d.text((x0 + 2, y0 + 20), lab, fill=(200, 200, 160), font=small)
        a = fr[k]
        spr = Image.fromarray(a, "RGBA").resize((a.shape[1] * S, a.shape[0] * S), Image.NEAREST)
        im.paste(spr, (x0 + (cw - spr.width) // 2, y0 + ch - 3 * S - spr.height), spr)  # same ground line
        d.text((x0 + cw - 22, y0 + ch - 18), str(k + 1), fill=(60, 60, 60), font=small)
    out.append(im)
mosaic = Image.new("RGB", (W, H * N))
for k in range(N): mosaic.paste(out[k], (0, k * H))
ref = mosaic.quantize(256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
q = [o.quantize(palette=ref, dither=Image.Dither.NONE) for o in out[:N]]
p = HERE / "previews" / "all_walks.gif"
q[0].save(p, save_all=True, append_images=q[1:], duration=1000 // FPS, loop=0)
print(p, (W, H), (fw, fh), p.stat().st_size // 1024, "KB")
