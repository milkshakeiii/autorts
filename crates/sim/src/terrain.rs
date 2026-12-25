//! Where units can be: which tiles each kind of movement can enter, the walls
//! between tiles, and paths.
//!
//! A wall stands wherever high ground meets low ground with no ramp between: a
//! north-facing cliff, which has no row of rock tiles of its own (Henry,
//! 2026-12-05: "north-facing cliffs don't have a blocked-off row"). Only fliers go
//! over a wall. A climber stands where a walker does, and has jumps from one side of a
//! cliff to the other besides (`crate::jump`).
//!
//! Positions are fixed-point: [`SUB`] sub-pixels per world pixel, so every step of
//! the simulation is whole-number arithmetic and repeats exactly.


use crate::jump::{Crossing, Hop, Hops};
use crate::map::{Map, TILE_PX, Tile};

/// Sub-pixels per world pixel.
pub const SUB: i32 = 256;
/// One tile, in sub-pixels.
pub const TILE: i32 = TILE_PX * SUB;

/// A point in the world, in sub-pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}

impl Pos {
    pub const fn new(x: i32, y: i32) -> Pos {
        Pos { x, y }
    }

    /// The centre of a tile.
    pub const fn tile_center(tx: i32, ty: i32) -> Pos {
        Pos { x: tx * TILE + TILE / 2, y: ty * TILE + TILE / 2 }
    }

    /// The tile this point is in.
    pub fn tile(self) -> (i32, i32) {
        (self.x.div_euclid(TILE), self.y.div_euclid(TILE))
    }

    pub fn dist2(self, o: Pos) -> i64 {
        let dx = (self.x - o.x) as i64;
        let dy = (self.y - o.y) as i64;
        dx * dx + dy * dy
    }

    pub fn dist(self, o: Pos) -> i64 {
        isqrt(self.dist2(o) as u64) as i64
    }

    /// Whether `dist` is no more than `r`, without the root.
    pub fn within(self, o: Pos, r: i64) -> bool {
        r >= 0 && self.dist2(o) < (r + 1) * (r + 1)
    }
}

/// Where something moving from `from` to `to` comes to rest: `to`, or, where
/// `to` is exactly on the line between two tiles, a sub-pixel short of the
/// line.
///
/// A place's tile is its sub-pixels divided by a tile's and rounded down, so
/// a place exactly on a line is in the tile to the east or the south of it.
/// On a map whose two sides are each other's image, its twin is exactly on a
/// line too, and in the tile that isn't the twin of that: one of the two
/// stands on the far side of the line it came to and the other on the near
/// side, and they take different ways from there. A sub-pixel is a 256th of
/// a pixel. Nothing stands exactly on a line, so both stay on the side they
/// came from.
pub fn short_of_lines(from: Pos, to: Pos) -> Pos {
    let short = |f: i32, t: i32| if t.rem_euclid(TILE) == 0 { t - (t - f).signum() } else { t };
    Pos::new(short(from.x, to.x), short(from.y, to.y))
}

/// The whole-number square root, rounded down. Starts from the floating-point root
/// (fast, and exact for these sizes) and corrects it, so it always matches the
/// integer answer and repeats exactly on every machine.
pub fn isqrt(v: u64) -> u64 {
    let mut r = (v as f64).sqrt() as u64;
    while r > 0 && r.saturating_mul(r) > v {
        r -= 1;
    }
    while (r + 1).saturating_mul(r + 1) <= v {
        r += 1;
    }
    r
}

/// Movement kinds, as bits.
pub const WALK: u8 = 1;
pub const CLIMB: u8 = 2;
pub const SWIM: u8 = 4;
pub const FLY: u8 = 8;

/// Whether a unit with these movement bits can stand on a tile.
pub fn can_enter(tile: Tile, mask: u8) -> bool {
    if mask & FLY != 0 {
        return true;
    }
    match tile {
        Tile::Low | Tile::High | Tile::Ramp | Tile::Base | Tile::Start(_) => mask & WALK != 0,
        Tile::Cliff => false,
        Tile::Water => mask & SWIM != 0,
        Tile::Matter | Tile::Energy => false,
    }
}

/// The height of every tile, for walls and sight: 0 low ground, 1 ramps, 2 high
/// ground and cliffs. Other tiles (water, resources, start and base spots) take the height of
/// the nearest low or high ground.
pub fn heights(map: &Map) -> Vec<u8> {
    let (w, h) = (map.width(), map.height());
    let mut out = vec![u8::MAX; w * h];
    let mut q = std::collections::VecDeque::new();
    for y in 0..h {
        for x in 0..w {
            let v = match map.tile(x, y) {
                Tile::Low => Some(0),
                Tile::Ramp => Some(1),
                Tile::High | Tile::Cliff => Some(2),
                _ => None,
            };
            if let Some(v) = v {
                out[y * w + x] = v;
                q.push_back((x, y));
            }
        }
    }
    while let Some((x, y)) = q.pop_front() {
        let v = out[y * w + x];
        for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                continue;
            }
            let i = ny as usize * w + nx as usize;
            if out[i] == u8::MAX {
                out[i] = v;
                q.push_back((nx as usize, ny as usize));
            }
        }
    }
    for v in out.iter_mut() {
        if *v == u8::MAX {
            *v = 0;
        }
    }
    out
}

