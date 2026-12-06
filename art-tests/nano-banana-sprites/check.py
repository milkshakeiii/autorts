#!/usr/bin/env python3
"""Processing, checks and previews for the PixelLab animations (PLAN.md steps 4 and 5).

After the soldier test, Henry's look at the GIFs is the gate. These numbers only throw
out obvious failures and give Henry something to point at.

PixelLab delivers each frame as a separate PNG on one canvas per animation, with
transparency, at native pixels. So there is no grid to recover and no magenta to key.
Frames are kept where PixelLab put them: no realignment, since snapping the ground
contact would erase the Airship's bob and the deaths' falls. Drift is measured instead.
sprites/ are mapped to the plan's shared palette (24 colours plus a 4-step team ramp per
unit); sheets/ and previews/ show the frames as delivered, which is what Henry judges.

    python check.py            # sprites/, sheets/, previews/, work/metrics.json, work/results_table.md
    python check.py crystal    # previews/megabeast_crystal_shot.gif: the rigged Megabeast's ranged attack
    python check.py se death   # previews/megabeast_death.gif: its death
    python check.py se work    # previews/megabeast_work.gif: its work, digging with its tusks
    python check.py se special # previews/megabeast_crest_flare.gif: its special, the crest flaring

Rerolls (animation names ending _r2, _r3) are kept beside the first tries and compared in
previews/rerolls_*.gif. The palette is fitted on the first tries only, so the first tries'
sprites and the recolouring test don't change when rerolls are added.

Inputs: raw/pixellab/<unit>_<route>/zip/ (PixelLab's character export) and
work/masters/<unit>.png (the Nano Banana master).
"""
from __future__ import annotations

import colorsys
import importlib.util
import json
import re
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "soldier"))  # soldier/check.py imports its own make_templates
_spec = importlib.util.spec_from_file_location("soldier_check", HERE / "soldier" / "check.py")
soldier = importlib.util.module_from_spec(_spec)  # fonts, the ground colour and the palette fit
_spec.loader.exec_module(soldier)

RAW = HERE / "raw" / "pixellab"
FIRST = ["megabeast", "dinosaur", "airship"]  # the first test's units
UNITS = FIRST + ["scout", "boat"]             # + the 32 px scout and boat (SMALL_SWIM_CLIMB.md)
NEW_KINDS = ["swim", "climb", "melee", "work", "jump", "ranged", "special"]
BACKDROP = {"swim": (44, 84, 104), "climb": (112, 92, 72)}  # water and rock; everything else on GROUND
ROUTES = {"l2": "C", "l1": "B"}
DIRS = ["south", "south-east", "east", "north-east", "north", "north-west", "west", "south-west"]
SHORT = dict(zip(DIRS, ["S", "SE", "E", "NE", "N", "NW", "W", "SW"]))
LABEL = {"walk_v3": "walk, v3 text", "walk_pmm": "walk, PixMiniMax", "attack": "attack, v3 text",
         "death": "death, v3 text"}
LABEL.update({"attack_r2_v3": "attack, reroll, v3 text", "attack_r2_pmm": "attack, reroll, PixMiniMax text",
              "death_r2_v3": "death, reroll, v3 text", "death_r2_pmm": "death, reroll, PixMiniMax text",
              "walk_pmm_r2": "walk, PixMiniMax, reroll 2", "walk_pmm_r3": "walk, PixMiniMax, reroll 3"})
LABEL_AIR = {**LABEL, "walk_v3": "fly, v3 text", "walk_pmm": "fly, PixMiniMax text"}
BASE_KINDS = ["walk_v3", "walk_pmm", "attack", "death"]
LABEL.update({"swim": "swim, PixMiniMax text", "climb": "climb, PixMiniMax text", "melee": "melee, PixMiniMax text",
              "work": "work, PixMiniMax text", "jump": "jump, PixMiniMax text",
              "melee_r2": "melee, reroll, PixMiniMax text"})


def backdrop(kind: str) -> tuple:
    return BACKDROP.get(kind.split("_")[0], GROUND)


def scale_for(unit: str) -> int:
    return 4 if unit in ("scout", "boat") else 3
PLAYER = {"blue": None, "red": 0, "teal": 175, "purple": 280, "orange": 28, "brown": "b", "white": "w", "yellow": 55}
GROUND = soldier.GROUND
FPS = 10


# ---------------------------------------------------------------- loading

def canon(name: str) -> str:
    """walk_v3, walk_pmm, attack or death; a reroll adds its tag (and, for attacks and
    deaths, its engine): attack_r2_v3, attack_r2_pmm, walk_pmm_r2."""
    n = name.lower()
    tag = re.search(r"_(r\d+)$", n)
    for k in NEW_KINDS:
        if n.startswith(k):
            return f"{k}_{tag.group(1)}" if tag else k
    pmm = "pixminimax" in n or "pmm" in n
    base = "attack" if "attack" in n else "death" if "death" in n else "walk_pmm" if pmm else "walk_v3"
    m = re.search(r"_(r\d+)$", n)
    if not m:
        return base
    return f"{base}_{m.group(1)}_{'pmm' if pmm else 'v3'}" if base in ("attack", "death") else f"{base}_{m.group(1)}"


def kinds_of(c: dict) -> list[str]:
    present = {k for k, _ in c["anims"]}
    return [k for k in BASE_KINDS if k in present] + sorted(present - set(BASE_KINDS))


def load_char(unit: str, route: str) -> dict | None:
    root = RAW / f"{unit}_{route}" / "zip"
    if not (root / "metadata.json").exists():
        return None
    meta = json.loads((root / "metadata.json").read_text())
    st = meta["states"][0]
    rot = {d: np.asarray(Image.open(root / p).convert("RGBA")) for d, p in st["frames"]["rotations"].items()}
    anims = {}
    for name, dirs in st["frames"].get("animations", {}).items():
        for d, paths in dirs.items():
            fr = [np.asarray(Image.open(root / p).convert("RGBA")) for p in paths]
            # The Airship's PixMiniMax flight was made without keep_first_frame=False, so
            # PixelLab stored the starting pose as frame 1 of 9. Drop it: the loop is the 8
            # generated frames. (The template walks have their own 8 frames.)
            if "pmm" in canon(name) and len(fr) == 9:
                fr = fr[1:]
            anims[(canon(name), d)] = fr
    return {"rot": rot, "anims": anims, "size": st["character"]["size"]}


# ---------------------------------------------------------------- measures

def opaque(a: np.ndarray) -> np.ndarray:
    return a[..., 3] > 128


def bbox(m: np.ndarray):
    ys, xs = np.nonzero(m)
    return (xs.min(), ys.min(), xs.max(), ys.max()) if len(xs) else None


def team_mask(a: np.ndarray) -> np.ndarray:
    rgb = a[..., :3].astype(float) / 255
    mx, mn = rgb.max(-1), rgb.min(-1)
    s = np.where(mx > 0, (mx - mn) / np.maximum(mx, 1e-6), 0)
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    blue_hue = (b == mx) & (b - np.maximum(r, g) > 0.15)
    return opaque(a) & blue_hue & (s >= 0.45) & (mx >= 0.25)


def iou(a: np.ndarray, b: np.ndarray) -> float:
    ma, mb = opaque(a), opaque(b)
    if ma.shape != mb.shape:
        return float("nan")
    u = (ma | mb).sum()
    return float((ma & mb).sum() / u) if u else 1.0


def frame_diff(a: np.ndarray, b: np.ndarray) -> float:
    """Share of pixels that change between two frames (colour or opacity)."""
    ma, mb = opaque(a), opaque(b)
    both = ma | mb
    if not both.any():
        return 0.0
    ch = (ma != mb) | (ma & mb & (np.abs(a[..., :3].astype(int) - b[..., :3].astype(int)).sum(-1) > 24))
    return float(ch[both].mean())


def measure(frames: list[np.ndarray], rot: np.ndarray, kind: str) -> dict:
    boxes = [bbox(opaque(f)) for f in frames]
    if any(b is None for b in boxes):
        return {"empty_frames": sum(b is None for b in boxes)}
    hs = [b[3] - b[1] + 1 for b in boxes]
    ws = [b[2] - b[0] + 1 for b in boxes]
    rb = bbox(opaque(rot))
    rh, rw = rb[3] - rb[1] + 1, rb[2] - rb[0] + 1
    low = [b[3] for b in boxes]
    cx = [float(np.median(np.nonzero(opaque(f))[1])) for f in frames]
    H, W = frames[0].shape[:2]
    edge = sum(b[0] <= 0 or b[1] <= 0 or b[2] >= W - 1 or b[3] >= H - 1 for b in boxes)
    ious = [iou(frames[i], frames[i + 1]) for i in range(len(frames) - 1)]
    diffs = [frame_diff(frames[i], frames[i + 1]) for i in range(len(frames) - 1)]
    loop = frame_diff(frames[-1], frames[0])
    tr = team_mask(rot).sum()
    team = [float(team_mask(f).sum() / tr) if tr else float("nan") for f in frames]
    ra = opaque(rot).sum()
    area = [float(opaque(f).sum() / ra) for f in frames]
    return {
        "frames": len(frames), "canvas": [W, H],
        "edge_frames": int(edge),                               # check 1: unit touches the canvas edge
        "repeats": int(sum(i >= 0.98 and d < 0.02 for i, d in zip(ious, diffs))),  # check 1: repeated pose
        "area_ratio": [round(min(area), 2), round(max(area), 2)],  # check 3, opaque area vs the rotation sprite
        "height_dev": [int(min(hs) - rh), int(max(hs) - rh)],   # bounding box vs the rotation (tails swing)
        "width_dev": [int(min(ws) - rw), int(max(ws) - rw)],
        "ground_drift": int(max(low) - min(low)),               # lowest opaque row (feet step toward the camera)
        "centre_drift": round(max(cx) - min(cx), 1),            # check 4, median x
        "team_ratio": [round(min(team), 2), round(max(team), 2)],  # check 6, vs the rotation sprite
        "iou_min": round(min(ious), 2) if ious else None,       # check 7
        "loop_ratio": round(loop / max(np.mean(diffs), 1e-6), 2) if diffs else None,  # check 11
    }


