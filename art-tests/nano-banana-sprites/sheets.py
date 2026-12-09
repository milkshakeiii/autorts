#!/usr/bin/env python3
"""The skin sets' sprite sheets (design/sprite-format.md): each unit form's frames as one PNG of
fixed cells, its colour regions as a mask sheet of the same layout, and a TOML manifest saying
how to play them; each projectile the same way.

Henry, of how the main game takes in the art: "my first thought was sprite sheets. flying and
ground are 2 different units ofc, and we can come up with a comprehensive index of what types of
animations are possible pretty easily (and add to it later if needed)", then, of Claude's
proposal: "Yes, do it".

    python sheets.py convert       # art/beetles/: the beetle set's five forms and three projectiles,
                                   # from where they were drawn (export_demo.unit_art)
    python sheets.py check         # the sheets read back as the demo had the frames: the same
                                   # pixels, the ground point within a pixel
    python sheets.py preview NAME  # previews/sheet_<NAME>.png: a sheet x2 on a grid, each row named

export_demo.py reads the sheets for the units in FORMS (load).
"""
from __future__ import annotations

import math
import sys
import tomllib
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

from check import opaque, team_mask

HERE = Path(__file__).resolve().parent
ART = HERE.parents[1] / "art"
SET = "beetles"
FACINGS = ["south", "south-east", "east", "north-east", "north", "north-west", "west", "south-west"]
SHORT = dict(zip(FACINGS, ["S", "SE", "E", "NE", "N", "NW", "W", "SW"]))
LONG = {v: k for k, v in SHORT.items()}
DRAWN = FACINGS[:5]  # the sheets' rows; the west side is the east side flipped
MIRROR = {"north-west": "north-east", "west": "east", "south-west": "south-east"}

# The demo's units drawn from the beetle set's sheets: each one's ground form, its air form, and its
# projectile; and its size, the set's slot (design/art.md: 1x1, 2x2 and 3x3, each for ground and air).
FORMS = {"megabeast": ("megabeast", None, "crystal"), "beetle2": ("beetle2", "beetle2_air", "horn"),
         "beetle1": ("beetle1", "beetle1_air", "stone")}
SIZE = {"megabeast": 3, "beetle2": 2, "beetle1": 1}
TITLE = {"megabeast": "The Megabeast, the beetle set's 3x3 ground unit",
         "beetle2": "The 2x2 beetle, the beetle set's 2x2 ground unit",
         "beetle2_air": "The 2x2 beetle's flying form, the beetle set's 2x2 air unit",
         "beetle1": "The 1x1 beetle, the beetle set's 1x1 ground unit",
         "beetle1_air": "The 1x1 beetle's flying form, the beetle set's 1x1 air unit"}

# The animation index (design/sprite-format.md), in sheet order, with the demo's names for them.
GROUND = [("stand", "stand"), ("walk", "walk"), ("jump", "jump"), ("melee", "melee"), ("ranged", "attack"),
          ("special", "special"), ("work", "work"), ("death", "death")]
AIR = [("fly", "fly"), ("land", "land"), ("melee", "air_melee"), ("ranged", "air_attack"),
       ("special", "air_special"), ("work", "air_work"), ("death", "air_death")]
# How each plays: still (one frame), by distance moved (the walk), in a loop, or once.
PLAY = {"stand": "still", "walk": "distance", "jump": "once", "melee": "once", "ranged": "once",
        "special": "once", "work": "loop", "death": "once", "fly": "loop", "land": "once"}
FPS = 10  # every timed animation, as the previews and the demo play them
# The frame a melee hit lands at: the demo battle's number for all three units (Claude's: the
# 1x1's by Claude's read of where its stick comes down).
STRIKE = 4

