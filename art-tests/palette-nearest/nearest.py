"""The beetles in a few skins, coloured exactly (as the client does now: a ramp of
palette entries per colouring) and by nearest match to one fixed 256-colour palette
(the game's 96, the art's 80 kept colours, the two sides' team bands, and 64 entries
built for the skins). Usage: nearest.py ASSETS_DIR PALETTE_TXT OUT_PNG

ASSETS_DIR is crates/client/assets/test-sprites; PALETTE_TXT (palette.txt here) is the
client's palette with the sprites' colours in, dumped from Palette::debug() and
SpriteSet::set_palette, one "R G B" line per entry. Made for Henry, 2026-12-10, to see
whether nearest match to 256 colours looks right (beetles_exact_vs_nearest.png): "no
complaints from me"."""
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFont

assets, pal_txt, out = sys.argv[1:4]
pal = np.array([[int(v) for v in l.split()] for l in open(pal_txt) if l.strip()], dtype=np.float64)
atlas = np.array(Image.open(f"{assets}/atlas.png"))

frames, regions = {}, {}
for line in open(f"{assets}/sprites.txt"):
    p = line.split()
    if not p or p[0].startswith("#"):
        continue
    if p[0] == "frame":
        name, facing, anim, idx = p[1], p[2], p[3], int(p[4])
        x, y, w, h = map(int, p[5:9])
        frames[(name, facing, anim, idx)] = (x, y, w, h)
    elif p[0] == "region":
        kind, first, n, twin = p[1], int(p[2]), int(p[3]), int(p[4])
        regions[kind] = (first, n, [float(t) for t in p[5:5 + n]])

TEAM_BLUE = (40, 80, 220)
SKINS = {
    "natural": (204, 160, 120), "pale": (236, 220, 200), "dark": (116, 80, 56), "chitin": (112, 64, 112),
    "steel": (150, 160, 172), "gold": (216, 176, 72), "jade": (72, 168, 120), "crimson": (176, 52, 64),
}


def shade(c, t, top):  # colors::shade
    out = []
    for v in c:
        o = v * t if t <= 1.0 else v + (255 - v) * min((t - 1.0) / max(top - 1.0, 1e-6), 1.0) * 0.7
        out.append(min(max(round(o), 0), 255))
    return out


def ramp(kind, rgb):
    first, n, shades = regions[kind]
    top = max(max(shades), 1.0)
    if rgb is None:
        return [list(map(int, pal[first + k])) for k in range(n)]
    return [shade(rgb, t, top) for t in shades]


# sRGB -> Lab
def lab(rgb):
    c = np.asarray(rgb, dtype=np.float64) / 255.0
    c = np.where(c > 0.04045, ((c + 0.055) / 1.055) ** 2.4, c / 12.92)
    m = np.array([[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]])
    xyz = c @ m.T / np.array([0.95047, 1.0, 1.08883])
    f = np.where(xyz > 0.008856, np.cbrt(xyz), 7.787 * xyz + 16 / 116)
    return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], -1)


# How much each region entry is used, so common shades count for more.
counts = np.bincount(atlas.ravel(), minlength=256).astype(np.float64)

# The 64 entries for the skins: weighted k-means, in Lab, over every skin's (and as drawn's)
# exact ramps in both regions, each skin and region weighing the same.
cands, weights = [], []
for rgb in [None] + list(SKINS.values()):
    for kind in ("main", "second"):
        first, n, _ = regions[kind]
        w = counts[first:first + n]
        w = w / w.sum()
        for c, wk in zip(ramp(kind, rgb), w):
            cands.append(c)
            weights.append(wk)
cands = np.array(cands, dtype=np.float64)
weights = np.array(weights)
L = lab(cands)
rng = np.random.default_rng(1)
K = 64
centers = L[rng.choice(len(L), K, replace=False, p=weights / weights.sum())]
for _ in range(60):
    d = ((L[:, None, :] - centers[None]) ** 2).sum(-1)
    a = d.argmin(1)
    for k in range(K):
        m = a == k
        if m.any():
            centers[k] = (L[m] * weights[m, None]).sum(0) / weights[m].sum()
# Back to RGB: the weighted mean of each cluster's members' RGB.
skin_rgb = []
for k in range(K):
    m = a == k
    if m.any():
        skin_rgb.append(np.round((cands[m] * weights[m, None]).sum(0) / weights[m].sum()))
skin_rgb = np.array(skin_rgb)

fixed = np.vstack([pal[0:96], pal[96:176], skin_rgb])  # the team bands stay exact per side
fixed_lab = lab(fixed)


def nearest(colors):
    d = ((lab(np.array(colors, dtype=np.float64))[:, None, :] - fixed_lab[None]) ** 2).sum(-1)
    i = d.argmin(1)
    return fixed[i].astype(int).tolist(), np.sqrt(d[np.arange(len(i)), i])


