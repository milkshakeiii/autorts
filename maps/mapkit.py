"""Draws 1v1 maps as text and as pictures, checks them and measures them.

Claude's tool for drafting maps (2026-12-12); the legend and the rules a map follows are
in README.md. A map script makes a Kit, draws on it, and calls finish(). Everything drawn
is copied to its twin on the other side, so neither player has an advantage.

    from mapkit import Kit, rect
    k = Kit('name', 128, 96)               # turned half way round to make the other side
    k.raise_(rect(0, 0, 30, 26))           # high ground
    k.ramp(28, 14, 5, 5)                   # a way up through its east cliff, 5 wide
    k.main(12, 10)                         # a start, with the demo map's matter and energy
    k.expansion(37, 13, 'row_n', 'NATURAL')
    k.finish()                             # checks it, writes name.txt, name.toml, name.png

`python mapkit.py` measures the demo map; make_maps.py is six maps drawn this way. What
the checks are, and two things to keep to, are in README.md.

Walking is worked out as the game does it (`crates/sim/src/terrain.rs`): low ground is
height 0, a ramp 1, high ground and cliffs 2, anything else the height of the nearest of
those; a step between tiles two heights apart is a wall.
"""
from collections import deque
import heapq
import math
import os

LOW, HIGH, CLIFF, RAMP, WATER, MATTER, ENERGY, START1, START2, BASE = '.', "'", '#', '/', '~', 'M', 'E', '1', '2', 'B'
WALK = {LOW, HIGH, RAMP, START1, START2, BASE}
RESOURCES_TOML = "# Resource amounts (placeholders, as the demo map's; see maps/README.md).\nmatter_per_patch = 1500\nenergy_per_node = 1500\n"
# A Marine's pace (2.98 tiles a second in data/test_factions/terran.toml), for turning a walk into seconds.
TILES_PER_SECOND = 3.0


# ---- shapes: sets of tiles ----------------------------------------------------------------

def rect(x0, y0, x1, y1):
    """Every tile from (x0, y0) to (x1, y1), both included."""
    return {(x, y) for y in range(y0, y1 + 1) for x in range(x0, x1 + 1)}


def ellipse(cx, cy, rx, ry):
    return {(x, y) for y in range(int(cy - ry) - 1, int(cy + ry) + 2) for x in range(int(cx - rx) - 1, int(cx + rx) + 2)
            if ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1.0}


def disc(cx, cy, r):
    return ellipse(cx, cy, r, r)


def stroke(points, width):
    """Every tile within half of `width` of a line through the points: a river, a ridge, a road."""
    out = set()
    r = width / 2.0
    for (ax, ay), (bx, by) in zip(points, points[1:]):
        x0, x1 = int(min(ax, bx) - r) - 1, int(max(ax, bx) + r) + 2
        y0, y1 = int(min(ay, by) - r) - 1, int(max(ay, by) + r) + 2
        dx, dy = bx - ax, by - ay
        length2 = dx * dx + dy * dy or 1.0
        for y in range(y0, y1):
            for x in range(x0, x1):
                t = max(0.0, min(1.0, ((x - ax) * dx + (y - ay) * dy) / length2))
                if (x - ax - t * dx) ** 2 + (y - ay - t * dy) ** 2 <= r * r:
                    out.add((x, y))
    return out


def poly(points):
    """Every tile whose middle is inside the polygon."""
    xs, ys = [p[0] for p in points], [p[1] for p in points]
    out = set()
    n = len(points)
    for y in range(int(min(ys)) - 1, int(max(ys)) + 2):
        for x in range(int(min(xs)) - 1, int(max(xs)) + 2):
            inside = False
            for i in range(n):
                (ax, ay), (bx, by) = points[i], points[(i + 1) % n]
                if (ay > y) != (by > y) and x < (bx - ax) * (y - ay) / (by - ay) + ax:
                    inside = not inside
            if inside:
                out.add((x, y))
    return out


# ---- where the resources go round a base, copied from the demo map -----------------------------
# Offsets from the top-left tile of the 4x3 base spot: matter patches (one tile each), then
# energy nodes (the top-left tile of each 2x2). Flipped as wanted by Kit.main and Kit.expansion.

