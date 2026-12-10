#!/usr/bin/env python3
"""The 2x2 raptor: the dinosaur set's first unit (design/art.md, "A dinosaur skin set").

Henry, 2026-12-09: "I'm thinking 'Dinosaurs with modern weaponry' as the next set", five units, the
2x2 "the raptor with a katana". Asked, he picked "Harness, no riders" (guns strapped on and fired
by the dinosaur itself), "1 skin, 2 gear" (main colour 1 its hide, main colour 2 its harness and
weapons' casings), "2x2 raptor" first, and for its ranged attack "laser eyes, a bright beam". Of
the raptor itself: "Half-upright" (torso tilted up, tail down and behind, arms free to swing the
sword), "Scaly", "A headband" for the team colour, and "Light harness and scabbard".

So, Claude's text for it:

- exactly two legs and two arms, the katana in its near (right) hand, the left hand empty;
- the katana's blade as thick as its forearm, since the 1x1 beetle's stick lost its outline when
  drawn thinner (design/sprite-sheets.md);
- a flat olive-green hide (Claude's pick, as drawn; a player recolours it), a paler belly;
- a light brown leather harness, two straps crossing its chest, the katana's black scabbard on its
  back;
- the headband saturated pure blue, the one blue on it, so the team mask finds it (check.team_mask);
- bright yellow eyes, where its laser will shine from.

The route is the beetles' (design/sprite-sheets.md): masters drawn with Henry's nb-pixel, Henry
picks one, then PixelLab's eight-way turn for him to judge.

    python raptor.py draw N [POSE]      # nb-pixel draws N masters (POSE: se, front)
    python raptor.py small              # each extracted again by nb-pixel from its raw picture, SMALL px across
    python raptor.py sheet [N=NOTE..]   # previews/raptor_masters.png: masters as drawn, and SMALL px across beside
                                        # the scout and the 2x2 beetle
    python raptor.py draw N POSE rts    # the RTS round: N masters with STYLE, at RTS_GRID
    python raptor.py extract_rts        # each extracted again on its own pixel (RTS_PIXEL), not nb-pixel's guess
    python raptor.py sheet_rts [N=NOTE..]  # previews/raptor_masters_rts.png: the RTS round as drawn, beside the
                                           # scout and the 2x2 beetle
    python raptor.py draw N se real     # the beetles' round: N masters from REAL_BODY, the beetles' recipe
    python raptor.py cut_real           # each cut by mixels.py: as drawn, and CUT_WIDTHS px across
    python raptor.py sheet_real [N=NOTE..]  # previews/raptor_masters_real.png: the cuts beside the scout and the
                                            # 2x2 beetle
    python raptor.py turn [ATTEMPT]     # PixelLab's eight-way turn from Henry's pick (PICK)
    python raptor.py sheet_turn [ATTEMPT]  # previews/raptor_turn[_ATTEMPT].png: the eight facings, the pick last

nb-pixel goes through side_masters.py's shim, which counts each call against this test's Nano
Banana budget (gen.py).
"""
from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

import importlib.util

from PIL import Image, ImageDraw, ImageFont

from beetle1 import BEETLE2, scout
from side_masters import NB_PIXEL, shim

HERE = Path(__file__).resolve().parent
RAW = HERE / "raw" / "raptor"
OUT = HERE / "work" / "raptor"

BODY = ("a scaly raptor dinosaur warrior with a katana. It stands half-upright on two strong legs: its body tilted up "
        "at about forty-five degrees, its head held high, its long stiff tail reaching down and out behind it. It has "
        "exactly two legs, each with a big curved sickle claw, and exactly two arms, long enough to hold a sword in "
        "front of it. Its hide is smooth flat olive-green with only a few scale marks, a little paler on its belly "
        "and throat. Bright yellow eyes. It wears a light brown leather harness: two straps crossing on its chest, "
        "and the katana's black scabbard slung on its back. Its katana has a long slightly curved steel blade drawn "
        "as thick as its forearm, with a whole dark outline all round, and a short black wrapped hilt. Team-colour "
        "part: a cloth headband tied round its head, its two short tails trailing behind, saturated pure blue; no "
        "other blue anywhere.")