def painted(m1, m2, way):
    """The palette as a side's units are drawn: exact or by nearest match."""
    p = pal.copy()
    stats = {}
    for kind, rgb in (("team", TEAM_BLUE), ("main", m1), ("second", m2)):
        first, n, _ = regions[kind]
        r = ramp(kind, rgb)
        if way == "nearest" and kind != "team":
            r, de = nearest(r)
            w = counts[first:first + n]
            stats[kind] = (len({tuple(c) for c in r}), n, float((de * w).sum() / w.sum()))
        p[first:first + n] = r
    return p.astype(np.uint8), stats


SHOW = [("megabeast", "SE", "stand", 0), ("beetle2", "SE", "stand", 0), ("beetle2", "S", "fly", 0),
        ("beetle1", "SE", "stand", 0), ("beetle1", "S", "fly", 0)]
ROWS = [(None, None), ("natural", "jade"), ("crimson", "gold"), ("steel", "chitin"), ("dark", "pale"),
        ("jade", "crimson"), ("pale", "dark"), ("gold", "steel")]
S = 3
GROUND = (150, 128, 92)


def block(p):
    tiles = []
    for key in SHOW:
        x, y, w, h = frames[key]
        cut = atlas[y:y + h, x:x + w]
        rgb = p[cut]
        a = (cut != 0)[..., None]
        img = np.where(a, rgb, np.array(GROUND, dtype=np.uint8))
        tiles.append(Image.fromarray(img.astype(np.uint8)).resize((w * S, h * S), Image.NEAREST))
    H = max(t.height for t in tiles)
    W = sum(t.width for t in tiles) + 6 * (len(tiles) - 1)
    im = Image.new("RGB", (W, H), GROUND)
    x = 0
    for t in tiles:
        im.paste(t, (x, H - t.height))
        x += t.width + 6
    return im


def strip(p, kind, width):
    first, n, _ = regions[kind]
    im = Image.new("RGB", (width, 14))
    d = ImageDraw.Draw(im)
    sw = width / n
    for k in range(n):
        d.rectangle([int(k * sw), 0, int((k + 1) * sw) - 1, 13], fill=tuple(int(v) for v in p[first + k]))
    return im


font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 15)
bold = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 18)
rows = []
for m1, m2 in ROWS:
    pa, _ = painted(SKINS.get(m1), SKINS.get(m2), "exact")
    pb, st = painted(SKINS.get(m1), SKINS.get(m2), "nearest")
    ba, bb = block(pa), block(pb)
    rows.append((m1, m2, ba, bb, pa, pb, st))

LABEL = 190
GAP = 30
bw = rows[0][2].width
W = LABEL + 2 * bw + GAP + 20
heads = 70
rh = [r[2].height + 2 * 16 + 34 for r in rows]
H = heads + sum(rh) + 20
im = Image.new("RGB", (W, H), (28, 30, 36))
d = ImageDraw.Draw(im)
d.text((LABEL, 14), "EXACT (as the game colours them now)", font=bold, fill=(235, 235, 235))
d.text((LABEL + bw + GAP, 14), "NEAREST MATCH, ONE FIXED 256-COLOUR PALETTE", font=bold, fill=(235, 235, 235))
d.text((LABEL, 40), "strips: shell shades (20), then crystal/wing shades (12)", font=font, fill=(170, 170, 170))
d.text((LABEL + bw + GAP, 40), "64 entries built for the 8 skins and as drawn; team band exact", font=font, fill=(170, 170, 170))
y = heads
for (m1, m2, ba, bb, pa, pb, st), h in zip(rows, rh):
    d.text((12, y + 10), "shell", font=font, fill=(170, 170, 170))
    d.text((12, y + 28), m1 or "as drawn", font=bold, fill=(235, 235, 235))
    d.text((12, y + 56), "crystals, wings", font=font, fill=(170, 170, 170))
    d.text((12, y + 74), m2 or "as drawn", font=bold, fill=(235, 235, 235))
    for x0, b, p in ((LABEL, ba, pa), (LABEL + bw + GAP, bb, pb)):
        im.paste(b, (x0, y))
        im.paste(strip(p, "main", bw), (x0, y + b.height + 4))
        im.paste(strip(p, "second", bw), (x0, y + b.height + 20))
    mm, ss = st["main"], st["second"]
    d.text((LABEL + bw + GAP, y + ba.height + 36 - 2),
           f"shell: {mm[0]} of {mm[1]} shades left, off by {mm[2]:.1f} on average;  crystals/wings: {ss[0]} of {ss[1]}, off by {ss[2]:.1f}",
           font=font, fill=(200, 200, 160))
    y += h
im.save(out)
print("saved", out, im.size)
for m1, m2, *_, st in rows:
    print(m1 or "as drawn", "/", m2 or "as drawn", {k: (v[0], v[1], round(v[2], 1)) for k, v in st.items()})
