"""A test map of cliff and water shapes for the terrain builder (Henry, 2026-12-16: "I'd want to see
some more shapes of cliffs before signing off since I don't know how the algorithm handles different
shapes. and water."). Not a game map: it is written to testmaps/, where layout.read also looks.

    python shapes.py      # writes testmaps/shapes.txt, and shapes2.txt: the same east for west

Each plateau is ringed by wall tiles, as the game's maps ring theirs.
"""
from pathlib import Path

import numpy as np
from scipy.ndimage import binary_dilation

HERE = Path(__file__).resolve().parent
W, H = 96, 64


def disc(cx, cy, r):
    y, x = np.mgrid[0:H, 0:W]
    return (x - cx) ** 2 + (y - cy) ** 2 <= r * r


def rect(x0, y0, x1, y1):
    m = np.zeros((H, W), bool)
    m[y0:y1 + 1, x0:x1 + 1] = True
    return m


def shapes():
    up = np.zeros((H, W), bool)
    water = np.zeros((H, W), bool)
    ramps = []
    up |= disc(12, 12, 7)                                            # a round mesa
    ramps.append((10, 18, 14, 21))                                   # its ramp, south
    up |= rect(24, 4, 44, 20) & ~rect(35, 4, 44, 11)                 # an L: inner corner to the NE
    ramps.append((43, 14, 46, 18))                                   # its ramp, east
    up |= rect(51, 3, 73, 20) & ~rect(58, 11, 66, 20)                # a U opening south: a bay of faces
    up |= rect(78, 4, 94, 20) & ~rect(83, 4, 89, 12)                 # a U opening north: a bay of rims
    up |= rect(3, 27, 30, 30)                                        # a thin ridge, east to west
    up |= rect(35, 24, 38, 44)                                       # a thin ridge, north to south
    y, x = np.mgrid[0:H, 0:W]
    up |= (x + y >= 84) & (x + y <= 92) & (y >= 26) & (y <= 41) & (x >= 42) & (x <= 66)  # a diagonal, NE to SW
    a, r = np.arctan2(y - 34, x - 81), np.hypot(x - 81, y - 34)
    up |= r <= 8 + 1.8 * np.sin(3 * a + 0.5) + 1.2 * np.sin(5 * a + 2)  # a lumpy plateau: bays and points
    ramps.append((79, 23, 83, 26))                                   # its ramp, north
    ramps.append((80, 42, 84, 45))                                   # and south
    water |= disc(17, 54, 11) & rect(2, 45, 32, 62)                  # a lake
    up |= disc(17, 54, 4)                                            # with an island plateau
    up |= rect(38, 46, 56, 54)                                       # a plateau whose face drops
    water |= rect(36, 55, 58, 61) | disc(47, 58, 7) & rect(34, 55, 60, 63)  # into a lake
    t = np.linspace(0, 1, 400)
    for cx, cy in zip(62 + 33 * t, 52 + 5 * np.sin(t * 7)):           # a winding river
        water |= disc(cx, cy, 1.8)
    water &= ~rect(76, 44, 79, 63)                                   # with a ford
    up |= rect(84, 44, 93, 49)                                       # and a plateau beside it
    return up, water, ramps


def write(name="shapes", mirror=False):
    """mirror: the same shapes east for west (shapes2), to paint sources from, so the builder never
    sees shapes itself."""
    up, water, ramps = shapes()
    water &= ~up
    edge = up & binary_dilation(~up, np.ones((3, 3), bool))
    g = np.full((H, W), ".")
    g[water] = "~"
    g[up] = "'"
    g[edge] = "#"
    for x0, y0, x1, y1 in ramps:
        g[y0:y1 + 1, x0:x1 + 1] = "/"
    if mirror:
        g = g[:, ::-1]
    out = HERE / "testmaps" / f"{name}.txt"
    out.parent.mkdir(exist_ok=True)
    out.write_text("\n".join("".join(r) for r in g) + "\n")
    return out


if __name__ == "__main__":
    print(write())
    print(write("shapes2", mirror=True))
