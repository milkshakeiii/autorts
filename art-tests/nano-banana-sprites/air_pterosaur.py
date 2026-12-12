#!/usr/bin/env python3
"""The 3x3 pterosaur's animations in the air (design/art.md, "The 3x3 pterosaur").

Its flying pictures are PixelLab's turn given Henry's front and back (pterosaur.py STANCE, try a): south, south-east,
east, north-east and north, the west side the east mirrored, as the game draws it. Henry: "it will need to hover
since all flying units do in this RTS". Its flying loop, also its idle, is drawn as the beetle fliers' passed
(air_beetle1.py draw): PixMiniMax from text, from the flying picture and toward it as the last frame, 8 frames,
1 generation a facing, the text saying where it faces facing north and south.

    python air_pterosaur.py draw KIND.. [DIR ..]  # PixMiniMax from TEXT: OUT/<kind>/<facing>/<k>.png
    python air_pterosaur.py tries KIND SEED.. [DIR ..]  # KIND again, a try for each seed: OUT/<kind>_s<seed>/
    python air_pterosaur.py gif FOLDER            # previews/pterosaur_<folder>.gif: all eight facings at 10 fps
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

import pterosaur as P

HERE = Path(__file__).resolve().parent
OUT = HERE / "raw" / "pixellab" / "pterosaur" / "air"
DIRS5 = ["south", "south-east", "east", "north-east", "north"]
DIRS8 = ["south", "south-east", "east", "north-east", "north", "north-west", "west", "south-west"]
MIRROR = {"south-west": "south-east", "west": "east", "north-west": "north-east"}
# The flying pictures are 128 px, the pterosaur 98 px across and 73 tall in the middle (*Claude's measure*). Its
# wings beat up and down past that, so each is drawn on CANVAS px, the picture in the middle (*Claude's choice*).
CANVAS = 160
GROUND = (146, 124, 88, 255)
SUBJECT = ("a giant grey Quetzalcoatlus pterosaur with a long neck, a huge pointed beak, a small blue crest, broad "
           "dark grey leathery wings, two thin legs, and two brown leather straps crossing on its chest")
assert len(SUBJECT) <= 300
FLY_POSE = ("hovering upright in the air, its long neck raised, its leathery wings spread wide to either side in a "
            "shallow V, its two thin legs hanging down below it")
# Facing north and south the text says where it faces, as the beetle fliers' did (air_beetle1.py FACES).
FACES = {"north": ("It is seen from behind: its back is toward the viewer and it faces away, up the picture; it never "
                   "turns round. It "),
         "south": "It faces the viewer, down the picture, and keeps facing the viewer. It "}
# Claude's text, on the 1x1 beetle's flying loop (air_beetle1.py TEXT and STEADY): a big flier's wings beat
# slowly, once in the loop; its body rises and sinks once with the beat (Henry, of the 1x1's: north "jumps up and
# down too much", where it bobbed twice).
TEXT = {"hover": ("hovers in place in the air: its broad leathery wings make one slow, powerful beat, sweeping down "
                  "and then back up to where they started, while its body rises a little on the downstroke and "
                  "sinks back once; its long neck and head stay steady and keep facing the same way; its two legs "
                  "hang still; it stays on the same spot; no other effects")}
# Henry, of it: "i think it would be better if there was some gentle body motion rather than being perfectly
# stiff. also, the east movement looks circular, not like flapping wings up and down." *Claude's read* of east:
# the wings swing up behind its head, out back, down, then forward across its chest, a circle round its shoulders.
# So the second text gives the body its own gentle motion with the beat, and facing east, side-on, says the wings
# rise straight up above its back and fall straight down below its belly (rigging.md: name what's wanted).
BODY_MOTION = ("its whole body moves gently with the beat: its long neck bends and lifts a little, its body tips "
               "forward and back slightly, and its two legs swing a little")
TEXT["hover_r2"] = ("hovers in place in the air: its broad leathery wings make one slow, powerful beat, sweeping down "
                    f"and then back up to where they started; {BODY_MOTION}; its head keeps facing the same way; it "
                    "stays on the same spot; no other effects")
SIDE_ON = ("hovers in place in the air, seen from the side: its broad leathery wings make one slow, powerful beat, "
           "flapping straight up and down at its shoulders, rising high above its back, then sweeping straight down "
           "until they hang below its belly, then rising again to where they started, beside its body the whole "
           f"time; {BODY_MOTION}; its head keeps facing the same way; it stays on the same spot; no other effects")
TEXT_BY = {("hover_r2", "east"): SIDE_ON}  # (kind, facing): a facing's own text
LOOPS = {"hover": True, "hover_r2": True}  # does it end back on the flying picture?
GIFS = {"hover": ("flying loop", 3), "hover_r2": ("flying loop, second text", 3)}  # title, plays
# Claude's read and measure of the two tries (seeds 1 and 2): the head sways 3 to 8 px to the side with the beat,
# and facing east the neck bends forward and down; facing east the wings rise straight up above its back, then
# sweep down to hang below its belly. Facing north a beak pokes out at the head's left in frames 2 to 5, dark
# red-brown in seed 1, orange in seed 2. *Claude's pick:* seed 1.
# Henry: "Seed 2". So its flying loop is the second text's seed 2 in every facing.
PICK = {"hover": "hover_r2_s2"}  # kind: the draw's folder under OUT
# Then: "we just need to fix the orange beak in the north". So facing north it is drawn again (hover_r2n), in tries by
# seed, the second text's body motion kept but its head held in line with its neck, the back of its head toward the
# viewer and its face out of sight beyond it, as the 1x1 beetle's north loop hid its tools (air_beetle1.py STEADY,
# which passed).
TEXT["hover_r2n"] = ("hovers in place in the air: its broad leathery wings make one slow, powerful beat, sweeping down "
                     "and then back up to where they started; its whole body moves gently with the beat: its long neck "
                     "bends and lifts a little, its body tips forward and back slightly, and its two legs swing a "
                     "little; its head stays straight in line with its neck, the back of its head and its blue crest "
                     "toward the viewer, its face out of sight beyond it; it stays on the same spot; no other effects")
LOOPS["hover_r2n"] = True
GIFS["hover_r2n"] = ("flying loop facing north, again", 3)
# Claude's count and read of the three tries (seeds 1 to 3): no orange in any frame, and no beak shows; the head
# is the back of its head and its crest in every frame. Each sways its crest 2 to 3 px to the side and lifts it 4
# to 6 with the beat, as seed 2 did; seed 2's try moves as Henry's seed 2 did to within a pixel (*Claude's
# measure*). *Claude's pick:* hover_r2n_s2.
PICK_BY: dict[tuple[str, str], str] = {("hover", "north"): "hover_r2n_s2"}  # (kind, facing): its own folder, over PICK
# Henry: "r2n_s2 passes". So the flying loop passes in every facing.

# Its actions, all in the air (fliers stay up). Henry, asked: melee "Beak stab", special "Crest flare", work "Wing
# fanning"; its ranged is the set's pulsed laser eyes ("laser eyes but they're pulses isntead of a beam"), the
# pulses drawn later by script, so the animation is the glare alone, as the raptor's was (anim_raptor.py ranged_r4);
# its death burns up in the sky, as the beetle fliers' did (air_beetle1.py air_death), the flame's colour left to
# PixelLab. Claude's texts; each keeps the flying loop's slow wingbeat, and all but the death end back on the
# flying picture.
BEATING = "its wings keep beating slowly"
TEXT["melee"] = ("stabs with its beak: it draws its long neck back, then darts its head forward hard, the way it "
                 "faces, stabbing with its huge pointed beak, then pulls its head back to where it started; "
                 f"{BEATING}; its two legs hang still; it stays on the same spot in the air; no other effects")
TEXT["ranged"] = ("glares at its target: it thrusts its head forward and down, the way it faces, its neck stretched "
                  "out, and holds it there, steady, then lifts its head back to where it started in one smooth "
                  f"motion; {BEATING}; its two legs hang still; it stays on the same spot in the air; no projectile, "
                  "no other effects")
TEXT["special"] = ("calls out with its crest aglow: it throws its head back and opens its beak wide, and its blue "
                   "crest glows bright and pulses twice with soft light; then the glow fades, it closes its beak and "
                   f"lowers its head back to where it started; {BEATING}; its two legs hang still; it stays on the "
                   "same spot in the air; no other effects")
TEXT["work"] = ("works on something on the ground below it: its neck bends and its head looks down at the ground "
                "below, and it beats its broad leathery wings hard and fast straight downward, again and again, "
                "fanning the ground below it, its body staying at the same height; then it lifts its head back to "
                "where it started; its two legs hang still; it stays on the same spot in the air; no dust, no other "
                "effects")
TEXT["death"] = ("dies in the air: struck hard, it bursts into flame, its wings burn away, its body blackens and "
                 "cracks, and it crumbles apart into ash and embers that scatter and fade, burning up in the sky "
                 "until nothing is left; it does not fall to the ground")
LOOPS.update(melee=True, ranged=True, special=True, work=True, death=False)
GIFS.update(melee=("melee, the beak stab", 2), ranged=("ranged, the glare (its pulses drawn later)", 2),
            special=("special, the crest flare", 2), work=("work, the wing fanning", 2),
            death=("death, burning up in the sky", 2))
# Claude's read and count of them: melee, ranged and death read in every facing but north; the beak stabs and the
# head thrusts the way it faces, and it bursts into flame, blackens and crumbles to embers. Facing north the melee
# turns its face to the viewer, and the special (36 to 69 px) and work (15 to 44) show the orange beak again, as the
# hover's seed 2 did; the ranged's north shows a dark red beak at the head's left. The work drew dust or pebbles
# below it in four facings, though its text said none. So facing north each but the death is drawn again, the
# hover's fix in its text (hover_r2n): its head in line with its neck, the face out of sight beyond it.
HIDDEN = ("its head stays straight in line with its neck, the back of its head and its blue crest toward the viewer, "
          "its face out of sight beyond it")
TEXT["melee_n"] = ("stabs with its beak, away from the viewer: it draws its long neck back, then darts its head forward "
                   f"hard, up the picture, stabbing with its huge pointed beak, then pulls its head back to where it "
                   f"started; {HIDDEN}; {BEATING}; its two legs hang still; it stays on the same spot in the air; no "
                   "other effects")
TEXT["ranged_n"] = ("glares at its target, away from the viewer: it thrusts its head forward, up the picture, its neck "
                    "stretched out, and holds it there, steady, then lifts its head back to where it started in one "
                    f"smooth motion; {HIDDEN}; {BEATING}; its two legs hang still; it stays on the same spot in the "
                    "air; no projectile, no other effects")
TEXT["special_n"] = ("calls out with its crest aglow: it lifts its head high, and its blue crest glows bright and "
                     "pulses twice with soft light; then the glow fades and it lowers its head back to where it "
                     f"started; {HIDDEN}; {BEATING}; its two legs hang still; it stays on the same spot in the air; no "
                     "other effects")
TEXT["work_n"] = ("works on something on the ground below it: its neck bends forward and its head looks down at the "
                  "ground beyond it, and it beats its broad leathery wings hard and fast straight downward, again and "
                  "again, fanning the ground below it, its body staying at the same height; then it lifts its head "
                  f"back to where it started; {HIDDEN}; its two legs hang still; it stays on the same spot in the air; "
                  "no dust, no other effects")
for _k in ("melee", "ranged", "special", "work"):
    LOOPS[f"{_k}_n"] = True
    GIFS[f"{_k}_n"] = (GIFS[_k][0] + ", north again", 2)
# Claude's read and count of them: the melee now stabs up the picture, the beak a long spike beyond the crest, no
# face; the special lifts its head, the crest's glow over it, 0 to 25 orange px in four frames. The ranged turned
# its head to the left, its orange beak showing (25 to 32 px), and the work looked down, its beak showing (8 to
# 45). So the ranged again in tries by seed, and the work's head held raised (work_n2), as looking down at the
# ground turns its beak to the viewer (*Claude's read*).
TEXT["work_n2"] = ("works on something on the ground below it: it beats its broad leathery wings hard and fast "
                   "straight downward, again and again, fanning the ground below it, its body staying at the same "
                   f"height; its head stays raised and still; {HIDDEN}; its two legs hang still; it stays on the same "
                   "spot in the air; no dust, no other effects")
LOOPS["work_n2"] = True
GIFS["work_n2"] = (GIFS["work"][0] + ", north again, its head raised", 2)
# Claude's count and read of those: both work_n2 tries have no orange and no beak, the wings beating hard down;
# *Claude's pick:* seed 2, its beat the bigger. Both ranged_n tries still turn the head left, the orange beak
# showing (10 to 31 px). So the ranged's north again with the melee_n wording, which stabbed straight up the
# picture: the neck stretched forward hard, up the picture, and held there.
TEXT["ranged_n3"] = ("glares at its target, away from the viewer: it stretches its long neck forward hard, up the "
                     "picture, its head pointing straight away from the viewer, and holds it there, steady, then pulls "
                     f"its head back to where it started; {HIDDEN}; {BEATING}; its two legs hang still; it stays on "
                     "the same spot in the air; no projectile, no other effects")
LOOPS["ranged_n3"] = True
GIFS["ranged_n3"] = (GIFS["ranged"][0] + ", north again, as the melee's", 2)
# Claude's read and count: seed 1 turned its face to the viewer, the beak down the picture (58 to 76 orange px);
# seed 2 points its head straight up the picture, but the tip of its beak beyond the crest is orange (8 to 41 px),
# where its beak is grey. So once more, the beak's grey named.
TEXT["ranged_n4"] = TEXT["ranged_n3"].replace("its head pointing straight away from the viewer",
                                              "its head and its long grey beak, the same grey as its neck, pointing "
                                              "straight away from the viewer")
assert TEXT["ranged_n4"] != TEXT["ranged_n3"]
LOOPS["ranged_n4"] = True
GIFS["ranged_n4"] = (GIFS["ranged"][0] + ", north again, its beak grey", 2)
# Claude's count and read: both tries point the head and its grey beak straight up the picture, no orange; *Claude's
# pick:* seed 2, its thrust and return the clearer. So, for Henry to judge, each action as first drawn, and facing
# north the tries above.
PICK.update(melee="melee", ranged="ranged", special="special", work="work", death="death")
PICK_BY.update({("melee", "north"): "melee_n", ("ranged", "north"): "ranged_n4_s2",
                ("special", "north"): "special_n", ("work", "north"): "work_n2_s2"})


def fly_picture(d: str) -> Image.Image:
    """The flying picture facing d, on CANVAS px, the west side the east mirrored."""
    im = Image.open(P.STANCE / f"{MIRROR.get(d, d)}.png").convert("RGBA")
    out = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    out.alpha_composite(im, ((CANVAS - im.width) // 2, (CANVAS - im.height) // 2))
    return out.transpose(Image.Transpose.FLIP_LEFT_RIGHT) if d in MIRROR else out


def fly_file(d: str) -> Path:
    p = OUT / "start" / f"{d}.png"
    if not p.exists():
        p.parent.mkdir(parents=True, exist_ok=True)
        fly_picture(d).save(p)
    return p


def _draw(kind: str, d: str, text: str, folder: str, seed: int | None = None) -> Path:
    """PixMiniMax draws kind facing d from text, from the flying picture, toward it as the last frame if the kind
    ends there: OUT/<folder>/<facing>/<k>.png, every image it returns (0 is the first frame)."""
    import pl
    from land_beetle1 import _post
    from run_pl import to_img
    body = {"first_frame": pl.b64(fly_file(d)), "description": FACES.get(d, "") + text, "frame_count": 8,
            "no_background": True, "direction": d, "view": "high top-down", "subject_description": SUBJECT,
            "initial_pose": FLY_POSE}
    if LOOPS[kind]:
        body["last_frame"] = pl.b64(fly_file(d))
    if seed is not None:
        body["seed"] = seed
    r = _post("/animate-pixminimax", body, 2, f"pterosaur_{folder}_{d}")
    j = pl.wait(r["background_job_id"])
    out = OUT / folder / d
    out.mkdir(parents=True, exist_ok=True)
    imgs = j["last_response"]["images"]
    for k, x in enumerate(imgs):
        to_img(x).save(out / f"{k}.png")
    print(folder, d, len(imgs), "images, usage", j.get("usage"), flush=True)
    return out


def draw(kinds: list[str], directions: list[str] | None = None) -> None:
    """Each kind from TEXT in each facing, at once: OUT/<kind>/<facing>/."""
    from concurrent.futures import ThreadPoolExecutor
    import pl
    jobs = [(k, d) for k in kinds for d in directions or DIRS5]
    with ThreadPoolExecutor(min(5, len(jobs))) as ex:
        list(ex.map(lambda kd: _draw(kd[0], kd[1], TEXT_BY.get(kd, TEXT[kd[0]]), kd[0]), jobs))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def tries(kind: str, seeds: list[int], directions: list[str] | None = None) -> None:
    """A kind from TEXT in each facing, a try for each seed, at once: OUT/<kind>_s<seed>/<facing>/."""
    from concurrent.futures import ThreadPoolExecutor
    import pl
    jobs = [(d, s) for s in seeds for d in directions or DIRS5]
    with ThreadPoolExecutor(min(5, len(jobs))) as ex:
        list(ex.map(lambda ds: _draw(kind, ds[0], TEXT_BY.get((kind, ds[0]), TEXT[kind]), f"{kind}_s{ds[1]}",
                                     ds[1]), jobs))
    print(f"PixelLab used so far: ~{pl.gens_used():.0f} generations of {pl.allowed():.0f} allowed")


def frames_of(kind: str, d: str) -> list[Image.Image]:
    """A kind's frames facing d, the first frame left out (it is the flying picture), mirrored for the west side."""
    src = OUT / kind / MIRROR.get(d, d)
    fs = [Image.open(p).convert("RGBA") for p in sorted(src.glob("*.png"), key=lambda p: int(p.stem))][1:]
    return [f.transpose(Image.Transpose.FLIP_LEFT_RIGHT) for f in fs] if d in MIRROR else fs


