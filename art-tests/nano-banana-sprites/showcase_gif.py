"""previews/megabeast_showcase.gif: the Megabeast in the movement demo, walking a lap,
firing its crystal shot and working (digging) at its stops, as the game draws it.

Henry: "can you make a little GIF for me to share of the megabeast walks sw->fires->walks
sw->works->walks south->fires, etc?"

Runs the game's showcase (`autorts --showcase`, crates/client/src/sprite_demo.rs) without
a window, saving every tick at 1x, finds where the lap comes back to its first frame, crops
to the ground the Megabeast covers, and writes one lap at 2x and the game's 24 ticks a
second, so it loops. Build the game first: `cargo build --release -p autorts-client`.

    python showcase_gif.py

`python showcase_gif.py battle` does the same for the battle (`autorts --sprites`): one
round, from the blue side mining through the red side's attack to everyone coming back,
as previews/sprite_battle.gif, at every other tick (12 frames a second) to keep it small.
Henry: "we should set the demo up to make every animation show up in a realistic way
(attack something, mine something, etc)".

`python showcase_gif.py beetle` records the battle with the 2x2 beetle for the blue side's
hero (`autorts --sprites --beetle`): two rounds, as it fights from the air in one and comes
down in the other, as previews/sprite_battle_beetle.gif. Henry: "yes and make it easy for me to
switch between the megabeast and the beetle in the demo".

`python showcase_gif.py beetle1` does the same with the 1x1 beetle (`autorts --sprites
--beetle1`), as previews/sprite_battle_beetle1.gif. Henry, of putting it in the demo: "Yes, export
it".

`python showcase_gif.py pair` records the pair (`autorts --sprites --pair`): the Megabeast
and the beetle side by side against waves of frogs, the beetle taking off at 10 seconds,
flying back a little, and landing at 20, as previews/sprite_battle_pair.gif. Henry: "can you
get me a gif of a megabeast and a beetle fighting frogs side my side, and the beetles takes
off a flies back a bit after ~10s and then lands after ~10 more seconds?" Its crop starts
west of the plateau, so the frogs from the west walk in from its edge.

`python showcase_gif.py beetle_showcase` records the 2x2 beetle's showcase (`autorts --showcase
--beetle`): one lap, jumping onto the plateau and off its north edge by taking off and landing,
raking (its work) and firing at the stops, as previews/beetle2_showcase.gif. Henry: "do the jump
and the work".
"""

from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
GAME = ROOT / "target" / "release" / "autorts.exe"
OUT = HERE / "previews" / "megabeast_showcase.gif"
BATTLE_OUT = HERE / "previews" / "sprite_battle.gif"
BEETLE_OUT = HERE / "previews" / "sprite_battle_beetle.gif"
BEETLE1_OUT = HERE / "previews" / "sprite_battle_beetle1.gif"
PAIR_OUT = HERE / "previews" / "sprite_battle_pair.gif"
BEETLE_SHOWCASE_OUT = HERE / "previews" / "beetle2_showcase.gif"
BEETLE_SHOWCASE_TICKS = 1400  # more than the beetle's lap
PAIR_TICKS = 1000  # more than the pair's round
PAIR_LEFT = 160  # in the frame: world x 352, a tile west of the plateau
BEETLE_TICKS = 1300  # more than two rounds
BATTLE_TICKS = 1000  # more than a round
TICKS = 800  # more than a lap
TICKS_PER_SECOND = 24
VIEW_H = 420  # the map's part of the 960x540 frame; the panel is below it
CAMERA = "192,0"  # world pixels: the east end of the demo's map, where the lap is
PAD = 16
SCALE = 2


def main(mode: str = "showcase") -> None:
    flags, out_path, ticks, every, rounds, left = {
        "showcase": (["--showcase"], OUT, TICKS, 1, 1, 0),
        "battle": (["--sprites"], BATTLE_OUT, BATTLE_TICKS, 2, 1, 0),
        "beetle": (["--sprites", "--beetle"], BEETLE_OUT, BEETLE_TICKS, 2, 2, 0),
        "beetle1": (["--sprites", "--beetle1"], BEETLE1_OUT, BEETLE_TICKS, 2, 2, 0),
        "pair": (["--sprites", "--pair"], PAIR_OUT, PAIR_TICKS, 2, 1, PAIR_LEFT),
        "beetle_showcase": (["--showcase", "--beetle"], BEETLE_SHOWCASE_OUT, BEETLE_SHOWCASE_TICKS, 2, 1, 0)}[mode]
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run([str(GAME), *flags, "--frames", tmp, "--every", "1", "--ticks", str(ticks),
                        "--size", "960x540", "--camera", CAMERA], check=True)
        frames = [np.asarray(Image.open(Path(tmp) / f"frame_{t:05d}.png").convert("RGB"))[:VIEW_H]
                  for t in range(ticks + 1)]
    first = frames[0]
    diffs = [int((np.abs(f.astype(int) - first).sum(2) > 0).sum()) for f in frames]
    # The lap: the first frame, after the Megabeast has gone, that matches the first again.
    gone = next(t for t, n in enumerate(diffs) if n > 1000)
    lap = min(range(gone + 100, len(frames)), key=lambda t: diffs[t])
    for _ in range(rounds - 1):  # the next time round
        gone = next(t for t in range(lap, len(frames)) if diffs[t] > 1000)
        lap = min(range(gone + 100, len(frames)), key=lambda t: diffs[t])
    print(f"a lap is {lap} ticks ({lap / TICKS_PER_SECOND:.1f} s); its last frame differs from the first in "
          f"{diffs[lap]} px")
    changed = np.zeros(first.shape[:2], bool)
    for f in frames[:lap]:
        changed |= np.abs(f.astype(int) - first).sum(2) > 0
    ys, xs = np.nonzero(changed)
    x0, y0 = max(xs.min() - PAD, left), max(ys.min() - PAD, 0)
    x1, y1 = min(xs.max() + PAD + 1, first.shape[1]), min(ys.max() + PAD + 1, VIEW_H)
    print(f"crop {x0},{y0} to {x1},{y1}")
    imgs = [Image.fromarray(f[y0:y1, x0:x1]) for f in frames[:lap:every]]
    # The game draws from one palette, so one for every frame, with no dithering.
    pal = Image.fromarray(np.concatenate([np.asarray(im) for im in imgs[:: max(1, lap // 24)]])).quantize(
        colors=256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
    out = [im.resize((im.width * SCALE, im.height * SCALE), Image.NEAREST).quantize(palette=pal, dither=Image.Dither.NONE)
           for im in imgs]
    # 24 ticks a second in a GIF's hundredths: 40 and 50 ms in turn, so the lap keeps time.
    fps = TICKS_PER_SECOND / every
    ms = [round((k + 1) * 100 / fps) * 10 - round(k * 100 / fps) * 10 for k in range(len(out))]
    out[0].save(out_path, save_all=True, append_images=out[1:], duration=ms, loop=0, optimize=False, disposal=1)
    print(out_path, f"{out_path.stat().st_size / 1e6:.1f} MB, {len(out)} frames, {out[0].width}x{out[0].height}")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "showcase")
