"""Exports the test units' sprites for the game's movement demo.

Henry, 2026-12-05: "we should probably do a playable movement demo to check if thte
animations string together acceptably as well."

Reads PixelLab's frames from raw/ (not committed) and writes, for the client:
- crates/client/assets/test-sprites/atlas.png: every frame, as an indexed PNG whose
  palette entries 56 to 255 are the sprites' colours, mapped into the game's palette.
  Index 0 is transparent.
- crates/client/assets/test-sprites/sprites.txt: where each frame is in the atlas, the
  point it stands on (its feet, see design/sprite-sheets.md), where its feet are (for
  the cliff jumps' takeoff and landing), and each walk's stride.

The west side is the east side flipped, as the tests judged it. Facings, in order:
S, SE, E, NE, N, NW, W, SW.

    python export_demo.py
"""

from __future__ import annotations

from pathlib import Path

import numpy as np
from PIL import Image

import projectile
from check import _feet, _feet_anchor, _feet_lr, _place_anim, load_char, opaque

HERE = Path(__file__).resolve().parent
OUT = HERE.parents[1] / "crates" / "client" / "assets" / "test-sprites"
FIRST_INDEX = 56  # palette entries below this are the game's own
FACINGS = ["south", "south-east", "east", "north-east", "north", "north-west", "west", "south-west"]
MADE = ["south", "south-east", "east", "north-east", "north"]
MIRROR = {"north-west": "north-east", "west": "east", "south-west": "south-east"}
# The screen direction each facing walks in, to find the planted foot's backward shift.
DIRV = {"east": (1, 0), "south": (0, 1), "north": (0, -1), "south-east": (1, 1), "north-east": (1, -1)}

# Each unit: speed in px a second; size (1 small to 4 huge); whether a tail hangs below
# its feet facing north; and where each animation comes from, per made facing:
# (route, animation) or a dict of facing -> (route, animation).
UNITS = {
    "scout": dict(speed=40, size=1, tail_north=False,
                  stand="l1", walk=("l1", "walk_pmm"), jump=("l1", "jump")),
    # Its north and south were remade straight (SMALL_SWIM_CLIMB.md, round 3). Size 4:
    # its body is 112 px long facing east, and at size 3 (a 16 px footprint) two
    # walking together overlapped by half.
    "dinosaur": dict(speed=80, size=4, tail_north=True,
                     stand="l2ns",
                     walk={"south": ("l2ns", "walk_pmm"), "north": ("l2ns", "walk_pmm"),
                           "south-east": ("l2", "walk_pmm"), "east": ("l2", "walk_pmm"),
                           "north-east": ("l2", "walk_pmm")},
                     jump={"south": ("l2", "jump_r2"), "north": ("l2", "jump_r2"),
                           "south-east": ("l2", "jump"), "east": ("l2", "jump"), "north-east": ("l2", "jump")}),
    # Six legs, no jump: it walks, and takes the ramps. PixelLab's template walk gave
    # each facing its own gait, and skel_walk.py's first try at one gait in every facing,
    # ("skel", "walk"), was "a huge disaster" (Henry). The walk drawn from one rig built
    # in 3D (rig3d.py, design/rigging.md) has one gait in every facing. Henry, on it:
    # "looks pretty good", then, after the last fixes, "Yes, tusks fixed" and "Yes, keep
    # it"; asked whether to use it here: "Yes, use it". It stands in rig3d.py's
    # standing pictures, which are drawn larger than the template walk's.
    # Its ranged attack, the crystal shot PixMiniMax drew from text (run_pl.py crystal), from
    # the copy of it PixelLab knows as megabeast_se, route rig. Henry: "overall these seem
    # totally acceptable. I need to see them in game to but sure … let's just put them in".
    # Its work, the dig PixelLab drew from rig3d.py's rig (north lunges instead). Henry:
    # "alright put a backlog item to fix those grey pixels in the east facing and put it in".
    # Its melee attack, the gore PixelLab drew from rig3d.py's rig (north lunges instead).
    # Henry: "put it in the demo and make a backlog item to make it more vicious".
    # Its special, the crest flaring, PixMiniMax drew from text like the crystal shot.
    # Henry: "Into the demo".
    # Its crystal shot's projectile and impact, from projectile.py: crystal 3, tumbling,
    # landing in impact 1 (Henry: "Impact 1").
    "megabeast": dict(speed=36, size=4, tail_north=False, stand="rig3d", walk=("rig3d", "walk"), jump=None,
                      attack=("megabeast_se", "rig", "ranged"), work="dig", melee="gore",
                      special=("megabeast_se", "rig", "special"), shot=True),
}


