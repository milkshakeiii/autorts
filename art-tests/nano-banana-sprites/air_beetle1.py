#!/usr/bin/env python3
"""The 1x1 beetle's flying form: its flying loop, its attacks in the air and its death in the air.

Henry picked the flying pictures (try b, land_beetle1.py) and passed the landing and take-off. The
flying loop, the stick hit in the air and the death in the air are drawn from text by PixMiniMax
from the flying picture, as the 2x2's were (anim_beetle2.py draw_fly; design/sprite-sheets.md):
the loop and the hit end back on the flying picture, given as the last frame; the death burns up in
the sky, Henry's rule for fliers (design/art.md). The slingshot in the air is rigged, on Henry's
"Rig it, I doubt text would work" (2026-12-08): on the ground the shot from text was "totally
wonky" and only the rig passed (rig_beetle1.py). Its rig is the ground shot's 3D poses at the
hover, the legs hanging and the wings spread and beating, pinned to the flying picture's joints
(land_beetle1.py's PIN_FLY).

    python air_beetle1.py draw KIND.. [DIR ..]  # PixMiniMax from TEXT (hover, air_melee, air_death, air_special,
                                               # air_work), from the
                                               # flying picture; default the 5 facings
    python air_beetle1.py seeds KIND DIR SEED..  # KIND from TEXT drawn again, tries by seed: OUT/<kind>_s<seed>/
    python air_beetle1.py steady north SEED..  # the flying loop drawn again from STEADY, tries by seed: OUT/hover_s<seed>/
    python air_beetle1.py tries [DIR [KIND]]   # previews/beetle1_<kind>_<dir>_tries.gif: a kind's draws side by side
                                               # (default the flying loop)
    python air_beetle1.py gif KIND..           # previews/beetle1_<kind>.gif, all eight facings, the west side flipped
    python air_beetle1.py rig [poke]           # previews/beetle1_rig_air_shot.png and .gif: the air shot's stick figures
                                               # (or beetle1_rig_air_poke: the work, the stick poked down)
    python air_beetle1.py draw_shot DIR..      # PixelLab draws the air shot from its rig (3 generations a facing):
                                               # OUT/shot/<facing>/; then `gif shot` and `shot_sheet`
    python air_beetle1.py draw_poke DIR..      # the same for the work, the stick poked down: OUT/poke/<facing>/;
                                               # then `gif poke` and `poke_sheet`
    python air_beetle1.py shot_sheet           # previews/beetle1_air_shot.png: each drawn frame over the rig's
                                               # (poke_sheet: beetle1_air_poke.png)
    python air_beetle1.py redrawn DIR..        # previews/beetle1_air_shot_redraw.gif: each facing's first draw beside its latest
    python air_beetle1.py beside KIND          # previews/beetle1_air_<kind>_beside_hover.gif: the flying loop over a kind

Everything is on the flier's own 96 px canvas. The west side is the east side flipped.
"""
from __future__ import annotations

import functools
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

import land_beetle1 as L
import rig3d as R
import rig_beetle1 as RB

HERE = Path(__file__).resolve().parent
OUT = HERE / "raw" / "pixellab" / "beetle1" / "air"
CANVAS = L.LAND
DIRS5 = RB.DIRS5
DIRS8 = L.DIRS8

# ---------------------------------------------------------------------------------------------
# From text. Claude's texts, on the 2x2's (anim_beetle2.py CLIP_TEXT) and the 1x1's ground ones
# (anim_beetle1.py TEXT): facing north and south the text says where it faces, as the 2x2's air
# attacks turned round to face the camera facing north and went off to the side facing south.
FLY_POSE = ("hovering upright in the air, its two bone-white wing cases raised up and out above its shoulders, its "
            "pale lilac wings spread wide to either side, its two legs hanging down, the slingshot and the stick in "
            "its upper hands")
TEXT = {
    "hover": ("hovers in place in the air: its pale lilac wings beat fast, sweeping up and down, while its raised "
              "wing cases hold still and its body bobs gently up and down; its two legs hang still; the slingshot "
              "and the stick stay in its upper hands; it stays on the same spot; no other effects"),
    "air_melee": ("hits with its stick while flying: it raises the short wooden stick in its upper hand high over its "
                  "head, then swings it down hard in front of it in an overhead strike, the way it faces, then brings "
                  "it back to the starting pose; its wings keep beating; the slingshot stays held in its other upper "
                  "hand; its two legs hang still; it stays on the same spot in the air; no other effects"),
    "air_death": ("dies in the air: struck hard, it bursts into violet flame, its wings burn away, its shell blackens "
                  "and cracks, and it crumbles apart into ash and embers that scatter and fade, burning up in the sky "
                  "until nothing is left; it does not fall to the ground"),
    # Henry (2026-12-09), of the index's gaps: "air special and work; the 1x1 flying beetle can work with
    # its lowest legs". Its special in the air is the one Henry passed on the ground ("antennae and stick
    # glow with a wiggle and lifting the stick"), its wings beating.
    "air_special": ("casts its power while flying: it lifts the stick high over its head and holds it there while "
                    "its two antennae and the stick glow soft pale violet and pulse twice, its body wiggling a little "
                    "side to side; then the glow fades and it lowers the stick; its wings keep beating; the slingshot "
                    "stays in its other upper hand; its two legs hang still; it stays on the same spot in the air; no "
                    "other effects"),
    # Its work in the air, with "its lowest legs": its two legs, which hang below it (Claude's read).
    # It works at its flying height, as the game keeps it there, so the legs reach down and scrape.
    "air_work": ("works the ground below it while flying: it stays at the same height in the air while its two legs "
                 "reach down below its body and scrape back and forth in turn, kicking and digging at the ground "
                 "under it like a bird scratching in the dirt; its wings keep beating; the slingshot and the stick "
                 "stay in its upper hands; its body stays level; it stays on the same spot in the air; no dust, no "
                 "other effects"),
}
FACES = {"north": ("It is seen from behind: its back is toward the viewer and it faces away, up the picture; it never "
                   "turns round. It "),
         "south": "It faces the viewer, down the picture, and keeps facing the viewer. It "}
