#!/usr/bin/env python3
"""The 1x1 ostrich: the dinosaur set's 1x1 unit (design/art.md, "A dinosaur skin set").

Henry, 2026-12-09, of the set's five units: the 1x1 "something ostrichy"; of the set, "Harness, no
riders" and "1 skin, 2 gear" (main colour 1 its hide, main colour 2 its harness and weapons'
casings, the team colour a band); of its ranged attack, "what if it just points its wings and makes
a sort of machine gun motion with no visible gun?". Asked how it should look (2026-12-10), he picked
Claude's ideas: a "Feathered ornithomimid" (a real ostrich-like dinosaur: long neck, small beaked
head, long running legs, a feathered body and short feathered wings, a long tail), a "Neck scarf" for
the team colour, an "Ammo bandolier" (a leather harness with ammo belts crossing its chest) and a
"Sandy tan" hide as drawn, a darker back and a paler belly.

So, Claude's text for it:

- exactly two long legs and two short feathered wings, folded at its sides, a long feathered tail;
- a small narrow beaked head, small eyes, the beak closed, no expression, as the raptor's pick was
  asked for (raptor.py REAL_BODY);
- the harness dark reddish-brown leather, darker than the hide, so its colour regions part from the
  tan hide (sheets.py finds them by colour); the cartridges brass;
- the scarf saturated pure blue, the one blue on it, so the team mask finds it (check.team_mask).

The route is the raptor's and the beetles' (design/sprite-sheets.md): masters drawn with Henry's
nb-pixel in the beetles' recipe (the text ending in a 1-pixel dark outline, a 32x32 hint), cut by
mixels.py on their own pixel, Henry picks one, then PixelLab's eight-way turn for him to judge.

    python ostrich.py draw N [GRID] # nb-pixel draws N masters facing south-east (GRID: its hint, default
                                    # 32x32; another hint's round is named g<N>_<i>)
    python ostrich.py cut [ROUND]   # each cut by mixels.py: as drawn, and (the first round) CUT_WIDTHS px across
    python ostrich.py sheet [N=NOTE..]  # previews/ostrich_masters.png: the cuts beside the 1x1 beetle and
                                        # the raptor
    python ostrich.py sheet_native [N=NOTE..]  # previews/ostrich_masters_native.png: every master drawn at
                                               # size (AT_SIZE), as drawn, beside the 1x1 beetle and the raptor
    python ostrich.py turn [ATTEMPT]           # PixelLab's eight-way turn from Henry's pick (PICK), from PICK_FACING
    python ostrich.py fetch_se                 # the south-east turn, stopped, fetched from its job and kept apart
    python ostrich.py rotate1 TO ..            # PixelLab's single-image turn from the pick to each facing TO
    python ostrich.py turn_from FACING [ATTEMPT]  # PixelLab's eight-way turn from one of Henry's facings
    python ostrich.py rotate1_from FACING TO   # PixelLab's single-image turn from one of Henry's facings to TO
    python ostrich.py sheet_ne                 # previews/ostrich_north_east.png: the north-east tries
    python ostrich.py ne_wings TEXT SEED..     # the north-east standing picture with a bigger near wing, by
                                               # PixelLab's edit (NE_WINGS[TEXT]), a seed a generation
    python ostrich.py ne_wings_flash TEXT SEED # the same by PixelLab's Pro Flash edit, 6 generations
    python ostrich.py se_legs SEED..           # the south-east standing picture, its feet closer together (pixen)
    python ostrich.py ne_rotate FACING [TO] SEED..  # PixelLab's single-image turn from Henry's FACING to
                                               # north-east (or asked for TO), a seed each (2 generations each)
    python ostrich.py sheet_ne_turns           # previews/ostrich_north_east_turns.png: the turns to north-east
    python ostrich.py sheet_ne_wings           # previews/ostrich_north_east_wings.png: those tries
    python ostrich.py sheet_se_legs            # previews/ostrich_south_east_legs.png: the south-east tries
    python ostrich.py stance                   # the standing pictures: Henry's five facings, the west side flipped
    python ostrich.py sheet_facings            # previews/ostrich_facings.png and .gif: the drawn facings picked
                                               # from the turns (FACINGS), with the others each could take
    python ostrich.py sheet_turn [ATTEMPT]     # previews/ostrich_turn[_ATTEMPT].png and .gif: the eight facings,
                                               # the pick last

nb-pixel goes through side_masters.py's shim, which counts each call against this test's Nano
Banana budget (gen.py).
"""
from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

from side_masters import NB_PIXEL, shim

HERE = Path(__file__).resolve().parent
RAW = HERE / "raw" / "ostrich"
OUT = HERE / "work" / "ostrich"
# The set's other units as they stand facing south-east, for size.
BEETLE1 = HERE / "raw" / "pixellab" / "beetle1" / "stance" / "south-east.png"
RAPTOR = HERE / "raw" / "pixellab" / "raptor" / "stance" / "south-east.png"

BODY = ("a feathered ornithomimid dinosaur, an ostrich-like running dinosaur. It stands upright on two long slender "
        "running legs, each foot with three clawed toes. Its long slender neck curves up in an S to a small narrow "
        "head with a short toothless beak. Realistic dinosaur proportions: small narrow eyes; its beak is closed "
        "and it has no expression, a serious, realistic animal, not a cartoon character. It has exactly two legs "
        "and exactly two short feathered wings, folded against its sides, and a long stiff feathered tail held out "
        "level behind it. Its body is covered in short sandy tan feathers, a darker brown-tan along its back and "
        "the tops of its wings, paler cream on its belly and throat. It wears a dark reddish-brown leather "
        "harness: two ammunition bandoliers crossing on its chest, each a belt lined with small brass cartridges. "
        "Team-colour part: a cloth scarf tied round the middle of its neck, its two short ends trailing behind, "
        "saturated pure blue; no other blue anywhere.")
POSE = ("Standing still and alert, facing toward the lower right, so its face, its chest, its right side and its "
        "right wing are seen, its neck upright, its tail out behind to the upper left. Both feet on the ground, a "
        "little apart.")
# The beetles' and the raptor's recipe (raptor.py VIEW and GRID).
VIEW = ("Seen from a high three-quarter overhead view, 1-pixel dark outline. One character, nothing else: no shadow, "
        "no ground, no text.")
