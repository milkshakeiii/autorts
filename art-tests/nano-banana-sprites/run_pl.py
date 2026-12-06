#!/usr/bin/env python3
"""PixelLab calls for the revised plan (step 3), starting with the Dinosaur gate:
facings from text (L1), facings from the Nano Banana master (L2), then its walk (L3).

    python run_pl.py master dinosaur P1_dinosaur_1   # master PNG for L2, from work/extract/
    python run_pl.py l1 dinosaur
    python run_pl.py l2 dinosaur
    python run_pl.py animate dinosaur l1|l2 KIND MODE [DIRECTION ...]  # KIND walk|attack|death; MODE v3|pixminimax|pixminimax-walking
    python run_pl.py batch                                      # everything after the gate (see plan_batch)
    python run_pl.py reroll                                     # what Henry circled (see plan_reroll)
    python run_pl.py small                                      # SMALL_SWIM_CLIMB.md: the 32 px scout, swim, climb
    python run_pl.py small2                                     # its second round: jumps, a melee reroll, a boat
    python run_pl.py crystal                                    # the rigged Megabeast's crystal shot (ranged attack)
    python run_pl.py se death                                   # the rigged Megabeast's death
    python run_pl.py se work                                    # the rigged Megabeast's work: digs with its tusks
    python run_pl.py se special                                 # its special: the crest flares
    python run_pl.py facings_ns dinosaur [2]                    # redraw its north and south facings only (2: north again)
    python run_pl.py anims_ns dinosaur                          # then its walk and jump facing north and south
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
# Rerolls of what Henry circled (2026-12-04). He didn't say what was wrong; these texts
# target what the stills show (Claude's read): the Megabeast's attack barely moves, the
# Dinosaur's flash comes from the ground instead of its cannon, the Airship's attack sparkles
# at its tail, the Dinosaur's death adds cyan lightning, the Airship's death jumps from a
# white fireball to wreckage. Effects are kept small: projectiles are separate sprites.
ATTACK2 = {
    "megabeast": ("a heavy tusk attack: pulls its head back, then lunges its whole body forward and thrusts its "
                  "tusks up and forward, then steps back to the starting pose; legs stay planted; no effects"),
    "dinosaur": ("fires the cannon on its shoulders: braces with legs planted, the shoulder cannon glows yellow, "
                 "a short yellow-white spark flashes at the cannon's muzzle, the body jolts back from the recoil, "
                 "then returns to the starting pose; the flash is at the shoulder cannon, nothing on the ground"),
    "airship": ("fires the cannon at the front of the gondola: a small orange muzzle flash and a puff of grey smoke "
                "at the front cannon, the whole airship rocks back slightly from the recoil, then settles; "
                "propellers keep spinning; no sparkles"),
}
DEATH2 = {
    "dinosaur": ("dies: struck hard, rears its head and roars, staggers sideways, falls over onto its side and lies "
                 "still on the ground, armour plates knocked loose; it keeps its shape and colours; no lightning, "
                 "no glow"),
    "airship": ("is destroyed: flames break out on the balloon, the fire spreads and the balloon tears open and "
                "sags, the airship tilts nose-down and sinks, the gondola hits the ground and breaks into smoking "
                "wreckage"),
}
REDO = {"attack": (ATTACK2, 8), "death": (DEATH2, 8)}

# The small-size, swimming and climbing test (SMALL_SWIM_CLIMB.md). A neutral test unit:
# test units don't set the art direction.
DESC["scout"] = ("a small frog-like amphibian scout standing upright on two legs, green skin with a pale belly, "
                 "big round eyes, a short spear and a leather satchel, and a saturated pure blue sash across its "
                 "chest, no other blue anywhere")
MOTION["scout"] = "walking, legs alternating, arms swinging"
DEATH["scout"] = "struck, staggers back, falls over onto its back and lies still on the ground"
SWIM = {
    "scout": ("swimming in water: only its head, shoulders and back show above the water surface, the rest is "
              "hidden under the water, arms paddling, small ripples around it"),
    "dinosaur": ("swimming in water: only its head, the top of its back armour and the top of its tail show above "
                 "the water surface, the rest is hidden under the water, small ripples around it"),
}
CLIMB = {
    "scout": ("climbing a steep rock cliff face, clinging to the rock with hands and feet, pulling itself along "
              "hand over hand"),
    "dinosaur": ("climbing a steep rock cliff face, gripping the rock with its claws, hauling its heavy body "
                 "along, tail held out for balance"),
}
MELEE = {"scout": "jabs its spear forward, then pulls it back to the starting pose"}
WORK = {"scout": ("crouches and works with its hands at something on the ground in front of it, as when building, "
                  "gathering or repairing, then straightens up")}
KINDS.update({"swim": (SWIM, 8), "climb": (CLIMB, 8), "melee": (MELEE, 8), "work": (WORK, 8)})
SIZES = {"scout": 32}

# Second round, after Henry's look (SMALL_SWIM_CLIMB.md). Cliffs are one tile tall, so a
# jump made in place may do for climbing: the game moves the sprite along the arc. Swimming
# failed at both sizes; Henry suggests units turn into boats on water, as in Civilization.
JUMP = {
    "scout": ("jumps in place: crouches, springs up high with its legs tucked, then lands and straightens up; "
              "it stays on the same spot"),
    "dinosaur": ("jumps in place: crouches low on its legs, springs up, then lands heavily and straightens up; "
                 "it stays on the same spot"),
}
MELEE2 = {"scout": ("a long spear thrust: steps forward and thrusts its spear far out in front of it with both "
                    "hands, then pulls it back to the starting pose")}
REDO["melee"] = (MELEE2, 8)
KINDS["jump"] = (JUMP, 8)
DESC["boat"] = ("a small wooden rowboat seen from above, with a short mast and a small saturated pure blue sail, "
                "two oars resting on its sides, no one aboard, no other blue anywhere")
SWIM["boat"] = "floating on calm water, bobbing gently up and down, the sail swaying slightly"
SIZES["boat"] = 32
DIRS5 = ["south", "south-east", "east", "north-east", "north"]  # the west side is mirrored in the previews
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
    size = SIZES.get(unit, SIZE)
    body = {"description": DESC[unit], "image_size": {"width": size, "height": size}, "view": "high top-down",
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


def anim_body(unit: str, kind: str, mode: str, tag: str = "") -> dict:
    texts, n = REDO[kind] if tag and kind in REDO else KINDS[kind]
    text = texts[unit]
    if mode == "v3":
        return {"mode": "v3", "action_description": text, "frame_count": n, "keep_first_frame": False}
    if mode == "pixminimax-walking":  # PixelLab's own walk, written per direction from the action
        return {"mode": "pixminimax", "template_action": "walking"}
    if mode == "pixminimax":  # custom text; frame counts are multiples of 4
        body = {"mode": "pixminimax", "action_description": text, "frame_count": 4 * round(n / 4)}
        if tag or unit in SIZES or unit == "megabeast_se" or kind in ("swim", "climb", "melee", "work", "jump", "ranged"):
            body["keep_first_frame"] = False  # the first runs left the reference pose in as frame 0
        return body
    raise SystemExit(f"unknown mode {mode}")


def animate(unit: str, route: str, kind: str, mode: str, directions: list[str], tag: str = "",
            start: dict | None = None) -> str:
    """One animation (kind + mode) of one character, for the directions it doesn't have
    yet, all in one animation group. PixelLab accepts only as many directions per request
    as the account has free job slots, so this submits, waits and repeats until done.
    A tag (r2, r3) makes a new animation: a reroll, kept beside the first one. `start` maps a
    direction to a PNG to start from instead of the character's own facing; PixelLab takes
    one direction per request then."""
    key = f"{kind}_{mode}" + (f"_{tag}" if tag else "")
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
        if start:
            todo = todo[:1]
        body = {"character_id": cid, "directions": todo, "animation_name": key, **anim_body(unit, kind, mode, tag)}
        if start:
            body["custom_start_frame"] = pl.b64(start[todo[0]])
        if g.get("animation_group_id"):
            body["animation_group_id"] = g["animation_group_id"]
        for attempt in range(60):  # wait out a full queue
            try:
                per = 1 if mode.startswith("pixminimax") else 2  # PixMiniMax: 1 a direction (RESULTS.md)
                r = pl.post("/characters/animations", body, estimate=per * len(todo), tag=f"{unit}_{route}_{key}")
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


def plan_reroll() -> list[tuple]:
    """What Henry circled: the three attacks and two deaths, each in all 8 directions in
    two engines (v3 and PixMiniMax, both from the new texts), then two fresh tries of the
    Megabeast's template walk facing north-west and south-west. Attacks first, so the
    budget guard would stop the least important ones."""
    jobs = []
    for unit, kind in [("megabeast", "attack"), ("dinosaur", "attack"), ("airship", "attack"),
                       ("dinosaur", "death"), ("airship", "death")]:
        for mode in ("v3", "pixminimax"):
            jobs.append((unit, "l2", kind, mode, DIRS8, "r2"))
    for tag in ("r2", "r3"):
        jobs.append(("megabeast", "l2", "walk", "pixminimax-walking", ["north-west", "south-west"], tag))
    return jobs


def reroll(workers: int = 4) -> None:
    with ThreadPoolExecutor(workers) as ex:
        for line in ex.map(lambda j: _safe(animate, *j), plan_reroll()):
            print(line, flush=True)
    for unit in ("megabeast", "dinosaur", "airship"):
        fetch(unit, "l2")


TEMPLATE["scout"] = "mannequin"
TEMPLATE["boat"] = "custom"


def plan_small() -> list[tuple]:
    """The scout's animations, then swimming and climbing for the Dinosaur (route C), all
    PixMiniMax, in the 5 directions that aren't mirrored."""
    jobs = [("scout", "l1", "walk", "pixminimax-walking", DIRS5)]
    jobs += [("scout", "l1", k, "pixminimax", DIRS5) for k in ("swim", "climb", "melee", "work", "death")]
    jobs += [("dinosaur", "l2", k, "pixminimax", DIRS5) for k in ("swim", "climb")]
    return jobs