POSES = {"se": ("Standing still and ready, facing toward the lower right, so its face, its chest, its right side and "
                "its right arm are seen, and its left arm shows on the far side of its body. Its right hand holds the "
                "katana, blade up and slanting forward; its left hand is open and empty. Both feet on the ground, a "
                "little apart."),
         "front": ("Standing still and ready, turned toward the viewer and a little to the right: its face, its chest "
                   "and belly and both arms are toward the viewer, its tail behind it. The hand on the right of the "
                   "picture holds the katana, blade up and slanting outward; the other hand is open and empty. Both "
                   "feet on the ground, a little apart.")}
VIEW = ("Seen from a high three-quarter overhead view, 1-pixel dark outline. One character, nothing else: no shadow, "
        "no ground, no text.")
# The 2x2 beetle's masters, drawn at this hint, came out near its 60 px across (beetle2.py); nb-pixel picks its
# own grid, and the pictures are shown as drawn, not resampled.
GRID = "32x32"
# Ten drawn at that hint came out about 90 px across (on a grid of 10.2 raw px) or about 45 (20.5), and nb-pixel
# misread two grids (30 and 224 px across). The 2x2 beetle stands 59 px across facing south-east, and the
# Megabeast, a 3x3, about 90. So each is extracted again, from its raw picture, 64 px across, a 2x2's footprint,
# nose to tail tip (Claude's choice, for Henry to judge beside the beetle).
SMALL = 64
# Henry, of those: "let's redraw it and ask for a more RTS unit style, less cartoony, and might have to prompt
# for fewer pixels, those were all too big". So the RTS round asks for a strategy game's unit, realistic and
# serious, with small eyes (the first round's "bright yellow eyes" drew big cartoon ones), at nb-pixel's
# "24x24" hint, which its own note says draws about 45 px. They're shown as drawn, at that size.
STYLE = ("Drawn as a unit for a classic 1990s real-time strategy game, small on the battlefield: realistic, gritty and "
         "serious, not cartoony and not cute. Realistic raptor proportions, a small narrow head with small eyes and no "
         "expression, muted natural colours with dark shading. A small sprite with few pixels, so only its main "
         "shapes read.")
RTS_BODY = BODY.replace("Bright yellow eyes.", "Small yellow eyes.")
RTS_GRID = "24x24"
# nb-pixel's own guess at their grids was wrong for most (3.2 to 32 raw px a pixel; 275 to 28 px across). The
# drawings sit on grids of 1024/N raw px. Each one's pixel, read by eye from its raw picture at full size and
# checked against the comb of its edges (beetle1.py's drawn_grid, over 6 to 40 raw px) (Claude's read):
# Two of those reads were half the pixel (12.8 for rts_se_2, 16 for rts_se_3), which mixels.py's count of runs
# between patch edges showed: neither has runs at the half. Corrected to 25.6 and 32.
RTS_PIXEL = {"rts_se_1": 10.24, "rts_se_2": 25.6, "rts_se_3": 32.0, "rts_se_4": 16.0, "rts_se_5": 32.0,
             "rts_se_6": 10.24, "rts_se_7": 10.24, "rts_se_8": 20.48}
# Henry, after the RTS round: "well we want to match the style of the beetles. what did we use for those? those
# have 1-pixel dark outline, right?" The beetles' recipe was the first round's: nb-pixel's own prompt, the text
# ending in VIEW (the outline), a 32x32 hint, then cut to the unit's size from the raw picture. Beetles have no
# faces, and the first round's raptors had big eyes and grins (Claude's read: what read as cartoony). So the
# beetles' round keeps that recipe and asks only for a serious animal's face. Its masters are cut by mixels.py,
# the patch extractor, which reads each drawing's own pixel and keeps thin lines when cutting smaller (Henry:
# "Yes, redraw it").
REAL_BODY = BODY.replace(
    "Bright yellow eyes.",
    "Realistic raptor proportions: a long narrow head with small narrow yellow eyes; its mouth is closed and it "
    "has no expression, a serious, realistic animal, not a cartoon character.")
