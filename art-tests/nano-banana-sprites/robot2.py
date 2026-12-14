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
    python robot2.py turn [ATTEMPT]    # PixelLab's eight-way turn from Henry's pick (PICK), facing PICK_FACING
    python robot2.py sheet_turn [ATTEMPT]  # previews/robot2_turn[_ATTEMPT].png and .gif: the eight facings
    python robot2.py form_of KIND N    # Nano Banana draws N of a form (FORMS: wh wheeled, fl flying) from the
                                       # south-east standing picture, then cut
    python robot2.py sheet_forms [S=NOTE..]  # previews/robot2_forms.png: the walking form and every form drawn
    python robot2.py front_of N        # Nano Banana draws N front views from the pick (FRONT_OF), then cut
    python robot2.py fix SEED DIR..    # so_2's turn facing DIR, its tyres moved by /edit-image-pixen (FIX_TEXT)
    python robot2.py sheet_fix         # previews/robot2_fix.png: the facings as turned and every edit of them
    python robot2.py fix_small SEED DIR..  # the edit in use facing DIR, its forearm tyres made smaller (SMALL_TEXT)
    python robot2.py stance            # the eight standing pictures in use (FIX_USE, MIRROR); sheet_turn stance shows them
    python robot2.py sheet_souths      # previews/robot2_souths.png: the pick and its front views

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
# fg_3, fs_1 and fs_2 were read on a pixel of 4 (232 px across); their drawings sit on 10.1 like the rest.
PIXEL: dict[str, float] = {"fg_3": 10.1, "fs_1": 10.1, "fs_2": 10.1, "fls_1": 10.1, "fls_2": 10.1, "fls_3": 10.1}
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


# Henry, of the first round: "w32_3", drawn 62x68 and kept so. The turn is the raptor's (raptor.py turn): the pick
# as drawn on a square canvas, its feet 85% down, with a short text of the pick as drawn (Claude's text). 96 px
# leaves room round its 62x68 (Claude's choice; the raptor's 43 px turned on 64).
# It was turned first as facing south-east (Claude's read). Henry, of that turn: "they look good consistency-wise
# but they aren't facing the directions they say they're facing". Read again (Claude's read), the pick faces
# mostly toward the viewer: both arms and both legs show side by side, its visor near the middle of its head. And
# the turn's facings sat about 45 degrees round from their names: its "east" faces south-east, its "north-east"
# east, its "south" south-west, and its "north-west" repeats its north. That first turn is kept in
# rotate_w32_3; the pick is turned again as facing south (attempt "s").
# That turn sat as far round the other way (Claude's read): its "south-west" faces the viewer, its "north-east"
# shows its back, and its "north" repeats it. So the pick sits between the two, and PixelLab can't tell which way
# it faces. A plain front view first, then: Nano Banana given the pick as image 1 and asked for the same robot
# facing straight toward the viewer (FRONT_OF), as the sauropod's south was redrawn (sauropod.py front_of), and
# the straightest of those turned as facing south (attempt "so"; SOUTH).
PICK = "w32_3"
PICK_FACING = "south"
FRONT_OF = ("Crisp 16-bit pixel art game sprite on a flat magenta background: image 1 is a chunky yellow two-legged "
            "construction robot standing, seen from above. Draw the exact same robot, at the same size, with the same "
            "boxy cab body, blue chest stripe, small boxy head with its dark visor slit, arms, blocky hands, legs, black "
            "tyres on the outside of each lower leg and each forearm, dark steel-grey joints and pistons, colours, pixel "
            "size and 1-pixel dark outline as image 1, now turned to face straight toward the viewer: its chest, its "
            "blue stripe and its visor toward the viewer, the stripe level across its chest, the visor in the middle of "
            "its head, its two arms one on each side of its body, left and right, its two legs side by side, each "
            "tyre on the outer side of its limb. Symmetrical, facing exactly south, seen from a high three-quarter "
            "overhead view. One character, nothing else: no shadow, no ground, no text.")
# Of three drawn, so_1 and so_3 came out as the pick again, still turned; so_2 faces straight toward the viewer, a
# little taller and flatter than the pick (Claude's read). So so_2 (Claude's pick, shown to Henry with its turn).
SOUTH = "so_2"
CANVAS = 96
TURN_TEXT = ("A chunky industrial robot, a two-legged construction mech: a boxy cab of a body with flat construction-"
             "yellow panels and one broad blue stripe across its chest, a small boxy head with a dark visor slit and no "
             "face, two thick legs and two strong arms with blocky hands, a black tyre on the outside of each lower leg "
             "and each forearm, dark steel-grey joints and pistons. Pixel art, 1-pixel dark outline.")
TURNS = HERE / "raw" / "pixellab" / "robot2"


# Henry's pick of the wheeled forms, "wh_3", drawn 85x57: a low dragster, its nose toward the lower right, its big
# treaded rear wheels behind and its small front wheels at the nose under the robot's head (Claude's read: it faces
# south-east, its length running about 25 degrees below the level, near the 30 a south-east facing runs at a 35
# degree view). Turned as the walking form was, with a short text of it as drawn (Claude's text).
TURN_TEXTS = {"fls": None, "fl": ("A yellow robot flying as a quadcopter drone: a boxy yellow cab body with one broad blue stripe "
                     "across its chest and a small boxy head with a dark visor in the middle, its two arms stretched "
                     "out to the front corners and its two legs to the back corners in an X, a black tyre lying flat "
                     "at the end of each limb as a rotor, the two front tyres small and smooth, the two back tyres big "
                     "and treaded, each rotor ringed with glowing blue light. Pixel art, 1-pixel dark outline."),
              "wh": ("A small yellow drag-racing buggy that is a folded robot: a low, long boxy yellow body with one "
                     "broad blue stripe across it, the robot's small boxy head with a dark visor at the front of it, "
                     "two big black treaded tyres at the back and two much smaller smooth black wheels at the narrow "
                     "nose, dark steel-grey frame and pistons underneath. Pixel art, 1-pixel dark outline.")}


# Its turn (Claude's read): each facing faces its name, the nose toward it; south is straight at 0.98, north at 0.75.
# The west side in use is the east side mirrored, as standing (stance_wh, "whs").
STANCE_WH = TURNS / "stance_wh"


# Henry, of it: "Turn mostly worked, just north is probably not north enough." So north is drawn again by Nano Banana
# (NORTH_OF), given the turn's straight south as image 1 and its north as image 2 for its back, each at x10 on
# magenta, as the walking form's front view was (front_of); then cut by mixels.py, its colours snapped to the turn's
# (snap_wh), and put on the turn's canvas with its wheels where north's stand (place_wh).
NORTH_OF = ("Crisp 16-bit pixel art game sprite on a flat magenta background: image 1 is a small yellow drag-racing "
            "buggy seen from the front, from above; image 2 is the same buggy seen from behind, turned a little to one "
            "side. Draw the exact same buggy, at the same size, with the same colours, pixel size and 1-pixel dark "
            "outline, seen from straight behind, facing exactly away from the viewer: its back end toward the viewer, "
            "its two big treaded rear wheels at the bottom left and bottom right, the same size as each other, its "
            "narrow nose with the two small front wheels pointing straight up the picture, the blue stripe running "
            "straight up its middle. Symmetrical left to right, facing exactly north, seen from a high three-quarter "
            "overhead view. One vehicle, nothing else: no shadow, no ground, no text.")