# Where each animation came from, for the manifests.
SOURCE = {
    ("megabeast", "stand"): "rig3d.py's standing pictures",
    ("megabeast", "walk"): "drawn from the 3D rig (rig3d.py)",
    ("megabeast", "jump"): "a jump in place, drawn from the rig (rig3d.py's jump)",
    ("megabeast", "melee"): "the tusk gore, drawn from the rig",
    ("megabeast", "ranged"): "the crystal shot, PixMiniMax from text",
    ("megabeast", "special"): "the crest flaring, PixMiniMax from text",
    ("megabeast", "work"): "the dig, drawn from the rig",
    ("megabeast", "death"): "PixMiniMax from text",
    ("beetle2", "stand"): "anim_beetle2.py's standing pictures",
    ("beetle2", "walk"): "drawn from the rig (rig_beetle2.py)",
    ("beetle2", "melee"): "the horn jab (anim_beetle2.py's USE)",
    ("beetle2", "ranged"): "the horn shot (anim_beetle2.py's USE)",
    ("beetle2", "special"): "the horn glow (anim_beetle2.py's USE)",
    ("beetle2", "work"): "the rake, drawn from the rig",
    ("beetle2", "death"): "anim_beetle2.py's USE",
    ("beetle2_air", "fly"): "the f6 wing beats (anim_beetle2.py)",
    ("beetle2_air", "land"): "land_beetle2.py's drawn frames and bridge; the take-off is the landing backwards",
    ("beetle2_air", "melee"): "the horn jab in the air (anim_beetle2.py's f6 clips)",
    ("beetle2_air", "ranged"): "the horn shot in the air (anim_beetle2.py's f6 clips)",
    ("beetle2_air", "special"): "the horn glow in the air (anim_beetle2.py's f6 clips)",
    ("beetle2_air", "death"): "burning up (anim_beetle2.py's f6 clips)",
    ("beetle1", "stand"): "anim_beetle1.py's standing pictures (try c, east redrawn as nb_1)",
    ("beetle1", "walk"): "PixelLab's walking template (south-east r2, east r7 from text; the antennae fixed facing south and north)",
    ("beetle1", "melee"): "the stick hit, PixMiniMax from text (anim_beetle1.py's USE)",
    ("beetle1", "ranged"): "the slingshot, drawn from the rig (rig_beetle1.py)",
    ("beetle1", "special"): "the antennae and stick glowing, PixMiniMax from text (anim_beetle1.py's USE)",
    ("beetle1", "work"): "the scoop, drawn from the rig (rig_beetle1.py)",
    ("beetle1", "death"): "PixMiniMax from text (anim_beetle1.py's USE)",
    ("beetle1_air", "fly"): "the flying loop (air_beetle1.py; facing north and south-east try 3)",
    ("beetle1_air", "land"): "land_beetle1.py's drawn frames and bridge; the take-off is the landing backwards",
    ("beetle1_air", "melee"): "the stick hit in the air, PixMiniMax from text (air_beetle1.py)",
    ("beetle1_air", "ranged"): "the slingshot in the air, drawn from its rig (air_beetle1.py)",
    ("beetle1_air", "special"): "the antennae and stick glowing in the air, PixMiniMax from text (air_beetle1.py)",
    ("beetle1_air", "work"): "the stick poked down twice, drawn from its rig (air_beetle1.py's poke)",
    ("beetle1_air", "death"): "burning up, PixMiniMax from text (air_beetle1.py)",
}
PROJECTILE = {
    "crystal": ("The Megabeast's crystal shot: crystal 3 tumbling, landing in impact 1 (projectile.py)",
                dict(flight="lobbed", ticks=18, apex=44.0, ticks_per_turn=2, range=192.0)),
    "horn": ("The 2x2 beetle's horn shot: the horn turned 16 ways, and its burst (horn_shot.py)", dict(flight="straight")),
    "stone": ("The 1x1 beetle's violet stone: the 9 px glowing core, and its burst (stone_beetle1.py)",
              dict(flight="straight")),
}
# The mask sheets' regions, by palette index, and the colours they're shown in.
REGIONS = {0: ("none", (0, 0, 0)), 1: ("team band", (40, 90, 255)), 2: ("main colour 1", (235, 225, 200)),
           3: ("main colour 2", (150, 70, 200))}