MAIN = ([(-7, -4), (-7, -2), (-7, 0), (-7, 2), (-7, 4), (-6, 6), (-5, -6), (-3, -7)], [(7, -7), (9, 5)])   # the demo's main: an arc to the west and north
LAYOUTS = {
    'row_n': ([(-3, -4), (-2, -4), (-1, -4), (0, -4), (1, -4), (2, -4), (3, -4)], [(8, -2)]),                 # the demo's natural: a row to the north
    'row_w': ([(-4, -2), (-4, -1), (-4, 0), (-4, 1), (-4, 2), (-4, 3), (-4, 4)], [(-2, 6)]),                  # the same, turned: a column to the west
    'arc_w': ([(-6, -4), (-6, -2), (-6, 0), (-6, 2), (-6, 4), (-5, 6), (-4, 8)], [(5, 8)]),                   # the demo's edge third: an arc to the west and south
    'arc_n': ([(-3, -5), (-1, -5), (1, -5), (3, -5), (5, -5), (7, -4), (8, -2)], [(6, 4)]),                   # the demo's far third: an arc to the north and east
}


def _flip(layout, flip_x, flip_y):
    patches, energy = layout
    fx = (lambda dx, wide: 4 - wide - dx) if flip_x else (lambda dx, wide: dx)
    fy = (lambda dy, tall: 3 - tall - dy) if flip_y else (lambda dy, tall: dy)
    return [(fx(dx, 1), fy(dy, 1)) for dx, dy in patches], [(fx(dx, 2), fy(dy, 2)) for dx, dy in energy]


