#!/usr/bin/env python3
"""The 2x2 raptor's animations. Its standing pictures are PixelLab's turn from Henry's pick, real_se_8
(raptor.py turn); Henry, of the eight facings: "They pass". It walks on two legs, so its walk is PixelLab's own
walking template, as the scout's and the 1x1 beetle's are (anim_beetle1.py); design/rigging.md keeps the rig for
gaits the template gets wrong.

    python anim_raptor.py stance             # the standing pictures: five facings as turned, the west side mirrored
    python anim_raptor.py import             # the standing pictures as a PixelLab character
    python anim_raptor.py walk [DIR ...] [rN]  # PixelLab's walking template; default the 5 facings; rN a reroll
    python anim_raptor.py fetch              # download the character's ZIP
    python anim_raptor.py gif KIND           # previews/raptor_<kind>.gif, all eight facings, the west side mirrored
    python anim_raptor.py team KIND          # the team colour's pixels in each facing's frames (does it flicker?)
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

import check as ck
import pl
import raptor as R
import run_pl as P

HERE = Path(__file__).resolve().parent
UNIT, ROUTE = "raptor", "char"
REROLL = re.compile(r"r\d+$")
TURN = R.turn_dir()
STANCE = R.TURNS / "stance"
DIRS5 = P.DIRS5

P.DESC[UNIT] = R.TURN_BODY
P.TEMPLATE[UNIT] = "mannequin"  # two legs, as the scout's and the 1x1 beetle's
# run_pl.py looks up a walk text for every unit; the walking template doesn't use it, a walk from text would.
P.MOTION[UNIT] = ("walking forward on its two legs with even steps, legs alternating, its body level, its head "
                  "steady and its tail held out behind it, the katana held still in its hand")
USE = {"walk": {"*": ""}}
GIFS = {"walk": ("walk, PixelLab's walking template", 0, 3)}


def stance() -> None:
    """The five facings as turned, and the west side mirrored from the east side's: the west walks are the
    east walks mirrored, so the standing pictures are too, and a unit starting to walk doesn't jump."""
    STANCE.mkdir(parents=True, exist_ok=True)
    for d in DIRS5:
        Image.open(TURN / f"{d}.png").convert("RGBA").save(STANCE / f"{d}.png")
    for d, src in ck.MIRROR_OF.items():
        Image.open(TURN / f"{src}.png").convert("RGBA").transpose(Image.Transpose.FLIP_LEFT_RIGHT).save(
            STANCE / f"{d}.png")
    print("saved", STANCE)


def import_char(route: str = ROUTE) -> None:
    """The standing pictures as a PixelLab character: every direction is supplied, so the import draws nothing."""
    if UNIT in P.ids() and route in P.ids()[UNIT]:
        print("already imported", P.ids()[UNIT][route]["character_id"])
        return
    body = {"description": R.TURN_BODY, "reference_image": pl.b64(STANCE / "south.png"),
            "direction_images": {d: pl.b64(STANCE / f"{d}.png") for d in P.DIRS8 if d != "south"},
            "view": "high top-down", "template_id": P.TEMPLATE[UNIT], "name": "2x2 raptor (standing pictures)",
            "no_background": True}
    r = pl.post("/create-character-v3", body, estimate=1, tag="raptor_import")
    j = pl.wait(r["background_job_id"])
    P.update_ids(lambda d: d.setdefault(UNIT, {}).__setitem__(route, {
        "character_id": r["character_id"], "import_usage": r.get("usage"), "import_job_usage": j.get("usage"),
        "view_px": R.CANVAS}))
    print("imported", r["character_id"], r.get("usage"), j.get("usage"))


def walk(directions: list[str] | None = None, tag: str = "") -> None:
    """PixelLab's walking template (run_pl.py's pixminimax-walking). A tag (rN) draws a reroll beside the first."""
    import_char()
    for d in directions or DIRS5:
        print(P.animate(UNIT, ROUTE, "walk", "pixminimax-walking", [d], tag=tag))
    P.fetch(UNIT, ROUTE)


def key(kind: str, tag: str) -> str:
    return ck.canon(f"{kind}_pixminimax" + (f"_{tag}" if tag else ""))


def frames(kind: str) -> dict:
    """Each of the eight facings' frames, from the draw USE picks; the west side mirrored where it isn't drawn.
    Each with its standing picture placed on the animation's canvas, and its name."""
    c = ck.load_char(UNIT, ROUTE)
    out = {}
    for d in ck.DIRS:
        src = d if (key(kind, USE[kind].get(d, USE[kind]["*"])), d) in c["anims"] else ck.MIRROR_OF.get(d)
        tag = USE[kind].get(src, USE[kind]["*"]) if src else ""
        if src is None or (key(kind, tag), src) not in c["anims"]:
            continue
        anim = c["anims"][(key(kind, tag), src)]
        s = np.asarray(Image.open(STANCE / f"{src}.png").convert("RGBA"))
        ox, oy = ck._place_anim(s, anim, ends_standing=kind != "death")
        held = np.zeros_like(anim[0])
        held[oy:oy + s.shape[0], ox:ox + s.shape[1]] = s
        if src != d:
            anim, held = [f[:, ::-1] for f in anim], held[:, ::-1]
        out[d] = (held, anim, (d if src == d else f"{d} ({ck.SHORT[src]} flipped)") + (f" [{tag}]" if tag else ""))
    return out


def gif(kind: str, scale: int = 4, hold: int = 5) -> Path | None:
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
        dr.text((PAD, 4), f"2x2 raptor: {title}, frame {k}. x{scale}, 10 fps", fill=(240, 240, 240), font=big)
        for i, dd in enumerate(dirs):
            x0, y0 = PAD + (i % cols) * (cw + PAD), 26 + PAD + (i // cols) * (ch + PAD)
            dr.text((x0 + 2, y0 + 2), fr[dd][2], fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.GROUND)
            f = seqs[dd][t]
            fh, fw = f.shape[:2]
            b = ck.up(f, scale)
            im.paste(b, (x0 + (W - fw) * scale // 2, y0 + TOP + (H - fh) * scale // 2), b)
        out.append(im)
    p = HERE / "previews" / f"raptor_{kind}.gif"
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out), "frames")
    return p


def team(kind: str) -> None:
    """Claude's measure: the team colour's pixels in each drawn facing, standing then frame by frame, and whether
    any frame touches the canvas edge."""
    for d, (held, anim, name) in frames(kind).items():
        if d in ck.MIRROR_OF:
            continue
        n0 = int(ck.team_mask(held).sum())
        ns = [int(ck.team_mask(f).sum()) for f in anim]
        edge = [i + 1 for i, f in enumerate(anim) if f[..., 3].any() and (
            f[0, :, 3].any() or f[-1, :, 3].any() or f[:, 0, 3].any() or f[:, -1, 3].any())]
        print(f"{name:12s} canvas {anim[0].shape[1]}x{anim[0].shape[0]} standing {n0}, frames {ns}, "
              f"touches the edge in {edge or 'none'}")


if __name__ == "__main__":
    cmd, args = (sys.argv[1] if len(sys.argv) > 1 else ""), sys.argv[2:]
    {"stance": stance, "import": import_char,
     "walk": lambda: walk([a for a in args if a in P.DIRS8] or None, next((a for a in args if REROLL.match(a)), "")),
     "fetch": lambda: P.fetch(UNIT, ROUTE), "gif": lambda: gif(args[0]),
     "team": lambda: team(args[0])}.get(cmd, lambda: print(__doc__))()