# The first work (Claude's read): the legs scrape well, but facing south, south-east, north-east and
# north it kicked up dirt clods under its feet, despite "no dust", which at flying height would float
# in the air (Henry turned down "unwanted dirt" in the ground work too). As there, the words asked for
# it ("digging at the ground ... scratching in the dirt"), so the second says the legs stay empty and
# nothing is kicked up.
TEXT["air_work_r2"] = ("works while flying: it stays at the same height in the air while its two legs reach down "
                       "below its body and scrape back and forth in turn, one forward while the other goes back, "
                       "like a bird scratching; its legs stay empty; nothing is kicked up, no dirt, no clods, no "
                       "stones, no dust, no particles; its wings keep beating; the slingshot and the stick stay in "
                       "its upper hands; its body stays level; it stays on the same spot in the air; no other "
                       "effects")
# The second (Claude's read) had clods in every facing, east too: naming dirt, even to forbid it, and
# "scratching" seem to bring it. So the third names nothing on the ground: the legs swing in turn.
TEXT["air_work_r3"] = ("keeps flying in place while its two legs, hanging below its body, swing back and forth in "
                       "turn, one reaching forward and down while the other swings back, over and over in a steady "
                       "rhythm; its wings keep beating; the slingshot and the stick stay in its upper hands; its "
                       "body stays level; it stays on the same spot in the air; no other effects")
# Henry, of the third (2026-12-09): "instead, the legs should scoop up toward the body. east one got
# garbled; inner shell become wing, outer shell became tail". So the fourth scoops, both legs together,
# and still names nothing on the ground; facing east it is drawn on other seeds too (`seeds`).
TEXT["air_work_r4"] = ("keeps flying in place while, again and again, its two legs, hanging below its body, reach "
                       "down and then scoop up toward its body together, swinging forward and up and folding in "
                       "close under its belly, then drop back down; its legs stay empty; its wings keep beating; "
                       "the slingshot and the stick stay in its upper hands; its body stays level; it stays on the "
                       "same spot in the air; no other effects")
# Henry, of the fourth (2026-12-09): "they look fine actually for leg swings but it doesn't look like
# gathering. let's try a different approach: the beetle takes its long stick and pokes it downward
# twice." So the fifth pokes the stick down below its feet twice, its legs still.
TEXT["air_work_r5"] = ("keeps flying in place while it pokes its long wooden stick downward twice: gripping the "
                       "stick in its upper hand, it thrusts it straight down below its body, the tip reaching well "
                       "below its feet, then pulls it back up, then thrusts it down again and pulls it back up, and "
                       "returns to the starting pose; its wings keep beating; the slingshot stays in its other "
                       "upper hand; its two legs hang still; its body stays level; it stays on the same spot in the "
                       "air; no other effects")
LOOPS = {"hover": True, "air_melee": True, "air_death": False, "air_special": True,
         "air_work": True, "air_work_r2": True, "air_work_r3": True,
         "air_work_r4": True, "air_work_r5": True}  # does it end back on the flying picture?
# Henry, of the flying loop (2026-12-08): "Flying looks good except for north which jumps up and down
# too much." Claude's measure: north's body moves 2 px, as the other facings' do, but up and down
# twice in the loop where theirs go once. Facing north it is drawn again from STEADY, at one height,
# its tools out of sight in front of it (the first draw showed the slingshot over the left wing), in
# tries by seed; PICK names the try a facing uses.
STEADY = {"north": ("hovers in place in the air at one steady height: its pale lilac wings beat fast, sweeping up and "
                    "down, while its raised wing cases hold still; its body stays level and does not rise or sink at "
                    "all; its two legs hang still; its arms, the slingshot and the stick stay out of sight in front of "
                    "it, hidden by its body and wings; it stays on the same spot; no other effects"),
          # Henry (2026-12-08): "it's bothering me slightly that SE bounces at twice the rate of the
          # other ones". Claude's measure: it moves 1 px, up and down twice in the loop.
          "south-east": ("hovers in place in the air at one steady height: its pale lilac wings beat fast, sweeping "
                         "up and down, while its raised wing cases hold still; its body stays level and does not "
                         "rise or sink at all; its two legs hang still; the slingshot and the stick stay in its "
                         "upper hands; it stays on the same spot; no other effects")}
# Henry picked "try 3" (2026-12-08), and passed the hit and the death in the air; facing south-east,
# "try 3 for the the flying loop".
PICK: dict[tuple[str, str], str] = {("hover", "north"): "hover_s3",
                                    ("hover", "south-east"): "hover_s3"}  # (kind, facing): the draw's folder under OUT
# Its work in the air: the fifth text, the stick poked down, in every facing (the scoop, the fourth,
# was facing east on seed 3, which kept the wing case upright).
PICK.update({("air_work", d): "air_work_r5" for d in ("south", "south-east", "east", "north-east", "north")})
RIGGED = {"shot", "poke"}  # drawn from a rig: every frame is the rig's, none of them the first frame
GIFS = {"hover": ("flying loop", 0, 3), "air_melee": ("melee in the air, the stick", 0, 2),
        "air_death": ("death in the air, burning up", 8, 1),
        "shot": ("ranged in the air, the slingshot", 0, 2),
        "air_special": ("special in the air, the antennae and stick glow", 0, 1),
        "air_work": ("work in the air, poking its stick down", 0, 3),
        "poke": ("work in the air, the stick poked down twice", 0, 3)}  # title, frames held empty after, plays


def fly_file(d: str) -> Path:
    return L.FLY / f"{R.MIRROR.get(d, d)}.png"


def _draw(kind: str, d: str, text: str, folder: str, seed: int | None = None) -> None:
    """PixMiniMax draws kind facing d from text, from the flying picture, toward it as the last frame
    if the kind ends there: OUT/<folder>/<facing>/<k>.png, every image it returns (0 is the first frame)."""
    import pl
    from run_pl import to_img
    body = {"first_frame": pl.b64(fly_file(d)), "description": FACES.get(d, "") + text, "frame_count": 8,
            "no_background": True, "direction": d, "view": "high top-down", "subject_description": L.SUBJECT,
            "initial_pose": FLY_POSE}
    if LOOPS[kind]:
        body["last_frame"] = pl.b64(fly_file(d))
    if seed is not None:
        body["seed"] = seed
    r = L._post("/animate-pixminimax", body, 2, f"beetle1_{folder}_{d}")
    j = pl.wait(r["background_job_id"])
    out = OUT / folder / d
    out.mkdir(parents=True, exist_ok=True)
    imgs = j["last_response"]["images"]
    for k, x in enumerate(imgs):
        to_img(x).save(out / f"{k}.png")
    print(folder, d, len(imgs), "images, usage", j.get("usage"))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def draw_text(kinds: list[str], directions: list[str] | None = None) -> None:
    """Each kind from TEXT in each facing: OUT/<kind>/<facing>/."""
    for kind in kinds:
        for d in directions or DIRS5:
            _draw(kind, d, TEXT[kind], kind)


