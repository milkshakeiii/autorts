#!/usr/bin/env python3
"""The 2x2 raptor's animations. Its standing pictures are PixelLab's turn from Henry's pick, real_se_8
(raptor.py turn); Henry, of the eight facings: "They pass". It walks on two legs, so its walk is PixelLab's own
walking template, as the scout's and the 1x1 beetle's are (anim_beetle1.py); design/rigging.md keeps the rig for
gaits the template gets wrong.

    python anim_raptor.py stance             # the standing pictures: five facings as turned, the west side mirrored
    python anim_raptor.py import             # the standing pictures as a PixelLab character
    python anim_raptor.py walk [DIR ...] [rN] [text]  # PixelLab's walking template; default the 5 facings; rN a
                                             # reroll beside the first; text PixMiniMax from MOTION, FACES's words first
    python anim_raptor.py compare [KIND] DIR rN..  # previews/raptor_<kind>_<DIR>.gif: that facing's draws side by
                                             # side, walks by default ("first" for the first), each with how
                                             # straight it faces
    python anim_raptor.py draw KIND.. [DIR ..] [rN]  # PixMiniMax from TEXT (melee, death, ranged, special, work),
                                             # each facing from its
                                             # standing picture, 1 generation a facing; kinds side by side
    python anim_raptor.py fetch              # download the character's ZIP
    python anim_raptor.py gif KIND           # previews/raptor_<kind>.gif, all eight facings, the west side mirrored
    python anim_raptor.py team KIND          # the team colour's pixels in each facing's frames (does it flicker?)
    python anim_raptor.py lift [KIND]        # how high each frame's feet leave the ground; the game's in-air frames
    python anim_raptor.py hand [STYLE ..]    # previews/raptor_hand.gif: facing south-east, each kind as drawn and
                                             # with the hand outlined (outline); with STYLES, raptor_hand_sizes.gif
"""
from __future__ import annotations

import re
import sys
import threading
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage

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
# Henry, of the walk: "south is not walking into the camera, it isn't south. other than that they pass". On the
# 1x1 beetle the template's rerolls kept turning it, and a walk from text that said how it faces held (anim_beetle1.py
# WALKS: r7). So south is drawn again both ways: r2 and r3 the template, r4 and r5 from text with FACES's words.
# The text leaves the tail out: facing south it should hide behind the body, and what the text names may appear.
FACES = {"south": ("It faces the viewer straight on and walks straight toward the viewer, down the picture, and keeps "
                   "facing the viewer: its face, chest and belly stay toward the viewer, its two legs step toward the "
                   "viewer one after the other, and it never turns to either side. ")}
SOUTH_MOTION = ("It walks on its two legs with even steps, legs alternating, its body level and its head steady, the "
                "katana held still in its hand.")
WALKS = {"": "template", "r2": "template, reroll", "r3": "template, reroll", "r4": "text", "r5": "text"}
_DIR = threading.local()  # the facing being drawn, for FACES

# Henry, of the walk with r4 facing south and the first south walk facing south-east: "They pass".
# The attacks and the death are drawn by PixMiniMax from text, each facing from its standing picture, as the beetles'
# were (design/rigging.md: "Not every animation needs a rig"). Facing north and south the text first says where it
# faces (anim_beetle1.py's FACES), since text loses the head where the picture hides it. The texts are Claude's.
ACT_FACES = {"north": "It is seen from behind: its back is toward the viewer and it faces away, up the picture; it "
                      "never turns round. It ",
             "south": "It faces the viewer, down the picture, and keeps facing the viewer. It "}
