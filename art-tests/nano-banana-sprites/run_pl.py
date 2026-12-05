#!/usr/bin/env python3
"""PixelLab calls for the revised plan (step 3), starting with the Dinosaur gate:
facings from text (L1), facings from the Nano Banana master (L2), then its walk (L3).

    python run_pl.py master dinosaur P1_dinosaur_1   # master PNG for L2, from work/extract/
    python run_pl.py l1 dinosaur
    python run_pl.py l2 dinosaur
    python run_pl.py walk dinosaur l1|l2 MODE [DIRECTION ...]   # MODE: v3 | pixminimax-walking
    python run_pl.py fetch dinosaur l1|l2                       # download the character's ZIP

Everything returned goes to raw/pixellab/<unit>_<route>/; character ids are kept in
raw/pixellab/ids.json. The key is read by pl.py from the environment and never printed.
"""
from __future__ import annotations

import base64
import io
import json
import sys
import urllib.request
from pathlib import Path

import numpy as np
from PIL import Image

import pl

HERE = Path(__file__).resolve().parent
RAW = HERE / "raw" / "pixellab"
IDS = RAW / "ids.json"
MASTERS = HERE / "work" / "masters"
SIZE = 96
DIRS8 = ["south", "south-east", "east", "north-east", "north", "north-west", "west", "south-west"]

# The [U] texts, without the Nano Banana camera and style blocks (PixelLab has fields for
# view, outline and detail, and draws on transparency).
DESC = {
    "megabeast": ("a huge six-legged armoured beast, low and wide like a rhinoceros crossed with a beetle, with thick "
                  "overlapping bone-white plates on its back, a crest of glowing violet crystal spines and two great "
                  "curved tusks; a saturated pure blue stripe along its back plates, no other blue anywhere"),
    "dinosaur": ("an armoured tyrant dinosaur: a huge two-legged predator with its heavy tail held level, olive-green "
                 "scaly hide, riveted brass armour plates on its skull and back, and a small lightning cannon mounted "
                 "on its shoulders; saturated pure blue banner cloths hang from the armour, no other blue anywhere"),
    "airship": ("a gunship airship: a cigar-shaped ribbed canvas balloon with a wooden gondola slung beneath it, two "
                "spinning propellers at the back and a cannon at the front; a broad saturated pure blue stripe around "
                "the balloon, no other blue anywhere"),
}
MOTION = {
    "megabeast": "walking in place, its six legs moving in a natural alternating gait",
    "dinosaur": "walking in place, legs alternating, tail swaying for balance",
    "airship": "hovering in place, bobbing gently up and down, propellers spinning",
}
TEMPLATE = {"megabeast": "custom", "dinosaur": "mannequin", "airship": "custom"}


def ids() -> dict:
    return json.loads(IDS.read_text()) if IDS.exists() else {}


def save_ids(d: dict) -> None:
    RAW.mkdir(parents=True, exist_ok=True)
    IDS.write_text(json.dumps(d, indent=1))


def to_img(x) -> Image.Image:
    if isinstance(x, dict) and x.get("base64"):
        return Image.open(io.BytesIO(base64.b64decode(x["base64"]))).convert("RGBA")
    url = x["url"] if isinstance(x, dict) else x
    return Image.open(io.BytesIO(urllib.request.urlopen(url, timeout=60).read())).convert("RGBA")


