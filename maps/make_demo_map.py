"""Draws the demo 1v1 map (draft 1) as text and as a PNG.

The map is 96x96 tiles with 180-degree rotational symmetry: every feature is placed
once and copied to the opposite side, so neither player has an advantage.
Run: python3 make_demo_map.py  (writes demo.txt and demo.png next to this file)
"""
from collections import deque
import os

N = 96
LOW, HIGH, CLIFF, RAMP, WATER, MATTER, ENERGY, START1, START2, BASE = '.', "'", '#', '/', '~', 'M', 'E', '1', '2', 'B'
lvl = [[0] * N for _ in range(N)]          # 0 low ground, 1 high ground
over = [[None] * N for _ in range(N)]      # water, resources, ramps, starts, bases

def sym(x, y): return N - 1 - x, N - 1 - y

def rect_level(x0, y0, x1, y1, v):
    for y in range(y0, y1 + 1):
        for x in range(x0, x1 + 1):
            lvl[y][x] = v
            sx, sy = sym(x, y); lvl[sy][sx] = v

def disc(cx, cy, r, ch):
    for y in range(N):
        for x in range(N):
            if (x - cx) ** 2 + (y - cy) ** 2 <= r * r:
                over[y][x] = ch
                sx, sy = sym(x, y); over[sy][sx] = ch

def put(x, y, ch, ch2=None):
    over[y][x] = ch
    sx, sy = sym(x, y); over[sy][sx] = ch2 or ch

def block(x0, y0, w, h, ch, ch2=None):
    for y in range(y0, y0 + h):
        for x in range(x0, x0 + w):
            put(x, y, ch, ch2)

# --- terrain -------------------------------------------------------------------------
rect_level(0, 0, 27, 25, 1)          # main plateau, top-left (and bottom-right)
rect_level(0, 0, 33, 6, 1)           # plateau lip along the top edge
rect_level(44, 56, 51, 63, 1)        # a small hill south-west of the centre (and its mirror)

# --- water ---------------------------------------------------------------------------
disc(47.5, 47.5, 7, WATER)           # the centre lake (symmetric by itself)
disc(10, 72, 4, WATER)               # a pond beside the left third base (and its mirror)

# --- matter in the lake: only swimmers and fliers can gather it ---------------------------
put(46, 46, MATTER); put(46, 49, MATTER)   # with their mirrors, 4 patches in the lake's middle

# --- ramps (walkable slopes through the cliffs) -----------------------------------------
block(24, 18, 5, 5, RAMP)            # main ramp, down toward the natural
block(43, 58, 3, 3, RAMP)            # hill ramp

# --- starting bases ------------------------------------------------------------------
block(11, 10, 4, 3, START1, START2)  # main building footprint
for i, (x, y) in enumerate([(4, 6), (4, 8), (4, 10), (4, 12), (4, 14), (5, 16), (6, 4), (8, 3)]):
    put(x, y, MATTER)                # main matter group: 8 patches
block(18, 3, 2, 2, ENERGY)           # main energy nodes: two small ones, not evenly placed
block(20, 15, 2, 2, ENERGY)

# --- expansions ----------------------------------------------------------------------
def expansion(bx, by, patches, energy):
    block(bx, by, 4, 3, BASE)
    for (x, y) in patches: put(x, y, MATTER)
    for (x, y) in energy: block(x, y, 2, 2, ENERGY)

expansion(34, 26, [(31, 22), (32, 22), (33, 22), (34, 22), (35, 22), (36, 22), (37, 22)], [(42, 24)])            # natural
expansion(9, 44, [(3, 40), (3, 42), (3, 44), (3, 46), (3, 48), (4, 50), (5, 52)], [(14, 52)])                     # left third
expansion(60, 8, [(57, 3), (59, 3), (61, 3), (63, 3), (65, 3), (67, 4), (68, 6)], [(66, 12), (54, 13)])           # top third

# --- scattered energy in the middle ground --------------------------------------------
for (x, y) in [(28, 40), (36, 52), (54, 26), (22, 60), (40, 38), (66, 34)]:
    block(x, y, 2, 2, ENERGY)