STILL = "its feet stay planted; it stays on the same spot; no projectile, no other effects"
TEXT = {
    "melee": ("slashes with its katana: it raises the katana high over its shoulder, then swings it down hard in a "
              "fast diagonal slash in front of it, the way it faces, then brings it back to the starting pose; the "
              "blade keeps its length and shape all the way; " + STILL),
    "death": ("dies: struck hard, it staggers back and drops the katana, its legs buckle and it falls over onto its "
              "side, and lies still on the ground; it keeps its shape and colours; no blood, no glow, no lightning"),
    # Claude's read of the first death: facing south-east, east and north-east it bled, a big red blob facing
    # north-east, though the text said "no blood": what the text names may appear, "not" or no (design/rigging.md).
    # So it's drawn again naming no wound and no blood (r2).
    "death_r2": ("dies: it staggers back and lets the katana fall from its hand, its legs buckle and it falls over "
                 "onto its side, and lies still on the ground; it keeps its shape and its colours"),
    # Henry, of the ranged attack's laser eyes: "Colored by the secondary color choice, but note that the beam itself
    # should not appear in the animation", then "Actually maybe taking the team color is the best because those are
    # brighter colors". So the beam is a projectile sprite of its own, in the team colour (a projectile's mask marks
    # the team band, design/sprite-format.md), and the text names no beam, laser or light: what the text names may
    # appear, "not" or no (design/rigging.md). It aims its head and its head jolts as it fires.
    "ranged": ("stares down its target: it lowers its head and pushes it forward, the way it faces, narrowing its "
               "eyes, and holds it there, its head jolting back a little twice, then lifts its head back to the "
               "starting pose; the katana stays held still in its hand; " + STILL),
    # Claude's read of the first: facing south it drew a small flame by its chest, and in the other facings the head
    # hardly moved. So r2 thrusts the head harder, and leaves out STILL's "no projectile, no other effects", since
    # what the text names may appear.
    "ranged_r2": ("glares at its target: it thrusts its head forward and down hard, the way it faces, its neck "
                  "stretched out, holds it there a moment, then its head snaps back up in two quick jerks, and it "
                  "lifts its head back to the starting pose; the katana stays held still in its hand; its feet stay "
                  "planted; it stays on the same spot"),
    # Claude's read of r2: the head thrusts 6 to 8 px facing south-east, east, north-east and north (Claude's
    # measure; the first's 2 to 6) with no flame, but facing south it turned side on. So south is drawn again (r3),
    # its glare aimed at the viewer and never turning.
    "ranged_r3": ("glares at its target in front of it, toward the viewer, and never turns to either side: it ducks "
                  "its head down and forward toward the viewer, holds it there a moment, then its head snaps back up "
                  "in two quick jerks, and it lifts its head back to the starting pose; the katana stays held still "
                  "in its hand; its feet stay planted; it stays on the same spot"),
    # Henry, of the ranged attack: "ranged NE needs a second look, he does an odd double-take". Claude's read of
    # north-east's r2: the head thrusts out, snaps upright, thrusts out again and snaps upright again, r2's "two
    # quick jerks". So r4 and r5 (the same text twice) thrust once, hold, and come back in one smooth motion.
    "ranged_r4": ("glares at its target: it thrusts its head forward and down hard, the way it faces, its neck "
                  "stretched out, and holds it there, steady, then lifts its head back to the starting pose in one "
                  "smooth motion; the katana stays held still in its hand; its feet stay planted; it stays on the "
                  "same spot"),
    # Henry, asked what its special is: "War cry".
    "special": ("roars a war cry: it throws its head back with its jaws wide open and roars, the katana raised high "
                "in its hand and its tail lifting, holds it a moment, then closes its mouth and comes back to the "
                "starting pose; " + STILL),
    # Claude's read of the first: facing north it turned its head round, an eye and the open mouth showing on its
    # back. So north is drawn again (r2) saying where the head is and which way the jaws point, as the 2x2 beetle's
    # ranged attack needed ("its head is at the top of the picture, far from the viewer").
    "special_r2": ("roars a war cry: its head stays at the top of the picture, far from the viewer, and it throws its "
                   "head back and up, its open jaws pointing up the picture and away from the viewer, and roars, the "
                   "katana raised high in its hand and its tail lifting, holds it a moment, then closes its mouth and "
                   "comes back to the starting pose; " + STILL),
    # Claude's read of r2: facing north it still turned its head, an eye and the open mouth showing. Naming the jaws
    # and the roar calls the face up, so north's r3 names only what shows from behind.
    "special_r3": ("tips its head back and up, only the back of its head showing, raises the katana high in its "
                   "hand and its tail lifts, holds it a moment, then comes back to the starting pose; " + STILL),
    # The jump crosses a one-tile cliff, made in place while the game moves the unit (design/sprite-format.md).
    # The two-legged test units, the scout and the Dinosaur, jumped from text like this, and both passed Henry's eye
    # (run_pl.py JUMP; design/sprite-sheets.md, "Jumps across a one-tile cliff"). The text is Claude's.
    "jump": ("jumps in place: crouches low on its two legs, springs up high with its legs tucked under it, then "
             "lands and straightens up back to the starting pose; the katana stays held in its hand; the blade "
             "keeps its length and shape all the way; it stays on the same spot"),
    # Claude's read of the first: facing south the katana shrinks to a stub in the air (frames 4 to 6), and comes
    # back on landing. So south is drawn again twice (r2, r3), the katana held upright in its hand the whole time.
    "jump_r2": ("jumps in place: crouches low on its two legs, springs up high with its legs tucked under it, then "
                "lands and straightens up back to the starting pose; all the way through it holds the katana upright "
                "in its hand, the whole long blade showing, never shorter; it stays on the same spot"),
    # Henry, asked how it works (building, gathering, repairing): "Chops with the katana".
    "work": ("chops with its katana: it raises the katana and chops down hard at the ground just in front of its "
             "feet, raises it again and chops a second time, two short hard chops, then returns to the starting "
             "pose; the blade keeps its length and shape all the way; " + STILL),
}
TEXT["ranged_r5"] = TEXT["ranged_r4"]  # a reroll
TEXT["jump_r3"] = TEXT["jump_r2"]  # a reroll