class Kit:
    def __init__(self, name, w, h, symmetry='rotate', title=None):
        self.name, self.w, self.h, self.symmetry = name, w, h, symmetry
        self.title = title or name
        self.lvl = [[0] * w for _ in range(h)]      # 0 low ground, 1 high ground
        self.over = [[None] * w for _ in range(h)]  # water, resources, ramps, starts, bases
        self.gate_tiles = set()                      # ways into a main that aren't ramps (for the checker; not in the file)
        self.names = []                              # (x, y, text): words for the picture, centred there
        self.notes = []                              # lines for the picture's caption

    # -- symmetry --
    def twin(self, x, y):
        if self.symmetry == 'rotate':
            return self.w - 1 - x, self.h - 1 - y
        if self.symmetry == 'mirror_x':
            return self.w - 1 - x, y
        if self.symmetry == 'mirror_y':
            return x, self.h - 1 - y
        raise ValueError(self.symmetry)

    def _both(self, tiles):
        for (x, y) in tiles:
            if 0 <= x < self.w and 0 <= y < self.h:
                yield x, y, False
                tx, ty = self.twin(x, y)
                yield tx, ty, True

    # -- terrain --
    def raise_(self, tiles):
        for x, y, _ in self._both(tiles):
            self.lvl[y][x] = 1

    def lower(self, tiles):
        for x, y, _ in self._both(tiles):
            self.lvl[y][x] = 0

    def water(self, tiles):
        for x, y, _ in self._both(tiles):
            self.lvl[y][x] = 0
            self.over[y][x] = WATER

    def land(self, tiles):
        """Takes water (or anything else drawn over the ground) away again: a ford, a causeway."""
        for x, y, _ in self._both(tiles):
            self.over[y][x] = None

    def ramp(self, x, y, w, h):
        for tx, ty, _ in self._both(rect(x, y, x + w - 1, y + h - 1)):
            self.over[ty][tx] = RAMP

    def gate(self, tiles):
        """Marks a way into a main that's open ground and no ramp, so the checker can count it."""
        for x, y, _ in self._both(tiles):
            self.gate_tiles.add((x, y))

    # -- things --
    def put(self, x, y, ch, ch2=None):
        for tx, ty, is_twin in self._both([(x, y)]):
            self.over[ty][tx] = (ch2 or ch) if is_twin else ch

    def block(self, x, y, w, h, ch, ch2=None):
        for ty in range(y, y + h):
            for tx in range(x, x + w):
                self.put(tx, ty, ch, ch2)

    def energy(self, x, y):
        self.block(x, y, 2, 2, ENERGY)

    def _resources(self, x, y, layout, flip_x, flip_y):
        patches, energy = _flip(layout, flip_x, flip_y)
        for dx, dy in patches:
            self.put(x + dx, y + dy, MATTER)
        for dx, dy in energy:
            self.energy(x + dx, y + dy)

    def main(self, x, y, flip_x=False, flip_y=False):
        """Player 1's start (and player 2's at its twin), with the demo map's main: 8 matter
        patches and 2 energy nodes. Unflipped, the patches are to its west and north."""
        self.block(x, y, 4, 3, START1, START2)
        self._resources(x, y, MAIN, flip_x, flip_y)
        self.name_spot(x, y, 'MAIN')

    def expansion(self, x, y, layout, name, flip_x=False, flip_y=False, energy=None):
        """A base spot with 7 matter patches laid out as one of LAYOUTS, and its energy
        (the layout's own, or nodes at these offsets from the spot)."""
        self.block(x, y, 4, 3, BASE)
        patches, own = LAYOUTS[layout]
        self._resources(x, y, (patches, own if energy is None else energy), flip_x, flip_y)
        self.name_spot(x, y, name)

    def name_spot(self, x, y, text):
        """A name under a 4x3 spot, and under its twin."""
        self.names.append((x + 2, y + 4, text))
        (ax, ay), (bx, by) = self.twin(x, y), self.twin(x + 3, y + 2)
        tx, ty = min(ax, bx), min(ay, by)
        if (tx, ty) != (x, y):
            self.names.append((tx + 2, ty + 4, text))

    def label(self, x, y, text):
        """Words on the picture, centred on a tile, and on its twin if that's somewhere else."""
        self.names.append((x + 0.5, y + 0.5, text))
        tx, ty = self.twin(x, y)
        if max(abs(tx - x), abs(ty - y)) > 8:
            self.names.append((tx + 0.5, ty + 0.5, text))

    def note(self, text):
        self.notes.append(text)

    # -- the finished map --
    def finish(self, folder=None, write=True):
        w, h = self.w, self.h
        lvl, over = self.lvl, self.over
        g = [[LOW if lvl[y][x] == 0 else HIGH for x in range(w)] for y in range(h)]
        # A cliff is high ground's rim, wherever low ground (that isn't a ramp) lies beside it.
        for y in range(h):
            for x in range(w):
                if lvl[y][x] == 1 and over[y][x] != RAMP:
                    for dy in (-1, 0, 1):
                        for dx in (-1, 0, 1):
                            xx, yy = x + dx, y + dy
                            if 0 <= xx < w and 0 <= yy < h and lvl[yy][xx] == 0 and over[yy][xx] != RAMP:
                                g[y][x] = CLIFF
        for y in range(h):
            for x in range(w):
                if over[y][x]:
                    g[y][x] = over[y][x]
        # Symmetry, checked before the north-facing cliffs below break it on purpose.
        swap = {START1: START2, START2: START1}
        for y in range(h):
            for x in range(w):
                tx, ty = self.twin(x, y)
                assert g[y][x] == swap.get(g[ty][tx], g[ty][tx]), f"{self.name}: not symmetric at {x},{y}"
        # North-facing cliffs have no blocked-off row (Henry, 2026-12-05): the tile is low
        # ground, and the game puts a wall along its south edge.
        north = [(x, y) for y in range(1, h - 1) for x in range(w)
                 if g[y][x] == CLIFF and lvl[y - 1][x] == 0 and g[y - 1][x] != CLIFF and g[y + 1][x] == HIGH]
        for (x, y) in north:
            g[y][x] = LOW
        rows = [''.join(r) for r in g]
        m = Measured(self.title, rows, self.gate_tiles, self.names, self.notes)
        m.check()
        if write and folder is not None:
            here = os.path.dirname(os.path.abspath(__file__))
            out = os.path.join(here, folder)
            os.makedirs(out, exist_ok=True)
            with open(os.path.join(out, self.name + '.txt'), 'w', newline='\n') as f:
                f.write('\n'.join(rows) + '\n')
            with open(os.path.join(out, self.name + '.toml'), 'w', newline='\n') as f:
                f.write(RESOURCES_TOML)
            m.picture().save(os.path.join(out, self.name + '.png'))
        return m


def load(title, path, gates=()):
    """A map file, to measure and draw as the Kit's own are."""
    with open(path) as f:
        rows = [line.rstrip('\n') for line in f if line.strip()]
    return Measured(title, rows, set(gates), [], [])


# ---- measuring and checking ---------------------------------------------------------------------

