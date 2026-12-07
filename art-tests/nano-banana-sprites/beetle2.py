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
         "master_2_small": ("rotate_domed", "domed", "nb-pixel 2: a domed shell, four legs")}
CANVAS = 80  # the pick is 60 px across facing south-east; facing east it may be longer


def turn_dir(pick: str) -> Path:
    return HERE / "raw" / "pixellab" / "beetle2" / TURNS[pick][0]


def turn(pick: str = PICK) -> None:
    """PixelLab's eight-way turn from a pick, facing south-east, on a CANVAS px square with its
    feet 85% down (side_masters.py's turn). Its body text goes with it, without the pose."""
    TURN = turn_dir(pick)
    im = Image.open(OUT / f"{pick}.png").convert("RGBA")
    im = im.crop(im.getbbox())
    canvas = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    canvas.paste(im, ((CANVAS - im.width) // 2, round(0.85 * CANVAS) - im.height))
    TURN.mkdir(parents=True, exist_ok=True)
    canvas.save(TURN / "first_frame.png")
    body = {"first_frame": pl.b64(TURN / "first_frame.png"), "first_frame_direction": "south-east",
            "description": ROUNDS[TURNS[pick][1]], "no_background": True}
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag=f"beetle2_turn_{pick}")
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
        if not (turn_dir(pick) / "south.png").exists():
            continue
        pics = [(d, Image.open(turn_dir(pick) / f"{d}.png").convert("RGBA")) for d in DIRS8]
        pics = [(d, im.crop(im.getbbox())) for d, im in pics]
        im = Image.open(OUT / f"{pick}.png").convert("RGBA")
        pics.append(("the pick", im.crop(im.getbbox())))
        lines = [f"2x2 beetle: PixelLab's eight-way turn from {what}.",
                 "Labelled as PixelLab returned them; x3, not resampled. Last: the pick."]
        draw_sheet(pics, lines, HERE / "previews" / ("beetle2_turn.png" if pick == PICK else f"beetle2_turn_{rnd}.png"))


def turn_gif(scale: int = 3) -> Path:
    """Both turns side by side, stepping clockwise through the facings, on the ground at 3x."""
    picks = [p for p in TURNS if (turn_dir(p) / "south.png").exists()]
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


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "draw":
        draw(int(sys.argv[2]) if len(sys.argv) > 2 else 4, sys.argv[3] if len(sys.argv) > 3 else "domed")
    elif cmd == "small":
        small()
    elif cmd == "sheet":
        sheet()
    elif cmd == "turn":
        turn(sys.argv[2] if len(sys.argv) > 2 else PICK)
    elif cmd == "sheet_turn":
        sheet_turn()
    elif cmd == "turn_gif":
        turn_gif()
    else:
        print(__doc__)
