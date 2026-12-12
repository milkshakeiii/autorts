#!/usr/bin/env python3
"""The 3x3 pterosaur: the dinosaur set's flier (design/art.md, "A dinosaur skin set").

Henry, 2026-12-09, of the set's five units: the 3x3 flier "a big pterodactyloid"; of the set, "Harness, no
riders" and "1 skin, 2 gear" (main colour 1 its hide, main colour 2 its harness and weapons' casings, the team
colour a band); of its ranged attack, "flier: laser eyes but they're pulses isntead of a beam". Asked how it
should look (2026-12-11), he picked, of Claude's options: "Quetzalcoatlus" (the giant one: a long stiff neck, a
huge spear beak, a small crest and long narrow wings), a "Painted crest" for the team colour, a "Chest harness"
(leather straps round its chest between the wings, with a buckle plate) and an "Ash grey" hide as drawn (a grey
back, a paler belly and darker wing skin).

So, Claude's text for it:

- exactly two wings, spread, and two thin legs trailing behind, a tiny tail;
- the huge beak closed, small eyes, no expression, as the raptor's and the ostrich's picks were asked for; the
  eyes bright yellow, for the laser pulses, as the raptor's;
- the hide a warm grey, not blue-grey, so the team mask finds only the crest (check.team_mask);
- the harness dark reddish-brown leather, so its colour regions part from the grey (sheets.py finds them by
  colour), with a brass buckle;
- the crest saturated pure blue, the one blue on it.

The route is the ostrich's (ostrich.py): masters drawn with Henry's nb-pixel in the beetles' recipe (the text
ending in a 1-pixel dark outline), shown as drawn, never cut smaller (Henry, of the ostrich's: "please try to get
me a couple more options that come to us at-size. the resizing process doesn't work"). Henry picks one, then
PixelLab's eight-way turn for him to judge.

    python pterosaur.py draw N [GRID]       # nb-pixel draws N masters gliding toward the lower right (GRID: its
                                            # hint, default 32x32; each hint's round is named by ROUNDS)
    python pterosaur.py cut [ROUND]         # each cut by mixels.py on its own pixel, as drawn
    python pterosaur.py sheet [N=NOTE..]    # previews/pterosaur_masters.png: every master that came out AT_SIZE
                                            # px across, as drawn, beside the set's and the beetles' units

nb-pixel goes through side_masters.py's shim, which counts each call against this test's Nano Banana budget
(gen.py).
"""
from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

from side_masters import NB_PIXEL, shim

HERE = Path(__file__).resolve().parent
RAW = HERE / "raw" / "pterosaur"
OUT = HERE / "work" / "pterosaur"

BODY = ("a giant azhdarchid pterosaur like Quetzalcoatlus. It has a very long stiff straight neck and a huge long "
        "pointed toothless beak, longer than its skull, with a short rounded bony crest on the back of its head. "
        "Its long leathery wings: each a membrane of skin stretched from one very long finger at the wing tip back "
        "to its ankle, with three small clawed fingers at the front edge of each wing. A short body, two thin legs, "
        "a tiny tail. Realistic proportions: small bright yellow eyes; its beak is closed and it has no expression, "
        "a serious, realistic animal, not a cartoon character. It has exactly two wings and exactly two legs. Its "
        "skin is a neutral warm ash grey, not blue-grey: darker charcoal grey along its back and on the wing "
        "membranes, paler light grey on its belly and throat. It wears a dark reddish-brown leather harness: "
        "straps around its chest between the wings, fastened with a square brass buckle plate. Team-colour part: "
        "its head crest is painted saturated pure blue; no other blue anywhere.")
POSE = ("Flying, gliding with both wings spread wide, heading toward the lower right: its long neck and beak point "
        "to the lower right, its wings spread out to either side of its body, its legs trailing behind it to the "
        "upper left. Its back, the tops of both wings and the side of its head are seen.")
# The beetles', the raptor's and the ostrich's recipe (ostrich.py VIEW).
VIEW = ("Seen from a high three-quarter overhead view, 1-pixel dark outline. One character, nothing else: no shadow, "
        "no ground, no text.")
GRID = "32x32"
ROUNDS = {"se": "32x32", "g48": "48x48", "g24": "24x24"}
# How wide a 3x3 flier stands, wing tip to wing tip (Claude's numbers): the 2x2 beetle flies 75 to 112 px across
# and the Megabeast, the beetles' 3x3, stands 78 to 96; the dinosaurs are slimmer than the beetles at each size
# (the raptor 28 to 43 against the 2x2 beetle's 51 to 60). So a master counts as drawn at size if it came out
# AT_SIZE px across, and only those are shown.
AT_SIZE = (64, 150)
# The other units, standing (or flying) facing south-east, for size: (name, set, row key).
REFS = [("2x2 raptor", "raptor", "dinosaurs", "stand"), ("3x3 Megabeast", "megabeast", "beetles", "stand"),
        ("2x2 beetle flying", "beetle2_air", "beetles", "fly")]
GROUND = (146, 124, 88, 255)


