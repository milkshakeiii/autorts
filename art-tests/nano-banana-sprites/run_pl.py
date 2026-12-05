#!/usr/bin/env python3
"""PixelLab calls for the revised plan (step 3), starting with the Dinosaur gate:
facings from text (L1), facings from the Nano Banana master (L2), then its walk (L3).

    python run_pl.py master dinosaur P1_dinosaur_1   # master PNG for L2, from work/extract/
    python run_pl.py l1 dinosaur
    python run_pl.py l2 dinosaur
    python run_pl.py animate dinosaur l1|l2 KIND MODE [DIRECTION ...]  # KIND walk|attack|death; MODE v3|pixminimax|pixminimax-walking
    python run_pl.py batch                                      # everything after the gate (see plan_batch)
    python run_pl.py fetch dinosaur l1|l2                       # download the character's ZIP

Everything returned goes to raw/pixellab/<unit>_<route>/; character ids are kept in
raw/pixellab/ids.json. The key is read by pl.py from the environment and never printed.
"""
from __future__ import annotations

import base64
import io
import json
import sys
import threading
import time
import urllib.request
from concurrent.futures import ThreadPoolExecutor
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
ATTACK = {
    "megabeast": "rear back, lunge, gore with the tusks, recover",
    "dinosaur": "brace, the cannon charges with a yellow glow, a yellow-white lightning bolt fires forward, recoil",
    "airship": "aim, the cannon fires with a flash and smoke, recoil, settle",
}
DEATH = {
    "megabeast": "struck, legs buckle, collapse, on its side, plates crack, a heap of plates and crystal",
    "dinosaur": "struck, roars, staggers, falls, on the ground, armour scattered",
    "airship": ("hit with a burst of flame, the balloon tears, tilting, falling, breaking apart, smoking wreckage on "
                "the ground"),
}
KINDS = {"walk": (MOTION, 8), "attack": (ATTACK, 4), "death": (DEATH, 6)}
TEMPLATE = {"megabeast": "custom", "dinosaur": "mannequin", "airship": "custom"}
LOCK = threading.Lock()


def ids() -> dict:
    return json.loads(IDS.read_text()) if IDS.exists() else {}


