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
    python pterosaur.py turn [ATTEMPT]      # PixelLab's eight-way turn from Henry's pick (PICK), facing PICK_FACING
    python pterosaur.py sheet_turn [ATTEMPT]  # previews/pterosaur_turn[_ATTEMPT].png and .gif: the eight facings,
                                              # the pick last
    python pterosaur.py front N             # nb-pixel draws N fronts from text (FRONT_TEXT), at the 48x48 hint
    python pterosaur.py front_of N          # Nano Banana draws N fronts from g48_4 (FRONT_OF), then cut
    python pterosaur.py sheet_fronts [N=NOTE..]  # previews/pterosaur_fronts.png: the fronts at size, as drawn
    python pterosaur.py back_of N           # Nano Banana draws N backs from Henry's front (FRONT), then cut
    python pterosaur.py sheet_backs [N=NOTE..]   # previews/pterosaur_backs.png: the backs beside the front
    python pterosaur.py turn_pair [ATTEMPT]      # PixelLab's eight-way turn given Henry's front as south and back
                                                 # as north (PAIR)
    python pterosaur.py sheet_pair ATTEMPT..     # previews/pterosaur_pair.png, a row per try, and
                                                 # pterosaur_pair_<ATTEMPT>.gif stepping round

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


# Henry, of g48_4's turn: "Too top-down and the rotation isn't working. Let's rethink." Of Claude's options he
# picked "Front and back first": Nano Banana draws it flying toward the viewer (south) and away (north), he picks a
# pair, and PixelLab's turn fills in only the six facings between, as for the 1x1 beetle's flier (beetle1.py
# turn_fly); and a "Shallow V glide", its wings spread and tipped up a little, so its outline isn't a flat X.
# The masters' text asked for "its back, the tops of both wings and the side of its head", the view from
# overhead (*Claude's read*). So the fronts say where the viewer is and what of it faces them, and keep g48_4's
# look: its straps cross on its chest, and its crest is its biggest part of blue.
FRONT_BODY = BODY.replace("straps around its chest between the wings, fastened with a square brass buckle plate",
                          "two straps crossing on its chest between the wings, fastened with a square brass buckle")
assert FRONT_BODY != BODY
GLIDE = ("Gliding, its wings in a shallow V: both wings spread wide out to the left and the right of the picture and "
         "tipped up a little toward their tips, so they rise gently from its shoulders.")
FRONT_POSE = ("It flies straight toward the viewer. Its face, its crest and its long beak point at the viewer and a "
              "little down, its pale chest and belly below its neck, its two legs trailing behind its body.")
FRONT_VIEW = ("Seen from the front and from above at a three-quarter angle, as a unit in a 2D strategy game is drawn, "
              "1-pixel dark outline. One character, nothing else: no shadow, no ground, no text.")
FRONT_TEXT = f"{FRONT_BODY} {GLIDE} {FRONT_POSE} {FRONT_VIEW}"
# The same, redrawn from g48_4 itself as image 1, in place and at its size, as the beetles' fronts and backs were
# (beetle1.py FLY_TEXT): Nano Banana keeps the creature, its colours and its pixel.
FRONT_OF = ("Crisp 16-bit pixel art game sprite: image 1 is a giant grey pterosaur, gliding toward the lower right, "
            "seen from above. Draw the exact same creature, at the same size and in the same place, with the same "
            "head, huge beak, blue crest, crossed brown straps, colours and pixel style as image 1, now turned to fly "
            f"straight toward the viewer. {GLIDE} {FRONT_POSE} {FRONT_VIEW}")
FRONTS = {"f48": "48x48", "fo": "from g48_4"}


