#!/usr/bin/env python3
"""The 4x4 sauropod: the dinosaur set's biggest unit (design/art.md, "A dinosaur skin set").

Henry, 2026-12-09, of the set's five units: the 4x4 "the sauropod"; of the set, "Harness, no riders" and "1 skin,
2 gear" (main colour 1 its hide, main colour 2 its harness and weapons' casings, the team colour a band); of its
ranged attack, "4x4 dual rocket launchers on like a big harness". Asked how it should look (2026-12-12), he picked,
of Claude's options: "Brachiosaurus" (its neck raised high like a giraffe's, front legs longer than its hind legs,
a short tail, so it fits a square picture best), a "Neck band" for the team colour, "Twin pods on its back" (two
box launchers side by side on a saddle frame over its shoulders, tubes angled forward and up) and a "Mossy
grey-green" hide as drawn.

So, Claude's text for it:

- exactly four legs, thick and pillar-like, the front ones longer, its back sloping down to its hips;
- the head small, mouth closed, small eyes and no expression, as the raptor's, the ostrich's and the pterosaur's
  picks were asked for;
- the hide a dull grey-green, not saturated, so the team mask finds only the band (check.team_mask);
- the harness and the launchers' casings dark reddish-brown, the set's gear colour, so their colour regions part
  from the hide (sheets.py finds them by colour), the tubes' mouths black;
- the band saturated pure blue, the one blue on it.

The route is the ostrich's and the pterosaur's: masters drawn with Henry's nb-pixel in the beetles' recipe (the
text ending in a 1-pixel dark outline), shown as drawn, never cut smaller (Henry, of the ostrich's: "the resizing
process doesn't work"). Henry picks one, then PixelLab's eight-way turn for him to judge. That turn takes pictures
up to TURN_MAX px (design/art.md, "What to check early"), so the sheet marks which masters fit it.

    python sauropod.py draw N [ROUND]      # nb-pixel draws N masters standing toward the lower right, in ROUND's
                                           # text at its hint (ROUNDS; default g48)
    python sauropod.py edit N ROUND        # Nano Banana draws N of s48_1 with a new gear (EDITS: ev two splayed
                                           # pods, eb one big launcher, es pods on its sides, er the same with
                                           # v48_3 as image 2), s48_1 as image 1
    python sauropod.py cut [ROUND]         # each cut by mixels.py on its own pixel, as drawn
    python sauropod.py turn [ATTEMPT]      # PixelLab's eight-way turn from Henry's pick (PICK), facing PICK_FACING
    python sauropod.py sheet_turn [ATTEMPT]  # previews/sauropod_turn[_ATTEMPT].png and .gif: the eight facings
    python sauropod.py rotate1 [TO] [ATTEMPT]  # PixelLab's single-image turn of the pick to one facing (south)
    python sauropod.py front_of N          # Nano Banana draws N souths from the pick (FRONT_OF), then cut
    python sauropod.py sheet_souths        # previews/sauropod_souths.png: every south, with how straight it is
    python sauropod.py sheet [N=NOTE..]    # previews/sauropod_masters.png: every master that came out AT_SIZE px
                                           # across, as drawn, beside the set's and the beetles' units

nb-pixel goes through side_masters.py's shim, which counts each call against this test's Nano Banana budget
(gen.py).
"""
from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

from side_masters import NB_PIXEL, shim

HERE = Path(__file__).resolve().parent
RAW = HERE / "raw" / "sauropod"
OUT = HERE / "work" / "sauropod"

