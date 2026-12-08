#!/usr/bin/env python3
"""The 1x1 beetle: the beetle set's third unit, after the 3x3 Megabeast and the 2x2 beetle.

Henry, 2026-12-07: "for the 1x1 beetle we'll do one that walks on two legs (and has four arms).
it will need the full flying treatment as well. I think it can use a slingshot for its ranged
attack and hit things with a stick for its melee attack". Asked about its look, he picked
"Antennae, no horn" (the set's palette and wing cases, two antennae instead of a horn: more
insect foot soldier), and for its flying form "Upright, hovering" (it stays upright as it
stands, its wings beating out from under its open wing cases, all four arms free, so it uses
the slingshot and the stick from the air).

So, Claude's text for it:

- upright on two sturdy legs, four arms, two a side, one pair above the other;
- the upper pair for the slingshot (one holds it, one pulls the band), the lower for the stick;
- the 2x2 beetle's back: two smooth domed bone-white wing cases meeting in a seam, a shield
  plate over its neck, small violet crystal studs along the seam, one pure blue stripe for the
  team band, so it recolours as the others do;
- a small beetle head with two antennae, no horn.

The route is the 2x2's (design/rigging.md): masters drawn with Henry's nb-pixel facing
south-east, one picked, then PixelLab's eight-way turn for Henry to judge.

    python beetle1.py draw N [POSE [GRID]]  # nb-pixel draws N masters (POSE: se, front; GRID: its grid hint)
    python beetle1.py front N [PICK]   # Nano Banana redraws master PICK (54) seen from the front, N times
    python beetle1.py front_extract [PICK]  # those redraws extracted on the pick's grid
    python beetle1.py redraw NAME N [BACK]  # Nano Banana's redraw NAME (REDRAWS: back54u, front54u from back BACK;
                                            # back54w2s and the rest: a candidate with its stick on the grid)
    python beetle1.py small            # each extracted again by nb-pixel, SMALL px tall
    python beetle1.py sheet            # previews/beetle1_masters.png, each beside the scout and the 2x2
    python beetle1.py turn PICK [DIR [native]]  # PixelLab's eight-way turn from a pick facing DIR: its
                                                # _small extract, or with native, the master as drawn
    python beetle1.py sheet_turn PICK.. # previews/beetle1_turn.png, a row per pick, then the scout and 2x2
    python beetle1.py turn_pair [TRY]   # PixelLab's eight-way turn from Henry's pair (PAIR): front as south, back as north
    python beetle1.py sheet_pair TRY..  # previews/beetle1_turn.png, a row per try of turn_pair
    python beetle1.py turn_fly [TRY]    # the same from the flying pair (FLY_PAIR), centred on FLY_CANVAS
    python beetle1.py sheet_fly_turn TRY..  # previews/beetle1_fly_turn.png, a row per try of turn_fly
    python beetle1.py sheet_native N[=NOTE]..  # previews/beetle1_native.png: masters as drawn, each with its
                                               # note, beside the scout and 2x2
    python beetle1.py fly VIEW N        # Nano Banana draws N flying masters seen from VIEW (back, front), from the
                                        # pair's picture of it given room (FLY_ROOM), to raw/beetle1/fly/
    python beetle1.py fly_extract       # those cut out on the pair's grid times FLY_ROOM: work/beetle1/fly/
    python beetle1.py sheet_fly [KIND..]  # previews/beetle1_fly_masters[_KINDS].png: each beside the standing pair
    python beetle1.py sheet_fly_grid NAME OTHER  # previews/beetle1_fly_NAME_grid.png: a master on squashed pixels cut
                                        # square and on its own pixels, beside the standing front and OTHER

nb-pixel goes through side_masters.py's shim, which counts each call against this test's Nano
Banana budget (gen.py).
"""
from __future__ import annotations

import importlib.util
import os
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

from side_masters import DIRS8, NB_PIXEL, shim

HERE = Path(__file__).resolve().parent
RAW = HERE / "raw" / "beetle1"
OUT = HERE / "work" / "beetle1"
TURNS = HERE / "raw" / "pixellab" / "beetle1"
SCOUT = HERE.parent.parent / "crates" / "client" / "assets" / "test-sprites"
BEETLE2 = HERE / "raw" / "pixellab" / "beetle2" / "stance" / "south-east.png"
GROUND = (150, 125, 90, 255)

# From master 41 the arms are counted out: Henry, of masters 16, 25, 26 and 36, "i'm pretty sure the base
# sprites you used so far don't have the right number of arms" (Claude's count: two or three show).
BODY = ("a small beetle-like alien foot soldier that stands upright and walks on two legs like a person. Its back is "
        "two smooth domed bone-white wing cases that meet in a straight seam down the middle, like a beetle's, with a "
        "row of small glowing violet crystal studs along the seam, and a bone-white shield plate over its neck. A small "
        "armoured beetle head with two long thin antennae curving up and back; it has no horn. It has two sturdy "
        "bone-white legs and exactly four thin bone-white arms, two on each side of its body, one pair above the "
        "other: four arms and four hands in all. One of its upper "
        "hands holds a small Y-shaped wooden slingshot; one of its lower hands holds a short plain wooden stick. "
        "Team-colour part: a stripe down the middle of its wing cases, saturated pure blue; no other blue anywhere.")
POSE = ("Standing upright and still, facing toward the lower right, so its face, its chest, its near side and both "
        "near arms are seen, and the far arms show on the other side of its body; both feet flat on the ground, "
        "a little apart.")
# The first eight, from POSE, all came out facing away, up and to the right: the stripe down the
# middle of the back toward the viewer, the face in profile or hidden (Claude's read). So the next
# round says which side of it faces the viewer. (9-14 were meant to, but the command line dropped the
# pose, so they are POSE's again; the front ones begin at 15.)
POSES = {"se": POSE,
         "front": ("Standing upright and still, turned toward the viewer and a little to the right: its face, its pale "
                   "chest and belly plates and all four arms are in front of its body, toward the viewer; its wing "
                   "cases are on its back, behind it, and show only at its sides and above its shoulders. Both feet flat "
                   "on the ground, a little apart."),
         # Master 25, turned, showed its wing case blue from the front, and PixelLab painted the whole
         # back blue with red stripes. So, from master 27, the front says what of the wing cases shows.
         "front_white": ("Standing upright and still, turned toward the viewer and a little to the right: its face, "
                         "its pale chest and belly plates and all four arms are in front of its body, toward the "
                         "viewer. Its wing cases are on its back, behind it; from the front only their bone-white "
                         "edges show at its sides and above its shoulders, and the blue stripe down the middle of "
                         "its back is hidden or barely shows. Both feet flat on the ground, a little apart."),
         # Every pose before hid the far pair of arms behind the body. This one places all four.
         "four_arms": ("Standing upright and still, facing the viewer, turned only a little toward the lower right. "
                       "All four of its arms are clearly visible, held out from its body so that none is hidden "
                       "behind it: on one side its upper hand raises the slingshot and its lower hand holds the "
                       "stick; on the other side its upper and lower arms reach out, one above the other, hands open "
                       "and empty. Its domed bone-white wing cases show behind it, above its shoulders and at its "
                       "sides, with a little of the blue stripe at the top where they meet. Both feet flat on the "
                       "ground, a little apart."),
         # Most four_arms masters came out seen from behind. Henry, of 54: "54 looks fine for from behind
         # but do you have a front facing one? i don't want pixelLab to have to invent the fact and torso".
         "four_front": ("Seen from the front: it stands upright and still, facing straight toward the viewer, "
                        "its face with its two eyes looking out at the viewer, its pale chest and belly plates "
                        "toward the viewer. Its back and wing cases face away from the viewer; only their "
                        "bone-white edges show at its sides and above its shoulders. All four arms are clearly "
                        "visible, held out from its body: on one side its upper hand raises the slingshot and its "
                        "lower hand holds the stick; on the other side its upper and lower hands are open and empty. "
                        "Both feet flat on the ground, a little apart.")}