def front(n: int) -> None:
    """nb-pixel draws n fronts from FRONT_TEXT at the 48x48 hint: work/pterosaur/f48_<i>.png, then cut by mixels."""
    import mixels
    env = {**os.environ, "PATH": f"{shim()}{os.pathsep}{os.environ['PATH']}"}
    RAW.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    for _ in range(n):
        i = 1
        while (OUT / f"f48_{i}.png").exists():
            i += 1
        stem = f"f48_{i}"
        cmd = [sys.executable, str(NB_PIXEL), "generate", FRONT_TEXT, "--grid-hint", "48x48",
               "--pad", "0", "--keep-raw", str(RAW / f"{stem}.jpg"), "-o", str(OUT / f"{stem}.png"), "--json"]
        r = subprocess.run(cmd, env=env, capture_output=True, text=True)
        if r.returncode == 0:
            m = mixels.extract(RAW / f"{stem}.jpg")
            m["sprite"].save(OUT / f"{stem}.png")
            print(f"{stem}: pixel {m['pixel']:.2f}, {m['sprite'].size[0]}x{m['sprite'].size[1]}", flush=True)
        else:
            print(stem, r.returncode, (r.stderr or "")[-300:], flush=True)


def front_of(n: int) -> None:
    """Nano Banana draws n fronts from g48_4's raw picture (FRONT_OF): raw/pterosaur/fo_<i>.png, cut by mixels to
    work/pterosaur/fo_<i>.png."""
    import gen
    import mixels
    OUT.mkdir(parents=True, exist_ok=True)
    for _ in range(n):
        i = 1
        while list(RAW.glob(f"fo_{i}.*")):
            i += 1
        meta = gen.generate(FRONT_OF, RAW / f"fo_{i}.png", inputs=[RAW / "g48_4.jpg"], tag=f"pterosaur_fo_{i}")
        m = mixels.extract(Path(meta["out"]))
        m["sprite"].save(OUT / f"fo_{i}.png")
        print(f"fo_{i}: pixel {m['pixel']:.2f}, {m['sprite'].size[0]}x{m['sprite'].size[1]}", flush=True)


