#!/usr/bin/env python3
"""The 2x2 beetle: the beetle set's second unit, after the 3x3 Megabeast.

Henry, 2026-12-06: "then we should move on to the 2x2 beetle if the 3x3 beetle is done", and
then "i'll take a look at the basic 2x2 beetl rotations, then I'll let you try to manage the
animations yourself according to the learnings from the 3x3 work". Its look is Claude's picks,
put to Henry before drawing, for him to judge on the rotations:

- four-legged, with thick stubby legs like the Megabeast's (Henry on the Megabeast: "I do
  want the thick, stubby legs, not actual beetle legs");
- a ranged unit that spits crystal shards;
- the Megabeast's palette: flat bone-white plates, violet crystals, one pure blue stripe for
  the team band, so it recolours as well;
- more beetle than the Megabeast: a domed shell, a short horn and small mandibles, no tusks.

    python beetle2.py draw N [ROUND]   # nb-pixel draws N masters facing south-east (ROUND: domed, elytra)
    python beetle2.py small            # each master extracted again by nb-pixel, SMALL px across
    python beetle2.py sheet            # previews/beetle2_masters.png
    python beetle2.py turn [PICK]      # PixelLab's eight-way turn from a pick (default: Claude's)
    python beetle2.py sheet_turn       # previews/beetle2_turn.png and beetle2_turn_domed.png
    python beetle2.py turn_gif         # previews/beetle2_turn.gif: both turns, facing by facing
    python beetle2.py stance           # the standing pictures: five of the turn's, the west side mirrored
    python beetle2.py fly N WINGS [uni] # Nano Banana draws N flying masters from the pick (WINGS: amber, lilac);
                                        # uni: from the unicorn-horned pick
    python beetle2.py fly_extract      # nb-pixel extracts each, its shell the size of the ground beetle's
    python beetle2.py sheet_fly [uni]  # previews/beetle2_fly_masters.png (uni: beetle2_fly_masters_unicorn.png)
    python beetle2.py horn N           # Nano Banana redraws the pick with a unicorn's horn, N times
    python beetle2.py horn_extract     # nb-pixel extracts each at the pick's scale
    python beetle2.py sheet_horn       # previews/beetle2_unicorn_masters.png
    python beetle2.py turn PICK ATTEMPT ROUND  # another turn, to its own folder, with ROUNDS[ROUND]'s text
    python beetle2.py sheet_unicorn    # previews/beetle2_turn_unicorn.png: the unicorn-horned pick's turns
    python beetle2.py fly6 N KIND      # Nano Banana draws N flying masters (KIND: edit, new, mix, plain, lilac,
                                        # lady, ladytext, ladyb, ladybtext, room, roomtext)
    python beetle2.py fly6_extract     # nb-pixel extracts each, its shell the size of the ground beetle's
    python beetle2.py sheet_fly6 [plain|lady|room]  # previews/beetle2_fly6_masters.png, or SHEETS' sheet
    python beetle2.py sheet_turn_tries PICK a,b,c  # previews/beetle2_turn_<round>_tries.png: a row per attempt
    python beetle2.py stance_fly6 [b]  # the flying stance: turn b's five facings, the west side mirrored
    python beetle2.py redraw_fly6 [south,north] [TAG] [ROUND]  # PixelLab draws only those facings again
    python beetle2.py use_fly6 east,north-east TAG  # a redraw's facings into the flying stance, west re-mirrored
    python beetle2.py sheet_fly6_sn [_v1,_r1,_r2] [DIRS]  # previews/beetle2_fly6_south_north.png, or DIRS'
    python beetle2.py use_fly6_sn [_r1]  # that redraw's south and north into the flying stance
    python beetle2.py sheet_stance_fly6  # previews/beetle2_fly6_stance.png: the eight facings

Henry, on the pick: "yeah a beetle with wings beneath its shell like a ladybug would be perfect
because we need creatures that can transform into flying versions of themselves. that will
cover the 2x2 flying beetle we need then too." So the beetle is also the set's 2x2 flier: its
wing cases lift and its wings unfold from beneath them.

The route is design/rigging.md's: a master drawn with Henry's nb-pixel, facing south-east,
then PixelLab's eight-way turn. nb-pixel goes through side_masters.py's shim, which counts
each call against this test's Nano Banana budget (gen.py).
"""
from __future__ import annotations

import importlib.util
import os
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

import pl
from run_pl import to_img
from side_masters import DIRS8, NB_PIXEL, draw_sheet, shim

HERE = Path(__file__).resolve().parent
RAW = HERE / "raw" / "beetle2"
OUT = HERE / "work" / "beetle2"
MEGABEAST = HERE / "raw" / "pixellab" / "megabeast_se" / "stance" / "south-east.png"
GROUND = (150, 125, 90, 255)

LEGS = ("It has exactly four legs, two on each side: a front pair and a hind pair. The legs are thick, short and stubby "
        "like a tortoise's or an elephant's, each a heavy armoured pillar with a clear knee and a broad flat foot; not "
        "thin insect legs. It has no tail: the shell ends at the back in rounded plates, and nothing sticks out behind "
        "it. Team-colour part: a stripe along its back plates, saturated pure blue; no other blue anywhere.")
ROUNDS = {
    # side_masters.py's STUBBY text, which gave the Megabeast's pick, with four legs, a horn and
    # mandibles in place of the tusks, and a short row of crystals in place of the crest.
    # Claude's read of what came back: rhino-tortoises more than beetles.
    "domed": ("a stocky armoured beast, low and compact: a high domed shell of thick overlapping bone-white plates, "
              "segmented like a giant beetle's back, with a short row of glowing violet crystal spikes along the top of "
              "the shell, and a small armoured head with one short thick horn and a pair of small curved mandibles. "
              + LEGS),
    # So the second round asks for what makes a beetle's back a beetle's: two wing cases meeting
    # in a seam, behind a shield plate over the neck, and a horn that curves up.
    "elytra": ("a stocky armoured beetle-like beast, low and compact: its back is two smooth domed bone-white wing cases "
               "that meet in a straight seam down the middle, like a giant beetle's, behind a broad bone-white shield "
               "plate over its neck. A short row of glowing violet crystal spikes stands along the seam. A small "
               "armoured head with one short thick horn curving upward like a rhinoceros beetle's, and a pair of small "
               "curved mandibles. " + LEGS),
}
# The pick's text with Henry's unicorn horn, for its turn (below).
ROUNDS["unicorn"] = ROUNDS["elytra"].replace(
    "one short thick horn curving upward like a rhinoceros beetle's",
    "one long straight spiky horn like a unicorn's, bone-white with a spiral groove, pointing forward from its nose")
# Its first turn drew the horn as a fork facing east and north-east and as two antennae facing
# north (Claude's read), so the next turns name one horn and no antennae.
ROUNDS["unicorn_one"] = ROUNDS["elytra"].replace(
    "one short thick horn curving upward like a rhinoceros beetle's",
    "a single long straight pointed horn on its nose, like a unicorn's horn, bone-white with a spiral groove; it "
    "has no antennae and no other horns")
# The flying form, for its turn: the unicorn_one text with its wing cases raised, Henry's lilac
# wings spread and its legs tucked up.
ROUNDS["fly"] = (
    "a stocky armoured beetle-like beast in flight: its two smooth domed bone-white wing cases are raised and held "
    "up and out to the sides like a ladybug's in flight, and a pair of large pale lilac wings with darker violet "
    "veins is spread wide from beneath them. A broad bone-white shield plate over its neck. A short row of glowing "
    "violet crystal spikes along the wing cases. A small armoured head with a single long straight pointed horn on "
    "its nose, like a unicorn's horn, bone-white; it has no antennae and no other horns. Its six thick stubby legs "
    "are tucked up under its body, and it hovers in the air with nothing under it. Team-colour part: a stripe along "
    "its wing cases, saturated pure blue; no other blue anywhere.")
STEMS = {"domed": "master", "elytra": "elytra"}
POSE = ("Standing still, facing toward the lower right, so its head, its near side and both near legs are seen, and "
        "the two far legs show on the other side of its body; four feet touch the ground, the front and hind legs "
        "standing well apart.")
