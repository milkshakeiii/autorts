#!/usr/bin/env python3
"""The 1x1 ostrich: the dinosaur set's 1x1 unit (design/art.md, "A dinosaur skin set").

Henry, 2026-12-09, of the set's five units: the 1x1 "something ostrichy"; of the set, "Harness, no
riders" and "1 skin, 2 gear" (main colour 1 its hide, main colour 2 its harness and weapons'
casings, the team colour a band); of its ranged attack, "what if it just points its wings and makes
a sort of machine gun motion with no visible gun?". Asked how it should look (2026-12-10), he picked
Claude's ideas: a "Feathered ornithomimid" (a real ostrich-like dinosaur: long neck, small beaked
head, long running legs, a feathered body and short feathered wings, a long tail), a "Neck scarf" for
the team colour, an "Ammo bandolier" (a leather harness with ammo belts crossing its chest) and a
"Sandy tan" hide as drawn, a darker back and a paler belly.

So, Claude's text for it:

- exactly two long legs and two short feathered wings, folded at its sides, a long feathered tail;
- a small narrow beaked head, small eyes, the beak closed, no expression, as the raptor's pick was
  asked for (raptor.py REAL_BODY);
- the harness dark reddish-brown leather, darker than the hide, so its colour regions part from the
  tan hide (sheets.py finds them by colour); the cartridges brass;
- the scarf saturated pure blue, the one blue on it, so the team mask finds it (check.team_mask).

The route is the raptor's and the beetles' (design/sprite-sheets.md): masters drawn with Henry's
nb-pixel in the beetles' recipe (the text ending in a 1-pixel dark outline, a 32x32 hint), cut by
mixels.py on their own pixel, Henry picks one, then PixelLab's eight-way turn for him to judge.

    python ostrich.py draw N        # nb-pixel draws N masters facing south-east
    python ostrich.py cut           # each cut by mixels.py: as drawn, and CUT_WIDTHS px across
    python ostrich.py sheet [N=NOTE..]  # previews/ostrich_masters.png: the cuts beside the 1x1 beetle and
                                        # the raptor

nb-pixel goes through side_masters.py's shim, which counts each call against this test's Nano
Banana budget (gen.py).
"""
from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

from side_masters import NB_PIXEL, shim

HERE = Path(__file__).resolve().parent
RAW = HERE / "raw" / "ostrich"
OUT = HERE / "work" / "ostrich"
# The set's other units as they stand facing south-east, for size.
BEETLE1 = HERE / "raw" / "pixellab" / "beetle1" / "stance" / "south-east.png"
RAPTOR = HERE / "raw" / "pixellab" / "raptor" / "stance" / "south-east.png"

BODY = ("a feathered ornithomimid dinosaur, an ostrich-like running dinosaur. It stands upright on two long slender "
        "running legs, each foot with three clawed toes. Its long slender neck curves up in an S to a small narrow "
        "head with a short toothless beak. Realistic dinosaur proportions: small narrow eyes; its beak is closed "
        "and it has no expression, a serious, realistic animal, not a cartoon character. It has exactly two legs "
        "and exactly two short feathered wings, folded against its sides, and a long stiff feathered tail held out "
        "level behind it. Its body is covered in short sandy tan feathers, a darker brown-tan along its back and "
        "the tops of its wings, paler cream on its belly and throat. It wears a dark reddish-brown leather "
        "harness: two ammunition bandoliers crossing on its chest, each a belt lined with small brass cartridges. "
        "Team-colour part: a cloth scarf tied round the middle of its neck, its two short ends trailing behind, "
        "saturated pure blue; no other blue anywhere.")
POSE = ("Standing still and alert, facing toward the lower right, so its face, its chest, its right side and its "
        "right wing are seen, its neck upright, its tail out behind to the upper left. Both feet on the ground, a "
        "little apart.")
# The beetles' and the raptor's recipe (raptor.py VIEW and GRID).
VIEW = ("Seen from a high three-quarter overhead view, 1-pixel dark outline. One character, nothing else: no shadow, "
        "no ground, no text.")
GRID = "32x32"
# The 1x1 beetle stands 33 px across facing south-east and the raptor, a 2x2, 43. So each is cut 36 and 30 px
# across, beak or tail tip to tail tip, for Henry to judge the size too (Claude's numbers); one drawn smaller is
# kept as drawn.
CUT_WIDTHS = (36, 30)


def draw(n: int) -> None:
    """nb-pixel draws n masters facing south-east: work/ostrich/se_<i>.png, its raw picture in raw/ostrich."""
    env = {**os.environ, "PATH": f"{shim()}{os.pathsep}{os.environ['PATH']}"}
    RAW.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    text = f"{BODY} {POSE} {VIEW}"
    i = 0
    for _ in range(n):
        i += 1
        while (OUT / f"se_{i}.png").exists():
            i += 1
        stem = f"se_{i}"
        cmd = [sys.executable, str(NB_PIXEL), "generate", text, "--grid-hint", GRID,
               "--pad", "0", "--keep-raw", str(RAW / f"{stem}.jpg"), "-o", str(OUT / f"{stem}.png"), "--json"]
        r = subprocess.run(cmd, env=env, capture_output=True, text=True)
        print(stem, r.returncode, (r.stdout or "")[-300:], (r.stderr or "")[-300:])