BODY = ("a Brachiosaurus, a giant long-necked sauropod dinosaur. Its very long thick neck rises steeply upward, "
        "like a giraffe's, to a small head with a low rounded bony crest over its nostrils. Its front legs are "
        "longer than its hind legs, so its back slopes down from its high shoulders to its hips. Four thick "
        "pillar-like legs with round elephant-like feet, and a short thick tapering tail. Realistic dinosaur "
        "proportions: small eyes; its mouth is closed and it has no expression, a serious, realistic animal, not a "
        "cartoon character. It has exactly four legs. Its skin is a dull mossy grey-green, not saturated: darker "
        "along its back, paler on its belly and throat. It wears a big dark reddish-brown leather harness: broad "
        "straps around its chest and belly holding a saddle frame over its shoulders, which carries two box-shaped "
        "rocket launcher pods side by side on its back, their casings the same dark reddish-brown as the harness, "
        "each with a grid of round black rocket tubes pointing forward and up. Team-colour part: a broad band "
        "painted saturated pure blue around the base of its neck; no other blue anywhere.")
POSE = ("Standing still, facing toward the lower right, so its face, its chest, its right side and its right legs "
        "are seen, its long neck raised high, its short tail out behind it to the upper left. All four feet on the "
        "ground.")
# The beetles', the raptor's, the ostrich's and the pterosaur's recipe (ostrich.py VIEW).
VIEW = ("Seen from a high three-quarter overhead view, 1-pixel dark outline. One character, nothing else: no shadow, "
        "no ground, no text.")
GRID = "48x48"
# Henry, of the first round: "can we make it a little bigger? g48_1 has weird resizing artifacts or something in
# the demo btw. Also, it looks a little too simple? i think it should get a tiny more texture to match the
# raptor?" So the texture rounds (t...) add TEXTURE to the body text, and ask at bigger hints: nb-pixel's hint is
# only words in its text, and the first round came out on a pixel of 10 raw px whatever the hint (about 90 px
# across), but g48_1 on 5 (188 px) with twice the detail. The raptor's texture is partly its cut: drawn about
# 90 px across and cut to 43 by mixels.py, which packs its shading close.
TEXTURE = ("Its skin is rough and wrinkled like an elephant's, with fine scale marks and darker mottled patches, "
           "drawn with detailed shading.")
# Henry, of the texture round: "these all look super garbled. something has gone wrong with the pipeline. i
# wouldn't use image-to-image if that's what you're doing ... it only needed very slightly more texture. a
# generation with one more shade of green on it would probably have done the trick. maybe ask for a slightly
# different color." Every call was text only (raw/calls.jsonl), the first round's pipeline; the texture text drew
# on a pixel of 5 raw px, mottled in the raw pictures themselves (Claude's read). So the green rounds go back to
# the first round's text at its 48x48 hint, which drew on 10, with the hide asked in four tones of a slightly
# different green, one more than the first round's back, side and belly (Claude's two greens, for Henry to pick).
HIDE = ("Its skin is a dull mossy grey-green, not saturated: darker along its back, paler on its belly and "
        "throat.")
GREEN_HIDES = {
    "s48": ("Its skin is a dull sage green, not saturated, shaded in four tones of green: darkest along its back, "
            "its main sage green on its sides and legs, a lighter green lower down, and pale grey-green on its belly "
            "and throat."),
    "m48": ("Its skin is a dull moss green, a little warmer and yellower than sage, not saturated, shaded in four "
            "tones of green: darkest along its back, its main moss green on its sides and legs, a lighter green "
            "lower down, and pale yellow-green on its belly and throat."),
}
# How big a 4x4 stands (Claude's numbers): its footprint is 128 px; the Megabeast, the beetles' 3x3, stands 78 to
# 96 px across, and the pterosaur, the set's 3x3 flier, flies in cells of 117 by 128. A master counts as drawn at
# size if the bigger of its width and height came out AT_SIZE px, and only those are shown (up to 220 since
# g48_1 came out 195 high on a pixel of 5).
AT_SIZE = (80, 220)
# The biggest picture PixelLab's single-image turn takes (design/art.md, "What to check early").
TURN_MAX = 128
# Masters mixels.py read on the wrong pixel, cut on the one read by eye instead (Claude's read). None now:
# g48_1, cut on 10 at first, is drawn on 5, as mixels.py read it; on 10 it came out with the artifacts Henry saw.
PIXEL: dict[str, float] = {}
# A master drawn bigger than the turn takes is also cut by mixels.py (as the raptor was) to CUT px on its bigger
# side, shown beside it for Henry (Claude's number: a little bigger than the first round's 84 to 96, and inside
# TURN_MAX).
CUT = 120
# The other units, standing (or flying) facing south-east, for size: (name, unit, set, row key).
REFS = [("3x3 Megabeast", "megabeast", "beetles", "stand"), ("2x2 raptor", "raptor", "dinosaurs", "stand"),
        ("3x3 pterosaur flying", "pterosaur_air", "dinosaurs", "fly")]
