#!/usr/bin/env python3
"""The 2x2 robot: the robots set's transforming trio, first its walking form (design/art.md, "A robots skin set").

Henry, 2026-12-13: "I want to move on to a robots set. these will be wheeled vehicle-like robots. there will be a
worker, and a set of three wheeled->walking->flying that transform into each other (which is this set's unique
characteristic). then one big wheeled one." Asked, he picked, of Claude's options: "1x1, 2x2 trio, 3x3 big, but
remember that those numbers are just shorthand now since every unit is radius-based"; "Chunky industrial"
(construction and mining machinery: boxy painted panels, big tyres, hydraulic pistons); "Body + frame" (main colour
1 the painted body panels, main colour 2 the frame, joints and wheel hubs, the team colour a stripe, the tyres
black); and for the trio's walking form "Two legs and arms".

So the walking form is drawn first, since the wheeled and flying forms have to be the same machine folded another
way (Claude's choice). Claude's text for it:

- exactly two thick legs and two arms, a black tyre on the outside of each lower leg and each forearm, so its four
  wheels are on it to fold down onto in its wheeled form;
- a boxy cab of a body like a small loader's, a small boxy head with a dark visor slit and no face, so it reads as
  a machine, not a cartoon (the raptor's first faces read as cartoony);
- body panels flat construction yellow (Claude's pick, as drawn; a player recolours it), the frame, joints,
  pistons and hubs dark steel grey, so the two colour regions part (sheets.py finds them by colour);
- one chest stripe saturated pure blue, the one blue on it, so the team mask finds it (check.team_mask);
- no weapon yet: its attacks are still to be picked.

The route is the dinosaurs': masters drawn with Henry's nb-pixel in the beetles' recipe (the text ending in a
1-pixel dark outline), cut by mixels.py on each drawing's own pixel and shown as drawn, never cut smaller (Henry,
of the ostrich's: "the resizing process doesn't work"). Henry picks one.

    python robot2.py draw N [ROUND]    # nb-pixel draws N masters standing toward the lower right (ROUNDS; default w32)
    python robot2.py cut [ROUND]       # each cut again by mixels.py on its own pixel (PIXEL corrects a misread)
    python robot2.py sheet [S=NOTE..]  # previews/robot2_masters.png: every master as drawn, beside the 2x2 raptor,
                                       # the 2x2 beetle and the 1x1 ostrich, with how wide its circle would be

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
RAW = HERE / "raw" / "robot2"
OUT = HERE / "work" / "robot2"

WALKER = ("a chunky industrial robot: a small two-legged construction mech that can fold down into a four-wheeled "
          "vehicle. Its body is a boxy armoured cab like a small wheel loader's, with flat painted panels and a few "
          "bolts. It has a small boxy head with a narrow dark visor slit and no face. It stands on exactly two thick "
          "legs, each with one big black rubber tyre with chunky treads mounted on the outside of its lower leg, and "
          "it has exactly two strong arms with blocky three-fingered hands, each with one smaller black tyre on the "
          "outside of its forearm. Short hydraulic pistons at its knees and elbows. Its body panels are flat "
          "construction yellow, shaded in three tones; its frame, joints, pistons and wheel hubs are dark steel grey; "
          "its tyres are black. Team-colour part: one broad stripe across its chest, saturated pure blue; no other "
          "blue anywhere. It carries no weapon.")
POSE = ("Standing still and ready, facing toward the lower right, so its front, its right side and its right arm are "
        "seen, and its left arm shows on the far side of its body. Both feet on the ground, a little apart.")
STYLE = ("Realistic heavy machine proportions, serious and rugged like real construction equipment: not cute, not a "
         "toy, not a cartoon.")
# The beetles', the raptor's, the ostrich's and the sauropod's recipe (ostrich.py VIEW).
VIEW = ("Seen from a high three-quarter overhead view, 1-pixel dark outline. One character, nothing else: no shadow, "
        "no ground, no text.")
# Each round: (nb-pixel's hint, the text). The 2x2 beetle's masters, drawn at 32x32, came out near its 60 px
# across, and the raptor's about 45 or 90 (raptor.py GRID).
ROUNDS = {"w32": ("32x32", f"{WALKER} {POSE} {STYLE} {VIEW}")}
# Masters mixels.py read on the wrong pixel, cut on the one read by eye instead (Claude's read).
PIXEL: dict[str, float] = {}
# The other units, standing facing south-east, for size: (label, unit, set, row key).
REFS = [("2x2 raptor", "raptor", "dinosaurs", "stand"), ("2x2 beetle", "beetle2", "beetles", "stand"),
        ("1x1 ostrich", "ostrich", "dinosaurs", "stand")]
GROUND = (146, 124, 88, 255)


def cut_one(s: str) -> None:
    """One master cut by mixels.py from its raw picture on its own pixel: work/robot2/<s>.png."""
    import mixels
    r = mixels.extract(next(RAW.glob(f"{s}.*")), pixel=PIXEL.get(s))
    r["sprite"].save(OUT / f"{s}.png")
    print(f"{s}: pixel {r['pixel']:.2f}, {r['sprite'].size[0]}x{r['sprite'].size[1]}", flush=True)


def draw(n: int, pre: str = "w32") -> None:
    """nb-pixel draws n masters in a round's text at its hint: work/robot2/<round>_<i>.png, its raw picture in
    raw/robot2, then each cut by cut_one."""
    env = {**os.environ, "PATH": f"{shim()}{os.pathsep}{os.environ['PATH']}"}
    RAW.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    grid, text = ROUNDS[pre]
    i = 0
    for _ in range(n):
        i += 1
        while (OUT / f"{pre}_{i}.png").exists():
            i += 1
        stem = f"{pre}_{i}"
        cmd = [sys.executable, str(NB_PIXEL), "generate", text, "--grid-hint", grid,
               "--pad", "0", "--keep-raw", str(RAW / f"{stem}.jpg"), "-o", str(OUT / f"{stem}.png"), "--json"]
        r = subprocess.run(cmd, env=env, capture_output=True, text=True)
        if r.returncode == 0:
            cut_one(stem)
        else:
            print(stem, r.returncode, (r.stdout or "")[-300:], (r.stderr or "")[-300:], flush=True)


def stems(pre: str) -> list[str]:
    return [p.stem for p in sorted(OUT.glob(f"{pre}_[0-9]*.png"), key=lambda p: int(p.stem.split("_")[1]))
            if p.stem.count("_") == 1]


def cut(pre: str = "") -> None:
    for p in ([pre] if pre else list(ROUNDS)):
        for s in stems(p):
            cut_one(s)


def ref(unit: str, set_: str, key: str) -> Image.Image:
    import beam_raptor as B
    s, m = B.sheet(unit, set_)
    im = Image.fromarray(B.cell(s, m, m[key]["row"] + B.FACINGS.index("SE"), 0))
    return im.crop(im.getbbox())


def circle(im: Image.Image) -> int:
    """The radius its circle would get from this one facing: a third of its width (sheets.py radius_of takes the
    eight facings' average)."""
    xs = np.nonzero(np.asarray(im)[..., 3].any(axis=0) > 0)[0]
    return round((xs[-1] - xs[0] + 1) / 3)


def sheet(*notes: str) -> Path:
    """Every master as drawn at x2 on the ground, with its size and the circle it would get, beside the 2x2 raptor,
    the 2x2 beetle and the 1x1 ostrich at x2 (with theirs). S=NOTE adds a note under a master."""
    S, per_row = 2, 5
    note = dict((a.split("=", 1) + [""])[:2] for a in notes)

    def crop(p: Path) -> Image.Image:
        im = Image.open(p).convert("RGBA")
        return im.crop(im.getbbox())
    cells = [(s, crop(OUT / f"{s}.png")) for pre in ROUNDS for s in stems(pre)]
    cells += [(name, ref(*r)) for name, *r in REFS]
    cw = max(im.width for _, im in cells) * S + 30
    ch = max(im.height for _, im in cells) * S + 64
    rows = -(-len(cells) // per_row)
    out = Image.new("RGBA", (max(per_row * cw + 20, 1100), 70 + rows * ch), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 8), "The robots' 2x2 trio, its walking form: each master as drawn, x2. Not resampled.",
           fill="white", font=font)
    d.text((10, 36), "r = the circle it would get from this facing (a third of its width). Last, for size: the 2x2 "
           "raptor, the 2x2 beetle and the 1x1 ostrich.", fill="white", font=font)
    for n, (s, im) in enumerate(cells):
        x, y = 10 + (n % per_row) * cw, 70 + (n // per_row) * ch
        d.rectangle((x, y, x + cw - 10, y + ch - 6), fill=GROUND)
        d.text((x + 6, y + 4), f"{s}: {im.width}x{im.height}, r {circle(im)}", fill="white", font=small_font)
        d.text((x + 6, y + 24), note.get(s, ""), fill=(255, 230, 0), font=small_font)
        out.alpha_composite(im.resize((im.width * S, im.height * S), Image.NEAREST),
                            (x + 10, y + ch - 14 - im.height * S))
    path = HERE / "previews" / "robot2_masters.png"
    out.save(path)
    print(path, out.size, [(s, im.size) for s, im in cells])
    return path


if __name__ == "__main__":
    cmd, args = (sys.argv[1], sys.argv[2:]) if len(sys.argv) > 1 else ("", [])
    if cmd == "draw":
        draw(int(args[0]), *args[1:])
    elif cmd == "cut":
        cut(*args)
    elif cmd == "sheet":
        sheet(*args)
    else:
        print(__doc__)