class Measured:
    def __init__(self, title, rows, gates, names, notes):
        self.title, self.rows, self.gates, self.names, self.notes = title, rows, gates, names, notes
        self.h, self.w = len(rows), len(rows[0])
        assert all(len(r) == self.w for r in rows), "ragged rows"
        self.heights = self._heights()
        self.starts = {p: self._rect_of(ch) for p, ch in ((1, START1), (2, START2))}
        self.base_spots = self._groups(lambda c: c == BASE)
        self.gates = {t for t in gates if self.walkable(*t)}
        self.facts = None
        self._clearance = None

    def t(self, x, y):
        return self.rows[y][x]

    def inside(self, x, y):
        return 0 <= x < self.w and 0 <= y < self.h

    def _heights(self):
        w, h = self.w, self.h
        out = [[None] * w for _ in range(h)]
        q = deque()
        for y in range(h):
            for x in range(w):
                v = {LOW: 0, RAMP: 1, HIGH: 2, CLIFF: 2}.get(self.t(x, y))
                if v is not None:
                    out[y][x] = v
                    q.append((x, y))
        while q:
            x, y = q.popleft()
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                nx, ny = x + dx, y + dy
                if self.inside(nx, ny) and out[ny][nx] is None:
                    out[ny][nx] = out[y][x]
                    q.append((nx, ny))
        return [[v or 0 for v in row] for row in out]

    def _groups(self, pred, diagonal=False):
        seen, out = set(), []
        steps = [(1, 0), (-1, 0), (0, 1), (0, -1)] + ([(1, 1), (1, -1), (-1, 1), (-1, -1)] if diagonal else [])
        for y in range(self.h):
            for x in range(self.w):
                if (x, y) in seen or not pred(self.t(x, y)):
                    continue
                group, q = [], deque([(x, y)])
                seen.add((x, y))
                while q:
                    cx, cy = q.popleft()
                    group.append((cx, cy))
                    for dx, dy in steps:
                        n = (cx + dx, cy + dy)
                        if self.inside(*n) and n not in seen and pred(self.t(*n)):
                            seen.add(n)
                            q.append(n)
                out.append(group)
        return out

    def _rect_of(self, ch):
        tiles = [(x, y) for y in range(self.h) for x in range(self.w) if self.t(x, y) == ch]
        assert tiles, f"{self.title}: no start {ch}"
        xs, ys = [t[0] for t in tiles], [t[1] for t in tiles]
        return min(xs), min(ys), max(xs), max(ys)

    # -- walking, as the game has it --
    def walkable(self, x, y):
        return self.inside(x, y) and self.t(x, y) in WALK

    def no_wall(self, ax, ay, bx, by):
        return abs(self.heights[ay][ax] - self.heights[by][bx]) < 2

    def climbable(self, x, y):
        return self.inside(x, y) and (self.t(x, y) in WALK or self.t(x, y) == CLIFF)

    def can_step(self, x, y, dx, dy, wide=False, climb=False):
        nx, ny = x + dx, y + dy
        if climb:
            # A climber stands on cliffs too, and goes over walls.
            return self.climbable(nx, ny) and (dx == 0 or dy == 0 or (self.climbable(nx, y) and self.climbable(x, ny)))
        ok = self.fat if wide else self.walkable
        if not ok(nx, ny):
            return False
        if dx == 0 or dy == 0:
            return self.no_wall(x, y, nx, ny)
        # A diagonal step needs both ways round to be clear.
        return (self.walkable(nx, y) and self.walkable(x, ny) and self.no_wall(x, y, nx, y) and self.no_wall(nx, y, nx, ny)
                and self.no_wall(x, y, x, ny) and self.no_wall(x, ny, nx, ny))

    def fat(self, x, y):
        """Whether a wide unit (one that needs every tile round it open, and no wall among them) can stand here."""
        if not self.walkable(x, y):
            return False
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                if not self.walkable(x + dx, y + dy) or not self.no_wall(x, y, x + dx, y + dy):
                    return False
        return True

    def distances(self, sx, sy, wide=False, climb=False, stop_at=()):
        """The cheapest walk from a tile to every tile it can reach: 10 a straight step, 14 a
        diagonal one, as the game counts. Returns {tile: (cost, the tile before)}."""
        best = {(sx, sy): (0, None)}
        heap = [(0, sx, sy)]
        while heap:
            d, x, y = heapq.heappop(heap)
            if best[(x, y)][0] != d or (x, y) in stop_at:
                continue
            for dx in (-1, 0, 1):
                for dy in (-1, 0, 1):
                    if (dx or dy) and self.can_step(x, y, dx, dy, wide, climb):
                        nd = d + (14 if dx and dy else 10)
                        n = (x + dx, y + dy)
                        if n not in best or nd < best[n][0]:
                            best[n] = (nd, (x, y))
                            heapq.heappush(heap, (nd, n[0], n[1]))
        return best

    def start_tile(self, player):
        x0, y0, x1, y1 = self.starts[player]
        return (x0 + x1) // 2, (y0 + y1) // 2

    def main_region(self, player):
        """The ground a start stands on, as far as the ramps and gates that lead out of it."""
        s = self.start_tile(player)
        seen, q, ways = {s}, deque([s]), set()
        while q:
            x, y = q.popleft()
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                n = (x + dx, y + dy)
                if n in seen or not self.walkable(*n) or not self.no_wall(x, y, *n):
                    continue
                if self.t(*n) == RAMP or n in self.gates:
                    ways.add(n)
                    continue
                seen.add(n)
                q.append(n)
        return seen, ways

    def ways_in(self, player):
        """The ways into a main on foot: each a group of ramp or gate tiles on its rim, with its width."""
        region, edge = self.main_region(player)
        is_way = lambda x, y: self.inside(x, y) and (self.t(x, y) == RAMP or (x, y) in self.gates)
        groups, seen = [], set()
        for start in sorted(edge):
            if start in seen:
                continue
            group, q = [], deque([start])
            seen.add(start)
            while q:
                x, y = q.popleft()
                group.append((x, y))
                for dx in (-1, 0, 1):
                    for dy in (-1, 0, 1):
                        n = (x + dx, y + dy)
                        if n not in seen and is_way(*n):
                            seen.add(n)
                            q.append(n)
            groups.append(group)
        every = [t for g in groups for t in g]
        return region, [(g, self.way_width(region, g, [t for t in every if t not in set(g)])) for g in groups]

    def way_width(self, region, group, others):
        """The widest front that can pass through one way into a main: from inside the
        main to the ground beyond, with the other ways shut. (A front of 5 needs 5 tiles,
        and one of 7 needs 7; a way 6 tiles wide counts as 5.)"""
        room = self.clearance()
        gset, shut = set(group), set(others)
        gx0, gx1 = min(x for x, _ in group), max(x for x, _ in group)
        gy0, gy1 = min(y for _, y in group), max(y for _, y in group)
        clear = lambda t: t[0] < gx0 - 2 or t[0] > gx1 + 2 or t[1] < gy0 - 2 or t[1] > gy1 + 2
        near = lambda t: gx0 - 12 <= t[0] <= gx1 + 12 and gy0 - 12 <= t[1] <= gy1 + 12
        for want in range(16, 0, -1):
            ok = lambda t: near(t) and self.walkable(*t) and t not in shut and room[t[1]][t[0]] >= want
            seen = {t for t in region if clear(t) and ok(t)}
            q = deque(seen)
            while q:
                x, y = q.popleft()
                if (x, y) not in region and (x, y) not in gset and clear((x, y)):
                    return 2 * want - 1
                for dx in (-1, 0, 1):
                    for dy in (-1, 0, 1):
                        n = (x + dx, y + dy)
                        if (dx or dy) and n not in seen and self.inside(*n) and ok(n) and self.can_step(x, y, dx, dy):
                            seen.add(n)
                            q.append(n)
        return 0

    def clearance(self):
        """For every tile a walker can stand on, how far it is from the nearest thing in
        its way (1 beside a cliff, water, a wall, a resource or the map's edge)."""
        if self._clearance is not None:
            return self._clearance
        w, h = self.w, self.h
        c = [[None] * w for _ in range(h)]
        q = deque()
        for y in range(h):
            for x in range(w):
                if not self.walkable(x, y):
                    c[y][x] = 0
                    q.append((x, y))
        for y in range(h):
            for x in range(w):
                if c[y][x] is None and (x in (0, w - 1) or y in (0, h - 1) or any(
                        self.walkable(x + dx, y + dy) and not self.no_wall(x, y, x + dx, y + dy) for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)))):
                    c[y][x] = 1
                    q.append((x, y))
        while q:
            x, y = q.popleft()
            for dx in (-1, 0, 1):
                for dy in (-1, 0, 1):
                    nx, ny = x + dx, y + dy
                    if self.inside(nx, ny) and c[ny][nx] is None:
                        c[ny][nx] = c[y][x] + 1
                        q.append((nx, ny))
        self._clearance = c
        return c

    def bottleneck(self):
        """The widest front that can walk all the way from one start to the other: the
        width of the narrowest pass on the roomiest way there."""
        c = self.clearance()
        s1, s2 = self.start_tile(1), self.start_tile(2)
        near = lambda p, s: [t for t in self.main_region(p)[0] if abs(t[0] - s[0]) <= 10 and abs(t[1] - s[1]) <= 10]
        from_, to = near(1, s1), near(2, s2)
        for want in range(16, 0, -1):
            ok = lambda t: c[t[1]][t[0]] >= want
            ends = {t for t in to if ok(t)}
            seen = {t for t in from_ if ok(t)}
            q = deque(seen)
            while q:
                x, y = q.popleft()
                if (x, y) in ends:
                    return 2 * want - 1
                for dx in (-1, 0, 1):
                    for dy in (-1, 0, 1):
                        n = (x + dx, y + dy)
                        if (dx or dy) and n not in seen and self.inside(*n) and ok(n) and self.can_step(x, y, dx, dy):
                            seen.add(n)
                            q.append(n)
        return 0

    # -- the checks every map has to pass --
    def check(self, all_on_foot=True):
        """`all_on_foot`: every resource has to be within a walker's reach (the demo map's
        lake matter isn't: it was drawn for swimmers)."""
        name = self.title
        for group in self._groups(lambda c: c == ENERGY):
            xs, ys = [t[0] for t in group], [t[1] for t in group]
            assert len(group) == 4 and max(xs) - min(xs) == 1 and max(ys) - min(ys) == 1, f"{name}: an energy node isn't 2x2 at {group[0]}"
        for group in self.base_spots:
            xs, ys = [t[0] for t in group], [t[1] for t in group]
            assert len(group) == 12 and max(xs) - min(xs) == 3 and max(ys) - min(ys) == 2, f"{name}: a base spot isn't 4x3 at {group[0]}"
        for p in (1, 2):
            x0, y0, x1, y1 = self.starts[p]
            assert (x1 - x0, y1 - y0) == (3, 2), f"{name}: start {p} isn't 4x3"
        s1, s2 = self.start_tile(1), self.start_tile(2)
        d1, d2 = self.distances(*s1), self.distances(*s2)
        f1 = self.distances(*s1, wide=True)
        assert s2 in d1, f"{name}: no way on foot between the starts"
        assert s2 in f1, f"{name}: no way between the starts wide enough for a big unit"
        for group in self.base_spots:
            b = group[0]
            assert b in d1 and b in d2, f"{name}: the base at {b} can't be reached on foot"
            assert any(t in f1 for t in group), f"{name}: the base at {b} can't be reached by a big unit"
        # Every patch and node has open ground beside it that its side's workers can get to.
        for y in range(self.h):
            for x in range(self.w):
                if all_on_foot and self.t(x, y) in (MATTER, ENERGY):
                    assert any((x + dx, y + dy) in d1 for dx in (-1, 0, 1) for dy in (-1, 0, 1)), f"{name}: nothing can reach the resource at {x},{y}"
        # Two ways into a main is the most there may be (Henry, 2026-12-12), and the main
        # mustn't just run on into the rest of the map.
        for p in (1, 2):
            region, ways = self.ways_in(p)
            other = self.start_tile(3 - p)
            assert other not in region, f"{name}: player {p}'s main isn't closed off (mark its ways in with ramps or gates)"
            assert 1 <= len(ways) <= 2, f"{name}: player {p}'s main has {len(ways)} ways in"
        self.facts = self.measure(d1, d2)
        self.facts['long_walks'] = self.long_walks()
        return self

    def measure(self, d1=None, d2=None):
        s1, s2 = self.start_tile(1), self.start_tile(2)
        d1 = d1 or self.distances(*s1)
        d2 = d2 or self.distances(*s2)
        tiles = self.w * self.h
        count = lambda ch: sum(r.count(ch) for r in self.rows)
        region, ways = self.ways_in(1)
        # The main's rim: where climbers can come up (cliffs and walls onto ground that isn't
        # the map's edge), and how far its matter is from the nearest of it.
        rim = set()
        for (x, y) in region:
            for dx in (-1, 0, 1):
                for dy in (-1, 0, 1):
                    n = (x + dx, y + dy)
                    if self.inside(*n) and n not in region and (self.t(*n) == CLIFF or (self.walkable(*n) and not self.no_wall(x, y, *n))):
                        rim.add(n)
        patches = [(x, y) for (x, y) in self._near(region, MATTER)]
        to_rim = min((math.hypot(px - rx, py - ry) for (px, py) in patches for (rx, ry) in rim), default=0.0)
        # Each base's walk from each start, to say whose side it's on and how far out;
        # and how far it is for a climber and for a flier.
        c1 = self.distances(*s1, climb=True)
        bases = []
        for group in self.base_spots:
            xs, ys = [t[0] for t in group], [t[1] for t in group]
            b = (min(xs), min(ys))
            c = (min(xs) + 1, min(ys) + 1)
            near, far = d1.get(c, d1[group[0]])[0] / 10, d2.get(c, d2[group[0]])[0] / 10
            bases.append((b, near, far, c1[c][0] / 10, math.hypot(c[0] - s1[0], c[1] - s1[1])))
        mine = sorted((near, b, climb, fly) for (b, near, far, climb, fly) in bases if near <= far)
        shared = sum(1 for (b, near, far, climb, fly) in bases if abs(near - far) <= 1)
        path = self.path(d1, s2)
        return {
            'size': (self.w, self.h),
            'ground': d1[s2][0] / 10,
            'climb': c1[s2][0] / 10,
            'air': math.hypot(s1[0] - s2[0], s1[1] - s2[1]),
            'ways': [(len(g), width) for g, width in ways],
            'main_tiles': len(region),
            'rim': len(rim),
            'matter_to_rim': to_rim,
            'bases_a_side': len(mine) - shared,
            'bases_shared': shared,
            'base_walks': [round(n) for n, _, _, _ in mine],
            'base_climbs': [round(c) for _, _, c, _ in mine],
            'base_flights': [round(f) for _, _, _, f in mine],
            'base_at': [b for _, b, _, _ in mine],
            'matter': count(MATTER),
            'energy': count(ENERGY) // 4,
            'water_pct': 100.0 * count(WATER) / tiles,
            'high_pct': 100.0 * (count(HIGH) + count(CLIFF)) / tiles,
            'narrowest': self.bottleneck(),
            'path': path,
        }

    def long_walks(self, within=24):
        """Energy nodes that are near a start or a base spot as the crow flies and a long
        walk from it: (the node, the spot, tiles straight, tiles on foot). A bot that
        measures straight (as the bot does, out to 24 tiles) builds on these and its
        workers then walk the long way round."""
        out = []
        spots = [(self.starts[1][0], self.starts[1][1])] + sorted((min(x for x, _ in g), min(y for _, y in g)) for g in self.base_spots)
        nodes = [(min(x for x, _ in g), min(y for _, y in g)) for g in self._groups(lambda c: c == ENERGY)]
        for (sx, sy) in spots:
            d = None
            for (nx, ny) in nodes:
                straight = math.hypot(max(nx - (sx + 2), 0, (sx + 2) - (nx + 1)), max(ny - (sy + 1), 0, (sy + 1) - (ny + 1)))
                if straight >= within:
                    continue
                d = d or self.distances(sx + 1, sy + 1)
                beside = [d[(x, y)][0] / 10 for x in range(nx - 1, nx + 3) for y in range(ny - 1, ny + 3) if (x, y) in d]
                walk = min(beside) if beside else float('inf')
                if walk > max(1.5 * straight, straight + 10):
                    out.append(((nx, ny), (sx, sy), round(straight), walk if walk == float('inf') else round(walk)))
        return out

    def _near(self, region, ch):
        """The tiles of a kind that stand in or right beside a region."""
        out = []
        for y in range(self.h):
            for x in range(self.w):
                if self.t(x, y) == ch and any((x + dx, y + dy) in region for dx in (-2, -1, 0, 1, 2) for dy in (-2, -1, 0, 1, 2)):
                    out.append((x, y))
        return out

    def path(self, dist, to):
        out, at = [], to
        while at is not None:
            out.append(at)
            at = dist[at][1]
        return out[::-1]

    def summary(self):
        f = self.facts or self.measure()
        ways = ' and '.join(f"{width} wide" for _, width in f['ways'])
        bases = ', '.join(f"{w}/{c}/{a}" for w, c, a in zip(f['base_walks'], f['base_climbs'], f['base_flights']))
        return [
            f"{f['size'][0]}x{f['size'][1]} tiles. Start to start: {f['ground']:.0f} tiles on foot ({f['ground'] / TILES_PER_SECOND:.0f} s for a Marine), "
            f"{f['climb']:.0f} for a climber, {f['air']:.0f} for a flier.",
            f"Ways into a main on foot: {len(f['ways'])} ({ways}). The widest front that can walk from start to start: {f['narrowest']} tiles.",
            f"A main: {f['main_tiles']} open tiles; " + (f"{f['rim']} tiles of rim a climber can come over, the nearest {f['matter_to_rim']:.0f} tiles from its matter."
                                                        if f['rim'] else "no rim a climber can come over (water all round)."),
            f"Bases a side besides the main: {f['bases_a_side']}" + (f", and {f['bases_shared']} in the middle" if f['bases_shared'] else "")
            + f". From the start, on foot/climbing/flying: {bases} tiles.",
            f"Matter patches {f['matter']}, energy nodes {f['energy']}. Water {f['water_pct']:.0f}% of the map, high ground {f['high_pct']:.0f}%.",
        ] + ([f"Energy near a base as the crow flies but a long walk from it (node, base, straight, on foot): {f['long_walks']}"] if f.get('long_walks') else [])

    # -- the picture --
    def picture(self, scale=7, caption=True):
        from PIL import Image, ImageDraw, ImageFont
        f = self.facts or self.measure()
        col = {LOW: (150, 128, 92), HIGH: (196, 176, 130), CLIFF: (82, 66, 50), RAMP: (226, 150, 60),
               WATER: (52, 92, 150), MATTER: (90, 200, 230), ENERGY: (120, 230, 90),
               START1: (220, 60, 60), START2: (60, 90, 220), BASE: (240, 240, 240)}
        w, h = self.w, self.h
        font = ImageFont.load_default(size=13)
        small = ImageFont.load_default(size=11)
        lines = ([self.title] + self.summary() + self.notes) if caption else []
        legend = [('low ground', col[LOW]), ('high ground', col[HIGH]), ('cliff', col[CLIFF]), ('ramp or gate', col[RAMP]), ('water', col[WATER]),
                  ('matter', col[MATTER]), ('energy', col[ENERGY]), ('base spot', col[BASE]), ('start 1', col[START1]), ('start 2', col[START2])]
        foot = 8 + 16 * len(lines) + 40 if lines else 0
        im = Image.new('RGB', (w * scale, h * scale + foot), (24, 24, 28))
        px = im.load()
        for y in range(h):
            for x in range(w):
                c = col[self.t(x, y)]
                # Gates (ways in that are open ground) are shown as ramps are.
                if (x, y) in self.gates and self.t(x, y) in (LOW, HIGH):
                    c = col[RAMP]
                for yy in range(scale):
                    for xx in range(scale):
                        px[x * scale + xx, y * scale + yy] = c
        d = ImageDraw.Draw(im)
        # Walls: where ground two heights apart meets with no cliff tile between.
        for y in range(h):
            for x in range(w):
                if self.t(x, y) == CLIFF:
                    continue
                for dx, dy in ((1, 0), (0, 1)):
                    nx, ny = x + dx, y + dy
                    if self.inside(nx, ny) and self.t(nx, ny) != CLIFF and not self.no_wall(x, y, nx, ny):
                        if dx:
                            d.line([(nx * scale, y * scale), (nx * scale, (y + 1) * scale)], fill=(60, 46, 34), width=2)
                        else:
                            d.line([(x * scale, ny * scale), ((x + 1) * scale, ny * scale)], fill=(60, 46, 34), width=2)
        # The shortest walk between the starts.
        pts = [(x * scale + scale // 2, y * scale + scale // 2) for (x, y) in f['path']]
        for a, b in zip(pts[::3], pts[3::3]):
            d.line([a, b], fill=(255, 255, 255), width=1)
        # The ways into each main, with their widths.
        for p in (1, 2):
            for group, width in self.ways_in(p)[1]:
                cx = sum(x for x, _ in group) / len(group) + 0.5
                cy = sum(y for _, y in group) / len(group) + 0.5
                text = str(width)
                tw = d.textlength(text, font=font)
                d.text((cx * scale - tw / 2, cy * scale - 8), text, fill=(40, 20, 0), font=font)
        # Names and labels.
        for (x, y, text) in self.names:
            tw = d.textlength(text, font=small)
            bx = min(max(x * scale - tw / 2, 3), w * scale - tw - 3)
            by = min(max(y * scale - 6, 2), h * scale - 14)
            d.rectangle([bx - 2, by - 1, bx + tw + 2, by + 12], fill=(24, 24, 28))
            d.text((bx, by), text, fill=(255, 255, 255), font=small)
        for i, line in enumerate(lines):
            d.text((6, h * scale + 4 + 16 * i), line, fill=(255, 255, 255) if i == 0 else (210, 210, 210), font=font)
        if lines:
            x, y = 6, h * scale + 8 + 16 * len(lines)
            for text, c in legend + [('shortest walk', None)]:
                wide = 15 + d.textlength(text, font=small) + 14
                if x + wide > w * scale:
                    x, y = 6, y + 17
                if c is None:
                    d.line([(x, y + 7), (x + 10, y + 7)], fill=(255, 255, 255), width=1)
                else:
                    d.rectangle([x, y + 2, x + 10, y + 12], fill=c, outline=(200, 200, 200))
                d.text((x + 15, y), text, fill=(210, 210, 210), font=small)
                x += wide
        return im


if __name__ == '__main__':
    # The demo map, measured as the new ones are.
    here = os.path.dirname(os.path.abspath(__file__))
    m = load('The demo map', os.path.join(here, 'demo.txt')).check(all_on_foot=False)
    print('\n'.join(m.summary()))
