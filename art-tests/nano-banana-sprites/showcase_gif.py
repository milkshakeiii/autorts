"""previews/megabeast_showcase.gif: the Megabeast in the movement demo, walking a lap,
firing its crystal shot and working (digging) at its stops, as the game draws it.

Henry: "can you make a little GIF for me to share of the megabeast walks sw->fires->walks
sw->works->walks south->fires, etc?"

Runs the game's showcase (`autorts --showcase`, crates/client/src/sprite_demo.rs) without
a window, saving every tick at 1x, finds where the lap comes back to its first frame, crops
to the ground the Megabeast covers, and writes one lap at 2x and the game's 24 ticks a
second, so it loops. Build the game first: `cargo build --release -p autorts-client`.

    python showcase_gif.py
"""

from __future__ import annotations

import subprocess
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
GAME = ROOT / "target" / "release" / "autorts.exe"
OUT = HERE / "previews" / "megabeast_showcase.gif"
TICKS = 800  # more than a lap
TICKS_PER_SECOND = 24
VIEW_H = 420  # the map's part of the 960x540 frame; the panel is below it
CAMERA = "192,0"  # world pixels: the east end of the demo's map, where the lap is
PAD = 16
SCALE = 2


def main() -> None:
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run([str(GAME), "--showcase", "--frames", tmp, "--every", "1", "--ticks", str(TICKS),
                        "--size", "960x540", "--camera", CAMERA], check=True)
        frames = [np.asarray(Image.open(Path(tmp) / f"frame_{t:05d}.png").convert("RGB"))[:VIEW_H]
                  for t in range(TICKS + 1)]
    first = frames[0]
    diffs = [int((np.abs(f.astype(int) - first).sum(2) > 0).sum()) for f in frames]
    # The lap: the first frame, after the Megabeast has gone, that matches the first again.
    gone = next(t for t, n in enumerate(diffs) if n > 1000)
    lap = min(range(gone + 100, len(frames)), key=lambda t: diffs[t])
    print(f"a lap is {lap} ticks ({lap / TICKS_PER_SECOND:.1f} s); its last frame differs from the first in "
          f"{diffs[lap]} px")
    changed = np.zeros(first.shape[:2], bool)
    for f in frames[:lap]:
        changed |= np.abs(f.astype(int) - first).sum(2) > 0
    ys, xs = np.nonzero(changed)
    x0, y0 = max(xs.min() - PAD, 0), max(ys.min() - PAD, 0)
    x1, y1 = min(xs.max() + PAD + 1, first.shape[1]), min(ys.max() + PAD + 1, VIEW_H)
    print(f"crop {x0},{y0} to {x1},{y1}")
    imgs = [Image.fromarray(f[y0:y1, x0:x1]) for f in frames[:lap]]
    # The game draws from one palette, so one for every frame, with no dithering.
    pal = Image.fromarray(np.concatenate([np.asarray(im) for im in imgs[:: max(1, lap // 24)]])).quantize(
        colors=256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
    out = [im.resize((im.width * SCALE, im.height * SCALE), Image.NEAREST).quantize(palette=pal, dither=Image.Dither.NONE)
           for im in imgs]
    # 24 ticks a second in a GIF's hundredths: 40 and 50 ms in turn, so the lap keeps time.
    ms = [round((k + 1) * 100 / TICKS_PER_SECOND) * 10 - round(k * 100 / TICKS_PER_SECOND) * 10 for k in range(lap)]
    out[0].save(OUT, save_all=True, append_images=out[1:], duration=ms, loop=0, optimize=False, disposal=1)
    print(OUT, f"{OUT.stat().st_size / 1e6:.1f} MB, {len(out)} frames, {out[0].width}x{out[0].height}")


if __name__ == "__main__":
    main()
