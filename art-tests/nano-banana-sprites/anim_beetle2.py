#!/usr/bin/env python3
"""The 2x2 beetle's animations drawn from text (design/rigging.md: "Not every animation needs
a rig"). Its walk is drawn from the rig (rig_beetle2.py). Its attacks and death are drawn by
PixMiniMax from text, starting from its standing pictures, at 1 generation a facing, as the
rigged Megabeast's crystal shot and death were. The west side is mirrored in the previews.

    python anim_beetle2.py import                # the standing pictures as a PixelLab character (0.25 generations)
    python anim_beetle2.py draw KIND [DIR ...] [rN]   # KIND ranged|melee|death on the character; default 5 facings
    python anim_beetle2.py fetch                 # download the character's ZIP
    python anim_beetle2.py gif KIND              # previews/beetle2_<kind>.gif, each facing from the draw in USE
    python anim_beetle2.py fly_stance            # the flying form's standing pictures, from its turn
    python anim_beetle2.py fly_legs_text TAG DIR ...   # a flying picture's legs redrawn from LEGS_TEXT
                                                 # (TAG pixen|flash, then text number and seed: pixen2s1)
    python anim_beetle2.py fly_legs_use          # LEGS_USE's pictures into stance_fly, west side mirrored
    python anim_beetle2.py draw_fly KIND [DIR ...] [rN]   # /animate-pixminimax clips: takeoff, hover,
                                                 # air_ranged, air_melee, air_death (and melee rerolls)
    python anim_beetle2.py flight_gif            # previews/beetle2_flight.gif: take-off, flying, landing
    python anim_beetle2.py air_gif               # previews/beetle2_air.gif: the flying form's attacks and death
    python anim_beetle2.py draw_fly6 [KIND ...] [DIR ...]   # hover and the air clips again, from stance_fly6
    python anim_beetle2.py air6_gif              # previews/beetle2_air_fly6.gif: those, as air_gif
    python anim_beetle2.py flight6_gif           # previews/beetle2_flight_fly6.gif: take-off, wing beats, landing

The ground beetle's horn jab is drawn from the rig where text lost its head (rig_beetle2.py jab),
and its work, the rake, from the rig in every facing (rig_beetle2.py rake). `gif work` previews it.

Henry handed the beetle's animations to Claude (2026-12-06): "I'll let you try to manage the
animations yourself according to the learnings from the 3x3 work". The texts are Claude's,
except the ranged attack, which is Henry's: "the ranged attack should be it tips its whole body
onto its front legs, opens its wings, and shoots a spike out of its nose." He picked the lilac
wings: "Lilac (3)". The spike is a sprite of its own, so the texts leave it out.
"""
from __future__ import annotations

import sys
import time
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

import check as ck
import pl
import run_pl as P

HERE = Path(__file__).resolve().parent
UNIT, ROUTE = "beetle2", "char"
STANCE = HERE / "raw" / "pixellab" / "beetle2" / "stance"
DIRS5 = P.DIRS5

DESC = ("a stocky beetle-like beast: two smooth domed bone-white wing cases with a stripe along them and a row of "
        "small violet crystals beside the stripe; folded under the wing cases is a pair of pale lilac wings, hidden "
        "while it stands; a bone-white shield plate over its neck; a small head with one long straight bone-white "
        "horn on its nose, like a unicorn's horn. It has exactly six legs, three on each side, thick, short and "
        "stubby. Team-colour part: the stripe along its wing cases, saturated pure blue; no other blue anywhere.")
P.DESC[UNIT] = DESC
P.TEMPLATE[UNIT] = "custom"

WINGS = "a pair of thin pale lilac wings with darker violet veins"
TEXT = {
    # Henry's: tip onto the front legs, open the wings, shoot the horn. As with the crystal shot,
    # the horn vanishes and grows back, and the projectile is drawn apart.
    "ranged": ("fires its horn: it tips its whole body forward onto its front legs, its back end rising, and its two "
               f"bone-white wing cases lift open and up as {WINGS} spread wide from beneath them; the horn on its "
               "nose flashes bright and vanishes, fired, leaving its nose bare; then a new horn grows back out of its "
               "nose to full length, the wings fold away under the wing cases, the wing cases close, and the body "
               "settles back to the starting pose; legs stay planted; it stays on the same spot; no projectile, no "
               "other effects"),
    # The first east draw (Claude's read): the wing cases lift, the wings spread, the horn goes
    # and grows back, but the wings flicker white and lilac, the horn glows hot pink, and the
    # body hardly tips. So the second names each.
    "ranged_r2": ("fires its horn: it rears its back end up high, tipping its whole body forward and down onto its "
                  "front legs, its hind legs lifting off the ground; its two bone-white wing cases lift open and up, "
                  f"still showing the blue stripe, as {WINGS} spread wide from beneath them, pale lilac in every "
                  "frame; the horn on its nose glows white and vanishes, fired, leaving its nose bare; then a new "
                  "bone-white horn grows back out of its nose to full length, the wings fold away under the wing "
                  "cases, the wing cases close, and the body tips back level onto all six legs in the starting pose; "
                  "it stays on the same spot; no projectile, no other effects"),
    # The second (Claude's read): it tips forward and the wings stay lilac, but the horn fires at
    # about 45 degrees. Henry, meanwhile: "the horn should point straight horizontal in the
    # ranged attack. rigging might be needed if it won't do it on text". The horn jab (melee)
    # levelled its horn as it thrust, so the third asks for the head to lower until it is level.
    "ranged_r3": ("fires its horn: it rears its back end up, tipping its whole body forward onto its front legs, and "
                  "lowers its head so its long horn points straight ahead, level and horizontal, aimed forward like "
                  "a lance; its two bone-white wing cases lift open and up, still showing the blue stripe, as "
                  f"{WINGS} spread wide from beneath them, pale lilac in every frame; with the horn held level it "
                  "glows white and vanishes, fired straight ahead, leaving its nose bare; then a new bone-white horn "
                  "grows back out of its nose, the wings fold away under the wing cases, the wing cases close, and "
                  "the body tips back level onto all six legs, its head raised and its horn back at its starting "
                  "angle, in the starting pose; it stays on the same spot; no projectile, no other effects"),
    # The third in all five facings (Claude's read): south-east, east and north-east level the
    # horn and fire it, but facing north it grew a blue body and bat wings, its horn coming out
    # of its rear, and facing south it fired down and to the left. So those two say where the
    # head is on the picture and which way the horn points there.
    "ranged_r4_north": ("fires its horn. It is seen from behind: its back end is nearest the viewer, at the bottom "
                        "of the picture, and its head is at the top of the picture, far from the viewer. Its back "
                        "end rises, tipping its whole body forward onto its front legs; its head at the top of the "
                        "picture dips and its horn points straight ahead, level, away from the viewer, up the "
                        "picture; its two bone-white wing cases, with the blue stripe on them, lift open and up as "
                        f"{WINGS} spread wide to either side; the horn at the top glows white and vanishes, "
                        "fired, then grows back; the wings fold away under the wing cases, the wing cases close, "
                        "and it settles back onto all six legs in the starting pose; it stays on the same spot; "
                        "nothing comes out of its back end; no projectile, no other effects"),
    "ranged_r4_south": ("fires its horn. It faces the viewer: its head is nearest the viewer, at the bottom of the "
                        "picture. Its back end rises, tipping its whole body forward onto its front legs; its head "
                        "dips and its horn points straight ahead, level, toward the viewer, straight down the "
                        "picture, not to either side; its two bone-white wing cases lift open and up as "
                        f"{WINGS} spread wide to either side; the horn glows white and vanishes, fired, then "
                        "grows back; the wings fold away under the wing cases, the wing cases close, and it "
                        "settles back onto all six legs in the starting pose; it stays on the same spot; no "
                        "projectile, no other effects"),
    # Henry, on the fourth: "ranged attack south and north, the color of the inside body. it should
    # be dark grey like the others. instead one is blue and the other is white." The fifth says so,
    # and names the wings' shape, since north's came out bat-like.
    # Claude's: a jab with the horn, the Megabeast's gore made small.
    "melee": ("stabs with its horn: draws its head and body back a little, then lunges forward and thrusts its long "
              "straight horn hard straight ahead, then pulls back to the starting pose; legs stay planted; it stays "
              "on the same spot; the wing cases stay closed; no other effects"),
    # Claude's: a beetle's death, on its back with its legs in the air.
    "death": ("dies: struck hard, its six legs buckle and it collapses onto its belly, then tips over and rolls onto "
              "its back, its six legs curled up in the air, and lies still on the ground; its wing cases cracked and "
              "the violet crystals on them dark; it keeps its shape and colours; no lightning, no glow, no blood"),
}