# Master 54 seen from the front, drawn by Nano Banana from 54 itself, so the front matches the back
# Henry passed. From behind, 54 holds the slingshot and stick in its left hands, on the left of the
# picture; from the front they're on the right.
FRONT_OF = ("Crisp 16-bit pixel art game sprite: image 1 is a beetle-like alien foot soldier seen from behind. Draw "
            "the same character at the same size, with the same body, the same colours and the same pixel style, "
            "but turned around to face the viewer, seen from the front: now its face with its two eyes and its pale "
            "chest and belly plates are seen. It has exactly four thin arms, two on each side, held out from its "
            "body as in image 1, so all four show. On the right of the picture its upper hand holds the Y-shaped "
            "wooden slingshot and its lower hand holds the short wooden stick; the two hands on the left of the "
            "picture are open and empty. Its bone-white wing cases are on its back, behind it, and show only at its "
            "sides and above its shoulders. Two thin antennae, no horn; two legs, both feet flat on the ground. "
            "Seen from a high three-quarter overhead view, 1-pixel dark outline. One character, nothing else: no "
            "shadow, no ground, no text; centered on a pure flat solid #FF00FF magenta background. Strict uniform "
            "square pixel grid, clean cel-shaded retro palette, zero anti-aliasing, zero smooth gradients, zero glow.")
VIEW = "Seen from a high three-quarter overhead view, 1-pixel dark outline"
# Nano Banana draws at about twice the hinted grid (nb-pixel's note), so "32x32" gave masters 40 to
# 90 px tall, and cut again 34 px tall they looked shrunk (Henry: "the beetle looks like it was resized
# too much, let's get a base sprite that looks good"). From master 19 they're drawn at "24x24", near
# their size.
GRID = "32x32"
# The scout, the other 1x1 unit, stands 28 px wide and 27 tall; the 2x2 is 60 px across on two
# tiles. Upright on one tile, this is taken 34 px tall: a little taller than the scout, as its
# antennae and wing cases stand above its head (Claude's choice, to look at beside them).
SMALL = 34


def draw(n: int, pose: str = "se", grid: str = GRID) -> None:
    """nb-pixel draws n masters: work/beetle1/master_<i>.png, its raw picture in raw/beetle1."""
    env = {**os.environ, "PATH": f"{shim()}{os.pathsep}{os.environ['PATH']}"}
    RAW.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    i = 0
    for _ in range(n):
        i += 1
        while (OUT / f"master_{i}.png").exists():
            i += 1
        stem = f"master_{i}"
        cmd = [sys.executable, str(NB_PIXEL), "generate", f"{BODY} {POSES[pose]} {VIEW}", "--grid-hint", grid,
               "--pad", "0", "--keep-raw", str(RAW / f"{stem}.jpg"), "-o", str(OUT / f"{stem}.png"), "--json"]
        r = subprocess.run(cmd, env=env, capture_output=True, text=True)
        print(stem, r.returncode, (r.stdout or "")[-300:], (r.stderr or "")[-300:])


def masters() -> list[Path]:
    return sorted((p for p in OUT.glob("master_[0-9]*.png") if not p.stem.endswith("_small")),
                  key=lambda p: int(p.stem.split("_")[1]))


# Henry, of the fronts: "54_3 is close, there's just a tiny discrepency where we either need to make the back
# facing one's shell slightly wider of the front facing shell slightly narrower. the others are all much too
# wide. since we're doing regenerations, let's have both the implements be held in the upper hands, left and
# right." Claude's measure: away from the arms, 54 is 15 px wide and front54_3 18. Claude's choices: the front
# is narrowed to the back, which Henry passed; from behind the slingshot stays in the upper hand on the left of
# the picture and the stick moves to the upper hand on the right, so from the front the slingshot is on the
# right. The back is redrawn first (back54u), then the front from it and front54_3 (front54u).
TAIL = "Two thin antennae, no horn; two legs, both feet flat on the ground. 1-pixel dark outline. One character, nothing else: no shadow, no ground, no text; centered on a pure flat solid #FF00FF magenta background. Strict uniform square pixel grid, clean cel-shaded retro palette, zero anti-aliasing, zero smooth gradients, zero glow."
BACK_UPPER = ("Crisp 16-bit pixel art game sprite: image 1 is a beetle-like alien foot soldier seen from behind. Draw "
              "exactly the same character, still seen from behind, at the same size, with the same body, the same "
              "colours and the same pixel style, with one change, to its hands: it holds the Y-shaped wooden "
              "slingshot in its upper hand on the left of the picture, as in image 1, and the short plain wooden "
              "stick in its upper hand on the right of the picture, held upright. Its two lower hands are open and "
              "empty. All four arms show, held out from its body as in image 1. " + TAIL)
FRONT_MATCH = ("Crisp 16-bit pixel art game sprite: image 1 is a beetle-like alien foot soldier seen from behind, and "
               "image 2 is the same soldier seen from the front. Draw image 2 again: the same character seen from the "
               "front, at the same size, with the same face, chest, colours and pixel style, with two changes. First, "
               "its body is narrower than in image 2: exactly as wide as the domed wing cases in image 1, so its front "
               "and its back are the same width. Second, its hands match image 1's: it holds the slingshot and the "
               "stick in its two upper hands, one on each side. Seen from the front, the Y-shaped wooden slingshot is "
               "in its upper hand on the right of the picture and the short plain wooden stick in its upper hand on "
               "the left of the picture, held upright. Its two lower hands are open and empty. All four arms show, "
               "held out from its body. Its bone-white wing cases are on its back, behind it, and show only at its "
               "sides and above its shoulders. Its belly is plain pale plates, with no brown spot. " + TAIL)
# FRONT_MATCH got the hands right but left the body 18 px wide to the back's 15 (Claude's measure), so both
# ways Henry offered are tried: the back widened to the front (back54w), the front slimmed to the back (front54n).
BACK_WIDER = ("Crisp 16-bit pixel art game sprite: image 1 is a beetle-like alien foot soldier seen from behind, and "
              "image 2 is the same soldier seen from the front. Draw image 1 again: the same character seen from "
              "behind, at the same height, with the same colours, pixel style and hands (the slingshot in its upper "
              "hand on the left of the picture, the stick upright in its upper hand on the right of the picture, its "
              "lower hands open and empty), with one change: its domed wing cases are a little wider, a pixel or two "
              "wider on each side, so that its back is exactly as wide as its body seen from the front in image 2. "
              + TAIL)
FRONT_NARROW = ("Crisp 16-bit pixel art game sprite: image 1 is a beetle-like alien foot soldier seen from behind, and "
                "image 2 is the same soldier seen from the front. Draw image 2 again: the same character seen from the "
                "front, at the same height, with the same face, chest, colours, pixel style and hands, with one change: "
                "it is slimmer. Its body is a pixel or two narrower on each side than in image 2, so that it is exactly "
                "as wide as the wing cases in image 1, and no wider. Its arms stay as long as in image 2. " + TAIL)
# Henry (2026-12-07): "The tool in the right hand is cut off." Nano Banana drew the stick half a pixel off
# its own grid (half a pixel of outline, a pixel of wood, half a pixel of outline), so on the grid it is two
# columns, each half outline and half wood, and the outer one came out wood: no outline on the outside.
STICK = ("Crisp 16-bit pixel art game sprite: image 1 is a beetle-like alien foot soldier seen from {view}. Draw "
         "image 1 again, exactly the same: the same character, pose, size, body, colours, hands and pixel style, "
         "with one change, to the short plain wooden stick it holds upright in its upper hand on the {side} of the "
         "picture. Draw the stick like the slingshot's wood: a line of brown wood one pixel wide with a whole dark "
         "outline pixel on each side of it, three pixels wide in all, sitting on the same square pixel grid as the "
         "rest of the sprite, every pixel of it whole. " + TAIL)