def _body(unit: str, kind: str, mode: str, tag: str = "") -> dict:
    if unit != UNIT or mode != "pixminimax":
        return _orig(unit, kind, mode, tag)
    d = getattr(_DIR, "d", "")
    if kind == "walk":
        text = FACES[d] + SOUTH_MOTION if d in FACES else P.MOTION[UNIT]
    else:
        text = ACT_FACES.get(d, "") + TEXT.get(f"{kind}_{tag}", TEXT[kind])
    return {"mode": "pixminimax", "action_description": text, "frame_count": 8, "keep_first_frame": False}


_orig, P.anim_body = P.anim_body, _body
# Claude's pick of south's five walks (compare south ...), for Henry to judge: r4, from text. Straight on average
# (Claude's measure, standing 0.62): r2 0.65, r4 0.63, r5 0.61, r3 0.55, the first 0.49. Claude's read of the frames:
# r4 keeps its face, chest and katana toward the viewer in most of them; r2 turns a little in some, and r5 swings
# its tail and katana from side to side.
# The death: r2 in every facing, which bleeds nowhere (Claude's measure: no red pixels, against 314 in the first's
# north-east) and falls and lies still in all five (Claude's read).
# The ranged attack: r2, and r3 facing south, which ducks its head 7 px toward the viewer and keeps facing it
# (Claude's measure: 0.58 straight, standing 0.62). The special: the first, and r3 facing north, which shows only the
# back of its head (Claude's read). These are Claude's picks, for Henry to judge.
# Henry, of these: "ranged NE needs a second look, he does an odd double-take. i'll pass the rest". Claude's read of
# north-east's redraws (compare ranged north-east r2 r4 r5): r5 thrusts its head forward and down once, holds it,
# and lifts it back in one motion onto the standing picture (Claude's measure: 0.79 on it); r4 hardly moves its head
# and ends with its tail stretched out (0.62). Claude's pick, r5; Henry: "r5 passes".
# The jump: the first, and r3 facing south (compare jump south first r2 r3). Claude's read: r2 and r3 keep the whole
# katana. r3 rises 13 px over four frames in the air (Claude's measure, lift), near the other facings' 13 to 17; r2
# hops 12 px for three. Facing north the lowest pixel lifts 5 px, but that's the tail, which hangs below the feet
# there; the feet clear the ground by about 8 (Claude's read). Claude's picks; Henry: "it passes".
USE = {"walk": {"*": "", "south": "r4"}, "melee": {"*": ""}, "death": {"*": "r2"},
       "ranged": {"*": "r2", "south": "r3", "north-east": "r5"},
       "special": {"*": "", "north": "r3"}, "work": {"*": ""}, "jump": {"*": "", "south": "r3"}}