def small(workers: int = 4) -> None:
    if "scout" not in ids() or "l1" not in ids()["scout"]:
        l1("scout")
    with ThreadPoolExecutor(workers) as ex:
        for line in ex.map(lambda j: _safe(animate, *j), plan_small()):
            print(line, flush=True)
    fetch("scout", "l1")
    fetch("dinosaur", "l2")


def plan_small2() -> list[tuple]:
    return [("scout", "l1", "melee", "pixminimax", DIRS5, "r2"),
            ("scout", "l1", "jump", "pixminimax", DIRS5),
            ("dinosaur", "l2", "jump", "pixminimax", DIRS5),
            ("boat", "l1", "swim", "pixminimax", DIRS5)]


def small2(workers: int = 4) -> None:
    if "boat" not in ids() or "l1" not in ids()["boat"]:
        l1("boat")
    with ThreadPoolExecutor(workers) as ex:
        for line in ex.map(lambda j: _safe(animate, *j), plan_small2()):
            print(line, flush=True)
    for unit, route in (("scout", "l1"), ("dinosaur", "l2"), ("boat", "l1")):
        fetch(unit, route)


# Third round (2026-12-05), after Henry watched the jumps on the mock cliff: the Dinosaur
# "faces not-south and not-north". Its route-C facings for north and south are turned about
# 45 degrees (north looks up-left, south down-left), and its walks and jumps inherit that.
# Redraw only those two facings, keeping the six others as they are, then remake its walk
# and jump facing north and south from the new facings.
FACING_HINT = (" Facing north it is seen straight from behind, its tail pointing straight down toward the viewer. "
               "Facing south it is seen straight from the front, its head toward the viewer and its tail straight "
               "behind it.")


