#!/usr/bin/env python3
"""The Megabeast facing east, drawn two more ways, to compare with run_nb.py's P2:

    python side_masters.py nbpixel [N]   # Henry's nb-pixel generate (Nano Banana 2.1), N pictures (default 4)
    python side_masters.py pixen [N]     # PixelLab alone: Pixen, the model that drew the frog's first picture
    python side_masters.py sheet         # previews/megabeast_side_masters_2.png
    python side_masters.py se [N]        # nb-pixel, facing south-east, the same body text
    python side_masters.py se_beetle [N] # nb-pixel, facing south-east, more beetle-like
    python side_masters.py se_stubby [N] # nb-pixel, facing south-east, a beetle's shell on stubby legs
    python side_masters.py pixen_se_stubby [N]  # PixelLab Pixen, the same stubby text
    python side_masters.py sheet_se      # previews/megabeast_se_masters.png
    python side_masters.py redraw DIR    # PixelLab draws one standing facing again, the other seven kept

Both get the same body text as P2: six legs placed as a rig needs them, each with a knee,
and no tail. Neither is resampled: each picture is shown at the size it came out.

nb-pixel shells out to a `gemini-api` CLI. That isn't installed here, so a shim in
work/bin runs gen.py instead, which counts the call against this test's Nano Banana budget.
Pixen calls go through pl.py, which counts them against the PixelLab cap.
"""
from __future__ import annotations

import base64
import io
import os
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

import pl
from run_nb import MEGABEAST_SIDE
from run_pl import to_img

HERE = Path(__file__).resolve().parent
NB_PIXEL = next(p for p in (Path(os.environ.get("NB_PIXEL", "")) / "nb_pixel.py",
                            HERE / "soldier" / "work" / "nb-pixel" / "nb_pixel.py",
                            HERE.parents[2] / "naibihpma-arcade" / "tools" / "nb-pixel" / "nb_pixel.py") if p.is_file())
RAW_NB = HERE / "raw" / "P3_nbpixel"
RAW_PL = HERE / "raw" / "pixellab" / "megabeast_pixen"
OUT = HERE / "work" / "side"

BODY = MEGABEAST_SIDE.removeprefix("Unit: ")
POSE = ("Standing still, facing straight to the right so its whole near side is seen and its head points right; all "
        "three near legs drawn in full and apart, the three far legs just behind them, so six feet touch the ground.")
# nb-pixel wraps this in its own pixel-art prompt (crisp pixel art sprite, magenta background).
NB_SUBJECT = f"{BODY} {POSE} Seen from a high three-quarter overhead view, 1-pixel dark outline"

# Second round, from Henry's pick of nb-pixel 3: "We could try again with asking for SE and
# with asking for it to be more beetle-like." The SE pose is P1's ("facing toward the lower
# right"), which the first Megabeast and the Dinosaur were turned from.
POSE_SE = ("Standing still, facing toward the lower right, so its head, its near side and all three near legs are "
           "seen, and the three far legs show on the other side of its body; six feet touch the ground.")
BEETLE = ("a huge armoured beast, more beetle than rhinoceros: a low, wide body held close to the ground under a broad "
          "domed shell of thick overlapping bone-white plates, a crest of glowing violet crystal spines along the "
          "shell, and a heavy armoured head with two great curved tusks. It has exactly six legs, three on each side: "
          "a front pair, a middle pair and a hind pair, evenly spaced along the body. The legs are short, thick and "
          "jointed like a beetle's, each bending out to the side at a clear knee and down to a broad flat foot. It has "
          "no tail: the shell ends at the back in rounded plates, and nothing sticks out behind it. Team-colour part: "
          "a stripe along its back plates, saturated pure blue; no other blue anywhere.")
# Third round. The beetle text gave thin insect legs, and Henry: "I do want the thick, stubby
# legs, not actual beetle legs." So the shell stays a beetle's and the legs are a tortoise's.
STUBBY = ("a huge armoured beast, low and wide: a broad domed shell of thick overlapping bone-white plates, segmented "
          "like a giant beetle's back, a crest of glowing violet crystal spines along the shell, and a heavy armoured "
          "head with two great curved tusks. It has exactly six legs, three on each side: a front pair, a middle pair "
          "and a hind pair, evenly spaced along the body. The legs are thick, short and stubby like a tortoise's or an "
          "elephant's, each a heavy armoured pillar with a clear knee and a broad flat foot; not thin insect legs. It "
          "has no tail: the shell ends at the back in rounded plates, and nothing sticks out behind it. Team-colour "
          "part: a stripe along its back plates, saturated pure blue; no other blue anywhere.")
