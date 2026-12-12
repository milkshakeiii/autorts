//! Where units can be: which tiles each kind of movement can enter, the walls
//! between tiles, and paths.
//!
//! A wall stands wherever high ground meets low ground with no ramp between: a
//! north-facing cliff, which has no row of rock tiles of its own (Henry,
//! 2026-12-05: "north-facing cliffs don't have a blocked-off row"). Walkers can't
//! cross a wall; climbers and fliers can.
//!
//! Positions are fixed-point: [`SUB`] sub-pixels per world pixel, so every step of
//! the simulation is whole-number arithmetic and repeats exactly.

use std::collections::VecDeque;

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

/// Whether a unit with these movement bits can be on a tile.
pub fn can_enter(tile: Tile, mask: u8) -> bool {
    if mask & FLY != 0 {
        return true;
    }
    match tile {
        Tile::Low | Tile::High | Tile::Ramp | Tile::Base | Tile::Start(_) => mask & WALK != 0,
        Tile::Cliff => mask & CLIMB != 0,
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
    /// Climbers and fliers go over walls.
    over_walls: bool,
    /// For each open tile, which of the eight steps from it are allowed
    /// (`step_ok`): a bit each, in the order of `NEIGHBOURS`. It's what making a
    /// flow field spends its time asking, so it's worked out once, the first
    /// time a flow field is wanted on this layer.
    steps: std::sync::OnceLock<Vec<u8>>,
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
        let over_walls = mask & (FLY | CLIMB) != 0;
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
        Layer { mask, clear, w, h, open, heights, over_walls, steps: std::sync::OnceLock::new() }
    }

    fn steps(&self) -> &[u8] {
        self.steps.get_or_init(|| {
            let mut steps = vec![0u8; (self.w * self.h) as usize];
            for y in 0..self.h {
                for x in 0..self.w {
                    if !self.open(x, y) {
                        continue;
                    }
                    let mut allowed = 0u8;
                    for (k, &(dx, dy, _)) in NEIGHBOURS.iter().enumerate() {
                        if step_ok(self, x, y, dx, dy) {
                            allowed |= 1 << k;
                        }
                    }
                    steps[self.idx(x, y)] = allowed;
                }
            }
            steps
        })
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

    /// The open tile nearest to (tx, ty), searching outward ring by ring.
    pub fn nearest_open(&self, tx: i32, ty: i32) -> Option<(i32, i32)> {
        let tx = tx.clamp(0, self.w - 1);
        let ty = ty.clamp(0, self.h - 1);
        if self.open(tx, ty) {
            return Some((tx, ty));
        }
        let mut seen = vec![false; self.open.len()];
        let mut q = VecDeque::new();
        seen[self.idx(tx, ty)] = true;
        q.push_back((tx, ty));
        while let Some((x, y)) = q.pop_front() {
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= self.w || ny >= self.h || seen[self.idx(nx, ny)] {
                    continue;
                }
                if self.open(nx, ny) {
                    return Some((nx, ny));
                }
                seen[self.idx(nx, ny)] = true;
                q.push_back((nx, ny));
            }
        }
        None
    }

    /// Whether a straight walk from `a` to `b` stays on open tiles and crosses no
    /// wall. Samples every quarter tile, plus both ends.
    pub fn line_open(&self, a: Pos, b: Pos) -> bool {
        let len = a.dist(b);
        let step = (TILE / 4) as i64;
        let n = (len / step).max(1);
        let mut last = a.tile();
        for i in 0..=n {
            let p = Pos::new(a.x + ((b.x - a.x) as i64 * i / n) as i32, a.y + ((b.y - a.y) as i64 * i / n) as i32);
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
/// what it is, whatever order the tiles are gone through in.)
pub fn flow_field(layer: &Layer, goal: (i32, i32)) -> Vec<u32> {
    let mut dist = vec![FAR; (layer.w * layer.h) as usize];
    if !layer.open(goal.0, goal.1) {
        return dist;
    }
    const RING: usize = 15;
    let steps = layer.steps();
    let to: [i32; 8] = NEIGHBOURS.map(|(dx, dy, _)| dy * layer.w + dx);
    let mut ring: [Vec<u32>; RING] = Default::default();
    let start = layer.idx(goal.0, goal.1);
    dist[start] = 0;
    ring[0].push(start as u32);
    let mut waiting = 1usize;
    let mut d = 0u32;
    while waiting > 0 {
        let slot = d as usize % RING;
        if !ring[slot].is_empty() {
            // (Nothing's added to this list while it's gone through: a step
            // on from here costs 10 or 14, never a multiple of 15.)
            let mut tiles = std::mem::take(&mut ring[slot]);
            waiting -= tiles.len();
            for &tile in &tiles {
                // (Reached more cheaply since it was listed: done already.)
                if dist[tile as usize] != d {
                    continue;
                }
                let allowed = steps[tile as usize];
                for (k, &(_, _, c)) in NEIGHBOURS.iter().enumerate() {
                    if allowed & (1 << k) == 0 {
                        continue;
                    }
                    let next = (tile as i32 + to[k]) as usize;
                    let nd = d + c;
                    if nd < dist[next] {
                        dist[next] = nd;
                        ring[nd as usize % RING].push(next as u32);
                        waiting += 1;
                    }
                }
            }
            tiles.clear();
            ring[slot] = tiles;
        }
        d += 1;
    }
    dist
}

/// The next tile downhill in a flow field from (x, y), if any.
pub fn downhill(layer: &Layer, field: &[u32], x: i32, y: i32) -> Option<(i32, i32)> {
    let here = field[layer.idx(x, y)];
    let mut best: Option<(u32, (i32, i32))> = None;
    for &(dx, dy, _) in &NEIGHBOURS {
        if !step_ok(layer, x, y, dx, dy) {
            continue;
        }
        let d = field[layer.idx(x + dx, y + dy)];
        if d < here && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, (x + dx, y + dy)));
        }
    }
    best.map(|(_, t)| t)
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
    }

    #[test]
    fn walkers_swimmers_climbers_and_fliers_enter_the_right_tiles() {
        assert!(can_enter(Tile::Low, WALK) && can_enter(Tile::Ramp, WALK) && !can_enter(Tile::Cliff, WALK));
        assert!(!can_enter(Tile::Water, WALK) && can_enter(Tile::Water, WALK | SWIM));
        assert!(can_enter(Tile::Cliff, WALK | CLIMB));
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
        assert!(!walk.crossable(3, 1, 3, 2) && climb.crossable(3, 1, 3, 2));
        assert!(!step_ok(&walk, 3, 1, 0, 1) && !step_ok(&walk, 3, 1, 1, 1));
        // The walk goes round by the ramp; the climb goes straight over.
        let f = flow_field(&walk, (3, 3));
        let f2 = flow_field(&climb, (3, 3));
        assert!(field_at(&walk, &f, 3, 1) > field_at(&climb, &f2, 3, 1) + 40);
        let (a, b) = (Pos::tile_center(3, 1), Pos::tile_center(3, 3));
        assert!(!walk.line_open(a, b) && climb.line_open(a, b));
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

