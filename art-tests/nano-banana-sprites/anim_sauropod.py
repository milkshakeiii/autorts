#!/usr/bin/env python3
"""The 4x4 sauropod's animations. Its standing pictures are PixelLab's turn from Henry's pick, es_1 (sauropod.py
turn), with south redrawn by Nano Banana from es_1 (sauropod.py front_of). Henry, of the turn: "i think south is
angled too far west, that's the only problem I saw"; of the new souths: "so_1". It walks on four legs, so its walk is
PixelLab's own walking template on one of its four-legged animal skeletons (design/art.md: "PixelLab has four-legged
animal skeletons, which it lacked for six"); design/rigging.md keeps the rig for gaits the template gets wrong.

    python anim_sauropod.py stance           # the standing pictures: so_1 south, the turn's other four, west mirrored
    python anim_sauropod.py import           # the standing pictures as a PixelLab character
    python anim_sauropod.py walk [DIR ...] [rN]  # PixelLab's walking template; default the 5 facings; rN a reroll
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
USE = {"walk": {"*": ""}}
GIFS = {"walk": ("walk, PixelLab's walking template", 0, 3)}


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
    """PixelLab's walking template (run_pl.py's pixminimax-walking). A tag (rN) draws a reroll beside the first."""
    import_char()
    for d in directions or DIRS5:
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


if __name__ == "__main__":
    cmd, args = (sys.argv[1] if len(sys.argv) > 1 else ""), sys.argv[2:]
    {"stance": stance, "import": import_char,
     "walk": lambda: walk([a for a in args if a in P.DIRS8] or None, next((a for a in args if REROLL.match(a)), "")),
     "fetch": lambda: P.fetch(UNIT, ROUTE), "gif": lambda: gif(args[0])}.get(cmd, lambda: print(__doc__))()