def judge(kind: str, m: dict) -> dict:
    """Pass/fail on the plan's numeric thresholds, applied loosely: they only flag."""
    if "empty_frames" in m:
        return {"empty": False}
    walk = kind.startswith(("walk", "swim", "climb"))
    j = {"1 layout": m["edge_frames"] == 0 and m["repeats"] == 0}
    if not kind.startswith("death"):
        j["3 scale"] = 0.85 <= m["area_ratio"][0] and m["area_ratio"][1] <= 1.15
        j["6 team"] = 0.8 <= m["team_ratio"][0] and m["team_ratio"][1] <= 1.2
    if walk:
        j["4 anchor"] = m["centre_drift"] <= 1.5
        j["7 identity"] = (m["iou_min"] or 0) >= 0.8
        j["11 loop"] = (m["loop_ratio"] or 99) <= 1.5
    return {k: bool(v) for k, v in j.items()}


# ---------------------------------------------------------------- outputs

N_MAIN, N_TEAM = 24, 4


def all_frames(chars: dict) -> list[np.ndarray]:
    """The rotations and the first tries (not the rerolls), for the palette fit."""
    return [a for c in chars.values() for a in list(c["rot"].values())
            + [f for (k, _), fr in c["anims"].items() if k in BASE_KINDS for f in fr]]


def palette_for(unit: str, chars: dict) -> tuple[np.ndarray, int, int]:
    """The plan's palette step: one shared palette per unit, 24 colours plus a 4-step
    blue team ramp, fitted by k-means over every frame of both routes (soldier/check.py's
    fit). Also returns how many distinct colours PixelLab delivered (check 5)."""
    frames = all_frames(chars)
    delivered = len(np.unique(np.concatenate([a[opaque(a)][:, :3] for a in frames]), axis=0))
    pal, n_main = soldier.fit_palette(frames, N_MAIN, N_TEAM)
    return pal, n_main, delivered


def save_strip(frames: list[np.ndarray], pal: np.ndarray, n_main: int, path: Path) -> float:
    """Indexed PNG strip on the unit's palette, frames left to right, index 0 transparent.
    Returns the mean RGB mapping error."""
    strip = np.concatenate(frames, axis=1)
    idx, err = soldier.map_palette(strip, pal, n_main)
    im = Image.fromarray(idx, "P")
    flat = [0, 0, 0] + pal.flatten().tolist()
    im.putpalette(flat + [0] * (768 - len(flat)))
    im.save(path, transparency=0)
    return err


def recolour(a: np.ndarray, player) -> np.ndarray:
    if player is None:
        return a
    out = a.copy()
    m = team_mask(a)
    for y, x in zip(*np.nonzero(m)):
        r, g, b = (out[y, x, :3] / 255).tolist()
        h, s, v = colorsys.rgb_to_hsv(r, g, b)
        if player == "w":
            nr, ng, nb = colorsys.hsv_to_rgb(0, 0, min(1, 0.35 + v * 0.65))
        elif player == "b":
            nr, ng, nb = colorsys.hsv_to_rgb(25 / 360, s * 0.75, v * 0.55)
        else:
            nr, ng, nb = colorsys.hsv_to_rgb(player / 360, s, v)
        out[y, x, :3] = [round(nr * 255), round(ng * 255), round(nb * 255)]
    return out


def up(a: np.ndarray, s: int) -> Image.Image:
    im = Image.fromarray(a, "RGBA")
    return im.resize((im.width * s, im.height * s), Image.NEAREST)