def stems() -> list[str]:
    return [p.stem for p in sorted(OUT.glob("se_[0-9]*.png"), key=lambda p: int(p.stem.split("_")[1]))
            if p.stem.count("_") == 1]


def cut() -> None:
    """Each master cut by mixels.py from its raw picture: on its own pixel (work/ostrich/se_<i>.png, over
    nb-pixel's), and CUT_WIDTHS px across (se_<i>_<w>.png). One drawn no wider than a width is kept as drawn
    there: cutting it wider would make some pixels two."""
    import mixels
    for s in stems():
        raw = RAW / f"{s}.jpg"
        r = mixels.extract(raw)
        r["sprite"].save(OUT / f"{s}.png")
        line = [f"{s}: pixel {r['pixel']:.2f}, {r['sprite'].size[0]}x{r['sprite'].size[1]}"]
        for w in CUT_WIDTHS:
            c = r["sprite"] if r["sprite"].size[0] <= w else mixels.extract(raw, width=w)["sprite"]
            c.save(OUT / f"{s}_{w}.png")
            line.append(f"{c.size[0]}x{c.size[1]}")
        print(", ".join(line))


def sheet(*notes: str) -> Path:
    """Each master as drawn (x2, or x1 past 100 px), then cut CUT_WIDTHS px across at x4 on the ground,
    beside the 1x1 beetle and the raptor at x4, with its note (STEM=NOTE)."""
    S, B = 4, 2
    note = dict((a.split("=", 1) + [""])[:2] for a in notes)
    names = stems()

    def crop(p: Path) -> Image.Image:
        im = Image.open(p).convert("RGBA")
        return im.crop(im.getbbox())
    refs = [crop(BEETLE1), crop(RAPTOR)]
    cuts = {s: [crop(OUT / f"{s}_{w}.png") for w in CUT_WIDTHS] for s in names}
    drawn = {s: crop(OUT / f"{s}.png") for s in names}
    cw = (sum(max(c[k].width for c in cuts.values()) for k in range(len(CUT_WIDTHS))) * S
          + sum(r.width for r in refs) * S + 40 * (len(CUT_WIDTHS) + 2))
    dw = max((im.width * (B if im.width <= 100 else 1)) for im in drawn.values()) + 20
    lh = max(max(max(c.height for c in cs) for cs in cuts.values()), max(r.height for r in refs)) * S + 50
    dh = max((im.height * (B if im.width <= 100 else 1)) for im in drawn.values()) + 50
    rh = max(lh, dh) + 10
    out = Image.new("RGBA", (dw + cw + 30, 80 + len(names) * rh), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 8), "The 1x1 ostrich in the beetles' recipe. Left: as drawn, cut on its own pixel by the patch "
           "extractor (x2).", fill="white", font=font)
    d.text((10, 36), f"Right, x{S}: cut {' and '.join(map(str, CUT_WIDTHS))} px across (or as drawn, if smaller), "
           "beside the 1x1 beetle and the 2x2 raptor. Not resampled.", fill="white", font=font)
    y = 74
    for s in names:
        im = drawn[s]
        k = B if im.width <= 100 else 1
        d.text((10, y + 4), f"{s}: {im.width}x{im.height} as drawn", fill="white", font=small_font)
        d.text((10, y + 24), note.get(s, ""), fill=(255, 230, 0), font=small_font)
        out.alpha_composite(im.resize((im.width * k, im.height * k), Image.NEAREST), (10, y + rh - 10 - im.height * k))
        x = dw + 20
        d.rectangle((x - 5, y, out.width - 10, y + rh - 4), fill=(146, 124, 88, 255))
        foot = y + rh - 12
        for j, (w, c) in enumerate(zip(CUT_WIDTHS, cuts[s])):
            what = "as drawn" if c.size == drawn[s].size else f"{w} across"
            d.text((x, y + 4), f"{what}: {c.width}x{c.height}", fill="white", font=small_font)
            out.alpha_composite(c.resize((c.width * S, c.height * S), Image.NEAREST), (x, foot - c.height * S))
            x += max(cc[j].width for cc in cuts.values()) * S + 40
        for ref in refs:
            out.alpha_composite(ref.resize((ref.width * S, ref.height * S), Image.NEAREST), (x, foot - ref.height * S))
            x += ref.width * S + 20
        y += rh
    path = HERE / "previews" / "ostrich_masters.png"
    out.save(path)
    print(path, out.size)
    return path


if __name__ == "__main__":
    cmd, args = (sys.argv[1] if len(sys.argv) > 1 else ""), sys.argv[2:]
    {"draw": lambda: draw(int(args[0]) if args else 1), "cut": cut,
     "sheet": lambda: sheet(*args)}.get(cmd, lambda: print(__doc__))()