def rnd(v: float) -> int:
    return int(math.floor(v + 0.5))


def layout(items: list[tuple[np.ndarray, float, float]]) -> tuple[int, int, int, int]:
    """The cell that holds every frame with its ground point (its anchor, to the nearest pixel) on
    one point: as wide on each side of the point, so the cell flips onto itself; and that point."""
    left = right = up = down = 0
    for f, ax, ay in items:
        m = opaque(f)
        if not m.any():
            continue
        ys, xs = np.nonzero(m)
        rx, ry = rnd(ax), rnd(ay)
        left, right = max(left, rx - xs.min()), max(right, xs.max() - rx)
        up, down = max(up, ry - ys.min()), max(down, ys.max() - ry)
    px = max(left, right)
    return 2 * px + 1, up + down + 1, px, up


def paste(sheet: np.ndarray, mask: np.ndarray, r: int, c: int, cell: tuple[int, int, int, int],
          f: np.ndarray, ax: float, ay: float) -> None:
    """A frame into its cell, its anchor on the cell's point, its opaque pixels only; and its team
    band into the mask."""
    W, H, PX, PY = cell
    m = opaque(f)
    if not m.any():
        return
    ys, xs = np.nonzero(m)
    ty, tx = r * H + PY - rnd(ay) + ys, c * W + PX - rnd(ax) + xs
    sheet[ty, tx, :3] = f[ys, xs, :3]
    sheet[ty, tx, 3] = 255
    mask[ty, tx] = np.where(team_mask(f)[ys, xs], 1, 0)


def save_mask(mask: np.ndarray, p: Path) -> None:
    im = Image.fromarray(mask.astype(np.uint8), "P")
    pal = [v for i in range(len(REGIONS)) for v in REGIONS[i][1]]
    im.putpalette(pal + [0] * (768 - len(pal)))
    im.save(p, transparency=0, optimize=True)


def fmt(v: float) -> str:
    return f"{v:.2f}".rstrip("0").rstrip(".") if v != int(v) else f"{int(v)}"