GROUND = (146, 124, 88, 255)

# Henry, of the green round: "i like s48_1's body. the launchers and harness need work. they turned into tiny
# launchers and a saddle bag. the launchers should be larger and one should point slightly right while the other
# points slightly left. it will be ideal if the missiles from the left launcher can go behind its neck when we
# animate them. otherwise we could just go for one big launcher if it makes things work better". So two gears in
# place of GEAR (Claude's text): the pods big and splayed in a V, the one on its left side angled to its left, so
# its rockets leave past the far side of its neck; or one big launcher. Each says what it isn't (no bags), since
# s48_1's gear came out a saddle bag.
GEAR = ("It wears a big dark reddish-brown leather harness: broad straps around its chest and belly holding a saddle "
        "frame over its shoulders, which carries two box-shaped rocket launcher pods side by side on its back, their "
        "casings the same dark reddish-brown as the harness, each with a grid of round black rocket tubes pointing "
        "forward and up. ")
GEAR_SPLAY = ("It wears a sturdy dark reddish-brown leather harness: broad straps around its chest and belly holding a "
              "flat saddle frame over its shoulders, with no bags or packs. The frame carries two LARGE box-shaped "
              "rocket launcher pods, one on each side of its back, each as big as its whole head and neck base, their "
              "casings the same dark reddish-brown as the harness, each with a big grid of round black rocket tubes on "
              "its front face. The two pods splay apart in a V: the pod on its right side points forward and a little "
              "to its right, the pod on its left side points forward and a little to its left, past the far side of "
              "its neck, both tilted up. ")
GEAR_ONE = ("It wears a sturdy dark reddish-brown leather harness: broad straps around its chest and belly holding a "
            "flat saddle frame over its shoulders, with no bags or packs. The frame carries one LARGE box-shaped rocket "
            "launcher, as wide as its back and as tall as its neck is thick, its casing the same dark reddish-brown as "
            "the harness, with a big grid of round black rocket tubes, three rows of four, on its front face, pointing "
            "forward and up past its neck. ")
SAGE = BODY.replace(HIDE, GREEN_HIDES["s48"])
assert HIDE in BODY and GEAR in BODY
# The same gears asked of s48_1 itself as image 1, as the pterosaur's fronts were drawn from its master
# (pterosaur.py FRONT_OF), so its body stays. One of each at first, labelled, since Henry had said of the texture
# round "i wouldn't use image-to-image"; he meant it as a guess at that round's trouble: "I'm not against
# imagine-to-image when it works".
EDIT_OF = ("Crisp 16-bit pixel art game sprite on a flat magenta background: image 1 is a sage-green Brachiosaurus "
           "standing toward the lower right, seen from above. Draw the exact same dinosaur, at the same size and in "
           "the same place, with the same body, legs, neck, head, tail, blue neck band, colours, pixel size and 1-pixel "
           "dark outline as image 1. Change only its gear: remove the saddle bag and the two small grey boxes. {gear}{ref}"
           "One character, nothing else: no shadow, no ground, no text.")
# Henry, of the gear round, of v48_1 to v48_3's pods hanging on its sides: "this style of launcher will be best I
# think. not only does it avoid the behind-the-neck problem, it also contrasts more with the triceratops. can we do
# that on the body I liked". So s48_1 edited again with GEAR_SIDES (Claude's text, from what v48's came out as), by
# text alone (es) or with v48_3 as image 2 to show the launchers (er).
GEAR_SIDES = ("It wears a sturdy dark reddish-brown leather harness: broad straps around its chest and over its "
              "shoulders, with no bags, packs or saddle on its back. Hanging from the harness low on each side of its "
              "body, just behind its front legs, is one LARGE box-shaped rocket launcher pod, like panniers: one on its "
              "right side and one on its left side. Each pod is as long as its chest is deep, its casing the same dark "
              "reddish-brown as the harness, with a grid of round black rocket tubes on its front face, pointing "
              "straight forward. ")