def draw_seeds(kind: str, d: str, seeds: list[int]) -> None:
    """A kind from TEXT facing d, a try for each seed: OUT/<kind>_s<seed>/<facing>/."""
    for s in seeds:
        _draw(kind, d, TEXT[kind], f"{kind}_s{s}", s)


def draw_steady(d: str, seeds: list[int]) -> None:
    """The flying loop facing d from STEADY, a try for each seed: OUT/hover_s<seed>/<facing>/."""
    for s in seeds:
        _draw("hover", d, STEADY[d], f"hover_s{s}", s)


def frames_of(kind: str, d: str) -> list[Image.Image]:
    """A kind's drawn frames facing d, the first frame (the flying picture) left out; the west side flipped."""
    m = R.MIRROR.get(d, d)
    where = OUT / PICK.get((kind, m), kind) / m
    ims = [Image.open(q).convert("RGBA") for q in sorted(where.glob("[0-9]*.png"), key=lambda q: int(q.stem))]
    ims = ims if kind in RIGGED else ims[1:]
    return [im.transpose(Image.Transpose.FLIP_LEFT_RIGHT) for im in ims] if d in R.MIRROR else ims


BOX = (4, 16, 92, 80)  # the canvas px the flier uses


def gif(kind: str, scale: int = 3, hold: int = 5) -> Path:
    """A kind in all eight facings, 4x2, at 10 fps, each play from the flying picture held `hold` frames."""
    title, after, plays = GIFS[kind]
    dirs = [d for d in DIRS8 if (OUT / kind / R.MIRROR.get(d, d) / "1.png").exists()]
    font = ImageFont.truetype("arial.ttf", 16)
    x0, y0, x1, y1 = BOX
    cw, ch = (x1 - x0) * scale, (y1 - y0) * scale
    empty = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    seqs = {}
    for d in dirs:
        play = frames_of(kind, d)
        seqs[d] = play * plays if kind == "hover" else [L.fly_picture(d)] * hold + play * plays + [empty] * after
    cols, top, pad = 4, 30, 6
    rows = -(-len(dirs) // cols)
    frames = []
    for t in range(max(len(s) for s in seqs.values())):
        f = Image.new("RGB", (cols * (cw + pad) + pad, top + rows * (ch + 22 + pad)), (30, 30, 30))
        dr = ImageDraw.Draw(f)
        how = "drawn from the rig" if kind in RIGGED else "PixMiniMax from text"
        dr.text((pad, 6), f"1x1 beetle, {title}, {how}. x{scale}, 10 fps; the west side flipped from "
                "the east.", fill=(240, 240, 240), font=font)
        for i, d in enumerate(dirs):
            cx, cy = pad + (i % cols) * (cw + pad), top + (i // cols) * (ch + 22 + pad)
            dr.text((cx + 2, cy), d, fill=(200, 200, 160), font=font)
            cell = Image.new("RGBA", (CANVAS, CANVAS), (150, 125, 90, 255))
            s = seqs[d]
            cell.alpha_composite(s[min(t, len(s) - 1)])
            f.paste(cell.crop(BOX).resize((cw, ch), Image.NEAREST).convert("RGB"), (cx, cy + 22))
        frames.append(f)
    path = HERE / "previews" / f"beetle1_{'air_' if kind in RIGGED else ''}{kind}.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=100, loop=0)
    print(path, frames[0].size, len(frames), "frames")
    return path


# ---------------------------------------------------------------------------------------------
# The air shot, rigged: rig_beetle1.py's shot (its poses, timing, lean and sway, and which lower
# hand draws the band) on the hover skeleton, land_beetle1.py's first frame: the body HOVER px up,
# the legs hanging, the wing cases lifted and the wings spread. Every frame is pinned to the flying
# picture (PIN_FLY), as the ground shot's are to the standing one, and each arm goes from its pin
# to its pose as on the ground. The wings beat through it, up and down a frame each, SHOT_BEAT px
# at the tips (Claude's choice), so it doesn't hang still in the air while it shoots; the wing
# cases hold still. Facing north, as on the ground (Henry: "north needs the shell to obscure
# everything"), the arms that shoot and the slingshot are tucked inside the flier's outline; facing
# north and north-east the wings are drawn over the upper arms and tools (Henry, of the flying
# backs: the tools in front of the wings "doesn't make sense").
FRAMES = RB.FRAMES
SHOT_BEAT = [0.0, 4.0, -4.0, 4.0, -4.0, 4.0, -4.0, 0.0]
HIDE = {"north"}
TUCK = 2
# Henry, of the first draw (2026-12-08): "slightshot is pretty close. only nits are that in the east
# one you the middle left hadn which should be pulling the sling can't be seen at all and in the NE
# one the middle left hand has an elbow which is visible behind the wing which I don't think makes
# sense". Claude's read: facing east the drawing hand pulled the band back into its head and was
# lost there; so it pulls it back DRAW_FWD px less, to just in front of its face. Facing north-east
# the "elbow" is the stick: each down-beat opened the gap under the wing case, and PixelLab drew
# the stick there, hollow and bent like an arm. So facing north-east the wings beat only up from
# the flying picture's (BEAT_OF), and the stick and the arm holding it stay on their pins (STILL).
# Claude's numbers.
DRAW_FWD = {"east": 4.0}
BEAT_OF = {"north-east": [0.0, 4.0, 0.0, 4.0, 0.0, 4.0, 0.0, 0.0]}
STILL = {"north-east": ("upper_right_shoulder", "upper_right_elbow", "upper_right_hand", "stick_top", "stick_end")}


def hover(j: dict, beat: float = 0.0) -> dict:
    """A pose of rig_beetle1's lifted to the hover: the legs hanging from the hips, the wing cases
    lifted and the wings spread, their tips `beat` px up; the wings ride the chest."""
    j = {n: v for n, v in j.items() if n != "shell_top"}
    c0, c1 = RB.skeleton()["chest"][1:], j["chest"][1:]
    dc = [b - a for a, b in zip(c0, c1)]
    lift = L.HOVER
    out = {}
    for n, (p, u, v, h) in j.items():
        if n.startswith("leg_") and not n.endswith("_hip"):  # land_beetle1.py's hanging legs
            hu, hv, hh = j[n.rsplit("_", 1)[0] + "_hip"][1:]
            hh += lift
            if n.endswith("_foot"):
                out[n] = (p, hu - L.HANG_BACK, hv * L.HANG_IN, hh - L.HANG_DROP)
            else:
                out[n] = (p, hu - L.HANG_BACK / 2, hv * (1 + L.HANG_IN) / 2, hh - L.HANG_DROP / 2)
        else:
            out[n] = (p, u, v, h + lift)
    for n, (p, u, v, h) in L.wings3d(1.0, 1.0, beat, lift).items():
        out[n] = (p, u + dc[0], v + dc[1], h + dc[2])
    return out


def shot3d(d: str, k: int | None, pose: str | None = None) -> dict:
    """The hover skeleton in frame k of the shot (None: at rest), in its pose or the one given; the
    band drawn DRAW_FWD px short, the hand and half the elbow with it."""
    if k is None:
        return hover(RB.pose3d("rest"))
    m = R.MIRROR.get(d, d)
    name = pose or RB.POSE[k]
    j = RB.pose3d(name, RB.LEAN[k], RB.SWAY[k], RB.drawer(d))
    fwd = DRAW_FWD.get(m, 0.0) * {"drawing": 0.6, "drawn": 1.0, "release": 1.0}.get(name, 0.0)
    if fwd:
        a = RB.drawer(d)
        for n, w in ((f"{a}_hand", 1.0), (f"{a}_elbow", 0.5), ("pouch", 0.0 if name == "release" else 1.0)):
            p, u, v, h = j[n]
            j[n] = (p, u + w * fwd, v, h)
    return hover(j, BEAT_OF.get(m, SHOT_BEAT)[k])


def _proj(d: str, j: dict) -> dict[str, tuple[float, float, float]]:
    return R.project(d, j, L.cam_land(d))


def outline(d: str):
    """A test for a point TUCK px or more inside the flying picture's outline."""
    a = L.fly_picture(d).getchannel("A").point(lambda v: 255 if v > 0 else 0)
    a = a.filter(ImageFilter.MinFilter(2 * TUCK + 1))
    return lambda x, y: 0 <= x < CANVAS and 0 <= y < CANVAS and a.getpixel((int(x), int(y))) > 0


def shot2d(d: str, k: int | None) -> dict[str, tuple[float, float]]:
    """rig_beetle1.py's frame2d on the flying picture: the body from its pin by the lean, sway and
    beat, projected; each arm of the shot from its pin to its pose, onto its pinned shoulder."""
    rest = L.fly_pins(d)
    if k is None:
        return rest
    a = _proj(d, shot3d(d, None))
    lean = _proj(d, shot3d(d, k, "rest"))
    out = {n: (rest[n][0] + lean[n][0] - a[n][0], rest[n][1] + lean[n][1] - a[n][1]) for n in rest}
    inside = outline(d) if R.MIRROR.get(d, d) in HIDE else None
    for chain, w, pose in ((RB.UP_CHAIN, RB.W_UP[k], RB.POSE[k]), (RB.lo_chain(d), RB.W_LO[k], RB.LO_FROM[k])):
        if not w or pose == "rest":
            continue
        p = _proj(d, shot3d(d, k, pose))
        sh, up = chain[0], RB.UP_CHAIN[0]
        ox, oy = rest[sh][0] - a[sh][0], rest[sh][1] - a[sh][1]
        ux, uy = rest[up][0] - a[up][0], rest[up][1] - a[up][1]
        for n in chain[1:]:
            f = 1.0 if n.endswith("_hand") and chain is not RB.UP_CHAIN else 0.5 if chain is not RB.UP_CHAIN else 0.0
            tx, ty = p[n][0] + ox + f * (ux - ox), p[n][1] + oy + f * (uy - oy)
            if inside:
                tx, ty = RB.tuck(inside, tx, ty, out["body"])
            out[n] = (out[n][0] + w * (tx - out[n][0]), out[n][1] + w * (ty - out[n][1]))
    for n in STILL.get(R.MIRROR.get(d, d), ()):
        out[n] = rest[n]
    return out


def sides(d: str) -> dict[str, str]:
    """The ground shot's sides for the limbs and tools, land_beetle1.py's for the wings; facing north
    and north-east the upper arms and tools behind the wings."""
    s = RB.sides(d, "shot")
    s.update({n: v for n, v in L.sides(d).items() if n.startswith(L.WING_PARTS)})
    if R.MIRROR.get(d, d) in L.UNDER_WINGS:
        s.update({"upper_left": "far", "upper_right": "far"})
    return s


def rig(d: str) -> list[dict]:
    s = sides(d)
    return [{"name": n, "parent": p, "side": RB.side_of(n, s)} for n, (p, *_r) in shot3d(d, None).items()]


def keypoints(d: str, k: int | None = None, act: str = "shot") -> list[dict]:
    pts = (poke2d if act == "poke" else shot2d)(d, k)
    g = RB.near(d, (poke3d if act == "poke" else shot3d)(d, k))
    s = sides(d)
    z = {"near": 2, "mid": 1, "far": 0}
    return [{"x": round(min(max(x / CANVAS, 0), 1), 4), "y": round(min(max(y / CANVAS, 0), 1), 4), "label": n,
             "z_index": z[RB.side_of(n, s)], "depth": round(min(max(128 + 3.0 * g[n], 0), 255), 1)}
            for n, (x, y) in pts.items()]


def figure(im: Image.Image | None, d: str, k: int | None, scale: int = 3, box: tuple | None = None,
           act: str = "shot") -> Image.Image:
    return L.draw(im, d, keypoints(d, k, act), scale, box, rig(d), sides(d))


# ---------------------------------------------------------------------------------------------
# Its work in the air, rigged. Henry (2026-12-09), of the stick poked down from text: "no, these
# sticks are weird extendosticks, maybe we need to rig it. also the occlusion is weird in places".
# The stick arm (upper right) on the hover skeleton: the hand drops to POKE_HAND and the stick
# slides down through its grip until the hand holds it POKE_GRIP below its top end, so its tip goes
# below the feet. The stick's two joints move together, so it keeps its length. Two pokes in the 8
# frames, POKE the share of the way down in each, the chest leaning forward POKE_LEAN at the bottom
# (Claude's numbers). The wings and the body's bob are the flying loop's (hover_motion). The arm
# and stick keep the shot's sides: beside the body facing south, in front of it facing south-east
# and east, and behind the wings and body facing north-east and north, where only the stick's tip
# shows, below the body.
POKE = [0.0, 0.5, 1.0, 0.2, 0.55, 1.0, 0.2, 0.0]
POKE_HAND = (1.0, -8.5, 10.0)  # the hand at the bottom of a poke, on the standing skeleton (u, v, h)
POKE_GRIP = 1.0  # px below the stick's top that the hand holds it at the bottom of a poke
POKE_LEAN = 0.8  # px the chest leans forward at the bottom of a poke
POKE_ELBOW = (-0.5, -1.0, 0.0)  # the way the elbow bends: out and a little back
# Henry, of the poke drawn again (2026-12-09): "i'll pass all of them except east. east needs a fix
# because the arm holding the stick didn't move". Claude's measure: at rest the arm sticks straight
# out to the side, so facing east it points at the viewer and is 3 px long on the picture; its hand
# going in toward the body and down moved it only 4.5 px, straight down, against 6 to 8 px in the
# other facings. So facing east the hand reaches forward and down in front of the chest instead, as
# far as the arm goes, and the chest leans in further (Claude's numbers).
POKE_HAND_OF = {"east": (5.5, -9.0, 12.6)}
POKE_LEAN_OF = {"east": 2.0}
# Henry, of the poke drawn from the rig (2026-12-09): "try to make the wings consistent with the
# flying animation and try to make the body bob a bit. it's unnaturally still right now." The rig's
# wings beat 4 px at the tips (the air shot's SHOT_BEAT), where the flying loop's sweep down about
# 25 px, twice in its 8 frames; and the loop's body rises 1 or 2 px and settles (facing east it
# sinks 2), where the rig's held still. So each frame k of the poke follows the flying loop's frame k
# (the one in use, PICK; its frame 0 is the flying picture), measured from its drawn frames: the
# wing tips go where the loop's go, and the rest of the figure moves as the loop's body does. The
# 3D poses keep the wings spread at rest.
WING_TIP_FROM_BASE = 4  # px past its base, on its tip's side, that a wing's tip is looked for


def _wing_px(a: np.ndarray) -> np.ndarray:
    """The pale lilac wings' pixels of a picture (RGBA array)."""
    r, g, b, al = (a[..., i].astype(int) for i in range(4))
    return (al > 0) & (b > g + 25) & (r > g + 15) & (r > 120)


@functools.lru_cache(None)
def hover_motion(d: str) -> tuple:
    """The flying loop's motion facing d (one of the five drawn), in each of its first FRAMES frames
    from the flying picture: ((dx, dy), (left tip dx, dy), (right tip dx, dy)). The body's shift is
    the one that best fits the flying picture's body (its pixels not wing, within 7 px across and 12
    px up and down of the body pin) onto the frame; a wing's tip is its pixel farthest from the
    wing's base, on the tip's side. Facing east the wings overlap, so the right one's tip is used
    for both."""
    base = np.asarray(L.fly_picture(d).convert("RGBA"))
    pins = L.fly_pins(d)
    body = (base[..., 3] > 0) & ~_wing_px(base)
    ys, xs = np.nonzero(body)
    near = (abs(xs - pins["body"][0]) <= 7) & (abs(ys - pins["body"][1]) <= 12)
    ys, xs = ys[near], xs[near]
    frames = [base] + [np.asarray(f) for f in frames_of("hover", d)[:FRAMES - 1]]

    def shift(fr):
        best = None
        for dy in range(-4, 5):
            for dx in range(-3, 4):
                y2, x2 = ys + dy, xs + dx
                diff = np.abs(fr[y2, x2, :3].astype(int) - base[ys, xs, :3].astype(int)).sum(1)
                miss = np.where(fr[y2, x2, 3] > 0, diff, 300).mean()
                if best is None or miss < best[0]:
                    best = (miss, dx, dy)
        return best[1], best[2]

    def tip(fr, side, dx, dy):
        bx, by = pins[f"wing_{side}_base"]
        sgn = 1 if pins[f"wing_{side}_tip"][0] > bx else -1
        wy, wx = np.nonzero(_wing_px(fr))
        sel = (wx - bx - dx) * sgn > WING_TIP_FROM_BASE
        wy, wx = wy[sel], wx[sel]
        i = np.argmax((wx - bx - dx) ** 2 + (wy - by - dy) ** 2)
        return int(wx[i]), int(wy[i])

    out = []
    for fr in frames:
        dx, dy = shift(fr)
        tips = [tip(fr, s, dx, dy) for s in ("left", "right")]
        if d == "east":
            tips = [tips[1], tips[1]]
        out.append(((dx, dy), *tips))
    return tuple(((dx, dy), *((x - x0, y - y0) for (x, y), (x0, y0) in zip(t, out[0][1:])))
                 for (dx, dy), *t in out)


def poke3d(d: str, k: int | None) -> dict:
    """The hover skeleton in frame k of the poke (None: at rest)."""
    t = POKE[k] if k is not None else 0.0
    if not t:
        return hover(RB.pose3d("rest"))
    m = R.MIRROR.get(d, d)
    hand_at = POKE_HAND_OF.get(m, POKE_HAND)
    sk = RB.skeleton()
    j = RB.pose3d("rest", POKE_LEAN_OF.get(m, POKE_LEAN) * t)
    sh, el0, hand0, top0 = (j[n][1:] for n in ("upper_right_shoulder", "upper_right_elbow", "upper_right_hand",
                                                "stick_top"))
    length = top0[2] - j["stick_end"][3]
    du = sh[0] - sk["upper_right_shoulder"][1]  # the lean, carried to the arm
    full = (hand_at[0] + du, hand_at[1], hand_at[2])
    want = tuple(a + t * (b - a) for a, b in zip(hand0, full))
    l1, l2 = math.dist(sh, el0), math.dist(el0, hand0)
    elbow, hand = RB.ik(sh, want, l1, l2, POKE_ELBOW)
    grip = (top0[2] - hand0[2]) * (1 - t) + POKE_GRIP * t
    top = (hand[0], hand[1], hand[2] + grip)
    j["upper_right_elbow"] = ("upper_right_shoulder", *elbow)
    j["upper_right_hand"] = ("upper_right_elbow", *hand)
    j["stick_top"] = ("upper_right_hand", *top)
    j["stick_end"] = ("upper_right_hand", top[0], top[1], top[2] - length)
    return hover(j)


def poke2d(d: str, k: int | None) -> dict[str, tuple[float, float]]:
    """Each joint on the flying picture in frame k of the poke: its pin, moved as the hover skeleton
    moves from rest, projected, and as the flying loop's body moves in its frame k; the wing tips
    where the loop's are."""
    rest = L.fly_pins(d)
    if k is None:
        return rest
    a, b = _proj(d, poke3d(d, None)), _proj(d, poke3d(d, k))
    (bx, by), *tips = hover_motion(d)[k]
    out = {n: (rest[n][0] + b[n][0] - a[n][0] + bx, rest[n][1] + b[n][1] - a[n][1] + by) for n in rest}
    for side, (tx, ty) in zip(("left", "right"), tips):
        n = f"wing_{side}_tip"
        out[n] = (rest[n][0] + tx, rest[n][1] + ty)
    return out


def tries_gif(d: str = "north", kind: str = "hover", scale: int = 4, plays: int = 3) -> Path:
    """One facing's kind (the flying loop, or a text such as air_work_r4), the first draw and each try
    by seed (from STEADY, or `seeds`), side by side, at 10 fps."""
    m = R.MIRROR.get(d, d)
    base = kind.split("_r")[0]  # the kind PICK knows it by
    who = "Henry's" if base == "hover" else "Claude's"
    tries = [kind] + sorted((q.parent.name for q in OUT.glob(f"{kind}_s*/{m}") if q.is_dir()),
                            key=lambda t: int(t.rsplit("_s", 1)[-1]))
    font = ImageFont.truetype("arial.ttf", 16)
    x0, y0, x1, y1 = BOX
    cw, ch = (x1 - x0) * scale, (y1 - y0) * scale
    seqs = []
    for t in tries:
        ims = [Image.open(q).convert("RGBA") for q in sorted((OUT / t / m).glob("[0-9]*.png"), key=lambda q: int(q.stem))][1:]
        seqs.append([im.transpose(Image.Transpose.FLIP_LEFT_RIGHT) for im in ims] if d in R.MIRROR else ims)
    pad, top = 6, 30
    frames = []
    for k in range(max(len(s) for s in seqs) * plays):
        f = Image.new("RGB", (len(tries) * (cw + pad) + pad, top + ch + 22 + pad), (30, 30, 30))
        dr = ImageDraw.Draw(f)
        how = "the tries from steady text" if base == "hover" else "the same text on other seeds"
        dr.text((pad, 6), f"1x1 beetle, {GIFS[base][0]}, facing {d}: the first draw and {how}. "
                f"x{scale}, 10 fps.", fill=(240, 240, 240), font=font)
        for i, (t, s) in enumerate(zip(tries, seqs)):
            cx = pad + i * (cw + pad)
            name = "first draw" if t == kind else f"{'try' if base == 'hover' else 'seed'} {t.rsplit('_s', 1)[-1]}"
            pick = f" ({who} pick)" if PICK.get((base, m), base) == t else ""
            dr.text((cx + 2, top), name + pick, fill=(200, 200, 160), font=font)
            cell = Image.new("RGBA", (CANVAS, CANVAS), (150, 125, 90, 255))
            cell.alpha_composite(s[k % len(s)])
            f.paste(cell.crop(BOX).resize((cw, ch), Image.NEAREST).convert("RGB"), (cx, top + 22))
        frames.append(f)
    path = HERE / "previews" / f"beetle1_{base}_{d}_tries.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=100, loop=0)
    print(path, frames[0].size, len(frames), "frames")
    return path


def redrawn(dirs: list[str], scale: int = 4, hold: int = 5, plays: int = 3) -> Path:
    """Each facing's first air shot (shot/<facing>_v1) beside the one in use, from the flying picture
    held `hold` frames, at 10 fps."""
    font = ImageFont.truetype("arial.ttf", 16)
    x0, y0, x1, y1 = RIG_BOX
    cw, ch = (x1 - x0) * scale, (y1 - y0) * scale
    cols = []
    for d in dirs:
        for tag, folder in (("first", f"{d}_v1"), ("again", d)):
            ims = [Image.open(OUT / "shot" / folder / f"{k}.png").convert("RGBA") for k in range(FRAMES)]
            cols.append((f"{d}, {tag}", [L.fly_picture(d)] * hold + ims * plays))
    pad, top = 6, 30
    frames = []
    for t in range(max(len(s) for _n, s in cols)):
        f = Image.new("RGB", (len(cols) * (cw + pad) + pad, top + ch + 22 + pad), (30, 30, 30))
        dr = ImageDraw.Draw(f)
        dr.text((pad, 6), f"1x1 beetle, the slingshot in the air: the first draw and the one from the changed rig. "
                f"x{scale}, 10 fps.", fill=(240, 240, 240), font=font)
        for i, (n, s) in enumerate(cols):
            cx = pad + i * (cw + pad)
            dr.text((cx + 2, top), n, fill=(200, 200, 160), font=font)
            cell = Image.new("RGBA", (CANVAS, CANVAS), (150, 125, 90, 255))
            cell.alpha_composite(s[min(t, len(s) - 1)])
            f.paste(cell.crop(RIG_BOX).resize((cw, ch), Image.NEAREST).convert("RGB"), (cx, top + 22))
        frames.append(f)
    path = HERE / "previews" / "beetle1_air_shot_redraw.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=100, loop=0)
    print(path, frames[0].size, len(frames), "frames")
    return path


def beside(kind: str = "poke", scale: int = 3, plays: int = 3) -> Path:
    """The flying loop (upper row) over a kind (lower row) in the five drawn facings, in step, at
    10 fps: to see that the kind's wings and bob are the loop's."""
    font = ImageFont.truetype("arial.ttf", 16)
    x0, y0, x1, y1 = BOX
    cw, ch = (x1 - x0) * scale, (y1 - y0) * scale
    rows = [("flying loop", [[L.fly_picture(d)] + frames_of("hover", d)[:FRAMES - 1] for d in DIRS5]),
            (GIFS[kind][0], [frames_of(kind, d) for d in DIRS5])]
    pad, top = 6, 30
    frames = []
    for t in range(FRAMES * plays):
        f = Image.new("RGB", (len(DIRS5) * (cw + pad) + pad, top + 2 * (ch + 22 + pad)), (30, 30, 30))
        dr = ImageDraw.Draw(f)
        dr.text((pad, 6), f"1x1 beetle, the flying loop (upper row) and {GIFS[kind][0]} (lower row), in step. "
                f"x{scale}, 10 fps.", fill=(240, 240, 240), font=font)
        for r, (name, seqs) in enumerate(rows):
            for i, (d, s) in enumerate(zip(DIRS5, seqs)):
                cx, cy = pad + i * (cw + pad), top + r * (ch + 22 + pad)
                dr.text((cx + 2, cy), d, fill=(200, 200, 160), font=font)
                cell = Image.new("RGBA", (CANVAS, CANVAS), (150, 125, 90, 255))
                cell.alpha_composite(s[t % len(s)])
                f.paste(cell.crop(BOX).resize((cw, ch), Image.NEAREST).convert("RGB"), (cx, cy + 22))
        frames.append(f)
    path = HERE / "previews" / f"beetle1_air_{kind}_beside_hover.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=100, loop=0)
    print(path, frames[0].size, len(frames), "frames")
    return path


RIG_BOX = (4, 22, 92, 74)


RIG_TITLE = {"shot": ("the slingshot in the air", "rest, aim, aim, drawing, drawn, release, lowering, lowering"),
             "poke": ("its work in the air, the stick poked down twice", "rest, down, bottom, up, down, bottom, up, "
                      "rest")}


def rig_sheet(scale: int = 4, dirs: tuple[str, ...] = DIRS5, name: str = "beetle1_rig_air_shot",
              act: str = "shot") -> Path:
    """An act's stick figures (the air shot, or the poke), every frame over the flying picture (faint),
    the facings given."""
    font = ImageFont.truetype("arial.ttf", 20)
    rows = [[figure(L.faint(L.fly_picture(d), 0.5), d, k, scale, RIG_BOX, act) for k in range(FRAMES)] for d in dirs]
    w, h = rows[0][0].size
    top = 64
    out = Image.new("RGBA", (w * FRAMES, top + h * len(rows)), (30, 30, 30, 255))
    dr = ImageDraw.Draw(out)
    what, steps = RIG_TITLE[act]
    dr.text((10, 8), f"1x1 beetle, {what}, the rig over the flying picture (try b): {steps}; the wings beating. "
            f"x{scale}.", fill="white", font=font)
    dr.text((10, 34), L.LEGEND, fill="white", font=ImageFont.truetype("arial.ttf", 17))
    for i, row in enumerate(rows):
        for k, im in enumerate(row):
            out.alpha_composite(im, (k * w, top + i * h))
        dr.text((8, top + i * h + 4), dirs[i], fill="yellow", font=font)
    path = HERE / "previews" / f"{name}.png"
    out.save(path)
    print(path, out.size)
    return path


# The air shot's words, rig_beetle1.py's ACT, ACT_OF and FACE in the air: it hovers, its wings
# beating, its legs hanging; facing east the near lower hand draws; facing north its body and wings
# hide the shot. The flier's description is the landing's (land_beetle1.py DESC). Henry, of the rig
# (2026-12-08): "for the north-east and north rigs, i suspect we might run into problems with the
# way the motion is almost totally concealed, but we can try it as is."
HOVERING = ("its lilac wings keep beating, sweeping up and down, while its raised wing cases hold still; its two "
            "legs hang still; it stays on the same spot in the air; no projectile, no effects")
SHOT_ACT = ("shoots its slingshot while hovering in the air: raises the slingshot in its upper hand and aims it "
            "straight ahead, its lower hand on the same side pulls the band back to its face, then lets go and the "
            "band snaps forward; then it lowers the slingshot; the stick stays upright in its other hand; " + HOVERING)
SHOT_ACT_OF = {"east": ("shoots its slingshot while hovering in the air: holds the slingshot out ahead in its far upper "
                        "hand and aims it straight ahead; its near lower hand reaches up to the slingshot, takes the "
                        "band and pulls it back to just in front of its face, the hand in plain view, holds it a "
                        "moment, then lets go and the band snaps forward; the hand drops back and it lowers the "
                        "slingshot; the stick stays upright in its other hand; " + HOVERING),
               "north-east": ("shoots its slingshot while hovering in the air: raises the slingshot in its upper hand "
                              "and aims it straight ahead, its lower hand on the same side pulls the band back to its "
                              "face, then lets go and the band snaps forward; then it lowers the slingshot; the stick "
                              "stays still in its other hand, hidden behind its wing; " + HOVERING)}
SHOT_FACE = {"north": ("It is seen from behind: its back is toward the viewer and it faces away, up the picture; it "
                       "never turns round, and its body and wings hide its arms and the slingshot as it shoots. It ")}
# The poke's words (Claude's), on the rig Henry passed ("Try this rig", 2026-12-09): the stick slides
# down through its grip, so the words say it stays one straight length; facing north-east and north
# the arm is behind the wings and only the tip shows below the body.
POKE_ACT = ("pokes its long wooden stick straight down below itself twice while hovering in the air: its upper hand "
            "pushes the stick down, the stick sliding down through its grip so its tip jabs below its feet, then "
            "draws it back up a little and pokes down again, then raises it back to where it started; the stick "
            "stays straight and one length; the slingshot stays in its other upper hand; " + HOVERING)
POKE_ACT_OF = {d: POKE_ACT.replace("its upper hand pushes", "its upper hand, hidden behind its wing, pushes")
                       .replace("its tip jabs below its feet", "only its tip shows, jabbing down below its feet")
               for d in ("north-east", "north")}
POKE_FACE = {"north": ("It is seen from behind: its back is toward the viewer and it faces away, up the picture; it "
                       "never turns round, and its body and wings hide its arms as it pokes. It ")}
ACT_TEXT = {"shot": (SHOT_FACE, SHOT_ACT_OF, SHOT_ACT), "poke": (POKE_FACE, POKE_ACT_OF, POKE_ACT)}


def draw_rigged(act: str, directions: list[str]) -> None:
    """PixelLab's skeleton animation draws an act's FRAMES frames per facing (the air shot, or the
    poke) from the flying picture, the pinned hover and the rig's poses: OUT/<act>/<facing>/<k>.png
    (a draw before is kept as <facing>_v1, _v2, ...)."""
    import json
    import pl
    from run_pl import to_img
    face, act_of, text = ACT_TEXT[act]
    for d in directions:
        body = {"description": L.DESC, "action": face.get(d, "") + act_of.get(d, text), "direction": d,
                "view": "high top-down", "first_frame": pl.b64(fly_file(d)),
                "first_frame_keypoints": keypoints(d, None, act), "rig": rig(d),
                "keypoints": [keypoints(d, k, act) for k in range(FRAMES)], "template_id": "mannequin",
                "seed": 1, "no_background": True}
        out = OUT / act / d
        if (out / "0.png").exists():
            n = 1
            while (OUT / act / f"{d}_v{n}").exists():
                n += 1
            out.rename(OUT / act / f"{d}_v{n}")
        out.mkdir(parents=True, exist_ok=True)
        (out / "request.json").write_text(json.dumps({k: v for k, v in body.items() if k != "first_frame"}, indent=1))
        r = L._post("/animate-with-skeleton-v3", body, 3, f"beetle1_air_{act}_{d}")
        j = pl.wait(r["background_job_id"])
        for i, x in enumerate(j["last_response"]["images"]):
            to_img(x).save(out / f"{i}.png")
        print("drew the air", act, d, len(j["last_response"]["images"]), "frames, usage", j.get("usage"))
        print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def act_sheet(act: str = "shot", scale: int = 4) -> Path:
    """Each drawn facing's frames of an act (the air shot, or the poke; upper row) over the rig's for
    the same frame (lower row)."""
    made = [d for d in DIRS5 if (OUT / act / d / "0.png").exists()]
    font = ImageFont.truetype("arial.ttf", 20)
    x0, y0, x1, y1 = RIG_BOX
    w, h = (x1 - x0) * scale, (y1 - y0) * scale
    top = 40
    out = Image.new("RGBA", (w * FRAMES, top + 2 * h * len(made)), (30, 30, 30, 255))
    dr = ImageDraw.Draw(out)
    dr.text((10, 10), f"1x1 beetle, {RIG_TITLE[act][0]} as drawn (each upper row) over the rig's frame (each "
            f"lower row), frames 0 to 7. x{scale}.", fill="white", font=font)
    for r, d in enumerate(made):
        for k in range(FRAMES):
            cell = Image.new("RGBA", (CANVAS, CANVAS), (150, 125, 90, 255))
            cell.alpha_composite(Image.open(OUT / act / d / f"{k}.png").convert("RGBA"))
            out.alpha_composite(cell.crop(RIG_BOX).resize((w, h), Image.NEAREST), (k * w, top + 2 * r * h))
            out.alpha_composite(figure(None, d, k, scale, RIG_BOX, act), (k * w, top + (2 * r + 1) * h))
        dr.text((8, top + 2 * r * h + 4), d, fill="yellow", font=font)
    path = HERE / "previews" / f"beetle1_air_{act}.png"
    out.save(path)
    print(path, out.size)
    return path


def rig_gif(scale: int = 4, dirs: tuple[str, ...] = DIRS5, name: str = "beetle1_rig_air_shot", act: str = "shot") -> Path:
    """An act's stick figures moving, the facings given, over the flying picture (faint), twice."""
    font = ImageFont.truetype("arial.ttf", 16)
    frames = []
    for k in ([None] * 4 + list(range(FRAMES))) * 2:
        cells = [figure(L.faint(L.fly_picture(d), 0.5), d, k, scale, RIG_BOX, act) for d in dirs]
        w, h = cells[0].size
        f = Image.new("RGBA", (w * len(cells), h + 50), (30, 30, 30, 255))
        dr = ImageDraw.Draw(f)
        dr.text((8, 6), f"1x1 beetle, {RIG_TITLE[act][0]}, the rig over the flying picture (try b), "
                f"frame {0 if k is None else k + 1} of {FRAMES}. x{scale}.", fill="white", font=font)
        dr.text((8, 28), L.LEGEND, fill="white", font=ImageFont.truetype("arial.ttf", 13))
        for i, c in enumerate(cells):
            f.alpha_composite(c, (i * w, 50))
            dr.text((i * w + 6, 54), dirs[i], fill="yellow", font=font)
        frames.append(f.convert("RGB"))
    path = HERE / "previews" / f"{name}.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=130, loop=0)
    print(path, frames[0].size)
    return path


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "draw":
        args = sys.argv[2:]
        draw_text([a for a in args if a in TEXT], [a for a in args if a not in TEXT] or None)
    elif cmd == "seeds":
        args = sys.argv[2:]
        draw_seeds(args[0], args[1], [int(a) for a in args[2:]])
    elif cmd == "steady":
        args = sys.argv[2:]
        draw_steady(next((a for a in args if not a.isdigit()), "north"), [int(a) for a in args if a.isdigit()] or [1])
    elif cmd == "tries":
        tries_gif(*sys.argv[2:4])
    elif cmd == "gif":
        for k in sys.argv[2:] or list(TEXT):
            gif(k)
    elif cmd in ("draw_shot", "draw_poke"):
        draw_rigged(cmd[5:], sys.argv[2:] or DIRS5)
    elif cmd in ("shot_sheet", "poke_sheet"):
        act_sheet(cmd[:4])
    elif cmd == "redrawn":
        redrawn(sys.argv[2:])
    elif cmd == "beside":
        beside(*sys.argv[2:3])
    elif cmd == "rig":
        act = "poke" if sys.argv[2:3] == ["poke"] else "shot"
        dirs = tuple(a for a in sys.argv[2:] if a != "poke") or DIRS5
        name = f"beetle1_rig_air_{act}" + ("" if dirs == DIRS5 else "_" + "_".join(dirs))
        rig_sheet(dirs=dirs, name=name, act=act)
        rig_gif(dirs=dirs, name=name, act=act)
    else:
        print(__doc__)