def write_unit(out: Path, name: str, form: str, frames: list, index: list, art: dict, other: str | None,
               shot: str, size: int) -> None:
    """One unit form's sheet, mask and manifest, from export_demo.unit_art's frames facing the
    drawn facings."""
    demo = {d: s for s, d in index}
    anims: dict[str, dict[str, list]] = {}
    for facing, anim, i, f, ax, ay, _tail in frames:
        if anim in demo and facing in DRAWN:
            anims.setdefault(demo[anim], {}).setdefault(facing, []).append((i, f, ax, ay))
    order = [s for s, _ in index if s in anims]
    for s in order:
        assert set(anims[s]) == set(DRAWN), (name, s, sorted(anims[s]))
        for d in DRAWN:
            anims[s][d].sort(key=lambda t: t[0])
    cell = layout([(f, ax, ay) for s in order for d in DRAWN for (_, f, ax, ay) in anims[s][d]])
    W, H, PX, PY = cell
    rows = len(order) * len(DRAWN)
    cols = max(len(anims[s][d]) for s in order for d in DRAWN)
    sheet = np.zeros((rows * H, cols * W, 4), np.uint8)
    mask = np.zeros((rows * H, cols * W), np.uint8)
    first = {}
    for k, s in enumerate(order):
        first[s] = k * len(DRAWN)
        for j, d in enumerate(DRAWN):
            for c, (_, f, ax, ay) in enumerate(anims[s][d]):
                paste(sheet, mask, first[s] + j, c, cell, f, ax, ay)
    Image.fromarray(sheet, "RGBA").save(out / f"{name}.png", optimize=True)
    save_mask(mask, out / f"{name}.mask.png")

    lines = [f"# {TITLE[name]} (design/sprite-format.md).",
             "# Written by art-tests/nano-banana-sprites/sheets.py from where each animation was drawn.",
             f'name = "{name}"', f'set = "{SET}"', f'form = "{form}"', f"size = {size}"]
    if other:
        lines.append(f'{"air_form" if form == "ground" else "ground_form"} = "{other}"')
    lines += [f'sheet = "{name}.png"', f'mask = "{name}.mask.png"', f"cell = [{W}, {H}]", f"point = [{PX}, {PY}]",
              "facings = [" + ", ".join(f'"{SHORT[d]}"' for d in DRAWN) + "]", "mirror_west = true"]
    for s in order:
        anchors = {d: anims[s][d][0][2:] for d in DRAWN}
        counts = {d: len(anims[s][d]) for d in DRAWN}
        # One count, or the count facing each way where they differ (the 1x1's landing).
        count = (str(counts[DRAWN[0]]) if len(set(counts.values())) == 1
                 else "{ " + ", ".join(f"{SHORT[d]} = {counts[d]}" for d in DRAWN) + " }")
        lines += ["", f"# {SOURCE[(name, s)]}", f"[{s}]", f"row = {first[s]}", f"frames = {count}",
                  f'play = "{PLAY[s]}"']
        if PLAY[s] in ("once", "loop"):
            lines.append(f"fps = {FPS}")
        if s == "walk":
            lines.append("stride = { " + ", ".join(f"{SHORT[d]} = {art['strides'][d]:.2f}" for d in DRAWN) + " }")
        if s == "jump" and art.get("apex"):
            lines.append(f"apex = {art['apex']:g}")
        if s == "jump" and art.get("air_fps"):
            lines.append(f"air_fps = {art['air_fps']:g}")
        if s == "melee":
            lines.append(f"strike = {STRIKE}")
        if s == "ranged":
            key = "attack" if form == "ground" else "air_attack"
            launch = {d: art["launches"][(key, d)] for d in DRAWN}
            frames_at = {v[0] for v in launch.values()}
            # One frame, or the frame facing each way where they differ (the 2x2's horn).
            at = (str(frames_at.pop()) if len(frames_at) == 1
                  else "{ " + ", ".join(f"{SHORT[d]} = {launch[d][0]}" for d in DRAWN) + " }")
            lines += [f'projectile = "{shot}"', f"launch = {at}"]
            parts = []
            for d in DRAWN:
                _, dx, dy, lift = launch[d]
                ax, ay = anchors[d]
                # From the cell's point, which is the anchor to the nearest pixel: the projectile
                # starts where it did, and its shadow moves with the ground point.
                parts.append(f"{SHORT[d]} = [{dx + ax - rnd(ax):.1f}, {dy:.1f}, {lift + rnd(ay) - ay:.1f}]")
            lines.append("from = { " + ", ".join(parts) + " }")
    (out / f"{name}.toml").write_bytes(("\r\n".join(lines) + "\r\n").encode("utf-8"))
    print(name, f"cell {W}x{H}, point ({PX}, {PY}),", rows, "rows,", cols, "columns:", ", ".join(order))