/// Which tiles one class of unit can stand on, and which walls it can't cross: a
/// movement mask, and how many tiles round the one it's on must be open too.
#[derive(Clone, Debug)]
pub struct Layer {
    pub mask: u8,
    /// 0 for a unit that fits one-tile gaps; 1 for one that needs every tile around it
    /// open (three-tile gaps), and so on.
    pub clear: i32,
    pub w: i32,
    pub h: i32,
    open: Vec<bool>,
    heights: Vec<u8>,
    /// Fliers go over walls.
    over_walls: bool,
    /// The cliffs a climber can jump, and the jumps it can make as things stand; none for
    /// anything else.
    faces: Vec<Crossing>,
    hops: Hops,
    /// For each open tile, which of the eight steps from it are allowed
    /// (`step_ok`): a bit each, in the order of `NEIGHBOURS`. It's what making a
    /// flow field spends its time asking, so it's worked out once, the first
    /// time a flow field is wanted on this layer.
    steps: std::sync::OnceLock<Vec<u8>>,
    /// For each open tile, the stretch of ground it's part of (`ground`), from 1:
    /// worked out the first time it's asked.
    grounds: std::sync::OnceLock<Vec<u32>>,
}

impl Layer {
    /// A unit with clearance `clear` needs every tile within that many of the one it's on
    /// to be open too, and none of them behind a wall (`UnitKind::clearance`).
    pub fn new(map: &Map, mask: u8, clear: i32) -> Layer {
        Layer::with_blocked(map, mask, clear, None)
    }