# A facing that plays another facing's draw. Henry, after the south walk: "honestly I think that south can become
# southeast. the southeast one is more like east". So the first south walk plays facing south-east (and, mirrored,
# south-west), from south-east's standing picture.
DRAWN_AS = {"walk": {"south-east": ("south", "")}}
GIFS = {"walk": ("walk, PixelLab's walking template", 0, 3), "melee": ("melee, the katana", 0, 2),
        "death": ("death", 10, 1), "ranged": ("ranged, the eyes (the beam is drawn apart)", 0, 2),
        "special": ("special, a war cry", 0, 2), "work": ("work, chopping with the katana", 0, 2),
        "jump": ("jump, in place (the game moves it)", 0, 2)}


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


def walk(directions: list[str] | None = None, tag: str = "", mode: str = "pixminimax-walking") -> None:
    """PixelLab's walking template (run_pl.py's pixminimax-walking); with mode pixminimax, PixMiniMax from text
    (FACES's words, then the walk). A tag (rN) draws a reroll beside the first."""
    import_char()
    for d in directions or DIRS5:
        _DIR.d = d
        print(P.animate(UNIT, ROUTE, "walk", mode, [d], tag=tag))
    P.fetch(UNIT, ROUTE)


def straight(a: np.ndarray) -> float:
    """How well an outline matches its own left-right flip, at the best axis (beetle2.py's symmetry)."""
    m = a[..., 3] > 128
    xs = np.nonzero(m.any(0))[0]
    m = m[:, xs.min():xs.max() + 1]
    best = 0.0
    for s in range(-3, 4):
        f = np.roll(m[:, ::-1], s, axis=1)
        best = max(best, (m & f).sum() / max((m | f).sum(), 1))
    return float(best)