UNDER = ("; under the raised wing cases its body is dark grey, as underneath, not blue and not white; the wing cases "
         "themselves stay bone-white with the blue stripe; the wings are long and rounded like a beetle's hind "
         "wings, not bat wings")
for _d in ("north", "south"):
    TEXT[f"ranged_r5_{_d}"] = TEXT[f"ranged_r4_{_d}"].replace(" spread wide to either side;",
                                                             " spread wide to either side" + UNDER + ";")
    assert TEXT[f"ranged_r5_{_d}"] != TEXT[f"ranged_r4_{_d}"]

# The fifth (Claude's read): dark grey under the wing cases in both, but bat-like wings in both,
# and facing north the wing cases vanished. Naming "not bat wings" seems to have brought them
# in, as naming the wings brought wings into the jab. So the sixth names only what's wanted.
UNDER6 = ("; the two bone-white wing cases, with the blue stripe, stay raised and in sight; under them its body is "
          "dark grey; the wings are long rounded ovals with fine darker violet veins, like a ladybug's hind wings")
for _d in ("north", "south"):
    TEXT[f"ranged_r6_{_d}"] = TEXT[f"ranged_r4_{_d}"].replace(" spread wide to either side;",
                                                             " spread wide to either side" + UNDER6 + ";")
    assert TEXT[f"ranged_r6_{_d}"] != TEXT[f"ranged_r4_{_d}"]

# Henry, on the sixth: "south[r6] ranged attack the shell detaches completely from the body. i'm
# allowing a couple different shell motions but detaching completely from the body looks too
# weird." Claude's read: its wing cases float above the body as two slabs, a dark gap under
# them. So the seventh hinges them at their front ends, as a ladybug's are, and the eighth
# hardly opens them: they stay on its back and part a little at the rear.
HINGE = ("its two bone-white wing cases, with the blue stripe, swing open on hinges at their front ends, just behind "
         "its head: their front ends stay joined to its body while their back ends lift and part, like a "
         "ladybug's, as")
PART = ("its two bone-white wing cases, with the blue stripe, stay lying on its back and only part a little at the "
        "rear, like a beetle's about to fly, as")
for _tag, _how in (("r7", HINGE), ("r8", PART)):
    TEXT[f"ranged_{_tag}_south"] = TEXT["ranged_r4_south"].replace("its two bone-white wing cases lift open and up as",
                                                                   _how).replace(
        " spread wide to either side;", " spread wide to either side from under them; its body under the wing cases "
        "is dark grey; the wings are long rounded ovals with fine darker violet veins, like a ladybug's hind wings;")
    assert TEXT[f"ranged_{_tag}_south"].count(_how) == 1 and "dark grey" in TEXT[f"ranged_{_tag}_south"]

# Henry, on the seventh: "ranged attack is mostly fixed. only problem is the inconsistent color of
# the horn on the south one (and the wings are maybe slightly too white)". Claude's read: facing
# south the fired horn has an orange rim and throws orange sparks, where the other facings' is
# plain white, and its wings are a whiter pink than south-east's. The ninth says both.
TEXT["ranged_r9_south"] = TEXT["ranged_r7_south"].replace(
    "a pair of thin pale lilac wings with darker violet veins", "a pair of lilac wings, a soft violet like its "
    "crystals, with darker violet veins").replace(
    "the horn glows white and vanishes, fired, then grows back", "the whole horn glows plain bright white, outlined "
    "in dark like the rest of it, and vanishes, fired, then grows back bone-white")
assert TEXT["ranged_r9_south"].count("soft violet") == 1 and "plain bright white" in TEXT["ranged_r9_south"]
# The ninth (Claude's read): the wings came out a stronger pink than the other facings' and the
# flash still had a rim, magenta now. So the tenth and eleventh (two rolls of one text) ask for
# lavender wings and a horn that turns pure white.
for _tag in ("r10", "r11"):
    TEXT[f"ranged_{_tag}_south"] = TEXT["ranged_r7_south"].replace(
        "a pair of thin pale lilac wings with darker violet veins", "a pair of light lilac wings, the soft purple "
        "of lavender flowers, with darker violet veins").replace(
        "the horn glows white and vanishes, fired, then grows back", "the horn turns pure white for a moment and "
        "vanishes, fired, then grows back bone-white")
    assert "lavender" in TEXT[f"ranged_{_tag}_south"] and "pure white" in TEXT[f"ranged_{_tag}_south"]

# Its special. Henry: "special: let's jsut do horn glows, maybe with some kind of body wiggle.
# kind of boring but I think it'll work." Facing north and south the text says where the head
# is on the picture, as the ranged attack's had to.
SPECIAL = ("uses its special power: its horn glows bright violet-white and pulses with light twice, while its whole "
           "body wiggles quickly from side to side; legs stay planted; it stays on the same spot; the wing cases "
           "stay closed; then the glow fades and it settles back into the starting pose; no projectile, no other "
           "effects")
TEXT["special"] = SPECIAL
TEXT["special_north"] = ("It is seen from behind: its back end is nearest the viewer, at the bottom of the picture, and "
                         "its head is at the top of the picture; only the tip of its horn shows, above its head at the "
                         "top of the picture; it never turns round. It " + SPECIAL.replace("its horn glows",
                                                                                          "the tip of its horn glows"))
TEXT["special_south"] = ("It faces the viewer: its head is nearest the viewer, at the bottom of the picture; it keeps "
                         "facing the viewer. It " + SPECIAL)

# Claude's measure of the first: the stripe sways 4 to 5 px facing south-east, east, north-east
# and north, but 0.4 px facing south. So south's second says which way the wiggle goes there.
TEXT["special_r2_south"] = TEXT["special_south"].replace(
    "its whole body wiggles quickly from side to side",
    "its whole body wiggles quickly from side to side, swaying left and right across the picture by a few pixels")

_DIR = [""]  # the facing being drawn, for a text written for one facing


def _body(unit: str, kind: str, mode: str, tag: str = "") -> dict:
    if unit != UNIT:
        return _orig(unit, kind, mode, tag)
    keys = (f"{kind}_{tag}_{_DIR[0]}", f"{kind}_{tag}") if tag else (f"{kind}_{_DIR[0]}",)
    text = TEXT[next(k for k in (*keys, kind) if k in TEXT)]
    return {"mode": "pixminimax", "action_description": text, "frame_count": 8, "keep_first_frame": False}


_orig, P.anim_body = P.anim_body, _body


def import_char() -> None:
    """The beetle's 8 standing pictures as a PixelLab character: every direction is supplied, so
    the import draws nothing (run_pl.py's import_se, for the beetle)."""
    if UNIT in P.ids() and ROUTE in P.ids()[UNIT]:
        print("already imported", P.ids()[UNIT][ROUTE]["character_id"])
        return
    body = {"description": DESC, "reference_image": pl.b64(STANCE / "south.png"),
            "direction_images": {d: pl.b64(STANCE / f"{d}.png") for d in P.DIRS8 if d != "south"},
            "view": "high top-down", "template_id": P.TEMPLATE[UNIT], "name": "2x2 beetle (standing pictures)",
            "no_background": True}
    r = pl.post("/create-character-v3", body, estimate=1, tag="beetle2_import")
    j = pl.wait(r["background_job_id"])
    P.update_ids(lambda d: d.setdefault(UNIT, {}).__setitem__(ROUTE, {
        "character_id": r["character_id"], "import_usage": r.get("usage"), "import_job_usage": j.get("usage"),
        "view_px": 80}))
    print("imported", r["character_id"], r.get("usage"), j.get("usage"))