VIEW = "Seen from a high three-quarter overhead view, 1-pixel dark outline"
# The Megabeast's masters came out 82 to 96 px across at a 48x48 hint, and these at 32x32
# came out the same size or too coarse: nb-pixel picks its own grid.
GRID = "32x32"
# The Megabeast is about 90 px across in the game, on three 32 px tiles; two tiles make this 60.
SMALL = 60


def draw(n: int, rnd: str = "domed") -> None:
    """nb-pixel draws n masters: work/beetle2/<stem>_<i>.png, its raw picture in raw/beetle2."""
    env = {**os.environ, "PATH": f"{shim()}{os.pathsep}{os.environ['PATH']}"}
    RAW.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    i = 0
    for _ in range(n):
        i += 1
        while (OUT / f"{STEMS[rnd]}_{i}.png").exists():
            i += 1
        stem = f"{STEMS[rnd]}_{i}"
        cmd = [sys.executable, str(NB_PIXEL), "generate", f"{ROUNDS[rnd]} {POSE} {VIEW}", "--grid-hint", GRID,
               "--pad", "0", "--keep-raw", str(RAW / f"{stem}.jpg"), "-o", str(OUT / f"{stem}.png"), "--json"]
        r = subprocess.run(cmd, env=env, capture_output=True, text=True)
        print(stem, r.returncode, (r.stdout or "")[-300:], (r.stderr or "")[-300:])


def masters() -> list[Path]:
    """Every master, round by round, in the order drawn."""
    return [p for s in STEMS.values() for p in sorted(OUT.glob(f"{s}_[0-9]*.png"), key=lambda p: int(p.stem.split("_")[1]))
            if not p.stem.endswith("_small")]


def small() -> None:
    """Each master extracted again by nb-pixel from its raw picture at the grid that makes it
    SMALL px across: work/beetle2/<stem>_small.png. This is nb-pixel's own extract with the grid
    given (as outcrop.py's regrid): it still fits the grid lines and samples each cell."""
    spec = importlib.util.spec_from_file_location("nb_pixel", NB_PIXEL)
    nb = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(nb)
    found = nb.detect_native_period
    for p in masters():
        raw, out = RAW / f"{p.stem}.jpg", OUT / f"{p.stem}_small.png"
        period = 1024 / Image.open(p).width
        for _ in range(4):
            nb.detect_native_period = lambda *a, q=period: (q, q, 1.0)
            try:
                nb.extract_file(raw, out, mode="sprite", pad=0)
            finally:
                nb.detect_native_period = found
            im = Image.open(out)
            w = im.crop(im.getbbox()).width
            if w == SMALL:
                break
            period *= w / SMALL
        print(out.name, f"grid {period:.2f}", Image.open(out).size)


