"""The configurations a map's tiles come in: each tile's class with its eight neighbours'.

Classes: L low ground, H plateau, C cliff face, R ramp, W water. Resources and building spots
count as the ground under them. Off the map counts as the tile at the edge.
"""
from collections import Counter
from pathlib import Path

from layout import read, ground

HERE = Path(__file__).resolve().parent
MAPS = ["demo", "back-door", "two-fronts", "mesa", "fords", "canyon", "causeways"]
CLASS = {'.': 'L', "'": 'H', '#': 'C', '/': 'R', '~': 'W'}


def classes(name):
    rows = read(name)
    h, w = len(rows), len(rows[0])
    return [[CLASS.get(rows[y][x]) or CLASS[ground(rows, x, y)] for x in range(w)] for y in range(h)]


def at(g, x, y):
    return g[min(max(y, 0), len(g) - 1)][min(max(x, 0), len(g[0]) - 1)]


def signature(g, x, y):
    return "".join(at(g, x + dx, y + dy) for dy in (-1, 0, 1) for dx in (-1, 0, 1))


def counts():
    c = Counter()
    where = {}
    for m in MAPS:
        g = classes(m)
        for y in range(len(g)):
            for x in range(len(g[0])):
                s = signature(g, x, y)
                c[s] += 1
                where.setdefault(s, []).append((m, x, y))
    return c, where


if __name__ == "__main__":
    c, where = counts()
    print(len(c), "configurations;", sum(c.values()), "tiles")
    for s, n in c.most_common():
        print(s[:3], s[3:6], s[6:], n)


def windows(w=15, h=8, n=40):
    """Map windows (map, x0, y0) chosen greedily to take in as many configurations as possible,
    each counted once, then for the most tiles of the rarer configurations."""
    c, _ = counts()
    grids = {m: classes(m) for m in MAPS}
    cand = []
    for m, g in grids.items():
        for y0 in range(0, len(g) - h + 1, 2):
            for x0 in range(0, len(g[0]) - w + 1, 2):
                sigs = {signature(g, x, y) for y in range(y0 + 1, y0 + h - 1) for x in range(x0 + 1, x0 + w - 1)}
                cand.append(((m, x0, y0), sigs))
    covered, chosen = set(), []
    for _ in range(n):
        best = max(cand, key=lambda c_: len(c_[1] - covered))
        gain = best[1] - covered
        if not gain:
            break
        chosen.append((best[0], len(gain)))
        covered |= best[1]
    return chosen, covered, c


if __name__ == "__main__" and False:
    pass