def write_projectile(out: Path, name: str, art: dict) -> None:
    """A projectile's sheet and manifest: its flight frames in row 0, each held by its middle, and
    its impact in row 1, held by the spot it strikes."""
    shot = sorted([e for e in art["effects"] if e[0] == "shot"], key=lambda e: e[1])
    hit = sorted([e for e in art["effects"] if e[0] == "hit"], key=lambda e: e[1])
    cell = layout([(f, ax, ay) for _, _, f, ax, ay in shot + hit])
    W, H, PX, PY = cell
    cols = max(len(shot), len(hit))
    sheet = np.zeros((2 * H, cols * W, 4), np.uint8)
    mask = np.zeros((2 * H, cols * W), np.uint8)
    for r, row in enumerate((shot, hit)):
        for c, (_, _, f, ax, ay) in enumerate(row):
            paste(sheet, mask, r, c, cell, f, ax, ay)
    Image.fromarray(sheet, "RGBA").save(out / f"{name}.png", optimize=True)
    title, flight = PROJECTILE[name]
    lines = [f"# {title} (design/sprite-format.md).",
             "# Written by art-tests/nano-banana-sprites/sheets.py.",
             f'name = "{name}"', f'set = "{SET}"', 'kind = "projectile"', f'sheet = "{name}.png"',
             f"cell = [{W}, {H}]", f"point = [{PX}, {PY}]", f'flight = "{flight["flight"]}"']
    if flight["flight"] == "straight":
        speed, ticks, height = art["straight"]
        lines += [f"speed = {fmt(speed)}", f"strike_height = {fmt(height)}"]
    else:
        lines += [f"ticks = {flight['ticks']}", f"apex = {fmt(flight['apex'])}", f"range = {fmt(flight['range'])}"]
    lines += ["", "[shot]", "row = 0", f"frames = {len(shot)}"]
    if flight["flight"] == "straight":
        lines.append("turns = true")
    else:
        lines += ["turns = false", f"ticks_per_frame = {flight['ticks_per_turn']}"]
    lines += ["", "[hit]", "row = 1", f"frames = {len(hit)}"]
    lines.append(f"ticks_per_frame = {art['straight'][1]}" if flight["flight"] == "straight" else f"fps = {FPS}")
    (out / f"{name}.toml").write_bytes(("\r\n".join(lines) + "\r\n").encode("utf-8"))
    print(name, f"cell {W}x{H}, point ({PX}, {PY}),", len(shot), "flight frames,", len(hit), "impact frames")


def convert() -> None:
    """The beetle set's sheets, from where each animation was drawn, as the demo had them."""
    import export_demo as E
    out = ART / SET
    out.mkdir(parents=True, exist_ok=True)
    for unit, (ground, air, shot) in FORMS.items():
        art = E.unit_art(unit, E.UNITS[unit])
        write_unit(out, ground, "ground", art["frames"], GROUND, art, air, shot, SIZE[unit])
        if air:
            write_unit(out, air, "air", art["frames"], AIR, art, ground, shot, SIZE[unit])
        write_projectile(out, shot, art)


def manifest(name: str) -> dict:
    return tomllib.loads((ART / SET / f"{name}.toml").read_text(encoding="utf-8"))


def load(unit: str) -> dict:
    """A unit from its sheets, in export_demo.unit_art's shape, all eight facings, the west side
    flipped; with masks, the team band of each frame by id, as its mask sheet marks it."""
    ground, air, shot = FORMS[unit]
    frames, masks, strides, launches, effects = [], {}, {}, {}, []
    apex = air_fps = 0.0
    for name, index in ((ground, GROUND), (air, AIR)):
        if name is None:
            continue
        m = manifest(name)
        sheet = np.asarray(Image.open(ART / SET / m["sheet"]).convert("RGBA"))
        team = np.asarray(Image.open(ART / SET / m["mask"])) == 1
        W, H = m["cell"]
        PX, PY = m["point"]
        drawn = [LONG[s] for s in m["facings"]]
        for s, demo in index:
            if s not in m:
                continue
            a = m[s]
            for facing in FACINGS:
                src = MIRROR.get(facing, facing) if m["mirror_west"] else facing
                r = a["row"] + drawn.index(src)
                count = a["frames"][SHORT[src]] if isinstance(a["frames"], dict) else a["frames"]
                for i in range(count):
                    f = sheet[r * H:(r + 1) * H, i * W:(i + 1) * W]
                    k = team[r * H:(r + 1) * H, i * W:(i + 1) * W]
                    if facing != src:
                        f, k = f[:, ::-1], k[:, ::-1]
                    f = f.copy()
                    frames.append((facing, demo, i, f, float(PX), float(PY), False))
                    masks[id(f)] = k.copy()
                if "stride" in a:
                    strides[facing] = float(a["stride"][SHORT[src]])
                if s == "jump":
                    apex, air_fps = float(a.get("apex", 0.0)), float(a.get("air_fps", 0.0))
                if "from" in a:
                    dx, dy, lift = a["from"][SHORT[src]]
                    k = a["launch"][SHORT[src]] if isinstance(a["launch"], dict) else a["launch"]
                    launches[(demo, facing)] = (k, -dx if facing != src else dx, dy, lift)
    m = manifest(shot)
    sheet = np.asarray(Image.open(ART / SET / m["sheet"]).convert("RGBA"))
    W, H = m["cell"]
    PX, PY = m["point"]
    for anim in ("shot", "hit"):
        r = m[anim]["row"]
        for i in range(m[anim]["frames"]):
            effects.append((anim, i, sheet[r * H:(r + 1) * H, i * W:(i + 1) * W].copy(), float(PX), float(PY)))
    straight = (m["speed"], m["hit"]["ticks_per_frame"], m["strike_height"]) if m["flight"] == "straight" else None
    return dict(frames=frames, masks=masks, strides=strides, launches=launches, effects=effects, straight=straight,
                apex=apex, air_fps=air_fps)