# --- build the tile grid ---------------------------------------------------------------
g = [[LOW if lvl[y][x] == 0 else HIGH for x in range(N)] for y in range(N)]
for y in range(N):
    for x in range(N):
        if lvl[y][x] == 1 and over[y][x] != RAMP:
            for dy in (-1, 0, 1):
                for dx in (-1, 0, 1):
                    xx, yy = x + dx, y + dy
                    if 0 <= xx < N and 0 <= yy < N and lvl[yy][xx] == 0 and over[yy][xx] != RAMP:
                        g[y][x] = CLIFF
for y in range(N):
    for x in range(N):
        if over[y][x]: g[y][x] = over[y][x]

# --- symmetry, checked before the north-facing cliffs below break it on purpose ----------
for y in range(N):
    for x in range(N):
        assert g[y][x] == {START1: START2, START2: START1}.get(g[N-1-y][N-1-x], g[N-1-y][N-1-x]), "not symmetric"

# --- north-facing cliffs ---------------------------------------------------------------
# Henry (2026-12-05): "north-facing cliffs don't have a blocked-off row". The plateau
# hides a north-facing rock face, so the row in front of it is low ground in the
# plateau's shadow, and the cliff is a wall along the edge. The game finds the walls
# itself, wherever high ground meets low ground with no ramp. A north-facing cliff
# tile is one with low ground to its north and high ground to its south (corners keep
# their cliff, which belongs to the east or west face).
north = [(x, y) for y in range(1, N - 1) for x in range(N)
         if g[y][x] == CLIFF and lvl[y - 1][x] == 0 and g[y - 1][x] != CLIFF and g[y + 1][x] == HIGH]
for (x, y) in north:
    g[y][x] = LOW
    lvl[y][x] = 0

# --- checks ----------------------------------------------------------------------------
WALK = {LOW, HIGH, RAMP, START1, START2, BASE}
def level(x, y):
    return None if g[y][x] == RAMP else lvl[y][x]
def bfs(sx, sy):
    d = {(sx, sy): 0}; q = deque([(sx, sy)])
    while q:
        x, y = q.popleft()
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            xx, yy = x + dx, y + dy
            if not (0 <= xx < N and 0 <= yy < N) or (xx, yy) in d or g[yy][xx] not in WALK:
                continue
            a, b = level(x, y), level(xx, yy)
            if a is not None and b is not None and a != b:
                continue  # a wall: high ground meeting low ground
            d[(xx, yy)] = d[(x, y)] + 1; q.append((xx, yy))
    return d
d = bfs(12, 11)
s2 = sym(12, 11)
d2 = bfs(*s2)
bases = [(x, y) for y in range(N) for x in range(N) if g[y][x] == BASE]
assert s2 in d, "player 2's start isn't reachable on foot"
assert all(b in d for b in bases), "a base isn't reachable on foot"
assert all(b in d2 for b in bases), "a base isn't reachable on foot from player 2"
counts = {c: sum(row.count(c) for row in g) for c in (MATTER, ENERGY)}
report = (f"ground path between starts: {d[s2]} tiles; matter patches: {counts[MATTER]}; "
          f"energy nodes: {counts[ENERGY] // 4}; expansions besides the mains: {len(bases) // 12}; "
          f"north-facing cliff tiles turned to low ground: {len(north)}")

here = os.path.dirname(os.path.abspath(__file__))
with open(os.path.join(here, 'demo.txt'), 'w') as f:
    f.write('\n'.join(''.join(r) for r in g) + '\n')
try:
    from PIL import Image
    COL = {LOW: (150, 128, 92), HIGH: (196, 176, 130), CLIFF: (82, 66, 50), RAMP: (176, 150, 104),
           WATER: (52, 92, 150), MATTER: (90, 200, 230), ENERGY: (120, 230, 90),
           START1: (220, 60, 60), START2: (60, 90, 220), BASE: (230, 230, 230)}
    im = Image.new('RGB', (N, N))
    im.putdata([COL[g[y][x]] for y in range(N) for x in range(N)])
    im.resize((N * 6, N * 6), Image.NEAREST).save(os.path.join(here, 'demo.png'))
except ImportError:
    pass
print(report)
