//! Where units can be: which tiles each kind of movement can enter, and paths
//! between tiles.
//!
//! Positions are fixed-point: [`SUB`] sub-pixels per world pixel, so every step of
//! the simulation is whole-number arithmetic and repeats exactly.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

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

/// Which tiles one class of unit can stand on: a movement mask, and whether the
/// unit is too big for one-tile gaps.
#[derive(Clone, Debug)]
pub struct Layer {
    pub mask: u8,
    pub wide: bool,
    pub w: i32,
    pub h: i32,
    open: Vec<bool>,
}

impl Layer {
    /// A unit is "wide" when it can't fit through a one-tile gap: it needs every
    /// tile around the one it's on to be open too.
    pub fn new(map: &Map, mask: u8, wide: bool) -> Layer {
        Layer::with_blocked(map, mask, wide, None)
    }

    /// The same, with some tiles also blocked (by buildings) for everything but fliers.
    pub fn with_blocked(map: &Map, mask: u8, wide: bool, blocked: Option<&[bool]>) -> Layer {
        let (w, h) = (map.width() as i32, map.height() as i32);
        let flies = mask & FLY != 0;
        let base: Vec<bool> = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| {
                can_enter(map.tile(x as usize, y as usize), mask)
                    && (flies || !blocked.is_some_and(|b| b[(y * w + x) as usize]))
            })
            .collect();
        let open = if !wide || mask & FLY != 0 {
            base
        } else {
            let at = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && base[(y * w + x) as usize];
            (0..h)
                .flat_map(|y| (0..w).map(move |x| (x, y)))
                .map(|(x, y)| (-1..=1).all(|dy| (-1..=1).all(|dx| at(x + dx, y + dy))))
                .collect()
        };
        Layer { mask, wide, w, h, open }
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

    /// Whether a straight walk from `a` to `b` stays on open tiles. Samples every
    /// quarter tile, plus both ends.
    pub fn line_open(&self, a: Pos, b: Pos) -> bool {
        let len = a.dist(b);
        let step = (TILE / 4) as i64;
        let n = (len / step).max(1);
        for i in 0..=n {
            let p = Pos::new(a.x + ((b.x - a.x) as i64 * i / n) as i32, a.y + ((b.y - a.y) as i64 * i / n) as i32);
            if !self.open_at(p) {
                return false;
            }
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

/// Whether a step from (x, y) by (dx, dy) is allowed: the target must be open, and
/// a diagonal step mustn't cut a blocked corner.
pub fn step_ok(layer: &Layer, x: i32, y: i32, dx: i32, dy: i32) -> bool {
    layer.open(x + dx, y + dy) && (dx == 0 || dy == 0 || (layer.open(x + dx, y) && layer.open(x, y + dy)))
}

/// A flow field: for every tile, the cost of the cheapest path to the goal.
pub fn flow_field(layer: &Layer, goal: (i32, i32)) -> Vec<u32> {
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
            // Paths are searched from the goal outward; a step is allowed both ways.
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
    fn wide_units_need_two_tile_gaps() {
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
        let narrow = Layer::new(&map, WALK, false);
        let wide = Layer::new(&map, WALK, true);
        assert!(narrow.open(2, 2));
        assert!(!wide.open(2, 2), "a wide unit can't stand in a one-tile gap");
        let f = flow_field(&wide, (2, 6));
        assert_eq!(field_at(&wide, &f, 2, 0), FAR, "nor pass through it");
        let f = flow_field(&narrow, (2, 6));
        assert_ne!(field_at(&narrow, &f, 2, 0), FAR);
    }

    #[test]
    fn the_demo_main_is_reachable_on_foot_only_up_the_ramp() {
        let map = Map::parse(DEMO_MAP).unwrap();
        let walk = Layer::new(&map, WALK, false);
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
}