STICK_BACK, STICK_FRONT = STICK.format(view="behind", side="right"), STICK.format(view="the front", side="left")
# Four of four STICK redraws kept the stick as it was: a pixel of wood between outlines half a pixel thick,
# where the body's outlines are a whole pixel. So ARM_STICK asks for the arm's thickness instead of pixel counts.
ARM_STICK = ("Crisp 16-bit pixel art game sprite: image 1 is a beetle-like alien foot soldier seen from {view}. "
             "Draw image 1 again, exactly the same: the same character, pose, size, body, colours, hands and pixel "
             "style, with one change, to the short plain wooden stick it holds upright in its upper hand on the "
             "{side} of the picture: its dark outline is too thin, half as thick as the outline around the rest of "
             "the sprite. Draw the stick exactly as thick as the arm that holds it: its dark outline as thick as the "
             "dark outline around that arm, and its brown wood as wide as that arm's bone-white inside. " + TAIL)
ARM_BACK, ARM_FRONT = ARM_STICK.format(view="behind", side="right"), ARM_STICK.format(view="the front", side="left")
REDRAWS = {"back54u": (BACK_UPPER, ["master_54"]), "front54u": (FRONT_MATCH, ["back54u_PICK", "front54_3"]),
           "back54w": (BACK_WIDER, ["back54u_1", "front54u_2"]), "front54n": (FRONT_NARROW, ["back54u_1", "front54u_2"]),
           "back54w2s": (STICK_BACK, ["back54w_2"]), "back54w3s": (STICK_BACK, ["back54w_3"]),
           "front54u2s": (STICK_FRONT, ["front54u_2"]), "front54u3s": (STICK_FRONT, ["front54u_3"]),
           "back54w2a": (ARM_BACK, ["back54w_2"]), "back54w3a": (ARM_BACK, ["back54w_3"]),
           "front54u2a": (ARM_FRONT, ["front54u_2"]), "front54u3a": (ARM_FRONT, ["front54u_3"])}


def redraw(name: str, n: int, back: str = "") -> None:
    """Nano Banana draws REDRAWS[name] n times from its reference pictures' raw pictures, in order
    (back54u_PICK is the back picked from those drawn: `back`), to raw/beetle1/<name>_<i>.jpg, each
    extracted on master 54's grid to work/beetle1/<name>_<i>.png (`front_extract`'s way)."""
    import gen
    prompt, refs = REDRAWS[name]
    inputs = [RAW / f"{r.replace('PICK', back)}.jpg" for r in refs]
    for _ in range(n):
        i = 1
        while list(RAW.glob(f"{name}_{i}.*")):
            i += 1
        gen.generate(prompt, RAW / f"{name}_{i}.png", inputs=inputs, tag=f"beetle1_{name}_{i}")
    extract_on("54", name)


def front(n: int, pick: str = "54") -> None:
    """Nano Banana draws master `pick` seen from the front (FRONT_OF), n times, from its raw picture:
    raw/beetle1/front<pick>_<i>.jpg, then front_extract."""
    import gen
    ref = RAW / f"master_{pick}.jpg"
    for _ in range(n):
        i = 1
        while list(RAW.glob(f"front{pick}_{i}.*")):
            i += 1
        gen.generate(FRONT_OF, RAW / f"front{pick}_{i}.png", inputs=[ref], tag=f"beetle1_front{pick}_{i}")
    front_extract(pick)


def front_extract(pick: str = "54") -> None:
    """The front redraws of master `pick`, extracted on its grid (`extract_on`)."""
    extract_on(pick, f"front{pick}")


# nb-pixel's default of 32 colours merged the slingshot's and stick's brown into the violet of the crystal
# studs, a purple-grey (Claude's measure: (103,78,89) for the raw's (128,80,48) to (160,128,96)). At 64 they
# stay brown (136,90,59), and the studs and stripe are truer to the raw picture, with no magenta fringe.
EXTRACT_COLORS = 64


def extract_on(pick: str, name: str) -> None:
    """Each raw/beetle1/<name>_<i>.jpg extracted by nb-pixel on master `pick`'s own grid, the raw px
    a pixel that nb-pixel finds in the pick's raw picture, to work/beetle1/<name>_<i>.png. The redraws
    keep the pick's grid by eye (Claude's read), where nb-pixel's own guess at theirs came out a
    sixth of it."""
    import tempfile
    spec = importlib.util.spec_from_file_location("nb_pixel", NB_PIXEL)
    nb = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(nb)
    period = nb.extract_file(RAW / f"master_{pick}.jpg", Path(tempfile.gettempdir()) / "beetle1_pick.png",
                             mode="sprite", pad=0)["detected_block_px"]
    found = nb.detect_native_period
    for raw in sorted(RAW.glob(f"{name}_*.jpg")):
        nb.detect_native_period = lambda *a, q=period: (q, q, 1.0)
        try:
            info = nb.extract_file(raw, OUT / f"{raw.stem}.png", mode="sprite", pad=0, max_colors=EXTRACT_COLORS)
        finally:
            nb.detect_native_period = found
        print(raw.stem, info["native_size"], f"on master {pick}'s grid, {period:.2f} raw px a pixel")


def small() -> None:
    """Each master extracted again by nb-pixel from its raw picture at the grid that makes it
    SMALL px tall: work/beetle1/<stem>_small.png (beetle2.py's small, by height)."""
    spec = importlib.util.spec_from_file_location("nb_pixel", NB_PIXEL)
    nb = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(nb)
    found = nb.detect_native_period
    for p in masters():
        raw, out = RAW / f"{p.stem}.jpg", OUT / f"{p.stem}_small.png"
        im = Image.open(p)
        period = 1024 / max(im.width, im.height)
        for _ in range(5):
            nb.detect_native_period = lambda *a, q=period: (q, q, 1.0)
            try:
                nb.extract_file(raw, out, mode="sprite", pad=0)
            finally:
                nb.detect_native_period = found
            im = Image.open(out)
            h = im.crop(im.getbbox()).height
            if h == SMALL:
                break
            period *= h / SMALL
        print(out.name, f"grid {period:.2f}", Image.open(out).size)


def scout() -> Image.Image:
    """The scout's standing picture facing south-east, as the demo exports it."""
    import check as ck
    im = Image.fromarray(ck.load_char("scout", "l1")["rot"]["south-east"]).convert("RGBA")
    return im.crop(im.getbbox())