VIEW = "Seen from a high three-quarter overhead view, 1-pixel dark outline"
NB_ROUNDS = {
    "nbpixel": NB_SUBJECT,
    "se": f"{BODY} {POSE_SE} {VIEW}",  # only the facing changed
    "se_beetle": f"{BEETLE} {POSE_SE} {VIEW}",  # facing and body changed
    "se_stubby": f"{STUBBY} {POSE_SE} {VIEW}",  # a beetle's shell on stubby legs
}
# PixelLab alone, again (Henry: "we could just try prompting pixelLab differently"). The first
# Pixen round took its thin legs from "rhinoceros crossed with a beetle". Its pictures also
# didn't "look recolorable", so this text names a few flat colours.
PIXEN_ROUNDS = {
    "pixen": (f"{BODY} {POSE}", "east"),
    "pixen_se_stubby": (f"{STUBBY} {POSE_SE} Flat colours: bone-white plates with darker bone shading, a dark grey "
                        "underside, violet crystals and one blue stripe.", "south-east"),
}


def shim() -> Path:
    """A gemini-api.cmd that runs gen.py, so nb-pixel's calls are logged and capped."""
    bin_ = HERE / "work" / "bin"
    bin_.mkdir(parents=True, exist_ok=True)
    (bin_ / "gemini-api.cmd").write_text(f'@"{sys.executable}" "{HERE / "gen.py"}" %*\r\n')
    return bin_


def nbpixel(n: int, rnd: str = "nbpixel") -> None:
    env = {**os.environ, "PATH": f"{shim()}{os.pathsep}{os.environ['PATH']}"}
    RAW_NB.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    for i in range(1, n + 1):
        stem = f"{rnd}_{i}"
        if (OUT / f"{stem}.png").exists():
            print("skip", stem)
            continue
        cmd = [sys.executable, str(NB_PIXEL), "generate", NB_ROUNDS[rnd], "--grid-hint", "48x48",
               "--keep-raw", str(RAW_NB / f"{stem}.jpg"), "-o", str(OUT / f"{stem}.png"), "--json"]
        r = subprocess.run(cmd, env=env, capture_output=True, text=True)
        print(stem, r.returncode, (r.stdout or "")[-400:], (r.stderr or "")[-400:])