EDIT_REF = ("Image 2 shows the kind of rocket launchers wanted: copy only its launchers' shape and where they hang, "
            "not its dinosaur. ")
# Each edit: (its gear, the pictures after s48_1).
EDITS = {"ev": (GEAR_SPLAY, []), "eb": (GEAR_ONE, []), "es": (GEAR_SIDES, []), "er": (GEAR_SIDES, ["v48_3"])}
assert HIDE in BODY
# Each round: (nb-pixel's hint, the body text).
ROUNDS = {"g48": ("48x48", BODY), "g64": ("64x64", BODY), "g32": ("32x32", BODY),
          "t96": ("96x96", f"{BODY} {TEXTURE}"), "t80": ("80x80", f"{BODY} {TEXTURE}"),
          **{r: ("48x48", BODY.replace(HIDE, h)) for r, h in GREEN_HIDES.items()},
          "v48": ("48x48", SAGE.replace(GEAR, GEAR_SPLAY)), "b48": ("48x48", SAGE.replace(GEAR, GEAR_ONE)),
          **{r: ("from s48_1", None) for r in EDITS}}


def draw(n: int, pre: str = "g48") -> None:
    """nb-pixel draws n masters in a round's text at its hint: work/sauropod/<round>_<i>.png (ROUNDS), its raw
    picture in raw/sauropod, then each cut by cut_one."""
    import mixels
    env = {**os.environ, "PATH": f"{shim()}{os.pathsep}{os.environ['PATH']}"}
    RAW.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    grid, body = ROUNDS[pre]
    text = f"{body} {POSE} {VIEW}"
    i = 0
    for _ in range(n):
        i += 1
        while (OUT / f"{pre}_{i}.png").exists():
            i += 1
        stem = f"{pre}_{i}"
        cmd = [sys.executable, str(NB_PIXEL), "generate", text, "--grid-hint", grid,
               "--pad", "0", "--keep-raw", str(RAW / f"{stem}.jpg"), "-o", str(OUT / f"{stem}.png"), "--json"]
        r = subprocess.run(cmd, env=env, capture_output=True, text=True)
        if r.returncode == 0:
            cut_one(stem)
        else:
            print(stem, r.returncode, (r.stdout or "")[-300:], (r.stderr or "")[-300:], flush=True)


def edit_of(n: int, pre: str) -> None:
    """Nano Banana draws n of s48_1 with a new gear (EDITS[pre], in EDIT_OF), s48_1's raw picture as image 1 and
    any of EDITS' pictures after it: raw/sauropod/<pre>_<i>.png, then each cut by cut_one."""
    import gen
    OUT.mkdir(parents=True, exist_ok=True)
    for _ in range(n):
        i = 1
        while list(RAW.glob(f"{pre}_{i}.*")) or (OUT / f"{pre}_{i}.png").exists():
            i += 1
        gear, refs = EDITS[pre]
        meta = gen.generate(EDIT_OF.format(gear=gear, ref=EDIT_REF if refs else ""), RAW / f"{pre}_{i}.png",
                            inputs=[RAW / "s48_1.jpg", *(next(RAW.glob(f"{r}.*")) for r in refs)],
                            tag=f"sauropod_{pre}_{i}")
        cut_one(f"{pre}_{i}", Path(meta["out"]))


def stems(pre: str) -> list[str]:
    return [p.stem for p in sorted(OUT.glob(f"{pre}_[0-9]*.png"), key=lambda p: int(p.stem.split("_")[1]))
            if p.stem.count("_") == 1]