    /// The same, with some tiles also blocked (by buildings) for everything but fliers.
    pub fn with_blocked(map: &Map, mask: u8, clear: i32, blocked: Option<&[bool]>) -> Layer {
        let (w, h) = (map.width() as i32, map.height() as i32);
        let flies = mask & FLY != 0;
        let heights = heights(map);
        let over_walls = flies;
        let crossable = |ax: i32, ay: i32, bx: i32, by: i32| {
            over_walls || (heights[(ay * w + ax) as usize] as i32 - heights[(by * w + bx) as usize] as i32).abs() < 2
        };
        let base: Vec<bool> = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| {
                can_enter(map.tile(x as usize, y as usize), mask)
                    && (flies || !blocked.is_some_and(|b| b[(y * w + x) as usize]))
            })
            .collect();
        let clear = if mask & FLY != 0 { 0 } else { clear.max(0) };
        let open = if clear == 0 {
            base
        } else {
            let at = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && base[(y * w + x) as usize];
            // Every tile around must be open, and none behind a wall.
            (0..h)
                .flat_map(|y| (0..w).map(move |x| (x, y)))
                .map(|(x, y)| (-clear..=clear).all(|dy| (-clear..=clear).all(|dx| at(x + dx, y + dy) && crossable(x, y, x + dx, y + dy))))
                .collect()
        };
        let faces = if mask & CLIMB != 0 && !flies { crate::jump::faces(map, &heights) } else { Vec::new() };
        let mut layer =
            Layer { mask, clear, w, h, open, heights, over_walls, faces, hops: Hops::default(), steps: std::sync::OnceLock::new(), grounds: std::sync::OnceLock::new() };
        layer.hops = Hops::over(&layer.faces, &layer);
        layer
    }

    /// Takes in that the tiles of a rectangle are taken by a building now, or free again
    /// (`blocked`): what comes out is what `with_blocked` would make of the whole map, but
    /// only the tiles the rectangle bears on are worked out again. (All of them, for every
    /// kind of walker, each time a building went up or came down, was a third of the longest
    /// ticks of a match: 2026-12-22.)
    pub fn reblock(&mut self, map: &Map, blocked: &[bool], (x, y, w, h): (i32, i32, i32, i32)) {
        if self.mask & FLY != 0 {
            return;
        }
        let (mask, map_w, map_h) = (self.mask, self.w, self.h);
        let base = |x: i32, y: i32| x >= 0 && y >= 0 && x < map_w && y < map_h && can_enter(map.tile(x as usize, y as usize), mask) && !blocked[(y * map_w + x) as usize];
        let near = |by: i32| ((y - by).max(0)..(y + h + by).min(map_h)).flat_map(move |ty| ((x - by).max(0)..(x + w + by).min(map_w)).map(move |tx| (tx, ty)));
        let c = self.clear;
        let open: Vec<(usize, bool)> = near(c).map(|(tx, ty)| (self.idx(tx, ty), (-c..=c).all(|dy| (-c..=c).all(|dx| base(tx + dx, ty + dy) && (c == 0 || self.level_with(tx, ty, tx + dx, ty + dy)))))).collect();
        for (i, on) in open {
            self.open[i] = on;
        }
        self.grounds = std::sync::OnceLock::new();
        self.hops = Hops::over(&self.faces, self);
        // (A step is allowed or not by the tiles it's from, to and between.)
        if let Some(mut steps) = self.steps.take() {
            for (tx, ty) in near(c + 1) {
                steps[self.idx(tx, ty)] = self.steps_from(tx, ty);
            }
            self.steps = std::sync::OnceLock::from(steps);
        }
    }

    /// Whether no wall stands between two tiles, straight across.
    fn level_with(&self, ax: i32, ay: i32, bx: i32, by: i32) -> bool {
        self.over_walls || (self.heights[self.idx(ax, ay)] as i32 - self.heights[self.idx(bx, by)] as i32).abs() < 2
    }

    /// The jumps that can be made from a tile: a climber's, from beside a cliff.
    pub fn hops_from(&self, tx: i32, ty: i32) -> &[Hop] {
        self.hops.from(self.idx(tx, ty))
    }

    /// All the jumps there are on this layer.
    pub fn hops(&self) -> &Hops {
        &self.hops
    }

    /// Which stretch of ground a tile is part of, if it's open: two tiles have the same
    /// one where a unit of this layer can walk from either to the other, or jump. The
    /// numbers mean nothing but that.
    pub fn ground(&self, tx: i32, ty: i32) -> Option<u32> {
        if !self.open(tx, ty) {
            return None;
        }
        let grounds = self.grounds.get_or_init(|| {
            let steps = self.steps();
            let mut grounds = vec![0u32; (self.w * self.h) as usize];
            let mut next = 0;
            let mut todo = Vec::new();
            for start in 0..grounds.len() {
                if grounds[start] != 0 || !self.open[start] {
                    continue;
                }
                next += 1;
                grounds[start] = next;
                todo.push(start);
                while let Some(tile) = todo.pop() {
                    for (k, &(dx, dy, _)) in NEIGHBOURS.iter().enumerate() {
                        if steps[tile] & (1 << k) != 0 {
                            let to = (tile as i32 + dy * self.w + dx) as usize;
                            if grounds[to] == 0 {
                                grounds[to] = next;
                                todo.push(to);
                            }
                        }
                    }
                    for hop in self.hops.from(tile) {
                        let to = self.idx(hop.to.0, hop.to.1);
                        if grounds[to] == 0 {
                            grounds[to] = next;
                            todo.push(to);
                        }
                    }
                }
            }
            grounds
        });
        Some(grounds[self.idx(tx, ty)])
    }

    /// Which of the `NEIGHBOURS` of each tile can be stepped to from it, a bit for each in
    /// their order: for whoever makes a flow field of their own (bot v5's careful ways do).
    /// A climber's jumps come on top of them (`hops_from`).
    pub fn steps(&self) -> &[u8] {
        self.steps.get_or_init(|| {
            (0..self.h).flat_map(|y| (0..self.w).map(move |x| (x, y))).map(|(x, y)| self.steps_from(x, y)).collect()
        })
    }

    /// The same for one tile.
    fn steps_from(&self, x: i32, y: i32) -> u8 {
        if !self.open(x, y) {
            return 0;
        }
        NEIGHBOURS.iter().enumerate().filter(|(_, (dx, dy, _))| step_ok(self, x, y, *dx, *dy)).fold(0, |allowed, (k, _)| allowed | 1 << k)
    }

    /// Whether a unit can step straight between two neighbouring tiles without a
    /// wall in the way. A diagonal step needs both ways round to be clear.
    pub fn crossable(&self, ax: i32, ay: i32, bx: i32, by: i32) -> bool {
        if self.over_walls {
            return true;
        }
        let h = |x: i32, y: i32| self.heights[(y.clamp(0, self.h - 1) * self.w + x.clamp(0, self.w - 1)) as usize] as i32;
        let pair = |ax: i32, ay: i32, bx: i32, by: i32| (h(ax, ay) - h(bx, by)).abs() < 2;
        if ax == bx || ay == by {
            pair(ax, ay, bx, by)
        } else {
            pair(ax, ay, bx, ay) && pair(bx, ay, bx, by) && pair(ax, ay, ax, by) && pair(ax, by, bx, by)
        }
    }

    /// Whether a unit at `from` can move to `to` this tick: `to` is open, and no wall
    /// lies between their tiles.
    pub fn can_move(&self, from: Pos, to: Pos) -> bool {
        if !self.open_at(to) {
            return false;
        }
        let (a, b) = (from.tile(), to.tile());
        if a == b || self.over_walls {
            return true;
        }
        if (a.0 - b.0).abs() <= 1 && (a.1 - b.1).abs() <= 1 {
            self.crossable(a.0, a.1, b.0, b.1)
        } else {
            self.line_open(from, to)
        }
    }

    pub fn open(&self, tx: i32, ty: i32) -> bool {
        tx >= 0 && ty >= 0 && tx < self.w && ty < self.h && self.open[(ty * self.w + tx) as usize]
    }

    pub fn open_at(&self, p: Pos) -> bool {
        let (tx, ty) = p.tile();
        self.open(tx, ty)
    }

    fn idx(&self, tx: i32, ty: i32) -> usize {
        (ty * self.w + tx) as usize
    }

    /// The open tile nearest to the middle of (tx, ty): see `open_near`.
    pub fn nearest_open(&self, tx: i32, ty: i32) -> Option<(i32, i32)> {
        self.open_near(Pos::tile_center(tx.clamp(0, self.w - 1), ty.clamp(0, self.h - 1)), &[])
    }

    /// The open tile nearest a place: the one the place is in, where that's
    /// open, and otherwise the one whose middle is nearest the place. Of
    /// several as near, it's the one nearest `toward` (the units being sent
    /// there, as a rule: the tile that's least far for them all together), and
    /// then the one nearest the middle of the map.
    ///
    /// Nothing here goes by the compass, so on a map whose two sides are each
    /// other's image, a unit of one side is sent where its twin on the other
    /// side is. (The search used to go out from the place's tile east first,
    /// then west, south and north, and the middle of a building an even number
    /// of tiles wide is in the eastern of its two middle columns. So whatever
    /// was sent at a main building went to its east wall, wherever it had come
    /// from: among one side's workers and behind the other side's building, on
    /// a map mirrored west to east. maps/README.md, "Found while drawing
    /// them", 3l.)
    pub fn open_near(&self, at: Pos, toward: &[Pos]) -> Option<(i32, i32)> {
        self.open_near_of(at, toward, None)
    }

    /// As `open_near`, for a place that may be on the line through the middle
    /// of the map, where two tiles as good as each other are each other's
    /// twins and nothing about the map tells them apart: of those, the one
    /// nearer `home`, which is one side's own place.
    pub fn open_near_of(&self, at: Pos, toward: &[Pos], home: Option<Pos>) -> Option<(i32, i32)> {
        let at = Pos::new(at.x.clamp(0, self.w * TILE - 1), at.y.clamp(0, self.h * TILE - 1));
        let (tx, ty) = at.tile();
        let middle = Pos::new(self.w * TILE / 2, self.h * TILE / 2);
        let key = |&(p, x, y): &(Pos, i32, i32)| (p.dist2(at), toward.iter().map(|t| p.dist2(*t) as i128).sum::<i128>(), p.dist2(middle), home.map_or(0, |h| p.dist2(h)), y, x);
        // A place exactly on the line between two tiles (the middle of a
        // building an even number of tiles wide) is in both: of those that
        // are open, the one chosen as below.
        let (on_x, on_y) = (at.x % TILE == 0, at.y % TILE == 0);
        if on_x || on_y {
            let touching = (ty - on_y as i32..=ty).flat_map(|y| (tx - on_x as i32..=tx).map(move |x| (x, y))).filter(|&(x, y)| self.open(x, y)).map(|(x, y)| (Pos::tile_center(x, y), x, y)).min_by_key(key);
            if let Some((_, x, y)) = touching {
                return Some((x, y));
            }
        } else if self.open(tx, ty) {
            return Some((tx, ty));
        }
        // A wider box each time. A tile outside the box is more than `r` tiles
        // from the place, so the nearest inside it that's within `r` is the
        // nearest of all.
        let mut r = 2;
        loop {
            let reach = (r as i64 * TILE as i64).pow(2);
            let best = (ty - r..=ty + r)
                .flat_map(|y| (tx - r..=tx + r).map(move |x| (x, y)))
                .filter(|&(x, y)| self.open(x, y))
                .map(|(x, y)| (Pos::tile_center(x, y), x, y))
                .filter(|(p, _, _)| p.dist2(at) <= reach)
                .min_by_key(key);
            if let Some((_, x, y)) = best {
                return Some((x, y));
            }
            if r > self.w.max(self.h) {
                return None;
            }
            r *= 2;
        }
    }

    /// Whether a straight walk from `a` to `b` stays on open tiles and crosses no
    /// wall. Samples every quarter tile, plus both ends.
    pub fn line_open(&self, a: Pos, b: Pos) -> bool {
        let len = a.dist(b);
        let step = (TILE / 4) as i64;
        let n = (len / step).max(1);
        let mut last = a.tile();
        for i in 0..=n {
            // (A point exactly on the line between two tiles counts as on
            // the side the walk comes from: `short_of_lines`.)
            let p = short_of_lines(a, Pos::new(a.x + ((b.x - a.x) as i64 * i / n) as i32, a.y + ((b.y - a.y) as i64 * i / n) as i32));
            if !self.open_at(p) {
                return false;
            }
            let t = p.tile();
            if t != last && !self.crossable(last.0, last.1, t.0, t.1) {
                return false;
            }
            last = t;
        }
        true
    }
}

