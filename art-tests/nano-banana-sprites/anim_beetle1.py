#!/usr/bin/env python3
"""The 1x1 beetle's animations, on the 2x2's route (anim_beetle2.py, design/rigging.md). Its
standing pictures are Henry's pick of PixelLab's turns from his pair (beetle1.py turn_pair):
"c". It walks on two legs, so its walk is PixelLab's own walking template, as the scout's is
(run_pl.py small); rigging.md: for two-legged units that walk was "very usable".

    python anim_beetle1.py stance             # try c's eight facings as the standing pictures
    python anim_beetle1.py west_sheet         # previews/beetle1_west.png: try c's west side beside
                                              # the east side mirrored, the tools swapping hands
    python anim_beetle1.py import             # the standing pictures as a PixelLab character
    python anim_beetle1.py walk [DIR ...] [rN] [text]  # PixelLab's walking template; default the 5 facings;
                                              # rN a reroll beside the first, text PixMiniMax from MOTION
    python anim_beetle1.py compare DIR [KIND] rN..  # previews/beetle1_<KIND>_<DIR>.gif: that facing's walks (or
                                              # draws of KIND) side by side
    python anim_beetle1.py fix_antennae       # the walk facing south and north, the standing antennae on each frame
    python anim_beetle1.py keypose TAG [DIR ..]  # the slingshot at full draw, by /edit-image-pixen from each
                                              # standing picture (TAG pixen<seed>, 1 generation a facing)
    python anim_beetle1.py keypose_nb N [DIR ..]  # the same by Nano Banana, N tries a facing: from Henry's pair's raw
                                              # pictures facing south and north, else the standing picture blown up
    python anim_beetle1.py keypose_sheet TAG..   # previews/beetle1_keypose.png: each facing standing, then each try
    python anim_beetle1.py east_pl TRY        # east's standing picture redrawn alone by PixelLab, the seven others given
    python anim_beetle1.py east_nb N          # the same by Nano Banana, from east blown up
    python anim_beetle1.py east_sheet         # previews/beetle1_east.png: east now, then each redraw
    python anim_beetle1.py use_east PICK      # a redraw as east's standing picture, feet where east's were
    python anim_beetle1.py fetch              # download the character's ZIP
    python anim_beetle1.py draw KIND.. [DIR ..] [rN]  # PixMiniMax from TEXT (ranged, melee, death), each
                                              # facing from its standing picture; kinds side by side
    python anim_beetle1.py gif KIND           # previews/beetle1_<kind>.gif, all eight facings, the
                                              # west side as drawn, or mirrored where it isn't; each
                                              # facing's draw as USE picks it
"""
from __future__ import annotations

import re
import sys
import threading
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

import beetle1 as B
import check as ck
import pl
import run_pl as P

HERE = Path(__file__).resolve().parent
UNIT, ROUTE = "beetle1", "char"
# PixelLab's walking template draws from the character's own picture and refuses a start frame (HTTP 422: "it
# animates the character's rotation"), so the standing pictures with east's new one (REPLACED) are a second
# character, whose template walks facing east stand beside the first's.
ROUTE2 = "char_e"
# A reroll's tag. The first draw of ranged, melee and death was tagged "ranged" by a slip in the command line,
# so PixelLab names them ranged_pixminimax_ranged and so on; check.py reads them as ranged, melee and death.
REROLL = re.compile(r"r\d+$")
TURN = B.pair_dir("c")  # Henry (2026-12-07), of the tries a, b and c: "c"
STANCE = B.TURNS / "stance"
DIRS5 = P.DIRS5

P.DESC[UNIT] = B.PAIR_BODY
P.TEMPLATE[UNIT] = "mannequin"  # two legs, as the scout's
# run_pl.py looks up a walk text for every unit; the walking template doesn't use it, the text modes would.
# Henry, of the template walk facing south-east (Claude's read: it strides wide and crouches): "SE is very goofy".
# So a walk from text says how it walks.
P.MOTION[UNIT] = ("walking upright on its two legs with short, even steps, legs alternating, its body upright and "
                  "level and its head steady, the slingshot and the stick held up in its upper hands")
# Which walks are which: check.py names every PixMiniMax walk walk_pmm[_rN], template or text.
# r5 and on, and every other draw tagged r5, start from east's new standing picture, nb_1 (REPLACED).
WALKS = {"": "template", "r2": "template, reroll", "r3": "template, reroll", "r4": "text",
         "r5": "template, from nb_1", "r6": "template, from nb_1", "r7": "text, from nb_1"}


def stance() -> None:
    """All eight of try c's facings, as drawn: its tools are in different hands, so its west side
    isn't the east side's mirror image (west_sheet)."""
    STANCE.mkdir(parents=True, exist_ok=True)
    for d in B.DIRS8:
        Image.open(TURN / f"{d}.png").convert("RGBA").save(STANCE / f"{d}.png")
    print("saved", STANCE)


