"""Draws the campaign's own small maps: `python data/campaign/maps/make_maps.py`.

All are Claude's drafts (2026-12-19), drawn to try the levels on, not to keep.
The legend is maps/README.md's: `.` low ground, `'` high ground, `~` water,
`M` matter, `E` energy (2x2), `1` and `2` each side's start (4x3). High ground
meets low ground at a wall wherever there's no ramp, so a trench of low ground
through high ground is a path walkers can't leave.
"""
import os

HERE = os.path.dirname(os.path.abspath(__file__))


class Grid:
    def __init__(self, w, h, fill):
        self.w, self.h = w, h
        self.t = [[fill] * w for _ in range(h)]

    def rect(self, x0, y0, x1, y1, c):
        """Tiles x0..x1 and y0..y1, both ends in."""
        for y in range(max(0, y0), min(self.h - 1, y1) + 1):
            for x in range(max(0, x0), min(self.w - 1, x1) + 1):
                self.t[y][x] = c

    def disc(self, cx, cy, r, c):
        for y in range(self.h):
            for x in range(self.w):
                if (x - cx) ** 2 + (y - cy) ** 2 <= r * r:
                    self.t[y][x] = c

    def start(self, p, x, y):
        self.rect(x, y, x + 3, y + 2, str(p))

    def save(self, name):
        with open(os.path.join(HERE, name + ".txt"), "w", newline="\n") as f:
            f.write("\n".join("".join(r) for r in self.t) + "\n")


def arena():
    """Lanes: a hall at each end of one wide lane between two plateaus."""
    g = Grid(72, 36, ".")
    g.rect(0, 0, 71, 5, "'")
    g.rect(0, 30, 71, 35, "'")
    # Two rocks in the middle split the lane in three for a stretch.
    g.rect(32, 12, 39, 14, "'")
    g.rect(32, 21, 39, 23, "'")
    g.start(1, 5, 16)
    g.start(2, 63, 16)
    g.save("arena")


def trench(g, pts, half=1):
    """A path of low ground through the points, `half` tiles each side."""
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        g.rect(min(x0, x1) - half, min(y0, y1) - half, max(x0, x1) + half, max(y0, y1) + half, ".")


def pond():
    """Tower defense: one trench winding through a plateau. The player's start
    is on the plateau, so towers go along the trench's rim; player 2's start is
    only a marker (the map format wants one)."""
    g = Grid(48, 40, "'")
    trench(g, [(0, 6), (40, 6), (40, 16), (8, 16), (8, 26), (30, 26)])
    g.start(1, 36, 31)
    g.start(2, 44, 0)
    g.save("pond")


def siege():
    """Tower defense, harder: two trenches that meet before the way out."""
    g = Grid(64, 48, "'")
    trench(g, [(0, 6), (52, 6), (52, 20), (30, 20)])
    trench(g, [(6, 44), (6, 20), (30, 20)])
    trench(g, [(30, 20), (30, 34), (50, 34)])
    g.start(1, 54, 40)
    g.start(2, 60, 0)
    g.save("siege")


def clearing():
    """Hero survival: open ground with a few rocks, the hero in the middle."""
    g = Grid(48, 48, ".")
    for cx, cy, r in [(12, 12, 3), (36, 12, 3), (12, 36, 3), (36, 36, 3)]:
        g.disc(cx, cy, r, "'")
    g.start(1, 22, 23)
    g.start(2, 0, 0)
    g.save("clearing")


def sky():
    """The fliers' level: islands in water, which only fliers cross."""
    g = Grid(64, 48, "~")
    for cx, cy, r in [(10, 24, 7), (32, 10, 5), (32, 38, 5), (54, 24, 7), (22, 24, 3), (42, 24, 3)]:
        g.disc(cx, cy, r, ".")
    for cx, cy, r in [(32, 10, 2), (32, 38, 2), (32, 24, 3)]:
        g.disc(cx, cy, r, "'")
    g.start(1, 8, 23)
    g.start(2, 52, 23)
    g.save("sky")


def mirror(g):
    """Copies the west half onto the east half, turned half way round, with
    the starts swapped."""
    swap = {"1": "2", "2": "1"}
    for y in range(g.h):
        for x in range(g.w // 2):
            c = g.t[y][x]
            g.t[g.h - 1 - y][g.w - 1 - x] = swap.get(c, c)


def scraps():
    """The first match: a base in the west, a camp in the east, a ridge with
    one gap between."""
    g = Grid(60, 40, ".")
    g.rect(28, 0, 29, 14, "'")
    g.rect(28, 25, 29, 39, "'")
    g.start(1, 6, 18)
    for y in range(13, 26, 2):
        g.t[y][2] = "M"
    g.rect(8, 10, 9, 11, "E")
    mirror(g)
    g.save("scraps")


def crossing():
    """A small map for the early matches: a main on a shelf with one ramp, a
    natural below it, and open ground between the two sides."""
    g = Grid(88, 56, ".")
    # The main's shelf, top left, with a ramp on its east side.
    g.rect(0, 0, 25, 21, "'")
    g.rect(26, 8, 27, 12, "/")
    g.start(1, 8, 9)
    for y in range(4, 17, 2):
        g.t[y][3] = "M"
    g.rect(10, 3, 11, 4, "E")
    g.rect(10, 16, 11, 17, "E")
    # The natural, south of the shelf.
    g.rect(8, 32, 11, 34, "B")
    for y in range(28, 39, 2):
        g.t[y][3] = "M"
    g.rect(14, 38, 15, 39, "E")
    # Rocks in the middle.
    g.rect(40, 10, 43, 16, "'")
    g.rect(36, 34, 39, 40, "'")
    mirror(g)
    g.save("crossing")


if __name__ == "__main__":
    for f in (arena, pond, siege, clearing, sky, scraps, crossing):
        f()
    with open(os.path.join(HERE, "resources.toml"), "w", newline="\n") as f:
        f.write("# What a patch and a node hold on the campaign's own maps.\nmatter_per_patch = 1500\nenergy_per_node = 1500\n")