/// Unreachable, in a flow field.
pub const FAR: u32 = u32::MAX;

/// The eight neighbours, with their step costs (10 straight, 14 diagonal), in a
/// fixed order so ties always break the same way.
pub const NEIGHBOURS: [(i32, i32, u32); 8] =
    [(1, 0, 10), (0, 1, 10), (-1, 0, 10), (0, -1, 10), (1, 1, 14), (-1, 1, 14), (-1, -1, 14), (1, -1, 14)];

/// Whether a step from (x, y) by (dx, dy) is allowed: the target must be open, no
/// wall may be in the way, and a diagonal step mustn't cut a blocked corner.
pub fn step_ok(layer: &Layer, x: i32, y: i32, dx: i32, dy: i32) -> bool {
    layer.open(x + dx, y + dy)
        && (dx == 0 || dy == 0 || (layer.open(x + dx, y) && layer.open(x, y + dy)))
        && layer.crossable(x, y, x + dx, y + dy)
}

/// A flow field: for every tile, the cost of the cheapest path to the goal.
///
/// (Worked out from the goal outward, nearest tiles first. A step costs 10 or
/// 14, so the tiles still to be gone out from are never more than 14 apart in
/// cost: they're kept in a ring of fifteen lists, one for each cost, and no
/// sorting is needed. With each tile's allowed steps looked up and not worked
/// out again, a field takes a few times less to make than it did with a
/// sorted queue. The costs come out the same: the cheapest path's cost is
/// what it is, whatever order the tiles are gone through in. A climber's jump costs more
/// than a step (`Hop::cost`), so a field that has any keeps a longer ring.)
pub fn flow_field(layer: &Layer, goal: (i32, i32)) -> Vec<u32> {
    let mut field = Field::default();
    field.start(layer, goal);
    field.go_on(layer, None);
    field.dist
}

