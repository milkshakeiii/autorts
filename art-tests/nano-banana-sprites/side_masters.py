#!/usr/bin/env python3
"""The Megabeast facing east, drawn two more ways, to compare with run_nb.py's P2:

    python side_masters.py nbpixel [N]   # Henry's nb-pixel generate (Nano Banana 2.1), N pictures (default 4)
    python side_masters.py pixen [N]     # PixelLab alone: Pixen, the model that drew the frog's first picture
    python side_masters.py sheet         # previews/megabeast_side_masters_2.png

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


def shim() -> Path:
    """A gemini-api.cmd that runs gen.py, so nb-pixel's calls are logged and capped."""
    bin_ = HERE / "work" / "bin"
    bin_.mkdir(parents=True, exist_ok=True)
    (bin_ / "gemini-api.cmd").write_text(f'@"{sys.executable}" "{HERE / "gen.py"}" %*\r\n')
    return bin_


def nbpixel(n: int) -> None:
    env = {**os.environ, "PATH": f"{shim()}{os.pathsep}{os.environ['PATH']}"}
    RAW_NB.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    for i in range(1, n + 1):
        stem = f"nbpixel_{i}"
        if (OUT / f"{stem}.png").exists():
            print("skip", stem)
            continue
        cmd = [sys.executable, str(NB_PIXEL), "generate", NB_SUBJECT, "--grid-hint", "48x48",
               "--keep-raw", str(RAW_NB / f"{stem}.jpg"), "-o", str(OUT / f"{stem}.png"), "--json"]
        r = subprocess.run(cmd, env=env, capture_output=True, text=True)
        print(stem, r.returncode, (r.stdout or "")[-400:], (r.stderr or "")[-400:])


def pixen(n: int) -> None:
    RAW_PL.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    for i in range(1, n + 1):
        stem = f"pixen_{i}"
        if (OUT / f"{stem}.png").exists():
            print("skip", stem)
            continue
        body = {"description": f"{BODY} {POSE}", "image_size": {"width": 96, "height": 96},
                "view": "high top-down", "direction": "east", "outline": "single color black outline",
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
        sorted(OUT.glob("nbpixel_*.png")) + sorted(OUT.glob("pixen_*.png")), 1)]
    old = Image.open(HERE / "raw" / "pixellab" / "megabeast_l2" / "rotate" / "east.png").convert("RGBA")
    pics.append(("old east", old.crop(old.getbbox())))
    S, PAD = 3, 24
    cell_w = max(im.width for _, im in pics) * S + PAD
    cell_h = max(im.height for _, im in pics) * S + PAD
    cols = 4
    rows = -(-len(pics) // cols)
    font = ImageFont.truetype("arial.ttf", 22)
    top = 64
    out = Image.new("RGBA", (cell_w * cols, top + rows * (cell_h + 34)), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    n_nb = len(list(OUT.glob("nbpixel_*.png")))
    d.text((10, 8), f"1-{n_nb}: nb-pixel generate (Nano Banana 2.1, grid hint 48x48).  "
                    f"{n_nb + 1}-{len(pics) - 1}: PixelLab Pixen alone, 96 px canvas.", fill="white", font=font)
    d.text((10, 34), "Each at the size it came out, x3, not resampled. Last: the old east.", fill="white", font=font)
    for k, (label, im) in enumerate(pics):
        x, y = (k % cols) * cell_w, top + (k // cols) * (cell_h + 34)
        big = im.resize((im.width * S, im.height * S), Image.NEAREST)
        out.alpha_composite(big, (x + (cell_w - big.width) // 2, y + 30 + cell_h - PAD // 2 - big.height))
        d.text((x + 10, y + 4), f"{label}   ({im.width}x{im.height} px)", fill="yellow", font=font)
    p = HERE / "previews" / "megabeast_side_masters_2.png"
    out.save(p)
    print(p, out.size)


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    n = int(sys.argv[2]) if len(sys.argv) > 2 else 4
    {"nbpixel": lambda: nbpixel(n), "pixen": lambda: pixen(n), "sheet": sheet}[cmd]()