def pixen(n: int, rnd: str = "pixen") -> None:
    RAW_PL.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    text, facing = PIXEN_ROUNDS[rnd]
    for i in range(1, n + 1):
        stem = f"{rnd}_{i}"
        if (OUT / f"{stem}.png").exists():
            print("skip", stem)
            continue
        body = {"description": text, "image_size": {"width": 96, "height": 96},
                "view": "high top-down", "direction": facing, "outline": "single color black outline",
                "detail": "highly detailed", "no_background": True}
        r = pl.post("/create-image-pixen", body, estimate=1, tag=f"side_{stem}")
        if r.get("background_job_id"):
            r = pl.wait(r["background_job_id"])["last_response"]
        b = r["image"]["base64"].split(",", 1)[-1]
        im = Image.open(io.BytesIO(base64.b64decode(b))).convert("RGBA")
        im.save(RAW_PL / f"{stem}.png")
        im.crop(im.getbbox()).save(OUT / f"{stem}.png")
        print(stem, im.size, "usage", r.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def sheet() -> None:
    """Every picture at its own size, x3, numbered; the old east last for comparison."""
    pics = [(f"{i}", Image.open(p).convert("RGBA")) for i, p in enumerate(
        sorted(OUT.glob("nbpixel_*.png")) + sorted(OUT.glob("pixen_[0-9]*.png")), 1)]
    old = Image.open(HERE / "raw" / "pixellab" / "megabeast_l2" / "rotate" / "east.png").convert("RGBA")
    pics.append(("old east", old.crop(old.getbbox())))
    n_nb = len(list(OUT.glob("nbpixel_*.png")))
    lines = [f"1-{n_nb}: nb-pixel generate (Nano Banana 2.1, grid hint 48x48).  "
             f"{n_nb + 1}-{len(pics) - 1}: PixelLab Pixen alone, 96 px canvas.",
             "Each at the size it came out, x3, not resampled. Last: the old east."]
    draw_sheet(pics, lines, HERE / "previews" / "megabeast_side_masters_2.png")


def sheet_se() -> None:
    """The south-east rounds, numbered, with Henry's pick from the first round last."""
    rounds = [("se_[0-9]*", "the same body text as nb-pixel 3"), ("se_beetle_*", "more beetle-like"),
              ("se_stubby_*", "a beetle's shell on stubby legs"),
              ("pixen_se_stubby_*", "PixelLab Pixen alone, the same stubby text")]
    pics, parts, k = [], [], 1
    for pattern, what in rounds:
        files = sorted(OUT.glob(f"{pattern}.png"))
        if files:
            parts.append(f"{k}-{k + len(files) - 1}: {what}")
            pics += [(f"{k + i}", Image.open(f).convert("RGBA")) for i, f in enumerate(files)]
            k += len(files)
    pics.append(("nb-pixel 3 (Henry's pick)", Image.open(OUT / "nbpixel_3.png").convert("RGBA")))
    lines = ["Facing south-east. nb-pixel generate (grid hint 48x48) unless marked.  " + ".  ".join(parts[:2]) + ".",
             ".  ".join(parts[2:]) + ".",
             "Each at the size it came out, x3, not resampled. Last: nb-pixel 3, facing east, for comparison."]
    draw_sheet(pics, lines, HERE / "previews" / "megabeast_se_masters.png")


def draw_sheet(pics: list, lines: list, p: Path) -> None:
    S, PAD = 3, 24
    cell_w = max(im.width for _, im in pics) * S + PAD
    cell_h = max(im.height for _, im in pics) * S + PAD
    cols = 4
    rows = -(-len(pics) // cols)
    font = ImageFont.truetype("arial.ttf", 22)
    top = 16 + 26 * len(lines)
    out = Image.new("RGBA", (cell_w * cols, top + rows * (cell_h + 34)), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    for j, line in enumerate(lines):
        d.text((10, 8 + 26 * j), line, fill="white", font=font)
    for k, (label, im) in enumerate(pics):
        x, y = (k % cols) * cell_w, top + (k // cols) * (cell_h + 34)
        big = im.resize((im.width * S, im.height * S), Image.NEAREST)
        out.alpha_composite(big, (x + (cell_w - big.width) // 2, y + 30 + cell_h - PAD // 2 - big.height))
        d.text((x + 10, y + 4), f"{label}   ({im.width}x{im.height} px)", fill="yellow", font=font)
    out.save(p)
    print(p, out.size)


# Henry: "honestly all of 1-10 look good", but not nb-pixel 3, which faces east-south-east.
# Claude picked 8 of megabeast_se_masters.png: a beetle's shell on stubby legs, squarely
# south-east, with the legs standing furthest apart of the ten, which a rig needs.
PICK = "se_stubby_2"
TURN = HERE / "raw" / "pixellab" / "megabeast_se" / "rotate"
DIRS8 = ["south", "south-east", "east", "north-east", "north", "north-west", "west", "south-west"]
CANVAS = 112  # the pick is 97 px wide: a 96 px canvas would cut its tusks


def turn() -> None:
    """PixelLab's eight-way turn from the pick, facing south-east, on a CANVAS px square with
    its feet 85% down. The body text goes with it, without the pose."""
    im = Image.open(OUT / f"{PICK}.png").convert("RGBA")
    im = im.crop(im.getbbox())
    canvas = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    canvas.paste(im, ((CANVAS - im.width) // 2, round(0.85 * CANVAS) - im.height))
    TURN.mkdir(parents=True, exist_ok=True)
    canvas.save(TURN / "first_frame.png")
    body = {"first_frame": pl.b64(TURN / "first_frame.png"), "first_frame_direction": "south-east",
            "description": STUBBY, "no_background": True}
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag="megabeast_se_turn")
    j = pl.wait(r["background_job_id"])
    i0 = DIRS8.index("south-east")
    for d, x in zip(DIRS8[i0:] + DIRS8[:i0], j["last_response"]["images"]):
        to_img(x).save(TURN / f"{d}.png")
    print("saved", TURN, "usage", r.get("usage"), j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def sheet_turn() -> None:
    """The eight facings in a ring-like row, clockwise from south, at their own size, x3."""
    pics = [(d, Image.open(TURN / f"{d}.png").convert("RGBA")) for d in DIRS8]
    pics = [(d, im.crop(im.getbbox())) for d, im in pics]
    pics.append(("the pick (nb-pixel, south-east)", Image.open(OUT / f"{PICK}.png").convert("RGBA")))
    lines = ["PixelLab's eight-way turn from the nb-pixel pick, which faces south-east, labelled as PixelLab returned them.",
             "Each at the size it came out, x3, not resampled. Last: the pick it was turned from."]
    draw_sheet(pics, lines, HERE / "previews" / "megabeast_se_turn.png")


# The turn's facings drifted after north-east: its "north" turned toward north-east, its
# "north-west" faced straight north, and west came three times. Henry agreed to keep what
# was right, mirror the west side, and have PixelLab draw only south ("Yes, redraw south").
STANCE = HERE / "raw" / "pixellab" / "megabeast_se" / "stance"
KEEP = {"south-east": "south-east", "east": "east", "north-east": "north-east", "north": "north-west"}  # ours: turn's
MIRROR = {"south-west": "south-east", "west": "east", "north-west": "north-east"}


def stance() -> None:
    """Seven facings kept or mirrored, then one PixelLab call that draws only south."""
    STANCE.mkdir(parents=True, exist_ok=True)
    for ours, theirs in KEEP.items():
        Image.open(TURN / f"{theirs}.png").convert("RGBA").save(STANCE / f"{ours}.png")
    for ours, src in MIRROR.items():
        Image.open(STANCE / f"{src}.png").transpose(Image.Transpose.FLIP_LEFT_RIGHT).save(STANCE / f"{ours}.png")
    others = [d for d in DIRS8 if d not in ("south", "south-east")]
    body = {"first_frame": pl.b64(STANCE / "south-east.png"), "first_frame_direction": "south-east",
            "direction_images": {d: pl.b64(STANCE / f"{d}.png") for d in others}, "view": "high top-down",
            "description": STUBBY, "no_background": True}
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag="megabeast_se_south")
    j = pl.wait(r["background_job_id"])
    i0 = DIRS8.index("south-east")
    for d, x in zip(DIRS8[i0:] + DIRS8[:i0], j["last_response"]["images"]):
        if d == "south":
            to_img(x).save(STANCE / "south.png")
        else:  # what came back for the others should be ours, unchanged
            back = to_img(x)
            same = back.size == Image.open(STANCE / f"{d}.png").size and \
                list(back.getdata()) == list(Image.open(STANCE / f"{d}.png").convert("RGBA").getdata())
            print(d, "returned unchanged" if same else "came back changed")
    print("saved", STANCE, "usage", r.get("usage"), j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def redraw(d: str) -> None:
    """Draws one facing again, the way south was: the other seven go to PixelLab as finished
    facings, and only d is drawn. The old picture is kept as {d}_v1.png. (Henry, on the
    rigged walk: "the north sprite's facing is a bit off in the first place".)"""
    old = STANCE / f"{d}_v1.png"
    if not old.exists():
        Image.open(STANCE / f"{d}.png").save(old)
    first = "south-east" if d != "south-east" else "east"
    others = [o for o in DIRS8 if o not in (d, first)]
    body = {"first_frame": pl.b64(STANCE / f"{first}.png"), "first_frame_direction": first,
            "direction_images": {o: pl.b64(STANCE / f"{o}.png") for o in others}, "view": "high top-down",
            "description": STUBBY, "no_background": True}
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag=f"megabeast_se_redraw_{d}")
    j = pl.wait(r["background_job_id"])
    i0 = DIRS8.index(first)
    for o, x in zip(DIRS8[i0:] + DIRS8[:i0], j["last_response"]["images"]):
        if o == d:
            to_img(x).save(STANCE / f"{d}.png")
    print("saved", STANCE / f"{d}.png", "usage", r.get("usage"), j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def sheet_stance() -> None:
    pics = [(d, Image.open(STANCE / f"{d}.png").convert("RGBA")) for d in DIRS8]
    pics = [(d, im.crop(im.getbbox())) for d, im in pics]
    lines = ["The standing pictures, clockwise from south. South: PixelLab's new drawing.  North: the turn's 'north-west'.",
             "South-east, east, north-east: the turn's.  The west side: those three mirrored.  x3, not resampled."]
    draw_sheet(pics, lines, HERE / "previews" / "megabeast_se_stance.png")


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    n = int(sys.argv[2]) if len(sys.argv) > 2 and sys.argv[2].isdigit() else 4
    {"nbpixel": lambda: nbpixel(n), "se": lambda: nbpixel(n, "se"), "se_beetle": lambda: nbpixel(n, "se_beetle"),
     "se_stubby": lambda: nbpixel(n, "se_stubby"), "pixen_se_stubby": lambda: pixen(n, "pixen_se_stubby"),
     "pixen": lambda: pixen(n), "sheet": sheet, "sheet_se": sheet_se, "turn": turn, "sheet_turn": sheet_turn,
     "stance": stance, "sheet_stance": sheet_stance, "redraw": lambda: redraw(sys.argv[2])}[cmd]()