/// A flow field worked out only as far from its goal as it's been asked about
/// (`reach`): the tiles nearer the goal than one that's been reached have the
/// costs `flow_field` gives them, and those farther off have a higher cost than
/// it has. That's all a unit on its way needs, which only ever looks for the
/// next tile with less to go.
///
/// (A unit stepping back from an enemy goes a few tiles, and the field for it
/// used to be worked out over the whole map: a seventh of the time a tried
/// fight took. And each building put up had every field in use worked out
/// again, whole, in the one tick: 2026-12-22.)
#[derive(Clone, Debug, Default)]
pub struct Field {
    dist: Vec<u32>,
    ring: Vec<Vec<u32>>,
    /// How many tiles are in the lists, and the cost it's got to: tiles that
    /// cost less have been gone out from.
    waiting: usize,
    at: u32,
}

/// How many lists a field's tiles are kept in: more than any step costs, and any jump.
const RING: usize = 15;
pub const RING_WITH_JUMPS: usize = 128;

impl Field {
    /// Begins it again for a goal, keeping what room it has.
    pub fn start(&mut self, layer: &Layer, goal: (i32, i32)) {
        self.dist.clear();
        self.dist.resize((layer.w * layer.h) as usize, FAR);
        self.ring.iter_mut().for_each(Vec::clear);
        self.ring.resize_with(if layer.hops.is_empty() { RING } else { RING_WITH_JUMPS }, Vec::new);
        (self.waiting, self.at) = (0, 0);
        if layer.open(goal.0, goal.1) {
            let start = layer.idx(goal.0, goal.1);
            self.dist[start] = 0;
            self.ring[0].push(start as u32);
            self.waiting = 1;
        }
    }

    /// Works it out as far as a tile (all of it, where that can't be got to), and gives
    /// the costs.
    pub fn reach(&mut self, layer: &Layer, tx: i32, ty: i32) -> &[u32] {
        if tx >= 0 && ty >= 0 && tx < layer.w && ty < layer.h {
            self.go_on(layer, Some(layer.idx(tx, ty)));
        }
        &self.dist
    }

    fn go_on(&mut self, layer: &Layer, until: Option<usize>) {
        // (A tile whose cost is no more than what it's got to can't be reached more cheaply.)
        let done = |s: &Field| s.waiting == 0 || until.is_some_and(|tile| s.dist[tile] <= s.at);
        if done(self) {
            return;
        }
        let steps = layer.steps();
        let to: [i32; 8] = NEIGHBOURS.map(|(dx, dy, _)| dy * layer.w + dx);
        let ring = self.ring.len();
        while !done(self) {
            let d = self.at;
            let slot = d as usize % ring;
            if !self.ring[slot].is_empty() {
                // (Nothing's added to this list while it's gone through: a step
                // on from here costs less than the ring has lists.)
                let mut tiles = std::mem::take(&mut self.ring[slot]);
                self.waiting -= tiles.len();
                for &tile in &tiles {
                    // (Reached more cheaply since it was listed: done already.)
                    if self.dist[tile as usize] != d {
                        continue;
                    }
                    let allowed = steps[tile as usize];
                    for (k, &(_, _, c)) in NEIGHBOURS.iter().enumerate() {
                        if allowed & (1 << k) == 0 {
                            continue;
                        }
                        let next = (tile as i32 + to[k]) as usize;
                        let nd = d + c;
                        if nd < self.dist[next] {
                            self.dist[next] = nd;
                            self.ring[nd as usize % ring].push(next as u32);
                            self.waiting += 1;
                        }
                    }
                    // (Each jump can be made the other way for as much.)
                    for hop in layer.hops.from(tile as usize) {
                        let next = layer.idx(hop.to.0, hop.to.1);
                        let nd = d + hop.cost();
                        if nd < self.dist[next] {
                            self.dist[next] = nd;
                            self.ring[nd as usize % ring].push(next as u32);
                            self.waiting += 1;
                        }
                    }
                }
                tiles.clear();
                self.ring[slot] = tiles;
            }
            self.at += 1;
        }
    }
}