# Henry found the first round "all too big" at 64 px across. The 2x2 beetle is 59 across, a compact body; the
# raptor's tail takes a third of its width. So each is cut 56 and 48 px across, nose to tail tip, for him to
# judge the size too (Claude's numbers).
CUT_WIDTHS = (56, 48)


def draw(n: int, pose: str = "se", rnd: str = "") -> None:
    """nb-pixel draws n masters: work/raptor/[<rnd>_]<pose>_<i>.png, its raw picture in raw/raptor.
    With rnd "rts", in STYLE at RTS_GRID."""
    env = {**os.environ, "PATH": f"{shim()}{os.pathsep}{os.environ['PATH']}"}
    RAW.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    text = (f"{RTS_BODY} {POSES[pose]} {STYLE} {VIEW}" if rnd == "rts" else
            f"{REAL_BODY} {POSES[pose]} {VIEW}" if rnd == "real" else f"{BODY} {POSES[pose]} {VIEW}")
    grid = RTS_GRID if rnd == "rts" else GRID
    pre = f"{rnd}_" if rnd else ""
    i = 0
    for _ in range(n):
        i += 1
        while (OUT / f"{pre}{pose}_{i}.png").exists():
            i += 1
        stem = f"{pre}{pose}_{i}"
        cmd = [sys.executable, str(NB_PIXEL), "generate", text, "--grid-hint", grid,
               "--pad", "0", "--keep-raw", str(RAW / f"{stem}.jpg"), "-o", str(OUT / f"{stem}.png"), "--json"]
        r = subprocess.run(cmd, env=env, capture_output=True, text=True)
        print(stem, r.returncode, (r.stdout or "")[-300:], (r.stderr or "")[-300:])


def masters() -> list[str]:
    """Every master's stem, pose by pose, in the order drawn."""
    return [p.stem for pose in POSES for p in sorted(OUT.glob(f"{pose}_[0-9]*.png"), key=lambda p: int(p.stem.split("_")[1]))
            if not p.stem.endswith("_small")]


def small() -> None:
    """Each master extracted again by nb-pixel from its raw picture at the grid that makes it SMALL px
    across: work/raptor/<stem>_small.png (beetle2.py's small: nb-pixel's own extract with the grid given,
    which still fits the grid lines and samples each cell; not a resample of the extract)."""
    spec = importlib.util.spec_from_file_location("nb_pixel", NB_PIXEL)
    nb = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(nb)
    found = nb.detect_native_period
    for stem in masters():
        raw, out = RAW / f"{stem}.jpg", OUT / f"{stem}_small.png"
        im = Image.open(OUT / f"{stem}.png")
        period = 1024 / max(im.width, im.height)
        for _ in range(6):
            nb.detect_native_period = lambda *a, q=period: (q, q, 1.0)
            try:
                nb.extract_file(raw, out, mode="sprite", pad=0)
            finally:
                nb.detect_native_period = found
            im = Image.open(out)
            w = im.crop(im.getbbox()).width
            if w == SMALL:
                break
            period *= w / SMALL
        im = Image.open(out)
        print(out.name, f"grid {period:.2f} raw px", im.crop(im.getbbox()).size)