def draw(n: int, grid: str = GRID) -> None:
    """nb-pixel draws n masters at a grid hint: work/pterosaur/<round>_<i>.png (ROUNDS), its raw picture in
    raw/pterosaur."""
    env = {**os.environ, "PATH": f"{shim()}{os.pathsep}{os.environ['PATH']}"}
    RAW.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    text = f"{BODY} {POSE} {VIEW}"
    pre = next(r for r, g in ROUNDS.items() if g == grid)
    i = 0
    for _ in range(n):
        i += 1
        while (OUT / f"{pre}_{i}.png").exists():
            i += 1
        stem = f"{pre}_{i}"
        cmd = [sys.executable, str(NB_PIXEL), "generate", text, "--grid-hint", grid,
               "--pad", "0", "--keep-raw", str(RAW / f"{stem}.jpg"), "-o", str(OUT / f"{stem}.png"), "--json"]
        r = subprocess.run(cmd, env=env, capture_output=True, text=True)
        print(stem, r.returncode, (r.stdout or "")[-300:], (r.stderr or "")[-300:], flush=True)


def stems(pre: str = "se") -> list[str]:
    return [p.stem for p in sorted(OUT.glob(f"{pre}_[0-9]*.png"), key=lambda p: int(p.stem.split("_")[1]))
            if p.stem.count("_") == 1]


def cut(pre: str = "") -> None:
    """Each master (of a round, or of every round) cut by mixels.py from its raw picture on its own pixel:
    work/pterosaur/<round>_<i>.png, over nb-pixel's."""
    import mixels
    for p in ([pre] if pre else list(ROUNDS)):
        for s in stems(p):
            r = mixels.extract(RAW / f"{s}.jpg")
            r["sprite"].save(OUT / f"{s}.png")
            print(f"{s}: pixel {r['pixel']:.2f}, {r['sprite'].size[0]}x{r['sprite'].size[1]}", flush=True)


def ref(unit: str, set_: str, key: str) -> Image.Image:
    import beam_raptor as B
    s, m = B.sheet(unit, set_)
    f = B.cell(s, m, m[key]["row"] + B.FACINGS.index("SE"), 0)
    im = Image.fromarray(f)
    return im.crop(im.getbbox())


def sheet(*notes: str) -> Path:
    """Every master, of every round, that came out AT_SIZE px across, as drawn at x2 on the ground, beside the
    set's raptor, the beetles' Megabeast and the 2x2 beetle flying, at x2, with its note (STEM=NOTE)."""
    S, per_row = 2, 4
    note = dict((a.split("=", 1) + [""])[:2] for a in notes)

    def crop(p: Path) -> Image.Image:
        im = Image.open(p).convert("RGBA")
        return im.crop(im.getbbox())
    every = [(s, crop(OUT / f"{s}.png")) for pre in ROUNDS for s in stems(pre)]
    picks = [(s, im) for s, im in every if AT_SIZE[0] <= im.width <= AT_SIZE[1]]
    refs = [(name, ref(*r)) for name, *r in REFS]
    cells = picks + refs
    cw = max(im.width for _, im in cells) * S + 30
    ch = max(im.height for _, im in cells) * S + 64
    rows = -(-len(cells) // per_row)
    out = Image.new("RGBA", (max(per_row * cw + 20, 1080), 70 + rows * ch), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 8), f"The 3x3 pterosaur, drawn at size: each master that came out {AT_SIZE[0]} to {AT_SIZE[1]} px "
           f"across, as drawn, x{S}. Not resampled.", fill="white", font=font)
    d.text((10, 36), "Last, for size: the 2x2 raptor and the 3x3 Megabeast standing, and the 2x2 beetle flying, "
           "facing south-east.", fill="white", font=font)
    for n, (s, im) in enumerate(cells):
        x, y = 10 + (n % per_row) * cw, 70 + (n // per_row) * ch
        d.rectangle((x, y, x + cw - 10, y + ch - 6), fill=GROUND)
        hint = next((g for r, g in ROUNDS.items() if s.startswith(r + "_")), "")
        d.text((x + 6, y + 4), f"{s}: {im.width}x{im.height}" + (f" (hint {hint})" if hint else ""), fill="white",
               font=small_font)
        d.text((x + 6, y + 24), note.get(s, ""), fill=(255, 230, 0), font=small_font)
        out.alpha_composite(im.resize((im.width * S, im.height * S), Image.NEAREST),
                            (x + 10, y + ch - 14 - im.height * S))
    path = HERE / "previews" / "pterosaur_masters.png"
    out.save(path)
    print(path, out.size, [s for s, _ in picks], "not shown:", [(s, im.size) for s, im in every
                                                                 if (s, im) not in picks])
    return path


# Claude's count and read of the first round's nine at size (2026-12-11): each has two wings and two legs trailing
# behind, a tail stub between them. The team mask finds one patch on each, its crest (24 to 45 px). The hide came
# out a cool, blue-tinted grey on four (se_4, g48_2, g48_3, and partly g48_6); the harness dark, not brown, on two
# (g48_1, g48_3), so their main colour 2 would hardly part from the hide.
NOTES = {"se_1": "warm grey; plate on its back", "se_4": "cool grey; strap loops",
         "se_6": "warm grey; big brown plate", "g48_1": "harness dark, not brown",
         "g48_2": "blue-grey hide; strap loop", "g48_3": "blue-grey; harness dark",
         "g48_4": "warm; straps cross; biggest crest", "g48_5": "warm; brass buckle; widest",
         "g48_6": "cream beak; partly blue-grey"}


if __name__ == "__main__":
    cmd, args = (sys.argv[1], sys.argv[2:]) if len(sys.argv) > 1 else ("", [])
    if cmd == "draw":
        draw(int(args[0]), *args[1:])
    elif cmd == "cut":
        cut(*args)
    elif cmd == "sheet":
        sheet(*(args or [f"{s}={t}" for s, t in NOTES.items()]))
    else:
        print(__doc__)