def update_ids(fn) -> dict:
    """Read-modify-write raw/pixellab/ids.json under a lock (threads share it)."""
    with LOCK:
        d = ids()
        fn(d)
        save_ids(d)
        return d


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
    # magenta fringe left from the keyed backdrop (strict, so violet crystals are kept)
    r, g, bl = (a[..., i].astype(int) for i in range(3))
    fringe = op & (r > 200) & (bl > 200) & (g < 100) & (abs(r - bl) < 50)
    op &= ~fringe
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
    d = ids(); d.setdefault(unit, {})["master"] = {"stem": stem, "cut_cols": cut, "fringe_px": int(fringe.sum()),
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


def anim_body(unit: str, kind: str, mode: str) -> dict:
    text, n = KINDS[kind][0][unit], KINDS[kind][1]
    if mode == "v3":
        return {"mode": "v3", "action_description": text, "frame_count": n, "keep_first_frame": False}
    if mode == "pixminimax-walking":  # PixelLab's own walk, written per direction from the action
        return {"mode": "pixminimax", "template_action": "walking"}
    if mode == "pixminimax":  # custom text; frame counts are multiples of 4
        return {"mode": "pixminimax", "action_description": text, "frame_count": 4 * round(n / 4)}
    raise SystemExit(f"unknown mode {mode}")


def animate(unit: str, route: str, kind: str, mode: str, directions: list[str]) -> str:
    """One animation (kind + mode) of one character, for the directions it doesn't have
    yet, all in one animation group. PixelLab accepts only as many directions per request
    as the account has free job slots, so this submits, waits and repeats until done."""
    key = f"{kind}_{mode}"
    out = []
    for _round in range(12):
        with LOCK:
            ent = ids()[unit][route]
        cid = ent["character_id"]
        g = ent.get("groups", {}).get(key, {})
        failed = set(g.get("failed", []))
        todo = [d for d in directions if d not in g.get("done", []) and d not in failed]
        if not todo:
            break
        body = {"character_id": cid, "directions": todo, "animation_name": key, **anim_body(unit, kind, mode)}
        if g.get("animation_group_id"):
            body["animation_group_id"] = g["animation_group_id"]
        for attempt in range(60):  # wait out a full queue
            try:
                r = pl.post("/characters/animations", body, estimate=2 * len(todo), tag=f"{unit}_{route}_{key}")
                break
            except RuntimeError as e:
                if "HTTP 429" not in str(e) or attempt == 59:
                    raise
                time.sleep(30)
        def note(d, r=r):
            e = d[unit][route].setdefault("groups", {}).setdefault(key, {"done": []})
            e["animation_group_id"] = r.get("animation_group_id") or e.get("animation_group_id")
            e.setdefault("jobs", []).append({"directions": r.get("directions"), "job_ids": r.get("background_job_ids")})
        update_ids(note)
        for d_, jid in zip(r.get("directions", todo), r["background_job_ids"]):
            try:
                j = pl.wait(jid, every=10, limit=1800)
                def ok(d, d_=d_, j=j):
                    e = d[unit][route]["groups"][key]
                    e["done"] = sorted(set(e["done"]) | {d_})
                    e.setdefault("usage", {})[d_] = j.get("usage")
                update_ids(ok)
                out.append(d_)
            except RuntimeError as err:
                def bad(d, d_=d_):
                    e = d[unit][route]["groups"][key]
                    e["failed"] = sorted(set(e.get("failed", [])) | {d_})
                update_ids(bad)
                out.append(f"{d_} FAILED ({str(err)[:200]})")
    return f"{unit} {route} {key}: {out}"


def migrate_gate() -> None:
    """The gate's walks were recorded as a list; file them as animation groups."""
    def fix(d):
        for unit, v in d.items():
            for route, e in v.items():
                if isinstance(e, dict) and "walks" in e:
                    for w in e.pop("walks"):
                        g = e.setdefault("groups", {}).setdefault(f"walk_{w['mode']}", {"done": []})
                        g["animation_group_id"] = w["animation_group_id"]
                        g["done"] = sorted(set(g["done"]) | set(w["directions"]))
    update_ids(fix)


def plan_batch() -> list[tuple]:
    """Route C (L2) gets everything in all 8 directions; route B (L1) one lower-right v3 walk."""
    jobs = []
    for unit in ("megabeast", "dinosaur", "airship"):
        walk2 = "pixminimax" if unit == "airship" else "pixminimax-walking"
        for kind, mode in (("walk", "v3"), ("walk", walk2), ("attack", "v3"), ("death", "v3")):
            jobs.append((unit, "l2", kind, mode, DIRS8))
        jobs.append((unit, "l1", "walk", "v3", ["south-east"]))
    return jobs


def batch(workers: int = 4) -> None:
    migrate_gate()
    with ThreadPoolExecutor(workers) as ex:
        for line in ex.map(lambda j: _safe(animate, *j), plan_batch()):
            print(line, flush=True)
    for unit in ("megabeast", "dinosaur", "airship"):
        for route in ("l1", "l2"):
            fetch(unit, route)


def _safe(fn, *a):
    try:
        return fn(*a)
    except BaseException as e:  # noqa: BLE001  keep the other jobs going; SystemExit from the budget guard too
        return f"{a[:4]} FAILED: {e}"


def fetch(unit: str, route: str) -> None:
    cid = ids()[unit][route]["character_id"]
    folder = pl.save_zip(cid, RAW / f"{unit}_{route}" / "zip")
    print("saved", folder, sorted(p.name for p in folder.rglob("*") if p.is_dir())[:20])
    print(f"PixelLab used so far: ${pl.used():.3f} (~{pl.used() / pl.USD_PER_GEN:.0f} generations)")


if __name__ == "__main__":
    if sys.argv[1:2] == ["batch"]:
        batch()
        sys.exit(0)
    cmd, unit, *rest = sys.argv[1:]
    {"master": lambda: make_master(unit, rest[0]), "l1": lambda: l1(unit), "l2": lambda: l2(unit),
     "animate": lambda: print(animate(unit, rest[0], rest[1], rest[2], rest[3:] or DIRS8)),
     "fetch": lambda: fetch(unit, rest[0])}[cmd]()