def x10(src: Path, out: Path) -> Path:
    """A 96 px picture at x10 on magenta, for Nano Banana."""
    im = Image.open(src).convert("RGBA")
    bg = Image.new("RGBA", im.size, (255, 0, 255, 255))
    bg.alpha_composite(im)
    bg.convert("RGB").resize((im.width * 10, im.height * 10), Image.NEAREST).save(out)
    return out


def north_of(n: int) -> None:
    """Nano Banana draws n norths of the buggy (NORTH_OF): raw/robot2/whn_<i>.png, cut by cut_one."""
    import gen
    ins = [x10(TURNS / "rotate_wh_3" / "south.png", RAW / "wh_south_x10.png"),
           x10(TURNS / "rotate_wh_3" / "north.png", RAW / "wh_north_x10.png")]
    for _ in range(n):
        i = 1
        while list(RAW.glob(f"whn_{i}.*")):
            i += 1
        gen.generate(NORTH_OF, RAW / f"whn_{i}.png", inputs=ins, tag=f"robot2_whn_{i}")
        cut_one(f"whn_{i}")


# Of three (Claude's measure and read), whn_1, whn_2 and whn_3 face straight away at 1.00, 0.98 and 1.00, against the
# turn's north at 0.75; whn_3 runs long (74 px tall, against south's 56) and whn_2 wide. So whn_1 (Claude's pick, 64x67),
# its colours snapped to the turn's, on the turn's canvas, its wheels on the line and its middle where north's are.
NORTH_USE = "whn_1"
# Henry, of it: "wasn't whn_2 closer for the north car? it seems like the shape of the nose fits better there. in fact
# the one you picked halluciates a stripe on the nose." So whn_2.
NORTH_USE = "whn_2"


def place_wh() -> Path:
    """work/robot2/<NORTH_USE>_placed.png: the redrawn north snapped to the colours of the buggy's turn and placed on
    its 96 px canvas, its bottom and its middle where the turn's north has them."""
    import numpy as np
    pal = np.unique(np.concatenate([(lambda a: a[a[..., 3] > 128][:, :3])(
        np.asarray(Image.open(TURNS / "rotate_wh_3" / f"{d}.png").convert("RGBA")))
        for d in ("south", "south-east", "east", "north-east", "north")]), axis=0).astype(int)
    im = Image.open(OUT / f"{NORTH_USE}.png").convert("RGBA")
    im = im.crop(im.getbbox())
    a = np.asarray(im).copy()
    m = a[..., 3] > 128
    px = a[m][:, :3].astype(int)
    a[..., :3][m] = pal[((px[:, None, :] - pal[None, :, :]) ** 2).sum(-1).argmin(1)]
    a[..., 3] = np.where(m, 255, 0)
    old = Image.open(TURNS / "rotate_wh_3" / "north.png").convert("RGBA")
    x0, y0, x1, y1 = old.getbbox()
    canvas = Image.new("RGBA", old.size, (0, 0, 0, 0))
    canvas.paste(Image.fromarray(a), (round((x0 + x1) / 2 - im.width / 2), y1 - im.height))
    path = OUT / f"{NORTH_USE}_placed.png"
    canvas.save(path)
    print(path, "snapped to", len(pal), "colours")
    return path


def stance_wh() -> None:
    """The wheeled form's eight standing pictures in use: raw/pixellab/robot2/stance_wh/<facing>.png, the turn's east
    side and its mirror, north redrawn (place_wh)."""
    from side_masters import DIRS8
    STANCE_WH.mkdir(parents=True, exist_ok=True)
    for d in DIRS8:
        if d not in MIRROR:
            src = OUT / f"{NORTH_USE}_placed.png" if d == "north" else TURNS / "rotate_wh_3" / f"{d}.png"
            Image.open(src).convert("RGBA").save(STANCE_WH / f"{d}.png")
    for d, src in MIRROR.items():
        Image.open(STANCE_WH / f"{src}.png").transpose(Image.Transpose.FLIP_LEFT_RIGHT).save(STANCE_WH / f"{d}.png")
    print("saved", STANCE_WH)


def turn_src(attempt: str = "") -> tuple[str, str]:
    """The picture a turn starts from and the facing it's given: the first turn the pick as south-east, "s" the
    pick as south, "so" the front view SOUTH as south."""
    return {"": (PICK, "south-east"), "s": (PICK, "south"), "so": (SOUTH, "south"), "stance": (SOUTH, "south"),
            "wh": ("wh_3", "south-east"), "whs": ("wh_3", "south-east"), "fl": ("fs_1_team", "south-east"),
            "fls": (FL_SOUTH, "south"), "fly": (FL_SOUTH, "south")}[attempt]


def turn_dir(attempt: str = "") -> Path:
    if attempt == "stance":
        return STANCE
    if attempt == "wh":
        return TURNS / "rotate_wh_3"
    if attempt == "whs":
        return STANCE_WH
    if attempt == "fl":
        return TURNS / "rotate_fs_1_team"
    if attempt == "fls":
        return TURNS / f"rotate_{FL_SOUTH}"
    if attempt == "fly":
        return STANCE_FL
    return TURNS / (f"rotate_{SOUTH}" if attempt == "so" else f"rotate_{PICK}" + (f"_{attempt}" if attempt else ""))


def front_of(n: int) -> None:
    """Nano Banana draws n souths from the pick's raw picture (FRONT_OF): raw/robot2/so_<i>.png, cut by cut_one to
    work/robot2/so_<i>.png."""
    import gen
    OUT.mkdir(parents=True, exist_ok=True)
    for _ in range(n):
        i = 1
        while list(RAW.glob(f"so_{i}.*")):
            i += 1
        gen.generate(FRONT_OF, RAW / f"so_{i}.png", inputs=[next(RAW.glob(f"{PICK}.*"))], tag=f"robot2_so_{i}")
        cut_one(f"so_{i}")