def facings_ns(unit: str, second: bool = False) -> None:
    """First try: north and south redrawn, the other six kept. Second try (north still turned
    after the first): north alone, from the first try's straight south plus the six others."""
    src = RAW / f"{unit}_l2" / "rotate"
    keep = {d: src / f"{d}.png" for d in ["east", "north-east", "north-west", "west", "south-west"]}
    first, first_dir, name = src / "south-east.png", "south-east", "rotate_ns"
    if second:
        keep["south-east"] = src / "south-east.png"
        first, first_dir, name = RAW / f"{unit}_l2" / "rotate_ns" / "south.png", "south", "rotate_ns2"
    body = {"first_frame": pl.b64(first), "first_frame_direction": first_dir,
            "direction_images": {d: pl.b64(p) for d, p in keep.items()}, "view": "high top-down",
            "description": DESC[unit] + FACING_HINT, "no_background": True}
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag=f"L2_{name}_{unit}")
    j = pl.wait(r["background_job_id"])
    out = RAW / f"{unit}_l2" / name
    out.mkdir(parents=True, exist_ok=True)
    i0 = DIRS8.index(first_dir)
    for d, x in zip(DIRS8[i0:] + DIRS8[:i0], j["last_response"]["images"]):
        to_img(x).save(out / f"{d}.png")
    update_ids(lambda d: d[unit]["l2"].update({f"{name}_usage": r.get("usage"), f"{name}_job_usage": j.get("usage")}))
    print("saved", out, "usage", r.get("usage"), j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def rotate_north(unit: str) -> None:
    """Third try at north: PixelLab's single-image turn, from the straight south. It takes
    only 16, 32, 64 or 128 px canvases, so the 96 px facing is padded to 128 and cut back."""
    src = Image.open(RAW / f"{unit}_l2" / "rotate_ns" / "south.png").convert("RGBA")
    pad = Image.new("RGBA", (128, 128), (0, 0, 0, 0))
    pad.paste(src, (16, 16))
    b = io.BytesIO(); pad.save(b, "PNG")
    body = {"from_image": {"type": "base64", "base64": base64.b64encode(b.getvalue()).decode(), "format": "png"},
            "image_size": {"width": 128, "height": 128}, "from_direction": "south", "to_direction": "north",
            "from_view": "high top-down", "to_view": "high top-down"}
    r = pl.post("/rotate", body, estimate=2, tag=f"L2_rotate_north_{unit}")
    if r.get("background_job_id"):
        r = pl.wait(r["background_job_id"])["last_response"]
    x = r.get("image") or (r.get("images") or [None])[0]
    out = RAW / f"{unit}_l2" / "rotate_ns3"
    out.mkdir(parents=True, exist_ok=True)
    im = to_img(x)
    im.save(out / "north_128.png")
    im.crop((16, 16, 112, 112)).save(out / "north.png")
    print("saved", out, "usage", r.get("usage"), "keys", sorted(r.keys()))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def import_ns(unit: str) -> None:
    """A copy of the route-C character with the straight north and south as its facings (the
    six others as before): PixelLab's walking template animates a character's own facings and
    takes no custom start frame. Every direction is supplied, so nothing is generated."""
    src = RAW / f"{unit}_l2" / "rotate"
    views = {d: Image.open(src / f"{d}.png").convert("RGBA") for d in DIRS8}
    views["south"] = Image.open(RAW / f"{unit}_l2" / "rotate_ns" / "south.png").convert("RGBA")
    views["north"] = Image.open(RAW / f"{unit}_l2" / "rotate_ns3" / "north.png").convert("RGBA")
    def enc(im):
        b = io.BytesIO(); im.save(b, "PNG")
        return {"type": "base64", "base64": base64.b64encode(b.getvalue()).decode(), "format": "png"}
    body = {"description": DESC[unit], "reference_image": enc(views["south"]),
            "direction_images": {k: enc(v) for k, v in views.items() if k != "south"},
            "view": "high top-down", "template_id": TEMPLATE[unit],
            "name": f"{unit} L2 with straight north and south", "no_background": True}
    r = pl.post("/create-character-v3", body, estimate=2, tag=f"L2ns_import_{unit}")
    j = pl.wait(r["background_job_id"])
    d = ids(); d[unit]["l2ns"] = {"character_id": r["character_id"], "import_usage": r.get("usage"),
                                  "import_job_usage": j.get("usage"), "view_px": 96}
    save_ids(d)
    print("imported", r["character_id"], r.get("usage"), j.get("usage"))


def anims_ns(unit: str, workers: int = 4) -> None:
    # south from the first try; north from the single-image turn (the two 8-direction tries
    # still faced north-east)
    start = {"south": RAW / f"{unit}_l2" / "rotate_ns" / "south.png",
             "north": RAW / f"{unit}_l2" / "rotate_ns3" / "north.png"}
    if "l2ns" not in ids()[unit]:
        import_ns(unit)
    jobs = [(unit, "l2ns", "walk", "pixminimax-walking", ["north", "south"]),
            (unit, "l2", "jump", "pixminimax", ["north", "south"], "r2", start)]
    with ThreadPoolExecutor(workers) as ex:
        for line in ex.map(lambda j: _safe(animate, *j), jobs):
            print(line, flush=True)
    fetch(unit, "l2")
    fetch(unit, "l2ns")


def batch(workers: int = 4) -> None:
    migrate_gate()
    with ThreadPoolExecutor(workers) as ex:
        for line in ex.map(lambda j: _safe(animate, *j), plan_batch()):
            print(line, flush=True)
    for unit in ("megabeast", "dinosaur", "airship"):
        for route in ("l1", "l2"):
            fetch(unit, route)


# The rigged Megabeast's ranged attack. Henry (2026-12-06): "We could just have the biggest
# crystal shine or pop, disappear, and grow back. Combined with a projectile and maybe a little
# surge that should look fine I think as long as it works for every angle." Then: "Try it from
# the text and we'll see". PixMiniMax draws it from text, starting from the standing pictures
# rig3d.py's walk starts from, on a copy of the rigged Megabeast imported from them. The
# projectile is a sprite of its own, so the text leaves it out.
SE_STANCE = RAW / "megabeast_se" / "stance"
DESC["megabeast_se"] = (
    "a huge armoured beast, low and wide: a broad domed shell of thick overlapping bone-white plates, segmented "
    "like a giant beetle's back, a crest of glowing violet crystal spines along the shell, and a heavy armoured head "
    "with two great curved tusks. It has exactly six legs, three on each side: a front pair, a middle pair and a "
    "hind pair, evenly spaced along the body. The legs are thick, short and stubby like a tortoise's or an "
    "elephant's. It has no tail. Team-colour part: a stripe along its back plates, saturated pure blue; no other "
    "blue anywhere.")
TEMPLATE["megabeast_se"] = "custom"
RANGED = {"megabeast_se": (
    "fires a crystal from its back: the tallest violet crystal on its back glows bright, bursts in a small flash and "
    "vanishes, the body surges forward slightly, then the crystal grows back out of the shell to full size and the "
    "body returns to the starting pose; legs stay planted; it stays on the same spot; only that one crystal changes; "
    "no projectile, no other effects")}
KINDS["ranged"] = (RANGED, 8)
# Then its death, as the next animation to try from text. Henry, on the crystal shot: "overall
# these seem totally acceptable … let's just put them in and see if the next animation works
# equally well (work? death?)". The first Megabeast's death passed his eye without a reroll.
DEATH["megabeast_se"] = (
    "dies: struck hard, its six legs buckle and it collapses onto its belly, then slumps over onto its side and lies "
    "still on the ground, back plates cracked and the violet crystals on its back broken and dark; it keeps its shape "
    "and colours; no lightning, no glow, no blood")
# Then its work (building, gathering, repairing). Asked how it should look, Henry picked
# Claude's first idea: "Digs with its tusks". It loops while the unit works.
WORK["megabeast_se"] = (
    "works the ground with its tusks, as when building, gathering or repairing: lowers its head and digs its tusks "
    "into the ground in front of it, scrapes and prods twice, then raises its head back to the starting pose; legs "
    "stay planted; it stays on the same spot; the crystals on its back stay still; no other effects")

# Then its special. Asked "okay on to attack animations?", Claude proposed the gore for its
# melee attack, on the rig, and for its special the crest flaring, from text: it moves only
# the crystals and the body, not the head, which text animations make parts up for. Henry:
# "Crest-flare special".
SPECIAL = {"megabeast_se": (
    "uses its special power: braces itself, its body sinking slightly, and the whole crest of violet crystal spines "
    "along its back flares up, glowing bright violet and growing taller, pulses once with violet light, then dims "
    "and shrinks back to normal size as the body rises back to the starting pose; legs stay planted; it stays on "
    "the same spot; its head and tusks stay still; only the crystals glow; no projectile, no other effects")}
KINDS["special"] = (SPECIAL, 8)


def import_se() -> None:
    """Import the rigged Megabeast's 8 standing pictures as a character: every direction is
    supplied, so the import draws nothing."""
    unit = "megabeast_se"
    body = {"description": DESC[unit], "reference_image": pl.b64(SE_STANCE / "south.png"),
            "direction_images": {d: pl.b64(SE_STANCE / f"{d}.png") for d in DIRS8 if d != "south"},
            "view": "high top-down", "template_id": TEMPLATE[unit], "name": "megabeast rigged (standing pictures)",
            "no_background": True}
    r = pl.post("/create-character-v3", body, estimate=1, tag="se_import_megabeast")
    j = pl.wait(r["background_job_id"])
    update_ids(lambda d: d.setdefault(unit, {}).__setitem__("rig", {
        "character_id": r["character_id"], "import_usage": r.get("usage"), "import_job_usage": j.get("usage"),
        "view_px": 112}))
    print("imported", r["character_id"], r.get("usage"), j.get("usage"))


def se(kind: str) -> None:
    """One of the rigged Megabeast's animations (ranged: the crystal shot; death; work; special) in the 5
    drawn facings, one facing a request, so the budget guard looks again before each."""
    if "rig" not in ids().get("megabeast_se", {}):
        import_se()
    start = {d: SE_STANCE / f"{d}.png" for d in DIRS5}
    print(animate("megabeast_se", "rig", kind, "pixminimax", DIRS5, start=start))
    fetch("megabeast_se", "rig")


def _safe(fn, *a):
    try:
        return fn(*a)
    except BaseException as e:  # noqa: BLE001  keep the other jobs going; SystemExit from the budget guard too
        return f"{a[:4]} FAILED: {e}"


def fetch(unit: str, route: str) -> None:
    cid = ids()[unit][route]["character_id"]
    folder = pl.save_zip(cid, RAW / f"{unit}_{route}" / "zip")
    print("saved", folder, sorted(p.name for p in folder.rglob("*") if p.is_dir())[:20])
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


if __name__ == "__main__":
    if sys.argv[1:2] == ["batch"]:
        batch()
        sys.exit(0)
    if sys.argv[1:2] == ["reroll"]:
        reroll()
        sys.exit(0)
    if sys.argv[1:2] == ["small"]:
        small()
        sys.exit(0)
    if sys.argv[1:2] == ["small2"]:
        small2()
        sys.exit(0)
    if sys.argv[1:2] == ["crystal"]:
        se("ranged")
        sys.exit(0)
    if sys.argv[1:2] == ["se"]:
        se(sys.argv[2])
        sys.exit(0)
    cmd, unit, *rest = sys.argv[1:]
    {"master": lambda: make_master(unit, rest[0]), "l1": lambda: l1(unit), "l2": lambda: l2(unit),
     "animate": lambda: print(animate(unit, rest[0], rest[1], rest[2], rest[3:] or DIRS8)),
     "fetch": lambda: fetch(unit, rest[0]), "facings_ns": lambda: facings_ns(unit, rest[:1] == ["2"]),
     "anims_ns": lambda: anims_ns(unit), "rotate_north": lambda: rotate_north(unit)}[cmd]()