def compare(facing: str, tags: list[str], scale: int = 5, hold: int = 5, kind: str = "walk") -> Path:
    """One facing's walks (or another kind's draws) side by side, each from that facing's standing picture, each
    named with how straight its frames face on average and how well its first and last frames sit on the standing
    picture (Claude's measures). A tag FACING/TAG takes that facing's draw instead."""
    c = ck.load_char(UNIT, ROUTE)
    s = np.asarray(Image.open(STANCE / f"{facing}.png").convert("RGBA"))
    reps = 4
    cols = []
    for spec in tags:
        src, t = spec.split("/") if "/" in spec else (facing, spec)
        t = "" if t == "first" else t
        anim = c["anims"][(key(kind, t), src)]
        ox, oy = ck._place_anim(s, anim)
        held = np.zeros_like(anim[0])
        held[oy:oy + s.shape[0], ox:ox + s.shape[1]] = s
        st = np.mean([straight(f) for f in anim])
        fit = (overlap(held, anim[0]) + overlap(held, anim[-1])) / 2
        what = (f"{t or 'first'}: {WALKS[t]}" if kind == "walk" else t or "first") + (
            f", drawn {src}" if src != facing else "")
        print(f"{what}, straight {st:.2f} on average (standing {straight(s):.2f}), on the standing picture {fit:.2f}")
        cols.append((f"{what}, straight {st:.2f}", [held] * hold + anim * reps))
    H = max(f[0].shape[0] for _, f in cols)
    W = max(f[0].shape[1] for _, f in cols)
    TOP, PAD = 22, 6
    cw, ch = max(W * scale, 230), H * scale + TOP
    big = ck.soldier.font(15)
    out = []
    for t in range(len(cols[0][1])):
        im = Image.new("RGB", (len(cols) * (cw + PAD) + PAD, ch + 2 * PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        k = 0 if t < hold else (t - hold) % 8 + 1
        dr.text((PAD, 4), f"2x2 raptor: {kind} facing {facing}, frame {k}. x{scale}, 10 fps", fill=(240, 240, 240),
                font=big)
        for i, (name, seq) in enumerate(cols):
            x0, y0 = PAD + i * (cw + PAD), 26 + PAD
            dr.text((x0 + 2, y0 + 2), name, fill=(200, 200, 160), font=big)
            dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.GROUND)
            f = seq[t]
            b = ck.up(f, scale)
            im.paste(b, (x0 + (cw - f.shape[1] * scale) // 2, y0 + TOP + (H - f.shape[0]) * scale // 2), b)
        out.append(im)
    p = HERE / "previews" / f"raptor_{kind}_{facing}.gif"
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out), "frames")
    return p


def draw(kinds: list[str], directions: list[str] | None = None, tag: str = "") -> None:
    """PixMiniMax draws each kind from TEXT in the given facings, each facing from its standing picture, one facing
    a request; the kinds side by side, a thread each."""
    from concurrent.futures import ThreadPoolExecutor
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


# Henry, of every animation (2026-12-10), the pixels by the katana's grip: "are they supposed to be a hand? can we
# give them some dark outline marks so that they look like part of the sprite? they don't read as part of the sprite
# to me right now, just weird pixels". They are its hand, facing south-east (and south-west, mirrored): a patch of
# skin cut off from the body by the blade, drawn with no outline where it meets the background (Claude's read). He
# offered the fix himself, so it's done by script, as the 1x1 beetle's antennae were (anim_beetle1.py fix_antennae;
# design/rigging.md: no hand edits otherwise). Facing south-east, the facing that draws the hand bare, every pixel
# of skin that meets the background, above the feet, gets a ring of the picture's own outline colour. Claude's
# tries, by eye: outlining bare skin in every facing also thickened the toes where they meet the ground, in
# animations Henry had passed; outlining only small patches of skin, or only skin near the blade, missed the hand
# where it reaches out from the body or away from the blade. The other facings draw their hands outlined. The frames
# as drawn are kept; frames() outlines them as it loads them.
OUTLINED = {"south-east"}
FEET = 6  # the bottom rows left as drawn, where the toes meet the ground
# Henry, of the ring (STYLES' "ring"): "it's too big though". It fills in round the fingers and joins them into one
# blob a pixel bigger all round. So two that keep the hand nearer its drawn size, for him to pick from
# (previews/raptor_hand_sizes.gif): a thin ring, without the corners, or the hand's own edge pixels turned outline.
STYLES = {"ring": "a ring outside, corners too", "thin": "a thin ring outside, no corners",
          "inside": "its own edge pixels outlined"}
STYLE = "inside"  # Henry: "Inside"


def skin(f: np.ndarray) -> np.ndarray:
    """The raptor's green skin: opaque, green over red and blue, lighter than its dark outline."""
    a = f[..., :3].astype(int)
    lum = a @ [0.299, 0.587, 0.114]
    return (f[..., 3] > 128) & (a[..., 1] >= a[..., 0]) & (a[..., 1] > 1.3 * a[..., 2]) & (lum > 60)


def outline(f: np.ndarray, style: str | None = None) -> np.ndarray:
    """A dark outline round the skin where it meets the background, above the feet (OUTLINED above), in one of
    STYLES."""
    style = style or STYLE
    op = f[..., 3] > 128
    if not op.any():
        return f
    pad = np.pad(op, 1)
    edge = op & ~(pad[:-2, 1:-1] & pad[2:, 1:-1] & pad[1:-1, :-2] & pad[1:-1, 2:])
    bare = skin(f) & edge
    bare[np.nonzero(op.any(1))[0].max() - FEET + 1:] = False
    if style == "inside":
        ring = bare
    else:
        ring = ndimage.binary_dilation(bare, np.ones((3, 3), bool) if style == "ring" else None) & ~op
    if not ring.any():
        return f
    dark = edge & (f[..., :3].astype(int) @ [0.299, 0.587, 0.114] < 55)
    cs, cnt = np.unique(f[dark][:, :3], axis=0, return_counts=True)  # the picture's commonest outline colour
    out = f.copy()
    out[ring, :3] = cs[cnt.argmax()]
    out[ring, 3] = 255
    return out


def standing(facing: str, fix: bool = True, style: str | None = None) -> np.ndarray:
    """A drawn facing's standing picture (S, SE, E, NE, N), the hand outlined where OUTLINED."""
    s = np.asarray(Image.open(STANCE / f"{facing}.png").convert("RGBA"))
    return outline(s, style) if fix and facing in OUTLINED else s


def drawn(kind: str, facing: str, fix: bool = True, style: str | None = None) -> list[np.ndarray]:
    """A drawn facing's frames of one kind, from the draw USE picks (or DRAWN_AS's), the hand outlined
    where OUTLINED; for export_demo.unit_art and sheets.py."""
    c = ck.load_char(UNIT, ROUTE)
    src, tag = DRAWN_AS.get(kind, {}).get(facing, (facing, USE[kind].get(facing, USE[kind]["*"])))
    anim = c["anims"][(key(kind, tag), src)]
    return [outline(f, style) for f in anim] if fix and src in OUTLINED else list(anim)


def frames(kind: str, fix: bool = True, style: str | None = None) -> dict:
    """Each of the eight facings' frames, from the draw USE picks; the west side mirrored where it isn't drawn.
    Each with its standing picture placed on the animation's canvas, and its name. With fix, the hand outlined
    (outline)."""
    c = ck.load_char(UNIT, ROUTE)
    out = {}
    for d in ck.DIRS:
        base = ck.MIRROR_OF.get(d, d)  # the west side is always the east side mirrored, as its standing pictures are
        src, tag = DRAWN_AS.get(kind, {}).get(base, (base, USE[kind].get(base, USE[kind]["*"])))
        if (key(kind, tag), src) not in c["anims"]:
            continue
        anim = c["anims"][(key(kind, tag), src)]
        s = np.asarray(Image.open(STANCE / f"{base}.png").convert("RGBA"))
        if fix and src in OUTLINED:  # the draw's own facing: the south-east walk is drawn facing south
            anim = [outline(f, style) for f in anim]
        if fix and base in OUTLINED:
            s = outline(s, style)
        ox, oy = ck._place_anim(s, anim, ends_standing=kind != "death")
        held = np.zeros_like(anim[0])
        held[oy:oy + s.shape[0], ox:ox + s.shape[1]] = s
        if base != d:
            anim, held = [f[:, ::-1] for f in anim], held[:, ::-1]
        name = d + (f" ({ck.SHORT[base]} flipped)" if base != d else "") + (f" [{ck.SHORT[src]}'s walk]" if src != base
                                                                            else "") + (f" [{tag}]" if tag else "")
        out[d] = (held, anim, name)
    return out


def overlap(held: np.ndarray, f: np.ndarray) -> float:
    """How much of the standing picture's outline a frame covers where it's placed (intersection over union)."""
    a, b = held[..., 3] > 128, f[..., 3] > 128
    return float((a & b).sum() / max((a | b).sum(), 1))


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
              f"touches the edge in {edge or 'none'}; the standing picture against the first and last frames "
              f"{overlap(held, anim[0]):.2f}, {overlap(held, anim[-1]):.2f}")