def sheet(scale: int = 3) -> Path:
    """Every master at 3x, numbered, then at 1x on two tiles of ground beside the Megabeast,
    extracted again SMALL px across (`small`), the size it would be in the game."""
    ps = masters()
    ims = [Image.open(p).convert("RGBA") for p in ps]
    ims = [im.crop(im.getbbox()) for im in ims]
    smalls = []
    for p in ps:
        q = OUT / f"{p.stem}_small.png"
        im = Image.open(q if q.exists() else p).convert("RGBA")
        smalls.append(im.crop(im.getbbox()))
    mega = Image.open(MEGABEAST).convert("RGBA")
    mega = mega.crop(mega.getbbox())
    font = ImageFont.truetype("arial.ttf", 20)
    cols = 4
    cw = max(max(im.width for im in ims) * scale, 16 + 64 + 10 + mega.width + 10) + 24
    ch = max(im.height for im in ims) * scale + 40
    low = max(mega.height, 64) + 16
    rows = -(-len(ims) // cols)
    top = 64
    W, H = cols * cw, top + rows * (ch + low + 24)
    out = Image.new("RGBA", (W, H), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    d.text((10, 8), "The 2x2 beetle: nb-pixel masters facing south-east, as drawn, at 3x. 1-6: a domed shell of plates; "
           "7 on: a beetle's wing cases.", fill="white", font=font)
    d.text((10, 34), f"Below each: extracted again {SMALL} px across, at 1x on two 32 px tiles beside the Megabeast. "
           "Not resampled.", fill="white", font=font)
    for k, (im, sm) in enumerate(zip(ims, smalls)):
        x, y = (k % cols) * cw, top + (k // cols) * (ch + low + 24)
        d.text((x + 10, y + 4), f"{k + 1}   ({im.width}x{im.height} px, {sm.width}x{sm.height} below)", fill="yellow",
               font=font)
        big = im.resize((im.width * scale, im.height * scale), Image.NEAREST)
        out.alpha_composite(big, (x + (cw - big.width) // 2, y + ch - big.height))
        gy = y + ch + 10
        out.paste(GROUND, (x + 10, gy, x + cw - 10, gy + low))
        foot = gy + low - 6
        d.rectangle([x + 16, foot - 64, x + 16 + 63, foot - 1], outline=(120, 100, 70))
        d.line([x + 48, foot - 64, x + 48, foot - 1], fill=(120, 100, 70))
        d.line([x + 16, foot - 32, x + 79, foot - 32], fill=(120, 100, 70))
        out.alpha_composite(sm, (x + 48 - sm.width // 2, foot - sm.height))
        out.alpha_composite(mega, (x + 90, foot - mega.height))
    path = HERE / "previews" / "beetle2_masters.png"
    out.save(path)
    print(path, out.size)
    return path


# Claude's pick of the ten: 7, the first with a beetle's wing cases. At 60 px it still reads as a
# beetle (smooth wing cases, a rhinoceros beetle's horn) and not as a small Megabeast, as the
# domed ones do; its stubby legs stand apart, and it has one blue stripe. Turned from its 60 px
# extract, the size it would be in the game, as the Megabeast was turned at its own size.
# Claude's count, after: it has six legs, three a side, as the turn drew it, though its text
# asked for four. So 2, the clearest four-legged one, was turned too, for Henry to compare.
PICK = "elytra_1_small"
TURNS = {"elytra_1_small": ("rotate", "elytra", "nb-pixel 7: wing cases, six legs"),
         "master_2_small": ("rotate_domed", "domed", "nb-pixel 2: a domed shell, four legs"),
         # Claude's pick of the four unicorn-horned redraws: 2, whose horn points most forward,
         # the way it will shoot, with a clean outline (3's legs came out edged in purple).
         "unicorn_2": ("rotate_unicorn", "unicorn", "the pick with a unicorn's horn (redraw 2)"),
         # Henry's pick of the flying masters: "Lilac (3)", which is uni_lilac_1.
         "fly/uni_lilac_1": ("rotate_fly", "fly", "the flying form, lilac wings (3)")}
CANVAS = 80  # the pick is 60 px across facing south-east; facing east it may be longer
# The flying form turns on a bigger canvas, its wings spread, centred since it has no feet.
TURN_CANVAS = {"fly/uni_lilac_1": 112}
# Henry's pick of the flying masters drawn with room around them: "roomtext 2 is my pick". Its
# wings span 99 px facing south-east, so it turns on a 128 px canvas, with its own text: the wing
# cases full size, lifted and apart, a blue stripe on each, the wings each as long as its body,
# and its six legs hanging (not tucked, as the first flying form's were).
TURNS["fly/six_roomtext_2"] = ("rotate_fly6", "fly6", "the flying form drawn with room (roomtext 2)")
TURN_CANVAS["fly/six_roomtext_2"] = 128
ROUNDS["fly6"] = (
    "a stocky armoured beetle-like beast in flight, held like a ladybug: its two smooth domed bone-white wing cases "
    "keep their full size, lifted high, tilted up and forward and held apart, so its dark ridged body shows between "
    "them; from under them a pair of huge broad pale lilac wings with darker violet veins is spread wide, each about "
    "as long as its whole body. A broad bone-white shield plate over its neck. A row of glowing violet crystal spikes "
    "along the inner edge of each wing case. A small armoured head with a single long straight pointed horn on its "
    "nose, like a unicorn's horn, bone-white; it has no antennae and no other horns. Six thick stubby bone-white legs "
    "hang down loose under its body, three on each side, and it hovers in the air with nothing under it. Team-colour "
    "part: a stripe along the inner edge of each of its two wing cases, saturated pure blue; no other blue anywhere.")


def turn_dir(pick: str, attempt: str = "") -> Path:
    return HERE / "raw" / "pixellab" / "beetle2" / (TURNS[pick][0] + (f"_{attempt}" if attempt else ""))


def turn(pick: str = PICK, attempt: str = "", rnd: str | None = None) -> None:
    """PixelLab's eight-way turn from a pick, facing south-east, on a CANVAS px square with its
    feet 85% down (side_masters.py's turn). Its body text goes with it, without the pose. A
    named attempt goes to its own folder, with the text of round rnd if given."""
    TURN = turn_dir(pick, attempt)
    im = Image.open(OUT / f"{pick}.png").convert("RGBA")
    im = im.crop(im.getbbox())
    C = TURN_CANVAS.get(pick, CANVAS)
    canvas = Image.new("RGBA", (C, C), (0, 0, 0, 0))
    canvas.paste(im, ((C - im.width) // 2, (C - im.height) // 2 if pick in TURN_CANVAS else round(0.85 * C) - im.height))
    TURN.mkdir(parents=True, exist_ok=True)
    canvas.save(TURN / "first_frame.png")
    body = {"first_frame": pl.b64(TURN / "first_frame.png"), "first_frame_direction": "south-east",
            "description": ROUNDS[rnd or TURNS[pick][1]], "no_background": True}
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag=f"beetle2_turn_{pick}{attempt}")
    j = pl.wait(r["background_job_id"])
    i0 = DIRS8.index("south-east")
    for d, x in zip(DIRS8[i0:] + DIRS8[:i0], j["last_response"]["images"]):
        to_img(x).save(TURN / f"{d}.png")
    print("saved", TURN, "usage", r.get("usage"), j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def sheet_turn() -> None:
    """For each turned pick: the eight facings clockwise from south, at their own size, x3,
    then the pick."""
    for pick, (sub, rnd, what) in TURNS.items():
        if not (turn_dir(pick) / "south.png").exists() or pick == IN_USE:
            continue
        pics = [(d, Image.open(turn_dir(pick) / f"{d}.png").convert("RGBA")) for d in DIRS8]
        pics = [(d, im.crop(im.getbbox())) for d, im in pics]
        im = Image.open(OUT / f"{pick}.png").convert("RGBA")
        pics.append(("the pick", im.crop(im.getbbox())))
        lines = [f"2x2 beetle: PixelLab's turn from {what}.",
                 "Labelled as PixelLab returned them; x3, not resampled. Last: the pick."]
        draw_sheet(pics, lines, HERE / "previews" / ("beetle2_turn.png" if pick == "elytra_1_small" else f"beetle2_turn_{rnd}.png"))



def sheet_turn_tries(pick: str, attempts: list[str], scale: int = 3) -> Path:
    """One row per turn attempt of a pick: the five facings drawn (KEEP), x3, then the pick."""
    pick_im = Image.open(OUT / f"{pick}.png").convert("RGBA")
    rows = [[(d, Image.open(turn_dir(pick, a) / f"{d}.png").convert("RGBA")) for d in KEEP] for a in attempts]
    rows = [[(d, im.crop(im.getbbox())) for d, im in row] for row in rows]
    cw = max(im.width for row in rows for _, im in row) * scale + 20
    ch = max(im.height for row in rows for _, im in row) * scale + 34
    font = ImageFont.truetype("arial.ttf", 20)
    lines = [f"2x2 beetle: PixelLab's turns of {TURNS[pick][2]}, one row per try, x3, not",
             "resampled: " + "; ".join(f"{a or 'a'}: text {TURNS[pick][1] if not a else 'fly6b'}" for a in attempts)
             + ". The west side is mirrored from these. Right: the pick."]
    top = 26 * len(lines) + 16
    out = Image.new("RGBA", (cw * (len(KEEP) + 1), top + ch * len(rows)), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    for i, line in enumerate(lines):
        d.text((10, 8 + 26 * i), line, fill="white", font=font)
    for r, (a, row) in enumerate(zip(attempts, rows)):
        for c, (name, im) in enumerate(row + [("the pick", pick_im.crop(pick_im.getbbox()))]):
            x, y = c * cw, top + r * ch
            d.text((x + 8, y + 4), f"{a or 'a'}: {name}" if c < len(KEEP) else name, fill="yellow", font=font)
            big = im.resize((im.width * scale, im.height * scale), Image.NEAREST)
            out.alpha_composite(big, (x + (cw - big.width) // 2, y + ch - big.height - 4))
    path = HERE / "previews" / f"beetle2_turn_{TURNS[pick][1]}_tries.png"
    out.save(path)
    print(path, out.size)
    return path


# Henry, on roomtext 2's three turns: "b is close, the only problem is that north and south don't
# appear to actually be facing north and south". So the flying stance takes turn b's south-east,
# east and north-east, mirrors the west side from them, and PixelLab draws only south and north
# again, given the other six as finished facings (rigging.md: keep the good facings and redraw a
# bad one alone). Turn b's own south and north are kept as {d}_v1.png.
FLY6_STANCE = HERE / "raw" / "pixellab" / "beetle2" / "stance_fly6"
FLY6_PICK = "fly/six_roomtext_2"


def stance_fly6(attempt: str = "b") -> None:
    FLY6_STANCE.mkdir(parents=True, exist_ok=True)
    for d in KEEP:
        Image.open(turn_dir(FLY6_PICK, attempt) / f"{d}.png").convert("RGBA").save(FLY6_STANCE / f"{d}.png")
    for d, src in MIRROR.items():
        Image.open(FLY6_STANCE / f"{src}.png").transpose(Image.Transpose.FLIP_LEFT_RIGHT).save(FLY6_STANCE / f"{d}.png")
    print("saved", FLY6_STANCE)


def redraw_fly6(dirs: tuple[str, ...] = ("south", "north"), rnd: str = "fly6b", tag: str = "") -> None:
    """PixelLab draws only `dirs` again, from south-east, the other facings sent as finished."""
    for d in dirs:
        old = FLY6_STANCE / f"{d}_v1.png"
        if not old.exists():
            Image.open(FLY6_STANCE / f"{d}.png").save(old)
    first = "south-east"
    others = [o for o in DIRS8 if o not in dirs and o != first]
    body = {"first_frame": pl.b64(FLY6_STANCE / f"{first}.png"), "first_frame_direction": first,
            "direction_images": {o: pl.b64(FLY6_STANCE / f"{o}.png") for o in others}, "view": "high top-down",
            "description": ROUNDS[rnd], "no_background": True}
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag=f"beetle2_fly6_redraw_{'_'.join(dirs)}{tag}")
    j = pl.wait(r["background_job_id"])
    i0 = DIRS8.index(first)
    for o, x in zip(DIRS8[i0:] + DIRS8[:i0], j["last_response"]["images"]):
        if o in dirs:
            to_img(x).save(FLY6_STANCE / f"{o}{tag}.png")
        else:  # what came back for the others should be ours, unchanged
            back, ours = to_img(x), Image.open(FLY6_STANCE / f"{o}.png").convert("RGBA")
            same = back.size == ours.size and list(back.getdata()) == list(ours.getdata())
            print(o, "returned unchanged" if same else "came back changed")
    print("saved", FLY6_STANCE, "usage", r.get("usage"), j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def symmetry(p: Path) -> float:
    """Claude's measure of facing straight: how well a picture's outline matches its own
    left-right flip (intersection over union, at the best axis). The ground beetle's south
    scores 0.76 and its north 0.66."""
    import numpy as np
    a = np.asarray(Image.open(p).convert("RGBA"))[..., 3] > 0
    ys, xs = np.nonzero(a)
    a = a[ys.min():ys.max() + 1, xs.min():xs.max() + 1]
    pad = np.zeros((a.shape[0], a.shape[1] + 30), bool)
    pad[:, 15:15 + a.shape[1]] = a
    return max(((pad & np.roll(pad[:, ::-1], k, axis=1)).sum() / (pad | np.roll(pad[:, ::-1], k, axis=1)).sum())
               for k in range(-12, 13))


def sheet_fly6_sn(tags: tuple[str, ...] = ("_v1", "_r1", "_r2"), scale: int = 3,
                  dirs: tuple[str, ...] = ("south", "north")) -> Path:
    """South and north of the flying stance: turn b's (v1), then each redraw, x3, with each one's
    symmetry; south-east last for reference. Or other facings (dirs), without the symmetry."""
    rows = [[(f"{d}{t}", FLY6_STANCE / f"{d}{t}.png") for t in tags] + [("south-east", FLY6_STANCE / "south-east.png")]
            for d in dirs]
    ims = [[(n, p, (lambda im: im.crop(im.getbbox()))(Image.open(p).convert("RGBA"))) for n, p in row] for row in rows]
    cw = max(im.width for row in ims for *_, im in row) * scale + 24
    ch = max(im.height for row in ims for *_, im in row) * scale + 40
    font = ImageFont.truetype("arial.ttf", 20)
    sn = dirs == ("south", "north")
    lines = (["2x2 beetle flying: south and north drawn again by PixelLab, given turn b's other six facings",
              "(v1: turn b's own). Symmetry: Claude's measure of facing straight, the outline against its own",
              "flip (ground beetle: south 0.76, north 0.66). x3, not resampled; south-east for reference."] if sn else
             ["2x2 beetle flying: east and north-east drawn again by PixelLab for a straight horn, given south,",
              "south-east, north and south-west (v1: turn b's own, the horn hooked). x3, not resampled; south-east",
              "for reference."])
    top = 26 * len(lines) + 16
    out = Image.new("RGBA", (cw * len(ims[0]), top + ch * len(ims)), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    for i, line in enumerate(lines):
        d.text((10, 8 + 26 * i), line, fill="white", font=font)
    for r, row in enumerate(ims):
        for c, (n, p, im) in enumerate(row):
            x, y = c * cw, top + r * ch
            label = n.replace("_", " ") + ("" if n == "south-east" or not sn else f"   symmetry {symmetry(p):.2f}")
            d.text((x + 8, y + 4), label, fill="yellow", font=font)
            big = im.resize((im.width * scale, im.height * scale), Image.NEAREST)
            out.alpha_composite(big, (x + (cw - big.width) // 2, y + ch - big.height - 4))
    path = HERE / "previews" / ("beetle2_fly6_south_north.png" if sn else f"beetle2_fly6_{'_'.join(dirs)}.png")
    out.save(path)
    print(path, out.size)
    return path


# Claude's pick of the redraws: r1 for both. Both tries face straight (symmetry 0.99-1.00, turn
# b's own 0.44-0.53) and came out nearly alike; the other six facings came back unchanged.
FLY6_SN = "_r1"
# Then east and north-east drawn again with fly6c, for a straight horn (Henry: "east and
# northeast got a bit of a hook in their horn"). Claude's read: both tries drew it straight, a
# plain cone; h2 for both, its head facing east the cleaner, the eye showing. West and north-west
# are mirrored from them again; the other four came back unchanged.
FLY6_SIDES = "_h2"


def use_fly6_sn(tag: str = FLY6_SN) -> None:
    for d in ("south", "north"):
        Image.open(FLY6_STANCE / f"{d}{tag}.png").save(FLY6_STANCE / f"{d}.png")
    print("south and north from", tag)


def use_fly6(dirs: tuple[str, ...], tag: str) -> None:
    """A redraw's facings into the flying stance, and the west side mirrored again from them."""
    for d in dirs:
        Image.open(FLY6_STANCE / f"{d}{tag}.png").save(FLY6_STANCE / f"{d}.png")
    for d, src in MIRROR.items():
        if src in dirs:
            Image.open(FLY6_STANCE / f"{src}.png").transpose(Image.Transpose.FLIP_LEFT_RIGHT).save(FLY6_STANCE / f"{d}.png")
    print(", ".join(dirs), "from", tag)


def sheet_stance_fly6() -> None:
    pics = [(d, Image.open(FLY6_STANCE / f"{d}.png").convert("RGBA")) for d in DIRS8]
    pics = [(d, im.crop(im.getbbox())) for d, im in pics]
    lines = ["2x2 beetle flying, the eight facings: turn b's south-east, the west side mirrored; south and north",
             f"drawn again by PixelLab ({FLY6_SN[1:]}), then east and north-east for a straight horn ({FLY6_SIDES[1:]}).",
             "x3, not resampled."]
    draw_sheet(pics, lines, HERE / "previews" / "beetle2_fly6_stance.png")
    font = ImageFont.truetype("arial.ttf", 16)
    frames = []
    for d in DIRS8:  # stepping clockwise through the facings, as drawn on their 128 px canvas, x3
        im = Image.open(FLY6_STANCE / f"{d}.png").convert("RGBA")
        f = Image.new("RGBA", (im.width * 3, im.height * 3 + 28), GROUND)
        f.alpha_composite(im.resize((im.width * 3, im.height * 3), Image.NEAREST), (0, 28))
        ImageDraw.Draw(f).text((8, 6), f"2x2 beetle flying: {d}", fill="white", font=font)
        frames.append(f.convert("RGB"))
    path = HERE / "previews" / "beetle2_fly6_turn.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=500, loop=0)
    print(path, frames[0].size)

# Henry picked the wing-case beetle (above), and then gave it a unicorn's horn, so the turn in
# use is the unicorn-horned one. The first stance, with the rhinoceros beetle's horn, is kept
# in stance_rhino.
IN_USE = "unicorn_2"
# Of its three turns, c keeps one straight horn in every facing (Claude's read): the first drew
# a fork facing east and north-east and antennae facing north, and b antennae facing north-east
# and north.
IN_USE_TURN = "c"
STANCE = HERE / "raw" / "pixellab" / "beetle2" / "stance"
KEEP = ("south", "south-east", "east", "north-east", "north")
MIRROR = {"south-west": "south-east", "west": "east", "north-west": "north-east"}


def stance() -> None:
    """Five of the turn's facings, and the west side mirrored from them, as the Megabeast's:
    its animations are drawn for five facings and mirrored, so its standing pictures are too.
    Claude's read: all eight came back facing the way they're labelled, north and south straight."""
    old = STANCE.with_name("stance_rhino")
    if STANCE.exists() and not old.exists():
        STANCE.rename(old)
    STANCE.mkdir(parents=True, exist_ok=True)
    for d in KEEP:
        Image.open(turn_dir(IN_USE, IN_USE_TURN) / f"{d}.png").convert("RGBA").save(STANCE / f"{d}.png")
    for d, src in MIRROR.items():
        Image.open(STANCE / f"{src}.png").transpose(Image.Transpose.FLIP_LEFT_RIGHT).save(STANCE / f"{d}.png")
    print("saved", STANCE)


# The flying beetle, drawn by Nano Banana with the pick's own raw picture as image 1, in
# nb-pixel's sprite wording (nb-pixel can't send a reference itself; projectile.py's impact was
# drawn the same way). The wings are a look choice, so two colourings for Henry: a real
# beetle's smoky amber, or lilac like its crystals. Flat opaque colours, because a see-through
# wing would show the magenta backdrop, which the keying then eats.
FLY_RAW = RAW / "fly"
WINGS = {
    "amber": "thin smoky amber-grey membranes with dark brown veins, like a real beetle's hind wings",
    "lilac": "thin pale lilac membranes with darker violet veins, the colour of its crystals",
}
FLY = ("Crisp 16-bit pixel art game sprite: image 1 is a beetle-like beast. Draw the same beast, with the same body, "
       "the same colours and the same pixel style, flying: its two bone-white wing cases, with the blue stripe on "
       "them, are raised and held up and out to the sides like a ladybug's in flight, and from beneath them a pair of "
       "large {wings} is unfolded and spread wide, drawn in flat opaque colours. Its six stubby legs are tucked up "
       "under its body, and it hovers in the air with nothing under it. It faces toward the lower right, so its head, "
       "horn and near side are seen. Seen from a high three-quarter overhead view, 1-pixel dark outline. One beast, "
       "nothing else: no shadow, no ground, no motion lines, no text; centered on a pure flat solid #FF00FF magenta "
       "background. Strict uniform square pixel grid, clean cel-shaded retro palette, zero anti-aliasing, zero "
       "smooth gradients, zero glow.")


# Drawn again from the unicorn-horned pick (redraw 2), with the horn named so it stays.
FLY_UNI = FLY.replace("horn and near side are seen", "long straight unicorn horn and near side are seen")


def fly(n: int, wings: str, uni: bool = False) -> None:
    """Nano Banana draws n flying masters: raw/beetle2/fly/fly_<wings>_<i>.png, or from the
    unicorn-horned pick, uni_<wings>_<i>.png."""
    import gen
    FLY_RAW.mkdir(parents=True, exist_ok=True)
    stem, ref = ("uni", HORN_RAW / "unicorn_2.jpg") if uni else ("fly", RAW / "elytra_1.jpg")
    for _ in range(n):
        i = 1
        while list(FLY_RAW.glob(f"{stem}_{wings}_{i}.*g")):
            i += 1
        meta = gen.generate((FLY_UNI if uni else FLY).format(wings=WINGS[wings]), FLY_RAW / f"{stem}_{wings}_{i}.png",
                            aspect_ratio="1:1", inputs=[ref], tag=f"beetle2_{stem}_{wings}_{i}")
        print(f"{stem}_{wings}_{i}", meta.get("out"), meta.get("px"))


def _nb():
    spec = importlib.util.spec_from_file_location("nb_pixel", NB_PIXEL)
    nb = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(nb)
    return nb


def _extract(nb, raw: Path, out: Path, period: float) -> Image.Image:
    found = nb.detect_native_period
    nb.detect_native_period = lambda *a, q=period: (q, q, 1.0)
    try:
        nb.extract_file(raw, out, mode="sprite", pad=0)
    finally:
        nb.detect_native_period = found
    return Image.open(out).convert("RGBA")


def shell_width(raw: Path) -> int:
    """How wide the bone-white shell is in a raw picture, in raw px: the widest row of
    pale, unsaturated pixels. The wings are left out, being amber or lilac."""
    import numpy as np
    a = np.asarray(Image.open(raw).convert("RGB")).astype(int)
    mx, mn = a.max(-1), a.min(-1)
    pale = (mn > 170) & (mx - mn < 45)
    rows = pale.sum(1)
    return int(np.percentile(rows[rows > 0], 98)) if (rows > 0).any() else 0


# The grid `small` found for the pick, raw px per pixel, at which it is SMALL px across.
GROUND_GRID = 15.98


def fly_extract() -> None:
    """Each flying master extracted by nb-pixel at the grid that puts its shell at the ground
    beetle's scale: the ground pick's grid, times how much wider its shell is drawn than the
    pick's. So the wings may overflow the 2x2 footprint, but the body doesn't grow."""
    nb = _nb()
    ground_period = GROUND_GRID
    ground_shell = shell_width(RAW / "elytra_1.jpg")
    out_dir = OUT / "fly"
    out_dir.mkdir(parents=True, exist_ok=True)
    for raw in sorted(FLY_RAW.glob("*_*_*.*g")):
        period = ground_period * shell_width(raw) / ground_shell
        im = _extract(nb, raw, out_dir / f"{raw.stem}.png", period)
        print(raw.stem, f"grid {period:.2f}", im.size)


def sheet_fly(scale: int = 3, uni: bool = False) -> Path:
    """The flying masters at 3x, then each at 1x beside the ground beetle on two tiles."""
    ps = sorted((OUT / "fly").glob("uni_*.png" if uni else "fly_*.png"))
    ims = [Image.open(p).convert("RGBA") for p in ps]
    ims = [im.crop(im.getbbox()) for im in ims]
    ground = Image.open(STANCE / "south-east.png").convert("RGBA")
    ground = ground.crop(ground.getbbox())
    font = ImageFont.truetype("arial.ttf", 20)
    cols = 4
    cw = max(max(im.width for im in ims) * scale, max(im.width for im in ims) + ground.width + 60) + 24
    ch = max(im.height for im in ims) * scale + 40
    low = max(max(im.height for im in ims), ground.height) + 30
    rows = -(-len(ims) // cols)
    top = 64
    out = Image.new("RGBA", (cols * cw, top + rows * (ch + low + 24)), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    d.text((10, 8), "The 2x2 beetle flying: Nano Banana from the ground beetle's master, extracted by nb-pixel with its",
           fill="white", font=font)
    d.text((10, 34), "shell at the ground beetle's size. Each at 3x, then at 1x beside the ground beetle. Not resampled.",
           fill="white", font=font)
    for k, (p, im) in enumerate(zip(ps, ims)):
        x, y = (k % cols) * cw, top + (k // cols) * (ch + low + 24)
        wings = p.stem.split("_")[1]
        d.text((x + 10, y + 4), f"{k + 1}: {wings} ({im.width}x{im.height})", fill="yellow", font=font)
        big = im.resize((im.width * scale, im.height * scale), Image.NEAREST)
        out.alpha_composite(big, (x + (cw - big.width) // 2, y + ch - big.height))
        gy = y + ch + 10
        out.paste(GROUND, (x + 10, gy, x + cw - 10, gy + low))
        out.alpha_composite(ground, (x + 20, gy + low - 6 - ground.height))
        out.alpha_composite(im, (x + 30 + ground.width, gy + 4))
    path = HERE / "previews" / ("beetle2_fly_masters_unicorn.png" if uni else "beetle2_fly_masters.png")
    out.save(path)
    print(path, out.size)
    return path


# Henry, on the picked beetle: "I'd actually like to change its horn to be straight and spikey
# like a unicorn's horn, so that it's more reasonable-looking to shoot it at things." So Nano
# Banana redraws the pick from its own raw picture, changing only the horn, and the new master
# is turned again.
HORN_RAW = RAW / "unicorn"
UNICORN = ("Crisp 16-bit pixel art game sprite: image 1 is a beetle-like beast. Draw the same beast again, with the same "
           "body, the same pose facing toward the lower right, the same six stubby legs, the same bone-white wing cases "
           "with the blue stripe, the same colours and the same pixel style, changing only its horn: instead of the "
           "curved rhinoceros-beetle horn, a single long straight spiky horn like a unicorn's, bone-white with a "
           "spiral groove, tapering to a sharp point, as long as its head, growing from its nose and pointing straight "
           "forward and a little up. Seen from a high three-quarter overhead view, 1-pixel dark outline. One beast, "
           "nothing else: no shadow, no ground, no text; centered on a pure flat solid #FF00FF magenta background. "
           "Strict uniform square pixel grid, clean cel-shaded retro palette, zero anti-aliasing, zero smooth "
           "gradients, zero glow.")


def horn(n: int) -> None:
    """Nano Banana redraws the pick n times with a unicorn's horn: raw/beetle2/unicorn/unicorn_<i>.png."""
    import gen
    HORN_RAW.mkdir(parents=True, exist_ok=True)
    for _ in range(n):
        i = 1
        while list(HORN_RAW.glob(f"unicorn_{i}.*g")):
            i += 1
        meta = gen.generate(UNICORN, HORN_RAW / f"unicorn_{i}.png", aspect_ratio="1:1", inputs=[RAW / "elytra_1.jpg"],
                            tag=f"beetle2_unicorn_{i}")
        print(f"unicorn_{i}", meta.get("out"), meta.get("px"))


def horn_extract() -> None:
    """Each extracted by nb-pixel with its shell at the pick's scale (fly_extract's rule)."""
    nb = _nb()
    ground_shell = shell_width(RAW / "elytra_1.jpg")
    for raw in sorted(HORN_RAW.glob("unicorn_*.*g")):
        period = GROUND_GRID * shell_width(raw) / ground_shell
        im = _extract(nb, raw, OUT / f"{raw.stem}.png", period)
        print(raw.stem, f"grid {period:.2f}", im.size)


def sheet_horn(scale: int = 4) -> Path:
    """The pick and each unicorn-horned redraw, at 60 px-scale, x4, then x1 on the ground."""
    ps = [OUT / f"{PICK}.png"] + sorted(OUT.glob("unicorn_[0-9]*.png"), key=lambda p: int(p.stem.split("_")[1]))
    ims = [Image.open(p).convert("RGBA") for p in ps]
    ims = [im.crop(im.getbbox()) for im in ims]
    font = ImageFont.truetype("arial.ttf", 20)
    cw = max(im.width for im in ims) * scale + 24
    ch = max(im.height for im in ims) * scale + 40
    out = Image.new("RGBA", (len(ims) * cw, 64 + ch + 90), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    d.text((10, 8), "The 2x2 beetle with a unicorn's horn: Nano Banana redrawing the pick (first) from its own picture,",
           fill="white", font=font)
    d.text((10, 34), "extracted by nb-pixel at the pick's scale. x4, then x1 on the ground. Not resampled.", fill="white",
           font=font)
    for k, im in enumerate(ims):
        x = k * cw
        d.text((x + 10, 64), ("the pick" if k == 0 else f"{k}") + f"   ({im.width}x{im.height})", fill="yellow", font=font)
        big = im.resize((im.width * scale, im.height * scale), Image.NEAREST)
        out.alpha_composite(big, (x + (cw - big.width) // 2, 64 + ch - big.height))
        out.paste(GROUND, (x + 10, 64 + ch + 6, x + cw - 10, 64 + ch + 84))
        out.alpha_composite(im, (x + (cw - im.width) // 2, 64 + ch + 78 - im.height))
    path = HERE / "previews" / "beetle2_unicorn_masters.png"
    out.save(path)
    print(path, out.size)
    return path


def sheet_unicorn(scale: int = 4) -> Path:
    """The unicorn-horned pick's three turns, a row each, in the five facings drawn (the west
    side is mirrored from them): previews/beetle2_turn_unicorn.png."""
    font = ImageFont.truetype("arial.ttf", 18)
    names = ["south", "south-east", "east", "north-east", "north"]
    attempts = [("", "the first, with the pick's text"), ("b", "b: one horn, no antennae"),
                ("c", "c: one horn, no antennae (in use)")]
    cell = CANVAS * scale
    out = Image.new("RGBA", (cell * len(names), 40 + (cell + 26) * len(attempts)), GROUND)
    d = ImageDraw.Draw(out)
    d.text((8, 8), "2x2 beetle with a unicorn's horn: PixelLab's three eight-way turns from redraw 2. x4, not resampled.",
           fill="white", font=font)
    for r, (att, what) in enumerate(attempts):
        for k, n in enumerate(names):
            im = Image.open(turn_dir(IN_USE, att) / f"{n}.png").convert("RGBA")
            y = 40 + r * (cell + 26)
            out.alpha_composite(im.resize((cell, cell), Image.NEAREST), (cell * k, y + 22))
            d.text((cell * k + 6, y + 2), f"{what}: {n}" if k == 0 else n, fill="yellow", font=font)
    path = HERE / "previews" / "beetle2_turn_unicorn.png"
    out.save(path)
    print(path, out.size)
    return path


def turn_gif(scale: int = 3) -> Path:
    """Both turns side by side, stepping clockwise through the facings, on the ground at 3x."""
    picks = [p for p in TURNS if (turn_dir(p) / "south.png").exists() and p not in TURN_CANVAS]
    font = ImageFont.truetype("arial.ttf", 16)
    cell = CANVAS * scale
    frames = []
    for d in DIRS8:
        f = Image.new("RGBA", (cell * len(picks), cell + 28), GROUND)
        dr = ImageDraw.Draw(f)
        for k, p in enumerate(picks):
            im = Image.open(turn_dir(p) / f"{d}.png").convert("RGBA")
            f.alpha_composite(im.resize((im.width * scale, im.height * scale), Image.NEAREST), (k * cell, 28))
            dr.text((k * cell + 8, 6), f"{TURNS[p][2]}: {d}", fill="white", font=font)
        frames.append(f.convert("RGB"))
    path = HERE / "previews" / "beetle2_turn.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=500, loop=0)
    print(path, frames[0].size)
    return path



# Henry, on the flying set and its source: "flying set does not pass at all. show me what you
# started with?", then: "okay, oops, my lilac (3) pick looks like the source of a lot of these
# problems, because it only has four legs". The turn kept the four legs it was given, and
# editing legs into each facing afterwards didn't hold the set together. So new masters with six
# legs, three kinds, each in nb-pixel's sprite wording:
#   edit: Henry's pick redrawn, changing only its legs;
#   new:  the ground beetle (the unicorn pick) drawn flying, as the pick was, its legs hanging;
#   mix:  the ground beetle for the body and legs, with the pick's wings and wing cases.
# The legs are worded as the edits that worked were: which show, and where each hangs.
SIX_LEGS = ("six thick stubby bone-white legs, as thick as when it stands, hanging down loose under its body: three "
            "on its near side, a front leg under its head, a middle leg under the middle of its body and a hind leg "
            "under the back of its body, and beyond them the three legs of its far side, partly hidden behind the "
            "near ones and a little darker")
# Claude's count of roomtext 2's first turn (rotate_fly6): south 4 legs and its head a tangle, east 2 or 3, north-east 2,
# north 4; stray pink specks float around five facings; facing east and north-east the near wing
# case lies flat on its back. So fly6b words the legs as the leg edits that worked did (near and
# far, front, middle and hind), keeps the wing cases lifted in every view, and fixes the crystals
# on: attempts b and c.
ROUNDS["fly6b"] = (
    "a stocky armoured beetle-like beast in flight, held like a ladybug: its two smooth domed bone-white wing cases "
    "keep their full size and stay lifted high and held apart in every view, tilted up and forward, so its dark "
    "ridged body shows between them; from under them a pair of huge broad pale lilac wings with darker violet veins "
    "is spread wide, each about as long as its whole body. A broad bone-white shield plate over its neck. A small "
    "armoured head with a single long straight pointed horn on its nose, like a unicorn's horn, bone-white; it has no "
    f"antennae and no other horns. It has {SIX_LEGS}. It hovers in the air with nothing under it. A row of small "
    "violet crystal spikes is set along the inner edge of each wing case, fixed to it; nothing floats around it, no "
    "sparkles and no loose specks. Team-colour part: a stripe along the inner edge of each of its two wing cases, "
    "saturated pure blue; no other blue anywhere.")
# Henry, on the eight flying facings: "almost great. only complaint is that east and northeast got
# a bit of a hook in their horn (which should be straight)". So fly6c says the horn is straight
# from its base to its tip, and east and north-east are drawn again from south, south-east, north
# and south-west, the hooked west side (mirrored from them) not sent.
ROUNDS["fly6c"] = ROUNDS["fly6b"].replace(
    "a single long straight pointed horn on its nose, like a unicorn's horn, bone-white;",
    "a single long pointed horn on its nose, like a unicorn's horn, bone-white, perfectly straight from its base to "
    "its sharp tip, with no curve, bend or hook anywhere along it;")
assert ROUNDS["fly6c"] != ROUNDS["fly6b"]
_TAIL = ("Seen from a high three-quarter overhead view, 1-pixel dark outline. One beast, nothing else: no shadow, no "
         "ground, no motion lines, no text; centered on a pure flat solid #FF00FF magenta background. Strict uniform "
         "square pixel grid, clean cel-shaded retro palette, zero anti-aliasing, zero smooth gradients, zero glow.")
FLY6 = {
    "edit": ("Crisp 16-bit pixel art game sprite: image 1 is a flying beetle-like beast. Draw the same picture again: "
             "the same beast, the same pose facing toward the lower right, the same raised bone-white wing cases with "
             "the blue stripe, the same pale lilac wings, the same long straight unicorn horn, the same colours and the "
             f"same pixel style, changing only its legs: it has {SIX_LEGS}. " + _TAIL),
    "new": ("Crisp 16-bit pixel art game sprite: image 1 is a beetle-like beast. Draw the same beast, with the same body, "
            "the same colours and the same pixel style, flying: its two bone-white wing cases, with the blue stripe on "
            "them, are raised and held up and out to the sides like a ladybug's in flight, and from beneath them a pair "
            f"of large {WINGS['lilac']} is unfolded and spread wide, drawn in flat opaque colours. It has {SIX_LEGS}, "
            "and it hovers in the air with nothing under it. It faces toward the lower right, so its head, long "
            "straight unicorn horn and near side are seen. " + _TAIL),
    "mix": ("Crisp 16-bit pixel art game sprite: image 1 is a beetle-like beast standing; image 2 is the same beast "
            "flying. Draw the beast of image 1 flying, with the same body, head, horn, colours and pixel style as image "
            "1, its wing cases raised and its lilac wings spread exactly as in image 2, and the legs of image 1: "
            f"{SIX_LEGS}. It hovers in the air with nothing under it, facing toward the lower right. " + _TAIL),
}
# Henry: "did you try just giving it the beetle on the ground and telling it to make a flying
# version of the exact same beetle?" Not until then. So "plain" says only that, and "lilac" adds
# the wing colour he picked; the sprite wording stays, for the cut-out.
FLY6["plain"] = ("Crisp 16-bit pixel art game sprite: image 1 is a beetle standing on the ground. Draw a flying "
                 "version of the exact same beetle. " + _TAIL)
FLY6["lilac"] = ("Crisp 16-bit pixel art game sprite: image 1 is a beetle standing on the ground. Draw a flying "
                 "version of the exact same beetle, with pale lilac wings. " + _TAIL)
# Henry, with a photo of a ladybug in flight: "can we make the wing/shell proportions look closer
# to a real ladybug's? the shell is about right in the ground beetle but it shrunk in the flying
# images. the wings are too small." So "lady" sends his photo as image 2, for how the wing cases
# and wings are held, and "ladytext" says the same in words. His photo is kept in raw/ (not in git).
LADYBUG = RAW / "ref" / "ladybug.png"
LADY_WINGS = ("its two wing cases keep their full size and shape, as big as when it stands, lifted up and held out "
              "to the sides; from under them its pale lilac hind wings unfold, long and broad, each longer than a "
              "wing case, reaching out behind it")
FLY6["lady"] = ("Crisp 16-bit pixel art game sprite: image 1 is a beetle standing on the ground; image 2 is a photo of "
                "a ladybug flying. Draw a flying version of the exact same beetle as image 1, its wing cases and wings "
                f"held in the proportions of the ladybug's in image 2: {LADY_WINGS}. The same body, head, horn, legs, "
                "colours and pixel style as image 1; only how its wing cases and wings are held comes from image 2. "
                "It faces toward the lower right, as in image 1. " + _TAIL)
FLY6["ladytext"] = ("Crisp 16-bit pixel art game sprite: image 1 is a beetle standing on the ground. Draw a flying "
                    f"version of the exact same beetle, held like a ladybug in flight: {LADY_WINGS}, like a ladybug's. "
                    "It faces toward the lower right, as in image 1. " + _TAIL)
# The first four (Claude's read): bigger wings and the shell at full size, but the wing cases
# barely lift, parting only a little at the top. So "ladyb" and "ladybtext" lift them high and
# apart, with the body showing between them, and make the wings about twice a wing case's length.
LADY_WINGS_B = ("its two wing cases keep their full size and shape, as big as when it stands, and are lifted high, "
                "tilted up and forward and held wide apart, so its dark body shows between them; from under them its "
                "pale lilac hind wings unfold, long and broad, each about twice as long as a wing case, spread out to "
                "the sides and reaching far out behind it")
FLY6["ladyb"] = FLY6["lady"].replace(LADY_WINGS, LADY_WINGS_B)
FLY6["ladybtext"] = FLY6["ladytext"].replace(LADY_WINGS, LADY_WINGS_B)
assert LADY_WINGS_B in FLY6["ladyb"] and LADY_WINGS_B in FLY6["ladybtext"]
# Henry: "hmm, what do you thihnk we're doing wrong? those still have shrunken shell and small
# wings." Claude's measure: the ground master fills its picture edge to edge (29 to 1004 px of
# 1024), and every flying master kept that same square, so the wings got only the corners and
# the shell was squeezed to 83-91% of its bone-white area. So "room" gives Nano Banana the ground
# master at ROOM of its size in the middle of an empty picture (the reference, not a sprite) and
# asks for the beetle at that size, its wings spread into the space; the cut-out's grid scales
# by ROOM too, so the shell stays the ground beetle's size.
# Claude's measure of the four (matching the head against the ground master's): each kept the
# beetle at 0.60 of its size, as asked, and on a matching finer pixel grid (about 10 px). Brought
# to the ground beetle's size, the shell's bone-white is 93-108% of the standing beetle's (the
# earlier rounds 73-91%) and the lilac wings 56-76% of it (lilac, lady and ladyb 25-38%, plain
# 3-5%). So the earlier rounds lost shell and wing to the edges of a picture the beetle filled.
ROOM = 0.6
ROOM_REF = RAW / "ref" / "unicorn_2_room.png"


def room_ref() -> Path:
    im = Image.open(HORN_RAW / "unicorn_2.jpg").convert("RGB")
    small = im.resize((round(im.width * ROOM), round(im.height * ROOM)), Image.LANCZOS)
    out = Image.new("RGB", im.size, (255, 0, 255))
    out.paste(small, ((im.width - small.width) // 2, (im.height - small.height) // 2 + 40))
    ROOM_REF.parent.mkdir(parents=True, exist_ok=True)
    out.save(ROOM_REF)
    return ROOM_REF


ROOM_WINGS = ("its two wing cases keep their full size and shape, as big as when it stands, lifted high, tilted up "
              "and forward and held wide apart, so its dark body shows between them; from under them its pale lilac "
              "hind wings unfold, huge and broad, each about as long as its whole body, spread out wide into the "
              "empty space around it")
FLY6["room"] = ("Crisp 16-bit pixel art game sprite: image 1 is a beetle standing on the ground, drawn small in the "
                "middle of the picture with empty space around it; image 2 is a photo of a ladybug flying. Draw a "
                "flying version of the exact same beetle as image 1, at the same size and in the same place, its wing "
                f"cases and wings held in the proportions of the ladybug's in image 2: {ROOM_WINGS}. The same body, "
                "head, horn, legs, colours and pixel style as image 1; only how its wing cases and wings are held "
                "comes from image 2. It faces toward the lower right, as in image 1. " + _TAIL)
FLY6["roomtext"] = ("Crisp 16-bit pixel art game sprite: image 1 is a beetle standing on the ground, drawn small in "
                    "the middle of the picture with empty space around it. Draw a flying version of the exact same "
                    "beetle, at the same size and in the same place, held like a ladybug in flight: "
                    f"{ROOM_WINGS}, like a ladybug's. It faces toward the lower right, as in image 1. " + _TAIL)
FLY6_INPUTS = {"room": [ROOM_REF, LADYBUG], "roomtext": [ROOM_REF],
               "plain": [HORN_RAW / "unicorn_2.jpg"], "lilac": [HORN_RAW / "unicorn_2.jpg"],
               "lady": [HORN_RAW / "unicorn_2.jpg", LADYBUG], "ladytext": [HORN_RAW / "unicorn_2.jpg"],
               "ladyb": [HORN_RAW / "unicorn_2.jpg", LADYBUG], "ladybtext": [HORN_RAW / "unicorn_2.jpg"],
               "edit": [FLY_RAW / "uni_lilac_1.jpg"], "new": [HORN_RAW / "unicorn_2.jpg"],
               "mix": [HORN_RAW / "unicorn_2.jpg", FLY_RAW / "uni_lilac_1.jpg"]}


def fly6(n: int, kind: str) -> None:
    """Nano Banana draws n six-legged flying masters: raw/beetle2/fly/six_<kind>_<i>.jpg."""
    import gen
    for _ in range(n):
        i = 1
        while list(FLY_RAW.glob(f"six_{kind}_{i}.*g")):
            i += 1
        meta = gen.generate(FLY6[kind], FLY_RAW / f"six_{kind}_{i}.png", aspect_ratio="1:1", inputs=FLY6_INPUTS[kind],
                            tag=f"beetle2_six_{kind}_{i}")
        print(f"six_{kind}_{i}", meta.get("out"), meta.get("px"))


def fly6_extract() -> None:
    """Each extracted by nb-pixel with its shell at the ground beetle's scale (fly_extract's rule)."""
    nb = _nb()
    ground_shell = shell_width(RAW / "elytra_1.jpg")
    out_dir = OUT / "fly"
    for raw in sorted(FLY_RAW.glob("six_*_*.*g")):
        if raw.suffix == ".json":
            continue
        period = GROUND_GRID * shell_width(raw) / ground_shell
        if raw.stem.split("_")[1] in SAME_GRID:
            period = GROUND_GRID * shell_width(HORN_RAW / f"{IN_USE}.jpg") / ground_shell
        if raw.stem.split("_")[1] in ("room", "roomtext"):
            period = GROUND_GRID * shell_width(HORN_RAW / f"{IN_USE}.jpg") / ground_shell * ROOM
        im = _extract(nb, raw, out_dir / f"{raw.stem}.png", period)
        print(raw.stem, f"grid {period:.2f}", im.size)


# The plain and lilac masters redraw the ground master in place, at its size (Claude's read),
# but their raised wing cases and whitish wings throw the shell measure off: it gave grids from
# 14.0 to 18.3. So they are cut at the ground master's own grid, and the flying beetle is the
# ground beetle's size.
SAME_GRID = ("plain", "lilac", "lady", "ladytext", "ladyb", "ladybtext", "room", "roomtext")


PLAIN_TITLE = ("The 2x2 beetle flying, from one plain line: Nano Banana with the",
               "ground master (1) as image 1, \"Draw a flying version of the exact",
               "same beetle\" (plain), or the same \"with pale lilac wings\" (lilac).",
               "Cut out by nb-pixel at the ground master's grid, so the same size. x3, x1.")


LADY_TITLE = ("The 2x2 beetle flying, held like a ladybug (Henry's photo): Nano Banana with the ground",
              "master (1) as image 1. lady: the photo as image 2. ladytext: in words only. b: the wing cases",
              "lifted high and apart, the wings about twice their length. Cut out at the ground master's grid,",
              "so the same size. x3, then x1. lady 1's wing runs off the edge of its picture.")
ROOM_TITLE = ("The 2x2 beetle flying, given room: Nano Banana with the ground master (1) at 0.6 size",
              "in an empty picture, the wing cases kept full size and the wings each about as long as its",
              "body. room: with the ladybug photo; roomtext: words only. Cut out at 0.6 of the ground",
              "master's grid, so the same size. x3, then x1.")
SHEETS = {"plain": (("plain", "lilac"), PLAIN_TITLE, "beetle2_fly_plain.png"),
          "room": (("room", "roomtext"), ROOM_TITLE, "beetle2_fly_room.png"),
          "lady": (("lady", "ladytext", "ladyb", "ladybtext"), LADY_TITLE, "beetle2_fly_lady.png")}


def sheet_fly6(scale: int = 3, plain: bool | str = False) -> Path:
    """Henry's pick, then each six-legged master, at 3x, then each at 1x beside the ground beetle.
    plain ("plain" or "lady"): the ground master, then those kinds (SHEETS)."""
    if plain:
        kinds, title, name = SHEETS["plain" if plain is True else plain]
        ps = [OUT / f"{IN_USE}.png"] + [p for k in kinds for p in sorted((OUT / "fly").glob(f"six_{k}_*.png"))]
    else:
        ps = [OUT / "fly" / "uni_lilac_1.png"] + sorted(p for p in (OUT / "fly").glob("six_*.png")
                                                        if p.stem.split("_")[1] not in SAME_GRID)
    ims = [(lambda im: im.crop(im.getbbox()))(Image.open(p).convert("RGBA")) for p in ps]
    ground = (lambda im: im.crop(im.getbbox()))(Image.open(STANCE / "south-east.png").convert("RGBA"))
    font = ImageFont.truetype("arial.ttf", 20)
    cols = 4
    cw = max(max(im.width for im in ims) * scale, max(im.width for im in ims) + ground.width + 60) + 24
    ch = max(im.height for im in ims) * scale + 40
    low = max(max(im.height for im in ims), ground.height) + 30
    rows = -(-len(ims) // cols)
    top = 116
    out = Image.new("RGBA", (cols * cw, top + rows * (ch + low + 24)), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    for i, line in enumerate(title if plain else (
            "The 2x2 beetle flying, with six legs: Henry's pick (1), then new Nano Banana",
            "masters, extracted by nb-pixel with the shell at the ground beetle's size. x3, then x1.",
            "edit: the pick, legs changed. new: the ground beetle flying. mix: the ground beetle",
            "with the pick's wings and wing cases.")):
        d.text((10, 8 + 26 * i), line, fill="white", font=font)
    for k, (p, im) in enumerate(zip(ps, ims)):
        x, y = (k % cols) * cw, top + (k // cols) * (ch + low + 24)
        label = (("the ground master" if plain else "your pick") if k == 0
                 else p.stem.replace("six_", "").replace("_", " "))
        d.text((x + 10, y + 4), f"{k + 1}: {label}", fill="yellow", font=font)
        big = im.resize((im.width * scale, im.height * scale), Image.NEAREST)
        out.alpha_composite(big, (x + (cw - big.width) // 2, y + ch - big.height))
        gy = y + ch + 10
        out.paste(GROUND, (x + 10, gy, x + cw - 10, gy + low))
        out.alpha_composite(ground, (x + 20, gy + low - 6 - ground.height))
        out.alpha_composite(im, (x + 30 + ground.width, gy + 4))
    path = HERE / "previews" / (name if plain else "beetle2_fly6_masters.png")
    out.save(path)
    print(path, out.size)
    return path

if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "draw":
        draw(int(sys.argv[2]) if len(sys.argv) > 2 else 4, sys.argv[3] if len(sys.argv) > 3 else "domed")
    elif cmd == "small":
        small()
    elif cmd == "sheet":
        sheet()
    elif cmd == "turn":
        turn(sys.argv[2] if len(sys.argv) > 2 else PICK, *sys.argv[3:5])
    elif cmd == "sheet_turn":
        sheet_turn()
    elif cmd == "stance_fly6":
        stance_fly6(*sys.argv[2:3])
    elif cmd == "redraw_fly6":
        redraw_fly6(tuple(sys.argv[2].split(",")) if len(sys.argv) > 2 else ("south", "north"),
                    sys.argv[4] if len(sys.argv) > 4 else "fly6b", sys.argv[3] if len(sys.argv) > 3 else "")
    elif cmd == "use_fly6":
        use_fly6(tuple(sys.argv[2].split(",")), sys.argv[3])
    elif cmd == "sheet_fly6_sn":
        sheet_fly6_sn(tuple(sys.argv[2].split(",")) if len(sys.argv) > 2 else ("_v1", "_r1", "_r2"),
                      dirs=tuple(sys.argv[3].split(",")) if len(sys.argv) > 3 else ("south", "north"))
    elif cmd == "use_fly6_sn":
        use_fly6_sn(*sys.argv[2:3])
    elif cmd == "sheet_stance_fly6":
        sheet_stance_fly6()
    elif cmd == "sheet_turn_tries":
        sheet_turn_tries(sys.argv[2], ["" if a == "a" else a for a in sys.argv[3].split(",")])
    elif cmd == "turn_gif":
        turn_gif()
    elif cmd == "sheet_unicorn":
        sheet_unicorn()
    elif cmd == "stance":
        stance()
    elif cmd == "fly":
        fly(int(sys.argv[2]), sys.argv[3], uni=sys.argv[4:5] == ["uni"])
    elif cmd == "fly_extract":
        fly_extract()
    elif cmd == "sheet_fly":
        sheet_fly(uni=sys.argv[2:3] == ["uni"])
    elif cmd == "horn":
        horn(int(sys.argv[2]))
    elif cmd == "horn_extract":
        horn_extract()
    elif cmd == "sheet_horn":
        sheet_horn()
    elif cmd == "fly6":
        if sys.argv[3].startswith("room"):
            room_ref()
        fly6(int(sys.argv[2]), sys.argv[3])
    elif cmd == "fly6_extract":
        fly6_extract()
    elif cmd == "sheet_fly6":
        sheet_fly6(plain=sys.argv[2] if len(sys.argv) > 2 else False)
    else:
        print(__doc__)