def make_master(unit: str, stem: str) -> Path:
    """The picked Nano Banana master: quantized to at most 24 colours plus the team blue
    (blue kept apart so it isn't merged into the outline), on a SIZE x SIZE canvas with
    its feet 80% down. A unit 1-2 px too wide loses its outermost columns (noted)."""
    a = np.asarray(Image.open(HERE / "work" / "extract" / f"{stem}.png").convert("RGBA")).copy()
    op = a[..., 3] > 128
    a[~op] = 0
    h, w = a.shape[:2]
    cut = max(0, w - SIZE)
    if cut:
        a = a[:, cut // 2: w - (cut - cut // 2)]
        op = op[:, cut // 2: w - (cut - cut // 2)]
        h, w = a.shape[:2]
    rgb = Image.fromarray(a[..., :3])
    q = np.asarray(rgb.quantize(28, method=Image.Quantize.MEDIANCUT, kmeans=3, dither=Image.Dither.NONE)
                   .convert("RGB"))
    out = np.zeros((SIZE, SIZE, 4), np.uint8)
    x0, y0 = (SIZE - w) // 2, max(0, round(0.8 * SIZE) - h)
    if unit == "airship":
        y0 = (SIZE - h) // 2
    out[y0:y0 + h, x0:x0 + w, :3] = q
    out[y0:y0 + h, x0:x0 + w, 3] = np.where(op, 255, 0)
    MASTERS.mkdir(parents=True, exist_ok=True)
    p = MASTERS / f"{unit}.png"
    Image.fromarray(out, "RGBA").save(p)
    d = ids(); d.setdefault(unit, {})["master"] = {"stem": stem, "cut_cols": cut,
                                                  "colours": int(len(np.unique(q[op], axis=0)))}
    save_ids(d)
    print(p, "cut", cut, "colours", d[unit]["master"]["colours"])
    return p


def l1(unit: str) -> None:
    body = {"description": DESC[unit], "image_size": {"width": SIZE, "height": SIZE}, "view": "high top-down",
            "template_id": TEMPLATE[unit], "name": f"{unit} L1 (text)", "no_background": True,
            "outline": "single color black outline", "detail": "high detail"}
    r = pl.post("/create-character-v3", body, estimate=3, tag=f"L1_{unit}")
    print("usage", r.get("usage"), "character", r["character_id"])
    j = pl.wait(r["background_job_id"])
    d = ids(); d.setdefault(unit, {})["l1"] = {"character_id": r["character_id"], "usage": r.get("usage"),
                                              "job_usage": j.get("usage")}
    save_ids(d)
    fetch(unit, "l1")


def l2(unit: str) -> None:
    """Rotate the SE-facing master into 8 views, then import the 8 views as a character
    (every direction supplied, so the import itself generates nothing)."""
    master = MASTERS / f"{unit}.png"
    body = {"first_frame": pl.b64(master), "first_frame_direction": "south-east", "description": DESC[unit],
            "no_background": True}
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag=f"L2_rotate_{unit}")
    j = pl.wait(r["background_job_id"])
    imgs = j["last_response"]["images"]
    order = DIRS8[1:] + DIRS8[:1]  # clockwise from south-east
    folder = RAW / f"{unit}_l2" / "rotate"
    folder.mkdir(parents=True, exist_ok=True)
    views = {}
    for name, x in zip(order, imgs):
        im = to_img(x)
        im.save(folder / f"{name}.png")
        views[name] = im
    side = max(max(im.size) for im in views.values())
    def pad(im):
        c = Image.new("RGBA", (side, side), (0, 0, 0, 0)); c.paste(im, ((side - im.width) // 2, (side - im.height) // 2)); return c
    def enc(im):
        b = io.BytesIO(); pad(im).save(b, "PNG"); return {"type": "base64", "base64": base64.b64encode(b.getvalue()).decode(), "format": "png"}
    body2 = {"description": DESC[unit], "reference_image": enc(views["south"]),
             "direction_images": {k: enc(v) for k, v in views.items() if k != "south"},
             "view": "high top-down", "template_id": TEMPLATE[unit], "name": f"{unit} L2 (from Nano Banana master)",
             "no_background": True}
    r2 = pl.post("/create-character-v3", body2, estimate=1, tag=f"L2_import_{unit}")
    j2 = pl.wait(r2["background_job_id"])
    d = ids(); d.setdefault(unit, {})["l2"] = {"character_id": r2["character_id"], "rotate_usage": r.get("usage"),
                                              "rotate_job_usage": j.get("usage"), "import_usage": r2.get("usage"),
                                              "import_job_usage": j2.get("usage"), "view_px": side}
    save_ids(d)
    fetch(unit, "l2")


def walk(unit: str, route: str, mode: str, directions: list[str]) -> None:
    cid = ids()[unit][route]["character_id"]
    body = {"character_id": cid, "directions": directions or ["south-east"]}
    if mode == "v3":
        body |= {"mode": "v3", "action_description": MOTION[unit], "frame_count": 8, "keep_first_frame": False,
                 "animation_name": f"walk v3"}
    elif mode == "pixminimax-walking":
        body |= {"mode": "pixminimax", "template_action": "walking",
                 "animation_name": "walk pixminimax template"}
    else:
        raise SystemExit(f"unknown mode {mode}")
    r = pl.post("/characters/animations", body, estimate=4 * len(body["directions"]), tag=f"L3_{unit}_{route}_{mode}")
    print("animation", r.get("animation_group_id"), r.get("directions"), r.get("note"))
    jobs = [pl.wait(jid) for jid in r["background_job_ids"]]
    d = ids(); d[unit][route].setdefault("walks", []).append(
        {"mode": mode, "animation_group_id": r.get("animation_group_id"), "directions": r.get("directions"),
         "job_usage": [j.get("usage") for j in jobs]})
    save_ids(d)
    fetch(unit, route)


def fetch(unit: str, route: str) -> None:
    cid = ids()[unit][route]["character_id"]
    folder = pl.save_zip(cid, RAW / f"{unit}_{route}" / "zip")
    print("saved", folder, sorted(p.name for p in folder.rglob("*") if p.is_dir())[:20])
    print(f"PixelLab used so far: ${pl.used():.3f} (~{pl.used() / pl.USD_PER_GEN:.0f} generations)")


if __name__ == "__main__":
    cmd, unit, *rest = sys.argv[1:]
    {"master": lambda: make_master(unit, rest[0]), "l1": lambda: l1(unit), "l2": lambda: l2(unit),
     "walk": lambda: walk(unit, rest[0], rest[1], rest[2:]), "fetch": lambda: fetch(unit, rest[0])}[cmd]()