/// The next tile downhill in a flow field from (x, y), if any: see
/// `downhill_toward`.
pub fn downhill(layer: &Layer, field: &[u32], x: i32, y: i32) -> Option<(i32, i32)> {
    downhill_toward(layer, field, x, y, &[])
}

/// The next tile downhill in a flow field from (x, y), if any: the neighbour
/// with the least still to go. Of several with as little, it's the one whose
/// middle is nearest the first of `toward`, then the second, and then the
/// middle of the map. A unit on its way gives where it's going and where it is,
/// so of two ways round as long as each other it takes the one that keeps
/// nearer its target, and then the one it's nearer already.
///
/// (It used to be the first of them in the order of `NEIGHBOURS`: east, south,
/// west, north. On a map whose two sides are each other's image that's one way
/// round for one side and the other way for its twin.)
pub fn downhill_toward(layer: &Layer, field: &[u32], x: i32, y: i32, toward: &[Pos]) -> Option<(i32, i32)> {
    let here = field[layer.idx(x, y)];
    let middle = Pos::new(layer.w * TILE / 2, layer.h * TILE / 2);
    let key = |t: (i32, i32)| {
        let c = Pos::tile_center(t.0, t.1);
        (toward.first().map_or(0, |p| c.dist2(*p)), toward.get(1).map_or(0, |p| c.dist2(*p)), c.dist2(middle))
    };
    let mut best: Option<(u32, (i32, i32))> = None;
    for &(dx, dy, _) in &NEIGHBOURS {
        if !step_ok(layer, x, y, dx, dy) {
            continue;
        }
        let t = (x + dx, y + dy);
        let d = field[layer.idx(t.0, t.1)];
        if d < here && best.is_none_or(|(bd, bt)| d < bd || (d == bd && key(t) < key(bt))) {
            best = Some((d, t));
        }
    }
    best.map(|(_, t)| t)
}

/// What comes next on the way down a flow field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Step((i32, i32)),
    /// A jump across a cliff, from this tile.
    Jump(Hop),
}

impl Next {
    pub fn tile(&self) -> (i32, i32) {
        match self {
            Next::Step(t) => *t,
            Next::Jump(hop) => hop.to,
        }
    }
}

/// What comes next on the way down a flow field from (x, y), if anything: a step, as
/// `downhill_toward` has it, or a jump, where that's the shortest way and no step is as
/// short. Of two such jumps, it's the one that lands nearest the first of `toward`, and so
/// on, as of two steps. `extra` is what the field adds to this tile's cost for its danger,
/// if it's one that does (bot v5's careful ways).
pub fn onward(layer: &Layer, field: &[u32], x: i32, y: i32, toward: &[Pos], extra: u32) -> Option<Next> {
    let hops = layer.hops_from(x, y);
    if !hops.is_empty() {
        let here = field[layer.idx(x, y)];
        let leads = |t: (i32, i32), cost: u32| field[layer.idx(t.0, t.1)].checked_add(cost + extra).is_some_and(|d| d == here);
        if here != FAR && !NEIGHBOURS.iter().any(|&(dx, dy, c)| step_ok(layer, x, y, dx, dy) && leads((x + dx, y + dy), c)) {
            let middle = Pos::new(layer.w * TILE / 2, layer.h * TILE / 2);
            let key = |hop: &&Hop| {
                let c = Pos::tile_center(hop.to.0, hop.to.1);
                (toward.first().map_or(0, |p| c.dist2(*p)), toward.get(1).map_or(0, |p| c.dist2(*p)), c.dist2(middle))
            };
            if let Some(&hop) = hops.iter().filter(|h| leads(h.to, h.cost())).min_by_key(key) {
                return Some(Next::Jump(hop));
            }
        }
    }
    downhill_toward(layer, field, x, y, toward).map(Next::Step)
}