def sheet(*notes: str) -> Path:
    """Each master as drawn, x2, with its size and note (STEM=NOTE); under it, at x3 on the ground, its
    SMALL px extract (`small`) on a 2x2 footprint, beside the scout and the 2x2 beetle facing south-east."""
    S, B = 3, 2
    note = dict((a.split("=", 1) + [""])[:2] for a in notes)
    stems = masters()
    def crop(p: Path) -> Image.Image:
        im = Image.open(p).convert("RGBA")
        return im.crop(im.getbbox())
    big = {s: crop(OUT / f"{s}.png") for s in stems}
    sml = {s: crop(OUT / f"{s}_small.png") for s in stems}
    sc, b2 = scout(), crop(BEETLE2)
    cols = 5
    cw = max(max(max(im.width * B for im in big.values()), 2 * 32 * S + (sc.width + b2.width) * S + 30) + 30, 420)
    top_h = min(max(im.height for im in big.values()), 100) * B + 50
    low_h = max(max(im.height for im in sml.values()), b2.height) * S + 30
    ch = top_h + low_h + 20
    rows = -(-len(stems) // cols)
    out = Image.new("RGBA", (cols * cw + 10, 74 + rows * ch), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 8), f"The 2x2 raptor: nb-pixel masters as drawn, x{B} (above), and each extracted again {SMALL} px "
           f"across from its raw picture, x{S} (below),", fill="white", font=font)
    d.text((10, 36), "on a 2x2 footprint (the box), beside the scout and the 2x2 beetle facing south-east. Not "
           "resampled.", fill="white", font=font)
    for k, s in enumerate(stems):
        x, y = 10 + (k % cols) * cw, 74 + (k // cols) * ch
        d.text((x, y + 4), f"{s}: {big[s].width}x{big[s].height} as drawn, {sml[s].width}x{sml[s].height} below",
               fill="white", font=small_font)
        d.text((x, y + 24), note.get(s, ""), fill=(255, 230, 0), font=small_font)
        im = big[s]
        if im.height > 100:
            im = sml[s]
        out.alpha_composite(im.resize((im.width * B, im.height * B), Image.NEAREST), (x, y + top_h - im.height * B))
        gy = y + top_h + 6
        d.rectangle((x - 5, gy, x + cw - 25, gy + low_h), fill=(146, 124, 88, 255))
        foot = gy + low_h - 8
        d.rectangle((x, foot - 64 * S, x + 64 * S - 1, foot - 1), outline=(120, 100, 70), width=2)
        im = sml[s]
        out.alpha_composite(im.resize((im.width * S, im.height * S), Image.NEAREST), (x, foot - im.height * S))
        bx = x + 64 * S + 16
        for ref in (sc, b2):
            out.alpha_composite(ref.resize((ref.width * S, ref.height * S), Image.NEAREST), (bx, foot - ref.height * S))
            bx += ref.width * S + 12
    path = HERE / "previews" / "raptor_masters.png"
    out.save(path)
    print(path, out.size)
    return path


def extract_rts() -> None:
    """Each RTS master extracted again by nb-pixel from its raw picture on its own pixel (RTS_PIXEL), over
    nb-pixel's first extract: work/raptor/rts_se_<i>.png."""
    spec = importlib.util.spec_from_file_location("nb_pixel", NB_PIXEL)
    nb = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(nb)
    found = nb.detect_native_period
    for stem, q in RTS_PIXEL.items():
        nb.detect_native_period = lambda *a, q=q: (q, q, 1.0)
        try:
            info = nb.extract_file(RAW / f"{stem}.jpg", OUT / f"{stem}.png", mode="sprite", pad=0)
        finally:
            nb.detect_native_period = found
        im = Image.open(OUT / f"{stem}.png")
        print(stem, f"{q} raw px a pixel", im.crop(im.getbbox()).size, info["unique_colors"], "colours")


def sheet_rts(*notes: str) -> Path:
    """The RTS round as drawn, x4 on the ground, feet on one line, each on a 2x2 footprint (the box) and
    beside the scout and the 2x2 beetle facing south-east, with its size and note (STEM=NOTE)."""
    S = 4
    note = dict((a.split("=", 1) + [""])[:2] for a in notes)
    stems = [p.stem for p in sorted(OUT.glob("rts_se_[0-9]*.png"), key=lambda p: int(p.stem.split("_")[2]))]
    def crop(p: Path) -> Image.Image:
        im = Image.open(p).convert("RGBA")
        return im.crop(im.getbbox())
    pics = {s: crop(OUT / f"{s}.png") for s in stems}
    sc, b2 = scout(), crop(BEETLE2)
    cols = 4
    cw = max(max(im.width for im in pics.values()), 64) * S + (sc.width + b2.width) * S + 60
    ch = max(max(im.height for im in pics.values()), 64, b2.height) * S + 60
    rows = -(-len(stems) // cols)
    out = Image.new("RGBA", (cols * cw + 10, 74 + rows * ch), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 8), f"The 2x2 raptor, asked for an RTS unit's style with fewer pixels: nb-pixel masters as drawn, x{S}, "
           "not resampled,", fill="white", font=font)
    d.text((10, 36), "each on a 2x2 footprint (the box), beside the scout and the 2x2 beetle facing south-east.",
           fill="white", font=font)
    for k, s in enumerate(stems):
        x, y = 10 + (k % cols) * cw, 74 + (k // cols) * ch
        d.rectangle((x - 5, y, x + cw - 15, y + ch - 8), fill=(146, 124, 88, 255))
        im = pics[s]
        d.text((x, y + 4), f"{s}: {im.width}x{im.height}", fill="white", font=small_font)
        d.text((x, y + 24), note.get(s, ""), fill=(255, 230, 0), font=small_font)
        foot = y + ch - 16
        d.rectangle((x, foot - 64 * S, x + 64 * S - 1, foot - 1), outline=(120, 100, 70), width=2)
        out.alpha_composite(im.resize((im.width * S, im.height * S), Image.NEAREST), (x, foot - im.height * S))
        bx = x + max(im.width, 64) * S + 16
        for ref in (sc, b2):
            out.alpha_composite(ref.resize((ref.width * S, ref.height * S), Image.NEAREST), (bx, foot - ref.height * S))
            bx += ref.width * S + 12
    path = HERE / "previews" / "raptor_masters_rts.png"
    out.save(path)
    print(path, out.size)
    return path


def real_stems() -> list[str]:
    return [p.stem for p in sorted(OUT.glob("real_se_[0-9]*.png"), key=lambda p: int(p.stem.split("_")[2]))
            if p.stem.count("_") == 2]


def cut_real() -> None:
    """Each of the beetles' round cut by mixels.py from its raw picture: on its own pixel
    (work/raptor/real_se_<i>.png, over nb-pixel's), and CUT_WIDTHS px across (real_se_<i>_<w>.png). One drawn
    no wider than a width is kept as drawn there: cutting it wider would make some pixels two."""
    import mixels
    for s in real_stems():
        raw = RAW / f"{s}.jpg"
        r = mixels.extract(raw)
        r["sprite"].save(OUT / f"{s}.png")
        line = [f"{s}: pixel {r['pixel']:.2f}, {r['sprite'].size[0]}x{r['sprite'].size[1]}"]
        for w in CUT_WIDTHS:
            c = r["sprite"] if r["sprite"].size[0] <= w else mixels.extract(raw, width=w)["sprite"]
            c.save(OUT / f"{s}_{w}.png")
            line.append(f"{c.size[0]}x{c.size[1]}")
        print(", ".join(line))


def sheet_real(*notes: str) -> Path:
    """The beetles' round: each master as drawn (x2, or x1 past 100 px), then cut CUT_WIDTHS px across at x4 on
    the ground, beside the scout and the 2x2 beetle at x4, with its note (STEM=NOTE)."""
    S, B = 4, 2
    note = dict((a.split("=", 1) + [""])[:2] for a in notes)
    stems = real_stems()
    def crop(p: Path) -> Image.Image:
        im = Image.open(p).convert("RGBA")
        return im.crop(im.getbbox())
    sc, b2 = scout(), crop(BEETLE2)
    cuts = {s: [crop(OUT / f"{s}_{w}.png") for w in CUT_WIDTHS] for s in stems}
    drawn = {s: crop(OUT / f"{s}.png") for s in stems}
    cw = (sum(max(im.width for im in [c[k] for c in cuts.values()]) for k in range(len(CUT_WIDTHS))) * S
          + (sc.width + b2.width) * S + 40 * (len(CUT_WIDTHS) + 2))
    dw = max((im.width * (B if im.width <= 100 else 1)) for im in drawn.values()) + 20
    lh = max(max(max(c.height for c in cs) for cs in cuts.values()), b2.height) * S + 50
    dh = max((im.height * (B if im.width <= 100 else 1)) for im in drawn.values()) + 50
    rh = max(lh, dh) + 10
    out = Image.new("RGBA", (dw + cw + 30, 80 + len(stems) * rh), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 8), "The 2x2 raptor in the beetles' recipe, a serious face asked for. Left: as drawn, cut on its own "
           "pixel by the patch extractor (x2).", fill="white", font=font)
    d.text((10, 36), f"Right, x{S}: cut {' and '.join(map(str, CUT_WIDTHS))} px across, nose to tail (or as drawn, if "
           "smaller), beside the scout and the 2x2 beetle. Not resampled.", fill="white", font=font)
    y = 74
    for s in stems:
        im = drawn[s]
        k = B if im.width <= 100 else 1
        d.text((10, y + 4), f"{s}: {im.width}x{im.height} as drawn", fill="white", font=small_font)
        d.text((10, y + 24), note.get(s, ""), fill=(255, 230, 0), font=small_font)
        out.alpha_composite(im.resize((im.width * k, im.height * k), Image.NEAREST), (10, y + rh - 10 - im.height * k))
        x = dw + 20
        d.rectangle((x - 5, y, out.width - 10, y + rh - 4), fill=(146, 124, 88, 255))
        foot = y + rh - 12
        for w, c in zip(CUT_WIDTHS, cuts[s]):
            what = "as drawn" if c.size == drawn[s].size else f"{w} across"
            d.text((x, y + 4), f"{what}: {c.width}x{c.height}", fill="white", font=small_font)
            out.alpha_composite(c.resize((c.width * S, c.height * S), Image.NEAREST), (x, foot - c.height * S))
            x += max(cc[CUT_WIDTHS.index(w)].width for cc in cuts.values()) * S + 40
        for ref in (sc, b2):
            out.alpha_composite(ref.resize((ref.width * S, ref.height * S), Image.NEAREST), (x, foot - ref.height * S))
            x += ref.width * S + 20
        y += rh
    path = HERE / "previews" / "raptor_masters_real.png"
    out.save(path)
    print(path, out.size)
    return path


# Henry (2026-12-09): "out of those I would go with #8", drawn 43x41 and kept so. Asked to turn it at that size:
# "Yes, turn it".
PICK = "real_se_8"
# The 2x2 beetle's route (beetle2.py turn): the pick facing south-east on a square canvas, its feet 85% down, with
# its body text and no pose. The beetle's 60 px pick turned on 80 px; this 43 px one on 64, room for its sword and
# a longer side view.
CANVAS = 64
# The text as the pick is drawn: its tail curls round behind it, not reaching out stiff (Claude's choice, so the
# text doesn't fight the picture).
TURN_BODY = REAL_BODY.replace("its long stiff tail reaching down and out behind it",
                              "its long tail curving down and round behind it")
TURNS = HERE / "raw" / "pixellab" / "raptor"
GROUND = (146, 124, 88, 255)


def turn_dir(attempt: str = "") -> Path:
    return TURNS / (f"rotate_{PICK}" + (f"_{attempt}" if attempt else ""))


def turn(attempt: str = "") -> None:
    """PixelLab's eight-way turn from the pick (work/raptor/PICK.png, as drawn), facing south-east."""
    import pl
    from run_pl import to_img
    from side_masters import DIRS8
    out = turn_dir(attempt)
    im = Image.open(OUT / f"{PICK}.png").convert("RGBA")
    im = im.crop(im.getbbox())
    canvas = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    canvas.paste(im, ((CANVAS - im.width) // 2, round(0.85 * CANVAS) - im.height))
    out.mkdir(parents=True, exist_ok=True)
    canvas.save(out / "first_frame.png")
    body = {"first_frame": pl.b64(out / "first_frame.png"), "first_frame_direction": "south-east",
            "description": TURN_BODY, "no_background": True}
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag=f"raptor_turn_{PICK}{attempt}")
    j = pl.wait(r["background_job_id"])
    i0 = DIRS8.index("south-east")
    for d, x in zip(DIRS8[i0:] + DIRS8[:i0], j["last_response"]["images"]):
        to_img(x).save(out / f"{d}.png")
    print("saved", out, "usage", r.get("usage"), j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def sheet_turn(attempt: str = "") -> None:
    """The eight facings clockwise from south, as PixelLab labelled them, x5 on the ground, then the pick; south
    and north with how straight they face (beetle2.py's symmetry). And a GIF stepping clockwise through them."""
    from beetle2 import symmetry
    from side_masters import DIRS8
    S = 5
    pics = [(d, Image.open(turn_dir(attempt) / f"{d}.png").convert("RGBA")) for d in DIRS8]
    pics = [(d, im.crop(im.getbbox())) for d, im in pics]
    im = Image.open(OUT / f"{PICK}.png").convert("RGBA")
    pics.append(("the pick", im.crop(im.getbbox())))
    cw = max(p.width for _, p in pics) * S + 30
    ch = max(p.height for _, p in pics) * S + 50
    out = Image.new("RGBA", (cw * 3, 70 + ch * 3), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 18), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 8), f"2x2 raptor: PixelLab's turn from Henry's pick ({PICK}), x{S}.", fill="white", font=font)
    d.text((10, 34), "Straight: outline vs its own flip (2x2 beetle: 0.76 S, 0.66 N).", fill="white", font=font)
    for k, (name, p) in enumerate(pics):
        x, y = (k % 3) * cw, 70 + (k // 3) * ch
        d.rectangle((x + 4, y + 4, x + cw - 4, y + ch - 4), fill=GROUND)
        label = f"{name}  {p.width}x{p.height}"
        if name in ("south", "north"):
            label += f"  straight {symmetry(turn_dir(attempt) / f'{name}.png'):.2f}"
        d.text((x + 10, y + 8), label, fill="white", font=small_font)
        out.alpha_composite(p.resize((p.width * S, p.height * S), Image.NEAREST),
                            ((x + (cw - p.width * S) // 2), y + ch - 10 - p.height * S))
    name = f"raptor_turn_{attempt}" if attempt else "raptor_turn"
    out.save(HERE / "previews" / f"{name}.png")
    frames = []
    for dd in DIRS8:  # clockwise from south, each on its canvas as PixelLab returned it, x4
        p = Image.open(turn_dir(attempt) / f"{dd}.png").convert("RGBA")
        f = Image.new("RGBA", (p.width * 4, p.height * 4 + 28), GROUND)
        f.alpha_composite(p.resize((p.width * 4, p.height * 4), Image.NEAREST), (0, 28))
        ImageDraw.Draw(f).text((8, 6), f"2x2 raptor: {dd}", fill="white", font=small_font)
        frames.append(f.convert("RGB"))
    frames[0].save(HERE / "previews" / f"{name}.gif", save_all=True, append_images=frames[1:], duration=500, loop=0)
    print(HERE / "previews" / f"{name}.png", out.size)


if __name__ == "__main__":
    cmd, args = (sys.argv[1] if len(sys.argv) > 1 else ""), sys.argv[2:]
    {"draw": lambda: draw(int(args[0]) if args else 1, *args[1:3]), "small": small, "sheet": lambda: sheet(*args),
     "extract_rts": extract_rts, "sheet_rts": lambda: sheet_rts(*args), "cut_real": cut_real,
     "sheet_real": lambda: sheet_real(*args), "turn": lambda: turn(*args[:1]),
     "sheet_turn": lambda: sheet_turn(*args[:1])}.get(
        cmd, lambda: print(__doc__))()