def west_sheet(scale: int = 5) -> Path:
    """Try c's west, south-west and north-west, and below each the facing it would be mirrored
    from, flipped: the slingshot and the stick swap hands."""
    rows = [("as drawn", [(d, Image.open(STANCE / f"{d}.png").convert("RGBA")) for d in ck.MIRROR_OF]),
            ("mirrored", [(f"{ck.SHORT[s]} flipped", Image.open(STANCE / f"{s}.png").convert("RGBA")
                           .transpose(Image.Transpose.FLIP_LEFT_RIGHT)) for s in ck.MIRROR_OF.values()])]
    rows = [(n, [(d, im.crop(im.getbbox())) for d, im in row]) for n, row in rows]
    cw = max(im.width for _, row in rows for _, im in row) * scale + 40
    ch = max(im.height for _, row in rows for _, im in row) * scale
    font, small = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    left, top, gap = 120, 70, 30
    out = Image.new("RGBA", (left + 3 * cw, top + 2 * (ch + gap + 10)), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    d.text((10, 8), "The 1x1 beetle's west side: try c as drawn, and the east side mirrored.", fill="white", font=font)
    d.text((10, 36), f"x{scale}. Mirrored, the slingshot and the stick swap hands.", fill="white", font=font)
    y = top
    for name, row in rows:
        d.rectangle((0, y, out.width, y + ch + gap), fill=(146, 124, 88, 255))
        d.text((10, y + gap + ch // 2 - 10), name, fill=(255, 230, 0), font=font)
        for k, (label, im) in enumerate(row):
            x = left + k * cw
            d.text((x, y + 4), label, fill="white", font=small)
            big = im.resize((im.width * scale, im.height * scale), Image.NEAREST)
            out.alpha_composite(big, (x, y + gap + ch - big.height))
        y += ch + gap + 10
    path = HERE / "previews" / "beetle1_west.png"
    out.save(path)
    print(path, out.size)
    return path


def import_char(route: str = ROUTE) -> None:
    """The standing pictures as a PixelLab character: every direction is supplied, so the import
    draws nothing (anim_beetle2.py's import_char). ROUTE was imported before east was replaced,
    ROUTE2 after."""
    if UNIT in P.ids() and route in P.ids()[UNIT]:
        print("already imported", P.ids()[UNIT][route]["character_id"])
        return
    body = {"description": B.PAIR_BODY, "reference_image": pl.b64(STANCE / "south.png"),
            "direction_images": {d: pl.b64(STANCE / f"{d}.png") for d in P.DIRS8 if d != "south"},
            "view": "high top-down", "template_id": P.TEMPLATE[UNIT],
            "name": "1x1 beetle (standing pictures)" + (", east " + REPLACED["east"] if route == ROUTE2 else ""),
            "no_background": True}
    r = pl.post("/create-character-v3", body, estimate=1, tag="beetle1_import" + ("_e" if route == ROUTE2 else ""))
    j = pl.wait(r["background_job_id"])
    P.update_ids(lambda d: d.setdefault(UNIT, {}).__setitem__(route, {
        "character_id": r["character_id"], "import_usage": r.get("usage"), "import_job_usage": j.get("usage"),
        "view_px": B.CANVAS}))
    print("imported", r["character_id"], r.get("usage"), j.get("usage"))


def walk(directions: list[str] | None = None, tag: str = "", mode: str = "pixminimax-walking") -> None:
    """PixelLab's walking template (run_pl.py's pixminimax-walking), the scout's walk; with mode
    pixminimax, PixMiniMax from MOTION's text. A tag (rN) draws a reroll beside the first. A facing whose
    standing picture was replaced after the first import (REPLACED) starts from its new picture: from text
    as a start frame, the template on the second character (ROUTE2)."""
    import_char()
    routes = {ROUTE}
    for d in directions or DIRS5:
        if d in REPLACED and mode == "pixminimax-walking":
            import_char(ROUTE2)
            routes.add(ROUTE2)
            print(P.animate(UNIT, ROUTE2, "walk", mode, [d], tag=tag))
        else:
            start = {d: STANCE / f"{d}.png"} if d in REPLACED else None
            print(P.animate(UNIT, ROUTE, "walk", mode, [d], tag=tag, start=start))
    for r in sorted(routes):
        P.fetch(UNIT, r)


def load() -> dict:
    """The first character's animations, with the second's (ROUTE2) beside them."""
    c = ck.load_char(UNIT, ROUTE)
    c2 = ck.load_char(UNIT, ROUTE2)
    for k, v in (c2["anims"] if c2 else {}).items():
        c["anims"].setdefault(k, v)
    return c


def compare(facing: str, tags: list[str], kind: str = "walk", scale: int = 5, hold: int = 5) -> Path:
    """One facing's walks side by side (WALKS names them), each from its standing picture; or with kind,
    its draws of that (a death played once, then held)."""
    c = load()
    s = np.asarray(Image.open(STANCE / f"{facing}.png").convert("RGBA"))
    reps, last = (4, 0) if kind != "death" else (1, 10)
    cols = []
    for t in tags:
        name = ("walk_pmm" + (f"_{t}" if t else "")) if kind == "walk" else key(kind, t)
        anim = c["anims"][(name, facing)]
        ox, oy = ck._place_anim(s, anim, ends_standing=kind != "death")
        held = np.zeros_like(anim[0])
        held[oy:oy + s.shape[0], ox:ox + s.shape[1]] = s
        label = WALKS[t] if kind == "walk" else "text" + (", from nb_1" if t in ("r5", "r6") and kind != "special"
                                                          else ", its own words" if f"{kind}_{t}" in TEXT else "")
        cols.append((f"{t or 'first'}: {label}", [held] * hold + anim * reps + [anim[-1]] * last))
    H = max(f[0].shape[0] for _, f in cols)
    W = max(f[0].shape[1] for _, f in cols)
    TOP, PAD = 22, 6
    cw, ch = W * scale, H * scale + TOP
    big = ck.soldier.font(15)
    out = []
    for t in range(len(cols[0][1])):
        im = Image.new("RGB", (len(cols) * (cw + PAD) + PAD, ch + 2 * PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        k = 0 if t < hold else (t - hold) % 8 + 1 if t < hold + 8 * reps else 8
        dr.text((PAD, 4), f"1x1 beetle: {kind} facing {facing}, frame {k}. x{scale}, 10 fps", fill=(240, 240, 240),
                font=big)
        for i, (name, seq) in enumerate(cols):
            x0, y0 = PAD + i * (cw + PAD), 26 + PAD
            dr.text((x0 + 2, y0 + 2), name, fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.GROUND)
            f = seq[t]
            b = ck.up(f, scale)
            im.paste(b, (x0 + (W - f.shape[1]) * scale // 2, y0 + TOP + (H - f.shape[0]) * scale // 2), b)
        out.append(im)
    p = HERE / "previews" / f"beetle1_{kind}_{facing}.gif"
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out), "frames")
    return p


# Henry, of the south-east walks: "r2".
# Claude's picks, before Henry saw them: rerolls where the first draw failed plainly (Claude's read). Ranged facing
# south lost its slingshot in mid-shot, the stick hanging down in front; r2 holds it at its chest, aimed at the
# viewer. Melee facing north-east drew an orange flame in one frame; r2 a white swish.
# Henry, of the east walks: "walk selection: r3".
# Henry, of east's redraws: "nb_1" (REPLACED), so east is drawn again from it (r5 on): Claude's picks, for Henry to
# judge. The walk r7, from text: it stays side on, both tools showing; the template's r5 and r6 turn it toward the
# viewer in the middle frames, as r2 and r3 did. The death r5: it drops the stick as the text says; r6 keeps both
# tools. The slingshot facing east is still the first draw, from try c's east, till the rig.
# Henry (2026-12-07): "Walk r7, death r5".
# The slingshot drawn from text here was "totally wonky" (Henry). The one in use is drawn from a rig
# (rig_beetle1.py, raw/pixellab/beetle1/rig/shot, previews/beetle1_ranged_rig.gif); Henry passed it, east last: "Pass".
USE = {"walk": {"*": "", "south-east": "r2", "east": "r7"}, "ranged": {"*": "", "south": "r2"},
       "melee": {"*": "", "north-east": "r2", "east": "r5"}, "death": {"*": "", "east": "r5"},
       "special": {"*": "", "north-east": "r2", "east": "r2"}}
GIFS = {"walk": ("walk, PixelLab's walking template", 0, 3), "ranged": ("ranged, the slingshot", 0, 2),
        "melee": ("melee, the stick", 0, 2), "death": ("death", 10, 1),
        "special": ("special, the antennae and stick glow", 0, 2)}

# Henry's brief (2026-12-07): "I think it can use a slingshot for its ranged attack and hit things with a stick for
# its melee attack". The texts are Claude's, on the 2x2's lessons (design/rigging.md): what a text names may appear,
# so the stone isn't named; the shot is a sprite of its own; and facing north and south the text says where it faces,
# as the 2x2 turned round to face the camera facing north.
STILL = "legs stay planted; it stays on the same spot; no projectile, no other effects"
TEXT = {
    "ranged": ("shoots its slingshot: it raises the Y-shaped wooden slingshot in its upper hand and aims it straight "
               "ahead, the way it faces; its lower hand on the same side pulls the slingshot's band back to its chest, "
               "holds it a moment, then lets go and the band snaps forward; then it lowers the slingshot back to the "
               "starting pose; the stick stays held upright in its other upper hand; " + STILL),
    "melee": ("hits with its stick: it raises the short wooden stick in its upper hand high over its head, then swings "
              "it down hard in front of it in an overhead strike, the way it faces, then brings it back to the "
              "starting pose; the slingshot stays held in its other upper hand; " + STILL),
    "death": ("dies: struck hard, it staggers back and drops the slingshot and the stick, its legs buckle and it falls "
              "over onto its back, its two legs and four arms curled up in the air like a dead beetle's, and lies "
              "still on the ground; it keeps its shape and colours; no lightning, no glow, no blood"),
    # Henry, asked how its special looks: "antennae and stick glow with a wiggle and lifting the stick". From text, as
    # the 2x2's horn glow was: a glow is colour, which a rig can't give. Pale violet, the set's crystals' colour (the
    # 2x2's glow, asked for violet-white, came out magenta).
    "special": ("casts its power: lifts the stick high over its head and holds it there while its two antennae and "
                "the stick glow soft pale violet and pulse twice, its body wiggling a little side to side; then the "
                "glow fades and it lowers the stick; the slingshot stays in its other upper hand; " + STILL),
    # Facing east the stick stands in front of its face, and twice (Claude's read) the stick's glow and the
    # antennae's ran together into a glowing ghost over the whole head, the stick never rising. So facing east
    # the words say where the stick is and that the head doesn't glow (draw special east r3).
    # Henry, of the three: "all pass except east where it got creative", then "actually r2 east looks OK". So
    # east uses r2.
    "special_r3": ("casts its power: raises the stick it holds upright in front of its chest straight up until it "
                   "stands high above its head, and holds it there while the stick and the thin antennae on top of "
                   "its head glow soft pale violet and pulse twice, its body wiggling a little; then the glow fades "
                   "and it lowers the stick; its head and face keep their shape and colours; " + STILL),
}
FACES = {"north": "It is seen from behind: its back is toward the viewer and it faces away, up the picture; it never "
                  "turns round. It ",
         "south": "It faces the viewer, down the picture, and keeps facing the viewer. It "}
_DIR = threading.local()  # the facing a thread is drawing, for FACES


def _body(unit: str, kind: str, mode: str, tag: str = "") -> dict:
    if unit != UNIT or kind not in TEXT:
        return _orig(unit, kind, mode, tag)
    d = getattr(_DIR, "d", "")
    text = TEXT.get(f"{kind}_{tag}", TEXT[kind]) if tag else TEXT[kind]
    return {"mode": "pixminimax", "action_description": FACES.get(d, "") + text, "frame_count": 8,
            "keep_first_frame": False}


_orig, P.anim_body = P.anim_body, _body


def draw(kinds: list[str], directions: list[str] | None = None, tag: str = "") -> None:
    """PixMiniMax draws each kind from TEXT in the given facings, each facing from its standing picture,
    one facing a request; the kinds side by side, a thread each."""
    import_char()
    def one(kind):
        out = []
        for d in directions or DIRS5:
            _DIR.d = d
            out.append(P.animate(UNIT, ROUTE, kind, "pixminimax", [d], tag=tag, start={d: STANCE / f"{d}.png"}))
        return out
    with ThreadPoolExecutor(len(kinds)) as ex:
        for lines in ex.map(one, kinds):
            print(*lines, sep="\n")
    P.fetch(UNIT, ROUTE)


def key(kind: str, tag: str) -> str:
    return ck.canon(f"{kind}_pixminimax" + (f"_{tag}" if tag else ""))


# Henry (2026-12-07), of the walk facing south and north: "the antenna have black pixels randomly. might be able
# to fix those by hand". In some frames PixelLab drew the antennae all outline, no pale inside (Claude's read:
# south's 4 and 6, north's 5 and 6). So every frame there gets the standing picture's antennae, pasted where that
# frame's head is: they bob with the head and keep their shape. The frames as drawn are kept; the fixed ones go to
# FIXED, and gif uses them in place of the first draw.
FIXED = B.TURNS / "fixed"
# The standing picture's antennae (rows y0..y1, columns x0..x1, the last row where they meet the head) and the head
# below them that each frame is lined up on, read off the 48 px pictures.
ANTENNAE = {"south": ((11, 15, 15, 31), (15, 21, 18, 30)), "north": ((11, 15, 16, 32), (15, 21, 18, 31))}


# Henry (2026-12-07), of the slingshot drawn from text: "slingshot: totally wonky". Of Claude's three ways (a key
# pose first, a rig, a simpler text): "try the key pose approach and if it doesn't work we'll try rigging it". So the
# shot's peak, the band drawn back, is drawn first as a still in each facing, for Henry to judge; then PixMiniMax
# moves between known pictures (standing to full draw, full draw to standing), as the 2x2's landing was bridged.
# Each facing's pose in words read off its standing picture (try c), as the 2x2's flying legs were
# (design/rigging.md: legs added to a picture need words for that facing).
# /edit-image-pixen takes at most 500 characters.
KEYPOSE = {
    "south": ("facing the viewer, it shoots its slingshot at the viewer, at full draw: its upper hand on the right of "
              "the picture holds the small Y-shaped wooden slingshot out in front of its chest, prongs up, and its "
              "lower hand on the right pulls the slingshot's thin dark band back to its chest"),
    "south-east": ("it shoots its slingshot toward the lower right, at full draw: its upper hand on the right of the "
                   "picture holds the small Y-shaped wooden slingshot out at arm's length toward the lower right, "
                   "prongs up, and its lower hand on the right pulls the slingshot's thin dark band back to its chest"),
    "east": ("seen from the side, it shoots its slingshot to the right, at full draw: its far upper hand holds the "
             "small Y-shaped wooden slingshot out at arm's length in front of its face, prongs up, and its far lower "
             "hand pulls the slingshot's thin dark band back to its chest"),
    "north-east": ("seen from behind, it shoots its slingshot toward the upper right, at full draw: its upper hand on "
                   "the left of the picture holds the small Y-shaped wooden slingshot out at arm's length toward the "
                   "upper right, prongs up, and its lower hand on the left pulls the thin dark band back to its shoulder"),
    "north": ("seen from behind, it shoots its slingshot up the picture, away from the viewer, at full draw: its upper "
              "hand on the left of the picture holds the small Y-shaped wooden slingshot up and out just above its "
              "head, prongs up, and its lower hand on the left pulls the thin dark band back to its shoulder"),
}
KEYPOSE_KEEP = "; keep the rest as it is: body, head, antennae, legs, other arms, the stick upright in its other hand"
KEYPOSES = B.TURNS / "keypose"


def keypose(tag: str, directions: list[str] | None = None) -> None:
    """The slingshot at full draw, by /edit-image-pixen from each standing picture (1 generation a facing):
    KEYPOSES/<tag>/<facing>.png. TAG pixen<seed>."""
    out = KEYPOSES / tag
    out.mkdir(parents=True, exist_ok=True)
    def one(d):
        body = {"image": pl.b64(STANCE / f"{d}.png"), "description": KEYPOSE[d] + KEYPOSE_KEEP,
                "no_background": True, "seed": int(tag[5:] or 0)}
        r = pl.post("/edit-image-pixen", body, estimate=1, tag=f"beetle1_keypose_{tag}_{d}")
        lr = pl.wait(r["background_job_id"])["last_response"]
        x = (lr.get("images") or [lr.get("image")])[0] if (lr.get("images") or lr.get("image")) else lr.get("image_url")
        im = P.to_img(x)
        im.save(out / f"{d}.png")
        return f"keypose {tag} {d} {im.size}"
    with ThreadPoolExecutor(3) as ex:
        for line in ex.map(one, directions or DIRS5):
            print(line)
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def keypose_sheet(*tags: str, scale: int = 5) -> Path:
    """A row per facing: its standing picture, then each try at the full draw, at scale, feet on one line."""
    rows = []
    for d in DIRS5:
        row = [("standing", Image.open(STANCE / f"{d}.png").convert("RGBA"))]
        row += [(t, Image.open(KEYPOSES / t / f"{d}.png").convert("RGBA")) for t in tags if (KEYPOSES / t / f"{d}.png").exists()]
        rows.append((d, [(n, im.crop(im.getbbox())) for n, im in row]))
    cw = max(im.width for _, row in rows for _, im in row) * scale + 20
    ch = max(im.height for _, row in rows for _, im in row) * scale
    font, small = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    left, top, gap = 130, 44, 24
    ncol = max(len(row) for _, row in rows)
    title = (f"The 1x1 beetle's slingshot at full draw, from each standing picture: pixenN, PixelLab's pixen edit; "
             f"nbN, Nano Banana. x{scale}, feet on one line.")
    out = Image.new("RGBA", (max(left + ncol * cw, int(font.getlength(title)) + 20), top + len(rows) * (ch + gap + 6)),
                    (60, 60, 70, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 10), title, fill="white", font=font)
    y = top
    for d, row in rows:
        dr.rectangle((0, y, out.width, y + ch + gap), fill=(146, 124, 88, 255))
        dr.text((10, y + gap + ch // 2 - 10), d, fill=(255, 230, 0), font=font)
        for k, (name, im) in enumerate(row):
            x = left + k * cw
            dr.text((x, y + 3), name, fill="white", font=small)
            out.alpha_composite(im.resize((im.width * scale, im.height * scale), Image.NEAREST),
                                (x, y + gap + ch - im.height * scale))
        y += ch + gap + 6
    path = HERE / "previews" / "beetle1_keypose.png"
    out.save(path)
    print(path, out.size)
    return path


# Pixen's tries (Claude's read): facing south and north the slingshot went and the band came out as a bar across
# the body; facing north-east the tools swapped hands; facing south-east and east one try each held a pose, but
# lost the stick. So Nano Banana, which drew the pair, draws the pose too, from the pair's own raw pictures facing
# south and north, and from the standing picture blown up onto a 20 px grid in the other facings; each is
# extracted by nb-pixel on its input's grid.
NB_VIEW = {"south": "seen from the front", "south-east": "facing toward the lower right of the picture",
           "east": "seen from its side, facing right", "north-east": "seen from behind, facing toward the upper right",
           "north": "seen from behind"}
NB_KEY = ("Crisp 16-bit pixel art game sprite: image 1 is a beetle-like alien foot soldier {view}. Draw image 1 again: "
          "the same character at the same size, with the same body, head, antennae, legs, colours and pixel style, on "
          "the same pixel grid, with one change: {pose}. The short wooden stick stays upright in its other upper hand, "
          "and its other lower hand stays open and empty. ")
NB_RAW = {"south": (B.RAW / f"{B.PAIR[1]}.jpg", 20.483), "north": (B.RAW / f"{B.PAIR[0]}.jpg", 20.483)}  # 54's grid
UP = 20  # the blown-up standing pictures' grid


def _nb():
    import importlib.util
    spec = importlib.util.spec_from_file_location("nb_pixel", B.NB_PIXEL)
    nb = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(nb)
    return nb


def keypose_nb(n: int, directions: list[str] | None = None) -> None:
    import gen
    raw = B.RAW / "keypose"
    raw.mkdir(parents=True, exist_ok=True)
    jobs = []
    for d in directions or DIRS5:
        if d in NB_RAW:
            src, period = NB_RAW[d]
        else:
            im = Image.open(STANCE / f"{d}.png").convert("RGBA")
            flat = Image.new("RGBA", im.size, (255, 0, 255, 255))
            flat.alpha_composite(im)
            big = Image.new("RGB", (1024, 1024), (255, 0, 255))
            big.paste(flat.convert("RGB").resize((im.width * UP, im.height * UP), Image.NEAREST),
                      ((1024 - im.width * UP) // 2, (1024 - im.height * UP) // 2))
            src, period = raw / f"in_{d}.png", float(UP)
            big.save(src)
        for i in range(1, n + 1):
            k = i
            while list(raw.glob(f"{d}_{k}.*")) or any(j[2] == k and j[0] == d for j in jobs):
                k += 1
            jobs.append((d, src, k, period))
    def one(job):
        d, src, k, period = job
        prompt = NB_KEY.format(view=NB_VIEW[d], pose=KEYPOSE[d]) + B.TAIL
        gen.generate(prompt, raw / f"{d}_{k}.png", inputs=[src], tag=f"beetle1_keypose_{d}_{k}")
        return job
    nb = _nb()
    found = nb.detect_native_period
    with ThreadPoolExecutor(5) as ex:
        for d, src, k, period in ex.map(one, jobs):
            out = KEYPOSES / f"nb{k}"
            out.mkdir(parents=True, exist_ok=True)
            nb.detect_native_period = lambda *a, q=period: (q, q, 1.0)
            try:
                info = nb.extract_file(next(raw.glob(f"{d}_{k}.*")), out / f"{d}.png", mode="sprite", pad=0,
                                       max_colors=B.EXTRACT_COLORS)
            finally:
                nb.detect_native_period = found
            print("keypose nb", d, k, info["native_size"])


# Henry (2026-12-07): "I just realized the east/west walks don't have a slingshot in either hand". Try c's east
# hides it behind the body, in its far hand, and west is east mirrored. Earlier, of the walk facing east: "head gets
# picked up with the stick" (Claude's read: its stick stands right in front of its head). So east is redrawn with
# both tools showing and the stick clear of its head, for Henry to pick before anything is drawn from it.
EAST_TEXT = ("Facing east, seen from its right side: it holds the short wooden stick upright in its near upper hand, a "
             "little in front of its body and clear of its head, and the small Y-shaped wooden slingshot in its far "
             "upper hand, held up in front of its chest so that the slingshot shows ahead of its body.")
EAST_NB = ("Crisp 16-bit pixel art game sprite: image 1 is a beetle-like alien foot soldier seen from its right side, "
           "facing right. Draw image 1 again: the same character at the same size, with the same body, head, antennae, "
           "legs, colours and pixel style, on the same pixel grid, with one change, to its hands: the small Y-shaped "
           "wooden slingshot, in its far upper hand, now shows, held up in front of its chest, ahead of its body, prongs "
           "up; the short wooden stick stays upright in its near upper hand, held a little forward so it stands clear "
           "of its head and face. Its lower hands are open and empty. ")
EAST = B.TURNS / "east"


def east_pl(attempt: str) -> None:
    """PixelLab draws east alone (design/rigging.md: redraw a bad facing alone), from south, the six others
    given as finished: EAST/pl_<attempt>.png."""
    from run_pl import to_img
    EAST.mkdir(parents=True, exist_ok=True)
    others = [d for d in B.DIRS8 if d not in ("south", "east")]
    body = {"first_frame": pl.b64(STANCE / "south.png"), "first_frame_direction": "south",
            "direction_images": {d: pl.b64(STANCE / f"{d}.png") for d in others}, "view": "high top-down",
            "description": B.PAIR_BODY + " " + EAST_TEXT, "no_background": True}
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag=f"beetle1_east_{attempt}")
    j = pl.wait(r["background_job_id"])
    for d, x in zip(B.DIRS8, j["last_response"]["images"]):
        im = to_img(x)
        if d == "east":
            im.save(EAST / f"pl_{attempt}.png")
        else:
            ours = Image.open(STANCE / f"{d}.png").convert("RGBA")
            same = im.size == ours.size and list(im.getdata()) == list(ours.getdata())
            print(d, "returned unchanged" if same else "came back changed")
    print("saved", EAST / f"pl_{attempt}.png", "usage", j.get("usage"))


def east_nb(n: int) -> None:
    """Nano Banana redraws east from its standing picture blown up onto a UP px grid, n times, each extracted
    by nb-pixel on that grid: EAST/nb_<i>.png."""
    import gen
    raw = B.RAW / "east"
    raw.mkdir(parents=True, exist_ok=True)
    im = Image.open(STANCE / "east.png").convert("RGBA")
    flat = Image.new("RGBA", im.size, (255, 0, 255, 255))
    flat.alpha_composite(im)
    big = Image.new("RGB", (1024, 1024), (255, 0, 255))
    big.paste(flat.convert("RGB").resize((im.width * UP, im.height * UP), Image.NEAREST),
              ((1024 - im.width * UP) // 2, (1024 - im.height * UP) // 2))
    src = raw / "in_east.png"
    big.save(src)
    first = 1
    while list(raw.glob(f"east_{first}.*")):
        first += 1
    ks = list(range(first, first + n))
    with ThreadPoolExecutor(n) as ex:
        list(ex.map(lambda k: gen.generate(EAST_NB + B.TAIL, raw / f"east_{k}.png", inputs=[src],
                                           tag=f"beetle1_east_{k}"), ks))
    nb = _nb()
    found = nb.detect_native_period
    EAST.mkdir(parents=True, exist_ok=True)
    for k in ks:
        nb.detect_native_period = lambda *a: (float(UP), float(UP), 1.0)
        try:
            info = nb.extract_file(next(raw.glob(f"east_{k}.*")), EAST / f"nb_{k}.png", mode="sprite", pad=0,
                                   max_colors=B.EXTRACT_COLORS)
        finally:
            nb.detect_native_period = found
        print("east nb", k, info["native_size"])


def east_sheet(scale: int = 6) -> Path:
    """East's standing picture now, then each redraw, feet on one line, at scale."""
    pics = [("now (try c)", Image.open(STANCE / "east.png").convert("RGBA"))]
    pics += [(p.stem, Image.open(p).convert("RGBA")) for p in sorted(EAST.glob("*.png"))]
    pics = [(n, im.crop(im.getbbox())) for n, im in pics]
    cw = max(im.width for _, im in pics) * scale + 30
    ch = max(im.height for _, im in pics) * scale
    font, small = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    title = f"The 1x1 beetle facing east: now, and redrawn with the slingshot showing. pl: PixelLab; nb: Nano Banana. x{scale}."
    out = Image.new("RGBA", (max(len(pics) * cw + 20, int(font.getlength(title)) + 20), ch + 80), (60, 60, 70, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 8), title, fill="white", font=font)
    dr.rectangle((0, 40, out.width, out.height), fill=(146, 124, 88, 255))
    for k, (n, im) in enumerate(pics):
        x = 10 + k * cw
        dr.text((x, 44), f"{n}: {im.width}x{im.height}", fill="white", font=small)
        out.alpha_composite(im.resize((im.width * scale, im.height * scale), Image.NEAREST),
                            (x, out.height - 6 - im.height * scale))
    path = HERE / "previews" / "beetle1_east.png"
    out.save(path)
    print(path, out.size)
    return path


# Henry, of the east redraws: "nb_1". Try c's east is kept as stance/east_c.png. Animations drawn before this,
# facing east, were drawn from try c's.
REPLACED = {"east": "nb_1"}


def use_east(pick: str = "nb_1") -> None:
    """EAST/<pick>.png as east's standing picture, on the 48 px canvas with its lowest row on the old one's
    and across where its outline best overlaps the old one's."""
    old_p = STANCE / "east_c.png"
    if not old_p.exists():
        Image.open(STANCE / "east.png").save(old_p)
    old = np.asarray(Image.open(old_p).convert("RGBA"))[..., 3] > 128
    new = Image.open(EAST / f"{pick}.png").convert("RGBA")
    new = new.crop(new.getbbox())
    m = np.asarray(new)[..., 3] > 128
    ys = np.nonzero(old.any(1))[0]
    y = ys.max() + 1 - new.height
    def overlap(x):
        c = np.zeros_like(old)
        c[y:y + new.height, x:x + new.width] = m
        return (c & old).sum()
    x = max(range(0, old.shape[1] - new.width + 1), key=overlap)
    canvas = Image.new("RGBA", (old.shape[1], old.shape[0]), (0, 0, 0, 0))
    canvas.paste(new, (x, y))
    canvas.save(STANCE / "east.png")
    print("east is", pick, "at", (x, y), "overlapping the old outline in", overlap(x), "of", int(old.sum()), "px")


def fix_antennae(kind: str = "walk") -> None:
    c = load()
    for d, ((y0, y1, x0, x1), (hy0, hy1, hx0, hx1)) in ANTENNAE.items():
        s = np.asarray(Image.open(STANCE / f"{d}.png").convert("RGBA")).astype(int)
        head = s[hy0:hy1, hx0:hx1]
        out = FIXED / kind / d
        out.mkdir(parents=True, exist_ok=True)
        for i, f in enumerate(c["anims"][(key(kind, USE[kind].get(d, USE[kind]["*"])), d)]):
            f = f.copy()
            def miss(dx, dy):
                w = f[hy0 + dy:hy1 + dy, hx0 + dx:hx1 + dx].astype(int)
                return int(((w[..., 3] > 128) != (head[..., 3] > 128)).sum()
                           + ((np.abs(w[..., :3] - head[..., :3]).sum(-1) > 60) & (head[..., 3] > 128)).sum())
            dx, dy = min(((dx, dy) for dx in range(-2, 3) for dy in range(-4, 5)), key=lambda t: miss(*t))
            f[y0 + dy - 1:y1 + dy, x0 + dx:x1 + dx] = 0  # the drawn antennae, and a row above for strays
            src = s[y0:y1, x0:x1]
            dst = f[y0 + dy:y1 + dy, x0 + dx:x1 + dx]
            dst[src[..., 3] > 128] = src[src[..., 3] > 128]
            Image.fromarray(f).save(out / f"{kind}_{i}.png")
            print(d, i, "head at", (dx, dy), "mismatch", miss(dx, dy))
    print("saved", FIXED / kind)


def gif(kind: str, scale: int = 4, hold: int = 5) -> Path | None:
    """One animation in all eight facings: each facing as drawn, or where it isn't, the facing it
    mirrors flipped (labelled so), each from the draw USE picks. Each play starts from the standing
    picture, held `hold` frames, at 10 fps; a death then holds its last frame."""
    c = load()
    title, last, reps = GIFS[kind]
    fr, names = {}, {}
    for d in ck.DIRS:
        src = d if (key(kind, USE[kind].get(d, USE[kind]["*"])), d) in c["anims"] else ck.MIRROR_OF.get(d)
        tag = USE[kind].get(src, USE[kind]["*"]) if src else ""
        if src is None or (key(kind, tag), src) not in c["anims"]:
            continue
        anim = c["anims"][(key(kind, tag), src)]
        fixed = FIXED / kind / src
        if fixed.exists():
            anim = [np.asarray(Image.open(fixed / f"{kind}_{i}.png").convert("RGBA")) for i in range(len(anim))]
        s = np.asarray(Image.open(STANCE / f"{src}.png").convert("RGBA"))
        ox, oy = ck._place_anim(s, anim, ends_standing=kind != "death")
        held = np.zeros_like(anim[0])
        held[oy:oy + s.shape[0], ox:ox + s.shape[1]] = s
        seq = [held] * hold + anim * reps + [anim[-1]] * last
        fr[d] = [f[:, ::-1] for f in seq] if src != d else seq
        names[d] = ((d if src == d else f"{d} ({ck.SHORT[src]} flipped)") + (f" [{tag}]" if tag else "")
                    + (" [antennae fixed]" if fixed.exists() else ""))
    if not fr:
        print("nothing drawn for", kind)
        return None
    dirs = list(fr)
    H = max(f[0].shape[0] for f in fr.values())
    W = max(f[0].shape[1] for f in fr.values())
    cols, TOP, PAD = 4, 22, 6
    rows = (len(dirs) + cols - 1) // cols
    cw, ch = W * scale, H * scale + TOP
    big = ck.soldier.font(15)
    out = []
    per = (len(fr[dirs[0]]) - hold - last) // reps
    for t in range(len(fr[dirs[0]])):
        im = Image.new("RGB", (cols * (cw + PAD) + PAD, rows * (ch + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        k = 0 if t < hold else (t - hold) % per + 1 if t < hold + per * reps else per
        dr.text((PAD, 4), f"1x1 beetle: {title}, frame {k}. x{scale}, 10 fps",
                fill=(240, 240, 240), font=big)
        for i, dd in enumerate(dirs):
            x0, y0 = PAD + (i % cols) * (cw + PAD), 26 + PAD + (i // cols) * (ch + PAD)
            dr.text((x0 + 2, y0 + 2), names[dd], fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.GROUND)
            f = fr[dd][t]
            fh, fw = f.shape[:2]
            b = ck.up(f, scale)
            im.paste(b, (x0 + (W - fw) * scale // 2, y0 + TOP + (H - fh) * scale // 2), b)
        out.append(im)
    p = HERE / "previews" / f"beetle1_{kind}.gif"
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out), "frames")
    return p


if __name__ == "__main__":
    cmd, args = (sys.argv[1] if len(sys.argv) > 1 else ""), sys.argv[2:]
    {"stance": stance, "west_sheet": west_sheet, "import": import_char,
     "walk": lambda: walk([a for a in args if a in P.DIRS8] or None, next((a for a in args if REROLL.match(a)), ""),
                        "pixminimax" if "text" in args else "pixminimax-walking"),
     "compare": lambda: compare(args[0], ["" if a == "first" else a for a in args[1:] if a not in TEXT],
                                 next((a for a in args[1:] if a in TEXT), "walk")),
     "fix_antennae": fix_antennae,
     "keypose": lambda: keypose(args[0], args[1:] or None), "keypose_sheet": lambda: keypose_sheet(*args),
     "keypose_nb": lambda: keypose_nb(int(args[0]), args[1:] or None),
     "east_pl": lambda: east_pl(args[0]), "east_nb": lambda: east_nb(int(args[0])), "east_sheet": east_sheet,
     "use_east": lambda: use_east(*args[:1]),
     "draw": lambda: draw([a for a in args if a in TEXT], [a for a in args if a in P.DIRS8] or None,
                        next((a for a in args if REROLL.match(a)), "")),
     "fetch": lambda: [P.fetch(UNIT, r) for r in (ROUTE, ROUTE2) if r in P.ids()[UNIT]], "gif": lambda: gif(args[0])}.get(cmd, lambda: print(__doc__))()