/// The flow-field cost at a tile.
pub fn field_at(layer: &Layer, field: &[u32], tx: i32, ty: i32) -> u32 {
    if tx < 0 || ty < 0 || tx >= layer.w || ty >= layer.h {
        return FAR;
    }
    field[layer.idx(tx, ty)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::DEMO_MAP;
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;

    /// The flow field as it was made until 2026-12-12, with a sorted queue: to
    /// check the quicker way against.
    fn flow_field_with_a_sorted_queue(layer: &Layer, goal: (i32, i32)) -> Vec<u32> {
        let mut dist = vec![FAR; (layer.w * layer.h) as usize];
        if !layer.open(goal.0, goal.1) {
            return dist;
        }
        let mut heap = BinaryHeap::new();
        dist[layer.idx(goal.0, goal.1)] = 0;
        heap.push(Reverse((0u32, goal.1, goal.0)));
        while let Some(Reverse((d, y, x))) = heap.pop() {
            if d > dist[layer.idx(x, y)] {
                continue;
            }
            for &(dx, dy, c) in &NEIGHBOURS {
                if !step_ok(layer, x, y, dx, dy) {
                    continue;
                }
                let (nx, ny) = (x + dx, y + dy);
                let nd = d + c;
                let i = layer.idx(nx, ny);
                if nd < dist[i] {
                    dist[i] = nd;
                    heap.push(Reverse((nd, ny, nx)));
                }
            }
            for hop in layer.hops_from(x, y) {
                let i = layer.idx(hop.to.0, hop.to.1);
                if d + hop.cost() < dist[i] {
                    dist[i] = d + hop.cost();
                    heap.push(Reverse((dist[i], hop.to.1, hop.to.0)));
                }
            }
        }
        dist
    }

    /// The quicker way of making a flow field gives the field the old way
    /// gave, tile for tile: on the demo map, for walkers, climbers, swimmers,
    /// fliers and wide units, with and without buildings in the way, to goals
    /// all over the map (open or not).
    #[test]
    fn a_flow_field_comes_out_as_it_always_did() {
        let map = Map::parse(DEMO_MAP).unwrap();
        let (w, h) = (map.width() as i32, map.height() as i32);
        // Some buildings' worth of blocked tiles, scattered.
        let mut blocked = vec![false; (w * h) as usize];
        let mut seed = 12345u64;
        let mut next = |n: i32| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 33) % n as u64) as i32
        };
        for _ in 0..60 {
            let (x, y, bw, bh) = (next(w - 4), next(h - 4), 2 + next(3), 2 + next(3));
            for ty in y..(y + bh).min(h) {
                for tx in x..(x + bw).min(w) {
                    blocked[(ty * w + tx) as usize] = true;
                }
            }
        }
        let mut fields = 0;
        for mask in [WALK, WALK | SWIM, WALK | CLIMB, FLY] {
            for clear in [0, 1, 2] {
                for blocked in [None, Some(blocked.as_slice())] {
                    let layer = Layer::with_blocked(&map, mask, clear, blocked);
                    for _ in 0..25 {
                        let goal = (next(w), next(h));
                        assert_eq!(flow_field(&layer, goal), flow_field_with_a_sorted_queue(&layer, goal), "mask {mask} clear {clear} goal {goal:?}");
                        fields += 1;
                    }
                }
            }
        }
        assert_eq!(fields, 600);
    }

    /// A layer that's told of buildings one by one is the layer that would be made with them
    /// all there, and so are its steps; and a field worked out as far as it's asked about has
    /// the whole field's costs that far, and sends a unit the same way from every tile.
    #[test]
    fn a_field_asked_about_tile_by_tile_and_a_layer_changed_in_part_come_out_whole() {
        let map = Map::parse(DEMO_MAP).unwrap();
        let (w, h) = (map.width() as i32, map.height() as i32);
        let mut seed = 777u64;
        let mut next = |n: i32| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 33) % n as u64) as i32
        };
        for mask in [WALK, WALK | SWIM, WALK | CLIMB, FLY] {
            for clear in [0, 1, 2] {
                let mut blocked = vec![false; (w * h) as usize];
                let mut layer = Layer::new(&map, mask, clear);
                let mut field = Field::default();
                for round in 0..40 {
                    // Up it goes, or (every third) down again; some over the map's edge.
                    let rect = (next(w + 2) - 2, next(h + 2) - 2, 1 + next(4), 1 + next(4));
                    for y in rect.1.max(0)..(rect.1 + rect.3).min(h) {
                        for x in rect.0.max(0)..(rect.0 + rect.2).min(w) {
                            blocked[(y * w + x) as usize] = round % 3 != 2;
                        }
                    }
                    layer.reblock(&map, &blocked, rect);
                    let whole = Layer::with_blocked(&map, mask, clear, Some(&blocked));
                    assert!(layer.open == whole.open, "mask {mask} clear {clear} round {round}");
                    assert!(layer.steps() == whole.steps(), "mask {mask} clear {clear} round {round}");
                    let goal = (next(w), next(h));
                    let all = flow_field(&whole, goal);
                    field.start(&layer, goal);
                    for _ in 0..12 {
                        let (x, y) = (next(w), next(h));
                        let far = all[(y * w + x) as usize];
                        let costs = field.reach(&layer, x, y);
                        assert!(costs.iter().zip(&all).all(|(c, a)| if *a <= far { c == a } else { *c > far }), "mask {mask} clear {clear} goal {goal:?} asked at {x}, {y}");
                        assert_eq!(downhill(&layer, costs, x, y), downhill(&whole, &all, x, y));
                    }
                }
            }
        }
    }

    #[test]
    fn isqrt_matches_the_integer_square_root() {
        for v in (0..100_000u64).chain([u32::MAX as u64, (1 << 40) - 1, 1 << 40, (1 << 52) + 12345, u64::MAX / 4]) {
            assert_eq!(isqrt(v), v.isqrt(), "{v}");
        }
        for n in [3u64, 1_000, 999_983, 1 << 26, (1 << 31) - 1] {
            for v in [n * n - 1, n * n, n * n + 1] {
                assert_eq!(isqrt(v), v.isqrt(), "{v}");
            }
        }
        // And being within a distance is what the root says it is.
        let from = Pos::new(100, 100);
        for (x, y) in (0..200).flat_map(|x| (0..200).map(move |y| (x, y))) {
            let to = Pos::new(x, y);
            for r in [-1, 0, 1, from.dist(to) - 1, from.dist(to), 70] {
                assert_eq!(from.within(to, r), from.dist(to) <= r, "{to:?} within {r}");
            }
        }
    }

    #[test]
    fn walkers_swimmers_climbers_and_fliers_enter_the_right_tiles() {
        assert!(can_enter(Tile::Low, WALK) && can_enter(Tile::Ramp, WALK) && !can_enter(Tile::Cliff, WALK));
        assert!(!can_enter(Tile::Water, WALK) && can_enter(Tile::Water, WALK | SWIM));
        assert!(!can_enter(Tile::Cliff, WALK | CLIMB), "a climber jumps it, and can't stand on it");
        assert!(!can_enter(Tile::Matter, WALK | CLIMB | SWIM) && can_enter(Tile::Matter, FLY));
    }

    #[test]
    fn wide_units_need_three_tile_gaps() {
        // A wall with a one-tile gap, and further down a two-tile gap.
        let text = "\
.....
.....
##.##
.....
##..#
.....
.....
";
        let map = Map::parse(text).unwrap();
        let narrow = Layer::new(&map, WALK, 0);
        let wide = Layer::new(&map, WALK, 1);
        assert!(narrow.open(2, 2));
        assert!(!wide.open(2, 2), "a wide unit can't stand in a one-tile gap");
        assert!(!wide.open(2, 4) && !wide.open(3, 4), "nor in a two-tile gap");
        let f = flow_field(&wide, (2, 6));
        assert_eq!(field_at(&wide, &f, 2, 0), FAR, "nor pass through it");
        let f = flow_field(&narrow, (2, 6));
        assert_ne!(field_at(&narrow, &f, 2, 0), FAR);
    }

    #[test]
    fn the_demo_main_is_reachable_on_foot_only_up_the_ramp() {
        let map = Map::parse(DEMO_MAP).unwrap();
        let walk = Layer::new(&map, WALK, 0);
        let f = flow_field(&walk, (12, 11));
        // From the lake's east shore, the path exists and goes through a ramp tile.
        let (mut x, mut y) = (57, 48);
        assert_ne!(field_at(&walk, &f, x, y), FAR);
        let mut via_ramp = false;
        while let Some((nx, ny)) = downhill(&walk, &f, x, y) {
            via_ramp |= map.tile(nx as usize, ny as usize) == Tile::Ramp;
            (x, y) = (nx, ny);
        }
        assert_eq!((x, y), (12, 11));
        assert!(via_ramp);
    }

    #[test]
    fn walkers_cant_cross_a_wall_where_high_ground_meets_low() {
        // A plateau with no cliff row along its north edge: a wall. The ramp on the
        // east is the way up.
        let text = "\
..........
..........
'''''''/..
'''''''/..
'''''''/..
";
        let map = Map::parse(text).unwrap();
        let walk = Layer::new(&map, WALK, 0);
        let climb = Layer::new(&map, WALK | CLIMB, 0);
        assert!(walk.open(3, 1) && walk.open(3, 2), "both sides are ground");
        assert!(!walk.crossable(3, 1, 3, 2) && !climb.crossable(3, 1, 3, 2));
        assert!(!step_ok(&walk, 3, 1, 0, 1) && !step_ok(&walk, 3, 1, 1, 1));
        // The walk goes round by the ramp; the climb jumps up over the edge.
        let f = flow_field(&walk, (3, 3));
        let f2 = flow_field(&climb, (3, 3));
        assert!(field_at(&walk, &f, 3, 1) > field_at(&climb, &f2, 3, 1) + 40);
        assert!(matches!(onward(&climb, &f2, 3, 1, &[], 0), Some(Next::Jump(h)) if h.from == (3, 1) && h.to == (3, 2)));
        let (a, b) = (Pos::tile_center(3, 1), Pos::tile_center(3, 3));
        assert!(!walk.line_open(a, b) && !climb.line_open(a, b), "and it's no straight walk");
        assert!(!walk.can_move(Pos::new(a.x, 2 * TILE - 1), Pos::new(a.x, 2 * TILE + 1)));
        // A wide unit keeps a tile away from the wall.
        let wide = Layer::new(&map, WALK, 1);
        assert!(!wide.open(3, 1) && !wide.open(3, 2) && wide.open(3, 3));
    }

    #[test]
    fn the_demo_maps_north_facing_cliffs_are_walls() {
        let map = Map::parse(DEMO_MAP).unwrap();
        let walk = Layer::new(&map, WALK, 0);
        // Player 2's plateau: its north edge is at row 71, and the row in front of
        // it, row 70, is low ground now.
        assert_eq!(map.tile(80, 70), Tile::Low);
        assert_eq!(map.tile(80, 71), Tile::High);
        assert!(walk.open(80, 70) && !walk.crossable(80, 70, 80, 71));
    }
}