GRID = "32x32"
# Henry, of the first round's cuts: "please try to get me a couple more options that come to us at-size. the
# resizing process doesn't work". nb-pixel's hint is only words in its text ("Crisp 32x32 16-bit pixel art"),
# and Nano Banana draws at about twice the hint, or not (raptor.py). The first round's at-size ones came out on
# a pixel of about 20 raw px, 38 to 40 across. So the next rounds ask at smaller hints, and a master counts as
# drawn at size if it came out AT_SIZE px across (Claude's numbers: about the 1x1 beetle's 27, up to the
# raptor's 43, standing facing south-east). At 16x16, five of six came out on a pixel of about 32 raw px,
# 20 to 28 across; at 20x20, one of six on 20 raw px (41 across), one on 15.6 (46), four on about 10 (about 80). They're shown as drawn, never cut smaller.
AT_SIZE = (28, 44)
ROUNDS = {"se": "32x32", "g20": "20x20", "g16": "16x16"}
# The 1x1 beetle stands 27 px across facing south-east (33 facing the viewer) and the raptor, a 2x2, 43. So each is cut 36 and 30 px
# across, beak or tail tip to tail tip, for Henry to judge the size too (Claude's numbers); one drawn smaller is
# kept as drawn.
CUT_WIDTHS = (36, 30)


def draw(n: int, grid: str = GRID) -> None:
    """nb-pixel draws n masters facing south-east at a grid hint: work/ostrich/<round>_<i>.png (ROUNDS), its
    raw picture in raw/ostrich."""
    env = {**os.environ, "PATH": f"{shim()}{os.pathsep}{os.environ['PATH']}"}
    RAW.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    text = f"{BODY} {POSE} {VIEW}"
    pre = next(r for r, g in ROUNDS.items() if g == grid)
    i = 0
    for _ in range(n):
        i += 1
        while (OUT / f"{pre}_{i}.png").exists():
            i += 1
        stem = f"{pre}_{i}"
        cmd = [sys.executable, str(NB_PIXEL), "generate", text, "--grid-hint", grid,
               "--pad", "0", "--keep-raw", str(RAW / f"{stem}.jpg"), "-o", str(OUT / f"{stem}.png"), "--json"]
        r = subprocess.run(cmd, env=env, capture_output=True, text=True)
        print(stem, r.returncode, (r.stdout or "")[-300:], (r.stderr or "")[-300:])


def stems(pre: str = "se") -> list[str]:
    return [p.stem for p in sorted(OUT.glob(f"{pre}_[0-9]*.png"), key=lambda p: int(p.stem.split("_")[1]))
            if p.stem.count("_") == 1]


def cut(pre: str = "se") -> None:
    """Each master of a round cut by mixels.py from its raw picture: on its own pixel
    (work/ostrich/<round>_<i>.png, over nb-pixel's), and for the first round CUT_WIDTHS px across
    (se_<i>_<w>.png). One drawn no wider than a width is kept as drawn there: cutting it wider would make
    some pixels two."""
    import mixels
    for s in stems(pre):
        raw = RAW / f"{s}.jpg"
        r = mixels.extract(raw)
        r["sprite"].save(OUT / f"{s}.png")
        line = [f"{s}: pixel {r['pixel']:.2f}, {r['sprite'].size[0]}x{r['sprite'].size[1]}"]
        for w in (CUT_WIDTHS if pre == "se" else ()):
            c = r["sprite"] if r["sprite"].size[0] <= w else mixels.extract(raw, width=w)["sprite"]
            c.save(OUT / f"{s}_{w}.png")
            line.append(f"{c.size[0]}x{c.size[1]}")
        print(", ".join(line))


def sheet(*notes: str) -> Path:
    """Each master as drawn (x2, or x1 past 100 px), then cut CUT_WIDTHS px across at x4 on the ground,
    beside the 1x1 beetle and the raptor at x4, with its note (STEM=NOTE)."""
    S, B = 4, 2
    note = dict((a.split("=", 1) + [""])[:2] for a in notes)
    names = stems()

    def crop(p: Path) -> Image.Image:
        im = Image.open(p).convert("RGBA")
        return im.crop(im.getbbox())
    refs = [crop(BEETLE1), crop(RAPTOR)]
    cuts = {s: [crop(OUT / f"{s}_{w}.png") for w in CUT_WIDTHS] for s in names}
    drawn = {s: crop(OUT / f"{s}.png") for s in names}
    cw = (sum(max(c[k].width for c in cuts.values()) for k in range(len(CUT_WIDTHS))) * S
          + sum(r.width for r in refs) * S + 40 * (len(CUT_WIDTHS) + 2))
    dw = max((im.width * (B if im.width <= 100 else 1)) for im in drawn.values()) + 20
    lh = max(max(max(c.height for c in cs) for cs in cuts.values()), max(r.height for r in refs)) * S + 50
    dh = max((im.height * (B if im.width <= 100 else 1)) for im in drawn.values()) + 50
    rh = max(lh, dh) + 10
    out = Image.new("RGBA", (dw + cw + 30, 80 + len(names) * rh), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 8), "The 1x1 ostrich in the beetles' recipe. Left: as drawn, cut on its own pixel by the patch "
           "extractor (x2).", fill="white", font=font)
    d.text((10, 36), f"Right, x{S}: cut {' and '.join(map(str, CUT_WIDTHS))} px across (or as drawn, if smaller), "
           "beside the 1x1 beetle and the 2x2 raptor. Not resampled.", fill="white", font=font)
    y = 74
    for s in names:
        im = drawn[s]
        k = B if im.width <= 100 else 1
        d.text((10, y + 4), f"{s}: {im.width}x{im.height} as drawn", fill="white", font=small_font)
        d.text((10, y + 24), note.get(s, ""), fill=(255, 230, 0), font=small_font)
        out.alpha_composite(im.resize((im.width * k, im.height * k), Image.NEAREST), (10, y + rh - 10 - im.height * k))
        x = dw + 20
        d.rectangle((x - 5, y, out.width - 10, y + rh - 4), fill=(146, 124, 88, 255))
        foot = y + rh - 12
        for j, (w, c) in enumerate(zip(CUT_WIDTHS, cuts[s])):
            what = "as drawn" if c.size == drawn[s].size else f"{w} across"
            d.text((x, y + 4), f"{what}: {c.width}x{c.height}", fill="white", font=small_font)
            out.alpha_composite(c.resize((c.width * S, c.height * S), Image.NEAREST), (x, foot - c.height * S))
            x += max(cc[j].width for cc in cuts.values()) * S + 40
        for ref in refs:
            out.alpha_composite(ref.resize((ref.width * S, ref.height * S), Image.NEAREST), (x, foot - ref.height * S))
            x += ref.width * S + 20
        y += rh
    path = HERE / "previews" / "ostrich_masters.png"
    out.save(path)
    print(path, out.size)
    return path