def draw(kind: str, directions: list[str] | None = None, tag: str = "") -> None:
    """PixMiniMax draws one animation from text in the given facings, one facing a request,
    each starting from its standing picture."""
    import_char()
    for d in directions or DIRS5:
        _DIR[0] = d
        print(P.animate(UNIT, ROUTE, kind, "pixminimax", [d], tag=tag, start={d: STANCE / f"{d}.png"}))
    P.fetch(UNIT, ROUTE)


# Per animation: its name in the title, how many frames the last frame holds (a death lies
# still), and how many times it plays from each standing hold.
GIFS = {"ranged": ("ranged attack, tip forward, open the wings, fire the horn", 0, 1),
        "melee": ("melee, a horn jab", 0, 2),
        "work": ("work, raking with its front legs", 0, 3),
        "death": ("death", 10, 1),
        "special": ("special, the horn glows and the body wiggles", 0, 1),
        "air_ranged": ("flying ranged attack", 0, 1),
        "air_melee": ("flying melee, a horn jab", 0, 2),
        "air_death": ("flying death, burning up", 6, 1)}


# The draw in use for each animation, by facing ("*" for the rest): a reroll's tag ("" for the
# first) on the character, "clip:<tag>" for an /animate-pixminimax clip, or "rig" for the rig's
# drawing (rig_beetle2.py). Claude's picks:
# - ranged: the third text, whose horn is level when it fires; north and south from the sixth,
#   which says where the head is on the picture (the third fired from the rear facing north) and
#   that the body under the wing cases is dark grey, as in the other facings.
# - melee: the first text facing south-east and east; the rig where text lost the head.
# - the flying attacks: the first text; facing south the second, straight down the picture;
#   facing north the third, a lunge of the body with only the horn's tip showing.
# Facing south, the seventh (Claude's pick): its wing cases stay joined to the body at their front
# ends and lift in a V, as they do facing south-east to north-east. The eighth kept them on too,
# but spread flat to the sides like a cape.
# Then the tenth (Claude's pick): the fired horn plain bone-white like the horn, and lilac wings
# like the other facings'; its wing cases stay joined at the middle. The eleventh hinged them in
# a V, like the seventh, but its flash has a pink tip.
USE = {"ranged": {"*": "r3", "north": "r6", "south": "r10"},
       "melee": {"*": "", "south": "rig", "north-east": "rig", "north": "rig"},
       "death": {"*": ""},
       # Its work, Henry's pick: "Rakes with front legs". Drawn from the rig in every facing.
       "work": {"*": "rig"},
       "special": {"*": "", "south": "r2"},
       "air_ranged": {"*": "clip:", "south": "clip:r2", "north": "clip:r3"},
       "air_melee": {"*": "clip:", "south": "clip:r2", "north": "clip:r3"},
       "air_death": {"*": "clip:"}}
RIG_ACT = {"melee": "jab", "work": "rake"}


def anim_frames(kind: str, d: str, src: str, c: dict | None = None) -> list[np.ndarray]:
    if src.startswith("clip:"):
        return _frames(CLIPS / (kind + (f"_{src[5:]}" if src[5:] else "")) / d)
    if src == "rig":
        return _frames(B2 / "rig" / RIG_ACT[kind] / d)
    c = c or ck.load_char(UNIT, ROUTE)
    return c["anims"].get((ck.canon(f"{kind}_pixminimax" + (f"_{src}" if src else "")), d), [])