def cut_one(s: str, raw: Path | None = None) -> None:
    """One master cut by mixels.py from its raw picture on its own pixel: work/sauropod/<s>.png; if it's bigger
    than TURN_MAX, also cut to CUT px on its bigger side: work/sauropod/<s>_c<CUT>.png."""
    import mixels
    raw = raw or next(RAW.glob(f"{s}.*"))
    r = mixels.extract(raw, pixel=PIXEL.get(s))
    r["sprite"].save(OUT / f"{s}.png")
    w, h = r["sprite"].size
    line = f"{s}: pixel {r['pixel']:.2f}, {w}x{h}"
    if max(w, h) > TURN_MAX:
        c = mixels.extract(raw, width=round(CUT * w / max(w, h)))["sprite"]
        c.save(OUT / f"{s}_c{CUT}.png")
        line += f"; cut to {c.size[0]}x{c.size[1]}"
    print(line, flush=True)


def cut(pre: str = "") -> None:
    """Each master (of a round, or of every round) cut by cut_one."""
    for p in ([pre] if pre else list(ROUNDS)):
        for s in stems(p):
            cut_one(s)


def ref(unit: str, set_: str, key: str) -> Image.Image:
    import beam_raptor as B
    s, m = B.sheet(unit, set_)
    f = B.cell(s, m, m[key]["row"] + B.FACINGS.index("SE"), 0)
    im = Image.fromarray(f)
    return im.crop(im.getbbox())