def sheet_native(*notes: str) -> Path:
    """Every master, of every round, that came out AT_SIZE px across, as drawn at x4 on the ground, beside the
    1x1 beetle and the raptor at x4, with its note (STEM=NOTE)."""
    S, per_row = 4, 4
    note = dict((a.split("=", 1) + [""])[:2] for a in notes)

    def crop(p: Path) -> Image.Image:
        im = Image.open(p).convert("RGBA")
        return im.crop(im.getbbox())
    picks = [(s, crop(OUT / f"{s}.png")) for pre in ROUNDS for s in stems(pre)]
    picks = [(s, im) for s, im in picks if AT_SIZE[0] <= im.width <= AT_SIZE[1]]
    refs = [("1x1 beetle", crop(BEETLE1)), ("2x2 raptor", crop(RAPTOR))]
    cells = picks + refs
    cw = max(im.width for _, im in cells) * S + 30
    ch = max(im.height for _, im in cells) * S + 64
    rows = -(-len(cells) // per_row)
    out = Image.new("RGBA", (per_row * cw + 20, 70 + rows * ch), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 8), f"The 1x1 ostrich, drawn at size: each master that came out {AT_SIZE[0]} to {AT_SIZE[1]} px "
           f"across, as drawn, x{S}. Not resampled.", fill="white", font=font)
    d.text((10, 36), "Last: the 1x1 beetle and the 2x2 raptor, standing facing south-east, for size.", fill="white",
           font=font)
    for n, (s, im) in enumerate(cells):
        x, y = 10 + (n % per_row) * cw, 70 + (n // per_row) * ch
        d.rectangle((x, y, x + cw - 10, y + ch - 6), fill=(146, 124, 88, 255))
        hint = next((g for r, g in ROUNDS.items() if s.startswith(r + "_")), "")
        d.text((x + 6, y + 4), f"{s}: {im.width}x{im.height}" + (f" (hint {hint})" if hint else ""), fill="white",
               font=small_font)
        d.text((x + 6, y + 24), note.get(s, ""), fill=(255, 230, 0), font=small_font)
        out.alpha_composite(im.resize((im.width * S, im.height * S), Image.NEAREST), (x + 10, y + ch - 14 - im.height * S))
    path = HERE / "previews" / "ostrich_masters_native.png"
    out.save(path)
    print(path, out.size, [s for s, _ in picks])
    return path


# Henry (2026-12-10), of the at-size masters: "g20_5", drawn 41x43 at the 20x20 hint and kept so.
PICK = "g20_5"
# Henry, as it was being turned from south-east: "that's more east than southeast though jsyk". So it's turned
# from east (PICK_FACING). The south-east turn, sent before he stopped it, is kept apart (rotate_g20_5_se, fetched
# by fetch_se) and not used.
PICK_FACING = "east"
SE_JOB = "507892ce-d08d-4914-98dd-67c8b2c7e025"
# The raptor's route (raptor.py turn): the pick as drawn, facing its way on a square canvas, its feet 85% down,
# with its body text and no pose. The raptor's 43 px pick turned on 64; this 41 px one too, room for its neck and
# tail in a side view (Claude's choice).
CANVAS = 64
TURNS = HERE / "raw" / "pixellab" / "ostrich"
GROUND = (146, 124, 88, 255)


def turn_dir(attempt: str = "") -> Path:
    return TURNS / (f"rotate_{PICK}_{PICK_FACING}" + (f"_{attempt}" if attempt else ""))


def fetch_se() -> None:
    """The south-east turn's pictures, from its job: raw/pixellab/ostrich/rotate_g20_5_se/."""
    import pl
    from run_pl import to_img
    from side_masters import DIRS8
    out = TURNS / f"rotate_{PICK}_se"
    out.mkdir(parents=True, exist_ok=True)
    j = pl.wait(SE_JOB)
    i0 = DIRS8.index("south-east")
    for d, x in zip(DIRS8[i0:] + DIRS8[:i0], j["last_response"]["images"]):
        to_img(x).save(out / f"{d}.png")
    print("saved", out)


def turn(attempt: str = "") -> None:
    """PixelLab's eight-way turn from the pick (work/ostrich/PICK.png, as drawn), facing PICK_FACING."""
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
    body = {"first_frame": pl.b64(out / "first_frame.png"), "first_frame_direction": PICK_FACING,
            "description": BODY, "no_background": True}
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag=f"ostrich_turn_{PICK}_{PICK_FACING}{attempt}")
    j = pl.wait(r["background_job_id"])
    i0 = DIRS8.index(PICK_FACING)
    for d, x in zip(DIRS8[i0:] + DIRS8[:i0], j["last_response"]["images"]):
        to_img(x).save(out / f"{d}.png")
    print("saved", out, "usage", r.get("usage"), j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def rotate1(to: str) -> None:
    """PixelLab's single-image turn from the pick, as it stands on the turn's 64 px canvas, from PICK_FACING to
    one facing (run_pl.py rotate_north's call): raw/pixellab/ostrich/rotate1_<PICK>/<to>.png."""
    import base64
    import pl
    from run_pl import to_img
    src = turn_dir() / "first_frame.png"
    body = {"from_image": {"type": "base64", "base64": base64.b64encode(src.read_bytes()).decode(), "format": "png"},
            "image_size": {"width": CANVAS, "height": CANVAS}, "from_direction": PICK_FACING, "to_direction": to,
            "from_view": "high top-down", "to_view": "high top-down"}
    r = pl.post("/rotate", body, estimate=2, tag=f"ostrich_rotate1_{PICK}_{to}")
    if r.get("background_job_id"):
        r = pl.wait(r["background_job_id"])["last_response"]
    x = r.get("image") or (r.get("images") or [None])[0]
    out = TURNS / f"rotate1_{PICK}"
    out.mkdir(parents=True, exist_ok=True)
    to_img(x).save(out / f"{to}.png")
    print("saved", out / f"{to}.png")
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


# Neither eight-way turn came out as labelled (Claude's read, by eye): from east, it gave east, north-east twice
# (labelled north-east and north), north (labelled north-west), north-west (west), west (south-west), and
# south-west twice (south and south-east), so no south or south-east. From south-east (the pick taken for
# south-east), each picture is a step on from its label: east (labelled south-east), north-east (east), ..., and
# a straight south as its last. The single-image turn to south drew two spikes up either side. So the drawn
# facings are picked from all three (Claude's pick, for Henry to judge): (folder, picture, flipped). A west-side
# picture flipped is its east twin, as the west side is the east flipped in the game.
FACINGS = {"south": ("rotate_g20_5_se", "south", False),
           "south-east": ("rotate_g20_5_east", "south-east", True),
           "east": ("rotate_g20_5_east", "east", False),
           "north-east": ("rotate_g20_5_east", "north-east", False),
           "north": ("rotate_g20_5_east", "north-west", False)}
# Henry, marking that sheet: south "OK"; south-east, the south-east turn's south-west flipped "OK", the others
# crossed out; east, the pick crossed out and the east turn's north-east marked "east"; north, the east turn's
# north-west "OK"; north-east, both crossed out. So his facings, and north-east still to find (NE_TRIES).
FACINGS = {"south": ("rotate_g20_5_se", "south", False),
           "south-east": ("rotate_g20_5_se", "south-west", True),
           "east": ("rotate_g20_5_east", "north-east", False),
           "north": ("rotate_g20_5_east", "north-west", False)}
# Henry, of the north-east tries: "2", the turn from his east's north (NE_TRIES[1]); set below NE_TRIES.
# The others each facing could take, shown to Henry before he picked (now all picked: OTHERS is emptied below).
OTHERS = {"south": [("rotate1_g20_5", "south", False)],
          "south-east": [("rotate_g20_5_se", "south-west", True), ("rotate1_g20_5", "south-east", False)],
          "north-east": [("rotate_g20_5_se", "east", False)],
          "north": [("rotate_g20_5_se", "north", False)]}
WHERE = {"rotate_g20_5_se": "turn from SE", "rotate_g20_5_east": "turn from E", "rotate1_g20_5": "single turn"}


# North-east, tried three ways (3 generations): eight-way turns from Henry's south-east and from his east, and a
# single-image turn from his east. By eye (Claude's read), the pictures that face north-east, whatever their label:
NE_TRIES = [("rotate_from_south-east", "north-east", False), ("rotate_from_east", "north", False),
            ("rotate_from_east", "north-east", False), ("rotate_from_south-east", "east", False),
            ("rotate1_from_east", "north-east", False)]
WHERE.update({"rotate_from_south-east": "turn from your SE", "rotate_from_east": "turn from your E",
              "rotate1_from_east": "single turn from your E"})
FACINGS["north-east"] = NE_TRIES[1]
FACINGS = {d: FACINGS[d] for d in ("south", "south-east", "east", "north-east", "north")}
OTHERS = {}
STANCE = TURNS / "stance"

# Henry, of the north-east walks: "NE wings still look like arms. I think the NE standing pose may be part of the
# problem, maybe get a NE standing pose with bigger wings". Claude's read: in the north-east standing picture the near
# wing is a thin strip down the front of its chest, the shape of an arm. So /edit-image-pixen, which keeps a picture
# and changes only what it's asked (1 generation), draws that wing bigger, in words read off the picture
# (design/rigging.md: legs added to a picture need words for that facing). It takes at most 500 characters. Text a
# lays the wing along its flank; text b says how a bird's folded wing lies, from the shoulder back and down. The
# texts are Claude's.
NE_WINGS = {
    "a": ("Seen from behind its right side, it faces the upper right. Draw its near wing, the right one, much bigger: "
          "a large folded wing of brown-tan feathers lying flat along its right flank, from its shoulder at the base "
          "of its neck back to its hip, as long as its body and half as deep, its pale feather tips along the bottom "
          "edge."),
    "b": ("Seen from behind its right side, it faces the upper right. Its right wing is big and folded like a "
          "bird's: it starts at its shoulder, at the base of its neck, and lies back along its side to its hip, "
          "covering most of its right side, brown-tan on top, the long pale wing feathers pointing back toward its "
          "tail."),
    # Claude's read of those: text a drew both wings big, half spread and raised like an eagle's, in all three seeds,
    # hiding or losing the tail in two; text b's seed 1 raised a wing behind its back and turned the tail into a
    # fan of feathers, and its seed 2 folded a broad feathered wing on its right side and kept the tail, but shrank
    # the scarf to a few pixels. Text c asks for the wing folded on its side, and nothing raised or spread.
    "c": ("Seen from behind its right side, it faces the upper right. Its near wing, the right one, is folded flat "
          "against its right side and drawn on its body: a bigger brown-tan feathered wing from the base of its neck "
          "back to its hip, its long pale feathers pointing back toward its tail. Both wings stay folded down; "
          "nothing is raised or spread out."),
}
NE_WINGS_KEEP = (" Nothing hangs down the front of its chest. Keep the rest as it is: its head, neck, blue scarf, "
                 "harness, legs, tail and colours.")
NE_WINGS_DIR = TURNS / "ne_wings"


def stance() -> None:
    """The standing pictures (raw/pixellab/ostrich/stance/): Henry's five facings, and the west side the east
    side flipped, as the raptor's (anim_raptor.py stance)."""
    STANCE.mkdir(parents=True, exist_ok=True)
    twin = {"south-west": "south-east", "west": "east", "north-west": "north-east"}
    for d, src in FACINGS.items():
        facing_pic(src).save(STANCE / f"{d}.png")
    for d, src in twin.items():
        facing_pic(FACINGS[src]).transpose(Image.FLIP_LEFT_RIGHT).save(STANCE / f"{d}.png")
    print("saved", STANCE)


def ne_wings(text: str, seeds: list[int]) -> None:
    """The north-east standing picture Henry picked (NE_TRIES[1]) with a bigger near wing, by /edit-image-pixen
    (NE_WINGS[text]), a seed a generation: raw/pixellab/ostrich/ne_wings/<text>s<seed>.png."""
    from concurrent.futures import ThreadPoolExecutor
    import pl
    from run_pl import to_img
    NE_WINGS_DIR.mkdir(parents=True, exist_ok=True)
    src = NE_WINGS_DIR / "from.png"
    facing_pic(NE_TRIES[1]).save(src)
    desc = NE_WINGS[text] + NE_WINGS_KEEP
    assert len(desc) <= 500, len(desc)

    def one(seed: int) -> str:
        body = {"image": pl.b64(src), "description": desc, "no_background": True, "seed": seed}
        r = pl.post("/edit-image-pixen", body, estimate=1, tag=f"ostrich_ne_wings_{text}s{seed}")
        lr = pl.wait(r["background_job_id"])["last_response"]
        x = (lr.get("images") or [lr.get("image")])[0] if (lr.get("images") or lr.get("image")) else lr.get("image_url")
        im = to_img(x)
        im.save(NE_WINGS_DIR / f"{text}s{seed}.png")
        return f"{text}s{seed} {im.size}"
    with ThreadPoolExecutor(3) as ex:
        for line in ex.map(one, seeds):
            print(line)
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


# Claude's read of text c: seed 1 raised a wing behind its back, turned the tail into feathers and hung a long wing
# to the ground at the front; seed 2 kept the thin strip down its chest and moved the scarf into a band round its
# body; seed 3 half spread both wings. So pixen doesn't place the near wing from this angle. PixelLab's Pro Flash
# edit (/edit-image-pro-flash, method text, 6 generations), which drew the 2x2 beetle's flying legs facing east and
# north-east where pixen didn't, gets text c once.
def ne_wings_flash(text: str, seed: int = 0) -> None:
    """The north-east standing picture with a bigger near wing, by /edit-image-pro-flash (NE_WINGS[text]):
    raw/pixellab/ostrich/ne_wings/<text>f<seed>.png."""
    import pl
    from run_pl import to_img
    src = NE_WINGS_DIR / "from.png"
    body = {"image": pl.b64(src), "method": "text", "description": NE_WINGS[text] + NE_WINGS_KEEP,
            "no_background": True, "seed": seed}
    r = pl.post("/edit-image-pro-flash", body, estimate=6, tag=f"ostrich_ne_wings_{text}f{seed}")
    lr = pl.wait(r["background_job_id"])["last_response"]
    x = (lr.get("images") or [lr.get("image")])[0] if (lr.get("images") or lr.get("image")) else lr.get("image_url")
    im = to_img(x)
    im.save(NE_WINGS_DIR / f"{text}f{seed}.png")
    print(f"{text}f{seed}", im.size)
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


# Claude's read of the Pro Flash edit: it keeps the scarf, the tail and the outline, and draws a folded wing on its
# flank from the shoulder back toward the hip, pale feather tips at the back; the thin strip at the front of its
# chest is partly still there.

# Henry's thought applies to south-east's loop too (Claude's read, anim_ostrich.py r6): its standing picture stands
# with its feet planted wide, which isn't a pose of its stride, and every south-east walk starts on it (its first
# frame covers 0.85 of it) and ends elsewhere (0.60), so each loop jumps back to it. East's, passed, ends on its
# standing picture (1.00), whose legs are close together. So the south-east standing picture is drawn with its feet
# closer, by pixen, for Henry to pick (the text is Claude's).
SE_LEGS = ("It faces the lower right. It stands on its two long legs close together and straight under its hips, "
           "both feet flat on the ground side by side, a little apart. Keep the rest as it is: its head, neck, blue "
           "scarf, harness, wings, tail and colours.")
SE_LEGS_DIR = TURNS / "se_legs"


def se_legs(seeds: list[int]) -> None:
    """The south-east standing picture with its feet closer together, by /edit-image-pixen, a seed a generation:
    raw/pixellab/ostrich/se_legs/s<seed>.png."""
    from concurrent.futures import ThreadPoolExecutor
    import pl
    from run_pl import to_img
    SE_LEGS_DIR.mkdir(parents=True, exist_ok=True)
    src = SE_LEGS_DIR / "from.png"
    facing_pic(FACINGS["south-east"]).save(src)

    def one(seed: int) -> str:
        body = {"image": pl.b64(src), "description": SE_LEGS, "no_background": True, "seed": seed}
        r = pl.post("/edit-image-pixen", body, estimate=1, tag=f"ostrich_se_legs_s{seed}")
        lr = pl.wait(r["background_job_id"])["last_response"]
        x = (lr.get("images") or [lr.get("image")])[0] if (lr.get("images") or lr.get("image")) else lr.get("image_url")
        im = to_img(x)
        im.save(SE_LEGS_DIR / f"s{seed}.png")
        return f"s{seed} {im.size}"
    with ThreadPoolExecutor(3) as ex:
        for line in ex.map(one, seeds):
            print(line)
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


# Henry, of those tries: "NE retries went off the rails. we probably need to use the rotation api to do it.
# redrawing will really redraw something totally new". So north-east is turned again from pictures he passed whose
# wings show whole (Claude's read): his east, its wing folded on its flank, and his north, its wings at its sides.
# Each by PixelLab's single-image turn (/rotate, 2 generations), a seed each, and an eight-way turn from his north
# (turn_from north, 3 generations), as his north-east came from the eight-way turn from his east.
NE_ROT_DIR = TURNS / "ne_rotate"


def ne_rotate(facing: str, seeds: list[int], to: str = "north-east") -> None:
    """PixelLab's single-image turn from one of Henry's facings (FACINGS) to north-east, or asked for `to`, a seed
    each: raw/pixellab/ostrich/ne_rotate/<facing>[_to_<to>]_s<seed>.png."""
    from concurrent.futures import ThreadPoolExecutor
    import pl
    from run_pl import to_img
    NE_ROT_DIR.mkdir(parents=True, exist_ok=True)
    src = NE_ROT_DIR / f"from_{facing}.png"
    facing_pic(FACINGS[facing]).save(src)

    def one(seed: int) -> str:
        body = {"from_image": pl.b64(src),
                "image_size": {"width": CANVAS, "height": CANVAS}, "from_direction": facing,
                "to_direction": to, "from_view": "high top-down", "to_view": "high top-down", "seed": seed}
        name = facing + ("" if to == "north-east" else f"_to_{to}") + f"_s{seed}"
        r = pl.post("/rotate", body, estimate=2, tag=f"ostrich_ne_rotate_{name}")
        if r.get("background_job_id"):
            r = pl.wait(r["background_job_id"])["last_response"]
        im = to_img(r.get("image") or (r.get("images") or [None])[0])
        im.save(NE_ROT_DIR / f"{name}.png")
        return f"{name} {im.size}"
    with ThreadPoolExecutor(3) as ex:
        for line in ex.map(one, seeds):
            print(line)
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


# Claude's read of the turns. The single turns from his east (seeds 1 to 3) came back nearly side on, as the first
# did; from his north, the neck bent over and the scarf broke up. Asked for north from his east, they faced straight
# north with both wings spread; from his south-east, straight north. The eight-way turn from his north stayed facing
# north in its north-east, east and south-east. Two more eight-way turns from his east (b, c), the call his north-east
# came from: their north-east draws the near wing as a broad folded wing on its flank, but nearly side on; their
# north faces further round, with a small wing. Claude's measure, width across: his east 45 px, his north-east 33,
# his north 19; the turns' north-east 41 and 40, their north 23 and 26. So none is both on the diagonal and big-winged.
NE_TURN_TRIES = [(("rotate_from_east_b", "north-east", False), "E 8-way (b): its NE"),
                 (("rotate_from_east_c", "north-east", False), "E 8-way (c): its NE"),
                 (("rotate_from_east_b", "north", False), "E 8-way (b): its N"),
                 (("rotate_from_east_c", "north", False), "E 8-way (c): its N")] + [
    (("ne_rotate", f"east_s{s}", False), f"E single, seed {s}") for s in (1, 2, 3)] + [
    (("ne_rotate", "north_s1", False), "N single, seed 1"),
    (("ne_rotate", "east_to_north_s2", False), "E single, asked for N"),
    (("rotate_from_north", "north-east", False), "N 8-way: its NE")]
NE_TURN_PICK = 1
# Henry, of those: "E 8-way(b) looks ok" (1). So his north-east is that turn's north-east.
FACINGS["north-east"] = NE_TURN_TRIES[0][0]
WHERE["rotate_from_east_b"] = "2nd turn from your E"


def sheet_ne_turns() -> Path:
    """previews/ostrich_north_east_turns.png: Henry's east, his north-east now and his north, then each turn to
    north-east, x5."""
    return sheet_tries([("your east", FACINGS["east"]), ("north-east now (your 2)", NE_TRIES[1]),
                        ("your north", FACINGS["north"])], NE_TURN_TRIES, NE_TURN_PICK,
                       "ostrich_north_east_turns.png",
                       "1x1 ostrich: north-east standing, turned by PixelLab's rotation calls, x5.",
                       "E/N: turned from your east/north; 8-way: the eight-way turn, single: the one-picture "
                       "turn. Width across after each number.")


# The tries shown to Henry, numbered (folder, picture, flipped), with how each was made, and Claude's picks.
NE_WING_TRIES = [(("ne_wings", f"{t}s{s}", False), f"edit, text {t}, seed {s}") for t, s in
                 (("a", 1), ("a", 2), ("a", 3), ("b", 1), ("b", 2), ("c", 1), ("c", 2), ("c", 3))] + [
    (("ne_wings", "cf0", False), "Pro Flash edit, text c"),
    (("rotate1_from_south-east", "north-east", False), "single turn from your SE")]
NE_WING_PICK = 9
SE_LEG_TRIES = [(("se_legs", f"s{s}", False), f"edit, seed {s}") for s in (1, 2, 3)]
SE_LEG_PICK = 2


def sheet_tries(refs: list, tries: list, pick: int, fname: str, title: str, sub: str) -> Path:
    """A row of references (label, source), then the tries (source, how made) numbered, x5 on the ground, Claude's
    pick marked."""
    S, per_row = 5, 5
    cells = [(name, "", facing_pic(src), False) for name, src in refs] + [
        (f"{i}", how + (" (Claude's pick)" if i == pick else ""), facing_pic(src), i == pick)
        for i, (src, how) in enumerate(tries, 1)]
    cells = [(a, b, p.crop(p.getbbox()), k) for a, b, p, k in cells]
    cw = max(max(p.width for *_, p, _k in cells) * S, 250) + 20
    ch = max(p.height for *_, p, _k in cells) * S + 56
    rows = 1 + -(-len(tries) // per_row)
    out = Image.new("RGBA", (cw * per_row + 20, 76 + ch * rows + 20), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 18), ImageFont.truetype("arial.ttf", 15)
    d.text((10, 8), title, fill="white", font=font)
    d.text((10, 34), sub, fill="white", font=font)
    for n, (name, how, p, mine) in enumerate(cells):
        k = n if n < len(refs) else per_row + n - len(refs)
        x, y = 10 + (k % per_row) * cw, 70 + (k // per_row) * (ch + 10)
        d.rectangle((x, y, x + cw - 8, y + ch - 6), fill=(120, 104, 76, 255) if n < len(refs) else GROUND,
                    outline=(255, 230, 0) if mine else None, width=3)
        d.text((x + 6, y + 4), f"{name}  {p.width}x{p.height}", fill="white", font=small_font)
        d.text((x + 6, y + 22), how, fill=(255, 230, 0), font=small_font)
        out.alpha_composite(p.resize((p.width * S, p.height * S), Image.NEAREST),
                            (x + (cw - 8 - p.width * S) // 2, y + ch - 12 - p.height * S))
    path = HERE / "previews" / fname
    out.save(path)
    print(path, out.size)
    return path


def sheet_ne_wings() -> Path:
    """previews/ostrich_north_east_wings.png: Henry's east, the north-east picture now and his north, then each
    bigger-wing try, x5."""
    return sheet_tries([("your east", FACINGS["east"]), ("north-east now (your 2)", NE_TRIES[1]),
                        ("your north", FACINGS["north"])], NE_WING_TRIES, NE_WING_PICK,
                       "ostrich_north_east_wings.png",
                       "1x1 ostrich: north-east standing, asked for a bigger near wing, x5.",
                       "Top: your east, north-east now, your north. Below: the tries, numbered.")


def sheet_se_legs() -> Path:
    """previews/ostrich_south_east_legs.png: Henry's east and the south-east picture now, then each try with its
    feet closer together, x5."""
    return sheet_tries([("your east (walk passed)", FACINGS["east"]), ("south-east now", FACINGS["south-east"])],
                       SE_LEG_TRIES, SE_LEG_PICK, "ostrich_south_east_legs.png",
                       "1x1 ostrich: south-east standing, its feet closer together, x5.",
                       "Top: your east and south-east now. Below: the tries, numbered.")


def sheet_ne(tries: list | None = None, fname: str = "ostrich_north_east.png", title: str = "",
             sub: str = "") -> Path:
    """previews/ostrich_north_east.png: each north-east try (NE_TRIES) between Henry's east and north, x5, as
    the turn would show them. Or other tries, each (label, source)."""
    S = 5
    tries = tries or [(f"{i + 1}: {WHERE[t[0]]}, its {t[1]}", t) for i, t in enumerate(NE_TRIES)]
    rows = [[("east", FACINGS["east"]), ("north-east?", t), ("north", FACINGS["north"])] for _, t in tries]
    pics = [[facing_pic(s) for _, s in r] for r in rows]
    pics = [[p.crop(p.getbbox()) for p in r] for r in pics]
    cw = max(p.width for r in pics for p in r) * S + 30
    ch = max(p.height for r in pics for p in r) * S + 50
    out = Image.new("RGBA", (cw * 3 + 20, 70 + ch * len(rows)), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 18), ImageFont.truetype("arial.ttf", 15)
    d.text((10, 8), title or f"1x1 ostrich: north-east tries, each between your east and north, x{S}.", fill="white",
           font=font)
    d.text((10, 34), sub or "The middle of each row is the try; its label is where it came from.", fill="white",
           font=font)
    for i, (r, ps) in enumerate(zip(rows, pics)):
        for j, ((name, src), p) in enumerate(zip(r, ps)):
            x, y = 10 + j * cw, 66 + i * ch
            d.rectangle((x, y, x + cw - 8, y + ch - 6), fill=GROUND if j == 1 else (120, 104, 76, 255))
            d.text((x + 6, y + 4), f"{name}  {p.width}x{p.height}" if j == 1 else name, fill="white", font=small_font)
            if j == 1:
                d.text((x + 6, y + 22), tries[i][0], fill=(255, 230, 0), font=small_font)
            out.alpha_composite(p.resize((p.width * S, p.height * S), Image.NEAREST),
                                (x + (cw - 8 - p.width * S) // 2, y + ch - 12 - p.height * S))
    path = HERE / "previews" / fname
    out.save(path)
    print(path, out.size)
    return path


def turn_from(facing: str, attempt: str = "") -> None:
    """PixelLab's eight-way turn from one of Henry's facings (FACINGS), its picture as the first frame on its
    64 px canvas: raw/pixellab/ostrich/rotate_from_<facing>[_<attempt>]/, labelled as PixelLab returned them."""
    import pl
    from run_pl import to_img
    from side_masters import DIRS8
    out = TURNS / (f"rotate_from_{facing}" + (f"_{attempt}" if attempt else ""))
    out.mkdir(parents=True, exist_ok=True)
    facing_pic(FACINGS[facing]).save(out / "first_frame.png")
    body = {"first_frame": pl.b64(out / "first_frame.png"), "first_frame_direction": facing,
            "description": BODY, "no_background": True}
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag=f"ostrich_turn_from_{facing}{attempt}")
    j = pl.wait(r["background_job_id"])
    i0 = DIRS8.index(facing)
    for d, x in zip(DIRS8[i0:] + DIRS8[:i0], j["last_response"]["images"]):
        to_img(x).save(out / f"{d}.png")
    print("saved", out, "usage", r.get("usage"), j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def rotate1_from(facing: str, to: str) -> None:
    """PixelLab's single-image turn from one of Henry's facings (FACINGS) to another facing:
    raw/pixellab/ostrich/rotate1_from_<facing>/<to>.png."""
    import base64
    import io
    import pl
    from run_pl import to_img
    b = io.BytesIO()
    facing_pic(FACINGS[facing]).save(b, "PNG")
    body = {"from_image": {"type": "base64", "base64": base64.b64encode(b.getvalue()).decode(), "format": "png"},
            "image_size": {"width": CANVAS, "height": CANVAS}, "from_direction": facing, "to_direction": to,
            "from_view": "high top-down", "to_view": "high top-down"}
    r = pl.post("/rotate", body, estimate=2, tag=f"ostrich_rotate1_from_{facing}_{to}")
    if r.get("background_job_id"):
        r = pl.wait(r["background_job_id"])["last_response"]
    x = r.get("image") or (r.get("images") or [None])[0]
    out = TURNS / f"rotate1_from_{facing}"
    out.mkdir(parents=True, exist_ok=True)
    to_img(x).save(out / f"{to}.png")
    print("saved", out / f"{to}.png")
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def facing_pic(src: tuple[str, str, bool]) -> Image.Image:
    folder, name, flip = src
    im = Image.open(TURNS / folder / f"{name}.png").convert("RGBA")
    return im.transpose(Image.FLIP_LEFT_RIGHT) if flip else im


def sheet_facings() -> Path:
    """previews/ostrich_facings.png: the drawn facings picked (FACINGS), x5 on the ground, each with where it came
    from, and beneath each the others it could take (OTHERS); and previews/ostrich_facings.gif, the eight facings
    clockwise from south, the west side the east flipped."""
    S = 5
    cols = list(FACINGS)
    cells = {d: [FACINGS[d]] + OTHERS.get(d, []) for d in cols}
    pics = {d: [facing_pic(s) for s in cells[d]] for d in cols}
    crop = {d: [p.crop(p.getbbox()) for p in ps] for d, ps in pics.items()}
    cw = max(p.width for ps in crop.values() for p in ps) * S + 30
    ch = max(p.height for ps in crop.values() for p in ps) * S + 56
    rows = max(len(v) for v in cells.values())
    out = Image.new("RGBA", (cw * len(cols) + 10, 76 + ch * rows + 30), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 18), ImageFont.truetype("arial.ttf", 15)
    d.text((10, 8), f"1x1 ostrich: the drawn facings, picked from PixelLab's turns of Henry's pick ({PICK}), x{S}.",
           fill="white", font=font)
    d.text((10, 34), ("Henry's picks." if not OTHERS else "Top row: Claude's pick for each. Below: the others it "
                      "could take.") + " Flipped: a west-side picture turned round.", fill="white", font=font)
    for i, dd in enumerate(cols):
        for j, (src, p) in enumerate(zip(cells[dd], crop[dd])):
            x, y = 6 + i * cw, 70 + j * ch + (20 if j else 0)
            d.rectangle((x, y, x + cw - 8, y + ch - 6), fill=GROUND if j == 0 else (120, 104, 76, 255))
            d.text((x + 6, y + 4), f"{dd}  {p.width}x{p.height}", fill="white", font=small_font)
            d.text((x + 6, y + 22), WHERE[src[0]] + (f", its {src[1]}" if src[1] != dd else "") +
                   (" flipped" if src[2] else ""), fill=(255, 230, 0), font=small_font)
            out.alpha_composite(p.resize((p.width * S, p.height * S), Image.NEAREST),
                                (x + (cw - 8 - p.width * S) // 2, y + ch - 12 - p.height * S))
    path = HERE / "previews" / "ostrich_facings.png"
    out.save(path)
    from side_masters import DIRS8
    twin = {"south-west": "south-east", "west": "east", "north-west": "north-east"}
    frames = []
    for dd in DIRS8:
        p = facing_pic(FACINGS[twin.get(dd, dd)])
        if dd in twin:
            p = p.transpose(Image.FLIP_LEFT_RIGHT)
        f = Image.new("RGBA", (p.width * 4, p.height * 4 + 28), GROUND)
        f.alpha_composite(p.resize((p.width * 4, p.height * 4), Image.NEAREST), (0, 28))
        ImageDraw.Draw(f).text((8, 6), f"1x1 ostrich: {dd}" + (" (flipped)" if dd in twin else ""), fill="white",
                               font=small_font)
        frames.append(f.convert("RGB"))
    frames[0].save(HERE / "previews" / "ostrich_facings.gif", save_all=True, append_images=frames[1:], duration=500,
                   loop=0)
    print(path, out.size)
    return path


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
    d.text((10, 8), f"1x1 ostrich: PixelLab's turn from Henry's pick ({PICK}), x{S}.", fill="white", font=font)
    d.text((10, 34), "Straight: outline vs its own flip (raptor: 0.59 S, 0.58 N).", fill="white", font=font)
    for k, (name, p) in enumerate(pics):
        x, y = (k % 3) * cw, 70 + (k // 3) * ch
        d.rectangle((x + 4, y + 4, x + cw - 4, y + ch - 4), fill=GROUND)
        label = f"{name}  {p.width}x{p.height}"
        if name in ("south", "north"):
            label += f"  straight {symmetry(turn_dir(attempt) / f'{name}.png'):.2f}"
        d.text((x + 10, y + 8), label, fill="white", font=small_font)
        out.alpha_composite(p.resize((p.width * S, p.height * S), Image.NEAREST),
                            ((x + (cw - p.width * S) // 2), y + ch - 10 - p.height * S))
    name = f"ostrich_turn_{attempt}" if attempt else "ostrich_turn"
    out.save(HERE / "previews" / f"{name}.png")
    frames = []
    for dd in DIRS8:  # clockwise from south, each on its canvas as PixelLab returned it, x4
        p = Image.open(turn_dir(attempt) / f"{dd}.png").convert("RGBA")
        f = Image.new("RGBA", (p.width * 4, p.height * 4 + 28), GROUND)
        f.alpha_composite(p.resize((p.width * 4, p.height * 4), Image.NEAREST), (0, 28))
        ImageDraw.Draw(f).text((8, 6), f"1x1 ostrich: {dd}", fill="white", font=small_font)
        frames.append(f.convert("RGB"))
    frames[0].save(HERE / "previews" / f"{name}.gif", save_all=True, append_images=frames[1:], duration=500, loop=0)
    print(HERE / "previews" / f"{name}.png", out.size)


if __name__ == "__main__":
    cmd, args = (sys.argv[1] if len(sys.argv) > 1 else ""), sys.argv[2:]
    {"draw": lambda: draw(int(args[0]) if args else 1, *args[1:2]), "cut": lambda: cut(*args[:1]),
     "sheet": lambda: sheet(*args), "sheet_native": lambda: sheet_native(*args), "turn": lambda: turn(*args[:1]),
     "sheet_turn": lambda: sheet_turn(*args[:1]), "fetch_se": fetch_se,
     "rotate1": lambda: [rotate1(t) for t in args], "sheet_facings": sheet_facings,
     "turn_from": lambda: turn_from(*args[:2]), "rotate1_from": lambda: rotate1_from(*args[:2]), "sheet_ne": sheet_ne,
     "stance": stance, "ne_wings": lambda: ne_wings(args[0], [int(a) for a in args[1:]]),
     "ne_wings_flash": lambda: ne_wings_flash(args[0], int(args[1]) if args[1:] else 0),
     "sheet_ne_wings": sheet_ne_wings, "sheet_ne_turns": sheet_ne_turns, "sheet_se_legs": sheet_se_legs, "se_legs": lambda: se_legs([int(a) for a in args]),
     "ne_rotate": lambda: ne_rotate(args[0], [int(a) for a in args[1:] if a.isdigit()],
                                    *[a for a in args[1:2] if not a.isdigit()])}.get(cmd, lambda: print(__doc__))()