def sheet_souths() -> Path:
    """previews/robot2_souths.png: the pick and every front view drawn from it, as drawn, x3 on the ground."""
    S = 3
    pics = [(PICK, OUT / f"{PICK}.png")] + [(p.stem, p) for p in sorted(OUT.glob("so_[0-9]*.png"))]
    pics = [(s, Image.open(p).convert("RGBA")) for s, p in pics]
    pics = [(s, im.crop(im.getbbox())) for s, im in pics]
    cw = max(im.width for _, im in pics) * S + 30
    ch = max(im.height for _, im in pics) * S + 50
    out = Image.new("RGBA", (cw * len(pics), 50 + ch), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font = ImageFont.truetype("arial.ttf", 18)
    d.text((10, 14), f"2x2 robot: Henry's pick {PICK}, then Nano Banana's front views of it, as drawn, x{S}.",
           fill="white", font=font)
    for k, (s, im) in enumerate(pics):
        x = k * cw
        d.rectangle((x + 4, 50, x + cw - 4, 50 + ch - 4), fill=GROUND)
        d.text((x + 10, 56), f"{s}  {im.width}x{im.height}", fill="white", font=font)
        out.alpha_composite(im.resize((im.width * S, im.height * S), Image.NEAREST),
                            (x + (cw - im.width * S) // 2, 50 + ch - 10 - im.height * S))
    path = HERE / "previews" / "robot2_souths.png"
    out.save(path)
    print(path, out.size)
    return path


def turn(attempt: str = "") -> None:
    """PixelLab's eight-way turn from the pick (work/robot2/PICK.png, as drawn), facing PICK_FACING:
    raw/pixellab/robot2/rotate_<PICK>[_<attempt>]/<facing>.png."""
    import pl
    from run_pl import to_img
    from side_masters import DIRS8
    out = turn_dir(attempt)
    src, facing = turn_src(attempt)
    im = Image.open(OUT / f"{src}.png").convert("RGBA")
    im = im.crop(im.getbbox())
    canvas = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    canvas.paste(im, ((CANVAS - im.width) // 2, max(0, round(0.85 * CANVAS) - im.height)))
    out.mkdir(parents=True, exist_ok=True)
    canvas.save(out / "first_frame.png")
    body = {"first_frame": pl.b64(out / "first_frame.png"), "first_frame_direction": facing,
            "description": TURN_TEXTS.get(attempt) or TURN_TEXTS["fl"] if attempt in ("fl", "fls") else
            TURN_TEXTS.get(attempt, TURN_TEXT), "no_background": True}
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag=f"robot2_turn_{src}{attempt}")
    j = pl.wait(r["background_job_id"])
    i0 = DIRS8.index(facing)
    for d, x in zip(DIRS8[i0:] + DIRS8[:i0], j["last_response"]["images"]):
        to_img(x).save(out / f"{d}.png")
    print("saved", out, "usage", r.get("usage"), j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def sheet_turn(attempt: str = "") -> None:
    """previews/robot2_turn[_<attempt>].png: the eight facings clockwise from south, as PixelLab labelled them, x3 on
    the ground, then the pick; south and north with how straight they face (beetle2.py's symmetry). And a GIF
    stepping clockwise through them."""
    from beetle2 import symmetry
    from side_masters import DIRS8
    S = 3
    pics = [(d, Image.open(turn_dir(attempt) / f"{d}.png").convert("RGBA")) for d in DIRS8]
    pics = [(d, im.crop(im.getbbox())) for d, im in pics]
    src, facing = turn_src(attempt)
    im = Image.open(OUT / f"{src}.png").convert("RGBA")
    pics.append((f"turned from {src}", im.crop(im.getbbox())))
    cw = max(p.width for _, p in pics) * S + 30
    ch = max(p.height for _, p in pics) * S + 50
    out = Image.new("RGBA", (cw * 3, 70 + ch * 3), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 18), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 8), (f"2x2 robot, walking: the standing pictures in use, x{S}: N and NE edited, the west mirrored."
                     if attempt == "stance" else
                     f"2x2 robot, wheeled: wh_3's turn in use, x{S}: north redrawn, the west side the east mirrored."
                     if attempt == "whs" else
                     f"2x2 robot, flying: the turn from {src} in use, x{S}, the west side the east mirrored."
                     if attempt == "fly" else
                     f"2x2 robot, {'wheeled' if attempt in ('wh', 'whs') else 'flying' if attempt in ('fl', 'fls', 'fly') else 'walking'}: PixelLab's turn from {src}, "
                     f"given as facing {facing}, x{S}."),
           fill="white", font=font)
    d.text((10, 34), "Straight: outline vs its own flip (2x2 beetle: 0.76 S, 0.66 N).", fill="white", font=font)
    for k, (name, p) in enumerate(pics):
        x, y = (k % 3) * cw, 70 + (k // 3) * ch
        d.rectangle((x + 4, y + 4, x + cw - 4, y + ch - 4), fill=GROUND)
        label = f"{name}  {p.width}x{p.height}"
        if name in ("south", "north"):
            label += f"  straight {symmetry(turn_dir(attempt) / f'{name}.png'):.2f}"
        d.text((x + 10, y + 8), label, fill="white", font=small_font)
        out.alpha_composite(p.resize((p.width * S, p.height * S), Image.NEAREST),
                            ((x + (cw - p.width * S) // 2), y + ch - 10 - p.height * S))
    name = f"robot2_turn_{attempt}" if attempt else "robot2_turn"
    out.save(HERE / "previews" / f"{name}.png")
    frames = []
    for dd in DIRS8:  # clockwise from south, each on its canvas as PixelLab returned it, x3
        p = Image.open(turn_dir(attempt) / f"{dd}.png").convert("RGBA")
        f = Image.new("RGBA", (p.width * 3, p.height * 3 + 28), GROUND)
        f.alpha_composite(p.resize((p.width * 3, p.height * 3), Image.NEAREST), (0, 28))
        ImageDraw.Draw(f).text((8, 6), f"2x2 robot: {dd}", fill="white", font=small_font)
        frames.append(f.convert("RGB"))
    frames[0].save(HERE / "previews" / f"{name}.gif", save_all=True, append_images=frames[1:], duration=500, loop=0)
    print(HERE / "previews" / f"{name}.png", out.size)


# Henry, of so_2's turn: "better, but the placement of the wheels on NE and N isn't consistent and the left arm of NW
# got kind of squashed in." Claude's read: facing south each forearm's tyre stands on the outer side of the forearm,
# seen edge-on, as each lower leg's does; facing north the forearm tyres turned to show their grey hubs to the
# viewer, and facing north-east the right forearm's sits between the arm and the body. So /edit-image-pixen, which
# keeps the picture and changes only what it's asked (it gave the 2x2 beetle's flier its legs, anim_beetle2.py),
# moves them, one generation a facing and seed. The west side is the east side mirrored, as for the beetles and the
# sauropod (MIRROR), so north-west becomes north-east flipped.
FIX_TEXT = {
    "north": ("seen from behind: move the black tyre on each forearm so it stands upright on the outer side of the "
              "forearm, seen edge-on as a narrow black tread with no grey hub showing, exactly like the tyres on the "
              "outer side of its lower legs; its hands hang empty below. Change nothing else."),
    "north-east": ("seen from behind and from its right side: move the black tyre that sits between its right arm and "
                   "its body, on the right of the picture, to the outer side of its right forearm, standing upright "
                   "with its grey hub facing out to the right, like the tyre on the outer side of its right lower leg. "
                   "Change nothing else."),
}
# Of the first two north-east edits, each moved that tyre and dropped others (seed 0 both forearms' tyres, seed 7 the
# left forearm's and the right leg's; Claude's read). So the second text (seeds 2x) names all four tyres to keep.
FIX_TEXT2 = ("It has exactly four black tyres and keeps all four: one on the outer side of each lower leg and one on the "
             "outer side of each forearm. Move only the tyre between its right arm and its body, on the right of the "
             "picture, onto the outer side of its right forearm, its grey hub facing out to the right. Keep the tyre "
             "on its left forearm, the tyre on its left lower leg and the tyre with the grey hub on its right lower "
             "leg exactly as they are. Change nothing else.")
FIXES = TURNS / "fix"
MIRROR = {"south-west": "south-east", "west": "east", "north-west": "north-east"}


def fix(d: str, seed: int = 0) -> None:
    """One facing of so_2's turn edited by FIX_TEXT (1 generation): raw/pixellab/robot2/fix/<d>_s<seed>.png. Facing
    north-east, seeds from 20 take FIX_TEXT2."""
    import pl
    from run_pl import to_img
    FIXES.mkdir(parents=True, exist_ok=True)
    text = FIX_TEXT2 if d == "north-east" and seed >= 20 else FIX_TEXT[d]
    body = {"image": pl.b64(turn_dir("so") / f"{d}.png"), "description": text, "no_background": True}
    if seed:
        body["seed"] = seed
    r = pl.post("/edit-image-pixen", body, estimate=1, tag=f"robot2_fix_{d}_s{seed}")
    j = pl.wait(r["background_job_id"])
    lr = j["last_response"]
    im = to_img((lr.get("images") or [lr.get("image")])[0])
    im.save(FIXES / f"{d}_s{seed}.png")
    print("fixed", d, seed, im.size, "usage", j.get("usage"), flush=True)


# The edits in use (Claude's picks, from previews/robot2_fix.png): facing north seed 0, both forearms' tyres on their
# outer sides at the height they stand facing south; facing north-east seed 21 of FIX_TEXT2, its right forearm's tyre
# on the outer side, hub out, as facing south-east, and the other three kept (seeds 22 and 23 dropped the left
# forearm's). South, south-east and east stay as turned; the west side is the east side mirrored.
FIX_USE = {"north": "north_s0", "north-east": "north-east_s21"}
STANCE = TURNS / "stance"
# Henry, of those: "They pass", then "well actually there is still one small inconsistency. on S/SE/E/W/SW the top
# wheels are small than the bottom wheels, but onn NE, N, NW, they're the same size". Facing south a forearm's tyre
# stands about 13 px tall against about 20 for a leg's (Claude's measure). So the edits in use facing north and
# north-east are edited again, their forearm tyres made about two-thirds the size of the leg tyres (SMALL_TEXT), and
# put in use in their place (SMALL_USE) once picked.
SMALL_TEXT = {
    "north": ("seen from behind: make the two black tyres on its forearms smaller, about two-thirds the size of the "
              "big tyres on its lower legs, each still standing upright on the outer side of its forearm, seen "
              "edge-on. Keep the two big tyres on its lower legs exactly as they are. Change nothing else."),
    "north-east": ("seen from behind and from its right side: make the two black tyres on its forearms smaller, "
                   "about two-thirds the size of the big tyres on its lower legs: the one on its left forearm, on the "
                   "left of the picture, and the one with the grey hub on the outer side of its right forearm. Keep "
                   "the two big tyres on its lower legs exactly as they are. Change nothing else."),
}
# Facing north seed 0 made both as small as facing south (Claude's pick). Facing north-east seed 0 made only the left
# forearm's smaller and seed 5 dropped both. So north-east seed 0 is edited once more for its right forearm's alone
# (SMALL_RIGHT, seeds 1x).
SMALL_RIGHT = ("seen from behind and from its right side: make the black tyre with the grey hub on the outer side of its "
               "right forearm, on the right of the picture at the height of its waist, much smaller: about two-thirds "
               "the size of the tyre on its right lower leg below it. Keep the other three tyres exactly as they are. "
               "Change nothing else.")
SMALL_USE: dict[str, str] = {"north": "north_small_s0"}
# Pixen left that tyre its size in seeds 11 and 12, and seed 13 added a panel on its back. So /edit-image-pro-flash, its
# stronger edit (about 6 generations a call), is asked the same (flash_right).


def flash_right(seed: int = 0) -> None:
    """North-east seed 0's right forearm tyre made smaller by /edit-image-pro-flash with SMALL_RIGHT:
    raw/pixellab/robot2/fix/north-east_flash_s<seed>.png."""
    import pl
    from run_pl import to_img
    before = pl.gens_used()
    body = {"image": pl.b64(FIXES / "north-east_small_s0.png"), "method": "text", "description": SMALL_RIGHT,
            "no_background": True, "seed": seed}
    r = pl.post("/edit-image-pro-flash", body, estimate=6, tag=f"robot2_flash_right_s{seed}")
    lr = pl.wait(r["background_job_id"])["last_response"]
    x = (lr.get("images") or [lr.get("image")])[0] if (lr.get("images") or lr.get("image")) else lr.get("image_url")
    im = to_img(x)
    im.save(FIXES / f"north-east_flash_s{seed}.png")
    print("flash", seed, im.size, f"cost ~{pl.gens_used() - before:.2f} generations", flush=True)


# Pro Flash's seed 0 made it about the size of the right forearm's tyre facing south-east, and kept the other three
# (Claude's read). In use facing north-east.
# Pro Flash also redrew its colours: 42, none of them the 23 of the picture it was given (Claude's count). So its
# pixels are snapped to the nearest colour of the turn's other standing pictures and that picture (snap, a script
# effect), so its colours are the turn's, as the shared palette and the colour regions expect.
SMALL_USE["north-east"] = "north-east_flash_s0_snap"


# Henry, of that: "on NE, I think the far tire is a little big and the near tire is a little small." The near one,
# on its right forearm, came out about 10 px across, the far one, on its left forearm, about 12 tall, against about
# 15 for a leg's (Claude's measure). So Pro Flash is asked again, from the snapped picture, for the far one a little
# smaller and the near one a little bigger, so the near one looks the bigger (SIZES_TEXT), then snapped as before.
SIZES_TEXT = ("seen from behind and from its right side: make the far black tyre on its left forearm, on the left of the "
              "picture, a little smaller, and make the near black tyre with the grey hub on its right forearm, on the "
              "right of the picture, a little bigger, so the near forearm tyre looks bigger than the far one, both "
              "still smaller than the two big tyres on its lower legs. Keep the leg tyres exactly as they are. Change "
              "nothing else.")


def flash_sizes(seed: int = 0) -> None:
    """The snapped north-east picture's forearm tyres resized by /edit-image-pro-flash with SIZES_TEXT, then snapped:
    raw/pixellab/robot2/fix/north-east_sizes_s<seed>[_snap].png."""
    import pl
    from run_pl import to_img
    before = pl.gens_used()
    body = {"image": pl.b64(FIXES / "north-east_flash_s0_snap.png"), "method": "text", "description": SIZES_TEXT,
            "no_background": True, "seed": seed}
    r = pl.post("/edit-image-pro-flash", body, estimate=6, tag=f"robot2_sizes_s{seed}")
    lr = pl.wait(r["background_job_id"])["last_response"]
    x = (lr.get("images") or [lr.get("image")])[0] if (lr.get("images") or lr.get("image")) else lr.get("image_url")
    to_img(x).save(FIXES / f"north-east_sizes_s{seed}.png")
    snap(f"north-east_sizes_s{seed}")
    print("sizes", seed, f"cost ~{pl.gens_used() - before:.2f} generations", flush=True)


# Seed 0: the far tyre about 8 px tall, the near one about 12 across (Claude's read and measure); seed 3 left the far
# one a few pixels. Seed 0, snapped, is in use facing north-east.
SMALL_USE["north-east"] = "north-east_sizes_s0_snap"

# Henry: "size passes. one last issue. the pictures don't agree as to whether the little wheel has texture (treads?)
# on it or not". Claude's read: facing south, south-east and east the forearm tyres are smooth dark grey in two flat
# shades, as the turn drew them; the edits facing north and north-east gave them the leg tyres' speckled tread. So
# those two are edited once more by pixen (SMOOTH_TEXT) to the smooth look, the turn's and most facings'.
SMOOTH_TEXT = {
    "north": ("seen from behind: make the two small tyres on its forearms smooth, plain dark grey rubber in two flat "
              "shades with no tread pattern and no speckles. Keep the tread pattern on the two big tyres on its lower "
              "legs exactly as it is, and keep every tyre's size and place. Change nothing else."),
    "north-east": ("seen from behind and from its right side: make the two small tyres on its forearms smooth, plain "
                   "dark grey rubber in two flat shades with no tread pattern and no speckles: the far one on its left "
                   "forearm, on the left of the picture, and the rim round the grey hub of the near one on its right "
                   "forearm. Keep the tread pattern on the two big tyres on its lower legs exactly as it is, and keep "
                   "every tyre's size and place. Change nothing else."),
}


# Facing north seed 0 smoothed both, in two flat shades as facing south (Claude's pick). Facing north-east both seeds
# also repainted its shoulders and a hub. So north-east's are smoothed by a script effect instead (flatten): facing
# south a forearm's tyre is drawn in three colours, a dark outline, a dark grey fill and a lighter grey band (TYRE);
# facing north-east its forearm tyres hold seven speckled greys. Inside each forearm tyre (TYRE_BOXES, Claude's read
# off a map of its dark pixels), each neutral grey becomes the fill or the band by how light it is, then each takes
# the shade most of its tyre neighbours have, twice, which clears the speckles. The outline and the near tyre's
# blue-grey hub are not neutral greys and stay.
# Pixen repaints every colour as Pro Flash does (Claude's count: each pixen edit holds 23 to 57 colours, none of the
# turn's 84). So the pictures in use facing north and north-east are snapped to the turn's colours last (snap).
TYRE = {"fill": (36, 39, 41), "band": (81, 81, 79)}
TYRE_BOXES = {"north-east": [(18, 39, 26, 50), (69, 45, 81, 58)]}


def flatten(d: str = "north-east") -> None:
    """The picture in use facing d with its forearm tyres' tread speckles flattened (TYRE, TYRE_BOXES):
    raw/pixellab/robot2/fix/<d>_flat.png."""
    import numpy as np
    a = np.asarray(Image.open(FIXES / f"{SMALL_USE[d]}.png").convert("RGBA")).copy()
    rgb = a[..., :3].astype(int)
    lum = rgb.mean(-1)
    grey = (a[..., 3] > 128) & (rgb.max(-1) - rgb.min(-1) <= 12) & (lum > 28) & (lum < 100)
    box = np.zeros(grey.shape, bool)
    for x0, y0, x1, y1 in TYRE_BOXES[d]:
        box[y0:y1, x0:x1] = True
    t = grey & box
    band = t & (lum >= 60)
    for _ in range(2):
        nb = np.zeros(band.shape, int)
        nt = np.zeros(band.shape, int)
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                nb += np.roll(np.roll(band, dy, 0), dx, 1)
                nt += np.roll(np.roll(t, dy, 0), dx, 1)
        band = t & (2 * nb > nt)
    a[..., :3][t & ~band] = TYRE["fill"]
    a[..., :3][band] = TYRE["band"]
    Image.fromarray(a).save(FIXES / f"{d}_flat.png")
    print("flattened", d, int(t.sum()), "tyre pixels,", int(band.sum()), "of them the band")


SMOOTH_USE = {"north": "north_smooth_s0_snap", "north-east": "north-east_flat_snap"}


def smooth(d: str, seed: int = 0) -> None:
    """The picture in use facing d with its forearm tyres made smooth by pixen (SMOOTH_TEXT, 1 generation):
    raw/pixellab/robot2/fix/<d>_smooth_s<seed>.png."""
    import pl
    from run_pl import to_img
    body = {"image": pl.b64(FIXES / f"{SMALL_USE[d]}.png"), "description": SMOOTH_TEXT[d], "no_background": True}
    if seed:
        body["seed"] = seed
    r = pl.post("/edit-image-pixen", body, estimate=1, tag=f"robot2_smooth_{d}_s{seed}")
    j = pl.wait(r["background_job_id"])
    lr = j["last_response"]
    im = to_img((lr.get("images") or [lr.get("image")])[0])
    im.save(FIXES / f"{d}_smooth_s{seed}.png")
    print("smooth", d, seed, im.size, "usage", j.get("usage"), flush=True)


def snap(stem: str = "north-east_flash_s0") -> None:
    """raw/pixellab/robot2/fix/<stem>_snap.png: an edited picture with each opaque pixel set to the nearest colour
    (RGB) of so_2's turn as PixelLab drew it, its five drawn facings (84 colours). (At first the palette also took
    two pixen edits, before it was seen that pixen repaints every colour too.)"""
    import numpy as np
    srcs = [turn_dir("so") / f"{d}.png" for d in ("south", "south-east", "east", "north-east", "north")]
    pal = np.unique(np.concatenate([(lambda a: a[a[..., 3] > 128][:, :3])(np.asarray(Image.open(s).convert("RGBA")))
                                    for s in srcs]), axis=0).astype(int)
    a = np.asarray(Image.open(FIXES / f"{stem}.png").convert("RGBA")).copy()
    m = a[..., 3] > 128
    px = a[m][:, :3].astype(int)
    near = pal[((px[:, None, :] - pal[None, :, :]) ** 2).sum(-1).argmin(1)]
    a[..., :3][m] = near
    a[..., 3] = np.where(m, 255, 0)
    Image.fromarray(a).save(FIXES / f"{stem}_snap.png")
    print("snapped to", len(pal), "colours; now", len(np.unique(near, axis=0)))


def fix_small(d: str, seed: int = 0) -> None:
    """The edit in use facing d (FIX_USE) with its forearm tyres made smaller by SMALL_TEXT (1 generation):
    raw/pixellab/robot2/fix/<d>_small_s<seed>.png."""
    import pl
    from run_pl import to_img
    src, text = ((FIXES / "north-east_small_s0.png", SMALL_RIGHT) if d == "north-east" and seed >= 10 else
                 (FIXES / f"{FIX_USE[d]}.png", SMALL_TEXT[d]))
    body = {"image": pl.b64(src), "description": text, "no_background": True}
    if seed:
        body["seed"] = seed
    r = pl.post("/edit-image-pixen", body, estimate=1, tag=f"robot2_small_{d}_s{seed}")
    j = pl.wait(r["background_job_id"])
    lr = j["last_response"]
    im = to_img((lr.get("images") or [lr.get("image")])[0])
    im.save(FIXES / f"{d}_small_s{seed}.png")
    print("smaller", d, seed, im.size, "usage", j.get("usage"), flush=True)


def stance() -> None:
    """The eight standing pictures in use: raw/pixellab/robot2/stance/<facing>.png."""
    from side_masters import DIRS8
    STANCE.mkdir(parents=True, exist_ok=True)
    for d in DIRS8:
        if d in MIRROR:
            continue
        use = {**FIX_USE, **SMALL_USE, **SMOOTH_USE}
        src = FIXES / f"{use[d]}.png" if d in use else turn_dir("so") / f"{d}.png"
        Image.open(src).convert("RGBA").save(STANCE / f"{d}.png")
    for d, src in MIRROR.items():
        Image.open(STANCE / f"{src}.png").transpose(Image.Transpose.FLIP_LEFT_RIGHT).save(STANCE / f"{d}.png")
    print("saved", STANCE)


def sheet_fix() -> Path:
    """previews/robot2_fix.png: facing south (for its tyres), then each fixed facing as turned and every edit of it,
    x4 on the ground."""
    S = 4
    rows = [[("south, as turned", turn_dir("so") / "south.png")]]
    for d in FIX_TEXT:
        rows.append([(f"{d}, as turned", turn_dir("so") / f"{d}.png")] +
                    [(p.stem, p) for p in sorted(FIXES.glob(f"{d}_s*.png"))])
    cw, ch = 96 * S // 1 + 10, 96 * S + 30
    out = Image.new("RGBA", (cw * max(len(r) for r in rows), ch * len(rows)), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font = ImageFont.truetype("arial.ttf", 16)
    for y, row in enumerate(rows):
        for x, (s, p) in enumerate(row):
            im = Image.open(p).convert("RGBA")
            d.rectangle((x * cw + 4, y * ch + 4, x * cw + cw - 4, y * ch + ch - 4), fill=GROUND)
            out.alpha_composite(im.resize((im.width * S, im.height * S), Image.NEAREST), (x * cw + 5, y * ch + 26))
            d.text((x * cw + 10, y * ch + 6), s, fill="white", font=font)
    path = HERE / "previews" / "robot2_fix.png"
    out.save(path)
    print(path, out.size)
    return path


# Henry, of fs_1 with its glow so set: "fs_1_team looks ok". It's turned as the other two forms were, from south-east
# (turn "fl"), with a short text of it as drawn (TURN_TEXTS, Claude's text).

# Its turn came out with south and north crooked (Claude's measure: 0.43 and 0.44 straight, against the walking form's
# 1.00 and 0.99). The walking form's facings came right once turned from a straight front view, so the flier gets one
# too: Nano Banana given fs_1_team as image 1 and asked for it facing straight toward the viewer (FL_FRONT, fls_<i>),
# the straightest turned as facing south (turn "fls"; FL_SOUTH).
FL_FRONT = ("Crisp 16-bit pixel art game sprite on a flat magenta background: image 1 is a yellow robot flying as a "
            "quadcopter toward the lower right, seen from above. Draw the exact same robot, at the same size, with the "
            "same body, limbs, tyres, glowing blue rotor rings, colours, pixel size and 1-pixel dark outline, now turned "
            "to face straight toward the viewer: its chest, its blue stripe and its visor toward the viewer, its two "
            "arms stretched out forward to the two small smooth front rotors at the lower left and lower right of the "
            "picture, its two legs stretched back to the two big treaded rear rotors at the upper left and upper right, "
            "all four tyres lying flat. Symmetrical left to right, facing exactly south, seen from a high three-quarter "
            "overhead view, hovering. One machine, nothing else: no shadow, no ground, no text.")
FL_SOUTH = "fls_1"
# All three came back as fs_1 again (Claude's count: 350 to 450 of its pixels changed). So a second text (flf) gives the
# walking form's straight south as image 1, to set the facing, and fs_1 as image 2 for the flying shape.
# Of three (Claude's measure and read), flf_1, flf_2 and flf_3 all face straight toward the viewer at 1.00, its legs
# up to the big treaded rotors behind, its arms down to the small smooth ones in front, their glow cyan again. flf_1
# (Claude's pick), its glow set to the team blue (glow_team), is turned as south.
FL_SOUTH = "flf_1_team"
FL_FRONT2 = ("Crisp 16-bit pixel art game sprite on a flat magenta background: image 1 is a yellow robot standing, facing "
             "straight toward the viewer; image 2 is the same robot in its flying form, seen from another side: its "
             "arms and legs stretched out in an X, a tyre lying flat at the end of each limb as a rotor ringed with "
             "glowing blue light. Draw the robot in its flying form from image 2, at the size of image 1, with the same "
             "colours, pixel size and 1-pixel dark outline, facing straight toward the viewer as in image 1: its "
             "chest, its blue stripe and its visor toward the viewer, its two arms stretched forward and out to the two "
             "small smooth front rotors at the lower left and lower right of the picture, its two legs stretched back "
             "and out to the two big treaded rear rotors at the upper left and upper right, all four tyres lying flat. "
             "Symmetrical left to right, facing exactly south, hovering. One machine, nothing else: no shadow, no "
             "ground, no text.")


# Its turn (Claude's measure and read): south 1.00 and north 0.98 straight; in each facing the small smooth rotors are
# at the front and the big treaded ones behind. The west side in use is the east side mirrored (stance_fl, "fly").
STANCE_FL = TURNS / "stance_fl"


def stance_fl() -> None:
    """The flying form's eight pictures in use: raw/pixellab/robot2/stance_fl/<facing>.png, the turn's east side and
    its mirror."""
    from side_masters import DIRS8
    STANCE_FL.mkdir(parents=True, exist_ok=True)
    for d in DIRS8:
        if d not in MIRROR:
            Image.open(turn_dir("fls") / f"{d}.png").convert("RGBA").save(STANCE_FL / f"{d}.png")
    for d, src in MIRROR.items():
        Image.open(STANCE_FL / f"{src}.png").transpose(Image.Transpose.FLIP_LEFT_RIGHT).save(STANCE_FL / f"{d}.png")
    print("saved", STANCE_FL)


def fl_front_of(n: int, pre: str = "fls") -> None:
    """Nano Banana draws n front views of the flier: FL_FRONT from fs_1 (fls_<i>), or FL_FRONT2 from the walking
    south and fs_1 (flf_<i>); raw/robot2/<pre>_<i>.png, cut by cut_one."""
    import gen
    src = next(RAW.glob("fs_1.*"))
    text, ins = ((FL_FRONT2, [x10(STANCE / "south.png", RAW / "walk_south_x10.png"), src]) if pre == "flf" else
                 (FL_FRONT, [src]))
    for _ in range(n):
        i = 1
        while list(RAW.glob(f"{pre}_{i}.*")):
            i += 1
        gen.generate(text, RAW / f"{pre}_{i}.png", inputs=ins, tag=f"robot2_{pre}_{i}")
        cut_one(f"{pre}_{i}")


# Henry, of the standing pictures: "They pass". Asked how its other two forms should look, of Claude's options: the
# wheeled form "folds into a buggy, but the front two wheel should stay small than the back ones, so it's kind of a
# drag racing buggy", and the flying form "Tyres become rotors" (its four tyres tilt flat and spin as ducted fans,
# like a quadcopter). So each form is drawn by Nano Banana from the passed south-east picture, given as image 1 at
# x10 on magenta (FORM_INPUT), so it's the same machine folded another way, in Claude's text (FORMS); then cut by
# mixels.py on its own pixel, shown as drawn for Henry's pick.
FORM_HEAD = ("Crisp 16-bit pixel art game sprite on a flat magenta background: image 1 is a chunky yellow two-legged "
             "construction robot standing toward the lower right, seen from above. Draw the exact same robot, at the "
             "same scale, with the same colours, pixel size and 1-pixel dark outline, transformed into ")
FORMS = {
    "wh": FORM_HEAD + ("its wheeled form: a small drag-racing buggy facing toward the lower right. Its legs fold back "
                       "under its body, so its two big treaded leg tyres become the rear wheels, big, at the back. Its "
                       "arms fold forward and down, so its two small smooth forearm tyres become the front wheels, much "
                       "smaller than the rear ones, set close in at the front like a dragster's. Its boxy yellow cab "
                       "body, with the blue stripe across it, lies low and long between the wheels, its head tucked "
                       "down into the cab, the dark steel-grey frame, joints and pistons showing underneath. No driver. "
                       "One vehicle, nothing else: no shadow, no ground, no text."),
    "fl": FORM_HEAD + ("its flying form: a quadcopter drone flying toward the lower right. Its four tyres swing out on "
                       "short dark steel-grey arms from the corners of its body and tilt flat, each tyre now lying "
                       "horizontal as a round ducted fan with a spinning rotor inside its rim: the two big treaded leg "
                       "tyres at the back corners, the two small smooth forearm tyres at the front corners. Its arms "
                       "and legs fold up tight against its boxy yellow cab body, which keeps the blue stripe across it "
                       "and its small head with the dark visor. Hovering in the air, nothing below it. One machine, "
                       "nothing else: no shadow, no ground, no text."),
}
FORM_INPUT = RAW / "stance_se_x10.png"


# Henry, of the first round: "wh_3 works. fl_4 the problems are: too much tread on the front right tire, the back left
# tire is in an unnatural spot, and its shoulders don't connect to anything, so I can see how it could transform
# naturally from standing into that shape", then, correcting it, "i can't* see how it could transform". So the flying form is drawn again with how it folds spelled out (Claude's
# text): its arms reach forward from its shoulders, each holding its small smooth forearm tyre flat as a front rotor,
# and its legs swing back from its hips, each holding its big leg tyre flat as a rear rotor, the four level at the
# corners of a square. Two ways: fl_4 itself edited, the standing picture as image 2 for its parts (fe), and drawn
# afresh from the standing picture (fr).
FOLD = ("Its two arms reach forward and out from its shoulders, each ending in its small smooth forearm tyre, which "
        "now lies flat as a front rotor: the two front rotors are small, smooth dark grey rubber with no tread. Its two "
        "legs swing back and out from its hips, each ending in its big treaded leg tyre, which now lies flat as a rear "
        "rotor. The four rotors sit level with each other at the four corners of a square round its body, the two big "
        "ones at the back corners and the two small ones at the front corners, each joined to the body by its arm or "
        "leg. Its boxy yellow cab body keeps the blue stripe across it and its small head with the dark visor. "
        "Hovering in the air, nothing below it. One machine, nothing else: no shadow, no ground, no text.")
FORMS["fr"] = FORM_HEAD + "its flying form: a quadcopter drone flying toward the lower right. " + FOLD
FORMS["fe"] = ("Crisp 16-bit pixel art game sprite on a flat magenta background: image 1 is a yellow robot flying as a "
               "quadcopter, its tyres lying flat as rotors; image 2 is the same robot standing. Redraw image 1, flying "
               "toward the lower right, with the same body, colours, pixel size and 1-pixel dark outline, put together "
               "so that it could fold from image 2. " + FOLD)
FORM_INPUTS = {"fe": [next(RAW.glob("fl_4.*"), RAW / "fl_4.png"), FORM_INPUT]}
# Of those (Claude's read): the fe edits kept fl_4's shoulders unjoined and bunched its legs below; fr_1 holds its
# tyres in its hands, tilted, not lying flat; fr_2 shows three tyres, a big one under its body; fr_3 lays four tyres
# flat on a frame of its legs while its arms hang free. So one more text (fx) asks for the drone's X outright: four
# level limbs straight out to the corners, a flat tyre at the end of each, nothing hanging below.
FOLD_X = ("Seen from above it makes a big X, like the four arms of a drone: its two arms stretch straight out from its "
          "shoulders to the two front corners, toward the lower right, and its two legs stretch straight out from its "
          "hips to the two back corners, toward the upper left, all four limbs level. At the end of each limb its tyre "
          "lies flat, horizontal like a dinner plate, as a spinning rotor: the small smooth forearm tyres at the ends "
          "of its arms, in front, and the big treaded leg tyres at the ends of its legs, behind. Nothing hangs below "
          "its body. Its boxy yellow cab body, with the blue stripe across it and its small head with the dark visor, "
          "sits in the middle of the X. Hovering in the air. One machine, nothing else: no shadow, no ground, no text.")
FORMS["fx"] = FORM_HEAD + "its flying form: a quadcopter drone flying toward the lower right. " + FOLD_X
# Henry, of those: "As for fx 1 it's just the consistency of the tires again. And maybe we should make the tires glow?
# Otherwise I can't quite picture how they're producing lift". Asked the glow's colour, of Claude's options: "Team
# colour" (a ring of the stripe's blue in each rotor's rim, so it changes with the player's team colour). So fx_1 is
# edited by Nano Banana with the standing picture as image 2 for its tyres (fg, Claude's text): the front rotors its
# small smooth forearm tyres, the back ones its big treaded leg tyres, all four flat and glowing the stripe's pure blue.
FORMS["fg"] = ("Crisp 16-bit pixel art game sprite on a flat magenta background: image 1 is a yellow robot flying as a "
               "quadcopter, its four limbs stretched out in an X with a tyre lying flat at the end of each; image 2 is "
               "the same robot standing, with its two small smooth tyres on its forearms and its two big treaded tyres "
               "on its lower legs. Redraw image 1 exactly, at the same size, with the same body, limbs, colours, pixel "
               "size and 1-pixel dark outline, flying toward the lower right, changing only its four tyres so they "
               "match image 2: the two front rotors, at the ends of its arms, are its small smooth tyres, smooth dark "
               "grey rubber with no tread, about two-thirds the size of the back ones; the two back rotors, at the "
               "ends of its legs, are its big treaded tyres, all four lying flat and level. Each rotor glows: a ring "
               "of bright saturated pure blue light, the same blue as the stripe across its chest, shining from inside "
               "its rim. No spin marks and no other glow colours. One machine, nothing else: no shadow, no ground, no "
               "text.")
FORM_INPUTS["fg"] = [next(RAW.glob("fx_1.*"), RAW / "fx_1.png"), FORM_INPUT]
# Of four (Claude's read): fg_1, fg_2 and fg_4 smooth the front rotors and tread the back ones, each ringed in a bright
# cyan-blue, lighter than the stripe; fg_3 came out on a finer grid (232x165). But in each the front rotor at the
# bottom of the picture, at the end of its right arm, stays as big as the back ones. So fg_1 is edited once more for
# that tyre alone (fs).
FORMS["fs"] = ("Crisp 16-bit pixel art game sprite on a flat magenta background: image 1 is a yellow robot flying as a "
               "quadcopter, four glowing tyres lying flat at the ends of its four limbs. Redraw image 1 exactly, at the "
               "same size, with the same body, limbs, colours, pixel size and 1-pixel dark outline, changing only the "
               "tyre at the bottom of the picture, held at the end of its right arm: make it smaller, the same size as "
               "the small tyre at the end of its other arm on the right of the picture, smooth with no tread, lying "
               "flat with the same glowing blue ring. Keep the other three tyres exactly as they are. One machine, "
               "nothing else: no shadow, no ground, no text.")
FORM_INPUTS["fs"] = [next(RAW.glob("fg_1.*"), RAW / "fg_1.png")]
# All three made that tyre smaller, fs_1 and fs_2 about the size of the other front one (Claude's read). Their glow is
# one cyan, (37, 231, 246), which the team mask doesn't take (check.team_mask: its green is too near its blue), so it
# wouldn't change with the player's team colour as Henry asked. So it's set to GLOW (glow_team, a script effect): the
# stripe's blue brightened, light enough to read as light and blue enough for the team mask.
GLOW = (72, 152, 255)


def glow_team(stem: str) -> None:
    """work/robot2/<stem>_team.png: a glowing flier with its cyan glow set to GLOW, so the team mask takes it."""
    import numpy as np
    from check import team_mask
    a = np.asarray(Image.open(OUT / f"{stem}.png").convert("RGBA")).copy()
    rgb = a[..., :3].astype(int)
    cyan = (a[..., 3] > 128) & (rgb[..., 1] > 180) & (rgb[..., 2] > 180) & (rgb[..., 0] < 120)
    a[..., :3][cyan] = GLOW
    Image.fromarray(a).save(OUT / f"{stem}_team.png")
    print(stem, int(cyan.sum()), "glow pixels; in the team mask now:", int((team_mask(a) & cyan).sum()))


def form_of(kind: str, n: int) -> None:
    """Nano Banana draws n of a form (FORMS) from the south-east standing picture: raw/robot2/<kind>_<i>.png, cut by
    cut_one to work/robot2/<kind>_<i>.png."""
    import gen
    RAW.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    if not FORM_INPUT.exists():
        im = Image.open(STANCE / "south-east.png").convert("RGBA")
        bg = Image.new("RGBA", im.size, (255, 0, 255, 255))
        bg.alpha_composite(im)
        bg.convert("RGB").resize((im.width * 10, im.height * 10), Image.NEAREST).save(FORM_INPUT)
    for _ in range(n):
        i = 1
        while list(RAW.glob(f"{kind}_{i}.*")):
            i += 1
        gen.generate(FORMS[kind], RAW / f"{kind}_{i}.png", inputs=FORM_INPUTS.get(kind, [FORM_INPUT]),
                     tag=f"robot2_{kind}_{i}")
        cut_one(f"{kind}_{i}")


def sheet_flier() -> Path:
    """previews/robot2_flier.png: the walking form standing south-east, fx_1, then its edits towards Henry's notes:
    fg_1 (its tyres matched to the standing picture's and glowing), fs (the front rotor at the bottom made smaller) and
    fs with the glow set to the team colour, as drawn, x3, each labelled."""
    S = 3
    walk = Image.open(STANCE / "south-east.png").convert("RGBA")
    cells = [("walking, south-east", "", walk.crop(walk.getbbox()))]
    notes = {"fx_1": "Henry: tyres not consistent; glow?", "fg_1": "tyres matched, cyan glow",
             "fs_1": "bottom front rotor smaller", "fs_1_team": "glow set to the team blue (Claude's pick)",
             "fs_2_team": "glow set to the team blue", "fs_3_team": "glow set to the team blue"}
    for s, n in notes.items():
        im = Image.open(OUT / f"{s}.png").convert("RGBA")
        cells.append((s, n, im.crop(im.getbbox())))
    cw = max(im.width for *_, im in cells) * S + 30
    ch = max(im.height for *_, im in cells) * S + 64
    per = 4
    rows = -(-len(cells) // per)
    out = Image.new("RGBA", (per * cw + 20, 50 + rows * ch), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 12), f"The 2x2 robot's flying form: fx_1 and its edits, as drawn, x{S}.", fill="white", font=font)
    for k, (s, n, im) in enumerate(cells):
        X, Y = 10 + (k % per) * cw, 50 + (k // per) * ch
        d.rectangle((X, Y, X + cw - 10, Y + ch - 6), fill=GROUND)
        d.text((X + 6, Y + 4), f"{s}: {im.width}x{im.height}", fill="white", font=small)
        d.text((X + 6, Y + 24), n, fill=(255, 230, 0), font=small)
        out.alpha_composite(im.resize((im.width * S, im.height * S), Image.NEAREST),
                            (X + (cw - 10 - im.width * S) // 2, Y + ch - 14 - im.height * S))
    path = HERE / "previews" / "robot2_flier.png"
    out.save(path)
    print(path, out.size)
    return path


def sheet_forms(*notes: str) -> Path:
    """previews/robot2_forms.png: the walking form standing south-east, then every wheeled and flying form drawn, as
    drawn, x2 on the ground, each with the circle it would get from this facing. S=NOTE adds a note."""
    S = 2
    note = dict((a.split("=", 1) + [""])[:2] for a in notes)
    walk = Image.open(STANCE / "south-east.png").convert("RGBA")
    rows = [[("walking, south-east", walk.crop(walk.getbbox()))]]
    for kind in FORMS:
        row = []
        for p in sorted(OUT.glob(f"{kind}_[0-9]*.png"), key=lambda q: int(q.stem.split("_")[1])):
            im = Image.open(p).convert("RGBA")
            row.append((p.stem, im.crop(im.getbbox())))
        rows.append(row)
    cells = [c for r in rows for c in r]
    cw = max(im.width for _, im in cells) * S + 30
    ch = max(im.height for _, im in cells) * S + 64
    per = max(len(r) for r in rows)
    out = Image.new("RGBA", (max(per * cw + 20, 900), 70 + len(rows) * ch), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 8), "The 2x2 robot's three forms: walking (passed), then Nano Banana's wheeled (wh) and flying (fl)",
           fill="white", font=font)
    d.text((10, 36), f"forms drawn from it, as drawn, x{S}. r = the circle it would get from this facing.", fill="white",
           font=font)
    for y, row in enumerate(rows):
        for x, (s, im) in enumerate(row):
            X, Y = 10 + x * cw, 70 + y * ch
            d.rectangle((X, Y, X + cw - 10, Y + ch - 6), fill=GROUND)
            d.text((X + 6, Y + 4), f"{s}: {im.width}x{im.height}, r {circle(im)}", fill="white", font=small)
            d.text((X + 6, Y + 24), note.get(s, ""), fill=(255, 230, 0), font=small)
            out.alpha_composite(im.resize((im.width * S, im.height * S), Image.NEAREST),
                                (X + 10, Y + ch - 14 - im.height * S))
    path = HERE / "previews" / "robot2_forms.png"
    out.save(path)
    print(path, out.size)
    return path


if __name__ == "__main__":
    cmd, args = (sys.argv[1], sys.argv[2:]) if len(sys.argv) > 1 else ("", [])
    if cmd == "draw":
        draw(int(args[0]), *args[1:])
    elif cmd == "cut":
        cut(*args)
    elif cmd == "sheet":
        sheet(*args)
    elif cmd == "turn":
        turn(*args)
    elif cmd == "sheet_turn":
        sheet_turn(*args)
    elif cmd == "fix":
        for dd in args[1:]:
            fix(dd, int(args[0]))
    elif cmd == "fix_small":
        for dd in args[1:]:
            fix_small(dd, int(args[0]))
    elif cmd == "flash_right":
        flash_right(int(args[0]) if args else 0)
    elif cmd == "smooth":
        for dd in args[1:]:
            smooth(dd, int(args[0]))
    elif cmd == "flatten":
        flatten(*args)
    elif cmd == "snap":
        snap(*args)
    elif cmd == "flash_sizes":
        flash_sizes(int(args[0]) if args else 0)
    elif cmd == "north_of":
        north_of(int(args[0]))
    elif cmd == "fl_front_of":
        fl_front_of(int(args[0]), *args[1:])
    elif cmd == "stance_fl":
        stance_fl()
    elif cmd == "place_wh":
        place_wh()
    elif cmd == "stance_wh":
        stance_wh()
    elif cmd == "stance":
        stance()
    elif cmd == "sheet_fix":
        sheet_fix()
    elif cmd == "form_of":
        form_of(args[0], int(args[1]))
    elif cmd == "glow_team":
        for s in args:
            glow_team(s)
    elif cmd == "sheet_flier":
        sheet_flier()
    elif cmd == "sheet_forms":
        sheet_forms(*args)
    elif cmd == "front_of":
        front_of(int(args[0]))
    elif cmd == "sheet_souths":
        sheet_souths()
    else:
        print(__doc__)