def gif(kind: str, scale: int = 2) -> Path:
    """A kind (or a try's folder, <kind>_s<seed>) in all eight facings, 4x2, at 10 fps, cut to the box every frame
    fits in."""
    base, _, seed = kind.partition("_s")
    title, plays = GIFS[base]
    title += f", seed {seed}" if seed else ""
    seqs = {d: frames_of(kind, d) * plays for d in DIRS8}
    boxes = [f.getbbox() for s in seqs.values() for f in s if f.getbbox()]
    x0, y0 = min(b[0] for b in boxes) - 4, min(b[1] for b in boxes) - 4
    x1, y1 = max(b[2] for b in boxes) + 4, max(b[3] for b in boxes) + 4
    cw, ch = (x1 - x0) * scale, (y1 - y0) * scale
    font = ImageFont.truetype("arial.ttf", 16)
    cols, top, pad = 4, 30, 6
    frames = []
    for t in range(max(len(s) for s in seqs.values())):
        f = Image.new("RGB", (cols * (cw + pad) + pad, top + 2 * (ch + 22 + pad)), (30, 30, 30))
        dr = ImageDraw.Draw(f)
        dr.text((pad, 6), f"3x3 pterosaur, {title}, PixMiniMax from text. x{scale}, 10 fps; the west side flipped "
                "from the east.", fill=(240, 240, 240), font=font)
        for i, d in enumerate(DIRS8):
            cx, cy = pad + (i % cols) * (cw + pad), top + (i // cols) * (ch + 22 + pad)
            dr.text((cx + 2, cy), d, fill=(200, 200, 160), font=font)
            cell = Image.new("RGBA", (CANVAS, CANVAS), GROUND)
            s = seqs[d]
            cell.alpha_composite(s[t % len(s)])
            f.paste(cell.crop((x0, y0, x1, y1)).resize((cw, ch), Image.NEAREST).convert("RGB"), (cx, cy + 22))
        frames.append(f)
    path = HERE / "previews" / f"pterosaur_{kind}.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=100, loop=0)
    print(path, frames[0].size, len(frames), "frames")
    return path


def north_tries(folders: list[str], scale: int = 3) -> Path:
    """previews/pterosaur_hover_north_tries.gif: facing north, each folder's loop side by side at 10 fps, x3, with
    how many orange px each frame has (hue 15 to 50, saturated and bright: the orange beak)."""
    import colorsys
    seqs = {f: frames_of(f, "north") for f in folders}
    boxes = [im.getbbox() for s in seqs.values() for im in s if im.getbbox()]
    x0, y0 = min(b[0] for b in boxes) - 4, min(b[1] for b in boxes) - 4
    x1, y1 = max(b[2] for b in boxes) + 4, max(b[3] for b in boxes) + 4
    cw, ch = (x1 - x0) * scale, (y1 - y0) * scale
    font = ImageFont.truetype("arial.ttf", 16)

    def orange(im: Image.Image) -> int:
        a = np.asarray(im).reshape(-1, 4)
        a = a[a[:, 3] > 128][:, :3] / 255
        hsv = np.array([colorsys.rgb_to_hsv(*c) for c in a])
        return int(((hsv[:, 0] * 360 > 15) & (hsv[:, 0] * 360 < 50) & (hsv[:, 1] > 0.5) & (hsv[:, 2] > 0.5)).sum())
    for f, s in seqs.items():
        print(f, "orange px a frame", [orange(im) for im in s])
    frames = []
    for t in range(8 * 3):
        out = Image.new("RGB", (len(folders) * (cw + 6) + 6, ch + 56), (30, 30, 30))
        dr = ImageDraw.Draw(out)
        dr.text((6, 6), f"3x3 pterosaur, flying loop facing north: Henry's seed 2, then the tries. x{scale}, 10 fps.",
                fill=(240, 240, 240), font=font)
        for i, (f, s) in enumerate(seqs.items()):
            cx = 6 + i * (cw + 6)
            dr.text((cx + 2, 28), f, fill=(200, 200, 160), font=font)
            cell = Image.new("RGBA", (CANVAS, CANVAS), GROUND)
            cell.alpha_composite(s[t % len(s)])
            out.paste(cell.crop((x0, y0, x1, y1)).resize((cw, ch), Image.NEAREST).convert("RGB"), (cx, 50))
        frames.append(out)
    path = HERE / "previews" / "pterosaur_hover_north_tries.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=100, loop=0)
    print(path, frames[0].size)
    return path


def gif_pick(kind: str, scale: int = 2) -> Path:
    """previews/pterosaur_<kind>.gif: a kind as picked (PICK, and PICK_BY facing by facing) in all eight facings."""
    folders = {d: PICK_BY.get((kind, MIRROR.get(d, d)), PICK[kind]) for d in DIRS8}
    title, plays = GIFS[kind]
    seqs = {d: frames_of(folders[d], d) * plays for d in DIRS8}
    boxes = [f.getbbox() for s in seqs.values() for f in s if f.getbbox()]
    x0, y0 = min(b[0] for b in boxes) - 4, min(b[1] for b in boxes) - 4
    x1, y1 = max(b[2] for b in boxes) + 4, max(b[3] for b in boxes) + 4
    cw, ch = (x1 - x0) * scale, (y1 - y0) * scale
    font = ImageFont.truetype("arial.ttf", 16)
    cols, top, pad = 4, 30, 6
    frames = []
    for t in range(max(len(s) for s in seqs.values())):
        f = Image.new("RGB", (cols * (cw + pad) + pad, top + 2 * (ch + 22 + pad)), (30, 30, 30))
        dr = ImageDraw.Draw(f)
        dr.text((pad, 6), f"3x3 pterosaur, {title} as picked. x{scale}, 10 fps; the west side flipped from the east.",
                fill=(240, 240, 240), font=font)
        for i, d in enumerate(DIRS8):
            cx, cy = pad + (i % cols) * (cw + pad), top + (i // cols) * (ch + 22 + pad)
            dr.text((cx + 2, cy), f"{d} ({folders[d]})", fill=(200, 200, 160), font=font)
            cell = Image.new("RGBA", (CANVAS, CANVAS), GROUND)
            s = seqs[d]
            cell.alpha_composite(s[t % len(s)])
            f.paste(cell.crop((x0, y0, x1, y1)).resize((cw, ch), Image.NEAREST).convert("RGB"), (cx, cy + 22))
        frames.append(f)
    path = HERE / "previews" / f"pterosaur_{kind}.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=100, loop=0)
    print(path, frames[0].size, len(frames), "frames")
    return path


def motion(kind: str = "hover") -> None:
    """*Claude's measure* of a loop, facing by facing: how far its outline's top, bottom and middle move, frame by
    frame, from the flying picture's."""
    for d in DIRS5:
        base = np.asarray(fly_picture(d))[..., 3] > 0
        ys, xs = np.nonzero(base)
        b = (ys.min(), ys.max(), ys.mean())
        row = []
        for f in frames_of(kind, d):
            a = np.asarray(f)[..., 3] > 0
            ys, xs = np.nonzero(a)
            row.append(f"{ys.min() - b[0]:+d}/{ys.max() - b[1]:+d}/{ys.mean() - b[2]:+.1f}")
        print(d, "top/bottom/middle", " ".join(row))


if __name__ == "__main__":
    cmd, args = (sys.argv[1], sys.argv[2:]) if len(sys.argv) > 1 else ("", [])
    if cmd == "draw":
        kinds = [a for a in args if a in TEXT]
        draw(kinds, [a for a in args if a in DIRS8] or None)
    elif cmd == "tries":
        ds = [a for a in args[1:] if a in DIRS8]
        tries(args[0], [int(a) for a in args[1:] if a.isdigit()], ds or None)
    elif cmd == "gif":
        gif(args[0])
    elif cmd == "gif_pick":
        gif_pick(args[0])
    elif cmd == "north_tries":
        north_tries(args)
    elif cmd == "motion":
        motion(*args)
    else:
        print(__doc__)