def _box(f: np.ndarray) -> tuple[int, int, int, int] | None:
    m = opaque(f)
    if not m.any():
        return None
    ys, xs = np.nonzero(m)
    return ys.min(), ys.max() + 1, xs.min(), xs.max() + 1


def check() -> None:
    """Each unit read back from its sheets against the frames it was written from: every frame's
    opaque pixels the same, and its team band; where they sit from the ground point, the most it
    moved; the strides, launches, projectile and impact frames."""
    import export_demo as E
    for unit in FORMS:
        old, new = E.unit_art(unit, E.UNITS[unit]), load(unit)

        def by_key(art):
            return {(fa, an, i): (f, ax, ay) for fa, an, i, f, ax, ay, _ in art["frames"]}
        o, n = by_key(old), by_key(new)
        assert o.keys() == n.keys(), (unit, set(o) ^ set(n))
        moved = {}
        for key in o:
            (fo, axo, ayo), (fn, axn, ayn) = o[key], n[key]
            bo, bn = _box(fo), _box(fn)
            assert (bo is None) == (bn is None), key
            if bo is None:
                continue
            co, cn = fo[bo[0]:bo[1], bo[2]:bo[3]], fn[bn[0]:bn[1], bn[2]:bn[3]]
            assert co.shape == cn.shape, (key, co.shape, cn.shape)
            mo, mn = opaque(co), opaque(cn)
            assert (mo == mn).all() and (co[mo][:, :3] == cn[mn][:, :3]).all(), key
            assert (team_mask(co) == new["masks"][id(fn)][bn[0]:bn[1], bn[2]:bn[3]]).all(), key
            d = max(abs((bo[2] - axo) - (bn[2] - axn)), abs((bo[0] - ayo) - (bn[0] - ayn)))
            side = "west side" if key[0] in MIRROR else "drawn side"
            moved[side] = max(moved.get(side, 0.0), d)
        stride = max(abs(old["strides"][f] - new["strides"][f]) for f in FACINGS)
        assert (old["apex"], old["air_fps"]) == (new["apex"], new["air_fps"]), unit
        # Where each projectile leaves from, against the attack's first frame's pixels.
        launch = {}
        for (anim, facing), (k, dx, dy, lift) in old["launches"].items():
            k2, dx2, dy2, lift2 = new["launches"][(anim, facing)]
            assert k == k2, (anim, facing)
            (fo, axo, ayo), (fn, axn, ayn) = o[(facing, anim, 0)], n[(facing, anim, 0)]
            bo, bn = _box(fo), _box(fn)
            # Where the projectile starts, against the pixels; its shadow may move with the ground point.
            d = max(abs((axo + dx - bo[2]) - (axn + dx2 - bn[2])),
                    abs((ayo + dy - lift - bo[0]) - (ayn + dy2 - lift2 - bn[0])))
            side = "west side" if facing in MIRROR else "drawn side"
            launch[side] = max(launch.get(side, 0.0), d)
        eo = {(a, i): (f, ax, ay) for a, i, f, ax, ay in old["effects"]}
        en = {(a, i): (f, ax, ay) for a, i, f, ax, ay in new["effects"]}
        assert eo.keys() == en.keys(), unit
        emoved = 0.0
        for key in eo:
            (fo, axo, ayo), (fn, axn, ayn) = eo[key], en[key]
            bo, bn = _box(fo), _box(fn)
            co, cn = fo[bo[0]:bo[1], bo[2]:bo[3]], fn[bn[0]:bn[1], bn[2]:bn[3]]
            assert co.shape == cn.shape and (opaque(co) == opaque(cn)).all(), key
            assert (co[opaque(co)][:, :3] == cn[opaque(cn)][:, :3]).all(), key
            emoved = max(emoved, abs((bo[2] - axo) - (bn[2] - axn)), abs((bo[0] - ayo) - (bn[0] - ayn)))
        assert old["straight"] == new["straight"] or old["straight"] is None, (old["straight"], new["straight"])
        print(f"{unit}: {len(o)} frames and {len(eo)} effect frames, the same pixels and team band; the ground "
              f"point moved at most {', '.join(f'{v:.2f} px ({k})' for k, v in sorted(moved.items()))}, the effects' "
              f"{emoved:.2f}; strides within {stride:.3f}; launches within "
              f"{', '.join(f'{v:.2f} px ({k})' for k, v in sorted(launch.items()))}")