def skel_walk(unit: str, facing: str) -> list[np.ndarray]:
    """A walk skel_walk.py had PixelLab draw from one gait."""
    d = HERE / "raw" / "pixellab" / f"{unit}_l2" / "skel_walk" / facing
    return [np.asarray(Image.open(d / f"walk_{i}.png").convert("RGBA")) for i in range(8)]


RIG3D = HERE / "raw" / "pixellab"


def rig3d_stand(unit: str, facing: str) -> np.ndarray:
    """A standing picture rig3d.py drew its walk from."""
    return np.asarray(Image.open(RIG3D / f"{unit}_se" / "stance" / f"{facing}.png").convert("RGBA"))


def rig3d_walk(unit: str, facing: str) -> list[np.ndarray]:
    """A walk PixelLab drew from rig3d.py's rig (north-east with the far hind leg spliced in)."""
    d = RIG3D / f"{unit}_se" / "rig3d" / facing
    return [np.asarray(Image.open(d / f"walk_{i}.png").convert("RGBA")) for i in range(8)]


def rig3d_act(unit: str, facing: str, kind: str | None) -> list[np.ndarray] | None:
    """An act PixelLab drew from rig3d.py's rig on the standing picture's canvas, the dig (its
    work) or the gore (its melee attack); None for none."""
    if kind is None:
        return None
    d = RIG3D / f"{unit}_se" / "rig3d" / kind / facing
    return [np.asarray(Image.open(d / f"{kind}_{i}.png").convert("RGBA")) for i in range(8)]


def source(spec, facing):
    if spec is None:
        return None
    return spec[facing] if isinstance(spec, dict) else spec


def measure_stride(frames: list[np.ndarray], facing: str, R: int = 16) -> float | None:
    """How far the planted foot moves per frame (design/sprite-sheets.md, section 3). Per
    pair of frames, take the feet band's pixels that don't stay put, and find the shift
    against the facing that keeps the most of them in place: the planted foot. The median
    over the cycle. It matched the hand measures (Dinosaur east 10.05 against 10.5, south
    4.55 against 4.5, scout east 2.0 against 2.25), but not facing north, where the body
    hides the feet, so north uses south's."""
    ux, uy = DIRV[facing]
    shifts = []
    n = len(frames)
    for k in range(n):
        a, b = frames[k], frames[(k + 1) % n]
        ma, mb = opaque(a), opaque(b)
        ys, _ = np.nonzero(ma)
        band = ys.max() - max(4, int(0.25 * (ys.max() - ys.min())))
        A, B = a[..., :3].astype(int), b[..., :3].astype(int)
        H, W = ma.shape
        mov = ma & ~(mb & (np.abs(A - B).sum(-1) < 30))
        mov[:band] = False
        my, mx = np.nonzero(mov)
        if len(my) < 3:
            continue
        best = (0, None)
        for dy in range(-R, R + 1):
            for dx in range(-R, R + 1):
                if dx * ux + dy * uy >= 0:
                    continue
                ty, tx = my + dy, mx + dx
                ok = (ty >= 0) & (ty < H) & (tx >= 0) & (tx < W)
                hit = mb[ty[ok], tx[ok]] & (np.abs(A[my[ok], mx[ok]] - B[ty[ok], tx[ok]]).sum(-1) < 40)
                if int(hit.sum()) > best[0]:
                    best = (int(hit.sum()), (dx, dy))
        if best[1]:
            shifts.append(float(np.hypot(*best[1])))
    return float(np.median(shifts)) if shifts else None


