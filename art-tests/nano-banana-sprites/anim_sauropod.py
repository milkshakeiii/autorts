#!/usr/bin/env python3
"""The 4x4 sauropod's animations. Its standing pictures are PixelLab's turn from Henry's pick, es_1 (sauropod.py
turn), with south redrawn by Nano Banana from es_1 (sauropod.py front_of). Henry, of the turn: "i think south is
angled too far west, that's the only problem I saw"; of the new souths: "so_1". It walks on four legs, so its walk is
PixelLab's own walking template on one of its four-legged animal skeletons (design/art.md: "PixelLab has four-legged
animal skeletons, which it lacked for six"); design/rigging.md keeps the rig for gaits the template gets wrong.

    python anim_sauropod.py stance           # the standing pictures: so_1 south, the turn's other four, west mirrored
    python anim_sauropod.py import           # the standing pictures as a PixelLab character
    python anim_sauropod.py walk [DIR ...] [rN] [text]  # PixelLab's walking template; default the 5 facings; rN
                                             # a reroll; text PixMiniMax from PLOD[rN], FACES's words first
    python anim_sauropod.py compare TAG ..   # previews/sauropod_walk_compare.gif: each facing's walks side by side
    python anim_sauropod.py fetch            # download the character's ZIP
    python anim_sauropod.py gif KIND         # previews/sauropod_<kind>.gif, all eight facings, the west side mirrored
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

import check as ck
import pl
import run_pl as P
import sauropod as S

HERE = Path(__file__).resolve().parent
UNIT, ROUTE = "sauropod", "char"
REROLL = re.compile(r"r\d+$")
TURN = S.turn_dir()
STANCE = S.TURNS / "stance"
DIRS5 = P.DIRS5
SOUTH = S.OUT / "so_1.png"  # Henry: "so_1"

P.DESC[UNIT] = S.TURN_TEXT
# Of PixelLab's four-legged skeletons (bear, cat, dog, horse, lion), the horse's has the long legs and the long raised
# neck nearest a Brachiosaurus's (Claude's choice).
P.TEMPLATE[UNIT] = "horse"
# run_pl.py looks up a walk text for every unit; the walking template doesn't use it, a walk from text would.
P.MOTION[UNIT] = ("walking forward slowly on its four pillar legs, the legs on each side stepping one after the other, "
                  "its body steady, its long neck held high and swaying a little")

# Henry, of the template walk: "it looks like a puppy running for a treat". The game plays a walk by distance moved,
# so its pace is the unit's speed; what reads as a puppy is the motion: the legs lift high, as a horse's walk, and
# the tail straightens and curls back once a loop (Claude's read). So the walk is drawn from text instead (1
# generation a facing), as the ostrich's were: the facing's words first (FACES, the ostrich's wording), then a slow,
# heavy plod (PLOD, Claude's text). r2 says how the legs move and that the rest stays level; r3 says only the legs
# move and the rest is carried still as one piece, as the ostrich's r6 did, and that the cycle loops.
FACES = {"south": ("It faces the viewer straight on and walks straight toward the viewer, down the picture, and keeps "
                   "facing the viewer: its face and chest stay toward the viewer, and it never turns. "),
         "south-east": ("It faces toward the lower right, at a diagonal, and walks diagonally down and to the right "
                        "across the picture, toward the viewer, and keeps facing that way: its face, chest and right "
                        "side stay toward the viewer, and it never turns side on. "),
         "east": ("It is seen side on, facing right, and walks to the right across the picture, and keeps facing "
                  "right: it never turns toward the viewer or away. "),
         "north-east": ("It faces toward the upper right, at a diagonal, away from the viewer, and walks diagonally up "
                        "and to the right across the picture, and keeps facing that way: its back and right side stay "
                        "toward the viewer, and it never turns side on. "),
         "north": ("It is seen from behind: its back is toward the viewer and it walks away, straight up the picture, "
                   "and keeps facing away. ")}
PLOD = {"r2": ("It walks slowly and heavily, like an elephant, one leg at a time: each of its four thick pillar legs "
               "lifts its foot only a little off the ground, swings it forward and sets it down flat, the legs kept "
               "nearly straight. Its body stays level and moves forward steadily with only a slight sway, its long "
               "neck raised and steady."),
        "r3": ("Only its legs move. It plods slowly and heavily on its four thick pillar legs, one leg at a time, in a "
               "steady rhythm through one full stride cycle that loops: each foot lifts only a little and sets down "
               "flat, the legs kept nearly straight, and the last frame leads straight back into the first. Its body, "
               "neck, head and tail stay still, all one piece, carried level above its legs.")}
WALKS = {"": "template", **{t: "text" for t in PLOD}}
_DIR = {"d": ""}  # the facing being drawn, for FACES


def _body(unit: str, kind: str, mode: str, tag: str = "") -> dict:
    if unit != UNIT or mode != "pixminimax" or kind != "walk":
        return _orig(unit, kind, mode, tag)
    return {"mode": "pixminimax", "action_description": FACES[_DIR["d"]] + PLOD[tag], "frame_count": 8,
            "keep_first_frame": False}


_orig, P.anim_body = P.anim_body, _body
# Henry, mid-draw: "north and south are better than the rest though". So only south-east, east and north-east were
# drawn from text (6 generations). Claude's read (compare first r2 r3): r2 keeps the tail curled facing east and
# north-east, its legs stepping under a steady body; facing south-east it still straightens the tail and curls it
# back. r3 straightens the tail facing south-east and east, though it says the tail stays still. Claude's measure,
# the change in the legs' outline (bottom 20 rows) from frame to frame: r2 loops evenly (from the last frame back to
# the first 196, 318 and 205, against 87 to 463 between the others), r3 jumps there (445, 656, 466 against 126 to
# 549). Claude's picks, for Henry to judge: the template facing south and north, r2 the rest.
USE = {"walk": {"*": "r2", "south": "", "north": ""}}
GIFS = {"walk": ("walk: the template facing S and N, plod r2 the rest", 0, 3)}


def stance() -> None:
    """The five facings: so_1 south, on the turn's canvas with its feet on the same row as the pick's (centred), and
    the turn's south-east, east, north-east and north; the west side mirrored from the east side's, as its walks are."""
    STANCE.mkdir(parents=True, exist_ok=True)
    for d in DIRS5:
        Image.open(TURN / f"{d}.png").convert("RGBA").save(STANCE / f"{d}.png")
    feet = Image.open(TURN / "first_frame.png").getbbox()[3]
    so = Image.open(SOUTH).convert("RGBA")
    so = so.crop(so.getbbox())
    canvas = Image.new("RGBA", (S.CANVAS, S.CANVAS), (0, 0, 0, 0))
    canvas.paste(so, ((S.CANVAS - so.width) // 2, feet - so.height))
    canvas.save(STANCE / "south.png")
    for d, src in ck.MIRROR_OF.items():
        Image.open(STANCE / f"{src}.png").convert("RGBA").transpose(Image.Transpose.FLIP_LEFT_RIGHT).save(
            STANCE / f"{d}.png")
    print("saved", STANCE, {d: Image.open(STANCE / f"{d}.png").getbbox() for d in P.DIRS8})


def import_char(route: str = ROUTE) -> None:
    """The standing pictures as a PixelLab character: every direction is supplied, so the import draws nothing."""
    if UNIT in P.ids() and route in P.ids()[UNIT]:
        print("already imported", P.ids()[UNIT][route]["character_id"])
        return
    body = {"description": S.TURN_TEXT, "reference_image": pl.b64(STANCE / "south.png"),
            "direction_images": {d: pl.b64(STANCE / f"{d}.png") for d in P.DIRS8 if d != "south"},
            "view": "high top-down", "template_id": P.TEMPLATE[UNIT], "name": "4x4 sauropod (standing pictures)",
            "no_background": True}
    r = pl.post("/create-character-v3", body, estimate=1, tag="sauropod_import")
    j = pl.wait(r["background_job_id"])
    P.update_ids(lambda d: d.setdefault(UNIT, {}).__setitem__(route, {
        "character_id": r["character_id"], "import_usage": r.get("usage"), "import_job_usage": j.get("usage"),
        "view_px": S.CANVAS}))
    print("imported", r["character_id"], r.get("usage"), j.get("usage"))


def walk(directions: list[str] | None = None, tag: str = "", mode: str = "pixminimax-walking") -> None:
    """PixelLab's walking template (run_pl.py's pixminimax-walking); with mode pixminimax, PixMiniMax from text
    (FACES's words, then PLOD[tag]). A tag (rN) draws beside the first."""
    import_char()
    for d in directions or DIRS5:
        _DIR["d"] = d
        print(P.animate(UNIT, ROUTE, "walk", mode, [d], tag=tag))
    P.fetch(UNIT, ROUTE)


def key(kind: str, tag: str) -> str:
    return ck.canon(f"{kind}_pixminimax" + (f"_{tag}" if tag else ""))


def frames(kind: str) -> dict:
    """Each of the eight facings' frames, from the draw USE picks; the west side mirrored. Each with its standing
    picture placed on the animation's canvas, and its name."""
    c = ck.load_char(UNIT, ROUTE)
    out = {}
    for d in ck.DIRS:
        base = ck.MIRROR_OF.get(d, d)
        tag = USE[kind].get(base, USE[kind]["*"])
        if (key(kind, tag), base) not in c["anims"]:
            continue
        anim = c["anims"][(key(kind, tag), base)]
        s = np.asarray(Image.open(STANCE / f"{base}.png").convert("RGBA"))
        ox, oy = ck._place_anim(s, anim, ends_standing=kind != "death")
        held = np.zeros_like(anim[0])
        held[oy:oy + s.shape[0], ox:ox + s.shape[1]] = s
        if base != d:
            anim, held = [f[:, ::-1] for f in anim], held[:, ::-1]
        name = d + (f" ({ck.SHORT[base]} flipped)" if base != d else "") + (f" [{tag}]" if tag else "")
        out[d] = (held, anim, name)
    return out


def gif(kind: str, scale: int = 2, hold: int = 5) -> Path | None:
    """One animation in all eight facings at 10 fps, each play starting from the standing picture held `hold`
    frames; a death then holds its last frame."""
    fr = frames(kind)
    if not fr:
        print("nothing drawn for", kind)
        return None
    title, last, reps = GIFS[kind]
    seqs = {d: [held] * hold + anim * reps + [anim[-1]] * last for d, (held, anim, _) in fr.items()}
    dirs = list(fr)
    H = max(s[0].shape[0] for s in seqs.values())
    W = max(s[0].shape[1] for s in seqs.values())
    cols, TOP, PAD = 4, 22, 6
    rows = (len(dirs) + cols - 1) // cols
    cw, ch = W * scale, H * scale + TOP
    big = ck.soldier.font(15)
    per = len(fr[dirs[0]][1])
    out = []
    for t in range(len(seqs[dirs[0]])):
        im = Image.new("RGB", (cols * (cw + PAD) + PAD, rows * (ch + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        k = 0 if t < hold else (t - hold) % per + 1 if t < hold + per * reps else per
        dr.text((PAD, 4), f"4x4 sauropod: {title}, frame {k}. x{scale}, 10 fps", fill=(240, 240, 240), font=big)
        for i, dd in enumerate(dirs):
            x0, y0 = PAD + (i % cols) * (cw + PAD), 26 + PAD + (i // cols) * (ch + PAD)
            dr.text((x0 + 2, y0 + 2), fr[dd][2], fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.GROUND)
            f = seqs[dd][t]
            fh, fw = f.shape[:2]
            b = ck.up(f, scale)
            im.paste(b, (x0 + (W - fw) * scale // 2, y0 + TOP + (H - fh) * scale // 2), b)
        out.append(im)
    p = HERE / "previews" / f"sauropod_{kind}.gif"
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out), "frames")
    return p


def overlap(a: np.ndarray, b: np.ndarray) -> float:
    """How much two outlines cover each other (intersection over union)."""
    a, b = a[..., 3] > 128, b[..., 3] > 128
    return float((a & b).sum() / max((a | b).sum(), 1))


def compare(tags: list[str], kind: str = "walk", scale: int = 2, hold: int = 5) -> Path:
    """previews/sauropod_<kind>_compare.gif: every drawn facing a row, every draw a column ("first" for the first),
    each from that facing's standing picture held `hold` frames, then three loops; each named with how well its
    first and last frames sit on the standing picture (Claude's measure)."""
    c = ck.load_char(UNIT, ROUTE)
    cells = {}
    for d in DIRS5:
        s = np.asarray(Image.open(STANCE / f"{d}.png").convert("RGBA"))
        for spec in tags:
            t = "" if spec == "first" else spec
            if (key(kind, t), d) not in c["anims"]:
                continue
            anim = c["anims"][(key(kind, t), d)]
            ox, oy = ck._place_anim(s, anim)
            held = np.zeros_like(anim[0])
            held[oy:oy + s.shape[0], ox:ox + s.shape[1]] = s
            fit = (overlap(held, anim[0]) + overlap(held, anim[-1])) / 2
            what = f"{d}, {spec}: {WALKS.get(t, t)}"
            print(f"{what}, on the standing picture {fit:.2f}")
            cells[(d, spec)] = (f"{what}, ends {fit:.2f}", [held] * hold + anim * 3)
    H = max(f[0].shape[0] for _, f in cells.values())
    W = max(f[0].shape[1] for _, f in cells.values())
    TOP, PAD = 20, 6
    cw, ch = W * scale, H * scale + TOP
    big = ck.soldier.font(14)
    n = max(len(f) for _, f in cells.values())
    out = []
    for t in range(n):
        im = Image.new("RGB", (len(tags) * (cw + PAD) + PAD, len(DIRS5) * (ch + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        k = 0 if t < hold else (t - hold) % 8 + 1
        dr.text((PAD, 4), f"4x4 sauropod: {kind}s side by side, frame {k}. x{scale}, 10 fps", fill=(240, 240, 240),
                font=big)
        for r, d in enumerate(DIRS5):
            for i, spec in enumerate(tags):
                if (d, spec) not in cells:
                    continue
                name, seq = cells[(d, spec)]
                x0, y0 = PAD + i * (cw + PAD), 26 + PAD + r * (ch + PAD)
                dr.text((x0 + 2, y0 + 2), name, fill=(200, 200, 160), font=big)
                dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.GROUND)
                f = seq[min(t, len(seq) - 1)]
                b = ck.up(f, scale)
                im.paste(b, (x0 + (W - f.shape[1]) * scale // 2, y0 + TOP + (H - f.shape[0]) * scale // 2), b)
        out.append(im)
    p = HERE / "previews" / f"sauropod_{kind}_compare.gif"
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out), "frames")
    return p


if __name__ == "__main__":
    cmd, args = (sys.argv[1] if len(sys.argv) > 1 else ""), sys.argv[2:]
    {"stance": stance, "import": import_char,
     "walk": lambda: walk([a for a in args if a in P.DIRS8] or None, next((a for a in args if REROLL.match(a)), ""),
                        "pixminimax" if "text" in args else "pixminimax-walking"),
     "compare": lambda: compare(args),
     "fetch": lambda: P.fetch(UNIT, ROUTE), "gif": lambda: gif(args[0])}.get(cmd, lambda: print(__doc__))()