def preview(name: str, scale: int = 2) -> Path:
    """previews/sheet_<name>.png: a sheet x2 on the ground colour, its cells outlined, its point
    marked in each, each row named on the left."""
    import check as ck
    m = manifest(name)
    sheet = Image.open(ART / SET / m["sheet"]).convert("RGBA")
    W, H = m["cell"]
    PX, PY = m["point"]
    fac = m.get("facings")
    names = {}
    for key, a in m.items():
        if isinstance(a, dict) and "row" in a:
            for j, s in enumerate(fac or [""]):
                names[a["row"] + j] = f"{key} {s}".strip()
    rows, cols = sheet.height // H, sheet.width // W
    LW = 110
    font = ImageFont.truetype("arial.ttf", 14)
    big = sheet.resize((sheet.width * scale, sheet.height * scale), Image.NEAREST)
    im = Image.new("RGB", (LW + big.width + 1, 30 + big.height + 1), (30, 30, 30))
    dr = ImageDraw.Draw(im)
    dr.text((6, 6), f"{name}: cell {W}x{H}, point ({PX}, {PY}) marked, x{scale}", fill=(240, 240, 240), font=font)
    for r in range(rows):
        dr.text((6, 30 + r * H * scale + H * scale // 2 - 8), names.get(r, ""), fill=(200, 200, 160), font=font)
        for c in range(cols):
            x, y = LW + c * W * scale, 30 + r * H * scale
            dr.rectangle([x, y, x + W * scale, y + H * scale], fill=ck.GROUND, outline=(70, 70, 70))
    im.paste(big, (LW, 30), big)
    for r in range(rows):
        for c in range(cols):
            cx, cy = LW + (c * W + PX) * scale + scale // 2, 30 + (r * H + PY) * scale + scale // 2
            dr.line([cx - 3, cy, cx + 3, cy], fill=(255, 80, 80))
            dr.line([cx, cy - 3, cx, cy + 3], fill=(255, 80, 80))
    p = HERE / "previews" / f"sheet_{name}.png"
    im.save(p, optimize=True)
    print(p, im.size)
    return p


if __name__ == "__main__":
    cmd, args = (sys.argv[1] if len(sys.argv) > 1 else ""), sys.argv[2:]
    {"convert": convert, "check": check, "preview": lambda: [preview(a) for a in args]}.get(cmd, lambda: print(__doc__))()