def cut(f: np.ndarray) -> bool:
    """Whether a picture runs off its canvas: opaque on an edge."""
    m = opaque(f)
    return bool(m[0].any() or m[-1].any() or m[:, 0].any() or m[:, -1].any())


def body_x(f: np.ndarray) -> float:
    return float(np.median(np.nonzero(opaque(f))[1]))


def flip(f: np.ndarray) -> np.ndarray:
    return f[:, ::-1].copy()


def feet_info(f: np.ndarray, tail: bool, ax: float, ay: float) -> str:
    """Where a frame's feet are, from its ground point: the lowest row left and right of
    the body's middle (_feet_lr), and the feet band's left and right ends, from its
    bottom 15% of rows (as the east-west cliff mock found the front and back foot)."""
    _, yl, yr = _feet_lr(f, tail)
    ys, xs = np.nonzero(opaque(f))
    sel = ys >= ys.max() - max(3, round(0.15 * (ys.max() - ys.min())))
    return f"{yl - ay:.1f} {yr - ay:.1f} {xs[sel].min() - ax:.1f} {xs[sel].max() - ax:.1f}"


def main() -> None:
    chars: dict[tuple[str, str], dict] = {}

    def char(unit, route):
        if (unit, route) not in chars:
            c = load_char(unit, route)
            if c is None:
                raise SystemExit(f"no PixelLab download for {unit} {route} in raw/")
            chars[(unit, route)] = c
        return chars[(unit, route)]

    # (unit, facing, anim, index, rgba, anchor x, anchor y, extra) per frame; an effect's
    # facing is None
    frames = []
    strides: dict[tuple[str, str], float] = {}
    launches: dict[tuple[str, str], tuple[float, float]] = {}
    for unit, cfg in UNITS.items():
        made = {}
        for facing in MADE:
            tail = cfg["tail_north"] and facing == "north"
            stand = rig3d_stand(unit, facing) if cfg["stand"] == "rig3d" else char(unit, cfg["stand"])["rot"][facing]
            wr, wk = source(cfg["walk"], facing)
            if wr == "skel":
                walk = skel_walk(unit, facing)
            elif wr == "rig3d":
                walk = rig3d_walk(unit, facing)
            else:
                walk = char(unit, wr)["anims"][(wk, facing)]
            js = source(cfg["jump"], facing)
            jump = char(unit, js[0])["anims"][(js[1], facing)] if js else None
            # The Dinosaur's standing pictures are on a 96 px canvas, and facing south,
            # south-east, east and north-east its tail or nose runs off it. Henry: "this
            # is about the dinosaur's nose and tail getting cut off". Its jump's first
            # frame is the same standing pose, drawn whole on a bigger canvas.
            if cut(stand) and jump is not None and not cut(jump[0]):
                print(f"{unit} {facing}: the standing picture runs off its canvas; standing in the jump's first frame")
                stand = jump[0]
            # Drawn by PixMiniMax from text: its attack (ranged) and its special.
            attack, special = [char(*cfg[k][:2])["anims"][(cfg[k][2], facing)] if cfg.get(k) else None
                               for k in ("attack", "special")]
            work = rig3d_act(unit, facing, cfg.get("work"))
            melee = rig3d_act(unit, facing, cfg.get("melee"))
            made[facing] = (stand, walk, jump, tail, attack, work, melee, special)
            if facing != "north" and facing != "north-east":
                s = measure_stride(walk, facing)
                strides[(unit, facing)] = s if s else 4.0
        strides[(unit, "north")] = strides[(unit, "south")]
        strides[(unit, "north-east")] = strides[(unit, "south-east")]
        for facing in FACINGS:
            src = MIRROR.get(facing, facing)
            stand, walk, jump, tail, attack, work, melee, special = made[src]
            if facing in MIRROR:
                stand, walk = flip(stand), [flip(f) for f in walk]
                jump = [flip(f) for f in jump] if jump else None
                attack = [flip(f) for f in attack] if attack else None
                work = [flip(f) for f in work] if work else None
                melee = [flip(f) for f in melee] if melee else None
                special = [flip(f) for f in special] if special else None
            strides[(unit, facing)] = strides[(unit, src)]
            sx, sy = body_x(stand), _feet(stand, tail)[1]
            frames.append((unit, facing, "stand", 0, stand, sx, sy, feet_info(stand, tail, sx, sy)))
            wy = _feet_anchor(walk, tail)[1]
            wx = float(np.mean([body_x(f) for f in walk]))
            for i, f in enumerate(walk):
                frames.append((unit, facing, "walk", i, f, wx, wy, feet_info(f, tail, wx, wy)))
            if jump:
                jy = _feet(jump[0], tail)[1]
                jx = body_x(jump[0])
                for i, f in enumerate(jump):
                    frames.append((unit, facing, "jump", i, f, jx, jy, feet_info(f, tail, jx, jy)))
            for name, act in (("attack", attack), ("special", special)):
                if not act:
                    continue
                # PixMiniMax drew it on a bigger canvas than the standing picture it
                # started from: it stands where the standing picture sits in its first and
                # last frames, as it ends standing.
                ox, oy = _place_anim(stand, act)
                tx, ty = sx + ox, sy + oy
                for i, f in enumerate(act):
                    frames.append((unit, facing, name, i, f, tx, ty, feet_info(f, tail, tx, ty)))
                if name == "attack" and cfg.get("shot"):
                    # Where its projectile leaves from: the burst, from the ground point.
                    held = np.zeros_like(act[0])
                    held[oy:oy + stand.shape[0], ox:ox + stand.shape[1]] = stand
                    bx, by = projectile.launch_point(held, act)
                    launches[(unit, facing)] = (bx - tx, by - ty)
            # The rig's acts are drawn on the standing picture's canvas, feet planted: they
            # stand where the standing picture does.
            for name, act in (("work", work), ("melee", melee)):
                for i, f in enumerate(act or []):
                    frames.append((unit, facing, name, i, f, sx, sy, feet_info(f, tail, sx, sy)))
        if cfg.get("shot"):
            # The projectile, tumbling, held by its middle; its impact, by where it lands.
            for i, f in enumerate(projectile.tumble(Image.open(projectile.OUT / f"{projectile.CHOSEN}.png"))):
                a = np.asarray(f.convert("RGBA"))
                frames.append((unit, None, "shot", i, a, a.shape[1] / 2, a.shape[0] / 2, ""))
            hit = projectile.impact_frames(projectile.HIT)
            foot = projectile.impact_foot(hit)
            for i, f in enumerate(hit):
                a = np.asarray(f)
                frames.append((unit, None, "hit", i, a, a.shape[1] / 2, foot + 0.5, ""))

    # One palette for every sprite: 200 colours from all their opaque pixels.
    px = np.concatenate([f[opaque(f)][:, :3] for (_, _, _, _, f, _, _, _) in frames])
    n_col = 256 - FIRST_INDEX
    sample = Image.fromarray(px.reshape(-1, 1, 3).astype(np.uint8), "RGB")
    pal_img = sample.quantize(colors=n_col, method=Image.Quantize.MEDIANCUT)
    pal = np.array(pal_img.getpalette()[: 3 * n_col], dtype=np.int32).reshape(-1, 3)

    def to_index(f: np.ndarray) -> np.ndarray:
        m = opaque(f)
        out = np.zeros(m.shape, np.uint8)
        cols = f[m][:, :3].astype(np.int32)
        uniq, inv = np.unique(cols, axis=0, return_inverse=True)
        d = ((uniq[:, None, :] - pal[None, :, :]) ** 2).sum(-1)
        out[m] = (FIRST_INDEX + d.argmin(1))[inv.ravel()].astype(np.uint8)
        return out

    # Crop each frame to its pixels and pack the atlas in shelves.
    crops = []
    for (unit, facing, anim, i, f, ax, ay, extra) in frames:
        ys, xs = np.nonzero(opaque(f))
        y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
        crops.append((unit, facing, anim, i, to_index(f)[y0:y1, x0:x1], ax - x0, ay - y0, extra))
    W = 1024
    x = y = shelf = 0
    places = []
    for c in crops:
        h, w = c[4].shape
        if x + w > W:
            x, y, shelf = 0, y + shelf + 1, 0
        places.append((x, y))
        x += w + 1
        shelf = max(shelf, h)
    H = y + shelf
    atlas = np.zeros((H, W), np.uint8)
    for c, (x, y) in zip(crops, places):
        h, w = c[4].shape
        atlas[y:y + h, x:x + w] = c[4]

    OUT.mkdir(parents=True, exist_ok=True)
    img = Image.fromarray(atlas, "P")
    full = [0] * (3 * FIRST_INDEX) + [int(v) for v in pal.ravel()]
    img.putpalette(full + [0] * (768 - len(full)))
    img.save(OUT / "atlas.png", optimize=True)

    lines = [
        "# The test units' sprites for the movement demo, from export_demo.py in",
        "# art-tests/nano-banana-sprites. Facings: S SE E NE N NW W SW.",
        "# unit NAME SPEED_PX_PER_S SIZE",
        "# stride NAME FACING PX_PER_WALK_FRAME",
        "# frame NAME FACING ANIM INDEX X Y W H ANCHOR_X ANCHOR_Y FOOT_L FOOT_R FEET_X0 FEET_X1",
        "#   (the anchor is the point the unit stands on, from the frame's top left;",
        "#    FOOT_L and FOOT_R are each foot's lowest row below the anchor, negative when",
        "#    lifted; FEET_X0 and FEET_X1 the feet band's ends, from the anchor)",
        "# effect NAME ANIM INDEX X Y W H ANCHOR_X ANCHOR_Y",
        "#   (its ranged attack's projectile, shot, tumbling, anchored at its middle, and",
        "#    its impact, hit, anchored where it lands)",
        "# launch NAME FACING DX DY",
        "#   (where the projectile leaves from in its ranged attack, from the ground point)",
    ]
    short = dict(zip(FACINGS, ["S", "SE", "E", "NE", "N", "NW", "W", "SW"]))
    for unit, cfg in UNITS.items():
        lines.append(f"unit {unit} {cfg['speed']} {cfg['size']}")
        for facing in FACINGS:
            lines.append(f"stride {unit} {short[facing]} {strides[(unit, facing)]:.2f}")
    for (unit, facing), (dx, dy) in launches.items():
        lines.append(f"launch {unit} {short[facing]} {dx:.1f} {dy:.1f}")
    for c, (x, y) in zip(crops, places):
        unit, facing, anim, i, a, ax, ay, extra = c
        h, w = a.shape
        if facing is None:
            lines.append(f"effect {unit} {anim} {i} {x} {y} {w} {h} {ax:.1f} {ay:.1f}")
        else:
            lines.append(f"frame {unit} {short[facing]} {anim} {i} {x} {y} {w} {h} {ax:.1f} {ay:.1f} {extra}".rstrip())
    (OUT / "sprites.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{len(crops)} frames, atlas {W}x{H}, {len(pal)} colours -> {OUT}")
    for unit in UNITS:
        print(unit, {short[f]: round(strides[(unit, f)], 2) for f in FACINGS})


if __name__ == "__main__":
    main()