def sheet(scale: int = 4) -> Path:
    """Every master at 4x, numbered, then at 1x on a 32 px tile beside the scout and the 2x2
    beetle, extracted again SMALL px tall (`small`), the size it would be in the game."""
    ps = masters()
    ims = [Image.open(p).convert("RGBA") for p in ps]
    ims = [im.crop(im.getbbox()) for im in ims]
    # nb-pixel's own grid made some masters 200 px tall: those show at their 34 px extract, x4
    ims = [Image.open(OUT / f"{p.stem}_small.png").convert("RGBA") if im.height > 100 else im for p, im in zip(ps, ims)]
    ims = [im.crop(im.getbbox()) for im in ims]
    smalls = []
    for p in ps:
        q = OUT / f"{p.stem}_small.png"
        im = Image.open(q if q.exists() else p).convert("RGBA")
        smalls.append(im.crop(im.getbbox()))
    sc = scout()
    b2 = Image.open(BEETLE2).convert("RGBA")
    b2 = b2.crop(b2.getbbox())
    font = ImageFont.truetype("arial.ttf", 20)
    cols = 4
    big_w = max(im.width for im in ims) * scale
    cw = max(big_w, 3 * 32 + sc.width + b2.width + 40) + 24
    ch = max(im.height for im in ims) * scale + 40
    low = max(b2.height, 48) + 16
    rows = -(-len(ims) // cols)
    top = 64
    W, H = cols * cw, top + rows * (ch + low + 24)
    out = Image.new("RGBA", (W, H), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    d.text((10, 8), "The 1x1 beetle: nb-pixel masters, as drawn, at 4x (1 at its extract: drawn 204 px tall). 1-14 asked "
           "to face south-east; 15 on, toward the viewer.", fill="white", font=font)
    d.text((10, 34), f"Below each: extracted again {SMALL} px tall, at 1x on a 32 px tile, beside the scout and the 2x2 "
           "beetle. Not resampled.", fill="white", font=font)
    for k, (im, sm) in enumerate(zip(ims, smalls)):
        x, y = (k % cols) * cw, top + (k // cols) * (ch + low + 24)
        d.text((x + 10, y + 4), f"{k + 1}   ({im.width}x{im.height} px, {sm.width}x{sm.height} below)", fill="yellow",
               font=font)
        big = im.resize((im.width * scale, im.height * scale), Image.NEAREST)
        out.alpha_composite(big, (x + (cw - big.width) // 2, y + ch - big.height))
        gy = y + ch + 10
        out.paste(GROUND, (x + 10, gy, x + cw - 10, gy + low))
        foot = gy + low - 6
        d.rectangle([x + 16, foot - 32, x + 47, foot - 1], outline=(120, 100, 70))
        out.alpha_composite(sm, (x + 32 - sm.width // 2, foot - sm.height))
        out.alpha_composite(sc, (x + 60, foot - sc.height))
        out.alpha_composite(b2, (x + 60 + sc.width + 12, foot - b2.height))
    path = HERE / "previews" / "beetle1_masters.png"
    out.save(path)
    print(path, out.size)
    return path


CANVAS = 48  # the turn's canvas: the pick is SMALL px tall facing south-east; its arms and stick reach out


def turn(pick: str, facing: str = "south-east", size: str = "small") -> None:
    """PixelLab's eight-way turn from a pick's small extract, which faces `facing`, on a CANVAS px
    square with its feet 85% down (beetle2.py's turn), with its body text. The masters drawn to
    face south-east mostly face away, up and to the right: those are turned from north-east. With
    size "native", the master as drawn, not cut again: drawn near its size, it needs no shrinking."""
    import pl
    from run_pl import to_img
    out = TURNS / f"rotate_{pick}" if size == "small" else TURNS / f"rotate_{pick}_{size}"
    im = Image.open(OUT / (f"{pick}_small.png" if size == "small" else f"{pick}.png")).convert("RGBA")
    im = im.crop(im.getbbox())
    canvas = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    canvas.paste(im, ((CANVAS - im.width) // 2, round(0.85 * CANVAS) - im.height))
    out.mkdir(parents=True, exist_ok=True)
    canvas.save(out / "first_frame.png")
    body = {"first_frame": pl.b64(out / "first_frame.png"), "first_frame_direction": facing,
            "description": BODY, "no_background": True}
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag=f"beetle1_turn_{pick}")
    j = pl.wait(r["background_job_id"])
    i0 = DIRS8.index(facing)
    for d, x in zip(DIRS8[i0:] + DIRS8[:i0], j["last_response"]["images"]):
        to_img(x).save(out / f"{d}.png")
    print("saved", out, "usage", r.get("usage"), j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


# Henry (2026-12-07), of the pairs back54w2a_1 + front54u2a_1 and back54w3a_1 + front54u3a_1: "w/u 3a".
PAIR = ("back54w3a_1", "front54u3a_1")
# BODY as the pair is drawn: both tools in the upper hands (Henry: "let's have both the implements be held in the
# upper hands, left and right"), the lower hands empty.
PAIR_BODY = BODY.replace("One of its upper hands holds a small Y-shaped wooden slingshot; one of its lower hands holds a "
                         "short plain wooden stick. ",
                         "One upper hand holds a small Y-shaped wooden slingshot and the other upper hand a short plain "
                         "wooden stick, held upright; its two lower hands are open and empty. ")
assert PAIR_BODY != BODY


def pair_dir(attempt: str = "", fly: bool = False) -> Path:
    return TURNS / (("rotate_fly" if fly else "rotate_pair") + (f"_{attempt}" if attempt else ""))


def turn_pair(attempt: str = "", fly: bool = False) -> None:
    """PixelLab's eight-way turn from Henry's pair: the front as south (first_frame) and the back as north
    (direction_images), each as drawn on a CANVAS px square, feet 85% down, so PixelLab invents neither the
    face nor the back. Henry: "i don't want pixelLab to have to invent the fact and torso". With fly, the
    flying pair (FLY_PAIR) on FLY_CANVAS, centred, as it has no feet on the ground (the 2x2's flier was)."""
    import pl
    from run_pl import to_img
    out = pair_dir(attempt, fly)
    out.mkdir(parents=True, exist_ok=True)
    given = {}
    size = FLY_CANVAS if fly else CANVAS
    for d, stem in zip(("north", "south"), FLY_PAIR if fly else PAIR):
        im = Image.open((FLY_OUT if fly else OUT) / f"{stem}.png").convert("RGBA")
        im = im.crop(im.getbbox())
        canvas = Image.new("RGBA", (size, size), (0, 0, 0, 0))
        canvas.paste(im, ((size - im.width) // 2, (size - im.height) // 2 if fly else round(0.85 * size) - im.height))
        canvas.save(out / f"given_{d}.png")
        given[d] = canvas
    body = {"first_frame": pl.b64(out / "given_south.png"), "first_frame_direction": "south",
            "direction_images": {"north": pl.b64(out / "given_north.png")}, "description": FLY_BODY if fly else PAIR_BODY,
            "view": "high top-down", "no_background": True}  # view: required with direction_images; the 2x2's fly redraw's
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag=f"beetle1_turn_{'fly' if fly else 'pair'}{attempt}")
    j = pl.wait(r["background_job_id"])
    for d, x in zip(DIRS8, j["last_response"]["images"]):
        im = to_img(x)
        im.save(out / f"{d}.png")
        if d in given:  # what came back for those given should be them, unchanged
            same = im.size == given[d].size and list(im.getdata()) == list(given[d].getdata())
            print(d, "returned unchanged" if same else "came back changed")
    print("saved", out, "usage", r.get("usage"), j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def sheet_pair(*attempts: str, fly: bool = False) -> Path:
    """A row per try of turn_pair: its eight facings clockwise from south, x4 on the ground colour, feet on
    one line, then the front and back it was given; then the scout and the 2x2 for scale. With fly, the
    flying pair's tries: previews/beetle1_fly_turn.png."""
    S, top, gap = 4, 70, 30
    rows = []
    pair = FLY_PAIR if fly else PAIR
    for a in attempts or ("",):
        src = pair_dir(a, fly)
        row = [(d, Image.open(src / f"{d}.png").convert("RGBA")) for d in DIRS8]
        row += [(f"given {d}", Image.open(src / f"given_{d}.png").convert("RGBA")) for d in ("south", "north")]
        rows.append((a, [(d, im.crop(im.getbbox())) for d, im in row]))
    cw = max(im.width for _, row in rows for _, im in row) * S + 24
    ch = max(im.height for _, row in rows for _, im in row) * S
    font, small_font = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    out = Image.new("RGBA", (10 * cw + 10, top + len(rows) * (ch + 2 * gap + 10)), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    d.text((10, 8), f"The 1x1 beetle{' flying' if fly else ''}: PixelLab's eight-way turn from your pick, {pair[1]} "
           f"as south and {pair[0]} as north,", fill="white", font=font)
    d.text((10, 36), "clockwise from south, labelled as PixelLab returned them; x4, not resampled; last, the two "
           "it was given.", fill="white", font=font)
    y = top
    for a, row in rows:
        d.text((10, y), f"try {a}" if a else "the turn", fill=(255, 230, 0), font=font)
        y += gap
        d.rectangle((0, y, out.width, y + ch + gap - 6), fill=(146, 124, 88, 255))
        for k, (name, im) in enumerate(row):
            x = k * cw + 10
            d.text((x, y + 2), name, fill="white", font=small_font)
            big = im.resize((im.width * S, im.height * S), Image.NEAREST)
            out.alpha_composite(big, (x, y + gap - 6 + ch - big.height))
        y += ch + gap + 10
    out = with_scale(out, S)
    path = HERE / "previews" / ("beetle1_fly_turn.png" if fly else "beetle1_turn.png")
    out.save(path)
    print(path, out.size)
    return path


def sheet_turn(*picks: str) -> Path:
    """A row per pick: its eight facings clockwise from south, x4 on the ground colour, feet on
    one line, then the pick itself. A pick named master_<n>_native is turn's from the master as
    drawn; master_<n>_native_<x>, its try x, its folder renamed so."""
    S, top, gap = 4, 70, 30
    rows = []
    for pick in picks:
        src = TURNS / f"rotate_{pick}"
        row = [(d, Image.open(src / f"{d}.png").convert("RGBA")) for d in DIRS8]
        native = "_native" in pick
        row.append(("the pick", Image.open(OUT / (f"master_{pick.split('_')[1]}.png" if native else f"{pick}_small.png")).convert("RGBA")))
        rows.append((pick, [(d, im.crop(im.getbbox())) for d, im in row]))
    cw = max(im.width for _, row in rows for _, im in row) * S + 24
    ch = max(im.height for _, row in rows for _, im in row) * S
    font, small_font = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    out = Image.new("RGBA", (9 * cw + 10, top + len(rows) * (ch + 2 * gap + 10)), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    d.text((10, 8), "The 1x1 beetle: PixelLab's eight-way turns, a row per pick, clockwise from south, labelled as "
           "PixelLab returned them.", fill="white", font=font)
    d.text((10, 36), "x4, not resampled; last in each row, the pick it turned.", fill="white", font=font)
    y = top
    for pick, row in rows:
        d.text((10, y), f"from master {pick.split('_')[1]}" + ((", as drawn" + (f", try {pick.split('_')[-1]}" if not pick.endswith("_native") else "")) if "_native" in pick else ", cut again 34 px tall"), fill=(255, 230, 0), font=font)
        y += gap
        d.rectangle((0, y, out.width, y + ch + gap - 6), fill=(146, 124, 88, 255))
        for k, (name, im) in enumerate(row):
            x = k * cw + 10
            d.text((x, y + 2), name, fill="white", font=small_font)
            big = im.resize((im.width * S, im.height * S), Image.NEAREST)
            out.alpha_composite(big, (x, y + gap - 6 + ch - big.height))
        y += ch + gap + 10
    out = with_scale(out, S)
    path = HERE / "previews" / "beetle1_turn.png"
    out.save(path)
    print(path, out.size)
    return path


def with_scale(sheet: Image.Image, s: int) -> Image.Image:
    """`sheet` with a row below it of the scout and the 2x2 beetle at `s`x, for scale."""
    b2 = Image.open(BEETLE2).convert("RGBA")
    pics = [("the scout (1x1)", scout()), ("the 2x2 beetle", b2.crop(b2.getbbox()))]
    h = max(im.height for _, im in pics) * s
    out = Image.new("RGBA", (sheet.width, sheet.height + h + 40), (60, 60, 70, 255))
    out.paste(sheet, (0, 0))
    d = ImageDraw.Draw(out)
    d.rectangle((0, sheet.height, out.width, out.height), fill=(146, 124, 88, 255))
    x = 10
    for name, im in pics:
        d.text((x, sheet.height + 4), name, fill="white", font=ImageFont.truetype("arial.ttf", 16))
        out.alpha_composite(im.resize((im.width * s, im.height * s), Image.NEAREST), (x, out.height - 6 - im.height * s))
        x += im.width * s + 40
    return out


def sheet_native(*nums: str) -> Path:
    """Masters as drawn, x5 on the ground colour, feet on one line, with their sizes and notes
    (an argument N=NOTE, N a master's number or another picture's stem, such as front54_1); then the
    scout and the 2x2 beetle at x5, for scale."""
    S = 5
    notes = dict((a.split("=", 1) + [""])[:2] for a in nums)
    pics = [(n, Image.open(OUT / (f"master_{n}.png" if n.isdigit() else f"{n}.png")).convert("RGBA")) for n in notes]
    pics = [(n, im.crop(im.getbbox())) for n, im in pics]
    h = max(im.height for _, im in pics) * S
    w = sum(max(im.width * S, 150) + 30 for _, im in pics) + 10
    out = Image.new("RGBA", (max(w, 700), h + 110), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 8), "The 1x1 beetle: masters as drawn, x5, not resampled.", fill="white", font=font)
    d.rectangle((0, 40, out.width, out.height), fill=(146, 124, 88, 255))
    x = 10
    for n, im in pics:
        d.text((x, 44), f"{n}: {im.width}x{im.height}", fill="white", font=small_font)
        d.text((x, 64), notes[n], fill=(255, 230, 0), font=small_font)
        out.alpha_composite(im.resize((im.width * S, im.height * S), Image.NEAREST), (x, out.height - 6 - im.height * S))
        x += max(im.width * S, 150) + 30
    out = with_scale(out, S)
    path = HERE / "previews" / "beetle1_native.png"
    out.save(path)
    print(path, out.size)
    return path


# The flying form. Henry, asked how it flies, picked "Upright, hovering": it stays upright as it stands, its wings
# beating out from under its open wing cases, all four arms free, so it uses the slingshot and the stick from the
# air. The route is the 2x2's that passed (sprite-sheets.md): Nano Banana redraws the ground picture as a flier,
# given it small in the middle of an empty picture so the wings have room (the 2x2's first flying masters had to fit
# the standing beetle's box, and came out with a shrunken shell and small wings), and cut out on the ground grid
# times that size, so the flier is the walker's size. Then PixelLab's eight-way turn, as the pair's was: the front as
# south, the back as north. Each view is drawn from its own ground picture in the pair.
# Claude's choices, for Henry's eye in the candidates: lilac wings, as the 2x2's (his pick, "Lilac (3)"); wings of a
# ladybug's proportions (his photo for the 2x2), each about one and a half times a wing case; the legs hanging, feet
# off the ground; the blue stripe on the inner edge of each open wing case (Henry, of the 2x2: "the blue should be
# on both wings").
FLY_RAW = RAW / "fly"
FLY_OUT = OUT / "fly"
FLY_ROOM = 0.6
FLY_OF = {"back": PAIR[0], "front": PAIR[1]}
FLY_TAIL = ("Two thin antennae, no horn; two legs. 1-pixel dark outline. One character, nothing else: no shadow, no "
            "ground, no text; centered on a pure flat solid #FF00FF magenta background. Strict uniform square pixel "
            "grid, clean cel-shaded retro palette, zero anti-aliasing, zero smooth gradients, zero glow.")
FLY_WINGS = ("its two bone-white wing cases keep their full size and shape, as big as when it stands, lifted up and "
             "held open, wide apart, the blue team stripe now along the inner edge of each; from under them its pale "
             "lilac hind wings unfold, long and broad, each about one and a half times as long as a wing case, spread "
             "out wide to both sides into the empty space around it")
FLY_TEXT = {
    "back": ("Crisp 16-bit pixel art game sprite: image 1 is a beetle-like alien foot soldier seen from behind, standing "
             "on the ground, drawn small in the middle of the picture with empty space around it. Draw a flying version "
             "of the exact same character, at the same size and in the same place, still seen from behind. It hovers "
             "upright in the air, as it stands, its two legs hanging down below it, feet off the ground; "
             f"{FLY_WINGS}, so its dark body shows between the open wing cases. All four arms are free and show, held "
             "out from its body as in image 1: the Y-shaped wooden slingshot in its upper hand on the left of the "
             "picture, the short wooden stick upright in its upper hand on the right of the picture, its two lower "
             "hands open and empty. The same head, antennae, body, colours and pixel style as image 1. " + FLY_TAIL),
    "front": ("Crisp 16-bit pixel art game sprite: image 1 is a beetle-like alien foot soldier seen from the front, "
              "standing on the ground, drawn small in the middle of the picture with empty space around it. Draw a "
              "flying version of the exact same character, at the same size and in the same place, still seen from the "
              "front, its face and pale chest toward the viewer. It hovers upright in the air, as it stands, its two "
              f"legs hanging down below it, feet off the ground; behind it, on its back, {FLY_WINGS}, so they show "
              "above its shoulders and out to both sides behind it. All four arms are free and show, held out from its "
              "body as in image 1: the Y-shaped wooden slingshot in its upper hand on the right of the picture, the "
              "short wooden stick upright in its upper hand on the left of the picture, its two lower hands open and "
              "empty. The same face, antennae, body, colours and pixel style as image 1. " + FLY_TAIL)}


# Henry, of those six: "on the back images, the wings got too small, and on the front ones, they lost their spots"
# (his "wings" here, as for the 2x2's stripe, are the wing cases). Claude's read: lifted high in a V, the backs' wing
# cases are seen end-on and shrink; the fronts show their plain undersides. So back2 keeps them as big as standing,
# lifted only a little and tilted out so their spotted outer faces still show; front2 gets the standing back as image
# 2 for the cases' spots and stripe, and turns them so their outer faces show from the front.
FLY_CASES_BACK = ("Its two domed bone-white wing cases stay exactly as big as in image 1, each as long as its back and "
                  "together as wide as its whole body, with all their violet crystal spots and the blue team stripe along "
                  "the inner edge of each; they are lifted only a little and parted at the middle, tilted outward like a "
                  "ladybug's, so they still show their whole spotted outer faces and still cover most of its back. From "
                  "under them its pale lilac hind wings unfold, long and broad, each about one and a half times as long "
                  "as a wing case, spread out wide to both sides into the empty space around it.")
FLY_TEXT["back2"] = (
    "Crisp 16-bit pixel art game sprite: image 1 is a beetle-like alien foot soldier seen from behind, standing on the "
    "ground, drawn small in the middle of the picture with empty space around it. Draw a flying version of the exact "
    "same character, at the same size and in the same place, still seen from behind. It hovers upright in the air, as "
    f"it stands, its two legs hanging down below it, feet off the ground. {FLY_CASES_BACK} All four arms are free and "
    "show, held out from its body as in image 1: the Y-shaped wooden slingshot in its upper hand on the left of the "
    "picture, the short wooden stick upright in its upper hand on the right of the picture, its two lower hands open "
    "and empty. The same head, antennae, body, colours and pixel style as image 1. " + FLY_TAIL)
FLY_TEXT["front2"] = (
    "Crisp 16-bit pixel art game sprite: image 1 is a beetle-like alien foot soldier seen from the front, standing on "
    "the ground, drawn small in the middle of the picture with empty space around it; image 2 is the same soldier seen "
    "from behind. Draw a flying version of the exact same character as image 1, at the same size and in the same "
    "place, still seen from the front, its face and pale chest toward the viewer. It hovers upright in the air, as it "
    "stands, its two legs hanging down below it, feet off the ground. Behind it its two domed bone-white wing cases, "
    "exactly as big as in image 2, are lifted and held open above its shoulders and out to its sides, turned so their "
    "outer faces show toward the viewer, with the same violet crystal spots and blue team stripe as in image 2. From "
    "under them its pale lilac hind wings unfold, long and broad, each about one and a half times as long as a wing "
    "case, spread out wide to both sides behind it. All four arms are free and show, held out from its body as in "
    "image 1: the Y-shaped wooden slingshot in its upper hand on the right of the picture, the short wooden stick "
    "upright in its upper hand on the left of the picture, its two lower hands open and empty. The same face, "
    "antennae, body, colours and pixel style as image 1. " + FLY_TAIL)

# Henry, of those: "front2_2 looks good, the one on top has artifacts ... the backs have a problem: the tools are
# rendered in front of the wings which doesn't make sense". Claude's measure: given the standing back at full size as
# image 2, Nano Banana drew every front2 on pixels 12.3 raw px wide but 10.2 tall, so the square cut on 12.3 dropped
# one row in six (the stick and slingshot went); cut on their own grid they stand 1.2 times too tall. front3 is front2
# with the standing back given at the same room as the front, so both are on one grid; front2sq asks for front2_2
# itself redrawn on square pixels. back3 is back2 with the hind wings, on its back and nearest the viewer, drawn over
# its arms and tools.
FLY_TEXT["back3"] = (
    "Crisp 16-bit pixel art game sprite: image 1 is a beetle-like alien foot soldier seen from behind, standing on the "
    "ground, drawn small in the middle of the picture with empty space around it. Draw a flying version of the exact "
    "same character, at the same size and in the same place, still seen from behind. It hovers upright in the air, as "
    f"it stands, its two legs hanging down below it, feet off the ground. {FLY_CASES_BACK} Its four arms hold the "
    "Y-shaped wooden slingshot in its upper hand on the left of the picture and the short wooden stick in its upper "
    "hand on the right of the picture, its two lower hands empty. Seen from behind, the hind wings grow from its back, "
    "between the viewer and its arms, so the wings are in front: wherever a wing crosses an arm, a hand, the slingshot "
    "or the stick, the wing is drawn over it and hides it, and only the parts that reach past the wing's edge show. "
    "The same head, antennae, body, colours and pixel style as image 1. " + FLY_TAIL)
FLY_TEXT["front3"] = FLY_TEXT["front2"]
FLY_TEXT["front2sq"] = (
    "Crisp 16-bit pixel art game sprite: image 1 is a flying beetle-like alien foot soldier, but its pixels are "
    "squashed, wider than they are tall. Image 2 shows the pixel size it should have. Draw image 1 again exactly: the "
    "same pose, the same size and place in the picture, the same lilac hind wings, the same lifted spotted wing cases "
    "with their blue stripe, the same four arms, wooden stick and Y-shaped slingshot, face, antennae, hanging legs and "
    "colours; but on a strict grid of square pixels, each pixel exactly as big as image 2's. " + FLY_TAIL)
# front2sq kept front2_2's squashed pixels. front4 copies front2_2's look (image 3) onto the room's square grid.
FLY_TEXT["front4"] = FLY_TEXT["front2"].replace(
    "Two thin antennae, no horn", "Image 3 is the flying version to copy: draw it as image 3 is drawn, its pose, "
    "hind wings, and lifted wing cases with their bold violet spots and blue stripe, but on image 1's grid of square "
    "pixels, each pixel exactly as big as image 1's, at image 1's size. Two thin antennae, no horn", 1)
# Henry: "Front 3_3 looks ok. The backs have either too small wings or split wings". Claude's read: back3_1's hind
# wings are small; back3_2's cross its shell, so each wing case shows in two pieces; back3_3 parts its cases over a
# dark belly. back4 keeps the shell closed and whole, as it stands; back5 is front3_3 seen from behind. In both the
# hind wings are big and whole, drawn over the arms and tools.
FLY_OVER_TOOLS = ("Seen from behind, the hind wings are between the viewer and its arms, so wherever a wing crosses an "
                  "arm, a hand, the slingshot or the stick, the wing is drawn over it and hides it, and only what "
                  "reaches past the wing's edge shows.")
FLY_TEXT["back4"] = (
    "Crisp 16-bit pixel art game sprite: image 1 is a beetle-like alien foot soldier seen from behind, standing on the "
    "ground, drawn small in the middle of the picture with empty space around it. Draw a flying version of the exact "
    "same character, at the same size and in the same place, still seen from behind. It hovers upright in the air, as "
    "it stands, its two legs hanging down below it, feet off the ground. Its two domed bone-white wing cases stay "
    "closed and whole exactly as in image 1, just as big, meeting down the middle with the blue team stripe along the "
    "seam and all their violet crystal spots; nothing crosses or cuts them. From under their outer edges its pale "
    "lilac hind wings unfold, long and broad, each about one and a half times as long as a wing case, each one whole "
    "unbroken piece, spread out wide to both sides into the empty space around it. Its four arms hold the Y-shaped "
    "wooden slingshot in its upper hand on the left of the picture and the short wooden stick in its upper hand on the "
    f"right of the picture, its two lower hands empty. {FLY_OVER_TOOLS} The same head, antennae, body, colours and "
    "pixel style as image 1. " + FLY_TAIL)
FLY_TEXT["back5"] = (
    "Crisp 16-bit pixel art game sprite: image 1 is a beetle-like alien foot soldier seen from behind, standing on the "
    "ground, drawn small in the middle of the picture with empty space around it; image 2 is the same soldier flying, "
    "seen from the front. Draw the flying soldier of image 2 seen from behind, at image 1's size and in image 1's "
    "place. It hovers upright in the air, its two legs hanging down below it, feet off the ground. Its two domed "
    "bone-white wing cases are lifted and spread exactly as in image 2, but seen from behind, so their whole outer "
    "faces show, each case whole and as big as in image 1, with all its violet crystal spots and the blue team stripe "
    "along its inner edge. From under them its pale lilac hind wings unfold, as long and broad as in image 2, each one "
    "whole unbroken piece, spread out wide to both sides. Its four arms hold the Y-shaped wooden slingshot in its "
    "upper hand on the left of the picture and the short wooden stick in its upper hand on the right of the picture, "
    f"its two lower hands empty. {FLY_OVER_TOOLS} The same head, antennae, body, colours and pixel style as image 1. "
    + FLY_TAIL)
# Henry: "Back 5_3 looks about right but isn't the underbody supposed to be dark grey?" It is on the 2x2's flier:
# between its parted wing cases its body is dark slate with a violet tint, banded (colours sampled from
# previews/beetle2_fly6_south_north.png). back6 is back5_3 with only that changed.
FLY_TEXT["back6"] = (
    "Crisp 16-bit pixel art game sprite: image 1 is a flying beetle-like alien foot soldier seen from behind. Draw "
    "image 1 again exactly: the same pose, size and place in the picture, the same lifted spotted wing cases with "
    "their blue stripe, the same lilac hind wings, head, antennae, arms, hands, slingshot, stick and hanging legs, "
    "on the same pixel grid. Change only one thing: the back of its body between and below the lifted wing cases, "
    "now pale bone-white, is dark, as a ladybug's body under its wing cases: dark slate grey with a violet tint "
    "(about #383142 and #33384f), banded into segments by near-black lines (#1e192c), with a few muted violet "
    "highlights (#6d5a7d). Its head, arms, hands and legs stay bone-white. " + FLY_TAIL)
# Henry, of back6_1 to back6_3: "Back6s all look the same to me. They pass." Claude's choice: back6_2, whose dark
# back has a seam down the middle as the 2x2's has. With his "Front 3_3 looks ok", the flying pair, turned eight
# ways as the standing pair was (turn_fly): front3_3 as south, back6_2 as north.
FLY_PAIR = ("back6_2", "front3_3")
FLY_CANVAS = 96  # the pair is 74 px across facing south; the 2x2's flier, 99 px across, turned on 128
FLY_BODY = ("a small beetle-like alien foot soldier hovering upright in the air like a person, its two sturdy bone-white "
            "legs hanging down, feet off the ground. Its two domed bone-white wing cases, with small violet crystal "
            "spots, are lifted and spread up and out above its shoulders like a ladybug's in flight; from under them a "
            "pair of broad pale lilac wings with darker violet veins spreads wide to both sides. Between the lifted wing "
            "cases its back is dark slate grey, in bands. A small armoured beetle head with two long thin antennae; it "
            "has no horn. Exactly four thin bone-white arms, two on each side of its body, one pair above the other. "
            "One upper hand holds a small Y-shaped wooden slingshot and the other upper hand a short plain wooden "
            "stick, held upright; its two lower hands are open and empty. Team-colour part: a stripe along the inner "
            "edge of each wing case, saturated pure blue; no other blue anywhere.")
# Each kind's pictures: the standing view it redraws, given room; then any given as they are.
FLY_INPUTS = {"back": ("back",), "front": ("front",), "back2": ("back",), "front2": ("front", RAW / f"{PAIR[0]}.jpg"),
              "back3": ("back",), "front3": ("front", "back"), "front2sq": (RAW / "fly" / "front2_2.jpg", "front"),
              "front4": ("front", "back", RAW / "fly" / "front2_2.jpg"),
              "back4": ("back",), "back5": ("back", RAW / "fly" / "front3_3.jpg"),
              "back6": (RAW / "fly" / "back5_3.jpg",)}


def fly_ref(view: str) -> Path:
    """The pair's raw picture of `view` at FLY_ROOM of its size, in the middle of an empty magenta picture."""
    im = Image.open(RAW / f"{FLY_OF[view]}.jpg").convert("RGB")
    small = im.resize((round(im.width * FLY_ROOM), round(im.height * FLY_ROOM)), Image.LANCZOS)
    out = Image.new("RGB", im.size, (255, 0, 255))
    out.paste(small, ((im.width - small.width) // 2, (im.height - small.height) // 2))
    path = FLY_RAW / "ref" / f"{view}_room.png"
    path.parent.mkdir(parents=True, exist_ok=True)
    out.save(path)
    return path


def fly(view: str, n: int) -> None:
    """Nano Banana draws n flying masters of kind `view` (FLY_TEXT): raw/beetle1/fly/<view>_<i>.jpg, then
    fly_extract."""
    import gen
    ref = [fly_ref(x) if isinstance(x, str) else x for x in FLY_INPUTS[view]]
    FLY_RAW.mkdir(parents=True, exist_ok=True)
    for _ in range(n):
        i = 1
        while list(FLY_RAW.glob(f"{view}_{i}.*g")):
            i += 1
        gen.generate(FLY_TEXT[view], FLY_RAW / f"{view}_{i}.png", aspect_ratio="1:1", inputs=ref,
                     tag=f"beetle1_fly_{view}_{i}")
    fly_extract()


def fly_extract() -> None:
    """Each flying master cut out by nb-pixel on master 54's grid (the pair's) times FLY_ROOM, so the flier
    is the walker's size: work/beetle1/fly/<stem>.png."""
    import tempfile
    spec = importlib.util.spec_from_file_location("nb_pixel", NB_PIXEL)
    nb = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(nb)
    period = nb.extract_file(RAW / "master_54.jpg", Path(tempfile.gettempdir()) / "beetle1_pick.png",
                             mode="sprite", pad=0)["detected_block_px"] * FLY_ROOM
    found = nb.detect_native_period
    FLY_OUT.mkdir(parents=True, exist_ok=True)
    for raw in sorted(FLY_RAW.glob("*_*.jpg")):
        nb.detect_native_period = lambda *a, q=period: (q, q, 1.0)
        try:
            info = nb.extract_file(raw, FLY_OUT / f"{raw.stem}.png", mode="sprite", pad=0, max_colors=EXTRACT_COLORS)
        finally:
            nb.detect_native_period = found
        own = drawn_grid(nb, raw, period)
        warn = "  NOT SQUARE: its own grid differs" if max(abs(g / period - 1) for g in own) > 0.04 else ""
        print(raw.stem, info["native_size"], f"grid {period:.2f} raw px a pixel; drawn on "
              f"{own[0]:.2f} x {own[1]:.2f}{warn}")


def drawn_grid(nb, raw: Path, period: float) -> tuple[float, float]:
    """The raw drawing's own pixel width and height in raw px: the comb of its edges that lines up best, near the
    grid it is cut on (a pixel's width 0.95 to 1.05 times it, its height 0.75 to 1.05 times it)."""
    import numpy as np
    im = Image.open(raw).convert("RGBA")
    work = nb.remove_sprite_backdrop(im, nb.detect_mode_and_bg(im)[1])
    bbox = work.getbbox()
    gx, gy = nb.compute_edge_profiles(work, bbox)

    def comb(sig, p):
        sig = np.asarray(sig, float)
        sig = sig - np.convolve(sig, np.ones(31) / 31, "same")
        return max(sig[np.round(np.arange(ph, len(sig) - 1, p)).astype(int)].mean()
                   for ph in np.linspace(0, p, 40, endpoint=False))

    def best(sig, lo, hi):
        ps = np.arange(period * lo, period * hi, 0.02)
        return float(ps[int(np.argmax([comb(sig, p) for p in ps]))])

    return best(gx[bbox[0]:bbox[2]], 0.95, 1.05), best(gy[bbox[1]:bbox[3]], 0.75, 1.05)


def sheet_fly_grid(name: str, other: str, scale: int = 6) -> Path:
    """previews/beetle1_fly_<name>_grid.png: master `name`, drawn on pixels that aren't square, as fly_extract cuts it
    (on the walker's square grid) and as cut on its own pixels (work/beetle1/fly_own/), beside the standing front and
    master `other`, feet on one line."""
    import tempfile
    spec = importlib.util.spec_from_file_location("nb_pixel", NB_PIXEL)
    nb = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(nb)
    period = nb.extract_file(RAW / "master_54.jpg", Path(tempfile.gettempdir()) / "beetle1_pick.png",
                             mode="sprite", pad=0)["detected_block_px"] * FLY_ROOM
    own = drawn_grid(nb, FLY_RAW / f"{name}.jpg", period)
    found = nb.detect_native_period
    (OUT / "fly_own").mkdir(parents=True, exist_ok=True)
    nb.detect_native_period = lambda *a: (own[0], own[1], 1.0)
    try:
        nb.extract_file(FLY_RAW / f"{name}.jpg", OUT / "fly_own" / f"{name}.png", mode="sprite", pad=0,
                        max_colors=EXTRACT_COLORS)
    finally:
        nb.detect_native_period = found
    cells = [("standing front", OUT / f"{FLY_OF['front']}.png"),
             (f"{name}, cut square", FLY_OUT / f"{name}.png"),
             (f"{name}, its own pixels", OUT / "fly_own" / f"{name}.png"),
             (other, FLY_OUT / f"{other}.png")]
    ims = [(n, Image.open(q).convert("RGBA")) for n, q in cells]
    ims = [(n, im.crop(im.getbbox())) for n, im in ims]
    cw = max(im.width for _, im in ims) * scale + 30
    ch = max(im.height for _, im in ims) * scale
    font, small_font = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 18)
    top = 70
    out = Image.new("RGBA", (len(ims) * cw + 10, top + 30 + ch + 20), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    d.text((10, 8), f"{name} is drawn on pixels {own[0]:.1f} raw px wide but {own[1]:.1f} tall; the walker's grid is "
           f"{period:.1f} square. x{scale}.", fill="white", font=font)
    d.text((10, 36), "Cut square, one row in six is lost; on its own pixels it is clean but stands "
           f"{own[0] / own[1]:.2f} times as tall.", fill="white", font=font)
    d.rectangle((0, top + 26, out.width, out.height), fill=GROUND)
    for k, (n, im) in enumerate(ims):
        x = k * cw + 10
        d.text((x, top), f"{n}: {im.width}x{im.height}", fill="white", font=small_font)
        big = im.resize((im.width * scale, im.height * scale), Image.NEAREST)
        out.alpha_composite(big, (x, top + 30 + ch - big.height))
    path = HERE / "previews" / f"beetle1_fly_{name}_grid.png"
    out.save(path)
    print(path, out.size)
    return path


def sheet_fly(*kinds: str, scale: int = 4) -> Path:
    """previews/beetle1_fly_masters.png (with kinds: beetle1_fly_masters_<kinds>.png): the standing pair, then
    each flying master of those kinds or names (all, without), x`scale` on the ground colour, feet on one line; and the raw
    pictures as drawn, small, under them."""
    stands = [(f"standing {v}", Image.open(OUT / f"{FLY_OF[v]}.png").convert("RGBA")) for v in ("front", "back")]
    flies = [(p.stem, Image.open(p).convert("RGBA")) for p in sorted(FLY_OUT.glob("*_*.png"))
             if not kinds or p.stem.rsplit("_", 1)[0] in kinds or p.stem in kinds]
    cells = [(n, im.crop(im.getbbox())) for n, im in stands + flies]
    cw = max(im.width for _, im in cells) * scale + 20
    ch = max(im.height for _, im in cells) * scale
    font, small_font = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    raws = [Image.open(FLY_RAW / f"{n}.jpg").convert("RGB").resize((cw - 20, cw - 20)) for n, _ in flies]
    top = 70
    out = Image.new("RGBA", (len(cells) * cw + 10, top + ch + 40 + cw + 20), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    d.text((10, 8), "The 1x1 beetle flying, upright and hovering: Nano Banana given each standing picture at 0.6 size "
           "in an empty picture,", fill="white", font=font)
    d.text((10, 36), f"cut out on the standing grid times 0.6, so the same size. x{scale}; the pictures as drawn "
           "below.", fill="white", font=font)
    d.rectangle((0, top + 24, out.width, top + 24 + ch + 10), fill=GROUND)
    for k, (name, im) in enumerate(cells):
        x = k * cw + 10
        d.text((x, top), name, fill="white", font=small_font)
        big = im.resize((im.width * scale, im.height * scale), Image.NEAREST)
        out.alpha_composite(big, (x, top + 24 + ch + 4 - big.height))
    for k, r in enumerate(raws):
        out.paste(r, ((k + len(stands)) * cw + 10, top + ch + 50))
    path = HERE / "previews" / ("beetle1_fly_masters" + ("_" + "_".join(kinds) if kinds else "") + ".png")
    out.save(path)
    print(path, out.size)
    return path


if __name__ == "__main__":
    cmd, args = (sys.argv[1] if len(sys.argv) > 1 else ""), sys.argv[2:]
    {"draw": lambda: draw(int(args[0]) if args else 1, *args[1:3]), "small": small, "sheet": sheet,
     "turn": lambda: turn(*args[:3]), "front": lambda: front(int(args[0]), *args[1:2]), "front_extract": lambda: front_extract(*args[:1]),
     "redraw": lambda: redraw(args[0], int(args[1]), *args[2:3]), "sheet_native": lambda: sheet_native(*args), "sheet_turn": lambda: sheet_turn(*args),
     "turn_pair": lambda: turn_pair(*args[:1]), "sheet_pair": lambda: sheet_pair(*args),
     "turn_fly": lambda: turn_pair(*args[:1], fly=True), "sheet_fly_turn": lambda: sheet_pair(*args, fly=True),
     "fly": lambda: fly(args[0], int(args[1])), "fly_extract": fly_extract, "sheet_fly": lambda: sheet_fly(*args),
     "sheet_fly_grid": lambda: sheet_fly_grid(*args)}.get(cmd, lambda: print(__doc__))()