def gif(kind: str, use: dict | None = None, scale: int = 3, hold: int = 5, name: str = "") -> Path | None:
    """check.py's crystal_gif for the beetle: one animation in the 8 facings (or those drawn so
    far), each from the draw in USE (or `use`), the west side flipped from the east. Each play
    starts from the standing picture, held for `hold` frames, at 10 fps; a death then holds its
    last frame."""
    c = ck.load_char(UNIT, ROUTE)
    use = use or USE[kind]
    title, last, reps = GIFS[kind]
    fr, names = {}, {}
    for d in ck.DIRS:
        src = ck.MIRROR_OF.get(d, d)
        anim = anim_frames(kind, src, use.get(src, use["*"]), c)
        if not anim:
            continue
        s = np.asarray(Image.open((FLY_STANCE if kind in AIR else STANCE) / f"{src}.png").convert("RGBA"))
        if anim[0].shape[0] < s.shape[0] or anim[0].shape[1] < s.shape[1]:  # drawn on a smaller canvas: pad it
            H, W = max(anim[0].shape[0], s.shape[0]), max(anim[0].shape[1], s.shape[1])
            pad = [np.zeros((H, W, 4), np.uint8) for _ in anim]
            for p, f in zip(pad, anim):
                oy, ox = (H - f.shape[0]) // 2, (W - f.shape[1]) // 2
                p[oy:oy + f.shape[0], ox:ox + f.shape[1]] = f
            anim = pad
        ox, oy = ck._place_anim(s, anim, ends_standing=not kind.endswith("death"))
        held = np.zeros_like(anim[0])
        held[oy:oy + s.shape[0], ox:ox + s.shape[1]] = s
        seq = [held] * hold + anim * reps + [anim[-1]] * last
        fr[d] = [f[:, ::-1] for f in seq] if src != d else seq
        tag = use.get(src, use["*"])
        names[d] = (d if src == d else f"{d} ({ck.SHORT[src]} flipped)") + (f" [{tag.replace('clip:', '')}]" if tag else "")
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
    n_all = len(fr[dirs[0]])
    n = (n_all - hold - last) // reps
    for t in range(n_all):
        im = Image.new("RGB", (cols * (cw + PAD) + PAD, rows * (ch + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        k = 0 if t < hold else (t - hold) % n + 1 if t < hold + n * reps else n
        dr.text((PAD, 4), f"2x2 beetle: {title}, PixMiniMax text ([rig]: from the rig; [rN]: a later text), "
                          f"frame {k}. x{scale}, 10 fps",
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
    p = HERE / "previews" / (name or f"beetle2_{kind}.gif")
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out), "frames")
    return p


# ---------------------------------------------------------------- the flying form
# Henry's pick of the flying masters, "Lilac (3)", turned eight ways (beetle2.py turn
# fly/uni_lilac_1). Its five drawn facings are kept and the west side mirrored, as on the ground.
# Its animations are drawn by /animate-pixminimax straight from its pictures, with no character:
# that call takes a last frame, so the take-off runs from the standing picture to the flying
# one, and the wing-beat loop starts and ends on the flying picture.
B2 = HERE / "raw" / "pixellab" / "beetle2"
FLY_STANCE = B2 / "stance_fly"
CLIPS = B2 / "clips"  # /animate-pixminimax clips: <kind>[_tag]/<facing>/<k>.png
MIRROR = {"south-west": "south-east", "west": "east", "north-west": "north-east"}
SUBJECT = "a stocky bone-white beetle-like beast with one long straight unicorn horn and pale lilac wings"
GROUND_POSE = "standing on its six stubby legs on the ground, its wing cases closed and its wings folded away"
FLY_POSE = ("flying, its wing cases raised and its pale lilac wings spread wide, its six legs hanging under its "
            "body")


def fly_stance() -> None:
    FLY_STANCE.mkdir(parents=True, exist_ok=True)
    for d in DIRS5:
        Image.open(B2 / "rotate_fly" / f"{d}.png").convert("RGBA").save(FLY_STANCE / f"{d}.png")
    for d, src in MIRROR.items():
        Image.open(FLY_STANCE / f"{src}.png").transpose(Image.Transpose.FLIP_LEFT_RIGHT).save(FLY_STANCE / f"{d}.png")
    print("saved", FLY_STANCE)


# Henry, on the flying GIFs: "pretty smooth, but the south and southeast ones lost a set of
# legs". Claude's count: the turn drew four legs in every facing, against six on the ground,
# and facing south and south-east the take-off visibly drops a pair. So /edit-image-pixen,
# which keeps the picture and changes only what it's asked, adds the middle pair there. The
# four-legged pictures are kept in stance_fly_4legs.
LEGS6 = ("give it six legs: add the missing middle pair of thick stubby bone-white legs, so three legs hang under "
         "its body on each side, front, middle and hind, all the same size and colour as the others; change "
         "nothing else")


def fly_legs(directions: list[str], tag: str = "") -> None:
    """The flying picture with six legs, one facing a request (1 generation each): saved to
    clips/legs[_tag]/<d>.png to look at, then put in use by fly_legs_use."""
    out = CLIPS / ("legs" + (f"_{tag}" if tag else ""))
    out.mkdir(parents=True, exist_ok=True)
    for d in directions:
        src = (FLY_STANCE.with_name("stance_fly_4legs") if FLY_STANCE.with_name("stance_fly_4legs").exists()
               else FLY_STANCE) / f"{d}.png"
        body = {"image": pl.b64(src), "description": LEGS6, "no_background": True}
        r = pl.post("/edit-image-pixen", body, estimate=1, tag=f"beetle2_legs{tag}_{d}")
        j = pl.wait(r["background_job_id"])
        lr = j["last_response"]
        x = (lr.get("images") or [lr.get("image")])[0]
        P.to_img(x).save(out / f"{d}.png")
        print("legs", d, P.to_img(x).size, "usage", r.get("usage"), j.get("usage"))


# The legs in use (Claude's picks, from clips/legs_<tag>): facing south, pixen's second text,
# seed 1, three thick legs a side spread as on the ground, and its face back under the horn
# (Pro Flash's bunched them under it like fingers); facing south-east, Pro Flash's text, a
# front, middle and hind leg on the near side and the far front foot glimpsed; facing north,
# pixen's text, the hind pair hanging and the middle pair out to the sides, as on the ground.
# East and north-east keep the turn's legs, which Henry hasn't flagged.
# Facing east and north-east, Pro Flash's (Claude's picks): three near legs facing east, and
# three with the far front foot past the head facing north-east, as on the ground.
LEGS_USE = {"south": "pixen2s1", "south-east": "flash", "east": "flash", "north-east": "flash", "north": "pixen"}


def fly_legs_use(use: dict[str, str] | None = None) -> None:
    old = FLY_STANCE.with_name("stance_fly_4legs")
    if not old.exists():
        import shutil
        shutil.copytree(FLY_STANCE, old)
    for d in DIRS5:  # the turn's pictures, then the picks over them
        Image.open(old / f"{d}.png").convert("RGBA").save(FLY_STANCE / f"{d}.png")
    for d, tag in (use or LEGS_USE).items():
        Image.open(CLIPS / ("legs" + (f"_{tag}" if tag else "")) / f"{d}.png").convert("RGBA").save(FLY_STANCE / f"{d}.png")
    for d, s in MIRROR.items():
        Image.open(FLY_STANCE / f"{s}.png").transpose(Image.Transpose.FLIP_LEFT_RIGHT).save(FLY_STANCE / f"{d}.png")
    print("in use:", use or LEGS_USE)


# Henry, on the six-legged edits: "SW now has four legs on one side, quite scary, while N and S
# are still not fixed". Claude's read: text alone can't place legs for each facing. Facing
# south-east it put four on the near side, and the mirror carried that to south-west. Facing
# south, the two added legs sit by the head and read as mouthparts. Facing north it was never
# edited and shows two. So PixelLab's Pro Flash edit, which takes one reference picture, gets
# the ground picture of the same facing: the legs to copy, counted and placed as on the ground.
# That way the take-off keeps the legs it starts with.
LEGS_REF = ("The reference picture is this same beast standing on the ground, seen from the same side. Give the "
            "flying beast the reference's legs: the same thick stubby bone-white legs, as many of them in sight as "
            "in the reference, coming out of its body in the same places, now hanging loose under its body as it "
            "flies. Keep everything else as it is: its raised wing cases with the blue stripe, its pale lilac "
            "wings, its shell, its horn and its colours.")


def fly_legs_ref(directions: list[str], tag: str = "ref") -> None:
    """The flying picture given the ground picture's legs by /edit-image-pro-flash, with the
    ground picture as its reference: clips/legs_<tag>/<d>.png, put in use by fly_legs_use."""
    out = CLIPS / f"legs_{tag}"
    out.mkdir(parents=True, exist_ok=True)
    for d in directions:
        before = pl.gens_used()
        body = {"image": pl.b64(FLY_STANCE.with_name("stance_fly_4legs") / f"{d}.png"), "method": "reference",
                "reference_image": pl.b64(STANCE / f"{d}.png"), "description": LEGS_REF, "no_background": True}
        r = pl.post("/edit-image-pro-flash", body, estimate=2, tag=f"beetle2_legs_{tag}_{d}")
        j = pl.wait(r["background_job_id"])
        lr = j["last_response"]
        x = (lr.get("images") or [lr.get("image")])[0] if (lr.get("images") or lr.get("image")) else None
        if x is None:
            import base64, io, urllib.request
            print("keys", list(lr)[:20])
            url = lr.get("image_url") or lr.get("url")
            im = Image.open(io.BytesIO(urllib.request.urlopen(url).read())).convert("RGBA")
        else:
            im = P.to_img(x)
        im.save(out / f"{d}.png")
        print("legs", tag, d, im.size, f"cost ~{pl.gens_used() - before:.2f} generations")

# The reference edit (Claude's read) took the ground picture as a style to match, not as legs
# to copy: north came back with two legs, south-east with five in a row. So each facing gets
# its legs in words, read off the ground picture of that facing: which legs show and where.
# Facing south-east its near side is its right side.
LEGS_TEXT = {
    "north": ("seen from behind, four of its six stubby bone-white legs show, hanging loose under its body: the "
              "hind pair hangs straight down below the back end of its shell, close together, and the middle pair "
              "sticks out to the left and to the right from under the sides of its shell, a little higher up"),
    "south": ("seen from the front, its six stubby bone-white legs hang loose under its body: the front pair "
              "hangs down on either side of its head, the middle pair sticks out to the left and to the right from "
              "under the sides of its shell, and the hind pair shows further back, beyond the middle pair, higher "
              "up near the back of its body"),
    # The first south (Claude's read): pixen drew thin spidery legs, Pro Flash put the hind
    # pair on the shoulders as round knobs. So the second says how thick, and where each hangs.
    "south_2": ("seen from the front, all six of its thick stubby bone-white legs show, three on each side, as "
                "thick as its legs on the ground, hanging loose under its body: on each side, the front leg hangs "
                "down beside its head, the middle leg hangs a little further out, and the hind leg hangs furthest "
                "out, just below the edge of the wing"),
    # Henry, on the take-off again: "takeoff still isn't working. what if we do it like this:
    # create a full set of flying facings we're happy with, then do a rigged landing". So east and
    # north-east, which kept the turn's legs, get theirs read off the rig's rest pose on the ground
    # pictures too: three near legs facing east, and facing north-east the far front foot as well.
    "east": ("seen from the side, three stubby bone-white legs hang loose from its near side, spaced along its "
             "body: a front leg under its chest, a middle leg under the middle of its body and a hind leg under "
             "the back of its body; its far-side legs hang behind them, out of sight"),
    "north-east": ("three stubby bone-white legs hang loose from its near side, spaced along its body: a hind leg "
                   "under the back end of its body, nearest the viewer, a middle leg under the middle of its body "
                   "and a front leg under its front; beyond the front leg, the foot of a far-side front leg peeks "
                   "out, smaller and in shadow"),
    "south-east": ("three stubby bone-white legs hang loose from its near side, spaced along its body: a front leg "
                   "under its head, a middle leg under the middle of its body and a hind leg under the back of its "
                   "body; beyond them, the feet of its three far-side legs peek out from under the other side of its "
                   "body, smaller and in shadow"),
}
LEGS_KEEP = ("; keep everything else as it is: its raised wing cases with the blue stripe, its pale lilac wings, its "
             "shell, its horn and its colours")


def fly_legs_text(directions: list[str], tag: str = "flash") -> None:
    """The flying picture's legs redrawn by LEGS_TEXT for its facing, by /edit-image-pro-flash
    (tag "flash", 6 generations) or /edit-image-pixen (tag "pixen", 1): clips/legs_<tag>/<d>.png."""
    out = CLIPS / f"legs_{tag}"
    out.mkdir(parents=True, exist_ok=True)
    for d in directions:
        before = pl.gens_used()
        src = FLY_STANCE.with_name("stance_fly_4legs") / f"{d}.png"
        n = "".join(c for c in tag[5:].split("s")[0] if c.isdigit())  # flash2s7: text 2, seed 7
        text = LEGS_TEXT.get(f"{d}_{n}", LEGS_TEXT[d]) + LEGS_KEEP
        if tag.startswith("flash"):
            body = {"image": pl.b64(src), "method": "text", "description": text, "no_background": True,
                    "seed": int(tag.rsplit("s", 1)[-1]) if "s" in tag[5:] else 0}
            r = pl.post("/edit-image-pro-flash", body, estimate=6, tag=f"beetle2_legs_{tag}_{d}")
        else:
            body = {"image": pl.b64(src), "description": text, "no_background": True}
            if "s" in tag[5:]:
                body["seed"] = int(tag.rsplit("s", 1)[-1])
            r = pl.post("/edit-image-pixen", body, estimate=1, tag=f"beetle2_legs_{tag}_{d}")
        lr = pl.wait(r["background_job_id"])["last_response"]
        x = (lr.get("images") or [lr.get("image")])[0] if (lr.get("images") or lr.get("image")) else lr.get("image_url")
        im = P.to_img(x)
        im.save(out / f"{d}.png")
        print("legs", tag, d, im.size, f"cost ~{pl.gens_used() - before:.2f} generations")

# How high it flies, Claude's choice: the middle of its shell this many px above where it was
# standing, which lifts its hanging feet 20 px off the ground facing south-east. Measured on the
# shell, not the lowest pixel, since facing east a wing hangs lowest. The take-off rises this
# far, so it sets where the flying pictures sit against the unit's ground spot.
FLY_RISE = 26
# The take-off's canvas: room for the standing picture at the foot and the flying one above.
# PixelLab prices sizes just above 128 below those just under it.
TAKEOFF_CANVAS = (136, 144)


def _pale(a: np.ndarray) -> tuple[float, float]:
    """The middle of the bone-white shell, x and y: the centre of its pale, unsaturated pixels."""
    rgb = a[..., :3].astype(int)
    m = (a[..., 3] > 128) & (rgb.min(-1) > 170) & (rgb.max(-1) - rgb.min(-1) < 45)
    ys, xs = np.nonzero(m)
    return float(xs.mean()), float(ys.mean())


def takeoff_keys(d: str) -> tuple[Path, Path, dict]:
    """The take-off's first and last frames for one facing, on one canvas: the standing picture
    with its feet 8 px above the foot of the canvas, and the flying picture with its shell
    FLY_RISE px above the standing shell. Also where each picture went, to put the flying one
    back on the ground spot."""
    W, H = TAKEOFF_CANVAS
    g = Image.open(STANCE / f"{d}.png").convert("RGBA")
    f = Image.open(FLY_STANCE / f"{d}.png").convert("RGBA")
    g, f = g.crop(g.getbbox()), f.crop(f.getbbox())
    gx, gy = (W - g.width) // 2, H - 8 - g.height
    (pgx, pgy), (pfx, pfy) = _pale(np.asarray(g)), _pale(np.asarray(f))
    fx, fy = round(gx + pgx - pfx), round(gy + pgy - pfy - FLY_RISE)
    out = CLIPS / "takeoff" / d
    out.mkdir(parents=True, exist_ok=True)
    for name, im, x, y in (("key_ground", g, gx, gy), ("key_fly", f, fx, fy)):
        c = Image.new("RGBA", (W, H), (0, 0, 0, 0))
        c.paste(im, (x, y))
        c.save(out / f"{name}.png")
    return out / "key_ground.png", out / "key_fly.png", {"ground": (gx, gy), "fly": (fx, fy)}


CLIP_TEXT = {
    "takeoff": ("takes off: its two bone-white wing cases lift open and up, a pair of thin pale lilac wings unfold "
                "from beneath them and start to beat fast, and it lifts off the ground and rises straight up into "
                "the air, its six legs leaving the ground and hanging under its body; it rises in place, no "
                "dust, no other effects"),
    # The first east take-off (Claude's read) leapt from standing to half-airborne with its wings
    # out in frame 1, with no wing cases opening first, and added dust puffs at its feet. So the
    # second gets 12 frames and the steps in order. The dust can stay: it suits a take-off.
    "takeoff_r2": ("takes off, one step after another: first, still standing on the ground, its two bone-white "
                   "wing cases slowly lift open and up; then a pair of thin pale lilac wings unfold from beneath "
                   "them and spread wide; then the wings start to beat fast; only then does it lift off the "
                   "ground and rise slowly straight up into the air, its six legs leaving the ground and hanging "
                   "under its body; it rises in place, no other effects"),
    "hover": ("hovers in place in the air: its pale lilac wings beat fast, sweeping up and down, while its raised "
              "wing cases hold still and its body bobs gently up and down; its legs hang still; it stays on the "
              "same spot; no other effects"),
}


# The flying form's attacks and death, from its flying picture. The attacks end back on it, so
# they're drawn toward it as a last frame. Its death follows Henry's rule for fliers: "I think
# flying units will just have to burn up in the sky" (design/art.md).
CLIP_TEXT["air_ranged"] = (
    "fires its horn while flying: it tips its whole body forward and down, nose first, so its long horn points "
    "straight ahead, level and horizontal; its wings keep beating; the horn glows white and vanishes, fired "
    "straight ahead, then a new bone-white horn grows back out of its nose, and it tips back level into the "
    "starting pose; it stays on the same spot in the air; no projectile, no other effects")
CLIP_TEXT["air_melee"] = (
    "stabs with its horn while flying: draws back a little in the air, then lunges forward and thrusts its long "
    "straight horn hard straight ahead, level, then pulls back to the starting pose; its wings keep beating; it "
    "stays on the same spot in the air; no other effects")
CLIP_TEXT["air_death"] = (
    "dies in the air: struck hard, it bursts into violet flame, its wings burn away, its shell blackens and "
    "cracks, and it crumbles apart into ash and embers that scatter and fade, burning up in the sky until "
    "nothing is left; it does not fall to the ground")
# Facing north both attacks turned round to face the camera, and facing south they went down and
# to the right (Claude's read). So those two say where the head is on the picture, as the ground
# ranged attack's fourth text did.
BEHIND = ("It is seen from behind: its back end is nearest the viewer, at the bottom of the picture, and its head "
          "is at the top of the picture, far from the viewer; it keeps facing away from the viewer the whole time. ")
FRONT = ("It faces the viewer: its head is nearest the viewer, at the bottom of the picture; it keeps facing the "
         "viewer the whole time. ")
CLIP_TEXT["air_ranged_r2_north"] = BEHIND + CLIP_TEXT["air_ranged"].replace(
    "points straight ahead, level and horizontal", "points straight ahead, level, away from the viewer, up the picture")
CLIP_TEXT["air_ranged_r2_south"] = FRONT + CLIP_TEXT["air_ranged"].replace(
    "points straight ahead, level and horizontal", "points straight ahead, level, toward the viewer, straight down "
    "the picture, not to either side")
CLIP_TEXT["air_melee_r2_north"] = BEHIND + CLIP_TEXT["air_melee"].replace(
    "straight ahead, level", "straight ahead, level, away from the viewer, up the picture")
CLIP_TEXT["air_melee_r2_south"] = FRONT + CLIP_TEXT["air_melee"].replace(
    "straight ahead, level", "straight ahead, level, toward the viewer, straight down the picture, not to either "
    "side")
# Facing north both still turned round to face the camera. So the third asks for no horn
# movement there, as the Megabeast's gore facing north was a lunge of the body alone: the body
# moves, and only the horn's tip, at the top of the picture, shows.
NORTH_ONLY = ("Only the tip of its horn shows, at the top of the picture, above its head; its face is never seen, "
              "and it never turns round. ")
CLIP_TEXT["air_ranged_r3_north"] = BEHIND + NORTH_ONLY + (
    "It fires its horn while flying: its back end, at the bottom of the picture, tips up toward the viewer as it "
    "leans forward, away from the viewer; its wings keep beating; the tip of the horn at the top of the picture "
    "glows white and vanishes, fired straight ahead, away from the viewer, then grows back, and it levels out into "
    "the starting pose; it stays on the same spot in the air; no projectile, no other effects")
CLIP_TEXT["air_melee_r3_north"] = BEHIND + NORTH_ONLY + (
    "It stabs with its horn while flying: its whole body draws back a little toward the viewer, then lunges "
    "forward, away from the viewer, up the picture, and settles back into the starting pose; its wings keep "
    "beating; it stays on the same spot in the air; no other effects")
AIR = {"air_ranged": True, "air_melee": True, "air_death": False}  # does it end back on the flying picture?

# The horn jab drawn again where the first missed (Claude's read): facing north a spike grew out
# of its rear, facing north-east the horn hardly moved, and facing south it stabbed down and to
# the left. /animate-pixminimax is told the facing, "to aim attacks that way", and the text says
# where the horn goes on the picture.
JAB = ("stabs with its horn: draws its head and body back a little, then lunges forward and thrusts its long "
       "straight horn hard {where}, then pulls back to the starting pose; legs stay planted; it stays on the "
       "same spot; the wing cases stay closed; nothing grows or changes at its back end; no other effects")
CLIP_TEXT["melee_r2_north"] = JAB.format(where="straight ahead, away from the viewer, up the picture, its head "
                                         "at the top of the picture")
CLIP_TEXT["melee_r2_north-east"] = JAB.format(where="straight ahead toward the upper right of the picture, the horn "
                                              "swinging down from upright to level as it stabs")
CLIP_TEXT["melee_r2_south"] = JAB.format(where="straight ahead toward the viewer, straight down the picture, not "
                                         "to either side")
POSES = {"melee": GROUND_POSE}
FRAMES = {"takeoff_r2": 12}


def start_frame(d: str, size: int = 112) -> Path:
    """The standing picture on a bigger canvas, centred, so an attack has room to reach out
    (the character's attacks came back on 112 px too)."""
    out = CLIPS / "start" / f"{d}.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    s = Image.open(STANCE / f"{d}.png").convert("RGBA")
    c = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    c.paste(s, ((size - s.width) // 2, (size - s.height) // 2))
    c.save(out)
    return out


def pmm(kind: str, d: str, first: Path, last: Path | None, pose: str, tag: str = "") -> Path:
    """One /animate-pixminimax clip, 8 frames (or FRAMES'), all four caption fields sent so
    nothing is read off the picture. The frames go to clips/<kind>[_tag]/<d>/<k>.png."""
    key = next(k for k in (f"{kind}_{tag}_{d}", f"{kind}_{tag}", kind) if k in CLIP_TEXT)
    text = CLIP_TEXT[key]
    body = {"first_frame": pl.b64(first), "description": text, "frame_count": FRAMES.get(key, 8), "no_background": True,
            "direction": d, "view": "high top-down", "subject_description": SUBJECT, "initial_pose": pose}
    if last:
        body["last_frame"] = pl.b64(last)
    for attempt in range(60):  # wait out a full queue, as run_pl.py's animate does
        try:
            r = pl.post("/animate-pixminimax", body, estimate=2, tag=f"beetle2_{kind}{tag}_{d}")
            break
        except RuntimeError as e:
            if "HTTP 429" not in str(e) or attempt == 59:
                raise
            time.sleep(30)
    j = pl.wait(r["background_job_id"])
    out = CLIPS / (kind + (f"_{tag}" if tag else "")) / d
    out.mkdir(parents=True, exist_ok=True)
    imgs = j["last_response"]["images"]
    for k, x in enumerate(imgs[1:]):  # images[0] is the first frame, unchanged
        P.to_img(x).save(out / f"{k}.png")
    print(kind, tag, d, len(imgs) - 1, "frames, usage", r.get("usage"), j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")
    return out


def draw_fly(kind: str, directions: list[str] | None = None, tag: str = "") -> None:
    for d in directions or DIRS5:
        if kind == "takeoff":
            g, f, _ = takeoff_keys(d)
            pmm(kind, d, g, f, GROUND_POSE, tag)
        elif kind in AIR:
            pmm(kind, d, FLY_STANCE / f"{d}.png", FLY_STANCE / f"{d}.png" if AIR[kind] else None, FLY_POSE, tag)
        elif kind in POSES:  # a ground attack from the standing picture
            pmm(kind, d, start_frame(d), None, POSES[kind], tag)
        else:  # a loop: from the flying picture back to it
            pmm(kind, d, FLY_STANCE / f"{d}.png", FLY_STANCE / f"{d}.png", FLY_POSE, tag)


# The flying form drawn again from the flying pictures Henry passed ("beetle2_fly6_stance passes";
# raw/pixellab/beetle2/stance_fly6), each on the landing's 160 px canvas where the take-off
# (land_beetle2.py, played backwards) leaves it, so a clip starts where the take-off ends. The
# texts are the ones in use: south and north keep their rerolls' (r2, r3). Saved as <kind>_f6.
F6 = "f6"
F6_KINDS = ("hover", "air_ranged", "air_melee", "air_death")
for _k in F6_KINDS:
    for _d, _old in (("south", "r2"), ("north", "r3")):
        if f"{_k}_{_old}_{_d}" in CLIP_TEXT:
            CLIP_TEXT[f"{_k}_{F6}_{_d}"] = CLIP_TEXT[f"{_k}_{_old}_{_d}"]
        elif f"{_k}_r2_{_d}" in CLIP_TEXT:
            CLIP_TEXT[f"{_k}_{F6}_{_d}"] = CLIP_TEXT[f"{_k}_r2_{_d}"]


# Its special in the air (Henry, 2026-12-09: "air special and work ... we don't need the 2x2 to have
# flying work for now"): the horn glow Henry passed on the ground, its wings beating. Facing north and
# south the text says where the head is, as the air attacks' had to; facing south, which way the
# wiggle goes, as the ground special's second text did.
AIR_SPECIAL = ("uses its special power while flying: its horn glows bright violet-white and pulses with light twice, "
               "while its whole body wiggles quickly from side to side; its wings keep beating; it stays on the "
               "same spot in the air; then the glow fades and it settles back into the starting pose; no "
               "projectile, no other effects")
CLIP_TEXT["air_special"] = AIR_SPECIAL
CLIP_TEXT[f"air_special_{F6}_north"] = BEHIND + NORTH_ONLY + "It " + AIR_SPECIAL.replace(
    "its horn glows", "the tip of its horn glows")
CLIP_TEXT[f"air_special_{F6}_south"] = FRONT + "It " + AIR_SPECIAL.replace(
    "its whole body wiggles quickly from side to side",
    "its whole body wiggles quickly from side to side, swaying left and right across the picture by a few pixels")
AIR["air_special"] = True
F6_KINDS = F6_KINDS + ("air_special",)
GIFS["air_special"] = ("flying special, the horn glows and the body wiggles", 0, 1)


def fly6_gif(kind: str, scale: int = 2, hold: int = 5) -> Path:
    """previews/beetle2_<kind>.gif: one of the flying form's f6 clips in the 8 facings (the west side
    flipped), each play from the flying picture held `hold` frames, at 10 fps."""
    title, last, reps = GIFS[kind]
    fr, names = {}, {}
    for d in ck.DIRS:
        src = MIRROR.get(d, d)
        if not (CLIPS / f"{kind}_{F6}" / src / "0.png").exists():
            continue
        fly = np.asarray(Image.open(fly6_frame(src)).convert("RGBA"))
        clip = _frames(CLIPS / f"{kind}_{F6}" / src)
        seq = [fly] * hold + clip * reps + [clip[-1]] * last
        fr[d] = [f[:, ::-1] for f in seq] if src != d else seq
        names[d] = d if src == d else f"{d} ({ck.SHORT[src]} flipped)"
    dirs = list(fr)
    n = min(len(s) for s in fr.values())
    H, W = fr[dirs[0]][0].shape[:2]
    cols, TOP, PAD = 4, 22, 6
    rows = -(-len(dirs) // cols)
    cw, ch = W * scale, H * scale + TOP
    big = ck.soldier.font(15)
    out = []
    for t in range(n):
        im = Image.new("RGB", (cols * (cw + PAD) + PAD, rows * (ch + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((PAD, 4), f"2x2 beetle, {title}, PixMiniMax from text. x{scale}, 10 fps", fill=(240, 240, 240), font=big)
        for i, dd in enumerate(dirs):
            x0, y0 = PAD + (i % cols) * (cw + PAD), 26 + PAD + (i // cols) * (ch + PAD)
            dr.text((x0 + 2, y0 + 2), names[dd], fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.GROUND)
            b = ck.up(fr[dd][t], scale)
            im.paste(b, (x0, y0 + TOP), b)
        out.append(im)
    p = HERE / "previews" / f"beetle2_{kind}.gif"
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, n, "frames")
    return p


def fly6_frame(d: str) -> Path:
    """The passed flying picture facing d on the landing's canvas: clips/start_fly6/<d>.png."""
    import land_beetle2 as L
    out = CLIPS / "start_fly6" / f"{d}.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    L.fly_picture(d).save(out)
    return out


def draw_fly6(kinds: list[str] | None = None, directions: list[str] | None = None) -> None:
    for kind in kinds or F6_KINDS:
        for d in directions or DIRS5:
            first = fly6_frame(d)
            pmm(kind, d, first, first if kind == "hover" or AIR.get(kind) else None, FLY_POSE, F6)


def _frames(folder: Path) -> list[np.ndarray]:
    return [np.asarray(Image.open(folder / f"{k}.png").convert("RGBA")) for k in range(40)
            if (folder / f"{k}.png").exists()]


def _put(canvas_hw: tuple[int, int], a: np.ndarray, x: int, y: int) -> np.ndarray:
    """a pasted onto an empty canvas at (x, y), clipped to it."""
    H, W = canvas_hw
    out = np.zeros((H, W, 4), np.uint8)
    h, w = a.shape[:2]
    x0, y0, x1, y1 = max(x, 0), max(y, 0), min(x + w, W), min(y + h, H)
    if x1 > x0 and y1 > y0:
        out[y0:y1, x0:x1] = a[y0 - y:y1 - y, x0 - x:x1 - x]
    return out


# The flying draws in use (Claude's pick): the second take-off, whose wing cases open before it
# lifts, though it still lifts in two frames, and the first wing-beat loop.
USE_FLY = {"takeoff": "r2", "hover": ""}


def flight(d: str, tag: dict | None = None, loops: int = 3, hold: int = 5) -> tuple[list[np.ndarray], list[str]]:
    """One facing's flight on the take-off canvas, with what each frame is: standing, the
    take-off, the wing-beat loop, the landing (the take-off backwards) and standing again."""
    tag = tag if tag is not None else USE_FLY
    tk = CLIPS / ("takeoff" + (f"_{tag['takeoff']}" if tag.get("takeoff") else "")) / d
    hv = CLIPS / ("hover" + (f"_{tag['hover']}" if tag.get("hover") else "")) / d
    up_, hover = _frames(tk), _frames(hv)
    ground = np.asarray(Image.open(CLIPS / "takeoff" / d / "key_ground.png").convert("RGBA"))
    fly_key = np.asarray(Image.open(CLIPS / "takeoff" / d / "key_fly.png").convert("RGBA"))
    HW = ground.shape[:2]
    seq, what = [ground] * hold, ["standing"] * hold
    seq += up_; what += [f"take-off {k + 1}" for k in range(len(up_))]
    if hover:  # where the flying picture sits in the loop, put where the take-off ends
        f = np.asarray(Image.open(FLY_STANCE / f"{d}.png").convert("RGBA"))
        x0, y0, x1, y1 = Image.fromarray(f).getbbox()
        crop = f[y0:y1, x0:x1]
        ox, oy = ck._fit(crop, [hover[-1]])
        kx, ky, _, _ = Image.fromarray(fly_key).getbbox()
        placed = [_put(HW, h, kx - ox, ky - oy) for h in hover]
        seq += placed * loops; what += [f"flying {k + 1}" for k in range(len(placed))] * loops
    elif up_:
        seq += [fly_key] * 8; what += ["flying (key)"] * 8
    seq += up_[::-1]; what += [f"landing {k + 1}" for k in range(len(up_))]
    seq += [ground] * hold; what += ["standing"] * hold
    return seq, what


def fly_set_sheet(scale: int = 3, name: str = "beetle2_fly_set.png") -> Path:
    """previews/beetle2_fly_set.png: the flying pictures in the 8 facings under the standing ones,
    at 3x, then both at 1x on the ground colour, each flying picture's legs named."""
    from PIL import ImageFont
    font, small = ImageFont.truetype("arial.ttf", 18), ImageFont.truetype("arial.ttf", 15)
    how = {"pixen": "legs: pixen, from text", "pixen2s1": "legs: pixen, from text", "flash": "legs: Pro Flash, from text"}
    crop = lambda p: (lambda im: im.crop(im.getbbox()))(Image.open(p).convert("RGBA"))
    g = {d: crop(STANCE / f"{d}.png") for d in ck.DIRS}
    f = {d: crop(FLY_STANCE / f"{d}.png") for d in ck.DIRS}
    cw = max(im.width for im in [*g.values(), *f.values()]) * scale + 16
    gh, fh = max(im.height for im in g.values()) * scale, max(im.height for im in f.values()) * scale
    low = max(im.height for im in f.values()) + 16
    top = 60
    out = Image.new("RGBA", (cw * 8, top + 26 + gh + 20 + fh + 46 + low + 10), (60, 60, 70, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 6), "The 2x2 beetle's flying set: each facing's flying picture under its standing one, x3, then both at x1. "
                     "Its legs read off the standing picture of that facing.", fill="white", font=font)
    dr.text((10, 32), "Wings, wing cases and body from the lilac turn (Henry's \"Lilac (3)\"); the west side is the east "
                      "side mirrored.", fill="white", font=font)
    for i, d in enumerate(ck.DIRS):
        x = i * cw
        src = MIRROR.get(d, d)
        dr.text((x + 8, top), d, fill="yellow", font=font)
        out.alpha_composite(g[d].resize((g[d].width * scale, g[d].height * scale), Image.NEAREST),
                            (x + (cw - g[d].width * scale) // 2, top + 26 + gh - g[d].height * scale))
        y = top + 26 + gh + 20
        out.alpha_composite(f[d].resize((f[d].width * scale, f[d].height * scale), Image.NEAREST),
                            (x + (cw - f[d].width * scale) // 2, y + fh - f[d].height * scale))
        note = ("mirrored" if src != d else how.get(LEGS_USE.get(d, ""), "legs: the turn's"))
        dr.text((x + 8, y + fh + 6), note, fill=(200, 200, 160), font=small)
        y += fh + 40
        out.paste(ck.GROUND, (x + 6, y, x + cw - 6, y + low))
        out.alpha_composite(g[d], (x + cw // 2 - g[d].width - 4, y + low - 4 - g[d].height))
        out.alpha_composite(f[d], (x + cw // 2 + 4, y + 4))
    path = HERE / "previews" / name
    out.save(path)
    print(path, out.size)
    return path

def flight_gif(tag: dict | None = None, scale: int = 3, name: str = "beetle2_flight.gif") -> Path:
    """The flight in the 8 facings (or those drawn so far), the west side flipped, at 10 fps."""
    fr, names, whats = {}, {}, None
    for d in ck.DIRS:
        src = MIRROR.get(d, d)
        tk = (tag if tag is not None else USE_FLY).get("takeoff")
        if not (CLIPS / ("takeoff" + (f"_{tk}" if tk else "")) / src / "0.png").exists():
            continue
        seq, what = flight(src, tag)
        fr[d] = [f[:, ::-1] for f in seq] if src != d else seq
        names[d] = d if src == d else f"{d} ({ck.SHORT[src]} flipped)"
        whats = whats or what
    dirs = list(fr)
    n = min(len(s) for s in fr.values())
    H, W = fr[dirs[0]][0].shape[:2]
    cols, TOP, PAD = min(4, len(dirs)), 22, 6
    rows = -(-len(dirs) // cols)
    cw, ch = W * scale, H * scale + TOP
    big = ck.soldier.font(15)
    out = []
    for t in range(n):
        im = Image.new("RGB", (cols * (cw + PAD) + PAD, rows * (ch + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((PAD, 4), f"2x2 beetle: take-off, flying, landing (take-off backwards). PixMiniMax. {whats[t]}. "
                          f"x{scale}, 10 fps", fill=(240, 240, 240), font=big)
        for i, dd in enumerate(dirs):
            x0, y0 = PAD + (i % cols) * (cw + PAD), 26 + PAD + (i // cols) * (ch + PAD)
            dr.text((x0 + 2, y0 + 2), names[dd], fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.GROUND)
            b = ck.up(fr[dd][t], scale)
            im.paste(b, (x0, y0 + TOP), b)
        out.append(im)
    p = HERE / "previews" / name
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, n, "frames")
    return p


USE_F6 = {k: {"*": f"clip:{F6}"} for k in F6_KINDS}


def air_gif(scale: int = 3, name: str = "beetle2_air.gif", use: dict | None = None, note: str = "") -> Path:
    """The flying form in action, in the 8 facings (the west side flipped), at 10 fps: wing
    beats, its ranged attack, wing beats, its horn jab twice, wing beats, then it burns up. All
    are drawn from the same flying picture on one canvas, so they line up as drawn."""
    acts = [("flying", "hover", 1), ("ranged attack", "air_ranged", 1), ("flying", "hover", 1),
            ("horn jab", "air_melee", 2), ("flying", "hover", 1), ("death, burning up", "air_death", 1)]
    fr, names, whats = {}, {}, []
    for d in ck.DIRS:
        src = MIRROR.get(d, d)
        seq, what = [], []
        for title, kind, reps in acts:
            uses = use or USE
            u = uses.get(kind, {"*": "clip:"})
            f = anim_frames(kind, src, u.get(src, u["*"])) if kind in uses else _frames(CLIPS / kind / src)
            seq += f * reps
            what += [title] * (len(f) * reps)
        if not seq:
            continue
        seq += [np.zeros_like(seq[0])] * 6
        what += ["gone"] * 6
        fr[d] = [f[:, ::-1] for f in seq] if src != d else seq
        names[d] = d if src == d else f"{d} ({ck.SHORT[src]} flipped)"
        whats = whats or what
    dirs = list(fr)
    n = min(len(s) for s in fr.values())
    H, W = fr[dirs[0]][0].shape[:2]
    cols, TOP, PAD = 4, 22, 6
    rows = -(-len(dirs) // cols)
    cw, ch = W * scale, H * scale + TOP
    big = ck.soldier.font(15)
    out = []
    for t in range(n):
        im = Image.new("RGB", (cols * (cw + PAD) + PAD, rows * (ch + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((PAD, 4), f"2x2 beetle flying, PixMiniMax{note}: {whats[t]}. x{scale}, 10 fps", fill=(240, 240, 240),
                font=big)
        for i, dd in enumerate(dirs):
            x0, y0 = PAD + (i % cols) * (cw + PAD), 26 + PAD + (i // cols) * (ch + PAD)
            dr.text((x0 + 2, y0 + 2), names[dd], fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.GROUND)
            b = ck.up(fr[dd][t], scale)
            im.paste(b, (x0, y0 + TOP), b)
        out.append(im)
    p = HERE / "previews" / name
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, n, "frames")
    return p


def flight6_gif(scale: int = 2, loops: int = 3, name: str = "beetle2_flight_fly6.gif") -> Path:
    """The flight from the passed flying pictures, in the 8 facings (the west side flipped), at
    10 fps: standing, the take-off (the landing backwards), the wing-beat loop, the landing,
    standing. All on the landing's canvas, so they line up as drawn."""
    import land_beetle2 as L
    fr, names, whats = {}, {}, None
    for d in ck.DIRS:
        src = MIRROR.get(d, d)
        if not (CLIPS / f"hover_{F6}" / src / "0.png").exists():
            continue
        land = [np.asarray(im) for im in L.drawn(src)]
        ground = np.asarray(L.ground_picture(src))
        hover = _frames(CLIPS / f"hover_{F6}" / src)
        seq = [ground] * 5 + land[::-1] + hover * loops + land + [ground] * 5
        what = (["standing"] * 5 + [f"take-off {k + 1}" for k in range(len(land))]
                + [f"flying {k + 1}" for k in range(len(hover))] * loops
                + [f"landing {k + 1}" for k in range(len(land))] + ["standing"] * 5)
        fr[d] = [f[:, ::-1] for f in seq] if src != d else seq
        names[d] = d if src == d else f"{d} ({ck.SHORT[src]} flipped)"
        whats = whats or what
    dirs = list(fr)
    n = min(len(s) for s in fr.values())
    H, W = fr[dirs[0]][0].shape[:2]
    cols, TOP, PAD = 4, 22, 6
    rows = -(-len(dirs) // cols)
    cw, ch = W * scale, H * scale + TOP
    big = ck.soldier.font(15)
    out = []
    for t in range(n):
        im = Image.new("RGB", (cols * (cw + PAD) + PAD, rows * (ch + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((PAD, 4), f"2x2 beetle from the passed flying pictures: {whats[t]}. The take-off is the landing "
                          f"backwards; the wing beats are PixMiniMax. x{scale}, 10 fps", fill=(240, 240, 240), font=big)
        for i, dd in enumerate(dirs):
            x0, y0 = PAD + (i % cols) * (cw + PAD), 26 + PAD + (i // cols) * (ch + PAD)
            dr.text((x0 + 2, y0 + 2), names[dd], fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.GROUND)
            b = ck.up(fr[dd][t], scale)
            im.paste(b, (x0, y0 + TOP), b)
        out.append(im)
    p = HERE / "previews" / name
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, n, "frames")
    return p


TAGS = tuple(f"r{i}" for i in range(2, 20))  # reroll tags, told apart from facings on the command line


if __name__ == "__main__":
    cmd, args = (sys.argv[1], sys.argv[2:]) if len(sys.argv) > 1 else ("", [])
    {"import": import_char,
     "draw": lambda: draw(args[0], [a for a in args[1:] if a not in TAGS], next((a for a in args[1:] if a in TAGS), "")),
     "fetch": lambda: P.fetch(UNIT, ROUTE), "fly_stance": fly_stance, "flight_gif": flight_gif, "air_gif": air_gif,
     "fly_legs": lambda: fly_legs([a for a in args if a not in TAGS], next((a for a in args if a in TAGS), "")),
     "fly_legs_use": lambda: fly_legs_use(),
     "fly_legs_text": lambda: fly_legs_text([a for a in args if a in ck.DIRS], next((a for a in args if a not in ck.DIRS), "flash")),
     "fly_legs_ref": lambda: fly_legs_ref([a for a in args if a not in TAGS and not a.startswith("ref")],
                                          next((a for a in args if a.startswith("ref")), "ref")),
     "draw_fly": lambda: draw_fly(args[0], [a for a in args[1:] if a not in TAGS],
                                  next((a for a in args[1:] if a in TAGS), "")),
     "fly_set": fly_set_sheet,
     "draw_fly6": lambda: draw_fly6([a for a in args if a in F6_KINDS] or None, [a for a in args if a in ck.DIRS] or None),
     "air6_gif": lambda: air_gif(2, "beetle2_air_fly6.gif", USE_F6, " from the passed flying pictures"),
     "fly6_gif": lambda: fly6_gif(args[0]),
     "flight6_gif": flight6_gif,
     "gif": lambda: gif(args[0])}.get(cmd, lambda: print(__doc__))()