def sheet_fronts(*notes: str) -> Path:
    """Every front (FRONTS) as drawn at x2 on the ground, those AT_SIZE px across, then g48_4 and the size refs."""
    S, per_row = 2, 4
    note = dict((a.split("=", 1) + [""])[:2] for a in notes)

    def crop(p: Path) -> Image.Image:
        im = Image.open(p).convert("RGBA")
        return im.crop(im.getbbox())
    every = [(s, crop(OUT / f"{s}.png")) for pre in FRONTS for s in stems(pre)]
    picks = [(s, im) for s, im in every if AT_SIZE[0] <= im.width <= AT_SIZE[1]]
    cells = picks + [("g48_4, Henry's", crop(OUT / "g48_4.png"))] + [(name, ref(*r)) for name, *r in REFS[1:]]
    cw = max(im.width for _, im in cells) * S + 30
    ch = max(im.height for _, im in cells) * S + 64
    rows = -(-len(cells) // per_row)
    out = Image.new("RGBA", (max(per_row * cw + 20, 1080), 70 + rows * ch), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 8), f"The 3x3 pterosaur from the front, flying toward the viewer: each that came out {AT_SIZE[0]} to "
           f"{AT_SIZE[1]} px across, as drawn, x{S}.", fill="white", font=font)
    d.text((10, 36), "f48: from text at the 48x48 hint. fo: redrawn from g48_4. Last: g48_4, the Megabeast and the 2x2 "
           "beetle flying.", fill="white", font=font)
    for n, (s, im) in enumerate(cells):
        x, y = 10 + (n % per_row) * cw, 70 + (n // per_row) * ch
        d.rectangle((x, y, x + cw - 10, y + ch - 6), fill=GROUND)
        d.text((x + 6, y + 4), f"{s}: {im.width}x{im.height}", fill="white", font=small_font)
        d.text((x + 6, y + 24), note.get(s, ""), fill=(255, 230, 0), font=small_font)
        out.alpha_composite(im.resize((im.width * S, im.height * S), Image.NEAREST),
                            (x + (cw - 10 - im.width * S) // 2, y + 44 + (ch - 50 - im.height * S) // 2))
    path = HERE / "previews" / "pterosaur_fronts.png"
    out.save(path)
    print(path, out.size, [s for s, _ in picks], "not shown:", [(s, im.size) for s, im in every
                                                                 if (s, im) not in picks])
    return path


# Claude's count, read and measure of the twelve fronts (2026-12-11): all came out 96 to 98 px across. From text
# (f48), all six are seen from the front, wings in a V, legs hanging; four turn the head aside. Redrawn from g48_4
# (fo), four stay nearly overhead, as g48_4 is; fo_5's wings came out purple and see-through. How straight each faces
# (beetle2.py's symmetry; the 2x2 beetle's flier passed at 0.99 to 1.00): f48_1 0.93, f48_5 0.91, fo_6 1.00, the
# rest 0.28 to 0.74. f48_1's crest is a dull blue the team mask doesn't find.
FRONT_NOTES = {"f48_1": "straight 0.93; crest not team blue", "f48_2": "head turned aside",
               "f48_3": "head turned aside", "f48_4": "head turned aside", "f48_5": "straight 0.91; shallow V",
               "f48_6": "steep V; head turned", "fo_1": "still overhead", "fo_2": "still overhead",
               "fo_3": "still overhead", "fo_4": "overhead, head down", "fo_5": "purple see-through wings",
               "fo_6": "straight 1.00; steep V"}


# Henry, of the fronts: "f48_5". So the back is drawn from it as image 1, in place and at its size, as the beetles'
# backs and fronts were from each other (beetle1.py FLY_TEXT).
FRONT = "f48_5"
BACK_OF = ("Crisp 16-bit pixel art game sprite: image 1 is a giant grey pterosaur seen from the front, flying toward "
           "the viewer. Draw the exact same creature, at the same size and in the same place, with the same wings, "
           "body, colours and pixel style as image 1, now seen from behind, flying straight away from the viewer. "
           f"{GLIDE} Its back faces the viewer: the back of its head and its blue crest at the top, its long beak "
           "pointing away from the viewer, the two brown straps crossing on its back between the wings, its two legs "
           "trailing behind its body toward the viewer, below it. Seen from behind and from above at a three-quarter "
           "angle, as a unit in a 2D strategy game is drawn, 1-pixel dark outline. One character, nothing else: no "
           "shadow, no ground, no text.")


def back_of(n: int) -> None:
    """Nano Banana draws n backs from Henry's front's raw picture (BACK_OF): raw/pterosaur/b5_<i>.png, cut by mixels
    to work/pterosaur/b5_<i>.png."""
    import gen
    import mixels
    for _ in range(n):
        i = 1
        while list(RAW.glob(f"b5_{i}.*")):
            i += 1
        meta = gen.generate(BACK_OF, RAW / f"b5_{i}.png", inputs=[RAW / f"{FRONT}.jpg"], tag=f"pterosaur_b5_{i}")
        m = mixels.extract(Path(meta["out"]))
        m["sprite"].save(OUT / f"b5_{i}.png")
        print(f"b5_{i}: pixel {m['pixel']:.2f}, {m['sprite'].size[0]}x{m['sprite'].size[1]}", flush=True)


def sheet_backs(*notes: str) -> Path:
    """Henry's front, then every back, as drawn at x3 on the ground, each with how straight it faces."""
    from beetle2 import symmetry
    S, per_row = 3, 4
    note = dict((a.split("=", 1) + [""])[:2] for a in notes)

    def crop(p: Path) -> Image.Image:
        im = Image.open(p).convert("RGBA")
        return im.crop(im.getbbox())
    cells = [(f"{FRONT}, Henry's front", OUT / f"{FRONT}.png")] + [(s, OUT / f"{s}.png") for s in stems("b5")]
    cells = [(s, p, crop(p)) for s, p in cells]
    cw = max(im.width for _, _, im in cells) * S + 30
    ch = max(im.height for _, _, im in cells) * S + 64
    rows = -(-len(cells) // per_row)
    out = Image.new("RGBA", (max(per_row * cw + 20, 1080), 70 + rows * ch), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 8), f"The 3x3 pterosaur from behind, redrawn by Nano Banana from Henry's front ({FRONT}), as drawn, x{S}.",
           fill="white", font=font)
    d.text((10, 36), "Straight: outline vs its own flip (the 2x2 beetle's flier passed at 0.99-1.00).", fill="white",
           font=font)
    for n, (s, p, im) in enumerate(cells):
        x, y = 10 + (n % per_row) * cw, 70 + (n // per_row) * ch
        d.rectangle((x, y, x + cw - 10, y + ch - 6), fill=GROUND)
        d.text((x + 6, y + 4), f"{s}: {im.width}x{im.height}, straight {symmetry(p):.2f}", fill="white",
               font=small_font)
        d.text((x + 6, y + 24), note.get(s, ""), fill=(255, 230, 0), font=small_font)
        out.alpha_composite(im.resize((im.width * S, im.height * S), Image.NEAREST),
                            (x + (cw - 10 - im.width * S) // 2, y + 44 + (ch - 50 - im.height * S) // 2))
    path = HERE / "previews" / "pterosaur_backs.png"
    out.save(path)
    print(path, out.size)
    return path


# Claude's read of the six backs (2026-12-11): b5_1 to b5_5 keep the front's outline to the pixel (each as straight
# as it, 0.91), its beak still pointing down beside the neck, and only darken the chest and neck, so they read as the
# front. b5_6 hides the beak: the back of its head and its crest at the top, the straps crossing on its back, its
# legs trailing below, straight 1.00. b5_1's wings came out brown.
BACK_NOTES = {"b5_1": "the front again; brown wings", "b5_2": "the front again, darker",
              "b5_3": "the front again, darker", "b5_4": "the front again, darker",
              "b5_5": "the front again, darker", "b5_6": "from behind: beak hidden"}


# Henry, of the backs: "Yes, b5_6". So PixelLab's turn is given his front as south and that back as north, and
# invents only the six facings between (beetle1.py turn_pair, its flying form), each centred on PAIR_CANVAS px:
# the pair is 98 px across, and the 1x1 beetle's flying pair, 74 px across, turned on 96.
PAIR = {"south": FRONT, "north": "b5_6"}
PAIR_CANVAS = 128
PAIR_VIEW = "Seen from above at a three-quarter angle, as a unit in a 2D strategy game is drawn."


def pair_dir(attempt: str = "") -> Path:
    return TURNS / (f"pair_{FRONT}" + (f"_{attempt}" if attempt else ""))


def turn_pair(attempt: str = "") -> None:
    """PixelLab's eight-way turn given PAIR's front as south (first_frame) and back as north (direction_images),
    each as drawn, centred on PAIR_CANVAS px: raw/pixellab/pterosaur/pair_<FRONT>[_<attempt>]/."""
    import pl
    from run_pl import to_img
    from side_masters import DIRS8
    out = pair_dir(attempt)
    out.mkdir(parents=True, exist_ok=True)
    given = {}
    for d, stem in PAIR.items():
        im = Image.open(OUT / f"{stem}.png").convert("RGBA")
        im = im.crop(im.getbbox())
        canvas = Image.new("RGBA", (PAIR_CANVAS, PAIR_CANVAS), (0, 0, 0, 0))
        canvas.paste(im, ((PAIR_CANVAS - im.width) // 2, (PAIR_CANVAS - im.height) // 2))
        canvas.save(out / f"given_{d}.png")
        given[d] = canvas
    body = {"first_frame": pl.b64(out / "given_south.png"), "first_frame_direction": "south",
            "direction_images": {"north": pl.b64(out / "given_north.png")},
            "description": f"{FRONT_BODY} {GLIDE} {ONE_CREST} {PAIR_VIEW}",
            "view": "high top-down", "no_background": True}  # view: required with direction_images
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag=f"pterosaur_pair{attempt}")
    j = pl.wait(r["background_job_id"])
    for d, x in zip(DIRS8, j["last_response"]["images"]):
        im = to_img(x)
        im.save(out / f"{d}.png")
        if d in given:
            same = im.size == given[d].size and list(im.getdata()) == list(given[d].getdata())
            print(d, "returned unchanged" if same else "came back changed")
    print("saved", out, "usage", r.get("usage"), j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def sheet_pair(*attempts: str) -> Path:
    """A row per try of turn_pair: its eight facings clockwise from south, x2 on the ground, each centred in its
    cell, with how straight south and north face. And a GIF per try stepping clockwise through them."""
    from beetle2 import symmetry
    from side_masters import DIRS8
    S = 2
    attempts = attempts or ("",)
    tries = {a: [(d, Image.open(pair_dir(a) / f"{d}.png").convert("RGBA")) for d in DIRS8] for a in attempts}
    crops = {a: [(d, im.crop(im.getbbox())) for d, im in row] for a, row in tries.items()}
    cw = max(p.width for row in crops.values() for _, p in row) * S + 20
    ch = max(p.height for row in crops.values() for _, p in row) * S + 40
    out = Image.new("RGBA", (cw * 8 + 20, 70 + ch * len(attempts)), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 8), f"3x3 pterosaur: PixelLab's turn given Henry's front ({PAIR['south']}) as south and back "
           f"({PAIR['north']}) as north, a row per try, clockwise from south, x{S}.", fill="white", font=font)
    d.text((10, 36), "South and north are the pair as given; PixelLab drew the six between.", fill="white", font=font)
    for r, a in enumerate(attempts):
        for k, (name, p) in enumerate(crops[a]):
            x, y = 10 + k * cw, 70 + r * ch
            d.rectangle((x, y, x + cw - 6, y + ch - 6), fill=GROUND)
            label = f"{a or 'a'}: {name}"
            if name in ("south", "north"):
                label += f" {symmetry(pair_dir(a) / f'{name}.png'):.2f}"
            d.text((x + 6, y + 4), label, fill="white", font=small_font)
            out.alpha_composite(p.resize((p.width * S, p.height * S), Image.NEAREST),
                                (x + (cw - 6 - p.width * S) // 2, y + 26 + (ch - 32 - p.height * S) // 2))
        frames = []
        for name, p in tries[a]:
            f = Image.new("RGBA", (p.width * 3, p.height * 3 + 28), GROUND)
            f.alpha_composite(p.resize((p.width * 3, p.height * 3), Image.NEAREST), (0, 28))
            ImageDraw.Draw(f).text((8, 6), f"3x3 pterosaur, try {a or 'a'}: {name}", fill="white", font=small_font)
            frames.append(f.convert("RGB"))
        g = HERE / "previews" / f"pterosaur_pair_{a or 'a'}.gif"
        frames[0].save(g, save_all=True, append_images=frames[1:], duration=500, loop=0)
    path = HERE / "previews" / "pterosaur_pair.png"
    out.save(path)
    print(path, out.size)
    return path


# Claude's read of the pair's turn, tries a and b (2026-12-11): both draw it as an upright hoverer turning in place,
# as the front stands. East and west are side-on, its wings edge-on behind it, 37 to 41 px wide to the front's 98
# (*Claude's measure*). North-east and north-west show its face and chest, as south-east does, not its back. The two
# tries are nearly the same.


# Henry, as that read reached him: "well actually it will need to hover since all flying units do in this RTS". So
# it turning upright, as it hovers, is right, east and west side-on with it. Asked what was wrong with try a: north-
# east and north-west show its face, not its back (*Claude's read*). Henry: "Keep try a". So its flying pictures
# are try a's: south, south-east, east, north-east and north, the west side the east mirrored in the game.
USE = "a"
STANCE = HERE / "raw" / "pixellab" / "pterosaur" / f"pair_{FRONT}_{USE}"


# Claude's count and read of the first round's nine at size (2026-12-11): each has two wings and two legs trailing
# behind, a tail stub between them. The team mask finds one patch on each, its crest (24 to 45 px). The hide came
# out a cool, blue-tinted grey on four (se_4, g48_2, g48_3, and partly g48_6); the harness dark, not brown, on two
# (g48_1, g48_3), so their main colour 2 would hardly part from the hide.
NOTES = {"se_1": "warm grey; plate on its back", "se_4": "cool grey; strap loops",
         "se_6": "warm grey; big brown plate", "g48_1": "harness dark, not brown",
         "g48_2": "blue-grey hide; strap loop", "g48_3": "blue-grey; harness dark",
         "g48_4": "warm; straps cross; biggest crest", "g48_5": "warm; brass buckle; widest",
         "g48_6": "cream beak; partly blue-grey"}


# Henry (2026-12-11), of the nine: "48_3, but we'll need to keep an eye on whether it is too top-down or not".
# Then, as its turn came back (rotate_g48_3, 4 generations, kept apart and not used): "i changed my mind let's go
# with 48_4". It was drawn 96x97 at the 48x48 hint and is kept so.
PICK = "g48_4"
# Its body runs from its feet to its beak tip 36 degrees below level on the picture (*Claude's measure*; g48_3's
# 39), so it glides south-east in the game's view, where a south-east step runs about 36 degrees below level.
PICK_FACING = "south-east"
# Its wings span 134 px tip to tip (*Claude's measure*, its longest chord; g48_3's 122), and facing south or
# north they'd spread level across the picture. The 2x2 beetle's flier, 99 px across, turned on 128 px. So the
# pick turns on 160, centred, as a flier is (beetle1.py's flying turn).
CANVAS = 160
TURNS = HERE / "raw" / "pixellab" / "pterosaur"
# The turn's text: its body text and how it flies, with no heading, so each facing keeps its wings spread.
FLYING = "Flying, gliding with both wings spread wide to either side of its body, its legs trailing behind it."
# The first turn from g48_4 grew blue at both ends in seven facings, two to four patches each (*Claude's count*,
# the team mask): blue feet at the legs' end, the crest split in two. g48_3's had one in every facing. So attempt
# "b" on says there's one crest, and where, and that the rest of it isn't blue (rigging.md: name what's wanted).
ONE_CREST = ("It has exactly one crest: a single short rounded crest on the back of its head, nowhere else. Its "
             "legs, feet, tail and wing claws are grey, with no blue on them.")


def turn_dir(attempt: str = "") -> Path:
    return TURNS / (f"rotate_{PICK}" + (f"_{attempt}" if attempt else ""))


def turn(attempt: str = "") -> None:
    """PixelLab's eight-way turn from the pick (work/pterosaur/PICK.png, as drawn), facing PICK_FACING, centred on a
    CANVAS px canvas: raw/pixellab/pterosaur/rotate_<PICK>[_<attempt>]/."""
    import pl
    from run_pl import to_img
    from side_masters import DIRS8
    out = turn_dir(attempt)
    im = Image.open(OUT / f"{PICK}.png").convert("RGBA")
    im = im.crop(im.getbbox())
    canvas = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    canvas.paste(im, ((CANVAS - im.width) // 2, (CANVAS - im.height) // 2))
    out.mkdir(parents=True, exist_ok=True)
    canvas.save(out / "first_frame.png")
    body = {"first_frame": pl.b64(out / "first_frame.png"), "first_frame_direction": PICK_FACING,
            "description": f"{BODY} {FLYING}" + (f" {ONE_CREST}" if attempt >= "b" else ""), "no_background": True}
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag=f"pterosaur_turn_{PICK}{attempt}")
    j = pl.wait(r["background_job_id"])
    i0 = DIRS8.index(PICK_FACING)
    for d, x in zip(DIRS8[i0:] + DIRS8[:i0], j["last_response"]["images"]):
        to_img(x).save(out / f"{d}.png")
    print("saved", out, "usage", r.get("usage"), j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def sheet_turn(attempt: str = "") -> None:
    """The eight facings clockwise from south, as PixelLab labelled them, x3 on the ground, then the pick; south
    and north with how straight they face (beetle2.py's symmetry). And a GIF stepping clockwise through them."""
    from beetle2 import symmetry
    from side_masters import DIRS8
    S = 3
    pics = [(d, Image.open(turn_dir(attempt) / f"{d}.png").convert("RGBA")) for d in DIRS8]
    pics = [(d, im.crop(im.getbbox())) for d, im in pics]
    im = Image.open(OUT / f"{PICK}.png").convert("RGBA")
    pics.append(("the pick", im.crop(im.getbbox())))
    cw = max(p.width for _, p in pics) * S + 30
    ch = max(p.height for _, p in pics) * S + 50
    out = Image.new("RGBA", (cw * 3, 70 + ch * 3), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 18), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 8), f"3x3 pterosaur: PixelLab's turn from Henry's pick ({PICK}, as {PICK_FACING}), x{S}.",
           fill="white", font=font)
    d.text((10, 34), "Straight: outline vs its own flip (the 2x2 beetle's flier, passed: 0.99-1.00).", fill="white",
           font=font)
    for k, (name, p) in enumerate(pics):
        x, y = (k % 3) * cw, 70 + (k // 3) * ch
        d.rectangle((x + 4, y + 4, x + cw - 4, y + ch - 4), fill=GROUND)
        label = f"{name}  {p.width}x{p.height}"
        if name in ("south", "north"):
            label += f"  straight {symmetry(turn_dir(attempt) / f'{name}.png'):.2f}"
        d.text((x + 10, y + 8), label, fill="white", font=small_font)
        out.alpha_composite(p.resize((p.width * S, p.height * S), Image.NEAREST),
                            ((x + (cw - p.width * S) // 2), y + 30 + (ch - 40 - p.height * S) // 2))
    name = f"pterosaur_turn_{attempt}" if attempt else "pterosaur_turn"
    out.save(HERE / "previews" / f"{name}.png")
    frames = []
    for dd in DIRS8:  # clockwise from south, each on its canvas as PixelLab returned it, x3
        p = Image.open(turn_dir(attempt) / f"{dd}.png").convert("RGBA")
        f = Image.new("RGBA", (p.width * 3, p.height * 3 + 28), GROUND)
        f.alpha_composite(p.resize((p.width * 3, p.height * 3), Image.NEAREST), (0, 28))
        ImageDraw.Draw(f).text((8, 6), f"3x3 pterosaur: {dd}", fill="white", font=small_font)
        frames.append(f.convert("RGB"))
    frames[0].save(HERE / "previews" / f"{name}.gif", save_all=True, append_images=frames[1:], duration=500, loop=0)
    print(HERE / "previews" / f"{name}.png", out.size)


if __name__ == "__main__":
    cmd, args = (sys.argv[1], sys.argv[2:]) if len(sys.argv) > 1 else ("", [])
    if cmd == "draw":
        draw(int(args[0]), *args[1:])
    elif cmd == "cut":
        cut(*args)
    elif cmd == "sheet":
        sheet(*(args or [f"{s}={t}" for s, t in NOTES.items()]))
    elif cmd in ("front", "front_of"):
        {"front": front, "front_of": front_of}[cmd](int(args[0]))
    elif cmd == "turn_pair":
        turn_pair(*args[:1])
    elif cmd == "sheet_pair":
        sheet_pair(*args)
    elif cmd == "back_of":
        back_of(int(args[0]))
    elif cmd == "sheet_backs":
        sheet_backs(*(args or [f"{s}={t}" for s, t in BACK_NOTES.items()]))
    elif cmd == "sheet_fronts":
        sheet_fronts(*(args or [f"{s}={t}" for s, t in FRONT_NOTES.items()]))
    elif cmd in ("turn", "sheet_turn"):
        {"turn": turn, "sheet_turn": sheet_turn}[cmd](*args[:1])
    else:
        print(__doc__)