def hand(styles: list[str] | None = None, facing: str = "south-east", scale: int = 4, hold: int = 5) -> Path:
    """Each kind facing south-east as drawn (top row) and with the hand outlined in each of the given STYLES
    (a row each), side by side. With no styles, as drawn and STYLE, to previews/raptor_hand.gif; with styles, to
    previews/raptor_hand_sizes.gif."""
    kinds = [k for k in GIFS if k in USE]
    rows = [None] + (styles or [STYLE])
    cols = []
    for k in kinds:
        seqs = []
        for st in rows:
            held, anim, _ = frames(k, fix=st is not None, style=st)[facing]
            seqs.append([held] * hold + anim * 2)
        cols.append((k, seqs))
    H = max(c[1][0][0].shape[0] for c in cols)
    W = max(c[1][0][0].shape[1] for c in cols)
    TOP, PAD = 22, 6
    cw, ch = W * scale, H * scale + TOP
    big = ck.soldier.font(15)
    out = []
    what = ", ".join(["as drawn (top)"] + [STYLES[s] for s in rows[1:]])
    for t in range(len(cols[0][1][0])):
        im = Image.new("RGB", (len(cols) * (cw + PAD) + PAD, len(rows) * (ch + PAD) + PAD + 26), (30, 30, 30))
        dr = ImageDraw.Draw(im)
        dr.text((PAD, 4), f"2x2 raptor facing {facing}, the hand: {what}. x{scale}, 10 fps",
                fill=(240, 240, 240), font=big)
        for i, (k, seqs) in enumerate(cols):
            for r, seq in enumerate(seqs):
                x0, y0 = PAD + i * (cw + PAD), 26 + PAD + r * (ch + PAD)
                dr.text((x0 + 2, y0 + 2), k + ("" if r == 0 else f", {rows[r]}"), fill=(200, 200, 160), font=big)
                dr.rectangle([x0, y0 + TOP, x0 + cw - 1, y0 + ch - 1], fill=ck.GROUND)
                f = seq[min(t, len(seq) - 1)]
                bb = ck.up(f, scale)
                im.paste(bb, (x0 + (W - f.shape[1]) * scale // 2, y0 + TOP + (H - f.shape[0]) * scale // 2), bb)
        out.append(im)
    p = HERE / "previews" / ("raptor_hand_sizes.gif" if styles else "raptor_hand.gif")
    ck.save_gif(out, p, 1000 // ck.FPS)
    print(p, out[0].size, len(out), "frames")
    return p


def lift(kind: str = "jump") -> None:
    """Claude's measure: how far each frame's lowest pixel sits above the standing picture's, placed as the
    previews place it; and the frames the game counts as in the air, those lifted a quarter of the highest lift
    and 2 px (check.py _crossing). Facing north a long tail may hang lower than the feet (design/sprite-sheets.md),
    so the frames are to be read too."""
    for d, (held, anim, name) in frames(kind).items():
        if d in ck.MIRROR_OF:
            continue
        b0 = int(np.nonzero(held[..., 3] > 128)[0].max())
        ls = [b0 - int(np.nonzero(f[..., 3] > 128)[0].max()) for f in anim]
        thr = max(2, round(0.25 * max(ls)))
        air = [i + 1 for i, h in enumerate(ls) if h >= thr]
        tops = [int(np.nonzero((f[..., 3] > 128).any(1))[0].min()) for f in anim]
        print(f"{name:12s} lift {ls}, in the air frames {air or 'none'} (at {thr} px or more); top row "
              f"{min(tops)} of {anim[0].shape[0]}")


if __name__ == "__main__":
    cmd, args = (sys.argv[1] if len(sys.argv) > 1 else ""), sys.argv[2:]
    {"stance": stance, "import": import_char,
     "walk": lambda: walk([a for a in args if a in P.DIRS8] or None, next((a for a in args if REROLL.match(a)), ""),
                        "pixminimax" if "text" in args else "pixminimax-walking"),
     "compare": lambda: (compare(args[1], args[2:], kind=args[0]) if args[0] in GIFS else compare(args[0], args[1:])),
     "draw": lambda: draw([a for a in args if a in TEXT], [a for a in args if a in P.DIRS8] or None,
                        next((a for a in args if REROLL.match(a)), "")),
     "fetch": lambda: P.fetch(UNIT, ROUTE), "gif": lambda: gif(args[0]),
     "team": lambda: team(args[0]), "lift": lambda: lift(*args[:1]), "hand": lambda: hand(args or None)}.get(cmd, lambda: print(__doc__))()