def save_gif(frames: list[Image.Image], path: Path, duration: int) -> None:
    sample = frames[:: max(1, len(frames) // 8)]
    W, H = frames[0].size
    mosaic = Image.new("RGB", (W, H * len(sample)))
    for k, f in enumerate(sample):
        mosaic.paste(f, (0, k * H))
    ref = mosaic.quantize(256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
    q = [f.quantize(palette=ref, dither=Image.Dither.NONE) for f in frames]
    q[0].save(path, save_all=True, append_images=q[1:], duration=duration, loop=0)


def frame_at(kind: str, n: int, t: int) -> int:
    """Death plays once and holds; everything else loops."""
    return min(t, n - 1) if kind.startswith("death") else t % n


MIRROR_OF = {"north-west": "north-east", "west": "east", "south-west": "south-east"}


def anim_gif(unit: str, route: str, kind: str, c: dict, scale: int = 3) -> Path | None:
    """One animation in all its directions, 4x2, at 10 fps. A west-side direction that
    wasn't made is shown as its east-side twin flipped, and labelled so, when all five
    east-side directions were made."""
    fr, names = {}, {}
    east_side = all((kind, d) in c["anims"] for d in ("south", "south-east", "east", "north-east", "north"))
    for d in DIRS:
        if (kind, d) in c["anims"]:
            fr[d], names[d] = c["anims"][(kind, d)], d
        elif east_side and d in MIRROR_OF and (kind, MIRROR_OF[d]) in c["anims"]:
            fr[d], names[d] = [f[:, ::-1] for f in c["anims"][(kind, MIRROR_OF[d])]], f"{d} ({SHORT[MIRROR_OF[d]]} flipped)"
    dirs = list(fr)
    if not dirs:
        return None
    H, W = fr[dirs[0]][0].shape[:2]
    cols = min(4, len(dirs))
    rows = (len(dirs) + cols - 1) // cols
    TOP, PAD = 22, 6
    cw, ch = W * scale, H * scale + TOP
    big = soldier.font(15)
    ticks = 24 if kind.startswith("death") else max(len(f) for f in fr.values())  # GIFs loop by themselves
    out = []
    lab = (LABEL_AIR if unit == "airship" else LABEL).get(kind, kind)
    for t in range(ticks):
        im = Image.new("RGB", (cols * (cw + PAD) + PAD, rows * (ch + PAD) + PAD + 26), (30, 30, 30))
        d = ImageDraw.Draw(im)
        d.text((PAD, 4), f"{unit}, route {ROUTES[route]}: {lab}. x{scale}, 10 fps", fill=(240, 240, 240), font=big)
        for i, dd in enumerate(dirs):
            x0, y0 = PAD + (i % cols) * (cw + PAD), 26 + PAD + (i // cols) * (ch + PAD)
            d.text((x0 + 2, y0 + 2), names[dd], fill=(200, 200, 160), font=big)
            d.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=backdrop(kind))
            f = fr[dd][frame_at(kind, len(fr[dd]), t)]
            b = up(f, scale)
            im.paste(b, (x0, y0 + TOP), b)
        out.append(im)
    p = HERE / "previews" / f"{unit}_{route}_{kind}.gif"
    save_gif(out, p, 1000 // FPS)
    return p


def overview_gif(chars: dict, scale: int = 3) -> Path:
    """Every unit's route-C animations facing lower right, on one sheet."""
    kinds = ["walk_v3", "walk_pmm", "attack", "death"]
    cells = []
    for u in FIRST:
        c = chars.get((u, "l2"))
        for k in kinds:
            if c and (k, "south-east") in c["anims"]:
                cells.append((u, k, c["anims"][(k, "south-east")]))
    W = max(f[0].shape[1] for *_, f in cells) * scale
    H = max(f[0].shape[0] for *_, f in cells) * scale
    TOP, PAD, cols = 22, 6, 4
    rows = (len(cells) + cols - 1) // cols
    big = soldier.font(15)
    out = []
    for t in range(24):
        im = Image.new("RGB", (cols * (W + PAD) + PAD, rows * (H + TOP + PAD) + PAD), (30, 30, 30))
        d = ImageDraw.Draw(im)
        for i, (u, k, fr) in enumerate(cells):
            x0, y0 = PAD + (i % cols) * (W + PAD), PAD + (i // cols) * (H + TOP + PAD)
            lab = (LABEL_AIR if u == "airship" else LABEL).get(k, k)
            d.text((x0 + 2, y0 + 2), f"{u}: {lab}", fill=(240, 240, 240), font=big)
            d.rectangle([x0, y0 + TOP, x0 + W - 1, y0 + TOP + H - 1], fill=GROUND)
            b = up(fr[frame_at(k, len(fr), t)], scale)
            im.paste(b, (x0 + (W - b.width) // 2, y0 + TOP + H - b.height), b)
        out.append(im)
    p = HERE / "previews" / "overview_lower_right.gif"
    save_gif(out, p, 1000 // FPS)
    return p


def _crop(frames: list[np.ndarray], m: int = 4) -> list[np.ndarray]:
    """Crop an animation's frames to their union bounding box plus a margin."""
    ys, xs = np.nonzero(np.any([opaque(f) for f in frames], axis=0))
    y0, x0 = max(0, ys.min() - m), max(0, xs.min() - m)
    return [f[y0:ys.max() + m + 1, x0:xs.max() + m + 1] for f in frames]


def compare_gif(rows: list[tuple[str, str, str, list]], cols: list[str], chars: dict, name: str,
                scale: int, title: str, ticks: int = 24) -> Path | None:
    """rows: (row label, unit, direction, [kind, (kind, direction) or (kind, direction, cell
    label), per column]). Each cell plays that kind facing that direction, cropped and
    bottom-centred; deaths play once and hold."""
    cells, labels = {}, {}
    for ri, (_, u, d, ks) in enumerate(rows):
        c = chars.get((u, "l2"))
        for ci, k in enumerate(ks):
            if isinstance(k, tuple) and len(k) == 3:
                labels[(ri, ci)] = k[2]
                k = k[:2]
            k, dd = k if isinstance(k, tuple) else (k, d)
            if c and (k, dd) in c["anims"]:
                cells[(ri, ci)] = (k, _crop(c["anims"][(k, dd)]))
    if not cells:
        return None
    W = max(fr[0].shape[1] for _, fr in cells.values()) * scale
    rowH = {ri: max(fr[0].shape[0] for (r, _), (_, fr) in cells.items() if r == ri) * scale
            for ri in {r for r, _ in cells}}
    TOP, PAD, LEFT = 20, 6, 0
    big = soldier.font(15)
    Htot = 28 + sum(rowH.get(ri, 40) + TOP + PAD for ri in range(len(rows))) + PAD
    out = []
    for t in range(ticks):
        ncols = max([len(cols)] + [len(r[3]) for r in rows])
        im = Image.new("RGB", (ncols * (W + PAD) + PAD, Htot), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((PAD, 5), title, fill=(240, 240, 240), font=big)
        y = 28
        for ri, (lab, u, d, ks) in enumerate(rows):
            h = rowH.get(ri, 40)
            for ci in range(len(ks)):
                x = PAD + ci * (W + PAD)
                dr.text((x + 2, y + 2), f"{lab}: {labels.get((ri, ci), cols[ci] if ci < len(cols) else '')}",
                        fill=(200, 200, 160), font=big)
                fill = backdrop(cells[(ri, ci)][0]) if (ri, ci) in cells else GROUND
                dr.rectangle([x, y + TOP, x + W - 1, y + TOP + h - 1], fill=fill)
                if (ri, ci) in cells:
                    k, fr = cells[(ri, ci)]
                    b = up(fr[frame_at(k, len(fr), t)], scale)
                    im.paste(b, (x + (W - b.width) // 2, y + TOP + h - b.height), b)
                else:
                    dr.text((x + 8, y + TOP + 8), "missing", fill=(220, 120, 120), font=big)
            y += h + TOP + PAD
        out.append(im)
    p = HERE / "previews" / name
    save_gif(out, p, 1000 // FPS)
    return p


def mirror_gif(chars: dict) -> Path | None:
    """Brood War's trick, tried on the template walks: each west-side direction as the mirror
    image of its east-side twin, next to the one PixelLab generated. Nothing is saved but
    the preview."""
    ch = {}
    for key, c in chars.items():
        a = dict(c["anims"])
        for west, east in MIRROR_OF.items():
            if ("walk_pmm", east) in a:
                a[("walk_pmm_mirror", west)] = [f[:, ::-1] for f in a[("walk_pmm", east)]]
        ch[key] = {**c, "anims": a}
    ks = [(k, d) for d in MIRROR_OF for k in ("walk_pmm", "walk_pmm_mirror")]
    cols = [lab for d in MIRROR_OF for lab in (f"{SHORT[d]} as made", f"{SHORT[d]}, {SHORT[MIRROR_OF[d]]} flipped")]
    rows = [(u, u, "south-west", ks) for u in FIRST]
    return compare_gif(rows, cols, ch, "mirrored_walks.gif", 2,
                       "Template walks, west side: as PixelLab made it, and the east side flipped. x2, 10 fps", ticks=8)


def small_previews(chars: dict) -> list[Path]:
    """SMALL_SWIM_CLIMB.md: the scout's facings (x4, and at the game's own x2), every scout
    animation facing lower right, and the Dinosaur's swim and climb facing lower right."""
    out = []
    c = chars.get(("scout", "l1"))
    if not c:
        return out
    font = soldier.font(15)
    facings = [(c, 4, "scout_facings.png"), (c, 2, "scout_facings_game_scale.png")]
    if (b := chars.get(("boat", "l1"))):
        facings.append((b, 4, "boat_facings.png"))
    for cc, sc, name in facings:
        ims = [up(cc["rot"][d], sc) for d in DIRS if d in cc["rot"]]
        im = Image.new("RGB", (len(ims) * (ims[0].width + 6) + 6, ims[0].height + 28), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        for i, (d, b) in enumerate(zip(DIRS, ims)):
            x = 6 + i * (b.width + 6)
            dr.rectangle([x, 24, x + b.width - 1, 24 + b.height - 1], fill=GROUND)
            im.paste(b, (x, 24), b)
            dr.text((x + 2, 4), SHORT[d], fill=(220, 220, 200), font=font)
        p = HERE / "previews" / name
        im.save(p)
        out.append(p)
    se = "south-east"
    rows = [("scout", "scout", se, [("walk_pmm", se, "walk"), ("climb", se, "climb"), ("jump", se, "jump"),
                                    ("work", se, "work")]),
            ("scout", "scout", se, [("melee", se, "melee"), ("melee_r2", se, "melee reroll"), ("death", se, "death"),
                                    ("swim", se, "swim")])]
    chs = {**chars, ("scout", "l2"): c}  # compare_gif reads route l2
    out.append(compare_gif(rows, [], chs, "scout_lower_right.gif", 4,
                           "Scout, 32 px, every animation facing lower right. x4, 10 fps"))
    rows3 = [("dinosaur", "dinosaur", "south-east", ["walk_pmm", "swim", "climb"])]
    out.append(compare_gif(rows3, ["walk (template)", "swim", "climb"], chars, "dinosaur_swim_climb.gif", 2,
                           "Dinosaur, facing lower right: swim and climb next to its walk. x2, 10 fps", ticks=8))
    return [x for x in out if x]


def _anchor(frames: list[np.ndarray]) -> tuple[float, int]:
    """The point of an animation's first frame that sits on the unit's position: the body's
    median x and its lowest opaque row."""
    ys, xs = np.nonzero(opaque(frames[0]))
    return float(np.median(xs)), int(ys.max())


def _walk_anchor(walk: list[np.ndarray]) -> tuple[float, float]:
    """A walk's position on its canvas, averaged over the cycle: the mean of each frame's
    median x and lowest opaque row. Facing south the lowest row is the front foot, which
    swings by up to 11 px on the Dinosaur, so one frame's is a poor guide."""
    pts = [(_anchor([f])) for f in walk]
    return float(np.mean([p[0] for p in pts])), float(np.mean([p[1] for p in pts]))


def _runs(row: np.ndarray) -> list[tuple[int, int]]:
    xs = np.nonzero(row)[0]
    if xs.size == 0:
        return []
    return [(int(r[0]), int(r[-1])) for r in np.split(xs, np.where(np.diff(xs) > 1)[0] + 1)]


def _feet(f: np.ndarray, tail_down: bool = False) -> tuple[float, float]:
    """A frame's ground point: the body's median x, and the mean of the two feet's lowest
    rows (the lowest pixel left and right of that x). Facing north a long tail points down
    toward the viewer and its tip, not a foot, is the lowest pixel (on the Dinosaur, 17 to
    21 px below its feet), so with tail_down the tail is traced up from its tip, row by row,
    until it widens into the body, and left out."""
    mid, yl, yr = _feet_lr(f, tail_down)
    return mid, (yl + yr) / 2


def _feet_lr(f: np.ndarray, tail_down: bool = False) -> tuple[float, float, float]:
    """_feet, keeping the two feet apart: the body's median x, and the lowest row left and
    right of it."""
    m = opaque(f).copy()
    ys, xs = np.nonzero(m)
    if tail_down:
        r = int(ys.max())
        tx = float(xs[ys == r].mean())
        while r > ys.min():
            rs = _runs(m[r])
            if not rs:
                break
            a, b = min(rs, key=lambda q: 0 if q[0] <= tx <= q[1] else min(abs(q[0] - tx), abs(q[1] - tx)))
            if b - a > 16:
                break
            m[r, a:b + 1] = False
            tx = (a + b) / 2
            r -= 1
        ys, xs = np.nonzero(m)
    mid = float(np.median(xs))
    return mid, float(ys[xs < mid].max()), float(ys[xs >= mid].max())


def _feet_anchor(frames: list[np.ndarray], tail_down: bool = False) -> tuple[float, float]:
    """A walk's ground point averaged over the cycle: between the front and back foot."""
    pts = [_feet(f, tail_down) for f in frames]
    return float(np.mean([q[0] for q in pts])), float(np.mean([q[1] for q in pts]))


def _cliff(W: int, H: int, yt: int, yb: int) -> Image.Image:
    """High ground above yt, a one-tile rock face from yt to yb, low ground below."""
    a = np.zeros((H, W, 3), np.uint8)
    a[:yt] = (104, 112, 84)
    a[yt:yb] = (112, 92, 72)
    a[yt:yb, ::5] = (92, 74, 58)
    a[yt:yt + 2] = (70, 58, 46)
    a[yb:] = (82, 92, 70)
    return Image.fromarray(a, "RGB")


def _lift(cross: list[np.ndarray]) -> list[int]:
    """How far each frame's lowest opaque row sits above the first frame's: an in-place
    jump's rise off the ground."""
    b0 = _anchor(cross)[1]
    return [b0 - int(np.nonzero(opaque(f))[0].max()) for f in cross]


def _crossing(cross: list[np.ndarray], style: str, up_: bool,
              lift: list[float] | None = None) -> list[tuple[int, float, float]]:
    """Per tick of a cliff crossing: (frame index, share of the cliff's height moved, share
    of the air phase done, linear). `lift` overrides how far each frame's feet are off the
    ground (default: the lowest pixel, _lift).

    "even" (round 2): every frame for 2 ticks, the sprite moved evenly over all 16 ticks,
    so it also slides while standing and crouching.
    "air" (the tweak after Henry's verdict, for jumps): the first frame, a standing pose, is
    skipped; the crouch frames play for 2 ticks each with the unit still; the sprite moves
    only while the jump is off the ground (frames lifted at least a quarter of the highest
    lift, and 2 px), eased like a real jump: fast then slowing going up, slow then
    falling going down; the first landing frame holds 2 ticks, any later ones 1."""
    n = len(cross)
    if style == "even":
        return [(min(k // 2, n - 1), k / 16, k / 16) for k in range(16)]
    lift = _lift(cross) if lift is None else lift
    thr = max(2, round(0.25 * max(lift)))
    air = [i for i, h in enumerate(lift) if h >= thr]
    a0, a1 = air[0], air[-1]
    plan = [(i, 0.0, 0.0) for i in range(1, a0) for _ in range(2)]
    L = 2 * (a1 - a0 + 1)
    for j in range(L):
        s = (j + 1) / L
        plan.append((a0 + j // 2, 1 - (1 - s) ** 2 if up_ else s * s, s))
    plan += [(min(a1 + 1, n - 1), 1.0, 1.0)] * 2 + [(i, 1.0, 1.0) for i in range(a1 + 2, n)]
    return plan


def terrain_gif(lanes: list[tuple], name: str, title: str, H: int, yt: int, scale: int = 3,
                cliff: int = 32, v: float = 2.0) -> Path | None:
    """A mock one-tile cliff. Each lane: (label, unit, how it crosses: climb or jump, lane
    width[, direction, style, opts]). Without a direction, odd lanes go up the cliff facing
    north and even lanes come down facing south. Each walks to the cliff, crosses it in one
    play of the crossing animation (timed by `style`, see _crossing) while the game moves the
    sprite by the cliff's height, then walks on. 20 ticks a second, walk frames every 2
    ticks, v px a tick: guesses, to be tuned in the game.

    Positioning: "even" lanes anchor each animation by its own first frame (round 2); "air"
    lanes draw the walk and the jump at the same canvas point, as the game would, since
    PixelLab keeps a unit's animations aligned on one canvas.

    opts: "walk" and "cross" pick (route, animation) instead of the unit's own; "anchor":
    "mean" places the walk by its average lowest row, "feet" places walk and jump by their
    feet (_feet, with the tail left out in the directions listed in "tail_down"), and also
    finds the jump's airborne frames by its feet; "v" is the lane's walking speed and
    "stride" the px moved per walk frame (the walk then advances by distance moved);
    "carry" is the share of the walking speed the unit keeps through the air, so it takes
    off that much before the cliff going up and lands that much past it coming down."""
    yb = yt + cliff
    y_low, y_high = H - 4, yt - (H - 4 - yb)
    W = sum(l[3] for l in lanes)
    chars = {}
    lanes_fr = []
    for i, lane in enumerate(lanes):
        lab, u, how, lw = lane[:4]
        d = lane[4] if len(lane) > 4 else ("north" if i % 2 == 0 else "south")
        style = lane[5] if len(lane) > 5 else "even"
        opts = lane[6] if len(lane) > 6 else {}
        route = "l1" if u in ("scout", "boat") else "l2"
        wr, wk = opts.get("walk", (route, "walk_pmm"))
        cr, ck = opts.get("cross", (route, how))
        cw_ = chars.setdefault((u, wr), load_char(u, wr))
        cc = chars.setdefault((u, cr), load_char(u, cr))
        walk, cross = cw_["anims"].get((wk, d)), cc["anims"].get((ck, d))
        if not walk or not cross:
            return None
        ca, lift = _anchor(cross), None
        if opts.get("anchor") == "feet":
            tail = d in opts.get("tail_down", ())
            ca, wa = _feet(cross[0], tail), _feet_anchor(walk, tail)
            lift = [ca[1] - _feet(f, tail)[1] for f in cross]
        elif opts.get("anchor") == "mean":
            wa = _walk_anchor(walk)
        else:
            wa = ca if style == "air" and walk[0].shape == cross[0].shape else _anchor(walk)
        plan = _crossing(cross, style, d == "north", lift)
        lv = opts.get("v", v)
        D = opts.get("carry", 0) * lv * (sum(1 for q in plan if 0 < q[2] < 1) + 1)
        up_ = d == "north"
        t_in = round((y_low - yb - (D if up_ else 0)) / lv)
        t_out = round((y_low - yb) / lv)
        lanes_fr.append(dict(walk=walk, wa=wa, cross=cross, ca=ca, up=up_, plan=plan, v=lv, D=D,
                             stride=opts.get("stride"), t_in=t_in, t_out=t_out))
    total = max(L["t_in"] + len(L["plan"]) + L["t_out"] for L in lanes_fr)
    base = _cliff(W, H, yt, yb)
    font = soldier.font(15)
    out = []
    for t in range(total):
        im = base.copy()
        x0 = 0
        for lane, L in zip(lanes, lanes_fr):
            lw, lv, D, walk, plan = lane[3], L["v"], L["D"], L["walk"], L["plan"]
            wf = (lambda k: walk[int(lv * k / L["stride"]) % len(walk)]) if L["stride"] else \
                 (lambda k: walk[(k // 2) % len(walk)])
            if t < L["t_in"]:
                fr, an = wf(t), L["wa"]
                y = (y_low - lv * t) if L["up"] else (y_high + lv * t)
            elif t < L["t_in"] + len(plan):
                f, sh, uu = plan[t - L["t_in"]]
                fr, an = L["cross"][f], L["ca"]
                y = (yb + D - cliff * sh - D * uu) if L["up"] else (yt + cliff * sh + D * uu)
            else:
                k = t - L["t_in"] - len(plan)
                fr, an = wf(k), L["wa"]
                y = (yt - lv * k) if L["up"] else (yb + D + lv * k)
            sp = Image.fromarray(fr, "RGBA")
            im.paste(sp, (round(x0 + lw / 2 - an[0]), round(y - an[1])), sp)
            x0 += lw
        big = im.resize((W * scale, H * scale), Image.NEAREST)
        frame = Image.new("RGB", (W * scale, H * scale + 48), (30, 30, 30))
        frame.paste(big, (0, 48))
        dr = ImageDraw.Draw(frame)
        dr.text((6, 4), title, fill=(240, 240, 240), font=font)
        x0 = 0
        for lane in lanes:
            dr.text((x0 * scale + 6, 26), lane[0], fill=(200, 200, 160), font=font)
            x0 += lane[3]
        out.append(frame)
    p = HERE / "previews" / name
    save_gif(out, p, 50)
    return p


def terrain_gifs() -> list[Path]:
    a = terrain_gif([("scout: climb up", "scout", "climb", 64), ("climb down", "scout", "climb", 64),
                     ("jump up", "scout", "jump", 64), ("jump down", "scout", "jump", 64)],
                    "terrain_scout.gif", "Scout on a mock one-tile cliff, x3", H=180, yt=70)
    b = terrain_gif([("dinosaur: jump up", "dinosaur", "jump", 130), ("jump down", "dinosaur", "jump", 130)],
                    "terrain_dinosaur.gif", "Dinosaur on a mock one-tile cliff, x2", H=300, yt=140, scale=2)
    return [x for x in (a, b) if x]


def terrain_dino_r3_gif() -> Path | None:
    """After Henry's look at the tweak: the Dinosaur with straight north and south facings
    (a walk on the corrected copy, route l2ns; a jump started from the new facings,
    jump_r2), its walk anchored by its average foot line. Next to the tweak as he saw it."""
    new = {"walk": ("l2ns", "walk_pmm"), "cross": ("l2", "jump_r2"), "anchor": "mean"}
    return terrain_gif([("up: tweaked", "dinosaur", "jump", 130, "north", "air"),
                        ("up: new facing", "dinosaur", "jump", 130, "north", "air", new),
                        ("down: tweaked", "dinosaur", "jump", 130, "south", "air"),
                        ("down: new facing", "dinosaur", "jump", 130, "south", "air", new)],
                       "terrain_dinosaur_r3.gif", "Dinosaur jumping a mock one-tile cliff, x2", H=300, yt=140,
                       scale=2)


def terrain_dino_r4_gif() -> Path | None:
    """After Henry's look at round 3 ("dinosaur up starts way too late and down end a bit
    early. 4px a tick looks best"): walk and jump placed by the feet, with the tail left out
    facing north, the airborne frames found by the feet too, 4 px a tick with the walk
    advanced by distance, and lanes that carry half the walking speed through the jump."""
    base = {"walk": ("l2ns", "walk_pmm"), "cross": ("l2", "jump_r2"), "anchor": "feet",
            "tail_down": ("north",), "v": 4, "stride": DINO_STRIDE["south"]}
    carried = {**base, "carry": 0.5}
    return terrain_gif([("up", "dinosaur", "jump", 130, "north", "air", base),
                        ("up, carried", "dinosaur", "jump", 130, "north", "air", carried),
                        ("down", "dinosaur", "jump", 130, "south", "air", base),
                        ("down, carried", "dinosaur", "jump", 130, "south", "air", carried)],
                       "terrain_dinosaur_r4.gif", "Dinosaur jumping a mock one-tile cliff at 4 px a tick, x2",
                       H=300, yt=140, scale=2)


def terrain_scout_carried_gif() -> Path | None:
    """Henry passed the Dinosaur's jumps only when they carry half the walking speed through
    the air (coming down); the scout's passed without. Its approved jumps next to carried
    ones, everything else as approved (2 px a tick, frames every 2 ticks, one canvas point)."""
    c = {"carry": 0.5}
    return terrain_gif([("up: as passed", "scout", "jump", 64, "north", "air"),
                        ("up: carried", "scout", "jump", 64, "north", "air", c),
                        ("down: as passed", "scout", "jump", 64, "south", "air"),
                        ("down: carried", "scout", "jump", 64, "south", "air", c)],
                       "terrain_scout_carried.gif", "Scout jumping a mock one-tile cliff, x3", H=180, yt=70)


def _feet_x(f: np.ndarray) -> float:
    """Facing east or west the body is long (the Dinosaur's tail and head), so its middle
    is a poor guide: the feet's x is the mean x of the lowest 4 rows."""
    ys, xs = np.nonzero(opaque(f))
    return float(xs[ys >= ys.max() - 3].mean())


def _ew_cliff(W: int, H: int, xc: int, cliff: int = 32) -> Image.Image:
    """A cliff running north to south: high ground west of x = xc, a one-tile cliff column,
    low ground east of it. Placeholder art: the rock face hatched down to the east, a dark
    lip on the high side, a shadow on the low ground."""
    a = np.zeros((H, W, 3), np.uint8)
    a[:, :xc] = (104, 112, 84)
    a[:, xc + cliff:] = (82, 92, 70)
    a[:, xc + cliff:xc + cliff + 4] = (66, 74, 56)
    a[:, xc:xc + cliff] = (112, 92, 72)
    yy, xx = np.mgrid[0:H, 0:cliff]
    # hatching slopes down to the east, as the face does: going east the ground drops a tile
    # south (Henry spotted the first try sloping the other way)
    a[:, xc:xc + cliff][(xx - yy) % 6 == 0] = (92, 74, 58)
    a[:, xc:xc + 2] = (70, 58, 46)
    return Image.fromarray(a, "RGB")


def terrain_ew_gif(lanes: list[tuple], name: str, title: str, W: int, lane_h: int, scale: int,
                   cliff: int = 32, carry: float = 0.5) -> Path:
    """A mock one-tile cliff running north to south, high ground to the west. Each lane:
    (label, unit, (walk route, animation), (jump route, animation), "east" (down) or "west"
    (up; the east frames flipped), v px a tick, stride px a walk frame). The unit walks to
    the cliff, crouches, then while the jump is in the air moves across the one-tile cliff
    column at an even speed, carrying `carry` of its walking speed (so it lands that much
    past the cliff going down, and takes off that much before it going up).

    The height is an illusion: a one-tile cliff is drawn one tile tall, so going down moves
    the unit a tile south on screen and going up a tile north (Henry, 2026-12-05). That
    part is eased like the north-south jumps (slow then falling going down, fast then
    slowing going up), which gives the sideways jump its arc. It keeps facing east or west,
    its direction on the ground."""
    H = lane_h * len(lanes)
    xc = W // 2 - cliff // 2
    base = _ew_cliff(W, H, xc, cliff)
    font = soldier.font(15)
    Ls = []
    for i, (lab, u, (wr, wk), (jr, jk), d, v, stride) in enumerate(lanes):
        walk = load_char(u, wr)["anims"][(wk, "east")]
        cross = load_char(u, jr)["anims"][(jk, "east")]
        # x: the middle of the body, so the walk and the jump hand over without a jump in
        # the body (the Dinosaur's feet sit 11 px further back in its jump than in its walk)
        wa = (float(np.mean([np.median(np.nonzero(opaque(f))[1]) for f in walk])), _feet_anchor(walk)[1])
        ca = (float(np.median(np.nonzero(opaque(cross[0]))[1])), _feet(cross[0])[1])
        f0 = _feet(cross[0])[1]
        plan = _crossing(cross, "air", d == "west", [f0 - _feet(f)[1] for f in cross])
        D = carry * v * (sum(1 for q in plan if 0 < q[2] < 1) + 1)
        # where the feet are, ahead of and behind that middle (facing east): the front foot
        # as it takes off, the back foot as it lands, from the bottom 15% of the body
        def foot_span(f):
            ys, xs = np.nonzero(opaque(f))
            sel = ys >= ys.max() - max(3, round(0.15 * (ys.max() - ys.min())))
            return xs[sel].min() - ca[0], xs[sel].max() - ca[0]
        a1 = max(q[0] for q in plan if 0 < q[2] < 1)
        front = foot_span(cross[0])[1]
        back = min(foot_span(f)[0] for f in cross[a1 + 1:]) if a1 + 1 < len(cross) else foot_span(cross[-1])[0]
        if d == "west":
            walk = [f[:, ::-1] for f in walk]
            cross = [f[:, ::-1] for f in cross]
            wa = (walk[0].shape[1] - 1 - wa[0], wa[1])
            ca = (cross[0].shape[1] - 1 - ca[0], ca[1])
        east = d == "east"
        x0 = -16 if east else W + 16
        # takes off with its front foot at the edge, lands with its back foot clear of the
        # cliff column (and, going down, the carried distance past it)
        take = xc - front if east else xc + cliff + D + front
        land = xc + cliff + D - back if east else xc + back
        t_in = round(abs(take - x0) / v)
        t_out = round((W + 16 - land) / v) if east else round((land + 16) / v)
        y_low = i * lane_h + lane_h - 10
        Ls.append(dict(walk=walk, cross=cross, wa=wa, ca=ca, plan=plan, v=v, stride=stride, sgn=1 if east else -1,
                       x0=x0, take=take, land=land, t_in=t_in, t_out=t_out,
                       y0=y_low - cliff if east else y_low, dy=cliff if east else -cliff))
    total = max(L["t_in"] + len(L["plan"]) + L["t_out"] for L in Ls)
    out = []
    for t in range(total):
        im = base.copy()
        for L in Ls:
            v, sg, plan = L["v"], L["sgn"], L["plan"]
            wf = lambda k: L["walk"][int(v * k / L["stride"]) % len(L["walk"])]
            if t < L["t_in"]:
                fr, an, x, y = wf(t), L["wa"], L["x0"] + sg * v * t, L["y0"]
            elif t < L["t_in"] + len(plan):
                f, sh, uu = plan[t - L["t_in"]]
                fr, an = L["cross"][f], L["ca"]
                x, y = L["take"] + sg * (cliff + D_of(L, cliff)) * uu, L["y0"] + L["dy"] * sh
            else:
                k = t - L["t_in"] - len(plan)
                fr, an, x, y = wf(k), L["wa"], L["land"] + sg * v * k, L["y0"] + L["dy"]
            sp = Image.fromarray(np.ascontiguousarray(fr), "RGBA")
            im.paste(sp, (round(x - an[0]), round(y - an[1])), sp)
        big = im.resize((W * scale, H * scale), Image.NEAREST)
        frame = Image.new("RGB", (W * scale, H * scale + 26), (30, 30, 30))
        frame.paste(big, (0, 26))
        dr = ImageDraw.Draw(frame)
        dr.text((6, 4), title, fill=(240, 240, 240), font=font)
        for i, lane in enumerate(lanes):
            dr.text((6, 26 + i * lane_h * scale + 4), lane[0], fill=(30, 30, 30), font=font)
        out.append(frame)
    p = HERE / "previews" / name
    save_gif(out, p, 50)
    return p


def D_of(L: dict, cliff: int) -> float:
    """How far past the cliff column the crossing goes: the carried distance."""
    return abs(L["land"] - L["take"]) - cliff


SCOUT_STRIDE = {"east": 2.25}  # Claude's measure from the frames, px the planted foot moves per walk frame


def terrain_ew_gifs() -> list[Path]:
    """East-west cliffs (Henry, 2026-12-05: "should we look at east-west cliffs now?"),
    with the rules that passed north-south: moving only in the air, carrying half the
    walking speed, placed by the feet, the walk advanced by distance moved."""
    sw, sj = ("l1", "walk_pmm"), ("l1", "jump")
    a = terrain_ew_gif([("east: down", "scout", sw, sj, "east", 2, SCOUT_STRIDE["east"]),
                        ("west: up", "scout", sw, sj, "west", 2, SCOUT_STRIDE["east"])],
                       "terrain_ew_scout.gif", "Scout crossing a north-south cliff, high ground west, x3",
                       W=200, lane_h=88, scale=3)
    dw, dj = ("l2", "walk_pmm"), ("l2", "jump")
    b = terrain_ew_gif([("east: down", "dinosaur", dw, dj, "east", 4, DINO_STRIDE["east"]),
                        ("west: up", "dinosaur", dw, dj, "west", 4, DINO_STRIDE["east"])],
                       "terrain_ew_dinosaur.gif", "Dinosaur crossing a north-south cliff, high ground west, x2",
                       W=420, lane_h=142, scale=2)
    return [a, b]


def _north_cliff(W: int, H: int, yt: int, yb: int) -> Image.Image:
    """A cliff facing north: low ground north of yb, high ground south of it. The plateau's
    edge at yb is a rocky rim; the rock face behind it can't be seen from the south. The
    tile of low ground from yt to yb lies in the plateau's shadow, and units walk on it.

    A second try moved the edge to yt and drew the shadow tile as the plateau's rim, which
    fixed the wrong thing. Henry: "whoa you removed the shadow instead of fixing their jump?
    come now" (2026-12-05)"""
    a = np.zeros((H, W, 3), np.uint8)
    a[:yt] = (82, 92, 70)
    a[yt:yb] = (64, 72, 54)
    a[yb:] = (104, 112, 84)
    a[yb:yb + 4] = (112, 92, 72)
    a[yb:yb + 4, ::5] = (92, 74, 58)
    a[yb - 1:yb + 1] = (70, 58, 46)
    return Image.fromarray(a, "RGB")


def terrain_north_gif(lanes: list[tuple], name: str, title: str, L: int, yt: int, scale: int,
                      cliff: int = 32, carry: float = 0.5) -> Path:
    """A one-tile cliff facing north, high ground to the south (Henry, 2026-12-05: "we'll want
    to be aware of what's different there vs. the other directions"). Each lane: (label,
    unit, (walk route, animation), (jump route, animation), "north" (down) or "south" (up),
    v px a tick, stride px a walk frame or None (a frame every 2 ticks), anchor "feet" or
    "canvas", lane width).

    The height is an illusion, a one-tile cliff drawn one tile tall, and here the face is
    hidden behind the plateau with a tile of low ground at its foot. A unit dropping off
    northward travels over that hidden tile, plus the half walking speed it carries, while
    it drops a tile. The drop gives back the tile on screen, so it lands just past the edge,
    in the shadow. The ground travel goes at an even speed and the drop eases (slow, then
    falling), so on screen it hops out over the edge and falls back down to land. Going up
    southward is the reverse: it rises up the screen, then comes onto the plateau.

    The first try had the unit travel two tiles over the ground, so it leapt over the whole
    shadow tile. Henry: "Are they jumping over the end of the shadow lol?" (2026-12-05)

    The feet set where it takes off and lands, as on the east-west cliffs. Going down, no
    front foot steps past the rim's rock before the jump; going up, the front foot reaches
    the edge before it jumps. It lands with its back foot the carried distance past the
    edge. The third try placed only the walk cycle's average foot, at the edge going down
    and the carried distance short of it going up. Henry: "they walk past the edge before
    beginning the jump, for one thing (on the way down) and jump too early on the way up"
    (2026-12-05)."""
    yb = yt + cliff
    rim = 3  # the front foot stops on the rim's rock, behind the dark edge line
    H = yb + L + 24
    W = sum(l[8] for l in lanes)
    base = _north_cliff(W, H, yt, yb)
    font = soldier.font(15)
    Ls = []
    for (lab, u, (wr, wk), (jr, jk), d, v, stride, anchor, lw) in lanes:
        walk = load_char(u, wr)["anims"][(wk, d)]
        cross = load_char(u, jr)["anims"][(jk, d)]
        tail = d == "north"
        if anchor == "feet":
            ca, wa = _feet(cross[0], tail), _feet_anchor(walk, tail)
            lift = [ca[1] - _feet(f, tail)[1] for f in cross]
        else:
            ca, lift = _anchor(cross), None
            wa = ca if walk[0].shape == cross[0].shape else _anchor(walk)
        up_ = d == "south"
        plan = _crossing(cross, "air", up_, lift)
        D = carry * v * (sum(1 for q in plan if 0 < q[2] < 1) + 1)
        t_in = round(L / v)
        wfi = (lambda k: int(v * k / stride) % len(walk)) if stride else (lambda k: (k // 2) % len(walk))
        tl = tail and anchor == "feet"

        def feet(f, an):  # the front foot (further the way it faces) and the back, below the anchor
            _, yl, yr = _feet_lr(f, tl)
            lo, hi = min(yl, yr) - an[1], max(yl, yr) - an[1]
            return (hi, lo) if up_ else (lo, hi)
        a0 = min(q[0] for q in plan if 0 < q[2] < 1)
        a1 = max(q[0] for q in plan if 0 < q[2] < 1)
        crouch = [feet(cross[i], ca)[0] for i in range(1, a0)] or [feet(cross[0], ca)[0]]
        steps = [(v * (t_in - k), feet(walk[wfi(k)], wa)[0]) for k in range(t_in)]
        back = feet(cross[min(a1 + 1, len(cross) - 1)], ca)[1]
        if up_:  # walking south: the front foot reaches the edge, no further
            take = min([yb - max(crouch)] + [yb + dy - f for dy, f in steps])
            land = yb + D - back
            y_in0, sg = take - v * t_in, 1
        else:  # walking north: the front foot stops on the rim
            take = max([yb + rim - min(crouch)] + [yb + rim - dy - f for dy, f in steps])
            land = yb - D - back
            y_in0, sg = take + v * t_in, -1
        Ls.append(dict(walk=walk, cross=cross, wa=wa, ca=ca, plan=plan, v=v, stride=stride, D=D, up=up_,
                       take=take, land=land, y_in0=y_in0, sg=sg, t_in=t_in, t_out=round(L / v), lw=lw))
        print(f"{name} {lab}: take {take - yb:+.1f}, land {land - yb:+.1f} px from the edge, D {D:.1f}")
    total = max(q["t_in"] + len(q["plan"]) + q["t_out"] for q in Ls)
    out = []
    for t in range(total):
        im = base.copy()
        x0 = 0
        for Q in Ls:
            v, plan = Q["v"], Q["plan"]
            wf = (lambda k: Q["walk"][int(v * k / Q["stride"]) % len(Q["walk"])]) if Q["stride"] else                  (lambda k: Q["walk"][(k // 2) % len(Q["walk"])])
            if t < Q["t_in"]:
                fr, an, y = wf(t), Q["wa"], Q["y_in0"] + Q["sg"] * v * t
            elif t < Q["t_in"] + len(plan):
                f, sh, uu = plan[t - Q["t_in"]]
                fr, an = Q["cross"][f], Q["ca"]
                ground = (cliff + abs(Q["land"] - Q["take"])) * uu
                y = Q["take"] + ground - cliff * sh if Q["up"] else Q["take"] - ground + cliff * sh
            else:
                k = t - Q["t_in"] - len(plan)
                fr, an, y = wf(k), Q["wa"], Q["land"] + Q["sg"] * v * k
            sp = Image.fromarray(fr, "RGBA")
            im.paste(sp, (round(x0 + Q["lw"] / 2 - an[0]), round(y - an[1])), sp)
            x0 += Q["lw"]
        big = im.resize((W * scale, H * scale), Image.NEAREST)
        frame = Image.new("RGB", (W * scale, H * scale + 48), (30, 30, 30))
        frame.paste(big, (0, 48))
        dr = ImageDraw.Draw(frame)
        dr.text((6, 4), title, fill=(240, 240, 240), font=font)
        x0 = 0
        for lane in lanes:
            dr.text((x0 * scale + 6, 26), lane[0], fill=(200, 200, 160), font=font)
            x0 += lane[8]
        out.append(frame)
    p = HERE / "previews" / name
    save_gif(out, p, 50)
    return p


def terrain_north_gifs() -> list[Path]:
    sw, sj = ("l1", "walk_pmm"), ("l1", "jump")
    a = terrain_north_gif([("north: down", "scout", sw, sj, "north", 2, None, "canvas", 64),
                           ("south: up", "scout", sw, sj, "south", 2, None, "canvas", 64)],
                          "terrain_north_scout.gif", "Scout, cliff facing north, x3", L=80, yt=110, scale=3)
    dw, dj = ("l2ns", "walk_pmm"), ("l2", "jump_r2")
    b = terrain_north_gif([("north: down", "dinosaur", dw, dj, "north", 4, DINO_STRIDE["south"], "feet", 130),
                           ("south: up", "dinosaur", dw, dj, "south", 4, DINO_STRIDE["south"], "feet", 130)],
                          "terrain_north_dinosaur.gif", "Dinosaur, cliff facing north, x2", L=110, yt=140, scale=2)
    return [a, b]


def _speckle(W: int, H: int, seed: int = 7) -> Image.Image:
    """Ground with scattered pebbles, so feet sliding over it can be seen."""
    rng = np.random.default_rng(seed)
    a = np.zeros((H, W, 3), np.uint8)
    a[:] = (82, 92, 70)
    for _ in range(W * H // 60):
        y, x = rng.integers(0, H - 1), rng.integers(0, W - 1)
        a[y:y + 2, x:x + 2] = (66, 74, 56) if rng.random() < 0.6 else (104, 112, 88)
    return Image.fromarray(a, "RGB")


def speed_gif(lanes: list[tuple], name: str, title: str, vertical: bool, length: int, lane_w: int,
              scale: int = 2, ticks: int = 160) -> Path:
    """Walks across pebbled ground at several speeds. Each lane: (label, unit, route, kind,
    direction, v px a tick, stride px a frame). The walk's frame follows the distance moved,
    one frame per `stride` px, as a game can do per facing, so the feet stay planted at any
    speed. 20 ticks a second."""
    n = len(lanes)
    W, H = (n * lane_w, length) if vertical else (length, n * lane_w)
    base = _speckle(W, H)
    font = soldier.font(15)
    walks = []
    for lab, u, route, kind, d, v, stride in lanes:
        fr = load_char(u, route)["anims"][(kind, d)]
        walks.append((fr, _walk_anchor(fr)))
    out = []
    for t in range(ticks):
        im = base.copy()
        for i, ((lab, u, route, kind, d, v, stride), (fr, an)) in enumerate(zip(lanes, walks)):
            dist = v * t
            f = fr[int(dist / stride) % len(fr)]
            span = length + 140
            pos = ((dist + 130) % span) - 70  # start in view
            if vertical:
                x, y = i * lane_w + lane_w / 2, pos
            else:
                x, y = pos, i * lane_w + lane_w * 0.8
            sp = Image.fromarray(f, "RGBA")
            im.paste(sp, (round(x - an[0]), round(y - an[1])), sp)
        big = im.resize((W * scale, H * scale), Image.NEAREST)
        frame = Image.new("RGB", (W * scale, H * scale + 48), (30, 30, 30))
        frame.paste(big, (0, 48))
        dr = ImageDraw.Draw(frame)
        dr.text((6, 4), title, fill=(240, 240, 240), font=font)
        for i, lane in enumerate(lanes):
            if vertical:
                dr.text((i * lane_w * scale + 6, 26), lane[0], fill=(200, 200, 160), font=font)
            else:
                dr.text((6, 48 + i * lane_w * scale + 4), lane[0], fill=(200, 200, 160), font=font)
        out.append(frame)
    p = HERE / "previews" / name
    save_gif(out, p, 50)
    return p


# Measured from the frames (Claude): how far the planted foot moves per walk frame. Facing
# east (the first test's walk) it's about 10.5 px; facing south (the corrected walk) about
# 4.5 px, foreshortened by the high top-down view.
DINO_STRIDE = {"east": 10.5, "south": 4.5}


def speed_gifs() -> list[Path]:
    v = [2, 3, 4]
    a = speed_gif([(f"{x} px a tick", "dinosaur", "l2ns", "walk_pmm", "south", x, DINO_STRIDE["south"]) for x in v],
                  "dinosaur_speed_south.gif", "Dinosaur walking south at 3 speeds, feet kept planted, x2",
                  vertical=True, length=300, lane_w=130)
    b = speed_gif([(f"{x} px a tick", "dinosaur", "l2", "walk_pmm", "east", x, DINO_STRIDE["east"]) for x in v],
                  "dinosaur_speed_east.gif", "Dinosaur walking east at the same 3 speeds, x2",
                  vertical=False, length=480, lane_w=110)
    return [a, b]


def terrain_tweak_gifs() -> list[Path]:
    """Round 2's jumps next to the tweaked timing and positioning (Henry: the scout's jump up
    "could work with just a bit of timing and positioning tweaks")."""
    a = terrain_gif([("up: before", "scout", "jump", 64, "north", "even"),
                     ("up: tweaked", "scout", "jump", 64, "north", "air"),
                     ("down: before", "scout", "jump", 64, "south", "even"),
                     ("down: tweaked", "scout", "jump", 64, "south", "air")],
                    "terrain_scout_jump_tweak.gif", "Scout jumping a mock one-tile cliff, x3", H=180, yt=70)
    b = terrain_gif([("up: before", "dinosaur", "jump", 130, "north", "even"),
                     ("up: tweaked", "dinosaur", "jump", 130, "north", "air"),
                     ("down: before", "dinosaur", "jump", 130, "south", "even"),
                     ("down: tweaked", "dinosaur", "jump", 130, "south", "air")],
                    "terrain_dinosaur_jump_tweak.gif", "Dinosaur jumping a mock one-tile cliff, x2",
                    H=300, yt=140, scale=2)
    return [x for x in (a, b) if x]


def reroll_gifs(chars: dict) -> list[Path]:
    """Henry's circled animations next to their rerolls."""
    rows = [(f"{u} {k}", u, "south-east", [k, f"{k}_r2_v3", f"{k}_r2_pmm"])
            for u, k in [("megabeast", "attack"), ("dinosaur", "attack"), ("airship", "attack"),
                         ("dinosaur", "death"), ("airship", "death")]]
    a = compare_gif(rows, ["first try", "reroll, v3", "reroll, PixMiniMax"], chars, "rerolls_lower_right.gif", 2,
                    "Circled by Henry, facing lower right: first try and two rerolls. x2, 10 fps")
    rows = [(SHORT[d], "megabeast", d, ["walk_pmm", "walk_pmm_r2", "walk_pmm_r3"]) for d in ("north-west", "south-west")]
    b = compare_gif(rows, ["first try", "reroll 2", "reroll 3"], chars, "megabeast_walk_rerolls.gif", 3,
                    "Megabeast template walk, circled directions: first try and two rerolls. x3, 10 fps")
    return [x for x in (a, b) if x]


def contact_sheet(unit: str, route: str, c: dict, scale: int = 2) -> Path:
    """The master, the 8 rotations, then every animation and direction as a row of frames.
    x2 rather than the plan's x4: PixelLab's animation canvases are up to 136 px."""
    rows = []
    mp = HERE / "work" / "masters" / f"{unit}.png"
    master = [np.asarray(Image.open(mp).convert("RGBA"))] if mp.exists() else []
    rows.append(("master + rotations" if master else "rotations", master + [c["rot"][d] for d in DIRS if d in c["rot"]]))
    for k in kinds_of(c):
        for d in DIRS:
            if (k, d) in c["anims"]:
                rows.append((f"{k} {SHORT[d]}", c["anims"][(k, d)]))
    LAB, PAD = 130, 4
    W = max(sum(f.shape[1] * scale + PAD for f in fr) for _, fr in rows) + LAB
    H = sum(max(f.shape[0] for f in fr) * scale + PAD for _, fr in rows) + PAD
    out = Image.new("RGB", (W, H), (40, 40, 40))
    d = ImageDraw.Draw(out)
    f = soldier.font(13)
    y = PAD
    for lab, fr in rows:
        h = max(a.shape[0] for a in fr) * scale
        d.text((4, y + h // 2 - 7), lab, fill=(235, 235, 235), font=f)
        x = LAB
        for a in fr:
            d.rectangle([x, y, x + a.shape[1] * scale - 1, y + h - 1], fill=GROUND)
            b = up(a, scale)
            out.paste(b, (x, y + h - b.height), b)
            x += b.width + PAD
        y += h + PAD
    p = HERE / "sheets" / f"{unit}_{route}.png"
    out.save(p)
    return p


def team_sheet(unit: str, c: dict, scale: int = 3) -> Path:
    a = c["rot"]["south-east"]
    ims = [up(recolour(a, v), scale) for v in PLAYER.values()]
    out = Image.new("RGB", (sum(i.width + 6 for i in ims), ims[0].height + 22), (40, 40, 40))
    d = ImageDraw.Draw(out)
    x = 0
    for name, im in zip(PLAYER, ims):
        d.rectangle([x, 22, x + im.width - 1, 22 + im.height - 1], fill=GROUND)
        out.paste(im, (x, 22), im)
        d.text((x + 2, 3), name, fill=(235, 235, 235), font=soldier.font(13))
        x += im.width + 6
    p = HERE / "previews" / f"{unit}_team_colours.png"
    out.save(p)
    return p


# ---------------------------------------------------------------- run

def _place(small: np.ndarray, big: np.ndarray) -> tuple[int, int]:
    """Where `small` sits in `big`: the offset whose opaque pixels match best, then colours."""
    return _fit(small, [big])


def _place_anim(small: np.ndarray, frames: list[np.ndarray], ends_standing: bool = True) -> tuple[int, int]:
    """Where a standing picture sits in an animation drawn from it, on the same canvas in
    every frame: the offset that fits its first and last frames best together, or its first
    alone if it doesn't end standing (a death). Placed on the first alone, it sat 1 to 3 px
    off where PixMiniMax's first frame had already moved off the standing pose, so the loop
    jumped going back to standing. Henry, on the crest flare: "there's a stutter which
    bothers my eyes at the end of the loop for all except N/S"."""
    return _fit(small, [frames[0], frames[-1]] if ends_standing else frames[:1])


def _fit(small: np.ndarray, bigs: list[np.ndarray]) -> tuple[int, int]:
    """The offset where `small` fits best in every one of `bigs` (all one size) together:
    opaque pixels first, then colours."""
    sm, s = small[..., 3] > 0, small[..., :3].astype(int)
    h, w = sm.shape
    best = None
    for oy in range(bigs[0].shape[0] - h + 1):
        for ox in range(bigs[0].shape[1] - w + 1):
            score = 0.0
            for big in bigs:
                sub = big[oy:oy + h, ox:ox + w]
                fm = sub[..., 3] > 0
                both = sm & fm
                score += (sm ^ fm).sum() * 100 + np.abs(sub[..., :3].astype(int) - s).sum(-1)[both].sum() / 100
            if best is None or score < best[0]:
                best = (score, ox, oy)
    return best[1], best[2]


# Per animation: its name in the title, the preview's file, how many frames the last frame
# holds (a death lies still), and how many times it plays from each standing hold (work
# loops while the unit works).
SE_GIFS = {"ranged": ("crystal shot", "megabeast_crystal_shot.gif", 0, 1),
           "death": ("death", "megabeast_death.gif", 10, 1),
           "work": ("work, digging with its tusks", "megabeast_work.gif", 0, 2),
           "special": ("special, the crest flares", "megabeast_crest_flare.gif", 0, 1)}


def crystal_gif(scale: int = 3, hold: int = 5, kind: str = "ranged") -> Path | None:
    """One of the rigged Megabeast's animations (run_pl.py se KIND; ranged is the crystal
    shot) in 8 facings, the west side flipped from the east. Each play starts from the
    standing picture, held for `hold` frames between plays, at 10 fps; a death then holds
    its last frame."""
    c = load_char("megabeast_se", "rig")
    if not c or not any(k == kind for k, _ in c["anims"]):
        return None
    title, name, last, reps = SE_GIFS[kind]
    stand = RAW / "megabeast_se" / "stance"
    fr, names = {}, {}
    for d in DIRS:
        src = MIRROR_OF.get(d, d)
        if (kind, src) not in c["anims"]:
            continue
        anim = c["anims"][(kind, src)]
        s = np.asarray(Image.open(stand / f"{src}.png").convert("RGBA"))
        # PixMiniMax drew on a bigger canvas than the 112 px standing picture.
        ox, oy = _place_anim(s, anim, ends_standing=kind != "death")
        held = np.zeros_like(anim[0])
        held[oy:oy + s.shape[0], ox:ox + s.shape[1]] = s
        seq = [held] * hold + anim * reps + [anim[-1]] * last
        fr[d] = [f[:, ::-1] for f in seq] if src != d else seq
        names[d] = d if src == d else f"{d} ({SHORT[src]} flipped)"
    dirs = list(fr)
    H = max(f[0].shape[0] for f in fr.values())
    W = max(f[0].shape[1] for f in fr.values())
    cols, TOP, PAD = 4, 22, 6
    rows = (len(dirs) + cols - 1) // cols
    cw, ch = W * scale, H * scale + TOP
    big = soldier.font(15)
    out = []
    for t in range(len(fr[dirs[0]])):
        im = Image.new("RGB", (cols * (cw + PAD) + PAD, rows * (ch + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        n = (len(fr[dirs[0]]) - hold - last) // reps
        k = 0 if t < hold else min(n, (t - hold) % n + 1) if t < hold + n * reps else n
        dr.text((PAD, 4), f"rigged Megabeast: {title}, PixMiniMax text, frame {k}. "
                          f"x{scale}, 10 fps", fill=(240, 240, 240), font=big)
        for i, dd in enumerate(dirs):
            x0, y0 = PAD + (i % cols) * (cw + PAD), 26 + PAD + (i // cols) * (ch + PAD)
            dr.text((x0 + 2, y0 + 2), names[dd], fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=GROUND)
            b = up(fr[dd][t], scale)
            im.paste(b, (x0, y0 + TOP), b)
        out.append(im)
    p = HERE / "previews" / name
    save_gif(out, p, 1000 // FPS)
    return p


def main() -> None:
    for sub in ("sprites", "sheets", "previews"):
        (HERE / sub).mkdir(exist_ok=True)
    chars = {(u, r): c for u in UNITS for r in ROUTES if (c := load_char(u, r))}
    metrics, lines = {}, []
    for u in UNITS:
        pal, n_main, delivered = palette_for(u, {r: chars[(u, r)] for r in ROUTES if (u, r) in chars})
        metrics[u] = {"delivered_colours": delivered, "palette": f"{n_main} + {len(pal) - n_main} team"}
        for r in ROUTES:
            c = chars.get((u, r))
            if not c:
                continue
            for d in DIRS:
                if d in c["rot"]:
                    save_strip([c["rot"][d]], pal, n_main, HERE / "sprites" / f"{u}_{r}_rotation_{SHORT[d]}.png")
            for (k, d), fr in sorted(c["anims"].items()):
                m = measure(fr, c["rot"][d], k)
                j = judge(k, m)
                err = save_strip(fr, pal, n_main, HERE / "sprites" / f"{u}_{r}_{k}_{SHORT[d]}.png")
                metrics[u][f"{r}/{k}/{d}"] = {**m, "palette_error": round(err, 1), "checks": j}
                fails = [n for n, ok in j.items() if not ok]
                lines.append(f"| {u} | {ROUTES[r]} | {k} | {SHORT[d]} | {m.get('frames')} | {m.get('area_ratio')} | "
                             f"{m.get('ground_drift')} | {m.get('centre_drift')} | {m.get('team_ratio')} | "
                             f"{m.get('iou_min')} | {m.get('loop_ratio')} | {', '.join(fails) or 'none'} |")
            contact_sheet(u, r, c)
            for k in kinds_of(c):
                anim_gif(u, r, k, c, scale_for(u))
        if (u, "l2") in chars:
            team_sheet(u, chars[(u, "l2")])
    overview_gif(chars)
    reroll_gifs(chars)
    mirror_gif(chars)
    small_previews(chars)
    terrain_gifs()
    terrain_tweak_gifs()
    terrain_dino_r3_gif()
    speed_gifs()
    terrain_dino_r4_gif()
    terrain_scout_carried_gif()
    terrain_ew_gifs()
    terrain_north_gifs()
    (HERE / "work" / "metrics.json").write_text(json.dumps(metrics, indent=1, default=str))
    head = ("| Unit | Route | Animation | Dir | Frames | Area vs rotation (min, max) | Lowest-row drift px | "
            "Centre drift px | Team share vs rotation | Min IoU | Loop ratio | Flagged |\n|" + "---|" * 12)
    (HERE / "work" / "results_table.md").write_text(head + "\n" + "\n".join(lines) + "\n")
    print("\n".join(lines))
    print({u: (metrics[u]["delivered_colours"], metrics[u]["palette"]) for u in metrics})


if __name__ == "__main__":
    if sys.argv[1:] == ["crystal"]:
        print(crystal_gif())
    elif sys.argv[1:2] == ["se"]:
        print(crystal_gif(kind=sys.argv[2]))
    else:
        main()