def sheet(*notes: str) -> Path:
    """Every master, of every round, whose bigger side came out AT_SIZE px, as drawn at x2 on the ground, each
    marked if it fits PixelLab's turn (TURN_MAX), beside the beetles' Megabeast, the set's raptor and its
    pterosaur flying, at x2, with its note (STEM=NOTE). only=A,B shows only the masters whose names start with
    one of those; out=NAME writes previews/NAME.png."""
    S, per_row = 2, 4
    note = dict((a.split("=", 1) + [""])[:2] for a in notes)
    only = [o for o in note.pop("only", "").split(",") if o]
    name = note.pop("out", "sauropod_masters")

    def crop(p: Path) -> Image.Image:
        im = Image.open(p).convert("RGBA")
        return im.crop(im.getbbox())
    every = [(s, crop(OUT / f"{s}.png")) for pre in ROUNDS for s in stems(pre)]
    picks = [(s, im) for s, im in every if AT_SIZE[0] <= max(im.size) <= AT_SIZE[1]
             and (not only or any(s == o or s.startswith(o + "_") for o in only))]
    shown = []
    for s, im in picks:
        shown.append((s, im))
        if (OUT / f"{s}_c{CUT}.png").exists():
            shown.append((f"{s}_c{CUT}", crop(OUT / f"{s}_c{CUT}.png")))
    refs = [(name, ref(*r)) for name, *r in REFS]
    cells = shown + refs
    cw = max(im.width for _, im in cells) * S + 30
    ch = max(im.height for _, im in cells) * S + 64
    rows = -(-len(cells) // per_row)
    out = Image.new("RGBA", (max(per_row * cw + 20, 1320), 70 + rows * ch), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 20), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 8), f"The 4x4 sauropod, drawn at size: each master whose bigger side came out {AT_SIZE[0]} to "
           f"{AT_SIZE[1]} px, as drawn, x{S}. Not resampled.", fill="white", font=font)
    d.text((10, 36), f"Green: fits PixelLab's {TURN_MAX} px turn. Last, for size: the 3x3 Megabeast and the 2x2 "
           "raptor standing, and the 3x3 pterosaur flying, facing south-east.", fill="white", font=font)
    for n, (s, im) in enumerate(cells):
        x, y = 10 + (n % per_row) * cw, 70 + (n // per_row) * ch
        d.rectangle((x, y, x + cw - 10, y + ch - 6), fill=GROUND)
        hint = next((g for r, (g, _) in ROUNDS.items() if s.startswith(r + "_")), "")
        fits = max(im.size) <= TURN_MAX
        label = f"{s}: {im.width}x{im.height}" + (" (cut by mixels)" if s.endswith(f"_c{CUT}") else
                                                  f" (hint {hint})" if hint else "")
        d.text((x + 6, y + 4), label, fill=((120, 255, 120) if fits and hint else "white"), font=small_font)
        d.text((x + 6, y + 24), note.get(s, "") or ("" if fits or not hint else f"over {TURN_MAX} px"),
               fill=(255, 230, 0), font=small_font)
        out.alpha_composite(im.resize((im.width * S, im.height * S), Image.NEAREST),
                            (x + 10, y + ch - 14 - im.height * S))
    path = HERE / "previews" / f"{name}.png"
    out.save(path)
    print(path, out.size, [(s, im.size) for s, im in picks], "not shown:",
          [(s, im.size) for s, im in every if (s, im) not in picks])
    return path


# Henry, of es_1 and es_2: "es_1". It faces south-east (Claude's read): its chest, the near pod's tubes and the pale
# front of its neck face the lower right, its head in profile a little more to the east. The turn is the raptor's
# (raptor.py turn): PixelLab's eight-way turn from the pick as drawn, on a square canvas its feet 85% down. Its
# 102x108 fits TURN_MAX; its text is short, the pick as drawn (Claude's text).
PICK = "es_1"
PICK_FACING = "south-east"
CANVAS = TURN_MAX
TURN_TEXT = ("A Brachiosaurus, a giant long-necked sauropod dinosaur, standing: its long neck raised high, a small "
             "head, front legs longer than its hind legs, four thick pillar legs, a curling tail. Dull sage-green skin, "
             "darker on its back, a pale belly and throat; a blue band round the base of its neck. A dark "
             "reddish-brown leather harness of straps over its shoulders and round its chest, holding one big "
             "box-shaped rocket launcher pod on each side of its body, hanging low behind its front legs, the tubes "
             "on each pod's front face pointing forward. Pixel art, 1-pixel dark outline.")
TURNS = HERE / "raw" / "pixellab" / "sauropod"


def turn_dir(attempt: str = "") -> Path:
    return TURNS / (f"rotate_{PICK}" + (f"_{attempt}" if attempt else ""))


def turn(attempt: str = "") -> None:
    """PixelLab's eight-way turn from the pick (work/sauropod/PICK.png, as drawn), facing PICK_FACING:
    raw/pixellab/sauropod/rotate_<PICK>[_<attempt>]/<facing>.png."""
    import pl
    from run_pl import to_img
    from side_masters import DIRS8
    out = turn_dir(attempt)
    im = Image.open(OUT / f"{PICK}.png").convert("RGBA")
    im = im.crop(im.getbbox())
    canvas = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    canvas.paste(im, ((CANVAS - im.width) // 2, max(0, round(0.85 * CANVAS) - im.height)))
    out.mkdir(parents=True, exist_ok=True)
    canvas.save(out / "first_frame.png")
    body = {"first_frame": pl.b64(out / "first_frame.png"), "first_frame_direction": PICK_FACING,
            "description": TURN_TEXT, "no_background": True}
    r = pl.post("/generate-8-rotations-v3", body, estimate=3, tag=f"sauropod_turn_{PICK}{attempt}")
    j = pl.wait(r["background_job_id"])
    i0 = DIRS8.index(PICK_FACING)
    for d, x in zip(DIRS8[i0:] + DIRS8[:i0], j["last_response"]["images"]):
        to_img(x).save(out / f"{d}.png")
    print("saved", out, "usage", r.get("usage"), j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def sheet_turn(attempt: str = "") -> None:
    """previews/sauropod_turn[_<attempt>].png: the eight facings clockwise from south, as PixelLab labelled them,
    x3 on the ground, then the pick; south and north with how straight they face (beetle2.py's symmetry). And a
    GIF stepping clockwise through them."""
    from beetle2 import symmetry
    from side_masters import DIRS8
    S = 3
    pics = [(d, Image.open(turn_dir(attempt) / f"{d}.png").convert("RGBA")) for d in DIRS8]
    pics = [(d, im.crop(im.getbbox())) for d, im in pics]
    im = Image.open(OUT / f"{PICK}.png").convert("RGBA")
    pics.append((f"the pick, {PICK}", im.crop(im.getbbox())))
    cw = max(p.width for _, p in pics) * S + 30
    ch = max(p.height for _, p in pics) * S + 50
    out = Image.new("RGBA", (cw * 3, 70 + ch * 3), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 18), ImageFont.truetype("arial.ttf", 16)
    d.text((10, 8), f"4x4 sauropod: PixelLab's turn from Henry's pick ({PICK}, facing {PICK_FACING}), x{S}.",
           fill="white", font=font)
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
    name = f"sauropod_turn_{attempt}" if attempt else "sauropod_turn"
    out.save(HERE / "previews" / f"{name}.png")
    frames = []
    for dd in DIRS8:  # clockwise from south, each on its canvas as PixelLab returned it, x3
        p = Image.open(turn_dir(attempt) / f"{dd}.png").convert("RGBA")
        f = Image.new("RGBA", (p.width * 3, p.height * 3 + 28), GROUND)
        f.alpha_composite(p.resize((p.width * 3, p.height * 3), Image.NEAREST), (0, 28))
        ImageDraw.Draw(f).text((8, 6), f"4x4 sauropod: {dd}", fill="white", font=small_font)
        frames.append(f.convert("RGB"))
    frames[0].save(HERE / "previews" / f"{name}.gif", save_all=True, append_images=frames[1:], duration=500, loop=0)
    print(HERE / "previews" / f"{name}.png", out.size)


# Henry, of the turn: "i think south is angled too far west, that's the only problem I saw. IDK how rocket launchers
# work so tube grids on the back didn't bother me." So south alone is redrawn, two ways (Claude's choice, for Henry
# to pick, as the Dinosaur's crooked facings were fixed, design/sprite-sheets.md "Facings"): PixelLab's single-image
# turn from es_1 as it stands on the turn's canvas to south (rotate1), and Nano Banana given es_1 as image 1 and
# asked to turn it toward the viewer (front_of), cut by mixels.py.
FRONT_OF = ("Crisp 16-bit pixel art game sprite on a flat magenta background: image 1 is a sage-green Brachiosaurus "
            "standing toward the lower right, seen from above. Draw the exact same dinosaur, at the same size, with the "
            "same body, legs, neck, head, tail, blue neck band, harness, rocket pods, colours, pixel size and 1-pixel "
            "dark outline as image 1, now turned to face straight toward the viewer: its face and chest toward the "
            "viewer, its long neck rising straight up in the middle of the picture, its two front legs side by side "
            "and its body behind them, one rocket pod hanging on each side of its body, left and right, their tubes "
            "toward the viewer, its tail behind it. Symmetrical, facing exactly south. One character, nothing else: no "
            "shadow, no ground, no text.")


def rotate1(to: str = "south", attempt: str = "") -> None:
    """PixelLab's single-image turn from the pick as it stands on the turn's canvas, from PICK_FACING to one facing
    (ostrich.py rotate1): raw/pixellab/sauropod/rotate1_<PICK>/<to>[_<attempt>].png."""
    import base64
    import pl
    from run_pl import to_img
    src = turn_dir() / "first_frame.png"
    body = {"from_image": {"type": "base64", "base64": base64.b64encode(src.read_bytes()).decode(), "format": "png"},
            "image_size": {"width": CANVAS, "height": CANVAS}, "from_direction": PICK_FACING, "to_direction": to,
            "from_view": "high top-down", "to_view": "high top-down"}
    r = pl.post("/rotate", body, estimate=2, tag=f"sauropod_rotate1_{PICK}_{to}{attempt}")
    if r.get("background_job_id"):
        r = pl.wait(r["background_job_id"])["last_response"]
    x = r.get("image") or (r.get("images") or [None])[0]
    out = TURNS / f"rotate1_{PICK}"
    out.mkdir(parents=True, exist_ok=True)
    to_img(x).save(out / f"{to}{'_' + attempt if attempt else ''}.png")
    print("saved", out, f"PixelLab used so far: ~{pl.gens_used():.0f} of {pl.allowed():.0f}")


def front_of(n: int) -> None:
    """Nano Banana draws n souths from the pick's raw picture (FRONT_OF): raw/sauropod/so_<i>.png, cut by
    cut_one to work/sauropod/so_<i>.png."""
    import gen
    OUT.mkdir(parents=True, exist_ok=True)
    for _ in range(n):
        i = 1
        while list(RAW.glob(f"so_{i}.*")):
            i += 1
        meta = gen.generate(FRONT_OF, RAW / f"so_{i}.png", inputs=[next(RAW.glob(f"{PICK}.*"))],
                            tag=f"sauropod_so_{i}")
        cut_one(f"so_{i}", Path(meta["out"]))


def sheet_souths() -> Path:
    """previews/sauropod_souths.png: every south (the turn's, rotate1's and front_of's), x3 on the ground, with how
    straight each is (beetle2.py's symmetry: its outline against its own flip), beside the turn's south-east."""
    from beetle2 import symmetry
    S = 3
    paths = [("the turn's south", turn_dir() / "south.png")]
    paths += [(f"PixelLab rotate: {p.stem}", p) for p in sorted((TURNS / f"rotate1_{PICK}").glob("south*.png"))]
    paths += [(f"Nano Banana: {p.stem}", p) for p in sorted(OUT.glob("so_[0-9]*.png"))
              if p.stem.count("_") == 1]
    pics = []
    for name, p in paths:
        im = Image.open(p).convert("RGBA")
        pics.append((f"{name}  straight {symmetry(p):.2f}", im.crop(im.getbbox())))
    se = Image.open(turn_dir() / "south-east.png").convert("RGBA")
    pics.append(("the turn's south-east", se.crop(se.getbbox())))
    per_row = 4
    cw = max(p.width for _, p in pics) * S + 30
    ch = max(p.height for _, p in pics) * S + 50
    rows = -(-len(pics) // per_row)
    out = Image.new("RGBA", (max(cw * per_row, 900), 70 + ch * rows), (60, 60, 70, 255))
    d = ImageDraw.Draw(out)
    font, small_font = ImageFont.truetype("arial.ttf", 18), ImageFont.truetype("arial.ttf", 15)
    d.text((10, 8), f"4x4 sauropod: souths redrawn from {PICK}, x{S}.", fill="white", font=font)
    d.text((10, 34), "Straight: outline vs its own flip, 1 is perfect (2x2 beetle 0.76).", fill="white", font=font)
    for k, (name, p) in enumerate(pics):
        x, y = (k % per_row) * cw, 70 + (k // per_row) * ch
        d.rectangle((x + 4, y + 4, x + cw - 4, y + ch - 4), fill=GROUND)
        d.text((x + 10, y + 8), name, fill="white", font=small_font)
        out.alpha_composite(p.resize((p.width * S, p.height * S), Image.NEAREST),
                            ((x + (cw - p.width * S) // 2), y + ch - 10 - p.height * S))
    path = HERE / "previews" / "sauropod_souths.png"
    out.save(path)
    print(path, out.size, [n for n, _ in pics])
    return path


if __name__ == "__main__":
    cmd, args = (sys.argv[1], sys.argv[2:]) if len(sys.argv) > 1 else ("", [])
    if cmd == "draw":
        draw(int(args[0]), *args[1:])
    elif cmd == "edit":
        edit_of(int(args[0]), args[1])
    elif cmd == "turn":
        turn(*args)
    elif cmd == "sheet_turn":
        sheet_turn(*args)
    elif cmd == "rotate1":
        rotate1(*args)
    elif cmd == "front_of":
        front_of(int(args[0]))
    elif cmd == "sheet_souths":
        sheet_souths()
    elif cmd == "cut":
        cut(*args)
    elif cmd == "sheet":
        sheet(*args)
    else:
        print(__doc__)
